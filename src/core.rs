//! Разговор с ядром Джарвиса: кадры JSON по stdin/stdout, протокол 2. Звать могут обе стороны.

use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

pub const API: u64 = 2;
const MAX_FRAME: usize = 4 << 20;

#[derive(Default)]
pub struct Core {
    next: AtomicU64,
    waiting: Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>,
    out: Mutex<()>,
}

impl Core {
    fn send(&self, frame: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(frame)?;
        let _one_at_a_time = self.out.lock().unwrap();
        let mut out = io::stdout().lock();
        out.write_all(&(body.len() as u32).to_le_bytes())?;
        out.write_all(&body)?;
        out.flush()
    }

    /// Отвечает ядру, пока оно не попросит закончить. Обработчик не должен ждать ядро: читает его этот же поток.
    /// Кнопка в панели, фраза и инструмент ждут, поэтому идут отдельными потоками.
    pub fn serve(&self, handle: impl Fn(&str, Value) -> Result<Value, String> + Sync) -> io::Result<()> {
        let mut input = io::stdin().lock();
        std::thread::scope(|scope| {
            loop {
                let mut size = [0; 4];
                input.read_exact(&mut size)?;
                let size = u32::from_le_bytes(size) as usize;
                if size == 0 || size > MAX_FRAME {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "неверный кадр"));
                }
                let mut body = vec![0; size];
                input.read_exact(&mut body)?;
                let mut frame: Value = serde_json::from_slice(&body)?;
                let id = frame["id"].as_u64().unwrap_or(0);
                let Some(method) = frame["method"].as_str().map(str::to_owned) else {
                    if let Some(tx) = self.waiting.lock().unwrap().remove(&id) {
                        let _ = tx.send(match frame["error"].as_str() {
                            Some(e) => Err(e.to_owned()),
                            None => Ok(frame["result"].take()),
                        });
                    }
                    continue;
                };
                let params = frame["params"].take();
                let answer = move |result| match result {
                    Ok(value) => json!({"id": id, "result": value}),
                    Err(error) => json!({"id": id, "error": error}),
                };
                if ["panel.action", "command", "tool"].contains(&method.as_str()) {
                    let handle = &handle;
                    scope.spawn(move || {
                        let _ = self.send(&answer(handle(&method, params)));
                    });
                    continue;
                }
                self.send(&answer(handle(&method, params)))?;
                if method == "shutdown" {
                    // Остальные потоки ждут сеть и сами не закончатся.
                    std::process::exit(0);
                }
            }
        })
    }

    /// Инструмент другого плагина. Ответ — то, что вернул инструмент.
    pub fn tool(&self, plugin: &str, tool: &str, args: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, rx) = mpsc::channel();
        self.waiting.lock().unwrap().insert(id, tx);
        let params = json!({"id": plugin, "tool": tool, "arguments": args, "timeout_ms": 9000});
        let sent = self.send(&json!({"id": id, "method": "plugins.call", "params": params}));
        let reply = match sent {
            Ok(()) => rx.recv_timeout(Duration::from_secs(12)).unwrap_or_else(|_| Err("нет ответа".into())),
            Err(e) => Err(e.to_string()),
        };
        self.waiting.lock().unwrap().remove(&id);
        let mut reply = reply?;
        if reply["ok"] == true {
            Ok(reply["result"].take())
        } else {
            Err(reply["error"].as_str().unwrap_or("нет ответа").to_owned())
        }
    }
}
