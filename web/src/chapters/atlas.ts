import { census, countyCount } from "../data";
import { field, legend, tests } from "../figures/reach";
import { chapterClose, chapterOpen, figure, grouped, section, seg, type Chapter } from "../parts";

const latest = census.totals.deaths[4]!;
/** Seconds in a year over deaths in a year. */
const pace = Math.round(31_557_600 / latest);
export const chapter: Chapter = {
  id: "atlas",
  number: "06",
  label: "Atlas",
  title: "Where people die, and *who is listed nearby*.",
  thesis:
    "A simulated company needs a believable country around it. The research atlas joins public lists of funeral homes, cemeteries and cremation services, then measures them against Census counts of where people live and die.",
  facts: [
    [grouped(countyCount), "US counties"],
    ["440,011", "listings joined"],
    [`${pace} s`, "between deaths in the US, on average"],
  ],
  sections: [
    ["county", "Look up a county"],
    ["reach", "Ten miles away"],
    ["nation", "The country in numbers"],
  ],
  blurb: "Distances from 331 million residents to listed funeral homes, by straight line and by road, beside Census deaths for every US county.",
  alt: "The United States drawn as thousands of candle-like lights, one per county, beside the words: Where people die, and who is listed nearby.",
};
const art = `<div class="lights" data-fig="lights"><img src="/media/scene/atlas.webp" width="1600" height="1000" alt="" loading="lazy" decoding="async"><canvas class="still" aria-hidden="true"></canvas><canvas class="moving" aria-hidden="true"></canvas><div class="tip" hidden></div></div>`;

/* ---------- National numbers ---------- */
const deathsTop = Math.max(...census.totals.deaths);
const ages: [name: string, n: number][] = [
  ["65 and over", 64_617_088],
  ["75 and over", 27_928_937],
  ["85 and over", 7_041_036],
];
const change = (a: number, b: number) => `${b < a ? "−" : "+"}${Math.abs((b / a - 1) * 100).toFixed(1)}%`;
const pairs: [name: string, a: number, b: number, show: (n: number) => string][] = [
  ["Funeral home jobs", 105_949, 102_204, grouped],
  ["Funeral home wages", 4.13, 5.06, (n) => `$${n.toFixed(2)}B`],
  ["Cemetery and crematory jobs", 29_737, 31_578, grouped],
];
/** Cremation rates, 2021 and 2025. */
const rates: [name: string, a: number, b: number][] = [
  ["United States", 57.2, 62.8],
  ["Canada", 74, 77.4],
];
const nation = `<div class="nation reveal">
<article class="panel deaths"><h4>Deaths in the United States</h4><div class="columns" role="img" aria-label="${census.totals.deaths.map((d, i) => `${2021 + i}: ${grouped(d)}`).join(", ")}">${census.totals.deaths.map((d, i) => `<div><b>${(d / 1e6).toFixed(2)}M</b><i style="height:${((d / deathsTop) * 100).toFixed(1)}%"></i><span>${2021 + i}</span></div>`).join("")}</div><p>Years to June 30. The first two include the worst of the pandemic. Census Bureau, Vintage 2025.</p></article>
<article class="panel ages"><h4>Older residents, July 2025</h4><div class="nested">${ages.map(([name, n]) => `<div style="--w:${Math.sqrt(n / ages[0]![1]).toFixed(4)}"><b>${(n / 1e6).toFixed(1)}M</b><span>${name}</span></div>`).join("")}</div><p>Each group sits inside the one before it. Areas are to scale. Census Bureau, Vintage 2025.</p></article>
<article class="panel rates"><h4>Share of deaths followed by cremation</h4>${rates.map(([name, a, b]) => `<div class="rate"><p>${name}<b>${b.toFixed(1)}%</b></p><div><i style="width:${b}%"></i><u style="left:${a}%"></u></div></div>`).join("")}<p>The line marks 2021: ${rates.map(([name, a]) => `${a.toFixed(1)}% in ${name === "Canada" ? name : `the ${name}`}`).join(", ")}. Cremation Association of North America, 2025 provisional.</p></article>
<article class="panel jobs"><h4>Private jobs and wages, 2019 to 2025</h4><table><thead><tr><th scope="col"><span class="sr">Measure</span></th><th scope="col">2019</th><th scope="col">2025</th><th scope="col">Change</th></tr></thead><tbody>${pairs.map(([name, a, b, show]) => `<tr><th scope="row">${name}</th><td>${show(a)}</td><td>${show(b)}</td><td class="${b < a ? "down" : "up"}">${change(a, b)}</td></tr>`).join("")}</tbody></table><p>Bureau of Labor Statistics, Quarterly Census of Employment and Wages.</p></article></div>`;

export const render = () =>
  chapterOpen(chapter, art) +
  section({
    id: "county",
    title: "Look up *a county*.",
    kicker: "Deaths of residents in every county for five years. Amber marks a death rate well above the national one, which usually means an older population.",
    body: figure({
      name: "county",
      todo: "Search, or press the map",
      kind: "live",
      source: "https://www2.census.gov/programs-surveys/popest/datasets/2020-2025/counties/totals/",
      sourceLabel: "Census, Vintage 2025",
      note: "Each year runs from July 1 to June 30. The rates are crude: they aren’t adjusted for age.",
      body: `<div class="county"><div class="county-map"><canvas role="img" aria-label="Map of US counties. Use the search box to choose one."></canvas></div><div class="county-side"><div class="finder-box"><label for="county-q">County</label><input id="county-q" type="text" role="combobox" autocomplete="off" spellcheck="false" aria-autocomplete="list" aria-expanded="false" aria-controls="county-list" placeholder="Type a county or state" disabled><ul id="county-list" role="listbox" aria-label="Matching counties" hidden></ul></div><div class="county-out" data-out aria-live="polite"><p class="county-sub">${grouped(latest)} residents of the United States died in the year to June 2025.</p></div></div></div>`,
    }),
  }) +
  section({
    id: "reach",
    title: "“Ten miles away” depends on *how you measure*.",
    kicker: "Each light is a million residents, colored by what the atlas finds for them. Change the test and see how many move.",
    body: figure({
      name: "reach",
      todo: "Change the test",
      kind: "registry",
      source: "scripts/US_ATLAS.md",
      note: "Straight-line and road distances from 2020 Census block group centers. Uses © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL) and [Overture Maps Foundation](https://docs.overturemaps.org/attribution/) Places. A listing can be closed, duplicated or wrong, and the atlas can’t show that a listed business would take a case.",
      body: `<div class="controls">${seg("test", "Test", Object.entries(tests).map(([id, t]) => [id, t.name]), "lists")}</div><div class="reach">${field("lists")}<div data-out aria-live="polite">${legend("lists")}</div></div>`,
    }),
  }) +
  section({
    id: "nation",
    title: "What a staffing model *has to start from*.",
    kicker: "Fewer deaths than in the pandemic, a large older population, more cremation, and a wage bill that grew while funeral home jobs shrank.",
    body: nation,
  }) +
  chapterClose;
