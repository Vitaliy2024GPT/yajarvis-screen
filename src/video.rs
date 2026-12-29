//! Ролик YouTube на планшете. Показывает его страница, здесь — просьбы к ней и что из них вышло.
//! Ищет ролики и понимает фразы плагин «YouTube на экране»: он зовёт `screen_show` с `what: "video"`.

use crate::{core::Core, world::World};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Проигрывателю YouTube нужно время загрузиться.
const START: Duration = Duration::from_millis(9000);
const REPLY: Duration = Duration::from_millis(2000);

fn is_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn tool(world: &World, args: &Value) -> Value {
    let what = args["video"].as_str().unwrap_or("");
    let (on, list) = {
        let s = world.read();
        if what == "state" {
            return json!({"page": s.pages > 0, "on": !s.video.state.is_empty(), "state": s.video.state, "volume": s.video.volume, "id": s.video.id,
                "list": s.video.list, "cursor": s.video.cursor});
        }
        if s.pages == 0 {
            return json!({"error": "Экран Джарвиса на планшете не открыт."});
        }
        (!s.video.state.is_empty(), s.video.list)
    };
    let id = args["id"].as_str().unwrap_or("");
    let known = |id: &Value| id.as_str().is_some_and(is_id);
    let fine = match what {
        "open" => is_id(id),
        "list" => args["items"].as_array().is_some_and(|x| (1..=24).contains(&x.len()) && x.iter().all(|x| known(&x["id"]))),
        "locks" => list && args["value"].as_array().is_some_and(|x| x.iter().all(known)),
        "move" => list && matches!(args["value"].as_str(), Some("left" | "right" | "up" | "down")),
        "close" => on || list,
        "pause" | "resume" | "mute" | "unmute" => on,
        "seek" => on && args["value"].is_i64(),
        "volume" => on && args["value"].as_u64().is_some_and(|v| v <= 100),
        _ => false,
    };
    if !fine {
        return json!({"error": if on || matches!(what, "open" | "list") { "Непонятная просьба." } else { "Ролика на планшете нет." }});
    }
    let mut order = 0;
    world.change(|s| {
        let v = &mut s.video;
        v.order += 1;
        order = v.order;
        v.ask = json!({"what": what, "id": id, "value": args["value"], "volume": v.volume});
        if what == "list" {
            v.ask["items"] = args["items"].clone();
            v.ask["title"] = args["title"].clone();
        }
        v.answer = None;
        if what == "open" {
            v.title = args["title"].as_str().unwrap_or("").to_owned();
            v.id = id.to_owned();
        }
    });
    let (from, limit) = (Instant::now(), if what == "open" { START } else { REPLY });
    let s = world.wait(|s| Some(limit.saturating_sub(from.elapsed())).filter(|d| s.video.order == order && s.video.answer.is_none() && !d.is_zero()));
    if s.video.order != order {
        return json!({"error": "Попросили другое."});
    }
    if let Some(answer) = s.video.answer.clone() {
        return answer;
    }
    drop(s);
    // Страницу закрыли или она уснула: ролика там, скорее всего, уже нет. Если есть, она скажет об этом сама.
    world.change(|s| {
        s.video.state = "";
        s.video.list = false;
    });
    json!({"error": "Планшет не ответил."})
}

/// Страница сообщает: ответ на просьбу `n` или перемену, которую сделали на самом планшете.
pub fn told(world: &World, order: &Value) -> Value {
    let state = match order["state"].as_str() {
        Some("playing") => "playing",
        Some("paused") => "paused",
        Some("touch") => "touch",
        Some("closed" | "list") => "",
        _ => return json!({"ok": false}),
    };
    let code = order["code"].as_i64();
    world.change(|s| {
        let v = &mut s.video;
        v.state = state;
        v.list = order["state"] == "list";
        v.cursor = order["cursor"].as_u64().unwrap_or(0);
        // Ролик выбрали на планшете пальцем.
        if let (Some(id), Some(title)) = (order["id"].as_str().filter(|x| is_id(x)), order["title"].as_str()) {
            v.id = id.to_owned();
            v.title = title.to_owned();
        }
        if let Some(volume) = order["volume"].as_u64().filter(|n| *n <= 100) {
            v.volume = volume as u8;
        }
        if order["n"].as_u64() == Some(v.order) && v.answer.is_none() {
            v.answer = Some(match code {
                Some(code) => json!({"error": "YouTube не показал ролик.", "code": code}),
                None if v.list => json!({"state": "list", "cursor": v.cursor}),
                None => json!({"state": if state.is_empty() { "closed" } else { state }, "volume": v.volume}),
            });
        }
    });
    json!({"ok": true})
}

/// Говорит плагину WiiM, что на планшете идёт ролик: тогда «пауза» и «громче» относятся к нему.
pub fn announce(world: &World, core: &Core) {
    let mut told = ("", 0, String::new());
    let mut fails = 0;
    loop {
        let now = {
            let s = world.wait(|s| {
                let same = s.video.state == told.0 && (told.0.is_empty() || (s.video.volume == told.1 && s.video.title == told.2));
                same.then_some(Duration::from_secs(3600))
            });
            (s.video.state, s.video.volume, s.video.title.clone())
        };
        let sent = core.tool("wiim", "wiim_sound_level", json!({"action": "video", "state": now.0, "value": now.1, "text": now.2}));
        // WiiM сам ждёт ответа планшета («пауза») — спросим чуть позже. А может, такого плагина и нет.
        fails = if sent.is_ok() { 0 } else { fails + 1 };
        if sent.is_ok() || fails >= 40 {
            told = now;
            fails = 0;
        } else {
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}
