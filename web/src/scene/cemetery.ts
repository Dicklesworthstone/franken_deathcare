/**
 * A memorial park: monuments, ironwork, the buildings and what is set out for a service. Metres,
 * origin on the ground at the middle of each thing, faces and entrances toward +z. Every export
 * gives one mesh for each material, so a caller can instance it. The same call gives the same shape.
 */
import * as THREE from "three";
import { mulberry } from "../model/random";
import { Assembly, box, mapped, pipe, placed, rod, shaded, slab, TAU, turned, type V3 } from "./kit";
import { inscription, letters, type CutStyle, type InscriptionName } from "./lettering";
import { stuff } from "./stuff";

type P2 = [number, number];
const sphere = (r: number, n = 10) => turned(Array.from({ length: n / 2 + 3 }, (_, i) => [r * Math.sin((i / (n / 2 + 2)) * Math.PI), -r * Math.cos((i / (n / 2 + 2)) * Math.PI)] as P2), n);
const arc = (cx: number, cy: number, rx: number, ry: number, from: number, to: number, n: number): P2[] =>
  Array.from({ length: n + 1 }, (_, i) => {
    const a = ((from + ((to - from) * i) / n) * Math.PI) / 180;
    return [cx + rx * Math.cos(a), cy + ry * Math.sin(a)];
  });

/* ---------- Building blocks ---------- */
/** Removes triangles without area. */
function clean(g: THREE.BufferGeometry) {
  const p = g.getAttribute("position").array as Float32Array;
  const keep: number[] = [];
  const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  for (let i = 0; i < p.length; i += 9) {
    a.fromArray(p, i);
    b.fromArray(p, i + 3).sub(a);
    c.fromArray(p, i + 6).sub(a);
    if (b.cross(c).lengthSq() > 1e-18) keep.push(i / 9);
  }
  if (keep.length === p.length / 9) return g;
  const out = new THREE.BufferGeometry();
  for (const [name, attribute] of Object.entries(g.attributes)) {
    const from = attribute as THREE.BufferAttribute;
    const step = from.itemSize * 3;
    const to = new Float32Array(keep.length * step);
    keep.forEach((f, i) => to.set((from.array as Float32Array).subarray(f * step, (f + 1) * step), i * step));
    out.setAttribute(name, new THREE.BufferAttribute(to, from.itemSize));
  }
  return out;
}
function finished(a: Assembly, name: string) {
  const group = a.build(name);
  for (const m of group.children as THREE.Mesh[]) {
    m.geometry = clean(m.geometry);
    // Monument granite is finer grained than the shared surface, which is cut for paving and steps.
    const times = grained.get(m.material as THREE.Material);
    if (times) {
      const uv = m.geometry.getAttribute("uv") as THREE.BufferAttribute;
      for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * times, uv.getY(i) * times);
    }
    // A decal has no thickness to cast a shadow with.
    if ((m.material as THREE.Material).depthWrite === false) m.castShadow = false;
  }
  return group;
}
const grained = new Map<THREE.Material, number>();
/** Draws a material's pattern `times` smaller on anything built here. */
function fine(m: THREE.Material, times = 1.7) {
  grained.set(m, times);
  return m;
}
/** Triangles from a list of corners, shaded flat unless a gentler `angle` is given. */
function soup(corners: number[], angle = 0.3) {
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(corners), 3));
  return mapped(shaded(g, angle));
}
const quad = (out: number[], a: V3, b: V3, c: V3, d: V3) => out.push(...a, ...b, ...c, ...a, ...c, ...d);
/** A grid of points joined into a sheet that faces the side where u × v points. */
function sheet(nu: number, nv: number, at: (u: number, v: number) => V3, angle = 1.1, back = false) {
  const out: number[] = [];
  const grid = Array.from({ length: nv + 1 }, (_, j) => Array.from({ length: nu + 1 }, (_, i) => at(i / nu, j / nv)));
  for (let j = 0; j < nv; j++)
    for (let i = 0; i < nu; i++) {
      const [a, b, c, d] = [grid[j]![i]!, grid[j]![i + 1]!, grid[j + 1]![i + 1]!, grid[j + 1]![i]!];
      quad(out, a, b, c, d);
      if (back) quad(out, a, d, c, b);
    }
  return soup(out, angle);
}

/**
 * A moulded block of rectangular plan: each level is [half width, height, half depth], joined to the
 * next by four faces. Corners are broken by `chamfer`. Closed top and bottom.
 */
function loft(levels: [number, number, number?][], chamfer = 0.006) {
  const ring = ([hx, y, hz = hx]: [number, number, number?]): V3[] => {
    const c = Math.min(chamfer, hx * 0.4, hz * 0.4);
    const list: P2[] = c > 0 ? [[-hx + c, hz], [hx - c, hz], [hx, hz - c], [hx, -hz + c], [hx - c, -hz], [-hx + c, -hz], [-hx, -hz + c], [-hx, hz - c]] : [[-hx, hz], [hx, hz], [hx, -hz], [-hx, -hz]];
    return list.map(([x, z]) => [x, y, z]);
  };
  const out: number[] = [];
  const rings = levels.map(ring);
  const n = rings[0]!.length;
  for (let k = 0; k + 1 < rings.length; k++) for (let i = 0; i < n; i++) quad(out, rings[k]![i]!, rings[k]![(i + 1) % n]!, rings[k + 1]![(i + 1) % n]!, rings[k + 1]![i]!);
  for (let i = 1; i + 1 < n; i++) {
    out.push(...rings.at(-1)![0]!, ...rings.at(-1)![i]!, ...rings.at(-1)![i + 1]!);
    out.push(...rings[0]![0]!, ...rings[0]![i + 1]!, ...rings[0]![i]!);
  }
  return soup(out, 0.45);
}

interface Rough {
  /** How far the broken stone stands out from the face edge. */
  bulge: number;
  seed: number;
  rows?: number;
  step?: number;
  /** Which edges of the outline are broken. All by default. */
  where?: (a: P2, b: P2) => boolean;
}
/**
 * A stone of outline `outline` (anticlockwise, in x and y) and thickness `depth` along z. The two
 * faces come out flat, for polishing; the edges between them are broken rock.
 */
function pitchedStone(outline: P2[], depth: number, o: Rough) {
  const random = mulberry(o.seed);
  const rows = o.rows ?? 4;
  const step = o.step ?? 0.07;
  const points: { p: P2; n: P2; rough: number }[] = [];
  const edges = outline.map((a, i) => {
    const b = outline[(i + 1) % outline.length]!;
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]);
    return { a, b, l, n: [(b[1] - a[1]) / l, -(b[0] - a[0]) / l] as P2, rough: !o.where || o.where(a, b) };
  });
  edges.forEach((e, i) => {
    const before = edges[(i + edges.length - 1) % edges.length]!;
    const [nx, ny] = [e.n[0] + before.n[0], e.n[1] + before.n[1]];
    const nl = Math.hypot(nx, ny) || 1;
    points.push({ p: e.a, n: [nx / nl, ny / nl], rough: e.rough && before.rough ? 1 : 0 });
    const cuts = e.rough ? Math.ceil(e.l / step) : 1;
    for (let k = 1; k < cuts; k++) points.push({ p: [e.a[0] + ((e.b[0] - e.a[0]) * k) / cuts, e.a[1] + ((e.b[1] - e.a[1]) * k) / cuts], n: e.n, rough: 1 });
  });
  const grid: V3[][] = Array.from({ length: rows + 1 }, (_, k) =>
    points.map(({ p, n, rough }) => {
      const z = depth / 2 - (depth * k) / rows;
      if (k === 0 || k === rows || !rough) return [p[0], p[1], z];
      const out = o.bulge * (0.15 + 0.85 * random()) * Math.sin((Math.PI * k) / rows) ** 0.35;
      const along = (random() - 0.5) * step * 0.6;
      return [p[0] + n[0] * out - n[1] * along, p[1] + n[1] * out + n[0] * along, z + ((random() - 0.5) * depth * 0.5) / rows];
    }),
  );
  const sides: number[] = [];
  const n = points.length;
  for (let k = 0; k < rows; k++)
    for (let i = 0; i < n; i++) {
      const [a, b, c, d] = [grid[k]![i]!, grid[k + 1]![i]!, grid[k + 1]![(i + 1) % n]!, grid[k]![(i + 1) % n]!];
      if ((i + k) % 2) quad(sides, a, b, c, d);
      else quad(sides, b, c, d, a);
    }
  const shape = points.map((q) => new THREE.Vector2(...q.p));
  const faces: number[] = [];
  for (const [i, j, k] of THREE.ShapeUtils.triangulateShape(shape, [])) {
    for (const [z, order] of [[depth / 2, [i!, j!, k!]], [-depth / 2, [i!, k!, j!]]] as const) {
      // Triangulation may give either winding; turn it so the face looks outward.
      const [a, b, c] = [shape[i!]!, shape[j!]!, shape[k!]!];
      const ccw = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0;
      for (const at of ccw ? order : [order[0], order[2], order[1]]) faces.push(shape[at]!.x, shape[at]!.y, z);
    }
  }
  return { faces: soup(faces), sides: soup(sides, 0.25) };
}
const rectangle = (w: number, y0: number, y1: number): P2[] => [[-w / 2, y0], [w / 2, y0], [w / 2, y1], [-w / 2, y1]];
/** A base whose top is polished and whose four sides are pitched, from y0 up to y1. */
/** `front` leaves the side toward +z flat, for lettering. */
function pitchedBase(w: number, d: number, y0: number, y1: number, seed: number, bulge = 0.022, front = false) {
  const where = (a: P2, b: P2) => !(front && a[1] < 0 && b[1] < 0);
  const s = pitchedStone(rectangle(w - bulge, -(d - bulge) / 2, (d - bulge) / 2), y1 - y0, { bulge, seed, rows: 3, step: 0.085, where });
  const up = (g: THREE.BufferGeometry) => mapped(placed(g, [0, (y0 + y1) / 2, 0], [-Math.PI / 2, 0, 0]));
  return { faces: up(s.faces), sides: up(s.sides) };
}

/* ---------- Monuments ---------- */
export const monumentKinds = ["serpentine", "companion", "slant", "flat", "bevel", "marble", "obelisk", "celtic", "cross", "ledger", "urn", "military"] as const;
export type MonumentKind = (typeof monumentKinds)[number];

const granites = { grey: "#ffffff", black: "#46484d", rose: "#d9a79b", blue: "#9fb0c4", warm: "#e4d4c2" };
type Stone = keyof typeof granites;
/** Polishing darkens granite and deepens its colour; a broken face stays pale. */
const rich: Record<Stone, string> = { grey: "#d2d0cc", black: "#3a3c42", rose: "#c28c80", blue: "#8294ab", warm: "#c9b8a4" };
const polished = (s: Stone) => fine(stuff.granite(rich[s]));
const broken = (s: Stone) => fine(stuff.rockface(granites[s]));
const cut = (s: Stone): CutStyle => (s === "black" ? "frost" : "dark");

/** Lays an inscription on a face: `at` is the face's surface, `turn` rotates it from facing +z. */
function carve(a: Assembly, name: InscriptionName, style: CutStyle, at: V3, turn: V3 = [0, 0, 0], size = 1) {
  const text = inscription(name, style);
  const g = text.geometry().translate(0, 0, 0.0003 / size);
  a.add(text.material, g, at, turn, size);
}

/** The top edge of a die, from its right end to its left. */
type Top = "serp" | "oval" | "flat" | "peak";
function dieOutline(w: number, y0: number, h: number, top: Top): P2[] {
  const half = w / 2;
  const list: P2[] = [[-half, y0], [half, y0]];
  const n = 16;
  for (let i = 0; i <= n; i++) {
    const u = 1 - (2 * i) / n;
    const drop = top === "serp" ? 0.065 * (0.5 - 0.5 * Math.cos(Math.PI * u)) - 0.014 * u ** 8 * -1 : top === "oval" ? 0.11 * (1 - Math.sqrt(Math.max(0, 1 - 0.8 * u * u))) * 1.6 : top === "peak" ? 0.075 * Math.abs(u) : 0;
    list.push([u * half, y0 + h - drop]);
  }
  return list;
}

function serpentine(v: number) {
  const k = [
    { stone: "grey" as Stone, w: 0.76, h: 0.61, top: "serp" as Top, name: "whitcombe" as InscriptionName },
    { stone: "black" as Stone, w: 0.76, h: 0.66, top: "serp" as Top, name: "halvorsen" as InscriptionName },
    { stone: "rose" as Stone, w: 0.66, h: 0.66, top: "oval" as Top, name: "ferris" as InscriptionName },
    { stone: "blue" as Stone, w: 0.72, h: 0.56, top: "peak" as Top, name: "brannock" as InscriptionName },
    { stone: "warm" as Stone, w: 0.76, h: 0.63, top: "serp" as Top, name: "pemberton" as InscriptionName },
  ][v % 5]!;
  const a = new Assembly();
  const base = pitchedBase(1.07, 0.32, -0.04, 0.2, 11 + v);
  a.add(polished(k.stone), base.faces).add(broken(k.stone), base.sides);
  // The setting joint: a thin bed of compound under the die.
  a.add(stuff.flat("#77736c", 0.9), box(k.w - 0.012, 0.006, 0.19, 0), [0, 0.203, 0]);
  const die = pitchedStone(dieOutline(k.w - 0.02, 0.206, k.h, k.top), 0.2, { bulge: 0.017, seed: 31 + v, rows: 4, where: (p, q) => !(p[1] < 0.21 && q[1] < 0.21) });
  a.add(polished(k.stone), die.faces).add(broken(k.stone), die.sides);
  const scale = Math.min(1, (k.w - 0.08) / inscription(k.name, cut(k.stone)).w);
  carve(a, k.name, cut(k.stone), [0, 0.206 + k.h * 0.47, 0.1], [0, 0, 0], scale);
  return finished(a, "serpentine");
}

function vase(a: Assembly, stone: Stone, x: number, y: number) {
  a.add(polished(stone), turned([[0, 0], [0.058, 0], [0.058, 0.018], [0.04, 0.035], [0.05, 0.09], [0.068, 0.17], [0.072, 0.2], [0.078, 0.215], [0.078, 0.232], [0.06, 0.232], [0.052, 0.19], [0, 0.19]], 14), [x, y, 0]);
}
function companion(v: number) {
  const k = [
    { stone: "grey" as Stone, top: "serp" as Top, name: "marlowe" as InscriptionName, h: 0.62 },
    { stone: "black" as Stone, top: "oval" as Top, name: "ashgrove" as InscriptionName, h: 0.66 },
    { stone: "rose" as Stone, top: "serp" as Top, name: "ashgrove" as InscriptionName, h: 0.6 },
  ][v % 3]!;
  const a = new Assembly();
  const base = pitchedBase(1.62, 0.36, -0.04, 0.2, 51 + v);
  a.add(polished(k.stone), base.faces).add(broken(k.stone), base.sides);
  a.add(stuff.flat("#77736c", 0.9), box(1.17, 0.006, 0.19, 0), [0, 0.203, 0]);
  const die = pitchedStone(dieOutline(1.19, 0.206, k.h, k.top), 0.2, { bulge: 0.016, seed: 61 + v, rows: 3, step: 0.085, where: (p, q) => !(p[1] < 0.21 && q[1] < 0.21) });
  a.add(polished(k.stone), die.faces).add(broken(k.stone), die.sides);
  carve(a, k.name, cut(k.stone), [0, 0.206 + k.h * 0.47, 0.1]);
  for (const side of [-1, 1]) vase(a, k.stone, side * 0.705, 0.2);
  return finished(a, "companion");
}

function slant(v: number) {
  const k = [
    { stone: "grey" as Stone, w: 0.62, name: "dunmore" as InscriptionName },
    { stone: "black" as Stone, w: 0.66, name: "ferris" as InscriptionName },
    { stone: "rose" as Stone, w: 0.6, name: "brannock" as InscriptionName },
  ][v % 3]!;
  const a = new Assembly();
  const base = pitchedBase(k.w + 0.16, 0.4, -0.05, 0.1, 71 + v, 0.018);
  a.add(polished(k.stone), base.faces).add(broken(k.stone), base.sides);
  // The side view, drawn with x as the stone's depth: a low lip, the 45 degree face and the back.
  const side: P2[] = [[-0.13, 0.102], [0.14, 0.102], [0.14, 0.43], [0.095, 0.445], [-0.13, 0.22]];
  const flip: P2[] = side.map(([z, y]) => [-z, y] as P2).reverse();
  // Turned about y so that the drawing's x runs along -z.
  const stone = pitchedStone(flip, k.w, { bulge: 0.012, seed: 81 + v, rows: 6, where: (p, q) => p[0] < -0.09 && q[0] < -0.09 });
  for (const g of [stone.faces, stone.sides]) mapped(placed(g, [0, 0, 0], [0, -Math.PI / 2, 0]));
  a.add(polished(k.stone), stone.faces).add(polished(k.stone), stone.sides);
  if (v % 3 !== 1) {
    // Pitched ends and back.
    for (const x of [-k.w / 2, k.w / 2]) {
      const n: V3 = [Math.sign(x), 0, 0];
      // The lip below the face, then the sloping part behind it.
      a.add(broken(k.stone), pitched([[x, 0.108, 0.124], [x, 0.108, -0.134], [x, 0.212, -0.134], [x, 0.212, 0.124]], n, 0.012, 4, 91 + v));
      a.add(broken(k.stone), pitched([[x, 0.212, 0.124], [x, 0.212, -0.134], [x, 0.424, -0.134], [x, 0.436, -0.094]], n, 0.012, 4, 95 + v));
    }
  }
  const s = Math.min(1, (k.w - 0.04) / inscription(k.name, cut(k.stone)).w);
  // The face runs from (z 0.13, y 0.22) up and back to (z -0.095, y 0.445).
  carve(a, k.name, cut(k.stone), [0, 0.3328, 0.0178], [-Math.PI / 4, 0, 0], s * 0.98);
  return finished(a, "slant");
}

/** Broken stone over a flat four-cornered face, held at its edges. */
function pitched(c: V3[], normal: V3, bulge: number, n: number, seed: number) {
  const random = mulberry(seed);
  const turn = (() => {
    const [a, b, d] = [new THREE.Vector3(...c[0]!), new THREE.Vector3(...c[1]!), new THREE.Vector3(...c[3]!)];
    return b.sub(a).cross(d.sub(a)).dot(new THREE.Vector3(...normal)) < 0;
  })();
  const [p0, p1, p2, p3] = (turn ? [c[0]!, c[3]!, c[2]!, c[1]!] : c) as [V3, V3, V3, V3];
  return sheet(n, n, (u, w) => {
    const inner = u > 0.001 && u < 0.999 && w > 0.001 && w < 0.999;
    const h = inner ? bulge * (0.2 + 0.8 * random()) : 0.0008;
    const [ju, jw] = inner ? [u + ((random() - 0.5) * 0.6) / n, w + ((random() - 0.5) * 0.6) / n] : [u, w];
    return [0, 1, 2].map((i) => (p0[i]! * (1 - ju) + p1[i]! * ju) * (1 - jw) + (p3[i]! * (1 - ju) + p2[i]! * ju) * jw + normal[i]! * h) as V3;
  }, 0.3);
}

function flat(v: number) {
  const k = [
    { stone: "grey" as Stone, w: 0.62, d: 0.34, name: "whitcombe" as InscriptionName },
    { stone: "rose" as Stone, w: 0.62, d: 0.36, name: "dunmore" as InscriptionName },
    { stone: "black" as Stone, w: 0.7, d: 0.38, name: "ferris" as InscriptionName },
  ][v % 3]!;
  const a = new Assembly();
  const top = 0.03;
  a.add(polished(k.stone), loft([[k.w / 2, -0.08, k.d / 2], [k.w / 2, top - 0.005, k.d / 2], [k.w / 2 - 0.006, top, k.d / 2 - 0.006]], 0.008));
  const [pw, pd] = [k.w - 0.1, k.d - 0.09];
  // The bronze plaque: a field with a raised, rounded border and a bolt in each corner.
  a.add(stuff.flat("#3a2b1c", 0.55, 0.8), box(pw, 0.008, pd, 0.001), [0, top + 0.002, 0]);
  for (const s of [-1, 1]) {
    a.add(stuff.bronze(), box(pw, 0.009, 0.016, 0.003), [0, top + 0.007, s * (pd / 2 - 0.008)]);
    a.add(stuff.bronze(), box(0.016, 0.009, pd - 0.032, 0.003), [s * (pw / 2 - 0.008), top + 0.007, 0]);
    for (const t of [-1, 1]) a.add(stuff.bronze(), turned([[0, 0], [0.008, 0], [0.008, 0.002], [0.004, 0.005], [0, 0.0055]], 8), [s * (pw / 2 - 0.035), top + 0.006, t * (pd / 2 - 0.035)]);
  }
  const s = Math.min((pw - 0.06) / inscription(k.name, "bronze").w, (pd - 0.04) / inscription(k.name, "bronze").h);
  carve(a, k.name, "bronze", [0, top + 0.0061, 0.002], [-Math.PI / 2, 0, 0], s);
  return finished(a, "flat");
}

function bevel(v: number) {
  const k = [
    { stone: "grey" as Stone, w: 0.62, name: "brannock" as InscriptionName },
    { stone: "rose" as Stone, w: 0.66, name: "whitcombe" as InscriptionName },
    { stone: "blue" as Stone, w: 0.6, name: "dunmore" as InscriptionName },
  ][v % 3]!;
  const a = new Assembly();
  const [w, d, low, high] = [k.w, 0.34, 0.085, 0.15];
  const corner = (x: number, z: number): V3 => [x, z > 0 ? low : high, z];
  const [fl, fr, br, bl] = [corner(-w / 2, d / 2), corner(w / 2, d / 2), corner(w / 2, -d / 2), corner(-w / 2, -d / 2)];
  const top: number[] = [];
  quad(top, fl, fr, br, bl);
  a.add(polished(k.stone), soup(top));
  const under = (p: V3): V3 => [p[0], -0.05, p[2]];
  const sides: [V3, V3, V3][] = [[fl, fr, [0, 0, 1]], [fr, br, [1, 0, 0]], [br, bl, [0, 0, -1]], [bl, fl, [-1, 0, 0]]];
  sides.forEach(([p, q, n], i) => a.add(broken(k.stone), pitched([under(p), under(q), q, p], n, 0.016, 7, 101 + v * 4 + i)));
  const slope = Math.atan2(high - low, d);
  const s = Math.min(1, (w - 0.05) / inscription(k.name, cut(k.stone)).w, (d - 0.02) / inscription(k.name, cut(k.stone)).h);
  carve(a, k.name, cut(k.stone), [0, (low + high) / 2, 0], [slope - Math.PI / 2, 0, 0], s);
  return finished(a, "bevel");
}

function marble(v: number) {
  const k = [
    { w: 0.55, h: 0.84, top: "round", name: "old1" as InscriptionName, lean: [-0.035, 0.03], tint: "#ffffff" },
    { w: 0.5, h: 0.78, top: "shoulder", name: "old2" as InscriptionName, lean: [0.045, -0.02], tint: "#e6e2d6" },
    { w: 0.54, h: 0.72, top: "gothic", name: "old1" as InscriptionName, lean: [0.02, 0.055], tint: "#d8d6cc" },
    { w: 0.46, h: 0.66, top: "round", name: "old2" as InscriptionName, lean: [-0.06, -0.015], tint: "#cfccc2" },
  ][v % 4]!;
  const half = k.w / 2;
  const outline: P2[] = [[-half, -0.22], [half, -0.22]];
  if (k.top === "round") outline.push(...arc(0, k.h - half * 0.7, half, half * 0.7, 0, 180, 18));
  else if (k.top === "gothic") outline.push(...arc(-half * 0.55, k.h - 0.24, half * 1.55, 0.24, 0, 69, 9), ...arc(half * 0.55, k.h - 0.24, half * 1.55, 0.24, 111, 180, 9));
  else outline.push([half, k.h - 0.19], [half * 0.82, k.h - 0.17], ...arc(0, k.h - 0.17, half * 0.72, 0.17, 0, 180, 16), [-half * 0.82, k.h - 0.17], [-half, k.h - 0.19]);
  const a = new Assembly();
  const lean = new THREE.Euler(k.lean[0]!, 0, k.lean[1]!);
  const stone = slab(new THREE.Shape(outline.map((p) => new THREE.Vector2(...p))), 0.072, 0.008);
  a.add(stuff.oldstone(k.tint), mapped(stone.applyMatrix4(new THREE.Matrix4().makeRotationFromEuler(lean))));
  const s = (k.w - 0.07) / 0.44;
  const size = Math.min(1, s);
  const at = new THREE.Vector3(0, k.h - (k.top === "shoulder" ? 0.14 : 0.1) - 0.21 * size, 0.036).applyEuler(lean);
  carve(a, k.name, "worn", [at.x, at.y, at.z], [k.lean[0]!, 0, k.lean[1]!], size);
  return finished(a, "marble");
}

function obelisk(v: number) {
  const k = [
    { stone: "grey" as Stone, height: 4.2 },
    { stone: "warm" as Stone, height: 3.4 },
    { stone: "black" as Stone, height: 3.1 },
  ][v % 3]!;
  const a = new Assembly();
  const stone = polished(k.stone);
  // Two rough steps, then the moulded plinth, the die, its cap and the shaft.
  let y = -0.06;
  for (const [w, h, seed] of [[1.5, 0.28, 1], [1.18, 0.22, 2]] as const) {
    const step = pitchedBase(w, w, y, y + h, 111 + seed + v, 0.03);
    a.add(stone, step.faces).add(broken(k.stone), step.sides);
    y += h;
  }
  a.add(stone, loft([[0.46, y], [0.46, y + 0.09], [0.45, y + 0.1], [0.43, y + 0.11], [0.4, y + 0.13], [0.385, y + 0.16], [0.385, y + 0.18]]));
  y += 0.18;
  const die = 0.66;
  a.add(stone, loft([[0.35, y], [0.35, y + die]], 0.012));
  carve(a, "obelisk", cut(k.stone), [0, y + die / 2, 0.35]);
  y += die;
  a.add(stone, loft([[0.36, y], [0.37, y + 0.02], [0.39, y + 0.04], [0.43, y + 0.06], [0.45, y + 0.085], [0.45, y + 0.16], [0.43, y + 0.175], [0.3, y + 0.235], [0.3, y + 0.27]]));
  y += 0.27;
  a.add(stone, loft([[0.29, y], [0.29, y + 0.09], [0.25, y + 0.11], [0.235, y + 0.14]]));
  y += 0.14;
  const tip = k.height - y - 0.3;
  a.add(stone, loft([[0.22, y], [0.135, y + tip], [0.128, y + tip + 0.012], [0.004, y + tip + 0.3]], 0.004));
  return finished(a, "obelisk");
}

/** A raised ribbon along a path in the plane z = `z`, weaving in and out by `lift`. */
function ribbon(path: (t: number) => [number, number, number], n: number, width: number, high: number, face: 1 | -1) {
  const rows: V3[][] = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const [x, y, z] = path(t);
    const [x0, y0] = path(Math.max(0, t - 0.002));
    const [x1, y1] = path(Math.min(1, t + 0.002));
    const l = Math.hypot(x1 - x0, y1 - y0) || 1;
    const [nx, ny] = [-(y1 - y0) / l, (x1 - x0) / l];
    const at = (s: number, h: number): V3 => [x + nx * s, y + ny * s, z + face * h];
    rows.push([at(width / 2, -0.004), at(width * 0.26, high), at(-width * 0.26, high), at(-width / 2, -0.004)]);
  }
  const out: number[] = [];
  for (let i = 0; i < n; i++)
    for (let k = 0; k < 3; k++) {
      const [a, b, c, d] = [rows[i]![k]!, rows[i]![k + 1]!, rows[i + 1]![k + 1]!, rows[i + 1]![k]!];
      if (face > 0) quad(out, a, b, c, d);
      else quad(out, a, d, c, b);
    }
  return soup(out, 0.8);
}

function celtic(v: number) {
  const k = [
    { stone: "grey" as Stone, scale: 1 },
    { stone: "warm" as Stone, scale: 0.86 },
    { stone: "blue" as Stone, scale: 1.12 },
  ][v % 3]!;
  const a = new Assembly();
  const stone = broken(k.stone);
  const smooth = polished(k.stone);
  const base = pitchedBase(0.86, 0.5, -0.05, 0.2, 131 + v, 0.026);
  a.add(smooth, base.faces).add(stone, base.sides);
  a.add(smooth, loft([[0.34, 0.2, 0.19], [0.34, 0.23, 0.19], [0.29, 0.52, 0.14], [0.27, 0.535, 0.125]], 0.012));
  const slope = Math.atan2(0.05, 0.29);
  carve(a, "celtic", "dark", [0, 0.375, 0.1662], [-slope, 0, 0], 0.98);
  // The shaft tapers into the head, whose centre stands at cy.
  const cy = 1.66;
  const [foot, neck, arm, reach] = [0.155, 0.118, 0.105, 0.37];
  const c = 0.052;
  const outline: P2[] = [
    [-foot, 0.53], [foot, 0.53], [neck, cy - arm - c],
    ...arc(neck + c, cy - arm - c, c, c, 180, 90, 5),
    [reach - 0.07, cy - arm], [reach, cy - arm - 0.022], [reach, cy + arm + 0.022], [reach - 0.07, cy + arm],
    ...arc(neck + c, cy + arm + c, c, c, 270, 180, 5),
    [neck, cy + 0.34], [neck + 0.022, cy + 0.42], [-neck - 0.022, cy + 0.42], [-neck, cy + 0.34],
    ...arc(-neck - c, cy + arm + c, c, c, 0, -90, 5),
    [-reach + 0.07, cy + arm], [-reach, cy + arm + 0.022], [-reach, cy - arm - 0.022], [-reach + 0.07, cy - arm],
    ...arc(-neck - c, cy - arm - c, c, c, 90, 0, 5),
  ];
  const depth = 0.15;
  a.add(smooth, slab(new THREE.Shape(outline.map((p) => new THREE.Vector2(...p))), depth, 0.012));
  const ring = new THREE.Shape().absarc(0, 0, 0.3, 0, TAU) as THREE.Shape;
  ring.holes.push(new THREE.Path().absarc(0, 0, 0.21, 0, TAU, true) as THREE.Path);
  a.add(smooth, slab(ring, 0.096, 0.012, 28), [0, cy, 0]);
  for (const face of [1, -1] as const) {
    const z = face * (depth / 2);
    // A three-strand plait up the shaft, each strand passing over and under the others.
    const top = cy - 0.14;
    for (let s = 0; s < 3; s++)
      a.add(smooth, ribbon((t) => {
        const y = 0.6 + t * (top - 0.6);
        const phase = t * TAU * 3 + (s * TAU) / 3;
        const wide = 0.082 - 0.026 * t;
        return [wide * Math.sin(phase), y, z + face * 0.004 * Math.sin(2 * phase)];
      }, 38, 0.026, 0.01, face));
    // Raised borders follow the edges.
    for (const side of [-1, 1]) {
      a.add(smooth, ribbon((t) => [side * (foot - 0.02 - (foot - neck) * t), 0.57 + t * (cy - arm - 0.07 - 0.57), z], 2, 0.016, 0.009, face));
      // Twined pairs along the arms and the head.
      for (const s of [0, Math.PI]) {
        a.add(smooth, ribbon((t) => [side * (0.11 + t * 0.23), cy + 0.052 * Math.sin(t * TAU * 1.5 + s), z + face * 0.003 * Math.cos(t * TAU * 3 + s)], 13, 0.022, 0.009, face));
      }
    }
    for (const s of [0, Math.PI]) a.add(smooth, ribbon((t) => [0.052 * Math.sin(t * TAU * 1.5 + s), cy + 0.11 + t * 0.26, z + face * 0.003 * Math.cos(t * TAU * 3 + s)], 13, 0.022, 0.009, face));
    // A knotted band round the ring, in the four openings and behind the arms.
    for (let q = 0; q < 4; q++)
      for (const s of [0, Math.PI])
        a.add(smooth, ribbon((t) => {
          const at = (q + 0.22 + t * 0.56) * (Math.PI / 2);
          const r = 0.255 + 0.022 * Math.sin(t * TAU * 1.5 + s);
          return [r * Math.cos(at), cy + r * Math.sin(at), face * (0.048 + 0.002 * Math.cos(t * TAU * 3 + s))];
        }, 9, 0.018, 0.008, face));
    const boss = turned([[0, 0.014], [0.03, 0.02], [0.038, 0.014], [0.046, 0.006], [0.062, 0.012], [0.076, 0.008], [0.08, -0.004]].reverse() as P2[], 14);
    a.add(smooth, mapped(boss.rotateX((face * Math.PI) / 2)), [0, cy, z]);
  }
  const g = finished(a, "celtic");
  for (const m of g.children as THREE.Mesh[]) m.geometry.scale(k.scale, k.scale, k.scale).translate(0, 0.05 * (k.scale - 1), 0);
  return g;
}

function cross(v: number) {
  const k = [
    { stone: "grey" as Stone, h: 1.25, finish: "smooth" },
    { stone: "warm" as Stone, h: 1.05, finish: "rough" },
    { stone: "rose" as Stone, h: 1.45, finish: "smooth" },
  ][v % 3]!;
  const a = new Assembly();
  const smooth = polished(k.stone);
  let y = -0.05;
  // Three steps, the lowest rough.
  for (const [w, d, h, i] of [[0.94, 0.56, 0.2, 0], [0.72, 0.42, 0.15, 1], [0.52, 0.3, 0.17, 2]] as const) {
    const step = pitchedBase(w, d, y, y + h, 141 + i + v, i === 2 ? 0.01 : 0.022, i === 2);
    a.add(smooth, step.faces).add(i === 2 ? smooth : broken(k.stone), step.sides);
    y += h;
  }
  carve(a, "crossbase", "dark", [0, y - 0.085, 0.1455], [0, 0, 0], 0.8);
  const [s, h] = [0.085, k.h];
  const bar = y + h * 0.66;
  const reach = h * 0.33;
  const outline: P2[] = [[-s - 0.012, y], [s + 0.012, y], [s, bar - s], [reach, bar - s], [reach, bar + s], [s, bar + s], [s, y + h], [-s, y + h], [-s, bar + s], [-reach, bar + s], [-reach, bar - s], [-s, bar - s]];
  if (k.finish === "rough") {
    const c = pitchedStone(outline, 0.13, { bulge: 0.012, seed: 151 + v, rows: 4, step: 0.09 });
    a.add(smooth, c.faces).add(broken(k.stone), c.sides);
  } else a.add(smooth, slab(new THREE.Shape(outline.map((p) => new THREE.Vector2(...p))), 0.13, 0.022));
  return finished(a, "cross");
}

function ledger(v: number) {
  const k = [
    { stone: "grey" as Stone, name: "halvorsen" as InscriptionName },
    { stone: "black" as Stone, name: "lindqvist" as InscriptionName },
    { stone: "rose" as Stone, name: "okonski" as InscriptionName },
  ][v % 3]!;
  const a = new Assembly();
  const kerb = pitchedBase(1.04, 2.26, -0.06, 0.07, 161 + v, 0.018);
  a.add(polished(k.stone), kerb.faces).add(broken(k.stone), kerb.sides);
  a.add(polished(k.stone), loft([[0.45, 0.07, 1.06], [0.45, 0.15, 1.06], [0.438, 0.165, 1.048], [0.41, 0.178, 1.02]], 0.02));
  // A raised panel line near the edge.
  for (const s of [-1, 1]) {
    a.add(polished(k.stone), box(0.022, 0.008, 1.92, 0.003), [s * 0.37, 0.18, 0]);
    a.add(polished(k.stone), box(0.718, 0.008, 0.022, 0.003), [0, 0.18, s * 0.949]);
  }
  carve(a, k.name, cut(k.stone), [0, 0.1783, -0.45], [-Math.PI / 2, 0, 0], 1.02);
  return finished(a, "ledger");
}

function urn(v: number) {
  const k = [
    { stone: "grey" as Stone, draped: true, name: "lindqvist" as InscriptionName },
    { stone: "rose" as Stone, draped: false, name: "okonski" as InscriptionName },
    { stone: "warm" as Stone, draped: true, name: "pemberton" as InscriptionName },
  ][v % 3]!;
  const a = new Assembly();
  const stone = polished(k.stone);
  const base = pitchedBase(0.9, 0.9, -0.05, 0.22, 171 + v, 0.026);
  a.add(stone, base.faces).add(broken(k.stone), base.sides);
  a.add(stone, loft([[0.37, 0.22], [0.37, 0.29], [0.35, 0.3], [0.33, 0.33], [0.325, 0.35]]));
  a.add(stone, loft([[0.3, 0.35], [0.3, 1.05]], 0.012));
  carve(a, k.name, cut(k.stone), [0, 0.7, 0.3], [0, 0, 0], 0.86);
  a.add(stone, loft([[0.31, 1.05], [0.33, 1.07], [0.36, 1.09], [0.38, 1.115], [0.38, 1.17], [0.36, 1.185], [0.2, 1.23]]));
  const y = 1.21;
  const profile: P2[] = [[0, 0], [0.13, 0], [0.13, 0.03], [0.11, 0.045], [0.065, 0.075], [0.055, 0.11], [0.075, 0.13], [0.14, 0.17], [0.2, 0.25], [0.225, 0.33], [0.215, 0.4], [0.17, 0.45], [0.12, 0.49], [0.11, 0.52], [0.15, 0.545], [0.155, 0.565], [0.12, 0.58], [0.1, 0.62], [0.05, 0.655], [0.03, 0.675], [0.048, 0.7], [0.035, 0.73], [0, 0.75]];
  a.add(stone, turned(profile, 28), [0, y, 0]);
  if (!k.draped) {
    // Two scrolled handles.
    for (const s of [-1, 1]) a.add(stone, pipe([[s * 0.19, y + 0.27, 0], [s * 0.285, y + 0.34, 0], [s * 0.28, y + 0.46, 0], [s * 0.19, y + 0.5, 0], [s * 0.13, y + 0.46, 0]], 0.022, 8));
    return finished(a, "urn");
  }
  const radius = (h: number) => {
    let r = 0;
    for (let i = 1; i < profile.length; i++) {
      const [r0, y0] = profile[i - 1]!;
      const [r1, y1] = profile[i]!;
      if (h >= y0 && h <= y1 && y1 > y0) r = Math.max(r, r0 + ((r1 - r0) * (h - y0)) / (y1 - y0));
    }
    return r;
  };
  // A pall thrown over the lid: it rests round the top and falls down one side in deep folds.
  // Honed, not polished, so the cloth reads apart from the urn.
  const honed = stuff.concrete("#ffffff");
  const fold = (u: number, t: number): V3 => {
    const turn = -u * TAU;
    const away = Math.abs(Math.atan2(Math.sin(turn - 1.5), Math.cos(turn - 1.5)));
    const fall = Math.max(0, 1 - away / 1.35);
    const hem = 0.57 - 0.54 * fall ** 1.1 - 0.014 * Math.sin(turn * 9);
    const h = 0.74 + (hem - 0.74) * t;
    const drop = Math.max(0, (0.6 - h) / 0.55);
    const deep = (0.5 + 0.5 * Math.sin(turn * 11 + Math.sin(turn * 2) * 1.5 + h * 4)) ** 2 * 0.05 * Math.min(1, drop * 2.2);
    let under = 0.01;
    for (let z = h; z <= 0.74; z += 0.02) under = Math.max(under, radius(z) - (z - h) * 0.12);
    const r = under + 0.011 + deep;
    return [r * Math.sin(turn), y + h - 0.022 * Math.sin(turn * 11) * t * drop, r * Math.cos(turn)];
  };
  a.add(honed, sheet(44, 14, fold, 1.0, true));
  // The rolled hem, and a tassel where the cloth hangs lowest.
  a.add(honed, pipe(Array.from({ length: 41 }, (_, i) => fold(i / 40, 1)), 0.008, 4));
  const tip = fold(1 - 1.5 / TAU, 1);
  a.add(honed, turned([[0, -0.075], [0.022, -0.065], [0.012, -0.028], [0.016, -0.014], [0, 0]], 8), tip);
  a.add(stone, sphere(0.032, 10), [0, y + 0.752, 0]);
  return finished(a, "urn");
}

function military(v: number) {
  const k = [
    { marble: stuff.paint("#e4e2da"), name: "service" as InscriptionName },
    { marble: stuff.paint("#d9d8d2"), name: "service2" as InscriptionName },
    // An older one, weathered.
    { marble: stuff.oldstone("#ffffff"), name: "service" as InscriptionName },
  ][v % 3]!;
  const a = new Assembly();
  // 33 by 10 by 107 cm, 60 cm of it above the grass, with a low segmental top.
  const half = 0.165;
  const rise = 0.055;
  const radius = (half * half + rise * rise) / (2 * rise);
  const from = (Math.asin(half / radius) * 180) / Math.PI;
  const outline: P2[] = [[-half, -0.47], [half, -0.47], ...arc(0, 0.6 - radius, radius, radius, 90 - from, 90 + from, 20)];
  a.add(k.marble, slab(new THREE.Shape(outline.map((p) => new THREE.Vector2(...p))), 0.1, 0.006));
  carve(a, k.name, "worn", [0, 0.3, 0.05]);
  return finished(a, "military");
}

const makers: Record<MonumentKind, (variant: number) => THREE.Group> = { serpentine, companion, slant, flat, bevel, marble, obelisk, celtic, cross, ledger, urn, military };
export const variants: Record<MonumentKind, number> = { serpentine: 5, companion: 3, slant: 3, flat: 3, bevel: 3, marble: 4, obelisk: 3, celtic: 3, cross: 3, ledger: 3, urn: 3, military: 3 };
export function monument(kind: MonumentKind, variant = 0) {
  return makers[kind](Math.abs(Math.floor(variant)));
}

/* ---------- Ironwork ---------- */
const iron = () => stuff.cast("#23262a");

/** A four-sided spear head standing from y = 0. */
function spear(w: number, h: number) {
  return loft([[w * 0.28, 0, w * 0.2], [w, h * 0.3, w * 0.28], [w * 0.55, h * 0.62, w * 0.18], [0.0012, h, 0.0012]], 0);
}
/** Four leaves about a short point, the quatrefoil head. */
function quatrefoil(a: Assembly, at: V3) {
  for (const [dx, dy] of [[0.022, 0], [-0.022, 0], [0, 0.022], [0, -0.012]] as const) a.add(iron(), new THREE.OctahedronGeometry(1).scale(0.019, 0.022, 0.007), [at[0] + dx, at[1] + 0.03 + dy, at[2]]);
}
function picket(a: Assembly, at: V3, height: number, head: "spear" | "quatrefoil") {
  const [x, y, z] = at;
  a.add(iron(), loft([[0.008, 0], [0.008, height]], 0), [x, y, z]);
  a.add(iron(), loft([[0.009, 0], [0.015, 0.012], [0.009, 0.026]], 0), [x, y + height - 0.01, z]);
  if (head === "spear") a.add(iron(), spear(0.024, 0.1), [x, y + height + 0.014, z]);
  else quatrefoil(a, [x, y + height + 0.012, z]);
}
/** Pickets and posts are instanced along `points` ([x, z] on the ground); rails and stays are merged. */
export function fence(points: P2[], head: "spear" | "quatrefoil" = "spear") {
  const group = new THREE.Group();
  group.name = "fence";
  const one = (build: (a: Assembly) => void) => {
    const a = new Assembly();
    build(a);
    return finished(a, "").children[0] as THREE.Mesh;
  };
  const pale = one((a) => picket(a, [0, 0.06, 0], 1.34, head));
  const post = one((a) => {
    a.add(iron(), loft([[0.034, -0.05], [0.034, 0.05], [0.026, 0.07], [0.026, 1.46], [0.034, 1.475], [0.034, 1.5], [0.015, 1.515]], 0));
    a.add(iron(), sphere(0.04, 10), [0, 1.545, 0]);
  });
  const stay = one((a) => {
    a.add(iron(), pipe([[0, 0.98, -0.02], [0, 0.55, -0.2], [0, -0.02, -0.36]], 0.011, 6));
    a.add(iron(), loft([[0.04, -0.04], [0.04, 0.012]], 0), [0, 0, -0.36]);
  });
  const rails = new Assembly();
  const pales: THREE.Matrix4[] = [];
  const posts: THREE.Matrix4[] = [];
  const stays: THREE.Matrix4[] = [];
  const up = new THREE.Vector3(0, 1, 0);
  const unit = new THREE.Vector3(1, 1, 1);
  const at = (x: number, z: number, angle: number) => new THREE.Matrix4().compose(new THREE.Vector3(x, 0, z), new THREE.Quaternion().setFromAxisAngle(up, angle), unit);
  for (let i = 0; i + 1 < points.length; i++) {
    const [ax, az] = points[i]!;
    const [bx, bz] = points[i + 1]!;
    const length = Math.hypot(bx - ax, bz - az);
    if (length < 0.05) continue;
    const [ux, uz] = [(bx - ax) / length, (bz - az) / length];
    // Local +x runs along the fence, local +z is the side the stays are not on.
    const angle = Math.atan2(-uz, ux);
    const bays = Math.max(1, Math.ceil(length / 2.4 - 0.01));
    for (let b = 0; b < bays; b++) {
      const span = length / bays;
      const [x0, z0] = [ax + ux * span * b, az + uz * span * b];
      posts.push(at(x0, z0, angle));
      stays.push(at(x0, z0, angle));
      const count = Math.max(1, Math.round(span / 0.12));
      for (let p = 1; p < count; p++) pales.push(at(x0 + (ux * span * p) / count, z0 + (uz * span * p) / count, angle));
      for (const h of [0.17, 1.14, 1.29]) rails.add(iron(), loft([[span / 2, -0.014, 0.012], [span / 2, 0.014, 0.012]], 0), [x0 + (ux * span) / 2, h, z0 + (uz * span) / 2], [0, angle, 0]);
    }
    if (i + 2 === points.length) {
      posts.push(at(bx, bz, angle));
      stays.push(at(bx, bz, angle));
    }
  }
  for (const [mesh, list, name] of [[pale, pales, "pickets"], [post, posts, "posts"], [stay, stays, "stays"]] as const) {
    const many = new THREE.InstancedMesh(mesh.geometry, mesh.material, list.length);
    list.forEach((m, i) => many.setMatrixAt(i, m));
    many.castShadow = many.receiveShadow = true;
    many.name = name;
    many.computeBoundingSphere();
    group.add(many);
  }
  group.add(...finished(rails, "rails").children);
  return group;
}

/** A tapering, lantern-headed frame: square at `low` half width at the foot, `high` at the top. */
function lanternHead(a: Assembly, at: V3, low: number, high: number, h: number) {
  const [x, y, z] = at;
  const metal = iron();
  a.add(metal, loft([[low * 0.5, -0.05], [low + 0.02, -0.012], [low + 0.02, 0.012]]), [x, y, z]);
  for (const sx of [-1, 1])
    for (const sz of [-1, 1]) a.add(metal, pipe([[x + sx * low, y, z + sz * low], [x + sx * high, y + h, z + sz * high]], 0.011, 6));
  for (let side = 0; side < 4; side++) {
    const turn = (side * Math.PI) / 2;
    const glass = soup([-low, 0, low, low, 0, low, high, h, high, -low, 0, low, high, h, high, -high, h, high]);
    a.add(stuff.clear(), glass.rotateY(turn), [x, y, z]);
    a.add(metal, placed(pipe([[-high, h, high], [high, h, high]], 0.013, 6), [0, 0, 0], [0, turn, 0]), [x, y, z]);
  }
  // The burner: a warm mantle on a stem.
  a.add(metal, rod(0.012, h * 0.3, 8), [x, y + h * 0.16, z]);
  a.add(stuff.lamp("#ffc676", 3.2), turned([[0, 0], [0.022, 0.012], [0.03, 0.06], [0.022, 0.11], [0, 0.13]], 10), [x, y + h * 0.3, z]);
  // A hipped roof with a lip, a vent and a finial.
  const r = high + 0.045;
  a.add(metal, loft([[r, h], [r, h + 0.022], [high * 0.55, h + 0.13], [high * 0.3, h + 0.15], [high * 0.3, h + 0.19], [high * 0.45, h + 0.2], [0.012, h + 0.245]]), [x, y, z]);
  a.add(metal, turned([[0, 0], [0.014, 0], [0.008, 0.02], [0.02, 0.045], [0.008, 0.07], [0, 0.1]], 10), [x, y + h + 0.235, z]);
}

/** A shaft with shallow concave flutes, from radius and height pairs. */
function fluted(profile: P2[], flutes: number, deep: number, per = 3) {
  const n = flutes * per;
  const rings: V3[][] = profile.map(([r, y]) =>
    Array.from({ length: n }, (_, i) => {
      const f = (i % per) / per;
      const at = r * (1 - deep * Math.sin(Math.PI * f) ** 0.8);
      return [at * Math.sin((i / n) * TAU), y, at * Math.cos((i / n) * TAU)];
    }),
  );
  const out: number[] = [];
  for (let k = 0; k + 1 < rings.length; k++) for (let i = 0; i < n; i++) quad(out, rings[k]![i]!, rings[k]![(i + 1) % n]!, rings[k + 1]![(i + 1) % n]!, rings[k + 1]![i]!);
  for (let i = 1; i + 1 < n; i++) {
    out.push(...rings.at(-1)![0]!, ...rings.at(-1)![i]!, ...rings.at(-1)![i + 1]!);
    out.push(...rings[0]![0]!, ...rings[0]![i + 1]!, ...rings[0]![i]!);
  }
  // Soft within a flute, sharp at the arris.
  return soup(out, 0.55);
}

/** A cast-iron lamp standard, 3.6 m to the tip. */
export function lantern() {
  const a = new Assembly();
  const metal = iron();
  a.add(metal, loft([[0.2, -0.03], [0.2, 0.08], [0.18, 0.1]], 0.04));
  a.add(metal, turned([[0, 0.1], [0.17, 0.1], [0.175, 0.13], [0.15, 0.16], [0.14, 0.19], [0.13, 0.5], [0.15, 0.53], [0.15, 0.56], [0.12, 0.58], [0.095, 0.66], [0.11, 0.69], [0.11, 0.71], [0.075, 0.74], [0, 0.74]], 24));
  for (let i = 0; i < 8; i++) a.add(metal, box(0.04, 0.24, 0.012, 0.005), [0.134 * Math.sin((i * TAU) / 8), 0.345, 0.134 * Math.cos((i * TAU) / 8)], [0, (i * TAU) / 8, 0]);
  a.add(metal, fluted([[0.068, 0.74], [0.066, 1.4], [0.058, 2.1], [0.047, 2.75]], 12, 0.16));
  a.add(metal, turned([[0, 2.74], [0.052, 2.74], [0.07, 2.77], [0.05, 2.8], [0.042, 2.86], [0.075, 2.92], [0.09, 2.95], [0.07, 2.97], [0.03, 3.0], [0.03, 3.04], [0, 3.04]], 20));
  // The ladder rest.
  a.add(metal, pipe([[-0.24, 2.7, 0], [0.24, 2.7, 0]], 0.013, 8));
  for (const s of [-1, 1]) a.add(metal, sphere(0.025), [s * 0.25, 2.7, 0]);
  lanternHead(a, [0, 3.04, 0], 0.12, 0.2, 0.33);
  return finished(a, "lantern");
}

/** A spiral of `turns` in the x-y plane, from radius `r` inward. */
function scroll(a: Assembly, at: V3, r: number, start: number, turns: number, hand: 1 | -1, thick = 0.008) {
  const n = Math.ceil(turns * 10);
  a.add(iron(), pipe(Array.from({ length: n + 1 }, (_, i) => {
    const t = i / n;
    const q = start + hand * t * turns * TAU;
    const rr = r * (1 - 0.72 * t);
    return [at[0] + rr * Math.cos(q), at[1] + rr * Math.sin(q), at[2]] as V3;
  }), thick, 5));
}

/** Stone piers, a pair of wrought-iron leaves `width` across between them, and the arch over. */
export function gateway(width = 3.2, overthrow = true) {
  const a = new Assembly();
  const granite = stuff.granite("#e6e2da");
  const rough = stuff.rockface("#d8d3c9");
  const metal = iron();
  const piers = [-1, 1].map((s) => s * (width / 2 + 0.45));
  piers.forEach((x, p) => {
    a.add(granite, loft([[0.52, -0.05], [0.52, 0.28], [0.47, 0.34]], 0.015), [x, 0, 0]);
    // Seven courses of rusticated ashlar with deep V joints.
    for (let c = 0; c < 7; c++) {
      const [y0, y1] = [0.34 + c * 0.34, 0.34 + (c + 1) * 0.34];
      a.add(granite, loft([[0.41, y0], [0.45, y0 + 0.024], [0.45, y1 - 0.024], [0.41, y1]], 0.03), [x, 0, 0]);
      for (const [i, n] of ([[0, 0, 1], [1, 0, 0], [0, 0, -1], [-1, 0, 0]] as V3[]).entries()) {
        const along: V3 = [n[2], 0, -n[0]];
        const corner = (u: number, y: number): V3 => [x + n[0] * 0.45 + along[0] * u, y, n[2] * 0.45 + along[2] * u];
        a.add(rough, pitched([corner(-0.37, y0 + 0.055), corner(0.37, y0 + 0.055), corner(0.37, y1 - 0.055), corner(-0.37, y1 - 0.055)], n, 0.032, 6, 200 + p * 40 + c * 4 + i));
      }
    }
    // Necking, cornice and pyramid cap, with the lantern above.
    a.add(granite, loft([[0.43, 2.72], [0.43, 2.8], [0.46, 2.83], [0.53, 2.87], [0.55, 2.9], [0.55, 2.98], [0.5, 3.0], [0.2, 3.14], [0.17, 3.16], [0.17, 3.19]], 0.012), [x, 0, 0]);
    lanternHead(a, [x, 3.23, 0], 0.11, 0.17, 0.3);
  });
  const leaf = width / 2 - 0.015;
  const top = (x: number) => 1.75 + 0.45 * Math.cos((x / (width / 2)) * (Math.PI / 2)) ** 2;
  for (const s of [-1, 1]) {
    // x runs from the meeting stile (u = 0) to the hanging stile (u = leaf).
    const x = (u: number) => s * (0.012 + u);
    const bar = (u: number, y0: number, y1: number, t: number) => a.add(metal, box(t, y1 - y0, t, t * 0.15), [x(u), (y0 + y1) / 2, 0]);
    bar(0.025, 0.08, top(x(0.025)) + 0.06, 0.05);
    bar(leaf - 0.03, 0.04, top(x(leaf)) + 0.1, 0.065);
    for (const y of [0.16, 0.62, 1.55]) a.add(metal, box(leaf - 0.06, 0.042, 0.03, 0.005), [x(leaf / 2), y, 0]);
    a.add(metal, pipe(Array.from({ length: 13 }, (_, i) => [x(0.025 + (i / 12) * (leaf - 0.055)), top(x(0.025 + (i / 12) * (leaf - 0.055))), 0] as V3), 0.019, 8));
    const count = Math.floor((leaf - 0.06) / 0.125);
    for (let i = 1; i <= count; i++) {
      const u = 0.025 + (i * (leaf - 0.055)) / (count + 1);
      bar(u, 0.16, top(x(u)) + 0.08, 0.018);
      a.add(metal, spear(0.026, 0.11), [x(u), top(x(u)) + 0.075, 0]);
      a.add(metal, sphere(0.018, 8), [x(u), top(x(u)) + 0.07, 0]);
      // Dog bars in the lower panel.
      const d = u - (leaf - 0.055) / (count + 1) / 2;
      bar(d, 0.16, 0.62, 0.012);
      a.add(metal, spear(0.016, 0.06), [x(d), 0.62, 0]);
    }
    // Scrollwork between the middle and lock rails, and in the head.
    const pairs = 3;
    for (let i = 0; i < pairs; i++) {
      const u = 0.06 + ((i + 0.5) * (leaf - 0.13)) / pairs;
      const r = Math.min(0.11, (leaf - 0.13) / pairs / 4);
      for (const side of [-1, 1] as const) {
        scroll(a, [x(u) + side * r, 0.62 + r + 0.022, 0.012], r, -Math.PI / 2, 1.6, side);
        scroll(a, [x(u) + side * r, 1.55 - r - 0.022, 0.012], r, Math.PI / 2, 1.6, side === 1 ? -1 : 1);
      }
      a.add(metal, pipe([[x(u), 0.62 + r, 0.012], [x(u), 1.55 - r, 0.012]], 0.008, 5));
      a.add(metal, sphere(0.024, 8), [x(u), 1.085, 0.012]);
    }
    // Strap hinges with their pins in the pier.
    for (const y of [0.3, 1.45]) {
      a.add(metal, box(0.3, 0.045, 0.012, 0.003), [x(leaf - 0.17), y, 0.04]);
      a.add(metal, rod(0.028, 0.11, 10), [x(leaf + 0.004), y, 0.015]);
      a.add(metal, box(0.09, 0.03, 0.05, 0.004), [x(leaf + 0.03), y - 0.06, 0]);
    }
  }
  // Latch: a drop bar across the meeting stiles, its keeper and ring.
  a.add(metal, box(0.16, 0.022, 0.012, 0.003), [-0.01, 1.08, 0.038]);
  a.add(metal, box(0.022, 0.06, 0.03, 0.004), [0.064, 1.08, 0.033]);
  a.add(metal, new THREE.TorusGeometry(0.035, 0.007, 6, 16).toNonIndexed(), [-0.06, 1.035, 0.048]);
  if (overthrow) {
    // Two arched bars carried on the piers, the name between them.
    const inner = width / 2 + 0.05;
    const arch = (x: number, lift: number) => 2.72 + lift + 0.62 * Math.cos((x / inner) * (Math.PI / 2));
    for (const lift of [0, 0.34]) a.add(metal, pipe(Array.from({ length: 25 }, (_, i) => [-inner + (i / 12) * inner, arch(-inner + (i / 12) * inner, lift), 0] as V3), 0.022, 8));
    const text = "CEMETERY";
    const span = Math.min(width * 0.82, 2.6);
    [...text].forEach((c, i) => {
      const x = -span / 2 + (span * (i + 0.5)) / text.length;
      const slope = -(0.62 * Math.PI) / (2 * inner) * Math.sin((x / inner) * (Math.PI / 2));
      a.add(stuff.flat("#b79a55", 0.34, 0.9), letters(c, 0.21, 0.016), [x, arch(x, 0.066), 0], [0, 0, Math.atan(slope)]);
      for (const at of [x - 0.045, x + 0.045]) a.add(metal, pipe([[at, arch(at, 0), -0.014], [at, arch(at, 0.34), -0.014]], 0.007, 5));
    });
    for (const s of [-1, 1]) {
      a.add(metal, box(0.03, 0.62, 0.03, 0.005), [s * inner, 3.0, 0]);
      a.add(metal, pipe([[s * inner, arch(inner, 0), 0], [s * (width / 2 + 0.32), 2.99, 0]], 0.018, 6));
      scroll(a, [s * (inner - 0.2), arch(inner - 0.2, 0.17), 0], 0.13, s > 0 ? Math.PI : 0, 1.7, s as 1 | -1, 0.01);
    }
    scroll(a, [-0.11, arch(0, 0.45), 0], 0.1, 0, 1.6, 1, 0.009);
    scroll(a, [0.11, arch(0, 0.45), 0], 0.1, Math.PI, 1.6, -1, 0.009);
    a.add(metal, spear(0.035, 0.22), [0, arch(0, 0.36), 0]);
  }
  return finished(a, "gateway");
}

/* ---------- The mausoleum ---------- */
/** Ashlar over a wall face: blocks with 4 mm joints, laid in bond on the plane z = 0, facing +z. */
function ashlar(a: Assembly, material: THREE.Material, width: number, y0: number, y1: number, at: V3, turn: number, holes: [number, number, number, number][] = [], thick = 0.2) {
  const courses = Math.round((y1 - y0) / 0.36);
  const h = (y1 - y0) / courses;
  for (let c = 0; c < courses; c++) {
    const [lo, hi] = [y0 + c * h, y0 + (c + 1) * h];
    const step = 0.92;
    const edges = [-width / 2];
    for (let x = -width / 2 + (c % 2 ? step / 2 : step); x < width / 2 - 0.2; x += step) edges.push(x);
    edges.push(width / 2);
    for (let i = 0; i + 1 < edges.length; i++) {
      let spans: P2[] = [[edges[i]!, edges[i + 1]!]];
      const pieces: [number, number, number, number][] = [];
      for (const [hx0, hx1, hy0, hy1] of holes) {
        if (!(hi > hy0 + 0.01 && lo < hy1 - 0.01)) continue;
        // What the block keeps above and below the opening.
        for (const [p, q] of spans) {
          const [from, to] = [Math.max(p, hx0), Math.min(q, hx1)];
          if (to - from < 0.02) continue;
          if (hy0 - lo > 0.02) pieces.push([from, to, lo, hy0]);
          if (hi - hy1 > 0.02) pieces.push([from, to, hy1, hi]);
        }
        spans = spans.flatMap(([p, q]) => ([[p, Math.min(q, hx0)], [Math.max(p, hx1), q]] as P2[]).filter(([m, n]) => n - m > 0.02));
      }
      for (const [p, q] of spans) pieces.push([p, q, lo, hi]);
      for (const [p, q, from, to] of pieces) {
        const g = slab(new THREE.Shape([new THREE.Vector2(p + 0.002, from + 0.002), new THREE.Vector2(q - 0.002, from + 0.002), new THREE.Vector2(q - 0.002, to - 0.002), new THREE.Vector2(p + 0.002, to - 0.002)]), thick, 0.004);
        g.translate(0, 0, -thick / 2);
        a.add(material, g.rotateY(turn), at);
      }
    }
  }
}

/**
 * An arched leaded light 0.8 m wide, its sill at 1.2 m: a border of blue and ruby, diamond quarries
 * of amber and cream, and rays of gold in the head. The glass glows faintly.
 */
function stainedGlass(a: Assembly, z: number) {
  const lead = stuff.flat("#232427", 0.5, 0.8);
  const glass = (color: string, power: number) => stuff.lamp(color, power);
  const [blue, ruby, amber, cream, green, gold] = [glass("#1f49b8", 0.5), glass("#9c2a22", 0.45), glass("#b9761c", 0.5), glass("#c9b98c", 0.5), glass("#2e7650", 0.45), glass("#e0a52c", 0.75)];
  const piece = (m: THREE.Material, corners: P2[]) => {
    a.add(m, slab(new THREE.Shape(corners.map((p) => new THREE.Vector2(...p))), 0.01, 0), [0, 0, z]);
    corners.forEach((p, i) => {
      const q = corners[(i + 1) % corners.length]!;
      const l = Math.hypot(q[0] - p[0], q[1] - p[1]);
      if (l > 0.004) a.add(lead, box(l + 0.006, 0.008, 0.03, 0), [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2, z], [0, 0, Math.atan2(q[1] - p[1], q[0] - p[0])]);
    });
  };
  const [x, sill, spring] = [0.4, 1.2, 1.85];
  const edge = 0.075;
  for (let i = 0; i < 5; i++) {
    const [y0, y1] = [sill + (i * (spring - sill)) / 5, sill + ((i + 1) * (spring - sill)) / 5];
    for (const s of [-1, 1]) piece(i % 2 ? ruby : blue, [[s * x, y0], [s * (x - edge), y0], [s * (x - edge), y1], [s * x, y1]]);
  }
  for (let i = 0; i < 4; i++) {
    const [x0, x1] = [-x + edge + (i * (x - edge)) / 2, -x + edge + ((i + 1) * (x - edge)) / 2];
    piece(i % 2 ? blue : ruby, [[x0, sill], [x1, sill], [x1, sill + edge], [x0, sill + edge]]);
  }
  // Quarries: the field is cut into diamonds, each kept to what lies inside the border.
  const [left, low] = [-x + edge, sill + edge];
  const [wide, high] = [2 * (x - edge), spring - low];
  const [cols, rows] = [3, 3];
  const [dx, dy] = [wide / cols / 2, high / rows / 2];
  for (let i = 0; i <= cols * 2; i++)
    for (let j = 0; j <= rows * 2; j++) {
      if ((i + j) % 2) continue;
      const [cx, cy] = [left + i * dx, low + j * dy];
      let shape: P2[] = [[cx + dx, cy], [cx, cy + dy], [cx - dx, cy], [cx, cy - dy]];
      for (const [axis, bound, side] of [[0, left, 1], [0, left + wide, -1], [1, low, 1], [1, spring, -1]] as const) {
        const next: P2[] = [];
        shape.forEach((p, k) => {
          const q = shape[(k + 1) % shape.length]!;
          const [inP, inQ] = [(p[axis] - bound) * side >= -1e-6, (q[axis] - bound) * side >= -1e-6];
          if (inP) next.push(p);
          if (inP !== inQ) {
            const t = (bound - p[axis]) / (q[axis] - p[axis]);
            next.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
          }
        });
        shape = next;
      }
      const apart = shape.filter((p, k) => Math.hypot(p[0] - shape[(k + 1) % shape.length]![0], p[1] - shape[(k + 1) % shape.length]![1]) > 1e-4);
      const middle = i === cols && j === rows;
      if (apart.length > 2) piece(middle ? green : i % 2 ? amber : cream, apart);
    }
  // The head: a gold half disc, seven rays, and an outer band.
  for (let i = 0; i < 7; i++) {
    const [from, to] = [(i * 180) / 7, ((i + 1) * 180) / 7];
    piece(i % 2 ? amber : cream, [...arc(0, spring, 0.32, 0.32, from, to, 3), ...arc(0, spring, 0.13, 0.13, to, from, 2)]);
    piece(i % 2 ? ruby : blue, [...arc(0, spring, 0.398, 0.398, from, to, 3), ...arc(0, spring, 0.32, 0.32, to, from, 3)]);
  }
  piece(gold, arc(0, spring, 0.13, 0.13, 0, 180, 10));
}

/** A family mausoleum, 3.6 by 4.6 m and 4 m high, with a Doric porch. */
export function mausoleum() {
  const a = new Assembly();
  const stone = stuff.granite("#e2ded4");
  const smooth = stuff.granite("#f4f0e6");
  const dark = stuff.granite("#76777a");
  const bronze = stuff.bronze();
  // Three steps in front, the platform they climb to.
  for (let i = 0; i < 3; i++) a.add(stone, loft([[1.8, -0.04 + i * 0.001, 0.23], [1.8, 0.15 * (i + 1), 0.23]], 0.012), [0, 0, 2.15 - i * 0.36]);
  a.add(stone, loft([[1.8, -0.04, 1.735], [1.8, 0.449, 1.735]], 0.012), [0, 0, -0.515]);
  const floor = 0.45;
  const head = 2.95;
  // Walls: the front with its doorway, two sides, the back with its window.
  ashlar(a, stone, 3.0, floor, head, [0, 0, 0.95], 0, [[-0.66, 0.66, 0, 2.6]]);
  ashlar(a, stone, 2.86, floor, head, [1.5, 0, -0.68], Math.PI / 2);
  ashlar(a, stone, 2.86, floor, head, [-1.5, 0, -0.68], -Math.PI / 2);
  ashlar(a, stone, 3.0, floor, head, [0, 0, -2.11], Math.PI, [[-0.42, 0.42, 1.2, 2.25]]);
  a.add(dark, box(2.6, 0.02, 2.66, 0), [0, floor + 0.01, -0.58]);
  // The door case.
  for (const s of [-1, 1]) a.add(smooth, box(0.14, 2.14, 0.08, 0.012), [s * 0.73, floor + 1.07, 0.97]);
  a.add(smooth, box(1.72, 0.16, 0.12, 0.014), [0, floor + 2.23, 0.98]);
  a.add(smooth, box(1.84, 0.05, 0.18, 0.012), [0, floor + 2.34, 1.0]);
  // Bronze doors: framed leaves, a raised panel below and an open grille above.
  for (const s of [-1, 1]) {
    const x = s * 0.33;
    const part = (w: number, h: number, px: number, py: number, d = 0.055, z = 0.87) => a.add(bronze, box(w, h, d, 0.008), [x + px, floor + py, z]);
    for (const e of [-1, 1]) part(0.085, 2.14, e * 0.285, 1.07);
    part(0.49, 0.2, 0, 0.1);
    part(0.49, 0.1, 0, 0.86);
    part(0.49, 0.12, 0, 2.08);
    part(0.49, 0.62, 0, 0.5, 0.02);
    part(0.35, 0.46, 0, 0.5, 0.045);
    for (let i = -2; i <= 2; i++) a.add(bronze, rod(0.011, 1.13, 8), [x + i * 0.082, floor + 1.465, 0.875]);
    for (const h of [1.18, 1.75]) part(0.49, 0.022, 0, h, 0.026);
    for (let i = -2; i <= 2; i++) a.add(bronze, new THREE.TorusGeometry(0.035, 0.006, 5, 14).toNonIndexed(), [x + i * 0.082, floor + 1.97, 0.875]);
    for (const [px, py] of [[-0.285, 0.1], [0.285, 0.1], [-0.285, 0.86], [0.285, 0.86], [-0.285, 2.08], [0.285, 2.08]] as const) a.add(bronze, sphere(0.016, 8), [x + px, floor + py, 0.9]);
    a.add(bronze, new THREE.TorusGeometry(0.052, 0.009, 6, 18).toNonIndexed(), [x - s * 0.19, floor + 0.822, 0.913]);
    a.add(bronze, sphere(0.022, 8), [x - s * 0.19, floor + 0.876, 0.905]);
  }
  stainedGlass(a, -2.02);
  // Stone fills the corners over the arch of the light.
  const spandrel = new THREE.Shape(arc(0, 1.85, 0.4, 0.4, 0, 180, 20).map((p) => new THREE.Vector2(...p)));
  spandrel.lineTo(-0.425, 1.85);
  spandrel.lineTo(-0.425, 2.26);
  spandrel.lineTo(0.425, 2.26);
  spandrel.lineTo(0.425, 1.85);
  a.add(stone, slab(spandrel, 0.17, 0.003), [0, 0, -2.025]);
  for (const s of [-1, 1]) a.add(smooth, box(0.1, 1.13, 0.1, 0.012), [s * 0.47, 1.725, -2.14]);
  a.add(smooth, box(1.14, 0.1, 0.16, 0.012), [0, 1.16, -2.16]);
  a.add(smooth, box(1.14, 0.1, 0.12, 0.012), [0, 2.3, -2.15]);
  // Four fluted Doric columns, swelling slightly (entasis) before they taper.
  const tall = head - floor - 0.2;
  const profile: P2[] = Array.from({ length: 9 }, (_, i) => {
    const t = i / 8;
    return [0.175 - 0.034 * t + 0.008 * Math.sin(Math.PI * t), floor + t * tall];
  });
  for (const x of [-1.5, -0.86, 0.86, 1.5]) {
    a.add(smooth, fluted(profile, 20, 0.07), [x, 0, 1.45]);
    a.add(smooth, turned([[0, 0], [0.141, 0], [0.147, 0.02], [0.15, 0.025], [0.2, 0.09], [0.205, 0.11], [0, 0.11]], 28), [x, floor + tall, 1.45]);
    a.add(smooth, box(0.43, 0.09, 0.43, 0.008), [x, head - 0.045, 1.45]);
  }
  // Entablature right round: architrave, taenia, plain frieze with the name, cornice.
  const band = (hx: number, y0: number, y1: number, hz: number, m = smooth) => a.add(m, loft([[hx, y0, hz], [hx, y1, hz]], 0.008), [0, 0, -0.29]);
  band(1.69, head, head + 0.2, 1.94);
  band(1.72, head + 0.2, head + 0.235, 1.97);
  band(1.68, head + 0.235, head + 0.525, 1.93, stone);
  a.add(smooth, loft([[1.7, head + 0.525, 1.95], [1.78, head + 0.56, 2.03], [1.82, head + 0.58, 2.07], [1.82, head + 0.65, 2.07]], 0.008), [0, 0, -0.29]);
  carve(a, "family_name", "dark", [0, head + 0.38, 1.6405]);
  // Triglyphs either side of the name and along the flanks.
  const triglyph = (x: number, zz: number, turn: number) => {
    for (const u of [-0.052, 0, 0.052]) a.add(smooth, placed(box(0.04, 0.29, 0.03, 0.011), [u, 0, 0.012]).rotateY(turn), [x, head + 0.38, zz]);
    a.add(smooth, box(0.17, 0.03, 0.05, 0.005).rotateY(turn), [x, head + 0.185, zz]);
  };
  for (const x of [-1.55, -1.02, 1.02, 1.55]) triglyph(x, 1.64, 0);
  for (const s of [-1, 1]) for (let i = 0; i < 6; i++) triglyph(s * 1.68, 1.45 - i * 0.69, (s * Math.PI) / 2);
  // Pediments front and back, and the granite roof slabs.
  const eave = head + 0.65;
  const ridge = 4.34;
  const rise = ridge - 0.12 - eave;
  const tilt = Math.atan2(rise, 1.82);
  const run = Math.hypot(rise, 1.82);
  for (const [zz, s] of [[1.58, 1], [-2.16, -1]] as const) a.add(stone, slab(new THREE.Shape([new THREE.Vector2(-1.66, eave), new THREE.Vector2(1.66, eave), new THREE.Vector2(0, eave + rise * 0.93)]), 0.1, 0.005), [0, 0, zz - s * 0.05]);
  for (const s of [-1, 1]) {
    a.add(smooth, box(run + 0.02, 0.09, 4.14, 0.012), [s * 0.91, eave + rise / 2 + 0.045, -0.29], [0, 0, -s * tilt]);
    // Raking cornice and the joints' cover strips.
    for (const zz of [1.73, -2.31]) a.add(smooth, box(run + 0.05, 0.1, 0.14, 0.02), [s * 0.91, eave + rise / 2 + 0.11, zz], [0, 0, -s * tilt]);
    for (let i = 0; i < 4; i++) a.add(stone, box(run, 0.035, 0.06, 0.01), [s * 0.91, eave + rise / 2 + 0.1, -1.6 + i * 0.88], [0, 0, -s * tilt]);
  }
  a.add(smooth, box(0.2, 0.12, 4.22, 0.03), [0, eave + rise + 0.1, -0.29]);
  a.add(smooth, turned([[0, 0], [0.1, 0], [0.07, 0.07], [0.1, 0.13], [0.05, 0.2], [0, 0.23]], 14), [0, eave + rise + 0.14, 1.72]);
  return finished(a, "mausoleum");
}

/* ---------- The columbarium ---------- */
/** A granite niche wall 5 m long and 1.9 m high, four rows of twelve niches, with a bench in front. */
export function columbarium() {
  const a = new Assembly();
  const stone = stuff.granite("#d6d2ca");
  const shutter = fine(stuff.granite("#cfa99f"), 2.8);
  const bronze = stuff.bronze();
  const plinth = pitchedBase(5.16, 0.72, -0.05, 0.3, 301, 0.024);
  a.add(stone, plinth.faces).add(stuff.rockface("#d6d2ca"), plinth.sides);
  a.add(stone, box(5, 1.45, 0.52, 0.01), [0, 1.025, 0]);
  a.add(stone, loft([[2.54, 1.75, 0.3], [2.58, 1.78, 0.34], [2.58, 1.85, 0.34], [2.53, 1.875, 0.29], [2.4, 1.9, 0.14]], 0.012));
  const [cols, rows] = [12, 4];
  const [w, h] = [4.86 / cols, 1.36 / rows];
  for (const face of [1, -1])
    for (let r = 0; r < rows; r++)
      for (let c = 0; c < cols; c++) {
        const x = -2.43 + (c + 0.5) * w;
        const y = 0.34 + (r + 0.5) * h;
        const zz = face * 0.268;
        a.add(shutter, box(w - 0.016, h - 0.016, 0.028, 0.004), [x, y, zz]);
        for (const sx of [-1, 1])
          for (const sy of [-1, 1]) {
            const g = turned([[0, 0], [0.016, 0], [0.014, 0.005], [0.007, 0.007], [0.006, 0.011], [0, 0.012]], 8).rotateX((face * Math.PI) / 2);
            a.add(bronze, g, [x + sx * (w / 2 - 0.045), y + sy * (h / 2 - 0.045), zz + face * 0.014]);
          }
        const which = (c * 7 + r * 5) % 9;
        if (face > 0 && which < 3) carve(a, (["niche1", "niche2", "niche3"] as const)[which]!, "dark", [x, y, 0.282]);
        // A bud holder on a few of them.
        if (face > 0 && which === 4) {
          a.add(bronze, turned([[0, 0], [0.012, 0], [0.022, 0.09], [0.026, 0.1], [0, 0.1]], 8), [x, y - 0.07, 0.31]);
          a.add(bronze, box(0.012, 0.012, 0.04, 0.002), [x, y - 0.02, 0.29]);
        }
      }
  const g = finished(a, "columbarium");
  const seat = bench(1);
  for (const m of seat.children as THREE.Mesh[]) m.geometry.rotateY(Math.PI).translate(0, 0, 1.55);
  // One mesh for each material still: join the bench's parts to the wall's.
  return regroup("columbarium", [g, seat]);
}
/** Joins finished groups into one, with one mesh for each material. */
function regroup(name: string, groups: THREE.Group[]) {
  const a = new Assembly();
  for (const g of groups) for (const m of g.children as THREE.Mesh[]) a.add(m.material as THREE.Material, m.geometry);
  return a.build(name);
}

/* ---------- Furniture and flowers ---------- */
/** Variant 0 is a teak park bench with cast-iron ends; 1 a granite bench. */
export function bench(variant = 0) {
  const a = new Assembly();
  if (variant % 2) {
    const stone = stuff.granite("#d6d2ca");
    a.add(stone, loft([[0.66, 0.38, 0.2], [0.68, 0.4, 0.22], [0.68, 0.455, 0.22], [0.665, 0.47, 0.205]], 0.02));
    for (const s of [-1, 1]) a.add(stone, loft([[0.09, -0.03, 0.19], [0.09, 0.05, 0.19], [0.065, 0.09, 0.14], [0.06, 0.31, 0.13], [0.08, 0.38, 0.17]], 0.015), [s * 0.47, 0, 0]);
    return finished(a, "bench");
  }
  const wood = stuff.timber("#ecd0a8");
  const metal = iron();
  let cut = 0;
  const slat = (y: number, z: number, lean: number, wide = 0.07) => {
    const g = box(1.72, 0.028, wide, 0.007);
    // Each slat comes from another place in the plank.
    const uv = g.getAttribute("uv");
    cut++;
    for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) + cut * 0.61, uv.getY(i) + cut * 0.23);
    a.add(wood, g, [0, y, z], [lean, 0, 0]);
  };
  for (let i = 0; i < 5; i++) slat(0.43 + [0.0, 0.006, 0.008, 0.004, -0.014][i]!, -0.18 + i * 0.092, i === 4 ? 0.3 : 0);
  for (let i = 0; i < 4; i++) slat(0.56 + i * 0.098, -0.245 - i * 0.022, Math.PI / 2 - 0.22, 0.078);
  for (const x of [-0.82, 0, 0.82]) {
    const bar = (p: V3[], r = 0.022) => a.add(metal, pipe(p.map(([, y, z]) => [x, y, z] as V3), r, 8));
    bar([[0, -0.01, 0.27], [0, 0.2, 0.19], [0, 0.41, 0.2]]);
    bar([[0, -0.01, -0.34], [0, 0.22, -0.23], [0, 0.42, -0.23], [0, 0.66, -0.3], [0, 0.89, -0.36]]);
    bar([[0, 0.405, 0.22], [0, 0.415, -0.05], [0, 0.4, -0.22]], 0.018);
    bar([[0, 0.17, 0.19], [0, 0.25, 0], [0, 0.17, -0.23]], 0.012);
    for (const z of [0.27, -0.34]) a.add(metal, box(0.07, 0.016, 0.07, 0.004), [x, 0.002, z]);
    if (x === 0) continue;
    // Arm with a scrolled end.
    bar([[0, 0.41, 0.19], [0, 0.55, 0.22], [0, 0.64, 0.16], [0, 0.65, -0.05], [0, 0.66, -0.29]], 0.02);
    a.add(wood, box(0.065, 0.028, 0.46, 0.01), [x, 0.678, -0.05]);
    a.add(metal, new THREE.TorusGeometry(0.038, 0.013, 6, 16).rotateY(Math.PI / 2).toNonIndexed(), [x, 0.625, 0.225]);
  }
  return finished(a, "bench");
}

/** A flat leaf or petal from `from` toward `to`, `wide` across, cupped by `cup`. One face: give it a two-sided material. */
export function blade(from: V3, to: V3, wide: number, cup: number, steps = 2) {
  const a = new THREE.Vector3(...from);
  const b = new THREE.Vector3(...to);
  const along = b.clone().sub(a);
  const across = new THREE.Vector3().crossVectors(along, new THREE.Vector3(0, 1, 0));
  if (across.lengthSq() < 1e-10) across.set(1, 0, 0);
  across.normalize();
  const lift = new THREE.Vector3().crossVectors(across, along).normalize();
  if (lift.y < 0) lift.negate();
  return sheet(2, steps, (u, v) => {
    const w = wide * Math.sin(Math.PI * (0.08 + 0.86 * v)) ** 0.8;
    const side = u * 2 - 1;
    const p = a.clone().addScaledVector(along, v).addScaledVector(across, (side * w) / 2).addScaledVector(lift, cup * (side * side * 0.5 + Math.sin(Math.PI * v) * 0.6));
    return [p.x, p.y, p.z];
  }, 1.2);
}
/** A thin three-sided stem through the given points. */
function stalk(through: V3[], r: number) {
  const curve = new THREE.CatmullRomCurve3(through.map((p) => new THREE.Vector3(...p)));
  return new THREE.TubeGeometry(curve, (through.length - 1) * 3, r, 3).toNonIndexed();
}
export type Bloom = "rose" | "daisy" | "lily" | "carnation";
export function bloom(a: Assembly, kind: Bloom, at: V3, color: string, random: () => number) {
  const m = bothSides(color);
  const [x, y, z] = at;
  const ring = (count: number, r: number, rise: number, wide: number, cup: number, turn: number) => {
    for (let i = 0; i < count; i++) {
      const q = turn + (i / count) * TAU + (random() - 0.5) * 0.3;
      a.add(m, blade([x + 0.006 * Math.cos(q), y, z + 0.006 * Math.sin(q)], [x + r * Math.cos(q), y + rise + (random() - 0.5) * 0.006, z + r * Math.sin(q)], wide, cup));
    }
  };
  const calyx = stuff.flat("#3f5c2a", 0.7);
  a.add(calyx, turned([[0, -0.016], [0.012, 0.002], [0, 0.004]], 5), [x, y, z]);
  if (kind === "rose") {
    ring(5, 0.033, 0.018, 0.038, 0.01, 0.2);
    ring(3, 0.02, 0.031, 0.034, 0.008, 1.0);
    ring(3, 0.008, 0.038, 0.022, 0.006, 0.4);
  } else if (kind === "daisy") {
    ring(12, 0.038, 0.01, 0.013, 0.002, 0);
    a.add(stuff.flat("#d9a81e", 0.8), turned([[0, 0], [0.012, 0.004], [0, 0.012]], 8), [x, y, z]);
  } else if (kind === "lily") {
    ring(3, 0.052, 0.035, 0.028, 0.008, 0);
    ring(3, 0.048, 0.042, 0.022, 0.008, TAU / 6);
    const s = stuff.flat("#c78a22", 0.7);
    for (let i = 0; i < 3; i++) a.add(s, stalk([[x, y, z], [x + 0.014 * Math.cos(i * 2.1), y + 0.05, z + 0.014 * Math.sin(i * 2.1)]], 0.0012));
  } else {
    ring(8, 0.028, 0.016, 0.022, 0.005, 0);
    ring(6, 0.018, 0.026, 0.02, 0.005, 0.4);
    ring(4, 0.008, 0.03, 0.014, 0.003, 1);
  }
}
/** Cut flowers in a vase set at a grave. Variants differ in the vase and the blooms. */
export function vaseFlowers(variant = 0) {
  const v = Math.abs(Math.floor(variant)) % 4;
  const k = [
    { vase: "bronze", kinds: ["rose"] as Bloom[], colours: ["#a3202c", "#b8323a"], count: 6, filler: "#e8e6da" },
    { vase: "granite", kinds: ["daisy", "carnation"] as Bloom[], colours: ["#eeeade", "#d98aa0"], count: 5, filler: "#8a78b0" },
    { vase: "bronze", kinds: ["lily"] as Bloom[], colours: ["#f1ede0", "#e9d9d2"], count: 5, filler: "#c9b53a" },
    { vase: "black", kinds: ["carnation", "rose"] as Bloom[], colours: ["#e4b429", "#d96a2b", "#a3202c"], count: 6, filler: "#eeeade" },
  ][v]!;
  const random = mulberry(400 + v);
  const a = new Assembly();
  const body = k.vase === "bronze" ? stuff.bronze() : polished(k.vase === "black" ? "black" : "grey");
  a.add(body, turned([[0, -0.01], [0.07, -0.01], [0.07, 0.012], [0.045, 0.028], [0.05, 0.08], [0.072, 0.2], [0.082, 0.235], [0.072, 0.242], [0.064, 0.225], [0, 0.18]], 10));
  const stem = stuff.flat("#48662c", 0.7);
  const leaf = bothSides("#3c5a27");
  for (let i = 0; i < k.count; i++) {
    const q = i * 2.4 + random() * 0.5;
    const r = i === 0 ? 0.02 : 0.05 + 0.085 * Math.sqrt(i / k.count) + random() * 0.02;
    const top: V3 = [r * Math.cos(q), 0.5 - r * 0.7 + random() * 0.07, r * Math.sin(q)];
    const mid: V3 = [top[0] * 0.45, 0.3, top[2] * 0.45];
    a.add(stem, stalk([[top[0] * 0.12, 0.17, top[2] * 0.12], mid, [top[0], top[1] - 0.012, top[2]]], 0.0028));
    bloom(a, k.kinds[i % k.kinds.length]!, top, k.colours[i % k.colours.length]!, random);
    a.add(leaf, blade(mid, [mid[0] + 0.085 * Math.cos(q + 1.2), mid[1] + 0.03, mid[2] + 0.085 * Math.sin(q + 1.2)], 0.034, 0.006));
  }
  // Greenery over the rim and sprays of small flowers between the heads.
  for (let i = 0; i < 7; i++) {
    const q = (i / 7) * TAU + random() * 0.4;
    a.add(leaf, blade([0.02 * Math.cos(q), 0.22, 0.02 * Math.sin(q)], [0.15 * Math.cos(q), 0.27 + random() * 0.09, 0.15 * Math.sin(q)], 0.04, 0.008));
  }
  const small = stuff.flat(k.filler, 0.7);
  for (let i = 0; i < 5; i++) {
    const q = i * 1.9 + 0.7;
    const p: V3 = [0.1 * Math.cos(q), 0.37 + random() * 0.08, 0.1 * Math.sin(q)];
    a.add(stem, stalk([[0, 0.2, 0], p], 0.0014));
    for (let j = 0; j < 3; j++) a.add(small, new THREE.OctahedronGeometry(0.008).scale(1, 0.6, 1), [p[0] + (random() - 0.5) * 0.04, p[1] + random() * 0.02, p[2] + (random() - 0.5) * 0.04]);
  }
  return finished(a, "vaseFlowers");
}

/** A 9 m flagpole. The flag is its own mesh, named "flag", a 30 by 20 grid in x and y to be moved by wind. */
export function flagpole() {
  const a = new Assembly();
  const metal = stuff.stainless();
  a.add(stuff.concrete(), turned([[0, -0.05], [0.42, -0.05], [0.42, 0.07], [0.39, 0.1], [0, 0.1]], 28));
  a.add(metal, turned([[0, 0.1], [0.14, 0.1], [0.14, 0.13], [0.1, 0.17], [0.08, 0.28], [0, 0.28]], 24));
  a.add(metal, turned([[0, 0.2], [0.076, 0.2], [0.072, 2.5], [0.062, 5], [0.048, 7.3], [0.038, 8.82], [0, 8.82]], 20));
  // Truck with its sheaves, and the gilt ball.
  a.add(metal, turned([[0, 8.82], [0.055, 8.83], [0.062, 8.87], [0.045, 8.9], [0, 8.9]], 16));
  for (const s of [-1, 1]) a.add(metal, new THREE.TorusGeometry(0.028, 0.008, 6, 14).rotateY(Math.PI / 2).toNonIndexed(), [s * 0.075, 8.855, 0]);
  a.add(stuff.flat("#d4a93c", 0.28, 1), sphere(0.072, 18), [0, 8.97, 0]);
  const rope = stuff.flat("#d9d6cc", 0.85);
  for (const s of [1, -1]) a.add(rope, pipe([[0.075, 8.86, s * 0.034], [0.092, 5, s * 0.026], [0.098, 1.32, s * 0.018]], 0.0045, 5));
  a.add(metal, box(0.02, 0.2, 0.02, 0.004), [0.096, 1.25, 0]);
  for (const s of [-1, 1]) {
    a.add(metal, pipe([[0.096, 1.25 + s * 0.05, 0], [0.115, 1.25 + s * 0.1, 0]], 0.01, 6));
    a.add(metal, sphere(0.012, 8), [0.116, 1.25 + s * 0.103, 0]);
  }
  for (const y of [1.3, 1.27, 1.24, 1.21]) a.add(rope, new THREE.TorusGeometry(0.02, 0.005, 5, 10).rotateX(Math.PI / 2 - 0.5).toNonIndexed(), [0.098, y, 0]);
  // Snap hooks at the flag's two corners.
  for (const y of [8.7, 7.56]) a.add(metal, new THREE.TorusGeometry(0.018, 0.004, 5, 10).toNonIndexed(), [0.096, y, 0]);
  const g = finished(a, "flagpole");
  const cloth = new THREE.PlaneGeometry(1.75, 1.15, 30, 20).translate(0.105 + 0.875, 8.13, 0);
  // A still day: a little drape, so it does not stand out like a board.
  const p = cloth.getAttribute("position") as THREE.BufferAttribute;
  for (let i = 0; i < p.count; i++) {
    const u = (p.getX(i) - 0.105) / 1.75;
    p.setXYZ(i, 0.105 + u * 1.66, p.getY(i) - 0.24 * u * u, 0.085 * u * Math.sin(u * 10 + (p.getY(i) - 8) * 2.4));
  }
  cloth.computeVertexNormals();
  const flag = new THREE.Mesh(cloth, bothSides("#3c5a86"));
  flag.name = "flag";
  flag.castShadow = flag.receiveShadow = true;
  g.add(flag);
  return g;
}
const twoSided = new Map<string, THREE.Material>();
/** A plain cloth of one colour, seen from both sides. */
export function bothSides(color: string) {
  let m = twoSided.get(color);
  if (!m) {
    m = stuff.flat(color, 0.82).clone();
    m.side = THREE.DoubleSide;
    twoSided.set(color, m);
  }
  return m;
}

/* ---------- A service ---------- */
export const grave = { length: 2.4, width: 0.95, depth: 1.5 };

/** A wrinkled cloth over a mound: a grid over [x0,x1] by [z0,z1] lifted by `height`. */
function drape(x0: number, x1: number, z0: number, z1: number, nu: number, nv: number, height: (x: number, z: number) => number) {
  return sheet(nu, nv, (u, v) => {
    const x = x0 + (x1 - x0) * u;
    const z = z1 + (z0 - z1) * v;
    return [x, height(x, z), z];
  }, 1.2);
}

/**
 * The opened grave: long axis along x, the opening 2.4 by 0.95 m and 1.5 m deep, boards round the
 * lip with their tops at 0.038 m, the spoil under cloths behind. Nothing stands over the opening.
 * The caller must cut the same opening in its ground.
 */
export function graveside() {
  const a = new Assembly();
  const { length: L, width: W, depth: D } = grave;
  const random = mulberry(501);
  // Walls of the cut, in strata: sod, topsoil, subsoil, clay, and stony ground.
  const strata: [number, number, THREE.Material][] = [
    [0, -0.06, stuff.turf("#c9b98a")],
    [-0.06, -0.33, stuff.soil("#a89a90")],
    [-0.33, -0.7, stuff.refractory("#c99a6a")],
    [-0.7, -1.16, stuff.refractory("#b9714c")],
    [-1.16, -D, stuff.soil("#ffe6c4")],
  ];
  const wave = (s: number, y: number) => (y >= -0.001 || y <= -D + 0.001 ? 0 : 0.028 * Math.sin(s * 5.3 + y * 7) + 0.016 * Math.sin(s * 13.7 + 2));
  const walls: [V3, V3, V3][] = [
    [[-L / 2, 0, -W / 2], [1, 0, 0], [0, 0, 1]],
    [[L / 2, 0, W / 2], [-1, 0, 0], [0, 0, -1]],
    [[L / 2, 0, -W / 2], [0, 0, 1], [-1, 0, 0]],
    [[-L / 2, 0, W / 2], [0, 0, -1], [1, 0, 0]],
  ];
  walls.forEach(([from, along, inward], w) => {
    const len = w < 2 ? L : W;
    for (const [top, bottom, m] of strata) {
      const edge = (s: number, y: number) => y + (y < 0 && y > -D ? 0.025 * Math.sin(s * 3.1 + y * 11 + w) : 0);
      a.add(m, sheet(Math.ceil(len / 0.1), 4, (u, v) => {
        const s = (1 - u) * len;
        const y = edge(s, top + (bottom - top) * v);
        // The faces are cut square at the corners and at the lip.
        const rough = Math.sin(Math.PI * u) ** 0.3 * (wave(s, y) - 0.006 * random() * Number(v > 0 && v < 1));
        return [from[0] + along[0] * s - inward[0] * rough * Number(y < -0.02), y, from[2] + along[2] * s - inward[2] * rough * Number(y < -0.02)];
      }, 0.7));
    }
  });
  a.add(stuff.soil("#b39c86"), sheet(24, 10, (u, v) => [(u - 0.5) * L, -D + 0.02 * random() * Number(u > 0 && u < 1 && v > 0 && v < 1), (0.5 - v) * W], 0.8));
  // Clods on the floor and stones showing in the walls.
  for (let i = 0; i < 46; i++) {
    const floor = i < 22;
    const r = 0.015 + random() * 0.04;
    const at: V3 = floor ? [(random() - 0.5) * (L - 0.15), -D + r * 0.4, (random() - 0.5) * (W - 0.15)] : [(random() - 0.5) * (L - 0.1), -0.45 - random() * (D - 0.55), random() > 0.5 ? W / 2 + 0.004 : -W / 2 - 0.004];
    a.add(floor ? strata[2]![2] : stuff.rockface("#b7ac9c"), placed(new THREE.IcosahedronGeometry(r, 0), [0, 0, 0], [random() * 3, random() * 3, 0], [1.3, 0.8, floor ? 1 : 0.5]), at);
  }
  // Planks round the lip.
  const board = stuff.board("#d9c6a8");
  for (const s of [-1, 1]) {
    a.add(board, box(L + 0.42, 0.038, 0.24, 0.005), [(random() - 0.5) * 0.04, 0.019, s * (W / 2 + 0.12)]);
    a.add(board, box(0.24, 0.037, W, 0.005), [s * (L / 2 + 0.12), 0.0185, 0]);
  }
  // Artificial turf: a runner over the outer edge of each board, down onto the grass.
  const green = fine(stuff.gravel("#74e084"), 4);
  const lay = (x: number, z: number) => {
    const out = Math.max(Math.abs(x) - (L / 2 + 0.24), Math.abs(z) - (W / 2 + 0.24));
    const lift = out < 0 ? 0.047 : Math.max(0.006, 0.047 - out * 0.55);
    return lift + 0.004 * Math.sin(x * 23 + z * 7) * Math.sin(z * 19) * Number(out > 0);
  };
  for (const s of [-1, 1]) {
    const [near, far] = [s * (W / 2 + 0.215), s * (W / 2 + 0.78)];
    a.add(green, drape(-L / 2 - 0.72, L / 2 + 0.72, Math.min(near, far), Math.max(near, far), 60, 9, lay));
    const [from, to] = [s * (L / 2 + 0.215), s * (L / 2 + 0.72)];
    a.add(green, drape(Math.min(from, to), Math.max(from, to), -W / 2 - 0.215, W / 2 + 0.215, 9, 20, (x, z) => lay(x, z) - 0.001));
  }
  // The spoil heap behind, wholly under cloths that fall in folds to the grass.
  const centre = -1.98;
  const mound = (x: number, z: number) => {
    const d = Math.hypot(x / 1.35, (z - centre) / 0.68);
    const body = d < 1 ? 0.52 * (1 - d ** 1.7) ** 0.8 : 0;
    const ridge = 1 - Math.abs(Math.sin(Math.atan2(z - centre, x * 0.6) * 9 + Math.sin(x * 4 + z * 3) * 1.6));
    const fold = 0.075 * ridge ** 3 * Math.max(0, 1 - Math.abs(d - 0.8) * 1.8);
    return Math.max(0.005, body + fold + 0.012 * Math.sin(x * 9 + z * 5) * Math.sin(z * 13 - x * 3) * Number(d < 1));
  };
  a.add(green, drape(-1.6, 1.6, centre - 0.82, centre + 0.82, 72, 36, mound));
  // Loose soil shows where the cloth stops short at one end.
  for (let i = 0; i < 40; i++) {
    const [x, z] = [1.36 + random() * 0.36, centre + (random() - 0.5) * 0.7];
    const r = 0.018 + random() * 0.045;
    a.add(stuff.refractory("#c99a6a"), placed(new THREE.IcosahedronGeometry(r, 0), [0, 0, 0], [random() * 3, random() * 3, 0]), [x, r * 0.35, z]);
  }
  // Two sheets of plywood for the bearers to stand on, at the ends.
  const ply = stuff.board("#f0d9b0");
  for (const s of [-1, 1]) a.add(ply, box(0.62, 0.018, 1.5, 0.002), [s * (L / 2 + 1.08), 0.012, 0.12], [0, s * 0.04, 0]);
  return finished(a, "graveside");
}

/** A 4.5 by 4.5 m committal tent. */
export function tent() {
  const a = new Assembly();
  const half = 2.25;
  const eave = 2.25;
  const peak = 3.15;
  const pole = stuff.galvanized("#e6e8e8");
  const outside = stuff.paint("#2f5141");
  const inside = stuff.paint("#4d705f");
  const rope = stuff.flat("#cfc9b8", 0.9);
  const tube = (p: V3, q: V3, r = 0.024) => a.add(pole, pipe([p, q], r, 8));
  const legs: V3[] = [[-half, 0, -half], [0, 0, -half], [half, 0, -half], [half, 0, 0], [half, 0, half], [0, 0, half], [-half, 0, half], [-half, 0, 0]];
  legs.forEach((p, i) => {
    tube([p[0], -0.01, p[2]], [p[0], eave, p[2]], 0.026);
    a.add(pole, box(0.14, 0.012, 0.14, 0.003), [p[0], 0.002, p[2]]);
    a.add(pole, rod(0.036, 0.11, 10), [p[0], eave - 0.01, p[2]]);
    const q = legs[(i + 1) % legs.length]!;
    tube([p[0], eave, p[2]], [q[0], eave, q[2]]);
    // Rafters to the middle of a side bow down under the sag of the cloth.
    const bow = p[0] === 0 || p[2] === 0 ? 0.125 : 0;
    a.add(pole, pipe([[p[0], eave, p[2]], [p[0] / 2, (eave + peak) / 2 - 0.015 - bow, p[2] / 2], [0, peak - 0.03, 0]], 0.018, 8));
  });
  tube([-half, eave, 0], [half, eave, 0], 0.018);
  tube([0, eave, 0], [0, peak, 0], 0.022);
  a.add(pole, sphere(0.05, 10), [0, peak + 0.05, 0]);
  // The roof: four slopes, sagging between the hips and the eave.
  for (let side = 0; side < 4; side++) {
    const turn = new THREE.Matrix4().makeRotationY((side * Math.PI) / 2);
    const at = (u: number, v: number, drop = 0): V3 => {
      const w = (half + 0.047) * (1 - v);
      const sag = 0.1 * Math.sin(Math.PI * u) * Math.sin(Math.PI * Math.min(1, v * 1.05)) ** 0.8 + 0.022 * Math.sin(Math.PI * ((u * 4) % 1)) * (1 - v);
      const p = new THREE.Vector3((u * 2 - 1) * w, eave + 0.035 + (peak - eave) * v - sag - drop, w).applyMatrix4(turn);
      return [p.x, p.y, p.z];
    };
    a.add(outside, sheet(24, 10, (u, v) => at(u, v * 0.995), 1.2));
    a.add(inside, sheet(24, 10, (u, v) => at(1 - u, v * 0.995, 0.006), 1.2));
    // A scalloped valance with a pale piping along its lower edge.
    const hang = (u: number, v: number, out = 0): V3 => {
      const x = (u * 2 - 1) * (half + 0.047);
      const scallop = 0.2 + 0.09 * Math.sin(Math.PI * ((u * 12) % 1)) ** 0.6;
      const p = new THREE.Vector3(x, eave + 0.035 - scallop * v, half + 0.045 + out + 0.018 * Math.sin(u * 12 * TAU) * v).applyMatrix4(turn);
      return [p.x, p.y, p.z];
    };
    a.add(outside, sheet(96, 2, (u, v) => hang(u, 1 - v), 1.2));
    a.add(inside, sheet(96, 2, (u, v) => hang(1 - u, 1 - v, -0.005), 1.2));
    a.add(rope, pipe(Array.from({ length: 97 }, (_, i) => hang(i / 96, 1, 0.002)), 0.006, 4));
  }
  // Guy ropes from the corners to stakes.
  for (const sx of [-1, 1])
    for (const sz of [-1, 1])
      for (const [dx, dz] of [[1.05, 0.12], [0.12, 1.05]] as const) {
        const stake: V3 = [sx * (half + dx), 0.1, sz * (half + dz)];
        a.add(rope, pipe([[sx * half, eave, sz * half], stake], 0.005, 4));
        a.add(pole, pipe([[stake[0] - sx * 0.05, 0.19, stake[2] - sz * 0.05], [stake[0] + sx * 0.06, -0.05, stake[2] + sz * 0.06]], 0.012, 6));
        a.add(pole, sphere(0.02, 8), [stake[0] - sx * 0.05, 0.19, stake[2] - sz * 0.05]);
      }
  return finished(a, "tent");
}

/** One folding chair in a fitted cover, facing +z. */
function chair(a: Assembly, x: number, z: number, random: () => number) {
  const cloth = stuff.webbing("#41624f");
  const metal = stuff.galvanized("#c9cccd");
  const turn = (random() - 0.5) * 0.09;
  const at = (p: V3): V3 => [x + p[0] * Math.cos(turn) + p[2] * Math.sin(turn), p[1], z - p[0] * Math.sin(turn) + p[2] * Math.cos(turn)];
  for (const s of [-1, 1]) {
    a.add(metal, pipe([at([s * 0.2, 0, 0.21]), at([s * 0.2, 0.44, -0.12])], 0.012, 6));
    a.add(metal, pipe([at([s * 0.215, 0, -0.23]), at([s * 0.215, 0.44, 0.14])], 0.012, 6));
  }
  for (const p of [[0.2, 0.21], [-0.2, 0.21], [0.215, -0.23], [-0.215, -0.23]] as const) a.add(stuff.rubber(), rod(0.016, 0.025, 8), at([p[0], 0.008, p[1]]));
  a.add(metal, pipe([at([-0.215, 0.07, -0.17]), at([0.215, 0.07, -0.17])], 0.009, 6));
  // Seat cushion and the skirt that hangs round it in soft folds.
  a.add(cloth, placed(box(0.45, 0.06, 0.43, 0.025), [0, 0.465, 0.01]).rotateY(turn), [x, 0, z]);
  const rim = (u: number): [number, number] => {
    const q = u * TAU;
    const c = Math.cos(q);
    const s = Math.sin(q);
    return [0.228 * Math.sign(s) * Math.abs(s) ** 0.3, 0.01 + 0.218 * Math.sign(c) * Math.abs(c) ** 0.3];
  };
  a.add(cloth, sheet(48, 3, (u, v) => {
    const [px, pz] = rim(u);
    const flare = 1 + (1 - v) * (0.05 + 0.035 * Math.sin(u * TAU * 12));
    return at([px * flare, 0.27 + v * 0.182, pz * flare]);
  }, 1.2, true));
  // The back, a padded slip over the frame, tipped back a little.
  const back = new THREE.Shape();
  back.moveTo(-0.215, 0.44).lineTo(0.215, 0.44).lineTo(0.21, 0.84).quadraticCurveTo(0.2, 0.91, 0.11, 0.915).lineTo(-0.11, 0.915).quadraticCurveTo(-0.2, 0.91, -0.21, 0.84).closePath();
  const g = slab(back, 0.055, 0.022, 6);
  g.applyMatrix4(new THREE.Matrix4().makeTranslation(0, 0.45, 0).multiply(new THREE.Matrix4().makeRotationX(-0.14)).multiply(new THREE.Matrix4().makeTranslation(0, -0.45, -0.0)));
  a.add(cloth, mapped(placed(g, [0, 0, -0.195]).rotateY(turn)), [x, 0, z]);
}
/** Two rows of five covered chairs, facing +z. */
export function chairs() {
  const a = new Assembly();
  const random = mulberry(601);
  for (let row = 0; row < 2; row++) for (let i = 0; i < 5; i++) chair(a, (i - 2) * 0.56, 0.45 - row * 0.9 + (random() - 0.5) * 0.03, random);
  return finished(a, "chairs");
}
