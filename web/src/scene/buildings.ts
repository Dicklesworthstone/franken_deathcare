/**
 * The town's buildings. Metres; the origin is on the ground under the middle of the front door's
 * threshold, the front faces +z. Each comes out as one mesh for each material.
 */
import {
  arched, bollard, chimney, column, cornice, curtain, deck, doubleHung, downspout, duct, exhaustFan, Frame, frenchDoors, gableRoof,
  gutter, handrail, hatch, hipRoof, hole, letters, lintel, louvres, panelDoor, parapet, railing, ramp, rect, roof, rollDoor, rtu,
  sectionalDoor, sides, sill, soldiers, stack, steelDoor, steps, taperColumn, vent, wall, wallLamp,
  type M, type P2, type Pitched, type Plant, type RoofMats, type WindowSpec,
} from "./joinery";
import { glazing, pane, roomNumber } from "./glass";
import { Assembly, turned, type V3 } from "./kit";
import { stuff } from "./stuff";

/* ---------- Shared pieces ---------- */
interface Opening {
  hole: P2[];
  draw(f: Frame): void;
}
const facade = (f: Frame, mat: M, outline: P2[], open: Opening[] = [], reveal = 0.13) => {
  wall(f, mat, outline, open.map((o) => o.hole), reveal);
  for (const o of open) o.draw(f);
};
const win = (s: WindowSpec, more?: (f: Frame) => void): Opening => ({ hole: hole(s), draw: (f) => (doubleHung(f, s), more?.(f)) });
const opening = (x: number, y: number, w: number, h: number, draw: (f: Frame) => void): Opening => ({ hole: hole({ x, y, w, h }), draw });
/** A wall from y0 to the plate at y1 with a gable above it. */
const gabled = (w: number, y0: number, y1: number, rise: number): P2[] => [[-w / 2, y0], [w / 2, y0], [w / 2, y1], [0, y1 + rise], [-w / 2, y1]];
/** Boards covering the corners of a clapboard box. */
function corners(f: Frame, mat: M, w: number, y0: number, y1: number) {
  f.box(mat, -w / 2 - 0.025, -w / 2 + 0.1, y0, y1, 0, 0.025).box(mat, w / 2 - 0.1, w / 2 + 0.025, y0, y1, 0, 0.025);
}
/** Water table: the board over the head of the foundation. */
const skirting = (f: Frame, mat: M, w: number, floor: number) => f.box(mat, -w / 2 - 0.035, w / 2 + 0.035, floor - 0.15, floor, -0.02, 0.035);
const frieze = (f: Frame, mat: M, w: number, eave: number) => f.box(mat, -w / 2, w / 2, eave - 0.22, eave, 0, 0.03);

interface Mats {
  wall: M;
  trim: M;
  roof: RoofMats;
  door: M;
  metal: M;
  base: M;
  brick: M;
}
/** Gutter and two downspouts along a level eave at wall line z, running in +z. */
function eaveDrain(f: Frame, mat: M, x0: number, x1: number, z: number, p: { eave: number; pitch: number; over: number; thick?: number }, spouts: number[], dir: 1 | -1 = 1) {
  const y = p.eave + (p.thick ?? 0.18) - p.over * p.pitch - 0.015;
  const at = z + dir * p.over;
  gutter(f, mat, [x0, y, at], [x1, y, at], [0, 0, dir]);
  for (const x of spouts) downspout(f, mat, [x, y - 0.09, at + dir * 0.06], p.over + 0.02, [0, 0, dir]);
}
/** A gabled or hipped dormer standing on the front (+z) slope of a roof whose ridge runs along x. */
function dormer(f: Frame, m: Mats, main: Pitched, cx: number, zf: number, w: number, h: number, hip = false, glassFloor?: number) {
  const t = main.thick ?? 0.18;
  const zAt = (y: number) => main.z1 - (y - main.eave - t) / main.pitch;
  const yb = main.eave + t + (main.z1 - zf) * main.pitch - 0.03;
  const yd = yb + h;
  const [p2, o, t2] = [hip ? 0.6 : 0.75, 0.16, 0.1];
  const front = f.sub(cx, 0, zf);
  const ww = Math.min(0.78, w - 0.42);
  const outline: P2[] = hip ? rect(-w / 2, yb, w / 2, yd) : gabled(w, yb, yd, (w / 2) * p2);
  const count = w > 2 ? 2 : 1;
  facade(front, m.wall, outline, Array.from({ length: count }, (_, i) => win({ x: (i - (count - 1) / 2) * (ww + 0.14), y: yb + 0.2, w: ww, h: h - 0.3, trim: m.trim, floor: glassFloor ?? yb - 0.6, casing: 0.07, grid: [2, 2] })));
  corners(front, m.trim, w, yb, yd);
  for (const s of [-1, 1]) f.tris(m.wall, [[[cx + (s * w) / 2, yb, zf], [cx + (s * w) / 2, yd, zf], [cx + (s * w) / 2, yd, zAt(yd)]]], [s, 0, 0]);
  const ye = yd + t2 - o * p2;
  const yr = yd + t2 + (w / 2) * p2;
  const [l, r] = [cx - w / 2 - o, cx + w / 2 + o];
  if (hip) {
    const apex: V3 = [cx, yr, zf - w / 2];
    roof(f, m.roof, [
      [[l, ye, zf + o], [r, ye, zf + o], apex],
      [[l, ye, zf + o], apex, [cx, yr, zAt(yr)], [l, ye, zAt(ye)]],
      [[r, ye, zf + o], apex, [cx, yr, zAt(yr)], [r, ye, zAt(ye)]],
    ], t2);
  } else
    roof(f, m.roof, [
      [[l, ye, zf + 0.2], [cx, yr, zf + 0.2], [cx, yr, zAt(yr)], [l, ye, zAt(ye)]],
      [[r, ye, zf + 0.2], [cx, yr, zf + 0.2], [cx, yr, zAt(yr)], [r, ye, zAt(ye)]],
    ], t2);
}
/** A lean-to roof from the wall at `zw` out over a porch, hipped at either end when asked. */
function porchRoof(f: Frame, m: RoofMats, x0: number, x1: number, zw: number, depth: number, yWall: number, yEave: number, hipL = true, hipR = true, over = 0.3) {
  const zo = zw + depth + over;
  const run = depth + over;
  const [a, b] = [x0 - over, x1 + over];
  const [ai, bi] = [hipL ? a + run : a, hipR ? b - run : b];
  const planes: V3[][] = [[[a, yEave, zo], [b, yEave, zo], [bi, yWall, zw], [ai, yWall, zw]]];
  if (hipL) planes.push([[a, yEave, zo], [a, yEave, zw], [ai, yWall, zw]]);
  if (hipR) planes.push([[b, yEave, zo], [b, yEave, zw], [bi, yWall, zw]]);
  roof(f, m, planes, 0.14);
  // Height of the underside over the line of the posts.
  return yEave + ((yWall - yEave) * over) / run - 0.14;
}
/** A porch floor on a skirted base. */
function porchDeck(f: Frame, floorMat: M, skirt: M, x0: number, x1: number, z0: number, z1: number, floor: number) {
  f.box(floorMat, x0, x1, floor - 0.07, floor - 0.012, z0, z1);
  f.box(skirt, x0 + 0.02, x1 - 0.02, floor - 0.22, floor - 0.07, z0, z1 - 0.03);
  f.box(skirt, x0 + 0.1, x1 - 0.1, -0.02, floor - 0.22, z0, z1 - 0.12);
}
/** Exposed rafter tails under an eave along x at wall line z. */
function rafters(f: Frame, mat: M, x0: number, x1: number, z: number, dir: 1 | -1, eave: number, pitch: number, over: number) {
  const n = Math.round((x1 - x0) / 0.6);
  for (let i = 0; i <= n; i++) {
    const x = x0 + ((x1 - x0) * i) / n;
    f.bar(mat, [x, eave - 0.07, z - dir * 0.05], [x, eave - 0.07 - (over - 0.06) * pitch, z + dir * (over - 0.06)], 0.06, 0.13);
  }
}
/** A panelled front door with its opening, at floor height. */
const frontDoor = (m: Mats, x: number, floor: number, lit = true, w = 0.91, casing = 0.1): Opening =>
  opening(x, floor, w + 0.07, 2.1, (f) => panelDoor(f, { x, y: floor, w, door: m.door, trim: m.trim, metal: m.metal, glass: lit ? "home" : undefined, casing }));

const houseMats = (o: { wall: M; trim: string; roof: string; door: string; brick?: string; base?: M }): Mats => {
  const trim = stuff.paint(o.trim);
  return {
    wall: o.wall,
    trim,
    roof: { top: stuff.shingle(o.roof), under: trim, edge: trim },
    door: stuff.paint(o.door),
    metal: stuff.flat("#2b2c2e", 0.4, 0.8),
    base: o.base ?? stuff.concrete("#c9c7c2"),
    brick: stuff.brick(o.brick ?? "#ffffff"),
  };
};

/* ---------- Houses ---------- */
/** Two-storey brick colonial with a pedimented portico. */
function colonial(f: Frame) {
  const brick = stuff.brick("#ffdfd2");
  const m = { ...houseMats({ wall: brick, trim: "#ebe7dc", roof: "#8d8c92", door: "#233a33" }), brick };
  const [w, d, floor, st] = [11, 8.4, 0.6, 2.8];
  const eave = floor + 2 * st;
  const roofSpec = { x0: -w / 2, x1: w / 2, z0: -d, z1: 0, eave, pitch: 0.66, over: 0.3, rake: 0.18 };
  f.box(m.base, -w / 2 + 0.01, w / 2 - 0.01, -0.05, floor, -d + 0.01, -0.01);
  const s = sides(f, -w / 2, w / 2, -d, 0);
  const light = (x: number, y: number, extra: Partial<WindowSpec> = {}) =>
    ({ x, y, w: 0.96, h: 1.55, trim: m.trim, floor: y - 0.7, casing: 0.045, sill: m.base, ...extra }) as WindowSpec;
  const dressed = (x: number, y: number) => win(light(x, y, { grid: [3, 2], shutters: m.door }), (g) => soldiers(g, brick, x - 0.6, x + 0.6, y + 1.6, 0.21));
  const low = floor + 0.7;
  const up = floor + st + 0.68;
  facade(s.front, brick, rect(-w / 2, floor, w / 2, eave), [
    ...[-4.2, -2.15, 2.15, 4.2].map((x) => dressed(x, low)),
    ...[-4.2, -2.15, 0, 2.15, 4.2].map((x) => dressed(x, up)),
    frontDoor(m, 0, floor, false, 0.91, 0.14),
  ]);
  const plain = (x: number, y: number) => win(light(x, y), (g) => lintel(g, m.base, x, y + 1.55, 1.12, 0.17));
  facade(s.back, brick, rect(-w / 2, floor, w / 2, eave), [-3.6, -1.2, 1.2, 3.6].flatMap((x) => [plain(x, low), plain(x, up)]));
  const r = (d / 2) * roofSpec.pitch;
  for (const g of [s.left, s.right]) {
    facade(g, brick, gabled(d, floor, eave, r), [-2.3, 2.3].flatMap((x) => [plain(x, low), plain(x, up)]));
    vent(g, m.trim, m.metal, 0, eave + 1.05, 0.5, 0.45);
  }
  for (const g of [s.front, s.back]) {
    // Boxed cornice with a bed mould and dentils.
    frieze(g, m.trim, w, eave);
    for (let x = -w / 2 + 0.1; x < w / 2 - 0.1; x += 0.42) g.face(m.trim, x, x + 0.14, eave - 0.3, eave - 0.22, 0.055).quad(m.trim, [x, eave - 0.3, 0], [x + 0.14, eave - 0.3, 0], [x + 0.14, eave - 0.3, 0.055], [x, eave - 0.3, 0.055], [0, -1, 0]);
  }
  gableRoof(f, m.roof, roofSpec);
  eaveDrain(f, m.trim, -w / 2 - 0.15, w / 2 + 0.15, 0, roofSpec, [-w / 2 + 0.1, w / 2 - 0.1]);
  eaveDrain(f, m.trim, -w / 2 - 0.15, w / 2 + 0.15, -d, roofSpec, [-w / 2 + 0.1], -1);
  chimney(f, brick, m.base, brick, -w / 2 + 0.5, -d / 2, eave, eave + r + 1.15, 0.75, 1.1, 2);
  // Portico: two columns, entablature and pediment, over a brick stoop.
  const depth = 1.45;
  f.box(brick, -1.45, 1.45, -0.03, floor - 0.06, 0, depth).box(m.base, -1.5, 1.5, floor - 0.06, floor, 0, depth + 0.05);
  steps(f, m.base, brick, 0, depth + 0.05, floor, 1.8);
  for (const x of [-1.15, 1.15]) {
    column(f, m.trim, x, depth - 0.2, floor, floor + 2.55, 0.12);
    f.box(m.trim, x - 0.11, x + 0.11, floor, floor + 2.55, 0, 0.05);
    f.box(m.trim, x - 0.11, x + 0.11, floor + 2.55, floor + 2.85, 0.01, depth - 0.09);
    handrail(f, m.metal, [[x < 0 ? -0.82 : 0.82, floor, depth], [x < 0 ? -0.82 : 0.82, 0, depth + 0.05 + 0.87]], 0.86);
  }
  f.box(m.trim, -1.26, 1.26, floor + 2.55, floor + 2.85, depth - 0.31, depth - 0.09).box(m.trim, -1.34, 1.34, floor + 2.85, floor + 2.91, 0, depth - 0.02);
  const gy = floor + 3.01;
  f.sub(0, 0, depth - 0.2).poly(m.trim, [[-1.26, floor + 2.91], [1.26, floor + 2.91], [0, floor + 2.91 + 0.66]]);
  gableRoof(f, m.roof, { x0: -1.3, x1: 1.3, z0: 0, z1: depth - 0.12, eave: gy - 0.11, pitch: 0.52, over: 0.12, rake: 0.1, thick: 0.1 }, "z");
  for (const x of [-0.82, 0.82]) wallLamp(s.front, m.metal, x, floor + 1.7);
}

/** A 1920s bungalow: front gable, deep porch on tapered columns and brick piers, bare rafter ends. */
function craftsman(f: Frame) {
  const m = houseMats({ wall: stuff.siding("#8d9b7c"), trim: "#e6dcc2", roof: "#8a7266", door: "#6e3b22", brick: "#e8c4b4" });
  const [w, d, floor] = [9, 11.5, 0.75];
  const eave = floor + 2.85;
  const spec = { x0: -w / 2, x1: w / 2, z0: -d, z1: 0, eave, pitch: 0.46, over: 0.6, rake: 0.6 };
  f.box(m.brick, -w / 2 + 0.02, w / 2 - 0.02, -0.05, floor, -d + 0.02, -0.02);
  const s = sides(f, -w / 2, w / 2, -d, 0);
  const triple = (x: number): Opening[] =>
    [-0.66, 0, 0.66].map((k) => win({ x: x + k, y: floor + 0.75, w: k ? 0.56 : 0.68, h: 1.45, trim: m.trim, floor, casing: 0.05, grid: [k ? 2 : 3, 1] }));
  facade(s.front, m.wall, rect(-w / 2, floor, w / 2, eave), [...triple(-2.75), ...triple(2.75), frontDoor(m, 0, floor)]);
  const one = (x: number, wide = 0.85, h = 1.35) => win({ x, y: floor + 2.2 - h, w: wide, h, trim: m.trim, floor, grid: [3, 1] });
  for (const g of [s.left, s.right]) facade(g, m.wall, rect(-d / 2, floor, d / 2, eave), [one(-3.8), one(-1.2, 0.7, 0.8), one(0, 0.7, 0.8), one(3.2)]);
  facade(s.back, m.wall, rect(-w / 2, floor, w / 2, eave), [one(-2.6), one(2.6), frontDoor(m, 0, floor, true)]);
  steps(s.back.sub(0, 0, 0.75), m.base, m.base, 0, 0, floor, 1.4);
  s.back.box(m.base, -0.8, 0.8, -0.03, floor, 0, 0.75);
  for (const g of [s.front, s.back, s.left, s.right]) {
    const wide = g === s.front || g === s.back ? w : d;
    corners(g, m.trim, wide, floor, eave);
    skirting(g, m.trim, wide, floor);
  }
  // The gables above the plate.
  const r = (w / 2) * spec.pitch;
  for (const g of [s.front, s.back]) {
    facade(g, m.wall, [[-w / 2, eave], [w / 2, eave], [0, eave + r]], g === s.front ? [-0.48, 0.48].map((x) => win({ x, y: eave + 0.5, w: 0.72, h: 0.85, trim: m.trim, floor: eave, casing: 0.06, grid: [3, 1] })) : []);
    g.box(m.trim, -w / 2, w / 2, eave - 0.14, eave + 0.04, 0, 0.045);
    if (g === s.back) vent(g, m.trim, m.metal, 0, eave + 0.6);
    // Knee braces carrying the barge boards.
    for (const x of [-w / 2 + 0.25, 0, w / 2 - 0.25]) {
      const y = eave + r - Math.abs(x) * spec.pitch - 0.1;
      g.box(m.trim, x - 0.05, x + 0.05, y - 0.62, y, 0, 0.07).box(m.trim, x - 0.05, x + 0.05, y - 0.08, y + 0.02, 0, 0.55);
      g.bar(m.trim, [x, y - 0.55, 0.05], [x, y - 0.06, 0.46], 0.08, 0.08);
    }
  }
  gableRoof(f, m.roof, spec, "z");
  for (const [g, x] of [[s.left, -w / 2], [s.right, w / 2]] as const) {
    rafters(g, m.trim, -d / 2 + 0.1, d / 2 - 0.1, 0, 1, eave, spec.pitch, spec.over);
    const out = Math.sign(x);
    const y = eave + 0.18 - spec.over * spec.pitch - 0.015;
    gutter(f, m.trim, [x + out * spec.over, y, -d - 0.5], [x + out * spec.over, y, 0.5], [out, 0, 0]);
    downspout(f, m.trim, [x + out * (spec.over + 0.06), y - 0.09, -0.1], spec.over + 0.02, [out, 0, 0]);
  }
  chimney(f, m.brick, m.base, m.brick, w / 2 - 0.9, -d * 0.62, eave, eave + r + 0.7, 0.65, 0.65, 1);
  // The porch.
  const depth = 2.5;
  porchDeck(f, m.door, m.trim, -w / 2, w / 2, 0, depth, floor);
  const under = porchRoof(f, m.roof, -w / 2, w / 2, 0, depth, floor + 2.82, floor + 2.32, false, false, 0.45);
  rafters(f, m.trim, -w / 2 + 0.05, w / 2 - 0.05, depth, 1, under + 0.02, 0.17, 0.45);
  const top = under - 0.2;
  f.box(m.trim, -w / 2 + 0.05, w / 2 - 0.05, top, under + 0.04, depth - 0.3, depth - 0.1);
  for (const x of [-4.2, -1.3, 1.3, 4.2]) {
    f.box(m.brick, x - 0.28, x + 0.28, -0.04, floor + 0.85, depth - 0.45, depth + 0.11);
    f.box(m.base, x - 0.34, x + 0.34, floor + 0.85, floor + 0.93, depth - 0.51, depth + 0.17, 0.015);
    taperColumn(f, m.trim, x, depth - 0.17, floor + 0.93, top, 0.36, 0.23);
  }
  for (const [a, b] of [[-3.92, -1.58], [1.58, 3.92]]) railing(f, m.trim, [a!, depth - 0.12], [b!, depth - 0.12], floor, 0.8);
  for (const x of [-4.4, 4.4]) railing(f, m.trim, [x, 0.08], [x, depth - 0.5], floor, 0.8);
  steps(f, m.door, m.trim, 0, depth, floor, 2.0);
  for (const x of [-0.75, 0.75]) wallLamp(s.front, m.metal, x, floor + 1.75);
}

/** A Cape Cod: one and a half storeys, steep side gable, two dormers, centre chimney. */
function cape(f: Frame) {
  const m = houseMats({ wall: stuff.siding("#9fadb8"), trim: "#eeebe2", roof: "#77706c", door: "#8e2f28" });
  const [w, d, floor] = [10.4, 8, 0.45];
  const eave = floor + 2.65;
  const spec = { x0: -w / 2, x1: w / 2, z0: -d, z1: 0, eave, pitch: 0.85, over: 0.22, rake: 0.14 };
  f.box(m.base, -w / 2 + 0.02, w / 2 - 0.02, -0.05, floor, -d + 0.02, -0.02);
  const s = sides(f, -w / 2, w / 2, -d, 0);
  const six = (x: number, y: number, extra: Partial<WindowSpec> = {}) => win({ x, y, w: 0.9, h: 1.4, trim: m.trim, floor: y - 0.75, grid: [3, 2], ...extra } as WindowSpec);
  facade(s.front, m.wall, rect(-w / 2, floor, w / 2, eave), [
    ...[-3.95, -1.95, 1.95, 3.95].map((x) => six(x, floor + 0.75, { shutters: m.door, w: 0.82 })),
    frontDoor(m, 0, floor, false, 0.91, 0.16),
  ]);
  // Pediment head over the door.
  s.front.box(m.trim, -0.72, 0.72, floor + 2.3, floor + 2.37, 0, 0.11);
  s.front.sub(0, 0, 0.05).poly(m.trim, [[-0.68, floor + 2.37], [0.68, floor + 2.37], [0, floor + 2.68]]);
  for (const k of [-1, 1]) s.front.bar(m.trim, [k * 0.73, floor + 2.37, 0.07], [0, floor + 2.71, 0.07], 0.09, 0.05);
  facade(s.back, m.wall, rect(-w / 2, floor, w / 2, eave), [six(-3.3, floor + 0.75), six(-1.2, floor + 0.75), six(3.3, floor + 0.75), frontDoor(m, 1.3, floor)]);
  steps(s.back.sub(1.3, 0, 0.7), m.base, m.base, 0, 0, floor, 1.3);
  s.back.box(m.base, 0.6, 2, -0.03, floor, 0, 0.7);
  const r = (d / 2) * spec.pitch;
  for (const g of [s.left, s.right]) {
    facade(g, m.wall, gabled(d, floor, eave, r), [six(-2, floor + 0.75), six(2, floor + 0.75), six(-0.95, eave + 0.45, { w: 0.78, h: 1.15 }), six(0.95, eave + 0.45, { w: 0.78, h: 1.15 })]);
    vent(g, m.trim, m.metal, 0, eave + r - 1, 0.4, 0.35);
    skirting(g, m.trim, d, floor);
    corners(g, m.trim, d, floor, eave);
  }
  for (const g of [s.front, s.back]) {
    skirting(g, m.trim, w, floor);
    corners(g, m.trim, w, floor, eave);
    frieze(g, m.trim, w, eave);
  }
  gableRoof(f, m.roof, spec);
  for (const x of [-2.6, 2.6]) dormer(f, m, spec, x, -0.95, 1.45, 1.2, false, floor + 2.75);
  eaveDrain(f, m.trim, -w / 2 - 0.1, w / 2 + 0.1, 0, spec, [-w / 2 + 0.1, w / 2 - 0.1]);
  eaveDrain(f, m.trim, -w / 2 - 0.1, w / 2 + 0.1, -d, spec, [w / 2 - 0.1], -1);
  chimney(f, m.brick, m.base, m.brick, 0, -d / 2, eave + 2.2, eave + r + 1.1, 1.0, 0.7, 2);
  f.box(m.base, -0.85, 0.85, -0.03, floor, 0, 0.9);
  steps(f, m.base, m.base, 0, 0.9, floor, 1.5);
  for (const x of [-0.8, 0.8]) wallLamp(s.front, m.metal, x, floor + 1.65);
}

/** A brick ranch: long low hip roof, picture window, sheltered entry and a two-car garage. */
function ranch(f: Frame) {
  const brick = stuff.brick("#ffe0b8");
  const m = { ...houseMats({ wall: brick, trim: "#e7e2d6", roof: "#75726d", door: "#2f4b5e" }), brick };
  const floor = 0.32;
  const eave = floor + 2.65;
  // House from x -7.6 to 2.2; garage from 2.2 to 7.8, standing 1.2 m forward.
  const [hx0, hx1, gx1, d, gz] = [-7.4, 2.4, 8, 8.4, 1.3];
  f.box(m.base, hx0 + 0.02, hx1, -0.05, floor, -d + 0.02, -0.02);
  const h = sides(f, hx0, hx1, -d, 0);
  const slide = (x: number, y: number, wide: number, high: number) =>
    opening(x, y, wide, high, (g) => {
      curtain(g, { x, y, w: wide, h: high, bays: wide > 2 ? 3 : 2, trim: m.trim, floor, glass: "home", member: 0.05, roomBays: 3 });
      sill(g, m.base, x, y, wide + 0.1);
      soldiers(g, brick, x - wide / 2 - 0.1, x + wide / 2 + 0.1, y + high, 0.2);
    });
  // Front x coordinates are measured from the middle of the house block, at x = -2.5.
  facade(h.front, brick, rect(-h.w / 2, floor, h.w / 2, eave), [slide(-2.9, floor + 0.75, 1.5, 1.35), slide(-0.35, floor + 0.45, 2.7, 1.65), frontDoor(m, 2.5, floor)]);
  facade(h.back, brick, rect(-h.w / 2, floor, h.w / 2, eave), [slide(-3, floor + 0.9, 1.4, 1.2), slide(0, floor + 0.02, 2.4, 2.1), slide(3, floor + 0.9, 1.4, 1.2)]);
  facade(h.left, brick, rect(-d / 2, floor, d / 2, eave), [slide(-2, floor + 0.9, 1.3, 1.2), slide(2, floor + 0.9, 1.3, 1.2)]);
  const g = sides(f, hx1, gx1, -d + 1.5, gz);
  f.box(m.base, hx1, gx1 - 0.02, -0.05, 0.06, -d + 1.52, gz - 0.02);
  facade(g.front, brick, rect(-g.w / 2, 0.06, g.w / 2, eave), [opening(0, 0.06, 4.9, 2.2, (q) => sectionalDoor(q, { x: 0, y: 0.06, w: 4.9, h: 2.13, door: m.trim, metal: m.metal, trim: m.trim, floor: 0.06, lights: true }))]);
  soldiers(g.front, brick, -2.6, 2.6, 0.06 + 2.3, 0.2);
  facade(g.right, brick, rect(-g.d / 2, 0.06, g.d / 2, eave), [slide(1.5, floor + 0.9, 1.2, 0.9)]);
  facade(g.back, brick, rect(-g.w / 2, 0.06, g.w / 2, eave), [opening(1, 0.06, 0.98, 2.2, (q) => steelDoor(q, { x: 1, y: 0.06, door: m.trim, trim: m.trim, metal: m.metal }))]);
  facade(g.left, brick, rect(-g.d / 2, 0.06, g.d / 2, eave), []);
  // The garage covers the front of this wall; behind it the house shows.
  facade(h.right, brick, rect(d / 2 - 1.52, floor, d / 2, eave), []);
  h.right.box(m.trim, d / 2 - 1.52, d / 2, eave - 0.22, eave, 0, 0.03);
  for (const q of [h.front, h.back, h.left]) frieze(q, m.trim, q === h.left ? d : h.w, eave);
  for (const q of [g.front, g.back, g.right]) frieze(q, m.trim, q === g.right ? g.d : g.w, eave);
  const main = { x0: hx0, x1: hx1 + 1.6, z0: -d, z1: 0, eave, pitch: 0.42, over: 0.6 };
  hipRoof(f, m.roof, main);
  const wing = { x0: hx1, x1: gx1, z0: -d + 1.5, z1: gz, eave: eave + 0.004, pitch: 0.42, over: 0.45 };
  hipRoof(f, m.roof, wing);
  eaveDrain(f, m.trim, hx0 - 0.6, hx1 - 0.5, 0, main, [hx0 + 0.15]);
  eaveDrain(f, m.trim, hx0 - 0.6, hx1, -d, main, [hx0 + 0.15, -1], -1);
  eaveDrain(f, m.trim, hx1 - 0.45, gx1 + 0.45, gz, wing, [gx1 - 0.15]);
  chimney(f, brick, m.base, brick, -4.6, -d / 2 - 0.5, eave + 0.3, eave + 2.9, 1.2, 0.65, 1);
  for (const [x, z] of [[-1.5, -5.5], [-0.8, -5.9], [5.2, -3.2]]) stack(f, { case: m.trim, dark: m.metal, metal: m.metal }, x!, eave + 1.0, z!, 0.05, 0.6, false);
  // Entry slab and step, walk and driveway.
  f.box(m.base, -1.2, 1.5, -0.03, floor - 0.16, 0, 1.0).box(m.base, -0.8, 0.8, floor - 0.16, floor, 0, 0.45);
  f.box(m.base, -0.6, 0.6, -0.04, 0.02, 1.0, 3.6).box(m.base, hx1 + 0.25, gx1 - 0.25, -0.04, 0.03, gz - 0.02, gz + 4.2);
  f.box(m.trim, 1.22, 1.3, floor - 0.16, eave + 0.02, 0.3, 0.38);
  wallLamp(h.front, m.metal, 3.2, floor + 1.7);
  for (const x of [-2.75, 2.75]) wallLamp(g.front, m.metal, x, 1.9);
}

/** A Queen Anne: front gable with fish-scale shingles, two-storey bay, porch round two sides. */
function queenAnne(f: Frame) {
  const brick = stuff.brick("#d8b0a0");
  const m = { ...houseMats({ wall: stuff.siding("#c5a15c"), trim: "#f0e9da", roof: "#6c6870", door: "#5d2a2c", base: brick }), brick };
  const scale = stuff.paint("#7d3b36");
  const [x0, x1, d, floor, st] = [-5.2, 3.2, 10, 0.9, 2.8];
  const eave = floor + 2 * st;
  const w = x1 - x0;
  f.box(brick, x0 + 0.02, x1 - 0.02, -0.05, floor, -d + 0.02, -0.02);
  const s = sides(f, x0, x1, -d, 0);
  const [low, up] = [floor + 0.65, floor + st + 0.6];
  const tall = (x: number, y: number, wide = 0.85) => win({ x, y, w: wide, h: 1.75, trim: m.trim, floor: y - 0.65, casing: 0.11, grid: [1, 1] });
  const hoodmould = (g: Frame, x: number, y: number, wide: number) => g.box(scale, x - wide / 2, x + wide / 2, y, y + 0.09, 0, 0.09);
  // The bay stands on the left of the front; its middle is at local x = -1.9.
  const bx = -1.9;
  facade(s.front, m.wall, rect(-w / 2, floor, w / 2, eave), [frontDoor(m, 1.0, floor, true, 0.91, 0.13), tall(1.0, up), tall(3.0, up, 0.7)]);
  facade(s.back, m.wall, rect(-w / 2, floor, w / 2, eave), [tall(-2.4, low), tall(2.4, low), tall(-2.4, up), tall(2.4, up)]);
  for (const g of [s.left, s.right]) facade(g, m.wall, rect(-d / 2, floor, d / 2, eave), [-2.4, 2.4].flatMap((x) => [tall(x, low), tall(x, up)]));
  for (const g of [s.front, s.back, s.left, s.right]) {
    const wide = g === s.front || g === s.back ? w : d;
    corners(g, m.trim, wide, floor, eave);
    skirting(g, m.trim, wide, floor);
    frieze(g, m.trim, wide, eave);
    g.box(m.trim, -wide / 2 - 0.02, wide / 2 + 0.02, floor + st - 0.05, floor + st + 0.1, 0, 0.05);
  }
  // The bay: three faces, both storeys, with its own cornices.
  const [out, half, face] = [0.85, 1.45, 0.78];
  const corner: P2[] = [[bx - half, 0], [bx - face, out], [bx + face, out], [bx + half, 0]];
  const cx = (x0 + x1) / 2;
  for (let i = 0; i < 3; i++) {
    const [a, b] = [corner[i]!, corner[i + 1]!];
    const long = Math.hypot(b[0] - a[0], b[1] - a[1]);
    const g = f.sub(cx + (a[0] + b[0]) / 2, 0, (a[1] + b[1]) / 2, Math.atan2(a[1] - b[1], b[0] - a[0]));
    const wide = i === 1 ? 0.95 : 0.55;
    facade(g, m.wall, rect(-long / 2, floor, long / 2, eave), [tall(0, low, wide), tall(0, up, wide)]);
    for (const y of [low, up]) hoodmould(g, 0, y + 1.93, wide + 0.3);
    corners(g, m.trim, long - 0.05, floor, eave);
    skirting(g, m.trim, long, floor);
    for (const y of [floor + st - 0.05, eave - 0.2]) g.box(m.trim, -long / 2 - 0.02, long / 2 + 0.02, y, y + 0.16, 0, 0.07);
    g.box(brick, -long / 2, long / 2, -0.05, floor - 0.15, -0.3, -0.02);
  }
  f.tris(m.trim, [[0, 1, 2], [0, 2, 3]].map((t) => t.map((i) => [cx + corner[i]![0], eave + 0.01, corner[i]![1]] as V3)), [0, 1, 0]);
  hoodmould(s.front, 1.0, up + 1.93, 1.15);
  hoodmould(s.front, 3.0, up + 1.93, 1.0);
  // Front gable with its window and rows of fish scales.
  const pitch = 0.95;
  const r = (w / 2) * pitch;
  const spec = { x0, x1, z0: -d, z1: 0, eave, pitch, over: 0.4, rake: 1.0, thick: 0.16 };
  for (const g of [s.front, s.back]) {
    facade(g, scale, [[-w / 2, eave], [w / 2, eave], [0, eave + r]], [win({ x: 0, y: eave + 1.0, w: 0.8, h: 1.2, trim: m.trim, floor: eave + 0.1, grid: [2, 2] })]);
    g.box(m.trim, -w / 2 - 0.1, w / 2 + 0.1, eave - 0.02, eave + 0.14, 0, g === s.front ? 0.14 : 0.06);
  }
  const [sw, sh] = [0.27, 0.2];
  for (let row = 0, y = eave + 0.14; y < eave + r - 0.45; row++, y += sh) {
    const reach = w / 2 - (y + sh - eave) / pitch - 0.08;
    for (let x = -w / 2 + (row % 2) * (sw / 2); x < w / 2; x += sw) {
      if (Math.abs(x) + sw / 2 > reach || (Math.abs(x) < 0.62 && y > eave + 0.75 && y < eave + 2.4)) continue;
      const edge: V3[] = [[x - sw / 2, y + sh, 0.006], [x - sw / 2, y + 0.07, 0.022], [x - sw * 0.25, y + 0.012, 0.028], [x + sw * 0.25, y + 0.012, 0.028], [x + sw / 2, y + 0.07, 0.022], [x + sw / 2, y + sh, 0.006]];
      s.front.tris(scale, [1, 2, 3, 4].map((i) => [edge[0]!, edge[i]!, edge[i + 1]!]), [0, 0, 1]);
      // Only the butt of each scale casts a shadow worth drawing.
      s.front.quad(scale, edge[2]!, edge[3]!, [edge[3]![0], edge[3]![1], 0], [edge[2]![0], edge[2]![1], 0], [0, -1, 0]);
    }
  }
  gableRoof(f, m.roof, spec, "z");
  // Barge boards with a king post, and finials.
  for (const k of [-1, 1]) s.front.bar(m.trim, [k * (w / 2 + 0.34), eave - 0.32, 0.98], [0, eave + r - 0.02, 0.98], 0.06, 0.24);
  s.front.box(m.trim, -0.06, 0.06, eave + r - 0.9, eave + r + 0.7, 0.93, 1.05).box(m.trim, -(0.9 / pitch), 0.9 / pitch, eave + r - 0.9, eave + r - 0.82, 0.94, 1.02);
  for (const g of [s.left, s.right]) {
    const y = eave + 0.16 - spec.over * pitch - 0.01;
    g.box(m.trim, -d / 2, d / 2, y - 0.08, y, spec.over - 0.02, spec.over + 0.1);
  }
  for (const x of [x0 - 0.02, x1 + 0.02]) downspout(f, m.trim, [x + Math.sign(x - cx) * 0.46, eave - 0.36, -d + 0.2], 0.44, [Math.sign(x - cx), 0, 0]);
  chimney(f, brick, m.trim, brick, cx + 1.9, -d * 0.6, eave, eave + r + 0.9, 0.7, 0.95, 2);
  // The porch: across the door and down the right side.
  const [pd, side] = [2.2, 5.6];
  porchDeck(f, m.door, m.trim, -1.6, x1 + pd, 0, pd, floor);
  porchDeck(f, m.door, m.trim, x1, x1 + pd, -side, 0, floor);
  const [yw, ye] = [floor + st + 0.12, floor + st - 0.42];
  const over = 0.3;
  const [zo, xo] = [pd + over, x1 + pd + over];
  roof(f, m.roof, [
    [[-1.75, ye, zo], [xo, ye, zo], [x1, yw, 0.0], [-1.75, yw, 0.0]],
    [[xo, ye, zo], [xo, ye, -side - over], [x1, yw, -side - over], [x1, yw, 0.0]],
  ], 0.13);
  const under = ye + ((yw - ye) * over) / (pd + over) - 0.13;
  f.box(m.trim, -1.6, x1 + pd, under - 0.18, under + 0.03, pd - 0.22, pd - 0.08).box(m.trim, x1 + pd - 0.22, x1 + pd - 0.08, under - 0.18, under + 0.03, -side, pd - 0.22);
  const posts: P2[] = [[-0.85, pd - 0.15], [0.85, pd - 0.15], [3.0, pd - 0.15], [x1 + pd - 0.15, pd - 0.15], [x1 + pd - 0.15, -1.7], [x1 + pd - 0.15, -side + 0.15]];
  posts.forEach(([x, z], i) => {
    column(f, m.trim, x, z, floor, under - 0.18, 0.09, 8);
    for (const k of [-1, 1]) {
      const [dx, dz] = i < 3 ? [k * 0.34, 0] : [0, k * 0.34];
      f.bar(m.trim, [x, under - 0.55, z], [x + dx, under - 0.2, z + dz], 0.04, 0.05);
    }
  });
  railing(f, m.trim, [-1.55, pd - 0.15], posts[0]!, floor, 0.82, 0.14);
  railing(f, m.trim, posts[1]!, posts[2]!, floor, 0.82, 0.14);
  railing(f, m.trim, posts[2]!, posts[3]!, floor, 0.82, 0.14);
  railing(f, m.trim, posts[3]!, posts[4]!, floor, 0.82, 0.14);
  railing(f, m.trim, posts[4]!, posts[5]!, floor, 0.82, 0.14);
  const run = steps(f, m.door, m.trim, 0, pd, floor, 1.4);
  for (const x of [-0.75, 0.75]) handrail(f, m.trim, [[x, floor, pd], [x, 0, pd + run + 0.25]], 0.86);
  wallLamp(s.front, m.metal, 0.2, floor + 1.75);
}

/** An American foursquare: two storeys under a hip roof with a dormer, porch across the front. */
function foursquare(f: Frame) {
  const m = houseMats({ wall: stuff.siding("#e3d6b4"), trim: "#43584a", roof: "#9a7f74", door: "#43584a", brick: "#f2d2c2" });
  const white = stuff.paint("#eeeade");
  m.roof = { top: m.roof.top, under: white, edge: m.trim };
  const [w, d, floor, st] = [9.2, 9.2, 0.75, 2.8];
  const eave = floor + 2 * st;
  f.box(m.brick, -w / 2 + 0.02, w / 2 - 0.02, -0.05, floor, -d + 0.02, -0.02);
  const s = sides(f, -w / 2, w / 2, -d, 0);
  const [low, up] = [floor + 0.7, floor + st + 0.7];
  const one = (x: number, y: number, wide = 1.0) => win({ x, y, w: wide, h: 1.45, trim: white, floor: y - 0.7, casing: 0.1, grid: [1, 1] });
  const pair = (x: number, y: number) => [one(x - 0.47, y, 0.74), one(x + 0.47, y, 0.74)];
  facade(s.front, m.wall, rect(-w / 2, floor, w / 2, eave), [...pair(-2.45, low), ...pair(-2.45, up), ...pair(2.45, up), one(0, up, 0.75), frontDoor({ ...m, trim: white }, 0, floor), one(2.45, low, 1.7)]);
  facade(s.back, m.wall, rect(-w / 2, floor, w / 2, eave), [one(-2.5, low), one(-2.5, up), one(2.5, up), one(0.2, up, 0.7), frontDoor({ ...m, trim: white }, 1.8, floor)]);
  steps(s.back.sub(1.8, 0, 0.8), m.base, m.base, 0, 0, floor, 1.4);
  s.back.box(m.base, 1.05, 2.55, -0.03, floor, 0, 0.8);
  for (const g of [s.left, s.right]) facade(g, m.wall, rect(-d / 2, floor, d / 2, eave), [one(-2.6, low), one(2.2, low), one(-2.6, up), one(0, up, 0.7), one(2.6, up)]);
  for (const g of [s.front, s.back, s.left, s.right]) {
    corners(g, white, w, floor, eave);
    skirting(g, m.trim, w, floor);
    frieze(g, white, w, eave);
    g.box(white, -w / 2 - 0.03, w / 2 + 0.03, floor + st + 0.02, floor + st + 0.14, 0, 0.05);
  }
  const spec = { x0: -w / 2, x1: w / 2, z0: -d, z1: 0, eave, pitch: 0.6, over: 0.6 };
  const peak = hipRoof(f, m.roof, spec);
  dormer(f, { ...m, trim: white }, spec, 0, -1.0, 2.2, 1.0, true, floor + st + st);
  eaveDrain(f, m.trim, -w / 2 - 0.6, w / 2 + 0.6, 0, spec, [-w / 2 + 0.15, w / 2 - 0.15]);
  eaveDrain(f, m.trim, -w / 2 - 0.6, w / 2 + 0.6, -d, spec, [-w / 2 + 0.15], -1);
  chimney(f, m.brick, m.base, m.brick, -2.2, -d * 0.58, eave + 0.6, peak + 0.85, 0.65, 0.65, 1);
  const depth = 2.3;
  porchDeck(f, m.trim, white, -w / 2, w / 2, 0, depth, floor);
  const under = porchRoof(f, m.roof, -w / 2, w / 2, 0, depth, floor + st + 0.35, floor + st - 0.3, true, true, 0.35);
  f.box(white, -w / 2, w / 2, under - 0.22, under + 0.03, depth - 0.3, depth - 0.05);
  for (const x of [-4.4, 4.4]) f.box(white, x - 0.12, x + 0.12, under - 0.22, under + 0.03, 0, depth - 0.3);
  for (const x of [-4.35, -1.15, 1.15, 4.35]) {
    f.box(m.brick, x - 0.24, x + 0.24, -0.04, floor + 0.8, depth - 0.41, depth + 0.07);
    f.box(m.base, x - 0.29, x + 0.29, floor + 0.8, floor + 0.87, depth - 0.46, depth + 0.12, 0.012);
    taperColumn(f, white, x, depth - 0.17, floor + 0.87, under - 0.22, 0.28, 0.22);
  }
  for (const [a, b] of [[-4.11, -1.39], [1.39, 4.11]]) railing(f, white, [a!, depth - 0.17], [b!, depth - 0.17], floor, 0.8);
  for (const x of [-4.45, 4.45]) railing(f, white, [x, 0.08], [x, depth - 0.45], floor, 0.8);
  steps(f, m.trim, white, 0, depth, floor, 1.8);
  for (const x of [-0.75, 0.75]) wallLamp(s.front, m.metal, x, floor + 1.75);
}

const houses = [colonial, craftsman, cape, ranch, queenAnne, foursquare];
export function house(variant: 0 | 1 | 2 | 3 | 4 | 5) {
  const a = new Assembly();
  houses[variant]!(new Frame(a));
  return a.build(`house-${variant}`);
}

/* ---------- Institutions ---------- */
/** A flat roof with its membrane and parapet, over a plan loop given anticlockwise from above. */
function flatTop(f: Frame, loop: P2[], y: number, mats: { wall: M; coping: M; roof: M }, height = 0.9) {
  deck(f, mats.roof, loop, y);
  parapet(f, loop, y, { wall: mats.wall, inner: mats.roof, coping: mats.coping, height });
}
const planLoop = (x0: number, x1: number, z0: number, z1: number): P2[] => [[x0, z1], [x1, z1], [x1, z0], [x0, z0]];
/** A window in an aluminium frame with a precast sill and lintel. */
function punched(x: number, y: number, w: number, h: number, frame: M, stone: M, floor: number, glassKind: "office" | "ward" = "ward", bays = 2): Opening {
  return opening(x, y, w, h, (g) => {
    curtain(g, { x, y, w, h, bays, rails: [h * 0.72], trim: frame, floor, glass: glassKind, member: 0.055, roomBays: bays });
    g.box(stone, x - w / 2 - 0.06, x + w / 2 + 0.06, y - 0.12, y + 0.006, -0.08, 0.075);
    g.box(stone, x - w / 2 - 0.06, x + w / 2 + 0.06, y + h, y + h + 0.16, -0.01, 0.035);
  });
}
/** A pair of sliding glass doors with their header track. */
function sliders(x: number, y: number, w: number, h: number, frame: M, floor: number): Opening {
  return opening(x, y, w, h, (g) => {
    curtain(g, { x, y, w, h, bays: 4, rails: [0.12, 2.35], trim: frame, floor, glass: "shop", set: 0.1, roomBays: 4, member: 0.07 });
    g.box(frame, x - w / 2, x + w / 2, y + 2.36, y + 2.58, -0.09, 0.05);
    for (const k of [-0.07, 0.04]) {
      g.box(stuff.chrome(), x + k, x + k + 0.025, y + 0.9, y + 1.25, -0.05, -0.015);
      for (const at of [0.94, 1.19]) g.box(stuff.chrome(), x + k + 0.005, x + k + 0.02, y + at, y + at + 0.016, -0.12, -0.05);
    }
  });
}

export function hospital() {
  const a = new Assembly();
  const f = new Frame(a);
  const brick = stuff.brick("#f4cdb8");
  const stone = stuff.concrete("#e4e0d6");
  const frame = stuff.paint("#3a4148");
  const white = stuff.paint("#f0f0ec");
  const red = stuff.paint("#b3231f");
  const dark = stuff.flat("#17191c", 0.6, 0.4);
  const metal = stuff.galvanized("#e8e8e8");
  const roofing = stuff.asphalt("#c9c6c0");
  const plant: Plant = { case: white, dark, metal };
  const glow = stuff.lamp("#ffffff", 1.1);
  const [x0, x1, z0, z1] = [-29, 29, -28, -4];
  const g0 = 4.6;
  const st = 4;
  const top = g0 + 4 * st;
  const s = sides(f, x0, x1, z0, z1);
  f.box(stone, x0 + 0.02, x1 - 0.02, -0.06, 0.12, z0 + 0.02, z1 - 0.02);
  const floorAt = (k: number) => (k === 0 ? 0.12 : g0 + (k - 1) * st);
  // Windows bay by bay; `skip` leaves wall where something else stands.
  const face = (g: Frame, width: number, skip: (x: number, k: number) => boolean, extra: Opening[] = []) => {
    const n = Math.floor((width - 1.4) / 3.6);
    const open: Opening[] = [...extra];
    for (let k = 0; k < 5; k++)
      for (let i = 0; i < n; i++) {
        const x = (i - (n - 1) / 2) * 3.6;
        if (skip(x, k)) continue;
        const high = k === 0 ? 2.5 : 1.9;
        open.push(punched(x, floorAt(k) + (k === 0 ? 0.9 : 1.0), 2.4, high, frame, stone, floorAt(k), k === 0 ? "office" : "ward"));
      }
    facade(g, brick, rect(-width / 2, 0.12, width / 2, top), open, 0.22);
    // Precast bands at each floor, and the base course.
    const band = (y: number, h: number, proud: number) => {
      let from = -width / 2 - proud;
      const gaps = open.map((o) => [o.hole[0]![0], o.hole[2]![0], o.hole[0]![1], o.hole[2]![1]]).filter((r) => r[2]! < y + h && r[3]! > y).sort((p, q) => p[0]! - q[0]!);
      for (const r of gaps) {
        g.box(stone, from, r[0]!, y, y + h, -0.02, proud);
        from = r[1]!;
      }
      g.box(stone, from, width / 2 + proud, y, y + h, -0.02, proud);
    };
    band(0.12, 0.75, 0.06);
    for (let k = 1; k < 5; k++) band(floorAt(k) - 0.22, 0.44, 0.05);
    band(top - 0.5, 0.5, 0.09);
  };
  // Front coordinates are from the middle of the block, which is x = 0.
  const tower: [number, number] = [-12.6, -8.2];
  face(s.front, 58, (x, k) => (x > tower[0] - 1.6 && x < tower[1] + 1.6) || (Math.abs(x) < 8.4 && k < 2) || (x > 15.5 && k === 0), [
    sliders(22.5, 0.12, 5.2, 3.0, frame, 0.12),
  ]);
  face(s.back, 58, () => false);
  face(s.right, 24, () => false);
  face(s.left, 24, () => false);
  flatTop(f, planLoop(x0, x1, z0, z1), top, { wall: brick, coping: stone, roof: roofing }, 1.1);

  /* Entrance hall: two storeys of glass standing forward of the block. */
  const hall = { a: -7, b: 7, h: 8.4 };
  const hs = sides(f, hall.a, hall.b, z1, -0.0);
  f.box(stone, hall.a, hall.b, -0.06, 0.12, z1, 0);
  const sheet = (g: Frame, w: number, y0: number, h: number, bays: number, rails: number[]) =>
    curtain(g, { x: 0, y: y0, w, h, bays, rails, trim: frame, floor: y0, glass: "shop", set: 0.06, member: 0.08, roomBays: 3 });
  // The door bays, with a sliding pair at the middle, and glass above and beside them.
  for (const x of [-4.55, 4.55]) sheet(hs.front.sub(x), 4.9, 0.12, 3.0, 3, [0.9]);
  sliders(0, 0.12, 4.2, 3.0, frame, 0.12).draw(hs.front);
  sheet(hs.front, 14, 3.12, hall.h - 3.12, 9, [1.38, 2.8, 3.9]);
  for (const g of [hs.left, hs.right]) sheet(g, -z1, 0.12, hall.h - 0.12, 3, [0.9, 3, 4.38, 5.8]);
  for (const x of [-7, -2.33, 2.33, 7]) hs.front.box(white, x - 0.14, x + 0.14, 0.12, hall.h, 0.0, 0.16);
  flatTop(f, planLoop(hall.a - 0.1, hall.b + 0.1, z1, 0.1), hall.h, { wall: stone, coping: frame, roof: roofing }, 0.5);
  /* Canopy over the doors. */
  f.box(white, -6, 6, 3.55, 4.15, 0.1, 5.2, 0.04).box(frame, -6.05, 6.05, 4.15, 4.23, 0.1, 5.25);
  for (const x of [-5.2, 5.2]) f.box(frame, x - 0.11, x + 0.11, 0, 3.55, 4.7, 4.92, 0.03);
  for (let x = -4.5; x <= 4.5; x += 1.8) for (const z of [1.4, 3.6]) f.box(stuff.lamp("#fff0d0", 2.5), x - 0.15, x + 0.15, 3.535, 3.55, z - 0.15, z + 0.15);
  letters(f.sub(0, 0, 5.2), frame, "HOSPITAL", 0, 3.6, 0.5);
  f.box(stone, -6.5, 6.5, -0.05, 0.13, 0, 5.6);
  for (const x of [-4.4, -3.2, 3.2, 4.4]) bollard(f, frame, x, 5.3);

  /* Stair tower in glass, rising over the roof. */
  const tw = tower[1] - tower[0];
  const ts = sides(f, tower[0], tower[1], z1 - 3, z1 + 1.2);
  const th = top + 3.4;
  for (const [g, w] of [[ts.front, tw], [ts.left, 4.2], [ts.right, 4.2]] as const) {
    g.box(stone, -w / 2, w / 2, -0.06, 0.7, -0.2, 0.04);
    curtain(g, { x: 0, y: 0.7, w, h: th - 1.3, bays: 3, rails: [2.4, 3.9, 5.9, 7.9, 9.9, 11.9, 13.9, 15.9, 17.9, 19.9], trim: frame, floor: 0.7, glass: "office", set: 0.02, member: 0.07, roomBays: 3 });
    g.box(white, -w / 2, w / 2, th - 0.6, th, -0.25, 0.06);
  }
  facade(ts.back, brick, rect(-tw / 2, top, tw / 2, th), []);
  deck(f, roofing, planLoop(tower[0], tower[1], z1 - 3, z1 + 1.2), th - 0.02);
  for (let k = 1; k < 6; k++) f.box(white, tower[0] - 0.05, tower[1] + 0.05, floorAt(k) - 0.18, floorAt(k) + 0.06, z1 + 1.14, z1 + 1.3);

  /* Emergency entrance and ambulance bay at the right-hand end. */
  f.box(stuff.asphalt(), 15.5, 29.5, -0.05, 0.02, z1, 7.5);
  f.box(white, 16.5, 28.5, 3.9, 4.45, z1, 2.8, 0.04).box(red, 16.45, 28.55, 3.98, 4.68, 2.8, 2.98);
  letters(f.sub(0, 0, 2.98), glow, "EMERGENCY", 22.5, 4.08, 0.48);
  for (const x of [17, 28]) f.box(white, x - 0.13, x + 0.13, 0, 3.9, 2.35, 2.61, 0.03);
  for (let x = 18; x <= 27; x += 3) f.box(stuff.lamp("#fff0d0", 2.5), x - 0.2, x + 0.2, 3.885, 3.9, -1.4, -0.8);
  for (const x of [19.4, 25.6]) for (const z of [-3.4, 3.4]) bollard(f, stuff.paint("#e0b21c"), x, z);
  for (const x of [17.6, 21.2, 23.8, 27.4]) f.box(white, x - 0.06, x + 0.06, 0.02, 0.04, -3, 6.5);
  f.box(white, 17.6, 27.4, 0.02, 0.041, 6.5, 6.62);
  wallLamp(s.front, frame, 18.8, 2.4);
  wallLamp(s.front, frame, 26.2, 2.4);

  /* Roof: louvred plant house, units, ducts, stacks, rail and helipad. */
  const ph = sides(f, -4, 12, -22, -12);
  for (const [g, w] of [[ph.front, 16], [ph.back, 16], [ph.left, 10], [ph.right, 10]] as const) {
    facade(g, white, rect(-w / 2, top, w / 2, top + 3.4), []);
    for (let x = -w / 2 + 0.5; x + 2 < w / 2; x += 2.6) louvres(g, metal, dark, x, x + 2, top + 0.7, top + 2.9, 0.16);
  }
  flatTop(f, planLoop(-4, 12, -22, -12), top + 3.4, { wall: white, coping: frame, roof: roofing }, 0.35);
  for (const x of [0, 8]) exhaustFan(f, plant, x, top + 3.4, -17, 0.7);
  for (const [x, z] of [[-18, -9.5], [-12, -20.5], [17, -9]]) rtu(f, plant, x!, top, z!, 3.8, 2.2);
  duct(f, metal, [[-12, top + 0.7, -19.3], [-12, top + 0.7, -16], [-4, top + 0.7, -16]], 0.9, 0.6, top);
  duct(f, metal, [[-18, top + 0.7, -10.6], [-18, top + 0.7, -14.5], [-4, top + 0.7, -14.5]], 0.8, 0.55, top);
  for (let i = 0; i < 5; i++) stack(f, plant, -26 + i * 1.4, top, -24.5, 0.22, 2.2);
  for (let i = 0; i < 6; i++) exhaustFan(f, plant, -25 + i * 2.4, top, -7.5, 0.34);
  hatch(f, plant, -7, top, -9);
  // Helipad: a raised deck with its markings, safety net frame and lights.
  const [hx, hz, hr, hy] = [20.5, -19, 7.2, top + 1.7];
  const disc = turned([[0, -0.3], [hr, -0.3], [hr, 0]], 40);
  f.put(metal, disc.translate(hx, hy, hz));
  const pad = turned([[hr, 0], [0, 0.001]], 40);
  f.put(stuff.concrete("#8d9096"), pad.translate(hx, hy, hz));
  for (const [r, c] of [[hr - 0.5, white], [3.6, stuff.paint("#e0b21c")]] as const) f.put(c, turned([[r + 0.28, 0.012], [r, 0.013]], 48).translate(hx, hy, hz));
  for (const k of [-1, 1]) f.box(white, hx + k * 1.3 - 0.35, hx + k * 1.3 + 0.35, hy, hy + 0.014, hz - 2, hz + 2);
  f.box(white, hx - 0.95, hx + 0.95, hy, hy + 0.013, hz - 0.35, hz + 0.35);
  for (let i = 0; i < 20; i++) {
    const t = (i / 20) * Math.PI * 2;
    const at = (r: number, y: number): V3 => [hx + r * Math.cos(t), y, hz + r * Math.sin(t)];
    const nextAt = (r: number, y: number): V3 => [hx + r * Math.cos(t + Math.PI / 10), y, hz + r * Math.sin(t + Math.PI / 10)];
    f.bar(metal, at(hr - 0.25, hy - 0.3), at(hr + 1.0, hy - 0.1), 0.07, 0.07).bar(metal, at(hr + 1.0, hy - 0.1), nextAt(hr + 1.0, hy - 0.1), 0.06, 0.06);
    const [lx, ly, lz] = at(hr - 0.15, hy);
    f.box(stuff.lamp("#8dffb0", 2.5), lx - 0.07, lx + 0.07, ly, ly + 0.08, lz - 0.07, lz + 0.07);
  }
  for (const [x, z] of [[-4, -4], [4, -4], [-4, 4], [4, 4], [0, 0]]) f.box(metal, hx + x! - 0.18, hx + x! + 0.18, top, hy - 0.3, hz + z! - 0.18, hz + z! + 0.18);
  f.box(metal, 12, hx - hr + 0.4, hy - 0.18, hy - 0.02, hz - 0.8, hz + 0.8);
  handrail(f, metal, [[12, hy - 0.02, hz + 0.75], [hx - hr, hy - 0.02, hz + 0.75]], 1.07);
  handrail(f, metal, [[12, hy - 0.02, hz - 0.75], [hx - hr, hy - 0.02, hz - 0.75]], 1.07);
  return a.build("hospital");
}

export function hospice() {
  const a = new Assembly();
  const f = new Frame(a);
  const stone = stuff.rockface("#e2d6c4");
  const siding = stuff.siding("#d9ceb4");
  const m: Mats = { ...houseMats({ wall: siding, trim: "#f1eee4", roof: "#8b7b72", door: "#3f5a4c" }), brick: stuff.brick("#f0c8b0") };
  const floor = 0.16;
  const eave = floor + 3.0;
  const [w, z0] = [34, -13];
  f.box(m.base, -w / 2 + 0.02, w / 2 - 0.02, -0.05, floor, z0 + 0.02, -2.02);
  f.box(m.base, -5, 5, -0.05, floor, -2.02, -0.02);
  const room = (g: Frame, x: number) =>
    opening(x, floor, 1.7, 2.35, (q) => {
      frenchDoors(q, { x, y: floor, w: 1.7, h: 2.35, trim: m.trim, floor, metal: m.metal });
      q.box(m.trim, x - 0.96, x - 0.85, floor, floor + 2.42, 0, 0.03).box(m.trim, x + 0.85, x + 0.96, floor, floor + 2.42, 0, 0.03).box(m.trim, x - 1, x + 1, floor + 2.35, floor + 2.52, 0, 0.04);
    });
  const sash = (g: Frame, x: number, wide = 1.1) => win({ x, y: floor + 0.75, w: wide, h: 1.55, trim: m.trim, floor, grid: [3, 2] });
  const stoneBase = (g: Frame, x0: number, x1: number) => g.box(stone, x0, x1, -0.02, floor + 0.62, -0.015, 0.07).box(m.base, x0 - 0.02, x1 + 0.02, floor + 0.62, floor + 0.68, -0.015, 0.095);
  // The two wings of rooms, their fronts 2 m behind the entrance pavilion.
  for (const k of [-1, 1]) {
    const s = sides(f, k < 0 ? -17 : 5, k < 0 ? -5 : 17, z0, -2);
    facade(s.front, siding, rect(-6, floor, 6, eave), [-3.6, 0, 3.6].map((x) => room(s.front, x)));
    for (const x of [-1.8, 1.8]) wallLamp(s.front, m.metal, x, floor + 2.0);
    for (const [x0, x1] of [[-6.04, -4.6], [-2.6, -1], [1, 2.6], [4.6, 6.04]]) stoneBase(s.front, x0!, x1!);
    const end = k < 0 ? s.left : s.right;
    facade(end, siding, rect(-5.5, floor, 5.5, eave), [-3.2, 0, 3.2].map((x) => sash(end, x)));
    stoneBase(end, -5.56, 5.56);
    corners(end, m.trim, 11, floor, eave);
    corners(s.front, m.trim, 12, floor, eave);
    frieze(end, m.trim, 11, eave);
    frieze(s.front, m.trim, 12, eave);
  }
  const back = f.sub(0, 0, z0, Math.PI);
  facade(back, siding, rect(-17, floor, 17, eave), [-14.6, -11, -7.4, 7.4, 11, 14.6].map((x) => room(back, x)).concat([-3, -1, 1, 3].map((x) => sash(back, x, 1.2))));
  corners(back, m.trim, 34, floor, eave);
  frieze(back, m.trim, 34, eave);
  stoneBase(back, -5.3, 5.3);
  // Terraces behind, with a low rail.
  for (const k of [-1, 1]) {
    f.box(m.base, k * 11 - 5.8, k * 11 + 5.8, -0.04, floor - 0.02, z0 - 2.8, z0);
    railing(f, m.trim, [k * 11 - 5.7, z0 - 2.7], [k * 11 + 5.7, z0 - 2.7], floor - 0.02, 0.92, 0.18);
    f.box(m.base, k * 11 - 5.8, k * 11 + 5.8, -0.04, floor - 0.04, -2, -0.3);
  }
  // Entrance pavilion with its cross gable.
  const p = sides(f, -5, 5, -6, 0);
  facade(p.front, siding, rect(-5, floor, 5, eave), [
    opening(0, floor, 3.4, 2.55, (g) => {
      curtain(g, { x: 0, y: floor, w: 3.4, h: 2.55, bays: 4, rails: [0.1, 2.15], trim: m.trim, floor, glass: "shop", roomBays: 4 });
      for (const k of [-0.09, 0.06]) {
        g.box(m.metal, k, k + 0.03, floor + 0.9, floor + 1.25, -0.04, 0);
        for (const y of [0.94, 1.19]) g.box(m.metal, k + 0.006, k + 0.024, floor + y, floor + y + 0.018, -0.1, -0.04);
      }
    }),
    sash(p.front, -3.4),
    sash(p.front, 3.4),
  ]);
  for (const [x0, x1] of [[-5.04, -1.7], [1.7, 5.04]]) stoneBase(p.front, x0!, x1!);
  for (const g of [p.left, p.right]) {
    facade(g, siding, rect(-3, floor, 3, eave), []);
    corners(g, m.trim, 6, floor, eave);
  }
  corners(p.front, m.trim, 10, floor, eave);
  const pitch = 0.62;
  const wingRoof = { z0, z1: -2, eave, pitch, over: 0.55, rake: 0.4 };
  gableRoof(f, m.roof, { ...wingRoof, x0: -17, x1: 17 });
  for (const x of [-17, 17]) {
    const g = f.sub(x, 0, -7.5, x < 0 ? -Math.PI / 2 : Math.PI / 2);
    facade(g, siding, [[-5.5, eave], [5.5, eave], [0, eave + 5.5 * pitch]], []);
    g.box(m.trim, -5.55, 5.55, eave - 0.05, eave + 0.1, 0, 0.05);
    vent(g, m.trim, m.metal, 0, eave + 1.5, 0.8, 0.6);
  }
  const gr = 5 * pitch;
  gableRoof(f, m.roof, { x0: -5, x1: 5, z0: -7.5, z1: 0, eave: eave + 0.003, pitch, over: 0.5, rake: 0.4 }, "z");
  facade(p.front, siding, [[-5, eave], [5, eave], [0, eave + gr]], [-0.75, 0.75].map((x) => win({ x, y: eave + 0.75, w: 0.9, h: 1.1, trim: m.trim, floor: eave + 0.2, grid: [2, 2] })));
  p.front.box(m.trim, -5.05, 5.05, eave - 0.08, eave + 0.1, 0, 0.06);
  for (const x of [-13, -9, 9, 13]) dormer(f, m, { ...wingRoof, x0: -17, x1: 17 }, x, -3.6, 1.6, 1.15);
  for (const x of [-11, 11]) {
    eaveDrain(f, m.trim, x - 6.4 + (x > 0 ? 0.9 : 0), x + 6.4 - (x < 0 ? 0.9 : 0), -2, wingRoof, [x + Math.sign(x) * 5.85]);
  }
  eaveDrain(f, m.trim, -17.4, 17.4, z0, wingRoof, [-16.8, -5, 5, 16.8], -1);
  for (const x of [-7, 10]) chimney(f, m.brick, m.base, stuff.brick("#f0b090"), x, -8.5, eave + 2.6, eave + 5.5 * pitch + 1.0, 1.1, 0.7, 2);
  // Porte-cochere: a gable on stone piers, over the drive.
  const [cw, cz, ch] = [4.2, 6.6, floor + 3.0];
  f.box(stuff.concrete("#b7b4ad"), -cw - 0.8, cw + 0.8, -0.05, 0.03, 0, cz + 0.8);
  for (const x of [-cw + 0.35, cw - 0.35]) {
    for (const z of [cz - 0.4, 1.1]) {
      f.box(stone, x - 0.36, x + 0.36, 0, 1.25, z - 0.36, z + 0.36, 0.02).box(m.base, x - 0.43, x + 0.43, 1.25, 1.34, z - 0.43, z + 0.43, 0.015);
      taperColumn(f, m.trim, x, z, 1.34, ch - 0.34, 0.4, 0.28);
    }
    f.box(m.trim, x - 0.15, x + 0.15, ch - 0.34, ch, 0, cz - 0.2);
  }
  f.box(m.trim, -cw + 0.2, cw - 0.2, ch - 0.34, ch, cz - 0.55, cz - 0.25);
  gableRoof(f, m.roof, { x0: -cw, x1: cw, z0: 0, z1: cz - 0.2, eave: ch - 0.02, pitch: 0.45, over: 0.4, rake: 0.45 }, "z");
  const gf = f.sub(0, 0, cz - 0.25);
  gf.poly(siding, [[-cw, ch], [cw, ch], [0, ch + cw * 0.45]]);
  gf.box(m.trim, -cw, cw, ch - 0.02, ch + 0.14, 0, 0.05);
  letters(gf, m.door, "HOSPICE", 0, ch + 0.35, 0.46);
  for (const x of [-2.6, 2.6]) wallLamp(p.front, m.metal, x, floor + 1.9);
  for (const x of [-2.4, 2.4]) f.box(stuff.lamp("#fff0d0", 2.5), x - 0.12, x + 0.12, ch - 0.02, ch, 3.2, 3.44);
  return a.build("hospice");
}

export function nursingHome() {
  const a = new Assembly();
  const f = new Frame(a);
  const brick = stuff.brick("#ffd8c0");
  const stone = stuff.concrete("#e6e2d8");
  const siding = stuff.siding("#ddd2b8");
  const frame = stuff.paint("#eeeae0");
  const rail = stuff.paint("#2f3a37");
  const dark = stuff.flat("#1b1d1f", 0.6, 0.4);
  const metal = stuff.galvanized("#e8e8e8");
  const roofing = stuff.asphalt("#c9c6c0");
  const plant: Plant = { case: frame, dark, metal };
  const floor = 0.5;
  const st = 3.2;
  const top = floor + 3 * st;
  // An L: the long bar across the back and a short leg coming forward at the left.
  const loop: P2[] = [[-20, 5.5], [-9, 5.5], [-9, 0], [20, 0], [20, -11], [-20, -11]];
  f.box(stone, -19.98, 19.98, -0.05, floor, -10.98, -0.02).box(stone, -19.98, -9.02, -0.05, floor, -0.02, 5.48);
  const lvl = (k: number) => floor + k * st;
  const faces = loop.map((p, i) => {
    const q = loop[(i + 1) % loop.length]!;
    const long = Math.hypot(q[0] - p[0], q[1] - p[1]);
    return { g: f.sub((p[0] + q[0]) / 2, 0, (p[1] + q[1]) / 2, Math.atan2(p[1] - q[1], q[0] - p[0])), long };
  });
  const sash = (x: number, k: number, w = 1.5) =>
    opening(x, lvl(k) + 0.8, w, 1.6, (g) => {
      curtain(g, { x, y: lvl(k) + 0.8, w, h: 1.6, bays: 2, rails: [1.15], trim: frame, floor: lvl(k), glass: "ward", roomBays: 2, member: 0.06 });
      sill(g, stone, x, lvl(k) + 0.8, w + 0.12);
      soldiers(g, brick, x - w / 2 - 0.1, x + w / 2 + 0.1, lvl(k) + 2.4, 0.2);
    });
  const balconyDoor = (x: number, k: number) =>
    opening(x, lvl(k) + 0.05, 1.8, 2.35, (g) => {
      frenchDoors(g, { x, y: lvl(k) + 0.05, w: 1.8, h: 2.35, trim: frame, floor: lvl(k), metal: dark, glass: "ward" });
      soldiers(g, brick, x - 1, x + 1, lvl(k) + 2.4, 0.2);
      g.box(stone, x - 1.5, x + 1.5, lvl(k) - 0.18, lvl(k) + 0.04, 0, 1.25, 0.015);
      for (const b of [-1.2, 1.2]) g.bar(rail, [x + b, lvl(k) - 0.75, 0.02], [x + b, lvl(k) - 0.18, 0.85], 0.07, 0.07);
      railing(g, rail, [x - 1.44, 1.19], [x + 1.44, 1.19], lvl(k) + 0.04, 1.03, 0.14);
      for (const b of [-1.44, 1.44]) railing(g, rail, [x + b, 0.04], [x + b, 1.19], lvl(k) + 0.04, 1.03, 0.16);
    });
  faces.forEach(({ g, long }, i) => {
    const open: Opening[] = [];
    if (i === 2) {
      // The main front, which holds the door; its frame's middle is at x = 5.5.
      open.push(sliders(-5.5, floor, 3.6, 2.7, frame, floor));
      for (let j = 0; j < 8; j++) {
        const x = -12.25 + j * 3.5;
        for (let k = 0; k < 3; k++) {
          if (k === 0 && Math.abs(x + 5.5) < 3.4) continue;
          // The canopy over the door leaves no room for a balcony beside it.
          open.push(j % 2 === 1 && (k === 2 || (k === 1 && Math.abs(x + 5.5) > 5)) ? balconyDoor(x, k) : sash(x, k));
        }
      }
    } else {
      const n = Math.max(1, Math.floor((long - 0.8) / 3.4));
      for (let k = 0; k < 3; k++) for (let j = 0; j < n; j++) open.push(sash((j - (n - 1) / 2) * 3.4, k, n === 1 ? 1.2 : 1.5));
    }
    facade(g, i === 0 ? siding : brick, rect(-long / 2, floor, long / 2, top), open, 0.16);
    for (const [y, h, proud] of [[lvl(0) - 0.12, 0.16, 0.06], [top - 0.35, 0.35, 0.08]]) g.box(stone, -long / 2, long / 2, y!, y! + h!, -0.02, proud!);
    if (i !== 2) for (const k of [1, 2]) g.box(stone, -long / 2, long / 2, lvl(k) - 0.11, lvl(k) + 0.07, -0.02, 0.035);
    if (i === 0) for (const x of [-long / 2, long / 2]) g.box(frame, x - 0.09, x + 0.09, floor, top - 0.35, 0, 0.04);
  });
  // Rainwater leaders at the inner corners.
  for (const [x, z] of [[19.5, 0.14], [19.5, -11.14]]) downspout(f, metal, [x!, top - 0.4, z!], 0.08, [0, 0, z! > -5 ? 1 : -1]);
  flatTop(f, loop, top, { wall: brick, coping: stone, roof: roofing }, 0.85);
  // Entry canopy, landing, steps and ramp.
  f.box(frame, -3, 3, floor + 2.85, floor + 3.12, 0, 3.0, 0.02).box(rail, -3.04, 3.04, floor + 3.12, floor + 3.2, 0, 3.04);
  for (const x of [-2.7, 2.7]) column(f, frame, x, 2.7, floor, floor + 2.85, 0.11);
  for (const x of [-1.5, 1.5]) f.box(stuff.lamp("#fff0d0", 2.5), x - 0.12, x + 0.12, floor + 2.835, floor + 2.85, 1.4, 1.64);
  f.box(stone, -3.2, 3.2, -0.04, floor, 0, 3.1);
  const run = steps(f, stone, stone, 0, 3.1, floor, 3);
  for (const x of [-1.55, 1.55]) handrail(f, rail, [[x, floor, 3.1], [x, 0, 3.1 + run + 0.29]], 0.9);
  ramp(f, stone, rail, 3.2 + floor * 12, 1.9, floor, 1.5, -1);
  railing(f, rail, [-3.14, 0.1], [-3.14, 3.04], floor, 1.07, 0.14);
  railing(f, rail, [-3.14, 3.04], [-1.6, 3.04], floor, 1.07, 0.14);
  for (const x of [-2.4, 2.4]) wallLamp(faces[2]!.g.sub(-5.5), rail, x, floor + 1.9);
  letters(f.sub(0, 0, 3.0), rail, "CARE HOME", 0, floor + 2.87, 0.24, 0.03);
  // Lift overrun and roof plant.
  const lift = sides(f, -5, -1, -8, -4);
  for (const g of [lift.front, lift.back, lift.left, lift.right]) facade(g, brick, rect(-2, top, 2, top + 2.4), []);
  flatTop(f, planLoop(-5, -1, -8, -4), top + 2.4, { wall: brick, coping: stone, roof: roofing }, 0.25);
  for (const [x, z] of [[7, -5.5], [14, -5.5], [-14.5, -3]]) rtu(f, plant, x!, top, z!, 3, 1.8);
  duct(f, metal, [[1, top + 0.6, -7.6], [1, top + 0.6, -5.5], [5.5, top + 0.6, -5.5]], 0.6, 0.45, top);
  for (const [x, z] of [[-17, -8], [-12, -8], [3, -2.5], [11, -8.5], [17, -2.5], [-16, 2]]) exhaustFan(f, plant, x!, top, z!);
  for (let i = 0; i < 6; i++) stack(f, plant, -8 + i * 0.9, top, -9.5, 0.08, 0.7);
  hatch(f, plant, 3, top, -8);
  return a.build("nursing-home");
}

export function examiner() {
  const a = new Assembly();
  const f = new Frame(a);
  const block = stuff.block("#cfc9bd");
  const concrete = stuff.concrete("#e2dfd6");
  const frame = stuff.paint("#8d969d");
  const door = stuff.paint("#8b9298");
  const dark = stuff.flat("#17191c", 0.6, 0.4);
  const metal = stuff.galvanized("#e8e8e8");
  const roofing = stuff.asphalt("#c9c6c0");
  const yellow = stuff.paint("#d9ab1c");
  const joint = stuff.flat("#34322e", 1);
  const plant: Plant = { case: stuff.paint("#d9d9d4"), dark, metal };
  // The door is at x = 0; the building runs from -9 to 17.
  const [x0, x1, z0] = [-9, 17, -18];
  const [floor, mid, top] = [0.15, 4.1, 8.2];
  const s = sides(f, x0, x1, z0, 0);
  f.box(concrete, x0 + 0.02, x1 - 0.02, -0.06, floor, z0 + 0.02, -0.02);
  const slot = (x: number, y: number, w: number, h: number, sillY: number) =>
    opening(x, y, w, h, (g) => {
      curtain(g, { x, y, w, h, bays: Math.max(1, Math.round(w / 0.9)), trim: frame, floor: sillY, glass: "office", set: 0.16, member: 0.06 });
      g.box(metal, x - w / 2 - 0.02, x + w / 2 + 0.02, y - 0.04, y, -0.16, 0.04);
    });
  const storeys = (g: Frame, w: number, low: Opening[], high: Opening[]) => {
    facade(g, block, rect(-w / 2, floor, w / 2, mid), low, 0.2);
    // Upper storey in precast panels, with open joints between them.
    const panels = Math.round(w / 3.25);
    for (let i = 0; i < panels; i++) {
      const [a0, a1] = [-w / 2 + (w * i) / panels, -w / 2 + (w * (i + 1)) / panels];
      const g2 = g.sub(0, 0, 0.09);
      facade(g2, concrete, rect(a0 + 0.012, mid + 0.02, a1 - 0.012, top), high.filter((o) => o.hole[0]![0] >= a0 && o.hole[1]![0] <= a1), 0.3);
    }
    for (let i = 0; i <= panels; i++) {
      const x = Math.min(Math.max(-w / 2 + (w * i) / panels, -w / 2 + 0.09), w / 2 - 0.09);
      g.face(joint, x - 0.09, x + 0.09, mid, top, 0.02);
    }
    g.box(concrete, -w / 2 - 0.1, w / 2 + 0.1, mid - 0.18, mid + 0.02, -0.02, 0.13);
  };
  const mx = (x0 + x1) / 2;
  const upper = (w: number) => {
    const panels = Math.round(w / 3.25);
    return Array.from({ length: panels }, (_, i) => slot(-w / 2 + (w * (i + 0.5)) / panels, mid + 1.1, 2.0, 1.5, mid));
  };
  storeys(s.front, 26, [
    sliders(-mx, floor, 2.4, 2.7, frame, floor),
    slot(-mx - 3.4, 1.1, 2.4, 1.7, floor),
    slot(-mx + 3.6, 1.1, 2.4, 1.7, floor),
    opening(8.6, floor, 4.2, 3.4, (g) => rollDoor(g, { x: 8.6, y: floor, w: 4.2, h: 3.4, door, metal: frame, set: 0.18 })),
  ], upper(26));
  storeys(s.back, 26, [slot(-8, 1.6, 2, 1.2, floor), slot(0, 1.6, 2, 1.2, floor), opening(7, floor, 1.05, 2.2, (g) => steelDoor(g, { x: 7, y: floor, door, trim: frame, metal }))], upper(26));
  storeys(s.right, 18, [opening(3, floor, 1.05, 2.2, (g) => steelDoor(g, { x: 3, y: floor, door, trim: frame, metal })), slot(-4, 1.6, 2.4, 1.2, floor)], upper(18));
  storeys(s.left, 18, [slot(-4.5, 1.1, 3, 1.7, floor), slot(1, 1.1, 3, 1.7, floor)], upper(18));
  flatTop(f, planLoop(x0 - 0.09, x1 + 0.09, z0 - 0.09, 0.09), top, { wall: concrete, coping: metal, roof: roofing }, 0.95);
  // Entrance canopy and sign.
  f.box(frame, -2.7, 2.7, 3.0, 3.22, -0.02, 2.0, 0.015);
  for (const x of [-2.55, 2.55]) f.bar(metal, [x, 3.2, 1.8], [x, mid - 0.2, 0.12], 0.035, 0.035);
  for (const x of [-1, 1]) f.box(stuff.lamp("#fff0d0", 2.5), x - 0.1, x + 0.1, 2.985, 3.0, 0.9, 1.1);
  letters(f, dark, "MEDICAL EXAMINER", 0, mid - 0.92 + 0.34, 0.3, 0.035);
  f.box(concrete, -2.5, 2.5, -0.05, floor, 0, 2.4);
  // Receiving bay: canopy, apron, guards and lamps.
  const bx = mx + 8.6;
  f.box(metal, bx - 3, bx + 3, 3.95, 4.05, -0.02, 2.6).box(frame, bx - 3, bx + 3, 3.82, 3.95, 2.48, 2.6);
  for (const x of [bx - 2.9, bx, bx + 2.9]) f.bar(frame, [x, 3.98, 2.5], [x, 5.2, 0.13], 0.05, 0.05).box(frame, x - 0.04, x + 0.04, 3.85, 3.95, -0.02, 2.5);
  for (const x of [bx - 2.55, bx + 2.55]) bollard(f, yellow, x, 0.55, 1.07);
  for (const x of [bx - 2.3, bx + 2.3]) f.box(dark, x - 0.12, x + 0.12, 0.5, 1.0, 0, 0.14);
  f.box(stuff.asphalt(), bx - 3.2, bx + 3.4, -0.05, 0.02, 0, 7);
  for (const x of [bx - 2.5, bx + 2.5]) f.box(yellow, x - 0.06, x + 0.06, 0.02, 0.04, 0.3, 6.6);
  wallLamp(s.front, frame, 8.6 - 2.8, 2.7);
  wallLamp(s.front, frame, 8.6 + 2.8, 2.7);
  // Roof: tall exhaust stacks on their fans, air handling, ducts and a screen.
  for (let i = 0; i < 3; i++) {
    const x = 8 + i * 2.1;
    f.box(metal, x - 0.6, x + 0.6, top, top + 0.85, -14.6, -13.4, 0.03);
    stack(f, plant, x, top + 0.85, -14, 0.28, 3.6);
    duct(f, metal, [[x, top + 0.55, -13.5], [x, top + 0.55, -9.4]], 0.55, 0.45, top);
    f.bar(dark, [x, top + 3.6, -14], [x, top + 0.05, -16.2], 0.02, 0.02);
  }
  duct(f, metal, [[6.5, top + 0.75, -9.2], [13.5, top + 0.75, -9.2]], 0.8, 0.6, top);
  for (const [x, z] of [[-3.5, -6], [3, -13]]) rtu(f, plant, x!, top, z!, 3.6, 2.1);
  duct(f, metal, [[-3.5, top + 0.7, -7.2], [-3.5, top + 0.7, -9.2], [6.5, top + 0.7, -9.2]], 0.6, 0.5, top);
  for (const [x, z] of [[-6, -13], [13, -4], [15, -4]]) exhaustFan(f, plant, x!, top, z!, 0.45);
  for (let i = 0; i < 5; i++) stack(f, plant, -5 + i * 0.8, top, -16, 0.07, 0.8);
  hatch(f, plant, 14.5, top, -16);
  return a.build("examiner");
}

/* ---------- Main street ---------- */
export function shop(variant: 0 | 1 | 2 | 3) {
  const a = new Assembly();
  const f = new Frame(a);
  const spec = [
    { w: 7.4, storeys: 2, name: "BAKERY", brick: "#ffd6c4", paint: "#2f4a40", bays: 3 },
    { w: 9, storeys: 3, name: "HARDWARE", brick: "#e8c0b0", paint: "#7a2c26", bays: 3 },
    { w: 10.4, storeys: 2, name: "BOOKS", brick: "#ffe6bc", paint: "#23384f", bays: 4 },
    { w: 12, storeys: 3, name: "PHARMACY", brick: "#c9a79a", paint: "#232626", bays: 5 },
  ][variant]!;
  const brick = stuff.brick(spec.brick);
  const stone = stuff.concrete("#dcd6c8");
  const paint = stuff.paint(spec.paint);
  const cream = stuff.paint("#ece4cf");
  const metal = stuff.galvanized("#e8e8e8");
  const dark = stuff.flat("#191a1c", 0.45, 0.6);
  const roofing = stuff.asphalt("#c9c6c0");
  const plant: Plant = { case: cream, dark, metal };
  const w = spec.w;
  const [ground, st, depth] = [4.3, 3.3, 15];
  const floor = 0.12;
  const top = ground + (spec.storeys - 1) * st + 0.55;
  const s = sides(f, -w / 2, w / 2, -depth, 0);
  const front = s.front;
  f.box(stone, -w / 2 + 0.01, w / 2 - 0.01, -0.06, floor, -depth + 0.01, -1.3);

  /* Storefront: end piers, a recessed entrance between two display windows, transom and sign band. */
  const inner = w / 2 - 0.42;
  for (const k of [-1, 1]) {
    const [p, q] = [Math.min(k * inner, (k * w) / 2), Math.max(k * inner, (k * w) / 2)];
    front.box(brick, p, q, 0.5, 3.75, -0.35, 0.05).box(stone, p, q + 0, -0.05, 0.5, -0.36, 0.08, 0.012).box(stone, p - 0.03, q + 0.03, 3.38, 3.52, -0.3, 0.09);
  }
  const door = 0.72;
  const recess = 1.15;
  // Kick plate, glass and transom each side; `g` is the frame of the run of glass.
  const display = (g: Frame, long: number, bays: number) => {
    g.box(paint, -long / 2, long / 2, floor, floor + 0.55, -0.14, -0.03);
    for (let i = 0; i < bays; i++) g.box(paint, -long / 2 + (long * i) / bays + 0.14, -long / 2 + (long * (i + 1)) / bays - 0.14, floor + 0.1, floor + 0.44, -0.03, -0.012);
    g.box(stone, -long / 2, long / 2, floor + 0.55, floor + 0.61, -0.14, 0.01);
    curtain(g, { x: 0, y: floor + 0.61, w: long, h: 2.3, bays, trim: paint, floor, glass: "shop", set: 0.09, member: 0.06, roomBays: bays });
  };
  const side = inner - door - 0.3;
  for (const k of [-1, 1]) {
    display(front.sub(k * (inner - side / 2)), side, Math.max(1, Math.round(side / 1.35)));
    // The splayed return into the recess.
    const [from, to]: [P2, P2] = [[k * (door + 0.3), 0], [k * door, -recess]];
    const [p, q] = k < 0 ? [from, to] : [to, from];
    const long = Math.hypot(q[0] - p[0], q[1] - p[1]);
    display(front.sub((p[0] + q[0]) / 2, 0, (p[1] + q[1]) / 2, Math.atan2(p[1] - q[1], q[0] - p[0])), long, 1);
    front.box(paint, k * (door + 0.3) - 0.06, k * (door + 0.3) + 0.06, floor, 3.02, -0.12, 0.02);
  }
  const back = front.sub(0, 0, -recess);
  panelDoor(back, { x: 0, y: floor, w: 0.91, h: 2.15, door: paint, trim: cream, metal: stuff.chrome(), glass: "shop", set: 0.02, casing: 0.08 });
  for (const k of [-1, 1]) back.box(paint, Math.min(k * 0.56, k * door), Math.max(k * 0.56, k * door), floor, 2.4, -0.08, 0);
  curtain(back, { x: 0, y: 2.4, w: door * 2, h: 0.62, bays: 2, trim: paint, floor, glass: "shop", set: 0.04 });
  f.tris(stuff.tile("#d8d0c0"), [[[-door - 0.3, floor + 0.004, 0.02], [door + 0.3, floor + 0.004, 0.02], [door, floor + 0.004, -recess]], [[-door - 0.3, floor + 0.004, 0.02], [door, floor + 0.004, -recess], [-door, floor + 0.004, -recess]]], [0, 1, 0]);
  front.box(stone, -door - 0.3, door + 0.3, -0.05, floor, -recess - 0.1, 0.06);
  front.box(cream, -door - 0.3, door + 0.3, 3.02, 3.06, -recess, 0).box(stuff.lamp("#ffe2b0", 2.5), -0.12, 0.12, 3.005, 3.02, -0.7, -0.46);
  // Transom lights over the whole front.
  curtain(front, { x: 0, y: 3.02, w: inner * 2, h: 0.5, bays: Math.round(inner * 2 / 0.75), trim: paint, floor: 2.4, glass: "shop", set: 0.09, member: 0.05 });
  // Sign band with its mouldings, letters and lamps.
  front.box(paint, -inner - 0.06, inner + 0.06, 3.52, 4.22, -0.2, 0.06);
  front.box(cream, -inner - 0.1, inner + 0.1, 3.52, 3.57, 0, 0.1).box(cream, -inner - 0.14, inner + 0.14, 4.22, 4.3, -0.02, 0.16).box(metal, -inner - 0.16, inner + 0.16, 4.3, 4.32, -0.02, 0.18);
  letters(front.sub(0, 0, 0.06), cream, spec.name, 0, 3.68, Math.min(0.4, (inner * 2) / spec.name.length / 1.1), 0.035);
  for (const x of [-w * 0.27, w * 0.27]) {
    front.bar(dark, [x, 4.45, 0.02], [x, 4.56, 0.42], 0.025, 0.025).box(dark, x - 0.14, x + 0.14, 4.48, 4.58, 0.36, 0.52, 0.02);
    front.box(stuff.lamp("#ffe2b0", 2), x - 0.09, x + 0.09, 4.47, 4.48, 0.39, 0.49);
  }

  /* Upper floors. */
  const open: Opening[] = [];
  const bay = (w - 0.9) / spec.bays;
  const ww = Math.min(1.05, bay - 0.55);
  for (let k = 1; k < spec.storeys; k++)
    for (let i = 0; i < spec.bays; i++) {
      const x = (i - (spec.bays - 1) / 2) * bay;
      const y = ground + (k - 1) * st + 0.85;
      open.push(
        win({ x, y, w: ww, h: 1.85, trim: cream, floor: y - 0.8, casing: 0.045, sill: stone, grid: [variant % 2 ? 2 : 1, 1] }, (g) => {
          if (variant === 1 || variant === 2) {
            lintel(g, stone, x, y + 1.85, ww + 0.28, 0.24, true);
          } else {
            soldiers(g, brick, x - ww / 2 - 0.1, x + ww / 2 + 0.1, y + 1.9, 0.21);
            g.box(stone, x - ww / 2 - 0.14, x + ww / 2 + 0.14, y + 2.11, y + 2.17, -0.01, 0.06);
          }
        }),
      );
    }
  facade(front, brick, rect(-w / 2, 3.75, w / 2, top), open, 0.16);
  // Pilasters and corbelled cornice.
  for (const x of [-w / 2, w / 2 - 0.3]) front.box(brick, x, x + 0.3, 4.32, top - 0.02, -0.02, 0.045);
  cornice(front, brick, stone, -w / 2, w / 2, top);
  const pTop = top + 0.41;
  front.box(brick, -w / 2, w / 2, top, pTop + 0.62, -0.3, -0.005).box(stone, -w / 2, w / 2, pTop + 0.62, pTop + 0.72, -0.34, 0.06);
  if (variant === 2 || variant === 3) front.box(brick, -1.3, 1.3, pTop + 0.72, pTop + 1.2, -0.3, -0.005).box(stone, -1.38, 1.38, pTop + 1.2, pTop + 1.3, -0.34, 0.05);
  if (variant === 0 || variant === 3) for (const x of [-w / 2, w / 2 - 0.42]) front.box(brick, x, x + 0.42, pTop + 0.72, pTop + 0.95, -0.34, 0.03).box(stone, x, x + 0.42, pTop + 0.95, pTop + 1.03, -0.36, 0.05);

  /* Party walls, rear and roof. */
  const roofY = top - 0.15;
  for (const g of [s.left, s.right]) facade(g, brick, rect(-depth / 2, -0.04, depth / 2, roofY + 0.75), []);
  // The inner faces and copings of the party walls.
  for (const k of [-1, 1]) {
    const x = (k * w) / 2;
    f.box(brick, Math.min(x - k * 0.003, x - k * 0.3), Math.max(x - k * 0.003, x - k * 0.3), roofY, roofY + 0.75, -depth, -0.3);
    f.box(stone, Math.min(x, x - k * 0.34), Math.max(x, x - k * 0.34), roofY + 0.75, roofY + 0.84, -depth - 0.04, -0.3);
  }
  const rear: Opening[] = [opening(-w / 2 + 1.3, floor, 1.0, 2.2, (g) => steelDoor(g, { x: -w / 2 + 1.3, y: floor, door: paint, trim: dark, metal }))];
  const small = (x: number, y: number) => win({ x, y, w: 0.85, h: 1.35, trim: cream, floor: y - 0.9, casing: 0.04, sill: stone }, (g) => soldiers(g, brick, x - 0.52, x + 0.52, y + 1.395, 0.2));
  rear.push(small(w / 2 - 1.5, 1.2));
  for (let k = 1; k < spec.storeys; k++) for (const x of [-w / 4, w / 4]) rear.push(small(x, ground + (k - 1) * st + 0.9));
  facade(s.back, brick, rect(-w / 2, -0.04, w / 2, roofY + 0.45), rear, 0.16);
  s.back.box(stone, -w / 2, w / 2, roofY + 0.45, roofY + 0.54, -0.3, 0.05).box(brick, -w / 2, w / 2, roofY, roofY + 0.45, -0.28, -0.004);
  wallLamp(s.back, dark, -w / 2 + 2.1, 2.3);
  downspout(f, metal, [w / 2 - 0.35, roofY + 0.2, -depth - 0.08], 0.07, [0, 0, -1]);
  deck(f, roofing, planLoop(-w / 2, w / 2, -depth, -0.3), roofY);
  rtu(f, plant, -0.4, roofY, -depth * 0.62, 2.4, 1.5);
  duct(f, metal, [[0.8, roofY + 0.6, -depth * 0.62], [2.0, roofY + 0.6, -depth * 0.62], [2.0, roofY + 0.05, -depth * 0.62]], 0.4, 0.3);
  hatch(f, plant, -w / 4, roofY, -depth * 0.25);
  exhaustFan(f, plant, w / 4, roofY, -depth * 0.32, 0.3);
  stack(f, plant, w / 4, roofY, -depth * 0.84, 0.09, 0.7);
  chimney(f, brick, stone, stuff.brick("#f0b090"), -w / 2 + 0.55, -depth * 0.45, roofY, roofY + 1.7, 0.5, 0.9, 2);
  return a.build(`shop-${variant}`);
}

/* ---------- The church ---------- */
/** A tall window with a round head in a clapboard wall. */
function archedWindow(x: number, y: number, w: number, spring: number, trim: M, floor: number): Opening {
  return {
    hole: arched(x, y, w, spring, 10),
    draw(g) {
      const r = w / 2;
      const room = roomNumber();
      const pn = pane(w, spring + r - y, y - floor, room);
      g.put(glazing("home"), pn.translate(x, (y + spring + r) / 2, -0.1), true);
      for (const s of [-1, 1]) g.box(trim, x + s * r - (s > 0 ? 0.055 : 0), x + s * r + (s < 0 ? 0.055 : 0), y, spring, -0.11, -0.05).box(trim, x + s * (r + 0.09) - 0.09, x + s * (r + 0.09) + 0.09, y, spring, 0, 0.035);
      const arc = (rad: number, i: number, z: number): V3 => [x + rad * Math.cos((i * Math.PI) / 10), spring + rad * Math.sin((i * Math.PI) / 10), z];
      for (let i = 0; i < 10; i++) {
        g.quad(trim, arc(r - 0.06, i, -0.07), arc(r, i, -0.07), arc(r, i + 1, -0.07), arc(r - 0.06, i + 1, -0.07), [0, 0, 1]);
        g.quad(trim, arc(r, i, 0.045), arc(r + 0.18, i, 0.045), arc(r + 0.18, i + 1, 0.045), arc(r, i + 1, 0.045), [0, 0, 1]);
        g.quad(trim, arc(r + 0.18, i, 0), arc(r + 0.18, i + 1, 0), arc(r + 0.18, i + 1, 0.045), arc(r + 0.18, i, 0.045), [Math.cos(((i + 0.5) * Math.PI) / 10), Math.sin(((i + 0.5) * Math.PI) / 10), 0]);
        g.quad(trim, arc(r, i, 0), arc(r, i + 1, 0), arc(r, i + 1, 0.045), arc(r, i, 0.045), [-Math.cos(((i + 0.5) * Math.PI) / 10), -Math.sin(((i + 0.5) * Math.PI) / 10), 0]);
      }
      g.box(trim, x - 0.018, x + 0.018, y, spring + r, -0.1, -0.08);
      for (let v = y + 0.42; v <= spring + 0.01; v += (spring - y) / Math.round((spring - y) / 0.42)) g.box(trim, x - r, x + r, v - 0.016, v + 0.016, -0.1, -0.081);
      for (const i of [3, 7]) g.bar(trim, [x, spring, -0.089], arc(r - 0.04, i, -0.089), 0.025, 0.016);
      g.box(trim, x - r, x + r, y, y + 0.06, -0.11, -0.05);
      sill(g, trim, x, y, w + 0.42);
    },
  };
}

export function church() {
  const a = new Assembly();
  const f = new Frame(a);
  const siding = stuff.siding("#f2f1ec");
  const trim = stuff.paint("#f7f5ef");
  const roofTop = stuff.shingle("#73757c");
  const rm: RoofMats = { top: roofTop, under: trim, edge: trim };
  const door = stuff.paint("#3a4a3f");
  const metal = stuff.flat("#23241f", 0.4, 0.8);
  const stone = stuff.rockface("#cfcac0");
  const copper = stuff.paint("#4f5a58");
  const floor = 0.75;
  const eave = floor + 5.0;
  const [w, z1, z0] = [9.6, -0.9, -16];
  const s = sides(f, -w / 2, w / 2, z0, z1);
  f.box(stone, -w / 2 + 0.02, w / 2 - 0.02, -0.05, floor, z0 + 0.02, z1 - 0.02);
  const tall = (x: number) => archedWindow(x, floor + 1.0, 1.15, floor + 3.6, trim, floor);
  const d = z1 - z0;
  for (const g of [s.left, s.right]) {
    facade(g, siding, rect(-d / 2, floor, d / 2, eave), [-5.4, -2.7, 0, 2.7, 5.4].map(tall), 0.14);
    frieze(g, trim, d, eave);
  }
  facade(s.front, siding, rect(-w / 2, floor, w / 2, eave), [tall(-3.2), tall(3.2)], 0.14);
  facade(s.back, siding, rect(-w / 2, floor, w / 2, eave), [tall(-2.6), tall(2.6)], 0.14);
  const pitch = 0.75;
  const r = (w / 2) * pitch;
  for (const g of [s.front, s.back]) {
    facade(g, siding, [[-w / 2, eave], [w / 2, eave], [0, eave + r]], []);
    g.box(trim, -w / 2, w / 2, eave - 0.18, eave + 0.1, 0, 0.09);
    // Corner pilasters with their caps.
    for (const x of [-w / 2 + 0.12, w / 2 - 0.12]) g.box(trim, x - 0.16, x + 0.16, floor, eave - 0.18, 0, 0.055).box(trim, x - 0.21, x + 0.21, eave - 0.32, eave - 0.18, 0, 0.08).box(trim, x - 0.2, x + 0.2, floor, floor + 0.22, 0, 0.075);
    skirting(g, trim, w, floor);
  }
  for (const g of [s.left, s.right]) {
    for (const x of [-d / 2 + 0.12, d / 2 - 0.12]) g.box(trim, x - 0.15, x + 0.15, floor, eave - 0.22, 0, 0.05);
    skirting(g, trim, d, floor);
  }
  vent(s.back, trim, metal, 0, eave + 1.4, 0.7, 0.7);
  gableRoof(f, rm, { x0: -w / 2, x1: w / 2, z0, z1, eave, pitch, over: 0.45, rake: 0.3 }, "z");
  for (const k of [-1, 1]) {
    const x = k * (w / 2 + 0.45);
    const y = eave + 0.18 - 0.45 * pitch - 0.015;
    gutter(f, trim, [x, y, z0 - 0.2], [x, y, z1 + 0.2], [k, 0, 0]);
    downspout(f, trim, [x + k * 0.06, y - 0.09, z0 + 0.4], 0.47, [k, 0, 0]);
  }

  /* Tower: entrance, clock stage, belfry and spire. */
  const tw = 3.6;
  const t = sides(f, -tw / 2, tw / 2, -3.4, 0);
  const tTop = eave + r + 1.4;
  f.box(stone, -tw / 2 + 0.02, tw / 2 - 0.02, -0.05, floor, -3.38, -0.02);
  const entry = opening(0, floor, 1.9, 2.6, (g) => {
    for (const k of [-1, 1]) panelDoor(g, { x: k * 0.475, y: floor, w: 0.95, h: 2.6, door, trim, metal, casing: 0, set: 0.09 });
    g.box(door, -0.028, 0.028, floor + 0.02, floor + 2.6, -0.09, -0.066);
    g.box(trim, -1.18, -0.95, floor, floor + 2.75, 0, 0.09).box(trim, 0.95, 1.18, floor, floor + 2.75, 0, 0.09).box(trim, -1.3, 1.3, floor + 2.6, floor + 2.95, -0.02, 0.11).box(trim, -1.4, 1.4, floor + 2.95, floor + 3.03, 0, 0.2);
    g.sub(0, 0, 0.08).poly(trim, [[-1.3, floor + 3.03], [1.3, floor + 3.03], [0, floor + 3.6]]);
    for (const k of [-1, 1]) g.bar(trim, [k * 1.42, floor + 3.03, 0.12], [0, floor + 3.66, 0.12], 0.14, 0.09);
  });
  facade(t.front, siding, rect(-tw / 2, floor, tw / 2, tTop), [entry, archedWindow(0, eave - 0.4, 1.0, eave + 1.2, trim, eave - 1)], 0.16);
  facade(t.left, siding, rect(-1.7, floor, 1.7, tTop), [archedWindow(0.2, floor + 1.2, 0.8, floor + 3.2, trim, floor)], 0.14);
  facade(t.right, siding, rect(-1.7, floor, 1.7, tTop), [archedWindow(-0.2, floor + 1.2, 0.8, floor + 3.2, trim, floor)], 0.14);
  facade(t.back, siding, rect(-tw / 2, eave, tw / 2, tTop), []);
  for (const g of [t.front, t.back, t.left, t.right]) {
    const wide = g === t.front || g === t.back ? tw : 3.4;
    for (const x of [-wide / 2 + 0.1, wide / 2 - 0.1]) g.box(trim, x - 0.13, x + 0.13, g === t.back ? eave : floor, tTop, 0, 0.05);
    g.box(trim, -wide / 2 - 0.1, wide / 2 + 0.1, tTop - 0.3, tTop, -0.02, 0.09).box(trim, -wide / 2 - 0.25, wide / 2 + 0.25, tTop, tTop + 0.14, -0.02, 0.25);
    // A clock on three sides; the nave's roof comes up the fourth.
    if (g === t.back) continue;
    const cy = tTop - 1.0;
    const disc = turned([[0.62, 0], [0.62, 0.05], [0.56, 0.08], [0.5, 0.05], [0, 0.05]], 28);
    g.put(trim, disc.rotateX(Math.PI / 2).translate(0, cy, 0));
    for (let i = 0; i < 12; i++) {
      const q = (i * Math.PI) / 6;
      g.bar(metal, [0.37 * Math.sin(q), cy + 0.37 * Math.cos(q), 0.058], [0.46 * Math.sin(q), cy + 0.46 * Math.cos(q), 0.058], 0.035, 0.012);
    }
    g.bar(metal, [0, cy, 0.068], [-0.22, cy + 0.13, 0.068], 0.045, 0.012).bar(metal, [0, cy, 0.08], [0.2, cy + 0.34, 0.08], 0.03, 0.012);
  }
  deck(f, rm.top, planLoop(-tw / 2 - 0.2, tw / 2 + 0.2, -3.6, 0.2), tTop + 0.145);
  // Belfry: an arched, louvred opening on each face.
  const [bw, by, bh, bz] = [2.6, tTop + 0.14, 2.9, -1.7];
  const b = sides(f, -bw / 2, bw / 2, bz - bw / 2, bz + bw / 2);
  for (const g of [b.front, b.back, b.left, b.right]) {
    wall(g, siding, rect(-bw / 2, by, bw / 2, by + bh), [arched(0, by + 0.45, 1.2, by + 1.85, 10)], 0.2, trim);
    g.box(metal, -0.6, 0.6, by + 0.45, by + 2.45, -0.21, -0.19);
    for (let v = by + 0.5; v < by + 2.25; v += 0.17) {
      const half = v < by + 1.8 ? 0.6 : Math.sqrt(Math.max(0, 0.36 - (v + 0.1 - by - 1.85) ** 2));
      if (half > 0.1) g.quad(copper, [-half, v + 0.14, -0.17], [half, v + 0.14, -0.17], [half, v, -0.03], [-half, v, -0.03], [0, 0.7, 1]);
    }
    for (let i = 0; i < 10; i++) {
      const at = (rad: number, k: number): V3 => [rad * Math.cos((k * Math.PI) / 10), by + 1.85 + rad * Math.sin((k * Math.PI) / 10), 0.04];
      g.quad(trim, at(0.6, i), at(0.74, i), at(0.74, i + 1), at(0.6, i + 1), [0, 0, 1]);
    }
    for (const x of [-0.67, 0.67]) g.box(trim, x - 0.07, x + 0.07, by + 0.45, by + 1.85, 0, 0.04);
    g.box(trim, -0.8, 0.8, by + 0.36, by + 0.45, -0.02, 0.1);
    for (const x of [-bw / 2 + 0.14, bw / 2 - 0.14]) g.box(trim, x - 0.15, x + 0.15, by, by + bh, 0, 0.06);
    g.box(trim, -bw / 2 - 0.08, bw / 2 + 0.08, by + bh - 0.28, by + bh, -0.02, 0.1).box(trim, -bw / 2 - 0.24, bw / 2 + 0.24, by + bh, by + bh + 0.13, -0.02, 0.24);
  }
  deck(f, rm.top, planLoop(-bw / 2 - 0.2, bw / 2 + 0.2, bz - bw / 2 - 0.2, bz + bw / 2 + 0.2), by + bh + 0.135);
  // Corner urns, octagonal drum and spire.
  for (const x of [-1.3, 1.3]) for (const z of [bz - 1.3, bz + 1.3]) f.put(trim, turned([[0.12, 0], [0.07, 0.1], [0.16, 0.3], [0.05, 0.45], [0, 0.6]], 8).translate(x, by + bh + 0.13, z));
  const sy = by + bh + 0.13;
  const eight = (profile: [number, number][], mat: M) => f.put(mat, turned(profile, 8).rotateY(Math.PI / 8).translate(0, sy, bz));
  eight([[1.1, 0], [1.1, 1.0], [1.3, 1.05], [1.3, 1.18], [1.0, 1.22]], trim);
  eight([[1.05, 1.2], [0.8, 2.0], [0.06, 7.2], [0, 7.2]], roofTop);
  f.put(metal, turned([[0.03, 7.1], [0.03, 7.6], [0.16, 7.75], [0.03, 7.9], [0.02, 8.4], [0, 8.4]], 8).translate(0, sy, bz));
  f.box(metal, -0.32, 0.32, sy + 8.12, sy + 8.17, bz - 0.012, bz + 0.012);
  // Steps and rails.
  f.box(stone, -1.8, 1.8, -0.04, floor, 0, 1.2);
  const run = steps(f, stone, stone, 0, 1.2, floor, 3);
  for (const x of [-1.45, 0, 1.45]) handrail(f, metal, [[x, floor, 1.2], [x, 0, 1.2 + run + 0.29]], 0.9);
  for (const x of [-1.45, 1.45]) wallLamp(t.front, metal, x, floor + 1.9);
  return a.build("church");
}
