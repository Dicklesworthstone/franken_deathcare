/** The first legal-clock calculation reads the entire time-zone table. Keep it off the UI thread. */
import { bind, timed, type Ask } from "./engine";
import type { Answer, request } from "../figures/wait";

export interface ClockQuery {
  n: number;
  question: NonNullable<ReturnType<typeof request>>;
  module?: WebAssembly.Module;
}
export type ClockReply = { n: number; answer: Answer; ms: number } | { n: number; error: string };

let ask: Ask | undefined;
addEventListener("message", ({ data }: MessageEvent<ClockQuery>) => {
  const { n, question, module } = data;
  try {
    if (module) ask = bind(module);
    if (!ask || question.op !== "clock") throw Error("Invalid clock request");
    const [answer, ms] = timed<Answer>(ask, question);
    postMessage({ n, answer, ms } satisfies ClockReply);
  } catch (error) {
    postMessage({ n, error: error instanceof Error ? error.message : String(error) } satisfies ClockReply);
  }
});
