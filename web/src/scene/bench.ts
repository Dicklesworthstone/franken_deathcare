/** One working machine up close, to turn round, look into and run. */
import * as THREE from "three";
import { mulberry } from "../model/random";
import { grave, graveside, monument } from "./cemetery";
import { grass } from "./grass";
import { mapped, type V3 } from "./kit";
import { endless } from "./land";
import { chamber } from "./machines/chamber";
import { cooler } from "./machines/cooler";
import { lowering } from "./machines/lowering";
import { createSky } from "./sky";
import { createStudio, key, type View } from "./studio";
import { stuff } from "./stuff";
import { blowing, details, plant, tree, treeMaterials } from "./trees";
import type { Machine, Works } from "./works";

export type BenchId = "hoist" | "lift" | "lowering";
interface Exhibit {
  root: THREE.Object3D;
  machine: Machine;
  step(seconds: number): void;
  /** Whether it is doing something, or about to. */
  busy(state: Machine["state"]): boolean;
  exposure?: number;
  /** Set up what stands round it and lights it. */
  dress(studio: ReturnType<typeof createStudio>, works: Works, rich: boolean): ((seconds: number) => void) | void;
}
const INK = 0x07090d;
export const views = {
  hoist: {
    whole: { from: [3.7, 2.3, 4.9], to: [0.25, 1.62, -0.5], fov: 37 },
    gears: { from: [1.72, 3.36, 0.42], to: [0.8, 3.12, -0.13], fov: 40 },
    brake: { from: [0.1, 3.5, 0.75], to: [0.52, 3.1, -0.3], fov: 32 },
    bolt: { from: [1.3, 1.6, 1.0], to: [0.7, 1.31, 0.17], fov: 30 },
  },
  lift: {
    whole: { from: [-3.1, 2.05, 4.5], to: [0.05, 1.08, 0.3], fov: 39 },
    scissor: { from: [-2.2, 0.95, 1.9], to: [0.1, 0.62, 1.1], fov: 42 },
    ram: { from: [-1.1, 0.85, 2.3], to: [0.25, 0.4, 1.4], fov: 40 },
    unit: { from: [-0.75, 2.85, 0.75], to: [0.25, 2.3, -0.6], fov: 38 },
  },
  lowering: {
    whole: { from: [2.45, 1.2, 2.75], to: [-0.12, 0.42, -0.3], fov: 44 },
    gears: { from: [1.62, 0.5, 0.46], to: [1.2, 0.18, 0.02], fov: 36 },
    governor: { from: [1.37, 0.205, 0.37], to: [1.2, 0.13, 0.06], fov: 36 },
    corner: { from: [1.42, 0.55, 0.86], to: [1.2, 0.2, 0.46], fov: 34 },
  },
} satisfies Record<BenchId, Record<string, View>>;

/** A lit floor that fades into the page. */
function floor(studio: ReturnType<typeof createStudio>, rich: boolean, reach: number, middle: V3) {
  studio.scene.background = new THREE.Color(INK);
  studio.scene.fog = new THREE.Fog(INK, 6.5, 15);
  const ground = new THREE.Mesh(mapped(new THREE.CircleGeometry(16, 64).toNonIndexed().rotateX(-Math.PI / 2)), stuff.concrete("#7d8086"));
  ground.receiveShadow = true;
  studio.scene.add(ground, key([middle[0] + reach * 0.9, middle[1] + reach * 1.5, middle[2] + reach * 1.1], middle, reach, 0xfff1de, 2.4, rich ? 4096 : 2048));
  studio.shading(0.22);
}

const make: Record<BenchId, (works: Works, rich: boolean) => Exhibit> = {
  hoist: (works, rich) => {
    const c = chamber(works, rich);
    return { root: c.group, machine: c.machine, step: c.step, busy: (s) => (s.stage !== 0 && s.stage !== 3) || s.refused! > 0, dress: (s) => floor(s, rich, 3.4, [0, 1.6, -1]) };
  },
  lift: (works, rich) => {
    const c = cooler(works, 6);
    // Two bays are free, and a tray stands on the lift.
    c.machine.set("fill", 4).set("load", 1);
    return { root: c.group, machine: c.machine, step: c.step, busy: (s) => s.stage !== 0 || s.waiting! > 0, exposure: 1.1, dress: (s) => floor(s, rich, 3.2, [0, 1.2, 0]) };
  },
  /** At the graveside, late on a December afternoon. */
  lowering: (works, rich) => {
    const d = lowering(works, rich);
    return {
      root: d.group,
      machine: d.machine,
      step: d.step,
      busy: (s) => Math.abs(s.speed!) > 1e-4,
      exposure: 1.15,
      dress(s, engine) {
        const shape = new THREE.Shape().absarc(0, 0, 120, 0, Math.PI * 2) as THREE.Shape;
        const [x, y] = [grave.length / 2, grave.width / 2];
        shape.holes.push(new THREE.Path([new THREE.Vector2(-x, -y), new THREE.Vector2(-x, y), new THREE.Vector2(x, y), new THREE.Vector2(x, -y)]));
        const lawn = new THREE.Mesh(mapped(new THREE.ShapeGeometry(shape, 64).rotateX(-Math.PI / 2)), endless(stuff.turf("#d9cfae"), "turf", "#7d7349", 0.55, 0.2));
        lawn.receiveShadow = true;
        s.scene.add(lawn, graveside());
        // What the undertaker laid on the grass, and then the stones.
        const covered: [number, number, number, number][] = [[-x - 0.71, x + 0.71, -y - 0.77, y + 0.77], [-1.42, 1.72, -2.72, -1.24], [x + 0.76, x + 1.4, -0.64, 0.88], [-x - 1.4, -x - 0.76, -0.64, 0.88]];
        for (const [kind, variant, px, pz, turn] of [
          ["serpentine", 0, -3.4, -4.2, 0.02], ["companion", 0, -0.6, -4.4, -0.01], ["marble", 0, 2.1, -4.1, 0.05], ["celtic", 0, -6.4, -8, 0.03], ["obelisk", 0, 3.6, -9.5, 0], ["slant", 0, 4.6, -4.3, -0.03],
          ["cross", 0, -2.2, -8.6, 0], ["bevel", 0, 0.8, -8.2, 0], ["military", 0, -7.6, -4.3, 0], ["marble", 1, 6.4, -8.4, -0.04], ["urn", 0, -4.4, -13, 0], ["companion", 1, 1.2, -13.5, 0.02],
        ] as const) {
          const m = monument(kind, variant);
          m.position.set(px, 0, pz);
          m.rotation.y = turn;
          s.scene.add(m);
          const b = new THREE.Box3().setFromObject(m);
          covered.push([b.min.x, b.max.x, b.min.z, b.max.z]);
        }
        const lawnBlades = grass({ middle: [0.5, 0.6], full: rich ? 4.6 : 3.2, last: rich ? 9 : 5.5, thick: rich ? 95 : 50, covered });
        s.scene.add(lawnBlades.group);
        const list = ([[0, -8.5, -19, 0.85], [5, 5.6, -13, 0.85], [1, 9.5, -22, 0.8], [3, -1.5, -34, 0.9], [1, -19, -30, 0.9], [4, 14, -38, 0.9], [5, -12.6, -12, 0.75], [3, 24, -40, 0.8], [0, 27, -24, 0.9], [1, -28, -26, 0.8]] as const).map(([kind, px, pz, size], i) => ({ kind, x: px, z: pz, size, i }));
        const shapes = list.map((t) => tree(t.kind, 11 + t.i, [t.i < 3 && rich ? details.middle : details.far])[0]!);
        // The woods past the fence: three kinds, every tree in its own wind.
        const random = mulberry(404);
        // Bare elms are left out: their twigs are finer than a pixel from here, and show as specks on the sky.
        const woods = [0, 1, 5].map((kind, k) => ({
          kind,
          shape: tree(kind, 41 + k, [details.distant])[0]!,
          places: Array.from({ length: rich ? 26 : 16 }, () => {
            const [angle, far] = [Math.PI * (1.02 + 0.96 * random()), 62 + 46 * random()];
            return { x: Math.cos(angle) * far, y: -0.2, z: Math.sin(angle) * far, turn: random() * 6.28, size: 0.75 + 0.4 * random() };
          }),
        }));
        const wood = engine.plant([...list.flatMap((t, i) => [t.kind, shapes[i]!.height * t.size, t.x, t.z]), ...woods.flatMap((g) => g.places.flatMap((p) => [g.kind, g.shape.height, p.x, p.z]))], 3.2, 9);
        const crowns = list.map((t, i) => {
          const p = plant({ shape: shapes[i]!, materials: treeMaterials(t.kind, shapes[i]!.height, wood.stands.find((q) => q.species === t.kind)?.shape ?? [0, 0.09, 0.33, 0.66, 1], true), places: [{ x: t.x, y: 0, z: t.z, turn: t.i * 2.4, size: t.size }] }, true);
          s.scene.add(p.group);
          return p.wind;
        });
        for (const g of woods) {
          const p = plant({ shape: g.shape, materials: treeMaterials(g.kind, g.shape.height, wood.stands.find((q) => q.species === g.kind)?.shape ?? [0, 0.09, 0.33, 0.66, 1], true), places: g.places }, false);
          s.scene.add(p.group);
          crowns.push(p.wind);
        }
        const sky = createSky({ sunRound: 118 });
        const sun = sky.set(9);
        s.scene.background = null;
        s.scene.add(sky.dome);
        s.scene.environment = sky.surround(s.renderer);
        s.scene.fog = new THREE.FogExp2(new THREE.Color(sun.horizon).multiplyScalar(0.8), 0.006);
        s.camera.far = 400;
        s.scene.add(key(sun.from.clone().multiplyScalar(26).toArray(), [0, 0.4, -3], 9, sun.color, sun.strength, rich ? 4096 : 2048));
        s.shading(0.3, 1.3);
        return (seconds) => {
          const wind = wood.blow(seconds);
          blowing.value += seconds;
          lawnBlades.blow(seconds, wind[3]!);
          let at = 0;
          for (const w of crowns) {
            (w.array as Float32Array).set(wind.subarray(at, (at += w.array.length)));
            w.needsUpdate = true;
          }
        };
      },
    };
  },
};

export function createBench(canvas: HTMLCanvasElement | OffscreenCanvas, id: BenchId, works: Works, o: { rich: boolean; /** Leaves the wind out of it. */ calm?: boolean; samples?: number; /** Moves the machine off centre, as shares of the picture. */ shift?: [number, number]; /** Takes in this much more than each view asks for. */ room?: number }) {
  const studio = createStudio(canvas, { rich: o.rich, shadows: true, samples: o.samples ?? 4 });
  const e = make[id](works, o.rich);
  // The oil, the air and the springs find their level before anyone looks: the page opens on these readings.
  for (let i = 0; i < 20; i++) e.machine.step(0.1);
  const around = e.dress(studio, works, o.rich);
  studio.scene.add(e.root);
  if (e.exposure) studio.renderer.toneMappingExposure = e.exposure;
  // Even still trees stand in a wind that has bent them.
  around?.(1 / 60);
  const all = views[id] as Record<string, View>;
  /** The camera as angles round what it looks at, so that it can be turned and can swing between views. */
  const place = (v: View) => {
    const s = new THREE.Spherical().setFromVector3(new THREE.Vector3(...v.from).sub(new THREE.Vector3(...v.to)));
    return { to: new THREE.Vector3(...v.to), theta: s.theta, phi: s.phi, far: s.radius, fov: v.fov * (o.room ?? 1) };
  };
  const goal = place(all.whole!);
  let base = { ...goal };
  const now = { ...goal, to: goal.to.clone() };
  let [w, h] = [16, 9];
  const from = new THREE.Vector3();
  const aim = () => {
    from.setFromSphericalCoords(now.far, now.phi, now.theta).add(now.to);
    if (from.y < 0.08) from.y = 0.08;
    // A tall picture steps back until the machine fits across it.
    const fov = w / h < 1.35 ? 2 * Math.atan(Math.tan((now.fov * Math.PI) / 360) * Math.min(1.7, 1.35 / (w / h))) * (180 / Math.PI) : now.fov;
    studio.look({ from: from.toArray(), to: now.to.toArray(), fov, shift: o.shift });
  };
  return {
    renderer: studio.renderer,
    machine: e.machine,
    busy: () => e.busy(e.machine.state),
    size(width: number, height: number, ratio: number) {
      [w, h] = [width, height];
      studio.size(w, h, ratio);
      aim();
    },
    view(name: string, still = false) {
      const v = all[name];
      if (!v) throw Error(`the ${id} has no view called ${name}`);
      base = place(v);
      Object.assign(goal, base);
      goal.to = base.to.clone();
      if (still) Object.assign(now, base, { to: base.to.clone() });
      aim();
    },
    /** Turns the camera round the machine by angles in radians. */
    turn(dx: number, dy: number) {
      goal.theta = base.theta + THREE.MathUtils.clamp(goal.theta - base.theta + dx, -1.35, 1.35);
      goal.phi = THREE.MathUtils.clamp(goal.phi + dy, 0.35, 1.52);
    },
    step(seconds: number) {
      e.step(seconds);
      if (!o.calm) around?.(Math.max(seconds, 1 / 120));
      const k = 1 - Math.exp(-seconds * 5);
      now.theta += (goal.theta - now.theta) * k;
      now.phi += (goal.phi - now.phi) * k;
      now.far += (goal.far - now.far) * k;
      now.fov += (goal.fov - now.fov) * k;
      now.to.lerp(goal.to, k);
      aim();
    },
    render: studio.render,
    dispose: studio.dispose,
  };
}
export type Bench = ReturnType<typeof createBench>;
