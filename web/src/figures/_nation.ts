/** Draws the national twin: weather under the state lines, and a light for every census tract, colored by what happened to it. */
import { FAR, kilometer, MOVED, OUT, project, unproject } from "../model/twin";

type RGB = readonly [number, number, number];
/** Shared with the legend, so a color means the same thing on the map and beside it. */
export const COLORS = {
  same: [240, 186, 108],
  placed: [72, 226, 206],
  full: [176, 140, 255],
  out: [255, 72, 92],
  far: [104, 118, 148],
} as const satisfies Record<string, RGB>;
export const css = (c: RGB) => `rgb(${c.join(" ")})`;

export type Field = { kind: "cold" | "snow"; values: ArrayLike<number> };
export type Mark = { lon: number; lat: number; km?: number; label?: string; faint?: boolean };
/** Share of a displaced tract that found room, 0 to 255. Without a plan every displaced tract counts as placed. */
type Share = Uint8Array | undefined;
/** A field's weather sheet, and the grid it was worked out on (`near` is replaced on every resize). */
type Sheet = { f: Field; near: object; image: ImageData; freeze?: Path2D };

/** Runs stepped work to its end at once. */
function finish<T>(work: Iterator<unknown, T>): T {
  for (;;) {
    const step = work.next();
    if (step.done) return step.value;
  }
}

/** Pixels across for one unit of the map, with the outline's box. */
interface Frame {
  scale: number;
  left: number;
  top: number;
}
const NONE = -128;

export class Nation {
  readonly #outline: number[][];
  readonly #x: Float32Array;
  readonly #y: Float32Array;
  readonly #stations: Record<string, [Float32Array, Float32Array]> = {};
  readonly #box: [x0: number, y0: number, x1: number, y1: number];
  readonly #dots = document.createElement("canvas");
  readonly #bloom = document.createElement("canvas");
  readonly #ground = document.createElement("canvas");
  readonly #sky = document.createElement("canvas");
  #image!: ImageData;
  #pixels!: Uint32Array;
  /** Pixels some tract touches, and each tract's four of them by number. */
  #touched!: Int32Array;
  #slots!: Int32Array;
  #near: Record<string, { at: Int32Array; station: Int32Array; weight: Float32Array }> = {};
  #land!: Uint8Array;
  #sum!: Float32Array;
  #w = 0;
  #h = 0;
  /** Pixels per CSS pixel. */
  #ratio = 1;
  #frame!: Frame;
  #cols = 0;
  #rows = 0;
  #state?: Uint8Array;
  #share: Share;
  #before?: Uint8Array;
  #wave?: { x: number; y: number; reach: number; from: number };
  #field?: Field;
  marks: Mark[] = [];

  constructor(o: { outline: number[][]; lat: ArrayLike<number>; lon: ArrayLike<number>; fine: number; grid: number; stations: Record<string, [ArrayLike<number>, ArrayLike<number>]> }) {
    this.#outline = o.outline;
    const place = (lat: ArrayLike<number>, lon: ArrayLike<number>, per: number): [Float32Array, Float32Array] => {
      const [x, y] = [new Float32Array(lat.length), new Float32Array(lat.length)];
      for (let i = 0; i < lat.length; i++) [x[i], y[i]] = project(lon[i]! / per, lat[i]! / per);
      return [x, y];
    };
    [this.#x, this.#y] = place(o.lat, o.lon, o.fine);
    for (const [kind, [lat, lon]] of Object.entries(o.stations)) this.#stations[kind] = place(lat, lon, o.grid);
    const box: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const ring of o.outline)
      for (let i = 0; i < ring.length; i += 2) {
        const [x, y] = [ring[i]! / 1e4, ring[i + 1]! / 1e4];
        box[0] = Math.min(box[0], x);
        box[1] = Math.min(box[1], y);
        box[2] = Math.max(box[2], x);
        box[3] = Math.max(box[3], y);
      }
    this.#box = box;
  }

  /** Height over width of the country as drawn. */
  get aspect() {
    const [x0, y0, x1, y1] = this.#box;
    return (y1 - y0) / (x1 - x0);
  }

  /** Fits the country in `width` by `height` CSS pixels, inside `pad` pixels, or at a place given as [left, top, width]. */
  resize(width: number, height: number, ratio: number, pad = 10, at?: [left: number, top: number, wide: number]) {
    const run = this.resizing(width, height, ratio, pad, at);
    while (!run.next().done);
  }

  /** `resize` in steps, pausing after each so that a page can spread them over frames (`spread`): on a phone slowed
   *  four times they take 175 ms together. Placing the tracts, the first of four parts, took 84 ms of that in one
   *  piece, so it pauses after every few thousand tracts. Nothing may paint before the last step has run. */
  *resizing(width: number, height: number, ratio: number, pad = 10, at?: [left: number, top: number, wide: number]) {
    const [x0, y0, x1, y1] = this.#box;
    const [w, h] = [Math.round(width * ratio), Math.round(height * ratio)];
    this.#ratio = ratio;
    const wide = at ? at[2] * ratio : Math.min(w - 2 * pad * ratio, (h - 2 * pad * ratio) / this.aspect);
    const scale = wide / (x1 - x0);
    this.#frame = {
      scale,
      left: (at ? at[0] * ratio : (w - wide) / 2) - x0 * scale,
      top: (at ? at[1] * ratio : (h - (y1 - y0) * scale) / 2) - y0 * scale,
    };
    [this.#w, this.#h] = [w, h];
    for (const c of [this.#dots, this.#ground]) [c.width, c.height] = [w, h];
    [this.#bloom.width, this.#bloom.height] = [Math.ceil(w / 8), Math.ceil(h / 8)];

    /* Tracts to pixels. A light is one pixel on a small map and a six-pixel disc on a close-up. */
    const size = Math.max(1, Math.min(6, Math.round(wide / 780)));
    const number = new Int32Array(w * h).fill(-1);
    const touched: number[] = [];
    const per = size * size;
    const slots = (this.#slots = new Int32Array(this.#x.length * per).fill(-1));
    const [xs, ys, { left, top }] = [this.#x, this.#y, this.#frame];
    for (let i = 0; i < xs.length; i++) {
      if ((i & 0xfff) === 0xfff) yield;
      const px = Math.round(left + xs[i]! * scale);
      const py = Math.round(top + ys[i]! * scale);
      for (let k = 0; k < per; k++) {
        const x = px + (k % size);
        const y = py + Math.floor(k / size);
        if (size > 3 && ((k % size) - (size - 1) / 2) ** 2 + (Math.floor(k / size) - (size - 1) / 2) ** 2 > (size / 2) ** 2) continue;
        if (x < 0 || y < 0 || x >= w || y >= h) continue;
        const p = y * w + x;
        if (number[p]! < 0) {
          number[p] = touched.length;
          touched.push(p);
        }
        slots[i * per + k] = number[p]!;
      }
    }
    this.#touched = Int32Array.from(touched);
    this.#sum = new Float32Array(touched.length * 4);
    this.#image = new ImageData(w, h);
    this.#pixels = new Uint32Array(this.#image.data.buffer);
    yield;

    /* The ground: land a shade above the page, and the state lines. */
    const g = this.#ground.getContext("2d")!;
    this.#path(g, 1);
    g.fillStyle = "rgb(19 26 40)";
    g.fill();
    g.strokeStyle = "rgb(150 172 214 / .26)";
    g.lineWidth = Math.max(1, ratio * 0.8);
    g.lineJoin = "round";
    g.stroke();
    yield;

    /* The weather is worked out on a coarser grid, over land only. */
    const STEP = Math.max(3, Math.round(wide / 330));
    [this.#cols, this.#rows] = [Math.ceil(w / STEP), Math.ceil(h / STEP)];
    [this.#sky.width, this.#sky.height] = [this.#cols, this.#rows];
    const s = this.#sky.getContext("2d", { willReadFrequently: true })!;
    this.#path(s, 1 / STEP);
    s.lineWidth = 3;
    s.stroke();
    s.fill();
    // The page's first stroke on a canvas kept in memory sets the stroker up (80 ms on a phone slowed four times); the
    // reading below draws what was asked (60 ms more).
    yield;
    const alpha = s.getImageData(0, 0, this.#cols, this.#rows).data;
    this.#land = new Uint8Array(this.#cols * this.#rows);
    for (let i = 0; i < this.#land.length; i++) this.#land[i] = Number(alpha[i * 4 + 3]! > 30);
    this.#near = {};
    this.#step = STEP;
    this.#sheet = undefined;
  }
  #step = 4;
  #sheet: Field | undefined;

  #path(g: CanvasRenderingContext2D, shrink: number) {
    const { scale, left, top } = this.#frame;
    g.beginPath();
    for (const ring of this.#outline) {
      for (let i = 0; i < ring.length; i += 2) {
        const [x, y] = [(left + (ring[i]! / 1e4) * scale) * shrink, (top + (ring[i + 1]! / 1e4) * scale) * shrink];
        if (i) g.lineTo(x, y);
        else g.moveTo(x, y);
      }
      g.closePath();
    }
  }

  /** Where a place is drawn, in canvas pixels. */
  at(lon: number, lat: number): [number, number] {
    const [x, y] = project(lon, lat);
    return [this.#frame.left + x * this.#frame.scale, this.#frame.top + y * this.#frame.scale];
  }
  /** The place under a point given in CSS pixels. */
  place(x: number, y: number) {
    const [lon, lat] = unproject((x * this.#ratio - this.#frame.left) / this.#frame.scale, (y * this.#ratio - this.#frame.top) / this.#frame.scale);
    return { lat, lon };
  }

  /** Shows a new answer. With `from`, it spreads outward from there. */
  show(state: Uint8Array, share: Share, from?: { lon: number; lat: number; km: number }, now = performance.now()) {
    this.#before = from ? this.#state : undefined;
    this.#state = state;
    this.#share = share;
    if (from && this.#before) {
      const [x, y] = this.at(from.lon, from.lat);
      this.#wave = { x, y, reach: (from.km + 40) * kilometer(from.lon, from.lat) * this.#frame.scale, from: now };
    } else this.#wave = undefined;
  }
  /** Adds the plan's result to the answer already on the map. */
  placed(share: Share) {
    this.#share = share;
  }
  set field(f: Field | undefined) {
    this.#field = f;
  }
  get moving() {
    return !!this.#wave;
  }

  #lights(now: number) {
    const { left, top, scale } = this.#frame;
    const state = this.#state!;
    const [sum, slots] = [this.#sum, this.#slots];
    const per = slots.length / state.length;
    sum.fill(0);
    let r2 = Infinity;
    const wave = this.#wave;
    if (wave) {
      const t = Math.min(1, (now - wave.from) / 650);
      const r = (1 - (1 - t) ** 3) * wave.reach;
      r2 = r * r;
      if (t >= 1) this.#wave = this.#before = undefined;
    }
    const { same, placed, full, out, far } = COLORS;
    for (let i = 0; i < state.length; i++) {
      let s = state[i]!;
      if (wave && this.#before) {
        const d = (left + this.#x[i]! * scale - wave.x) ** 2 + (top + this.#y[i]! * scale - wave.y) ** 2;
        if (d > r2) s = this.#before[i]!;
      }
      let color: RGB = same;
      let weight = 1;
      if (s === OUT) {
        color = out;
        weight = 3.4;
      } else if (s === MOVED) {
        weight = 2.3;
        // A tract the plan placed in part is drawn in whichever color holds more of it.
        color = !this.#share || this.#share[i]! >= 128 ? placed : full;
      } else if (s === FAR) color = far;
      for (let k = i * per; k < (i + 1) * per; k++) {
        const p = slots[k]!;
        if (p < 0) continue;
        const at = p * 4;
        sum[at] = sum[at]! + color[0] * weight;
        sum[at + 1] = sum[at + 1]! + color[1] * weight;
        sum[at + 2] = sum[at + 2]! + color[2] * weight;
        sum[at + 3] = sum[at + 3]! + weight;
      }
    }
    const [touched, pixels] = [this.#touched, this.#pixels];
    for (let p = 0; p < touched.length; p++) {
      const at = p * 4;
      const w = sum[at + 3]!;
      const v = 1 / w;
      // One light is already clear, and a crowd of them burns toward white.
      const alpha = 1 - Math.exp(-0.62 - w * 0.34);
      const lift = Math.min(0.42, w * 0.014);
      const mix = (c: number) => c * v + (255 - c * v) * lift;
      pixels[touched[p]!] = ((alpha * 255) << 24) | (mix(sum[at + 2]!) << 16) | (mix(sum[at + 1]!) << 8) | mix(sum[at]!);
    }
    this.#dots.getContext("2d")!.putImageData(this.#image, 0, 0);
  }

  /** Finds the stations nearest the weather grid's points for `kind` now, as the first paint of its weather would,
   *  pausing every couple of thousand points so that a page can spread the search over frames (`spread`): on a phone
   *  slowed four times it held one frame for 78 ms. */
  *preparing(kind: Field["kind"]) {
    yield* this.#finding(kind);
  }

  /** Works out the sheet of `f` ahead of the paint that shows it, pausing every few thousand points so that a page
   *  can spread it over frames (`spread`). Worked out in that paint, a day's sheet held the frame for about 40 ms on a
   *  phone slowed four times, once a day during playback. A paint whose field was not worked out ahead, or was worked
   *  out before a resize, works it out itself. */
  *weathering(f: Field) {
    // Before the map's first size there is no grid to work it out on.
    if (!this.#land || this.#sheet === f || this.#ahead?.f === f) return;
    const sheet = yield* this.#sheeting(f);
    if (sheet.near === this.#near) this.#ahead = sheet;
  }
  #ahead?: Sheet;

  *#finding(kind: string) {
    const known = this.#near[kind];
    if (known) return known;
    const near = this.#near;
    const [sx, sy] = this.#stations[kind]!;
    const { left, top, scale } = this.#frame;
    const [px, py] = [Float32Array.from(sx, (x) => (left + x * scale) / this.#step), Float32Array.from(sy, (y) => (top + y * scale) / this.#step)];
    const SIDE = 8;
    const across = Math.ceil(this.#cols / SIDE) + 1;
    const down = Math.ceil(this.#rows / SIDE) + 1;
    const buckets: number[][] = Array.from({ length: across * down }, () => []);
    for (let i = 0; i < px.length; i++) {
      const bx = Math.floor(px[i]! / SIDE);
      const by = Math.floor(py[i]! / SIDE);
      if (bx >= 0 && by >= 0 && bx < across && by < down) buckets[by * across + bx]!.push(i);
    }
    const [mask, cols] = [this.#land, this.#cols];
    const land: number[] = [];
    for (let i = 0; i < mask.length; i++) if (mask[i]) land.push(i);
    const station = new Int32Array(land.length * 4).fill(-1);
    const weight = new Float32Array(land.length * 4);
    const [who, gap] = [new Int32Array(4), new Float64Array(4)];
    for (let n = 0; n < land.length; n++) {
      if ((n & 0x7ff) === 0x7ff) yield;
      const x = land[n]! % cols;
      const y = Math.floor(land[n]! / cols);
      const bx = Math.floor(x / SIDE);
      const by = Math.floor(y / SIDE);
      who.fill(-1);
      gap.fill(Infinity);
      for (let ring = 0; ring < 12; ring++) {
        for (let dy = -ring; dy <= ring; dy++)
          for (let dx = -ring; dx <= ring; dx += Math.abs(dy) === ring ? 1 : Math.max(1, ring * 2)) {
            const cx = bx + dx;
            const cy = by + dy;
            if (cx < 0 || cy < 0 || cx >= across || cy >= down) continue;
            const bucket = buckets[cy * across + cx]!;
            for (let b = 0; b < bucket.length; b++) {
              const i = bucket[b]!;
              const d = (px[i]! - x) ** 2 + (py[i]! - y) ** 2;
              if (d >= gap[3]!) continue;
              let k = 3;
              while (k > 0 && gap[k - 1]! > d) {
                gap[k] = gap[k - 1]!;
                who[k] = who[k - 1]!;
                k--;
              }
              gap[k] = d;
              who[k] = i;
            }
          }
        if (gap[3]! <= (ring * SIDE) ** 2) break;
      }
      for (let k = 0; k < 4; k++) {
        station[n * 4 + k] = who[k]!;
        weight[n * 4 + k] = 1 / (gap[k]! + 2);
      }
    }
    const found = { at: Int32Array.from(land), station, weight };
    // A resize while the search was spread over frames started a table for the new size: this answer is the old one's.
    if (this.#near === near) near[kind] = found;
    return found;
  }

  #freeze?: Path2D;
  #weather() {
    const f = this.#field!;
    if (this.#sheet === f) return;
    this.#sheet = f;
    const ahead = this.#ahead;
    this.#ahead = undefined;
    const { image, freeze } = ahead?.f === f && ahead.near === this.#near ? ahead : finish(this.#sheeting(f));
    this.#sky.getContext("2d")!.putImageData(image, 0, 0);
    this.#freeze = freeze;
  }

  /** The sheet of `f` at the grid's present size: its colours, and for the cold the freezing line. */
  *#sheeting(f: Field): Generator<void, Sheet> {
    // Read before the first pause: a resize meanwhile gives a sheet of the old size, which the paint will not use.
    const [near, cols, rows, step] = [this.#near, this.#cols, this.#rows, this.#step];
    const { at, station, weight } = yield* this.#finding(f.kind);
    const value = new Float32Array(cols * rows).fill(NaN);
    const image = new ImageData(cols, rows);
    const px = image.data;
    for (let n = 0; n < at.length; n++) {
      if (n % 4096 === 4095) yield;
      let [sum, all] = [0, 0];
      for (let k = n * 4; k < n * 4 + 4; k++) {
        const i = station[k]!;
        const v = i < 0 ? NONE : f.values[i]!;
        if (v === NONE) continue;
        sum += v * weight[k]!;
        all += weight[k]!;
      }
      if (!all) continue;
      const v = sum / all;
      value[at[n]!] = v;
      const o = at[n]! * 4;
      if (f.kind === "cold") {
        // Deep blue at freezing, pale at twenty below.
        const t = Math.min(1, Math.max(0, -v / 22));
        px[o] = 36 + 150 * t;
        px[o + 1] = 92 + 122 * t;
        px[o + 2] = 178 + 77 * t;
        px[o + 3] = v > 3 ? 0 : 255 * Math.min(0.62, 0.2 + 0.42 * t) * Math.min(1, (3 - v) / 3);
      } else {
        const t = 1 - Math.exp(-v / 22);
        px[o] = 150 + 95 * t;
        px[o + 1] = 180 + 70 * t;
        px[o + 2] = 226 + 28 * t;
        px[o + 3] = 255 * 0.72 * t;
      }
    }
    if (f.kind !== "cold") return { f, near, image };
    yield;
    return { f, near, image, freeze: contour(value, cols, rows, 0, step) };
  }

  paint(canvas: HTMLCanvasElement, now = performance.now()) {
    if (canvas.width !== this.#w || canvas.height !== this.#h) [canvas.width, canvas.height] = [this.#w, this.#h];
    const g = canvas.getContext("2d")!;
    g.clearRect(0, 0, this.#w, this.#h);
    g.drawImage(this.#ground, 0, 0);
    if (this.#field) {
      this.#weather();
      g.save();
      this.#path(g, 1);
      g.clip();
      g.imageSmoothingQuality = "high";
      const s = this.#step;
      g.drawImage(this.#sky, 0, 0, this.#cols * s, this.#rows * s);
      if (this.#freeze) {
        g.strokeStyle = "rgb(196 226 255 / .8)";
        g.lineWidth = Math.min(1.3, 0.35 + this.#frame.scale / this.#ratio / 900) * this.#ratio;
        g.lineJoin = "round";
        g.stroke(this.#freeze);
      }
      g.restore();
    }
    if (this.#state) {
      this.#lights(now);
      const b = this.#bloom.getContext("2d")!;
      b.clearRect(0, 0, this.#bloom.width, this.#bloom.height);
      b.drawImage(this.#dots, 0, 0, this.#bloom.width, this.#bloom.height);
      g.globalCompositeOperation = "lighter";
      g.globalAlpha = 0.5;
      g.drawImage(this.#bloom, 0, 0, this.#w, this.#h);
      g.globalAlpha = 1;
      g.globalCompositeOperation = "source-over";
      g.drawImage(this.#dots, 0, 0);
    }
    for (const m of this.marks) this.#mark(g, m);
  }

  #mark(g: CanvasRenderingContext2D, m: Mark) {
    const [x, y] = this.at(m.lon, m.lat);
    const u = this.#ratio;
    const r = m.km ? Math.max(5 * u, m.km * kilometer(m.lon, m.lat) * this.#frame.scale) : 8 * u;
    g.globalAlpha = m.faint ? 0.5 : 1;
    for (const [style, width] of [["rgb(7 9 13 / .8)", 5], ["#fff", 1.8]] as const) {
      g.strokeStyle = style;
      g.lineWidth = width * u;
      g.setLineDash(m.faint ? [5 * u, 5 * u] : []);
      g.beginPath();
      g.arc(x, y, r, 0, 7);
      g.stroke();
    }
    g.setLineDash([]);
    if (m.label) {
      g.font = `650 ${13 * u}px Inter, sans-serif`;
      const wide = g.measureText(m.label).width;
      const left = Math.min(this.#w - wide - 14 * u, Math.max(8 * u, x - wide / 2));
      const top = y - r > 40 * u ? y - r - 14 * u : y + r + 24 * u;
      g.fillStyle = "rgb(7 9 13 / .86)";
      g.beginPath();
      g.roundRect(left - 8 * u, top - 15 * u, wide + 16 * u, 22 * u, 7 * u);
      g.fill();
      g.fillStyle = "#fff";
      g.fillText(m.label, left, top + u);
    }
    g.globalAlpha = 1;
  }
}

/** The line where a grid of values crosses `level`. Cells with a missing corner have none. */
function contour(v: Float32Array, cols: number, rows: number, level: number, step: number) {
  const path = new Path2D();
  const cut = (a: number, b: number) => (level - a) / (b - a);
  for (let y = 0; y < rows - 1; y++)
    for (let x = 0; x < cols - 1; x++) {
      const [a, b, c, d] = [v[y * cols + x]!, v[y * cols + x + 1]!, v[(y + 1) * cols + x + 1]!, v[(y + 1) * cols + x]!];
      const n = a + b + c + d;
      if (Number.isNaN(n)) continue;
      const kind = Number(a > level) | (Number(b > level) << 1) | (Number(c > level) << 2) | (Number(d > level) << 3);
      if (!kind || kind === 15) continue;
      const points: [number, number][] = [];
      if (a > level !== b > level) points.push([x + cut(a, b), y]);
      if (b > level !== c > level) points.push([x + 1, y + cut(b, c)]);
      if (d > level !== c > level) points.push([x + cut(d, c), y + 1]);
      if (a > level !== d > level) points.push([x, y + cut(a, d)]);
      for (let k = 0; k + 1 < points.length; k += 2) {
        path.moveTo((points[k]![0] + 0.5) * step, (points[k]![1] + 0.5) * step);
        path.lineTo((points[k + 1]![0] + 0.5) * step, (points[k + 1]![1] + 0.5) * step);
      }
    }
  return path;
}
