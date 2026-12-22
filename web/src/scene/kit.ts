/**
 * Parts to build machines and buildings from. Everything is in metres. Edges are broken the way
 * real ones are, so they catch light, and texture coordinates are metres on the surface, so the
 * patterns in scene/surfaces.ts come out at their true size.
 */
import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";
import type { Surface } from "./surfaces";

export type V3 = [x: number, y: number, z: number];
export const TAU = Math.PI * 2;

/* ---------- Materials ---------- */
export interface Finish {
  color?: THREE.ColorRepresentation;
  coat?: number;
  /** How strongly the relief shows. 1 is true to the heights. */
  relief?: number;
  /** Turns the pattern a quarter turn. */
  turn?: boolean;
  emissive?: THREE.ColorRepresentation;
  glow?: number;
  side?: THREE.Side;
}
/** A material from a computed surface. */
export function finish(s: Surface, o: Finish = {}) {
  const [map, normalMap, roughnessMap] = o.turn ? [s.map, s.normalMap, s.roughnessMap].map((t) => {
    const c = t.clone();
    c.rotation = Math.PI / 2;
    // A clone shares its data but uploads on its own.
    c.needsUpdate = true;
    return c;
  }) as THREE.Texture[] : [s.map, s.normalMap, s.roughnessMap];
  const base = { map, normalMap, roughnessMap, metalnessMap: roughnessMap, aoMap: roughnessMap, roughness: 1, metalness: 1, color: o.color ?? 0xffffff, side: o.side ?? THREE.FrontSide };
  const m = o.coat ? new THREE.MeshPhysicalMaterial({ ...base, clearcoat: o.coat, clearcoatRoughness: 0.18 }) : new THREE.MeshStandardMaterial(base);
  m.normalScale.setScalar(o.relief ?? 1);
  if (o.emissive !== undefined) {
    m.emissive.set(o.emissive);
    m.emissiveIntensity = o.glow ?? 1;
  }
  return m;
}
/** A plain material, for parts too small to show a pattern. */
export const plain = (color: THREE.ColorRepresentation, roughness = 0.6, metalness = 0, more: THREE.MeshPhysicalMaterialParameters = {}) =>
  Object.keys(more).length ? new THREE.MeshPhysicalMaterial({ color, roughness, metalness, ...more }) : new THREE.MeshStandardMaterial({ color, roughness, metalness });

/* ---------- Shapes ---------- */
/**
 * Gives a geometry texture coordinates in metres by projecting each face along its main direction.
 * With `grain`, the first coordinate runs along the longest side, as the grain does in a piece of wood.
 */
export function mapped(g: THREE.BufferGeometry, grain = false) {
  const flat = g.index ? g.toNonIndexed() : g;
  const p = flat.getAttribute("position");
  let along = -1;
  if (grain) {
    flat.computeBoundingBox();
    const size = flat.boundingBox!.getSize(new THREE.Vector3()).toArray();
    along = size.indexOf(Math.max(...size));
  }
  const n = flat.getAttribute("normal");
  const uv = new Float32Array(p.count * 2);
  for (let i = 0; i < p.count; i += 3) {
    // One direction for the whole triangle, or the pattern would tear across it.
    const ax = Math.abs(n.getX(i) + n.getX(i + 1) + n.getX(i + 2));
    const ay = Math.abs(n.getY(i) + n.getY(i + 1) + n.getY(i + 2));
    const az = Math.abs(n.getZ(i) + n.getZ(i + 1) + n.getZ(i + 2));
    for (let k = i; k < i + 3; k++) {
      const at = [p.getX(k), p.getY(k), p.getZ(k)];
      let [u, v] = ax >= ay && ax >= az ? [2, 1] : ay >= az ? [0, 2] : [0, 1];
      if (v === along) [u, v] = [v, u];
      uv[k * 2] = at[u!]!;
      uv[k * 2 + 1] = at[v!]!;
    }
  }
  flat.setAttribute("uv", new THREE.BufferAttribute(uv, 2));
  return flat;
}
/** Smooths shading across edges gentler than `angle` and keeps the rest sharp. */
export function shaded(g: THREE.BufferGeometry, angle = 0.6) {
  const flat = g.index ? g.toNonIndexed() : g;
  const p = flat.getAttribute("position").array as Float32Array;
  const faces = p.length / 9;
  const normals = new Float32Array(p.length);
  const face = new Float32Array(faces * 3);
  const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  const at = new Map<string, number[]>();
  const key = (i: number) => `${Math.round(p[i]! * 2e4)},${Math.round(p[i + 1]! * 2e4)},${Math.round(p[i + 2]! * 2e4)}`;
  for (let f = 0; f < faces; f++) {
    a.fromArray(p, f * 9);
    b.fromArray(p, f * 9 + 3).sub(a);
    c.fromArray(p, f * 9 + 6).sub(a);
    b.cross(c);
    // The length is twice the area, which is the weight wanted below.
    b.toArray(face, f * 3);
    for (let k = 0; k < 3; k++) {
      const s = key(f * 9 + k * 3);
      const list = at.get(s);
      if (list) list.push(f);
      else at.set(s, [f]);
    }
  }
  const limit = Math.cos(angle);
  for (let f = 0; f < faces; f++) {
    a.fromArray(face, f * 3);
    const la = a.length() || 1;
    for (let k = 0; k < 3; k++) {
      c.set(0, 0, 0);
      for (const g2 of at.get(key(f * 9 + k * 3))!) {
        b.fromArray(face, g2 * 3);
        if (b.dot(a) >= limit * la * b.length()) c.add(b);
      }
      if (c.lengthSq() < 1e-24) c.copy(a);
      c.normalize().toArray(normals, f * 9 + k * 3);
    }
  }
  flat.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
  return flat;
}
const done = (g: THREE.BufferGeometry, angle?: number) => mapped(shaded(g, angle));

/** A box with broken edges, centred. */
export function box(w: number, h: number, d: number, edge = Math.min(w, h, d) * 0.06) {
  const e = Math.min(edge, w / 2.01, h / 2.01, d / 2.01);
  if (e <= 0) return mapped(new THREE.BoxGeometry(w, h, d));
  const s = new THREE.Shape();
  const [x, y] = [w / 2, h / 2];
  s.moveTo(-x + e, -y).lineTo(x - e, -y).lineTo(x, -y + e).lineTo(x, y - e).lineTo(x - e, y).lineTo(-x + e, y).lineTo(-x, y - e).lineTo(-x, -y + e).closePath();
  return slab(s, d, e);
}
/** A flat shape given thickness along z, centred, with its edges broken by `edge`. */
export function slab(shape: THREE.Shape, depth: number, edge = 0, curve = 12) {
  const e = Math.min(edge, depth / 2.01);
  const g = new THREE.ExtrudeGeometry(shape, { depth: depth - 2 * e, bevelEnabled: e > 0, bevelSize: e, bevelThickness: e, bevelOffset: -e, bevelSegments: 1, curveSegments: curve, steps: 1 });
  g.translate(0, 0, -(depth - 2 * e) / 2);
  return done(g, 0.5);
}
/** A round bar along y, centred, with broken ends. */
export function rod(r: number, h: number, segments = 24, edge = Math.min(r * 0.12, h * 0.2)) {
  return turned([[0, -h / 2], [r - edge, -h / 2], [r, -h / 2 + edge], [r, h / 2 - edge], [r - edge, h / 2], [0, h / 2]], segments);
}
/** A profile of `[radius, height]` points turned about y. Listed upwards it shows its outside, downwards its inside. */
export function turned(profile: [number, number][], segments = 32, from = 0, sweep = TAU) {
  const g = new THREE.LatheGeometry(profile.map(([r, y]) => new THREE.Vector2(Math.max(r, 0), y)), segments, from, sweep);
  const flat = shaded(g, 0.62);
  // Around the axis the coordinate is arc length; along the profile it is distance.
  const long = [0];
  for (let i = 1; i < profile.length; i++) long.push(long[i - 1]! + Math.hypot(profile[i]![0] - profile[i - 1]![0], profile[i]![1] - profile[i - 1]![1]));
  const wide = Math.max(...profile.map((p) => p[0]));
  const uv = flat.getAttribute("uv") as THREE.BufferAttribute;
  for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * sweep * wide, mixAt(long, uv.getY(i)));
  return dropFlat(flat);
}
const mixAt = (list: number[], t: number) => {
  const f = t * (list.length - 1);
  const i = Math.min(Math.floor(f), list.length - 2);
  return list[i]! + (list[i + 1]! - list[i]!) * (f - i);
};
/** Removes triangles without area, which a lathe makes at the axis. */
function dropFlat(g: THREE.BufferGeometry) {
  const names = Object.keys(g.attributes);
  const p = g.getAttribute("position").array as Float32Array;
  const keep: number[] = [];
  const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
  for (let i = 0; i < p.length; i += 9) {
    a.fromArray(p, i);
    b.fromArray(p, i + 3).sub(a);
    c.fromArray(p, i + 6).sub(a);
    if (b.cross(c).lengthSq() > 1e-20) keep.push(i / 9);
  }
  if (keep.length === p.length / 9) return g;
  const out = new THREE.BufferGeometry();
  for (const name of names) {
    const from = g.getAttribute(name) as THREE.BufferAttribute;
    const step = from.itemSize * 3;
    const to = new Float32Array(keep.length * step);
    keep.forEach((f, i) => to.set((from.array as Float32Array).subarray(f * step, (f + 1) * step), i * step));
    out.setAttribute(name, new THREE.BufferAttribute(to, from.itemSize));
  }
  return out;
}
/** A round tube along a path. */
export function pipe(points: V3[], r: number, segments = 10, closed = false, tension = 0.5) {
  const curve = points.length === 2 ? new THREE.LineCurve3(new THREE.Vector3(...points[0]!), new THREE.Vector3(...points[1]!)) : new THREE.CatmullRomCurve3(points.map((p) => new THREE.Vector3(...p)), closed, "catmullrom", tension);
  const length = curve.getLength();
  const g = new THREE.TubeGeometry(curve, points.length === 2 ? 1 : Math.min(200, Math.max(8, points.length * 8)), r, segments, closed);
  const uv = g.getAttribute("uv") as THREE.BufferAttribute;
  for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * length, uv.getY(i) * TAU * r);
  return g.toNonIndexed();
}
/** A pipe with square bends of radius `bend` at its corners. */
export function conduit(corners: V3[], r: number, bend = r * 3, segments = 12) {
  const path = new THREE.CurvePath<THREE.Vector3>();
  const at = corners.map((c) => new THREE.Vector3(...c));
  let from = at[0]!;
  for (let i = 1; i < at.length - 1; i++) {
    const [before, after] = [at[i - 1]!.clone().sub(at[i]!), at[i + 1]!.clone().sub(at[i]!)];
    const b = Math.min(bend, before.length() / 2, after.length() / 2);
    const [enter, leave] = [at[i]!.clone().add(before.setLength(b)), at[i]!.clone().add(after.setLength(b))];
    path.add(new THREE.LineCurve3(from, enter));
    path.add(new THREE.QuadraticBezierCurve3(enter, at[i]!, leave));
    from = leave;
  }
  path.add(new THREE.LineCurve3(from, at.at(-1)!));
  return mergeGeometries(path.curves.map((c) => {
    const g = new THREE.TubeGeometry(c, c instanceof THREE.LineCurve3 ? 1 : 8, r, segments, false);
    const uv = g.getAttribute("uv") as THREE.BufferAttribute;
    const length = c.getLength();
    for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * length, uv.getY(i) * TAU * r);
    return g.toNonIndexed();
  }))!;
}

/** Rolled sections along z, centred. `t` is the web and flange thickness. */
export const section = {
  /** A square or rectangular tube with rounded corners, open at the ends. */
  tube(w: number, h: number, t: number, length: number) {
    const outer = rounded(w, h, t * 2);
    outer.holes.push(new THREE.Path(rounded(w - 2 * t, h - 2 * t, t).getPoints(4).reverse()));
    return slab(outer, length, 0, 4);
  },
  channel(w: number, h: number, t: number, length: number) {
    const [x, y] = [w / 2, h / 2];
    return slab(new THREE.Shape(points([-x, -y], [x, -y], [x, -y + t], [-x + t * 1.6, -y + t], [-x + t, -y + t * 1.6], [-x + t, y - t * 1.6], [-x + t * 1.6, y - t], [x, y - t], [x, y], [-x, y])), length, 0);
  },
  angle(w: number, h: number, t: number, length: number) {
    return slab(new THREE.Shape(points([0, 0], [w, 0], [w, t * 0.7], [w - t * 0.3, t], [t * 1.6, t], [t, t * 1.6], [t, h - t * 0.3], [t * 0.7, h], [0, h])), length, 0);
  },
  beam(w: number, h: number, t: number, length: number) {
    const [x, y, k] = [w / 2, h / 2, t / 2];
    return slab(new THREE.Shape(points([-x, -y], [x, -y], [x, -y + t], [k + t * 0.6, -y + t], [k, -y + t * 1.6], [k, y - t * 1.6], [k + t * 0.6, y - t], [x, y - t], [x, y], [-x, y], [-x, y - t], [-k - t * 0.6, y - t], [-k, y - t * 1.6], [-k, -y + t * 1.6], [-k - t * 0.6, -y + t], [-x, -y + t])), length, 0);
  },
};
export const points = (...list: [number, number][]) => list.map(([x, y]) => new THREE.Vector2(x, y));
export function rounded(w: number, h: number, r: number) {
  const [x, y] = [w / 2, h / 2];
  const s = new THREE.Shape();
  s.moveTo(-x + r, -y).lineTo(x - r, -y).absarc(x - r, -y + r, r, -Math.PI / 2, 0).lineTo(x, y - r).absarc(x - r, y - r, r, 0, Math.PI / 2).lineTo(-x + r, y).absarc(-x + r, y - r, r, Math.PI / 2, Math.PI).lineTo(-x, -y + r).absarc(-x + r, -y + r, r, Math.PI, Math.PI * 1.5);
  return s;
}
export const ring = (outer: number, inner: number) => {
  const s = new THREE.Shape().absarc(0, 0, outer, 0, TAU) as THREE.Shape;
  if (inner > 0) s.holes.push(new THREE.Path().absarc(0, 0, inner, 0, TAU, true) as THREE.Path);
  return s;
};

/** A hex-head bolt standing on y = 0, with its washer. `d` is the thread's diameter. */
export function bolt(d: number) {
  const [across, head] = [1.5 * d, 0.65 * d];
  const g = new THREE.CylinderGeometry(across / Math.sqrt(3), across / Math.sqrt(3), head, 6).toNonIndexed();
  // The chamfer that turns the hexagon's corners down.
  const p = g.getAttribute("position");
  for (let i = 0; i < p.count; i++) if (p.getY(i) > 0 && Math.hypot(p.getX(i), p.getZ(i)) > across * 0.55) p.setY(i, head / 2 - 0.09 * d);
  g.translate(0, head / 2 + 0.16 * d, 0);
  const washer = turned([[0, 0.16 * d], [d, 0.16 * d], [1.05 * d, 0.1 * d], [1.05 * d, 0], [0, 0]].reverse() as [number, number][], 20);
  return joined([done(g, 0.3), washer]);
}
/** A coil spring along y from 0 to `length`: closed ends, `turns` in between. */
export function coil(r: number, wire: number, turns: number, length: number, segments = 8) {
  const list: THREE.Vector3[] = [];
  const all = turns + 2;
  const steps = Math.ceil(all * 20);
  for (let i = 0; i <= steps; i++) {
    const t = (i / steps) * all;
    const rise = t < 1 ? t * 2 * wire : t > all - 1 ? length - (all - t) * 2 * wire : 2 * wire + ((t - 1) / turns) * (length - 4 * wire);
    list.push(new THREE.Vector3(r * Math.cos(t * TAU), rise, r * Math.sin(t * TAU)));
  }
  return new THREE.TubeGeometry(new THREE.CatmullRomCurve3(list), steps, wire, segments).toNonIndexed();
}

/* ---------- Gears, from teeth the kernel cuts ---------- */
export interface GearBody {
  teeth: number;
  /** One tooth, as x, y pairs, from the engine. */
  tooth: ArrayLike<number>;
  face: number;
  bore: number;
  /** Hub radius and how far it stands out on each side. */
  hub?: [radius: number, proud: number];
  /** Radius to which the web is thinned, web thickness, and how many lightening holes it has. */
  web?: [radius: number, thickness: number, holes: number];
}
/** A gear about z, centred, with chamfered teeth, a thinned web with holes, a hub and a keyed bore. */
export function gear(o: GearBody) {
  const shape = new THREE.Shape();
  const pairs: THREE.Vector2[] = [];
  for (let i = 0; i < o.teeth; i++) {
    const [s, c] = [Math.sin((i * TAU) / o.teeth), Math.cos((i * TAU) / o.teeth)];
    for (let k = 0; k < o.tooth.length; k += 2) pairs.push(new THREE.Vector2(o.tooth[k]! * c - o.tooth[k + 1]! * s, o.tooth[k]! * s + o.tooth[k + 1]! * c));
  }
  shape.setFromPoints(pairs);
  const root = Math.min(...pairs.map((p) => p.length()));
  const inner = o.web ? o.web[0] : o.bore;
  shape.holes.push(o.web ? (new THREE.Path().absarc(0, 0, inner, 0, TAU, true) as THREE.Path) : keyed(o.bore));
  const parts = [slab(shape, o.face, Math.min(o.face * 0.03, (root - inner) * 0.2, 0.0012), 48)];
  if (o.web) {
    const [radius, thickness, holes] = o.web;
    const hub = o.hub?.[0] ?? o.bore * 1.8;
    const plate = ring(radius + 0.0005, 0);
    plate.holes.push(keyed(o.bore));
    const middle = (radius + hub) / 2;
    const size = Math.min((radius - hub) * 0.32, (Math.PI * middle) / Math.max(holes, 1) - 0.004);
    for (let i = 0; i < holes; i++) {
      const a = ((i + 0.5) * TAU) / holes;
      plate.holes.push(new THREE.Path().absarc(middle * Math.cos(a), middle * Math.sin(a), size, 0, TAU, true) as THREE.Path);
    }
    parts.push(slab(plate, thickness, 0.0006, 40));
  }
  if (o.hub) {
    const s = ring(o.hub[0], 0);
    s.holes.push(keyed(o.bore));
    parts.push(slab(s, o.face + 2 * o.hub[1], 0.001, 32));
  }
  return joined(parts);
}
/** A shaft hole with its keyway. */
function keyed(r: number) {
  const [half, deep] = [r * 0.25, r * 1.28];
  const a = Math.asin(half / r);
  const list: THREE.Vector2[] = [];
  for (let i = 0; i <= 32; i++) {
    const t = Math.PI / 2 + a + ((TAU - 2 * a) * i) / 32;
    list.push(new THREE.Vector2(r * Math.cos(t), r * Math.sin(t)));
  }
  list.push(new THREE.Vector2(half, deep), new THREE.Vector2(-half, deep));
  return new THREE.Path(list.reverse());
}
/** A bevel gear about z whose teeth point at the origin. `tooth` lies on the unit sphere. */
export function bevelGear(teeth: number, tooth: ArrayLike<number>, outer: number, face: number, bore: number, hub: number) {
  const rim: V3[] = [];
  for (let i = 0; i < teeth; i++) {
    const [s, c] = [Math.sin((i * TAU) / teeth), Math.cos((i * TAU) / teeth)];
    for (let k = 0; k < tooth.length; k += 3) rim.push([tooth[k]! * c - tooth[k + 1]! * s, tooth[k]! * s + tooth[k + 1]! * c, tooth[k + 2]!]);
  }
  // The flank runs either way round; the faces below need it to run clockwise seen from +z.
  if (rim.reduce((sum, p, i) => sum + p[0] * rim[(i + 1) % rim.length]![1] - p[1] * rim[(i + 1) % rim.length]![0], 0) > 0) rim.reverse();
  const out: number[] = [];
  const put = (...v: V3[]) => v.forEach((p) => out.push(...p));
  const at = (p: V3, r: number): V3 => [p[0] * r, p[1] * r, p[2] * r];
  const inner = outer - face;
  const low = Math.max(...rim.map((p) => p[2]));
  const back: V3 = [0, 0, low * outer + face * 0.35];
  const seat = (p: V3): V3 => {
    const l = Math.hypot(p[0], p[1]);
    return [(p[0] / l) * hub, (p[1] / l) * hub, back[2]];
  };
  rim.forEach((p, i) => {
    const q = rim[(i + 1) % rim.length]!;
    const [a, b, c, d] = [at(p, outer), at(q, outer), at(q, inner), at(p, inner)];
    put(a, b, c, a, c, d);
    // The back cone runs into the hub, and the small end closes toward the shaft.
    put(b, a, seat(p), b, seat(p), seat(q));
    const [e, f]: [V3, V3] = [[(p[0] / Math.hypot(p[0], p[1])) * bore, (p[1] / Math.hypot(p[0], p[1])) * bore, low * inner], [(q[0] / Math.hypot(q[0], q[1])) * bore, (q[1] / Math.hypot(q[0], q[1])) * bore, low * inner]];
    put(d, c, f, d, f, e);
  });
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(out), 3));
  const sleeve = turned([[bore, 0], [hub, 0], [hub, face * 1.1], [hub * 0.94, face * 1.2], [bore, face * 1.2], [bore, low * inner - back[2]]], 32).rotateX(Math.PI / 2).translate(0, 0, back[2]);
  return joined([done(g, 0.5), sleeve]);
}

/* ---------- Putting parts together ---------- */
const plainAttributes = ["position", "normal", "uv"];
/** Merges geometries, keeping position, normal and texture coordinates. */
export function joined(list: THREE.BufferGeometry[]) {
  return mergeGeometries(
    list.map((g) => {
      const f = g.index ? g.toNonIndexed() : g;
      if (!f.getAttribute("uv")) mapped(f);
      for (const name of Object.keys(f.attributes)) if (!plainAttributes.includes(name)) f.deleteAttribute(name);
      return f;
    }),
  )!;
}
export const placed = (g: THREE.BufferGeometry, at: V3 = [0, 0, 0], turn: V3 = [0, 0, 0], size: number | V3 = 1) =>
  g.applyMatrix4(new THREE.Matrix4().compose(new THREE.Vector3(...at), new THREE.Quaternion().setFromEuler(new THREE.Euler(...turn)), typeof size === "number" ? new THREE.Vector3(size, size, size) : new THREE.Vector3(...size)));

/** Collects parts and turns them into one mesh for each material. */
export class Assembly {
  private readonly parts = new Map<THREE.Material, THREE.BufferGeometry[]>();
  add(material: THREE.Material, g: THREE.BufferGeometry, at?: V3, turn?: V3, size?: number | V3) {
    if (at || turn || size) placed(g, at, turn, size);
    const list = this.parts.get(material);
    if (list) list.push(g);
    else this.parts.set(material, [g]);
    return this;
  }
  /** Several copies of one part. */
  each(material: THREE.Material, g: THREE.BufferGeometry, places: V3[], turn?: V3) {
    for (const at of places) this.add(material, g.clone(), at, turn);
    return this;
  }
  build(name = "", shadows = true) {
    const group = new THREE.Group();
    group.name = name;
    for (const [material, list] of this.parts) {
      const mesh = new THREE.Mesh(joined(list), material);
      const clear = (material as THREE.MeshPhysicalMaterial).transparent || (material as THREE.MeshPhysicalMaterial).transmission > 0;
      mesh.castShadow = shadows && !clear;
      mesh.receiveShadow = true;
      group.add(mesh);
    }
    return group;
  }
}
