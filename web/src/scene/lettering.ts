/**
 * Inscriptions. The capitals are drawn here as strokes, so no font or canvas is needed: each
 * inscription is computed once into a colour and a relief map on a flat decal that lies 0.3 mm proud
 * of the stone. `letters` gives the same capitals as solid metal for ironwork.
 */
import { coarse } from "./surfaces";
import * as THREE from "three";
import { joined, mapped, shaded } from "./kit";

/* ---------- The capitals ---------- */
/** One piece of a stroke: from a to b, with a half-width at each end. Butt ends are cut square. */
interface Seg {
  ax: number;
  ay: number;
  bx: number;
  by: number;
  ra: number;
  rb: number;
  buttA: boolean;
  buttB: boolean;
}
const THICK = 0.068;
const THIN = 0.038;
const SERIF = 0.092;

class Pen {
  readonly segs: Seg[] = [];
  line(ax: number, ay: number, bx: number, by: number, ra: number, rb = ra, butt = true) {
    this.segs.push({ ax, ay, bx, by, ra, rb, buttA: butt, buttB: butt });
    return this;
  }
  /** A foot or head serif: a thin wedge across the end of a stroke. */
  serif(x: number, y: number, left = SERIF, right = SERIF) {
    const up = y > 0.5 ? -0.016 : 0.016;
    this.line(x - left - 0.03, y + up * 0.7, x, y + up, 0.008, 0.022, false);
    return this.line(x, y + up, x + right + 0.03, y + up * 0.7, 0.022, 0.008, false);
  }
  /** An upright stem with serifs. */
  stem(x: number, r = THICK, serifs = true) {
    this.line(x, 0, x, 1, r);
    if (serifs) this.serif(x, 0).serif(x, 1);
    return this;
  }
  /** A path whose width follows the slant of the line, as a flat brush gives it. */
  path(points: [number, number][], thick = THICK, thin = THIN * 0.8) {
    const width = (i: number) => {
      const a = points[Math.max(0, i - 1)]!;
      const b = points[Math.min(points.length - 1, i + 1)]!;
      const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      return thin + (thick - thin) * Math.abs((b[1] - a[1]) / l) ** 1.6;
    };
    for (let i = 1; i < points.length; i++) this.segs.push({ ax: points[i - 1]![0], ay: points[i - 1]![1], bx: points[i]![0], by: points[i]![1], ra: width(i - 1), rb: width(i), buttA: i === 1, buttB: i === points.length - 1 });
    return this;
  }
  /** Part of an ellipse, angles in degrees anticlockwise from +x. */
  arc(cx: number, cy: number, rx: number, ry: number, from: number, to: number, thick = THICK, thin = THIN * 0.8) {
    const n = Math.max(4, Math.ceil(Math.abs(to - from) / 11));
    return this.path(
      Array.from({ length: n + 1 }, (_, i) => {
        const a = ((from + ((to - from) * i) / n) * Math.PI) / 180;
        return [cx + rx * Math.cos(a), cy + ry * Math.sin(a)] as [number, number];
      }),
      thick,
      thin,
    );
  }
}

type Glyph = [advance: number, draw: (p: Pen) => void];
/** A bowl on a stem, from height `low` to `high`, reaching out to `reach`. */
const bowl = (p: Pen, x: number, low: number, high: number, reach: number) => {
  const ry = (high - low) / 2;
  const rx = Math.min(reach - x, ry * 1.1);
  p.line(x, high - THIN * 0.6, reach - rx, high - THIN * 0.6, THIN * 0.8, THIN * 0.8, false);
  p.line(x, low + (low > 0.05 ? 0 : THIN * 0.6), reach - rx, low + (low > 0.05 ? 0 : THIN * 0.6), THIN * 0.8, THIN * 0.8, false);
  p.arc(reach - rx, (low + high) / 2, rx, ry - (low > 0.05 ? THIN * 0.3 : THIN * 0.6), -90, 90);
};
const diagonal = (p: Pen, ax: number, ay: number, bx: number, by: number, r = THICK) => p.line(ax, ay, bx, by, r);

const glyphs: Record<string, Glyph> = {
  A: [0.86, (p) => (diagonal(p, 0.1, 0, 0.43, 1.02, THIN), diagonal(p, 0.43, 1.02, 0.76, 0), p.line(0.21, 0.32, 0.64, 0.32, THIN * 0.7), p.serif(0.1, 0).serif(0.76, 0))],
  B: [0.68, (p) => (p.stem(0.15, THICK, false), bowl(p, 0.15, 0.52, 1, 0.55), bowl(p, 0.15, 0, 0.52, 0.62), p.serif(0.15, 0, SERIF, 0).serif(0.15, 1, SERIF, 0))],
  C: [0.8, (p) => (p.arc(0.45, 0.5, 0.36, 0.47, 45, 315), p.line(0.71, 0.82, 0.73, 0.98, THIN * 0.5, THIN), p.line(0.71, 0.17, 0.74, 0.05, THIN * 0.5, THIN * 0.7))],
  D: [0.82, (p) => (p.stem(0.15, THICK, false), p.line(0.15, 0.975, 0.35, 0.975, THIN * 0.8, THIN * 0.8, false), p.line(0.15, 0.025, 0.35, 0.025, THIN * 0.8, THIN * 0.8, false), p.arc(0.35, 0.5, 0.39, 0.475, -90, 90), p.serif(0.15, 0, SERIF, 0).serif(0.15, 1, SERIF, 0))],
  E: [0.64, (p) => (p.stem(0.15, THICK, false), p.line(0.15, 0.965, 0.55, 0.965, THIN * 0.9), p.line(0.15, 0.51, 0.45, 0.51, THIN * 0.8), p.line(0.15, 0.035, 0.57, 0.035, THIN * 0.9), p.line(0.54, 0.98, 0.55, 0.8, THIN * 0.7, THIN * 0.25), p.line(0.56, 0.02, 0.58, 0.22, THIN * 0.7, THIN * 0.25), p.serif(0.15, 0, SERIF, 0).serif(0.15, 1, SERIF, 0))],
  F: [0.6, (p) => (p.stem(0.15, THICK, false), p.line(0.15, 0.965, 0.55, 0.965, THIN * 0.9), p.line(0.15, 0.5, 0.45, 0.5, THIN * 0.8), p.line(0.54, 0.98, 0.55, 0.8, THIN * 0.7, THIN * 0.25), p.serif(0.15, 0).serif(0.15, 1, SERIF, 0))],
  G: [0.86, (p) => (p.arc(0.45, 0.5, 0.36, 0.47, 45, 320), p.line(0.71, 0.82, 0.73, 0.98, THIN * 0.5, THIN), p.line(0.73, 0.14, 0.73, 0.46, THICK), p.serif(0.73, 0.47, SERIF, SERIF * 0.5))],
  H: [0.82, (p) => (p.stem(0.15), p.stem(0.67), p.line(0.15, 0.51, 0.67, 0.51, THIN * 0.8))],
  I: [0.32, (p) => void p.stem(0.16)],
  J: [0.44, (p) => (p.line(0.28, 1, 0.28, 0.1, THICK), p.arc(0.11, 0.1, 0.17, 0.19, 0, -110), p.serif(0.28, 1))],
  K: [0.74, (p) => (p.stem(0.15), diagonal(p, 0.66, 1, 0.18, 0.46, THIN), diagonal(p, 0.3, 0.6, 0.7, 0), p.serif(0.66, 1).serif(0.7, 0))],
  L: [0.62, (p) => (p.stem(0.15, THICK, false), p.line(0.15, 0.035, 0.57, 0.035, THIN * 0.9), p.line(0.56, 0.02, 0.58, 0.24, THIN * 0.7, THIN * 0.25), p.serif(0.15, 1).serif(0.15, 0, SERIF, 0))],
  M: [1.04, (p) => (diagonal(p, 0.17, 0, 0.21, 1, THIN), diagonal(p, 0.21, 1, 0.52, 0.04), diagonal(p, 0.52, 0.04, 0.83, 1, THIN), diagonal(p, 0.83, 1, 0.87, 0), p.serif(0.17, 0).serif(0.87, 0).serif(0.21, 1, SERIF, 0).serif(0.83, 1, 0, SERIF))],
  N: [0.84, (p) => (p.line(0.15, 0, 0.15, 1, THIN), diagonal(p, 0.15, 1, 0.69, 0), p.line(0.69, 0, 0.69, 1, THIN), p.serif(0.15, 0).serif(0.15, 1, SERIF, 0).serif(0.69, 1))],
  O: [0.92, (p) => void p.arc(0.46, 0.5, 0.37, 0.475, 90, 450)],
  P: [0.64, (p) => (p.stem(0.15, THICK, false), bowl(p, 0.15, 0.46, 1, 0.57), p.serif(0.15, 0).serif(0.15, 1, SERIF, 0))],
  Q: [0.92, (p) => (p.arc(0.46, 0.5, 0.37, 0.475, 90, 450), p.path([[0.48, 0.08], [0.66, -0.1], [0.9, -0.14]]))],
  R: [0.72, (p) => (p.stem(0.15, THICK, false), bowl(p, 0.15, 0.48, 1, 0.58), diagonal(p, 0.36, 0.48, 0.66, 0), p.serif(0.66, 0, SERIF * 0.6).serif(0.15, 0).serif(0.15, 1, SERIF, 0))],
  S: [0.62, (p) => (p.path([[0.51, 0.82], [0.47, 0.92], [0.38, 0.97], [0.28, 0.975], [0.18, 0.94], [0.11, 0.85], [0.1, 0.74], [0.14, 0.65], [0.24, 0.58], [0.38, 0.51], [0.49, 0.42], [0.53, 0.31], [0.52, 0.18], [0.44, 0.07], [0.32, 0.025], [0.2, 0.04], [0.11, 0.11], [0.08, 0.2]]), p.line(0.52, 0.99, 0.51, 0.8, THIN * 0.5), p.line(0.08, 0.01, 0.09, 0.22, THIN * 0.5))],
  T: [0.72, (p) => (p.stem(0.36, THICK, false), p.line(0.05, 0.965, 0.67, 0.965, THIN * 0.9), p.line(0.06, 0.98, 0.05, 0.79, THIN * 0.7, THIN * 0.2), p.line(0.66, 0.98, 0.67, 0.79, THIN * 0.7, THIN * 0.2), p.serif(0.36, 0))],
  U: [0.82, (p) => (p.line(0.15, 1, 0.15, 0.34, THICK), p.arc(0.42, 0.34, 0.27, 0.32, 180, 360), p.line(0.69, 0.34, 0.69, 1, THIN), p.serif(0.15, 1).serif(0.69, 1))],
  V: [0.82, (p) => (diagonal(p, 0.1, 1, 0.41, -0.02), diagonal(p, 0.41, -0.02, 0.72, 1, THIN), p.serif(0.1, 1).serif(0.72, 1))],
  W: [1.14, (p) => (diagonal(p, 0.08, 1, 0.33, -0.02), diagonal(p, 0.33, -0.02, 0.57, 0.98, THIN), diagonal(p, 0.57, 0.98, 0.8, -0.02), diagonal(p, 0.8, -0.02, 1.06, 1, THIN), p.serif(0.08, 1).serif(0.57, 0.98, 0.05, 0.05).serif(1.06, 1))],
  X: [0.78, (p) => (diagonal(p, 0.12, 1, 0.66, 0), diagonal(p, 0.64, 1, 0.14, 0, THIN), p.serif(0.12, 1).serif(0.64, 1).serif(0.14, 0).serif(0.66, 0))],
  Y: [0.76, (p) => (diagonal(p, 0.1, 1, 0.38, 0.47), diagonal(p, 0.66, 1, 0.38, 0.47, THIN), p.line(0.38, 0.49, 0.38, 0, THICK), p.serif(0.1, 1).serif(0.66, 1).serif(0.38, 0))],
  Z: [0.68, (p) => (p.line(0.09, 0.965, 0.6, 0.965, THIN * 0.9), diagonal(p, 0.58, 0.97, 0.11, 0.03), p.line(0.09, 0.035, 0.6, 0.035, THIN * 0.9))],
  "0": [0.62, (p) => void p.arc(0.31, 0.5, 0.21, 0.475, 90, 450, THICK * 0.85)],
  "1": [0.44, (p) => (p.line(0.25, 0, 0.25, 1, THICK * 0.9), p.line(0.25, 0.99, 0.08, 0.82, THIN * 0.9, THIN * 0.5), p.serif(0.25, 0))],
  "2": [0.6, (p) => (p.path([[0.09, 0.79], [0.15, 0.92], [0.28, 0.975], [0.42, 0.94], [0.5, 0.83], [0.5, 0.69], [0.42, 0.55], [0.26, 0.36], [0.08, 0.05]]), p.line(0.07, 0.04, 0.54, 0.04, THIN), p.line(0.53, 0.02, 0.55, 0.18, THIN * 0.6, THIN * 0.2))],
  "3": [0.58, (p) => (p.path([[0.1, 0.87], [0.19, 0.96], [0.31, 0.975], [0.43, 0.91], [0.47, 0.78], [0.41, 0.62], [0.24, 0.53], [0.4, 0.48], [0.5, 0.36], [0.51, 0.22], [0.43, 0.08], [0.29, 0.025], [0.15, 0.05], [0.07, 0.13]]))],
  "4": [0.64, (p) => (p.line(0.43, 0, 0.43, 1, THICK * 0.9), p.line(0.43, 0.99, 0.05, 0.3, THIN * 0.8), p.line(0.05, 0.31, 0.6, 0.31, THIN * 0.8), p.serif(0.43, 0, 0.06, 0.06))],
  "5": [0.58, (p) => (p.line(0.14, 0.96, 0.46, 0.96, THIN), p.line(0.15, 0.96, 0.11, 0.54, THIN), p.path([[0.11, 0.55], [0.24, 0.62], [0.38, 0.6], [0.48, 0.5], [0.52, 0.34], [0.47, 0.15], [0.36, 0.05], [0.22, 0.025], [0.08, 0.1]]))],
  "6": [0.62, (p) => (p.path([[0.48, 0.95], [0.32, 0.9], [0.18, 0.72], [0.11, 0.48], [0.11, 0.3]]), p.arc(0.32, 0.31, 0.21, 0.285, 90, 450, THICK * 0.85))],
  "7": [0.58, (p) => (p.line(0.07, 0.96, 0.54, 0.96, THIN), p.line(0.53, 0.97, 0.2, 0, THICK * 0.85), p.line(0.08, 0.98, 0.07, 0.82, THIN * 0.6, THIN * 0.2))],
  "8": [0.6, (p) => (p.arc(0.3, 0.75, 0.17, 0.225, 90, 450, THICK * 0.75), p.arc(0.3, 0.27, 0.21, 0.255, 90, 450, THICK * 0.8))],
  "9": [0.62, (p) => (p.arc(0.31, 0.69, 0.21, 0.285, 90, 450, THICK * 0.85), p.path([[0.52, 0.7], [0.52, 0.52], [0.45, 0.28], [0.31, 0.09], [0.14, 0.04]]))],
  "-": [0.44, (p) => void p.line(0.08, 0.42, 0.36, 0.42, THIN)],
  "–": [0.66, (p) => void p.line(0.07, 0.45, 0.59, 0.45, THIN * 0.75)],
  ".": [0.26, (p) => void p.line(0.13, 0.01, 0.13, 0.14, THICK * 0.9)],
  ",": [0.26, (p) => void p.line(0.15, 0.14, 0.09, -0.12, THICK * 0.9, THIN * 0.2)],
  "'": [0.22, (p) => void p.line(0.13, 1, 0.09, 0.76, THICK * 0.8, THIN * 0.2)],
  "&": [0.82, (p) => void p.path([[0.73, 0.04], [0.58, 0.14], [0.22, 0.68], [0.2, 0.82], [0.28, 0.96], [0.4, 0.96], [0.47, 0.84], [0.42, 0.72], [0.17, 0.48], [0.1, 0.26], [0.18, 0.08], [0.34, 0.025], [0.5, 0.09], [0.66, 0.42]])],
  " ": [0.34, () => {}],
};

const cache = new Map<string, Seg[]>();
function glyph(c: string): [number, Seg[]] {
  const g = glyphs[c];
  if (!g) throw Error(`no capital for ${c}`);
  let segs = cache.get(c);
  if (!segs) {
    const pen = new Pen();
    g[1](pen);
    cache.set(c, (segs = pen.segs));
  }
  return [g[0], segs];
}
/** A line of text as strokes, centred on x = 0, standing on y = 0, `size` tall and at most `wide`. */
function setLine(text: string, size: number, wide = Infinity, track = 0.09): Seg[] {
  const chars = [...text.toUpperCase()];
  const total = chars.reduce((s, c) => s + glyph(c)[0] + track, -track);
  const sx = Math.min(size, wide / total);
  const out: Seg[] = [];
  let x = (-total * sx) / 2;
  for (const c of chars) {
    const [advance, segs] = glyph(c);
    for (const s of segs) out.push({ ax: x + s.ax * sx, ay: s.ay * size, bx: x + s.bx * sx, by: s.by * size, ra: s.ra * sx, rb: s.rb * sx, buttA: s.buttA, buttB: s.buttB });
    x += (advance + track) * sx;
  }
  return out;
}

/** Solid capitals for ironwork: centred on x = 0, standing on y = 0, facing +z. */
export function letters(text: string, height: number, depth: number, wide = Infinity) {
  const parts = setLine(text, height, wide).map((s, k) => {
    const [dx, dy] = [s.bx - s.ax, s.by - s.ay];
    const l = Math.hypot(dx, dy) || 1;
    const [ux, uy] = [dx / l, dy / l];
    // Metal needs more body than a cut letter.
    const [ra, rb] = [s.ra * 0.95 + height * 0.012, s.rb * 0.95 + height * 0.012];
    // Round joints are covered by running each piece on a little.
    const [ea, eb] = [s.buttA ? 0 : ra * 0.6, s.buttB ? 0 : rb * 0.6];
    const shape = new THREE.Shape([
      new THREE.Vector2(s.ax - ux * ea + uy * ra, s.ay - uy * ea - ux * ra),
      new THREE.Vector2(s.bx + ux * eb + uy * rb, s.by + uy * eb - ux * rb),
      new THREE.Vector2(s.bx + ux * eb - uy * rb, s.by + uy * eb + ux * rb),
      new THREE.Vector2(s.ax - ux * ea - uy * ra, s.ay - uy * ea + ux * ra),
    ]);
    // Each piece has its own thickness by a hair, so overlapping faces never fight.
    const d = depth + (k % 7) * 0.00035;
    const g = new THREE.ExtrudeGeometry(shape, { depth: d, bevelEnabled: false, steps: 1 });
    g.translate(0, 0, -d / 2);
    return mapped(shaded(g, 0.4));
  });
  return joined(parts);
}

/* ---------- Ornament ---------- */
/** A curved stem with leaves, running from (x, y) outward in direction `side`. */
function sprig(p: Pen, x: number, y: number, side: number, length: number) {
  const at = (t: number): [number, number] => [x + side * length * t, y + length * 0.16 * Math.sin(t * Math.PI * 1.1)];
  const w = length * 0.008;
  for (let i = 0; i < 10; i++) p.line(...at(i / 10), ...at((i + 1) / 10), w * (1.3 - i / 12), w * (1.3 - (i + 1) / 12), false);
  for (let i = 1; i < 7; i++) {
    const [a, b] = at(i / 6.8);
    const up = i % 2 ? 1 : -1;
    // Leaves lie along the stem, pointing the way it grows.
    const [dx, dy] = [side * length * 0.14, up * length * 0.065];
    p.line(a, b, a + dx * 0.55, b + dy * 0.65, w * 0.5, length * 0.042, false);
    p.line(a + dx * 0.55, b + dy * 0.65, a + dx * 1.2, b + dy, length * 0.042, w * 0.15, false);
  }
}
function heart(p: Pen, x: number, y: number, size: number, r: number) {
  const at = (i: number): [number, number] => {
    const t = (i / 48) * Math.PI * 2;
    return [x + (size / 32) * 16 * Math.sin(t) ** 3, y + (size / 32) * (13 * Math.cos(t) - 5 * Math.cos(2 * t) - 2 * Math.cos(3 * t) - Math.cos(4 * t))];
  };
  for (let i = 0; i < 48; i++) p.line(...at(i), ...at(i + 1), r, r, false);
}
/** An open book, its pages `w` across and `h` high. */
function book(p: Pen, x: number, y: number, w: number, h: number) {
  const r = h * 0.022;
  for (const side of [-1, 1]) {
    const edge = (t: number, base: number): [number, number] => [x + side * t * w * 0.5, y + base + h * 0.09 * Math.sin(t * Math.PI) - h * 0.04 * t];
    for (let i = 0; i < 10; i++) {
      p.line(...edge(i / 10, h * 0.45), ...edge((i + 1) / 10, h * 0.45), r, r, false);
      p.line(...edge(i / 10, -h * 0.45), ...edge((i + 1) / 10, -h * 0.45), r, r, false);
      p.line(...edge(i / 10, -h * 0.52), ...edge((i + 1) / 10, -h * 0.52), r * 0.7, r * 0.7, false);
    }
    p.line(...edge(1, h * 0.45), ...edge(1, -h * 0.45), r, r, false);
  }
  p.line(x, y + h * 0.45, x, y - h * 0.52, r, r, false);
}
function rule(p: Pen, x: number, y: number, half: number, r: number) {
  p.line(x - half, y, x, y, r * 0.15, r, false).line(x, y, x + half, y, r, r * 0.15, false);
}

/* ---------- The shared inscriptions ---------- */
interface Layout {
  w: number;
  h: number;
  /** Lines as [text, capital height, baseline from the middle, widest share of w]. */
  lines: [string, number, number, number?][];
  art?: (p: Pen) => void;
  /** Lines and art set left and right of the middle, for two people. */
  pair?: { x: number; lines: [string, number, number][] }[];
}
const family = (name: string, a: string, b: string, line: string): Layout => ({
  w: 0.66,
  h: 0.42,
  lines: [[name, 0.086, 0.055], [a, 0.033, -0.035], [b, 0.033, -0.095], [line, 0.024, -0.175]],
  art: (p) => (sprig(p, 0.01, 0.17, 1, 0.21), sprig(p, -0.01, 0.17, -1, 0.21), rule(p, 0, 0.028, 0.22, 0.0028)),
});
const single = (name: string, given: string, dates: string): Layout => ({
  w: 0.56,
  h: 0.26,
  lines: [[name, 0.064, 0.035], [given, 0.034, -0.03], [dates, 0.03, -0.09]],
  art: (p) => rule(p, 0, 0.018, 0.17, 0.0024),
});

const layouts = {
  halvorsen: family("HALVORSEN", "ARTHUR J.  1931 – 2014", "RUTH M.  1934 – 2019", "BELOVED PARENTS"),
  pemberton: family("PEMBERTON", "WILLIAM T.  1922 – 1996", "EDITH A.  1925 – 2007", "TOGETHER AGAIN"),
  okonski: family("OKONSKI", "JOSEPH  1940 – 2011", "HELEN  1943 – 2020", "FOREVER IN OUR HEARTS"),
  lindqvist: family("LINDQVIST", "CARL E.  1918 – 1989", "ANNA S.  1921 – 2004", "AT REST"),
  marlowe: {
    w: 1.08,
    h: 0.5,
    lines: [["MARLOWE", 0.098, 0.105]],
    art: (p) => (heart(p, 0, -0.06, 0.12, 0.003), rule(p, 0, 0.075, 0.3, 0.003), sprig(p, 0.09, -0.19, 1, 0.3), sprig(p, -0.09, -0.19, -1, 0.3)),
    pair: [
      { x: -0.29, lines: [["ROBERT L.", 0.038, 0], ["1938 – 2016", 0.033, -0.066]] },
      { x: 0.29, lines: [["DOROTHY K.", 0.038, 0], ["1941 –", 0.033, -0.066]] },
    ],
  },
  ashgrove: {
    w: 1.08,
    h: 0.5,
    lines: [["ASHGROVE", 0.098, 0.105], ["MARRIED JUNE 4, 1958", 0.024, -0.215]],
    art: (p) => (book(p, 0, -0.06, 0.2, 0.15), rule(p, 0, 0.075, 0.3, 0.003)),
    pair: [
      { x: -0.3, lines: [["FRANK D.", 0.038, -0.01], ["1933 – 2009", 0.033, -0.076]] },
      { x: 0.3, lines: [["MARY E.", 0.038, -0.01], ["1936 – 2018", 0.033, -0.076]] },
    ],
  },
  whitcombe: single("WHITCOMBE", "THOMAS REED", "1947 – 2021"),
  ferris: single("FERRIS", "MARGARET ANN", "1952 – 2017"),
  dunmore: single("DUNMORE", "SAMUEL P.", "1929 – 1998"),
  brannock: single("BRANNOCK", "LOUISE MAY", "1916 – 2003"),
  old1: { w: 0.44, h: 0.42, lines: [["IN MEMORY OF", 0.027, 0.13], ["ELIAS", 0.05, 0.055], ["THORNBURY", 0.048, -0.01], ["BORN 1821", 0.028, -0.085], ["DIED 1889", 0.028, -0.13], ["AT PEACE", 0.022, -0.19]], art: (p) => rule(p, 0, 0.112, 0.12, 0.002) },
  old2: { w: 0.44, h: 0.42, lines: [["SARAH", 0.052, 0.09], ["WIFE OF", 0.022, 0.048], ["J. COLBY", 0.04, -0.012], ["1834 – 1871", 0.03, -0.08], ["SHE SLEEPS", 0.024, -0.145], ["IN HOPE", 0.024, -0.182]], art: (p) => (sprig(p, 0.005, 0.165, 1, 0.14), sprig(p, -0.005, 0.165, -1, 0.14)) },
  service: {
    w: 0.29,
    h: 0.42,
    lines: [["JAMES R", 0.028, 0.055], ["KEARNEY", 0.031, 0.01], ["SGT", 0.022, -0.033], ["US ARMY", 0.022, -0.069], ["KOREA", 0.022, -0.105], ["1930 – 2012", 0.022, -0.155]],
    art: emblem,
  },
  service2: {
    w: 0.29,
    h: 0.42,
    lines: [["ELLEN M", 0.028, 0.055], ["VOSS", 0.031, 0.01], ["LT", 0.022, -0.033], ["US NAVY", 0.022, -0.069], ["VIETNAM", 0.022, -0.105], ["1946 – 2020", 0.022, -0.155]],
    art: emblem,
  },
  obelisk: { w: 0.62, h: 0.56, lines: [["WETHERBY", 0.074, 0.105], ["NATHANIEL  1842 – 1911", 0.028, 0.02], ["CONSTANCE  1848 – 1924", 0.028, -0.04], ["THEIR CHILDREN", 0.026, -0.14], ["RISE UP AND CALL THEM BLESSED", 0.019, -0.19]], art: (p) => (rule(p, 0, 0.085, 0.2, 0.003), sprig(p, 0.005, 0.215, 1, 0.18), sprig(p, -0.005, 0.215, -1, 0.18)) },
  celtic: { w: 0.44, h: 0.22, lines: [["GALLAGHER", 0.055, 0.015], ["1926 – 2008", 0.032, -0.06]] },
  crossbase: { w: 0.56, h: 0.13, lines: [["STRAND", 0.062, -0.028]] },
  family_name: { w: 1.5, h: 0.22, lines: [["HALVORSEN", 0.15, -0.075]] },
  niche1: { w: 0.34, h: 0.2, lines: [["E. SOLBERG", 0.038, 0.014], ["1944 – 2022", 0.03, -0.046]] },
  niche2: { w: 0.34, h: 0.2, lines: [["R. ABERNATHY", 0.036, 0.014], ["1950 – 2019", 0.03, -0.046]] },
  niche3: { w: 0.34, h: 0.2, lines: [["THE KOVACS", 0.038, 0.014], ["FAMILY", 0.03, -0.046]] },
} satisfies Record<string, Layout>;

/** The device at the head of a government marker: a laurel, two branches crossed at the foot. */
function emblem(p: Pen) {
  const r = 0.034;
  for (const side of [-1, 1]) {
    const at = (t: number): [number, number] => [side * r * Math.sin(t), 0.142 - r * Math.cos(t)];
    const [first, end] = [-0.18, 2.75];
    for (let i = 0; i < 14; i++) p.line(...at(first + ((end - first) * i) / 14), ...at(first + ((end - first) * (i + 1)) / 14), 0.0011, 0.0011, false);
    // Leaves in pairs, outside and inside, pointing the way the branch grows.
    for (let i = 0; i < 8; i++)
      for (const out of [-1, 1]) {
        const t = 0.32 + i * 0.32;
        const [x, y] = at(t);
        const way = t - out * 0.55;
        const [dx, dy] = [side * Math.cos(way) * 0.0125, Math.sin(way) * 0.0125];
        p.line(x, y, x + dx * 0.45, y + dy * 0.45, 0.0006, 0.0021, false).line(x + dx * 0.45, y + dy * 0.45, x + dx, y + dy, 0.0021, 0.0003, false);
      }
  }
}

export type InscriptionName = keyof typeof layouts;
/** How the cut reads: dark-filled, frosted pale on black stone, worn by weather, or raised bronze. */
export type CutStyle = "dark" | "frost" | "worn" | "bronze";
const styles: Record<CutStyle, { colour: [number, number, number]; cover: number; rough: number; metal: number; depth: number; bold: number }> = {
  dark: { colour: [20, 18, 19], cover: 0.97, rough: 0.8, metal: 0, depth: 0.45, bold: 0.0011 },
  frost: { colour: [196, 198, 200], cover: 0.95, rough: 0.85, metal: 0, depth: 0.55, bold: 0.0003 },
  worn: { colour: [72, 68, 58], cover: 0.8, rough: 0.95, metal: 0, depth: 0.8, bold: 0.0008 },
  bronze: { colour: [196, 154, 94], cover: 1, rough: 0.34, metal: 0.85, depth: -0.7, bold: 0.0004 },
};

export interface Inscription {
  w: number;
  h: number;
  /** A plane w by h facing +z. */
  geometry(): THREE.BufferGeometry;
  material: THREE.MeshStandardMaterial;
}
const made = new Map<string, Inscription>();

export function inscription(name: InscriptionName, style: CutStyle): Inscription {
  const key = `${name}:${style}`;
  const old = made.get(key);
  if (old) return old;
  const layout: Layout = layouts[name];
  const segs: Seg[] = [];
  const shift = (list: Seg[], x: number, y: number) => segs.push(...list.map((s) => ({ ...s, ax: s.ax + x, bx: s.bx + x, ay: s.ay + y, by: s.by + y })));
  for (const [text, size, y, share] of layout.lines) shift(setLine(text, size, layout.w * (share ?? 0.94)), 0, y);
  for (const side of layout.pair ?? []) for (const [text, size, y] of side.lines) shift(setLine(text, size, layout.w * 0.38), side.x, y);
  if (layout.art) {
    const pen = new Pen();
    layout.art(pen);
    segs.push(...pen.segs);
  }
  const look = styles[style];
  // About 0.7 mm to a texel, or 3 mm from a distance, in sizes the card can make mipmaps of.
  const size = (m: number) => Math.min(2048, 2 ** Math.ceil(Math.log2(m * (coarse() ? 300 : 1300))));
  const [W, H] = [size(layout.w), size(layout.h)];
  const [px, py] = [layout.w / W, layout.h / H];
  const inside = new Float32Array(W * H).fill(-1);
  const height = new Float32Array(W * H);
  for (const s of segs) {
    const [dx, dy] = [s.bx - s.ax, s.by - s.ay];
    const l = Math.hypot(dx, dy) || 1e-9;
    const [ux, uy] = [dx / l, dy / l];
    const r = Math.max(s.ra, s.rb) + look.bold + px * 2;
    const x0 = Math.max(0, Math.floor((Math.min(s.ax, s.bx) - r + layout.w / 2) / px));
    const x1 = Math.min(W - 1, Math.ceil((Math.max(s.ax, s.bx) + r + layout.w / 2) / px));
    const y0 = Math.max(0, Math.floor((Math.min(s.ay, s.by) - r + layout.h / 2) / py));
    const y1 = Math.min(H - 1, Math.ceil((Math.max(s.ay, s.by) + r + layout.h / 2) / py));
    for (let j = y0; j <= y1; j++)
      for (let i = x0; i <= x1; i++) {
        const [x, y] = [(i + 0.5) * px - layout.w / 2 - s.ax, (j + 0.5) * py - layout.h / 2 - s.ay];
        const along = x * ux + y * uy;
        const t = Math.min(l, Math.max(0, along));
        const half = s.ra + ((s.rb - s.ra) * t) / l + look.bold;
        let d = half - Math.hypot(x - ux * t, y - uy * t);
        if (s.buttA && along < 0) d = Math.min(half - Math.abs(y * ux - x * uy), along);
        else if (s.buttB && along > l) d = Math.min(half - Math.abs(y * ux - x * uy), l - along);
        const k = j * W + i;
        if (d > inside[k]!) inside[k] = d;
        // A V cut is as deep as it is far from the nearer edge.
        if (d > 0) height[k] = (look.depth > 0 ? Math.min : Math.max)(height[k]!, -d * look.depth);
      }
  }
  const colour = new Uint8Array(W * H * 4);
  const normal = new Uint8Array(W * H * 4);
  const rough = new Uint8Array(W * H * 4);
  for (let j = 0; j < H; j++)
    for (let i = 0; i < W; i++) {
      const k = j * W + i;
      const sx = (height[j * W + Math.min(W - 1, i + 1)]! - height[j * W + Math.max(0, i - 1)]!) / (2 * px);
      const sy = (height[Math.min(H - 1, j + 1) * W + i]! - height[Math.max(0, j - 1) * W + i]!) / (2 * py);
      const l = Math.hypot(sx, sy, 1);
      normal.set([127.5 - (127.5 * sx) / l, 127.5 - (127.5 * sy) / l, 127.5 + 127.5 / l, 255], k * 4);
      // The wall that faces down the stone stays in its own shade, the other catches the sky.
      const shade = 1 + 0.28 * Math.max(-1, Math.min(1, style === "bronze" ? 0 : sy));
      const cover = Math.max(0, Math.min(1, 0.5 + inside[k]! / px)) * look.cover;
      colour.set([Math.min(255, look.colour[0] * shade), Math.min(255, look.colour[1] * shade), Math.min(255, look.colour[2] * shade), cover * 255], k * 4);
      rough.set([255, look.rough * 255, look.metal * 255, 255], k * 4);
    }
  const texture = (data: Uint8Array, srgb: boolean) => {
    const t = new THREE.DataTexture(data, W, H, THREE.RGBAFormat);
    t.magFilter = THREE.LinearFilter;
    t.minFilter = THREE.LinearMipmapLinearFilter;
    t.generateMipmaps = true;
    t.anisotropy = 8;
    t.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
    t.needsUpdate = true;
    return t;
  };
  const orm = texture(rough, false);
  const material = new THREE.MeshStandardMaterial({ map: texture(colour, true), normalMap: texture(normal, false), roughnessMap: orm, metalnessMap: orm, roughness: 1, metalness: 1, transparent: true, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 });
  material.name = key;
  const out: Inscription = { w: layout.w, h: layout.h, geometry: () => new THREE.PlaneGeometry(layout.w, layout.h).toNonIndexed(), material };
  made.set(key, out);
  return out;
}
