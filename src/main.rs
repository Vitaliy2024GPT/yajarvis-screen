//! «Экран Джарвиса»: колонка сама отдаёт страницу планшету и шлёт ей, что играет и что говорят.
//! Рисует всё планшет. Пока страница нигде не открыта, плагин ничего ни у кого не спрашивает.

mod core;
mod feeds;
mod panel;
mod video;
mod web;
mod world;

use serde_json::{Value, json};
use std::sync::Arc;
use world::World;

fn main() {
    let world = Arc::new(World::new());
    let core = Arc::new(core::Core::default());
    let (w, c) = (world.clone(), core.clone());
    let end = core.serve(move |method, params| {
        match method {
            "init" => {
                w.configure(&params["settings"]);
                feeds::start(w.clone(), c.clone());
                web::start(w.clone(), c.clone());
                Ok(json!({"api": core::API, "tools": panel::tools()}))
            }
            "configure" => {
                w.configure(&params);
                web::rebind(&w);
                Ok(Value::Null)
            }
            "event" => {
                w.dialog(&params);
                Ok(Value::Null)
            }
            "command" => Ok(panel::command(&w, params.as_str().unwrap_or(""))),
            "tool" if params["name"] == "screen_show" && params["arguments"]["what"] == "video" => Ok(video::tool(&w, &params["arguments"])),
            "tool" if params["name"] == "screen_show" && params["arguments"]["what"] == "card" => Ok(panel::card(&w, &params["arguments"])),
            "tool" if params["name"] == "screen_show" => Ok(json!(panel::tool(&w, &params["arguments"]))),
            "panel.action" => Ok(json!({"message": feeds::report(&w, &c)})),
            _ => Ok(Value::Null),
        }
    });
    if let Err(e) = end {
        eprintln!("экран: связь с Джарвисом закончилась: {e}");
    }
}
