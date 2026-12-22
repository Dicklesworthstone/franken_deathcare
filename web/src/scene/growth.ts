/**
 * How each species grows, as skeletons in metres. Two published methods, each where it fits:
 *
 * Trees with one straight leader (spruce, pine, redcedar) follow Weber and Penn, "Creation and
 * Rendering of Realistic Trees" (SIGGRAPH 1995): stems leave their parent at the species' own angle
 * and curve the way it does.
 *
 * Broad crowns (oak, maple, elm, willow) follow Runions, Lane and Prusinkiewicz, "Modeling Trees with
 * a Space Colonization Algorithm" (2007): limbs grow toward free space inside the crown the species
 * makes in the open, and stop where others got there first.
 *
 * Wood below a fork is as thick as the wood above it needs (Leonardo's rule).
 */
import * as THREE from "three";
import { mulberry } from "../model/random";
import { clamp01, mix } from "./surfaces";

export interface Stem {
  points: THREE.Vector3[];
  radii: number[];
  /** Distance from the trunk at each point. */
  reach: number[];
  phase: number;
}
export interface Spray {
  at: THREE.Vector3;
  /** Turns a sheet standing on its base, facing +z, into place. */
  turn: THREE.Quaternion;
  size: number;
  /** The middle of the clump of foliage it belongs to. */
  clump: THREE.Vector3;
  reach: number;
  phase: number;
  order: number;
}
export interface Skeleton {
  stems: Stem[];
  sprays: Spray[];
}

const TAU = Math.PI * 2;
const rad = Math.PI / 180;
const X = new THREE.Vector3(1, 0, 0);
const Y = new THREE.Vector3(0, 1, 0);

interface Leafing {
  size: number;
  /** Sheets on each metre of fine stem. */
  dense: number;
  /** 0 stands along its stem, 1 straight out from it. */
  open: number;
  /** Pull of weight on the sheet itself, 0 to 1. */
  hang: number;
  fold: number;
}
export interface Species {
  name: string;
  height: number;
  /** Trunk radius at the ground, before the flare of the roots. */
  girth: number;
  flare: number;
  leaves: Leafing;
  tint: [from: string, to: string];
  grow(s: Species, random: () => number): Skeleton;
}

/* ---------- Broad crowns ---------- */
interface Broad {
  /** Width of the whole crown and the height of its lowest foliage. */
  width: number;
  clear: number;
  /** Half-width at each share of the crown's height, bottom to top, as a share of the widest. */
  outline: number[];
  /** Clumps of foliage, and their size as a share of the crown's half-width. */
  clumps: number;
  clump: number;
  /** Limbs the trunk divides into: how many, how high, how far they lean, how long they run free. */
  leaders?: { count: number; at: number; lean: number; run: number };
  /** Upward pull on growth, and how crooked it is. */
  rise: number;
  crooked: number;
  step: number;
  /** Shoots that fall from the outer twigs, and how near the ground they come. */
  fall?: { each: number; to: number };
}
const sample = (list: number[], t: number) => {
  const x = clamp01(t) * (list.length - 1);
  const i = Math.min(list.length - 2, Math.floor(x));
  return mix(list[i]!, list[i + 1]!, x - i);
};

function broad(o: Broad) {
  return (s: Species, random: () => number): Skeleton => {
    const vary = (v: number) => (random() * 2 - 1) * v;
    const half = o.width / 2;
    const tall = s.height - s.leaves.size * 0.55;
    const deep = tall - o.clear;
    const lopside = [vary(0.07) * o.width, vary(0.07) * o.width] as const;

    // Clumps sit just inside the crown's outline, spread evenly by a golden-angle spiral.
    const clumps: { at: THREE.Vector3; r: number }[] = [];
    for (let i = 0; i < o.clumps; i++) {
      const t = clamp01(((i + 0.5) / o.clumps) ** 0.9 + vary(0.04));
      const a = i * 2.39996 + vary(0.35);
      const r = half * o.clump * (0.78 + 0.5 * random());
      const out = Math.max(0, sample(o.outline, t) * half - r * 0.72) * (i % 4 === 3 ? 0.45 : 1) * (0.88 + 0.2 * random());
      const up = Math.min(o.clear + t * deep, tall - r * 0.62);
      clumps.push({ at: new THREE.Vector3(Math.cos(a) * out + lopside[0] * t, Math.max(up, o.clear + r * 0.4), Math.sin(a) * out + lopside[1] * t), r });
    }
    // Free space to grow into: thickest toward the outside of each clump.
    const free: number[] = [];
    const each = Math.round(Math.min(2600, clumps.reduce((n, c) => n + c.r ** 3, 0) * (2.6 / o.step ** 3)) / clumps.length);
    for (const c of clumps)
      for (let k = 0; k < each; k++) {
        const u = random() * 2 - 1;
        const a = random() * TAU;
        const r = c.r * (0.35 + 0.65 * Math.sqrt(random()));
        const w = Math.sqrt(1 - u * u);
        free.push(c.at.x + Math.cos(a) * w * r, Math.max(o.clear * 0.92, c.at.y + u * r * 0.78), c.at.z + Math.sin(a) * w * r);
      }

    // The trunk, and the limbs it divides into.
    const [px, py, pz, parent]: [number[], number[], number[], number[]] = [[0], [0], [0], [-1]];
    const add = (x: number, y: number, z: number, from: number) => (px.push(x), py.push(y), pz.push(z), parent.push(from), px.length - 1);
    const lean = [vary(0.035), vary(0.035)] as const;
    let top = 0;
    const fork = o.leaders ? s.height * o.leaders.at : o.clear * 1.25;
    for (let y = o.step; y < fork; y += o.step) top = add(px[top]! + (lean[0] + vary(0.05) * o.crooked) * o.step, y, pz[top]! + (lean[1] + vary(0.05) * o.crooked) * o.step, top);
    if (o.leaders) {
      const turned = random() * TAU;
      for (let i = 0; i < o.leaders.count; i++) {
        const a = turned + (i / o.leaders.count) * TAU + vary(0.35);
        const tilt = (o.leaders.lean + vary(5)) * rad * (i === 0 ? 0.35 : 1);
        let n = top;
        let steep = tilt * 0.75;
        for (let d = 0; d < o.leaders.run * (0.8 + 0.35 * random()); d += o.step) {
          steep += (tilt * 0.6 * o.step) / o.leaders.run + vary(0.05) * o.crooked;
          const b = a + vary(0.08) * o.crooked;
          n = add(px[n]! + Math.sin(steep) * Math.cos(b) * o.step, py[n]! + Math.cos(steep) * o.step, pz[n]! + Math.sin(steep) * Math.sin(b) * o.step, n);
        }
      }
    }

    // Every free place calls the nearest stem that can sense it; stems grow toward the calls.
    const count = free.length / 3;
    const near = new Int32Array(count).fill(-1);
    const far = new Float32Array(count).fill(1e9);
    const kill = (o.step * 1.35) ** 2;
    const heed = (from: number, to: number) => {
      for (let i = 0; i < count; i++) {
        if (near[i] === -2) continue;
        for (let n = from; n < to; n++) {
          const d = (free[i * 3]! - px[n]!) ** 2 + (free[i * 3 + 1]! - py[n]!) ** 2 + (free[i * 3 + 2]! - pz[n]!) ** 2;
          if (d < far[i]!) [far[i], near[i]] = [d, n];
        }
        if (far[i]! < kill) near[i] = -2;
      }
    };
    heed(0, px.length);
    const tried = new Set<string>();
    for (let round = 0; round < 260; round++) {
      const calls = new Map<number, [number, number, number, number]>();
      for (let i = 0; i < count; i++) {
        const n = near[i]!;
        if (n < 0) continue;
        const d = Math.sqrt(far[i]!);
        const c = calls.get(n) ?? calls.set(n, [0, 0, 0, 0]).get(n)!;
        c[0] += (free[i * 3]! - px[n]!) / d;
        c[1] += (free[i * 3 + 1]! - py[n]!) / d;
        c[2] += (free[i * 3 + 2]! - pz[n]!) / d;
        c[3]++;
      }
      const first = px.length;
      for (const [n, c] of calls) {
        const size = Math.hypot(c[0], c[1], c[2]) || 1;
        const p = parent[n]!;
        // Stems keep some of the direction they already have.
        const keep = p < 0 ? 0 : 0.42;
        let x = c[0] / size + (p < 0 ? 0 : ((px[n]! - px[p]!) / o.step) * keep) + vary(0.3) * o.crooked;
        let y = c[1] / size + (p < 0 ? 0 : ((py[n]! - py[p]!) / o.step) * keep) + o.rise + vary(0.3) * o.crooked;
        let z = c[2] / size + (p < 0 ? 0 : ((pz[n]! - pz[p]!) / o.step) * keep) + vary(0.3) * o.crooked;
        const l = Math.hypot(x, y, z) || 1;
        [x, y, z] = [(x / l) * o.step, (y / l) * o.step, (z / l) * o.step];
        // The same call twice would only grow the same stem again.
        const key = `${n}:${Math.round(x * 6)}:${Math.round(y * 6)}:${Math.round(z * 6)}`;
        if (tried.has(key)) continue;
        tried.add(key);
        add(px[n]! + x, py[n]! + y, pz[n]! + z, n);
      }
      if (px.length === first || px.length > 5200) break;
      heed(first, px.length);
    }

    // Thickness from the tips down.
    const total = px.length;
    const load = new Float32Array(total).fill(1);
    const kids: number[][] = Array.from({ length: total }, () => []);
    for (let n = total - 1; n > 0; n--) {
      load[parent[n]!]! += load[n]!;
      kids[parent[n]!]!.push(n);
    }
    const fine = 0.0075;
    const power = Math.log(load[0]!) / Math.log(s.girth / fine);
    const thick = (n: number) => fine * load[n]! ** (1 / power);
    // Wood straightens as it thickens.
    for (let pass = 0; pass < 3; pass++)
      for (let n = 1; n < total; n++) {
        const k = kids[n]!;
        if (!k.length) continue;
        const next = k.reduce((a, b) => (load[b]! > load[a]! ? b : a));
        const p = parent[n]!;
        const w = 0.42;
        px[n] = mix(px[n]!, (px[p]! + px[next]!) / 2, w);
        py[n] = mix(py[n]!, (py[p]! + py[next]!) / 2, w);
        pz[n] = mix(pz[n]!, (pz[p]! + pz[next]!) / 2, w);
      }

    const stems: Stem[] = [];
    const sprays: Spray[] = [];
    const at = (n: number) => new THREE.Vector3(px[n], py[n], pz[n]);
    const nearest = (p: THREE.Vector3) => clumps.reduce((a, b) => (b.at.distanceToSquared(p) / b.r ** 2 < a.at.distanceToSquared(p) / a.r ** 2 ? b : a)).at;
    const spread = o.leaders ? fork : o.clear;
    const reachOf = (p: THREE.Vector3) => (p.y < spread ? 0 : Math.hypot(p.x, p.z));
    const dir = new THREE.Vector3();
    const side = new THREE.Vector3();
    const facing = new THREE.Matrix4();
    const back = new THREE.Vector3();
    const leaf = (p: THREE.Vector3, along: THREE.Vector3, order: number, size = 1) => {
      side.set(vary(1), vary(1), vary(1)).cross(along).normalize();
      dir.copy(along).multiplyScalar(1 - s.leaves.open).addScaledVector(side, s.leaves.open);
      dir.y += 0.16 - s.leaves.hang * 1.5;
      dir.normalize();
      // Sheets lie with their faces mostly to the sky, as leaves do.
      back.set(vary(0.75), 1, vary(0.75)).addScaledVector(dir, -dir.dot(back)).normalize();
      side.crossVectors(dir, back).normalize();
      back.crossVectors(side, dir);
      sprays.push({ at: p, turn: new THREE.Quaternion().setFromRotationMatrix(facing.makeBasis(side, dir, back)), size: s.leaves.size * size * (0.74 + 0.5 * random()), clump: nearest(p), reach: reachOf(p), phase: random() * TAU, order });
    };
    const trace = (start: number) => {
      const from = parent[start]!;
      const line: Stem = { points: [], radii: [], reach: [], phase: random() * TAU };
      if (from >= 0) {
        line.points.push(at(from));
        line.radii.push(Math.min(thick(start) * 1.18, thick(from) * 0.96));
        line.reach.push(reachOf(line.points[0]!));
      }
      for (let n: number | undefined = start; n !== undefined; ) {
        const p = at(n);
        const r = thick(n) * (n === 0 || p.y < s.height * 0.1 ? 1 + s.flare * Math.exp(-p.y / (s.height * 0.026)) : 1);
        line.points.push(p);
        line.radii.push(r);
        line.reach.push(reachOf(p));
        const k: number[] = kids[n]!;
        if (n > 0 && load[n]! < 26) {
          const along = p.clone().sub(at(parent[n]!)).normalize();
          let many = Math.floor(o.step * s.leaves.dense + random());
          if (!k.length) many++;
          for (let i = 0; i < many; i++) leaf(p.clone().addScaledVector(along, -random() * o.step), along, k.length ? random() : random() * 0.55);
        }
        if (!k.length) break;
        const next = k.reduce((a, b) => (load[b]! > load[a]! ? b : a));
        for (const c of k) if (c !== next) trace(c);
        n = next;
      }
      if (line.points.length > 1) stems.push(line);
    };
    trace(0);

    if (o.fall) {
      // Long shoots drop from the outer twigs and hang under their own weight.
      const from = sprays.splice(0).filter((x) => x.at.y > o.clear);
      for (const x of from) {
        for (let i = 0; i < o.fall.each; i++) {
          const line: Stem = { points: [x.at.clone()], radii: [0.006], reach: [x.reach], phase: x.phase };
          const out = new THREE.Vector3(x.at.x, 0, x.at.z).normalize().multiplyScalar(0.35 + 0.3 * random());
          const v = new THREE.Vector3(out.x * 1.4 + vary(0.5), 0.12, out.z * 1.4 + vary(0.5));
          const p = x.at.clone();
          const end = o.fall.to + random() ** 1.5 * x.at.y * 0.7;
          for (let k = 0; k < 40 && p.y > end; k++) {
            v.lerp(new THREE.Vector3(0, -1, 0), 0.34);
            p.addScaledVector(v, 0.42 / Math.max(0.6, v.length()));
            line.points.push(p.clone());
            line.radii.push(Math.max(0.0022, 0.006 - k * 0.0003));
            line.reach.push(x.reach);
            if (k % 2 === 0) {
              const turn = new THREE.Quaternion().setFromUnitVectors(Y, v.clone().normalize()).multiply(new THREE.Quaternion().setFromAxisAngle(Y, random() * TAU));
              sprays.push({ at: p.clone().addScaledVector(v, -0.2), turn, size: s.leaves.size * (0.8 + 0.4 * random()), clump: x.clump, reach: x.reach + (k * 0.42) / 5, phase: x.phase, order: random() });
            }
          }
          if (line.points.length > 2) stems.push(line);
        }
      }
    }
    return { stems, sprays };
  };
}

/* ---------- One straight leader ---------- */
interface Spire {
  /** Height of the lowest boughs. */
  clear: number;
  /** Whorls up the trunk, boughs in each, and loose boughs between. */
  whorls: number;
  each: number;
  loose: number;
  /** Length of a bough by its share of the way up the crown, bottom to top, in metres. */
  reach: number[];
  /** Angle from the trunk at the bottom and top of the crown, degrees. */
  down: [low: number, high: number];
  /** Bend over the inner and outer half of a bough, degrees; positive falls. */
  bend: [inner: number, outer: number];
  crooked: number;
  /** Side shoots: spacing along the bough, length as a share of the bough, angle, fall in degrees. */
  shoots: { gap: number; length: number; angle: number; fall: number };
  /** Share of a bough, from the trunk, that is bare. */
  bare: number;
  /** Extra leading shoots near the top. */
  tops?: number;
}
function spire(o: Spire) {
  return (s: Species, random: () => number): Skeleton => {
    const vary = (v: number) => (random() * 2 - 1) * v;
    const stems: Stem[] = [];
    const sprays: Spray[] = [];
    const q = new THREE.Quaternion();
    const up = new THREE.Vector3();
    const trunk = (from: THREE.Vector3, turn: THREE.Quaternion, height: number, girth: number, main: boolean) => {
      const steps = 16;
      const line: Stem = { points: [], radii: [], reach: [], phase: 0 };
      const f = turn.clone();
      const p = from.clone();
      for (let i = 0; i <= steps; i++) {
        const t = i / steps;
        line.points.push(p.clone());
        line.radii.push(Math.max(0.006, girth * (1 - t) ** 0.92) * (main ? 1 + s.flare * Math.exp(-p.y / (s.height * 0.026)) : 1));
        line.reach.push(0);
        f.multiply(q.setFromAxisAngle(X, (vary(o.crooked) * 2 * rad) / 3));
        p.add(up.copy(Y).applyQuaternion(f).multiplyScalar(height / steps));
      }
      stems.push(line);
      return line;
    };
    const along = (l: Stem, t: number) => {
      const x = clamp01(t) * (l.points.length - 1);
      const i = Math.min(l.points.length - 2, Math.floor(x));
      return { at: l.points[i]!.clone().lerp(l.points[i + 1]!, x - i), r: mix(l.radii[i]!, l.radii[i + 1]!, x - i) };
    };
    const spray = (at: THREE.Vector3, dir: THREE.Vector3, size: number, reach: number, clump: THREE.Vector3, order: number, flat: number) => {
      const face = new THREE.Vector3(vary(flat), 1, vary(flat));
      face.addScaledVector(dir, -dir.dot(face)).normalize();
      const across = new THREE.Vector3().crossVectors(dir, face).normalize();
      sprays.push({ at, turn: new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(across, dir, face)), size, clump, reach, phase: random() * TAU, order });
    };
    const bough = (axis: Stem, height: number, foot: number, share: number, round: number, scale: number) => {
      const t = mix(o.clear / height, 0.985, share);
      const root = along(axis, t);
      const length = Math.max(0.16, sample(o.reach, share) * scale * (0.82 + 0.34 * random()));
      const down = (mix(o.down[0], o.down[1], share) + vary(6)) * rad;
      const f = new THREE.Quaternion().setFromAxisAngle(Y, round).multiply(q.setFromAxisAngle(X, down));
      const steps = Math.max(4, Math.min(9, Math.round(length / 0.45)));
      const part = length / steps;
      const line: Stem = { points: [root.at.clone()], radii: [Math.min(root.r * 0.6, 0.011 + length * 0.0088)], reach: [0], phase: random() * TAU };
      const p = root.at.clone();
      const way = new THREE.Vector3();
      const thick = line.radii[0]!;
      let hand = random() > 0.5 ? 1 : -1;
      for (let i = 0; i < steps; i++) {
        f.multiply(q.setFromAxisAngle(X, ((i < steps / 2 ? o.bend[0] : o.bend[1]) / (steps / 2)) * rad * (0.8 + 0.4 * random())));
        f.multiply(q.setFromAxisAngle(new THREE.Vector3(0, 0, 1), vary(o.crooked) * rad));
        way.copy(Y).applyQuaternion(f);
        const before = p.clone();
        p.addScaledVector(way, part);
        if (p.y < foot) p.y = foot;
        const u = (i + 1) / steps;
        line.points.push(p.clone());
        line.radii.push(Math.max(0.0035, thick * (1 - 0.86 * u)));
        line.reach.push(u * length);
        const clump = p.clone().setY(p.y - 0.25).multiply(new THREE.Vector3(0.82, 1, 0.82));
        // Side shoots lie left and right of the bough, longest a third of the way out.
        const level = new THREE.Vector3().crossVectors(Y, way).normalize();
        for (let d = random() * o.shoots.gap; d < part; d += o.shoots.gap * (0.7 + 0.6 * random())) {
          const v = (i + d / part) / steps;
          if (v < o.bare) continue;
          hand = -hand;
          const reach = length * o.shoots.length * Math.sin(Math.PI * Math.min(1, 0.22 + v * 0.78)) ** 0.8 + s.leaves.size * 0.35;
          const a = (o.shoots.angle + vary(10)) * rad;
          const dir = way.clone().multiplyScalar(Math.cos(a)).addScaledVector(level, hand * Math.sin(a));
          const at = before.clone().lerp(p, d / part);
          const pieces = Math.max(1, Math.round(reach / (s.leaves.size * 0.62)));
          const side: Stem = { points: [at.clone()], radii: [Math.min(0.007, thick * 0.4)], reach: [v * length], phase: line.phase };
          for (let k = 0; k < pieces; k++) {
            dir.y -= Math.sin((o.shoots.fall / pieces) * rad);
            dir.normalize();
            spray(at.clone(), dir.clone(), s.leaves.size * (0.85 + 0.35 * random()) * (pieces === 1 ? Math.min(1, reach / s.leaves.size + 0.25) : 1), v * length, clump, random(), 0.3 + s.leaves.open);
            at.addScaledVector(dir, reach / pieces);
            if (at.y < foot) at.y = foot;
            side.points.push(at.clone());
            side.radii.push(Math.max(0.002, 0.006 * (1 - (k + 1) / pieces)));
            side.reach.push(v * length);
          }
          stems.push(side);
        }
      }
      spray(p.clone().addScaledVector(way, -s.leaves.size * 0.35), way.clone(), s.leaves.size * 0.9, length, p.clone(), random() * 0.4, 0.4);
      stems.push(line);
    };
    const clothe = (axis: Stem, height: number, foot: number, scale: number, whorls: number, loose: number) => {
      const turned = random() * TAU;
      for (let w = 0; w < whorls; w++) {
        const share = Math.max(0, (w + 0.2 * vary(1)) / whorls) ** 0.94;
        for (let k = 0; k < o.each; k++) bough(axis, height, foot, clamp01(share + vary(0.006)), turned + w * 2.1 + (k / o.each) * TAU + vary(0.3), scale);
      }
      for (let k = 0; k < loose; k++) bough(axis, height, foot, (k + random()) / loose, k * 2.39996 + vary(0.4), scale * 0.82);
      // The leading shoot.
      const tip = axis.points.at(-1)!;
      for (let k = 0; k < 7; k++) {
        const d = new THREE.Vector3(vary(0.35), 1, vary(0.35)).normalize();
        spray(tip.clone().addScaledVector(Y, -0.11 * k * s.leaves.size * 2), d, s.leaves.size * (0.55 + 0.06 * k), 0, tip.clone().setY(tip.y - 1), 0, 1);
      }
    };
    const height = s.height - s.leaves.size * 0.5;
    const upright = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, vary(1)).normalize(), vary(0.012));
    const main = trunk(new THREE.Vector3(), upright, height, s.girth, true);
    clothe(main, height, 0.12, 1, o.whorls, o.loose);
    for (let i = 0; i < (o.tops ?? 0); i++) {
      const root = along(main, 0.3 + 0.34 * ((i + random()) / o.tops!));
      const round = i * 2.4 + vary(0.5);
      const f = new THREE.Quaternion().setFromAxisAngle(Y, round).multiply(q.setFromAxisAngle(X, (15 + vary(5)) * rad));
      const tall = (height - root.at.y) * (0.55 + 0.3 * random());
      const second = trunk(root.at, f, tall, root.r * 0.6, false);
      const lift = o.clear;
      o = { ...o, clear: tall * 0.12 };
      clothe(second, tall, 0.12, 0.62, Math.round(o.whorls * 0.5), Math.round(o.loose * 0.35));
      o = { ...o, clear: lift };
    }
    return { stems, sprays };
  };
}

/** In the order of `SPECIES` in web/works/src/wind.rs. Sizes are those of mature trees grown in the open. */
export const species: Species[] = [
  {
    // A short thick trunk, limbs leaving nearly level, a round crown wider than it is tall.
    name: "white oak", height: 18, girth: 0.46, flare: 0.75,
    leaves: { size: 0.86, dense: 6.5, open: 0.55, hang: 0, fold: 0.3 }, tint: ["#ffffff", "#ffd9a0"],
    grow: broad({ width: 21, clear: 3.1, outline: [0.72, 0.95, 1, 0.98, 0.9, 0.74, 0.44], clumps: 64, clump: 0.25, rise: 0.02, crooked: 1.25, step: 0.52 }),
  },
  {
    // An egg-shaped, dense crown on limbs that climb steeply.
    name: "sugar maple", height: 18, girth: 0.36, flare: 0.5,
    leaves: { size: 0.78, dense: 9, open: 0.55, hang: 0, fold: 0.28 }, tint: ["#fff1cf", "#ff9f6e"],
    grow: broad({ width: 13, clear: 3, outline: [0.62, 0.9, 1, 0.98, 0.86, 0.64, 0.3], clumps: 58, clump: 0.27, leaders: { count: 3, at: 0.22, lean: 19, run: 3.4 }, rise: 0.22, crooked: 0.6, step: 0.48 }),
  },
  {
    // The vase: the trunk divides low into leaders that arch out to a wide, flat-topped crown.
    name: "American elm", height: 22, girth: 0.46, flare: 0.9,
    leaves: { size: 0.86, dense: 7, open: 0.5, hang: 0.4, fold: 0.22 }, tint: ["#ffffff", "#fff0a8"],
    grow: broad({ width: 20, clear: 7.4, outline: [0.86, 0.98, 1, 0.96, 0.86, 0.68, 0.4], clumps: 62, clump: 0.24, leaders: { count: 5, at: 0.17, lean: 27, run: 7.5 }, rise: 0.12, crooked: 0.5, step: 0.52 }),
  },
  {
    // A spire. Boughs dip and turn up at their ends, with branchlets hanging from them like curtains.
    name: "Norway spruce", height: 22, girth: 0.3, flare: 0.5,
    leaves: { size: 0.7, dense: 0, open: 0.45, hang: 0.6, fold: 0.5 }, tint: ["#ffffff", "#d7e6df"],
    grow: spire({ clear: 0.7, whorls: 24, each: 5, loose: 46, reach: [4.5, 4.2, 3.7, 3.1, 2.4, 1.65, 0.95, 0.28], down: [98, 48], bend: [16, -44], crooked: 3, shoots: { gap: 0.085, length: 0.3, angle: 48, fall: 78 }, bare: 0.1 }),
  },
  {
    // Level boughs in open tiers, swept up at their tips into plumes.
    name: "eastern white pine", height: 25, girth: 0.36, flare: 0.35,
    leaves: { size: 0.72, dense: 0, open: 0.6, hang: 0, fold: 0.6 }, tint: ["#ffffff", "#e2ecd8"],
    grow: spire({ clear: 5.4, whorls: 15, each: 5, loose: 8, reach: [3.6, 5.2, 5.6, 4.8, 4.1, 3.3, 2.3, 1.1], down: [88, 46], bend: [-6, -26], crooked: 9, shoots: { gap: 0.1, length: 0.3, angle: 46, fall: -26 }, bare: 0.3 }),
  },
  {
    // A dense, narrow, dark tree branched to the ground, its top breaking into several points.
    name: "eastern redcedar", height: 9, girth: 0.16, flare: 0.5,
    leaves: { size: 0.46, dense: 0, open: 0.7, hang: 0, fold: 0.6 }, tint: ["#ffffff", "#ecd9b8"],
    grow: spire({ clear: 0.25, whorls: 21, each: 5, loose: 40, reach: [1.2, 1.6, 1.65, 1.45, 1.15, 0.8, 0.45, 0.14], down: [62, 20], bend: [-14, -12], crooked: 9, shoots: { gap: 0.13, length: 0.34, angle: 36, fall: -22 }, bare: 0.15, tops: 4 }),
  },
  {
    // Stout leaning limbs under a dome, and shoots that fall straight to the ground.
    name: "weeping willow", height: 13, girth: 0.46, flare: 0.8,
    leaves: { size: 0.92, dense: 0.62, open: 0.2, hang: 1, fold: 0.6 }, tint: ["#ffffff", "#fff3b4"],
    grow: broad({ width: 13.5, clear: 5.2, outline: [0.9, 1, 0.98, 0.9, 0.74, 0.46], clumps: 40, clump: 0.25, leaders: { count: 4, at: 0.17, lean: 30, run: 3.4 }, rise: 0.1, crooked: 1, step: 0.5, fall: { each: 2, to: 0.7 } }),
  },
];

/** One tree's skeleton, scaled to the height the species is given. */
export function skeleton(kind: number, seed: number): Skeleton {
  const s = species[kind]!;
  return s.grow(s, mulberry(seed * 101 + kind));
}
