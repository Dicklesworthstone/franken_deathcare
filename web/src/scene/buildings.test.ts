/** Geometry checks on the buildings. They say nothing about how anything looks. */
import { describe, expect, test } from "bun:test";
import type * as THREE from "three";
import { church, examiner, hospice, hospital, house, nursingHome, shop } from "./buildings";

interface Budget {
  make: () => THREE.Group;
  triangles: number;
  materials: number;
}
const houses = ([0, 1, 2, 3, 4, 5] as const).map((v): [string, Budget] => [`house ${v}`, { make: () => house(v), triangles: 9_000, materials: 9 }]);
const shops = ([0, 1, 2, 3] as const).map((v): [string, Budget] => [`shop ${v}`, { make: () => shop(v), triangles: 9_000, materials: 16 }]);
const all: [string, Budget][] = [
  ...houses,
  ...shops,
  ["hospital", { make: hospital, triangles: 60_000, materials: 20 }],
  ["hospice", { make: hospice, triangles: 25_000, materials: 15 }],
  ["nursing home", { make: nursingHome, triangles: 35_000, materials: 15 }],
  ["examiner", { make: examiner, triangles: 25_000, materials: 17 }],
  ["church", { make: church, triangles: 15_000, materials: 10 }],
];

describe.each(all)("%s", (_, budget) => {
  const meshes = budget.make().children as THREE.Mesh[];

  test("has finite, non-degenerate triangles with normals and texture coordinates", () => {
    expect(meshes.length).toBeGreaterThan(0);
    let notFinite = 0;
    let flat = 0;
    let badNormals = 0;
    for (const { geometry } of meshes) {
      const p = geometry.getAttribute("position");
      const n = geometry.getAttribute("normal");
      const uv = geometry.getAttribute("uv");
      expect(p.count % 3).toBe(0);
      expect([n.count, uv.count]).toEqual([p.count, p.count]);
      for (const a of [p, n, uv]) for (const v of a.array) if (!Number.isFinite(v)) notFinite++;
      for (let i = 0; i < n.count; i++) if (Math.abs(Math.hypot(n.getX(i), n.getY(i), n.getZ(i)) - 1) > 0.01) badNormals++;
      for (let i = 0; i < p.count; i += 3) {
        const [ux, uy, uz] = [p.getX(i + 1) - p.getX(i), p.getY(i + 1) - p.getY(i), p.getZ(i + 1) - p.getZ(i)];
        const [vx, vy, vz] = [p.getX(i + 2) - p.getX(i), p.getY(i + 2) - p.getY(i), p.getZ(i + 2) - p.getZ(i)];
        // Twice the area, in square metres.
        if (Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx) < 1e-8) flat++;
      }
    }
    expect({ notFinite, flat, badNormals }).toEqual({ notFinite: 0, flat: 0, badNormals: 0 });
  });

  test("stands on the ground", () => {
    let low = Infinity;
    for (const { geometry } of meshes) {
      const p = geometry.getAttribute("position");
      for (let i = 0; i < p.count; i++) low = Math.min(low, p.getY(i));
    }
    expect(low).toBeGreaterThanOrEqual(-0.6);
    expect(low).toBeLessThanOrEqual(0.01);
  });

  test("is within its triangle and material budgets", () => {
    const triangles = meshes.reduce((sum, m) => sum + m.geometry.getAttribute("position").count / 3, 0);
    expect(triangles).toBeLessThanOrEqual(budget.triangles);
    expect(meshes.length).toBeLessThanOrEqual(budget.materials);
  });
});
