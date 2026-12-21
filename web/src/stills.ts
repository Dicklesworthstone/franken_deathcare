/**
 * Photographs the miniature (src/scene/town.ts) for the poster and the chapter openings, and draws the county lights and the national twin.
 * src/share.ts uses the same studio for the share images.
 *
 *   CHROME=/path/to/chrome bun src/stills.ts [name…]
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { geoAlbersUsa } from "d3-geo";
import { chromium } from "playwright-core";
import type { Event } from "./model/twin";
import { packed, storm, twinFile } from "./nation";
import type { Live, LookId } from "./scene/town";

const root = resolve(import.meta.dir, "..");

export interface Still {
  look: LookId;
  size: [width: number, height: number];
  /** Pixels per CSS pixel. */
  ratio?: number;
  live?: Partial<Live>;
  bloom?: number;
  exposure?: number;
  /** Overrides the look's own framing. */
  shift?: [number, number];
  fov?: number;
}
const night: Live = { bays: 14, occupied: 11, vans: [{ place: "nursing", along: 0.42, back: true }, null], waiting: [] };
const wide: [number, number] = [1600, 900];
export const stills: Record<string, Still> = {
  hero: { look: "hero", size: [1920, 1080] },
  "hero-tall": { look: "heroTall", size: [900, 900] },
  company: { look: "company", size: wide },
  boundary: { look: "door", size: wide },
  custody: { look: "cooler", size: wide },
  evidence: { look: "street", size: wide },
  money: { look: "cemetery", size: wide },
  agents: { look: "office", size: wide },
  inside: { look: "plan", size: wide },
};

/** A picture of the national twin after an event, with the country's left edge, top and width in the picture. */
export interface Country {
  size: [width: number, height: number];
  box: [left: number, top: number, width: number];
  event?: Event;
  /** Extra room in the recovery plan, in percent. Without it, everyone who can move counts as placed. */
  extra?: number;
  ground?: string;
}
export const countries: Record<string, Country> = {
  // Close up over the Mississippi and the Ohio, where the cold met the people.
  twin: { size: wide, box: [-1500, -560, 3300], ground: "#07090d" },
  // The whole map, on no background, for the places that show it small and while the live one loads.
  "twin-map": { size: [1200, 760], box: [10, 8, 1180] },
};

/** One light per US county: [x, y, deaths] in a box one unit wide, brightest first. */
async function countyLights() {
  const file = (await Bun.file(join(root, "data/counties.json")).json()) as { fields: string[]; counties: (string | number)[][] };
  const column = (name: string) => file.counties.map((c) => Number(c[file.fields.indexOf(name)]));
  const [lat, lon, deaths] = [column("lat"), column("lon"), column("deaths2025")];
  const projection = geoAlbersUsa().scale(1000).translate([0, 0]);
  const at = lat.map((v, i) => projection([lon[i]!, v])!);
  const left = Math.min(...at.map((p) => p[0]));
  const right = Math.max(...at.map((p) => p[0]));
  const top = Math.min(...at.map((p) => p[1]));
  return at.map(([x, y], i) => [(x - left) / (right - left), (y - top) / (right - left), deaths[i]!]).sort((a, b) => b[2]! - a[2]!);
}

/** Runs in the browser. */
const entry = `import { createTown, looks } from ${JSON.stringify(join(root, "src/scene/town.ts"))};
import { countyLight, lightMap } from ${JSON.stringify(join(root, "src/figures/_glow.ts"))};
import { Nation } from ${JSON.stringify(join(root, "src/figures/_nation.ts"))};
import { Twin } from ${JSON.stringify(join(root, "src/model/twin.ts"))};
let nation, twin;
window.load = async (file, base64) => {
  const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
  const plain = await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
  twin = new Twin(new Uint8Array(plain), file.meta);
  nation = new Nation({ outline: file.outline, lat: twin.lat, lon: twin.lon, stations: twin.stations, fine: file.meta.fine, grid: file.meta.grid });
};
window.country = ({ size: [w, h], box, event, extra, ground, type }) => {
  // Drawn at twice the size and scaled down, so every light is round.
  const ratio = 2;
  twin.apply(event);
  const share = extra === undefined ? undefined : (twin.recover(extra), twin.share);
  nation.resize(w, h, ratio, 0, box);
  nation.field = event.kind === "cold" || event.kind === "snow" ? { kind: event.kind, values: twin.readings(event.kind, event.day) } : undefined;
  nation.show(twin.state, share);
  const c = document.createElement("canvas");
  nation.paint(c);
  const under = document.createElement("canvas");
  [under.width, under.height] = [w, h];
  const g = under.getContext("2d");
  if (ground) {
    g.fillStyle = ground;
    g.fillRect(0, 0, w, h);
  }
  g.imageSmoothingQuality = "high";
  g.drawImage(c, 0, 0, w, h);
  return under.toDataURL(type ?? "image/webp", 0.86);
};
window.shoot = (o) => {
  const canvas = document.createElement("canvas");
  document.body.replaceChildren(canvas);
  const town = createTown(canvas, { bloom: true, shadows: true, samples: 8 });
  town.look({ ...looks[o.look], ...(o.shift ? { shift: o.shift } : {}), ...(o.fov ? { fov: o.fov } : {}) });
  town.size(o.size[0], o.size[1], o.ratio ?? 1);
  if (o.exposure) town.exposure(o.exposure);
  if (o.bloom) town.bloomBy(o.bloom);
  town.show(o.live, 0);
  town.render();
  const url = canvas.toDataURL(o.type ?? "image/webp", 0.88);
  town.dispose();
  return url;
};
window.lights = ({ size: [w, h], points, box: [left, top, wide], type }) => {
  const c = document.createElement("canvas");
  [c.width, c.height] = [w, h];
  const g = c.getContext("2d");
  g.fillStyle = "#07090d";
  g.fillRect(0, 0, w, h);
  g.drawImage(lightMap(w, h, points.map(([x, y, d]) => countyLight(left + x * wide, top + y * wide, d, wide))), 0, 0);
  return c.toDataURL(type ?? "image/webp", 0.88);
};`;
interface Window_ {
  shoot(o: unknown): string;
  lights(o: unknown): string;
  load(file: unknown, base64: string): Promise<void>;
  country(o: unknown): string;
}

export async function studio() {
  const bundle = await Bun.build({
    entrypoints: ["virtual:stills"],
    target: "browser",
    plugins: [
      {
        name: "stills",
        setup(b) {
          b.onResolve({ filter: /^virtual:stills$/ }, () => ({ path: "stills", namespace: "stills" }));
          b.onLoad({ filter: /.*/, namespace: "stills" }, () => ({ contents: entry, loader: "js", resolveDir: root }));
        },
      },
    ],
  });
  if (!bundle.success) throw new AggregateError(bundle.logs, "The scene did not bundle");
  const browser = await chromium.launch({ executablePath: process.env.CHROME, args: ["--use-angle=metal", "--enable-unsafe-swiftshader"] });
  const page = await browser.newPage();
  page.on("pageerror", (e) => console.error(e.message));
  await page.setContent("<!doctype html><body></body>");
  await page.addScriptTag({ content: await bundle.outputs[0]!.text(), type: "module" });
  await page.waitForFunction("window.lights");
  const points = await countyLights();
  await page.evaluate(([file, base64]) => (window as unknown as Window_).load(file, base64 as string), [twinFile(""), packed.toString("base64")]);
  return {
    browser,
    /** A photograph, as a data URL. */
    shoot: (still: Still, type?: string) =>
      page.evaluate((o) => (window as unknown as Window_).shoot(o), { ...still, type, live: { ...night, ...still.live } }),
    /** The county lights. `box` is the left edge, the top and the width of the country in the picture. */
    lights: (size: [number, number], box: [number, number, number], type?: string) => page.evaluate((o) => (window as unknown as Window_).lights(o), { size, box, points, type }),
    /** The national twin, on the coldest day unless told otherwise. */
    country: (o: Country, type?: string) => page.evaluate((v) => (window as unknown as Window_).country(v), { event: storm, ...o, type }),
    close: () => browser.close(),
  };
}

if (import.meta.main) {
  const only = process.argv.slice(2);
  const out = resolve(root, "media/scene");
  mkdirSync(out, { recursive: true });
  const { shoot, lights, country, close } = await studio();
  const save = (name: string, url: string) => {
    const data = Buffer.from(url.slice(url.indexOf(",") + 1), "base64");
    writeFileSync(join(out, `${name}.webp`), data);
    console.log(name.padEnd(10), `${Math.round(data.length / 1024)} KB`);
  };
  for (const [name, still] of Object.entries(stills)) if (!only.length || only.includes(name)) save(name, await shoot(still));
  for (const [name, o] of Object.entries(countries)) if (!only.length || only.includes(name)) save(name, await country(o));
  if (!only.length || only.includes("atlas")) save("atlas", await lights([1600, 1000], [80, 45, 1440]));
  await close();
}
