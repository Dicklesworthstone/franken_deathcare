import { describe, expect, setDefaultTimeout, test } from "bun:test";
import * as THREE from "three";
import { car, carSpecs, hearse, van, vanFar, type Vehicle } from "./vehicles";

// The paint textures take a while to draw on a busy machine.
setDefaultTimeout(60_000);

function meshes(root: THREE.Object3D) {
  const list: THREE.Mesh[] = [];
  root.traverse((o) => {
    if ((o as THREE.Mesh).isMesh) list.push(o as THREE.Mesh);
  });
  return list;
}
const triangles = (root: THREE.Object3D) => meshes(root).reduce((n, m) => n + m.geometry.getAttribute("position").count / 3, 0);
const materials = (root: THREE.Object3D) => new Set(meshes(root).map((m) => m.material)).size;
/** Every vertex in the root's frame. */
function points(root: THREE.Object3D) {
  root.updateWorldMatrix(true, true);
  const out: THREE.Vector3[] = [];
  for (const m of meshes(root)) {
    const p = m.geometry.getAttribute("position");
    for (let i = 0; i < p.count; i++) out.push(new THREE.Vector3().fromBufferAttribute(p, i).applyMatrix4(m.matrixWorld));
  }
  return out;
}
const bounds = (root: THREE.Object3D) => new THREE.Box3().setFromPoints(points(root));
function expectFinite(root: THREE.Object3D) {
  for (const m of meshes(root))
    for (const name of ["position", "normal", "uv"]) {
      const a = m.geometry.getAttribute(name);
      expect(a).toBeDefined();
      expect(Array.from(a.array as Float32Array).every(Number.isFinite)).toBe(true);
    }
}
const near = (got: number, want: number) => expect(Math.abs(got - want) / want).toBeLessThanOrEqual(0.03);
/** Length, height and the width below the mirrors. */
function expectSize(root: THREE.Object3D, length: number, width: number, height: number) {
  const all = bounds(root);
  near(all.max.z - all.min.z, length);
  near(all.max.y, height);
  const low = new THREE.Box3().setFromPoints(points(root).filter((p) => p.y > 0.2 && p.y < 0.85));
  near(low.max.x - low.min.x, width);
}
function expectWheels(v: Vehicle, wheelbase: number, front: number, rear: number, radius: number) {
  const want = [
    [front / 2, wheelbase / 2],
    [-front / 2, wheelbase / 2],
    [rear / 2, -wheelbase / 2],
    [-rear / 2, -wheelbase / 2],
  ] as const;
  v.wheels.forEach((w, i) => {
    expect(w.parent).toBe(v.group);
    expect(w.position.x).toBeCloseTo(want[i]![0], 3);
    expect(w.position.y).toBeCloseTo(radius, 3);
    expect(w.position.z).toBeCloseTo(want[i]![1], 3);
    const b = bounds(w);
    expect(Math.abs(b.min.y)).toBeLessThanOrEqual(0.005);
    // The geometry is centred on the hub, so the wheel spins true.
    expect(Math.abs((b.min.y + b.max.y) / 2 - radius)).toBeLessThanOrEqual(0.005);
    expect(Math.abs((b.min.z + b.max.z) / 2 - want[i]![1])).toBeLessThanOrEqual(0.005);
  });
}
function expectLamps(v: Vehicle) {
  const groups = Object.values(v.lamps);
  expect(groups).toHaveLength(5);
  const lampMaterials = groups.map((g) => {
    const used = new Set(meshes(g).map((m) => m.material as THREE.Material));
    expect(used.size).toBe(1);
    return [...used][0]!;
  });
  expect(new Set(lampMaterials).size).toBe(5);
  const lit = new Set<THREE.Material>(lampMaterials);
  for (const m of meshes(v.group)) {
    let p: THREE.Object3D | null = m;
    while (p && !groups.includes(p as THREE.Group)) p = p.parent;
    if (!p) expect(lit.has(m.material as THREE.Material)).toBe(false);
  }
}

describe("van", () => {
  const v = van();
  test("geometry is finite", () => expectFinite(v.group));
  test("wheels stand on the ground at the stated wheelbase and tracks", () => expectWheels(v, 3.03, 1.6, 1.61, 0.352));
  test("size is as stated", () => expectSize(v.group, 5.15, 1.92, 1.76));
  test("keeps to its budget", () => {
    expect(triangles(v.group)).toBeLessThanOrEqual(60_000);
    expect(materials(v.group)).toBeLessThanOrEqual(22);
    // One mesh is one draw call.
    expect(meshes(v.group).length).toBeLessThanOrEqual(34);
  });
  test("has its own lamp materials, also against another van", () => {
    expectLamps(v);
    const other = van();
    expect(meshes(other.lamps.head)[0]!.material).not.toBe(meshes(v.lamps.head)[0]!.material);
  });
  test("front callipers are apart from the wheels, at the hubs", () => {
    expect(v.group.getObjectByName("rearCallipers")!.parent).toBe(v.group);
    v.steering.forEach((s, i) => {
      expect(s.parent).toBe(v.group);
      expect(s.position.equals(v.wheels[i]!.position)).toBe(true);
      expect(meshes(s).length).toBe(1);
    });
  });
  test("the tail door opens up and back with positive angles, and closes again", () => {
    const door = v.tailgate.getObjectByName("tailDoor")!;
    const shut = bounds(door);
    v.update(1.4);
    const open = bounds(door);
    expect(open.min.y).toBeGreaterThan(shut.min.y + 0.7);
    expect(open.min.z).toBeLessThan(shut.min.z - 0.6);
    expectFinite(v.group);
    v.update(0);
    expect(bounds(door).min.y).toBeCloseTo(shut.min.y, 5);
  });
  test("is the same every time", () => {
    const [a, b] = [points(van().group), points(van().group)];
    expect(a.length).toBe(b.length);
    expect(a.every((p, i) => p.equals(b[i]!))).toBe(true);
  });
});

describe("vanFar", () => {
  const v = vanFar();
  test("geometry is finite", () => expectFinite(v.group));
  test("wheels match the near van", () => expectWheels(v, 3.03, 1.6, 1.61, 0.352));
  test("size is as stated", () => expectSize(v.group, 5.15, 1.92, 1.76));
  test("keeps to its budget", () => {
    expect(triangles(v.group)).toBeLessThanOrEqual(7_000);
    expect(materials(v.group)).toBeLessThanOrEqual(8);
  });
  test("lamps and tail door are there", () => {
    expectLamps(v);
    expect(meshes(v.tailgate).length).toBeGreaterThan(0);
  });
});

describe("hearse", () => {
  const v = hearse();
  test("geometry is finite", () => expectFinite(v.group));
  test("wheels stand on the ground 3.4 m apart", () => expectWheels(v, 3.4, 1.64, 1.65, 0.365));
  test("is 6.4 m long", () => expectSize(v.group, 6.4, 1.95, 1.88));
  test("keeps to its budget", () => expect(triangles(v.group)).toBeLessThanOrEqual(40_000));
  test("has its own lamp materials", () => expectLamps(v));
});

const parkedCars = [
  [0, "saloon", 4.72, 1.83, 1.45],
  [1, "small SUV", 4.5, 1.86, 1.68],
  [2, "pickup", 5.36, 1.96, 1.9],
  [3, "estate", 4.76, 1.83, 1.48],
] as const;
describe.each(parkedCars.flatMap((c) => [[...c, "", 12_000, 9], [...c, " close by", 34_000, 10]] as const))("car %i, %s, %d by %d by %d%s", (which, _, length, width, height, close, budget, kinds) => {
  const g = car(which, close !== "");
  test("geometry is finite", () => expectFinite(g));
  test("size is as stated", () => expectSize(g, length, width, height));
  test("four tyres touch the ground at the corners", () => {
    const s = carSpecs[which]!;
    const low = points(g).filter((p) => p.y < 0.005);
    expect(Math.min(...points(g).map((p) => p.y))).toBeGreaterThanOrEqual(-0.005);
    for (const [x, z] of [[1, 1], [-1, 1], [1, -1], [-1, -1]] as const) {
      const here = low.filter((p) => Math.sign(p.x) === x && Math.sign(p.z) === z);
      expect(here.length).toBeGreaterThan(0);
      const zs = here.map((p) => p.z);
      expect(Math.abs((Math.min(...zs) + Math.max(...zs)) / 2 - (z * s.wheelbase) / 2)).toBeLessThanOrEqual(0.005);
    }
  });
  test("keeps to its budget", () => {
    expect(triangles(g)).toBeLessThanOrEqual(budget);
    expect(materials(g)).toBeLessThanOrEqual(kinds);
  });
});
