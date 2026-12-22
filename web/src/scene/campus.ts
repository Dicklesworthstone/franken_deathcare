/**
 * The company's own buildings: the funeral home and care centre, the crematory and the garage.
 * Metres; the origin is on the ground under the middle of the front wall line, the front faces +z.
 * Everything above the wall heads is in a group of its own under `roofs`, so it can be lifted off.
 */
import * as THREE from "three";
import {
  armchair, bookshelf, controlDesk, counter, curtainPair, cyl, desk, deskLamp, eyewash, filingCabinet, firstAidBox, flowers,
  furnishingKit, gloveDispensers, hoseReel, keyboard, monitorArm, mouse, mug, openDoor, phone, picture, plant, printer, roundTable,
  screen, scrubSink, sideChair, supplyCart, tableLamp, taskChair, tissueBox, toolWall, transportCot, tube, tyreRack, wallCabinets,
  wallClock, wheel, workbench, workTable, type Kit,
} from "./furnishings";
import { glazing, pane, type RoomKind } from "./glass";
import {
  bollard, column, deck, duct, exhaustFan, Frame, gutter, downspout, hatch, hipRoof, louvres, panelDoor, parapet, rect, roof,
  rtu, sectionalDoor, sides, stack, steelDoor, wall, type M, type Plant, type RoofMats,
} from "./joinery";
import { Assembly, turned, type V3 } from "./kit";
import { stuff } from "./stuff";

export type Anchors = { lights: V3[] } & { [name: string]: V3 | V3[] };

/** Height of the finished floors above the ground. */
export const FLOOR = 0.1;

/* ---------- Walls ---------- */
interface Hole {
  x: number;
  y: number;
  w: number;
  h: number;
}
const holeRect = (h: Hole) => rect(h.x - h.w / 2, h.y, h.x + h.w / 2, h.y + h.h);
interface WallSpec {
  x0: number;
  x1: number;
  y1: number;
  /** Thickness. */
  t: number;
  /** How far the inner face stops short of each end, for a mitred corner. */
  in0?: number;
  in1?: number;
  out: M;
  inner: M;
  cap: M;
  holes?: Hole[];
  /** A lining of another material on the inner face, up to a height. */
  dado?: { mat: M; y: number };
}
/** A wall of real thickness in a facade frame: both faces, the sides of its openings and a closed head. */
function shellWall(f: Frame, s: WallSpec) {
  const [a, b] = [s.x0 + (s.in0 ?? 0), s.x1 - (s.in1 ?? 0)];
  const holes = s.holes ?? [];
  // The openings are brick as far in as their frames, and plastered from there to the room.
  const depth = Math.min(s.t, 0.1);
  wall(f, s.out, rect(s.x0, 0, s.x1, s.y1), holes.map(holeRect), depth);
  for (const h of holes) {
    const [x0, x1, y0, y1] = [h.x - h.w / 2, h.x + h.w / 2, Math.max(h.y, 0.002), h.y + h.h];
    for (const [p, q, n] of [[[x0, y0], [x0, y1], [1, 0]], [[x1, y0], [x1, y1], [-1, 0]], [[x0, y1], [x1, y1], [0, -1]], [[x0, y0], [x1, y0], [0, 1]]] as const)
      f.quad(s.inner, [p[0], p[1], -depth], [q[0], q[1], -depth], [q[0], q[1], -s.t], [p[0], p[1], -s.t], [n[0], n[1], 0]);
  }
  f.poly(s.inner, rect(a, 0, b, s.y1), holes.map((h) => holeRect(h).map(([x, y]) => [x, Math.max(y, 0.002)])), -s.t, true);
  f.quad(s.cap, [s.x0, s.y1, 0], [s.x1, s.y1, 0], [b, s.y1, -s.t], [a, s.y1, -s.t], [0, 1, 0]);
  if (s.dado) lining(f, s.dado.mat, a, b, s.dado.y, -s.t - 0.004, holes);
}
/** A facing 4 mm proud of an inner face, cut round its openings. */
function lining(f: Frame, mat: M, a: number, b: number, top: number, z: number, holes: Hole[]) {
  const through = holes.filter((h) => h.y + h.h >= top).sort((p, q) => p.x - q.x);
  const within = holes.filter((h) => h.y + h.h < top && h.y < top);
  let from = a;
  for (const h of [...through, undefined]) {
    const to = h ? h.x - h.w / 2 : b;
    if (to - from > 0.01) f.poly(mat, rect(from, FLOOR, to, top), within.filter((w) => w.x > from && w.x < to).map(holeRect), z, true);
    if (h) {
      from = h.x + h.w / 2;
      // The wall under a high window still wants its tiles.
      if (h.y > FLOOR + 0.02) f.poly(mat, rect(h.x - h.w / 2, FLOOR, from, Math.min(h.y, top)), [], z, true);
    }
  }
}
/** A partition along x or z from `a` to `b` at `c`, `t` thick, with doorways, its head closed. */
function partition(f: Frame, mat: M, cap: M, axis: "x" | "z", c: number, a: number, b: number, t: number, top: number, doors: [at: number, width: number, height: number][] = []) {
  const run = (p: number, q: number, y0: number, y1: number) => {
    if (axis === "x") f.box(mat, p, q, y0, y1, c - t / 2, c + t / 2);
    else f.box(mat, c - t / 2, c + t / 2, y0, y1, p, q);
  };
  let from = a;
  for (const [at, width, height] of [...doors].sort((p, q) => p[0] - q[0])) {
    run(from, at - width / 2, 0, top - 0.002);
    run(at - width / 2, at + width / 2, FLOOR + height, top - 0.002);
    from = at + width / 2;
  }
  run(from, b, 0, top - 0.002);
  const [u0, u1, v0, v1] = axis === "x" ? [a, b, c - t / 2, c + t / 2] : [c - t / 2, c + t / 2, a, b];
  f.quad(cap, [u0, top, v0], [u1, top, v0], [u1, top, v1], [u0, top, v1], [0, 1, 0]);
}
/** A level quad facing up or down. */
const level = (f: Frame, mat: M, x0: number, x1: number, y: number, z0: number, z1: number, up = true) =>
  f.quad(mat, [x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1], [0, up ? 1 : -1, 0]);

/* ---------- Openings ---------- */
interface Trim {
  frame: M;
  stone: M;
}
/**
 * A tall window in an opening: stone sill and lintel, an aluminium frame with a mullion and a
 * transom, and glass. `see` leaves clear glass, for rooms that are really there.
 */
function tallWindow(f: Frame, m: Trim, h: Hole, see: M | RoomKind, dressed = true) {
  const [a, b, y0, y1] = [h.x - h.w / 2, h.x + h.w / 2, h.y, h.y + h.h];
  const [z0, z1] = [-0.11, -0.05];
  f.box(m.frame, a, a + 0.06, y0, y1, z0, z1).box(m.frame, b - 0.06, b, y0, y1, z0, z1);
  f.box(m.frame, a + 0.06, b - 0.06, y0, y0 + 0.07, z0, z1).box(m.frame, a + 0.06, b - 0.06, y1 - 0.06, y1, z0, z1);
  const rail = y0 + h.h * 0.72;
  f.box(m.frame, a + 0.06, b - 0.06, rail - 0.025, rail + 0.025, z0, z1).box(m.frame, h.x - 0.022, h.x + 0.022, y0 + 0.07, y1 - 0.06, z0, z1);
  if (typeof see === "string") {
    const g = pane(h.w - 0.12, h.h - 0.13, Math.max(0.05, y0 - FLOOR));
    g.translate(h.x, (y0 + y1) / 2, -0.085);
    f.put(glazing(see), g, true);
  } else f.face(see, a + 0.06, b - 0.06, y0 + 0.07, y1 - 0.06, -0.085);
  if (!dressed) return;
  f.box(m.stone, a - 0.08, b + 0.08, y0 - 0.1, y0 + 0.004, -0.06, 0.075);
  f.box(m.stone, a - 0.1, b + 0.1, y1, y1 + 0.2, -0.04, 0.03);
  f.box(m.stone, h.x - 0.1, h.x + 0.1, y1 - 0.004, y1 + 0.25, -0.02, 0.055);
}
/** A band of stone across a facade, broken at the openings it would cross. */
function band(f: Frame, mat: M, a: number, b: number, y0: number, y1: number, proud: number, holes: Hole[] = []) {
  let from = a;
  const cut = holes.filter((h) => h.y < y1 && h.y + h.h > y0).sort((p, q) => p.x - q.x);
  for (const h of cut) {
    f.box(mat, from, h.x - h.w / 2, y0, y1, -0.02, proud);
    from = h.x + h.w / 2;
  }
  f.box(mat, from, b, y0, y1, -0.02, proud);
}
/** An outside lantern. */
function lantern(f: Frame, m: { metal: M; lamp: M }, x: number, y: number) {
  f.box(m.metal, x - 0.06, x + 0.06, y - 0.14, y + 0.14, 0, 0.03).box(m.metal, x - 0.02, x + 0.02, y + 0.09, y + 0.12, 0.03, 0.14);
  f.box(m.lamp, x - 0.06, x + 0.06, y - 0.11, y + 0.09, 0.08, 0.2);
  f.box(m.metal, x - 0.09, x + 0.09, y + 0.09, y + 0.13, 0.05, 0.23).box(m.metal, x - 0.07, x + 0.07, y - 0.135, y - 0.11, 0.07, 0.21);
}
/** A recessed ceiling panel, its face just under a ceiling at `y`. */
function troffer(f: Frame, frame: M, lamp: M, x: number, y: number, z: number, w = 0.6, d = 1.2) {
  level(f, frame, x - w / 2 - 0.03, x + w / 2 + 0.03, y - 0.008, z - d / 2 - 0.03, z + d / 2 + 0.03, false);
  level(f, lamp, x - w / 2, x + w / 2, y - 0.012, z - d / 2, z + d / 2, false);
}

/* ================= The funeral home and care centre ================= */
export function careCenter() {
  const main = new Assembly();
  const front = new Assembly();
  const care = new Assembly();
  const f = new Frame(main);
  const g = new Frame(care);
  const k = furnishingKit();
  const brick = stuff.brick("#f4cdb8");
  const stone = stuff.concrete("#e6decb");
  const slate = stuff.shingle("#aeb4bc");
  const paint = stuff.paint("#ded5c4");
  const carpet = stuff.concrete("#a39482");
  const tile = stuff.tile("#aeb6b6");
  const wallTile = stuff.tile("#ffffff");
  const asphalt = stuff.asphalt("#9fa0a0");
  const clear = stuff.clear();
  const trim: Trim = { frame: k.dark, stone };
  const lamps: V3[] = [];
  const lampAt = (x: number, y: number, z: number) => void lamps.push([x, y, z]);
  const H = FLOOR + 3.4;

  /* Outside walls of the public part. */
  const win = (x: number, y = 0.65, h = 2.25, w = 1.2): Hole => ({ x, y, w, h });
  const doorway: Hole = { x: -15.5, y: FLOOR, w: 2.1, h: 2.85 };
  const modelled = [-9.5, -6.5, -2.7, -0.3];
  const frontHoles = [win(-18.5), doorway, win(-12.5), ...modelled.map((x) => win(x)), win(2.5), win(4.5)];
  shellWall(f, { x0: -20, x1: 6, y1: H, t: 0.3, in0: 0.3, out: brick, inner: paint, cap: k.dark, holes: frontHoles });
  for (const h of frontHoles) if (h !== doorway) tallWindow(f, trim, h, modelled.includes(h.x) ? clear : "home");
  band(f, stone, -20.04, 6, 0, 0.52, 0.045, [doorway]);
  band(f, stone, -20.05, 6, 3.18, H - 0.004, 0.06);

  const rear = [-22, -18.4, -14.8, -11.2, -4, -0.4].map((x) => win(x + 8.4, 0.95, 1.8));
  const back = f.sub(-7, 0, -15, Math.PI);
  const backHoles = rear.map((h) => ({ ...h, x: h.x + 3 }));
  shellWall(back, { x0: -13, x1: 13, y1: H, t: 0.3, in1: 0.3, out: brick, inner: paint, cap: k.dark, holes: backHoles });
  for (const h of backHoles) tallWindow(back, trim, h, "home");
  band(back, stone, -13, 13.04, 0, 0.52, 0.045);
  band(back, stone, -13, 13.05, 3.18, H - 0.004, 0.06);

  const west = f.sub(-20, 0, -7.5, -Math.PI / 2);
  const westHoles = [win(-4.6, 0.95, 1.8), win(-1.2, 0.95, 1.8), win(3.6, 0.95, 1.8)];
  shellWall(west, { x0: -7.5, x1: 7.5, y1: H, t: 0.3, in0: 0.3, in1: 0.3, out: brick, inner: paint, cap: k.dark, holes: westHoles });
  for (const h of westHoles) tallWindow(west, trim, h, "home");
  band(west, stone, -7.5, 7.5, 0, 0.52, 0.045);
  band(west, stone, -7.5, 7.5, 3.18, H - 0.004, 0.06);

  /* The entrance: two leaves under a transom. */
  const stain = stuff.timber("#d9bfa4");
  for (const [x, dir] of [[-16.01, 1], [-14.99, -1]] as const) {
    panelDoor(f, { x, y: FLOOR, w: 0.98, h: 2.2, door: stain, trim: k.white, metal: k.chrome, casing: 0, set: 0.14 });
    const [p, q] = [x + dir * 0.33, x + dir * 0.36].sort((a, b) => a - b) as [number, number];
    f.box(k.chrome, p, q, 0.9, 1.45, -0.075, -0.045);
    for (const y of [0.96, 1.36]) f.box(k.chrome, p + 0.006, q - 0.006, y, y + 0.018, -0.14, -0.075);
  }
  tallWindow(f, trim, { x: -15.5, y: FLOOR + 2.235, w: 2.1, h: 0.615 }, "office", false);
  f.box(stone, -16.75, -16.55, 0, 3.0, -0.02, 0.09).box(stone, -14.45, -14.25, 0, 3.0, -0.02, 0.09);
  f.box(stone, -16.85, -14.15, 2.95, 3.18, -0.02, 0.12);
  for (const x of [-17.15, -13.85]) {
    lantern(f, { metal: k.dark, lamp: k.lamp }, x, 2.2);
    lampAt(x, 2.2, 0.25);
    const at = f.sub(x, 0, 0.45);
    at.box(stone, -0.24, 0.24, 0, 0.42, -0.24, 0.24, 0.02);
    for (let i = 0; i < 3; i++) plant(at, k, 0, 0.14 + i * 0.001, 0, 0.75 - i * 0.14);
  }

  /* Porte-cochere piers and the paving under them. */
  f.box(stone, -22.5, -8.5, -0.05, 0.02, 0, 8.2);
  for (const x of [-18.8, -12.2]) {
    f.box(brick, x - 0.3, x + 0.3, 0, 1.1, 5.3, 5.9);
    f.box(stone, x - 0.36, x + 0.36, 0, 0.18, 5.24, 5.96, 0.02).box(stone, x - 0.36, x + 0.36, 1.1, 1.22, 5.24, 5.96, 0.02);
    column(f, k.white, x, 5.6, 1.22, H, 0.17, 16);
  }

  /* Floors, and the partitions between the rooms. */
  f.box(stone, -19.9, 5.9, -0.05, FLOOR - 0.006, -14.9, -0.1);
  level(f, stuff.wood("#c9a68a"), -19.7, 6, FLOOR, -14.7, -0.3);
  level(f, carpet, -11, -5, FLOOR + 0.004, -5.3, -0.3);
  const wallBetween = (axis: "x" | "z", c: number, a: number, b: number, doors: [number, number, number][] = []) => partition(f, paint, k.dark, axis, c, a, b, 0.12, H, doors);
  for (const x of [-11.06, -4.94, -4.06, 1.06]) wallBetween("z", x, -5.3, -0.3);
  wallBetween("x", -5.36, -11.12, 1.12, [[-5.75, 1, 2.1], [0.3, 1, 2.1]]);
  wallBetween("x", -7.06, -19.7, 6, [[-14, 1.8, 2.3], [-2, 1.8, 2.3]]);
  for (const [x, turn] of [[-6.15, 1.9], [-0.1, 1.9]] as const) {
    // Room doors, standing open into the corridor.
    const leaf = f.sub(x - 0.0, 0, -5.45, turn);
    leaf.box(stain, 0, 0.94, FLOOR + 0.01, FLOOR + 2.06, -0.02, 0.02, 0.004);
    leaf.box(k.chrome, 0.8, 0.9, FLOOR + 1, FLOOR + 1.03, 0.04, 0.06).box(k.chrome, 0.87, 0.9, FLOOR + 1, FLOOR + 1.03, 0.02, 0.04);
  }

  office(f, k);
  const screens = ([-0.36, 0.36] as const).map((x, i) => {
    const turn = -Math.sign(x) * 0.16;
    const mesh = screen(`screen${i}`);
    mesh.position.set(-1.5 + x + Math.sin(turn) * 0.012, FLOOR + 1.05, -2.7 + Math.cos(turn) * 0.012);
    mesh.rotation.y = turn;
    return mesh;
  });
  arrangement(f, k, stain);
  for (const x of modelled) curtainPair(f.sub(x, 0, -0.3, Math.PI), k.fabric, k.chrome, 0, 1.2, FLOOR + 0.03, 3.05, 0.1);
  // Skirting and picture rails in the two furnished rooms.
  for (const [a, b] of [[-11, -5], [-4, 1]] as const) {
    for (const [y0, y1, d] of [[FLOOR, FLOOR + 0.1, 0.018], [FLOOR + 2.95, FLOOR + 2.99, 0.03]] as const) {
      f.box(k.white, a, a + d, y0, y1, -5.3, -0.3).box(k.white, b - d, b, y0, y1, -5.3, -0.3);
      if (y0 > 1) f.box(k.white, a + d, b - d, y0, y1, -5.3, -5.3 + d);
    }
  }

  /* The room for visitation behind the corridor. */
  for (let row = 0; row < 4; row++)
    for (const x of [-12.2, -11.5, -10.8, -10.1, -7.9, -7.2, -6.5, -5.8]) sideChair(f.sub(x, FLOOR, -8.4 - row * 1.15, Math.PI), k);
  for (const x of [-10.9, -7.1]) {
    f.box(k.wood, x - 0.2, x + 0.2, FLOOR, FLOOR + 0.85, -13.9, -13.5, 0.01);
    flowers(f, k, x, FLOOR + 0.85, -13.7, 1.3);
  }
  for (const x of [-18, -16.4]) armchair(f.sub(x, FLOOR, -6.2, x < -17 ? 0.5 : -0.5), k);
  for (const x of [-18.9, -10.5, 4.8]) plant(f, k, x, FLOOR, -1, 1.2);
  // A family lounge beside the office, a table in the entrance hall and seats along the walls.
  for (const [x, turn] of [[2.4, 1.2], [4.6, -1.2]] as const) armchair(f.sub(x, FLOOR, -3.1, turn), k);
  const low = f.sub(3.5, FLOOR, -3.6);
  roundTable(low, k, 0.45);
  flowers(low, k, 0, 0.75, 0, 0.8);
  bookshelf(f.sub(3.5, FLOOR, -5.3), k, 1.4, 1.5, 23);
  const hall = f.sub(-13.2, FLOOR, -3.8);
  roundTable(hall, k, 0.55);
  flowers(hall, k, 0, 0.75, 0, 1.4);
  for (const x of [-17.5, -2.5, 2.5]) for (const s of [-0.75, 0.75]) armchair(f.sub(x + s, FLOOR, -13.6, -s * 0.5), k);
  for (const x of [-17.5, -2.5, 2.5]) tableLamp(f.sub(x, FLOOR, -13.9), k, 0, 0.6, 0);
  for (const x of [-17.5, -2.5, 2.5]) f.box(k.wood, x - 0.25, x + 0.25, FLOOR, FLOOR + 0.6, -14.15, -13.65, 0.012);

  /* ---------- Care wing ---------- */
  const doors = [10, 16];
  const bay = doors.map((x): Hole => ({ x, y: FLOOR, w: 3, h: 3 }));
  shellWall(f, { x0: 6, x1: 20, y1: H, t: 0.3, in0: 0.5, in1: 0.5, out: brick, inner: paint, cap: k.dark, holes: bay });
  // Tiles on the room side of the front wall.
  lining(f, wallTile, 6.5, 19.5, FLOOR + 2.1, -0.304, bay);
  band(f, stone, 6, 20.04, 0, 0.52, 0.045, bay);
  band(f, stone, 6, 20.05, 3.18, H - 0.004, 0.06);
  for (const x of doors) {
    for (const s of [-1, 1]) {
      f.box(k.steel, x + s * 1.5 - 0.04, x + s * 1.5 + 0.04, 0, FLOOR + 3.02, -0.02, 0.055);
      f.box(k.rubber, x + s * 1.66 - 0.07, x + s * 1.66 + 0.07, 0.35, 0.95, 0.045, 0.13, 0.015);
    }
    f.box(k.steel, x - 1.54, x + 1.54, FLOOR + 3, FLOOR + 3.07, -0.02, 0.065);
    openDoor(f, k, { x, y: FLOOR, w: 3, h: 3, wall: 0.3, ceiling: H }, g);
  }
  for (const x of [7.4, 13, 18.6]) {
    lantern(f, { metal: k.dark, lamp: k.lamp }, x, 2.7);
    lampAt(x, 2.7, 0.3);
  }
  // Apron: a gentle fall from the floor level to the drive.
  f.quad(stone, [7.5, FLOOR - 0.004, 0.046], [18.5, FLOOR - 0.004, 0.046], [18.5, 0.012, 3.6], [7.5, 0.012, 3.6], [0, 1, 0]);
  f.tris(stone, [[[7.5, 0, 0.046], [7.5, FLOOR - 0.004, 0.046], [7.5, 0.012, 3.6]]], [-1, 0, 0]);
  f.tris(stone, [[[18.5, 0, 0.046], [18.5, FLOOR - 0.004, 0.046], [18.5, 0.012, 3.6]]], [1, 0, 0]);
  for (const x of [8.0, 12.45, 13.55, 18.0]) bollard(f, k.dark, x, 0.5, 0.95);

  const east = f.sub(20, 0, -7.5, Math.PI / 2);
  // Local x runs from the front toward the back: x = -7.5 - z.
  const exit: Hole = { x: -4.5, y: FLOOR, w: 1.02, h: 2.16 };
  shellWall(east, { x0: -7.5, x1: 7.5, y1: H, t: 0.5, in0: 0.3, in1: 0.3, out: brick, inner: paint, cap: k.dark, holes: [exit] });
  lining(east, wallTile, -7.2, 3.8, FLOOR + 2.1, -0.504, [exit]);
  steelDoor(east, { x: exit.x, y: FLOOR, w: 0.92, h: 2.11, door: k.dark, trim: k.steel, metal: k.chrome, set: 0.1 });
  // The inside of the exit door: frame, push bar and sign.
  const inside = f.sub(19.5, 0, -3, -Math.PI / 2);
  inside.box(k.steel, -0.56, -0.48, FLOOR, FLOOR + 2.24, 0, 0.025).box(k.steel, 0.48, 0.56, FLOOR, FLOOR + 2.24, 0, 0.025).box(k.steel, -0.48, 0.48, FLOOR + 2.16, FLOOR + 2.24, 0, 0.025);
  const leaf = f.sub(20 - 0.146, 0, -3, -Math.PI / 2);
  leaf.box(k.chrome, -0.36, 0.36, FLOOR + 1.0, FLOOR + 1.06, 0.04, 0.07).box(k.chrome, -0.36, -0.3, FLOOR + 0.98, FLOOR + 1.08, 0, 0.04).box(k.chrome, 0.3, 0.36, FLOOR + 0.98, FLOOR + 1.08, 0, 0.04);
  inside.box(k.leaf, -0.18, 0.18, FLOOR + 2.34, FLOOR + 2.5, 0, 0.04).box(k.lamp, -0.11, 0.11, FLOOR + 2.4, FLOOR + 2.44, 0.04, 0.045);
  lantern(east, { metal: k.dark, lamp: k.lamp }, exit.x + 0.95, 2.3);
  lampAt(20.3, 2.3, -7.5 - (exit.x + 0.95));
  band(east, stone, -7.5, 7.5, 0, 0.52, 0.045, [exit]);
  band(east, stone, -7.5, 7.5, 3.18, H - 0.004, 0.06);

  const rearCare = f.sub(13, 0, -15, Math.PI);
  const service: Hole = { x: -4, y: FLOOR, w: 1.02, h: 2.16 };
  shellWall(rearCare, { x0: -7, x1: 7, y1: H, t: 0.3, in0: 0.5, in1: 0.5, out: brick, inner: paint, cap: k.dark, holes: [service] });
  steelDoor(rearCare, { x: service.x, y: FLOOR, w: 0.92, h: 2.11, door: k.dark, trim: k.steel, metal: k.chrome });
  louvres(rearCare, k.steel, k.dark, 1.5, 3.5, 0.8, 2.2, 0.13);
  band(rearCare, stone, -7.04, 7, 0, 0.52, 0.045, [service]);
  band(rearCare, stone, -7.05, 7, 3.18, H - 0.004, 0.06);
  // The wall between the public part and the care wing.
  partition(f, paint, k.dark, "z", 6.25, -14.7, -0.3, 0.5, H);
  lining(f.sub(6.5, 0, -5.8, -Math.PI / 2), wallTile, -5.5, 5.5, FLOOR + 2.1, 0.004, []);

  careRoom(f, k, { tile, wallTile, paint, cap: k.dark });
  // Plant in the rear store: water heaters, a panel and shelving.
  for (const x of [8, 8.9]) {
    cyl(f, k.white, x, FLOOR, FLOOR + 1.6, -13.9, 0.34, 20);
    cyl(f, k.steel, x, FLOOR + 1.6, FLOOR + 2.4, -13.9, 0.05, 8);
  }
  f.box(k.steel, 11, 12.2, FLOOR + 0.6, FLOOR + 2, -11.56 - 0.18, -11.56);
  // The shelves stand clear of the service door at x = 17.
  for (const y of [0.5, 1.1, 1.7]) f.box(k.steel, 12.4, 15.9, FLOOR + y, FLOOR + y + 0.03, -14.7, -14.2);
  for (const x of [12.4, 14.15, 15.87]) f.box(k.dark, x, x + 0.03, FLOOR, FLOOR + 1.75, -14.7, -14.2);

  /* ---------- Public roof ---------- */
  const r = new Frame(front);
  level(r, k.white, -19.7, 6, H - 0.002, -14.7, -0.3, false);
  for (const [x, z] of [[-1.5, -2.8], [-8, -2.8], [-15.5, -2.5], [-15.5, -6.2], [-8, -6.2], [-1.5, -6.2], [4, -3], [-9, -9.5], [-9, -12.5], [-15.5, -11], [1, -11]] as const) {
    troffer(r, k.steel, k.lamp, x, H - 0.002, z, 0.6, 0.6);
    lampAt(x, H - 0.08, z);
  }
  const roofMats: RoofMats = { top: slate, under: k.white, edge: k.white };
  const [a, b, c, d] = [-20.55, 6, -15.55, 0.55];
  const pitch = 0.42;
  const ye = H + 0.2 - 0.55 * pitch;
  const half = (d - c) / 2;
  const yr = ye + half * pitch;
  const r0: V3 = [a + half, yr, (c + d) / 2];
  const r1: V3 = [b - half, yr, (c + d) / 2];
  roof(r, roofMats, [
    [[a, ye, d], [b, ye, d], r1, r0],
    [[b, ye, c], [a, ye, c], r0, r1],
    [[b, ye, d], [b, ye, c], r1],
    [[a, ye, c], [a, ye, d], r0],
  ], 0.2);
  gutter(r, k.dark, [a, ye - 0.015, d], [b, ye - 0.015, d], [0, 0, 1]);
  gutter(r, k.dark, [b, ye - 0.015, c], [a, ye - 0.015, c], [0, 0, -1]);
  gutter(r, k.dark, [a, ye - 0.015, c], [a, ye - 0.015, d], [-1, 0, 0]);
  for (const x of [-19.7, -8, 5.7]) downspout(r, k.dark, [x, ye - 0.11, d + 0.06], 0.57, [0, 0, 1]);
  for (const x of [-19.7, -6, 5.7]) downspout(r, k.dark, [x, ye - 0.11, c - 0.06], 0.57, [0, 0, -1]);
  // Vent pipes through the back slope.
  for (const x of [-12, -7]) stack(r, { case: k.white, dark: k.dark, metal: k.steel }, x, ye + (-12.4 - c) * pitch - 0.05, -12.4, 0.11, 0.9);
  porteRoof(r, roofMats, { x: -15.5, half: 3.9, zFront: 6.35, eave: H + 0.45, pitch, mainEave: ye, mainFront: d }, stone, k);
  lampAt(-15.5, H, 3);
  troffer(r, k.dark, k.lamp, -15.5, H + 0.22, 3, 0.5, 0.5);

  /* ---------- Care roof ---------- */
  level(g, k.white, 6.5, 19.5, H - 0.002, -11.3, -0.3, false);
  level(g, k.white, 6.5, 19.5, H - 0.002, -14.7, -11.5, false);
  // The grid of the suspended ceiling.
  for (let x = 7.1; x < 19.4; x += 0.6) level(g, k.steel, x - 0.012, x + 0.012, H - 0.005, -11.3, -0.3, false);
  for (let z = -0.9; z > -11.2; z -= 0.6) level(g, k.steel, 6.5, 19.5, H - 0.006, z - 0.012, z + 0.012, false);
  for (const x of [8.6, 11.6, 14.4, 17.4])
    for (const z of [-5.4, -7.8, -10.2]) {
      troffer(g, k.steel, k.lamp, x, H - 0.006, z, 0.57, 1.17);
      lampAt(x, H - 0.08, z);
    }
  for (const x of [7.6, 13, 18.4]) {
    troffer(g, k.steel, k.lamp, x, H - 0.006, -1.8, 0.57, 1.17);
    lampAt(x, H - 0.08, -1.8);
  }
  const loop: [number, number][] = [[6, 0], [20, 0], [20, -15], [6, -15]];
  const deckY = H + 0.35;
  deck(g, asphalt, [[6.3, -0.3], [19.7, -0.3], [19.7, -14.7], [6.3, -14.7]], deckY);
  parapet(g, loop, H, { wall: brick, inner: asphalt, coping: stone, height: 1.15 });
  const plantMats: Plant = { case: k.white, dark: k.dark, metal: k.steel };
  rtu(g, plantMats, 10.4, deckY, -8.4, 3.2, 1.9);
  rtu(g, plantMats, 16.4, deckY, -10.6, 2.8, 1.8);
  duct(g, k.steel, [[10.4, deckY + 0.75, -7.2], [10.4, deckY + 0.75, -4.6], [13.4, deckY + 0.75, -4.6], [13.4, deckY + 0.05, -4.6]], 0.6, 0.45, deckY);
  duct(g, k.steel, [[16.4, deckY + 0.75, -9.4], [16.4, deckY + 0.75, -6.4], [16.4, deckY + 0.05, -6.4]], 0.55, 0.4, deckY);
  exhaustFan(g, plantMats, 8.4, deckY, -3, 0.34);
  exhaustFan(g, plantMats, 17.6, deckY, -3, 0.3);
  hatch(g, plantMats, 8, deckY, -12.8);
  // Condensing unit and pipework for the refrigeration.
  rtu(g, plantMats, 13.2, deckY, -12.9, 2.0, 1.2);
  tube(g, k.dark, [[12.1, deckY + 0.6, -12.9], [11.6, deckY + 0.6, -12.9], [11.6, deckY + 0.12, -12.9], [11.6, deckY + 0.12, -11.3], [11.6, deckY - 0.02, -11.3]], 0.03, 6);
  for (const [x, z] of [[18.6, -13], [18.6, -5.4], [7.4, -6]] as const) stack(g, plantMats, x, deckY, z, 0.09, 0.55);
  // Flashing where the slate roof meets the higher wall.
  g.box(k.steel, 5.94, 6, H, H + 0.34, -14.9, -0.1);

  const group = main.build("careCenter");
  const roofs = { front: front.build("roof-front"), care: care.build("roof-care") };
  group.add(...screens, roofs.front, roofs.care);
  const anchors = {
    officeDesk: [-1.5, FLOOR + 0.75, -2.6] as V3,
    arrangementTable: [-8, FLOOR + 0.75, -2.8] as V3,
    refrigerator: [13, FLOOR, -9.95] as V3,
    receivingDoor0: [10, FLOOR, 0] as V3,
    receivingDoor1: [16, FLOOR, 0] as V3,
    workTable: [9.3, FLOOR + 0.89, -6.2] as V3,
    workTable1: [16.7, FLOOR + 0.89, -6.2] as V3,
    transportCot: [18.3, FLOOR, -10.6] as V3,
    lights: lamps,
  };
  return { group, roofs, anchors };
}

/** The gabled roof over the porte-cochere, running back into the main slope with true valleys. */
function porteRoof(r: Frame, mats: RoofMats, s: { x: number; half: number; zFront: number; eave: number; pitch: number; mainEave: number; mainFront: number }, stone: M, k: Kit) {
  const yr = s.eave + s.half * s.pitch;
  const meet = (y: number) => s.mainFront - (y - s.mainEave) / s.pitch;
  for (const side of [-1, 1]) {
    const x = s.x + side * s.half;
    roof(r, mats, [[[x, s.eave, s.zFront], [s.x, yr, s.zFront], [s.x, yr, meet(yr)], [x, s.eave, meet(s.eave)]]], 0.16, false);
    // Side beams from the wall to the columns.
    const bx = s.x + side * 3.3;
    r.box(k.white, bx - 0.2, bx + 0.2, FLOOR + 3.4, s.eave - 0.1, -0.02, 5.8);
  }
  r.bar(mats.top, [s.x, yr + 0.02, s.zFront], [s.x, yr + 0.02, meet(yr)], 0.22, 0.05);
  r.box(k.white, s.x - 3.5, s.x + 3.5, FLOOR + 3.4, s.eave - 0.1, 5.4, 5.8);
  r.box(stone, s.x - 3.56, s.x + 3.56, s.eave - 0.14, s.eave - 0.06, 5.34, 5.88);
  level(r, k.white, s.x - 3.1, s.x + 3.1, FLOOR + 3.66, 0, 5.4, false);
  // The pediment.
  const apex = yr - 0.2;
  r.tris(k.white, [[[s.x - 3.5, s.eave - 0.06, 5.8], [s.x + 3.5, s.eave - 0.06, 5.8], [s.x, apex, 5.8]]], [0, 0, 1]);
  r.tris(k.white, [[[s.x - 3.5, s.eave - 0.06, 5.6], [s.x + 3.5, s.eave - 0.06, 5.6], [s.x, apex, 5.6]]], [0, 0, -1]);
  wheel(r, stone, s.x, s.eave + 0.55, 5.8, 0.36, 0.06, "z", 24);
  wheel(r, k.dark, s.x, s.eave + 0.55, 5.83, 0.26, 0.03, "z", 24);
}

/** The office: a desk facing the door wall with the window behind its user. */
function office(f: Frame, k: Kit) {
  const at = f.sub(-1.5, FLOOR, -2.6);
  desk(at, k, 2.2, 0.9);
  for (const x of [-0.36, 0.36]) monitorArm(at.sub(x, 0, -0.1, -Math.sign(x) * 0.16), k, 0, 0.75, 0, -0.33);
  keyboard(at, k, -0.02, 0.75, 0.2);
  mouse(at, k, 0.34, 0.75, 0.22);
  deskLamp(at, k, -0.92, 0.75, -0.18);
  phone(at, k, 0.86, 0.75, 0.08);
  mug(at, k, -0.62, 0.75, 0.22);
  taskChair(f.sub(-1.45, FLOOR, -1.62, Math.PI + 0.25), k);
  for (const x of [-2.1, -0.9]) sideChair(f.sub(x, FLOOR, -3.75, x < -1.5 ? 0.2 : -0.2), k);
  for (const z of [-4.55, -4.02, -3.49]) filingCabinet(f.sub(-3.67, FLOOR, z, Math.PI / 2), k);
  const side = f.sub(1, FLOOR, -1.5, -Math.PI / 2);
  counter(side, k, 1.2);
  printer(side, k, -0.15, 0.91, 0.3);
  bookshelf(f.sub(1, FLOOR, -3.9, -Math.PI / 2), k, 1.2, 2.0, 7);
  const rearWall = f.sub(0, FLOOR, -5.3);
  wallClock(rearWall, k, -2.6, 2.45);
  picture(rearWall, k, -1.5, 1.7, 0, 0.9, 0.6);
  plant(f, k, -3.6, FLOOR, -0.8, 1.15);
}

/** The room where families sit to arrange a funeral. */
function arrangement(f: Frame, k: Kit, stain: M) {
  const table = f.sub(-8, FLOOR, -2.8);
  roundTable(table, k, 0.68);
  for (let i = 0; i < 4; i++) {
    const a = (i * Math.PI) / 2 + Math.PI / 4;
    armchair(table.sub(Math.sin(a) * 1.12, 0, Math.cos(a) * 1.12, a + Math.PI), k);
  }
  flowers(table, k, 0, 0.75, -0.08, 0.9);
  tissueBox(table, k, 0.3, 0.75, 0.22);
  const back = f.sub(0, FLOOR, -5.3);
  bookshelf(back.sub(-10.25), k, 1.2, 2.2, 3);
  bookshelf(back.sub(-9.0), k, 1.2, 2.2, 11);
  // A sideboard with the lamp.
  back.box(stain, -8.1, -6.7, 0.12, 0.74, 0, 0.45, 0.008).box(stain, -8.14, -6.66, 0.74, 0.78, 0, 0.48, 0.006);
  for (const x of [-8.04, -6.82]) back.box(k.dark, x, x + 0.06, 0, 0.12, 0.05, 0.4);
  for (const x of [-7.75, -7.05]) back.box(k.chrome, x, x + 0.05, 0.42, 0.46, 0.45, 0.47);
  tableLamp(back, k, -7.85, 0.78, 0.24);
  flowers(back, k, -6.95, 0.78, 0.22, 0.75);
  picture(back, k, -7.4, 1.85, 1, 0.9, 0.65);
  const left = f.sub(-11, FLOOR, -2.8, Math.PI / 2);
  picture(left, k, -0.8, 1.75, 2);
  picture(left, k, 0.8, 1.75, 3);
  const right = f.sub(-5, FLOOR, -2.8, -Math.PI / 2);
  picture(right, k, -0.4, 1.75, 0, 1.0, 0.7);
  plant(f, k, -10.55, FLOOR, -0.75, 1.1);
}

/** The preparation and holding room behind the receiving doors: fittings only. */
function careRoom(f: Frame, k: Kit, m: { tile: M; wallTile: M; paint: M; cap: M }) {
  const H = FLOOR + 3.4;
  const [x0, x1, z0] = [6.5, 19.5, -11.3];
  f.box(m.cap, x0, x1, -0.05, FLOOR - 0.006, -14.7, -0.06);
  level(f, m.tile, x0, x1, FLOOR, z0, -0.3);
  level(f, m.tile, x0, x1, FLOOR, -14.7, -11.5);
  // The receiving thresholds.
  for (const x of [10, 16]) level(f, k.steel, x - 1.5, x + 1.5, FLOOR + 0.002, -0.3, 0.04);
  partition(f, m.paint, m.cap, "x", -11.4, x0, x1, 0.2, H);
  const backFace = f.sub(0, 0, -11.3);
  backFace.poly(m.wallTile, rect(x0, FLOOR, x1, FLOOR + 2.1), [], 0.004);
  // Coved base: the floor tile turned up into the wall.
  const cove = (a: V3, b: V3, nx: number, nz: number) => {
    const at = (p: V3, out: number, up: number): V3 => [p[0] + nx * out, FLOOR + up, p[2] + nz * out];
    const profile: [number, number][] = [[0.085, 0.001], [0.035, 0.018], [0.014, 0.05], [0.008, 0.11]];
    for (let i = 0; i + 1 < profile.length; i++) f.quad(m.tile, at(a, ...profile[i]!), at(b, ...profile[i]!), at(b, ...profile[i + 1]!), at(a, ...profile[i + 1]!), [nx, 1, nz]);
  };
  cove([x0, 0, -0.3], [x0, 0, z0], 1, 0);
  // Stopped at the refrigerator, which stands hard against the wall.
  cove([x0, 0, z0], [11.88, 0, z0], 0, 1);
  cove([14.12, 0, z0], [x1, 0, z0], 0, 1);
  cove([x1, 0, z0], [x1, 0, -3.56], -1, 0);
  cove([x1, 0, -2.44], [x1, 0, -0.3], -1, 0);
  for (const [a, b] of [[6.5, 8.44], [11.56, 14.44], [17.56, 19.5]]) cove([a!, 0, -0.3], [b!, 0, -0.3], 0, -1);
  // Floor drain.
  {
    const z = -4.4;
    level(f, k.dark, 12.82, 13.18, FLOOR + 0.002, z - 0.18, z + 0.18);
    for (let i = 0; i < 7; i++) f.box(k.steel, 12.83, 13.17, FLOOR, FLOOR + 0.006, z - 0.165 + i * 0.052, z - 0.145 + i * 0.052);
    for (const [p, q] of [[12.8, 12.83], [13.17, 13.2]]) f.box(k.steel, p!, q!, FLOOR, FLOOR + 0.007, z - 0.2, z + 0.2);
  }

  workTable(f.sub(9.3, FLOOR, -6.2, Math.PI / 2), k);
  workTable(f.sub(16.7, FLOOR, -6.2, -Math.PI / 2), k);

  // Left wall: gloves, scrub sink, eyewash, counter and cabinets.
  const left = f.sub(x0 + 0.006, FLOOR, 0, Math.PI / 2);
  // In this frame x = -z.
  gloveDispensers(left, k, 1.35, 1.45);
  scrubSink(left.sub(3.0), k);
  eyewash(left.sub(4.75), k);
  counter(left.sub(7.1), k, 3.0);
  wallCabinets(left.sub(7.1), k, 3.0, 1.5, 0.75);
  // Back wall: counter, cabinets, clock and more gloves.
  const back = f.sub(0, FLOOR, z0 + 0.006);
  counter(back.sub(8.55), k, 2.4);
  wallCabinets(back.sub(8.55), k, 2.4, 1.5, 0.75);
  gloveDispensers(back, k, 10.4, 1.45);
  wallClock(back, k, 10.4, 2.55, 0.2);
  // Right wall: first aid, a second counter, and the rail behind the cot.
  const right = f.sub(x1 - 0.006, FLOOR, 0, -Math.PI / 2);
  // In this frame x = z.
  firstAidBox(right, k, -4.3, 1.45);
  counter(right.sub(-6.6), k, 2.4);
  wallCabinets(right.sub(-6.6), k, 2.4, 1.5, 0.75);
  gloveDispensers(right, k, -1.3, 1.45);
  // Items on the worktops.
  for (const z of [-6.2, -6.0, -5.8]) cyl(f, k.white, 19.2, FLOOR + 0.91, FLOOR + 1.14, z, 0.055, 12);
  f.box(k.steel, 6.65, 7.0, FLOOR + 0.91, FLOOR + 1.0, -7.9, -7.3, 0.015).box(k.dark, 6.62, 7.0, FLOOR + 0.91, FLOOR + 1.16, -6.6, -6.2, 0.02);
  f.box(k.white, 7.7, 8.2, FLOOR + 0.91, FLOOR + 1.08, -11.25, -10.85, 0.02);

  supplyCart(f.sub(15.4, FLOOR, -10.85), k);

  // The cot's parking place: a lined bay, a buffer rail on the wall and the cot.
  for (const [a, b, c, d] of [[17.0, 19.45, -10.1, -10.05], [17.0, 17.05, -11.25, -10.1]]) level(f, k.accent, a!, b!, FLOOR + 0.003, c!, d!);
  f.box(k.rubber, 17.1, 19.4, FLOOR + 0.62, FLOOR + 0.72, z0 + 0.004, z0 + 0.05, 0.01);
  transportCot(f.sub(18.22, FLOOR, -10.72), k);
}

/* ================= The crematory ================= */
export function crematory() {
  const main = new Assembly();
  const top = new Assembly();
  const f = new Frame(main);
  const k = furnishingKit();
  const brick = stuff.brick("#f4cdb8");
  const stone = stuff.concrete("#e6decb");
  const floor = stuff.concrete("#8d918f");
  const paint = stuff.paint("#cfccc3");
  const metal = stuff.galvanized("#8d9aa3");
  const clear = stuff.clear();
  const lamps: V3[] = [];
  const H = 4.6;
  const s = sides(f, -7, 7, -13, 0);
  const T = 0.35;
  const walls = (g: Frame, w: number, holes: Hole[]) => {
    shellWall(g, { x0: -w / 2, x1: w / 2, y1: H, t: T, in0: T, in1: T, out: brick, inner: paint, cap: k.dark, holes });
    band(g, stone, -w / 2 - 0.04, w / 2 + 0.04, 0, 0.55, 0.045, holes);
    band(g, stone, -w / 2 - 0.05, w / 2 + 0.05, H - 0.24, H - 0.004, 0.06);
  };

  /* Front: the glazed entrance. */
  const entrance: Hole = { x: 0, y: FLOOR, w: 4.92, h: 4.0 };
  walls(s.front, s.w, [entrance]);
  const g = s.front;
  const frame = (a: number, b: number, y0: number, y1: number) => g.box(k.dark, a, b, y0, y1, -0.14, -0.06);
  for (const x of [-2.46, -1.23, 1.17, 2.4]) frame(x, x + 0.06, FLOOR, FLOOR + 4);
  frame(-0.03, 0.03, FLOOR + 3.26, FLOOR + 4);
  frame(-2.4, 2.4, FLOOR + 3.2, FLOOR + 3.3);
  frame(-2.4, 2.4, FLOOR + 3.94, FLOOR + 4);
  g.face(clear, -2.4, 2.4, FLOOR + 3.3, FLOOR + 3.94, -0.1);
  const leafOf = (h: Frame, w: number) => {
    h.box(k.dark, 0, 0.07, 0.01, 3.19, -0.03, 0.03).box(k.dark, w - 0.07, w, 0.01, 3.19, -0.03, 0.03);
    for (const [y0, y1] of [[0.01, 0.2], [1.02, 1.07], [3.1, 3.19]]) h.box(k.dark, 0.07, w - 0.07, y0!, y1!, -0.03, 0.03);
    h.face(clear, 0.07, w - 0.07, 0.2, 3.1, 0);
  };
  leafOf(g.sub(-2.4, FLOOR, -0.1), 1.17);
  leafOf(g.sub(1.23, FLOOR, -0.1), 1.17);
  // The middle pair stand open, swung outward on their outer edges.
  for (const [hinge, turn] of [[-1.17, -1.75], [1.17, Math.PI + 1.75]] as const) {
    const h = g.sub(hinge, FLOOR, -0.04, turn);
    leafOf(h, 1.15);
    for (const z of [-0.09, 0.06]) h.box(k.chrome, 0.98, 1.01, 0.85, 1.5, z, z + 0.03);
  }
  g.box(stone, -2.7, 2.7, FLOOR + 4, FLOOR + 4.22, -0.05, 0.09);
  // A canopy on rods over the doors.
  g.box(k.dark, -2.9, 2.9, FLOOR + 3.3, FLOOR + 3.42, -0.02, 1.25);
  for (const x of [-2.6, 2.6]) g.rod(k.chrome, [x, FLOOR + 3.42, 1.15], [x, H - 0.05, 0.02], 0.028);
  for (const x of [-4.6, 4.6]) {
    lantern(g, { metal: k.dark, lamp: k.lamp }, x, 2.6);
    lamps.push([x, 2.6, 0.3]);
    louvres(g, k.steel, k.dark, x - 0.8, x + 0.8, 3.2, 3.95, 0.11);
  }
  g.box(stone, -3.2, 3.2, -0.05, FLOOR - 0.01, -0.3, 1.8);

  /* Sides: clerestory windows and louvres. */
  const clerestory = [-4.2, -1.4, 1.4, 4.2].map((x): Hole => ({ x, y: 3.05, w: 1.9, h: 0.95 }));
  for (const side of [s.left, s.right]) {
    walls(side, s.d, clerestory);
    for (const h of clerestory) {
      tallWindow(side, { frame: k.dark, stone }, h, clear, false);
      side.box(stone, h.x - 1.02, h.x + 1.02, h.y - 0.1, h.y + 0.004, -0.06, 0.07);
    }
  }
  louvres(s.left, k.steel, k.dark, -5.6, -4, 0.8, 1.9, 0.12);
  louvres(s.left, k.steel, k.dark, 3.6, 5.2, 0.8, 1.9, 0.12);
  louvres(s.right, k.steel, k.dark, -5.6, -4, 0.8, 1.9, 0.12);

  const service: Hole = { x: 4.6, y: FLOOR, w: 1.02, h: 2.16 };
  walls(s.back, s.w, [service]);
  steelDoor(s.back, { x: service.x, y: FLOOR, w: 0.92, h: 2.11, door: k.dark, trim: k.steel, metal: k.chrome });
  lantern(s.back, { metal: k.dark, lamp: k.lamp }, service.x - 0.95, 2.35);
  lamps.push([-(service.x - 0.95), 2.35, -13.3]);

  /* The stack, outside the back wall: lined, banded, stayed and fitted with a test port. */
  const [sx, sz] = [0, -13.78];
  f.box(stone, -0.75, 0.75, -0.05, 0.16, sz - 0.6, -13);
  const shell = turned([[0.42, 0.16], [0.42, 0.2], [0.31, 0.24], [0.31, 9], [0.33, 9], [0.33, 9.03], [0.27, 9.03], [0.27, 8.3], [0, 8.3]], 28);
  shell.translate(sx, 0, sz);
  f.put(k.steel, shell);
  for (const y of [1.6, 3.5, 4.4, 6.0, 7.4, 8.8]) cyl(f, k.chrome, sx, y, y + 0.08, sz, 0.33, 24);
  const hood = turned([[0.5, 9.24], [0.47, 9.27], [0.06, 9.5], [0, 9.51]], 24);
  hood.translate(sx, 0, sz);
  f.put(k.steel, hood);
  const under = turned([[0, 9.34], [0.5, 9.238]], 24);
  under.translate(sx, 0, sz);
  f.put(k.steel, under);
  for (let i = 0; i < 4; i++) {
    const a = (i * Math.PI) / 2 + Math.PI / 4;
    f.rod(k.chrome, [sx + 0.3 * Math.cos(a), 9, sz + 0.3 * Math.sin(a)], [sx + 0.36 * Math.cos(a), 9.29, sz + 0.36 * Math.sin(a)], 0.022);
  }
  for (const y of [3.54, 4.44]) for (const x of [-0.26, 0.26]) f.box(k.steel, x - 0.03, x + 0.03, y - 0.03, y + 0.03, sz + 0.15, -13);
  for (const x of [-2.6, 2.6]) {
    const foot: V3 = [x, H + (7 - Math.abs(x)) * 0.18 + 0.2, -12.85];
    f.rod(k.chrome, [sx + Math.sign(x) * 0.31, 7.44, sz], foot, 0.02);
    // Its anchor is on the roof, and goes with it.
    new Frame(top).box(k.dark, x - 0.08, x + 0.08, foot[1] - 0.06, foot[1] + 0.03, -12.93, -12.77);
  }
  wheel(f, k.steel, sx + 0.36, 6.45, sz, 0.07, 0.12, "x", 12);
  wheel(f, k.dark, sx + 0.44, 6.45, sz, 0.095, 0.035, "x", 12);
  duct(f, k.steel, [[0, 4.1, -12.65], [0, 4.1, sz + 0.2]], 0.5, 0.5);

  /* Gas meter and regulator, the electrical disconnect and bollards. */
  const yard = s.right;
  // In this frame x = -6.5 - z.
  f.box(stone, 7, 7.9, -0.05, 0.06, -11.6, -9.4);
  const q = yard.sub(4, 0, 0);
  q.box(k.steel, -0.28, 0.28, 0.55, 1.05, 0.12, 0.42, 0.04).box(k.dark, -0.14, 0.14, 0.78, 0.92, 0.42, 0.44);
  tube(q, k.accent, [[-0.75, 0.02, 0.28], [-0.75, 0.9, 0.28], [-0.75, 1.2, 0.28], [-0.18, 1.2, 0.28], [-0.16, 1.05, 0.28]], 0.03, 8);
  tube(q, k.accent, [[0.16, 1.05, 0.28], [0.18, 1.22, 0.28], [0.7, 1.22, 0.28], [0.7, 1.45, 0.28], [0.7, 1.45, -0.05]], 0.03, 8);
  wheel(q, k.accent, -0.75, 0.72, 0.28, 0.16, 0.09, "z", 18);
  wheel(q, k.steel, -0.75, 0.72, 0.34, 0.07, 0.05, "z", 12);
  cyl(q, k.chrome, -0.75, 0.3, 0.42, 0.28, 0.055, 10);
  const e = yard.sub(2.4, 0, 0);
  e.box(k.steel, -0.22, 0.22, 1.1, 1.75, 0, 0.16, 0.012).box(k.accent, 0.22, 0.26, 1.42, 1.62, 0.05, 0.09).box(k.accent, -0.1, 0.1, 1.55, 1.66, 0.16, 0.165);
  tube(e, k.steel, [[0, 1.75, 0.07], [0, 3.0, 0.07], [0, 3.0, -0.05]], 0.025, 7);
  tube(e, k.steel, [[0, 1.1, 0.07], [0, 0.02, 0.07]], 0.025, 7);
  for (const z of [-11.5, -10.4, -9.3, -8.6]) bollard(f, k.accent, 8.0, z, 1.0);

  /* Inside: the floor, the witness area and the control desk. */
  f.box(stone, -6.9, 6.9, -0.05, FLOOR - 0.006, -12.9, -0.1);
  level(f, floor, -6.65, 6.65, FLOOR, -12.65, -0.02);
  for (const x of [-4.1, -3.2, -2.3, 2.3, 3.2, 4.1]) sideChair(f.sub(x, FLOOR, -2.9, Math.PI), k);
  for (const [a, b] of [[-5, -1], [1, 5]]) {
    f.box(k.wood, a!, b!, FLOOR + 0.74, FLOOR + 0.8, -4.64, -4.54, 0.012);
    f.box(k.steel, a!, b!, FLOOR + 0.4, FLOOR + 0.43, -4.605, -4.575);
    for (let x = a!; x <= b! + 0.01; x += 1) f.box(k.steel, x - 0.02, x + 0.02, FLOOR, FLOOR + 0.74, -4.61, -4.57);
  }
  // Where the chamber and hoist will stand.
  for (const [a, b, c, d] of [[-1.75, -1.65, -11.7, -7.1], [1.65, 1.75, -11.7, -7.1], [-1.65, 1.65, -7.2 + 0.05, -7.1]]) level(f, k.accent, a!, b!, FLOOR + 0.003, c!, d!);
  controlDesk(f.sub(-4.6, FLOOR, -8.8, Math.PI / 2), k);
  taskChair(f.sub(-3.75, FLOOR, -8.75, -Math.PI / 2 + 0.3), k);
  const inWest = f.sub(-6.65, FLOOR, 0, Math.PI / 2);
  wallClock(inWest, k, 8.8, 2.3, 0.2);
  const inEast = f.sub(6.65, FLOOR, 0, -Math.PI / 2);
  counter(inEast.sub(-9.6), k, 2.4);
  wallCabinets(inEast.sub(-9.6), k, 2.4, 1.5, 0.7);
  firstAidBox(inEast, k, -7.6, 1.45);
  for (const x of [-12.0, -6.9]) {
    cyl(inEast.sub(x), k.accent, 0, 0.55, 1.05, 0.1, 0.08, 12);
    cyl(inEast.sub(x), k.dark, 0, 1.05, 1.13, 0.1, 0.025, 8);
    inEast.sub(x).box(k.accent, -0.1, 0.1, 1.3, 1.5, 0, 0.01);
  }

  /* Roof, gables, trusses, ducts and lamps. */
  const r = new Frame(top);
  const [pitch, over, thick] = [0.18, 0.35, 0.16];
  const ye = H + thick - over * pitch;
  const yr = H + thick + 7 * pitch;
  roof(r, { top: metal, under: k.white, edge: k.dark }, [
    [[-7 - over, ye, -13.25], [-7 - over, ye, 0.3], [0, yr, 0.3], [0, yr, -13.25]],
    [[7 + over, ye, 0.3], [7 + over, ye, -13.25], [0, yr, -13.25], [0, yr, 0.3]],
  ], thick);
  // Standing seams run from ridge to eave.
  for (let z = -12.8; z < 0.1; z += 0.45)
    for (const side of [-1, 1]) r.bar(metal, [side * 0.1, yr - 0.1 * pitch + 0.022, z], [side * (7 + over), ye + 0.022, z], 0.022, 0.045);
  for (const side of [-1, 1]) {
    const x = side * (7 + over);
    gutter(r, k.dark, [x, ye - 0.015, side > 0 ? 0.3 : -13.25], [x, ye - 0.015, side > 0 ? -13.25 : 0.3], [side, 0, 0]);
    downspout(r, k.dark, [x + side * 0.06, ye - 0.11, -0.5], over + 0.06, [side, 0, 0]);
  }
  for (const gable of [sides(r, -7, 7, -13, 0).front, sides(r, -7, 7, -13, 0).back]) {
    const tri: [number, number][] = [[-7, H], [7, H], [0, H + 7 * pitch]];
    gable.poly(brick, tri);
    gable.poly(paint, tri, [], -T, true);
    louvres(gable, k.steel, k.dark, -0.55, 0.55, H + 0.2, H + 0.75, 0.1);
  }
  for (const z of [-2.6, -5.2, -7.8, -10.4]) truss(r, k.dark, z, 6.65, H - 0.02, H + 6.65 * pitch - 0.06);
  for (const x of [-4.9, 4.9]) duct(r, k.steel, [[x, H - 0.32, -12.65], [x, H - 0.32, -1.2]], 0.45, 0.35);
  for (const x of [-3.2, 3.2])
    for (const z of [-2.6, -5.2, -7.8, -10.4]) {
      r.rod(k.dark, [x, H, z], [x, 3.95, z], 0.012);
      const bell = turned([[0.02, 0.17], [0.06, 0.14], [0.19, 0], [0.215, 0], [0.2, 0.02], [0.07, 0.18], [0.03, 0.2]], 16);
      bell.translate(x, 3.76, z);
      r.put(k.dark, bell);
      cyl(r, k.lamp, x, 3.77, 3.83, z, 0.085, 10);
      lamps.push([x, 3.72, z]);
    }

  const group = main.build("crematory");
  const roofs = { main: top.build("roof-main") };
  group.add(roofs.main);
  const anchors = {
    chamber: [0, FLOOR, -9.4] as V3,
    chamberFront: [0, FLOOR, -7.2] as V3,
    controlDesk: [-4.6, FLOOR + 0.75, -8.8] as V3,
    stackTop: [sx, 9, sz] as V3,
    lights: lamps,
  };
  return { group, roofs, anchors };
}

/** A steel roof truss across the building at z, spanning ±half. */
function truss(f: Frame, mat: M, z: number, half: number, low: number, apex: number) {
  f.box(mat, -half, half, low, low + 0.09, z - 0.04, z + 0.04);
  for (const s of [-1, 1]) f.bar(mat, [s * half, low + 0.1, z], [0, apex, z], 0.08, 0.09);
  const rise = (x: number) => low + 0.1 + (apex - low - 0.1) * (1 - Math.abs(x) / half);
  const n = 8;
  for (let i = 1; i < n; i++) {
    const x = -half + (2 * half * i) / n;
    f.bar(mat, [x, low + 0.06, z], [x, rise(x), z], 0.05, 0.05);
    const toward = x < 0 ? x + (2 * half) / n : x - (2 * half) / n;
    if (Math.abs(x) > 0.1) f.bar(mat, [x, rise(x), z], [toward, low + 0.06, z], 0.045, 0.045);
  }
}

/* ================= The garage ================= */
export function garage() {
  const main = new Assembly();
  const top = new Assembly();
  const f = new Frame(main);
  const r = new Frame(top);
  const k = furnishingKit();
  const brick = stuff.brick("#f4cdb8");
  const stone = stuff.concrete("#e6decb");
  const floor = stuff.concrete("#8d918f");
  const paint = stuff.paint("#cfccc3");
  const lamps: V3[] = [];
  const H = 3.4;
  const T = 0.25;
  const s = sides(f, -5.75, 5.75, -7.5, 0);
  const walls = (g: Frame, w: number, holes: Hole[]) => {
    shellWall(g, { x0: -w / 2, x1: w / 2, y1: H, t: T, in0: T, in1: T, out: brick, inner: paint, cap: k.dark, holes });
    band(g, stone, -w / 2 - 0.04, w / 2 + 0.04, 0, 0.4, 0.045, holes);
  };
  const bays = [-3.65, 0, 3.65];
  walls(s.front, s.w, bays.map((x): Hole => ({ x, y: FLOOR, w: 2.9, h: 2.7 })));
  for (const [i, x] of bays.entries()) {
    f.box(stone, x - 1.62, x + 1.62, FLOOR + 2.7, FLOOR + 2.95, -0.03, 0.035);
    for (const side of [-1, 1]) f.box(k.steel, x + side * 1.45 - 0.035, x + side * 1.45 + 0.035, 0, FLOOR + 2.7, -0.02, 0.05);
    if (i < 2) openDoor(f, k, { x, y: FLOOR, w: 2.9, h: 2.7, wall: T, ceiling: H }, r);
    else sectionalDoor(f, { x, y: FLOOR, w: 2.9, h: 2.7, door: k.white, trim: k.steel, metal: k.dark, floor: FLOOR, set: 0.14 });
    f.quad(stone, [x - 1.6, FLOOR - 0.004, 0.046], [x + 1.6, FLOOR - 0.004, 0.046], [x + 1.6, 0.012, 2.4], [x - 1.6, 0.012, 2.4], [0, 1, 0]);
  }
  for (const x of [-5.38, -1.825, 1.825, 5.38]) {
    lantern(s.front, { metal: k.dark, lamp: k.lamp }, x, 2.4);
    lamps.push([x, 2.4, 0.3]);
  }
  const pass: Hole = { x: 1.8, y: FLOOR, w: 1.02, h: 2.16 };
  walls(s.right, s.d, [pass]);
  steelDoor(s.right, { x: pass.x, y: FLOOR, w: 0.92, h: 2.11, door: k.dark, trim: k.steel, metal: k.chrome });
  walls(s.left, s.d, [{ x: 0, y: 1.3, w: 1.6, h: 1.2 }]);
  tallWindow(s.left, { frame: k.dark, stone }, { x: 0, y: 1.3, w: 1.6, h: 1.2 }, stuff.clear());
  walls(s.back, s.w, []);

  f.box(stone, -5.7, 5.7, -0.05, FLOOR - 0.006, -7.45, -0.05);
  level(f, floor, -5.5, 5.5, FLOOR, -7.25, 0.04);
  for (const x of bays) {
    level(f, k.dark, x - 0.16, x + 0.16, FLOOR + 0.002, -3.16, -2.84);
    for (let i = 0; i < 6; i++) f.box(k.steel, x - 0.15, x + 0.15, FLOOR, FLOOR + 0.006, -3.14 + i * 0.052, -3.12 + i * 0.052);
  }
  const back = f.sub(0, FLOOR, -7.25);
  workbench(back.sub(-3.5, 0, 0.37), k, 2.8);
  toolWall(back.sub(-3.5), k, 2.6, 1.25);
  tyreRack(back.sub(3.6, 0, 0.36), k, 6);
  // Steel shelving with cans and boxes between bench and tyres.
  for (const x of [-1.2, 1.2]) for (const z of [0.04, 0.46]) back.box(k.dark, x - 0.02, x + 0.02, 0, 2.1, z - 0.02, z + 0.02);
  for (const y of [0.25, 0.85, 1.45, 2.05]) back.box(k.steel, -1.22, 1.22, y, y + 0.03, 0.02, 0.48);
  for (let i = 0; i < 7; i++) {
    const x = -1.0 + i * 0.33;
    cyl(back, i % 3 ? k.accent : k.white, x, 0.88, 1.12, 0.25, 0.11, 12);
    back.box(i % 2 ? k.wood : k.dark, x - 0.14, x + 0.14, 1.48, 1.7 + (i % 3) * 0.06, 0.08, 0.42, 0.012);
    if (i % 2 === 0) back.box(k.wood, x - 0.15, x + 0.15, 0.28, 0.62, 0.07, 0.43, 0.012);
  }
  hoseReel(f.sub(5.5, FLOOR, -4.6, -Math.PI / 2), k, 1.6);
  hoseReel(f.sub(-5.5, FLOOR, -5.4, Math.PI / 2), k, 1.6);
  wallClock(f.sub(5.5, FLOOR, -5.9, -Math.PI / 2), k, 0, 2.3);

  level(r, k.white, -5.5, 5.5, H - 0.002, -7.25, -0.25, false);
  for (const x of bays) {
    for (const z of [-4.6, -6.2]) {
      r.box(k.white, x - 0.1, x + 0.1, H - 0.08, H - 0.004, z - 0.65, z + 0.65);
      r.box(k.lamp, x - 0.075, x + 0.075, H - 0.11, H - 0.08, z - 0.62, z + 0.62);
      lamps.push([x, H - 0.2, z]);
    }
  }
  const slate = stuff.shingle("#aeb4bc");
  const spec = { x0: -5.75, x1: 5.75, z0: -7.5, z1: 0, eave: H, pitch: 0.42, over: 0.4, thick: 0.18 };
  hipRoof(r, { top: slate, under: k.white, edge: k.white }, spec);
  const ye = H + spec.thick - spec.over * spec.pitch;
  gutter(r, k.dark, [-6.15, ye - 0.015, 0.4], [6.15, ye - 0.015, 0.4], [0, 0, 1]);
  gutter(r, k.dark, [6.15, ye - 0.015, -7.9], [-6.15, ye - 0.015, -7.9], [0, 0, -1]);
  for (const x of [-5.6, 5.6]) downspout(r, k.dark, [x, ye - 0.11, 0.46], 0.42, [0, 0, 1]);

  const group = main.build("garage");
  const roofs = { main: top.build("roof-main") };
  group.add(roofs.main);
  const anchors = {
    bay0: [bays[0]!, FLOOR, -3] as V3,
    bay1: [bays[1]!, FLOOR, -3] as V3,
    bay2: [bays[2]!, FLOOR, -3] as V3,
    workbench: [-3.5, FLOOR + 0.92, -6.88] as V3,
    lights: lamps,
  };
  return { group, roofs, anchors };
}
