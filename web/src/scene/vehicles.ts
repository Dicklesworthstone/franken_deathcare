/**
 * Road vehicles. Metres, y up, the vehicle faces +z, origin on the ground at the middle of the
 * wheelbase; its left side (the driver's) is +x.
 *
 * A body is one surface: cross-sections along the length, closed by a rounded nose and tail. Windows,
 * panel gaps, wheel arches and lamps are then cut out of that surface along exact curves, so that a
 * highlight runs unbroken from panel to panel.
 */
import * as THREE from "three";
import { Assembly, box, mapped, rod, shaded, turned, type V3 } from "./kit";
import { stuff } from "./stuff";

type P2 = [number, number];
const TAU = Math.PI * 2;
const clamp = (x: number, a: number, b: number) => Math.min(b, Math.max(a, x));
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const ease = (t: number) => {
  const c = clamp(t, 0, 1);
  return c * c * (3 - 2 * c);
};

/** A smooth curve through [at, value] pairs that never overshoots them (Fritsch and Carlson). */
function curve(list: P2[]) {
  const n = list.length;
  const slope = list.slice(1).map((p, i) => (p[1] - list[i]![1]) / (p[0] - list[i]![0]));
  const m = list.map((_, i) => (i === 0 ? slope[0]! : i === n - 1 ? slope[n - 2]! : slope[i - 1]! * slope[i]! <= 0 ? 0 : (2 * slope[i - 1]! * slope[i]!) / (slope[i - 1]! + slope[i]!)));
  return (x: number) => {
    if (x <= list[0]![0]) return list[0]![1];
    if (x >= list[n - 1]![0]) return list[n - 1]![1];
    let i = 0;
    while (x > list[i + 1]![0]) i++;
    const [x0, y0] = list[i]!;
    const [x1, y1] = list[i + 1]!;
    const h = x1 - x0;
    const t = (x - x0) / h;
    return y0 * (1 + 2 * t) * (1 - t) ** 2 + m[i]! * h * t * (1 - t) ** 2 + y1 * t * t * (3 - 2 * t) + m[i + 1]! * h * t * t * (t - 1);
  };
}
/** Signed distance to a polygon: negative inside. */
function inside(poly: P2[], a: number, b: number) {
  let d = Infinity;
  let odd = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [ax, ay] = poly[j]!;
    const [bx, by] = poly[i]!;
    const [ex, ey] = [bx - ax, by - ay];
    const t = clamp(((a - ax) * ex + (b - ay) * ey) / (ex * ex + ey * ey || 1), 0, 1);
    d = Math.min(d, Math.hypot(a - ax - ex * t, b - ay - ey * t));
    if (ay > b !== by > b && a < ax + ((b - ay) / (by - ay)) * ex) odd = !odd;
  }
  return odd ? -d : d;
}

/** A round bar through the points, with only as many rings along it as its bends need. */
function tube(points: V3[], r: number, sides = 8, closed = false, tension = 0.5, per = 2) {
  const list = points.map((p) => new THREE.Vector3(...p));
  const path = list.length === 2 ? new THREE.LineCurve3(list[0]!, list[1]!) : new THREE.CatmullRomCurve3(list, closed, "catmullrom", tension);
  const g = new THREE.TubeGeometry(path, list.length === 2 ? 1 : (list.length - 1) * per, r, sides, closed);
  return mapped(g.toNonIndexed());
}

/** A rounded pod: a ball squared off toward a box. */
function pod(w: number, h: number, d: number, rings: number) {
  const g = new THREE.SphereGeometry(1, rings * 2, rings);
  const p = g.getAttribute("position") as THREE.BufferAttribute;
  const square = (v: number) => Math.sign(v) * Math.abs(v) ** 0.55;
  for (let i = 0; i < p.count; i++) p.setXYZ(i, (square(p.getX(i)) * w) / 2, (square(p.getY(i)) * h) / 2, (square(p.getZ(i)) * d) / 2);
  g.computeVertexNormals();
  const flat = g.toNonIndexed();
  g.dispose();
  return mapped(shaded(flat, 1.2));
}

/* ---------- What a body is ---------- */
export interface Spec {
  wheelbase: number;
  track: [front: number, rear: number];
  tyre: { radius: number; width: number; rim: number };
  /** Where the cross-sections stop; the nose and tail bulge on from there. */
  ends: [rear: number, front: number];
  /** How far the nose and tail stand out, by height. */
  nose: P2[];
  tail: P2[];
  /** By position along the length: roof line, lower edge, window sill, top of the side glass, half width. */
  top: P2[];
  sill: P2[];
  belt: P2[];
  cant: P2[];
  half: P2[];
  /** Side windows as outlines in [z, y]; `dark` ones are privacy glass. */
  windows: { at: P2[]; dark?: boolean }[];
  /** Screens seen from above, as outlines in [x, z]. */
  screens: { at: P2[]; dark?: boolean }[];
  /** Door shut lines on the sides, [z, y]. */
  doors: P2[][];
  handles: P2[];
  /** Bonnet or boot lids seen from above, [x, z]. */
  lids: P2[][];
  /** Front features in [x, y] for the left side; the right is its mirror. */
  head: P2[];
  grille: P2[];
  /** Rear features in [x, y] for the left side. */
  tailLamp: P2[];
  rearGlass?: P2[];
  /** The opening door or hatch at the back, [x, y] for the left half. */
  hatch?: P2[];
  /** Painted black below this height. */
  apron: number;
  mirror: [z: number, y: number];
  fuel?: P2;
}

export const vanSpec: Spec = {
  wheelbase: 3.03,
  track: [1.6, 1.61],
  tyre: { radius: 0.352, width: 0.225, rim: 0.216 },
  ends: [-2.59, 2.35],
  nose: [[0.2, 0.04], [0.3, 0.1], [0.42, 0.115], [0.6, 0.115], [0.66, 0.085], [0.8, 0.075], [0.9, 0.04], [0.96, 0]],
  tail: [[0.34, 0.05], [0.45, 0.095], [0.6, 0.095], [0.66, 0.05], [1.05, 0.062], [1.4, 0.048], [1.62, 0.02], [1.74, 0]],
  top: [[-2.59, 1.655], [-2.42, 1.715], [-1.6, 1.737], [-0.3, 1.737], [0.35, 1.722], [0.74, 1.675], [1.0, 1.54], [1.25, 1.37], [1.57, 1.152], [1.72, 1.122], [2.0, 1.068], [2.2, 1.005], [2.35, 0.94]],
  sill: [[-2.59, 0.38], [-2.2, 0.31], [-1.0, 0.265], [1.0, 0.265], [2.1, 0.25], [2.35, 0.25]],
  belt: [[-2.59, 1.19], [-1.0, 1.165], [0.3, 1.145], [1.3, 1.11], [1.6, 1.08], [2.0, 0.99], [2.35, 0.87]],
  cant: [[-2.59, 1.6], [-2.3, 1.645], [-0.3, 1.65], [0.4, 1.64], [0.74, 1.6], [1.0, 1.47], [1.25, 1.31], [1.55, 1.12], [2.35, 0.9]],
  half: [[-2.59, 0.875], [-2.35, 0.935], [-1.6, 0.96], [0.8, 0.96], [1.6, 0.955], [2.05, 0.925], [2.25, 0.87], [2.35, 0.82]],
  windows: [
    { at: [[0.36, 1.19], [1.36, 1.165], [1.03, 1.42], [0.82, 1.55], [0.66, 1.592], [0.36, 1.6]] },
    { at: [[-0.86, 1.21], [-0.82, 1.195], [0.19, 1.19], [0.21, 1.215], [0.21, 1.575], [0.18, 1.6], [-0.82, 1.6], [-0.86, 1.575]], dark: true },
    { at: [[-2.33, 1.245], [-2.27, 1.22], [-1.05, 1.21], [-1.02, 1.235], [-1.02, 1.575], [-1.05, 1.6], [-2.17, 1.595], [-2.23, 1.565]], dark: true },
  ],
  screens: [{ at: [[0, 1.54], [0.45, 1.53], [0.745, 1.48], [0.685, 1.1], [0.64, 0.86], [0.4, 0.83], [0, 0.82], [-0.4, 0.83], [-0.64, 0.86], [-0.685, 1.1], [-0.745, 1.48], [-0.45, 1.53]] }],
  doors: [
    [[0.3, 0.42], [1.02, 0.42], [1.08, 0.6], [1.18, 0.72], [1.35, 0.84], [1.47, 0.95], [1.49, 1.12], [1.04, 1.47], [0.76, 1.63], [0.55, 1.655], [0.3, 1.66]],
    [[-0.95, 0.42], [0.27, 0.42], [0.27, 1.66], [-0.95, 1.66]],
  ],
  handles: [[0.43, 1.04], [0.14, 1.04]],
  lids: [[[0, 1.66], [0.6, 1.655], [0.73, 1.72], [0.745, 2.0], [0.68, 2.24], [0.52, 2.315], [0, 2.335], [-0.52, 2.315], [-0.68, 2.24], [-0.745, 2.0], [-0.73, 1.72], [-0.6, 1.655]]],
  head: [[0.49, 0.76], [0.62, 0.745], [0.8, 0.775], [0.93, 0.87], [0.9, 0.9], [0.72, 0.89], [0.52, 0.855]],
  grille: [[-0.2, 0.69], [0.4, 0.69], [0.44, 0.73], [0.45, 0.84], [0.42, 0.865], [-0.2, 0.865]],
  tailLamp: [[0.792, 0.86], [1.1, 0.86], [1.1, 1.5], [0.792, 1.5]],
  rearGlass: [[-0.2, 1.2], [0.62, 1.2], [0.67, 1.24], [0.64, 1.54], [0.59, 1.575], [-0.2, 1.585]],
  hatch: [[-0.2, 0.665], [0.71, 0.665], [0.76, 0.72], [0.76, 1.5], [0.68, 1.62], [0.6, 1.645], [-0.2, 1.655]],
  apron: 0.4,
  mirror: [1.33, 1.17],
  fuel: [-2.02, 0.86],
};

/* ---------- The surface ---------- */
export interface Detail {
  /** Spacing of the cross-sections along the length. */
  step: number;
  /** Points along each of the seven spans of the half section. */
  spans: number[];
  /** Divisions across the nose and tail, per side. */
  across: number;
}
const fine: Detail = { step: 0.08, spans: [2, 3, 2, 3, 5, 3, 6], across: 11 };
const medium: Detail = { step: 0.095, spans: [2, 3, 2, 2, 4, 3, 5], across: 8 };
const parked: Detail = { step: 0.22, spans: [1, 2, 1, 2, 3, 2, 2], across: 4 };
const distant: Detail = { step: 0.21, spans: [1, 2, 2, 1, 3, 2, 3], across: 5 };

export function shapeOf(s: Spec) {
  const [top, sill, belt, cant, half] = [s.top, s.sill, s.belt, s.cant, s.half].map(curve) as [ReturnType<typeof curve>, ReturnType<typeof curve>, ReturnType<typeof curve>, ReturnType<typeof curve>, ReturnType<typeof curve>];
  const arches = [s.wheelbase / 2, -s.wheelbase / 2];
  const arch = s.tyre.radius + 0.072;
  /** The eight points that fix a half section, from the lower edge to the middle of the roof. */
  const keys = (z: number): P2[] => {
    const t = top(z);
    const w = half(z);
    const low = sill(z);
    const b = Math.min(belt(z), t - 0.075);
    const c = clamp(cant(z), b + 0.022, t - 0.032);
    const shoulder = b - 0.13;
    // How far this section has a glasshouse, as against a bonnet.
    const f = ease((c - b - 0.04) / 0.34);
    const x5 = lerp(w * 0.8, w - 0.045 - (c - b) * 0.23, f);
    const x6 = lerp(w * 0.55, x5 - 0.1, f);
    const y6 = clamp(lerp(t - 0.013, c + 0.062, f), c + 0.008, t - 0.006);
    return [[w - 0.105, low], [w - 0.026, low + 0.1], [w, lerp(low, shoulder, 0.56)], [w - 0.008, shoulder], [w - 0.036, b], [x5, c], [x6, y6], [0, t]];
  };
  const flare = (x: number, y: number, z: number) => {
    let out = 0;
    for (const a of arches) out = Math.max(out, Math.exp(-(((Math.hypot(z - a, y - s.tyre.radius) - arch - 0.028) / 0.045) ** 2)));
    return x + 0.012 * out * ease((x - 0.6) / 0.2);
  };
  /** The half section at z: points from the lower edge up and over to the middle. */
  const section = (z: number, spans: number[]): P2[] => {
    const k = keys(z);
    const out: P2[] = [];
    const tangent = (i: number): P2 => {
      const a = k[Math.max(0, i - 1)]!;
      const b = k[Math.min(k.length - 1, i + 1)]!;
      // The roof arrives level at the middle.
      if (i === k.length - 1) return [(b[0] - a[0]) * 1.1, 0];
      return [(b[0] - a[0]) / 2, (b[1] - a[1]) / 2];
    };
    for (let i = 0; i + 1 < k.length; i++) {
      const [p, q] = [k[i]!, k[i + 1]!];
      const chord = Math.hypot(q[0] - p[0], q[1] - p[1]);
      const unit = (v: P2): P2 => {
        const l = Math.hypot(...v) || 1;
        const keep = Math.min(l, chord * 1.1);
        return [(v[0] / l) * keep, (v[1] / l) * keep];
      };
      const [m, n] = [unit(tangent(i)), unit(tangent(i + 1))];
      const count = spans[i]!;
      for (let j = i ? 1 : 0; j <= count; j++) {
        const u = j / count;
        const [h0, h1, h2, h3] = [2 * u ** 3 - 3 * u * u + 1, u ** 3 - 2 * u * u + u, -2 * u ** 3 + 3 * u * u, u ** 3 - u * u];
        const y = h0 * p[1] + h1 * m[1] + h2 * q[1] + h3 * n[1];
        const x = h0 * p[0] + h1 * m[0] + h2 * q[0] + h3 * n[0];
        out.push([flare(Math.max(0, x), y, z), y]);
      }
    }
    return out;
  };
  const full = [6, 8, 8, 6, 10, 8, 14];
  /** Half width of the body at a height. */
  const sideAt = (z: number, y: number) => {
    const list = section(z, full);
    for (let i = 1; i < list.length; i++) if (list[i]![1] >= y) return lerp(list[i - 1]![0], list[i]![0], clamp((y - list[i - 1]![1]) / (list[i]![1] - list[i - 1]![1] || 1), 0, 1));
    return list.at(-1)![0];
  };
  /** Height of the upper surface at a distance from the middle. */
  const roofAt = (x: number, z: number) => {
    const list = section(z, full).reverse();
    for (let i = 1; i < list.length; i++) if (list[i]![0] >= Math.abs(x)) return lerp(list[i - 1]![1], list[i]![1], clamp((Math.abs(x) - list[i - 1]![0]) / (list[i]![0] - list[i - 1]![0] || 1), 0, 1));
    return list.at(-1)![1];
  };
  const bulge = { front: curve(s.nose), back: curve(s.tail) };
  /** How far along z the nose (or tail) reaches at a point of its face. */
  const faceAt = (front: boolean, x: number, y: number) => {
    let z = s.ends[front ? 1 : 0];
    const w = sideAt(z, y) || 0.01;
    // Wider than the last section: the point is round the corner, on the side of the body.
    if (Math.abs(x) >= w * 0.985) {
      let [near, far] = [z, front ? z - 0.7 : z + 0.7];
      for (let i = 0; i < 14; i++) {
        const mid = (near + far) / 2;
        if (sideAt(mid, y) * 0.985 > Math.abs(x)) far = mid;
        else near = mid;
      }
      return far;
    }
    const out = (front ? bulge.front : bulge.back)(y) * Math.sqrt(Math.max(0, 1 - Math.min(1, Math.abs(x) / w) ** 3));
    return front ? z + out : z - out;
  };
  /** A point of the nose (or tail), either side of the middle, and which way the surface faces there. */
  const onFace = (front: boolean, x: number, y: number): { at: V3; out: V3 } => {
    const d = 0.012;
    const w = Math.abs(x);
    const z = faceAt(front, w, y);
    const way = front ? 1 : -1;
    const n = [(-way * (faceAt(front, w + d, y) - faceAt(front, w - d, y))) / (2 * d), (-way * (faceAt(front, w, y + d) - faceAt(front, w, y - d))) / (2 * d), way] as const;
    const l = Math.hypot(...n);
    return { at: [x, y, z], out: [(Math.sign(x) * n[0]) / l, n[1] / l, n[2] / l] };
  };
  return { section, sideAt, roofAt, faceAt, onFace, bulge, top, arches, arch };
}
type Shape = ReturnType<typeof shapeOf>;

/* ---------- Triangles with their normals, and cutting them along curves ---------- */
interface Corner {
  p: V3;
  n: V3;
}
type Tri = [Corner, Corner, Corner];
type Field = (c: Corner) => number;

function skin(s: Spec, shape: Shape, d: Detail): Tri[] {
  const [rear, front] = s.ends;
  const count = Math.ceil((front - rear) / d.step);
  // Sections crowd toward both ends, where the body turns fastest.
  const zs = Array.from({ length: count + 1 }, (_, i) => {
    const t = i / count;
    return lerp(rear, front, lerp(t, ease(t), 0.35));
  });
  const rows = zs.map((z) => shape.section(z, d.spans));
  const out: number[] = [];
  const tri = (a: V3, b: V3, c: V3) => {
    const [ux, uy, uz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const [vx, vy, vz] = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    if (Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx) > 2e-8) out.push(...a, ...b, ...c);
  };
  const quad = (a: V3, b: V3, c: V3, e: V3, side: number) => {
    const m = (p: V3): V3 => [p[0] * side, p[1], p[2]];
    if (side > 0) (tri(a, b, c), tri(a, c, e));
    else (tri(m(a), m(c), m(b)), tri(m(a), m(e), m(c)));
  };
  const n = rows[0]!.length;
  for (const side of [1, -1]) {
    for (let i = 0; i + 1 < rows.length; i++) {
      const at = (k: number, j: number): V3 => [rows[k]![j]![0], rows[k]![j]![1], zs[k]!];
      for (let j = 0; j + 1 < n; j++) quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), side);
    }
    for (const end of [1, -1]) {
      const section = end > 0 ? rows.at(-1)! : rows[0]!;
      const z = end > 0 ? front : rear;
      const out = end > 0 ? shape.bulge.front : shape.bulge.back;
      const at = (i: number, j: number): V3 => {
        const [x, y] = section[j]!;
        const q = ((i / d.across) * Math.PI) / 2;
        return [x * Math.cos(q) ** (2 / 3), y, z + end * out(y) * Math.sin(q)];
      };
      for (let i = 0; i < d.across; i++)
        for (let j = 0; j + 1 < n; j++) {
          if (end > 0) quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), side);
          else quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1), side);
        }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(out), 3));
  const smooth = shaded(g, 1.25);
  const p = smooth.getAttribute("position").array as Float32Array;
  const nn = smooth.getAttribute("normal").array as Float32Array;
  const corner = (i: number): Corner => ({ p: [p[i]!, p[i + 1]!, p[i + 2]!], n: [nn[i]!, nn[i + 1]!, nn[i + 2]!] });
  return Array.from({ length: p.length / 9 }, (_, i) => [corner(i * 9), corner(i * 9 + 3), corner(i * 9 + 6)] as Tri);
}

/** Splits triangles where `f` changes sign. The rim is the line between the two sides. */
function cut(tris: Tri[], f: Field): { in: Tri[]; out: Tri[]; rim: [Corner, Corner][] } {
  const inner: Tri[] = [];
  const outer: Tri[] = [];
  const rim: [Corner, Corner][] = [];
  const between = (a: Corner, b: Corner, t: number): Corner => ({ p: [0, 1, 2].map((i) => lerp(a.p[i]!, b.p[i]!, t)) as V3, n: [0, 1, 2].map((i) => lerp(a.n[i]!, b.n[i]!, t)) as V3 });
  for (const tri of tris) {
    const v = tri.map(f);
    const below = v.map((x) => x < 0);
    if (below.every(Boolean)) inner.push(tri);
    else if (!below.some(Boolean)) outer.push(tri);
    else {
      // Turn the triangle so that the corner on its own comes first.
      const lone = below.filter(Boolean).length === 1 ? below.indexOf(true) : below.indexOf(false);
      const [a, b, c] = [tri[lone]!, tri[(lone + 1) % 3]!, tri[(lone + 2) % 3]!];
      const [va, vb, vc] = [v[lone]!, v[(lone + 1) % 3]!, v[(lone + 2) % 3]!];
      const ab = between(a, b, va / (va - vb));
      const ac = between(a, c, va / (va - vc));
      const [mine, theirs] = below[lone] ? [inner, outer] : [outer, inner];
      mine.push([a, ab, ac]);
      theirs.push([ab, b, c], [ab, c, ac]);
      rim.push([ab, ac]);
    }
  }
  return { in: inner, out: outer, rim };
}
/** Halves the triangles along a curve until none is longer than `size`, so that the cut follows it. */
function refine(tris: Tri[], f: Field, size: number): Tri[] {
  const out: Tri[] = [];
  const long = (a: Corner, b: Corner) => Math.hypot(a.p[0] - b.p[0], a.p[1] - b.p[1], a.p[2] - b.p[2]);
  const todo = [...tris];
  while (todo.length) {
    const t = todo.pop()!;
    const edges = [long(t[0], t[1]), long(t[1], t[2]), long(t[2], t[0])];
    const i = edges.indexOf(Math.max(...edges));
    const centre: Corner = { p: [0, 1, 2].map((k) => (t[0].p[k]! + t[1].p[k]! + t[2].p[k]!) / 3) as V3, n: [0, 1, 2].map((k) => (t[0].n[k]! + t[1].n[k]! + t[2].n[k]!) / 3) as V3 };
    if (edges[i]! <= size || Math.abs(f(centre)) > edges[i]! * 0.6) {
      out.push(t);
      continue;
    }
    const [a, b, c] = [t[i]!, t[(i + 1) % 3]!, t[(i + 2) % 3]!];
    const mid: Corner = { p: [0, 1, 2].map((k) => (a.p[k]! + b.p[k]!) / 2) as V3, n: [0, 1, 2].map((k) => (a.n[k]! + b.n[k]!) / 2) as V3 };
    todo.push([a, mid, c], [mid, b, c]);
  }
  return out;
}
/** The wall of a recess: a band from its rim inward by `depth`, with a second face where the material shows only one. */
function walls(rim: [Corner, Corner][], depth: number, both: boolean) {
  const sunk = (c: Corner): Corner => ({ p: [0, 1, 2].map((i) => c.p[i]! - c.n[i]! * depth) as V3, n: c.n });
  return rim.flatMap(([a, b]): Tri[] => {
    const [c, d] = [sunk(b), sunk(a)];
    return both ? [[a, b, c], [a, c, d], [a, c, b], [a, d, c]] : [[a, b, c], [a, c, d]];
  });
}
/** Geometry from cut triangles, moved `off` along the normals. */
function geometry(tris: Tri[], off = 0) {
  const p = new Float32Array(tris.length * 9);
  const n = new Float32Array(tris.length * 9);
  let used = 0;
  const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  for (const tri of tris) {
    a.fromArray(tri[0].p);
    b.fromArray(tri[1].p).sub(a);
    c.fromArray(tri[2].p).sub(a);
    // A cut through a corner leaves slivers with no area.
    if (!(b.cross(c).lengthSq() > 4e-16)) continue;
    for (const k of tri) {
      const l = Math.hypot(...k.n) || 1;
      for (let i = 0; i < 3; i++) {
        n[used + i] = k.n[i]! / l;
        p[used + i] = k.p[i]! + (k.n[i]! / l) * off;
      }
      used += 3;
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(p.slice(0, used), 3));
  g.setAttribute("normal", new THREE.BufferAttribute(n.slice(0, used), 3));
  return mapped(g);
}

/* ---------- Materials ---------- */
const own = new Map<string, THREE.Material>();
function variant<M extends THREE.Material>(key: string, base: () => M, change: (m: M) => void) {
  let m = own.get(key) as M | undefined;
  if (!m) {
    m = base().clone() as M;
    change(m);
    own.set(key, m);
  }
  return m;
}
/** Paint that also shows its inner face, so that the cabin is closed when seen through the glass. */
const paintwork = (color: string) =>
  variant(`paint${color}`, () => stuff.lacquer(color) as THREE.MeshPhysicalMaterial, (m) => {
    m.side = THREE.DoubleSide;
    m.roughness = 0.2;
    m.clearcoatRoughness = 0.04;
    m.envMapIntensity = 1.5;
  });
/** Trim cut from the same skin as the paint: it too is seen from inside a van. */
const lining = (name: string, base: () => THREE.Material) => variant(`lining ${name}`, base, (m) => (m.side = THREE.DoubleSide));
const tinted = (color: string, opacity: number) =>
  variant(`glass${color}${opacity}`, () => stuff.clear() as THREE.MeshPhysicalMaterial, (m) => {
    m.color.set(color);
    m.opacity = opacity;
    m.envMapIntensity = 1.6;
  });
const mats = (open = false) => ({
  trim: open ? lining("trim", () => stuff.flat("#131416", 0.5)) : stuff.flat("#131416", 0.5),
  rubber: open ? lining("rubber", stuff.rubber) : stuff.rubber(),
  chrome: stuff.chrome(),
  alloy: stuff.flat("#aeb3ba", 0.34, 0.92),
  steel: stuff.flat("#3b3e41", 0.55, 0.7),
  cloth: stuff.flat("#2a2b30", 0.9),
  plate: stuff.flat("#e9e9e4", 0.45),
});

export interface Lamps {
  head: THREE.Group;
  tail: THREE.Group;
  brake: THREE.Group;
  indicatorLeft: THREE.Group;
  indicatorRight: THREE.Group;
}
type LampName = keyof Lamps;
/** Each call makes fresh materials, so that each vehicle's lamps can be switched by themselves. */
function lampMaterials() {
  const make = (light: string, lens: string, power: number) => {
    const m = stuff.lamp(light, 1).clone() as THREE.MeshStandardMaterial;
    m.color.set(lens);
    m.roughness = 0.12;
    m.emissiveIntensity = power;
    return m;
  };
  return { head: make("#fff1d8", "#aab0b6", 0.35), tail: make("#ff1a10", "#4a0508", 0.25), brake: make("#ff1208", "#5c070a", 0.08), indicatorLeft: make("#ff9500", "#7a3c05", 0.05), indicatorRight: make("#ff9500", "#7a3c05", 0.05) };
}

/** Sets how brightly each lamp of one vehicle shines: 0 leaves the lens to the daylight. */
export function shine(lamps: Lamps, power: Record<LampName, number>) {
  for (const name of Object.keys(power) as LampName[])
    lamps[name].traverse((o) => {
      const m = (o as THREE.Mesh).material as THREE.MeshStandardMaterial | undefined;
      if (m) m.emissiveIntensity = power[name];
    });
}

/* ---------- Wheels ---------- */
/** Parts of one wheel about the y axis, the outer face toward +y. */
function wheelParts(tyre: Spec["tyre"], level: "fine" | "medium" | "far", discs = true) {
  const rubber: THREE.BufferGeometry[] = [];
  const alloy: THREE.BufferGeometry[] = [];
  const R = tyre.radius;
  const half = tyre.width / 2;
  const rim = tyre.rim;
  const tread = R - 0.008;
  const around = level === "fine" ? 32 : level === "far" ? 12 : discs ? 24 : 16;
  const h = tread - rim;
  // Bead, rim protector, the sidewall's bulge and the shoulder.
  const side: P2[] =
    level === "fine"
      ? [[rim, half * 0.8], [rim + 0.012, half * 0.91], [rim + 0.022, half * 0.99], [rim + 0.03, half * 0.9], [rim + h * 0.34, half * 0.97], [rim + h * 0.55, half], [rim + h * 0.76, half * 0.97], [tread - 0.012, half * 0.9], [tread - 0.003, half * 0.8]]
      : [[rim, half * 0.8], [rim + h * 0.55, half], [tread, half * 0.82]];
  const base = level === "fine" ? tread : R;
  const profile: P2[] = [...side.map(([r, y]) => [r, -y] as P2), [base, -half * 0.66], [base, half * 0.66], ...side.map(([r, y]) => [r, y] as P2).reverse()];
  rubber.push(turned(profile, around));
  if (level === "fine") {
    // Four ribs of blocks with grooves between them and sipes across.
    const blocks = 30;
    for (const [row, at] of [-0.062, -0.022, 0.022, 0.062].entries())
      for (let i = 0; i < blocks; i++) {
        const q = ((i + (row % 2) * 0.5) / blocks) * TAU;
        const b = new THREE.BoxGeometry(((TAU * tread) / blocks) * 0.82, 0.033, 0.009).rotateZ(row === 0 || row === 3 ? 0 : row === 1 ? 0.22 : -0.22);
        // The box's z is radial after the turn about y below; its last face lies against the tyre.
        b.setIndex([...b.index!.array].slice(0, 30));
        b.translate(0, at, R - 0.0046).rotateY(q);
        rubber.push(mapped(b.toNonIndexed()));
      }
  }
  // The rim: its flanges and the inside of the barrel. The tyre hides the well on the other side.
  const barrel: P2[] =
    level === "far"
      ? [[rim + 0.008, half * 0.82], [rim * 0.93, half * 0.5], [rim * 0.3, half * 0.3]]
      : [[rim + 0.008, half * 0.82], [rim - 0.014, half * 0.84], [rim - 0.028, half * 0.62], [rim - 0.028, -half * 0.62], [rim - 0.014, -half * 0.84], [rim + 0.008, -half * 0.82]];
  alloy.push(turned(barrel, around));
  const face = half * 0.66;
  // Spokes: five pairs, each running out from the hub and dishing outward to the rim.
  const spokes = 5;
  const spoke = (turn: number, lean: number, wide: number) => {
    const out: number[] = [];
    const stations = level === "fine" ? 4 : 1;
    const ring = (t: number): V3[] => {
      const r = lerp(0.058, rim - 0.02, t);
      const y = lerp(face - 0.02, face + 0.004, ease(t * 1.3));
      const w = lerp(wide * 1.3, wide, t);
      const z = lean * t * r;
      return [[r, y - 0.022, z - w / 2], [r, y - 0.004, z - w / 2], [r, y + 0.004, z - w * 0.25], [r, y + 0.004, z + w * 0.25], [r, y - 0.004, z + w / 2], [r, y - 0.022, z + w / 2]];
    };
    for (let i = 0; i < stations; i++) {
      const [a, b] = [ring(i / stations), ring((i + 1) / stations)];
      for (let k = 0; k + 1 < a.length; k++) out.push(...a[k]!, ...a[k + 1]!, ...b[k + 1]!, ...a[k]!, ...b[k + 1]!, ...b[k]!);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(out), 3));
    return mapped(shaded(g, 0.7)).rotateY(turn);
  };
  for (let i = 0; i < spokes; i++) {
    const q = (i / spokes) * TAU;
    if (level === "far" || !discs) alloy.push(spoke(q, 0, 0.05));
    else {
      alloy.push(spoke(q - 0.17, -0.07, 0.022), spoke(q + 0.17, 0.07, 0.022));
    }
  }
  alloy.push(turned([[0, face + 0.008], [0.03, face + 0.006], [0.036, face - 0.004], [0.074, face - 0.006], [0.082, face - 0.028], [0, face - 0.028]].reverse() as P2[], level === "fine" ? 30 : 10));
  if (level === "fine") {
    for (let i = 0; i < 5; i++) {
      const q = ((i + 0.5) / 5) * TAU;
      alloy.push(turned([[0, face + 0.012], [0.007, face + 0.012], [0.0105, face + 0.006], [0.0105, face - 0.006], [0, face - 0.006]].reverse() as P2[], 6).translate(0.054 * Math.cos(q), 0, 0.054 * Math.sin(q)));
    }
    // Valve stem at the rim.
    rubber.push(turned([[0, 0], [0.006, 0], [0.005, 0.02], [0.006, 0.026], [0, 0.026]], 8).translate(rim - 0.016, half * 0.66, 0));
  }
  if (level === "fine" || (level === "medium" && discs)) {
    // Brake disc with its hat, turning with the wheel.
    alloy.push(turned([[0, -0.045], [0.07, -0.045], [0.074, -0.02], [0.152, -0.02], [0.152, -0.008], [0.08, -0.008], [0.07, face - 0.03], [0, face - 0.03]], level === "fine" ? 32 : 12));
  }
  return { rubber, alloy };
}
/** Turns a part built about y onto the axle, facing the side it is on. */
const onAxle = (g: THREE.BufferGeometry, side: number) => g.rotateZ((-side * Math.PI) / 2);
function wheelGroup(s: Spec, side: number, level: "fine" | "medium" | "far", name: string) {
  const m = mats();
  if (level === "far") m.rubber = stuff.flat("#0d1013", 0.22);
  const parts = wheelParts(s.tyre, level);
  const a = new Assembly();
  for (const g of parts.rubber) a.add(m.rubber, onAxle(g, side));
  for (const g of parts.alloy) a.add(m.alloy, onAxle(g, side));
  return a.build(name);
}
/** A brake calliper over the back of a disc, in the wheel's own frame. */
function calliper(side: number) {
  const shape = new THREE.Shape().absarc(0, 0, 0.176, Math.PI - 0.55, Math.PI + 0.55, false).absarc(0, 0, 0.108, Math.PI + 0.55, Math.PI - 0.55, true) as THREE.Shape;
  const g = new THREE.ExtrudeGeometry(shape, { depth: 0.04, bevelEnabled: true, bevelSize: 0.006, bevelThickness: 0.006, bevelSegments: 1, curveSegments: 5, steps: 1 });
  // The arc is drawn in z (along) and y; x is the axle. It sits behind the hub, over the disc.
  g.rotateY(-Math.PI / 2);
  g.translate(0.02 - side * 0.014, 0, 0);
  return mapped(shaded(g, 0.5));
}

/* ---------- Dressing the body ---------- */
interface Kit {
  body: Assembly;
  hatch: Assembly;
  lamps: Record<LampName, Assembly>;
}
interface Options {
  detail: Detail;
  /** How much is modelled: all of it, a parked car seen from a few metres, or a shape for distance. */
  level: "fine" | "medium" | "far";
  color: string;
  interior: boolean;
  /** The longest edge left where lamps, glass and arches are cut out of the body. */
  sharp: number;
  /** Offers the windows' and the body's triangles to a vehicle that changes them. */
  adjust?: (skin: Tri[], kit: Kit) => Tri[];
}

function dress(s: Spec, o: Options, lampMats: ReturnType<typeof lampMaterials>) {
  const shape = shapeOf(s);
  // The vans, and a parked car close by, have everything; lighter ones have less.
  const near = o.sharp <= 0.06;
  const far = o.level === "far";
  // Real lamps in deep bowls, behind clear lenses.
  const deep = near || (o.interior && !far);
  // At distance one dark gloss does for glass, trim and tyres.
  const dark = stuff.flat("#0d1013", 0.22);
  const m = far ? { ...mats(), trim: dark, rubber: dark, chrome: mats().alloy, plate: mats().alloy } : mats(o.interior);
  const paint = paintwork(o.color);
  const clear = o.interior ? tinted("#31424a", 0.42) : tinted("#10161b", 0.9);
  const privacy = o.interior ? tinted("#0a0d10", 0.86) : clear;
  const kit: Kit = { body: new Assembly(), hatch: new Assembly(), lamps: { head: new Assembly(), tail: new Assembly(), brake: new Assembly(), indicatorLeft: new Assembly(), indicatorRight: new Assembly() } };
  const { body } = kit;
  const wall = (rim: [Corner, Corner][], depth: number) => walls(rim, depth, !o.interior || far);
  const put = (a: Assembly, material: THREE.Material, tris: Tri[], off = 0) => {
    if (!tris.length) return;
    const g = geometry(tris, off);
    if (g.getAttribute("position").count) a.add(material, g);
  };
  let rest = skin(s, shape, o.detail);
  const open = (f: Field) => {
    const r = cut(rest, f);
    rest = r.out;
    return r;
  };
  const take = (f: Field) => open(f).in;
  const [rearEnd, frontEnd] = s.ends;

  // Wheel arches are holes in the sides.
  for (const a of shape.arches) {
    const field: Field = (c) => Math.max(Math.hypot(c.p[2] - a, c.p[1] - s.tyre.radius) - shape.arch, 0.55 - Math.abs(c.p[0]));
    if (!o.interior && !far) rest = refine(rest, field, near ? 0.09 : 0.3);
    take(field);
  }

  // Windows: glass set in a little, with a black surround.
  const onSide: (at: P2[]) => Field = (at) => (c) => Math.max(inside(at, c.p[2], c.p[1]), (0.42 - Math.abs(c.n[0])) * 0.3);
  const onTop: (at: P2[]) => Field = (at) => (c) => Math.max(inside(at, c.p[0], c.p[2]), (0.25 - c.n[1]) * 0.3, (1.0 - c.p[1]) * 1);
  const onBack: (at: P2[]) => Field = (at) => (c) => Math.max(inside(at, Math.abs(c.p[0]), c.p[1]), c.p[2] - (rearEnd + 0.16));
  const openings: { field: Field; dark?: boolean; back?: boolean }[] = [
    ...s.windows.map((w) => ({ field: onSide(w.at), dark: w.dark })),
    ...s.screens.map((w) => ({ field: onTop(w.at), dark: w.dark })),
    ...(s.rearGlass ? [{ field: onBack(s.rearGlass), dark: true, back: true }] : []),
  ];
  const glassWork = (a: Assembly, w: (typeof openings)[number]) => {
    // A parked car has no surrounds; instead its glass is cut finely enough to have clean edges.
    const parkedCar = !o.interior && !far;
    if (parkedCar) rest = refine(rest, w.field, o.sharp * 1.1);
    const { in: glass, rim } = open(w.field);
    put(a, far ? dark : w.dark ? privacy : clear, glass, -0.004);
    // From inside a van every edge shows against the sky, so the surround is flush and meets the glass.
    if (o.interior) put(a, m.trim, take((c) => w.field(c) - 0.03));
    if (o.interior && !far) put(a, m.trim, wall(rim, 0.004));
  };
  for (const w of openings) if (!w.back || !s.hatch) glassWork(body, w);

  // The tail door is taken off whole, so that it can swing.
  if (s.hatch) {
    const field = onBack(s.hatch);
    const whole = open(field);
    let door = whole.in;
    const gap = cut(rest, (c) => field(c) - 0.0048);
    rest = gap.out;
    put(body, m.rubber, gap.in, -0.006);
    if (!far) {
      put(body, m.trim, wall(gap.rim, 0.006));
      put(kit.hatch, m.trim, wall(whole.rim, 0.012));
    }
    const back = openings.find((w) => w.back);
    const keep = rest;
    rest = door;
    if (back) glassWork(kit.hatch, back);
    door = rest;
    rest = keep;
    put(kit.hatch, paint, door);
    if (near) put(kit.hatch, m.trim, cut(door, (c) => inside(s.hatch!, Math.abs(c.p[0]), c.p[1]) + 0.08).in, -0.035);
  }

  // Shut lines: a dark gap either side of each outline.
  const gapLine = (f: (c: Corner) => number, wide = 0.0023) => {
    const near = cut(rest, (c) => f(c) - wide);
    const within = cut(near.in, (c) => f(c) + wide);
    rest = [...near.out, ...within.in];
    put(body, m.rubber, within.out, o.interior ? 0 : -0.0015);
  };
  if (!far) {
    for (const d of s.doors) gapLine((c) => (Math.abs(c.n[0]) > 0.15 ? inside(d, c.p[2], c.p[1]) : 1));
    for (const l of s.lids) gapLine((c) => (c.n[1] > 0.3 && c.p[1] > 0.7 ? inside(l, c.p[0], c.p[2]) : 1));
    if (s.fuel) gapLine((c) => (c.p[0] > 0.6 ? Math.hypot(c.p[2] - s.fuel![0], c.p[1] - s.fuel![1]) - 0.082 : 1));
  }

  // Head lamps: a hole in the skin, a bowl behind, the lens over it.
  const headField: Field = (c) => Math.max(inside(s.head, Math.abs(c.p[0]), c.p[1]), frontEnd - 0.22 - c.p[2]);
  if (!far) rest = refine(rest, headField, o.sharp);
  const { in: lens, rim: lensRim } = open(headField);
  if (far) for (const side of [1, -1]) put(kit.lamps.head, lampMats.head, lens.filter((t) => t[0].p[0] * side > 0), 0.003);
  else {
    put(body, m.trim, take((c) => headField(c) - 0.012), 0.0015);
    put(body, m.trim, lens, deep ? -0.035 : -0.006);
    if (deep) put(body, m.trim, wall(lensRim, 0.035));
    if (deep) put(body, stuff.clear(), lens, 0.002);
    const xs = s.head.map((p) => p[0]);
    const ys = s.head.map((p) => p[1]);
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    for (const side of [1, -1]) {
      for (const [u, r] of [[0.3, 0.036], [0.62, 0.028]] as const) {
        const x = lerp(x0, x1, u);
        const y = lerp(y0, y1, 0.46 + u * 0.16);
        const z = shape.faceAt(true, x, y) - 0.022;
        const bowl = turned([[0, -0.014], [r * 0.64, -0.01], [r * 1.15, 0.012], [r * 1.15, 0.014], [r, 0.012], [r * 0.6, -0.008], [0, -0.012]], near ? 16 : 8).rotateX(Math.PI / 2);
        if (deep) {
          body.add(m.chrome, bowl.translate(side * x, y, z));
          body.add(m.chrome, mapped(new THREE.TorusGeometry(r * 1.18, 0.004, 6, 20).toNonIndexed()), [side * x, y, z + 0.015]);
        }
        kit.lamps.head.add(lampMats.head, turned([[0, -0.006], [r * 0.45, -0.002], [r * 0.36, 0.008], [0, 0.012]], 10).rotateX(Math.PI / 2), [side * x, y, z + 0.004]);
      }
      // The daytime strip along the lamp's lower edge, and the indicator at its outer end. Both lie
      // on the lens, inside its outline, as far round the corner as the lamp goes.
      const middle: P2 = [(x0 + x1) / 2, (y0 + y1) / 2];
      const onLens = ([x, y]: P2, off: number): V3 => {
        const [dx, dy] = [middle[0] - x, middle[1] - y];
        const l = Math.hypot(dx, dy) || 1;
        const q: P2 = [x + (dx / l) * 0.026, y + (dy / l) * 0.026];
        while (shape.faceAt(true, q[0], q[1]) < frontEnd - 0.2 && q[0] > x0) q[0] -= 0.01;
        const { at, out } = shape.onFace(true, side * q[0], q[1]);
        return [0, 1, 2].map((i) => at[i]! + out[i]! * off) as V3;
      };
      const strip = s.head.slice(0, 4).flatMap((p, i, low) => (!i ? [1] : near ? [0.25, 0.5, 0.75, 1] : [0.5, 1]).map((k) => {
        const from = low[Math.max(0, i - 1)]!;
        return onLens([lerp(from[0], p[0], k), lerp(from[1], p[1], k)], 0.003);
      }));
      kit.lamps.head.add(lampMats.head, tube(strip, 0.006, near ? 5 : 3, false, 0.5, 1));
      const name = side > 0 ? "indicatorLeft" : "indicatorRight";
      const at = [0.66, 0.74, 0.82].map((u) => onLens([lerp(x0, x1, u), y1 - 0.02 - (1 - u) * 0.03], 0.003));
      kit.lamps[name].add(lampMats[name], tube(at, 0.008, 6));
    }
  }

  // Grille: a recess with bars across it.
  const grilleField: Field = (c) => Math.max(inside(s.grille, Math.abs(c.p[0]), c.p[1]), frontEnd - 0.1 - c.p[2]);
  if (!far) rest = refine(rest, grilleField, o.sharp);
  const { in: grille, rim: grilleRim } = open(grilleField);
  put(body, m.trim, grille, far ? 0 : -0.035);
  if (!far) put(body, m.trim, wall(grilleRim, 0.035));
  if (!far) {
    put(body, m.chrome, take((c) => grilleField(c) - 0.012), 0.002);
    const ys = s.grille.map((p) => p[1]);
    const [lo, hi] = [Math.min(...ys), Math.max(...ys)];
    const bars = near ? 4 : 3;
    for (let i = 1; i <= bars; i++) {
      const y = lo + ((hi - lo) * i) / (bars + 1);
      const band = cut(cut(grille, (c) => c.p[1] - y - 0.008).in, (c) => y - 0.008 - c.p[1]).in;
      put(body, m.chrome, band, -0.008);
    }
  }

  // Tail lamps, divided between running, stop and turn lights.
  const tailField: Field = (c) => Math.max(inside(s.tailLamp, Math.abs(c.p[0]), c.p[1]), c.p[2] - (rearEnd + 0.19));
  if (near || o.interior) rest = refine(rest, tailField, o.sharp);
  const tail = open(tailField);
  let cluster = tail.in;
  // The housing behind the lenses, which closes the cabin where the paint was cut away.
  if (o.interior && !far) {
    put(body, m.trim, cluster, -0.002);
    put(body, m.trim, wall(tail.rim, 0.002));
  }
  if (!far) put(body, m.trim, take((c) => tailField(c) - 0.008), o.interior ? 0 : 0.0015);
  {
    const ys = s.tailLamp.map((p) => p[1]);
    const [lo, hi] = [Math.min(...ys), Math.max(...ys)];
    const above = (share: number) => {
      const r = cut(cluster, (c) => lo + (hi - lo) * share - c.p[1]);
      cluster = r.out;
      return r.in;
    };
    put(kit.lamps.tail, lampMats.tail, above(0.56), 0.004);
    put(kit.lamps.brake, lampMats.brake, above(0.3), 0.004);
    const turn = above(0.13);
    put(kit.lamps.indicatorLeft, lampMats.indicatorLeft, turn.filter((t) => t[0].p[0] > 0), 0.004);
    put(kit.lamps.indicatorRight, lampMats.indicatorRight, turn.filter((t) => t[0].p[0] < 0), 0.004);
    put(body, far ? m.trim : m.plate, cluster, 0.003);
  }

  // Black apron round the foot of the body; the rest is paint.
  put(body, m.trim, take((c) => c.p[1] - s.apron), 0.001);
  put(body, paint, rest);

  // Under the floor and inside the arches.
  const floorY = (z: number) => curve(s.sill)(z) + 0.012;
  const soffit: number[] = [];
  const stations = far ? 8 : 24;
  const clearOfArch = (z: number) => shape.arches.every((a) => Math.abs(z - a) > shape.arch);
  const zs = [...new Set([...Array.from({ length: stations + 1 }, (_, i) => lerp(rearEnd, frontEnd, i / stations)), ...shape.arches.flatMap((a) => [a - shape.arch, a + shape.arch])])].sort((a, b) => a - b);
  for (let i = 0; i + 1 < zs.length; i++) {
    const [a, b] = [zs[i]!, zs[i + 1]!];
    const edge = (z: number) => (clearOfArch((a + b) / 2) ? shape.sideAt(z, curve(s.sill)(z) + 0.001) : 0.56);
    const [xa, xb] = [edge(a), edge(b)];
    soffit.push(-xa, floorY(a), a, xa, floorY(a), a, xb, floorY(b), b, -xa, floorY(a), a, xb, floorY(b), b, -xb, floorY(b), b);
  }
  const under = new THREE.BufferGeometry();
  under.setAttribute("position", new THREE.BufferAttribute(new Float32Array(soffit), 3));
  body.add(m.trim, mapped(shaded(under, 0.5)));
  const steps = near ? 20 : o.interior ? 10 : 7;
  for (const a of shape.arches)
    for (const side of [1, -1]) {
      const rim: V3[] = [];
      for (let i = 0; i <= steps; i++) {
        const q = lerp(-0.22, Math.PI + 0.22, i / steps);
        const z = a + shape.arch * Math.cos(q);
        const y = s.tyre.radius + shape.arch * Math.sin(q);
        rim.push([side * shape.sideAt(z, y), y, z]);
      }
      const liner: number[] = [];
      const deep = side * 0.56;
      const middle: V3 = [deep, s.tyre.radius, a];
      for (let i = 0; i < steps; i++) {
        const [p, q] = side > 0 ? [rim[i]!, rim[i + 1]!] : [rim[i + 1]!, rim[i]!];
        const [p1, q1] = [[deep, p[1], p[2]], [deep, q[1], q[2]]] as [V3, V3];
        liner.push(...p, ...p1, ...q1, ...p, ...q1, ...q, ...middle, ...q1, ...p1);
      }
      // Both faces: the liner is also seen from inside the bay.
      const back: number[] = [];
      for (let i = 0; i < liner.length; i += 9) back.push(...liner.slice(i, i + 3), ...liner.slice(i + 6, i + 9), ...liner.slice(i + 3, i + 6));
      for (const faces of far ? [liner] : [liner, back]) {
        const g = new THREE.BufferGeometry();
        g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(faces), 3));
        body.add(m.trim, mapped(shaded(g, 0.6)));
      }
      // The flare's lip.
      if (!far) body.add(m.trim, tube(rim.map(([x, y, z]) => [x - side * 0.002, y, z] as V3), near ? 0.014 : 0.012, near ? 6 : 3, false, 0.5, o.interior ? 2 : 1));
    }

  if (!far) {
    // Door handles, mirrors, wipers, plates.
    for (const [z, y] of s.handles)
      for (const side of [1, -1]) {
        const x = side * (shape.sideAt(z, y) + 0.012);
        body.add(m.trim, box(0.008, 0.052, 0.19, near ? 0.003 : 0), [x - side * 0.01, y, z]);
        body.add(m.chrome, box(0.024, 0.028, 0.14, near ? 0.01 : 0), [x + side * 0.004, y, z]);
      }
    const [mz, my] = s.mirror;
    for (const side of [1, -1]) {
      const root = shape.sideAt(mz, my - 0.02);
      body.add(m.trim, tube([[side * (root - 0.02), my - 0.03, mz], [side * (root + 0.07), my + 0.01, mz - 0.03]], near ? 0.022 : 0.018, near ? 8 : 5));
      // A rounded shell with the glass let into its back: tall on a van, low on a car.
      const turn: V3 = [0, side * 0.12, 0];
      const [wide, tall] = o.interior ? [0.22, 0.27] : [0.21, 0.14];
      const at: V3 = [side * (root + 0.15), my + tall / 2 - 0.07, mz - 0.01];
      body.add(paint, pod(wide, tall, 0.14, near ? 12 : 5), at, turn);
      body.add(m.trim, box(wide * 0.82, tall * 0.82, 0.02, near ? 0.01 : 0), [at[0], at[1], at[2] - 0.064], turn);
      body.add(m.chrome, box(wide * 0.72, tall * 0.72, 0.006, 0), [at[0], at[1], at[2] - 0.075], turn);
    }
    const screen = s.screens[0]!.at;
    const cowl = Math.max(...screen.map((p) => p[1]));
    for (const [x0, x1] of [[0.55, 0.02], [-0.03, -0.55]] as const) {
      const at = (x: number, z: number) => [x, shape.roofAt(x, z) + 0.022, z] as V3;
      body.add(m.rubber, tube(Array.from({ length: 6 }, (_, i) => at(lerp(x0, x1, i / 5), cowl - 0.05 - 0.07 * (i / 5))), 0.008, o.interior ? 5 : 3, false, 0.5, o.interior ? 2 : 1));
      body.add(m.trim, tube([at(x0 + 0.04, cowl + 0.02), at((x0 + x1) / 2, cowl - 0.085)], 0.007, 5));
    }
    const plate = (front: boolean, y: number, into: Assembly) => {
      const z = shape.faceAt(front, 0, y);
      const d = front ? 1 : -1;
      into.add(m.trim, box(0.4, 0.21, 0.024, near ? 0.006 : 0), [0, y, z + d * 0.01]);
      into.add(m.plate, box(0.31, 0.156, 0.008, 0), [0, y, z + d * 0.022]);
    };
    plate(true, Math.min(0.56, Math.min(...s.grille.map((p) => p[1])) - 0.12), body);
    plate(false, s.hatch ? 0.9 : 0.86, s.hatch ? kit.hatch : body);
    // Fog lamps and the lower air intake.
    for (const side of [1, -1]) {
      const { at, out } = shape.onFace(true, side * 0.62, s.apron + 0.07);
      const turn: V3 = [Math.atan2(-out[1], out[2]), Math.asin(out[0]), 0];
      const set = (off: number) => [0, 1, 2].map((i) => at[i]! + out[i]! * off) as V3;
      body.add(m.trim, turned([[0, 0], [0.062, 0], [0.056, 0.014], [0, 0.014]], near ? 20 : 8).rotateX(Math.PI / 2), set(-0.01), turn);
      kit.lamps.head.add(lampMats.head, turned([[0, 0], [0.032, 0], [0.026, 0.01], [0, 0.012]], near ? 16 : 8).rotateX(Math.PI / 2), set(0.001), turn);
    }
    for (let i = 0; i < 3; i++) {
      const y = s.apron - 0.085 + i * 0.038;
      body.add(m.rubber, tube(Array.from({ length: 7 }, (_, k) => [-0.45 + k * 0.15, y, shape.faceAt(true, -0.45 + k * 0.15, y) + 0.004] as V3), 0.011, o.interior ? 5 : 3, false, 0.5, o.interior ? 2 : 1));
    }
  }
  return { kit, shape, paint };
}

/* ---------- Underneath ---------- */
/** A coil spring along y, coarse enough to hide in an arch. */
function spring(r: number, wire: number, turns: number, length: number) {
  const points = Array.from({ length: turns * 10 + 1 }, (_, i) => new THREE.Vector3(r * Math.cos((i / 10) * TAU), (length * i) / (turns * 10), r * Math.sin((i / 10) * TAU)));
  const tube = new THREE.TubeGeometry(new THREE.CatmullRomCurve3(points), turns * 10, wire, 4);
  return mapped(tube.toNonIndexed());
}
function running(s: Spec, body: Assembly, near: boolean) {
  const m = mats(true);
  const R = s.tyre.radius;
  const [zf, zr] = [s.wheelbase / 2, -s.wheelbase / 2];
  for (const side of [1, -1]) {
    // Front: lower arm, strut and spring.
    body.add(m.steel, tube([[side * 0.33, 0.27, zf + 0.17], [side * 0.66, 0.24, zf], [side * 0.33, 0.27, zf - 0.17]], 0.026, near ? 8 : 5, false, 0.1));
    body.add(m.steel, tube([[side * 0.64, 0.3, zf - 0.02], [side * 0.55, 0.82, zf - 0.06]], 0.033, near ? 10 : 6));
    if (near) body.add(m.steel, spring(0.062, 0.008, 6, 0.27), [side * 0.595, 0.48, zf - 0.04], [0, 0, side * 0.17]);
    // Rear: trailing arm, coil and damper.
    body.add(m.steel, tube([[side * 0.5, 0.33, zr + 0.55], [side * 0.62, 0.29, zr]], 0.035, near ? 8 : 5));
    if (near) body.add(m.steel, spring(0.07, 0.011, 5, 0.22), [side * 0.53, 0.3, zr - 0.13]);
    body.add(m.steel, tube([[side * 0.58, 0.26, zr - 0.04], [side * 0.5, 0.66, zr - 0.2]], 0.024, near ? 8 : 5));
  }
  body.add(m.steel, tube([[-0.64, 0.27, zr], [0.64, 0.27, zr]], 0.045, near ? 12 : 6));
  body.add(m.steel, tube([[-0.55, 0.33, zf + 0.02], [0.55, 0.33, zf + 0.02]], 0.02, 6));
  // Engine tray, tank and the exhaust running back to its tip on the right.
  body.add(m.trim, box(0.8, 0.09, 0.62, 0.03), [0, 0.24, zf + 0.18]);
  body.add(m.trim, box(0.62, 0.1, 0.7, 0.04), [0.3, 0.25, zr + 0.95]);
  body.add(m.steel, tube([[-0.12, 0.23, zf - 0.1], [-0.2, 0.2, 0], [-0.3, 0.2, zr + 0.7], [-0.45, 0.33, zr + 0.2], [-0.5, 0.42, zr - 0.3], [-0.55, 0.32, s.ends[0] + 0.25]], 0.03, near ? 8 : 5));
  body.add(m.steel, box(0.34, 0.14, 0.42, 0.06), [-0.34, 0.3, zr - 0.55]);
  // The tip is a sleeve with a rolled lip, sooted inside.
  const [wide, bore, lip, end] = [0.038, 0.0335, 0.0025, s.ends[0] - 0.06];
  const tip = (profile: P2[]) => turned(profile, near ? 18 : 8).rotateX(Math.PI / 2);
  body.add(m.chrome, tip([[bore, 0.02], [bore, lip], [(wide + bore) / 2, 0], [wide, lip], [wide, 0.31]]), [-0.55, 0.32, end]);
  body.add(m.trim, tip([[0, 0.16], [bore, 0.16], [bore, 0.02]]), [-0.55, 0.32, end]);
}

/* ---------- The van ---------- */
export interface Vehicle {
  group: THREE.Group;
  /** Everything the springs carry; heave, pitch and roll this. */
  body: THREE.Group;
  /** Front left, front right, rear left, rear right: each centred on its hub, axle along x. */
  wheels: [THREE.Group, THREE.Group, THREE.Group, THREE.Group];
  /** The front callipers, left and right, at the front hubs: they steer with the wheels and do not spin. */
  steering: [THREE.Group, THREE.Group];
  lamps: Lamps;
}
export interface Van extends Vehicle {
  /** Hinged at the roof edge about x. 0 is shut; positive angles open it, to about 1.45. */
  tailgate: THREE.Group;
  /** Sets the tail door's angle and moves the gas struts with it. */
  update(angle: number): void;
}

function assemble(s: Spec, name: string, kit: Kit, level: "fine" | "medium" | "far"): Vehicle {
  const group = new THREE.Group();
  group.name = name;
  const body = kit.body.build("body");
  const lamps = Object.fromEntries((Object.keys(kit.lamps) as LampName[]).map((n) => [n, kit.lamps[n].build(n, false)])) as unknown as Lamps;
  body.add(...Object.values(lamps));
  const R = s.tyre.radius;
  const spots: V3[] = [
    [s.track[0] / 2, R, s.wheelbase / 2],
    [-s.track[0] / 2, R, s.wheelbase / 2],
    [s.track[1] / 2, R, -s.wheelbase / 2],
    [-s.track[1] / 2, R, -s.wheelbase / 2],
  ];
  const wheels = spots.map((at, i) => {
    const w = wheelGroup(s, at[0] > 0 ? 1 : -1, level, `wheel${["FL", "FR", "RL", "RR"][i]}`);
    w.position.set(...at);
    // Steer first, then spin about the turned axle.
    w.rotation.order = "YXZ";
    return w;
  }) as Vehicle["wheels"];
  const m = mats();
  const steering = [0, 1].map((i) => {
    const g = new THREE.Group();
    g.name = `calliper${i ? "Right" : "Left"}`;
    g.position.set(...spots[i]!);
    if (level !== "far") {
      const mesh = new THREE.Mesh(calliper(i ? -1 : 1), m.steel);
      mesh.receiveShadow = true;
      g.add(mesh);
    }
    return g;
  }) as Vehicle["steering"];
  group.add(body, ...wheels, ...steering);
  // The rear callipers belong to the axle, so they stay with the wheels when the body moves.
  if (level !== "far") {
    const a = new Assembly();
    for (const i of [2, 3]) a.add(m.steel, calliper(i === 2 ? 1 : -1), spots[i]!);
    group.add(a.build("rearCallipers"));
  }
  return { group, body, wheels, steering, lamps };
}

/** The bay: seats, dash and wheel in front; behind them a flat deck with rollers and side rails. */
function fittings(s: Spec, body: Assembly, cargo: boolean) {
  const m = mats(true);
  const stainless = stuff.stainless();
  // Dashboard: a padded top, the face below it and a binnacle before the driver.
  const dash = new THREE.Shape([[1.13, 0.6], [1.62, 0.6], [1.62, 1.075], [1.45, 1.095], [1.24, 1.07], [1.2, 1.0], [1.27, 0.9]].map(([z, y]) => new THREE.Vector2(z!, y!)));
  const g = new THREE.ExtrudeGeometry(dash, { depth: 1.66, bevelEnabled: true, bevelSize: 0.02, bevelThickness: 0.02, bevelSegments: 2, steps: 1 });
  g.rotateY(-Math.PI / 2).translate(0.83, 0, 0);
  body.add(m.cloth, mapped(shaded(g, 0.8)));
  body.add(m.trim, box(0.34, 0.09, 0.14, 0.04), [0.42, 1.1, 1.3]);
  // Steering wheel and column, on the left.
  const rim = new THREE.TorusGeometry(0.185, 0.018, 10, 32).toNonIndexed();
  body.add(m.trim, mapped(rim), [0.42, 1.04, 1.07], [-0.42, 0, 0]);
  for (const q of [Math.PI / 2, -0.5, Math.PI + 0.5]) body.add(m.trim, tube([[0, 0, 0], [0.18 * Math.cos(q), -0.18 * Math.sin(q), 0]], 0.014, 6), [0.42, 1.04, 1.07], [-0.42, 0, 0]);
  body.add(m.trim, tube([[0.42, 1.04, 1.08], [0.42, 0.9, 1.3]], 0.035, 10));
  for (const x of [0.42, -0.42]) {
    body.add(m.cloth, box(0.52, 0.14, 0.5, 0.06), [x, 0.78, 0.6]);
    body.add(m.cloth, box(0.5, 0.66, 0.13, 0.06), [x, 1.13, 0.33], [-0.14, 0, 0]);
    body.add(m.cloth, box(0.26, 0.17, 0.11, 0.05), [x, 1.54, 0.265]);
    for (const dx of [-0.06, 0.06]) body.add(m.steel, tube([[x + dx, 1.42, 0.29], [x + dx, 1.5, 0.27]], 0.009, 6));
    body.add(m.trim, box(0.4, 0.2, 0.4, 0.03), [x, 0.62, 0.6]);
  }
  body.add(m.cloth, box(1.7, 0.05, 1.3, 0.01), [0, 0.5, 0.85]);
  if (!cargo) return;
  // Partition low behind the seats.
  body.add(m.cloth, box(1.66, 0.62, 0.04, 0.012), [0, 0.86, 0.12]);
  const deck = 0.645;
  const [from, to] = [0.07, s.ends[0] + 0.14];
  body.add(m.cloth, box(1.7, 0.1, from - to, 0.01), [0, deck - 0.075, (from + to) / 2]);
  body.add(stainless, box(1.02, 0.022, from - to - 0.03, 0.004), [0, deck - 0.012, (from + to) / 2]);
  for (let i = 0; i < 9; i++) {
    const z = to + 0.14 + i * 0.27;
    for (const x of [-0.24, 0.24]) {
      body.add(m.chrome, tube([[x - 0.14, deck + 0.012, z], [x + 0.14, deck + 0.012, z]], 0.021, 12));
      for (const e of [-0.155, 0.155]) body.add(m.steel, box(0.018, 0.04, 0.05, 0.004), [x + e, deck + 0.012, z]);
    }
  }
  for (const side of [1, -1]) {
    body.add(stainless, rod(0.018, from - to - 0.13, 12, 0.005), [side * 0.47, deck + 0.085, (from + to) / 2 - 0.015], [Math.PI / 2, 0, 0]);
    for (let i = 0; i < 4; i++) body.add(stainless, turned([[0.012, 0], [0.012, 0.085]], 8), [side * 0.47, deck, to + 0.12 + i * 0.7]);
    // Trim panels along the sides of the bay.
    body.add(m.cloth, box(0.035, 0.55, from - to - 0.95, 0.012), [side * 0.86, 0.88, (from + to) / 2 + 0.47]);
  }
  body.add(m.steel, box(0.12, 0.08, 0.05, 0.015), [0, deck + 0.04, from - 0.05]);
}

function roofFittings(s: Spec, shape: Shape, body: Assembly, brake: Assembly, lamp: THREE.Material) {
  const m = mats(true);
  for (const side of [1, -1]) {
    const x = side * 0.62;
    const rail = Array.from({ length: 13 }, (_, i) => {
      const z = lerp(-2.15, 0.35, i / 12);
      return [x, shape.roofAt(x, z) + 0.052, z] as V3;
    });
    body.add(m.alloy, tube(rail, 0.016, 8));
    for (const z of [-2.1, -0.9, 0.3]) body.add(m.trim, box(0.05, 0.05, 0.13, 0.015), [x, shape.roofAt(x, z) + 0.022, z]);
  }
  // A short fin aerial.
  const z = -2.05;
  const fin = new THREE.Shape([new THREE.Vector2(0.1, 0), new THREE.Vector2(-0.1, 0), new THREE.Vector2(-0.085, 0.062), new THREE.Vector2(-0.05, 0.065)]);
  const g = new THREE.ExtrudeGeometry(fin, { depth: 0.022, bevelEnabled: true, bevelSize: 0.008, bevelThickness: 0.012, bevelSegments: 1 });
  body.add(m.trim, mapped(shaded(g.translate(0, 0, -0.011).rotateY(-Math.PI / 2), 0.9)), [0, shape.roofAt(0, z) - 0.006, z]);
  // The high stop lamp over the tail door.
  const back = s.ends[0];
  body.add(m.trim, box(0.36, 0.045, 0.07, 0.015), [0, shape.top(back + 0.02) + 0.006, back + 0.02]);
  brake.add(lamp, box(0.3, 0.022, 0.012, 0.004), [0, shape.top(back + 0.02) + 0.005, back - 0.018]);
}

function buildVan(far: boolean, color: string): Van {
  const s = vanSpec;
  const lampMats = lampMaterials();
  const level = far ? "far" : "fine";
  const { kit, shape } = dress(s, { detail: far ? distant : fine, level, color, interior: !far, sharp: far ? 1 : 0.05 }, lampMats);
  const m = mats(true);
  if (!far) {
    running(s, kit.body, true);
    fittings(s, kit.body, true);
    roofFittings(s, shape, kit.body, kit.lamps.brake, lampMats.brake);
    // The sliding doors' rails, let into the rear quarters.
    for (const side of [1, -1]) {
      const rail = (y: number, off: number) => Array.from({ length: 9 }, (_, i) => {
        const z = lerp(-2.22, -0.96, i / 8);
        return [side * (shape.sideAt(z, y) + off), y, z] as V3;
      });
      kit.body.add(m.rubber, tube(rail(1.07, -0.006), 0.016, 8));
      kit.body.add(m.trim, tube(rail(1.066, 0.008), 0.006, 6));
      // Black pillar between the front and sliding doors' glass, and a chrome strip at the sill.
      kit.body.add(m.trim, tube(Array.from({ length: 7 }, (_, i) => {
        const y = lerp(1.19, 1.6, i / 6);
        return [side * (shape.sideAt(0.285, y) - 0.001), y, 0.285] as V3;
      }), 0.008, 6));
      kit.body.add(m.chrome, tube(Array.from({ length: 11 }, (_, i) => {
        const z = lerp(-1.0, 1.0, i / 10);
        return [side * (shape.sideAt(z, 0.5) + 0.004), 0.5, z] as V3;
      }), 0.011, 6));
    }
  }
  const hinge: V3 = [0, 1.69, s.ends[0] + 0.02];
  const v = assemble(s, far ? "vanFar" : "van", kit, level);
  const tailgate = new THREE.Group();
  tailgate.name = "tailgate";
  tailgate.position.set(...hinge);
  const door = kit.hatch.build("tailDoor");
  door.position.set(-hinge[0], -hinge[1], -hinge[2]);
  tailgate.add(door);
  v.body.add(tailgate);
  if (far) return { ...v, tailgate, update: (angle) => void (tailgate.rotation.x = angle) };

  // Gas struts: a barrel pinned to the body and a rod pinned to the door, always pointing at each other.
  const unit = (r: number, material: THREE.Material) => {
    const g = new THREE.CylinderGeometry(r, r, 1, 10).translate(0, 0.5, 0);
    const a = new Assembly();
    for (const x of [-0.765, 0.765]) a.add(material, mapped(g.clone().toNonIndexed()), [x, 0, 0]);
    g.dispose();
    const mesh = a.build().children[0] as THREE.Mesh;
    v.body.add(mesh);
    return mesh;
  };
  const barrel = unit(0.013, m.trim);
  const piston = unit(0.0065, m.chrome);
  const onBody = new THREE.Vector3(0, 1.16, s.ends[0] + 0.1);
  const onDoor = new THREE.Vector3(0, 1.4 - hinge[1], s.ends[0] - 0.005 - hinge[2]);
  const up = new THREE.Vector3(0, 1, 0);
  const update = (angle: number) => {
    tailgate.rotation.x = angle;
    const end = onDoor.clone().applyAxisAngle(new THREE.Vector3(1, 0, 0), angle).add(tailgate.position);
    const way = end.clone().sub(onBody);
    const length = way.length();
    way.normalize();
    barrel.position.copy(onBody);
    barrel.quaternion.setFromUnitVectors(up, way);
    barrel.scale.set(1, Math.min(length, 0.34), 1);
    piston.position.copy(end);
    piston.quaternion.setFromUnitVectors(up, way.clone().negate());
    piston.scale.set(1, Math.max(0.02, length - 0.3), 1);
  };
  update(0);
  return { ...v, tailgate, update };
}

export const van = () => buildVan(false, "#2b333c");
export const vanFar = () => buildVan(true, "#2b333c");

/* ---------- Parked cars ---------- */
const rounded = (z0: number, z1: number, y0: number, y1: number, r = 0.05): P2[] => [[z0, y0 + r], [z0 + r, y0], [z1 - r, y0], [z1, y0 + r], [z1, y1 - r], [z1 - r, y1], [z0 + r, y1], [z0, y1 - r]];
const screen = (cowl: number, cowlHalf: number, roof: number, roofHalf: number): P2[] => [[0, cowl], [cowlHalf * 0.6, cowl - 0.012], [cowlHalf, cowl - 0.06], [roofHalf, roof + 0.03], [roofHalf * 0.6, roof], [0, roof - 0.01], [-roofHalf * 0.6, roof], [-roofHalf, roof + 0.03], [-cowlHalf, cowl - 0.06], [-cowlHalf * 0.6, cowl - 0.012]];
const lid = (z0: number, z1: number, half: number): P2[] => [[half, z0], [half * 0.94, z1 - 0.05], [half * 0.7, z1], [-half * 0.7, z1], [-half * 0.94, z1 - 0.05], [-half, z0], [-half * 0.85, z0 - 0.03], [half * 0.85, z0 - 0.03]];

export const carSpecs: Spec[] = [
  // Saloon: 4.72 by 1.83 by 1.45.
  {
    wheelbase: 2.78,
    track: [1.57, 1.58],
    tyre: { radius: 0.325, width: 0.215, rim: 0.216 },
    ends: [-2.3, 2.21],
    nose: [[0.2, 0.05], [0.32, 0.12], [0.55, 0.13], [0.68, 0.09], [0.78, 0]],
    tail: [[0.3, 0.05], [0.45, 0.12], [0.65, 0.11], [0.85, 0.09], [1.02, 0]],
    top: [[-2.3, 1.0], [-2.15, 1.07], [-1.6, 1.13], [-1.45, 1.16], [-0.95, 1.4], [-0.4, 1.45], [0.1, 1.44], [0.35, 1.39], [1.15, 0.99], [1.5, 0.93], [1.9, 0.86], [2.21, 0.76]],
    sill: [[-2.3, 0.34], [-1.8, 0.24], [1.6, 0.22], [2.21, 0.24]],
    belt: [[-2.3, 0.98], [-1.4, 1.02], [-0.2, 0.96], [1.15, 0.91], [1.7, 0.83], [2.21, 0.68]],
    cant: [[-2.3, 0.95], [-1.4, 1.08], [-0.9, 1.33], [-0.3, 1.37], [0.3, 1.33], [1.15, 0.94], [2.21, 0.72]],
    half: [[-2.3, 0.79], [-1.9, 0.89], [-1.0, 0.915], [1.2, 0.915], [1.9, 0.87], [2.21, 0.76]],
    windows: [{ at: [[0.02, 0.99], [1.0, 0.955], [0.32, 1.31], [0.02, 1.335]] }, { at: [[-1.19, 1.05], [-0.07, 0.995], [-0.07, 1.335], [-0.45, 1.345], [-0.86, 1.3]] }],
    screens: [{ at: screen(1.14, 0.72, 0.32, 0.6) }, { at: [[0, -1.43], [0.66, -1.39], [0.58, -0.96], [0, -0.92], [-0.58, -0.96], [-0.66, -1.39]] }],
    doors: [[[-0.04, 0.34], [0.93, 0.34], [1.03, 0.6], [1.14, 0.93], [0.35, 1.36], [-0.04, 1.38]], [[-0.95, 0.34], [-0.05, 0.34], [-0.05, 1.38], [-0.7, 1.35], [-1.3, 1.05], [-1.05, 0.7]]],
    handles: [[0.1, 0.87], [-0.85, 0.9]],
    lids: [lid(1.22, 2.15, 0.7), lid(-1.5, -2.22, 0.66).map(([x, z]) => [x, z] as P2)],
    head: [[0.46, 0.62], [0.8, 0.63], [0.9, 0.73], [0.74, 0.745], [0.48, 0.71]],
    grille: [[-0.2, 0.55], [0.36, 0.55], [0.42, 0.7], [-0.2, 0.71]],
    tailLamp: [[0.5, 0.8], [1.1, 0.8], [1.1, 0.95], [0.52, 0.95]],
    apron: 0.34,
    mirror: [0.95, 0.98],
  },
  // Small SUV: 4.5 by 1.86 by 1.68.
  {
    wheelbase: 2.68,
    track: [1.59, 1.6],
    tyre: { radius: 0.355, width: 0.225, rim: 0.229 },
    ends: [-2.17, 2.09],
    nose: [[0.3, 0.05], [0.42, 0.12], [0.68, 0.13], [0.82, 0.08], [0.95, 0]],
    tail: [[0.4, 0.05], [0.52, 0.11], [0.75, 0.09], [1.2, 0.08], [1.55, 0.02], [1.7, 0]],
    top: [[-2.17, 1.48], [-1.95, 1.62], [-1.0, 1.665], [0.0, 1.655], [0.32, 1.59], [1.08, 1.15], [1.45, 1.09], [1.85, 1.01], [2.09, 0.9]],
    sill: [[-2.17, 0.45], [-1.7, 0.33], [1.6, 0.31], [2.09, 0.33]],
    belt: [[-2.17, 1.2], [-1.0, 1.12], [0.2, 1.08], [1.1, 1.05], [1.6, 0.97], [2.09, 0.83]],
    cant: [[-2.17, 1.38], [-1.9, 1.51], [-0.8, 1.565], [0.2, 1.54], [1.08, 1.09], [2.09, 0.87]],
    half: [[-2.17, 0.82], [-1.8, 0.915], [-1.0, 0.93], [1.2, 0.93], [1.8, 0.9], [2.09, 0.8]],
    windows: [{ at: [[0.0, 1.14], [0.95, 1.11], [0.27, 1.51], [0.0, 1.52]] }, { at: rounded(-1.02, -0.09, 1.16, 1.52) }, { at: [[-1.82, 1.23], [-1.12, 1.18], [-1.12, 1.515], [-1.62, 1.49]], dark: true }],
    screens: [{ at: screen(1.06, 0.72, 0.3, 0.62) }],
    doors: [[[-0.06, 0.44], [0.86, 0.44], [1.0, 0.75], [1.08, 1.08], [0.32, 1.565], [-0.06, 1.575]], [[-1.0, 0.44], [-0.07, 0.44], [-0.07, 1.575], [-1.08, 1.57], [-1.08, 0.82]]],
    handles: [[0.08, 1.02], [-0.92, 1.05]],
    lids: [lid(1.16, 2.02, 0.72)],
    head: [[0.48, 0.76], [0.82, 0.77], [0.91, 0.87], [0.72, 0.885], [0.5, 0.85]],
    grille: [[-0.2, 0.62], [0.4, 0.62], [0.46, 0.85], [-0.2, 0.86]],
    tailLamp: [[0.68, 1.02], [1.1, 1.02], [1.1, 1.36], [0.68, 1.36]],
    rearGlass: [[-0.2, 1.22], [0.6, 1.22], [0.55, 1.48], [-0.2, 1.5]],
    apron: 0.52,
    mirror: [0.9, 1.11],
  },
  // Pickup: 5.36 by 1.96 by 1.9.
  {
    wheelbase: 3.35,
    track: [1.65, 1.65],
    tyre: { radius: 0.39, width: 0.255, rim: 0.229 },
    ends: [-2.71, 2.5],
    nose: [[0.35, 0.05], [0.5, 0.14], [0.75, 0.15], [1.05, 0.09], [1.2, 0]],
    tail: [[0.45, 0.02], [0.55, 0.08], [0.66, 0.08], [0.72, 0.02], [1.3, 0.02], [1.4, 0]],
    top: [[-2.71, 1.36], [-0.82, 1.38], [-0.62, 1.82], [-0.3, 1.895], [0.6, 1.885], [0.85, 1.82], [1.5, 1.36], [1.85, 1.3], [2.3, 1.23], [2.5, 1.14]],
    sill: [[-2.71, 0.56], [-2.2, 0.48], [1.9, 0.46], [2.5, 0.48]],
    belt: [[-2.71, 1.29], [-0.85, 1.31], [0.4, 1.3], [1.5, 1.27], [2.0, 1.17], [2.5, 1.05]],
    cant: [[-2.71, 1.31], [-0.85, 1.33], [-0.62, 1.73], [-0.3, 1.79], [0.6, 1.775], [1.5, 1.31], [2.5, 1.09]],
    half: [[-2.71, 0.93], [-2.3, 0.975], [1.8, 0.975], [2.3, 0.94], [2.5, 0.88]],
    windows: [{ at: [[0.34, 1.36], [1.36, 1.33], [0.73, 1.74], [0.34, 1.75]] }, { at: rounded(-0.55, 0.24, 1.37, 1.75), dark: true }],
    screens: [{ at: screen(1.48, 0.8, 0.82, 0.7) }, { at: [[0, -0.8], [0.62, -0.79], [0.6, -0.65], [0, -0.64], [-0.6, -0.65], [-0.62, -0.79]], dark: true }],
    doors: [[[0.29, 0.6], [1.22, 0.6], [1.42, 0.95], [1.47, 1.32], [0.8, 1.8], [0.29, 1.81]], [[-0.64, 0.6], [0.27, 0.6], [0.27, 1.81], [-0.64, 1.81]]],
    handles: [[0.42, 1.2], [-0.5, 1.2]],
    lids: [lid(1.55, 2.42, 0.8)],
    head: [[0.56, 0.9], [0.9, 0.9], [0.96, 1.06], [0.58, 1.05]],
    grille: [[-0.2, 0.74], [0.5, 0.74], [0.52, 1.07], [-0.2, 1.08]],
    tailLamp: [[0.8, 0.92], [1.1, 0.92], [1.1, 1.27], [0.8, 1.27]],
    apron: 0.66,
    mirror: [1.35, 1.34],
  },
  // Estate: 4.76 by 1.83 by 1.48.
  {
    wheelbase: 2.8,
    track: [1.57, 1.58],
    tyre: { radius: 0.325, width: 0.215, rim: 0.216 },
    ends: [-2.31, 2.23],
    nose: [[0.2, 0.05], [0.32, 0.12], [0.55, 0.13], [0.68, 0.09], [0.78, 0]],
    tail: [[0.32, 0.05], [0.45, 0.11], [0.68, 0.09], [1.0, 0.09], [1.3, 0.03], [1.45, 0]],
    top: [[-2.31, 1.27], [-2.05, 1.43], [-1.2, 1.475], [0.0, 1.47], [0.35, 1.41], [1.16, 0.99], [1.5, 0.93], [1.92, 0.86], [2.23, 0.76]],
    sill: [[-2.31, 0.36], [-1.8, 0.24], [1.6, 0.22], [2.23, 0.24]],
    belt: [[-2.31, 1.03], [-1.4, 1.01], [-0.2, 0.96], [1.15, 0.91], [1.7, 0.83], [2.23, 0.68]],
    cant: [[-2.31, 1.18], [-2.0, 1.34], [-1.0, 1.39], [0.2, 1.37], [1.15, 0.94], [2.23, 0.72]],
    half: [[-2.31, 0.8], [-1.9, 0.895], [-1.0, 0.915], [1.2, 0.915], [1.9, 0.87], [2.23, 0.76]],
    windows: [{ at: [[0.02, 0.99], [1.0, 0.955], [0.32, 1.33], [0.02, 1.35]] }, { at: rounded(-1.02, -0.07, 1.02, 1.345) }, { at: [[-2.0, 1.07], [-1.12, 1.04], [-1.12, 1.345], [-1.82, 1.31]], dark: true }],
    screens: [{ at: screen(1.15, 0.72, 0.33, 0.6) }],
    doors: [[[-0.04, 0.34], [0.93, 0.34], [1.03, 0.6], [1.14, 0.93], [0.35, 1.38], [-0.04, 1.4]], [[-0.95, 0.34], [-0.05, 0.34], [-0.05, 1.4], [-1.08, 1.39], [-1.08, 0.72]]],
    handles: [[0.1, 0.87], [-0.92, 0.91]],
    lids: [lid(1.23, 2.17, 0.7)],
    head: [[0.46, 0.62], [0.8, 0.63], [0.9, 0.73], [0.74, 0.745], [0.48, 0.71]],
    grille: [[-0.2, 0.55], [0.36, 0.55], [0.42, 0.7], [-0.2, 0.71]],
    tailLamp: [[0.66, 0.9], [1.1, 0.9], [1.1, 1.18], [0.66, 1.18]],
    rearGlass: [[-0.2, 1.06], [0.6, 1.06], [0.54, 1.3], [-0.2, 1.32]],
    apron: 0.36,
    mirror: [0.95, 0.98],
  },
];
const carColours = ["#8d949c", "#2c4a6e", "#d9dad6", "#6e1c22"];

/** Removes geometry from a pickup's back and lines the load bed. */
function loadBed(s: Spec, body: Assembly, paint: THREE.Material) {
  const m = mats();
  const [from, to] = [-0.9, s.ends[0] + 0.09];
  const [z, len] = [(from + to) / 2, from - to];
  // A lined floor laid just above the body's closed top, within raised rails.
  body.add(m.trim, box(1.62, 0.02, len, 0), [0, 1.388, z]);
  for (const side of [1, -1]) {
    body.add(paint, box(0.075, 0.19, len + 0.06, 0), [side * 0.845, 1.38, z]);
    body.add(m.trim, box(0.085, 0.016, len + 0.07, 0), [side * 0.845, 1.482, z]);
  }
  body.add(paint, box(1.66, 0.17, 0.075, 0), [0, 1.39, to]);
  body.add(paint, box(1.66, 0.17, 0.075, 0), [0, 1.39, from]);
  for (let i = -3; i <= 3; i++) body.add(m.alloy, box(0.07, 0.014, len - 0.12, 0), [i * 0.22, 1.404, z]);
}

/** A parked car: 0 saloon, 1 small SUV, 2 pickup, 3 estate. One group, wheels in place. A close one is cut finer. */
export function car(which: 0 | 1 | 2 | 3, close = false) {
  const s = carSpecs[which]!;
  const lampMats = lampMaterials();
  // Parked: every lamp is off, so they need only a lens colour for the front and one for the back.
  lampMats.head.emissiveIntensity = 0;
  lampMats.tail.emissiveIntensity = 0;
  const off = { head: lampMats.head, tail: lampMats.tail, brake: lampMats.tail, indicatorLeft: lampMats.head, indicatorRight: lampMats.head };
  const color = carColours[which]!;
  const { kit, paint } = dress(s, { detail: close ? medium : parked, level: "medium", color, interior: false, sharp: close ? 0.06 : 0.17 }, off);
  if (which === 2) loadBed(s, kit.body, paint);
  const m = mats();
  const parts = wheelParts(s.tyre, "medium", close);
  const all = new Assembly();
  for (const [x, z] of [[s.track[0] / 2, s.wheelbase / 2], [-s.track[0] / 2, s.wheelbase / 2], [s.track[1] / 2, -s.wheelbase / 2], [-s.track[1] / 2, -s.wheelbase / 2]] as const) {
    for (const g of parts.rubber) all.add(m.rubber, onAxle(g.clone(), Math.sign(x)), [x, s.tyre.radius, z]);
    for (const g of parts.alloy) all.add(m.alloy, onAxle(g.clone(), Math.sign(x)), [x, s.tyre.radius, z]);
  }
  for (const a of [kit.body, ...Object.values(kit.lamps)]) for (const mesh of a.build().children as THREE.Mesh[]) all.add(mesh.material as THREE.Material, mesh.geometry);
  const group = all.build(`car${which}`);
  return group;
}

/* ---------- The hearse ---------- */
export const hearseSpec: Spec = {
  wheelbase: 3.4,
  track: [1.64, 1.65],
  tyre: { radius: 0.365, width: 0.235, rim: 0.229 },
  ends: [-3.6, 2.57],
  nose: [[0.25, 0.05], [0.38, 0.12], [0.62, 0.13], [0.74, 0.09], [0.95, 0]],
  tail: [[0.36, 0.04], [0.48, 0.1], [0.7, 0.09], [1.2, 0.08], [1.6, 0.04], [1.85, 0]],
  top: [[-3.6, 1.77], [-3.4, 1.85], [-2.2, 1.88], [-0.4, 1.875], [0.3, 1.83], [0.6, 1.74], [1.35, 1.21], [1.65, 1.13], [2.2, 1.05], [2.57, 0.93]],
  sill: [[-3.6, 0.45], [-2.9, 0.33], [-1.0, 0.29], [2.0, 0.28], [2.57, 0.3]],
  belt: [[-3.6, 1.2], [-1.6, 1.18], [0.0, 1.12], [1.35, 1.09], [1.9, 1.0], [2.57, 0.83]],
  cant: [[-3.6, 1.68], [-3.3, 1.74], [-0.4, 1.75], [0.3, 1.71], [0.6, 1.64], [1.35, 1.15], [2.57, 0.87]],
  half: [[-3.6, 0.88], [-3.2, 0.965], [1.4, 0.975], [2.2, 0.93], [2.57, 0.82]],
  windows: [
    { at: [[0.2, 1.19], [1.2, 1.155], [0.56, 1.66], [0.2, 1.68]] },
    { at: rounded(-1.5, 0.04, 1.2, 1.68, 0.09) },
  ],
  screens: [{ at: screen(1.33, 0.73, 0.6, 0.62) }],
  doors: [[[0.13, 0.46], [1.08, 0.46], [1.22, 0.72], [1.33, 1.13], [0.55, 1.73], [0.13, 1.76]], [[-1.04, 0.46], [0.11, 0.46], [0.11, 1.76], [-1.55, 1.76], [-1.55, 0.95], [-1.22, 0.8]]],
  handles: [[0.27, 1.03], [-0.05, 1.03]],
  lids: [lid(1.42, 2.5, 0.74)],
  head: [[0.5, 0.74], [0.84, 0.75], [0.92, 0.87], [0.72, 0.885], [0.52, 0.85]],
  grille: [[-0.2, 0.56], [0.42, 0.56], [0.46, 0.85], [-0.2, 0.86]],
  tailLamp: [[0.8, 0.8], [1.1, 0.8], [1.1, 1.55], [0.8, 1.55]],
  rearGlass: [[-0.2, 1.24], [0.62, 1.24], [0.66, 1.3], [0.62, 1.64], [0.56, 1.69], [-0.2, 1.7]],
  apron: 0.42,
  mirror: [1.16, 1.14],
};

/** Pleated cloth hanging in the plane of x = 0 along z, `height` tall, gathered by a tie. */
function curtain(a: Assembly, material: THREE.Material, z0: number, z1: number, y0: number, y1: number, x: number, along: "z" | "x") {
  const folds = Math.max(3, Math.round(Math.abs(z1 - z0) / 0.07));
  const nu = folds * 4;
  const out: number[] = [];
  const at = (u: number, v: number): V3 => {
    // Gathered toward the leading edge where the tie holds it.
    const tie = Math.exp(-(((v - 0.36) / 0.16) ** 2));
    const w = lerp(z0, z1, u * (1 - 0.42 * tie));
    const y = lerp(y0, y1, v);
    const depth = 0.022 * Math.sin(u * folds * TAU) * (1 - 0.3 * tie);
    return along === "z" ? [x + depth, y, w] : [w, y, x + depth];
  };
  for (let j = 0; j < 8; j++)
    for (let i = 0; i < nu; i++) {
      const [p, q, r, t] = [at(i / nu, j / 8), at((i + 1) / nu, j / 8), at((i + 1) / nu, (j + 1) / 8), at(i / nu, (j + 1) / 8)];
      out.push(...p, ...q, ...r, ...p, ...r, ...t, ...p, ...r, ...q, ...p, ...t, ...r);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(out), 3));
  a.add(material, mapped(shaded(g, 1.1)));
}

/** The formal car. */
export function hearse(): Vehicle {
  const s = hearseSpec;
  const lampMats = lampMaterials();
  const { kit, shape } = dress(s, { detail: medium, level: "medium", color: "#060608", interior: true, sharp: 0.09 }, lampMats);
  const m = mats(true);
  const { body } = kit;
  running(s, body, false);
  fittings(s, body, false);
  const velvet = stuff.flat("#6b5f66", 0.92);
  body.add(m.cloth, box(1.72, 0.08, 3.5, 0.01), [0, 0.66, -1.75]);
  body.add(m.cloth, box(1.7, 0.62, 0.04, 0.012), [0, 0.95, 0.1]);
  body.add(stuff.stainless(), box(1.1, 0.025, 2.9, 0.006), [0, 0.72, -2.0]);
  for (const side of [1, -1]) {
    curtain(body, velvet, -1.55, -0.72, 1.17, 1.72, side * 0.79, "z");
    curtain(body, velvet, 0.08, -0.5, 1.17, 1.72, side * 0.79, "z");
    curtain(body, velvet, side * 0.66, side * 0.2, 1.2, 1.7, s.ends[0] + 0.09, "x");
  }
  // The padded roof over the rear quarters, with its chrome edge and landau bars.
  const vinyl = m.rubber;
  for (const side of [1, -1]) {
    const patch: number[] = [];
    const rows = 8;
    const cols = 14;
    const at = (u: number, v: number): V3 => {
      // The quarter's front edge leans back as it rises.
      const y = lerp(1.19, 1.775, v);
      const front = -1.62 - 0.22 * (1 - v);
      const z = lerp(-3.45, front, u);
      return [side * (shape.sideAt(z, y) + 0.007), y, z];
    };
    for (let j = 0; j < rows; j++)
      for (let i = 0; i < cols; i++) {
        const [a, b, c, d] = [at(i / cols, j / rows), at((i + 1) / cols, j / rows), at((i + 1) / cols, (j + 1) / rows), at(i / cols, (j + 1) / rows)];
        if (side > 0) patch.push(...a, ...d, ...c, ...a, ...c, ...b);
        else patch.push(...a, ...b, ...c, ...a, ...c, ...d);
      }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(patch), 3));
    body.add(vinyl, mapped(shaded(g, 1)));
    const edge = [
      ...Array.from({ length: 7 }, (_, i) => at(i / 6, 0)),
      ...Array.from({ length: 6 }, (_, i) => at(1, (i + 1) / 6)),
      ...Array.from({ length: 6 }, (_, i) => at(1 - (i + 1) / 6, 1)),
      ...Array.from({ length: 6 }, (_, i) => at(0, 1 - (i + 1) / 6)),
    ].map(([x, y, z]) => [x + side * 0.003, y, z] as V3);
    body.add(m.chrome, tube(edge, 0.01, 6, true, 0.1));
    // The landau bar: an S with a scroll at each end, on two round bosses.
    const bar = (points: P2[]) => body.add(m.chrome, tube(points.map(([z, y]) => [side * (shape.sideAt(z, y) + 0.033), y, z] as V3), 0.017, 8));
    bar([[-2.14, 1.35], [-2.06, 1.3], [-1.98, 1.34], [-2.0, 1.42], [-2.11, 1.45], [-2.28, 1.44], [-2.52, 1.49], [-2.76, 1.55], [-2.94, 1.56], [-3.05, 1.6], [-3.07, 1.68], [-2.99, 1.72], [-2.91, 1.68], [-2.93, 1.62]]);
    for (const [z, y] of [[-2.11, 1.45], [-2.94, 1.56]] as const) body.add(m.chrome, turned([[0, 0], [0.045, 0], [0.04, 0.02], [0.02, 0.03], [0, 0.032]], 14).rotateZ((-side * Math.PI) / 2), [side * (shape.sideAt(z, y) + 0.004), y, z]);
    // Chrome along the window sills and the lower body.
    const line = (y: number, z0: number, z1: number, r: number) => body.add(m.chrome, tube(Array.from({ length: 15 }, (_, i) => {
      const z = lerp(z0, z1, i / 14);
      return [side * (shape.sideAt(z, y) + 0.003), y, z] as V3;
    }), r, 6));
    line(1.14, -3.4, 1.25, 0.011);
    line(0.52, -1.2, 1.2, 0.018);
    line(0.52, -3.3, -2.2, 0.018);
    body.add(m.chrome, tube(Array.from({ length: 12 }, (_, i) => {
      const z = lerp(-1.55, 0.1, i / 11);
      return [side * (shape.sideAt(z, 1.71) + 0.003), 1.71, z] as V3;
    }), 0.008, 5));
  }
  // Rear door: its shut line, handle and a chrome step.
  body.add(m.chrome, box(0.2, 0.03, 0.03, 0.012), [-0.52, 1.14, shape.faceAt(false, -0.52, 1.14) - 0.012]);
  const around: P2[] = [[-0.77, 0.6], [0.77, 0.6], [0.77, 1.68], [0.66, 1.76], [-0.66, 1.76], [-0.77, 1.68]];
  body.add(m.rubber, tube([...around, around[0]!].map(([x, y]) => [x, y, shape.faceAt(false, x, y) - 0.001] as V3), 0.0035, 4, false, 0.02));
  const step = Array.from({ length: 9 }, (_, i) => [-0.85 + i * 0.2125, 0.6, shape.faceAt(false, -0.85 + i * 0.2125, 0.6) - 0.012] as V3);
  body.add(m.chrome, tube(step, 0.022, 8));
  const b = s.ends[0];
  body.add(m.trim, box(0.36, 0.04, 0.06, 0.015), [0, shape.top(b + 0.03) + 0.004, b + 0.03]);
  kit.lamps.brake.add(lampMats.brake, box(0.3, 0.02, 0.012, 0.004), [0, shape.top(b + 0.03) + 0.004, b - 0.004]);
  return assemble(s, "hearse", kit, "medium");
}
