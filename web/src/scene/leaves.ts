/**
 * Foliage and bark for the species in scene/trees.ts. A leaf is drawn from its species' own outline
 * and set on a twig the way that species sets it (alternate, opposite, or in bundles of five), four
 * twigs to a sheet.
 */
import * as THREE from "three";
import { mulberry } from "../model/random";
import { cells, clamp01, hex, mix, noise, smooth, weave, type Surface, coarse } from "./surfaces";

type P = [number, number];
type Random = () => number;

/* ---------- Leaf outlines: base at 0,0, tip at 0,1, the right-hand edge from base to tip ---------- */
/** White oak (Quercus alba): seven to nine rounded lobes, deepest near the middle, widest past it. */
function oak(): P[] {
  const out: P[] = [[0.012, 0]];
  const lobes = 4;
  for (let i = 0; i <= 90; i++) {
    const y = 0.09 + (i / 90) * 0.91;
    const wide = 0.33 * Math.sin(Math.PI * Math.min(1, (y - 0.04) ** 1.25)) ** 0.8 + 0.02;
    const phase = ((y - 0.13) / 0.87) * lobes;
    const lobe = y < 0.13 ? 0.25 : Math.abs(Math.sin(Math.PI * phase)) ** 0.62;
    // The sinuses cut most of the way to the midrib, and the last lobe is the rounded tip.
    out.push([Math.max(0.018, wide * (0.3 + 0.7 * lobe)) * (y > 0.985 ? Math.sqrt((1 - y) / 0.015) : 1), y]);
  }
  return out;
}
/** Sugar maple (Acer saccharum): five palmate lobes with a few long teeth and U-shaped gaps. */
function maple(): P[] {
  return [[0.0, 0.0], [0.05, 0.02], [0.17, -0.03], [0.3, 0.0], [0.27, 0.07], [0.4, 0.11], [0.31, 0.17], [0.2, 0.21], [0.3, 0.29], [0.42, 0.31], [0.55, 0.42], [0.45, 0.43], [0.47, 0.53], [0.36, 0.5], [0.24, 0.45], [0.13, 0.42], [0.12, 0.52], [0.15, 0.64], [0.25, 0.7], [0.14, 0.73], [0.12, 0.83], [0.05, 0.86], [0, 1]];
}
/** American elm (Ulmus americana): an oval with double teeth, one side fuller at the base. */
function elm(): P[] {
  const out: P[] = [];
  for (let i = 0; i <= 72; i++) {
    const y = i / 72;
    const wide = 0.27 * Math.sin(Math.PI * y ** 0.86) ** 0.82 * (1 - 0.32 * y ** 5);
    const tooth = 1 + 0.075 * ((y * 15) % 1) + 0.03 * ((y * 45) % 1);
    out.push([wide * tooth, y]);
  }
  return out;
}
/** Weeping willow (Salix babylonica): a narrow lance tapering to a long point. */
const willow = (): P[] => Array.from({ length: 25 }, (_, i) => [0.062 * Math.sin(Math.PI * (i / 24) ** 0.72) ** 0.9, i / 24] as P);
/** Boxwood (Buxus sempervirens): a small blunt oval with a notch at its tip. */
const box = (): P[] => Array.from({ length: 25 }, (_, i) => [0.27 * Math.sin(Math.PI * (i / 24) ** 0.9) ** 0.7, (i / 24) * (i === 24 ? 0.965 : 1)] as P);

type Draw = CanvasRenderingContext2D;
interface Colours {
  /** Young to old, or green to turned: each leaf is somewhere between. */
  from: string;
  to: string;
  vein: string;
  twig: string;
}
const css = (c: number[], k = 1) => `rgb(${c.map((v) => Math.round(clamp01(v * k) * 255)).join(",")})`;
const between = (a: string, b: string, t: number) => hex(a).map((v, i) => mix(v, hex(b)[i]!, t));

/** One broad leaf, `size` pixels long, its base at x, y, pointing along `angle` (0 is up), seen `tilt` of the way edge on. */
function leaf(g: Draw, edge: P[], x: number, y: number, size: number, angle: number, tilt: number, c: Colours, random: Random, veins: number) {
  g.save();
  g.translate(x, y);
  g.rotate(angle);
  g.scale(size * (1 - tilt), -size);
  const colour = between(c.from, c.to, clamp01(random() * 1.1 - 0.05));
  const light = 0.82 + 0.3 * random();
  // The two halves fold along the midrib and take the light differently.
  for (const side of [1, -1]) {
    g.beginPath();
    g.moveTo(0, 0);
    for (const [px, py] of edge) g.lineTo(px * side * (1 + 0.04 * (random() - 0.5)), py);
    g.closePath();
    g.fillStyle = css(colour, light * (side > 0 ? 1.06 : 0.86));
    g.fill();
  }
  g.strokeStyle = c.vein;
  g.lineCap = "round";
  g.globalAlpha = 0.55;
  g.lineWidth = 0.014;
  g.beginPath();
  g.moveTo(0, -0.12);
  g.lineTo(0, 0.95);
  g.stroke();
  if (veins) {
    g.lineWidth = 0.0065;
    g.globalAlpha = 0.32;
    g.beginPath();
    for (let i = 1; i <= veins; i++) {
      const v = 0.08 + (0.78 * i) / (veins + 1);
      const w = edge.reduce((a, b) => (Math.abs(b[1] - v - 0.1) < Math.abs(a[1] - v - 0.1) ? b : a))[0] * 0.86;
      for (const side of [1, -1]) {
        g.moveTo(0, v);
        g.lineTo(side * w, v + 0.12);
      }
    }
    g.stroke();
  }
  g.restore();
}
function twig(g: Draw, path: P[], width: number, colour: string) {
  g.strokeStyle = colour;
  g.lineCap = "round";
  for (let i = 1; i < path.length; i++) {
    g.lineWidth = Math.max(1, width * (1 - (0.75 * i) / path.length));
    g.beginPath();
    g.moveTo(...path[i - 1]!);
    g.lineTo(...path[i]!);
    g.stroke();
  }
}
const CELL = 512;
/** A shoot from the bottom of its cell upward with a gentle bend. */
function shoot(random: Random, length: number, bend: number, steps = 14): { at: P; angle: number }[] {
  let [x, y, a] = [CELL / 2, CELL - 4, (random() - 0.5) * 0.3];
  const turn = ((random() - 0.5) * bend) / steps;
  return Array.from({ length: steps + 1 }, () => {
    const here = { at: [x, y] as P, angle: a };
    x += (Math.sin(a) * length) / steps;
    y -= (Math.cos(a) * length) / steps;
    a += turn + (random() - 0.5) * 0.07;
    return here;
  });
}

interface Foliage {
  colours: Colours;
  /** `kept` is the share of the leaves still on the twig. */
  draw(g: Draw, random: Random, c: Colours, kept: number): void;
}
/**
 * The first of December in the middle South: white oaks hold brown leaves into winter, sugar maples
 * keep their last orange ones, elms are bare, willows are the last to turn, and redcedars bronze.
 */
const december: Record<number, { kept: number; from?: string; to?: string }> = {
  0: { kept: 0.72, from: "#6b3a1c", to: "#a2703c" },
  1: { kept: 0.5, from: "#a04f1a", to: "#cf9440" },
  2: { kept: 0.05, from: "#7a6430", to: "#a08a48" },
  5: { kept: 1, from: "#45503a", to: "#7b6a48" },
  6: { kept: 0.75, from: "#8a8436", to: "#c0a84a" },
};
function broad(edge: () => P[], size: number, count: number, o: { opposite?: boolean; spread?: number; veins?: number; length?: number; bend?: number; droop?: number; side?: number }) {
  return (g: Draw, random: Random, c: Colours, kept: number) => {
    const outline = edge();
    const place = (stem: ReturnType<typeof shoot>, n: number, s: number, from: number) => {
      twig(g, stem.map((p) => p.at), 7 * s, c.twig);
      for (let i = 0; i < n; i++) {
        const t = from + ((1 - from) * i) / Math.max(1, n - 1);
        const p = stem[Math.round(t * (stem.length - 1))]!;
        const sides = o.opposite ? [1, -1] : [i % 2 ? 1 : -1];
        for (const side of i === n - 1 ? [0] : sides) {
          if (kept < 1 && random() > kept) continue;
          const angle = p.angle + side * (o.spread ?? 0.95) * (0.72 + 0.5 * random()) + (random() - 0.5) * 0.4;
          leaf(g, outline, ...p.at, size * s * (0.72 + 0.42 * random()) * (1 - 0.25 * t), angle, random() ** 1.6 * 0.6, c, random, o.veins ?? 0);
        }
      }
    };
    const main = shoot(random, o.length ?? 330, o.bend ?? 0.6);
    for (let i = 0; i < (o.side ?? 0); i++) {
      const p = main[2 + Math.floor(((main.length - 4) * i) / Math.max(1, o.side!))]!;
      const side = i % 2 ? 1 : -1;
      const a = p.angle + side * (0.55 + 0.3 * random());
      const reach = 190 * (1 - i / (o.side! + 2));
      const branch = Array.from({ length: 9 }, (_, k) => ({ at: [p.at[0] + Math.sin(a) * reach * (k / 8), p.at[1] - Math.cos(a) * reach * (k / 8)] as P, angle: a }));
      place(branch, Math.max(3, Math.round(count * 0.5)), 0.86, 0.25);
    }
    place(main, count, 1, 0.16);
  };
}
/** Needles along a line, `length` pixels each, leaving it at `lean` radians. */
function needles(g: Draw, random: Random, from: P, to: P, count: number, length: number, lean: number, c: Colours, width: number) {
  const a = Math.atan2(to[0] - from[0], from[1] - to[1]);
  for (let i = 0; i < count; i++) {
    const t = i / count;
    const [x, y] = [mix(from[0], to[0], t), mix(from[1], to[1], t)];
    const side = i % 2 ? 1 : -1;
    const b = a + side * lean * (0.35 + 0.85 * random());
    const l = length * (0.75 + 0.4 * random()) * (1 - 0.3 * t);
    g.strokeStyle = css(between(c.from, c.to, random()), 0.7 + 0.5 * random());
    g.lineWidth = width;
    g.beginPath();
    g.moveTo(x, y);
    g.quadraticCurveTo(x + Math.sin(b) * l * 0.5, y - Math.cos(b) * l * 0.5, x + Math.sin(b * 0.94) * l, y - Math.cos(b * 0.94) * l);
    g.stroke();
  }
}

/** In the order of `SPECIES` in web/works/src/wind.rs. */
export const foliage: Foliage[] = [
  { colours: { from: "#547334", to: "#86873a", vein: "#b7b880", twig: "#5b4a3a" }, draw: broad(oak, 66, 17, { spread: 1.0, veins: 5, length: 420, side: 8 }) },
  { colours: { from: "#a8541a", to: "#d98a2b", vein: "#f0d79a", twig: "#5e4a3a" }, draw: broad(maple, 56, 11, { opposite: true, spread: 1.15, veins: 0, length: 420, side: 7 }) },
  { colours: { from: "#5f7a33", to: "#a59a3c", vein: "#c9c58a", twig: "#54443a" }, draw: broad(elm, 50, 20, { spread: 1.05, veins: 9, length: 430, side: 9 }) },
  {
    colours: { from: "#2f4d34", to: "#557145", vein: "", twig: "#6b4a30" },
    // Shoots in one plane off a middle stem, needles all round each.
    draw: (g, random, c) => {
      const main = shoot(random, 440, 0.25, 12);
      const branch = (from: P, to: P, w: number) => {
        twig(g, [from, to], w, c.twig);
        needles(g, random, from, to, Math.round(Math.hypot(to[0] - from[0], to[1] - from[1]) / 1.9), 27, 0.95, c, 2.6);
      };
      for (let i = 1; i < 11; i++) {
        const p = main[i]!;
        for (const side of [1, -1]) {
          const a = p.angle + side * (0.92 + 0.16 * random());
          const l = 215 * (1 - i / 12.5) * (0.8 + 0.3 * random());
          branch(p.at, [p.at[0] + Math.sin(a) * l, p.at[1] - Math.cos(a) * l + l * 0.12], 4);
        }
      }
      for (let i = 1; i < main.length; i++) branch(main[i - 1]!.at, main[i]!.at, 6);
    },
  },
  {
    colours: { from: "#456b4b", to: "#7a9a68", vein: "", twig: "#6a5238" },
    // Bundles of five long, soft needles, thickest at the ends of the twigs.
    draw: (g, random, c) => {
      const tuft = (x: number, y: number, a: number, n: number, l: number) => {
        for (let k = 0; k < n; k++) {
          const out = a + (random() - 0.5) * 2.5;
          for (let i = 0; i < 5; i++) {
            const b = out + (i - 2) * 0.055;
            const reach = l * (0.8 + 0.3 * random());
            g.strokeStyle = css(between(c.from, c.to, random()), 0.74 + 0.5 * random());
            g.lineWidth = 1.9;
            g.beginPath();
            g.moveTo(x, y);
            g.quadraticCurveTo(x + Math.sin(b) * reach * 0.6, y - Math.cos(b) * reach * 0.6, x + Math.sin(b) * reach, y - Math.cos(b) * reach + reach * 0.13);
            g.stroke();
          }
        }
      };
      const main = shoot(random, 330, 0.5, 8);
      twig(g, main.map((p) => p.at), 8, c.twig);
      main.slice(2).forEach((p, i) => tuft(...p.at, p.angle, 9 + i, 108));
      for (const [i, side] of [[2, 1], [3, -1], [5, 1], [6, -1]] as const) {
        const p = main[i]!;
        const a = p.angle + side * (0.8 + 0.2 * random());
        const l = 150 - i * 12;
        const end: P = [p.at[0] + Math.sin(a) * l, p.at[1] - Math.cos(a) * l];
        twig(g, [p.at, end], 5, c.twig);
        for (const t of [0.4, 0.7, 1]) tuft(mix(p.at[0], end[0], t), mix(p.at[1], end[1], t), a, 9, 96);
      }
    },
  },
  {
    colours: { from: "#465f3c", to: "#7c8450", vein: "", twig: "#5a4030" },
    // Cord-like shoots clothed in scales, branching again and again.
    draw: (g, random, c) => {
      const cord = (x: number, y: number, a: number, l: number, depth: number) => {
        const end: P = [x + Math.sin(a) * l, y - Math.cos(a) * l];
        g.lineCap = "round";
        const steps = Math.ceil(l / 5);
        for (let i = 0; i < steps; i++) {
          const t = i / steps;
          g.strokeStyle = css(between(c.from, c.to, random()), 0.72 + 0.5 * random());
          g.lineWidth = (depth ? 9 : 6.5) * (1 - 0.4 * t);
          g.beginPath();
          g.moveTo(mix(x, end[0], t), mix(y, end[1], t));
          g.lineTo(mix(x, end[0], t + 0.9 / steps), mix(y, end[1], t + 0.9 / steps));
          g.stroke();
          if (depth && i % (depth > 1 ? 3 : 2) === 1) cord(mix(x, end[0], t), mix(y, end[1], t), a + (i % 4 < 2 ? 1 : -1) * (0.45 + 0.35 * random()), l * (depth > 1 ? 0.5 : 0.36) * (1.15 - t), depth - 1);
        }
      };
      cord(CELL / 2, CELL - 6, (random() - 0.5) * 0.2, 400, 2);
    },
  },
  {
    colours: { from: "#5f7431", to: "#93984a", vein: "#cfd19c", twig: "#8a7a3c" },
    // One long yellow shoot with narrow leaves lying close along it. The tree hangs it upside down.
    draw: (g, random, c) => {
      const outline = willow();
      for (const [x, l] of [[-70, 455], [10, 490], [78, 430]] as const) {
        const stem = shoot(random, l, 0.22, 26).map((p) => ({ at: [p.at[0] + x * (0.35 + 0.65 * (1 - p.at[1] / CELL)), p.at[1]] as P, angle: p.angle }));
        twig(g, stem.map((p) => p.at), 4, c.twig);
        stem.slice(1).forEach((p, i) => {
          for (const side of [i % 2 ? 1 : -1, ...(random() > 0.35 ? [i % 2 ? -1 : 1] : [])]) leaf(g, outline, ...p.at, 88 * (0.75 + 0.4 * random()), p.angle + side * (0.32 + 0.4 * random()), 0, c, random, 0);
        });
      }
    },
  },
  { colours: { from: "#3f602f", to: "#6f8a45", vein: "#93a566", twig: "#6b5a40" }, draw: broad(box, 66, 11, { opposite: true, spread: 0.95, length: 400, bend: 0.4, side: 6 }) },
];

/** A drawing surface, on a page or in a worker. */
function blank(size: number): Draw {
  const canvas = typeof document === "undefined" ? new OffscreenCanvas(size, size) : document.createElement("canvas");
  canvas.width = canvas.height = size;
  return canvas.getContext("2d", { willReadFrequently: true }) as Draw;
}
/** Four twigs of a species, two by two, in summer leaf or as they are in December. */
export function sheet(kind: number, late = false, seed = 5) {
  // Drawn as if each twig had CELL pixels, at half that when it is for a distance.
  const part = coarse() ? 0.5 : 1;
  const g = blank(CELL * 2 * part);
  g.scale(part, part);
  const { draw } = foliage[kind]!;
  const then = late ? december[kind] : undefined;
  const colours = { ...foliage[kind]!.colours, ...(then?.from ? { from: then.from, to: then.to! } : {}) };
  for (let i = 0; i < 4; i++) {
    g.save();
    g.beginPath();
    g.rect((i % 2) * CELL, Math.floor(i / 2) * CELL, CELL, CELL);
    g.clip();
    g.translate((i % 2) * CELL, Math.floor(i / 2) * CELL);
    draw(g, mulberry(seed * 31 + i * 7 + kind), colours, then?.kept ?? 1);
    g.restore();
  }
  return covering(g, CELL * 2 * part);
}
/** Leaves lying where they fell round a trunk, over a square `metres` wide. Broad-leaved trees only. */
export function litter(kind: 0 | 1 | 2, metres: number) {
  const size = coarse() ? 512 : 1024;
  const g = blank(size);
  const random = mulberry(kind + 400);
  const [outline, long] = ([[oak, 0.15], [maple, 0.12], [elm, 0.1]] as const)[kind];
  const edge = outline();
  const colours = { ...foliage[kind]!.colours, from: ["#5a3218", "#8c4a1c", "#6e5a2c"][kind]!, to: ["#96683a", "#c98d42", "#a3904e"][kind]! };
  for (let i = 0; i < 1500; i++) {
    // Thickest under the crown and thinning outward.
    const r = (size / 2) * 0.98 * random() ** 0.72;
    if (random() < (r / (size / 2)) ** 2) continue;
    const a = random() * Math.PI * 2;
    leaf(g, edge, size / 2 + r * Math.cos(a), size / 2 + r * Math.sin(a), ((long * size) / metres) * (0.8 + 0.5 * random()), random() * 6.3, random() * 0.5, colours, random, 0);
  }
  return covering(g, size);
}
/** The picture as a texture whose alpha keeps its coverage as it shrinks. */
function covering(g: Draw, size: number) {
  const first = g.getImageData(0, 0, size, size).data;
  // Spread leaf colour into the empty parts, so that filtering never drags in black.
  const mean = [0, 0, 0, 0];
  for (let i = 0; i < first.length; i += 4) if (first[i + 3]! > 128) for (let k = 0; k < 4; k++) mean[k]! += k < 3 ? first[i + k]! : 1;
  for (let i = 0; i < first.length; i += 4) {
    const a = first[i + 3]! / 255;
    for (let k = 0; k < 3; k++) first[i + k] = mix(mean[k]! / mean[3]!, first[i + k]!, a > 0.5 ? 1 : a);
  }
  const flipped = new Uint8Array(first.length);
  for (let y = 0; y < size; y++) flipped.set(first.subarray(y * size * 4, (y + 1) * size * 4), (size - 1 - y) * size * 4);
  /** How many texels have each alpha. */
  const tally = (d: Uint8Array) => {
    const n = new Uint32Array(256);
    for (let i = 3; i < d.length; i += 4) n[d[i]!]!++;
    return n;
  };
  const want = tally(flipped).subarray(128).reduce((a, b) => a + b, 0) / (size * size);
  const levels = [{ data: flipped, width: size, height: size }];
  let last = flipped;
  for (let s = size / 2; s >= 1; s /= 2) {
    const next = new Uint8Array(s * s * 4);
    for (let y = 0; y < s; y++)
      for (let x = 0; x < s; x++) {
        const o = (y * s + x) * 4;
        const at = [0, 1].flatMap((j) => [0, 1].map((i) => ((y * 2 + j) * s * 2 + x * 2 + i) * 4));
        const weight = at.reduce((sum, i) => sum + last[i + 3]! + 1, 0);
        for (let k = 0; k < 3; k++) next[o + k] = at.reduce((sum, i) => sum + last[i + k]! * (last[i + 3]! + 1), 0) / weight;
        next[o + 3] = at.reduce((sum, i) => sum + last[i + 3]!, 0) / 4;
      }
    last = next;
    // Scale the alpha until as much of the picture passes the test as at full size.
    const n = tally(next);
    let [least, passing] = [256, 0];
    while (least > 1 && passing < want * s * s) passing += n[--least]!;
    const k = Math.min(8, Math.max(0.5, 128 / least));
    const shown = next.slice();
    for (let i = 3; i < shown.length; i += 4) shown[i] = Math.min(255, shown[i]! * k);
    levels.push({ data: shown, width: s, height: s });
  }
  const t = new THREE.DataTexture(flipped, size, size, THREE.RGBAFormat);
  t.mipmaps = levels as unknown as THREE.DataTexture["mipmaps"];
  t.generateMipmaps = false;
  t.minFilter = THREE.LinearMipmapLinearFilter;
  t.magFilter = THREE.LinearFilter;
  t.anisotropy = 4;
  t.colorSpace = THREE.SRGBColorSpace;
  t.needsUpdate = true;
  return t;
}

/* ---------- Bark: u runs round the trunk and v up it, in metres ---------- */
const barks = new Map<number, Surface>();
export function bark(kind: number): Surface {
  const old = barks.get(kind);
  if (old) return old;
  const [ridge, fine, blot] = [noise([14, 3], 4, 201 + kind), noise([60, 22], 3, 211 + kind), noise(5, 4, 221 + kind)];
  const tall = kind === 3 || kind === 4 ? cells(13, 231 + kind) : undefined;
  const strip = kind === 5 ? noise([44, 2], 3, 241) : undefined;
  const looks: { deep: number; high: string; low: string; width: number }[] = [
    { deep: 0.012, high: "#9a9488", low: "#4c463e", width: 0.3 }, // white oak: pale, loose-edged plates
    { deep: 0.015, high: "#847d74", low: "#3f3932", width: 0.26 }, // sugar maple: long curling plates
    { deep: 0.02, high: "#857a6d", low: "#3a322b", width: 0.42 }, // elm: ridges that cross in diamonds
    { deep: 0.006, high: "#8a7262", low: "#463429", width: 0.5 }, // spruce: thin reddish scales
    { deep: 0.022, high: "#6d6359", low: "#2c241f", width: 0.5 }, // white pine: dark blocks
    { deep: 0.006, high: "#94735a", low: "#4a3022", width: 0.5 }, // redcedar: long shreds
    { deep: 0.024, high: "#867b6a", low: "#352c22", width: 0.4 }, // willow: deep criss-cross
    { deep: 0.003, high: "#a08e6e", low: "#6b5a40", width: 0.4 },
  ];
  const look = looks[kind]!;
  const [a, b] = [hex(look.low), hex(look.high)];
  const s = weave(
    [0.8, 1.6],
    (i, u, v) => {
      let up: number;
      if (tall) up = smooth(0.03, 0.4, tall.next[i]! - tall.near[i]!) * (0.75 + 0.25 * ridge[i]!);
      else if (strip) up = 0.25 + 0.75 * strip[i]!;
      else if (kind === 2 || kind === 6) {
        // Two families of leaning ridges make the diamonds.
        const w = (ridge[i]! - 0.5) * 2.4;
        const [p, q] = [Math.abs(Math.sin(Math.PI * (u * 6 + v * 3 + w))), Math.abs(Math.sin(Math.PI * (u * 6 - v * 3 + w)))];
        up = smooth(0.12, 0.8, Math.max(p * 0.9, 1 - q) * 0.55 + Math.min(p, q) * 0.7);
      } else up = smooth(look.width, look.width + 0.34, ridge[i]!);
      const top = clamp01(up * 0.82 + fine[i]! * 0.26 - 0.05);
      const c = a.map((x, k) => mix(x, b[k]!, top) * (0.84 + 0.22 * fine[i]! + 0.16 * (blot[i]! - 0.5))) as [number, number, number];
      return { h: look.deep * up + 0.0016 * fine[i]!, c, r: 0.95, o: 0.45 + 0.55 * top };
    },
  );
  barks.set(kind, s);
  return s;
}
