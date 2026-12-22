/**
 * Building parts, built the way the real ones are: walls with openings and reveals, windows set
 * back in them, doors, roofs with thickness and overhang, masonry trim and roof plant.
 *
 * Parts are placed in a Frame. In a facade's frame x runs along the wall (rightwards seen from
 * outside), y is up and z points out of the wall. Everything is in metres.
 */
import * as THREE from "three";
import { glazing, pane, roomNumber, type RoomKind } from "./glass";
import { Assembly, box, mapped, turned, TAU, type V3 } from "./kit";
import { stuff } from "./stuff";

export type M = THREE.Material;
export type P2 = [number, number];

/* ---------- Frames ---------- */
export class Frame {
  constructor(
    readonly a: Assembly,
    readonly m = new THREE.Matrix4(),
  ) {}
  /** A frame moved to `at` and turned `turn` radians about y. */
  sub(x = 0, y = 0, z = 0, turn = 0) {
    return new Frame(this.a, this.m.clone().multiply(new THREE.Matrix4().makeRotationY(turn).setPosition(x, y, z)));
  }
  /** Adds a geometry. Its texture coordinates are recomputed in the model's metres unless `keep`; wood gets its grain along each piece. */
  put(mat: M, g: THREE.BufferGeometry, keep = false) {
    g.applyMatrix4(this.m);
    this.a.add(mat, keep ? g : mapped(g, mat.userData.grain));
    return this;
  }
  /** A box between two corners. `edge` breaks the edges, at five times the triangles. */
  box(mat: M, x0: number, x1: number, y0: number, y1: number, z0: number, z1: number, edge = 0) {
    const [w, h, d] = [Math.abs(x1 - x0), Math.abs(y1 - y0), Math.abs(z1 - z0)];
    if (w < 1e-4 || h < 1e-4 || d < 1e-4) return this;
    const g = box(w, h, d, edge);
    g.translate((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2);
    return this.put(mat, g);
  }
  /** A strip facing +z, for members too shallow to show their sides. */
  face(mat: M, x0: number, x1: number, y0: number, y1: number, z: number) {
    return this.quad(mat, [x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z], [0, 0, 1]);
  }
  /** A rectangular bar from one point to another, `w` wide (level) and `h` deep. */
  bar(mat: M, a: V3, b: V3, w: number, h: number) {
    const [p, q] = [new THREE.Vector3(...a), new THREE.Vector3(...b)];
    const d = q.clone().sub(p);
    const length = d.length();
    if (length < 1e-4) return this;
    const g = box(w, h, length, 0);
    const look = new THREE.Matrix4().lookAt(d, new THREE.Vector3(), Math.abs(d.y) > length * 0.999 ? new THREE.Vector3(1, 0, 0) : new THREE.Vector3(0, 1, 0));
    g.applyMatrix4(look.setPosition(p.add(q).multiplyScalar(0.5)));
    return this.put(mat, g);
  }
  /** A square rod without end faces, for balusters whose ends are buried in rails. */
  rod(mat: M, a: V3, b: V3, t: number) {
    const [p, q] = [new THREE.Vector3(...a), new THREE.Vector3(...b)];
    const d = q.clone().sub(p);
    const length = d.length();
    if (length < 1e-4) return this;
    const all = box(t, t, length, 0);
    const g = new THREE.BufferGeometry();
    // A box lists its two z faces last.
    for (const name of ["position", "normal", "uv"]) {
      const from = all.getAttribute(name) as THREE.BufferAttribute;
      g.setAttribute(name, new THREE.BufferAttribute((from.array as Float32Array).slice(0, 24 * from.itemSize), from.itemSize));
    }
    const look = new THREE.Matrix4().lookAt(d, new THREE.Vector3(), Math.abs(d.y) > length * 0.999 ? new THREE.Vector3(1, 0, 0) : new THREE.Vector3(0, 1, 0));
    g.applyMatrix4(look.setPosition(p.add(q).multiplyScalar(0.5)));
    return this.put(mat, g);
  }
  /** Flat triangles, turned to face `out`. Triangles without area are left out. */
  tris(mat: M, list: V3[][], out: V3, uv?: (p: V3) => P2) {
    const pos: number[] = [];
    const tex: number[] = [];
    const want = new THREE.Vector3(...out);
    const [u, v] = [new THREE.Vector3(), new THREE.Vector3()];
    for (const t of list) {
      let [a, b, c] = t as [V3, V3, V3];
      u.set(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
      v.set(c[0] - a[0], c[1] - a[1], c[2] - a[2]);
      const n = u.cross(v);
      if (n.lengthSq() < 1e-9) continue;
      if (n.dot(want) < 0) [b, c] = [c, b];
      for (const p of [a, b, c]) {
        pos.push(...p);
        if (uv) tex.push(...uv(p));
      }
    }
    if (!pos.length) return this;
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(pos), 3));
    g.computeVertexNormals();
    if (uv) g.setAttribute("uv", new THREE.BufferAttribute(new Float32Array(tex), 2));
    return this.put(mat, uv ? g : mapped(g), true);
  }
  quad(mat: M, a: V3, b: V3, c: V3, d: V3, out: V3) {
    return this.tris(mat, [[a, b, c], [a, c, d]], out);
  }
  /** A vertical polygon at depth z, with holes. It faces +z, or -z when `back`. */
  poly(mat: M, outline: P2[], holes: P2[][] = [], z = 0, back = false) {
    const v2 = (l: P2[]) => l.map(([x, y]) => new THREE.Vector2(x, y));
    const faces = THREE.ShapeUtils.triangulateShape(v2(outline), holes.map(v2));
    const all = [...outline, ...holes.flat()];
    return this.tris(mat, faces.map((f) => f.map((i) => [all[i]![0], all[i]![1], z] as V3)), [0, 0, back ? -1 : 1]);
  }
}

export const rect = (x0: number, y0: number, x1: number, y1: number): P2[] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
/** An opening with a round head: width w, springing at `spring`. */
export function arched(x: number, y: number, w: number, spring: number, steps = 8): P2[] {
  const r = w / 2;
  const top = Array.from({ length: steps + 1 }, (_, i) => [x + r * Math.cos((i * Math.PI) / steps), spring + r * Math.sin((i * Math.PI) / steps)] as P2);
  return [[x - r, y], [x + r, y], ...top];
}
/** A wall face with openings; the sides of each opening run `reveal` deep into the wall. */
export function wall(f: Frame, mat: M, outline: P2[], holes: P2[][] = [], reveal = 0.13, lining: M = mat) {
  // Openings are held 2 mm inside the outline, so that a doorway may be given flush with the floor.
  const low = Math.min(...outline.map((p) => p[1]));
  const inside = holes.map((h) => h.map(([x, y]) => [x, Math.max(y, low + 0.002)] as P2));
  f.poly(mat, outline, inside);
  for (const h of inside) {
    const cx = h.reduce((s, p) => s + p[0], 0) / h.length;
    const cy = h.reduce((s, p) => s + p[1], 0) / h.length;
    for (let i = 0; i < h.length; i++) {
      const [a, b] = [h[i]!, h[(i + 1) % h.length]!];
      const mid: P2 = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
      let n: P2 = [b[1] - a[1], a[0] - b[0]];
      if (n[0] * (cx - mid[0]) + n[1] * (cy - mid[1]) < 0) n = [-n[0], -n[1]];
      f.quad(lining, [a[0], a[1], 0], [b[0], b[1], 0], [b[0], b[1], -reveal], [a[0], a[1], -reveal], [n[0], n[1], 0]);
    }
  }
}

/** The four facades of a rectangle of plan, as frames whose x is zero at the middle of each. */
export function sides(f: Frame, x0: number, x1: number, z0: number, z1: number) {
  const [cx, cz] = [(x0 + x1) / 2, (z0 + z1) / 2];
  return {
    front: f.sub(cx, 0, z1, 0),
    right: f.sub(x1, 0, cz, Math.PI / 2),
    back: f.sub(cx, 0, z0, Math.PI),
    left: f.sub(x0, 0, cz, -Math.PI / 2),
    w: x1 - x0,
    d: z1 - z0,
    cx,
    cz,
  };
}

/* ---------- Windows ---------- */
export interface Lights {
  trim: M;
  glass?: RoomKind;
  /** Height of the floor of the room behind, in the frame's y. */
  floor: number;
}
export interface WindowSpec extends Lights {
  x: number;
  /** Height of the sill. */
  y: number;
  w: number;
  h: number;
  /** Muntin columns and rows in each sash. */
  grid?: P2;
  /** Width of the casing on the wall face; 0 for none. */
  casing?: number;
  sill?: M;
  shutters?: M;
  room?: number;
}
export const hole = (s: { x: number; y: number; w: number; h: number }) => rect(s.x - s.w / 2, s.y, s.x + s.w / 2, s.y + s.h);

function glass(f: Frame, kind: RoomKind, x: number, y: number, w: number, h: number, z: number, floor: number, room: number, offset = 0) {
  const g = pane(w, h, Math.max(0.02, y - floor), room, offset);
  g.translate(x, y + h / 2, z);
  f.put(glazing(kind), g, true);
}
/** Four members round a rectangle, filling its outer `t`. */
function frameOf(f: Frame, mat: M, x0: number, x1: number, y0: number, y1: number, t: number, z0: number, z1: number) {
  f.box(mat, x0, x0 + t, y0, y1, z0, z1).box(mat, x1 - t, x1, y0, y1, z0, z1);
  f.box(mat, x0 + t, x1 - t, y0, y0 + t, z0, z1).box(mat, x0 + t, x1 - t, y1 - t, y1, z0, z1);
}
/**
 * A double-hung window in an opening made by {@link hole}: casing, a sill with a drip, the upper
 * sash in front of the lower one, meeting rails, muntins and glass 60 to 95 mm behind the face.
 */
export function doubleHung(f: Frame, s: WindowSpec) {
  const [x0, x1, y0, y1] = [s.x - s.w / 2, s.x + s.w / 2, s.y, s.y + s.h];
  const kind = s.glass ?? "home";
  const room = s.room ?? roomNumber();
  const casing = s.casing ?? 0.09;
  // Jamb and head liners, then the two sashes.
  f.face(s.trim, x0, x0 + 0.028, y0, y1, -0.035).face(s.trim, x1 - 0.028, x1, y0, y1, -0.035).face(s.trim, x0, x1, y1 - 0.028, y1, -0.035).face(s.trim, x0, x1, y0, y0 + 0.028, -0.035);
  const mid = (y0 + y1) / 2;
  const sash = (lo: number, hi: number, z: number, bottom: number) => {
    const [a, b] = [x0 + 0.028, x1 - 0.028];
    f.face(s.trim, a, a + 0.045, lo, hi, z).face(s.trim, b - 0.045, b, lo, hi, z);
    f.box(s.trim, a + 0.045, b - 0.045, lo, lo + bottom, z - 0.03, z).box(s.trim, a + 0.045, b - 0.045, hi - 0.04, hi, z - 0.03, z);
    const [gw, gh] = [b - a - 0.09, hi - lo - bottom - 0.04];
    glass(f, kind, s.x, lo + bottom, gw, gh, z - 0.018, s.floor, room);
    const [cols, rows] = s.grid ?? [1, 1];
    for (let i = 1; i < cols; i++) f.face(s.trim, a + 0.045 + (gw * i) / cols - 0.01, a + 0.045 + (gw * i) / cols + 0.01, lo + bottom, hi - 0.04, z - 0.008);
    for (let i = 1; i < rows; i++) f.face(s.trim, a + 0.045, b - 0.045, lo + bottom + (gh * i) / rows - 0.01, lo + bottom + (gh * i) / rows + 0.01, z - 0.009);
  };
  sash(mid - 0.02, y1 - 0.028, -0.042, 0.04);
  sash(y0 + 0.028, mid + 0.02, -0.074, 0.075);
  if (casing > 0 && casing < 0.06) {
    // A narrow brickmould shows only its face.
    f.face(s.trim, x0 - casing, x0, y0, y1 + casing, 0.012).face(s.trim, x1, x1 + casing, y0, y1 + casing, 0.012).face(s.trim, x0, x1, y1, y1 + casing, 0.012);
  } else if (casing > 0) {
    f.box(s.trim, x0 - casing, x0, y0, y1, 0, 0.028).box(s.trim, x1, x1 + casing, y0, y1, 0, 0.028);
    f.box(s.trim, x0 - casing, x1 + casing, y1, y1 + casing * 1.15, 0, 0.032);
    // Drip cap over the head.
    f.box(s.trim, x0 - casing - 0.02, x1 + casing + 0.02, y1 + casing * 1.15, y1 + casing * 1.15 + 0.022, 0, 0.055);
  }
  sill(f, s.sill ?? s.trim, s.x, y0, s.w + casing * 2 + 0.07);
  if (s.shutters) {
    const sw = s.w * 0.48;
    for (const side of [-1, 1]) {
      const c = s.x + side * (s.w / 2 + casing + sw / 2 + 0.015);
      shutter(f, s.shutters, c, y0, sw, s.h);
    }
  }
}
/** A projecting sill, its top weathered, with a drip below the nose. */
export function sill(f: Frame, mat: M, x: number, y: number, w: number) {
  const [a, b] = [x - w / 2, x + w / 2];
  const at = (px: number, py: number, z: number): V3 => [px, py, z];
  f.quad(mat, at(a, y + 0.008, -0.06), at(b, y + 0.008, -0.06), at(b, y - 0.018, 0.07), at(a, y - 0.018, 0.07), [0, 1, 0.2]);
  f.quad(mat, at(a, y - 0.018, 0.07), at(b, y - 0.018, 0.07), at(b, y - 0.06, 0.07), at(a, y - 0.06, 0.07), [0, 0, 1]);
  f.quad(mat, at(a, y - 0.06, 0.07), at(b, y - 0.06, 0.07), at(b, y - 0.05, 0.045), at(a, y - 0.05, 0.045), [0, -1, 0]);
  f.quad(mat, at(a, y - 0.05, 0.045), at(b, y - 0.05, 0.045), at(b, y - 0.06, -0.01), at(a, y - 0.06, -0.01), [0, -1, 0]);
  for (const [px, out] of [[a, -1], [b, 1]] as const) f.quad(mat, at(px, y + 0.008, -0.06), at(px, y - 0.018, 0.07), at(px, y - 0.06, 0.07), at(px, y - 0.06, -0.06), [out, 0, 0]);
}
/** A louvred shutter hung beside a window. */
export function shutter(f: Frame, mat: M, x: number, y: number, w: number, h: number) {
  const [a, b] = [x - w / 2, x + w / 2];
  f.box(mat, a, a + 0.055, y, y + h, 0.004, 0.04).box(mat, b - 0.055, b, y, y + h, 0.004, 0.04);
  for (const v of [y, y + h * 0.46, y + h - 0.06]) f.face(mat, a + 0.055, b - 0.055, v, v + 0.06, 0.038);
  for (let v = y + 0.09; v < y + h - 0.09; v += 0.085) f.quad(mat, [a + 0.05, v + 0.07, 0.008], [b - 0.05, v + 0.07, 0.008], [b - 0.05, v, 0.032], [a + 0.05, v, 0.032], [0, 0.4, 1]);
}
export interface GlazingSpec extends Lights {
  x: number;
  y: number;
  w: number;
  h: number;
  bays: number;
  /** Heights, from y, of horizontal members. */
  rails?: number[];
  /** Depth of the glass behind the wall face. */
  set?: number;
  /** Panes across one room. */
  roomBays?: number;
  member?: number;
}
/** Fixed aluminium glazing: perimeter frame, mullions and transoms round panes of glass. */
export function curtain(f: Frame, s: GlazingSpec) {
  const t = s.member ?? 0.06;
  const set = s.set ?? 0.08;
  const [x0, y0, y1] = [s.x - s.w / 2, s.y, s.y + s.h];
  const kind = s.glass ?? "office";
  const levels = [0, ...(s.rails ?? []), s.h];
  const bay = s.w / s.bays;
  const per = s.roomBays ?? Math.max(1, Math.round(4 / bay));
  let room = roomNumber();
  for (let i = 0; i < s.bays; i++) {
    if (i && i % per === 0) room = roomNumber();
    const span = Math.min(per, s.bays - i + (i % per));
    const offset = ((i % per) - (span - 1) / 2) * bay;
    for (let k = 0; k + 1 < levels.length; k++) glass(f, kind, x0 + bay * (i + 0.5), y0 + levels[k]!, bay, levels[k + 1]! - levels[k]!, -set, s.floor, room, offset);
  }
  for (let i = 0; i <= s.bays; i++) {
    const c = x0 + Math.min(Math.max(bay * i, t / 2), s.w - t / 2);
    f.box(s.trim, c - t / 2, c + t / 2, y0, y1, -set - 0.02, -set + 0.055);
  }
  for (const v of levels) {
    const c = y0 + Math.min(Math.max(v, t / 2), s.h - t / 2);
    f.box(s.trim, x0, x0 + s.w, c - t / 2, c + t / 2, -set - 0.02, -set + 0.045);
  }
}

/* ---------- Doors ---------- */
export interface DoorSpec {
  x: number;
  y: number;
  w?: number;
  h?: number;
  door: M;
  trim: M;
  metal: M;
  /** Depth of the leaf behind the wall face. */
  set?: number;
  /** Glazed lights in the top of the leaf, and the room behind them. */
  glass?: RoomKind;
  casing?: number;
}
/** A six-panel entry door with its frame, threshold, hinges and lever handle. */
export function panelDoor(f: Frame, s: DoorSpec) {
  const [w, h, set] = [s.w ?? 0.91, s.h ?? 2.03, s.set ?? 0.1];
  const [a, b, y] = [s.x - w / 2, s.x + w / 2, s.y];
  const casing = s.casing ?? 0.1;
  f.box(s.door, a, b, y + 0.02, y + h, -set - 0.045, -set);
  // Stiles and rails stand proud of the leaf, leaving the panels sunk; each panel has a raised field.
  const z = -set + 0.012;
  const stile = 0.115;
  for (const [u, v] of [[a, a + stile], [s.x - 0.05, s.x + 0.05], [b - stile, b]]) f.box(s.door, u!, v!, y + 0.02, y + h, -set, z);
  const rails = [[0.02, 0.24], [0.8, 0.94], [1.55, 1.65], [h - 0.12, h]];
  for (const [lo, hi] of rails)
    for (const [u, v] of [[a + stile, s.x - 0.05], [s.x + 0.05, b - stile]]) f.box(s.door, u!, v!, y + lo!, y + hi!, -set, z);
  for (let k = 0; k < 3; k++)
    for (const [u, v] of [[a + stile, s.x - 0.05], [s.x + 0.05, b - stile]]) {
      const [lo, hi] = [y + rails[k]![1]!, y + rails[k + 1]![0]!];
      if (s.glass && k === 2) glass(f, s.glass, (u! + v!) / 2, lo, v! - u!, hi - lo, -set + 0.004, y, roomNumber());
      else f.box(s.door, u! + 0.035, v! - 0.035, lo + 0.035, hi - 0.035, -set, -set + 0.009);
    }
  // Frame, threshold and casing.
  f.box(s.trim, a - 0.035, a, y, y + h + 0.035, -set - 0.05, -set + 0.05).box(s.trim, b, b + 0.035, y, y + h + 0.035, -set - 0.05, -set + 0.05);
  f.box(s.trim, a, b, y + h, y + h + 0.035, -set - 0.05, -set + 0.05);
  f.box(s.metal, a - 0.035, b + 0.035, y, y + 0.022, -set - 0.05, 0.03);
  if (casing > 0) {
    f.box(s.trim, a - 0.035 - casing, a - 0.035, y, y + h + 0.035, 0, 0.032).box(s.trim, b + 0.035, b + 0.035 + casing, y, y + h + 0.035, 0, 0.032);
    f.box(s.trim, a - 0.035 - casing, b + 0.035 + casing, y + h + 0.035, y + h + 0.035 + casing * 1.3, 0, 0.038);
  }
  for (const v of [0.22, 1.02, h - 0.22]) f.box(s.metal, a, a + 0.012, y + v - 0.05, y + v + 0.05, -set, z + 0.006);
  f.box(s.metal, b - 0.1, b - 0.045, y + 0.95, y + 1.07, z, z + 0.012);
  f.box(s.metal, b - 0.2, b - 0.06, y + 0.995, y + 1.02, z + 0.04, z + 0.062).box(s.metal, b - 0.085, b - 0.06, y + 0.995, y + 1.02, z + 0.012, z + 0.04);
}
/** A pair of glazed French doors with divided lights. */
export function frenchDoors(f: Frame, s: Lights & { x: number; y: number; w: number; h: number; metal: M }) {
  const [a, b, y1] = [s.x - s.w / 2, s.x + s.w / 2, s.y + s.h];
  const room = roomNumber();
  frameOf(f, s.trim, a, b, s.y, y1, 0.05, -0.13, -0.03);
  for (const [u, v, side] of [[a + 0.05, s.x - 0.004, -1], [s.x + 0.004, b - 0.05, 1]] as const) {
    const z = -0.075;
    f.box(s.trim, u, u + 0.1, s.y + 0.05, y1 - 0.05, z - 0.02, z + 0.02).box(s.trim, v - 0.1, v, s.y + 0.05, y1 - 0.05, z - 0.02, z + 0.02);
    f.box(s.trim, u + 0.1, v - 0.1, s.y + 0.05, s.y + 0.27, z - 0.02, z + 0.02).box(s.trim, u + 0.1, v - 0.1, y1 - 0.16, y1 - 0.05, z - 0.02, z + 0.02);
    const [lo, hi, gw] = [s.y + 0.27, y1 - 0.16, v - u - 0.2];
    glass(f, s.glass ?? "home", (u + v) / 2, lo, gw, hi - lo, z, s.floor, room, side * s.w * 0.25);
    f.box(s.trim, (u + v) / 2 - 0.009, (u + v) / 2 + 0.009, lo, hi, z, z + 0.014);
    for (let i = 1; i < 4; i++) f.box(s.trim, u + 0.1, v - 0.1, lo + ((hi - lo) * i) / 4 - 0.009, lo + ((hi - lo) * i) / 4 + 0.009, z, z + 0.012);
    f.box(s.metal, s.x + side * 0.05 - 0.012, s.x + side * 0.05 + 0.012, s.y + 0.95, s.y + 1.1, z + 0.02, z + 0.06);
  }
  f.box(s.metal, a, b, s.y, s.y + 0.025, -0.13, 0.02);
}
/** A flush steel service door in a pressed frame, with a kick plate and closer. */
export function steelDoor(f: Frame, s: { x: number; y: number; w?: number; h?: number; door: M; trim: M; metal: M; set?: number }) {
  const [w, h, set] = [s.w ?? 0.91, s.h ?? 2.13, s.set ?? 0.09];
  const [a, b, y] = [s.x - w / 2, s.x + w / 2, s.y];
  f.box(s.door, a, b, y + 0.015, y + h, -set - 0.044, -set);
  f.box(s.trim, a - 0.075, a, y, y + h + 0.075, -set - 0.05, 0.012).box(s.trim, b, b + 0.075, y, y + h + 0.075, -set - 0.05, 0.012).box(s.trim, a, b, y + h, y + h + 0.075, -set - 0.05, 0.012);
  f.box(s.metal, a + 0.04, b - 0.04, y + 0.05, y + 0.3, -set, -set + 0.003);
  f.box(s.metal, b - 0.19, b - 0.06, y + 1, y + 1.028, -set + 0.045, -set + 0.07).box(s.metal, b - 0.09, b - 0.065, y + 1, y + 1.028, -set, -set + 0.045);
  f.box(s.metal, a + 0.1, a + 0.42, y + h - 0.12, y + h - 0.05, -set, -set + 0.06);
  for (const v of [0.25, 1.07, h - 0.25]) f.box(s.metal, a, a + 0.015, y + v - 0.055, y + v + 0.055, -set, -set + 0.01);
  f.box(s.metal, a - 0.05, b + 0.05, y, y + 0.015, -set - 0.05, 0.03);
}
/** A sectional garage door: hinged panels in tracks, raised fields, and a row of lights. */
export function sectionalDoor(f: Frame, s: Lights & { x: number; y: number; w: number; h: number; door: M; metal: M; lights?: boolean; set?: number }) {
  const set = s.set ?? 0.12;
  const [a, b] = [s.x - s.w / 2, s.x + s.w / 2];
  const sections = 4;
  const sh = s.h / sections;
  const cols = Math.max(2, Math.round(s.w / 1.2));
  const cw = (s.w - 0.1) / cols;
  for (let k = 0; k < sections; k++) {
    const lo = s.y + k * sh;
    f.box(s.door, a, b, lo + 0.006, lo + sh - 0.006, -set - 0.045, -set);
    for (let i = 0; i < cols; i++) {
      const u = a + 0.05 + i * cw;
      if (s.lights && k === sections - 1) {
        frameOf(f, s.trim, u + 0.07, u + cw - 0.07, lo + 0.09, lo + sh - 0.09, 0.03, -set, -set + 0.02);
        glass(f, "home", u + cw / 2, lo + 0.12, cw - 0.2, sh - 0.24, -set + 0.006, s.y, roomNumber());
      } else f.box(s.door, u + 0.09, u + cw - 0.09, lo + 0.1, lo + sh - 0.1, -set, -set + 0.012);
    }
  }
  f.box(s.metal, s.x - 0.09, s.x + 0.09, s.y + sh * 0.75, s.y + sh * 0.75 + 0.03, -set, -set + 0.04);
  f.box(s.trim, a - 0.11, a, s.y, s.y + s.h + 0.11, -set, 0.025).box(s.trim, b, b + 0.11, s.y, s.y + s.h + 0.11, -set, 0.025).box(s.trim, a, b, s.y + s.h, s.y + s.h + 0.11, -set, 0.025);
}
/** A rolling steel door: interlocking slats, guides and the hood over the coil. */
export function rollDoor(f: Frame, s: { x: number; y: number; w: number; h: number; door: M; metal: M; set?: number }) {
  const set = s.set ?? 0.14;
  const [a, b] = [s.x - s.w / 2, s.x + s.w / 2];
  for (let v = 0; v < s.h - 0.01; v += 0.1) {
    const hi = Math.min(v + 0.1, s.h);
    f.quad(s.door, [a, s.y + v, -set], [b, s.y + v, -set], [b, s.y + hi - 0.02, -set + 0.022], [a, s.y + hi - 0.02, -set + 0.022], [0, -0.2, 1]);
    f.quad(s.door, [a, s.y + hi - 0.02, -set + 0.022], [b, s.y + hi - 0.02, -set + 0.022], [b, s.y + hi, -set], [a, s.y + hi, -set], [0, 1, 1]);
  }
  f.box(s.metal, a - 0.09, a + 0.02, s.y, s.y + s.h, -set - 0.02, 0.05).box(s.metal, b - 0.02, b + 0.09, s.y, s.y + s.h, -set - 0.02, 0.05);
  f.box(s.metal, a - 0.12, b + 0.12, s.y + s.h, s.y + s.h + 0.42, -set, 0.22, 0.03);
  f.box(s.metal, a, b, s.y, s.y + 0.07, -set, -set + 0.04);
}

/* ---------- Masonry ---------- */
/** One course of bricks on end, over an opening. Each shows one brick's own face. */
export function soldiers(f: Frame, brick: M, x0: number, x1: number, y: number, h = 0.2, proud = 0.012) {
  const n = Math.max(1, Math.round((x1 - x0) / 0.0677));
  const w = (x1 - x0) / n;
  for (let i = 0; i < n; i++) {
    const g = new THREE.PlaneGeometry(w - 0.009, h).toNonIndexed();
    const p = g.getAttribute("position");
    const uv = g.getAttribute("uv") as THREE.BufferAttribute;
    // The brick surface repeats every 8 bricks along and 24 courses up: pick a brick, lie along it.
    const [du, dv] = [0.2032 * ((i * 3) % 8), 0.13547 * ((i * 5) % 12)];
    for (let k = 0; k < p.count; k++) uv.setXY(k, du + 0.008 + (p.getY(k) / h + 0.5) * 0.185, dv + 0.008 + (p.getX(k) / w + 0.5) * 0.05);
    g.translate(x0 + (i + 0.5) * w, y + h / 2, proud);
    f.put(brick, g, true);
  }
}
/** A stone or precast lintel with a slight keystone when asked. */
export function lintel(f: Frame, stone: M, x: number, y: number, w: number, h = 0.2, key = false) {
  f.box(stone, x - w / 2, x + w / 2, y, y + h, -0.05, 0.022);
  if (key) f.box(stone, x - 0.09, x + 0.09, y - 0.005, y + h + 0.05, 0, 0.042);
}
/** A corbelled brick cornice: courses stepping out, with a row of dentils. */
export function cornice(f: Frame, brick: M, cap: M, x0: number, x1: number, y: number, dentils = true) {
  f.box(brick, x0, x1, y, y + 0.068, -0.02, 0.03);
  if (dentils) for (let x = x0 + 0.05; x < x1 - 0.12; x += 0.22) f.box(brick, x, x + 0.11, y + 0.068, y + 0.204, -0.02, 0.07);
  f.box(brick, x0, x1, y + 0.204, y + 0.272, -0.02, 0.09).box(brick, x0, x1, y + 0.272, y + 0.34, -0.02, 0.125);
  f.box(cap, x0 - 0.02, x1 + 0.02, y + 0.34, y + 0.41, -0.02, 0.17);
}
export interface ParapetSpec {
  wall: M;
  inner: M;
  coping: M;
  height: number;
  thick?: number;
}
/**
 * A parapet round a flat roof, over walls whose outer faces run along the plan loop `loop`
 * (given anticlockwise seen from above, as [x, z]). Its outer face, back and metal coping.
 */
export function parapet(f: Frame, loop: P2[], y: number, s: ParapetSpec) {
  const t = s.thick ?? 0.3;
  const n = loop.length;
  const dir = loop.map((p, i) => new THREE.Vector2(loop[(i + 1) % n]![0] - p[0], loop[(i + 1) % n]![1] - p[1]).normalize());
  // Anticlockwise from above with z toward the viewer: the outward normal of edge d is (-dz, dx).
  const out = (i: number) => new THREE.Vector2(-dir[i]!.y, dir[i]!.x);
  const offset = (by: number) =>
    loop.map((p, i) => {
      const [a, b] = [out((i + n - 1) % n), out(i)];
      const k = by / (1 + a.dot(b));
      return [p[0] + (a.x + b.x) * k, p[1] + (a.y + b.y) * k] as P2;
    });
  const [inner, lip, back] = [offset(-t), offset(0.05), offset(-t - 0.05)];
  const top = y + s.height;
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    const o = out(i);
    const v = (p: P2, h: number): V3 => [p[0], h, p[1]];
    f.quad(s.wall, v(loop[i]!, y), v(loop[j]!, y), v(loop[j]!, top), v(loop[i]!, top), [o.x, 0, o.y]);
    f.quad(s.inner, v(inner[i]!, y - 0.05), v(inner[j]!, y - 0.05), v(inner[j]!, top), v(inner[i]!, top), [-o.x, 0, -o.y]);
    f.quad(s.coping, v(lip[i]!, top + 0.07), v(lip[j]!, top + 0.07), v(back[j]!, top + 0.05), v(back[i]!, top + 0.05), [0, 1, 0]);
    f.quad(s.coping, v(lip[i]!, top - 0.03), v(lip[j]!, top - 0.03), v(lip[j]!, top + 0.07), v(lip[i]!, top + 0.07), [o.x, 0, o.y]);
    f.quad(s.coping, v(back[i]!, top - 0.03), v(back[j]!, top - 0.03), v(back[j]!, top + 0.05), v(back[i]!, top + 0.05), [-o.x, 0, -o.y]);
    f.quad(s.coping, v(lip[i]!, top - 0.03), v(lip[j]!, top - 0.03), v(loop[j]!, top - 0.03), v(loop[i]!, top - 0.03), [0, -1, 0]);
    f.quad(s.coping, v(back[i]!, top - 0.03), v(back[j]!, top - 0.03), v(inner[j]!, top - 0.03), v(inner[i]!, top - 0.03), [0, -1, 0]);
  }
}
/** A flat roof deck covering a plan polygon at height y. */
export function deck(f: Frame, mat: M, loop: P2[], y: number) {
  const faces = THREE.ShapeUtils.triangulateShape(loop.map(([x, z]) => new THREE.Vector2(x, z)), []);
  f.tris(mat, faces.map((t) => t.map((i) => [loop[i]![0], y, loop[i]![1]] as V3)), [0, 1, 0]);
}
/** A brick chimney with corbelled courses, a concrete crown and clay pots. */
export function chimney(f: Frame, brick: M, crown: M, pot: M, x: number, z: number, y0: number, y1: number, w = 0.9, d = 0.6, pots = 2) {
  const [a, b, c, e] = [x - w / 2, x + w / 2, z - d / 2, z + d / 2];
  f.box(brick, a, b, y0, y1 - 0.3, c, e);
  for (const [lo, hi, k] of [[0.3, 0.232, 0.03], [0.232, 0.164, 0.06], [0.164, 0.03, 0.04]]) f.box(brick, a - k!, b + k!, y1 - lo!, y1 - hi!, c - k!, e + k!);
  f.box(crown, a - 0.08, b + 0.08, y1 - 0.03, y1 + 0.06, c - 0.08, e + 0.08, 0.02);
  for (let i = 0; i < pots; i++) {
    const g = turned([[0.085, 0], [0.11, 0.02], [0.09, 0.07], [0.078, 0.34], [0.1, 0.36], [0.098, 0.4], [0.065, 0.4], [0.065, 0.2]], 10);
    g.translate(a + (w * (i + 0.5)) / pots, y1 + 0.05, z);
    f.put(pot, g);
  }
}

/* ---------- Pitched roofs ---------- */
export interface RoofMats {
  top: M;
  under: M;
  edge: M;
}
/**
 * Roof planes of real thickness. Shingle courses run level whatever way a plane faces. Edges that
 * two planes share get a cap; the others get a fascia or rake board.
 */
export function roof(f: Frame, mats: RoofMats, planes: V3[][], thick = 0.18, caps = true) {
  const key = (p: V3) => p.map((v) => Math.round(v * 200)).join(",");
  const edges = new Map<string, number>();
  const edgeKey = (a: V3, b: V3) => [key(a), key(b)].sort().join("|");
  for (const p of planes) p.forEach((a, i) => edges.set(edgeKey(a, p[(i + 1) % p.length]!), (edges.get(edgeKey(a, p[(i + 1) % p.length]!)) ?? 0) + 1));
  const capped = new Set<string>();
  for (const p of planes) {
    const n = new THREE.Vector3();
    // Newell's normal, which does not care about collinear corners.
    p.forEach((a, i) => {
      const b = p[(i + 1) % p.length]!;
      n.x += (a[1] - b[1]) * (a[2] + b[2]);
      n.y += (a[2] - b[2]) * (a[0] + b[0]);
      n.z += (a[0] - b[0]) * (a[1] + b[1]);
    });
    n.normalize();
    if (n.y < 0) n.negate();
    const along = new THREE.Vector3(0, 1, 0).cross(n).normalize();
    if (along.lengthSq() < 0.5) along.set(1, 0, 0);
    const up = n.clone().cross(along);
    const flat = p.map((a) => new THREE.Vector2(along.dot(new THREE.Vector3(...a)), up.dot(new THREE.Vector3(...a))));
    const faces = THREE.ShapeUtils.triangulateShape(flat.slice(), []);
    const uv = (a: V3): P2 => [along.x * a[0] + along.y * a[1] + along.z * a[2], up.x * a[0] + up.y * a[1] + up.z * a[2]];
    const low = (a: V3): V3 => [a[0], a[1] - thick, a[2]];
    f.tris(mats.top, faces.map((t) => t.map((i) => p[i]!)), [n.x, n.y, n.z], uv);
    f.tris(mats.under, faces.map((t) => t.map((i) => low(p[i]!))), [-n.x, -n.y, -n.z]);
    const cx = p.reduce((s, a) => s + a[0], 0) / p.length;
    const cz = p.reduce((s, a) => s + a[2], 0) / p.length;
    p.forEach((a, i) => {
      const b = p[(i + 1) % p.length]!;
      const k = edgeKey(a, b);
      if (edges.get(k)! > 1) {
        if (caps && !capped.has(k)) f.bar(mats.top, [a[0], a[1] + 0.012, a[2]], [b[0], b[1] + 0.012, b[2]], 0.2, 0.045);
        capped.add(k);
        return;
      }
      let [ox, oz] = [b[2] - a[2], a[0] - b[0]];
      if (ox * ((a[0] + b[0]) / 2 - cx) + oz * ((a[2] + b[2]) / 2 - cz) < 0) [ox, oz] = [-ox, -oz];
      f.quad(mats.edge, a, b, low(b), low(a), [ox, 0, oz]);
      // A drip edge of shingle standing just proud of the fascia.
      const k8 = 0.008 / Math.hypot(ox, oz);
      const lip = (c: V3, y: number): V3 => [c[0] + ox * k8, c[1] + y, c[2] + oz * k8];
      f.quad(mats.top, lip(a, 0.012), lip(b, 0.012), lip(b, -0.025), lip(a, -0.025), [ox, 0, oz]);
    });
  }
}
export interface Pitched {
  x0: number;
  x1: number;
  z0: number;
  z1: number;
  /** Height of the wall plate. */
  eave: number;
  /** Rise over run. */
  pitch: number;
  over?: number;
  rake?: number;
  thick?: number;
}
export const rise = (s: Pitched, axis: "x" | "z" = "x") => ((axis === "x" ? s.z1 - s.z0 : s.x1 - s.x0) / 2) * s.pitch;
/** A gable roof with its ridge along `axis`. The gable walls run to `eave + rise` at the middle. */
export function gableRoof(f: Frame, mats: RoofMats, s: Pitched, axis: "x" | "z" = "x") {
  const [o, r, t] = [s.over ?? 0.35, s.rake ?? 0.25, s.thick ?? 0.18];
  // Work with the ridge along u; v is across it.
  const [u0, u1, v0, v1] = axis === "x" ? [s.x0, s.x1, s.z0, s.z1] : [s.z0, s.z1, s.x0, s.x1];
  const at = (u: number, y: number, v: number): V3 => (axis === "x" ? [u, y, v] : [v, y, u]);
  const vm = (v0 + v1) / 2;
  const ye = s.eave + t - o * s.pitch;
  const yr = s.eave + t + ((v1 - v0) / 2) * s.pitch;
  roof(f, mats, [
    [at(u0 - r, ye, v1 + o), at(u1 + r, ye, v1 + o), at(u1 + r, yr, vm), at(u0 - r, yr, vm)],
    [at(u1 + r, ye, v0 - o), at(u0 - r, ye, v0 - o), at(u0 - r, yr, vm), at(u1 + r, yr, vm)],
  ], t);
}
/** A hip roof; the ridge runs along the longer side. */
export function hipRoof(f: Frame, mats: RoofMats, s: Pitched) {
  const [o, t] = [s.over ?? 0.45, s.thick ?? 0.18];
  const [a, b, c, d] = [s.x0 - o, s.x1 + o, s.z0 - o, s.z1 + o];
  const ye = s.eave + t - o * s.pitch;
  const long = b - a >= d - c;
  const half = Math.min(b - a, d - c) / 2;
  const yr = ye + half * s.pitch;
  const r0: V3 = long ? [a + half, yr, (c + d) / 2] : [(a + b) / 2, yr, c + half];
  const r1: V3 = long ? [b - half, yr, (c + d) / 2] : [(a + b) / 2, yr, d - half];
  const [fl, fr, br, bl]: V3[] = [[a, ye, d], [b, ye, d], [b, ye, c], [a, ye, c]] as V3[];
  roof(f, mats, long ? [[fl!, fr!, r1, r0], [br!, bl!, r0, r1], [fr!, br!, r1], [bl!, fl!, r0]] : [[fl!, fr!, r1], [br!, bl!, r0], [fr!, br!, r0, r1], [bl!, fl!, r1, r0]], t);
  return yr;
}
/** A half-round-fronted gutter along a level eave from a to b; `out` points away from the house. */
export function gutter(f: Frame, mat: M, a: V3, b: V3, out: V3) {
  const at = (p: V3, o: number, y: number): V3 => [p[0] + out[0] * o, p[1] + y, p[2] + out[2] * o];
  const section: P2[] = [[0.006, 0], [0.006, -0.095], [0.07, -0.1], [0.125, -0.06], [0.13, 0]];
  for (let i = 0; i + 1 < section.length; i++) {
    const [[o0, y0], [o1, y1]] = [section[i]!, section[i + 1]!];
    const n: V3 = [out[0] * (y0 - y1), o1 - o0, out[2] * (y0 - y1)];
    f.quad(mat, at(a, o0, y0), at(b, o0, y0), at(b, o1, y1), at(a, o1, y1), i === 0 ? [out[0], 0, out[2]] : n);
    // The trough has an outside as well.
    if (i) f.quad(mat, at(a, o0, y0), at(b, o0, y0), at(b, o1, y1), at(a, o1, y1), [-n[0], -n[1], -n[2]]);
  }
  for (const [p, q] of [[a, b], [b, a]] as const) {
    const d: V3 = [p[0] - q[0], 0, p[2] - q[2]];
    f.tris(mat, [1, 2, 3].map((i) => [at(p, ...section[0]!), at(p, ...section[i]!), at(p, ...section[i + 1]!)]), d);
  }
}
/**
 * A rectangular downspout from a gutter outlet at `top` back to the wall point under it,
 * down, and kicked out at the foot, held by two straps. `out` points away from the wall.
 */
export function downspout(f: Frame, mat: M, top: V3, reach: number, out: V3, foot = 0.12) {
  const back = (p: V3, by: number): V3 => [p[0] - out[0] * by, p[1], p[2] - out[2] * by];
  const elbow = back(top, reach);
  const upper: V3 = [elbow[0], top[1] - 0.14 - reach * 0.6, elbow[2]];
  const lower: V3 = [upper[0], foot + 0.18, upper[2]];
  const end: V3 = [upper[0] + out[0] * 0.28, foot, upper[2] + out[2] * 0.28];
  const neck: V3 = [top[0], top[1] - 0.14, top[2]];
  for (const [a, b] of [[top, neck], [neck, upper], [upper, lower], [lower, end]] as const) f.bar(mat, a, b, 0.075, 0.055);
  for (const k of [0.25, 0.75]) {
    const y = lower[1] + (upper[1] - lower[1]) * k;
    f.bar(mat, [upper[0] - out[2] * 0.06, y, upper[2] - out[0] * 0.06], [upper[0] + out[2] * 0.06, y, upper[2] + out[0] * 0.06], 0.09, 0.025);
  }
}
/** A louvred gable vent. */
export function vent(f: Frame, frame: M, dark: M, x: number, y: number, w = 0.6, h = 0.45) {
  frameOf(f, frame, x - w / 2 - 0.06, x + w / 2 + 0.06, y - 0.06, y + h + 0.06, 0.06, 0, 0.045);
  f.box(dark, x - w / 2, x + w / 2, y, y + h, -0.01, 0.006);
  for (let v = y + 0.02; v < y + h - 0.05; v += 0.075) f.quad(frame, [x - w / 2, v + 0.062, 0.008], [x + w / 2, v + 0.062, 0.008], [x + w / 2, v, 0.04], [x - w / 2, v, 0.04], [0, 0.5, 1]);
}

/* ---------- Porches, steps and rails ---------- */
/** A turned porch column with a square plinth and abacus, from y0 to y1. */
export function column(f: Frame, mat: M, x: number, z: number, y0: number, y1: number, r = 0.11, segments = 12) {
  const h = y1 - y0;
  f.box(mat, x - r * 1.45, x + r * 1.45, y0, y0 + 0.09, z - r * 1.45, z + r * 1.45);
  const g = turned([[r * 1.3, 0.09], [r * 1.3, 0.13], [r * 1.08, 0.17], [r, 0.22], [r * 1.01, h * 0.34], [r * 0.82, h - 0.19], [r * 0.98, h - 0.17], [r * 0.84, h - 0.14], [r * 1.25, h - 0.08]], segments);
  g.translate(x, y0, z);
  f.put(mat, g);
  f.box(mat, x - r * 1.4, x + r * 1.4, y1 - 0.08, y1, z - r * 1.4, z + r * 1.4);
}
/** A square column tapering from `foot` to `top` wide. */
export function taperColumn(f: Frame, mat: M, x: number, z: number, y0: number, y1: number, foot = 0.38, top = 0.24) {
  const at = (w: number, y: number): V3[] => [[x - w / 2, y, z + w / 2], [x + w / 2, y, z + w / 2], [x + w / 2, y, z - w / 2], [x - w / 2, y, z - w / 2]];
  const [a, b] = [at(foot, y0 + 0.08), at(top, y1 - 0.08)];
  const out: V3[] = [[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]];
  for (let i = 0; i < 4; i++) f.quad(mat, a[i]!, a[(i + 1) % 4]!, b[(i + 1) % 4]!, b[i]!, out[i]!);
  for (const [w, y] of [[foot + 0.07, y0], [top + 0.07, y1 - 0.08]] as const) f.box(mat, x - w / 2, x + w / 2, y, y + 0.08, z - w / 2, z + w / 2);
}
/** A guard rail with square balusters on a deck at height y, from a to b in plan. */
export function railing(f: Frame, mat: M, a: P2, b: P2, y: number, height = 0.92, gap = 0.13) {
  const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
  if (length < 0.15) return;
  const at = (t: number, h: number): V3 => [a[0] + (b[0] - a[0]) * t, y + h, a[1] + (b[1] - a[1]) * t];
  f.bar(mat, at(0, height - 0.025), at(1, height - 0.025), 0.09, 0.055).bar(mat, at(0, 0.11), at(1, 0.11), 0.055, 0.045);
  const n = Math.max(1, Math.round(length / gap));
  for (let i = 1; i < n; i++) f.rod(mat, at(i / n, 0.11), at(i / n, height - 0.04), 0.036);
  for (const t of [0, 1]) f.bar(mat, at(t, 0), at(t, height + 0.04), 0.09, 0.09);
}
/**
 * Steps down from a landing at height `top` whose front edge is at z, running toward +z.
 * Returns how far they run.
 */
export function steps(f: Frame, tread: M, riser: M, x: number, z: number, top: number, w: number) {
  const n = Math.max(1, Math.round(top / 0.17));
  const r = top / n;
  for (let i = 1; i < n; i++) {
    const y = top - i * r;
    f.box(riser, x - w / 2, x + w / 2, 0, y - 0.04, z + (i - 1) * 0.29, z + i * 0.29);
    f.box(tread, x - w / 2 - 0.025, x + w / 2 + 0.025, y - 0.04, y, z + (i - 1) * 0.29, z + i * 0.29 + 0.025);
  }
  return (n - 1) * 0.29;
}
/** A handrail on posts following points given at walking level. */
export function handrail(f: Frame, mat: M, line: V3[], height = 0.9) {
  for (let i = 0; i + 1 < line.length; i++) {
    const [a, b] = [line[i]!, line[i + 1]!];
    for (const h of [height, height * 0.55]) f.bar(mat, [a[0], a[1] + h, a[2]], [b[0], b[1] + h, b[2]], 0.045, 0.045);
    const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[2] - a[2]) / 1.5));
    for (let k = 0; k <= n; k++) {
      const p: V3 = [a[0] + ((b[0] - a[0]) * k) / n, a[1] + ((b[1] - a[1]) * k) / n, a[2] + ((b[2] - a[2]) * k) / n];
      f.bar(mat, p, [p[0], p[1] + height, p[2]], 0.045, 0.045);
    }
  }
}
/**
 * An accessible ramp no steeper than 1 in 12 from the ground at x0 to a landing height `top`,
 * `w` wide with its middle at z, with curbs and handrails both sides.
 */
export function ramp(f: Frame, slab: M, rail: M, x0: number, z: number, top: number, w: number, dir: 1 | -1) {
  const x1 = x0 + dir * top * 12;
  const [a, b] = [z - w / 2, z + w / 2];
  f.quad(slab, [x0, 0.005, a], [x1, top, a], [x1, top, b], [x0, 0.005, b], [0, 1, 0]);
  for (const [s, out] of [[a, -1], [b, 1]] as const) f.tris(slab, [[[x0, 0, s], [x1, 0, s], [x1, top, s]]], [0, 0, out]);
  for (const s of [a + 0.05, b - 0.05]) {
    f.bar(slab, [x0, 0.04, s], [x1, top + 0.04, s], 0.1, 0.08);
    handrail(f, rail, [[x0, 0, s], [x1, top, s]]);
  }
  return x1;
}

/* ---------- Lamps, bollards, letters ---------- */
/** A wall lantern: backplate, arm, glazed lamp and cap. */
export function wallLamp(f: Frame, metal: M, x: number, y: number) {
  f.box(metal, x - 0.06, x + 0.06, y - 0.12, y + 0.12, 0, 0.025).box(metal, x - 0.02, x + 0.02, y + 0.06, y + 0.1, 0.025, 0.11);
  f.box(stuff.lamp("#ffd9a0", 2.2), x - 0.055, x + 0.055, y - 0.09, y + 0.07, 0.065, 0.165);
  f.box(metal, x - 0.085, x + 0.085, y + 0.07, y + 0.105, 0.035, 0.195).box(metal, x - 0.065, x + 0.065, y - 0.115, y - 0.09, 0.055, 0.175);
}
export function bollard(f: Frame, mat: M, x: number, z: number, h = 1) {
  const g = turned([[0.09, 0], [0.085, h - 0.04], [0.06, h], [0, h]], 10);
  g.translate(x, 0, z);
  f.put(mat, g);
}
/* Stroke letters on a grid 4 wide and 6 high. */
const strokes: Record<string, string> = {
  A: "00 04 16 36 44 40,03 43",
  B: "00 06 36 45 44 33 03,33 42 41 30 00",
  C: "45 36 16 05 01 10 30 41",
  D: "00 06 26 44 42 20 00",
  E: "40 00 06 46,03 33",
  F: "00 06 46,03 33",
  G: "45 36 16 05 01 10 30 41 43 23",
  H: "00 06,40 46,03 43",
  I: "10 30,16 36,20 26",
  K: "00 06,46 02,13 40",
  L: "06 00 40",
  M: "00 06 23 46 40",
  N: "00 06 40 46",
  O: "10 01 05 16 36 45 41 30 10",
  P: "00 06 36 45 44 33 03",
  R: "00 06 36 45 44 33 03,23 40",
  S: "45 36 16 05 04 13 33 42 41 30 10 01",
  T: "06 46,26 20",
  U: "06 01 10 30 41 46",
  W: "06 10 23 30 46",
  X: "00 46,06 40",
  Y: "06 23 46,23 20",
};
/** Dimensional letters centred on x, standing on y, `height` tall, proud of the face at z = 0. */
export function letters(f: Frame, mat: M, text: string, x: number, y: number, height: number, depth = 0.04) {
  const unit = height / 6;
  const advance = unit * 5.6;
  const t = unit * 0.82;
  let left = x - (text.length * advance - unit * 1.6) / 2;
  for (const ch of text) {
    for (const stroke of strokes[ch]?.split(",") ?? []) {
      const at = stroke.split(" ").map((p) => [left + Number(p[0]) * unit, y + Number(p[1]) * unit] as P2);
      for (let i = 0; i + 1 < at.length; i++) {
        const [a, b] = [at[i]!, at[i + 1]!];
        const length = Math.hypot(b[0] - a[0], b[1] - a[1]);
        const g = box(length + t * 0.8, t, depth - i * 0.0007, 0);
        g.rotateZ(Math.atan2(b[1] - a[1], b[0] - a[0]));
        g.translate((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, depth / 2);
        f.put(mat, g);
      }
    }
    left += advance;
  }
}

/* ---------- Roof plant ---------- */
export interface Plant {
  case: M;
  dark: M;
  metal: M;
}
/** A condenser fan: guard rings and spokes over pitched blades in a shallow well. */
export function fan(f: Frame, p: Plant, x: number, y: number, z: number, r: number) {
  const disc = turned([[r + 0.04, 0], [r + 0.04, 0.1], [r, 0.1], [r, 0.004], [0, 0.004]], 20);
  disc.translate(x, y, z);
  f.put(p.dark, disc);
  for (let i = 0; i < 5; i++) {
    const a = (i * TAU) / 5;
    const at = (radius: number, turn: number, h: number): V3 => [x + radius * Math.cos(a + turn), y + h, z + radius * Math.sin(a + turn)];
    f.quad(p.metal, at(0.07, -0.3, 0.02), at(r * 0.92, -0.25, 0.015), at(r * 0.92, 0.45, 0.075), at(0.07, 0.5, 0.075), [0, 1, 0]);
  }
  const hub = turned([[0.09, 0], [0.085, 0.09], [0, 0.1]], 10);
  hub.translate(x, y, z);
  f.put(p.metal, hub);
  for (const k of [0.45, 0.75, 1]) {
    const ring = new THREE.TorusGeometry(r * k, 0.008, 3, 24);
    ring.rotateX(Math.PI / 2);
    ring.translate(x, y + 0.13, z);
    f.put(p.dark, ring.toNonIndexed());
  }
  for (let i = 0; i < 8; i++) {
    const a = (i * TAU) / 8;
    f.bar(p.dark, [x + 0.06 * Math.cos(a), y + 0.135, z + 0.06 * Math.sin(a)], [x + (r + 0.02) * Math.cos(a), y + 0.12, z + (r + 0.02) * Math.sin(a)], 0.012, 0.012);
  }
}
/** Rows of louvres on a face of a frame. */
export function louvres(f: Frame, mat: M, dark: M, x0: number, x1: number, y0: number, y1: number, pitch = 0.11) {
  f.box(dark, x0, x1, y0, y1, -0.02, 0.004);
  for (let v = y0 + 0.02; v + pitch * 0.8 <= y1; v += pitch) f.quad(mat, [x0, v + pitch * 0.8, 0.008], [x1, v + pitch * 0.8, 0.008], [x1, v, pitch * 0.55], [x0, v, pitch * 0.55], [0, 0.6, 1]);
  frameOf(f, mat, x0 - 0.05, x1 + 0.05, y0 - 0.05, y1 + 0.05, 0.05, 0, pitch * 0.6);
}
/** A packaged rooftop unit on its curb, about `w` by 2 m: coil louvres, access panels, condenser fans. */
export function rtu(f: Frame, p: Plant, x: number, y: number, z: number, w = 3.2, d = 1.9) {
  const g = f.sub(x, y, z);
  g.box(p.metal, -w / 2 + 0.1, w / 2 - 0.1, 0, 0.3, -d / 2 + 0.1, d / 2 - 0.1);
  g.box(p.dark, -w / 2 - 0.02, w / 2 + 0.02, 0.3, 0.4, -d / 2 - 0.02, d / 2 + 0.02);
  g.box(p.case, -w / 2, w / 2, 0.4, 1.55, -d / 2, d / 2, 0.025);
  const front = g.sub(0, 0, d / 2);
  louvres(front, p.case, p.dark, w * 0.08, w * 0.44, 0.55, 1.4, 0.085);
  for (const [a, b] of [[-0.45, -0.19], [-0.17, 0.04]]) {
    front.box(p.case, w * a!, w * b!, 0.5, 1.46, 0, 0.015);
    front.box(p.dark, w * b! - 0.1, w * b! - 0.06, 0.9, 1.08, 0.015, 0.045);
  }
  louvres(g.sub(w / 2, 0, 0, Math.PI / 2), p.case, p.dark, -d * 0.36, d * 0.36, 0.55, 1.4, 0.085);
  louvres(g.sub(0, 0, -d / 2, Math.PI), p.case, p.dark, -w * 0.4, w * 0.4, 0.55, 1.4, 0.12);
  // Two fans side by side, 0.26 of the width apart, each with its guard.
  const r = Math.min(d * 0.32, w * 0.13 - 0.04);
  for (const k of [0.06, 0.32]) fan(g, p, w * k, 1.55, 0, r);
  g.box(p.case, -w * 0.45, -w * 0.18, 1.55, 1.72, -d * 0.35, d * 0.35, 0.02);
}
/** A sheet-metal duct along straight runs, with joint flanges and stands. */
export function duct(f: Frame, mat: M, line: V3[], w = 0.55, h = 0.4, floor?: number) {
  for (let i = 0; i + 1 < line.length; i++) {
    const [a, b] = [new THREE.Vector3(...line[i]!), new THREE.Vector3(...line[i + 1]!)];
    const d = b.clone().sub(a);
    const length = d.length();
    d.normalize();
    const lo = a.clone().addScaledVector(d, -w / 2);
    const hi = b.clone().addScaledVector(d, w / 2);
    f.bar(mat, lo.toArray(), hi.toArray(), w, h);
    for (let s = 0.6; s < length - 0.3; s += 1.2) {
      const c = a.clone().addScaledVector(d, s);
      f.bar(mat, c.clone().addScaledVector(d, -0.02).toArray(), c.clone().addScaledVector(d, 0.02).toArray(), w + 0.05, h + 0.05);
      if (floor !== undefined && Math.abs(d.y) < 0.1) f.box(mat, c.x - 0.05, c.x + 0.05, floor, c.y - h / 2, c.z - 0.05, c.z + 0.05);
    }
  }
}
/** A mushroom exhaust fan on a curb. */
export function exhaustFan(f: Frame, p: Plant, x: number, y: number, z: number, r = 0.35) {
  f.box(p.metal, x - r * 0.9, x + r * 0.9, y, y + 0.28, z - r * 0.9, z + r * 0.9);
  const g = turned([[r * 0.65, 0.28], [r * 0.65, 0.42], [r * 1.1, 0.45], [r, 0.56], [r * 0.6, 0.7], [0, 0.74]], 16);
  g.translate(x, y, z);
  f.put(p.case, g);
}
/** A roof access hatch with its lid, hinge and handle. */
export function hatch(f: Frame, p: Plant, x: number, y: number, z: number) {
  f.box(p.metal, x - 0.5, x + 0.5, y, y + 0.3, z - 0.55, z + 0.55);
  f.box(p.case, x - 0.56, x + 0.56, y + 0.3, y + 0.39, z - 0.61, z + 0.61, 0.02);
  f.box(p.dark, x - 0.45, x + 0.45, y + 0.39, y + 0.41, z - 0.6, z - 0.54).box(p.dark, x - 0.1, x + 0.1, y + 0.39, y + 0.43, z + 0.45, z + 0.49);
}
/** A round stack or vent pipe with a rain cap. */
export function stack(f: Frame, p: Plant, x: number, y: number, z: number, r: number, h: number, cap = true) {
  const g = turned([[r * 1.8, 0], [r * 1.1, 0.12], [r, 0.14], [r, h], [r * 0.85, h], [r * 0.85, h - 0.1]], 12);
  g.translate(x, y, z);
  f.put(p.metal, g);
  if (!cap) return;
  const c = turned([[r * 1.7, h + 0.12], [r * 0.2, h + 0.26], [0, h + 0.27]], 12);
  c.translate(x, y, z);
  f.put(p.metal, c);
  for (const s of [-1, 1]) f.box(p.dark, x + s * r * 0.9 - 0.008, x + s * r * 0.9 + 0.008, y + h - 0.05, y + h + 0.16, z - 0.008, z + 0.008);
}
