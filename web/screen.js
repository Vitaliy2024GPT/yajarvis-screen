// Три сцены: музыка, разговор, часы. Данные приходят готовыми, здесь только показ и касания.
import { createFace } from "./face.js";
import { createVideo } from "./video.js";
import { createPicker } from "./picker.js";
import { createCard } from "./card.js";

const $ = (s, root = document) => root.querySelector(s);
const all = (s, root = document) => [...root.querySelectorAll(s)];
const time = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;

// Источники песен: имя для цвета, как узнать, рисунок 48x48.
const MARKS = [
  ["disk", /диск/i, "M24 3L2.500 22.500a1.800 1.800 0 0 0 1.200 3.100H8V42a3 3 0 0 0 3 3h26a3 3 0 0 0 3-3V25.600h4.300a1.800 1.800 0 0 0 1.200-3.100zM24 20.500a9.500 9.500 0 1 1 0 19 9.500 9.500 0 0 1 0-19zM24 26.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z"],
];

export function start(feed) {
  const face = createFace($("#face"));
  const video = createVideo($("#video"), (what) => {
    feed.send(what);
    say();
    // Ролик выбрали пальцем, а YouTube показывает его только у себя: возвращаем список.
    if (what.code !== undefined && what.title) { picker.lock(what.id); picker.back(); }
  });
  const picker = createPicker($("#picker"), (what) => feed.send(what), (x) => video.play(x));
  const card = createCard($("#card"), () => feed.send({ do: "uncard" }));
  $("#picker [data-picker=close]").addEventListener("click", () => { picker.hide(); feed.send({ do: "video", n: watched ?? 0, state: "closed" }); });
  const PHASES = { listening: "Слушаю", thinking: "Думаю", speaking: "Отвечаю" };
  // Строка под роликом: что слышит и отвечает Джарвис, а после «стоп» — как продолжить.
  function say() {
    const { talk } = state;
    const still = talk.phase === "idle" && video.kept();
    document.body.classList.toggle("kept", still);
    picker.say(talk.phase === "idle" ? "" : talk.answer || talk.user || PHASES[talk.phase]);
    card.say(talk.phase, talk.answer || PHASES[talk.phase]);
    text($("#say span"), still ? "Пауза. Скажите «продолжи» или коснитесь ролика" : talk.answer || talk.user || (PHASES[talk.phase] ?? ""));
  }
  let state = { talk: { phase: "idle", user: "", answer: "" }, music: null };
  let got = 0; // когда пришло состояние: от него считаем время песни
  let holdTill = 0; // разговор кончился, но ответ ещё можно дочитать
  let volumeTouched = 0;
  let hush = 0; // с каких пор музыка молчит
  let scene = "";
  let brightTill = Date.now() + 5000; // до этого времени экран яркий

  const playing = () => state.music?.playing === true;
  const audible = () => playing() || state.music?.paused === true;
  const position = () => {
    const m = state.music;
    const now = (m.pos ?? 0) + (playing() ? (performance.now() - got) / 1000 : 0);
    return m.dur > 0 ? Math.min(now, m.dur) : now;
  };

  // Пауза больше десяти минут — музыку уже не слушают, показываем часы.
  let pausedAt = 0;
  let plain = false; // попросили обложку: до конца этого разговора показываем её, а не образ
  function pick() {
    const now = Date.now();
    pausedAt = state.music?.paused ? pausedAt || now : 0;
    const heard = playing() || (pausedAt && now - pausedAt < 600000);
    if ((state.talk.phase !== "idle" || now < holdTill) && !(plain && heard)) return "talk";
    return heard ? "music" : "quiet";
  }

  // Ярко, пока играет музыка или идёт разговор. Без касаний планшет через минуту сам гасит подсветку почти до нуля,
  // но не делает этого, пока на странице идёт видео. В покое видео стоит, и планшет приглушается сам.
  // Запас нужен, чтобы экран не мигал между песнями.
  const lamp = $("#lamp");
  fetch("awake.webm").then((r) => r.blob()).then((b) => { lamp.src = URL.createObjectURL(b); light(); }).catch(() => {});
  const awake = (ms) => { brightTill = Math.max(brightTill, Date.now() + ms); };
  function light() {
    if (playing() || scene === "talk" || video.playing() || picker.on() || card.on()) awake(15000);
    const bright = Date.now() <= brightTill;
    if (bright && lamp.paused && lamp.src) lamp.play().catch(() => {});
    if (!bright && !lamp.paused) lamp.pause();
  }

  function stage() {
    const next = pick();
    if (next !== scene) {
      scene = next;
      document.body.dataset.scene = next;
      next === "talk" ? face.start() : face.stop();
    }
    light();
  }

  function text(el, value) {
    if (el.textContent !== value) el.textContent = value;
  }

  // Фон в цветах обложки: размыть один раз на крошечном холсте и растянуть, планшету это ничего не стоит.
  function wash(canvas, picture) {
    const { width: w, height: h } = canvas, g = canvas.getContext("2d");
    g.filter = "blur(9px) saturate(1.35)";
    g.drawImage(picture, -w * 0.15, -w * 0.15 - (w - h) / 2, w * 1.3, w * 1.3);
  }

  function art(url) {
    const cover = $("#cover");
    if (cover.dataset.url === url) return;
    cover.dataset.url = url;
    document.body.classList.toggle("bare", !url);
    const [a, b] = all("#backdrop canvas");
    const [front, back] = a.classList.contains("on") ? [a, b] : [b, a];
    if (!url) {
      for (const img of [cover, $("#strip img")]) img.removeAttribute("src");
      for (const canvas of [a, b]) canvas.classList.remove("on");
      return;
    }
    // Сначала загрузить, потом показать: без мигания пустым квадратом.
    // Во весь экран 640 точек мало: у TIDAL та же обложка есть вдвое крупнее. Нет — берём ту, что дали.
    const ready = new Image();
    let large = url.includes("//resources.tidal.com/") && url.replace("/640x640.jpg", "/1280x1280.jpg");
    ready.onload = () => {
      if (cover.dataset.url !== url) return;
      cover.src = $("#strip img").src = ready.src;
      wash(back, ready);
      back.classList.add("on");
      front.classList.remove("on");
    };
    ready.onerror = () => {
      if (cover.dataset.url !== url) return;
      if (large) { large = ""; ready.src = url; return; }
      cover.dataset.url = "-";
      art("");
    };
    ready.src = large || url;
  }

  function show(next) {
    const was = state.talk;
    state = next;
    got = performance.now();
    const { talk, music } = state;
    if (talk.phase !== "idle" && was.phase === "idle") plain = false;
    obey(state.show);

    if (talk.phase === "idle" && was.phase !== "idle")
      holdTill = talk.answer ? Date.now() + Math.min(4000 + talk.answer.length * 45, 14000) : Date.now() + 900;
    if (talk.phase !== "idle") { holdTill = 0; face.set(talk.phase); }
    watch(state.video);
    video.talk(talk.phase !== "idle", state.video?.keep);
    say();
    // После say: начало разговора убирает прежнюю карточку, а не новую. Под дашбордом её не видно, поэтому он закрывается.
    if (card.obey(state.card, !!panel) && panel) { shut(); feed.send({ do: "back" }); }
    document.body.dataset.phase = talk.phase;
    text($("#user"), talk.user);
    const box = $("#answer");
    text($("p", box), talk.answer);
    box.classList.toggle("deep", box.scrollHeight > box.clientHeight + 4);
    box.scrollTo({ top: talk.answer ? box.scrollHeight : 0, behavior: "smooth" });
    // Пока ответа нет, словом говорим то же, что цветом образа.
    text($("#hint"), talk.answer ? "" : { listening: "Слушаю", thinking: "Думаю" }[talk.phase] ?? "");
    document.body.classList.toggle("wordless", !talk.words && !talk.user && !talk.answer);

    // Включили музыку, пока выбирали ролик: список больше не нужен. Просвет между песнями не в счёт.
    if (!playing()) hush ||= Date.now();
    else { if (hush && Date.now() - hush > 5000) picker.leave(); hush = 0; }
    if (talk.phase !== "idle") picker.stay();
    document.body.classList.toggle("playing", playing());
    document.body.classList.toggle("audible", audible());
    if (audible()) {
      text($("#title"), music.title || "Без названия");
      text($("#artist"), music.artist ?? "");
      // Откуда песня и какой у неё звук. Плагин WiiM постарше об этом не говорит: тогда пусто.
      origin(music.source ?? "");
      text($("#sound"), music.sound ?? "");
      text($("#from small"), music.numbers ?? "");
      text($("#strip b"), music.title || "Без названия");
      text($("#strip span"), music.artist ?? "");
      $("#title").classList.toggle("long", (music.title ?? "").length > 22);
      art(music.cover ?? "");
      const list = (music.next ?? []).slice(0, 3);
      const key = JSON.stringify(list);
      const ol = $("#next ol");
      if (ol.dataset.key !== key) {
        ol.dataset.key = key;
        ol.replaceChildren(...list.map((t) => {
          const li = document.createElement("li"), by = document.createElement("span");
          by.textContent = t.artist ?? "";
          li.append(t.title ?? "", by);
          return li;
        }));
        $("#next").hidden = !list.length;
      }
      const known = Number.isFinite(music.volume);
      $("#volume").hidden = !known;
      if (known && Date.now() - volumeTouched > 2500) volume(music.volume);
    }
    progress();
    stage();
  }

  // Значок в нижнем углу: по цвету источник видно издалека.
  function origin(name) {
    const badge = $("#from");
    if (badge.dataset.name === name) return;
    badge.dataset.name = name;
    badge.hidden = !name;
    const [kind, , path] = MARKS.find(([, like]) => like.test(name)) ?? ["", , ""];
    badge.dataset.kind = kind;
    $("path", badge).setAttribute("d", path);
    text($("b", badge), name);
  }

  function volume(n) {
    const input = $("#volume input");
    input.value = n;
    input.style.setProperty("--at", `${n}%`);
    text($("#volume output"), String(n));
  }

  function progress() {
    if (!audible()) return;
    const { dur } = state.music, at = position(), known = dur > 0;
    document.body.classList.toggle("timeless", !known);
    if (!known) return;
    const part = `scaleX(${at / dur})`;
    $("#bar i").style.transform = $("#strip > i").style.transform = part;
    const [a, b] = all("#times span");
    text(a, time(at));
    text(b, "−" + time(Math.max(0, dur - at)));
  }

  function clock() {
    const now = new Date();
    const hm = now.toLocaleTimeString("ru", { hour: "2-digit", minute: "2-digit" });
    text($("#clock"), hm);
    text($("#corner"), hm);
    text($("#date"), now.toLocaleDateString("ru", { weekday: "long", day: "numeric", month: "long" }));
  }

  // Просьбы о ролике. Те, что были до открытия страницы, не повторяем; погашенная страница ролик не включает.
  let watched;
  function watch(order) {
    if (!order || order.n === watched) return;
    const old = watched === undefined;
    watched = order.n;
    if (old || document.hidden || !order.ask) return;
    if (["list", "move", "locks"].includes(order.ask.what)) { if (order.ask.what === "list") video.stop(); return picker.obey(order); }
    if (order.ask.what === "close" && picker.on()) return picker.obey(order);
    if (order.ask.what === "open") picker.hide();
    video.obey(order);
  }

  // «Покажи панель»: панель колонки открывается второй вкладкой, а закрывает её эта страница. Без касания браузер может
  // не дать открыть вкладку, тогда показываем кнопку. Просьбы, пришедшие до открытия страницы, не повторяем.
  let panel = null, asked;
  const door = $("#open");
  // Другая вкладка выводит страницу из полного экрана, а вернуть его браузер даёт только касанием: хватит любого.
  let wide = sessionStorage.getItem("wide") === "1";
  sessionStorage.removeItem("wide");
  // Chrome изредка входит в полный экран не до конца: сверху остаётся светлая полоса, а странице достаётся меньше места.
  // Новый вход её убирает, но разрешён он тоже только по касанию.
  const striped = () => document.fullscreenElement === document.documentElement && screen.height - innerHeight > 8;
  // Скрытую вкладку Chrome на Android усыпляет ровно через минуту, и закрыть дашборд уже некому. Вкладку со звуком не трогает:
  // пока дашборд открыт, играем то, чего не слышно (30 Гц, -60 дБ). RTCPeerConnection не спасает, проверено.
  let hum;
  function stay(on) {
    hum?.close().catch(() => {});
    hum = null;
    if (!on || !window.AudioContext) return;
    hum = new AudioContext();
    const tone = hum.createOscillator(), level = hum.createGain();
    tone.frequency.value = 30;
    level.gain.value = 0.001;
    tone.connect(level).connect(hum.destination);
    tone.start();
    hum.resume().catch(() => {});
  }
  function open() {
    panel?.close();
    wide ||= !!document.fullscreenElement;
    // Имя каждый раз новое: в уже открытую вкладку с тем же именем браузер не переключает.
    panel = window.open(door.dataset.url, `jarvis-panel-${Date.now()}`);
    door.hidden = !!panel;
    stay(!!panel);
    return panel ? "done" : "blocked";
  }
  function shut() {
    panel?.close();
    panel = null;
    stay(false);
  }
  // На экране всегда последнее, о чём попросили: дашборд, карточка здоровья, ролик или обложка. Прежнее убираем.
  function obey(order) {
    if (!order || order.id === asked) return;
    const old = asked === undefined;
    asked = order.id;
    if (old) return;
    let how = "done";
    if (order.what === "screen") {
      door.hidden = true;
      shut();
      card.hide();
      if (picker.on()) { picker.hide(); feed.send({ do: "video", n: watched ?? 0, state: "closed" }); }
      video.stop();
      plain = true;
      holdTill = 0;
    } else {
      card.hide();
      door.dataset.url = `http://${location.hostname}:${order.port}/${order.what === "plugins" ? "plugins" : ""}`;
      how = open();
      if (how === "blocked") { awake(60000); setTimeout(() => { door.hidden = true; }, 60000); }
    }
    feed.send({ do: "shown", id: order.id, how });
  }
  document.addEventListener("visibilitychange", () => {
    if (document.hidden || !panel) return;
    // Вернулись сами. Панель, если её не закрыли, остаётся вкладкой.
    if (panel.closed) panel = null;
    stay(false);
    feed.send({ do: "back" });
  });

  function send(order) {
    const m = state.music;
    if (order === "toggle") {
      order = playing() ? "pause" : "resume";
      // Кнопка отвечает сразу, а не через секунду; ошибётся — поправит следующее состояние.
      show({ ...state, music: { ...m, pos: position(), playing: !playing(), paused: playing() } });
    }
    feed.send({ do: order });
  }

  document.addEventListener("pointerdown", () => { awake(20000); light(); });
  document.addEventListener("click", (e) => {
    if (e.target.closest("[data-video=close], [data-picker=close], .locked")) return;
    if (wide && !e.target.closest("#open, #full")) document.documentElement.requestFullscreen?.().catch(() => {});
    else if (striped() && !e.target.closest("#open")) document.exitFullscreen().then(() => document.documentElement.requestFullscreen()).catch(() => {});
    if (!e.target.closest("#open")) wide = false;
    const button = e.target.closest("[data-do]");
    if (button) return send(button.dataset.do);
    if (e.target.closest("#open")) { if (open() === "done") feed.send({ do: "shown", id: asked, how: "done" }); return; }
    if (e.target.closest("#card")) return card.hide();
    if (e.target.closest("#full")) return document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen?.();
    // Касание мимо кнопок убирает дочитанный ответ.
    if (scene === "talk" && state.talk.phase === "idle") { holdTill = 0; stage(); }
  });
  let later;
  $("#volume input").addEventListener("input", (e) => {
    const value = Number(e.target.value);
    volumeTouched = Date.now();
    volume(value);
    clearTimeout(later);
    later = setTimeout(() => feed.send({ do: "volume", value }), 180);
  });

  clock();
  stage();
  setInterval(() => { clock(); progress(); stage(); }, 500);
  feed.subscribe(show, (lost) => {
    document.body.classList.toggle("lost", lost);
    // Без связи не знаем, что играет: лучше часы, чем вчерашняя песня.
    if (lost) { holdTill = 0; card.hide(); show({ talk: { phase: "idle", user: "", answer: "" }, music: null }); }
  });
}
