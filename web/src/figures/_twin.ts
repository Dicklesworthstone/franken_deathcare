/** The page's one national twin. Figures share the worker and the data behind it. */
import { moduleUrl } from "../client/engine";
import type { Answered, Asked, Op, Questions } from "../client/twin";
import type { Meta } from "../model/twin";

/** The file the build writes beside the twin's own data. */
export interface TwinFile {
  meta: Meta;
  /** Address of the packed network. */
  data: string;
  /** State outlines in ten-thousandths of a map unit: [x, y, x, y, ...] per ring. */
  outline: number[][];
  /** Each county's center in hundredths of a degree, in the county file's order. */
  centers: [lat: number[], lon: number[]];
}

let worker: Worker | undefined;
let n = 0;
const waiting = new Map<number, { done: (v: any) => void; fail: (e: Error) => void }>();
function start() {
  const w = new Worker(moduleUrl("twin"), { type: "module" });
  w.addEventListener("message", ({ data }: MessageEvent<Answered>) => {
    const ask = waiting.get(data.n);
    waiting.delete(data.n);
    if (data.error === undefined) ask?.done([data.value, data.ms]);
    else ask?.fail(Error(data.error));
  });
  w.addEventListener("error", () => {
    for (const ask of waiting.values()) ask.fail(Error("The twin did not start"));
    waiting.clear();
    worker = opened = undefined;
  });
  return w;
}
/** Asks the twin something. Answers come with the milliseconds the work took. */
export function ask<K extends Op>(op: K, question: Questions[K]["ask"]): Promise<[Questions[K]["answer"], ms: number]> {
  worker ??= start();
  return new Promise((done, fail) => {
    waiting.set(++n, { done, fail });
    worker!.postMessage({ n, op, ...question } as Asked);
  });
}

export type Opened = TwinFile & Questions["open"]["answer"];
let opened: Promise<Opened> | undefined;
/** Loads the country, once. */
export const open = (url: string) =>
  (opened ??= (async () => {
    const response = await fetch(url);
    if (!response.ok) throw Error(`The twin's outline answered ${response.status}`);
    const file = (await response.json()) as TwinFile;
    const [answer] = await ask("open", { url: new URL(file.data, location.href).href, meta: file.meta });
    return { ...file, ...answer };
  })().catch((error) => {
    opened = undefined;
    throw error;
  }));
