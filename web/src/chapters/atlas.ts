import { census, countyCount } from "../data";
import { field, legend, tests } from "../figures/reach";
import { chapterClose, chapterOpen, figure, grouped, section, seg, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "atlas",
  number: "6",
  label: "Atlas",
  title: "Where people die, and *who is listed nearby*.",
  thesis:
    "A simulated company needs a believable country around it. The research atlas joins 440,011 observations of funeral homes, cemeteries and cremation services from public lists, then measures them against Census counts of where people live and die. A listing can be closed, duplicated or wrong, so the atlas points to places worth checking.",
  sections: [
    ["reach", "Ten miles from a funeral home"],
    ["county", "Look up a county"],
  ],
  blurb: "Distances from 331 million residents to listed funeral homes, by straight line and by road, beside Census deaths for every US county.",
  card: { figure: "reach", steps: [{ click: '[data-v="road"]' }, { wait: 1200 }], headline: "Where people die, and *who is listed nearby*.", line: "Each light is a million US residents, colored by whether a funeral home is listed within ten miles by road. Data: Census, Overture, © OpenStreetMap contributors." },
};

const jobs: [string, string, string, string][] = [
  ["Funeral home jobs", "105,949", "102,204", "−3.5%"],
  ["Funeral home wages", "$4.13 billion", "$5.06 billion", "+22.6%"],
  ["Cemetery and crematory jobs", "29,737", "31,578", "+6.2%"],
];

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "reach",
    title: "“Ten miles away” depends on *how you measure*.",
    kicker: "Each light is a million residents. Change the test and see how many move.",
    body: figure({
      name: "reach",
      todo: "Change the test",
      kind: "registry",
      source: "scripts/US_ATLAS.md",
      note: "Straight-line and road distances from 2020 Census block group centers. Uses © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL) and [Overture Maps Foundation](https://docs.overturemaps.org/attribution/) Places. Totals only: the atlas can’t show that a listed business is open or would take a case.",
      body: `<div class="controls">${seg("test", "Test", Object.entries(tests).map(([id, t]) => [id, t.name]), "lists")}</div><div class="reach">${field("lists")}<div data-out aria-live="polite">${legend("lists")}</div></div>`,
    }),
  }) +
  section({
    id: "county",
    title: "Look up *a county*.",
    kicker: `Deaths of residents in all ${grouped(countyCount)} US counties, for five years. Brighter lights have a death rate well above the national one, which usually means an older population.`,
    body: figure({
      name: "county",
      todo: "Search, or press the map",
      kind: "live",
      source: "https://www2.census.gov/programs-surveys/popest/datasets/2020-2025/counties/totals/",
      sourceLabel: "Census, Vintage 2025",
      note: "Each year runs from July 1 to June 30. The rates are crude: they aren’t adjusted for age.",
      body: `<div class="county"><div class="county-map"><canvas role="img" aria-label="Map of US counties. Use the search box to choose one."></canvas></div><div class="county-side"><div class="finder"><label for="county-q">County</label><input id="county-q" type="text" role="combobox" autocomplete="off" spellcheck="false" aria-autocomplete="list" aria-expanded="false" aria-controls="county-list" placeholder="Type a county or state" disabled><ul id="county-list" role="listbox" aria-label="Matching counties" hidden></ul></div><div class="county-out" data-out aria-live="polite"><p class="county-sub">${grouped(census.totals.deaths[4]!)} residents of the United States died in the year to June 2025.</p></div></div></div>`,
    }),
  }) +
  `<section class="sec tight"><div class="wrap"><div class="jobs reveal"><p>Between 2019 and 2025, private funeral homes shed jobs while their wage bill grew. A simulation of staffing has to start from numbers like these.</p><table><thead><tr><th scope="col"><span class="sr">Measure</span></th><th scope="col">2019</th><th scope="col">2025</th><th scope="col">Change</th></tr></thead><tbody>${jobs
    .map(([n, a, b, c]) => `<tr><th scope="row">${n}</th><td>${a}</td><td>${b}</td><td>${c}</td></tr>`)
    .join("")}</tbody></table><p class="src-line">Bureau of Labor Statistics, Quarterly Census of Employment and Wages, private employers</p></div></div></section>` +
  chapterClose;
