/** Lights on a dark map. Brightness adds up as numbers first and becomes color once at the end, so a dense coast glows without burning out. */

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

export function lightMap(width: number, height: number, lights: Iterable<Light>) {
  const sum = new Float32Array(width * height);
  const warm = new Float32Array(width * height);
  for (const [x, y, r, power, hue] of lights) {
    const reach = Math.ceil(r * 7);
    const [x0, x1] = [Math.max(0, Math.floor(x - reach)), Math.min(width - 1, Math.ceil(x + reach))];
    const [y0, y1] = [Math.max(0, Math.floor(y - reach)), Math.min(height - 1, Math.ceil(y + reach))];
    const core = 1 / (2 * r * r);
    const edge = 1 / (reach * reach);
    for (let py = y0; py <= y1; py++)
      for (let px = x0; px <= x1; px++) {
        const d = (px - x) ** 2 + (py - y) ** 2;
        const fade = 1 - d * edge;
        if (fade <= 0) continue;
        // A small bright center, and a faint halo that reaches zero at the edge.
        const v = power * (Math.exp(-d * core) + 0.09 * fade * fade * fade);
        const at = py * width + px;
        sum[at] = sum[at]! + v;
        warm[at] = warm[at]! + v * hue;
      }
  }
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [width, height];
  const g = canvas.getContext("2d")!;
  const image = g.createImageData(width, height);
  const [hot, cold] = [ramp(WARM), ramp(COOL)];
  for (let i = 0; i < sum.length; i++) {
    const v = sum[i]!;
    if (v < 0.004) continue;
    const step = Math.min(STEPS, Math.round((v / FULL) * STEPS)) * 3;
    const hue = warm[i]! / v;
    for (let c = 0; c < 3; c++) image.data[i * 4 + c] = cold[step + c]! + (hot[step + c]! - cold[step + c]!) * hue;
    image.data[i * 4 + 3] = 255 * (1 - Math.exp(-v * 3.2));
  }
  g.putImageData(image, 0, 0);
  return canvas;
}

/** A county's light on a map `scale` pixels wide, from the deaths there in a year. */
export const countyLight = (x: number, y: number, deaths: number, scale: number, hue = 1): Light => {
  const size = Math.sqrt(deaths);
  return [x, y, (0.95 + size * 0.0175) * (scale / 800), 0.52 + size * 0.0125, hue];
};
