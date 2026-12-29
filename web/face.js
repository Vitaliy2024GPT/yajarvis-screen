// Образ Джарвиса. Заменяемая часть: другому лицу достаточно этого же договора.
//   createFace(место) → { set(состояние), start(), stop() }
//   состояния: "listening" слушает, "thinking" думает, "speaking" говорит
// start и stop вызываются, когда образ показан и спрятан: спрятанный не должен тратить силы планшета.
// Этот образ — клубок светящихся нитей. Обычный 2D-холст: одинаков на любом планшете.

const LOOKS = {
  //  core, halo — цвет нитей и ореола; spin — вращение; wave — волны; size — размер; twist — закрутка
  listening: { core: [150, 226, 255], halo: [22, 104, 226], spin: 0.16, wave: 0.55, size: 0.60, twist: 0.0 },
  thinking: { core: [214, 178, 255], halo: [104, 44, 226], spin: 1.15, wave: 0.25, size: 0.46, twist: 2.3 },
  speaking: { core: [255, 219, 160], halo: [240, 96, 26], spin: 0.30, wave: 0.80, size: 0.62, twist: 0.0 },
};
const THREADS = 34, POINTS = 84;
const { sin, cos, exp, max, min, PI, random } = Math;

export function createFace(place) {
  const canvas = document.createElement("canvas");
  place.replaceChildren(canvas);
  const g = canvas.getContext("2d");
  let half = 400, slow = 0;
  canvas.width = canvas.height = half * 2;
  const now = structuredClone(LOOKS.listening);
  let look = LOOKS.listening, talking = false;
  let frame = 0, last = 0, turn = random() * 6, voice = 0;
  const paint = (c, a) => `rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${a})`;

  function glow(radius, stops) {
    const light = g.createRadialGradient(half, half, 0, half, half, radius);
    for (const [at, color] of stops) light.addColorStop(at, color);
    g.fillStyle = light;
    g.fillRect(0, 0, half * 2, half * 2);
  }

  function draw(ms) {
    frame = requestAnimationFrame(draw);
    if (ms - last < 30) return; // около 30 кадров в секунду
    const step = min(0.1, (ms - last) / 1000), t = ms / 1000, ease = 1 - exp(-step * 3.6);
    // Не успеваем рисовать — один раз переходим на картинку поменьше.
    slow = ms - last > 60 ? slow + 1 : 0;
    if (slow > 15 && half > 250) canvas.width = canvas.height = (half = 250) * 2;
    last = ms;
    const pen = half / 400;
    for (const key in now) {
      if (key === "core" || key === "halo") for (const i of [0, 1, 2]) now[key][i] += (look[key][i] - now[key][i]) * ease;
      else now[key] += (look[key] - now[key]) * ease;
    }
    turn += step * now.spin;
    // Громкость голоса плагину недоступна: рисуем ритм, похожий на речь.
    const speech = talking ? max(0, 0.42 + 0.4 * sin(t * 6.9) * sin(t * 2.3) + 0.26 * sin(t * 12.1 + sin(t * 3.1))) : 0;
    voice += (speech - voice) * (1 - exp(-step * 13));

    const radius = half * now.size * (1 + 0.025 * sin(t * 1.2) + voice * 0.07);
    g.globalCompositeOperation = "source-over";
    g.fillStyle = "#000";
    g.fillRect(0, 0, half * 2, half * 2);
    g.globalCompositeOperation = "lighter";
    glow(half, [[0, paint(now.halo, 0.42 + voice * 0.2)], [now.size * 0.9, paint(now.halo, 0.2 + voice * 0.12)], [1, paint(now.halo, 0)]]);
    glow(radius * 0.62, [[0, paint(now.core, 0.5 + voice * 0.3)], [0.4, paint(now.core, 0.13 + voice * 0.12)], [1, paint(now.core, 0)]]);

    for (let k = 0; k < THREADS; k++) {
      const share = k / THREADS, way = PI * share + turn, cw = cos(way), sw = sin(way);
      // У каждой нити свой наклон: без этого они сходятся в двух точках, и выходит клетка, а не клубок.
      const tilt = 0.5 + 0.25 * sin(t * 0.21) + 0.75 * sin(share * 2 * PI + t * 0.17), cx = cos(tilt), sx = sin(tilt);
      g.beginPath();
      for (let i = 0; i <= POINTS; i++) {
        const a = (i / POINTS) * 2 * PI;
        const r = radius * (1 + now.wave * 0.17 * sin(3 * a + t * 1.1 + k * 0.37) * sin(2 * a - t * 0.7 + k * 0.19)
          + voice * 0.13 * sin(5 * a - t * 5.2 + k * 0.52));
        // Кольцо на шаре: поворот вокруг оси, наклон, закрутка по глубине.
        const x = cos(a) * cw, z0 = -cos(a) * sw, y0 = sin(a);
        const y = y0 * cx - z0 * sx, z = y0 * sx + z0 * cx;
        const b = now.twist * z * (0.8 + 0.2 * sin(t * 0.9));
        g.lineTo(half + r * (x * cos(b) - y * sin(b)), half + r * (x * sin(b) + y * cos(b)));
      }
      const shine = 0.5 + 0.5 * sin(share * 2 * PI * 2 + t * 0.8);
      if (k % 5 === 0) { g.fillStyle = paint(now.halo, 0.05); g.fill(); }
      g.strokeStyle = paint(shine > 0.45 ? now.core : now.halo, 0.16 + 0.34 * shine + voice * 0.14);
      g.lineWidth = (1 + 1.7 * shine) * pen;
      g.stroke();
    }

    // Говорит — от шара расходятся кольца.
    if (voice > 0.04) for (let k = 0; k < 3; k++) {
      const part = (t * 0.55 + k / 3) % 1;
      g.beginPath();
      g.arc(half, half, radius + (half * 0.98 - radius) * part, 0, 2 * PI);
      g.strokeStyle = paint(now.halo, (1 - part) * 0.5 * voice);
      g.lineWidth = 2.5 * pen;
      g.stroke();
    }
  }

  return {
    set(state) { look = LOOKS[state] ?? LOOKS.listening; talking = state === "speaking"; },
    start() { cancelAnimationFrame(frame); slow = 0; frame = requestAnimationFrame(draw); },
    stop() { cancelAnimationFrame(frame); },
  };
}
