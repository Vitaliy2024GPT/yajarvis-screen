//! Страница для планшета. Адрес содержит код: без него сосед по домашней сети не прочтёт разговор.

use crate::{core::Core, feeds, world::World};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

const FILES: [(&str, &str); 9] = [
    ("index.html", "text/html; charset=utf-8"),
    ("screen.css", "text/css; charset=utf-8"),
    ("awake.webm", "video/webm"),
    ("screen.js", "text/javascript; charset=utf-8"),
    ("live.js", "text/javascript; charset=utf-8"),
    ("face.js", "text/javascript; charset=utf-8"),
    ("video.js", "text/javascript; charset=utf-8"),
    ("card.js", "text/javascript; charset=utf-8"),
    ("picker.js", "text/javascript; charset=utf-8"),
];
/// Обложку планшет берёт там, где она лежит: в интернете или на домашнем диске.
const GUARD: &str = "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    connect-src 'self'; img-src 'self' data: http: https:; media-src blob:; frame-src https://www.youtube.com; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
    X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\n";
const MAX_LINKS: usize = 16;
const BEAT: Duration = Duration::from_secs(12);

static LINKS: AtomicUsize = AtomicUsize::new(0);

/// Код в адресе: придуман один раз, лежит в данных плагина и переживает обновления.
fn code() -> &'static str {
    static CODE: OnceLock<String> = OnceLock::new();
    CODE.get_or_init(|| {
        let fine = |s: &String| s.len() == 6 && s.bytes().all(|b| b.is_ascii_alphanumeric());
        if let Some(old) = std::fs::read_to_string("code").ok().filter(fine) {
            return old;
        }
        // Без похожих друг на друга знаков: адрес набирают руками. Ровно 32, чтобы все были равновероятны.
        const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
        let mut dice = [0; 6];
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut dice)).expect("нет случайных чисел");
        let new: String = dice.iter().map(|b| LETTERS[usize::from(b % 32)] as char).collect();
        if let Err(e) = std::fs::write("code", &new) {
            eprintln!("экран: код адреса не сохранился: {e}");
        }
        new
    })
}

pub fn address(port: u16) -> String {
    // Ничего не отправляет: система только выбирает, с какого адреса пошёл бы пакет.
    let ip = UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.0.2.1:9").and_then(|()| s.local_addr()))
        .map_or(IpAddr::V4(Ipv4Addr::LOCALHOST), |a| a.ip());
    format!("http://{ip}:{port}/{}", code())
}

pub fn start(world: Arc<World>, core: Arc<Core>) {
    code();
    feeds::spawn("web", move || {
        loop {
            let port = world.read().port;
            match TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)) {
                Ok(listener) => {
                    world.read().trouble = None;
                    listen(&listener, port, &world, &core);
                }
                Err(e) => {
                    world.read().trouble = Some(format!("порт {port} занят ({e})"));
                    let from = Instant::now();
                    drop(world.wait(|s| {
                        let left = Duration::from_secs(10).saturating_sub(from.elapsed());
                        Some(left).filter(|d| s.port == port && !d.is_zero())
                    }));
                }
            }
        }
    });
}

/// Порт в настройках сменили: будим слушателя, чтобы он это заметил.
pub fn rebind(world: &World) {
    static LAST: AtomicUsize = AtomicUsize::new(crate::world::PORT as usize);
    let port = world.read().port;
    let last = LAST.swap(port.into(), Ordering::Relaxed);
    if last != usize::from(port) {
        let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], last as u16)), Duration::from_secs(1));
    }
}

fn listen(listener: &TcpListener, port: u16, world: &Arc<World>, core: &Arc<Core>) {
    for link in listener.incoming() {
        if world.read().port != port {
            return;
        }
        let Ok(link) = link else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        if !link.peer_addr().is_ok_and(|a| home(a.ip())) || LINKS.load(Ordering::Relaxed) >= MAX_LINKS {
            continue;
        }
        LINKS.fetch_add(1, Ordering::Relaxed);
        let (world, core) = (world.clone(), core.clone());
        feeds::spawn("page", move || {
            let _ = serve(link, &world, &core);
            LINKS.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

/// Только домашняя сеть, как и сама панель колонки.
fn home(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v) if v.is_loopback() || v.is_private() || v.is_link_local())
}

fn serve(mut link: TcpStream, world: &World, core: &Core) -> std::io::Result<()> {
    link.set_read_timeout(Some(Duration::from_secs(8)))?;
    link.set_write_timeout(Some(Duration::from_secs(8)))?;
    link.set_nodelay(true)?;
    let mut input = BufReader::new(link.try_clone()?.take(16 << 10));
    let mut first = String::new();
    input.read_line(&mut first)?;
    let mut size = 0;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? <= 2 {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            size = value.trim().parse().unwrap_or(0);
        }
    }
    let mut words = first.split(' ');
    let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let path = path.split('?').next().unwrap_or("");
    let Some(rest) = path.strip_prefix('/').and_then(|p| p.strip_prefix(code())) else {
        let text = "Точный адрес экрана показывает панель колонки: Плагины, «Экран Джарвиса».";
        return reply(&mut link, "404 Not Found", "text/plain; charset=utf-8", text.as_bytes());
    };
    match (method, rest) {
        ("GET", "") => {
            let to = format!("HTTP/1.1 301 Moved Permanently\r\nLocation: /{}/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", code());
            link.write_all(to.as_bytes())
        }
        ("GET", "/events") => events(&mut link, world),
        ("POST", "/do") => {
            let mut body = vec![0; size.min(1024)];
            input.read_exact(&mut body)?;
            let order = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let answer = feeds::command(world, core, &order).to_string();
            reply(&mut link, "200 OK", "application/json", answer.as_bytes())
        }
        ("GET", file) => {
            let file = if file == "/" { "index.html" } else { file.trim_start_matches('/') };
            let found = FILES.iter().find(|(name, _)| *name == file).and_then(|(name, kind)| Some((std::fs::read(folder()?.join(name)).ok()?, kind)));
            match found {
                Some((body, kind)) => reply(&mut link, "200 OK", kind, &body),
                None => reply(&mut link, "404 Not Found", "text/plain", b""),
            }
        }
        _ => reply(&mut link, "405 Method Not Allowed", "text/plain", b""),
    }
}

/// Версия пакета, её подставляет build.sh. Страница на планшете открыта сутками: увидев другую, обновляется сама.
pub const VERSION: &str = env!("SCREEN_VERSION");

/// Файлы страницы лежат в пакете рядом с программой: другое лицо ставится заменой face.js.
fn folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("web"))
}

fn reply(link: &mut TcpStream, code: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!("HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{GUARD}Connection: close\r\n\r\n", body.len());
    link.write_all(head.as_bytes())?;
    link.write_all(body)
}

/// Поток состояний: при каждой перемене — всё целиком, в тишине — «жив» раз в 12 с.
fn events(link: &mut TcpStream, world: &World) -> std::io::Result<()> {
    link.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n{GUARD}Connection: close\r\n\r\n").as_bytes())?;
    struct Page<'a>(&'a World);
    impl Drop for Page<'_> {
        fn drop(&mut self) {
            // Ролик шёл на странице: закрылась она — нет и его.
            self.0.change(|s| {
                s.pages -= 1;
                if s.pages == 0 {
                    s.card.cards = Value::Null;
                    s.card.on = false;
                    s.video.state = "";
                    s.video.list = false;
                }
            });
        }
    }
    world.seen(1);
    let _page = Page(world);
    let mut version = None;
    loop {
        let from = Instant::now();
        let state = world.wait(|s| {
            let left = BEAT.saturating_sub(from.elapsed());
            Some(left).filter(|d| version == Some(s.version) && !d.is_zero())
        });
        let frame = if version == Some(state.version) { json!({"beat": true}) } else { state.page() };
        version = Some(state.version);
        drop(state);
        link.write_all(format!("data: {frame}\n\n").as_bytes())?;
    }
}
