/** The page's one practice company. The figures share it, so a move made in one shows up in the others. */
import { moduleUrl } from "../client/engine";
import type { Bytes, Entry, Night } from "../client/practice";
import type { Run } from "../client/wasi";
import type { Answer, Ask } from "../client/worker";

let worker: Worker | undefined;
let n = 0;
const waiting = new Map<number, { done: (v: any) => void; fail: (e: Error) => void }>();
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
  w.addEventListener("error", () => {
    for (const ask of waiting.values()) ask.fail(Error("the engine did not start"));
    waiting.clear();
    worker = first = undefined;
  });
  return w;
}
function call<T>(op: Ask["op"], ...args: string[]): Promise<T> {
  worker ??= start();
  return new Promise((done, fail) => {
    waiting.set(++n, { done, fail });
    worker!.postMessage({ n, op, args } satisfies Ask);
  });
}

/** What the reader has done since six in the morning. */
export let moves: Entry[] = [];
const changed = () => dispatchEvent(new Event("practice"));
/** Calls back when the company's ledger has changed. */
export const onChange = (redraw: () => void) => addEventListener("practice", redraw);

let first: Promise<Night> | undefined;
/** The night, run once in this browser. */
export const night = () =>
  (first ??= call<Night>("night").catch((error) => {
    first = undefined;
    throw error;
  }));
export async function move(id: string) {
  await night();
  const entry = await call<Entry & { ms: number }>("move", id);
  moves = [...moves, entry];
  changed();
  return entry;
}
export async function restart() {
  const again = await call<Night>("restart");
  first = Promise.resolve(again);
  moves = [];
  changed();
}
export const peek = () => night().then(() => call<Bytes>("peek"));
export const flip = (at: number) => call<Bytes>("flip", String(at));
export const mend = () => call<Bytes>("mend");
export const fdcare = (args: string[]) => call<Run>("fdcare", ...args);
