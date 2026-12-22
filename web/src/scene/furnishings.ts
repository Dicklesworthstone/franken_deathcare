/**
 * Furniture and equipment for the company's buildings. Each function draws one piece into a Frame
 * whose origin is on the floor under the middle of the piece, with its front toward +z. Wall-hung
 * pieces take the wall face as z = 0 and heights from the floor.
 */
import * as THREE from "three";
import { type Frame, type M, type P2 } from "./joinery";
import { box, pipe, TAU, turned, type V3 } from "./kit";
import { stuff } from "./stuff";

/** The materials the furniture shares, so that a furnished building stays within its count. */
export function furnishingKit() {
  return {
    wood: stuff.timber("#d9bfa4"),
    fabric: stuff.flat("#6d7f70", 0.94),
    white: stuff.paint("#eceae4"),
    dark: stuff.paint("#30353a"),
    steel: stuff.stainless("#e6e8ea"),
    chrome: stuff.chrome(),
    rubber: stuff.rubber(),
    leaf: stuff.flat("#3f6b3a", 0.7),
    accent: stuff.flat("#a33b32", 0.55),
    lamp: stuff.lamp("#ffe6c0", 1.6),
  };
}
export type Kit = ReturnType<typeof furnishingKit>;

/* ---------- Small shapes ---------- */
/** An upright cylinder. */
export function cyl(f: Frame, mat: M, x: number, y0: number, y1: number, z: number, r: number, segments = 10) {
  const g = turned([[0, y0], [r, y0], [r, y1], [0, y1]], segments);
  g.translate(x, 0, z);
  f.put(mat, g);
}
/** A wheel or disc whose axle runs along x (or along z). */
export function wheel(f: Frame, mat: M, x: number, y: number, z: number, r: number, width: number, axle: "x" | "z" = "x", segments = 12) {
  const g = turned([[0, -width / 2], [r * 0.82, -width / 2], [r, -width * 0.3], [r, width * 0.3], [r * 0.82, width / 2], [0, width / 2]], segments);
  if (axle === "x") g.rotateZ(Math.PI / 2);
  else g.rotateX(Math.PI / 2);
  g.translate(x, y, z);
  f.put(mat, g);
}
/** A round tube through points. */
export function tube(f: Frame, mat: M, line: V3[], r: number, segments = 6, tension = 0) {
  f.put(mat, pipe(line, r, segments, false, tension));
}
const soft = (f: Frame, mat: M, x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, edge = 0.035) => f.box(mat, x0, x1, y0, y1, z0, z1, edge);
/** A swivel castor under a leg: fork and wheel, standing on y = 0. */
function castor(f: Frame, k: Kit, x: number, z: number, r = 0.04, top = r * 2.4) {
  wheel(f, k.rubber, x, r, z, r, r * 0.8, "x", 10);
  for (const s of [-1, 1]) f.box(k.dark, x + s * r * 0.55 - 0.004, x + s * r * 0.55 + 0.004, r, r * 2.1, z - 0.012, z + 0.012);
  f.box(k.dark, x - r * 0.6, x + r * 0.6, r * 2.05, r * 2.3, z - 0.022, z + 0.022);
  cyl(f, k.chrome, x, r * 2.3, top, z, 0.012, 6);
}

/* ---------- Office ---------- */
/** A wide desk: top with a cable grommet, two panel ends, a drawer pedestal and a modesty panel. */
export function desk(f: Frame, k: Kit = furnishingKit(), w = 2.2, d = 0.9) {
  soft(f, k.wood, -w / 2, w / 2, 0.71, 0.75, -d / 2, d / 2, 0.008);
  for (const x of [-w / 2 + 0.04, w / 2 - 0.08]) f.box(k.wood, x, x + 0.04, 0, 0.71, -d / 2 + 0.05, d / 2 - 0.05);
  f.box(k.wood, -w / 2 + 0.08, w / 2 - 0.08, 0.3, 0.68, -d / 2 + 0.1, -d / 2 + 0.12);
  const p = w / 2 - 0.55;
  f.box(k.wood, p, p + 0.45, 0.06, 0.71, -d / 2 + 0.14, d / 2 - 0.08);
  for (const [y0, y1] of [[0.07, 0.36], [0.375, 0.53], [0.545, 0.7]]) {
    f.box(k.wood, p + 0.008, p + 0.442, y0!, y1!, d / 2 - 0.08, d / 2 - 0.062);
    f.box(k.chrome, p + 0.16, p + 0.29, y1! - 0.05, y1! - 0.035, d / 2 - 0.062, d / 2 - 0.04);
  }
  cyl(f, k.dark, -0.1, 0.75, 0.753, -d / 2 + 0.12, 0.04, 12);
}
/**
 * A monitor on a jointed arm clamped to the desk edge behind it. `y` is the desk top. The screen
 * itself is left to {@link screen}, to be set at [x, y + 0.3, z + 0.012] in this frame.
 */
export function monitorArm(f: Frame, k: Kit, x: number, y: number, z: number, clampZ = z - 0.22) {
  f.box(k.dark, x - 0.05, x + 0.05, y - 0.05, y + 0.012, clampZ - 0.02, clampZ + 0.08);
  cyl(f, k.chrome, x, y, y + 0.27, clampZ, 0.018, 8);
  f.bar(k.dark, [x, y + 0.27, clampZ], [x + 0.1, y + 0.29, (clampZ + z) / 2 - 0.02], 0.045, 0.03);
  f.bar(k.dark, [x + 0.1, y + 0.29, (clampZ + z) / 2 - 0.02], [x, y + 0.3, z - 0.06], 0.045, 0.03);
  f.box(k.dark, x - 0.06, x + 0.06, y + 0.24, y + 0.36, z - 0.06, z - 0.02);
  soft(f, k.dark, x - 0.312, x + 0.312, y + 0.118, y + 0.482, z - 0.02, z + 0.008, 0.006);
}
/**
 * A 0.6 by 0.34 m screen as its own mesh, facing +z, with texture coordinates from 0 to 1, so
 * that a live canvas can be put on it.
 */
export function screen(name: string, material: THREE.Material = stuff.lamp("#7fa6c8", 0.55)) {
  const m = new THREE.Mesh(new THREE.PlaneGeometry(0.6, 0.34), material);
  m.name = name;
  return m;
}
export function keyboard(f: Frame, k: Kit, x: number, y: number, z: number) {
  f.box(k.dark, x - 0.22, x + 0.22, y, y + 0.018, z - 0.07, z + 0.07, 0.004);
  for (let row = 0; row < 5; row++)
    for (let i = 0; i < 14; i++) f.quad(k.rubber, ...keyTop(x - 0.203 + i * 0.029, y + 0.0205, z - 0.052 + row * 0.024), [0, 1, 0]);
}
const keyTop = (x: number, y: number, z: number): [V3, V3, V3, V3] => [[x, y, z], [x + 0.023, y, z], [x + 0.023, y, z + 0.019], [x, y, z + 0.019]];
export function mouse(f: Frame, k: Kit, x: number, y: number, z: number) {
  soft(f, k.dark, x - 0.032, x + 0.032, y, y + 0.032, z - 0.055, z + 0.055, 0.014);
  f.box(k.chrome, x - 0.005, x + 0.005, y + 0.031, y + 0.037, z - 0.035, z - 0.012);
}
/** A jointed desk lamp with a lit bell shade. */
export function deskLamp(f: Frame, k: Kit, x: number, y: number, z: number) {
  cyl(f, k.dark, x, y, y + 0.025, z, 0.085, 14);
  f.rod(k.chrome, [x, y + 0.02, z], [x - 0.08, y + 0.3, z - 0.02], 0.012).rod(k.chrome, [x - 0.08, y + 0.3, z - 0.02], [x + 0.1, y + 0.45, z + 0.08], 0.012);
  const g = turned([[0.018, 0.085], [0.04, 0.075], [0.082, 0], [0.09, 0.005], [0.045, 0.085], [0.02, 0.1]], 14);
  g.translate(x + 0.12, y + 0.34, z + 0.1);
  f.put(k.dark, g);
  cyl(f, k.lamp, x + 0.12, y + 0.35, y + 0.385, z + 0.1, 0.04, 10);
}
export function phone(f: Frame, k: Kit, x: number, y: number, z: number) {
  soft(f, k.dark, x - 0.1, x + 0.1, y, y + 0.045, z - 0.1, z + 0.1, 0.012);
  soft(f, k.dark, x - 0.095, x - 0.04, y + 0.045, y + 0.085, z - 0.105, z + 0.105, 0.018);
  for (let i = 0; i < 3; i++) for (let j = 0; j < 4; j++) f.box(k.chrome, x + i * 0.028, x + i * 0.028 + 0.016, y + 0.045, y + 0.05, z - 0.02 + j * 0.026, z - 0.004 + j * 0.026);
  f.box(k.rubber, x - 0.005, x + 0.08, y + 0.045, y + 0.048, z - 0.08, z - 0.04);
  const curl: V3[] = Array.from({ length: 33 }, (_, i) => [x - 0.07 + 0.012 * Math.cos((i * Math.PI) / 2), y + 0.012 + 0.008 * Math.sin((i * Math.PI) / 2), z + 0.105 + i * 0.0028]);
  tube(f, k.rubber, curl, 0.003, 4, 0.4);
}
/** A task chair: five-star base on castors, gas column, seat, curved back and arms. */
export function taskChair(f: Frame, k: Kit = furnishingKit()) {
  for (let i = 0; i < 5; i++) {
    const a = (i * TAU) / 5 + 0.3;
    const [x, z] = [0.3 * Math.sin(a), 0.3 * Math.cos(a)];
    f.bar(k.dark, [0, 0.13, 0], [x, 0.09, z], 0.05, 0.03);
    castor(f, k, x, z, 0.03, 0.09);
  }
  cyl(f, k.dark, 0, 0.11, 0.3, 0, 0.038);
  cyl(f, k.chrome, 0, 0.3, 0.43, 0, 0.022);
  f.box(k.dark, -0.12, 0.12, 0.42, 0.45, -0.14, 0.12);
  soft(f, k.fabric, -0.25, 0.25, 0.45, 0.53, -0.23, 0.25, 0.035);
  f.bar(k.dark, [0, 0.44, -0.18], [0, 0.66, -0.3], 0.07, 0.025);
  for (const [x, turn, dz] of [[-0.16, 0.18, 0.015], [0, 0, 0], [0.16, -0.18, 0.015]] as const) soft(f.sub(x, 0, -0.27 + dz, turn), k.fabric, -0.085, 0.085, 0.62, 1.08, -0.035, 0.035, 0.028);
  for (const s of [-1, 1]) {
    f.bar(k.dark, [s * 0.2, 0.44, -0.04], [s * 0.3, 0.46, -0.04], 0.05, 0.02).bar(k.dark, [s * 0.3, 0.46, -0.04], [s * 0.3, 0.68, -0.04], 0.04, 0.03);
    soft(f, k.dark, s * 0.3 - 0.035, s * 0.3 + 0.035, 0.68, 0.71, -0.16, 0.14, 0.012);
  }
}
export function filingCabinet(f: Frame, k: Kit = furnishingKit()) {
  soft(f, k.white, -0.24, 0.24, 0, 1.32, -0.31, 0.3, 0.008);
  for (let i = 0; i < 4; i++) {
    const y = 0.05 + i * 0.315;
    f.box(k.white, -0.22, 0.22, y, y + 0.3, 0.3, 0.315);
    f.box(k.chrome, -0.08, 0.08, y + 0.2, y + 0.225, 0.315, 0.34);
    f.box(k.dark, -0.05, 0.05, y + 0.245, y + 0.275, 0.315, 0.318);
  }
  cyl(f, k.chrome, 0.18, 1.27, 1.29, 0.32, 0.012, 6);
}
/** A round wall clock at ten past ten, `y` its centre. */
export function wallClock(f: Frame, k: Kit, x: number, y: number, r = 0.18) {
  wheel(f, k.dark, x, y, 0.02, r, 0.04, "z", 24);
  wheel(f, k.white, x, y, 0.042, r * 0.88, 0.006, "z", 24);
  for (let i = 0; i < 12; i++) {
    const a = (i * TAU) / 12;
    const [s, c] = [Math.sin(a), Math.cos(a)];
    f.bar(k.dark, [x + s * r * 0.66, y + c * r * 0.66, 0.048], [x + s * r * 0.8, y + c * r * 0.8, 0.048], 0.008, 0.004);
  }
  const hand = (a: number, len: number, w: number, z: number) => f.bar(k.dark, [x, y, z], [x + Math.sin(a) * r * len, y + Math.cos(a) * r * len, z], w, 0.004);
  hand((-55 * Math.PI) / 180, 0.45, 0.014, 0.052);
  hand(Math.PI / 3, 0.72, 0.009, 0.057);
  wheel(f, k.accent, x, y, 0.062, 0.012, 0.008, "z", 8);
}
export function printer(f: Frame, k: Kit, x: number, y: number, z: number) {
  soft(f, k.white, x - 0.22, x + 0.22, y, y + 0.16, z - 0.2, z + 0.2, 0.015);
  soft(f, k.dark, x - 0.21, x + 0.21, y + 0.16, y + 0.24, z - 0.19, z + 0.16, 0.015);
  f.box(k.dark, x - 0.15, x + 0.15, y + 0.03, y + 0.075, z + 0.2, z + 0.204);
  f.box(k.white, x - 0.12, x + 0.12, y + 0.08, y + 0.088, z + 0.12, z + 0.3);
  f.bar(k.white, [x, y + 0.2, z - 0.18], [x, y + 0.36, z - 0.27], 0.24, 0.006);
  f.box(k.lamp, x + 0.15, x + 0.175, y + 0.115, y + 0.13, z + 0.2, z + 0.203);
}
/** A potted plant; `tall` 1 is about 1.2 m. */
export function plant(f: Frame, k: Kit, x: number, y: number, z: number, tall = 1) {
  const pot = turned([[0, 0], [0.13 * tall, 0], [0.18 * tall, 0.34 * tall], [0.2 * tall, 0.36 * tall], [0.165 * tall, 0.36 * tall], [0.15 * tall, 0.32 * tall], [0, 0.32 * tall]], 16);
  pot.translate(x, y, z);
  f.put(k.dark, pot);
  for (let i = 0; i < 46; i++) {
    const a = i * 2.39996;
    const t = i / 45;
    const reach = (0.1 + 0.22 * Math.sin(t * Math.PI * 0.9)) * tall;
    const top: V3 = [x + Math.cos(a) * reach, y + (0.5 + 0.65 * t) * tall, z + Math.sin(a) * reach];
    if (i % 3 === 0) f.rod(k.leaf, [x, y + 0.3 * tall, z], top, 0.008 * tall);
    leaf(f, k.leaf, top, a, 0.17 * tall, 0.4 - t);
  }
}
/** A pointed leaf, two-sided, growing out in direction `a`. */
function leaf(f: Frame, mat: M, at: V3, a: number, length: number, droop: number) {
  const [c, s] = [Math.cos(a), Math.sin(a)];
  const p = (u: number, v: number, h: number): V3 => [at[0] + c * u - s * v, at[1] + h, at[2] + s * u + c * v];
  const blade: V3[] = [p(-length * 0.4, 0, 0), p(0, length * 0.3, 0.012), p(length * 0.6, 0, -droop * length * 0.5), p(0, -length * 0.3, 0.012)];
  for (const out of [[0, 1, 0], [0, -1, 0]] as V3[]) f.quad(mat, blade[0]!, blade[1]!, blade[2]!, blade[3]!, out);
}
export function mug(f: Frame, k: Kit, x: number, y: number, z: number) {
  const g = turned([[0, 0], [0.038, 0], [0.042, 0.095], [0.035, 0.095], [0.033, 0.012], [0, 0.012]], 14);
  g.translate(x, y, z);
  f.put(k.accent, g);
  tube(f, k.accent, [[x + 0.04, y + 0.075, z], [x + 0.068, y + 0.062, z], [x + 0.064, y + 0.03, z], [x + 0.04, y + 0.022, z]], 0.006, 5);
}

/* ---------- Arrangement room ---------- */
export function roundTable(f: Frame, k: Kit = furnishingKit(), r = 0.65) {
  const top = turned([[0, 0.71], [r - 0.02, 0.71], [r, 0.725], [r, 0.74], [r - 0.012, 0.75], [0, 0.75]], 40);
  f.put(k.wood, top);
  const leg = turned([[0, 0.04], [0.11, 0.04], [0.07, 0.1], [0.05, 0.3], [0.07, 0.5], [0.05, 0.66], [0.16, 0.71], [0, 0.71]], 16);
  f.put(k.wood, leg);
  for (let i = 0; i < 4; i++) {
    const a = (i * TAU) / 4 + Math.PI / 4;
    f.bar(k.wood, [0, 0.09, 0], [Math.sin(a) * 0.38, 0.025, Math.cos(a) * 0.38], 0.07, 0.05);
  }
}
/** An upholstered chair with arms, on turned timber legs. */
export function armchair(f: Frame, k: Kit = furnishingKit()) {
  for (const x of [-0.27, 0.27])
    for (const z of [-0.25, 0.25]) {
      const g = turned([[0, 0], [0.018, 0], [0.032, 0.22], [0, 0.22]], 8);
      g.translate(x, 0, z);
      f.put(k.wood, g);
    }
  soft(f, k.fabric, -0.32, 0.32, 0.21, 0.36, -0.3, 0.31, 0.03);
  soft(f, k.fabric, -0.24, 0.24, 0.36, 0.47, -0.2, 0.32, 0.045);
  soft(f.sub(0, 0, -0.26), k.fabric, -0.3, 0.3, 0.36, 0.98, -0.07, 0.07, 0.06);
  soft(f, k.fabric, -0.22, 0.22, 0.5, 0.9, -0.21, -0.16, 0.022);
  for (const s of [-1, 1]) {
    soft(f, k.fabric, s * 0.29 - 0.055, s * 0.29 + 0.055, 0.36, 0.6, -0.2, 0.28, 0.035);
    soft(f, k.wood, s * 0.29 - 0.045, s * 0.29 + 0.045, 0.6, 0.63, -0.19, 0.29, 0.012);
  }
}
/** A table lamp with a turned base and a lit drum shade. */
export function tableLamp(f: Frame, k: Kit, x: number, y: number, z: number) {
  const base = turned([[0, 0], [0.09, 0], [0.085, 0.025], [0.04, 0.05], [0.08, 0.14], [0.055, 0.23], [0.015, 0.26], [0.012, 0.34], [0, 0.34]], 16);
  base.translate(x, y, z);
  f.put(k.dark, base);
  const shade = turned([[0.18, 0.28], [0.13, 0.48], [0.122, 0.48], [0.172, 0.28]], 24);
  shade.translate(x, y, z);
  f.put(k.lamp, shade);
  for (const h of [0.28, 0.48]) wheelRing(f, k.chrome, x, y + h, z, h < 0.4 ? 0.178 : 0.128);
}
function wheelRing(f: Frame, mat: M, x: number, y: number, z: number, r: number) {
  const g = new THREE.TorusGeometry(r, 0.005, 4, 24);
  g.rotateX(Math.PI / 2);
  g.translate(x, y, z);
  f.put(mat, g.toNonIndexed());
}
export function tissueBox(f: Frame, k: Kit, x: number, y: number, z: number) {
  soft(f, k.wood, x - 0.075, x + 0.075, y, y + 0.1, z - 0.075, z + 0.075, 0.006);
  f.box(k.dark, x - 0.04, x + 0.04, y + 0.1, y + 0.102, z - 0.015, z + 0.015);
  f.tris(k.white, [[[x - 0.035, y + 0.1, z], [x + 0.03, y + 0.1, z], [x + 0.005, y + 0.17, z + 0.012]]], [0, 0, 1]);
  f.tris(k.white, [[[x - 0.035, y + 0.1, z], [x + 0.03, y + 0.1, z], [x + 0.005, y + 0.17, z + 0.012]]], [0, 0, -1]);
  f.tris(k.white, [[[x - 0.02, y + 0.1, z - 0.01], [x + 0.035, y + 0.1, z + 0.008], [x - 0.01, y + 0.155, z - 0.022]]], [0, 0, 1]);
  f.tris(k.white, [[[x - 0.02, y + 0.1, z - 0.01], [x + 0.035, y + 0.1, z + 0.008], [x - 0.01, y + 0.155, z - 0.022]]], [0, 0, -1]);
}
/** A vase of cut flowers: white blooms and a few red among leaves. */
export function flowers(f: Frame, k: Kit, x: number, y: number, z: number, size = 1) {
  const vase = turned([[0, 0], [0.05, 0], [0.08, 0.07], [0.045, 0.19], [0.062, 0.24], [0.052, 0.24], [0.038, 0.19], [0, 0.19]].map(([r, h]) => [r! * size, h! * size] as [number, number]), 16);
  vase.translate(x, y, z);
  f.put(k.steel, vase);
  for (let i = 0; i < 17; i++) {
    const a = i * 2.39996;
    const t = Math.sqrt(i / 17);
    const at: V3 = [x + Math.cos(a) * t * 0.17 * size, y + (0.48 - t * t * 0.13 + (i % 3) * 0.015) * size, z + Math.sin(a) * t * 0.17 * size];
    f.rod(k.leaf, [x, y + 0.18 * size, z], at, 0.005);
    const head = i % 4 === 1 ? k.accent : k.white;
    for (let p = 0; p < 6; p++) {
      const b = (p * TAU) / 6 + a;
      const r = 0.038 * size;
      f.tris(head, [[at, [at[0] + Math.cos(b - 0.5) * r, at[1] + 0.012, at[2] + Math.sin(b - 0.5) * r], [at[0] + Math.cos(b + 0.5) * r, at[1] + 0.012, at[2] + Math.sin(b + 0.5) * r]]], [0, 1, 0]);
    }
    if (i % 2) leaf(f, k.leaf, [at[0] * 0.6 + x * 0.4, at[1] - 0.12 * size, at[2] * 0.6 + z * 0.4], a + 1, 0.11 * size, 0.3);
  }
}
/** An open bookcase with books and a few ornaments, its back at z = 0. */
export function bookshelf(f: Frame, k: Kit, w = 1.1, h = 2.05, seed = 1) {
  const d = 0.32;
  f.box(k.wood, -w / 2, -w / 2 + 0.035, 0, h, 0.01, d).box(k.wood, w / 2 - 0.035, w / 2, 0, h, 0.01, d);
  f.box(k.wood, -w / 2, w / 2, 0, h, 0, 0.012);
  f.box(k.wood, -w / 2 - 0.02, w / 2 + 0.02, h, h + 0.05, 0, d + 0.02);
  const covers = [k.fabric, k.accent, k.dark, k.white, k.wood];
  let n = seed;
  const next = () => ((n = (n * 1103515245 + 12345) % 2147483648) / 2147483648);
  for (let y = 0.06; y < h - 0.3; y += 0.39) {
    f.box(k.wood, -w / 2 + 0.035, w / 2 - 0.035, y, y + 0.028, 0.012, d - 0.01);
    for (let x = -w / 2 + 0.05; x < w / 2 - 0.1; ) {
      const t = 0.025 + next() * 0.03;
      if (next() < 0.07) {
        x += 0.14;
        continue;
      }
      const tall = 0.21 + next() * 0.1;
      f.box(covers[Math.floor(next() * covers.length)]!, x, x + t, y + 0.028, y + 0.028 + tall, 0.05, 0.22 + next() * 0.04);
      x += t + 0.004;
    }
  }
}
/** A pair of pleated curtains drawn back beside a window, on a pole. `x` is the window's middle. */
export function curtainPair(f: Frame, mat: M, pole: M, x: number, w: number, y0: number, y1: number, z = 0.11) {
  const drop = (from: number, to: number) => {
    const n = 16;
    const at = (i: number): [number, number] => [from + ((to - from) * i) / n, z + 0.035 * Math.sin((i * Math.PI) / 2)];
    for (let i = 0; i < n; i++) {
      const [[x0, z0], [x1, z1]] = [at(i), at(i + 1)];
      for (const out of [1, -1]) f.quad(mat, [x0, y0, z0], [x1, y0, z1], [x1, y1, z1], [x0, y1, z0], [0, 0, out]);
    }
  };
  drop(x - w / 2 - 0.3, x - w / 2 + 0.08);
  drop(x + w / 2 - 0.08, x + w / 2 + 0.3);
  f.box(pole, x - w / 2 - 0.4, x + w / 2 + 0.4, y1, y1 + 0.028, z - 0.014, z + 0.014);
  for (const s of [-1, 1]) {
    wheel(f, pole, x + s * (w / 2 + 0.43), y1 + 0.014, z, 0.028, 0.06, "x", 8);
    f.box(pole, x + s * (w / 2 + 0.36) - 0.01, x + s * (w / 2 + 0.36) + 0.01, y1, y1 + 0.028, 0, z);
  }
}
/** A framed landscape in oils hung on the wall; there are four to choose from. */
export function picture(f: Frame, k: Kit, x: number, y: number, which: 0 | 1 | 2 | 3, w = 0.7, h = 0.5) {
  f.box(k.wood, x - w / 2, x + w / 2, y - h / 2, y + h / 2, 0, 0.03, 0.006);
  f.box(k.white, x - w / 2 + 0.05, x + w / 2 - 0.05, y - h / 2 + 0.05, y + h / 2 - 0.05, 0.03, 0.033);
  const canvas = new THREE.PlaneGeometry(w - 0.2, h - 0.2).toNonIndexed();
  const uv = canvas.getAttribute("uv");
  // Its own quarter of the sheet, a little in from the edges so that the neighbours never show.
  for (let i = 0; i < uv.count; i++) uv.setXY(i, ((which % 2) + 0.03 + 0.94 * uv.getX(i)) / 2, ((which >> 1) + 0.03 + 0.94 * uv.getY(i)) / 2);
  f.put(stuff.paintings(), canvas.translate(x, y, 0.0345), true);
}

/* ---------- Care room ---------- */
/** A stainless work table on four braked castors, with a raised rim and a lower shelf. Long side along x. */
export function workTable(f: Frame, k: Kit = furnishingKit(), w = 2.1, d = 0.75) {
  f.box(k.steel, -w / 2, w / 2, 0.86, 0.885, -d / 2, d / 2);
  for (const [a, b, c, e] of [[-w / 2, w / 2, d / 2 - 0.025, d / 2], [-w / 2, w / 2, -d / 2, -d / 2 + 0.025], [-w / 2, -w / 2 + 0.025, -d / 2 + 0.025, d / 2 - 0.025], [w / 2 - 0.025, w / 2, -d / 2 + 0.025, d / 2 - 0.025]]) f.box(k.steel, a!, b!, 0.885, 0.91, c!, e!, 0.006);
  for (const x of [-w / 2 + 0.09, w / 2 - 0.09])
    for (const z of [-d / 2 + 0.07, d / 2 - 0.07]) {
      f.box(k.steel, x - 0.022, x + 0.022, 0.19, 0.86, z - 0.022, z + 0.022);
      castor(f, k, x, z, 0.075, 0.2);
      f.box(k.accent, x - 0.03, x + 0.03, 0.155, 0.17, z + 0.03, z + 0.08);
    }
  f.box(k.steel, -w / 2 + 0.07, w / 2 - 0.07, 0.34, 0.36, -d / 2 + 0.05, d / 2 - 0.05);
  tube(f, k.chrome, [[w / 2 - 0.01, 0.84, -d / 2 + 0.1], [w / 2 + 0.07, 0.84, -d / 2 + 0.1], [w / 2 + 0.07, 0.84, d / 2 - 0.1], [w / 2 - 0.01, 0.84, d / 2 - 0.1]], 0.014, 7);
}
/** A two-station scrub sink hung on the wall (z = 0) with gooseneck taps and knee panels. */
export function scrubSink(f: Frame, k: Kit = furnishingKit()) {
  const [w, d] = [1.5, 0.55];
  f.box(k.steel, -w / 2, w / 2, 0.66, 0.69, 0, d);
  f.box(k.steel, -w / 2, w / 2, 0.69, 0.92, d - 0.035, d, 0.012);
  for (const x of [-w / 2, -0.015, w / 2 - 0.03]) f.box(k.steel, x, x + 0.03, 0.69, 0.92, 0, d - 0.035);
  f.box(k.steel, -w / 2, w / 2, 0.69, 1.35, 0, 0.025);
  f.box(k.steel, -w / 2 + 0.05, w / 2 - 0.05, 0.22, 0.66, 0.04, 0.09);
  for (const x of [-w / 4, w / 4]) {
    tube(f, k.chrome, [[x, 1.06, 0.03], [x, 1.22, 0.06], [x, 1.25, 0.18], [x, 1.19, 0.27], [x, 1.11, 0.27]], 0.016, 8, 0.3);
    for (const s of [-0.11, 0.11]) {
      wheel(f, k.chrome, x + s, 1.04, 0.045, 0.025, 0.04, "z", 10);
      f.bar(k.chrome, [x + s, 1.04, 0.075], [x + s + Math.sign(s) * 0.08, 1.05, 0.09], 0.016, 0.012);
    }
    cyl(f, k.dark, x, 0.691, 0.694, 0.27, 0.035, 10);
    tube(f, k.steel, [[x, 0.66, 0.27], [x, 0.5, 0.27], [x, 0.44, 0.17], [x, 0.5, 0.02]], 0.022, 7, 0.2);
  }
  soft(f, k.white, -w / 2 - 0.2, -w / 2 - 0.06, 1.12, 1.4, 0, 0.11, 0.015);
}
/** Cabinets hung on the wall (z = 0), bottom at `y`. */
export function wallCabinets(f: Frame, k: Kit, w = 2.4, y = 1.45, h = 0.75) {
  const n = Math.max(1, Math.round(w / 0.6));
  f.box(k.white, -w / 2, w / 2, y, y + h, 0, 0.34);
  for (let i = 0; i < n; i++) {
    const [a, b] = [-w / 2 + (i * w) / n, -w / 2 + ((i + 1) * w) / n];
    f.box(k.white, a + 0.008, b - 0.008, y + 0.008, y + h - 0.008, 0.34, 0.358);
    const hx = i % 2 ? a + 0.04 : b - 0.055;
    f.box(k.chrome, hx, hx + 0.015, y + 0.05, y + 0.2, 0.358, 0.385);
  }
}
/** A base cabinet run with a stainless worktop, back at z = 0. */
export function counter(f: Frame, k: Kit, w = 2.4) {
  const n = Math.max(1, Math.round(w / 0.6));
  f.box(k.dark, -w / 2, w / 2, 0, 0.1, 0, 0.52);
  f.box(k.white, -w / 2, w / 2, 0.1, 0.87, 0, 0.58);
  for (let i = 0; i < n; i++) {
    const [a, b] = [-w / 2 + (i * w) / n, -w / 2 + ((i + 1) * w) / n];
    f.box(k.white, a + 0.008, b - 0.008, 0.11, 0.68, 0.58, 0.598).box(k.white, a + 0.008, b - 0.008, 0.695, 0.86, 0.58, 0.598);
    f.box(k.chrome, a + 0.18, b - 0.18, 0.79, 0.806, 0.598, 0.625).box(k.chrome, a + 0.18, b - 0.18, 0.62, 0.636, 0.598, 0.625);
  }
  f.box(k.steel, -w / 2 - 0.015, w / 2 + 0.015, 0.87, 0.91, 0, 0.62, 0.008);
  f.box(k.steel, -w / 2 - 0.015, w / 2 + 0.015, 0.91, 1.01, 0, 0.02);
}
/** A wall eyewash station with twin nozzles under caps, a bowl and a push paddle. */
export function eyewash(f: Frame, k: Kit = furnishingKit()) {
  const bowl = turned([[0, 0.97], [0.065, 0.97], [0.17, 1.055], [0.175, 1.07], [0.16, 1.07], [0.06, 0.99], [0, 0.99]], 20);
  bowl.translate(0, 0, 0.24);
  f.put(k.leaf, bowl);
  tube(f, k.steel, [[0, 0, 0.05], [0, 0.9, 0.05], [0, 0.95, 0.22]], 0.02, 8, 0.1);
  for (const x of [-0.05, 0.05]) {
    cyl(f, k.chrome, x, 0.99, 1.11, 0.24, 0.014, 8);
    cyl(f, k.accent, x, 1.11, 1.135, 0.24, 0.025, 10);
  }
  f.box(k.accent, 0.17, 0.3, 1.0, 1.11, 0.2, 0.215);
  f.box(k.leaf, -0.16, 0.16, 1.45, 1.75, 0, 0.012);
  f.box(k.white, -0.09, 0.09, 1.58, 1.62, 0.012, 0.015).box(k.white, -0.02, 0.02, 1.51, 1.69, 0.012, 0.0145);
}
export function firstAidBox(f: Frame, k: Kit, x: number, y: number) {
  soft(f, k.white, x - 0.2, x + 0.2, y - 0.17, y + 0.17, 0, 0.12, 0.012);
  f.box(k.leaf, x - 0.09, x + 0.09, y - 0.03, y + 0.03, 0.12, 0.124).box(k.leaf, x - 0.03, x + 0.03, y - 0.09, y + 0.09, 0.12, 0.123);
  f.box(k.chrome, x + 0.15, x + 0.17, y - 0.04, y + 0.04, 0.12, 0.14);
}
/** Three glove dispensers in a wire rack. */
export function gloveDispensers(f: Frame, k: Kit, x: number, y: number) {
  for (let i = 0; i < 3; i++) {
    const c = x + (i - 1) * 0.27;
    soft(f, k.white, c - 0.12, c + 0.12, y - 0.065, y + 0.065, 0.005, 0.1, 0.006);
    wheel(f, k.dark, c, y, 0.1, 0.04, 0.004, "z", 12);
    f.tris(k.fabric, [[[c - 0.025, y - 0.01, 0.104], [c + 0.025, y + 0.005, 0.104], [c, y - 0.09, 0.13]]], [0, 0, 1]);
  }
  for (const v of [y - 0.075, y + 0.02]) f.box(k.chrome, x - 0.42, x + 0.42, v, v + 0.008, 0.1, 0.11);
}
/** A three-shelf wheeled supply cart with folded linen, bottles and a bin. */
export function supplyCart(f: Frame, k: Kit = furnishingKit()) {
  for (const x of [-0.42, 0.42])
    for (const z of [-0.24, 0.24]) {
      f.box(k.steel, x - 0.014, x + 0.014, 0.12, 0.98, z - 0.014, z + 0.014);
      castor(f, k, x, z, 0.05, 0.13);
    }
  for (const y of [0.2, 0.55, 0.9]) {
    f.box(k.steel, -0.44, 0.44, y, y + 0.015, -0.26, 0.26);
    for (const z of [-0.26, 0.248]) f.box(k.steel, -0.44, 0.44, y + 0.015, y + 0.04, z, z + 0.012);
  }
  for (let i = 0; i < 4; i++) soft(f, i % 2 ? k.fabric : k.white, -0.38, -0.04, 0.565 + i * 0.045, 0.607 + i * 0.045, -0.2, 0.18, 0.015);
  for (let i = 0; i < 5; i++) {
    const x = -0.3 + i * 0.13;
    cyl(f, k.white, x, 0.915, 1.08, -0.08, 0.042, 10);
    cyl(f, i % 2 ? k.accent : k.dark, x, 1.08, 1.11, -0.08, 0.018, 8);
  }
  soft(f, k.dark, 0.05, 0.38, 0.215, 0.44, -0.18, 0.18, 0.025);
  soft(f, k.white, 0.08, 0.36, 0.565, 0.66, -0.18, 0.18, 0.012);
  tube(f, k.chrome, [[0.43, 0.96, -0.2], [0.52, 0.98, -0.2], [0.52, 0.98, 0.2], [0.43, 0.96, 0.2]], 0.012, 7);
}
/**
 * A transport cot, empty, lowered: two pairs of wheels, two crossed X frames on a lower chassis,
 * the deck with side rails and handles, a mattress and three straps. Long axis along x.
 */
export function transportCot(f: Frame, k: Kit = furnishingKit()) {
  const [half, side] = [0.98, 0.28];
  for (const x of [-0.72, 0.72])
    for (const z of [-side, side]) {
      wheel(f, k.rubber, x, 0.09, z, 0.09, 0.055, "z", 14);
      wheel(f, k.chrome, x, 0.09, z, 0.035, 0.062, "z", 10);
      for (const s of [-1, 1]) f.box(k.dark, x - 0.02, x + 0.02, 0.09, 0.2, z + s * 0.036 - 0.004, z + s * 0.036 + 0.004);
      f.box(k.dark, x - 0.035, x + 0.035, 0.19, 0.215, z - 0.045, z + 0.045);
    }
  for (const z of [-side, side]) f.box(k.steel, -0.76, 0.76, 0.215, 0.245, z - 0.015, z + 0.015);
  for (const x of [-0.72, 0.72]) f.box(k.steel, x - 0.015, x + 0.015, 0.218, 0.242, -side, side);
  for (const z of [-side + 0.04, side - 0.04]) {
    f.bar(k.steel, [-0.66, 0.24, z], [0.6, 0.55, z], 0.035, 0.035);
    f.bar(k.steel, [0.66, 0.24, z * 0.86], [-0.6, 0.55, z * 0.86], 0.035, 0.035);
    wheel(f, k.dark, 0, 0.394, z * 0.93, 0.025, 0.09, "z", 8);
  }
  for (const z of [-side, side]) f.box(k.steel, -half, half, 0.55, 0.59, z - 0.018, z + 0.018);
  f.box(k.steel, -half + 0.05, half - 0.05, 0.57, 0.582, -side, side);
  for (const z of [-side - 0.05, side + 0.05]) tube(f, k.chrome, [[-0.6, 0.57, Math.sign(z) * side], [-0.55, 0.64, z], [0.55, 0.64, z], [0.6, 0.57, Math.sign(z) * side]], 0.014, 6);
  for (const s of [-1, 1]) tube(f, k.chrome, [[s * half, 0.57, -0.2], [s * (half + 0.13), 0.57, -0.2], [s * (half + 0.13), 0.57, 0.2], [s * half, 0.57, 0.2]], 0.016, 6);
  soft(f, k.dark, -0.94, 0.94, 0.582, 0.665, -0.25, 0.25, 0.035);
  soft(f, k.dark, -0.93, -0.66, 0.665, 0.705, -0.22, 0.22, 0.02);
  for (const x of [-0.45, 0.05, 0.55]) {
    f.box(k.fabric, x - 0.025, x + 0.025, 0.665, 0.671, -0.258, 0.258);
    for (const z of [-0.264, 0.258]) f.box(k.fabric, x - 0.025, x + 0.025, 0.55, 0.671, z, z + 0.006);
    f.box(k.chrome, x - 0.04, x + 0.04, 0.671, 0.685, -0.04, 0.02);
  }
}

/* ---------- Chairs, desks and workshop ---------- */
/** A plain padded side chair. */
export function sideChair(f: Frame, k: Kit = furnishingKit()) {
  for (const x of [-0.21, 0.21]) {
    f.box(k.wood, x - 0.02, x + 0.02, 0, 0.44, 0.17, 0.21);
    f.bar(k.wood, [x, 0, -0.21], [x, 0.44, -0.19], 0.04, 0.04).bar(k.wood, [x, 0.44, -0.19], [x, 0.93, -0.27], 0.04, 0.035);
  }
  f.box(k.wood, -0.23, 0.23, 0.4, 0.45, -0.21, 0.22);
  soft(f, k.fabric, -0.22, 0.22, 0.45, 0.5, -0.18, 0.21, 0.02);
  soft(f.sub(0, 0, -0.25), k.fabric, -0.19, 0.19, 0.66, 0.9, -0.022, 0.022, 0.016);
}
/** An operator's desk with a sloped panel of lamps and switches and a small screen. */
export function controlDesk(f: Frame, k: Kit = furnishingKit()) {
  desk(f, k, 1.5, 0.7);
  soft(f, k.dark, -0.62, -0.02, 0.75, 0.86, -0.3, -0.05, 0.012);
  for (let i = 0; i < 6; i++)
    for (let j = 0; j < 2; j++) cyl(f, (i + j) % 3 === 0 ? k.accent : k.chrome, -0.55 + i * 0.095, 0.86, 0.875, -0.23 + j * 0.11, 0.018, 8);
  soft(f, k.dark, 0.12, 0.66, 0.84, 1.18, -0.24, -0.2, 0.008);
  f.face(k.fabric, 0.14, 0.64, 0.86, 1.16, -0.198);
  f.box(k.dark, 0.36, 0.42, 0.75, 0.86, -0.25, -0.23);
  keyboard(f, k, 0.3, 0.75, 0.14);
}
/** A workbench with a timber top, a steel frame, a shelf, drawers and a vice. */
export function workbench(f: Frame, k: Kit = furnishingKit(), w = 2.4) {
  soft(f, k.wood, -w / 2, w / 2, 0.86, 0.92, -0.35, 0.35, 0.008);
  for (const x of [-w / 2 + 0.06, 0, w / 2 - 0.06]) for (const z of [-0.29, 0.29]) f.box(k.dark, x - 0.03, x + 0.03, 0, 0.86, z - 0.03, z + 0.03);
  f.box(k.dark, -w / 2 + 0.06, w / 2 - 0.06, 0.22, 0.25, -0.3, 0.3);
  for (let i = 0; i < 3; i++) {
    const y = 0.43 + i * 0.14;
    f.box(k.accent, w / 2 - 0.62, w / 2 - 0.1, y, y + 0.13, -0.25, 0.31);
    f.box(k.chrome, w / 2 - 0.48, w / 2 - 0.24, y + 0.09, y + 0.11, 0.31, 0.335);
  }
  f.box(k.dark, -w / 2 + 0.2, -w / 2 + 0.38, 0.92, 1.0, 0.18, 0.34, 0.01);
  for (const z of [0.36, 0.43]) f.box(k.dark, -w / 2 + 0.18, -w / 2 + 0.4, 0.95, 1.07, z - 0.02, z + 0.02, 0.006);
  wheel(f, k.chrome, -w / 2 + 0.29, 0.97, 0.47, 0.018, 0.06, "z", 8);
  f.box(k.chrome, -w / 2 + 0.2, -w / 2 + 0.38, 0.965, 0.977, 0.49, 0.502);
  for (const [x, m] of [[0.1, k.accent], [0.55, k.dark]] as const) soft(f, m, x, x + 0.36, 0.92, 1.1, -0.2, 0.02, 0.012);
}
/** A pegboard (on the wall, z = 0) with hand tools hung on it. */
export function toolWall(f: Frame, k: Kit = furnishingKit(), w = 2.4, y = 1.15) {
  f.box(k.white, -w / 2, w / 2, y, y + 1.0, 0, 0.025);
  const left = -w / 2 + 0.14;
  // Spanners in falling sizes.
  for (let i = 0; i < 6; i++) {
    const [x, h] = [left + i * 0.085, 0.4 - i * 0.035];
    f.box(k.chrome, x - 0.011, x + 0.011, y + 0.85 - h, y + 0.85, 0.035, 0.047);
    for (const v of [y + 0.85 - h, y + 0.85]) wheel(f, k.chrome, x, v, 0.041, 0.028, 0.012, "z", 8);
  }
  // Hammers, screwdrivers and a saw.
  for (let i = 0; i < 2; i++) {
    const x = left + 0.65 + i * 0.17;
    f.box(k.wood, x - 0.017, x + 0.017, y + 0.45, y + 0.82, 0.03, 0.06);
    f.box(k.dark, x - 0.065, x + 0.065, y + 0.82, y + 0.875, 0.028, 0.068, 0.008);
  }
  for (let i = 0; i < 5; i++) {
    const x = left + 1.05 + i * 0.075;
    cyl(f, k.accent, x, y + 0.72, y + 0.83, 0.05, 0.018, 8);
    cyl(f, k.chrome, x, y + 0.52, y + 0.72, 0.05, 0.006, 6);
  }
  const s = left + 1.55;
  f.tris(k.steel, [[[s, y + 0.75, 0.04], [s + 0.5, y + 0.75, 0.04], [s + 0.5, y + 0.71, 0.04]], [[s, y + 0.75, 0.04], [s + 0.5, y + 0.71, 0.04], [s, y + 0.62, 0.04]]], [0, 0, 1]);
  soft(f, k.wood, s - 0.12, s + 0.02, y + 0.6, y + 0.77, 0.028, 0.056, 0.01);
  // A coil of extension lead and a row of clamps.
  for (const r of [0.14, 0.122, 0.104]) wheelHoop(f, k.accent, left + 0.25, y + 0.22, 0.05 + r * 0.1, r, 0.009);
  for (let i = 0; i < 4; i++) {
    const x = left + 0.75 + i * 0.2;
    f.box(k.dark, x, x + 0.018, y + 0.1, y + 0.36, 0.03, 0.045).box(k.dark, x, x + 0.1, y + 0.34, y + 0.36, 0.03, 0.045).box(k.dark, x, x + 0.1, y + 0.16, y + 0.185, 0.03, 0.045);
  }
}
/** A ring in the plane of the wall. */
function wheelHoop(f: Frame, mat: M, x: number, y: number, z: number, r: number, wire: number) {
  const g = new THREE.TorusGeometry(r, wire, 5, 28);
  g.translate(x, y, z);
  f.put(mat, g.toNonIndexed());
}
/** A spring-rewind hose reel bolted to the wall (z = 0) at height `y`, hose hanging to a nozzle. */
export function hoseReel(f: Frame, k: Kit, y = 1.5) {
  f.box(k.dark, -0.1, 0.1, y - 0.12, y + 0.12, 0, 0.04);
  for (const z of [0.05, 0.19]) wheel(f, k.accent, 0, y, z, 0.24, 0.015, "z", 24);
  wheel(f, k.dark, 0, y, 0.12, 0.09, 0.13, "z", 16);
  for (const [r, z] of [[0.19, 0.085], [0.185, 0.12], [0.19, 0.155], [0.155, 0.1], [0.155, 0.14]]) wheelHoop(f, k.rubber, 0, y, z!, r!, 0.019);
  tube(f, k.rubber, [[0.19, y, 0.12], [0.2, y - 0.4, 0.14], [0.16, y - 0.75, 0.13], [0.2, y - 0.9, 0.12]], 0.017, 6, 0.3);
  cyl(f, k.chrome, 0.2, y - 1.02, y - 0.9, 0.12, 0.024, 8);
}
/** Two tiers of tyres on a steel rack; the rack runs along x. */
export function tyreRack(f: Frame, k: Kit = furnishingKit(), n = 4) {
  const w = n * 0.27 + 0.1;
  for (const x of [-w / 2, w / 2]) for (const z of [-0.28, 0.28]) f.box(k.dark, x - 0.025, x + 0.025, 0, 1.75, z - 0.025, z + 0.025);
  for (const y of [0.16, 1.02]) {
    for (const z of [-0.2, 0.2]) f.box(k.dark, -w / 2, w / 2, y, y + 0.05, z - 0.025, z + 0.025);
    for (let i = 0; i < n; i++) {
      const x = -w / 2 + 0.185 + i * 0.27;
      // Down between the two rails, resting on their inner edges.
      const cy = y + 0.343;
      const ring = (profile: P2[], m: M) => {
        const g = turned(profile, 22);
        g.rotateZ(Math.PI / 2);
        g.translate(x, cy, 0);
        f.put(m, g);
      };
      ring([[0.2, -0.09], [0.3, -0.105], [0.34, -0.07], [0.345, 0], [0.34, 0.07], [0.3, 0.105], [0.2, 0.09], [0.2, -0.09]], k.rubber);
      ring([[0.205, -0.05], [0.18, -0.06], [0.06, -0.02], [0, -0.02]], k.steel);
    }
  }
}
/**
 * A sectional overhead door standing open. The frame is the outer face of the wall, `x` the middle
 * of the opening; the gear is on the inside face, `wall` metres back. Panels lie on the tracks
 * under the ceiling, with rollers, torsion spring shaft, drums, cables and a ceiling opener.
 * What hangs from the ceiling (panels, level tracks, opener) goes into `hung`, so that it can leave
 * with a lifted roof; seen from above, loose panels would read as beds or covered tables.
 */
export function openDoor(f: Frame, k: Kit, s: { x: number; y: number; w: number; h: number; wall: number; ceiling: number }, hung: Frame = f) {
  const [a, b] = [s.x - s.w / 2, s.x + s.w / 2];
  const g = f.sub(0, 0, -s.wall);
  const above = hung.sub(0, 0, -s.wall);
  const rail = s.y + s.h + 0.16;
  const radius = 0.32;
  const sections = 4;
  const sh = s.h / sections;
  for (const [edge, out] of [[a, -1], [b, 1]] as const) {
    const t = edge + out * 0.06;
    // Upright track, its bend and the level run.
    g.box(k.steel, t - 0.022, t + 0.022, s.y, rail - radius, -0.09, -0.045);
    const bend: V3[] = Array.from({ length: 6 }, (_, i) => {
      const u = (i / 5) * (Math.PI / 2);
      return [t, rail - radius + radius * Math.sin(u), -0.067 - radius * (1 - Math.cos(u))];
    });
    for (let i = 0; i < 5; i++) g.bar(k.steel, bend[i]!, bend[i + 1]!, 0.044, 0.045);
    const end = -0.55 - sections * sh - 0.2;
    above.box(k.steel, t - 0.022, t + 0.022, rail - 0.022, rail + 0.022, end, -0.067 - radius);
    for (const z of [-1.5, end + 0.06]) above.box(k.steel, t + out * 0.03 - 0.01, t + out * 0.03 + 0.01, rail, s.ceiling, z - 0.02, z + 0.02);
    for (const y of [s.y + 0.4, s.y + 1.4, s.y + 2.4]) g.box(k.steel, t - 0.022, t + 0.022, y, y + 0.06, -0.045, 0);
    // Drum and cable.
    wheel(g, k.dark, t, rail + 0.13, -0.11, 0.085, 0.07, "x", 14);
    g.box(k.dark, t + out * 0.06 - 0.01, t + out * 0.06 + 0.01, rail + 0.04, rail + 0.2, -0.16, 0);
    g.rod(k.dark, [t, rail + 0.13, -0.19], [t, rail + 0.02, -0.6], 0.006);
  }
  wheel(g, k.steel, s.x, rail + 0.13, -0.11, 0.016, s.w + 0.26, "x", 8);
  g.box(k.dark, s.x - 0.03, s.x + 0.03, rail + 0.04, rail + 0.2, -0.16, 0);
  for (const side of [-1, 1]) {
    const coil: V3[] = Array.from({ length: 14 * 8 + 1 }, (_, i) => {
      const u = (i / 8) * TAU;
      return [s.x + side * (0.08 + (i / 112) * 0.62), rail + 0.13 + 0.045 * Math.sin(u), -0.11 + 0.045 * Math.cos(u)];
    });
    tube(g, k.dark, coil, 0.008, 3, 0.5);
  }
  for (let i = 0; i < sections; i++) {
    const z1 = -0.55 - i * sh;
    const z0 = z1 - sh + 0.012;
    above.box(k.white, a - 0.03, b + 0.03, rail - 0.085, rail - 0.04, z0, z1);
    // The outer face of each panel is now underneath, with its pressed ribs.
    for (const u of [0.22, 0.5, 0.78]) above.box(k.white, a + 0.04, b - 0.04, rail - 0.094, rail - 0.085, z0 + sh * u - 0.04, z0 + sh * u + 0.04);
    for (const x of [a, (a + b) / 2, b]) above.box(k.steel, x - 0.02, x + 0.02, rail - 0.04, rail - 0.025, z0 + 0.02, z1 - 0.02);
    for (const [edge, out] of [[a, -1], [b, 1]] as const) {
      for (const z of [z0 + 0.04, z1 - 0.04]) {
        wheel(above, k.rubber, edge + out * 0.06, rail, z, 0.024, 0.03, "x", 8);
        above.box(k.steel, edge - 0.03, edge + 0.045, rail - 0.04, rail - 0.01, z - 0.012, z + 0.012);
      }
    }
  }
  // The opener: motor head, rail and arm.
  const back = -0.55 - sections * sh - 0.55;
  above.box(k.steel, s.x - 0.025, s.x + 0.025, rail + 0.06, rail + 0.11, back, -0.14);
  soft(above, k.dark, s.x - 0.18, s.x + 0.18, rail + 0.02, rail + 0.18, back - 0.3, back + 0.05, 0.025);
  above.box(k.lamp, s.x - 0.1, s.x + 0.1, rail + 0.008, rail + 0.02, back - 0.24, back - 0.06);
  for (const x of [-0.14, 0.14]) above.box(k.steel, s.x + x - 0.01, s.x + x + 0.01, rail + 0.18, s.ceiling, back - 0.14, back - 0.1);
  above.bar(k.steel, [s.x, rail + 0.06, -0.55 - sh * 0.5], [s.x, rail - 0.03, -0.55 - sh * 0.15], 0.03, 0.02);
}
