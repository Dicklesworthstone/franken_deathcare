/**
 * Photographs the town (src/scene/town.ts) for the poster and the chapter openings and the machines (src/scene/bench.ts) for
 * their figures, and draws the county lights and the national twin.
 * src/share.ts uses the same studio for the share images.
 *
 *   CHROME=/path/to/chrome bun src/stills.ts [name…]
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { geoAlbersUsa } from "d3-geo";
import { chromium } from "playwright-core";
import type { Event } from "./model/twin";
import { packed, storm, twinFile } from "./nation";
import type { BenchId } from "./scene/bench";
import type { Live, LookId } from "./scene/town";

const root = resolve(import.meta.dir, "..");

export interface Still {
  look: LookId;
  size: [width: number, height: number];
  /** Pixels per CSS pixel. */
  ratio?: number;
  live?: Partial<Live>;
  /** Seconds since the van in the picture set off for home from the nursing home. */
  driven?: number;
  exposure?: number;
  /** Overrides the look's own framing. */
  shift?: [number, number];
  fov?: number;
}
const night: Live = { bays: 3, occupied: 2, vans: [null, null], waiting: [], minutes: 95 };
const wide: [number, number] = [1600, 900];
/** The machines at work, for the chapters they belong to: the door on its way up, a tray going in, a burial. */
export const working: Record<string, MachineShot> = {
  boundary: { id: "hoist", size: wide, set: [["sign", 1], ["want", 1]], seconds: 11 },
  custody: { id: "lift", size: wide, set: [["stow", 5]], seconds: 17 },
  money: { id: "lowering", size: wide, set: [["hold", 0]], seconds: 1.2 },
};
export const stills: Record<string, Still> = {
  hero: { look: "hero", size: [1920, 1080] },
  "hero-tall": { look: "heroTall", size: [900, 900] },
  company: { look: "company", size: wide },
  evidence: { look: "street", size: wide, driven: 11.6 },
  agents: { look: "office", size: wide },
  inside: { look: "plan", size: wide },
};

/** A picture of the national twin after an event. */
export interface Country {
  size: [width: number, height: number];
  /** The country's left edge, top and width in the picture, or the margin it is fitted and centred within. */
  box: [left: number, top: number, width: number] | number;
  event?: Event;
  /** Extra room in the recovery plan, in percent. Without it, everyone who can move counts as placed. */
  extra?: number;
  ground?: string;
}
export const countries: Record<string, Country> = {
  // Close up over the Mississippi and the Ohio, where the cold met the people.
  twin: { size: wide, box: [-1500, -560, 3300], ground: "#07090d" },
  // The whole map, on no background, for the places that show it small and while the live one loads. It is fitted as
  // the lab fits its live map, centred 14 px in on a desktop's map about 890 px wide and 4 px in on a phone's of 330,
  // so the country stays where it is as the live map takes over: 17 px of 1200 is 12.6 px and 4.7 px there. Placed
  // 10 px in from the top left corner instead, it was 1.5% too big and sat above the live one.
  "twin-map": { size: [1200, 760], box: 17 },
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
import { createBench } from ${JSON.stringify(join(root, "src/scene/bench.ts"))};
import { fineness } from ${JSON.stringify(join(root, "src/scene/surfaces.ts"))};
import { Works } from ${JSON.stringify(join(root, "src/scene/works.ts"))};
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
  if (typeof box === "number") nation.resize(w, h, ratio, box);
  else nation.resize(w, h, ratio, 0, box);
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
let works;
window.engine = async (base64) => {
  works = new Works(await WebAssembly.compile(Uint8Array.from(atob(base64), (c) => c.charCodeAt(0))));
};
const paper = () => {
  const canvas = document.createElement("canvas");
  document.body.replaceChildren(canvas);
  return canvas;
};
window.shoot = async (o) => {
  const canvas = paper();
  const look = { ...looks[o.look], ...(o.shift ? { shift: o.shift } : {}), ...(o.fov ? { fov: o.fov } : {}) };
  const town = createTown(canvas, { bloom: true, shadows: true, samples: 8, works, look, aspect: o.size[0] / o.size[1] });
  town.size(o.size[0], o.size[1], o.ratio ?? 1);
  if (o.exposure) town.exposure(o.exposure);
  if (o.driven) o.live.vans = [{ place: "nursing", along: town.drive(0, "nursing", true, 0, o.driven), back: true }, null];
  await town.ready();
  town.show(o.live, 0);
  town.render();
  const url = canvas.toDataURL(o.type ?? "image/webp", 0.88);
  town.dispose();
  return url;
};
window.bench = (o) => {
  const canvas = paper();
  const b = createBench(canvas, o.id, works, { rich: !o.phone, samples: 8, shift: o.shift, room: o.room });
  b.size(o.size[0], o.size[1], o.ratio ?? 1);
  if (o.id === "lowering") b.machine.set("hold", 1);
  for (const [input, value] of o.set ?? []) b.machine.set(input, value);
  if (o.view) b.view(o.view, true);
  for (let i = 0; i < (o.seconds ?? 1.5) * 60; i++) b.step(1 / 60);
  b.render();
  const url = canvas.toDataURL(o.type ?? "image/webp", 0.88);
  b.dispose();
  return url;
};
// Every surface made from now on is at half size, as on a phone. The scene keeps what it has made, so this is only for
// a page that has made nothing yet.
window.lean = () => fineness(256);
window.lights = ({ size: [w, h], points, box: [left, top, wide], type }) => {
  const c = document.createElement("canvas");
  [c.width, c.height] = [w, h];
  const g = c.getContext("2d");
  g.fillStyle = "#07090d";
  g.fillRect(0, 0, w, h);
  g.drawImage(lightMap(w, h, points.map(([x, y, d]) => countyLight(left + x * wide, top + y * wide, d, wide))), 0, 0);
  return c.toDataURL(type ?? "image/webp", 0.88);
};`;
/** A machine photographed after it has been told some things and has run for a while: at rest unless told. */
export interface MachineShot {
  id: BenchId;
  size: [number, number];
  set?: [input: string, value: number][];
  seconds?: number;
  view?: string;
  shift?: [number, number];
  room?: number;
  ratio?: number;
  type?: string;
  /** Drawn as a phone draws it live (rich() in figures/_stage.ts): the plainer scene, surfaces at half size. */
  phone?: boolean;
}
interface Window_ {
  engine(base64: string): Promise<void>;
  lean(): void;
  shoot(o: unknown): Promise<string>;
  bench(o: MachineShot): string;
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
  const code = await bundle.outputs[0]!.text();
  const works = readFileSync(join(root, "works/pkg/works.wasm")).toString("base64");
  const open = async (lean: boolean) => {
    const page = await browser.newPage();
    page.on("pageerror", (e) => console.error(e.message));
    await page.setContent("<!doctype html><body></body>");
    await page.addScriptTag({ content: code, type: "module" });
    await page.waitForFunction("window.lights");
    if (lean) await page.evaluate(() => (window as unknown as Window_).lean());
    await page.evaluate((base64) => (window as unknown as Window_).engine(base64), works);
    return page;
  };
  const page = await open(false);
  // Phone shots get a page of their own, as the live view gets a worker of its own: the other page's surfaces are full size.
  let phone: ReturnType<typeof open> | undefined;
  const points = await countyLights();
  await page.evaluate(([file, base64]) => (window as unknown as Window_).load(file, base64 as string), [twinFile(""), packed.toString("base64")]);
  return {
    browser,
    /** A machine as a data URL. */
    bench: async (o: MachineShot) => (o.phone ? await (phone ??= open(true)) : page).evaluate((o) => (window as unknown as Window_).bench(o), o),
    /** A photograph, as a data URL. */
    shoot: (still: Still, type?: string) =>
      page.evaluate((o) => (window as unknown as Window_).shoot(o), { ...still, type, live: { ...night, ...still.live } }),
    /** The county lights. `box` is the left edge, the top and the width of the country in the picture. */
    lights: (size: [number, number], box: [number, number, number], type?: string) => page.evaluate((o) => (window as unknown as Window_).lights(o), { size, box, points, type }),
    /** The national twin, on the coldest day unless told otherwise. */
    country: (o: Country, type?: string) => page.evaluate((v) => (window as unknown as Window_).country(v), { event: storm, ...o, type }),
    /** The country's height on the lights' map for a width of 1. */
    height: Math.max(...points.map((p) => p[1]!)),
    close: () => browser.close(),
  };
}

if (import.meta.main) {
  const only = process.argv.slice(2);
  const out = resolve(root, "media/scene");
  mkdirSync(out, { recursive: true });
  const { shoot, bench, lights, country, height, close } = await studio();
  const save = (name: string, url: string) => {
    const data = Buffer.from(url.slice(url.indexOf(",") + 1), "base64");
    writeFileSync(join(out, `${name}.webp`), data);
    console.log(name.padEnd(10), `${Math.round(data.length / 1024)} KB`);
  };
  for (const [name, still] of Object.entries(stills)) if (!only.length || only.includes(name)) save(name, await shoot(still));
  for (const [name, o] of Object.entries(working)) if (!only.length || only.includes(name)) save(name, await bench(o));
  for (const id of ["hoist", "lift", "lowering"] as const) {
    if (!only.length || only.includes(`bench-${id}`)) save(`bench-${id}`, await bench({ id, size: [1600, 900] }));
    // A phone shows the machine in a square (figures.css), where the live view frames all of it and draws it plainer:
    // cut from the wide picture instead, it came up closer, cropped and richer, and changed as the live view faded in.
    if (!only.length || only.includes(`bench-${id}-square`)) save(`bench-${id}-square`, await bench({ id, size: [1000, 1000], phone: true }));
  }
  for (const [name, o] of Object.entries(countries)) if (!only.length || only.includes(name)) save(name, await country(o));
  if (!only.length || only.includes("atlas")) {
    // The live map (figures/lights.ts) is centered and spans 97% of the box's width or 97% of its height, whichever
    // is less, and this picture is shown under it with object-fit: contain. Shaped like the country with the same
    // margin, the picture lies where the live map draws in a box of any shape, desktop's or a phone's.
    const [w, wide] = [1600, 1600 * 0.97];
    const h = Math.round(w * height);
    save("atlas", await lights([w, h], [(w - wide) / 2, (h - wide * height) / 2, wide]));
  }
  await close();
}
