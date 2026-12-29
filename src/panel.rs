//! «Покажи дашборд»: страница на планшете открывает панель колонки второй вкладкой и сама же её закрывает.
//! Встроить панель в страницу нельзя, она это запрещает, поэтому нужна вкладка.

use crate::world::{State, World};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Ядро ждёт ответа на фразу две секунды.
const REPLY: Duration = Duration::from_millis(1500);
const VERBS: [&str; 9] = ["покажи", "открой", "включи", "выведи", "закрой", "убери", "спрячь", "верни", "выключи"];
const AROUND: [&str; 38] = [
    "на", "планшете", "планшет", "экране", "экран", "мне", "свою", "свои", "джарвиса", "захара", "пожалуйста", "колонки", "обратно", "назад", "теперь",
    "стандартную", "обычную", "основную", "главную", "музыкальную", "текущую", "прежнюю", "обычный", "основной", "главный", "диска", "альбома", "песни",
    "трека", "мою", "мое", "моё", "тогда", "еще", "ещё", "снова", "опять", "родную",
];
/// С чего люди начинают просьбу: «а верни обложку».
const BEFORE: [&str; 8] = ["а", "и", "ну", "так", "теперь", "слушай", "давай", "пожалуйста"];

/// «Дашборд», как его слышит распознаватель. Кавычек и дефисов во фразе уже нет.
const BOARD: [&str; 10] =
    ["дашборд", "дэшборд", "дешборд", "дашбоард", "дашборт", "дашбор", "дажборд", "дашборда", "dashboard", "панель"];

/// Что просят показать. Фраза разбирается целиком: «открой панель и включи Sting» — не сюда.
pub fn wish(phrase: &str, open: bool) -> Option<&'static str> {
    let phrase = phrase.replace("даш борд", "дашборд").replace("дэш борд", "дашборд").replace("dash board", "dashboard");
    let mut words: Vec<&str> = phrase.split_whitespace().map(|w| if BOARD.contains(&w) { "дашборд" } else { w }).collect();
    // «Хорошо, Джарвис, а верни обложку»: всё до имени — не просьба.
    if let Some(k) = words.iter().take(4).rposition(|w| ["джарвис", "захар"].contains(w)) {
        words.drain(..=k);
    }
    while words.first().is_some_and(|w| BEFORE.contains(w)) {
        words.remove(0);
    }
    let verb = *words.first()?;
    if !VERBS.contains(&verb) {
        return None;
    }
    let rest: Vec<&str> = words[1..].iter().copied().filter(|w| !AROUND.contains(w)).collect();
    let close = ["закрой", "убери", "спрячь", "выключи"].contains(&verb);
    match rest[..] {
        ["дашборд" | "оболочку" | "плагины" | "настройки"] | ["дашборд", "управления"] if close => Some("screen"),
        ["плагины"] if verb != "верни" => Some("plugins"),
        ["дашборд" | "оболочку" | "настройки"] | ["дашборд", "управления"] if verb != "верни" => Some("panel"),
        ["здоровье" | "карточку" | "активность" | "спорт"] if close => Some("screen"),
        ["обложку"] if !close => Some("screen"),
        // Когда на экране и так музыка, «верни музыку» — просьба к WiiM.
        ["музыку" | "часы"] if open && ["верни", "покажи"].contains(&verb) => Some("screen"),
        [] if verb == "верни" && words.contains(&"экран") => Some("screen"),
        _ => None,
    }
}

/// Просит страницу и ждёт, что у неё вышло: открыть вкладку браузер мог и не дать.
pub fn show(world: &World, what: &'static str) -> Result<&'static str, &'static str> {
    if world.read().pages == 0 {
        return Err("Экран Джарвиса на планшете не открыт.");
    }
    let mut id = 0;
    world.change(|s| {
        s.show.id += 1;
        s.show.what = what;
        s.show.answer = "";
        s.card.on = false;
        id = s.show.id;
    });
    let from = Instant::now();
    let answer = {
        let s = world.wait(|s| Some(REPLY.saturating_sub(from.elapsed())).filter(|d| s.show.id == id && s.show.answer.is_empty() && !d.is_zero()));
        if s.show.id == id { s.show.answer } else { "" }
    };
    let playing = world.read().music.now["playing"] == true;
    match (answer, what) {
        ("done", "screen") if playing => Ok("На планшете обложка музыки, остальное убрано."),
        ("done", "screen") => Ok("На планшете обычный экран: музыка сейчас не играет."),
        ("done", _) => Ok("Дашборд на планшете."),
        ("blocked", _) => Ok("Нажмите на планшете «Открыть дашборд»."),
        (_, "screen") => Err("Планшет не ответил. Закройте на нём вкладку с дашбордом."),
        _ => Err("Планшет не ответил."),
    }
}

/// Дашборд открыт, а музыку включили: возвращаем обложку сами. Песня, сменившаяся своим чередом, дашборд не закрывает.
pub fn heard(s: &mut State) {
    let now = &s.music.now;
    // Плагин WiiM промолчал — это не тишина.
    if now.is_null() {
        return;
    }
    if now["playing"] != true {
        s.show.still = s.show.still.saturating_add(1);
        return;
    }
    let song = format!("{} — {}", now["artist"].as_str().unwrap_or(""), now["title"].as_str().unwrap_or(""));
    // На стыке песен WiiM на миг молчит, поэтому один тихий опрос не в счёт.
    let begun = s.show.still > 1 || (s.show.asked && song != s.show.song);
    s.show.still = 0;
    s.show.song = song;
    if s.show.open && begun {
        s.show.id += 1;
        s.show.what = "screen";
        s.show.answer = "";
    }
}

/// Карточка с цифрами от другого плагина: `cards` — одна или несколько рядом, поля разбирает `web/card.js`.
pub fn card(world: &World, args: &Value) -> Value {
    if world.read().pages == 0 {
        return json!({"error": "Экран Джарвиса на планшете не открыт."});
    }
    let fine = args["cards"].as_array().is_some_and(|x| (1..=4).contains(&x.len()) && x.iter().all(|c| c["title"].is_string() && c["big"].is_string()));
    if !fine || args["cards"].to_string().len() > 16 << 10 {
        return json!({"error": "Непонятная карточка."});
    }
    world.change(|s| {
        s.card.n += 1;
        s.card.cards = args["cards"].clone();
        s.card.on = true;
    });
    json!({"ok": true})
}

/// Ответ страницы.
pub fn answered(world: &World, order: &Value) -> Value {
    let answer = match order["how"].as_str() {
        Some("done") => "done",
        Some("blocked") => "blocked",
        _ => return json!({"ok": false}),
    };
    let known = order["id"].as_u64() == Some(world.read().show.id);
    if known {
        world.change(|s| {
            s.show.answer = answer;
            s.show.open = answer == "done" && s.show.what != "screen";
            s.show.asked = false;
        });
    }
    json!({"ok": known})
}

pub fn tools() -> Value {
    json!([{
        "type": "function",
        "name": "screen_show",
        "description": "Что показать на планшете, где открыт «Экран Джарвиса». screen — обычный экран: обложка играющей музыки, в тишине часы; \
            убирает дашборд, карточку здоровья и ролик. Просят вернуть обложку, диск или музыку на экран, убрать здоровье или дашборд — это screen. \
            panel — дашборд (панель управления Джарвиса, настройки), только если назвали дашборд, панель или настройки. plugins — её раздел с плагинами. \
            Здоровье, шаги, сон, спорт показывает не этот инструмент, а health_activity: карточка появится сама и закроет дашборд. Музыку не меняет.",
        "parameters": {
            "type": "object",
            "properties": {"what": {"type": "string", "enum": ["screen", "panel", "plugins", "health"]}},
            "required": ["what"],
            "additionalProperties": false
        }
    }])
}

pub fn tool(world: &World, args: &Value) -> String {
    let what = match args["what"].as_str() {
        Some("panel") => "panel",
        Some("plugins") => "plugins",
        Some("screen") => "screen",
        Some("health") => return "Вызови health_activity: он сам покажет карточку здоровья на планшете.".into(),
        _ => return "Неизвестно, что показать.".into(),
    };
    show(world, what).unwrap_or_else(|e| e).into()
}

pub fn command(world: &World, phrase: &str) -> Value {
    let open = { let s = world.read(); s.show.open || s.card.on };
    match wish(phrase, open) {
        // Видно и так: вслух говорим, только если нужна помощь человека.
        Some(what) => match show(world, what) {
            Ok(text) if text.starts_with("Нажмите") => json!({"handled": true, "answer": text}),
            Ok(_) => json!({"handled": true}),
            Err(text) => json!({"handled": true, "answer": text}),
        },
        None => Value::Null,
    }
}
