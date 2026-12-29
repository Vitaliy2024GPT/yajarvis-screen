// Связь с колонкой. Обрыв, сон планшета и перезагрузка колонки чинятся сами.
import { start } from "./screen.js";

const post = (order) =>
  fetch("do", { method: "POST", body: JSON.stringify(order) }).then((r) => r.json()).catch(() => ({ ok: false }));

start({
  send: post,
  subscribe(show, lost) {
    let source, heard = 0, version;
    const open = () => {
      source?.close();
      heard = Date.now();
      source = new EventSource("events");
      source.onmessage = (e) => {
        heard = Date.now();
        lost(false);
        const state = JSON.parse(e.data);
        if (state.beat) return;
        // Плагин обновили, а страница прежняя.
        if (version && state.version && state.version !== version) {
          if (document.fullscreenElement) sessionStorage.setItem("wide", "1");
          return location.reload();
        }
        version = state.version || version;
        show(state);
      };
    };
    open();
    // Колонка подаёт голос раз в 12 с. Экран погас и зажёгся — соединение могло умереть незаметно.
    setInterval(() => {
      if (Date.now() - heard > 30000) { lost(true); open(); }
    }, 5000);
    setInterval(() => document.hidden || post({ do: "here" }), 20000);
    document.addEventListener("visibilitychange", () => document.hidden || open());
  },
});
