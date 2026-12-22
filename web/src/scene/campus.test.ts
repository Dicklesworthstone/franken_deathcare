/** Geometry checks on the company's buildings. They say nothing about how anything looks. */
import { describe, expect, test } from "bun:test";
import * as THREE from "three";
import { careCenter, crematory, FLOOR, garage } from "./campus";

interface Budget {
  make: typeof careCenter | typeof crematory | typeof garage;
  triangles: number;
  materials: number;
  anchors: string[];
}
const all: [string, Budget][] = [
  ["care centre", { make: careCenter, triangles: 110_000, materials: 26, anchors: ["officeDesk", "arrangementTable", "refrigerator", "receivingDoor0", "receivingDoor1", "workTable"] }],
  ["crematory", { make: crematory, triangles: 40_000, materials: 20, anchors: ["chamber", "stackTop"] }],
  ["garage", { make: garage, triangles: 30_000, materials: 16, anchors: ["workbench"] }],
];
const meshesOf = (root: THREE.Object3D) => {
  const list: THREE.Mesh[] = [];
  root.updateMatrixWorld(true);
  root.traverse((o) => {
    if ((o as THREE.Mesh).isMesh) list.push(o as THREE.Mesh);
  });
  return list;
};
/** Every triangle's corners in the building's own coordinates. */
function* trianglesOf(meshes: THREE.Mesh[]) {
  for (const mesh of meshes) {
    const p = mesh.geometry.getAttribute("position");
    const index = mesh.geometry.index;
    const count = index?.count ?? p.count;
    for (let i = 0; i < count; i += 3) yield [0, 1, 2].map((k) => new THREE.Vector3().fromBufferAttribute(p, index ? index.getX(i + k) : i + k).applyMatrix4(mesh.matrixWorld)) as [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  }
}
/** Names of meshes with any part strictly inside a box of air. */
const inside = (meshes: THREE.Mesh[], box: THREE.Box3) => {
  let hits = 0;
  const t = new THREE.Triangle();
  for (const corners of trianglesOf(meshes)) {
    t.set(...corners);
    if (box.intersectsTriangle(t)) hits++;
  }
  return hits;
};
const air = (x0: number, x1: number, y0: number, y1: number, z0: number, z1: number) => new THREE.Box3(new THREE.Vector3(x0, y0, z0), new THREE.Vector3(x1, y1, z1));

describe.each(all)("%s", (_, budget) => {
  const built = budget.make();
  const meshes = meshesOf(built.group);

  test("has finite, non-degenerate triangles with normals and texture coordinates", () => {
    expect(meshes.length).toBeGreaterThan(0);
    let notFinite = 0;
    let flat = 0;
    let badNormals = 0;
    for (const { geometry } of meshes) {
      const p = geometry.getAttribute("position");
      const n = geometry.getAttribute("normal");
      const uv = geometry.getAttribute("uv");
      expect((geometry.index?.count ?? p.count) % 3).toBe(0);
      expect([n.count, uv.count]).toEqual([p.count, p.count]);
      for (const a of [p, n, uv]) for (const v of a.array) if (!Number.isFinite(v)) notFinite++;
      for (let i = 0; i < n.count; i++) if (Math.abs(Math.hypot(n.getX(i), n.getY(i), n.getZ(i)) - 1) > 0.01) badNormals++;
    }
    const t = new THREE.Triangle();
    // Twice the area, in square metres.
    for (const corners of trianglesOf(meshes)) if (t.set(...corners).getArea() < 0.5e-8) flat++;
    expect({ notFinite, flat, badNormals }).toEqual({ notFinite: 0, flat: 0, badNormals: 0 });
  });

  test("stands on the ground", () => {
    const low = new THREE.Box3().setFromObject(built.group).min.y;
    expect(low).toBeGreaterThanOrEqual(-0.6);
    expect(low).toBeLessThanOrEqual(0.01);
  });

  test("is within its triangle and material budgets", () => {
    let triangles = 0;
    for (const _t of trianglesOf(meshes)) triangles++;
    expect(triangles).toBeLessThanOrEqual(budget.triangles);
    expect(new Set(meshes.map((m) => m.material)).size).toBeLessThanOrEqual(budget.materials);
  });

  test("names its anchors and lamps, and keeps its roofs in groups of their own", () => {
    for (const name of budget.anchors) {
      const at = (built.anchors as Record<string, unknown>)[name] as number[];
      expect(at).toHaveLength(3);
      expect(at.every(Number.isFinite)).toBe(true);
    }
    expect(built.anchors.lights.length).toBeGreaterThan(5);
    for (const roof of Object.values(built.roofs)) {
      expect(roof.parent).toBe(built.group);
      expect(meshesOf(roof).length).toBeGreaterThan(0);
    }
  });
});

describe("room left for the machines", () => {
  test("nothing stands where the refrigerator and its front floor go", () => {
    const meshes = meshesOf(careCenter().group);
    expect(inside(meshes, air(11.91, 14.09, FLOOR + 0.02, FLOOR + 2.39, -11.28, -8.62))).toBe(0);
    expect(inside(meshes, air(11.81, 14.19, FLOOR + 0.02, FLOOR + 2.39, -8.59, -5.41))).toBe(0);
  });
  test("nothing stands where the chamber and hoist go", () => {
    expect(inside(meshesOf(crematory().group), air(-1.59, 1.59, FLOOR + 0.02, FLOOR + 3.79, -11.59, -7.21))).toBe(0);
  });
  test("the receiving doorways and garage bays 0 and 1 are clear to walk through", () => {
    const care = meshesOf(careCenter().group);
    for (const x of [10, 16]) expect(inside(care, air(x - 1.4, x + 1.4, FLOOR + 0.02, FLOOR + 2.9, -0.7, 0.3))).toBe(0);
    const cars = meshesOf(garage().group);
    for (const x of [-3.65, 0]) expect(inside(cars, air(x - 1.35, x + 1.35, FLOOR + 0.02, FLOOR + 2.55, -0.7, 0.3))).toBe(0);
  });
  test("the office has two screens with texture coordinates from 0 to 1", () => {
    const { group } = careCenter();
    for (const name of ["screen0", "screen1"]) {
      const g = (group.getObjectByName(name) as THREE.Mesh<THREE.PlaneGeometry>).geometry;
      expect([g.parameters.width, g.parameters.height]).toEqual([0.6, 0.34]);
      expect([...new Set(g.getAttribute("uv").array)].sort()).toEqual([0, 1]);
    }
  });
});
