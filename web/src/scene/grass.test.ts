import { expect, test } from "bun:test";
import * as THREE from "three";
import { grass } from "./grass";

const lawn = { middle: [1, -2] as [number, number], full: 2, last: 4, thick: 90, covered: [[0, 2, -3, -1]] as [number, number, number, number][] };
const made = grass(lawn);
const at = made.group.children.flatMap((o) => {
  const mesh = o as THREE.InstancedMesh;
  const m = new THREE.Matrix4();
  return Array.from({ length: mesh.count }, (_, i) => {
    mesh.getMatrixAt(i, m);
    return new THREE.Vector3().setFromMatrixPosition(m);
  });
});

test("nothing grows through what covers the lawn, or past its edge", () => {
  expect(at.length).toBe(made.tufts);
  for (const p of at) {
    expect(p.x > 0 && p.x < 2 && p.z > -3 && p.z < -1).toBe(false);
    expect(Math.hypot(p.x - 1, p.z + 2)).toBeLessThanOrEqual(4);
  }
});

test("the lawn is whole near the middle and thins toward its edge", () => {
  const between = (a: number, b: number) => at.filter((p) => { const d = Math.hypot(p.x - 1, p.z + 2); return d >= a && d < b; }).length / (Math.PI * (b * b - a * a));
  // From 1.5 m out the covered square is all behind.
  expect(between(1.5, 2)).toBeGreaterThan(80);
  expect(between(1.5, 2)).toBeLessThan(100);
  expect(between(3.5, 4)).toBeLessThan(25);
});

test("blades are cut at mower height and stand on the ground", () => {
  for (const o of made.group.children) {
    const g = (o as THREE.InstancedMesh).geometry;
    g.computeBoundingBox();
    expect(g.boundingBox!.min.y).toBe(0);
    expect(g.boundingBox!.max.y).toBeGreaterThan(0.04);
    expect(g.boundingBox!.max.y).toBeLessThan(0.08);
  }
});
