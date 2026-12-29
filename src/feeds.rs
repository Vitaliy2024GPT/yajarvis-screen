//! Откуда берутся данные: песня — у плагина WiiM, слова разговора — у самой колонки через её местный мост.

use crate::{core::Core, web, world::World};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};

const WIIM: &str = "wiim";
const HOUR: Duration = Duration::from_secs(3600);
/// Плагин WiiM сам перечитывает усилитель не чаще раза в 2,5 с: спрашивать его чаще незачем.
const PLAYING: Duration = Duration::from_millis(3000);
const QUIET: Duration = Duration::from_millis(6000);
/// Слова во время разговора.
const WORDS: Duration = Duration::from_millis(350);
/// Панель колонки бывает на запасном порту.
const PANELS: [u16; 4] = [8080, 8088, 8081, 8090];

pub fn start(world: Arc<World>, core: Arc<Core>) {
    let (w, c) = (world.clone(), core.clone());
    spawn("video", move || crate::video::announce(&w, &c));
    let w = world.clone();
    spawn("music", move || music(&w, &core));
    spawn("words", move || words(&world));
}

pub fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).stack_size(256 << 10).spawn(f);
}

fn music(world: &World, core: &Core) {
    loop {
        drop(world.wait(|s| {
            if !s.watched() {
                return Some(HOUR);
            }
            s.music_due.map(|at| at.saturating_duration_since(Instant::now())).filter(|d| !d.is_zero())
        }));
        let now = song(core).unwrap_or(Value::Null);
        world.drop_lost_talk();
        world.change(|s| {
            let left = now["dur"].as_f64().unwrap_or(0.0) - now["pos"].as_f64().unwrap_or(0.0);
            let pause = if now["playing"] != true || s.talking() {
                // В разговоре плагин WiiM нужен для команд, не занимаем его лишний раз.
                QUIET
            } else if left > 0.0 {
                PLAYING.min(Duration::from_secs_f64(left + 0.8))
            } else {
                PLAYING
            };
            s.music.now = now;
            s.music.at = Some(Instant::now());
            crate::panel::heard(s);
            s.music_due = Some(Instant::now() + pause);
        });
    }
}

/// Что играет. Плагин WiiM постарше отвечает фразой: из неё берём только название.
fn song(core: &Core) -> Result<Value, String> {
    let mut now = core.tool(WIIM, "wiim_now", json!({"screen": true}))?;
    if now["error"].is_string() {
        return Err(now["error"].as_str().unwrap_or("").to_owned());
    }
    if let Some(phrase) = now.as_str() {
        let (playing, name) = match (phrase.strip_prefix("Играет: "), phrase.strip_prefix("На паузе: ")) {
            (Some(name), _) => (true, name),
            (_, Some(name)) => (false, name),
            _ => return Ok(json!({"playing": false, "paused": false, "old": true})),
        };
        let name = name.trim_end_matches('.');
        let (artist, title) = name.split_once(" — ").unwrap_or(("", name));
        now = json!({"playing": playing, "paused": !playing, "artist": artist, "title": title, "old": true});
    }
    Ok(now)
}

fn words(world: &World) {
    let mut panel = None;
    let mut pause = Duration::ZERO;
    loop {
        let from = Instant::now();
        let token = world
            .wait(|s| {
                if !s.watched() || s.token.is_empty() || !(s.talking() || s.recall) {
                    return Some(HOUR);
                }
                Some(pause.saturating_sub(from.elapsed())).filter(|d| !d.is_zero())
            })
            .token
            .clone();
        let got = status(&mut panel, &token);
        world.read().recall = false;
        let fine = got.is_ok();
        if let Ok((user, answer)) = got {
            world.words(&user, &answer);
        }
        if world.read().words_ok != fine {
            world.change(|s| s.words_ok = fine);
        }
        pause = if fine { WORDS } else { Duration::from_secs(5) };
    }
}

/// Последняя реплика: что сказал человек и что ответил Джарвис. Растёт прямо по ходу речи.
fn status(panel: &mut Option<u16>, token: &str) -> Result<(String, String), &'static str> {
    // На соседних портах живут другие службы: токен показываем только самой панели.
    let port = panel.or_else(|| {
        PANELS.into_iter().find(|&p| get(p, "/healthz", "").is_some_and(|(_, v)| v["ready"] == true && v["boot_id"].is_string()))
    });
    let port = port.ok_or("колонка не ответила")?;
    let reply = get(port, "/api/ha/status", token);
    *panel = reply.is_some().then_some(port);
    match reply {
        Some((200, v)) => {
            let text = |key: &str| v[key].as_str().unwrap_or("").to_owned();
            Ok((text("last_user_text"), text("last_jarvis_answer")))
        }
        Some((401, _)) => Err("токен не подошёл"),
        _ => Err("колонка не ответила"),
    }
}

/// Запрос к самой колонке. HTTP/1.0: ответ целиком, соединение сразу закрывается.
fn get(port: u16, path: &str, token: &str) -> Option<(u16, Value)> {
    if token.contains(['\r', '\n']) {
        return None;
    }
    let mut link = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(1)).ok()?;
    link.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
    let auth = if token.is_empty() { String::new() } else { format!("Authorization: Bearer {token}\r\n") };
    link.write_all(format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1\r\n{auth}\r\n").as_bytes()).ok()?;
    let mut raw = Vec::new();
    link.take(256 << 10).read_to_end(&mut raw).ok()?;
    let cut = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let code = std::str::from_utf8(&raw[..cut]).ok()?.split(' ').nth(1)?.parse().ok()?;
    Some((code, serde_json::from_slice(&raw[cut + 4..]).unwrap_or(Value::Null)))
}

/// Кнопка на планшете. Пауза и песни — готовыми фразами плагина WiiM: он сам разбирает, чья музыка играет.
pub fn command(world: &World, core: &Core, order: &Value) -> Value {
    let args = match order["do"].as_str().unwrap_or("") {
        "here" => {
            world.seen(0);
            return json!({"ok": true});
        }
        "shown" => return crate::panel::answered(world, order),
        "video" => return crate::video::told(world, order),
        "uncard" => {
            world.read().card.on = false;
            return json!({"ok": true});
        }
        "back" => {
            world.read().show.open = false;
            return json!({"ok": true});
        }
        "pause" => json!({"action": "phrase", "text": "пауза"}),
        "resume" => json!({"action": "phrase", "text": "продолжи музыку"}),
        "next" => json!({"action": "phrase", "text": "следующая песня"}),
        "prev" => json!({"action": "phrase", "text": "предыдущая песня"}),
        "volume" => match order["value"].as_u64().filter(|v| *v <= 100) {
            Some(value) => json!({"action": "set", "value": value}),
            None => return json!({"ok": false}),
        },
        _ => return json!({"ok": false}),
    };
    let reply = core.tool(WIIM, "wiim_sound_level", args);
    world.change(|s| s.music_due = None);
    match reply {
        Ok(v) => json!({"ok": v.is_string() || v["status"] == "handled"}),
        Err(_) => json!({"ok": false}),
    }
}

/// Кнопка «Адрес для планшета и проверка» в панели.
pub fn report(world: &World, core: &Core) -> String {
    let (token, port, watched, trouble) = {
        let s = world.read();
        (s.token.clone(), s.port, s.watched(), s.trouble.clone())
    };
    if let Some(trouble) = trouble {
        return format!("Страница не открылась: {trouble}. Укажите другой порт.");
    }
    let music = match song(core) {
        Err(e) => format!("плагин WiiM не ответил ({e})"),
        Ok(v) if v["old"] == true => "без обложки и времени, нужен плагин WiiM новее".into(),
        Ok(_) => "есть".into(),
    };
    let words = match token.as_str() {
        "" => "нет, вставьте токен моста".into(),
        token => status(&mut None, token).map_or_else(|e| format!("нет, {e}"), |_| "есть".into()),
    };
    format!(
        "Откройте на планшете: {}\nСейчас открыт: {}. Музыка: {music}. Текст разговора: {words}.",
        web::address(port),
        if watched { "да" } else { "нет" }
    )
}
