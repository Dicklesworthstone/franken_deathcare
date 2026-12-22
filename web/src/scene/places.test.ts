import { expect, test } from "bun:test";
import * as THREE from "three";
import { church, examiner, hospice, hospital, house, nursingHome, shop } from "./buildings";
import { corners, stops } from "./drives";
import * as land from "./land";
import { buildings, churchAt, driveOf, facing, houses, lampsOf, onBend, paved, placesOf, reach, SHOPS, shops, streetOf, streets, treesOf, within } from "./places";

const [trees, lamps] = [treesOf(), lampsOf()];
const at = (list: { x: number; z: number }[]) => list.map((t) => `${t.x.toFixed(1)}, ${t.z.toFixed(1)}`);
const sizeOf = (model: THREE.Object3D) => new THREE.Box3().setFromObject(model);

test("every model keeps to the ground set aside for it", () => {
  for (const v of [0, 1, 2, 3, 4, 5] as const) {
    const [box, [left, right, back, front]] = [sizeOf(house(v)), reach[v]];
    expect([v, -box.min.x <= left, box.max.x <= right, -box.min.z <= back, box.max.z <= front]).toEqual([v, true, true, true, true]);
  }
  const lots = buildings.slice(houses.length);
  shops.forEach(([v, x], i) => {
    const [box, [x0, x1, z0, z1]] = [sizeOf(shop(v)), lots[i]!];
    expect([v, x + box.min.x >= x0 - 0.1, x + box.max.x <= x1 + 0.1, SHOPS + box.min.z >= z0 - 0.1, SHOPS + box.max.z <= z1 + 0.1]).toEqual([v, true, true, true, true]);
  });
  const big = [nursingHome, hospice, hospital, examiner, church];
  const spots: { x: number; z: number; turn?: number }[] = [placesOf.nursing, placesOf.hospice, placesOf.hospital, placesOf.examiner, churchAt];
  big.forEach((make, i) => {
    const model = make();
    const { x, z, turn } = spots[i]!;
    model.position.set(x, 0, z);
    model.rotation.y = turn ?? 0;
    model.updateMatrixWorld(true);
    // The care centre, the garage and the crematory come before these.
    const [box, [x0, x1, z0, z1]] = [sizeOf(model), lots[shops.length + 3 + i]!];
    expect([make.name, box.min.x > x0 - 0.1, box.max.x < x1 + 0.1, box.min.z > z0 - 0.1, box.max.z < z1 + 0.1]).toEqual([make.name, true, true, true, true]);
  });
}, 60_000);

test("houses stand apart, behind the sidewalk, and no drive runs into a neighbour", () => {
  const walls = buildings.slice(0, houses.length);
  const others = buildings.slice(houses.length + shops.length);
  walls.forEach((lot, i) => {
    const name = houses[i]!.join(" ");
    const [x0, x1, z0, z1] = lot;
    const clash = ([a0, a1, b0, b1]: typeof lot, room: number) => x0 < a1 + room && a0 < x1 + room && z0 < b1 + room && b0 < z1 + room;
    // The sidewalk's far edge is 3.7 m from the kerb.
    expect([name, streets.filter((s) => clash(s, 3.6))]).toEqual([name, []]);
    expect([name, [...walls.filter((_, k) => k !== i), ...others].filter((w) => clash(w, 0.8))]).toEqual([name, []]);
    expect([name, paved.filter((d, k) => k !== i && clash(d, 0))]).toEqual([name, []]);
  });
});

test("a ranch's drive ends at its garage door, and the others pass beside the house", () => {
  for (const h of houses) {
    const { at: middle, width } = driveOf(h);
    const local = (middle - h[1]) * facing(h);
    if (h[0] === 3) expect([Math.abs(local - 5.2) < 0.01, width > 4.9]).toEqual([true, true]);
    else expect(Math.abs(local) - width / 2).toBeGreaterThanOrEqual(reach[h[0]][1]);
    expect((streetOf(h) - h[2]) * facing(h)).toBeGreaterThan(8);
  }
});

test("nothing grows in a building, a drive or a street, and no lamp stands in one", () => {
  expect(at(trees.filter((t) => within(buildings, t.x, t.z, 2) || within(paved, t.x, t.z, 0.5) || within(streets, t.x, t.z, 0.3)))).toEqual([]);
  expect(at(lamps.filter((l) => within(buildings, l.x, l.z, 0.5) || within(paved, l.x, l.z, 0.1) || within(streets, l.x, l.z, 0.3)))).toEqual([]);
  expect(at([...trees, ...lamps].filter((p) => onBend(p.x, p.z)))).toEqual([]);
  // It is still a town with trees and lit streets.
  expect(trees.length).toBeGreaterThan(600);
  expect(lamps.length).toBeGreaterThan(55);
});

test("in the cemetery the lane and the open grave are left clear", () => {
  const near = trees.filter((t) => t.x > 40 && t.x < 150 && t.z < -40 && t.z > -125);
  expect(near.length).toBeGreaterThan(15);
  expect(at(near.filter((t) => land.fromLane(t.x, t.z) < 2.4 || Math.hypot(t.x - land.plot.x, t.z - land.plot.z) < 6))).toEqual([]);
});

test("the vans have room on every road they take", () => {
  const posts = [...trees, ...lamps];
  for (const place of Object.keys(stops))
    for (const [back, van] of [[false, 0], [true, 0], [false, 1], [true, 1]] as const) {
      const way = corners(place, back, van);
      way.slice(1).forEach(([x1, z1], i) => {
        const [x0, z0] = way[i]!;
        const long = (x1 - x0) ** 2 + (z1 - z0) ** 2;
        const close = posts.filter((p) => {
          const t = Math.min(1, Math.max(0, ((p.x - x0) * (x1 - x0) + (p.z - z0) * (z1 - z0)) / long));
          return Math.hypot(p.x - x0 - t * (x1 - x0), p.z - z0 - t * (z1 - z0)) < 1.7;
        });
        expect([place, back, van, at(close)]).toEqual([place, back, van, []]);
      });
    }
});
