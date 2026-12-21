/** The hero map: one light per county, as bright as the number of residents who died there in the last Census year. */
import { counties, glow, latest, nearest, type Counties } from "./_counties";
import { $, fit, fmt, loop, reduced } from "./lib";

/** 3,101,603 deaths in the year to June 2025 is one every 10.2 seconds. */
const PACE = 10.17;

export default async function mount(root: HTMLElement) {
  const still = $<HTMLCanvasElement>(root, "canvas.still");
  const moving = $<HTMLCanvasElement>(root, "canvas.moving");
  const tip = $(root, ".tip");
  const data: Counties = await counties();
  const n = data.names.length;
  const lamp = glow(64, "rgba(255,240,214,1)", "rgba(247,190,104,.78)", "rgba(188,104,34,.2)");
  const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => latest(data, b) - latest(data, a));
  const flicker = order.slice(0, 220);
  const total = order.reduce((sum, i) => sum + latest(data, i), 0);

  let w = 0;
  let h = 0;
  let scale = 0;
  let left = 0;
  let top = 0;
  let ratio = 1;
  const at = (i: number): [number, number] => [left + data.x[i]! * scale, top + data.y[i]! * scale];
  // On a small map the counties sit closer together, so each light shrinks and dims to keep the East from burning out.
  const near = () => Math.min(1, scale / 760);
  const size = (i: number) => 0.7 + 1.2 * near() + Math.sqrt(latest(data, i)) * 0.115 * Math.min(1.25, scale / 760);

  fit(still, (cw, ch, r) => {
    [w, h, ratio] = [cw, ch, r];
    scale = Math.min(w * 0.93, (h * 0.96) / data.height);
    left = (w - scale) / 2;
    top = (h - scale * data.height) / 2;
    moving.width = still.width;
    moving.height = still.height;
    const g = still.getContext("2d")!;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.clearRect(0, 0, w, h);
    g.globalCompositeOperation = "lighter";
    for (const i of order) {
      const [x, y] = at(i);
      const s = size(i) * 2.1;
      g.globalAlpha = Math.min(0.95, 0.42 + Math.sqrt(latest(data, i)) / 110) * (0.45 + 0.55 * near());
      g.drawImage(lamp, x - s, y - s, s * 2, s * 2);
    }
  });
  root.classList.add("lit");

  const g = moving.getContext("2d")!;
  let clock = PACE * 0.72;
  let skip = false;
  const flares: { i: number; age: number }[] = [];
  loop(root, (dt, now) => {
    clock += dt;
    if (clock >= PACE) {
      clock -= PACE;
      let pick = Math.random() * total;
      flares.push({ i: order.find((i) => (pick -= latest(data, i)) <= 0) ?? order[0]!, age: 0 });
    }
    for (const f of flares) f.age += dt;
    while (flares[0] && flares[0].age > 7) flares.shift();
    // Thirty frames a second is plenty for candlelight.
    skip = !skip;
    if (skip) return;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.clearRect(0, 0, w, h);
    g.globalCompositeOperation = "lighter";
    const t = now / 1000;
    for (const i of flicker) {
      const [x, y] = at(i);
      const wave = Math.sin(t * (1.1 + (i % 7) * 0.23) + i) * Math.sin(t * (0.61 + (i % 5) * 0.17) + i * 1.7);
      const s = size(i) * (2.3 + wave * 0.5);
      g.globalAlpha = (0.16 + wave * 0.13) * near();
      g.drawImage(lamp, x - s, y - s, s * 2, s * 2);
    }
    for (const f of flares) {
      const [x, y] = at(f.i);
      const rise = Math.min(1, f.age / 0.9);
      const fade = 1 - Math.max(0, (f.age - 1.6) / 5.4);
      const s = 14 + 26 * (1 - (1 - rise) ** 3);
      g.globalAlpha = Math.max(0, rise * fade);
      g.drawImage(lamp, x - s, y - s, s * 2, s * 2);
    }
  });

  let held = -1;
  const show = (i: number) => {
    if (i === held) return;
    held = i;
    if (i < 0) {
      tip.hidden = true;
      return;
    }
    const [x, y] = at(i);
    tip.innerHTML = `<b>${data.names[i]}, ${data.states[i]}</b><span>${fmt(latest(data, i))} residents died, July 2024 to June 2025</span>`;
    tip.hidden = false;
    const half = tip.offsetWidth / 2;
    tip.style.left = `${Math.min(w - half - 4, Math.max(half + 4, x))}px`;
    tip.style.top = `${y}px`;
    tip.classList.toggle("under", y < 90);
  };
  root.addEventListener("pointermove", (event) => {
    const box = still.getBoundingClientRect();
    show(nearest(data, at, event.clientX - box.left, event.clientY - box.top, event.pointerType === "touch" ? 26 : 15));
  });
  root.addEventListener("pointerleave", () => show(-1));
  if (reduced) moving.hidden = true;
}
