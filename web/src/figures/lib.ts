/** Small shared pieces for the figures: a frame loop that sleeps off screen, canvases that fit, controls, and safe markup. */
import { engine, timed } from "../client/engine";

// Figures are also imported by the build, which draws their first state, so there may be no window here.
export const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

export const $ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T => {
  const el = root.querySelector<T>(selector);
  if (!el) throw Error("Missing " + selector);
  return el;
};
export const $$ = <T extends Element = HTMLElement>(root: ParentNode, selector: string): T[] => [...root.querySelectorAll<T>(selector)];
export const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
/** One formatter for each number of digits: `toLocaleString` with options builds a new one on every call, which took
 *  51 ms of the lab's start on a phone slowed four times. */
const numbers = new Map<number, Intl.NumberFormat>();
/** Minus signs and grouping the way the text around the figures sets them. */
export const fmt = (v: number, digits = 0) => {
  let f = numbers.get(digits);
  if (!f) numbers.set(digits, (f = new Intl.NumberFormat("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits })));
  return f.format(v).replace("-", "−");
};
export const esc = (s: string) => s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

/** Calls draw on every frame while `root` is on screen and the page is visible. */
export function loop(root: Element, draw: (dt: number, now: number) => void) {
  let raf = 0;
  let last = 0;
  let shown = false;
  const tick = (now: number) => {
    raf = 0;
    const dt = clamp((now - last) / 1000, 0, 0.05);
    last = now;
    draw(dt, now);
    wake();
  };
  const wake = () => {
    if (raf || document.hidden || !shown || reduced) return;
    raf = requestAnimationFrame(tick);
  };
  new IntersectionObserver(([entry]) => {
    shown = entry!.isIntersecting;
    if (!shown && raf) {
      cancelAnimationFrame(raf);
      raf = 0;
    }
    wake();
  }).observe(root);
  document.addEventListener("visibilitychange", wake);
}

/** Keeps a canvas at its displayed size. Calls back with CSS pixels after every change. */
export function fit(canvas: HTMLCanvasElement, onSize: (w: number, h: number, ratio: number) => void, maxRatio = 2) {
  let drawn = "";
  const apply = () => {
    const { clientWidth: w, clientHeight: h } = canvas;
    if (!w || !h) return;
    const ratio = Math.min(maxRatio, devicePixelRatio || 1);
    // An observer reports the size it starts with, which is the size just drawn: drawing it again costs a
    // figure's whole start a second time, in the middle of the reader's scroll.
    const size = `${w} ${h} ${ratio}`;
    if (size === drawn) return;
    drawn = size;
    canvas.width = Math.round(w * ratio);
    canvas.height = Math.round(h * ratio);
    onSize(w, h, ratio);
  };
  new ResizeObserver(apply).observe(canvas);
  apply();
}

/** Binds a range control: keeps its fill and its readout in step with its value. */
export function range(root: ParentNode, name: string, shown: (v: number) => string, onInput: (v: number) => void) {
  const label = $(root, `[data-range="${name}"]`);
  const input = $<HTMLInputElement>(label, "input");
  const output = $<HTMLOutputElement>(label, "output");
  const paint = () => {
    const [lo, hi, v] = [Number(input.min), Number(input.max), Number(input.value)];
    input.style.setProperty("--p", `${((v - lo) / (hi - lo)) * 100}%`);
    output.textContent = shown(v);
    input.setAttribute("aria-valuetext", output.textContent);
  };
  input.addEventListener("input", () => {
    paint();
    onInput(Number(input.value));
  });
  paint();
  input.disabled = false;
  // The browser may restore a form value before the lazy figure starts.
  // Wait for sibling controls and their callbacks to finish binding.
  if (input.value !== input.defaultValue) {
    const restored = input.value;
    queueMicrotask(() => {
      if (!input.disabled && input.value === restored) onInput(Number(restored));
    });
  }
  return {
    get value() {
      return Number(input.value);
    },
    /** Sets the value, and the limits when they change with it. */
    set(v: number, lo = Number(input.min), hi = Number(input.max), step = Number(input.step)) {
      input.min = String(lo);
      input.max = String(hi);
      input.step = String(step);
      input.value = String(v);
      paint();
    },
  };
}

/** Keep the precomputed answer until the first edit. The controls can collect
 * new settings while the model loads, but the old answer no longer applies. */
export function pendingResult<T>(root: HTMLElement, inputs: Promise<T>, message: string) {
  const out = $(root, "[data-out]");
  const changed = () => {
    out.setAttribute("aria-busy", "true");
    out.textContent = message;
  };
  const ready = inputs.catch((error) => {
    for (const control of $$<HTMLButtonElement | HTMLInputElement | HTMLTextAreaElement>(root, "button, input, textarea")) control.disabled = true;
    if (out.hasAttribute("aria-busy")) out.textContent = "";
    throw error; // The figure loader supplies the visible failure notice.
  }).finally(() => out.removeAttribute("aria-busy"));
  return { changed, ready };
}

export function seg(root: ParentNode, name: string, onPick: (v: string) => void) {
  const group = $(root, `[data-seg="${name}"]`);
  const buttons = $$<HTMLButtonElement>(group, "button");
  const set = (v: string) => {
    for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.v === v));
  };
  group.addEventListener("click", (event) => {
    const button = (event.target as Element).closest<HTMLButtonElement>("button");
    if (!button) return;
    set(button.dataset.v!);
    onPick(button.dataset.v!);
  });
  return { set };
}

export function toggle(root: ParentNode, name: string, onChange: (on: boolean) => void) {
  const button = $<HTMLButtonElement>(root, `[data-toggle="${name}"]`);
  button.addEventListener("click", () => {
    const on = button.getAttribute("aria-pressed") !== "true";
    button.setAttribute("aria-pressed", String(on));
    onChange(on);
  });
  button.disabled = false;
}

/**
 * A list of options that shows one answer: the buttons carry `data-pick`, the arrow keys move
 * between them, and the chosen one is pressed.
 */
export function picker(root: ParentNode, onPick: (id: string) => void, selector = "[data-pick]") {
  const buttons = $$<HTMLButtonElement>(root, selector);
  const set = (id: string) => {
    for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.pick === id));
  };
  for (const b of buttons) {
    b.addEventListener("click", () => {
      set(b.dataset.pick!);
      onPick(b.dataset.pick!);
    });
    b.addEventListener("keydown", (event) => {
      const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
      if (!step) return;
      event.preventDefault();
      const next = buttons[(buttons.indexOf(b) + step + buttons.length) % buttons.length]!;
      next.focus();
      next.click();
    });
  }
  return { set };
}

/** Reads data a figure's markup carries (parts.ts `embed`). */
export const embedded = <T>(root: ParentNode, name: string): T => JSON.parse($(root, `script[data-embed="${name}"]`).textContent!) as T;

/** What the search dialog last asked each figure to show, kept for a figure that hasn't loaded yet. */
export const wanted = new Map<string, string>();
/** Calls back when a search result asks this figure for one of its items. */
export function onFind(figure: string, show: (id: string) => void) {
  const waiting = wanted.get(figure);
  if (waiting !== undefined) show(waiting);
  addEventListener("find", (event) => {
    const { figure: which, id } = (event as CustomEvent<{ figure: string; id: string }>).detail;
    if (which === figure) show(id);
  });
}

/** How long the engine took, in words. Browsers round their clocks, some to a whole millisecond. */
export const took = (ms: number) => (ms < 1 ? "under 1 ms" : ms < 10 ? `${ms.toFixed(1)} ms` : ms < 1000 ? `${Math.round(ms)} ms` : `${(ms / 1000).toFixed(1)} s`);
/** Writes how long the engine took in a figure's heading, in the slot parts.ts gives a figure whose module takes this
 *  or kernel from here. It is never wider than the six characters the slot keeps room for while it is empty
 *  (engine.css): written wider, the first answer took the heading's tags to a second line on a phone and moved the
 *  figure below by 34 px, and later answers changed the tag's width. */
export function showTook(slot: Element | null, ms: number) {
  if (slot) slot.textContent = ms < 1 ? "<1 ms" : took(ms);
}
/** Loads the project's kernels for a figure. The time each answer took goes in the figure's heading. */
export async function kernel(root: ParentNode) {
  const ask = await engine();
  const clock = root.querySelector("[data-took]");
  return <T>(request: object): T => {
    const [answer, ms] = timed<T>(ask, request);
    showTook(clock, ms);
    return answer;
  };
}
let scrolled = 0;
let watching = false;
/** Runs `work` once the page has gone a moment without scrolling, so work that can wait never stalls a scroll. The
 *  first look comes a moment after the call: a scroll already under way has fired again by then. The last look is in
 *  an animation frame, after the frame's scroll events: a busy page delivers them late, and a timer could run first. */
export function whenStill(work: () => void, quiet = 150) {
  if (!watching) {
    watching = true;
    addEventListener("scroll", () => (scrolled = performance.now()), { passive: true });
  }
  const look = () => {
    const still = performance.now() - scrolled;
    if (still < quiet) setTimeout(look, quiet - still);
    else requestAnimationFrame(() => (performance.now() - scrolled < quiet ? setTimeout(look, quiet) : work()));
  };
  setTimeout(look, quiet);
}
/** Redraws at most once a frame, however fast a slider moves. */
export function soon(draw: () => void) {
  let queued = 0;
  return () => {
    queued ||= requestAnimationFrame(() => {
      queued = 0;
      draw();
    });
  };
}
export const plural = (n: number, one: string, many = `${one}s`) => `${fmt(n)} ${n === 1 ? one : many}`;
/** Money from whole cents. */
export const dollars = (cents: number) => `${cents < 0 ? "−" : ""}$${fmt(Math.abs(cents) / 100, cents % 100 ? 2 : 0)}`;

/** On a phone the answer sits under the choices: bring it into view when it is off screen. */
export function reveal(el: Element) {
  const box = el.getBoundingClientRect();
  if (box.top > innerHeight - 160) el.scrollIntoView({ block: "nearest", behavior: reduced ? "auto" : "smooth" });
}
