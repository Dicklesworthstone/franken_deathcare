/**
 * The town's ground: streets with kerbs, dropped kerbs and sidewalks, drives, lawns, the cemetery's
 * hill with its lane and one opened grave, and wooded ridges beyond. Metres; +x is east, -z north.
 * Lawns lie at y = 0 and the streets a kerb lower.
 */
import * as THREE from "three";
import { box, mapped, shaded, type V3 } from "./kit";
import { stuff } from "./stuff";

export type P2 = [x: number, z: number];
export const KERB = 0.13;
/** Half the width of a street, kerb to kerb. */
export const HALF = 4.6;
/** Streets running east and west, by z, and north and south, by x. */
export const across = [36, -30, -96, -162];
export const up = [-4, -84, -164];
/** The road to the cemetery's gate. */
export const toGate = { x: 104, end: -35 };
const EDGE = 300;

/* ---------- Height ---------- */
export const hill = { x: 92, z: -84, rx: 56, rz: 43, high: 6.4 };
/** The opened grave, long axis along x: centre, and the size of the hole. */
export const plot = { x: 83, z: -63, length: 2.4, width: 0.95, depth: 1.5 };
const bump = (x: number, z: number) => {
  const d = ((x - hill.x) / hill.rx) ** 2 + ((z - hill.z) / hill.rz) ** 2;
  return d < 1 ? hill.high * (1 - d) ** 2 : 0;
};
const flat = bump(plot.x, plot.z);
/** Height of the ground, leaving out streets. The hill is levelled round the opened grave. */
export function ground(x: number, z: number) {
  const r = Math.hypot(x, z + 40);
  if (r > 330) {
    const s = Math.min(1, (r - 330) / 260);
    return s * s * (3 - 2 * s) * (30 + 12 * Math.sin(x * 0.011 + 1) + 9 * Math.sin(z * 0.013 + x * 0.006));
  }
  const near = Math.hypot((x - plot.x) / 1.25, z - plot.z);
  const level = 1 - THREE.MathUtils.smoothstep(near, 3.4, 8);
  return bump(x, z) * (1 - level) + flat * level;
}

/** The lane up and round the hill, from the gate. */
export const lane = new THREE.CatmullRomCurve3(
  ([[104, -35], [104, -45], [99, -54], [88, -58.5], [73, -64], [63, -76], [66, -92], [81, -103], [100, -104], [114, -95], [117, -80], [111, -66], [105.5, -54]] as P2[]).map(([x, z]) => new THREE.Vector3(x, 0, z)),
  false,
  "catmullrom",
  0.5,
);
const laneAt = lane.getSpacedPoints(160);
/** Distance from the middle of the cemetery's lane. */
export const fromLane = (x: number, z: number) => Math.sqrt(Math.min(...laneAt.map((p) => (p.x - x) ** 2 + (p.z - z) ** 2)));

/* ---------- Surfaces that run on for acres ---------- */
/**
 * Keeps a tiled surface from showing its tiles: two sizes of it are laid over each other, and broad
 * patches run lighter, darker, or toward `other`, as a lawn does in December or a street where it has
 * been mended.
 */
export function endless<M extends THREE.MeshStandardMaterial>(material: M, name: string, other: string, much: number, vary: number) {
  const m = material.clone() as M;
  const tint = new THREE.Color(other);
  m.onBeforeCompile = (s) => {
    s.uniforms.otherTint = { value: tint };
    if (!s.fragmentShader.includes("#include <map_fragment>")) throw Error("three.js no longer has <map_fragment>");
    s.fragmentShader = s.fragmentShader
      .replace("#include <common>", `#include <common>
uniform vec3 otherTint;
float landHash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float landNoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(landHash(i), landHash(i + vec2(1.0, 0.0)), f.x), mix(landHash(i + vec2(0.0, 1.0)), landHash(i + vec2(1.0, 1.0)), f.x), f.y);
}`)
      .replace("#include <map_fragment>", `
  vec2 landAt = vMapUv;
  vec4 landNear = texture2D(map, landAt);
  vec4 landFar = texture2D(map, mat2(0.8, 0.6, -0.6, 0.8) * landAt * 0.31 + 0.37);
  float landBroad = landNoise(landAt * 0.21) * 0.6 + landNoise(landAt * 0.63 + 7.3) * 0.4;
  float landFine = landNoise(landAt * 2.7 + 3.1);
  diffuseColor.rgb *= mix(landNear.rgb, landFar.rgb, 0.45) * (1.0 + (landBroad * 0.7 + landFine * 0.3 - 0.5) * ${(2 * vary).toFixed(3)});
  diffuseColor.rgb = mix(diffuseColor.rgb, otherTint, ${much.toFixed(3)} * smoothstep(0.35, 0.75, landBroad * 0.75 + landFine * 0.25));`);
  };
  m.customProgramCacheKey = () => `endless ${name}`;
  return m;
}

/* ---------- Pieces ---------- */
/** A flat patch bounded by `corners`, at height y, or `y` above the ground where it is not level. */
export function patch(corners: P2[], y: number, holes: P2[][] = []) {
  const s = new THREE.Shape(corners.map(([x, z]) => new THREE.Vector2(x, -z)));
  for (const h of holes) s.holes.push(new THREE.Path(h.map(([x, z]) => new THREE.Vector2(x, -z))));
  return mapped(new THREE.ShapeGeometry(s).rotateX(-Math.PI / 2).translate(0, y, 0));
}
export const rect = (x0: number, x1: number, z0: number, z1: number): P2[] => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];

/** A ribbon `half` either side of a path, lying `lift` above whatever `height` gives. */
export function ribbon(path: THREE.Vector3[], half: number, lift: number, height = ground) {
  const p: number[] = [];
  const side = path.map((a, i) => {
    const [b, c] = [path[Math.max(0, i - 1)]!, path[Math.min(path.length - 1, i + 1)]!];
    const l = Math.hypot(c.x - b.x, c.z - b.z) || 1;
    return [-(c.z - b.z) / l, (c.x - b.x) / l] as const;
  });
  // Its edges go into the ground.
  const across = [-1, -0.92, -0.46, 0, 0.46, 0.92, 1];
  const at = (i: number, k: number): V3 => {
    const [x, z] = [path[i]!.x + side[i]![0] * across[k]! * half, path[i]!.z + side[i]![1] * across[k]! * half];
    return [x, height(x, z) + (k % 6 ? lift : -0.08), z];
  };
  for (let i = 0; i < path.length - 1; i++)
    for (let k = 0; k < 6; k++) {
      const [a, b, c, d] = [at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)];
      p.push(...a, ...b, ...c, ...a, ...c, ...d);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  return mapped(shaded(g, 1));
}

/* ---------- Blocks ---------- */
type Side = "n" | "s" | "e" | "w";
/** A way in across the sidewalk: the side it is on, its middle along that side, its width. */
export interface Way {
  side: Side;
  at: number;
  width: number;
}
interface Block {
  x: [number, number];
  z: [number, number];
  /** Sides with a street along them. */
  kerbs: Side[];
  ways?: Way[];
  walk?: boolean;
}
const ROUND = 5;
/** Points round a block's edge, clockwise from above starting at the north-west, with a name for each run. */
function edge(b: Block) {
  const [[x0, x1], [z0, z1]] = [b.x, b.z];
  const has = (s: Side) => b.kerbs.includes(s);
  const runs: { side: Side | "corner"; points: P2[] }[] = [];
  const r = (a: Side, c: Side) => (has(a) && has(c) ? ROUND : 0);
  const corner = (cx: number, cz: number, from: number, size: number) => {
    if (!size) return;
    runs.push({ side: "corner", points: Array.from({ length: 9 }, (_, i): P2 => [cx + size * Math.cos(from + (i / 8) * (Math.PI / 2)), cz + size * Math.sin(from + (i / 8) * (Math.PI / 2))]) });
  };
  const [nw, ne, se, sw] = [r("n", "w"), r("n", "e"), r("s", "e"), r("s", "w")];
  corner(x0 + nw, z0 + nw, Math.PI, nw);
  runs.push({ side: "n", points: [[x0 + nw, z0], [x1 - ne, z0]] });
  corner(x1 - ne, z0 + ne, -Math.PI / 2, ne);
  runs.push({ side: "e", points: [[x1, z0 + ne], [x1, z1 - se]] });
  corner(x1 - se, z1 - se, 0, se);
  runs.push({ side: "s", points: [[x1 - se, z1], [x0 + sw, z1]] });
  corner(x0 + sw, z1 - sw, Math.PI / 2, sw);
  runs.push({ side: "w", points: [[x0, z1 - sw], [x0, z0 + nw]] });
  return runs;
}
const RAMP = 1.5;
const inward: Record<Side, P2> = { n: [0, 1], s: [0, -1], e: [-1, 0], w: [1, 0] };
const DROP = 0.1;

export interface Ground {
  lawn: THREE.BufferGeometry[];
  kerb: THREE.BufferGeometry[];
  walk: THREE.BufferGeometry[];
  drive: THREE.BufferGeometry[];
  road: THREE.BufferGeometry[];
  paint: THREE.BufferGeometry[];
  yellow: THREE.BufferGeometry[];
}

/** One block: its lawn with notches for the ways in, the kerb round it, and the sidewalk. */
function block(b: Block, into: Ground) {
  const outline: P2[] = [];
  const [[x0, x1], [z0, z1]] = [b.x, b.z];
  // The street carries on under each rounded corner.
  for (const [ns, ew] of [["n", "w"], ["n", "e"], ["s", "w"], ["s", "e"]] as [Side, Side][])
    if (b.kerbs.includes(ns) && b.kerbs.includes(ew)) {
      const [x, z] = [ew === "w" ? x0 : x1 - ROUND, ns === "n" ? z0 : z1 - ROUND];
      into.road.push(patch(rect(x, x + ROUND, z, z + ROUND), -KERB));
    }
  for (const run of edge(b)) {
    if (run.side === "corner") {
      outline.push(...run.points);
      into.kerb.push(...kerb(run.points, []));
      continue;
    }
    const side = run.side;
    const [from, to] = run.points as [P2, P2];
    const alongX = side === "n" || side === "s";
    const dir = Math.sign(alongX ? to[0] - from[0] : to[1] - from[1]);
    const ways = (b.ways ?? []).filter((w) => w.side === side).sort((p, q) => (p.at - q.at) * dir);
    const [ix, iz] = inward[side];
    outline.push(from);
    for (const w of ways)
      for (const [s, deep] of [[-1, 0], [-1, 1], [1, 1], [1, 0]] as const) {
        const a = w.at + (dir * s * w.width) / 2;
        outline.push(alongX ? [a + 0, from[1] + iz * RAMP * deep] : [from[0] + ix * RAMP * deep, a]);
      }
    outline.push(to);
    if (!b.kerbs.includes(side)) continue;
    into.kerb.push(...kerb([from, to], ways.map((w) => [Math.abs(w.at - (alongX ? from[0] : from[1])), w.width])));
    for (const w of ways) {
      // The ramp: from the lawn's height down to the dropped kerb.
      const g = new THREE.PlaneGeometry(w.width, RAMP).rotateX(-Math.PI / 2).toNonIndexed();
      const p = g.getAttribute("position") as THREE.BufferAttribute;
      for (let i = 0; i < p.count; i++) {
        const [u, v] = [p.getX(i), p.getZ(i) / RAMP + 0.5];
        const [x, z] = alongX ? [w.at + u, from[1] + iz * RAMP * (1 - v)] : [from[0] + ix * RAMP * (1 - v), w.at + u];
        p.setXYZ(i, x, 0.004 - (DROP + 0.004) * v, z);
      }
      if (side === "n" || side === "w") for (let i = 0; i < p.count; i += 3) swapCorners(p, i + 1, i + 2);
      into.drive.push(mapped(shaded(g, 0.6)));
    }
    if (b.walk === false) continue;
    // A sidewalk 1.6 m wide, set back behind a planted verge.
    const [near, wide] = [2.1, 1.6];
    if (alongX) into.walk.push(patch(rect(x0 + near, x1 - near, Math.min(from[1] + iz * near, from[1] + iz * (near + wide)), Math.max(from[1] + iz * near, from[1] + iz * (near + wide))), 0.014));
    else into.walk.push(patch(rect(Math.min(from[0] + ix * near, from[0] + ix * (near + wide)), Math.max(from[0] + ix * near, from[0] + ix * (near + wide)), z0 + near, z1 - near), 0.0145));
  }
  into.lawn.push(patch(outline, 0));
}
function swapCorners(p: THREE.BufferAttribute, i: number, j: number) {
  const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
  p.setXYZ(i, p.getX(j), p.getY(j), p.getZ(j));
  p.setXYZ(j, x, y, z);
}

/** Cast kerb and gutter along a run, lowered where a way crosses it. The street is on the left. */
function kerb(points: P2[], ways: [at: number, width: number][]) {
  const profile = (drop: number): [out: number, y: number][] => [[-0.15, 0.001 - drop], [-0.015, 0.001 - drop], [0.005, -0.02 - drop * 0.9], [0.02, -KERB + 0.012], [0.32, -KERB + 0.004]];
  const list: { x: number; z: number; nx: number; nz: number; drop: number }[] = [];
  let run = 0;
  points.forEach((p, i) => {
    const [a, c] = [points[Math.max(0, i - 1)]!, points[Math.min(points.length - 1, i + 1)]!];
    const l = Math.hypot(c[0] - a[0], c[1] - a[1]) || 1;
    // Clockwise from above with +z toward the viewer: the street lies to the left of the direction of travel.
    const [nx, nz] = [(c[1] - a[1]) / l, -(c[0] - a[0]) / l];
    list.push({ x: p[0], z: p[1], nx, nz, drop: 0 });
    const next = points[i + 1];
    if (!next) return;
    const length = Math.hypot(next[0] - p[0], next[1] - p[1]);
    const put = (at: number, drop: number) => {
      const t = Math.min(1, Math.max(0, at / length));
      list.push({ x: p[0] + (next[0] - p[0]) * t, z: p[1] + (next[1] - p[1]) * t, nx, nz, drop });
    };
    for (const [at, width] of ways) for (const [d, drop] of [[-width / 2 - 0.5, 0], [-width / 2, DROP], [width / 2, DROP], [width / 2 + 0.5, 0]] as const) put(at - run + d, drop);
    run += length;
  });
  const p: number[] = [];
  for (let i = 0; i < list.length - 1; i++) {
    const [a, b] = [list[i]!, list[i + 1]!];
    const [pa, pb] = [profile(a.drop), profile(b.drop)];
    for (let k = 0; k < pa.length - 1; k++) {
      const at = (s: typeof a, q: [number, number]): V3 => [s.x + s.nx * q[0], q[1], s.z + s.nz * q[0]];
      const [q0, q1, q2, q3] = [at(a, pa[k]!), at(a, pa[k + 1]!), at(b, pb[k + 1]!), at(b, pb[k]!)];
      p.push(...q0, ...q2, ...q1, ...q0, ...q3, ...q2);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  return [mapped(shaded(g, 0.6))];
}

/** Everything flat, by what it is made of. `ways` are the drives' openings, by block. */
export function lay(ways: { care: Way[]; west: Way[]; second: Way[]; third: Way[]; fourth: Way[] }): Ground {
  const g: Ground = { lawn: [], kerb: [], walk: [], drive: [], road: [], paint: [], yellow: [] };
  const [main, second, third, fourth] = across as [number, number, number, number];
  const [elm, oak, far] = up as [number, number, number];
  const rows: [number, number, Side[]][] = [
    [second + HALF, main - HALF, ["n", "s"]],
    [third + HALF, second - HALF, ["n", "s"]],
    [fourth + HALF, third - HALF, ["n", "s"]],
    [-EDGE, fourth - HALF, ["s"]],
  ];
  const columns: [number, number, Side[]][] = [
    [-EDGE, far - HALF, ["e"]],
    [far + HALF, oak - HALF, ["e", "w"]],
    [oak + HALF, elm - HALF, ["e", "w"]],
  ];
  rows.forEach(([z0, z1, ns], r) => columns.forEach(([x0, x1, ew], c) => {
    const list = [ways.west, ways.second, ways.third, ways.fourth][r]!;
    block({ x: [x0, x1], z: [z0, z1], kerbs: [...ns, ...ew], ways: list.filter((w) => (w.side === "n" || w.side === "s" ? w.at > x0 && w.at < x1 : c === 2)) }, g);
  }));
  // The care centre's own block runs back to the cemetery's fence without a street between.
  const road = [toGate.x - 3.4, toGate.x + 3.4] as const;
  block({ x: [elm + HALF, road[0]], z: [toGate.end, main - HALF], kerbs: ["s", "e", "w"], ways: ways.care }, g);
  block({ x: [road[1], EDGE], z: [toGate.end, main - HALF], kerbs: ["s", "w"] }, g);
  block({ x: [elm + HALF, 34], z: [-EDGE, toGate.end], kerbs: ["w"] }, g);
  block({ x: [152, EDGE], z: [-EDGE, toGate.end], kerbs: [] }, g);
  block({ x: [34, 152], z: [-EDGE, -132], kerbs: [] }, g);
  block({ x: [-EDGE, EDGE], z: [main + HALF, EDGE], kerbs: ["n"] }, g);
  g.lawn.push(slope());

  /* Carriageways, and what is painted on them. */
  const y = -KERB;
  g.road.push(patch(rect(-EDGE, EDGE, main - HALF, main + HALF), y));
  for (const z of [second, third, fourth]) g.road.push(patch(rect(-EDGE, elm + HALF, z - HALF, z + HALF), y));
  for (const x of up) g.road.push(patch(rect(x - HALF, x + HALF, -EDGE, main), y));
  g.road.push(patch(rect(road[0] - 0.02, road[1] + 0.02, toGate.end, main), y));
  const line = (x0: number, x1: number, z0: number, z1: number, list = g.paint) => list.push(patch(rect(x0, x1, z0, z1), y + 0.005));
  const crossings = [...up, toGate.x];
  const spans = (from: number, to: number, cuts: number[], gap: number) => {
    const at = [from, ...cuts.filter((c) => c > from && c < to).sort((a, b) => a - b).flatMap((c) => [c - gap, c + gap]), to];
    return Array.from({ length: at.length / 2 }, (_, i) => [at[2 * i]!, at[2 * i + 1]!] as const);
  };
  for (const z of across)
    for (const [a, b] of spans(-EDGE, z === main ? EDGE : elm, crossings, HALF + 5)) if (b > a) for (const s of [-0.11, 0.11]) line(a, b, z + s - 0.05, z + s + 0.05, g.yellow);
  for (const x of up) for (const [a, b] of spans(-EDGE, main - HALF - 5, across, HALF + 5)) for (const s of [-0.11, 0.11]) line(x + s - 0.05, x + s + 0.05, a, b, g.yellow);
  // Stop bars and ladder crossings where the side streets meet the others.
  for (const x of crossings)
    for (const z of across) {
      if (x === toGate.x && z !== main) continue;
      const inner = z + (z === main ? -1 : 1) * (HALF + 0.9);
      const w = x === toGate.x ? 3.4 : HALF;
      for (let i = 0; i * 0.9 < 2 * w - 0.6; i++) line(x - w + 0.45 + i * 0.9, x - w + 0.9 + i * 0.9, Math.min(inner, inner + Math.sign(inner - z) * 2.4), Math.max(inner, inner + Math.sign(inner - z) * 2.4));
      const bar = inner + Math.sign(inner - z) * 3.6;
      const lane = z === main || inner < z ? [x - w + 0.1, x - 0.2] : [x + 0.2, x + w - 0.1];
      line(lane[0]!, lane[1]!, bar - 0.25, bar + 0.25);
    }
  return g;
}

/** The cemetery's ground: a grid over the hill whose lines pass along the opened grave's edges. */
function slope() {
  const cuts = (from: number, to: number, step: number, at: number[]) => {
    const list = [...at];
    for (let v = from; v <= to + 1e-6; v += step) if (at.every((a) => Math.abs(a - v) > step * 0.4)) list.push(v);
    return list.sort((a, b) => a - b);
  };
  const [gx, gz] = [plot.length / 2, plot.width / 2];
  const xs = cuts(34, 152, 1.475, [plot.x - gx, plot.x + gx]);
  const zs = cuts(-132, toGate.end, 1.616, [plot.z - gz, plot.z + gz]);
  const p: number[] = [];
  for (let i = 0; i < xs.length - 1; i++)
    for (let k = 0; k < zs.length - 1; k++) {
      const [x0, x1, z0, z1] = [xs[i]!, xs[i + 1]!, zs[k]!, zs[k + 1]!];
      const [mx, mz] = [(x0 + x1) / 2, (z0 + z1) / 2];
      if (Math.abs(mx - plot.x) < gx && Math.abs(mz - plot.z) < gz) continue;
      const at = (x: number, z: number): V3 => [x, ground(x, z), z];
      p.push(...at(x0, z0), ...at(x0, z1), ...at(x1, z1), ...at(x0, z0), ...at(x1, z1), ...at(x1, z0));
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  return mapped(shaded(g, 1.2));
}

/** The ridges round the town, from where the blocks end. */
export function ridges() {
  const [around, out] = [120, 14];
  const p: number[] = [];
  const at = (i: number, k: number): V3 => {
    const a = (i / around) * Math.PI * 2;
    const r = 250 + 500 * (k / out) ** 1.3;
    const [x, z] = [r * Math.cos(a), -40 + r * Math.sin(a)];
    // Under the edge of town, until the ground begins to rise.
    return [x, Math.max(-0.4, ground(x, z) - 0.4), z];
  };
  for (let i = 0; i < around; i++) for (let k = 0; k < out; k++) p.push(...at(i, k), ...at(i + 1, k), ...at(i + 1, k + 1), ...at(i, k), ...at(i + 1, k + 1), ...at(i, k + 1));
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(p, 3));
  const h = shaded(g, 2);
  // Seen from inside: make sure it faces up.
  const n = h.getAttribute("normal") as THREE.BufferAttribute;
  if (n.getY(0) < 0) {
    const q = h.getAttribute("position") as THREE.BufferAttribute;
    for (let i = 0; i < q.count; i += 3) swapCorners(q, i + 1, i + 2);
    for (let i = 0; i < n.count; i++) n.setXYZ(i, -n.getX(i), -n.getY(i), -n.getZ(i));
  }
  return mapped(h);
}

/** A street lamp: a tapered steel pole on its footing, a bracket and a flat LED head over the street, which is toward +z. */
export function streetLamp() {
  const pole = mapped(new THREE.CylinderGeometry(0.052, 0.09, 7.6, 12).translate(0, 3.8, 0));
  const arm = mapped(new THREE.TubeGeometry(new THREE.CatmullRomCurve3([[0, 7.25, 0], [0, 7.7, 0.35], [0, 7.92, 1.1], [0, 7.95, 1.7]].map(([x, y, z]) => new THREE.Vector3(x, y, z))), 12, 0.034, 8));
  const steel = [pole, arm, box(0.3, 0.03, 0.3, 0.004).translate(0, 0.015, 0), box(0.14, 0.24, 0.03, 0.004).translate(0, 0.7, 0.075), mapped(new THREE.CylinderGeometry(0.13, 0.13, 0.16, 12).translate(0, 0.08, 0))];
  const head = box(0.26, 0.075, 0.62, 0.02).translate(0, 7.96, 1.95);
  const lens = box(0.2, 0.012, 0.42, 0.002).translate(0, 7.918, 1.98);
  return { steel, head, lens, light: [0, 7.8, 1.98] as V3, materials: { steel: stuff.galvanized(), head: stuff.paint("#4a5054"), lens: stuff.lamp("#ffd9a6", 9) } };
}
