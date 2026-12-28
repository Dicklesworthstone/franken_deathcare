/** Runs the practice company off the page's main thread, one request at a time and in order. */
import { compile } from "./engine";
import { Practice } from "./practice";

export interface Ask {
  n: number;
  op: "night" | "restart" | "move" | "fdcare" | "replayAttempts" | "peek" | "flip" | "mend";
  args: string[];
}
export interface Answer {
  n: number;
  value?: unknown;
  error?: string;
}
type Urls = Record<"company" | "fdcare", string>;

let urls!: Urls;
/** Keeps a download that worked, and forgets one that failed so the next request tries again. */
function once<T>(load: () => Promise<T>) {
  let kept: Promise<T> | undefined;
  return () =>
    (kept ??= load().catch((error) => {
      kept = undefined;
      throw error;
    }));
}
const start = once(() => compile(urls.company).then((m) => new Practice(m)));
const withCli = once(async () => {
  const [p, m] = await Promise.all([start(), compile(urls.fdcare)]);
  p.install(m);
  return p;
});

async function answer({ op, args }: Ask): Promise<unknown> {
  if (op === "fdcare") return (await withCli()).fdcare(args);
  if (op === "replayAttempts") return (await withCli()).replayAttempts();
  const p = await start();
  if (op === "move") return p.move(args[0]!);
  if (op === "peek") return p.peek();
  if (op === "flip") return p.flip(Number(args[0]));
  if (op === "mend") return p.mend();
  if (op === "restart") p.restart();
  return p.night;
}

let queue: Promise<unknown> = Promise.resolve();
addEventListener("message", ({ data }: MessageEvent<Urls | Ask>) => {
  if (!("op" in data)) {
    urls = data;
    return;
  }
  queue = queue.then(async () => {
    try {
      postMessage({ n: data.n, value: await answer(data) } satisfies Answer);
    } catch (error) {
      postMessage({ n: data.n, error: error instanceof Error ? error.message : String(error) } satisfies Answer);
    }
  });
});
