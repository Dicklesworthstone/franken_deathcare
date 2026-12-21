/** The same two-stop trip measured thirteen ways, so the reader can see which assumption moves the answer. */
import { $, fmt, seg } from "./lib";

/** From scripts/US_ATLAS.md, Service journeys: [change, residents with a complete road trip, of whom one closure ends it]. */
export const runs: [name: string, covered: number, fragile: number][] = [
  ["As the atlas runs it", 214_009_524, 44_057_765],
  ["Burial, with cemeteries from USGS", 302_575_422, 21_758_943],
  ["Burial, with cemeteries from OpenStreetMap", 302_546_324, 21_781_975],
  ["Burial, with cemeteries from Overture", 224_710_800, 65_674_685],
  ["15 miles to the first stop, 30 to the second", 236_998_391, 39_253_201],
  ["Every cremation listing, whatever its name", 229_004_180, 42_337_314],
  ["No service roads where the trip starts", 218_061_585, 44_759_279],
  ["A looser screen for funeral homes", 217_757_440, 42_157_026],
  ["Census tracts in place of block groups", 214_510_576, 44_174_573],
  ["Both stops in the home state", 207_625_324, 42_434_014],
  ["Driveways of 250 m at most, down from 1 km", 206_761_258, 40_415_708],
  ["20 miles for both legs together", 180_476_457, 44_736_909],
  ["Crematories from OpenStreetMap", 142_785_909, 76_536_127],
];
type Measure = "covered" | "fragile";
export function view(m: Measure) {
  const value = (r: (typeof runs)[number]) => (m === "covered" ? r[1] : r[2]);
  const base = value(runs[0]!);
  const top = m === "covered" ? 331_449_281 : 90_000_000;
  const x = (n: number) => (n / top) * 100;
  const rows = [runs[0]!, ...runs.slice(1).sort((a, b) => value(b) - value(a))];
  return `<div class="swing" style="--base:${x(base).toFixed(2)}%"><ul>${rows
    .map((r, i) => {
      const [v, d] = [value(r), value(r) - base];
      const [from, to] = [Math.min(x(v), x(base)), Math.max(x(v), x(base))];
      return `<li class="${i ? (d > 0 ? "gain" : "drop") : "base"}"><span>${r[0]}</span><div><i style="left:${from.toFixed(2)}%;width:${(to - from).toFixed(2)}%"></i><u style="left:${x(v).toFixed(2)}%"></u></div><b>${fmt(v / 1e6, 1)}M</b><em>${i ? `${d > 0 ? "+" : "−"}${fmt(Math.abs(d) / 1e6, 1)}` : ""}</em></li>`;
    })
    .join("")}</ul></div>`;
}
export default function mount(root: HTMLElement) {
  seg(root, "measure", (v) => ($(root, "[data-out]").innerHTML = view(v as Measure)));
}
