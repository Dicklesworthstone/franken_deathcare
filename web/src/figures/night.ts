/** The opening scene: the practice company's night, entry by entry as the engine recorded it, played on the miniature in scene/town.ts. */
import type { Entry } from "../client/practice";
import { BAYS, clock, happened, minute, NIGHT, people, trips, type Trip } from "../model/shift";
import type { Live, Town } from "../scene/town";
import { night } from "./_practice";
import { $, $$, clamp, embedded, esc, loop, reduced, took } from "./lib";

/** Minutes of the night that pass in a second, and how many seconds six in the morning is held before the night starts again. */
const PACE = 13;
const HOLD = 9;
const VANS = 2;

const tone: Record<string, string> = { "CELL-CUST": "custody", "CELL-CASE": "company", "CELL-SPACE": "atlas", "CELL-CONTRACT": "boundary", "CELL-TRUST": "money" };
export const ticks = (entries: Entry[]) => entries.map((e) => `<i class="on-${tone[e.cell]}" style="left:${((minute(e) / NIGHT) * 100).toFixed(2)}%"></i>`).join("");
const TAPE = 4;
const until = (entries: Entry[], minutes: number) => entries.filter((e) => minute(e) <= minutes);
/** The newest entries in the ledger at a minute of the night, newest first. */
export const tape = (entries: Entry[], minutes: number) =>
  `<ol>${until(entries, minutes)
    .slice(-TAPE)
    .reverse()
    .map((e) => `<li class="on-${tone[e.cell]}"><time>${clock(minute(e))}</time><span>${esc(happened[e.id]!)}</span><code>${e.digest!.slice(0, 8)}</code></li>`)
    .join("")}</ol>`;
export function stats(entries: Entry[], minutes: number) {
  const seen = until(entries, minutes);
  const here = people(seen).filter((p) => p.spot !== "away");
  const cooled = here.filter((p) => typeof p.spot === "number").length;
  return `<div><dt>People in care</dt><dd>${here.length}</dd></div><div class="${cooled >= BAYS ? "bad" : ""}"><dt>Cooler bays in use</dt><dd>${cooled}<small> of ${BAYS}</small></dd></div><div><dt>Sealed entries</dt><dd>${seen.length}</dd></div>`;
}

interface Moment {
  live: Live;
  pins: [spot: string, height: number, tone: string, head: string, text: string][];
}
const named: Record<string, [title: string, to: string]> = {
  hospital: ["Hospital", "the hospital"],
  hospice: ["Hospice", "the hospice"],
  nursing: ["Nursing home", "a nursing home"],
  home: ["A family’s home", "a family’s home"],
  examiner: ["Medical examiner", "the medical examiner"],
};
export function moment(entries: Entry[], drives: Trip[], now: number): Moment {
  const all = people(entries, now);
  const cooled = all.filter((p) => typeof p.spot === "number").length;
  const outside = all.filter((p) => p.spot === "receiving" || p.spot === "between").length;
  const waiting = drives.filter((t) => t.call <= now && t.door > now);
  const vans = Array.from({ length: VANS }, (_, i) => {
    const t = drives.find((x) => x.van === i && x.out <= now && x.home > now);
    if (!t) return null;
    const back = now >= t.leave;
    return { place: t.place, along: back ? 1 - (now - t.leave) / (t.home - t.leave) : Math.min(1, (now - t.out) / (t.door - t.out)), back };
  });
  const full = outside > 0 && cooled >= BAYS;
  const held = all.some((p) => p.objection);
  const sold = entries.some((e) => e.id === "grave-sold" && minute(e) <= now);
  const pins: Moment["pins"] = [
    ["cooler", 3.6, full ? "no" : "cold", "Cooler", full ? `Full, ${outside} waiting outside` : `${cooled} of ${BAYS} bays in use`],
    ["crematory", 5.2, held ? "no" : "sign", "Crematory", held ? "1002 is on hold: a relative objects" : "Opens for a signed release"],
    ["grave", 5.4, "may", "Grave 214", sold ? "Sold once" : "Surveyed"],
  ];
  for (const t of waiting) pins.push([t.place, 5, "no", named[t.place]![0], `First call, case ${t.id}`]);
  vans.forEach((v, i) => v && v.along > 0.02 && v.along < 0.98 && pins.push([`van${i}`, 1.7, "may", `Van ${i + 1}`, v.back ? "Bringing them into care" : `To ${named[v.place]![1]}`]));
  return { live: { bays: BAYS, occupied: cooled, vans, waiting: waiting.map((t) => t.place) }, pins };
}

export default async function mount(root: HTMLElement) {
  const scene = $(root, ".hero-scene");
  const canvas = $<HTMLCanvasElement>(scene, "canvas");
  const pinBox = $(scene, ".pins");
  const face = $(root, "[data-clock]");
  const list = $(root, "[data-tape]");
  const numbers = $(root, "[data-stats]");
  const scrub = $<HTMLInputElement>(root, "[data-scrub]");
  const play = $<HTMLButtonElement>(root, "[data-play]");
  const proof = $(root, "[data-proof]");
  const entries = embedded<Entry[]>(root, "night");
  const drives = trips(entries);
  let minutes = Number(scrub.value);
  let playing = !reduced;
  let held = 0;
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
      for (const [spot, height, tint, head, text] of pins) {
        if (small.matches && (spot === "grave" || spot.startsWith("van"))) continue;
        const [px, py, inside] = town.find(spot, height);
        // A label near an edge or under the header moves inward, and its stem still points at the place.
        const half = Math.max(76, (6.4 * Math.max(head.length, text.length) + 26) / 2);
        const x = clamp(px, half + 8, scene.clientWidth - half - 12);
        const y = Math.max(py, small.matches ? 70 : 134);
        if (!inside || Math.abs(px - x) > half - 14 || y - py > 60) continue;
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
        el.className = `pin ${tint}`;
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
  let shown = -1;
  const draw = () => {
    face.textContent = clock(minutes);
    scrub.value = String(minutes);
    scrub.style.setProperty("--p", `${(minutes / NIGHT) * 100}%`);
    scrub.setAttribute("aria-valuetext", clock(minutes));
    const count = until(entries, minutes).length;
    if (count !== shown) {
      list.classList.toggle("step", count === shown + 1);
      shown = count;
      list.innerHTML = tape(entries, minutes);
      numbers.innerHTML = stats(entries, minutes);
    }
    root.classList.toggle("dawn", minutes >= NIGHT);
    if (!town) return;
    const m = moment(entries, drives, minutes);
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
  play.addEventListener("click", () => {
    if (minutes >= NIGHT) minutes = held = 0;
    press(!playing);
  });
  scrub.addEventListener("input", () => {
    minutes = Number(scrub.value);
    held = 0;
    press(false);
    draw();
  });
  draw();
  root.dataset.ready = "";

  // The scene comes after the words: its code is large, and the photograph under it already shows the town.
  await new Promise<void>((go) => (document.readyState === "complete" ? go() : addEventListener("load", () => go(), { once: true })));
  // The whole night again, on this computer. The last digest covers every entry before it.
  void night().then(
    (n) => {
      const same = n.output === proof.dataset.proof;
      proof.classList.add(same ? "same" : "differs");
      $(proof, "span").textContent = same ? `Your browser just ran this whole night in ${took(n.ms)} and got the same digest` : "Your browser got a different digest";
    },
    (error) => console.info("The night was not run again:", error),
  );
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
    loop(root, (dt) => {
      // Sixty frames a second is enough on a faster display.
      owed += dt;
      if (owed < 0.0145) return;
      const step = owed;
      owed = 0;
      time += step;
      if (playing) {
        if (minutes < NIGHT) minutes = Math.min(NIGHT, minutes + step * PACE);
        else if ((held += step) > HOLD) minutes = held = 0;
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
