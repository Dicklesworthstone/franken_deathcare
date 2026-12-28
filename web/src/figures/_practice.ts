/** The page's one practice company. The figures share it, so a move made in one shows up in the others. */
import { moduleUrl } from "../client/engine";
import type { Bytes, Entry, Night, ShiftReplay } from "../client/practice";
import type { Run } from "../client/wasi";
import type { Answer, Ask } from "../client/worker";

let worker: Worker | undefined;
let n = 0;
const waiting = new Map<number, { done: (v: unknown) => void; fail: (e: Error) => void }>();
function discard(w: Worker | undefined) {
  if (!w || worker !== w) return;
  w.terminate();
  for (const ask of waiting.values()) ask.fail(Error("the practice company stopped"));
  waiting.clear();
  worker = first = undefined;
  // A new worker starts with a new disk. Never carry an old move into it.
  if (active) {
    active = undefined;
    moves = [];
    changed();
  }
}
function start() {
  const w = new Worker(moduleUrl("worker"), { type: "module" });
  const full = (name: string) => new URL(moduleUrl(name), location.href).href;
  w.postMessage({ company: full("company"), fdcare: full("fdcare") });
  w.addEventListener("message", ({ data }: MessageEvent<Answer>) => {
    const ask = waiting.get(data.n);
    waiting.delete(data.n);
    if (data.error === undefined) ask?.done(data.value);
    else ask?.fail(Error(data.error));
  });
  const stopped = () => discard(w);
  w.addEventListener("error", stopped);
  w.addEventListener("messageerror", stopped);
  return w;
}
async function call<T>(op: Ask["op"], ...args: string[]): Promise<T> {
  worker ??= start();
  return new Promise((done, fail) => {
    waiting.set(++n, { done: (value) => done(value as T), fail });
    worker!.postMessage({ n, op, args } satisfies Ask);
  });
}

/** What the reader has done since six in the morning. */
export let moves: Entry[] = [];
const changed = () => dispatchEvent(new Event("practice"));
/** Calls back when the company's ledger has changed. */
export const onChange = (redraw: () => void) => addEventListener("practice", redraw);

let first: Promise<Night> | undefined;
let active: Night | undefined;
/** The night, run once in this browser. */
export const night = () =>
  (first ??= call<Night>("night").then((value) => {
    active = value;
    changed();
    return value;
  }, (error) => {
    first = undefined;
    throw error;
  }));

/** A retry in any of the three views can be the first successful load. */
export function watchNight(show: (value: Night | undefined) => void) {
  const refresh = () => show(active);
  onChange(refresh);
  if (active) refresh();
  else void night().catch(refresh);
}
export async function move(id: string) {
  await night();
  const entry = await call<Entry & { ms: number }>("move", id);
  moves = [...moves, entry];
  changed();
  return entry;
}
export async function restart() {
  const run = call<Night>("restart");
  const replacing = worker;
  const again = await run.catch((error) => {
    // Practice.restart replaces its disk before playing the first event.
    // A failed run can no longer answer questions about the previous shift.
    discard(replacing);
    throw error;
  });
  first = Promise.resolve(again);
  active = again;
  moves = [];
  changed();
}
export const peek = () => night().then(() => call<Bytes>("peek"));
/** Editing bytes in the auditor invalidates a read without adding a move. */
export const onByteEdit = (refresh: () => void) => addEventListener("practice-bytes", refresh);
function edit(op: "flip" | "mend", ...args: string[]) {
  // The worker processes messages in order. Invalidate earlier replies
  // immediately and queue the new board read behind this edit.
  const bytes = call<Bytes>(op, ...args);
  dispatchEvent(new Event("practice-bytes"));
  return bytes;
}
export const flip = (at: number) => edit("flip", String(at));
export const mend = () => edit("mend");
export const replayAttempts = () => call<ShiftReplay>("replayAttempts");
export const fdcare = (args: string[]) => call<Run>("fdcare", ...args);
