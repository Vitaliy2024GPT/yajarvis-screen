// Карточка с цифрами: крупное число, цель кольцом, остальное строками, неделя столбиками. Присылает её другой плагин.
//   { title, sub, big, unit, part: 0…1 или null, note, facts: [{ label, value }], bars: [{ label, value }], line: цель }
const SVG = "http://www.w3.org/2000/svg";
const AFTER = 15000; // столько карточка видна после конца разговора

export function createCard(box, gone = () => {}) {
  const place = box.querySelector("div"), line = box.querySelector("span");
  let seen, on = false, timer = 0, phase = "idle";

  const el = (tag, name, text) => { const x = document.createElement(tag); if (name) x.className = name; if (text) x.textContent = text; return x; };
  const svg = (tag, set) => { const x = document.createElementNS(SVG, tag); for (const k in set) x.setAttribute(k, set[k]); return x; };

  function hide() {
    if (on) gone();
    on = false;
    clearTimeout(timer);
    box.hidden = true;
    document.body.classList.remove("carded");
  }
  function wait() {
    clearTimeout(timer);
    if (on && phase === "idle") timer = setTimeout(hide, AFTER);
  }

  function ring(c) {
    const face = el("div", "ring");
    if (c.part !== null && c.part !== undefined) {
      const around = 2 * Math.PI * 46;
      const picture = svg("svg", { viewBox: "0 0 100 100" });
      picture.append(svg("circle", { cx: 50, cy: 50, r: 46 }));
      if (c.part > 0) picture.append(svg("circle", { cx: 50, cy: 50, r: 46, class: "done", "stroke-dasharray": `${around * c.part} ${around}` }));
      face.append(picture);
    }
    const middle = el("p");
    middle.append(el("b", c.big.length > 6 ? "small" : "", c.big), el("span", "", c.unit));
    if (c.note) middle.append(el("em", c.part >= 1 ? "won" : "", c.note));
    face.append(middle);
    return face;
  }

  function week(c) {
    const bars = c.bars ?? [], top = Math.max(1, c.line || 0, ...bars.map((b) => b.value));
    const best = bars.reduce((k, b, i) => (b.value > bars[k].value ? i : k), 0);
    const list = el("ol");
    if (c.line > 0) list.style.setProperty("--goal", c.line / top);
    bars.forEach((b, k) => {
      const li = el("li", k === bars.length - 1 ? "now" : "");
      const column = el("i");
      column.style.setProperty("--part", b.value / top);
      // Подписаны лучший день и тот, о котором спросили: остальное видно по высоте.
      if (b.value && (k === best || k === bars.length - 1)) column.append(el("u", "", b.value.toLocaleString("ru")));
      li.append(column, el("span", "", b.label));
      list.append(li);
    });
    return list;
  }

  function draw(cards) {
    place.className = cards.length > 1 ? "many" : "";
    place.replaceChildren(...cards.map((c) => {
      const x = el("article"), head = el("header");
      head.append(el("h2", "", c.title), el("span", "", c.sub));
      const facts = el("dl");
      for (const f of (c.facts ?? []).slice(0, 4)) {
        const row = el("div");
        row.append(el("dt", "", f.label), el("dd", "", f.value));
        facts.append(row);
      }
      x.append(head, ring(c), facts);
      if (c.bars?.some((b) => b.value)) x.append(week(c));
      return x;
    }));
  }

  return {
    on: () => on,
    hide,
    say(now, text) {
      // Новый разговор после показанной карточки: человеку важнее видеть, что его слушают.
      if (on && phase === "idle" && now !== "idle") hide();
      const changed = now !== phase;
      phase = now;
      line.textContent = now === "idle" ? "" : text ?? "";
      if (changed) wait();
    },
    /** Возвращает true, если карточка новая и показана. covered — страница лишь закрыта дашбордом, а не погасла. */
    obey(order, covered) {
      if (!order || order.n === seen) return false;
      const old = seen === undefined;
      seen = order.n;
      // Что показали до открытия страницы, не повторяем.
      if (old || (document.hidden && !covered) || !order.cards) return false;
      draw(order.cards);
      on = true;
      box.hidden = false;
      document.body.classList.add("carded");
      wait();
      return true;
    },
  };
}
