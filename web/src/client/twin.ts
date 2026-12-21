/** Runs the national twin off the page's main thread, one question at a time and in order. */
import { Twin, type Event, type Meta, type Outcome, type Recovery } from "../model/twin";

export interface Questions {
  open: { ask: { url: string; meta: Meta }; answer: { lat: Int32Array; lon: Int32Array; stations: Record<Hazard, [lat: Int32Array, lon: Int32Array]>; links: number } };
  apply: { ask: { event: Event }; answer: { outcome: Outcome; state: Uint8Array } };
  /** What each day of the winter does, under one rule. */
  season: { ask: { kind: Hazard; threshold: number }; answer: { out: number[]; closed: number[] } };
  /** Each station's reading for a day. */
  readings: { ask: { kind: Hazard; day: number }; answer: { values: Int8Array } };
  recover: { ask: { extra: number }; answer: { recovery: Recovery; share: Uint8Array } };
  sweep: { ask: { counties: number }; answer: { out: number[] } };
  circles: { ask: { km: number; lat: number[]; lon: number[] }; answer: { out: number[] } };
}
export type Hazard = "cold" | "snow";
export type Op = keyof Questions;
export type Asked = { [K in Op]: { n: number; op: K } & Questions[K]["ask"] }[Op];
export type Answered = { n: number; ms: number; value?: unknown; error?: string };

let twin: Twin | undefined;
const ready = () => {
  if (!twin) throw Error("The twin isn’t loaded");
  return twin;
};

async function answer(q: Asked): Promise<[value: Questions[Op]["answer"], move?: ArrayBufferLike[]]> {
  switch (q.op) {
    case "open": {
      const response = await fetch(q.url);
      if (!response.ok || !response.body) throw Error(`The twin's file answered ${response.status}`);
      const bytes = await new Response(response.body.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
      twin = new Twin(new Uint8Array(bytes), q.meta);
      const { lat, lon, stations, links } = twin;
      return [{ lat, lon, stations, links }];
    }
    case "apply": {
      const outcome = ready().apply(q.event);
      const state = ready().state.slice();
      return [{ outcome, state }, [state.buffer]];
    }
    case "season": {
      const days = Array.from({ length: ready().meta.days }, (_, day) => ready().apply({ kind: q.kind, threshold: q.threshold, day }));
      return [{ out: days.map((d) => d.out), closed: days.map((d) => d.closed) }];
    }
    case "readings":
      return [{ values: ready().readings(q.kind, q.day) }];
    case "recover": {
      const recovery = ready().recover(q.extra);
      const share = ready().share.slice();
      return [{ recovery, share }, [share.buffer]];
    }
    case "sweep":
      return [{ out: Array.from({ length: q.counties }, (_, c) => ready().loseCounty(c)) }];
    case "circles":
      return [{ out: q.lat.map((lat, i) => ready().loseCircle(lat, q.lon[i]!, q.km)) }];
  }
}

let queue: Promise<unknown> = Promise.resolve();
addEventListener("message", ({ data }: MessageEvent<Asked>) => {
  queue = queue.then(async () => {
    try {
      const from = performance.now();
      const [value, move] = await answer(data);
      postMessage({ n: data.n, ms: performance.now() - from, value } satisfies Answered, { transfer: (move ?? []) as ArrayBuffer[] });
    } catch (error) {
      postMessage({ n: data.n, ms: 0, error: error instanceof Error ? error.message : String(error) } satisfies Answered);
    }
  });
});
