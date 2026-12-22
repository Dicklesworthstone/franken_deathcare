/** Exhibits of scene/buildings.ts for src/preview.ts. */
import * as THREE from "three";
import { church, examiner, hospice, hospital, house, nursingHome, shop } from "../buildings";
import type { Make } from "../gallery";
import { glazing, pane, recount } from "../glass";
import { Assembly, box, type V3 } from "../kit";
import { stuff } from "../stuff";
import type { View } from "../studio";

/** A plain wall of windows, to check the glass. */
const glass: Make = () => {
  recount();
  const a = new Assembly();
  a.add(stuff.brick(), box(16, 6.4, 0.3, 0), [0, 3.2, -0.2]);
  for (const [row, kind] of [[0, "shop"], [1, "home"]] as const)
    for (let i = 0; i < 8; i++) {
      const at: [number, number, number] = [i * 1.9 - 6.65, 1.7 + row * 3, 0];
      a.add(stuff.paint("#e8e6df"), box(1.24, 1.64, 0.1, 0.01), [at[0], at[1], -0.03]);
      a.add(glazing(kind), pane(1.1, 1.5, 0.9), [at[0], at[1], 0.022]);
    }
  const root = new THREE.Group();
  root.add(a.build("glass"));
  return { root, sun: -5, views: { main: { from: [-3, 2.6, 13], to: [0, 3, 0], fov: 38 }, near: { from: [2.4, 2.2, 3.4], to: [0.9, 2.6, 0], fov: 45 } } };
};

const view = (from: V3, to: V3, fov: number): View => ({ from, to, fov });
/** One building outdoors, with its cameras; reports size, triangles and materials. */
const one =
  (make: () => THREE.Group, views: Record<string, View>): Make =>
  () => {
    recount();
    const root = make();
    return {
      root,
      sun: 24,
      views,
      report: () => {
        const size = new THREE.Box3().setFromObject(root).getSize(new THREE.Vector3());
        return `${root.name}: ${size.x.toFixed(1)} x ${size.y.toFixed(1)} x ${size.z.toFixed(1)} m, ${root.children.length} materials`;
      },
    };
  };
const home = (front = 2): Record<string, View> => ({
  main: view([11, 4.2, 17 + front], [-0.3, 2.7, -3], 40),
  near: view([3.4, 2.2, 6.2 + front], [-0.6, 1.9, 0], 52),
  high: view([22, 36, 34], [0, 1.5, -4], 27),
  back: view([-13, 5, -24], [0, 2.5, -5], 38),
  side: view([-21, 3.5, -1], [0, 3, -4.5], 38),
});

const houses = Object.fromEntries(([0, 1, 2, 3, 4, 5] as const).map((v) => [`house${v}`, one(() => house(v), v === 3 ? { ...home(2), main: view([12, 4, 20], [0.5, 1.8, -3], 40) } : home(v === 4 ? 2 : 1))]));
const shops = Object.fromEntries(
  ([0, 1, 2, 3] as const).map((v) => [
    `shop${v}`,
    one(() => shop(v), {
      main: v % 2 ? view([13, 4, 23], [0, 5.6, -2], 42) : view([10, 3.2, 17], [0, 4, -2], 42),
      near: view([2.6, 1.9, 6], [-0.5, 2.3, -0.4], 55),
      high: view([20, 34, 28], [0, 3, -7], 28),
      back: v % 2 ? view([-13, 9, -40], [0, 5.5, -12], 38) : view([-11, 7, -33], [0, 4, -12], 36),
    }),
  ]),
);

export const shown: Record<string, Make> = {
  glass,
  ...houses,
  ...shops,
  hospital: one(hospital, {
    main: view([46, 15, 58], [0, 9, -8], 40),
    near: view([7, 2.6, 17], [-1, 4, -2], 55),
    high: view([52, 78, 56], [0, 8, -13], 34),
    emergency: view([33, 4, 18], [21, 3, -3], 50),
    back: view([-48, 24, -76], [0, 9, -16], 36),
  }),
  hospice: one(hospice, {
    main: view([22, 6, 31], [0, 2.5, -4], 40),
    near: view([6, 2.3, 14], [-2, 2.5, 0], 55),
    high: view([30, 40, 38], [0, 1, -6], 32),
    back: view([-22, 7, -34], [0, 2, -9], 38),
  }),
  nursingHome: one(nursingHome, {
    main: view([27, 9, 40], [-1, 4.5, -3], 40),
    near: view([6, 2.4, 12], [-1, 3, 0], 58),
    high: view([34, 50, 44], [0, 4, -4], 32),
    back: view([-32, 14, -46], [0, 5, -6], 36),
  }),
  examiner: one(examiner, {
    main: view([28, 9, 30], [3, 4.5, -7], 40),
    near: view([-5, 2.2, 10], [2, 2.8, -1], 58),
    high: view([30, 46, 32], [4, 4, -9], 32),
    back: view([-24, 12, -42], [4, 5, -10], 38),
  }),
  church: one(church, {
    main: view([18, 4.5, 30], [0, 8, -6], 45),
    near: view([4, 2, 9], [-0.5, 3.4, -0.5], 58),
    high: view([26, 40, 34], [0, 5, -7], 34),
    tower: view([7, 12, 16], [0, 13, -1.7], 36),
    back: view([-19, 9, -40], [0, 7, -9], 40),
  }),
};
