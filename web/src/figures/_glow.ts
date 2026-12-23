/** Lights on a dark map. Brightness adds up as numbers first and becomes color once at the end, so a dense coast glows without burning out. */
import { afterFrame } from "./_frames";

/** A light in canvas pixels. `hue` runs from 0, the cool color, to 1, the warm one. */
export type Light = [x: number, y: number, radius: number, power: number, hue: number];

type RGB = [number, number, number];
const WARM: [number, RGB][] = [
  [0, [96, 40, 14]],
  [0.22, [206, 112, 40]],
  [0.5, [250, 180, 86]],
  [0.82, [255, 220, 156]],
  [1, [255, 248, 232]],
];
const COOL: [number, RGB][] = [
  [0, [16, 38, 70]],
  [0.3, [44, 98, 156]],
  [0.65, [110, 176, 236]],
  [1, [226, 242, 255]],
];
const STEPS = 1024;
/** Brightness past this is white. */
const FULL = 5;

function ramp(stops: [number, RGB][]) {
  const out = new Float32Array((STEPS + 1) * 3);
  for (let i = 0; i <= STEPS; i++) {
    const t = 1 - Math.exp(-(i / STEPS) * FULL * 0.62);
    let k = 1;
    while (k < stops.length - 1 && stops[k]![0] < t) k++;
    const [a, b] = [stops[k - 1]!, stops[k]!];
    const u = Math.min(1, Math.max(0, (t - a[0]) / (b[0] - a[0])));
    for (let c = 0; c < 3; c++) out[i * 3 + c] = a[1][c as 0] + (b[1][c as 0] - a[1][c as 0]) * u;
  }
  return out;
}
let ramps: [hot: Float32Array, cold: Float32Array] | undefined;
// A light's center falls off as exp(-dx²·k)·exp(-dy²·k), so each light needs one exponential per column and per
// row rather than one per pixel. The page draws three thousand of them while it scrolls.
let across = new Float64Array(64);
let gx = new Float64Array(64);
let down = new Float64Array(64);
let gy = new Float64Array(64);

/** The brightness of every pixel, and its brightness times its hue. With every light of hue 0, or every light of
 *  hue 1, that product is all zeros or `sum` itself to the last bit, so it is not kept: each county map is of one
 *  hue. */
type Field = { width: number; height: number; sum: Float32Array; warm: Float32Array | undefined; hue: number };

function field(width: number, height: number, lights: readonly Light[]): Field {
  const hue = lights[0]?.[4] ?? 0;
  const one = (hue === 0 || hue === 1) && lights.every((light) => light[4] === hue);
  const warm = one ? undefined : new Float32Array(width * height);
  return { width, height, sum: new Float32Array(width * height), warm, hue };
}

/** Adds lights from `next` on until `due`, a `performance.now()` time, has passed, and gives the first light it left. */
function add(field: Field, lights: readonly Light[], next: number, due: number): number {
  const { width, height, sum, warm } = field;
  for (let k = next; k < lights.length; k++) {
    if (k > next && due !== Infinity && performance.now() >= due) return k;
    const [x, y, r, power, hue] = lights[k]!;
    const reach = Math.ceil(r * 7);
    const x0 = Math.max(0, Math.floor(x - reach));
    const x1 = Math.min(width - 1, Math.ceil(x + reach));
    const y0 = Math.max(0, Math.floor(y - reach));
    const y1 = Math.min(height - 1, Math.ceil(y + reach));
    if (x0 > x1 || y0 > y1) continue;
    const core = 1 / (2 * r * r);
    const edge = 1 / (reach * reach);
    const nx = x1 - x0 + 1;
    const ny = y1 - y0 + 1;
    if (across.length < nx) [across, gx] = [new Float64Array(nx * 2), new Float64Array(nx * 2)];
    if (down.length < ny) [down, gy] = [new Float64Array(ny * 2), new Float64Array(ny * 2)];
    const [ax, ex, ay, ey] = [across, gx, down, gy];
    for (let i = 0; i < nx; i++) {
      ax[i] = (x0 + i - x) ** 2;
      ex[i] = Math.exp(-ax[i]! * core);
    }
    for (let j = 0; j < ny; j++) {
      ay[j] = (y0 + j - y) ** 2;
      ey[j] = Math.exp(-ay[j]! * core);
    }
    const middle = x - x0;
    const far = reach * reach;
    for (let j = 0; j < ny; j++) {
      const dy = ay[j]!;
      const fy = ey[j]!;
      const row = (y0 + j) * width + x0;
      // Only the columns the halo reaches on this row, with one to spare on each side: the test below decides.
      const half = Math.sqrt(Math.max(0, far - dy));
      const from = Math.max(0, Math.floor(middle - half) - 1);
      const to = Math.min(nx - 1, Math.ceil(middle + half) + 1);
      if (warm) {
        for (let i = from; i <= to; i++) {
          const fade = 1 - (ax[i]! + dy) * edge;
          if (fade <= 0) continue;
          // A small bright center, and a faint halo that reaches zero at the edge.
          const v = power * (ex[i]! * fy + 0.09 * fade * fade * fade);
          sum[row + i] = sum[row + i]! + v;
          warm[row + i] = warm[row + i]! + v * hue;
        }
      } else {
        for (let i = from; i <= to; i++) {
          const fade = 1 - (ax[i]! + dy) * edge;
          if (fade <= 0) continue;
          sum[row + i] = sum[row + i]! + power * (ex[i]! * fy + 0.09 * fade * fade * fade);
        }
      }
    }
  }
  return lights.length;
}

/** Colors rows `from` to `to` of `data`, an image as wide as the field. */
function color(field: Field, data: Uint8ClampedArray, from: number, to: number) {
  const { sum, warm, width } = field;
  const [hot, cold] = (ramps ??= [ramp(WARM), ramp(COOL)]);
  const end = to * width;
  if (warm) {
    for (let i = from * width; i < end; i++) {
      const v = sum[i]!;
      if (v < 0.004) continue;
      const step = Math.min(STEPS, Math.round((v / FULL) * STEPS)) * 3;
      const hue = warm[i]! / v;
      for (let c = 0; c < 3; c++) data[i * 4 + c] = cold[step + c]! + (hot[step + c]! - cold[step + c]!) * hue;
      data[i * 4 + 3] = 255 * (1 - Math.exp(-v * 3.2));
    }
    return;
  }
  // Of one hue, 0 or 1, the blend of the two ramps is the one ramp exactly.
  const tone = field.hue === 1 ? hot : cold;
  for (let i = from * width; i < end; i++) {
    const v = sum[i]!;
    if (v < 0.004) continue;
    const step = Math.min(STEPS, Math.round((v / FULL) * STEPS)) * 3;
    data[i * 4] = tone[step]!;
    data[i * 4 + 1] = tone[step + 1]!;
    data[i * 4 + 2] = tone[step + 2]!;
    data[i * 4 + 3] = 255 * (1 - Math.exp(-v * 3.2));
  }
}

function blank(width: number, height: number) {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [width, height];
  const g = canvas.getContext("2d")!;
  return { canvas, g, image: g.createImageData(width, height) };
}

export function lightMap(width: number, height: number, lights: Iterable<Light>) {
  const all = [...lights];
  const map = field(width, height, all);
  add(map, all, 0, Infinity);
  const { canvas, g, image } = blank(width, height);
  // ImageData.data is a getter, too slow to call four times for each of two million pixels.
  color(map, image.data, 0, height);
  g.putImageData(image, 0, 0);
  return canvas;
}

/** The same map, built a few milliseconds at a time so that the page goes on scrolling and answering meanwhile: on
 *  a laptop's screen the map is 60 to 80 ms of work. Gives nothing once `stale()` says it is not wanted. */
export async function lightMapSoon(width: number, height: number, lights: Iterable<Light>, stale: () => boolean, slice = 6) {
  const all = [...lights];
  const map = field(width, height, all);
  // One slice a frame, begun as soon as the page has drawn it, so every frame is drawn.
  const rest = () => afterFrame().then(stale);
  for (let next = 0; next < all.length; ) {
    next = add(map, all, next, performance.now() + slice);
    if (next < all.length && (await rest())) return undefined;
  }
  const { canvas, g, image } = blank(width, height);
  const data = image.data;
  for (let row = 0; row < height; ) {
    const due = performance.now() + slice;
    do {
      color(map, data, row, Math.min(height, row + 16));
      row += 16;
    } while (row < height && performance.now() < due);
    if (row < height && (await rest())) return undefined;
  }
  g.putImageData(image, 0, 0);
  return canvas;
}

/** A county's light on a map `scale` pixels wide, from the deaths there in a year. */
export const countyLight = (x: number, y: number, deaths: number, scale: number, hue = 1): Light => {
  const size = Math.sqrt(deaths);
  return [x, y, (0.95 + size * 0.0175) * (scale / 800), 0.52 + size * 0.0125, hue];
};
