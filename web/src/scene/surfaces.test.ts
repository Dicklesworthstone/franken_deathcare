import { expect, test } from "bun:test";
import { bark } from "./leaves";
import { fineness, surfaces } from "./surfaces";

/** Mean brightness of each quarter of a picture, top to bottom. */
const quarters = (map: { image: { data: Uint8Array; width: number; height: number } }) => {
  const { data, width, height } = map.image;
  return [0, 1, 2, 3].map((q) => {
    let sum = 0;
    const [from, to] = [(q * height * width) / 4, ((q + 1) * height * width) / 4];
    for (let i = from; i < to; i++) sum += data[i * 4]! + data[i * 4 + 1]! + data[i * 4 + 2]!;
    return sum / (3 * (to - from));
  });
};

test("a coarse surface is a smaller picture of the same stuff, with nothing missing", () => {
  fineness(256);
  for (const kind of [0, 2, 4, 5]) {
    const map = bark(kind).map as never as Parameters<typeof quarters>[0];
    expect(map.image.width).toBe(256);
    for (const q of quarters(map)) expect(q).toBeGreaterThan(35);
  }
  for (const make of [surfaces.turf, surfaces.webbing]) {
    const [least, most] = [Math.min, Math.max].map((f) => f(...quarters(make().map as never)));
    expect(least! / most!).toBeGreaterThan(0.7);
  }
  fineness(512);
}, 30_000);
