/** Project only the six downloads the local figures use. A standalone
 * inspection builds these bytes again from the checkout, never from out/. */
import { geoAlbersUsa } from "d3-geo";
import { commandItems, refusalItems } from "./chapters/agents";
import { actViews, lockViews } from "./chapters/boundary";
import { census } from "./data";
import type { Counties } from "./figures/_counties";
import type { Entry } from "./figures/_find";
import { packed, twinFile } from "./nation";
import { seasons } from "./chapters/atlas";
import { disasters } from "./chapters/twin";
import { chapters, home } from "./home";
import { assetHash as hash } from "./distribution";
import { introduced } from "./parts";
import { searchEntry } from "./scope";

const downloads = new Map<string, Buffer>();

function hashed(name: string, data: string | Uint8Array, type = "json") {
  const path = `/data/${name}.${hash(data)}.${type}`;
  if (downloads.has(path)) throw Error("Duplicate site download " + path);
  downloads.set(path, Buffer.from(data));
  return path;
}

/* ---------- Data the figures fetch ---------- */
const column = (name: string) => {
  const i = census.fields.indexOf(name);
  if (i < 0) throw Error(`counties.json has no ${name}`);
  return census.counties.map((c) => c[i]!);
};
const projection = geoAlbersUsa().scale(1000).translate([0, 0]);
const names = column("name") as string[];
const lat = column("lat") as number[];
const lon = column("lon") as number[];
const points = census.counties.map((_, i) => {
  const p = projection([lon[i]!, lat[i]!]);
  if (!p) throw Error(`${names[i]} is off the map`);
  return p;
});
const [xs, ys] = [points.map((p) => p[0]), points.map((p) => p[1])];
const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
const unit = (v: number) => Math.round((v / (x1 - x0)) * 1e4) / 1e4;
const deaths = [2021, 2022, 2023, 2024, 2025].map((y) => column(`deaths${y}`) as number[]);
const countyFile: Counties = {
  height: unit(y1 - y0),
  names,
  states: column("state") as string[],
  x: xs.map((x) => unit(x - x0)),
  y: ys.map((y) => unit(y - y0)),
  pop: column("pop2025") as number[],
  deaths: census.counties.flatMap((_, i) => deaths.map((d) => d[i]!)),
  seasons,
};
export const countiesUrl = hashed("counties", JSON.stringify(countyFile));
const refusalsUrl = hashed("refusals", JSON.stringify(refusalItems));
const verbsUrl = hashed("commands", JSON.stringify(commandItems));
// The national twin: its packed network, and the outline and county centers drawn with it.
const twinUrl = hashed("twin", JSON.stringify(twinFile(hashed("twin", packed, "bin"))));
export const body = home({ refusals: refusalsUrl, verbs: verbsUrl, twin: twinUrl });
const index: Entry[] = [
  ...chapters.flatMap((c): Entry[] => [
    ["Chapter", c.label, c.title.replaceAll("*", ""), c.id, `#${c.id}`],
    ...c.sections.map(([id, label]): Entry => {
      const [heading, intro] = introduced.get(id) ?? [];
      if (!heading) throw Error(`#${id} has no section`);
      return ["Section", label, heading, c.id, `#${id}`, undefined, undefined, `${c.label} ${intro}`];
    }),
  ]),
  ...disasters.map(([mode, name, what]): Entry => ["Disaster", name, what, "twin", "#lab", "lab", mode]),
  ...actViews.map((a): Entry => ["Act", a.name, a.what, "boundary", "#acts", "acts", a.id]),
  ...lockViews.map((l): Entry => ["Interlock", l.text, `Refusal ${l.code}`, "boundary", "#locks", "locks", l.id]),
  ...commandItems.map(([name, summary]): Entry => ["Command", name, summary, "agents", "#commands", "verbs", name]),
  ...refusalItems.map(([code, name, , hint]): Entry => ["Refusal", `${code} ${name}`, hint, "agents", "#refusals", "refusals", String(code)]),
];
export const indexUrl = hashed("find", JSON.stringify(index.map(searchEntry)));

export function emitDownloads(emit: (path: string, data: Uint8Array) => void) {
  for (const [path, bytes] of downloads) emit(path, new Uint8Array(bytes));
}

export function matchesDownload(path: string, bytes: Buffer): boolean {
  return downloads.get("/" + path)?.equals(bytes) === true;
}
