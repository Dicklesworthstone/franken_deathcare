/** The opening scene: the practice company's night, entry by entry as the engine recorded it, played on the town in scene/town.ts. */
import type { Entry } from "../client/practice";
import type { Pin } from "../client/stage";
import { BAYS, clock, happened, minute, NIGHT, people } from "../model/shift";
import { night } from "./_practice";
import { rich, stage, type Stage } from "./_stage";
import { $, $$, clamp, embedded, esc, reduced, took } from "./lib";

/** What the proof line says once this browser's run of the night has matched the recorded digest. The page is built
 *  with these words unseen under the line's first ones (home.ts), so the line already has their room. */
export const ran = (time: string) => `Your browser just ran this whole night in ${time} and got the same digest`;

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

export default async function mount(root: HTMLElement) {
  const scene = $(root, ".hero-scene");
  const pinBox = $(scene, ".pins");
  const face = $(root, "[data-clock]");
  const list = $(root, "[data-tape]");
  const numbers = $(root, "[data-stats]");
  const scrub = $<HTMLInputElement>(root, "[data-scrub]");
  const play = $<HTMLButtonElement>(root, "[data-play]");
  const proof = $(root, "[data-proof]");
  const entries = embedded<Entry[]>(root, "night");
  let minutes = Number(scrub.value);
  let playing = !reduced;
  let town: Stage | undefined;
  /** The photograph is all there will be, so the page keeps the clock itself. */
  let alone = false;

  const small = matchMedia("(max-width: 860px)");
  const pinned = new Map<string, HTMLElement>();
  /** What each pin last showed, so a frame writes only what moved. */
  const placed = new WeakMap<HTMLElement, { look: string; stem: string; move: string }>();
  /** On a wide screen the words lie over the scene, and pins stay clear of them. */
  let words: DOMRect[] = [];
  /** The scene's width, read when it changes: pins move every frame, and a read after their writes would lay the
   * page out again each time. */
  let across = 0;
  const measure = () => {
    across = scene.clientWidth;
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
  const paintPins = (pins: Pin[]) => {
    const seen = new Set<string>();
    for (const { spot, tone, head, text, at } of pins) {
      if (small.matches && (spot === "grave" || spot.startsWith("van"))) continue;
      const [px, py, inside] = at;
      // A label near an edge or under the header moves inward, and its stem still points at the place.
      const half = Math.max(76, (6.4 * Math.max(head.length, text.length) + 26) / 2);
      const x = clamp(px, half + 8, across - half - 12);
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
      // Only what moved is written: an unchanged class or style still costs the page a fresh look at the pin.
      const look = `pin ${tone}`;
      const [stem, move] = [`${(px - x).toFixed(1)}px`, `translate(${x.toFixed(1)}px,${y.toFixed(1)}px) translate(-50%,-100%)`];
      const was = placed.get(el);
      if (was?.look !== look) el.className = look;
      if (was?.stem !== stem) el.style.setProperty("--stem", stem);
      if (was?.move !== move) el.style.transform = move;
      placed.set(el, { look, stem, move });
    }
    for (const [spot, el] of pinned)
      if (!seen.has(spot)) {
        el.remove();
        pinned.delete(spot);
      }
  };

  let shown = -1;
  let said = "";
  const draw = () => {
    // The clock's words change once a minute of the night; the handle moves every frame.
    const time = clock(minutes);
    if (time !== said) {
      face.textContent = said = time;
      scrub.setAttribute("aria-valuetext", time);
    }
    scrub.value = String(minutes);
    scrub.style.setProperty("--p", `${(minutes / NIGHT) * 100}%`);
    const count = until(entries, minutes).length;
    if (count !== shown) {
      list.classList.toggle("step", count === shown + 1);
      shown = count;
      list.innerHTML = tape(entries, minutes);
      numbers.innerHTML = stats(entries, minutes);
    }
    root.classList.toggle("dawn", minutes >= NIGHT);
  };
  const press = (on: boolean) => {
    playing = on;
    play.setAttribute("aria-pressed", String(on));
    play.setAttribute("aria-label", on ? "Pause the night" : "Play the night");
    town?.ask(on);
    town?.tell({ play: on });
  };
  press(playing);
  play.addEventListener("click", () => {
    // From the morning, Play starts the night over. Pause only pauses.
    if (!playing && minutes >= NIGHT) {
      minutes = 0;
      town?.tell({ minutes });
    }
    press(!playing);
  });
  scrub.addEventListener("input", () => {
    minutes = Number(scrub.value);
    press(false);
    town?.tell({ minutes });
    draw();
  });
  draw();
  root.dataset.ready = "";

  // The scene comes after the words: its code is large, and the photograph under it already shows the town.
  await new Promise<void>((go) => (document.readyState === "complete" ? go() : addEventListener("load", () => go(), { once: true })));
  // The whole night again, on this computer. The last digest covers every entry before it. It waits for the scene's
  // first start: the company is a download as large as the scene's own, and on a slow line the two shared it.
  const again = () =>
    void night().then(
      (n) => {
        const same = n.output === proof.dataset.proof;
        proof.classList.add(same ? "same" : "differs");
        $(proof, "[data-room] > span").textContent = same ? ran(took(n.ms)) : "Your browser got a different digest";
      },
      (error) => console.info("The night was not run again:", error),
    );

  /** Starts of the scene so far: only the last one counts. */
  let starts = 0;
  /** How wide the scene was for its height when it was built. It leaves out what could not be seen then. */
  let built = 1;
  let settling = 0;
  const wide = () => Math.max(1, scene.clientWidth / Math.max(1, scene.clientHeight));
  const open = async () => {
    const mine = ++starts;
    clearTimeout(settling);
    built = wide();
    // A canvas can be handed over once, so every start draws on a new one, laid over the last. The scene already
    // there plays on until the new one can take its place, so a resized window never drops back to the photograph.
    const before = town;
    const under = $$<HTMLCanvasElement>(scene, "canvas");
    const canvas = document.createElement("canvas");
    canvas.setAttribute("aria-hidden", "true");
    under.at(-1)!.after(canvas);
    let me: Stage | undefined;
    try {
      const s = await stage(canvas, scene, { town: { entries, minutes, playing, small: small.matches } }, (m) => {
        // Only the scene on show speaks for the night.
        if (!me || me !== town) return;
        if ("minutes" in m) {
          // While a reader drags the handle, the handle is right.
          if (playing) minutes = m.minutes;
          draw();
          paintPins(m.pins);
        } else if ("error" in m) {
          canvas.classList.remove("on");
          town = undefined;
          alone = true;
          paintPins([]);
        }
      });
      if (mine !== starts) {
        s.stop();
        canvas.remove();
        return;
      }
      town = me = s;
      alone = false;
      // Where motion is reduced it runs once the reader has pressed Play.
      town.ask(playing);
      town.tell({ play: playing });
      if (!playing) town.tell({ minutes });
      canvas.classList.add("on");
      // What was underneath goes once the new picture has faded in over it.
      setTimeout(() => {
        before?.stop();
        for (const c of under) c.remove();
      }, 1600);
    } catch (error) {
      // Without it the photograph stays, or the scene that was already there, and the controls still answer.
      console.info("The live scene is off:", error instanceof Error ? error.message : error);
      canvas.remove();
      if (mine === starts && !before) alone = true;
    }
  };
  new ResizeObserver(() => {
    measure();
    clearTimeout(settling);
    if (wide() > built * 1.1) settling = window.setTimeout(open, 400);
  }).observe(scene);
  measure();
  small.addEventListener("change", open);
  setInterval(() => {
    if (!alone || !playing || document.hidden) return;
    // Seven minutes a second, so the night takes under two.
    minutes = Math.min(NIGHT, minutes + 0.7);
    draw();
    if (minutes >= NIGHT) press(false);
  }, 100);
  try {
    await open();
  } finally {
    again();
  }
  if (rich())
    addEventListener(
      "pointermove",
      (e: PointerEvent) => town?.tell({ lean: [(e.clientX / innerWidth - 0.5) * 0.05, (0.5 - e.clientY / innerHeight) * 1.6] }),
      { passive: true },
    );
}
