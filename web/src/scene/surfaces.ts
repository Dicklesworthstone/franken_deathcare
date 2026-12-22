/**
 * What things are made of. Every texture is computed here, tiles, and covers a stated number of
 * metres, and its relief is a height in metres, so a brick is a brick at any distance and the light
 * falls on real slopes. Geometry built with scene/kit.ts carries texture coordinates in metres.
 */
import * as THREE from "three";
import { mulberry } from "../model/random";

let SIZE = 512;
/** Sets how many texels a side every surface made from now on has. Half is enough from fifty metres, and on a phone. */
export const fineness = (texels: 256 | 512) => (SIZE = texels);
/** Whether surfaces are being made for looking at from a distance. */
export const coarse = () => SIZE < 512;
type RGB = [number, number, number];
interface Texel {
  /** Height in metres. */
  h: number;
  /** Colour, sRGB 0 to 1. */
  c: RGB;
  /** Roughness and metalness, 0 to 1. */
  r: number;
  m?: number;
  /** Light reaching a crevice, 0 to 1. */
  o?: number;
}
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
export const clamp01 = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);
export const smooth = (a: number, b: number, x: number) => {
  const t = clamp01((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};
const blend = (a: RGB, b: RGB, t: number): RGB => [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)];
const scale = (a: RGB, k: number): RGB => [a[0] * k, a[1] * k, a[2] * k];
export const hex = (s: string): RGB => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16) / 255) as RGB;

/** Value noise that tiles, `cells` across, summed over octaves, stretched to 0..1. */
const noises = new Map<string, Float32Array>();
export function noise(cells: number | [number, number], octaves: number, seed: number, size = SIZE): Float32Array {
  const [cx, cy] = typeof cells === "number" ? [cells, cells] : cells;
  const key = `${cx},${cy},${octaves},${seed},${size}`;
  const old = noises.get(key);
  if (old) return old;
  const random = mulberry(seed);
  const out = new Float32Array(size * size);
  let amp = 1;
  for (let o = 0; o < octaves; o++) {
    const [w, h] = [cx << o, cy << o];
    if (w > size || h > size) break;
    const g = Float32Array.from({ length: w * h }, random);
    for (let y = 0; y < size; y++) {
      const fy = (y / size) * h;
      const iy = Math.floor(fy);
      const ty = (fy - iy) ** 2 * (3 - 2 * (fy - iy));
      const [a, b] = [(iy % h) * w, ((iy + 1) % h) * w];
      for (let x = 0; x < size; x++) {
        const fx = (x / size) * w;
        const ix = Math.floor(fx);
        const tx = (fx - ix) ** 2 * (3 - 2 * (fx - ix));
        const [p, q] = [ix % w, (ix + 1) % w];
        out[y * size + x]! += amp * mix(mix(g[a + p]!, g[a + q]!, tx), mix(g[b + p]!, g[b + q]!, tx), ty);
      }
    }
    amp *= 0.55;
  }
  let [lo, hi] = [Infinity, -Infinity];
  for (const v of out) [lo, hi] = [Math.min(lo, v), Math.max(hi, v)];
  for (let i = 0; i < out.length; i++) out[i] = (out[i]! - lo) / (hi - lo);
  noises.set(key, out);
  return out;
}
/** Distance to the nearest and second-nearest of `cells`² scattered points, and which it was. Tiles. */
export function cells(count: number, seed: number, size = SIZE) {
  const random = mulberry(seed);
  const px = Float32Array.from({ length: count * count }, random);
  const py = Float32Array.from({ length: count * count }, random);
  const near = new Float32Array(size * size);
  const next = new Float32Array(size * size);
  const id = new Uint16Array(size * size);
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      const [fx, fy] = [(x / size) * count, (y / size) * count];
      const [ix, iy] = [Math.floor(fx), Math.floor(fy)];
      let [a, b, k] = [9, 9, 0];
      for (let j = -1; j <= 1; j++)
        for (let i = -1; i <= 1; i++) {
          const g = ((iy + j + count) % count) * count + ((ix + i + count) % count);
          const d = Math.hypot(ix + i + px[g]! - fx, iy + j + py[g]! - fy);
          if (d < a) [b, a, k] = [a, d, g];
          else if (d < b) b = d;
        }
      const p = y * size + x;
      [near[p], next[p], id[p]] = [a, b, k];
    }
  return { near, next, id };
}
const hashed = (n: number, seed = 0) => {
  const s = Math.sin(n * 127.1 + seed * 311.7) * 43758.5453;
  return s - Math.floor(s);
};

export interface Surface {
  map: THREE.DataTexture;
  normalMap: THREE.DataTexture;
  /** Red is ambient light, green is roughness, blue is metalness. */
  roughnessMap: THREE.DataTexture;
}
const texture = (data: Uint8Array, colour: boolean, metres: [number, number], size: number) => {
  const t = new THREE.DataTexture(data, size, size, THREE.RGBAFormat);
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.magFilter = THREE.LinearFilter;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.generateMipmaps = true;
  t.anisotropy = 8;
  t.colorSpace = colour ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  t.repeat.set(1 / metres[0], 1 / metres[1]);
  t.needsUpdate = true;
  return t;
};
const byte = (x: number) => Math.round(clamp01(x) * 255);
export function weave(metres: number | [number, number], at: (i: number, u: number, v: number) => Texel): Surface {
  // The same size as the noise its texels are read from.
  const size = SIZE;
  const span: [number, number] = typeof metres === "number" ? [metres, metres] : metres;
  const n = size * size;
  const heights = new Float32Array(n);
  const [colour, normal, rough] = [new Uint8Array(n * 4), new Uint8Array(n * 4), new Uint8Array(n * 4)];
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      const i = y * size + x;
      const t = at(i, (x + 0.5) / size, (y + 0.5) / size);
      heights[i] = t.h;
      colour.set([byte(t.c[0]), byte(t.c[1]), byte(t.c[2]), 255], i * 4);
      rough.set([byte(t.o ?? 1), byte(t.r), byte(t.m ?? 0), 255], i * 4);
    }
  const [dx, dy] = [(2 * span[0]) / size, (2 * span[1]) / size];
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      const i = y * size + x;
      const sx = (heights[y * size + ((x + 1) % size)]! - heights[y * size + ((x + size - 1) % size)]!) / dx;
      const sy = (heights[((y + 1) % size) * size + x]! - heights[((y + size - 1) % size) * size + x]!) / dy;
      const l = Math.hypot(sx, sy, 1);
      normal.set([byte(0.5 - sx / l / 2), byte(0.5 - sy / l / 2), byte(0.5 + 0.5 / l), 255], i * 4);
    }
  return { map: texture(colour, true, span, size), normalMap: texture(normal, false, span, size), roughnessMap: texture(rough, false, span, size) };
}

/* ---------- The materials' own patterns ---------- */
const made = new Map<string, Surface>();
const once = (key: string, make: () => Surface) => {
  let s = made.get(key);
  if (!s) made.set(key, (s = make()));
  return s;
};

export const surfaces = {
  /** US modular brick, 194 by 57 mm with 9.5 mm joints, in running bond. */
  brick: (tint = "#7d4a3a", joint = "#8d857a") =>
    once(`brick${tint}${joint}`, () => {
      const [grain, blot] = [noise(64, 3, 3), noise(8, 4, 5)];
      const [a, b] = [hex(tint), hex(joint)];
      return weave([1.6256, 1.6256], (i, u, v) => {
        const course = Math.floor(v * 24);
        const along = u * 8 + (course % 2) / 2;
        const [fx, fy] = [(along % 1) * 203.2, ((v * 24) % 1) * 67.73];
        const edge = Math.min(fx, 203.2 - fx, fy, 67.73 - fy) - 4.75 + (grain[i]! - 0.5) * 3;
        const n = hashed((Math.floor(along) % 8) + course * 8, 1);
        const face = smooth(-0.6, 2.4, edge);
        const c = scale(blend(a, n > 0.86 ? [0.27, 0.19, 0.18] : [0.62, 0.42, 0.32], n > 0.86 ? 0.55 : n * 0.42), 0.8 + 0.28 * grain[i]! + 0.16 * (blot[i]! - 0.5));
        return { h: face * 0.0075 + grain[i]! * 0.0011, c: blend(scale(b, 0.74 + 0.34 * grain[i]!), c, face), r: mix(0.96, 0.86 + 0.1 * grain[i]!, face), o: mix(0.62, 1, face) };
      });
    }),
  /** Standard 8 by 16 in concrete block, painted or bare. */
  block: (tint = "#9b9890") =>
    once(`block${tint}`, () => {
      const [grain, blot] = [noise(96, 2, 9), noise(6, 4, 12)];
      const a = hex(tint);
      return weave([1.6256, 1.6256], (i, u, v) => {
        const course = Math.floor(v * 8);
        const along = u * 4 + (course % 2) / 2;
        const edge = Math.min((along % 1) * 406.4, 406.4 - (along % 1) * 406.4, ((v * 8) % 1) * 203.2, 203.2 - ((v * 8) % 1) * 203.2) - 4.5;
        const face = smooth(-1, 2, edge);
        return { h: face * 0.004 + grain[i]! * 0.0016, c: scale(a, mix(0.8, 0.9 + 0.12 * grain[i]! + 0.08 * blot[i]!, face)), r: 0.93, o: mix(0.7, 1, face) };
      });
    }),
  /** Lap siding with 102 mm to the weather. */
  siding: (tint = "#c9c6bb") =>
    once(`siding${tint}`, () => {
      const [grain, blot] = [noise([4, 64], 3, 15), noise(5, 4, 17)];
      const a = hex(tint);
      return weave([2.44, 1.6256], (i, u, v) => {
        const f = (v * 16) % 1;
        const board = Math.floor(v * 16);
        const joint = Math.abs(((u + hashed(board, 4)) % 1) - 0.5) < 0.0009 ? 0.6 : 1;
        // Each board leans out to its butt edge, which shades the one below.
        return { h: (1 - f) * 0.011 + grain[i]! * 0.0003, c: scale(a, (0.93 + 0.07 * grain[i]! + 0.06 * (blot[i]! - 0.5)) * joint), r: 0.62 + 0.16 * grain[i]!, o: (f > 0.94 ? 0.42 : 1) * joint };
      });
    }),
  /** Laminated asphalt shingles, 143 mm exposed. */
  shingle: (tint = "#4b4a4c") =>
    once(`shingle${tint}`, () => {
      const [grit, blot] = [noise(170, 1, 21), noise(6, 4, 23)];
      const a = hex(tint);
      return weave([2.288, 2.288], (i, u, v) => {
        const course = Math.floor(v * 16);
        const f = (v * 16) % 1;
        const along = u * 12 + hashed(course, 2) * 3;
        const tab = Math.floor(along) % 12;
        const deep = hashed(tab + course * 16, 6) > 0.5 ? 1 : 0;
        const slot = Math.min(along % 1, 1 - (along % 1));
        const c = scale(a, 0.62 + 0.42 * hashed(tab + course * 16, 3) * 0.7 + 0.34 * grit[i]! + 0.14 * (blot[i]! - 0.5));
        return { h: (1 - f) * 0.004 + deep * 0.003 * smooth(0, 0.04, slot) + grit[i]! * 0.0007, c, r: 0.96, o: f > 0.93 ? 0.5 : 1 };
      });
    }),
  asphalt: (age = 0.5) =>
    once(`asphalt${age}`, () => {
      const [stone, blot, crack] = [cells(120, 27), noise(5, 5, 29), noise(7, 4, 31)];
      return weave(2.4, (i) => {
        const s = hashed(stone.id[i]!, 5);
        const top = 1 - smooth(0.12, 0.62, stone.near[i]!);
        const line = Math.abs(crack[i]! - 0.5) < 0.0035 && blot[i]! > 0.56 ? 1 : 0;
        const k = mix(0.12, 0.23, age) + top * (0.05 + 0.16 * s) * (0.5 + age) + (blot[i]! - 0.5) * 0.07;
        return { h: top * 0.0024 * (0.4 + s) - line * 0.004, c: scale([k * 1.02, k, k * 0.97], line ? 0.35 : 1), r: 0.9 - top * s * 0.16, o: line ? 0.4 : 0.8 + 0.2 * top };
      });
    }),
  concrete: (tint = "#a7a49c") =>
    once(`concrete${tint}`, () => {
      const [grain, blot, pit] = [noise(128, 2, 33), noise(4, 6, 35), cells(40, 37)];
      const a = hex(tint);
      return weave(3, (i) => {
        const hole = pit.near[i]! < 0.07 * hashed(pit.id[i]!, 8) ? 1 : 0;
        return { h: grain[i]! * 0.0007 + blot[i]! * 0.0016 - hole * 0.002, c: scale(a, 0.8 + 0.09 * grain[i]! + 0.26 * (blot[i]! - 0.4) - hole * 0.24), r: 0.88 + 0.08 * grain[i]!, o: hole ? 0.5 : 1 };
      });
    }),
  /** Granite: feldspar, quartz and mica grains of a few millimetres. */
  granite: (tint = "#9a9896", dark = 0.2, polish = 0.35) =>
    once(`granite${tint}${dark}${polish}`, () => {
      const [big, small, blot] = [cells(74, 39), cells(130, 41), noise(5, 4, 43)];
      const a = hex(tint);
      return weave(0.5, (i) => {
        const n = hashed(big.id[i]!, 2);
        const mica = hashed(small.id[i]!, 3) < dark ? 1 : 0;
        const c = mica ? scale(a, 0.2 + 0.18 * n) : n > 0.62 ? blend(a, [0.86, 0.85, 0.83], 0.45) : scale(a, 0.78 + 0.32 * n);
        return { h: (hashed(small.id[i]!, 7) * 0.00025 + blot[i]! * 0.0005) * (polish > 0.6 ? 1 : 0.1), c: scale(c, 0.94 + 0.12 * blot[i]!), r: mica ? polish * 0.8 : polish + 0.08 * n };
      });
    }),
  /** Weathered marble or limestone, streaked by rain and touched with lichen. */
  oldstone: (tint = "#b9b5a9") =>
    once(`oldstone${tint}`, () => {
      const [grain, streak, lichen, blot] = [noise(110, 2, 45), noise([26, 2], 4, 47), noise(14, 4, 49), noise(4, 5, 51)];
      const a = hex(tint);
      return weave(1.1, (i) => {
        const moss = smooth(0.66, 0.78, lichen[i]!);
        const c = scale(a, 0.78 + 0.1 * grain[i]! + 0.3 * (blot[i]! - 0.5) - 0.24 * smooth(0.55, 0.9, streak[i]!));
        return { h: grain[i]! * 0.0005 + moss * 0.0008, c: blend(c, [0.52, 0.5, 0.36], moss * 0.55), r: 0.88 + 0.08 * grain[i]! };
      });
    }),
  /** Glazed or porcelain floor tile, 203 mm with 5 mm joints. */
  tile: (tint = "#b8bcbb", joint = "#7c7f7d") =>
    once(`tile${tint}${joint}`, () => {
      const [blot, grain] = [noise(5, 4, 53), noise(100, 2, 55)];
      const [a, b] = [hex(tint), hex(joint)];
      return weave(1.6256, (i, u, v) => {
        const [fx, fy] = [((u * 8) % 1) * 203.2, ((v * 8) % 1) * 203.2];
        const edge = Math.min(fx, 203.2 - fx, fy, 203.2 - fy) - 2.5;
        const face = smooth(0, 2, edge);
        const n = hashed(Math.floor(u * 8) + 8 * Math.floor(v * 8), 9);
        return { h: face * 0.0018 + (n - 0.5) * 0.0002, c: blend(scale(b, 0.75 + 0.3 * grain[i]!), scale(a, 0.92 + 0.07 * n + 0.07 * (blot[i]! - 0.5)), face), r: mix(0.92, 0.2 + 0.16 * blot[i]!, face), o: mix(0.7, 1, face) };
      });
    }),
  wood: (tint = "#6b4a2f") =>
    once(`wood${tint}`, () => {
      const [ring, fine, blot] = [noise([2, 18], 3, 57), noise([6, 170], 2, 59), noise(3, 3, 61)];
      const a = hex(tint);
      return weave(1.2, (i, _u, v) => {
        const board = Math.floor(v * 8);
        const gap = Math.min((v * 8) % 1, 1 - ((v * 8) % 1)) < 0.012 ? 0.4 : 1;
        const grain = 0.5 + 0.5 * Math.sin((ring[i]! + hashed(board, 3)) * 34);
        return { h: fine[i]! * 0.00012 - (gap < 1 ? 0.0012 : 0), c: scale(a, (0.72 + 0.24 * grain + 0.2 * fine[i]! + 0.18 * (hashed(board, 5) - 0.5) + 0.1 * blot[i]!) * gap), r: 0.42 + 0.2 * fine[i]!, o: gap };
      });
    }),
  /** Furniture hardwood in one piece: long arches of grain along u, with open pores. */
  veneer: (tint = "#6b3f25") =>
    once(`veneer${tint}`, () => {
      const [bend, fine, pore, blot] = [noise([2, 5], 3, 77), noise([10, 200], 2, 79), noise([70, 250], 1, 81), noise(3, 3, 83)];
      const a = hex(tint);
      return weave(1.6, (i, _u, v) => {
        // Growth rings cut at a shallow slant: close together at the edges of a board, wide in its heart.
        const ring = 0.5 + 0.5 * Math.sin((bend[i]! * 5 + Math.cos(v * Math.PI * 2) * 2.2) * 9);
        const open = smooth(0.68, 0.84, pore[i]!);
        return { h: -open * 0.00004, c: scale(a, 0.78 + 0.2 * ring ** 2 + 0.16 * fine[i]! + 0.16 * (blot[i]! - 0.5) - 0.09 * open), r: 0.3 + 0.12 * fine[i]! };
      });
    }),
  /** Stainless sheet with a No. 4 finish: grit lines along u. */
  brushed: (tint = "#b9bcbd", rough = 0.3) =>
    once(`brushed${tint}${rough}`, () => {
      const [line, blot] = [noise([3, 256], 2, 63), noise(5, 4, 65)];
      const a = hex(tint);
      return weave(0.6, (i) => ({ h: line[i]! * 0.000012, c: scale(a, 0.9 + 0.1 * line[i]! + 0.05 * (blot[i]! - 0.5)), r: rough + 0.12 * (line[i]! - 0.5) + 0.1 * (blot[i]! - 0.3), m: 1 }));
    }),
  /** Hot-dip galvanizing, with its spangle. */
  galvanized: () =>
    once("galvanized", () => {
      const [spangle, blot] = [cells(26, 67), noise(6, 5, 69)];
      return weave(0.5, (i) => {
        const n = hashed(spangle.id[i]!, 4);
        return { h: n * 0.00001, c: scale([0.66, 0.68, 0.69], 0.82 + 0.2 * n + 0.14 * (blot[i]! - 0.5)), r: 0.38 + 0.22 * n + 0.14 * blot[i]!, m: 0.95 };
      });
    }),
  /** Machined steel with a film of old oil. */
  machined: (tint = "#a3a5a6") =>
    once(`machined${tint}`, () => {
      const [line, blot, stain] = [noise([200, 5], 1, 71), noise(7, 5, 73), noise(18, 4, 75)];
      const a = hex(tint);
      return weave(0.25, (i) => ({ h: line[i]! * 0.000008, c: blend(scale(a, 0.86 + 0.14 * blot[i]!), [0.3, 0.24, 0.17], smooth(0.7, 0.95, stain[i]!) * 0.5), r: 0.27 + 0.2 * blot[i]! + 0.1 * line[i]!, m: 0.96 }));
    }),
  /** Paint over metal or board: orange peel, a little dust, wear that shows as gloss. */
  paint: (tint: string, rough = 0.5, metal = 0) =>
    once(`paint${tint}${rough}${metal}`, () => {
      const [peel, blot, dust] = [noise(80, 2, 77), noise(4, 5, 79), noise(20, 4, 81)];
      const a = hex(tint);
      return weave(0.9, (i) => ({ h: peel[i]! * 0.00005, c: blend(scale(a, 0.93 + 0.1 * (blot[i]! - 0.3)), [0.42, 0.4, 0.36], 0.06 * smooth(0.55, 0.95, dust[i]!)), r: rough + 0.16 * (blot[i]! - 0.5) + 0.05 * peel[i]!, m: metal }));
    }),
  /** Sand-cast iron under machinery enamel. */
  cast: (tint: string) =>
    once(`cast${tint}`, () => {
      const [grain, blot, stain] = [noise(90, 3, 83), noise(5, 5, 85), noise(12, 5, 87)];
      const a = hex(tint);
      return weave(0.4, (i) => {
        const oil = smooth(0.62, 0.9, stain[i]!);
        return { h: grain[i]! * 0.0004 + blot[i]! * 0.0004, c: scale(blend(a, [0.12, 0.1, 0.08], oil * 0.35), 0.88 + 0.16 * grain[i]!), r: mix(0.56 + 0.1 * grain[i]!, 0.3, oil), m: 0.05 };
      });
    }),
  /** Castable refractory that has been through many heats. */
  refractory: () =>
    once("refractory", () => {
      const [grain, blot, line, stone] = [noise(60, 3, 89), noise(4, 5, 91), noise(6, 5, 93), cells(60, 95)];
      return weave(0.9, (i) => {
        const crack = Math.abs(line[i]! - 0.52) < 0.006 ? 1 : 0;
        const s = hashed(stone.id[i]!, 2);
        return { h: grain[i]! * 0.0014 + blot[i]! * 0.002 - crack * 0.004, c: scale(blend([0.74, 0.66, 0.54], [0.5, 0.42, 0.36], blot[i]!), (0.8 + 0.14 * s + 0.1 * grain[i]!) * (crack ? 0.35 : 1)), r: 0.97, o: crack ? 0.4 : 1 };
      });
    }),
  /** Mown turf seen from standing height: the blades themselves are geometry near the camera. */
  turf: () =>
    once("turf", () => {
      const [blade, clump, blot, dry] = [noise([200, 120], 1, 97), noise(48, 3, 99), noise(4, 5, 101), noise(9, 5, 103)];
      return weave(3.2, (i) => {
        const c = blend([0.2, 0.28, 0.1], [0.36, 0.45, 0.18], 0.55 * blade[i]! + 0.45 * clump[i]!);
        return { h: blade[i]! * 0.006 + clump[i]! * 0.012, c: scale(blend(c, [0.42, 0.38, 0.2], 0.42 * smooth(0.58, 0.9, dry[i]!)), 0.86 + 0.3 * (blot[i]! - 0.4)), r: 0.95, o: 0.55 + 0.45 * clump[i]! };
      });
    }),
  soil: () =>
    once("soil", () => {
      const [lump, grain, blot] = [cells(46, 105), noise(90, 3, 107), noise(6, 4, 109)];
      return weave(1.6, (i) => {
        const top = 1 - smooth(0.05, 0.7, lump.near[i]!);
        return { h: top * 0.02 * hashed(lump.id[i]!, 3) + grain[i]! * 0.004, c: scale([0.33, 0.24, 0.165], 0.55 + 0.35 * grain[i]! + 0.3 * top * hashed(lump.id[i]!, 6) + 0.2 * (blot[i]! - 0.5)), r: 0.98, o: 0.55 + 0.45 * top };
      });
    }),
  gravel: () =>
    once("gravel", () => {
      const [stone, grain] = [cells(64, 111), noise(120, 2, 113)];
      return weave(1.2, (i) => {
        const n = hashed(stone.id[i]!, 2);
        const top = smooth(0.02, 0.4, stone.next[i]! - stone.near[i]!);
        return { h: top * 0.007 * (0.5 + n), c: scale(blend([0.55, 0.53, 0.5], [0.4, 0.36, 0.32], hashed(stone.id[i]!, 5)), (0.45 + 0.55 * top) * (0.8 + 0.3 * n) * (0.92 + 0.12 * grain[i]!)), r: 0.92, o: 0.4 + 0.6 * top };
      });
    }),
  /** Seat-belt weave, for the lowering straps. */
  webbing: (tint = "#23382c") =>
    once(`webbing${tint}`, () => {
      const [blot] = [noise(6, 4, 115)];
      const a = hex(tint);
      return weave(0.048, (i, u, v) => {
        const [x, y] = [u * 16, v * 16];
        const over = (Math.floor(x) + Math.floor(y / 2)) % 2;
        const t = Math.sin(Math.PI * (x % 1)) * Math.sin(Math.PI * ((y / 2) % 1));
        return { h: (over ? 0.0003 : 0.00012) * t, c: scale(a, 0.62 + 0.5 * t + 0.1 * blot[i]!), r: 0.8, o: 0.5 + 0.5 * t };
      });
    }),
  /**
   * Four small landscapes in oils, one in each quarter: hills over a lake, a wheat field, birches
   * by a river, and evening on a ridge. Each dab of the brush is one colour and stands up a little.
   */
  paintings: () =>
    once("paintings", () => {
      const [cloud, wobble, bristle] = [noise([6, 14], 4, 121), noise(24, 3, 122), noise([256, 48], 1, 123)];
      const dab = cells(150, 124);
      const views: { sky: [RGB, RGB]; hills: RGB[]; ground: [RGB, RGB]; water: number; trees: number[]; leaf: RGB }[] = [
        { sky: [hex("#e3d6bd"), hex("#7f9fba")], hills: [hex("#93a7b5"), hex("#6f8a86"), hex("#4f6b4c")], ground: [hex("#5f7340"), hex("#3f5230")], water: 0.3, trees: [0.16, 0.24], leaf: hex("#2e4430") },
        { sky: [hex("#f0dfb8"), hex("#94b0c4")], hills: [hex("#a3b0a8"), hex("#7f9268"), hex("#6d8047")], ground: [hex("#c9a24e"), hex("#8f6d30")], water: 0, trees: [0.76, 0.86], leaf: hex("#4a5a2c") },
        { sky: [hex("#dcdccf"), hex("#a3b3ba")], hills: [hex("#a2abaa"), hex("#8a8f6e"), hex("#8a7a45")], ground: [hex("#7d7a45"), hex("#54512f")], water: 0.22, trees: [0.12, 0.2, 0.3, 0.88], leaf: hex("#b58a35") },
        { sky: [hex("#eda873"), hex("#5e6a8e")], hills: [hex("#8d7c91"), hex("#5f5a70"), hex("#3c4148")], ground: [hex("#4a4a3c"), hex("#2c3029")], water: 0.26, trees: [0.7], leaf: hex("#23282a") },
      ];
      return weave(1, (i, u, v) => {
        const which = (u < 0.5 ? 0 : 1) + (v < 0.5 ? 0 : 2);
        const w = views[which]!;
        const id = dab.id[i]!;
        // A dab takes the colour of the scene near its own middle.
        const [x, y] = [(u * 2) % 1 + (wobble[i]! - 0.5) * 0.03 + (hashed(id, 7) - 0.5) * 0.012, (v * 2) % 1 + (hashed(id, 8) - 0.5) * 0.014];
        const ridge = (k: number) => 0.62 - k * 0.09 + (0.075 - k * 0.012) * Math.sin(x * (4.1 + k * 1.7) + which * 2.3 + k * 1.9) + 0.022 * Math.sin(x * (13 + k * 5) + which + k * 4);
        const up = clamp01((y - 0.5) / 0.5);
        const sky = (at: number) => blend(blend(w.sky[0], w.sky[1], smooth(0, 0.85, at)), [0.96, 0.93, 0.87], smooth(0.52, 0.8, cloud[i]!) * 0.7 * smooth(0.05, 0.4, at));
        let c = sky(up);
        for (let k = 0; k < 3; k++) if (y < ridge(k)) c = blend(w.hills[k]!, w.sky[0], smooth(ridge(k) - 0.12, ridge(k) - 0.24, y) * (0.3 - k * 0.1));
        const shore = 0.36 + 0.02 * Math.sin(x * 9 + which);
        if (y < shore) c = blend(w.ground[1], w.ground[0], smooth(0, 0.36, y) * 0.8 + 0.3 * cloud[i]!);
        // Still water gives back the sky, darker, with the bank across it.
        if (w.water && y < shore - 0.02 && y > shore - 0.02 - w.water * smooth(0.02, 0.5, x + 0.1 * Math.sin(y * 30))) c = scale(blend(sky(clamp01((shore - y) * 3.2)), w.hills[2]!, 0.35 * smooth(0.13, 0, shore - y)), 0.86);
        w.trees.forEach((at, n) => {
          const [foot, tall] = [0.2 + 0.03 * n, 0.44 - 0.05 * n];
          if (y > foot && y < foot + tall * 0.6 && Math.abs(((u * 2) % 1) - at - 0.02 * (y - foot)) < 0.012 - 0.012 * (y - foot)) c = which === 2 ? [0.83, 0.81, 0.75] : scale(w.leaf, 0.6);
          const [dx, dy] = [(x - at) / (0.085 - 0.008 * n), (y - foot - tall * 0.66) / (tall * 0.42)];
          if (dx * dx + dy * dy < 0.75 + 0.5 * wobble[i]!) c = scale(w.leaf, 0.75 + 0.5 * clamp01(0.5 + 0.4 * dx + 0.4 * dy) + 0.25 * (hashed(id, 9 + n) - 0.5));
        });
        const paint = 0.93 + 0.14 * hashed(id, 3);
        return { h: 0.0002 * bristle[i]! + 0.00025 * hashed(id, 4), c: scale(c, paint), r: 0.42 + 0.12 * bristle[i]! };
      });
    }),
};
export type SurfaceName = keyof typeof surfaces;
