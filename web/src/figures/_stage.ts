/** The page's side of src/client/stage.ts: hands a canvas to a worker and keeps it sized, awake only while it can be seen. */
import { moduleUrl } from "../client/engine";
import type { Says, Size, Start, Told } from "../client/stage";
import { reduced } from "./lib";

/** A phone, or anything else worked by touch, gets the lighter drawing. */
export const rich = () => !matchMedia("(max-width: 860px)").matches && !matchMedia("(pointer: coarse)").matches;

export interface Stage {
  tell(message: Told, move?: Transferable[]): void;
  /** Whether the reader has asked it to move, which is reason enough even where motion is reduced. */
  ask(on: boolean): void;
  stop(): void;
}
/**
 * Starts a scene on `canvas`, sized by `box`. `hear` gets everything it says. Rejects when the browser
 * can't draw from a worker or the scene doesn't start; the photograph under the canvas then stays.
 * A scene that stops later says so with `error`, and nothing more comes from it.
 */
export function stage(canvas: HTMLCanvasElement, box: HTMLElement, what: Pick<Start, "town" | "bench">, hear: (message: Says) => void, asked = false): Promise<Stage> {
  if (typeof canvas.transferControlToOffscreen !== "function") return Promise.reject(Error("this browser has no canvas for workers"));
  const fine = rich();
  const most = fine ? 1.5 : 1.75;
  const size = (): Size => [box.clientWidth, box.clientHeight, Math.min(devicePixelRatio || 1, most)];
  const worker = new Worker(moduleUrl("stage"), { type: "module" });
  const tell: Stage["tell"] = (message, move = []) => worker.postMessage(message, move);
  const paper = canvas.transferControlToOffscreen();
  tell({ start: { canvas: paper, works: moduleUrl("works"), size: size(), rich: fine, calm: reduced, ...what } }, [paper]);
  return new Promise((done, fail) => {
    let shown = false;
    let going = false;
    const wake = () => {
      const run = shown && !document.hidden && (asked || !reduced);
      if (run !== going) tell({ run: (going = run) });
    };
    const sight = new IntersectionObserver((seen) => {
      shown = seen.at(-1)!.isIntersecting;
      wake();
    });
    const grown = new ResizeObserver(() => box.clientWidth && box.clientHeight && tell({ size: size() }));
    const stop = () => {
      sight.disconnect();
      grown.disconnect();
      document.removeEventListener("visibilitychange", wake);
      worker.terminate();
    };
    let started = false;
    const over = (error: string) => {
      stop();
      if (started) hear({ error });
      else fail(Error(error));
    };
    worker.onerror = (e) => over(e.message || "the scene's worker did not start");
    worker.onmessage = ({ data }: MessageEvent<Says>) => {
      if ("ready" in data) {
        sight.observe(box);
        grown.observe(box);
        document.addEventListener("visibilitychange", wake);
        const ask = (on: boolean) => {
          asked = on;
          wake();
        };
        started = true;
        done({ tell, stop, ask });
      } else if ("error" in data) over(data.error);
      else hear(data);
    };
  });
}
