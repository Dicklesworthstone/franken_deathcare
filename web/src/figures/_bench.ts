/** A working machine in a figure: its picture, the ways to look at it, what it reads, and what it does. */
import type { BenchId } from "../scene/bench";
import { stage, type Stage } from "./_stage";
import { $, esc } from "./lib";

export type State = Record<string, number>;
export interface BenchView {
  id: BenchId;
  alt: string;
  cams: [view: string, label: string][];
  /** What the machine reads: a name, and how to say it. */
  reads: [label: string, say: (s: State) => string][];
  /** The machine's state before it starts, for the first picture. */
  rest: State;
  controls: string;
}
export const readouts = (b: BenchView, s: State) => b.reads.map(([label, say]) => `<div><dt>${esc(label)}</dt><dd>${esc(say(s))}</dd></div>`).join("");

export const benchView = (b: BenchView) =>
  `<div class="bench"><div class="bench-view"><picture><source media="(max-width: 860px)" srcset="/media/scene/bench-${b.id}-square.webp"><img src="/media/scene/bench-${b.id}.webp" width="1600" height="900" alt="${esc(b.alt)}" loading="lazy" decoding="async"></picture><canvas aria-hidden="true"></canvas><p class="bench-hint" aria-hidden="true">Drag to look round</p></div><div class="bench-bar"><div class="seg" role="group" aria-label="Look at" data-seg="cam">${b.cams
    .map(([v, label], i) => `<button type="button" data-v="${v}" aria-pressed="${i === 0}">${esc(label)}</button>`)
    .join("")}</div><div class="bench-do">${b.controls}</div></div><p class="bench-says" data-says aria-live="polite"></p><dl class="bench-out">${readouts(b, b.rest)}</dl></div>`;

const controls = (root: HTMLElement) => root.querySelectorAll<HTMLButtonElement | HTMLInputElement>(".bench-bar button, .bench-bar input");
/** Starts the machine and wires the camera. `hear` gets its state ten times a second. */
export async function bench(root: HTMLElement, b: BenchView, hear: (s: State) => void): Promise<Stage> {
  const box = $(root, ".bench-view");
  const out = $(root, ".bench-out");
  const cams = $(root, '[data-seg="cam"]');
  const canvas = $<HTMLCanvasElement>(box, "canvas");
  // Nothing answers until the machine is there.
  for (const c of controls(root)) c.disabled = true;
  const s = await stage(canvas, box, { bench: b.id }, (m) => {
    if ("state" in m) {
      const cells = out.querySelectorAll("dd");
      b.reads.forEach(([, say], i) => {
        const text = say(m.state);
        if (cells[i]!.textContent !== text) cells[i]!.textContent = text;
      });
      hear(m.state);
    } else if ("error" in m) {
      box.classList.remove("live");
      missing(root, m.error);
    }
  }, true);
  for (const c of controls(root)) c.disabled = false;
  box.classList.add("live");
  cams.addEventListener("click", (e) => {
    const button = (e.target as Element).closest<HTMLButtonElement>("button");
    if (!button) return;
    for (const x of cams.querySelectorAll("button")) x.setAttribute("aria-pressed", String(x === button));
    s.tell({ view: button.dataset.v! });
  });
  let held: [x: number, y: number] | undefined;
  box.addEventListener("pointerdown", (e) => {
    held = [e.clientX, e.clientY];
    box.classList.add("turned");
    if (e.pointerType === "mouse") box.setPointerCapture(e.pointerId);
  });
  box.addEventListener("pointermove", (e) => {
    if (!held) return;
    const [x, y] = held;
    held = [e.clientX, e.clientY];
    // A finger moving up or down is scrolling the page.
    s.tell({ turn: [(x - e.clientX) * 0.007, e.pointerType === "mouse" ? (y - e.clientY) * 0.005 : 0] });
  });
  for (const kind of ["pointerup", "pointercancel"]) box.addEventListener(kind, () => (held = undefined));
  return s;
}
/** Says that the machine isn't running, where it would have said what it is doing. */
export const missing = (root: HTMLElement, error: unknown) => {
  console.info("The machine is not running:", error instanceof Error ? error.message : error);
  $(root, "[data-says]").textContent = "This browser can’t run the machine, so this is its photograph.";
  for (const c of controls(root)) c.disabled = true;
};
