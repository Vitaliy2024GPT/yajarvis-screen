//! Что сейчас происходит. Меняют события Джарвиса и опросы, читают открытые страницы.

use serde_json::{Value, json};
use std::{
    sync::{Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

pub const PORT: u16 = 8099;
/// Страница отмечается каждые 20 с. Молчит дольше — планшет погас, ради него никого не спрашиваем.
const SEEN: Duration = Duration::from_secs(60);
/// Столько без событий и без слов считаем разговор законченным: конец мог не дойти.
const LOST: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Music {
    /// Ответ плагина WiiM; Null — играет не WiiM или его плагин молчит.
    pub now: Value,
    pub at: Option<Instant>,
}

/// Последняя просьба «покажи на планшете» и что ответила страница.
#[derive(Default)]
pub struct Show {
    pub id: u64,
    pub what: &'static str,
    pub answer: &'static str,
    /// Панель открыта поверх экрана.
    pub open: bool,
    /// Пока она открыта, начался новый разговор: музыка, что пойдёт следом, — по просьбе.
    pub asked: bool,
    /// Последняя песня и сколько опросов подряд было тихо. По ним узнаём, что музыку включили.
    pub song: String,
    pub still: u8,
}

/// Ролик YouTube на планшете: последняя просьба к странице и что с роликом сейчас.
#[derive(Default)]
pub struct Video {
    pub order: u64,
    pub ask: Value,
    pub answer: Option<Value>,
    /// Пусто — ролика нет; иначе playing, paused или touch (ждёт касания).
    pub state: &'static str,
    pub id: String,
    pub title: String,
    pub volume: u8,
    /// Открыт список найденных роликов, и какой номер в нём выделен.
    pub list: bool,
    pub cursor: u64,
    /// Разговор кончился словом «стоп», или Джарвиса позвали, а дальше он ничего не разобрал: ролик остаётся на паузе.
    pub keep: bool,
}

/// Карточка от другого плагина: «сколько у меня шагов». Рисует её страница.
#[derive(Default)]
pub struct Card {
    pub n: u64,
    pub cards: Value,
    /// Карточка сейчас на экране: «верни музыку» тогда про экран, а не про WiiM.
    pub on: bool,
}

#[derive(Default)]
pub struct State {
    pub version: u64,
    pub token: String,
    pub port: u16,
    pub phase: &'static str,
    phase_ts: i64,
    talk_at: Option<Instant>,
    pub user: String,
    pub answer: String,
    /// Последняя реплика прошлого разговора: журнал колонки отдаёт её, пока не началась новая.
    old: Option<(String, String)>,
    pub words_ok: bool,
    pub music: Music,
    /// Когда спросить WiiM в следующий раз.
    pub music_due: Option<Instant>,
    /// Разговора нет, но журнал надо прочесть один раз: узнать последнюю старую реплику.
    pub recall: bool,
    pub pages: usize,
    pub show: Show,
    pub video: Video,
    pub card: Card,
    /// На каком порту отвечает панель колонки.
    pub panel: u16,
    seen: Option<Instant>,
    /// Почему страница не открылась.
    pub trouble: Option<String>,
}

impl State {
    pub fn watched(&self) -> bool {
        // Под дашбордом страница скрыта и не отмечается, а музыку ждать надо.
        self.pages > 0 && (self.show.open || self.seen.is_some_and(|at| at.elapsed() < SEEN))
    }

    pub fn talking(&self) -> bool {
        self.phase != "idle"
    }

    /// Состояние целиком для страницы. Время песни пересчитано на сейчас.
    pub fn page(&self) -> Value {
        let mut music = self.music.now.clone();
        if music["playing"] == true
            && let (Some(pos), Some(at)) = (music["pos"].as_f64(), self.music.at)
        {
            music["pos"] = json!(pos + at.elapsed().as_secs_f64());
        }
        json!({
            "talk": {"phase": self.phase, "user": self.user, "answer": self.answer, "words": self.words_ok},
            "music": music,
            "version": crate::web::VERSION,
            "show": {"id": self.show.id, "what": self.show.what, "port": self.panel},
            "card": {"n": self.card.n, "cards": self.card.cards},
            "video": {"n": self.video.order, "ask": self.video.ask, "keep": self.video.keep},
        })
    }
}

pub struct World {
    state: Mutex<State>,
    changed: Condvar,
}

impl World {
    pub fn new() -> Self {
        let state = State { phase: "idle", port: PORT, panel: 8080, video: Video { volume: 100, ..Default::default() }, ..Default::default() };
        World { state: Mutex::new(state), changed: Condvar::new() }
    }

    pub fn read(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    /// Поменять и разбудить всех, кто ждёт.
    pub fn change(&self, f: impl FnOnce(&mut State)) {
        let mut state = self.read();
        f(&mut state);
        state.version += 1;
        self.changed.notify_all();
    }

    /// Ждать, пока `pause` не скажет None. Some — столько спать, если раньше ничего не изменится.
    pub fn wait(&self, pause: impl Fn(&State) -> Option<Duration>) -> MutexGuard<'_, State> {
        let mut state = self.read();
        while let Some(time) = pause(&state) {
            state = self.changed.wait_timeout(state, time).unwrap().0;
        }
        state
    }

    pub fn configure(&self, settings: &Value) {
        self.change(|s| {
            s.token = settings["token"].as_str().unwrap_or("").trim().to_owned();
            s.port = settings["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p >= 1024).unwrap_or(PORT);
            s.words_ok = false;
        });
    }

    /// Страница открылась или отметилась.
    pub fn seen(&self, opened: usize) {
        let mut s = self.read();
        let was = s.watched();
        s.pages += opened;
        s.seen = Some(Instant::now());
        drop(s);
        if !was {
            self.change(|s| {
                s.recall = true;
                s.music_due = None;
            });
        }
    }

    /// Событие разговора от Джарвиса: `dialog.listening|thinking|speaking_start|speaking_end|ended`.
    pub fn dialog(&self, event: &Value) {
        let phase = match event["type"].as_str().unwrap_or("") {
            "dialog.listening" => "listening",
            "dialog.thinking" => "thinking",
            "dialog.speaking_start" => "speaking",
            "dialog.ended" => "idle",
            // После ответа сразу приходит «слушаю» или «закончил».
            _ => return,
        };
        // Ядро шлёт события независимо друг от друга, и соседние могут поменяться местами.
        let ts = event["ts"].as_i64().unwrap_or(0);
        // Намного раньше — это уже часы колонки перевели назад, а не опоздавшее событие.
        if (1..10_000).contains(&(self.read().phase_ts - ts)) {
            return;
        }
        self.change(|s| {
            if !s.talking() && phase != "idle" {
                s.user.clear();
                s.answer.clear();
                s.show.asked = s.show.open;
            }
            if let Some(text) = event["text"].as_str().filter(|_| s.user.is_empty()) {
                s.user = text.to_owned();
            }
            s.phase = phase;
            s.phase_ts = ts;
            s.video.keep = phase == "idle" && matches!(event["reason"].as_str(), Some("stop" | "false_wake" | "error"));
            s.talk_at = Some(Instant::now());
            if phase == "idle" {
                // Чаще всего просили музыку или громкость: спрашиваем WiiM сразу.
                s.music_due = None;
                s.recall = true;
            }
        });
    }

    /// Последняя реплика из журнала колонки. Новый разговор уже идёт, а журнал ещё отдаёт прошлую: её узнаём по `old`.
    pub fn words(&self, user: &str, answer: &str) {
        let pair = (user.to_owned(), answer.to_owned());
        let mut s = self.read();
        let shown = s.user == user && s.answer == answer;
        if !s.talking() {
            // Конец ответа, который не успели прочесть до конца разговора.
            let tail = !s.user.is_empty() && s.user == user && answer.starts_with(&s.answer);
            s.old = Some(pair);
            if shown || !tail {
                return;
            }
        } else if shown || (user.is_empty() && answer.is_empty()) || s.old.as_ref() == Some(&pair) {
            return;
        } else {
            s.old = None;
        }
        drop(s);
        self.change(|s| {
            s.user = user.to_owned();
            s.answer = answer.to_owned();
            s.talk_at = Some(Instant::now());
        });
    }

    /// Разговор, о конце которого не сообщили.
    pub fn drop_lost_talk(&self) {
        let lost = |s: &State| s.talking() && s.talk_at.is_some_and(|at| at.elapsed() > LOST);
        let yes = lost(&self.read());
        if yes {
            self.change(|s| s.phase = "idle");
        }
    }
}
