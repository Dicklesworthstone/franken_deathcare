import { expect, test } from "bun:test";
import { join } from "node:path";
import { corners, stalls, stops } from "./drives";
import { across, HALF, up } from "./land";
import { onBend, paved, streets, within } from "./places";
import { Works } from "./works";

const works = new Works(new WebAssembly.Module(await Bun.file(join(import.meta.dir, "../../works/pkg/works.wasm")).bytes()));
type Frame = Record<"x" | "z" | "heading" | "speed" | "spin0" | "progress" | "steerLeft" | "steerRight", number>;
/** One drive from end to end, thirty times a second. */
function record(way: ReturnType<typeof corners>) {
  const van = works.machine("van").course(way);
  van.set("cruise", 11.5).set("go", 1);
  const frames = [{ ...van.state }];
  do frames.push({ ...van.step(1 / 30) });
  while ((frames.length < 30 || van.state.going) && frames.length < 3600);
  if (van.state.going) throw Error("the van never arrived");
  return frames as Frame[];
}
/** On the road's part of a block's corner, where the kerb runs round. */
const onCorner = (x: number, z: number) =>
  up.some((u) =>
    across.some((a) => {
      const [i, k] = [Math.abs(x - u) - HALF, Math.abs(z - a) - HALF];
      return i >= 0 && k >= 0 && i < 5 && k < 5 && Math.hypot(5 - i, 5 - k) > 5;
    }),
  );
/** The concrete in front of the garage, which the paved areas leave out. */
const apron: [number, number, number, number] = [49.6, 62.4, 12, 20.7];
const onRoad = (x: number, z: number) => within([...paved, ...streets, apron], x, z, 0.02) || onCorner(x, z) || onBend(x, z);
/** The van's middle is this far ahead of its back axle, which is what stops on the mark. */
const AHEAD = 1.515;

for (const place of Object.keys(stops))
  for (const [back, number] of [[false, 0], [true, 0], [false, 1], [true, 1]] as const)
    test(`van ${number + 1} drives ${back ? "home from" : "to"} the ${place}`, () => {
      const drive = record(corners(place, back, number));
      expect(drive.length / 30).toBeGreaterThan(12);
      expect(drive.length / 30).toBeLessThan(75);
      const [from, to] = [drive[0]!, drive.at(-1)!];
      expect(to.progress).toBeGreaterThan(0.995);
      const [a, b] = back ? [stops[place]!, stalls[number]!] : [stalls[number]!, stops[place]!];
      expect(Math.hypot(from.x - a[0], from.z - a[1])).toBeCloseTo(AHEAD, 1);
      expect(Math.hypot(to.x - b[0], to.z - b[1])).toBeCloseTo(AHEAD, 0);
      expect(to.speed).toBeLessThan(0.05);
      let [length, fastest, sharpest, wheel] = [0, 0, 0, 0];
      const off: string[] = [];
      let before = from;
      for (const p of drive.slice(1)) {
        const step = Math.hypot(p.x - before.x, p.z - before.z);
        length += step;
        fastest = Math.max(fastest, p.speed);
        // Sideways pull in a corner, in metres per second squared: brisk is 3, sliding is 8.
        sharpest = Math.max(sharpest, (Math.abs(Math.atan2(Math.sin(p.heading - before.heading), Math.cos(p.heading - before.heading))) * 30) * p.speed);
        wheel = Math.max(wheel, Math.abs(p.steerLeft), Math.abs(p.steerRight));
        const [hx, hz] = [Math.sin(p.heading), Math.cos(p.heading)];
        // Its sides, from the back bumper to the front one, never cross a kerb.
        for (const along of [-2.5, -1.25, 0, 1.25, 2.5])
          for (const side of [-1, 1]) {
            const [px, pz] = [p.x + hx * along + hz * side, p.z + hz * along - hx * side];
            if (!onRoad(px, pz)) off.push(`${px.toFixed(1)}, ${pz.toFixed(1)}`);
          }
        // On the open streets it stays in the right-hand lane.
        const near = (list: number[], v: number) => list.find((s) => Math.abs(s - v) < HALF);
        const [z, x] = [near(across, p.z), near(up, p.x)];
        if (z !== undefined && Math.abs(hx) > 0.999 && x === undefined) expect((p.z - z) * hx).toBeGreaterThan(0.6);
        if (x !== undefined && Math.abs(hz) > 0.999 && z === undefined) expect((p.x - x) * -hz).toBeGreaterThan(0.6);
        before = p;
      }
      expect(off).toEqual([]);
      expect(fastest).toBeGreaterThan(7);
      expect(sharpest).toBeLessThan(3.6);
      // A minivan's inner front wheel turns about 40 degrees.
      expect((wheel * 180) / Math.PI).toBeLessThan(40);
      // The wheels turned as far as the road went by, to within a corner's difference.
      expect((to.spin0 - from.spin0) * 0.352).toBeGreaterThan(length * 0.9);
      expect((to.spin0 - from.spin0) * 0.352).toBeLessThan(length * 1.1);
    });
