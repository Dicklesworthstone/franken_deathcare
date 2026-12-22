/** The working machines, for src/preview.ts. Each runs for the seconds asked and reports its state. */
import * as THREE from "three";
import { grave, graveside } from "../cemetery";
import type { Make } from "../gallery";
import { mapped } from "../kit";
import { chamber } from "../machines/chamber";
import { cooler } from "../machines/cooler";
import { lowering } from "../machines/lowering";
import { stuff } from "../stuff";
import type { Machine } from "../works";

const told = (m: Machine) =>
  Object.entries(m.state)
    .map(([k, v]) => `${k} ${Math.abs(v) >= 100 ? v.toFixed(0) : v.toFixed(3)}`)
    .join(", ");

export const shown: Record<string, Make> = {
  /** Signs the release at once and asks for the door. */
  chamber: (engine) => {
    const c = chamber(engine());
    c.machine.set("sign", 1).set("want", 1);
    return {
      root: c.group,
      step: c.step,
      report: () => told(c.machine),
      views: {
        main: { from: [3.4, 2.3, 4.6], to: [0.1, 1.55, -0.6], fov: 38 },
        gears: { from: [1.72, 3.36, 0.42], to: [0.8, 3.12, -0.13], fov: 40 },
        gearsSide: { from: [2.0, 3.15, -0.1], to: [0.8, 3.13, -0.12], fov: 34 },
        brake: { from: [0.1, 3.5, 0.75], to: [0.52, 3.1, -0.3], fov: 30 },
        chain: { from: [0.95, 3.3, 0.75], to: [0.42, 3.05, 0.06], fov: 28 },
        bolt: { from: [1.25, 1.55, 0.95], to: [0.7, 1.31, 0.17], fov: 28 },
        panel: { from: [1.35, 1.6, 0.75], to: [1.3, 1.45, -0.1], fov: 40 },
        side: { from: [-4.6, 2.2, 1.2], to: [-0.4, 1.5, -1.8], fov: 42 },
        front: { from: [0, 1.5, 4.6], to: [0, 1.7, 0], fov: 44 },
      },
    };
  },
  /** Lets the brake off at once. The lawn has the grave cut out of it. */
  lowering: (engine) => {
    const d = lowering(engine());
    d.machine.set("hold", 0);
    const lift = 1.7;
    const root = new THREE.Group();
    const shape = new THREE.Shape().absarc(0, 0, 250, 0, Math.PI * 2) as THREE.Shape;
    const [x, y] = [grave.length / 2, grave.width / 2];
    shape.holes.push(new THREE.Path([new THREE.Vector2(-x, -y), new THREE.Vector2(-x, y), new THREE.Vector2(x, y), new THREE.Vector2(x, -y)]));
    const g = mapped(new THREE.ShapeGeometry(shape, 64).rotateX(-Math.PI / 2));
    // Keeps the gallery's framing on the grave.
    g.boundingBox = new THREE.Box3(new THREE.Vector3(-3, -0.02, -3), new THREE.Vector3(3, 0, 3));
    g.computeBoundingSphere();
    const lawn = new THREE.Mesh(g, stuff.turf());
    lawn.receiveShadow = true;
    root.add(d.group, graveside(), lawn);
    for (const o of root.children) o.position.y = lift;
    return {
      root,
      sun: 36,
      step: d.step,
      report: () => told(d.machine),
      views: {
        main: { from: [3.0, lift + 1.7, 3.0], to: [0, lift + 0.05, -0.1], fov: 40 },
        gears: { from: [1.62, lift + 0.5, 0.46], to: [1.2, lift + 0.18, 0.02], fov: 36 },
        train: { from: [1.3, lift + 0.42, 0.62], to: [1.18, lift + 0.18, 0.03], fov: 34 },
        governor: { from: [1.05, lift + 0.36, 0.42], to: [1.12, lift + 0.17, 0.05], fov: 34 },
        corner: { from: [1.42, lift + 0.55, 0.86], to: [1.2, lift + 0.2, 0.46], fov: 34 },
        mitre: { from: [1.3, lift + 0.42, 0.62], to: [1.215, lift + 0.2, 0.465], fov: 30 },
        strap: { from: [0.45, lift + 0.75, 1.15], to: [0.0, lift + 0.1, 0.2], fov: 44 },
        down: { from: [0.9, lift + 1.35, 1.0], to: [-0.1, lift - 0.7, 0], fov: 50 },
        casket: { from: [1.4, lift + 1.1, 1.7], to: [0, lift + 0.3, 0], fov: 40 },
        end: { from: [2.9, lift + 0.9, 0.5], to: [0.9, lift + 0.1, 0], fov: 34 },
      },
    };
  },
  /** Puts a tray away in the top right bay. */
  cooler: (engine) => {
    const c = cooler(engine(), 6);
    c.machine.set("fill", 2).set("stow", 5);
    return {
      root: c.group,
      step: c.step,
      report: () => told(c.machine),
      exposure: 1.1,
      views: {
        main: { from: [-3.6, 2.3, 4.6], to: [0.1, 1.1, 0.2], fov: 40 },
        scissor: { from: [-2.2, 0.95, 1.9], to: [0.1, 0.62, 1.1], fov: 42 },
        ram: { from: [-1.1, 0.85, 2.3], to: [0.25, 0.4, 1.4], fov: 40 },
        doors: { from: [-0.6, 1.9, 2.1], to: [0.5, 1.55, -0.4], fov: 46 },
        inside: { from: [-0.1, 2.0, 0.75], to: [0.55, 1.6, -1.2], fov: 50 },
        unit: { from: [-0.75, 2.85, 0.75], to: [0.25, 2.3, -0.6], fov: 38 },
        panel: { from: [0.35, 2.1, 0.95], to: [0.02, 1.98, 0], fov: 40 },
        front: { from: [0, 1.5, 6.4], to: [0, 1.25, 0], fov: 34 },
        rollers: { from: [1.35, 1.95, 1.15], to: [0.5, 1.45, 0.25], fov: 40 },
      },
    };
  },
  smallCooler: (engine) => {
    const c = cooler(engine(), 3);
    c.machine.set("fill", 1).set("stow", 2);
    return { root: c.group, step: c.step, report: () => told(c.machine), views: { main: { from: [-3.0, 2.2, 4.4], to: [0.3, 1.1, 0.2], fov: 40 }, back: { from: [3.4, 2.7, 2.6], to: [0.4, 1.3, -0.8], fov: 40 } } };
  },
};
