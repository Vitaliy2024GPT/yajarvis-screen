// Пока говорят с Джарвисом, ролик стоит: голоса из него мешают расслышать человека. Договорили — идёт дальше.
// Ролик YouTube: обычный встроенный проигрыватель во весь экран. Разговариваем с ним его же сообщениями, чужих скриптов не грузим.
const HOST = "https://www.youtube.com";
const QUIET = 15; // громкость ролика, пока говорят с Джарвисом

export function createVideo(box, report) {
  const tap = box.querySelector("button[data-video=tap]");
  let frame = null, shown = null, n = 0, state = "", volume = 100, talking = false, held = false, kept = false, hello = 0, stuck = 0, at = 0, long = Infinity;

  const tell = (func, ...args) => frame?.contentWindow?.postMessage(JSON.stringify({ event: "command", func, args }), HOST);
  const loud = () => tell("setVolume", talking ? Math.min(QUIET, volume) : volume);

  function set(next, code) {
    const same = next === state && code === undefined;
    state = next;
    if (next !== "paused") kept = false;
    box.hidden = !next;
    tap.hidden = next !== "touch";
    document.body.classList.toggle("video", !!next);
    if (!same) report({ do: "video", n, state: next || "closed", volume, ...shown, ...(code === undefined ? {} : { code }) });
  }

  function stop() {
    clearInterval(hello);
    clearTimeout(stuck);
    frame?.remove();
    frame = null;
  }
  function close(code) { held = false; stop(); set("", code); }

  function open(id, title) {
    stop();
    // Название сообщаем, только если ролик выбрали здесь, пальцем: иначе колонка его и так знает.
    shown = title ? { id, title: title.slice(0, 150) } : { id };
    state = "";
    held = kept = false;
    at = 0;
    long = Infinity;
    box.hidden = false;
    document.body.classList.add("video");
    const mine = frame = document.createElement("iframe");
    frame.allow = "autoplay; encrypted-media; picture-in-picture";
    // Свой адрес YouTube получает без пути: код страницы остаётся дома. Совсем без адреса он ролик не показывает.
    frame.referrerPolicy = "strict-origin-when-cross-origin";
    const args = new URLSearchParams({ autoplay: 1, playsinline: 1, enablejsapi: 1, rel: 0, fs: 0, iv_load_policy: 3, hl: "ru", origin: location.origin });
    frame.src = `${HOST}/embed/${id}?${args}`;
    box.prepend(frame);
    // Проигрыватель начинает отвечать, только когда с ним поздороваются, а готов он не сразу.
    hello = setInterval(() => mine.contentWindow?.postMessage(JSON.stringify({ event: "listening", id: 1, channel: "widget" }), HOST), 250);
    // Страницы после загрузки ещё не касались: звук браузер включит только касанием.
    stuck = setTimeout(() => { if (frame === mine && state === "") set("touch"); }, navigator.userActivation?.hasBeenActive === false ? 2500 : 7000);
  }

  addEventListener("message", (e) => {
    if (e.origin !== HOST || !frame || e.source !== frame.contentWindow) return;
    let m;
    try { m = JSON.parse(e.data); } catch { return; }
    clearInterval(hello);
    if (m.event === "onError") return close(Number(m.info) || 0);
    if (m.event === "onReady" || m.event === "initialDelivery") loud();
    const info = m.info ?? {};
    if (Number.isFinite(info.currentTime)) at = info.currentTime;
    if (info.duration > 0) long = info.duration;
    if (info.playerState === 1 && held) tell("pauseVideo"); // ролик ещё грузился, когда заговорили
    else if (info.playerState === 1) { clearTimeout(stuck); if (state !== "playing") loud(); set("playing"); }
    else if (info.playerState === 2 && state && !held) set("paused");
    else if (info.playerState === 0) close();
  });

  tap.addEventListener("click", () => { tell("unMute"); tell("playVideo"); loud(); });
  box.querySelector("button[data-video=close]").addEventListener("click", () => close());

  return {
    on: () => !!frame,
    playing: () => state === "playing",
    play: (x) => open(x.id, x.title),
    obey(order) {
      n = order.n;
      const { what, id, value } = order.ask;
      const same = () => report({ do: "video", n, state: state || "closed", volume });
      if (Number.isFinite(order.ask.volume)) volume = order.ask.volume;
      if (what === "open") return open(id);
      if (!frame) return same();
      if (what === "close") return close();
      if (what === "pause") { held = false; tell("pauseVideo"); state === "paused" ? same() : set("paused"); return; }
      if (what === "resume") { if (state === "playing") same(); else tell("playVideo"); return; }
      if (what === "volume") { volume = value; loud(); }
      if (what === "mute") tell("mute");
      if (what === "unmute") { tell("unMute"); loud(); }
      if (what === "seek") tell("seekTo", Math.max(0, Math.min(long - 1, at + value)), true); // дальше конца YouTube начинает сначала
      same();
    },
    kept: () => kept,
    talk(yes, keep) {
      if (yes === talking) return;
      talking = yes;
      if (!frame) return;
      if (yes && state === "playing") { held = true; return tell("pauseVideo"); }
      loud();
      if (yes || !held) return;
      held = false;
      if (keep) { kept = true; set("paused"); } else tell("playVideo");
    },
    stop: () => { if (frame) close(); },
  };
}
