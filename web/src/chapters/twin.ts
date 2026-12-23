import { countyCount } from "../data";
import { EXTRA, longDate, PEAK, planView, readout, rules, season, when, winterText } from "../figures/lab";
import { buttons, field, legend, steps } from "../figures/reach";
import { runs, view as swingView } from "../figures/swing";
import { night } from "../kernel";
import { repo } from "../layout";
import { meta, outcome, recovery, twin, winter } from "../nation";
import { chapterClose, chapterOpen, figure, grouped, icon, range, section, seg, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "twin",
  number: "01",
  label: "Twin",
  title: "The whole country, *running in this tab*.",
  thesis: `Every US resident stands at a census tract, joined to ${grouped(meta.listings)} funeral listings and a winter of NOAA weather. Freeze it, cut a hole in it, close a county. The twin works out who is left with nowhere to go, then finds the best recovery and proves it.`,
  facts: [
    [grouped(meta.residents), "residents, each one placed"],
    [grouped(meta.listings), "funeral listings"],
    [grouped(twin.links), "tract-to-listing links in your browser"],
    [grouped(meta.stations), "weather stations behind the winter"],
  ],
  sections: [
    ["lab", "Break the country"],
    ["journey", "Two stops"],
    ["swing", "Move the assumptions"],
    ["scales", "Five scales"],
  ],
  blurb: "A digital twin of 331 million US residents and every funeral home they could reach. Play the winter of 2025, drop an outage anywhere, and get a recovery plan with its proof.",
  alt: "A map of the United States at night made of census tracts, with a cold wave across it and thousands of its lights turned red, beside the words: The whole country, running in this tab.",
};

/** What the search box can ask the map to do: [mode, title, summary]. */
export const disasters: [mode: string, name: string, what: string][] = [
  ["winter", "Play the winter of 2025", "Funeral homes close as the cold arrives, day by day"],
  ["circle", "Drop an outage anywhere", "Everything inside a circle closes, and the worst places for it"],
  ["county", "Close a county", `All ${grouped(countyCount)} counties, ranked by who loses every funeral home`],
];

const lab = (url: string) =>
  figure({
    name: "lab",
    todo: "Pick a disaster",
    kind: "live",
    source: "scripts/us_headroom.py",
    data: ` data-twin="${url}"`,
    className: "lab-fig",
    note: "A closure here is a what-if: the rule you pick decides which homes close. Every resident counts at a census tract center, and an open home’s room is measured against the residents nearest to it today. On this network the page’s solver and the atlas’s own agree to the resident. Data: [2020 Census](https://www.census.gov/geographies/reference-files/time-series/geo/centers-population.html), [NOAA GHCN-Daily](https://doi.org/10.7289/V5D21VHZ), and counts from [Overture Maps Foundation](https://docs.overturemaps.org/attribution/) Places.",
    body: `<div class="lab-top">${seg("mode", "What goes wrong", [["winter", "Play the winter"], ["circle", "Drop an outage"], ["county", "Close a county"]], "winter")}</div>
<div class="lab">
<div class="lab-map"><p class="lab-when" data-when>${when(longDate(PEAK), winterText("cold", 3))}</p><canvas role="img" aria-label="Map of the United States. Each light is a census tract, colored by whether its people still have an open funeral home within ten miles."></canvas><img class="lab-still" src="/media/scene/twin-map.webp" width="1200" height="760" alt="" decoding="async"><p class="lab-wait" data-wait><i></i>Placing ${grouped(meta.residents)} people</p></div>
<div class="lab-side"><div data-out aria-live="polite">${readout(outcome, recovery, null)}</div><div class="lab-plan"><h4>Now make room</h4>${range("extra", "Extra room at each open home", 0, 200, 5, EXTRA, `${EXTRA}%`)}<div data-plan>${planView(outcome, recovery, null)}</div></div></div>
<div class="lab-deck" data-deck="winter"><button type="button" class="play" data-play aria-pressed="false" aria-label="Play the winter">${icon("play")}${icon("pause")}</button><div class="season"><div class="season-plot" data-season>${season(winter)}</div><input type="range" data-scrub aria-label="Day of the winter" min="0" max="${meta.days - 1}" step="1" value="${PEAK}" style="--p:${(PEAK / (meta.days - 1)) * 100}%"><p aria-hidden="true"><span>January</span><span>February</span><span>March 2025</span></p></div><div class="lab-rules"><p>Homes close after</p>${seg("hazard", "Weather", [["cold", "Freezing"], ["snow", "Snow"]], "cold")}${seg("rule", "How much", rules.cold.map(([v, text]) => [String(v), text]), "3")}</div></div>
<div class="lab-deck" data-deck="circle" hidden><div class="lab-set">${range("miles", "Radius of the outage", 5, 150, 5, 40, "40 miles")}<p>Press the map, drag across it, or move it with the arrow keys.</p></div><div class="lab-worst"><p><b>Worst places for it</b><span data-tried="circle">Trying ${grouped(countyCount)} places</span></p><ol data-list="circle"></ol></div></div>
<div class="lab-deck" data-deck="county" hidden><div class="lab-set"><p>Press any county on the map. The twin has already closed all ${grouped(countyCount)}, one at a time.</p></div><div class="lab-worst"><p><b>Counties the country can least afford to lose</b><span data-tried="county">Trying ${grouped(countyCount)} counties</span></p><ol data-list="county"></ol></div></div>
</div>`,
  });

/* ---------- Five scales of one model ---------- */
const dots = (n: number, on: (i: number) => boolean) => Array.from({ length: n }, (_, i) => `<i class="${on(i) ? "on" : ""}"></i>`).join("");
const scales: [tone: string, to: string, name: string, n: string, what: string, art: string][] = [
  ["twin", "#lab", "The country", "331 million", "residents, rerouted every time something closes", '<img src="/media/scene/twin-map.webp" width="1200" height="760" alt="" loading="lazy" decoding="async">'],
  ["twin", "#journey", "The road", "31.2 million", "two-stop trips over directed roads", '<svg viewBox="0 0 120 70"><path d="M8 58C28 58 26 34 46 34S62 12 82 14s18 26 32 20"/><circle cx="8" cy="58" r="5"/><circle class="b" cx="60" cy="25" r="5"/><circle class="c" cx="114" cy="34" r="5"/></svg>'],
  ["atlas", "#county", "The county", grouped(countyCount), "coolers sized for the worst week of winter", '<svg viewBox="0 0 120 70"><path class="fill" d="M4 60C24 58 30 18 48 16s22 34 40 38 20 4 28 6V66H4Z"/><path class="cap" d="M4 13H116"/></svg>'],
  ["company", "#shift", "The company", String(night.records), "ledger records from one night on duty", `<div class="art-bays">${dots(14, (i) => i < 12)}</div>`],
  ["inside", `${repo}/blob/main/crates/fdcare-runtime/src/lab_a1.rs`, "The write", "384", "moments a save can die. The lab cancels and crashes each one", `<div class="art-writes">${dots(48, (i) => i % 6 === 2)}</div>`],
];
const ladder = `<ol class="scales reveal">${scales
  .map(([tone, to, name, n, what, art]) => `<li class="on-${tone}"><a href="${to}"><div class="art" aria-hidden="true">${art}</div><h4>${name}</h4><p><b>${n}</b> ${what}</p>${icon(to.startsWith("#") ? "right" : "out")}</a></li>`)
  .join("")}</ol>`;

export const render = (url: string) =>
  chapterOpen(chapter) +
  section({
    id: "lab",
    title: "Break the country. *Then\u00a0fix\u00a0it.*",
    kicker: `If three freezing days close a funeral home, January 23, 2025 takes every one in reach from ${(outcome.out / 1e6).toFixed(0)} million people. Play the winter, then ask for the best way back.`,
    body: lab(url),
  }) +
  section({
    id: "journey",
    title: "A funeral takes *two stops*.",
    kicker: "Someone goes to a funeral home, and then to a crematory. The atlas drives both legs on real roads for every resident, then starts taking things away.",
    body: figure({
      name: "reach",
      todo: "Run the tests in order",
      kind: "registry",
      source: "scripts/us_journeys.py",
      note: "Each light is a million residents. Ten miles by road to a funeral listing, then 25 to a cremation listing. Uses © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL) and [Overture Maps Foundation](https://docs.overturemaps.org/attribution/) Places.",
      body: `<div class="reach"><div class="reach-steps">${buttons(steps.length - 1)}</div>${field(steps.length - 1)}<div class="reach-out" data-out aria-live="polite">${legend(steps.length - 1)}</div></div>`,
    }),
  }) +
  section({
    id: "swing",
    title: `One trip, *measured ${runs.length === 13 ? "thirteen" : runs.length} ways*.`,
    kicker: "The atlas ran the whole country again with other lists of crematories, longer and shorter drives, and burial in place of cremation. You can see which choice moves the answer.",
    body: figure({
      name: "swing",
      todo: "Compare the runs",
      kind: "registry",
      source: "scripts/US_ATLAS.md",
      note: "Uses © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) (ODbL), [Overture Maps Foundation](https://docs.overturemaps.org/attribution/) Places and U.S. Geological Survey cemeteries.",
      body: `<div class="controls">${seg("measure", "Measure", [["covered", "People with a complete trip"], ["fragile", "People one closure away"]], "covered")}</div><div data-out>${swingView("covered")}</div>`,
    }),
  }) +
  section({
    id: "scales",
    title: "From a country *down to a single write*.",
    kicker: "The simulation keeps going at every size. Each of these is a model you can open.",
    body: ladder,
  }) +
  chapterClose;
