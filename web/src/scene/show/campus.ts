/** Exhibits of scene/campus.ts for src/preview.ts, with a few real lights so that rooms can be seen. */
import * as THREE from "three";
import { careCenter, crematory, garage, type Anchors } from "../campus";
import type { Make } from "../gallery";
import { recount } from "../glass";
import type { View } from "../studio";

const view = (from: View["from"], to: View["to"], fov: number): View => ({ from, to, fov });

interface Built {
  group: THREE.Group;
  roofs: Record<string, THREE.Group>;
  anchors: Anchors;
}
/** One building outdoors. `lift` names the roofs taken off; `lights` are [x, y, z, candela]. */
const one =
  (make: () => Built, lights: [number, number, number, number][], views: Record<string, View>, lift: string[] = []): Make =>
  () => {
    recount();
    const built = make();
    for (const name of lift) built.roofs[name]!.removeFromParent();
    const root = new THREE.Group();
    root.add(built.group);
    for (const [x, y, z, power] of lights) {
      const light = new THREE.PointLight(0xffe4c4, power, 11, 1.6);
      light.position.set(x, y, z);
      root.add(light);
    }
    return {
      root,
      sun: 24,
      views,
      report: () => {
        const size = new THREE.Box3().setFromObject(built.group).getSize(new THREE.Vector3());
        const materials = new Set<THREE.Material>();
        built.group.traverse((o) => {
          const m = o as THREE.Mesh;
          if (m.isMesh) materials.add(m.material as THREE.Material);
        });
        return `${built.group.name}: ${size.x.toFixed(1)} x ${size.y.toFixed(1)} x ${size.z.toFixed(1)} m, ${materials.size} distinct materials`;
      },
    };
  };

const careLights: [number, number, number, number][] = [
  [-1.5, 2.9, -2.6, 7],
  [-8, 2.9, -2.8, 7],
  [-15.5, 3.2, 2.6, 6],
  [9.5, 3.0, -5, 9],
  [16.5, 3.0, -5, 9],
  [13, 3.0, -9.2, 9],
];
const open = ["front", "care"];

export const shown: Record<string, Make> = {
  careCenter: one(careCenter, careLights, {
    main: view([-22, 7, 28], [-1.5, 2.2, -5], 40),
    high: view([-20, 30, 34], [0, 0, -6], 40),
    entrance: view([-9, 2, 12], [-14.5, 2.2, 0], 52),
    windows: view([-4.2, 1.7, 5.2], [-4.6, 1.7, -2], 55),
    care: view([13.2, 1.65, 8], [13, 1.6, -4], 58),
    refrigerator: view([9.6, 1.9, -1.2], [13.6, 1.1, -10.5], 62),
    careRoom: view([18.9, 2.6, -1.4], [9.5, 0.6, -8.5], 68),
    back: view([26, 11, -36], [0, 2, -8], 40),
    east: view([40, 6, 4], [12, 2.4, -7], 36),
  }),
  "careCenter-open": one(
    careCenter,
    careLights,
    {
      high: view([4, 40, 24], [0, 0, -6.5], 40),
      office: view([0.7, 5.6, 0.3], [-1.9, 0.6, -3.1], 50),
      arrangement: view([-5.4, 6.0, 0.6], [-8.3, 0.4, -3.1], 50),
      careFromAbove: view([21, 12, 6], [12.5, 0, -7], 40),
    },
    open,
  ),
  "careCenter-inside": one(careCenter, careLights, {
    office: view([0.15, 2.0, -0.7], [-2.5, 0.8, -3.6], 68),
    arrangement: view([-5.5, 2.25, -0.9], [-8.9, 0.6, -3.6], 66),
    visitation: view([-3, 2.2, -7.4], [-10, 0.8, -12], 65),
  }),
  "careCenter-careOff": one(careCenter, careLights, { high: view([-6, 40, 30], [0, 0, -7], 40) }, ["care"]),
  crematory: one(
    crematory,
    [
      [-3.2, 3.6, -3, 10],
      [3.2, 3.6, -3, 10],
      [-3.2, 3.6, -9, 10],
      [3.2, 3.6, -9, 10],
    ],
    {
      main: view([14, 4.5, 19], [0, 3.4, -5], 40),
      inside: view([3.6, 2.2, -0.8], [-1.6, 1.6, -9], 66),
      back: view([-13, 6, -30], [0, 3.8, -10], 40),
      yard: view([17, 3.5, -16], [6, 1.6, -9], 40),
      high: view([20, 24, 16], [0, 1, -7], 34),
    },
  ),
  garage: one(
    garage,
    [
      [-3.6, 2.7, -3.6, 6],
      [0, 2.7, -3.6, 6],
      [-2, 2.5, -5.8, 4],
      [3.6, 2.5, -5.8, 4],
    ],
    {
      main: view([9, 3.4, 13], [0, 1.6, -3], 40),
      inside: view([1.5, 1.85, -0.45], [-2.6, 1.0, -6.2], 72),
      high: view([13, 17, 13], [0, 0.5, -4], 34),
      back: view([-13, 5, -18], [0, 1.6, -4], 36),
    },
  ),
};
