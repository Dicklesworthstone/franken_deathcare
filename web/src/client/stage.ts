/**
 * Runs one 3D scene in a worker, on a canvas the page has handed over: the town's night, or one of the
 * machines. Building a scene takes seconds and drawing it takes most of a frame, and the page
 * scrolls smoothly through both.
 */
import { createBench, type Bench, type BenchId } from "../scene/bench";
import { Clock, moment } from "../scene/night";
import { fineness } from "../scene/surfaces";
import { createTown, looks, type Town } from "../scene/town";
import { Works } from "../scene/works";
import { trips } from "../model/shift";
import { compile } from "./engine";
import type { Entry } from "./practice";

export type Size = [width: number, height: number, ratio: number];
export interface Start {
  canvas: OffscreenCanvas;
  /** The address of the scene engine. */
  works: string;
  size: Size;
  /** Contact shading, bloom and shadows, for machines that can afford them. */
  rich: boolean;
  /** The reader has asked for less motion, so only what they set going moves. */
  calm: boolean;
  town?: { entries: Entry[]; minutes: number; playing: boolean; small: boolean };
  bench?: BenchId;
}
export type Told =
  | { start: Start }
  | { size: Size }
  /** Whether anybody can see it. */
  | { run: boolean }
  | { lean: [x: number, y: number] }
  | { play: boolean }
  | { minutes: number }
  | { view: string }
  | { turn: [dx: number, dy: number] }
  | { set: [input: string, value: number] };
export interface Pin {
  spot: string;
  tone: string;
  head: string;
  text: string;
  at: [x: number, y: number, inside: boolean];
}
export type Says = { ready: true } | { minutes: number; pins: Pin[] } | { state: Record<string, number> } | { error: string };
const say = (message: Says) => postMessage(message);

let town: Town | undefined;
let bench: Bench | undefined;
let clock: Clock | undefined;
let entries: Entry[] = [];
let size: Size = [16, 9, 1];
let calm = false;
let running = false;
let frame = 0;
let [tx, ty, dx, dy, time, last, owed, told, stirred] = [0, 0, 0, 0, 0, 0, 0, 0, 0];
/** The share of its pixels a slow computer keeps, how often that was cut, and how the frames have gone since. */
const pixels = { share: 1, cuts: 0, frames: 0, slow: 0, mean: 1 / 60, before: 0 };

function draw(seconds: number) {
  if (town && clock) {
    clock.run(seconds, town.drive);
    const m = moment(entries, clock.drives, clock.minutes);
    town.show(m.live, time);
    town.lean(dx + Math.sin(time * 0.12) * 0.022, dy);
    town.render();
    say({ minutes: clock.minutes, pins: m.pins.map(([spot, height, tone, head, text]) => ({ spot, tone, head, text, at: town!.find(spot, height) })) });
  } else if (bench) {
    bench.step(seconds);
    bench.render();
    // Ten readings a second are as many as anybody can follow.
    if (time - told > 0.1 || !seconds) {
      told = time;
      say({ state: bench.machine.state });
    }
  }
}
const fit = () => (town ?? bench)?.size(size[0], size[1], size[2] * pixels.share);
/** A computer that can't keep up gets fewer pixels, three times at most, for as long as that helps. */
function judge(took: number) {
  const p = pixels;
  p.frames++;
  p.mean += (Math.min(0.1, took) - p.mean) * 0.05;
  p.slow = Math.min(60, Math.max(0, p.slow + (took > 0.026 ? 1 : -0.6)));
  if (p.before && p.frames === 90) {
    // Some displays only take thirty frames a second, and fewer pixels would change nothing.
    if (p.mean > p.before * 0.9) {
      p.share /= 0.74;
      p.cuts = 3;
      fit();
    }
    p.before = 0;
  }
  if (p.slow < 60 || p.cuts >= 3 || p.before || size[2] * p.share <= 0.6) return;
  p.before = p.mean;
  p.share *= 0.74;
  p.cuts++;
  p.slow = p.frames = 0;
  fit();
}
/** Asks for the next frame, unless it is asked for already or nobody can see it. */
function wake() {
  if (!running || frame) return;
  last = performance.now();
  owed = 0;
  frame = requestAnimationFrame(tick);
}
function tick(now: number) {
  frame = 0;
  if (!running) return;
  // Where motion is reduced, a machine that has come to rest stays still.
  if (calm && bench && !bench.busy() && time - stirred > 1.5) return;
  frame = requestAnimationFrame(tick);
  // Displays run at anything from 30 to 240 frames a second; from 100 up, every other frame or fewer will do.
  owed += Math.max(0, now - last) / 1000;
  last = now;
  if (owed < 0.0105) return;
  const took = owed;
  const step = Math.min(0.05, owed);
  owed = 0;
  time += step;
  dx += (tx - dx) * 0.04;
  dy += (ty - dy) * 0.04;
  // Judged before drawing: a change of size empties the canvas, and this frame then fills it again.
  judge(took);
  draw(step);
}

async function start(s: Start) {
  const works = new Works(await compile(s.works));
  size = s.size;
  calm = s.calm;
  // The town is never nearer than fifty metres, where finer surfaces would look the same.
  if (!s.rich || s.town) fineness(256);
  if (s.town) {
    entries = s.town.entries;
    const drives = trips(entries);
    clock = new Clock(drives, s.town.minutes);
    clock.playing = s.town.playing;
    const look = s.town.small ? looks.heroTall : looks.hero;
    town = createTown(s.canvas, { bloom: s.rich, shadows: s.rich, samples: 4, works, look, aspect: Math.max(1, size[0] / size[1]) * 1.1 });
  } else if (s.bench) {
    bench = createBench(s.canvas, s.bench, works, { rich: s.rich, calm });
  }
  s.canvas.addEventListener("webglcontextlost", () => say({ error: "The browser took the graphics away" }));
  fit();
  await town?.ready();
  draw(0);
  say({ ready: true });
}

addEventListener("message", (event: MessageEvent<Told>) => {
  const m = event.data;
  if ("start" in m) return void start(m.start).catch((error) => say({ error: error instanceof Error ? error.message : String(error) }));
  if ("size" in m) {
    size = m.size;
    fit();
    // A canvas that changes size is emptied, and a running scene might not draw on its next frame: without a
    // picture now, the page would show an empty frame.
    if (town || bench) draw(0);
    if (running) wake();
    return;
  } else if ("run" in m) {
    running = m.run;
    if (running) return wake();
    cancelAnimationFrame(frame);
    frame = 0;
    return;
  } else if ("lean" in m) {
    // It moves with the picture; a picture that stands still has no use for it.
    [tx, ty] = m.lean;
    return;
  } else if ("play" in m && clock) clock.playing = m.play;
  else if ("minutes" in m) clock?.set(m.minutes);
  else if ("view" in m) bench?.view(m.view, !running);
  else if ("turn" in m) bench?.turn(...m.turn);
  else if ("set" in m)
    try {
      bench?.machine.set(...m.set);
    } catch (error) {
      // The machine won't do it, such as put a second tray in a bay. It carries on as it was.
      console.info(error instanceof Error ? error.message : error);
    }
  stirred = time;
  if (running) wake();
  else if (town || bench) draw(0);
});
