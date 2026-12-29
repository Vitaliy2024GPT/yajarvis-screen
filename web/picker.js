// Найденные ролики картинками с номерами. Выбирают голосом («третий», «ниже», «этот») или пальцем.
export function createPicker(box, report, play) {
  const grid = box.querySelector("ol"), hint = box.querySelector("p"), title = box.querySelector("h2");
  let items = [], cursor = 0, n = 0, on = false;

  const tell = () => report({ do: "video", n, state: on ? "list" : "closed", cursor: cursor + 1 });
  const el = (tag, name, text) => { const x = document.createElement(tag); if (name) x.className = name; if (text) x.textContent = text; return x; };

  function mark(next) {
    cursor = next;
    [...grid.children].forEach((x, k) => x.classList.toggle("on", k === cursor));
    grid.children[cursor]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }
  function hide() {
    on = false;
    clearTimeout(idle);
    box.hidden = true;
    document.body.classList.remove("picking");
  }
  // Забытый список сам уступает место музыке и часам.
  let idle = 0;
  function stay() {
    clearTimeout(idle);
    if (on) idle = setTimeout(() => { hide(); tell(); }, 180000);
  }
  function show() {
    on = true;
    stay();
    box.hidden = false;
    document.body.classList.add("picking");
  }
  function lock(id) {
    const k = items.findIndex((x) => x.id === id);
    if (k < 0) return;
    items[k].locked = true;
    grid.children[k].classList.add("locked");
  }
  function draw() {
    grid.replaceChildren(...items.map((x, k) => {
      const card = el("li", x.locked ? "locked" : ""), face = el("div", "face"), img = el("img");
      img.src = `https://i.ytimg.com/vi/${x.id}/mqdefault.jpg`;
      img.alt = "";
      face.append(img, el("b", "", String(k + 1)), el("time", "", x.length ?? "эфир"), el("em", "", "Только в самом YouTube"));
      card.append(face, el("strong", "", x.title), el("span", "", x.by ?? ""));
      card.addEventListener("click", () => {
        mark(k);
        // Такой ролик YouTube показывает только у себя: касание откроет его там.
        if (x.locked) return void window.open(`https://www.youtube.com/watch?v=${x.id}`, "_blank", "noopener");
        hide();
        play(x);
      });
      return card;
    }));
  }

  grid.addEventListener("scroll", stay, { passive: true });

  return {
    on: () => on,
    stay,
    leave: () => { if (on) { hide(); tell(); } },
    hide,
    lock,
    back: () => { if (items.length) { show(); tell(); } },
    say: (text) => { hint.textContent = text || "«Джарвис, третий»"; },
    obey(order) {
      n = order.n;
      const { what, value } = order.ask;
      if (what === "list") {
        items = order.ask.items.map((x) => ({ ...x }));
        title.textContent = order.ask.title || "YouTube";
        draw();
        show();
        grid.scrollTop = 0;
        mark(Math.max(0, items.findIndex((x) => !x.locked)));
      }
      if (what === "locks") value.forEach(lock);
      if (what === "move" && on) {
        const row = getComputedStyle(grid).gridTemplateColumns.split(" ").length;
        const end = items.length - 1, line = Math.floor(cursor / row), below = line < Math.floor(end / row);
        mark({
          right: Math.min(end, cursor + 1), left: Math.max(0, cursor - 1),
          up: line ? cursor - row : cursor, down: below ? Math.min(end, cursor + row) : cursor,
        }[value]);
      }
      if (what === "close") hide();
      stay();
      tell();
    },
  };
}
