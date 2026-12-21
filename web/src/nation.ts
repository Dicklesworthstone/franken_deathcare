/** The national twin at build time, so the page arrives with its first answer worked out, and the file the browser loads. */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { gunzipSync } from "node:zlib";
import states from "../data/states.json";
import meta from "../data/twin.json";
import { census } from "./data";
import type { TwinFile } from "./figures/_twin";
import { EXTRA, PEAK } from "./figures/lab";
import { project, Twin, type Event, type Meta } from "./model/twin";

/** The network as the browser downloads it. */
export const packed = readFileSync(join(resolve(import.meta.dir, ".."), "data/twin.bin"));
export { meta };
export const twin = new Twin(gunzipSync(packed), meta);

/** The coldest day of the winter, with the recovery the page opens on. */
export const storm: Event = { kind: "cold", threshold: 3, day: PEAK };
export const outcome = twin.apply(storm);
export const recovery = twin.recover(EXTRA);
export const winter = Array.from({ length: meta.days }, (_, day) => twin.apply({ kind: "cold", threshold: 3, day }).out);
if (winter.indexOf(Math.max(...winter)) !== PEAK) throw Error("The page opens on a day that isn’t the worst");

const column = (name: string) => {
  const i = census.fields.indexOf(name);
  return census.counties.map((c) => Math.round((c[i] as number) * 100));
};
export const twinFile = (data: string): TwinFile => {
  const { layout, bytes, days, start, miles, grid, fine, missing, residents, tracts, cells, listings, stations } = meta;
  return {
    meta: { layout, bytes, days, start, miles, grid, fine, missing, residents, tracts, cells, listings, stations } satisfies Meta,
    data,
    outline: states.map((ring) => ring.flatMap((_, i) => (i % 2 ? [] : project(ring[i]! / 100, ring[i + 1]! / 100).map((v) => Math.round(v * 1e4))))),
    centers: [column("lat"), column("lon")],
  };
};
