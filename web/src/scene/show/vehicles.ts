/** Exhibits of scene/vehicles.ts for src/preview.ts. */
import * as THREE from "three";
import type { Exhibit, Make } from "../gallery";
import type { View } from "../studio";
import * as models from "../vehicles";

function count(root: THREE.Object3D) {
  let triangles = 0;
  let meshes = 0;
  const materials = new Set<THREE.Material>();
  root.traverse((o) => {
    const m = o as THREE.Mesh;
    if (!m.isMesh) return;
    meshes++;
    materials.add(m.material as THREE.Material);
    triangles += m.geometry.getAttribute("position").count / 3;
  });
  return `${Math.round(triangles).toLocaleString("en-US")} triangles, ${meshes} meshes, ${materials.size} materials`;
}
/** Views round a vehicle `long` metres long whose front axle is at `axle`. */
const views = (long: number, axle: number, track: number): Record<string, View> => ({
  main: { from: [long * 0.82, 1.65, long * 1.05], to: [0, 0.8, 0.05], fov: 36 },
  rear: { from: [-long * 0.78, 1.65, -long * 1.08], to: [0, 0.85, -0.1], fov: 36 },
  side: { from: [long * 3.2, 1.0, -0.05], to: [0, 0.9, -0.05], fov: 20 },
  near: { from: [track / 2 + 1.0, 1.05, axle + 1.3], to: [track / 2 - 0.1, 0.6, axle + 0.2], fov: 52 },
  high: { from: [17, 20, 17], to: [0, 0.6, 0], fov: 12 },
});
/** Lamps follow the sun: the gallery sets `sun` after the exhibit is made. */
function lit(e: Omit<Exhibit, "sun">, lamps: models.Lamps[]): Exhibit {
  let sun = 34;
  const set = () => {
    const dusk = sun < 4;
    for (const l of lamps) models.shine(l, { head: dusk ? 7 : 0.35, tail: dusk ? 1.3 : 0.2, brake: dusk ? 0.6 : 0.08, indicatorLeft: 0.05, indicatorRight: 0.05 });
  };
  set();
  return Object.defineProperty(e as Exhibit, "sun", {
    get: () => sun,
    set: (v: number) => {
      sun = v;
      set();
    },
    enumerable: true,
  });
}

function single(make: () => models.Vehicle | models.Van, axle: number, long: number, track: number): Make {
  return () => {
    const v = make();
    const root = new THREE.Group();
    root.add(v.group);
    return lit({ root, views: views(long, axle, track), report: () => count(v.group) }, [v.lamps]);
  };
}
const vanExhibit: Make = () => {
  const v = models.van();
  const root = new THREE.Group();
  root.add(v.group);
  const all = views(5.15, 1.515, 1.6);
  all.wheel = { from: [2.1, 0.62, 2.35], to: [0.8, 0.36, 1.45], fov: 36 };
  all.cab = { from: [2.1, 1.75, 2.3], to: [0, 1.1, 0.7], fov: 40 };
  return lit({ root, views: all, report: () => count(v.group) }, [v.lamps]);
};
/** The van with its tail door open. */
const open: Make = () => {
  const v = models.van();
  v.update(1.4);
  const root = new THREE.Group();
  root.add(v.group);
  return lit({ root, views: { inside: { from: [1.15, 1.45, -4.9], to: [-0.1, 0.95, -1.4], fov: 42 }, side: { from: [15, 1.3, -1], to: [0, 1.2, -0.6], fov: 24 } }, report: () => count(v.group) }, [v.lamps]);
};
const cars: Make = () => {
  const root = new THREE.Group();
  const list = ([0, 1, 2, 3] as const).map((i) => models.car(i));
  list.forEach((c, i) => {
    c.position.x = (i - 1.5) * 2.9;
    root.add(c);
  });
  return {
    root,
    sun: 34,
    views: {
      main: { from: [10, 3.2, 14], to: [0, 0.7, 0], fov: 36 },
      rear: { from: [-10, 3.2, -14], to: [0, 0.7, 0], fov: 36 },
      side: { from: [0, 1.4, 24], to: [0, 0.8, 0], fov: 28 },
      near: { from: [-2.0, 1.2, 4.3], to: [-4.0, 0.65, 1.6], fov: 48 },
      high: { from: [17, 20, 17], to: [0, 0.6, 0], fov: 24 },
    },
    report: () => list.map((c, i) => `car(${i}): ${count(c)}`).join("\n"),
  };
};
/** One car as it looks from close by; `cars` shows the lighter ones. */
const carExhibit = (i: 0 | 1 | 2 | 3): Make => () => {
  const c = models.car(i, true);
  const s = models.carSpecs[i]!;
  const root = new THREE.Group();
  root.add(c);
  return { root, sun: 34, views: views(s.ends[1] - s.ends[0] + 0.22, s.wheelbase / 2, s.track[0]), report: () => count(c) };
};

export const shown: Record<string, Make> = {
  van: vanExhibit,
  "van-open": open,
  "van-far": single(models.vanFar, 1.515, 5.15, 1.6),
  hearse: single(models.hearse, 1.7, 6.4, 1.64),
  cars,
  saloon: carExhibit(0),
  suv: carExhibit(1),
  pickup: carExhibit(2),
  estate: carExhibit(3),
};
