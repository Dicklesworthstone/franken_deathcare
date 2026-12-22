/** Geometry only: nothing here says how the models look. */
import { describe, expect, setDefaultTimeout, test } from "bun:test";
import * as THREE from "three";
import { bench, chairs, columbarium, fence, flagpole, gateway, grave, graveside, lantern, mausoleum, monument, monumentKinds, tent, variants, vaseFlowers } from "./cemetery";

// The first use of each material computes its textures, which is slow on a busy machine.
setDefaultTimeout(60_000);

const meshes = (root: THREE.Object3D) => {
  const list: THREE.Mesh[] = [];
  root.traverse((o) => void ((o as THREE.Mesh).isMesh && list.push(o as THREE.Mesh)));
  return list;
};
const triangles = (root: THREE.Object3D) =>
  meshes(root).reduce((n, m) => n + ((m.geometry.index?.count ?? m.geometry.getAttribute("position").count) / 3) * ((m as THREE.InstancedMesh).count ?? 1), 0);

/** Calls `see` with every vertex where it stands, instances included. */
function eachVertex(root: THREE.Object3D, see: (p: THREE.Vector3) => void) {
  root.updateMatrixWorld(true);
  const p = new THREE.Vector3();
  const each = new THREE.Matrix4();
  for (const m of meshes(root)) {
    const at = m.geometry.getAttribute("position");
    const many = m as THREE.InstancedMesh;
    for (let i = 0; i < (many.isInstancedMesh ? many.count : 1); i++) {
      if (many.isInstancedMesh) many.getMatrixAt(i, each);
      else each.identity();
      each.premultiply(m.matrixWorld);
      for (let v = 0; v < at.count; v++) see(p.fromBufferAttribute(at, v).applyMatrix4(each));
    }
  }
}

/** What is wrong with a model's geometry, in words; empty if nothing is. */
function faults(root: THREE.Object3D, budget = Infinity) {
  const found: string[] = [];
  const list = meshes(root);
  if (!list.length) found.push("no meshes");
  for (const m of list) {
    const g = m.geometry;
    for (const name of ["position", "normal", "uv"]) {
      const a = g.getAttribute(name) as THREE.BufferAttribute | undefined;
      if (!a) found.push(`no ${name}`);
      else if (!(a.array as Float32Array).every(Number.isFinite)) found.push(`${name} not finite`);
    }
    const p = g.getAttribute("position");
    const n = g.getAttribute("normal");
    const corners = g.index ? [...g.index.array] : Array.from({ length: p.count }, (_, i) => i);
    const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    let flat = 0;
    let bare = 0;
    for (let i = 0; i < corners.length; i += 3) {
      a.fromBufferAttribute(p, corners[i]!);
      b.fromBufferAttribute(p, corners[i + 1]!).sub(a);
      c.fromBufferAttribute(p, corners[i + 2]!).sub(a);
      if (!(b.cross(c).lengthSq() > 1e-18)) flat++;
    }
    for (let i = 0; i < n.count; i++) if (!(a.fromBufferAttribute(n, i).lengthSq() > 0.25)) bare++;
    if (flat) found.push(`${flat} degenerate triangles`);
    if (bare) found.push(`${bare} vertices without a normal`);
  }
  let low = Infinity;
  eachVertex(root, (p) => (low = Math.min(low, p.y)));
  if (low > 0.01) found.push(`floats ${low.toFixed(3)} m up`);
  if (triangles(root) > budget) found.push(`${triangles(root)} triangles, over ${budget}`);
  return found;
}

describe("monuments", () => {
  for (const kind of monumentKinds) {
    const budget = kind === "celtic" || kind === "urn" ? 6000 : 2500;
    test(kind, () => {
      expect(variants[kind]).toBeGreaterThanOrEqual(2);
      for (let v = 0; v < variants[kind]; v++) {
        const g = monument(kind, v);
        expect(faults(g, budget)).toEqual([]);
        // One mesh for each material.
        expect(new Set(meshes(g).map((m) => m.material)).size).toBe(meshes(g).length);
      }
    });
  }
});

describe("the park", () => {
  const rest: [string, () => THREE.Group, number?][] = [
    ["gateway", () => gateway(3.2)],
    ["narrow gateway without the arch", () => gateway(2.4, false)],
    ["lantern", lantern],
    ["mausoleum", mausoleum, 30_000],
    ["columbarium", columbarium],
    ["graveside", graveside],
    ["tent", tent],
    ["chairs", chairs],
    ["teak bench", () => bench(0)],
    ["granite bench", () => bench(1)],
    ["flagpole", flagpole],
    ...[0, 1, 2, 3].map((v) => [`flowers ${v}`, () => vaseFlowers(v), 1500] as [string, () => THREE.Group, number]),
  ];
  for (const [name, make, budget] of rest) test(name, () => expect(faults(make(), budget)).toEqual([]));

  for (const head of ["spear", "quatrefoil"] as const)
    test(`120 m of ${head} fence`, () => {
      const g = fence([[0, 0], [120, 0]], head);
      expect(faults(g, 119_999)).toEqual([]);
      const named = (n: string) => g.getObjectByName(n) as THREE.InstancedMesh;
      expect(named("pickets").isInstancedMesh).toBe(true);
      expect(named("posts").isInstancedMesh).toBe(true);
      expect(named("posts").count).toBe(51);
    });

  test("a fence follows its polyline", () => {
    const box = new THREE.Box3();
    eachVertex(fence([[0, 0], [5, 0], [5, 7]]), (p) => box.expandByPoint(p));
    expect(box.max.x).toBeCloseTo(5, 0);
    expect(box.max.z).toBeCloseTo(7, 0);
    expect(box.max.y).toBeGreaterThan(1.45);
    expect(box.max.y).toBeLessThan(1.65);
  });

  test("nothing stands over the open grave", () => {
    let deepest = 0;
    const set = graveside();
    eachVertex(set, (p) => (deepest = Math.min(deepest, p.y)));
    // Whole triangles, because a board laid across would have no corner over the opening.
    const [x, z] = [grave.length / 2 - 0.005, grave.width / 2 - 0.005];
    const open = new THREE.Box3(new THREE.Vector3(-x, 0.001, -z), new THREE.Vector3(x, 3, z));
    const t = new THREE.Triangle();
    let inside = 0;
    for (const m of meshes(set)) {
      expect((m as THREE.InstancedMesh).isInstancedMesh).toBeFalsy();
      const p = m.geometry.getAttribute("position");
      const corners = m.geometry.index;
      const at = (i: number) => new THREE.Vector3().fromBufferAttribute(p, corners ? corners.getX(i) : i).applyMatrix4(m.matrixWorld);
      for (let i = 0; i < (corners?.count ?? p.count); i += 3) if (open.intersectsTriangle(t.set(at(i), at(i + 1), at(i + 2)))) inside++;
    }
    expect(inside).toBe(0);
    expect(deepest).toBeCloseTo(-grave.depth, 1);
  });

  test("the flag is a grid fine enough to move", () => {
    const flag = flagpole().getObjectByName("flag") as THREE.Mesh<THREE.PlaneGeometry>;
    expect(flag.geometry.parameters.widthSegments).toBeGreaterThanOrEqual(24);
    expect(flag.geometry.parameters.heightSegments).toBeGreaterThanOrEqual(14);
  });

  test("the same call gives the same shape", () => {
    for (const make of [() => monument("serpentine", 1), () => monument("urn", 0), () => vaseFlowers(2), graveside]) {
      const corners = () => meshes(make()).map((m) => [...m.geometry.getAttribute("position").array]);
      expect(corners()).toEqual(corners());
    }
  });
});
