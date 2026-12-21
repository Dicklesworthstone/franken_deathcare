/** The opening scene: one night at a small funeral company, played from the queue in model/night.ts on the miniature in scene/town.ts. */
import { busiest, inCooler, NIGHT, NIGHT_START, places, type Case, type Night } from "../model/night";
import type { Live, Town } from "../scene/town";
import { change, current, listen, people } from "./_lever";
import { $, $$, clamp, esc, fmt, loop, range, reduced } from "./lib";

/** Minutes of the night that pass in a second. */
const PACE = 7.5;
export const clock = (minutes: number) => {
  const m = Math.floor(NIGHT_START + minutes) % 1440;
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
};
const hours = (m: number) => (m < 90 ? `${Math.round(m)} min` : `${fmt(m / 60, 1)} h`);

export const readout = () => {
  const { lever, result: r } = current();
  return `<div><dt>One call in ten waits longer than</dt><dd>${hours(r.slow)}</dd></div><div class="${r.over >= 1 ? "bad" : "good"}"><dt>Days a year with more people than bays</dt><dd>${fmt(r.over)}</dd></div><div><dt>Hours the ${lever.crews === 1 ? "crew is" : "crews are"} out</dt><dd>${fmt(r.crewBusy * 100)}%</dd></div><div><dt>Bays in use, on average</dt><dd>${fmt(r.bayBusy * 100)}%</dd></div>`;
};
export const ticks = (night: Night) =>
  night.calls.map((c) => `<i style="left:${((c.call - night.start) / NIGHT) * 100}%;width:${(Math.min(c.door - c.call, night.start + NIGHT - c.call) / NIGHT) * 100}%"></i>`).join("");

interface Moment {
  live: Live;
  pins: [spot: string, height: number, tone: string, head: string, text: string][];
}
export function moment(cases: Case[], night: Night, minutes: number, crews: number, bays: number): Moment {
  const now = night.start + minutes;
  const occupied = inCooler(cases, now);
  const near = cases.filter((c) => c.call <= now && c.home > now);
  const waiting = near.filter((c) => c.door > now);
  const vans = Array.from({ length: crews }, (_, i) => {
    const c = near.find((x) => x.crew === i && x.out <= now);
    if (!c) return null;
    const drive = c.door - c.out;
    const back = now >= c.leave;
    return { place: places[c.place]!.id, along: back ? 1 - Math.min(1, (now - c.leave) / drive) : Math.min(1, (now - c.out) / drive), back };
  });
  const pins: Moment["pins"] = [
    ["cooler", 3.6, occupied > bays ? "no" : "cold", "Cooler", occupied > bays ? `${occupied - bays} more ${occupied - bays === 1 ? "person" : "people"} than bays` : `${occupied} of ${bays} bays in use`],
    ["crematory", 5.2, "sign", "Release to cremation", "Waits for a signature"],
    ["office", 3.4, "may", "The agent", "Books crews and bays"],
    ["grave", 5.4, "sign", "Sell a grave", "Waits for a signature"],
  ];
  for (const place of new Set(waiting.map((c) => c.place))) {
    const first = waiting.filter((c) => c.place === place).reduce((a, b) => (a.call < b.call ? a : b));
    pins.push([places[place]!.id, 5, "no", places[place]!.name, `Waiting ${Math.round(now - first.call)} min`]);
  }
  vans.forEach((v, i) => v && v.along > 0.02 && v.along < 0.98 && pins.push([`van${i}`, 1.7, "may", `Crew ${i + 1}`, v.back ? "Coming back" : `To ${v.place === "home" ? "a home" : `the ${places.find((p) => p.id === v.place)!.name.toLowerCase()}`}`]));
  return { live: { bays, occupied: Math.min(24, occupied), vans, waiting: waiting.map((c) => places[c.place]!.id) }, pins };
}

export default async function mount(root: HTMLElement) {
  const scene = $(root, ".hero-scene");
  const canvas = $<HTMLCanvasElement>(scene, "canvas");
  const pinBox = $(scene, ".pins");
  const face = $(root, "[data-clock]");
  const out = $(root, "[data-out]");
  const track = $(root, ".night-ticks");
  const scrub = $<HTMLInputElement>(root, "[data-scrub]");
  const play = $<HTMLButtonElement>(root, "[data-play]");
  let night = busiest(current().result.cases);
  let minutes = Number(scrub.value);
  let playing = !reduced;
  let town: Town | undefined;
  let time = 0;

  const small = matchMedia("(max-width: 860px)");
  const pinned = new Map<string, HTMLElement>();
  /** On a wide screen the words lie over the scene, and pins stay clear of them. */
  let words: DOMRect[] = [];
  const measure = () => {
    const box = scene.getBoundingClientRect();
    words = small.matches
      ? []
      : $$(root, ".hero-copy > *, .deck").map((el) => {
          const range = document.createRange();
          range.selectNodeContents(el);
          const r = range.getBoundingClientRect();
          return new DOMRect(r.x - box.x - 90, r.y - box.y - 12, r.width + 180, r.height + 66);
        });
  };
  const paintPins = (pins: Moment["pins"]) => {
    const seen = new Set<string>();
    if (town)
      for (const [spot, height, tone, head, text] of pins) {
        if (small.matches && (spot === "office" || spot === "grave" || spot.startsWith("van"))) continue;
        const [px, py, inside] = town.find(spot, height);
        // A label near an edge or under the header moves inward, and its stem still points at the place.
        const x = clamp(px, 84, scene.clientWidth - 92);
        const y = Math.max(py, small.matches ? 70 : 134);
        if (!inside || Math.abs(px - x) > 60 || y - py > 60) continue;
        if (words.some((r) => x > r.left && x < r.right && y > r.top && y < r.bottom)) continue;
        seen.add(spot);
        let el = pinned.get(spot);
        if (!el) {
          el = document.createElement("div");
          pinned.set(spot, el);
          pinBox.append(el);
        }
        const html = `<b>${esc(head)}</b><span>${esc(text)}</span>`;
        if (el.dataset.html !== html) {
          el.dataset.html = html;
          el.innerHTML = html;
        }
        el.className = `pin ${tone}`;
        el.style.setProperty("--stem", `${(px - x).toFixed(1)}px`);
        el.style.transform = `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) translate(-50%,-100%)`;
      }
    for (const [spot, el] of pinned)
      if (!seen.has(spot)) {
        el.remove();
        pinned.delete(spot);
      }
  };

  let [dx, dy, tx, ty] = [0, 0, 0, 0];
  const draw = () => {
    const { lever, result } = current();
    const m = moment(result.cases, night, minutes, lever.crews, lever.bays);
    face.textContent = clock(minutes);
    scrub.value = String(minutes);
    scrub.style.setProperty("--p", `${(minutes / NIGHT) * 100}%`);
    scrub.setAttribute("aria-valuetext", clock(minutes));
    if (!town) return;
    town.show(m.live, time);
    town.lean(dx + Math.sin(time * 0.12) * 0.022, dy);
    town.render();
    paintPins(m.pins);
  };

  const press = (on: boolean) => {
    playing = on;
    play.setAttribute("aria-pressed", String(on));
    play.setAttribute("aria-label", on ? "Pause the night" : "Play the night");
  };
  press(playing);
  play.addEventListener("click", () => press(!playing));
  scrub.addEventListener("input", () => {
    minutes = Number(scrub.value);
    press(false);
    draw();
  });
  const lever = current().lever;
  range(root, "crews", people, (v) => change({ crews: v })).set(lever.crews);
  range(root, "bays", (v) => `${v} bays`, (v) => change({ bays: v })).set(lever.bays);
  range(root, "calls", (v) => fmt(v), (v) => change({ calls: v })).set(lever.calls);
  listen(() => {
    night = busiest(current().result.cases);
    out.innerHTML = readout();
    track.innerHTML = ticks(night);
    for (const [name, v] of Object.entries(current().lever)) {
      const input = $<HTMLInputElement>(root, `[data-range="${name}"] input`);
      if (Number(input.value) === v) continue;
      input.value = String(v);
      input.dispatchEvent(new Event("input"));
    }
    draw();
  });
  draw();
  root.dataset.ready = "";

  // The scene comes after the words: its code is large, and the photograph under it already shows the town.
  await new Promise<void>((go) => (document.readyState === "complete" ? go() : addEventListener("load", () => go(), { once: true })));
  try {
    const { createTown, looks } = await import("../scene/town");
    const rich = !small.matches && !matchMedia("(pointer: coarse)").matches;
    const made = createTown(canvas, { bloom: rich, shadows: rich, samples: 4 });
    let ratio = Math.min(devicePixelRatio || 1, rich ? 1.5 : 2);
    const size = () => {
      const { clientWidth: w, clientHeight: h } = scene;
      if (!w || !h) return;
      made.look(small.matches ? looks.heroTall : looks.hero);
      made.size(w, h, ratio);
      town = made;
      measure();
      draw();
    };
    new ResizeObserver(size).observe(scene);
    size();
    scene.classList.add("live");
    canvas.addEventListener("webglcontextlost", () => {
      scene.classList.remove("live");
      town = undefined;
      paintPins([]);
    });
    if (rich)
      addEventListener(
        "pointermove",
        (e: PointerEvent) => {
          tx = (e.clientX / innerWidth - 0.5) * 0.05;
          ty = (0.5 - e.clientY / innerHeight) * 1.6;
        },
        { passive: true },
      );
    let slow = 0;
    let owed = 0;
    loop(scene, (dt) => {
      // Sixty frames a second is enough on a faster display.
      owed += dt;
      if (owed < 0.0145) return;
      const step = owed;
      owed = 0;
      time += step;
      if (playing) {
        minutes += step * PACE;
        if (minutes >= NIGHT) minutes = 0;
      }
      dx += (tx - dx) * 0.04;
      dy += (ty - dy) * 0.04;
      draw();
      // A machine that can't keep up gets fewer pixels, twice at most.
      slow = clamp(slow + (step > 0.026 ? 1 : -0.6), 0, 60);
      if (slow >= 60 && ratio > 0.8) {
        ratio *= 0.72;
        slow = 0;
        size();
      }
    });
  } catch (error) {
    // Without WebGL the photograph stays, and the controls still answer.
    console.info("The live scene is off:", error instanceof Error ? error.message : error);
  }
}
