import { countyCount } from "../data";
import { EXTRA, longDate, PEAK, planView, readout, rules, season, when, winterText } from "../figures/lab";
import { buttons, field, legend, steps } from "../figures/reach";
import { runs, view as swingView } from "../figures/swing";
import { night } from "../kernel";
import { repo } from "../layout";
import { meta, outcome, packed, recovery, twin, twinFile, winter } from "../nation";
import { compareNetworks, studyDate } from "../proximity";
import { chapterClose, chapterOpen, figure, grouped, icon, range, section, seg, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "twin",
  number: "01",
  label: "Twin",
  title: "What if *nearby listings close*?",
  thesis: "Test hypothetical closures on a US map of census tract centers and rounded listing cells. It measures proximity for residents. Funeral demand is outside this model. The map changes independently of the company and the precomputed road studies. Reload to start over.",
  facts: [
    [grouped(meta.residents), "residents modeled at tract centers"],
    [grouped(meta.listings), "funeral listings"],
    [grouped(twin.links), "tract-to-cell links in your browser"],
    [grouped(meta.stations), "weather stations behind the winter"],
  ],
  sections: [
    ["lab", "Model a closure"],
    ["journey", "Two stops"],
    ["swing", "Move the assumptions"],
    ["scales", "Five scales"],
  ],
  blurb: "Model US proximity with tract centers and rounded listing cells. Compare a separate block-group study and precomputed road results.",
  alt: "US tract centers under a hypothetical January 23, 2025 freeze. The figures compare modeled proximity under two allocation rules.",
};

/** What the search box can ask the map to do: [mode, title, summary]. */
export const disasters: [mode: string, name: string, what: string][] = [
  ["winter", "Play the winter of 2025", "Apply hypothetical closure rules to historical NOAA weather"],
  ["circle", "Drop an outage anywhere", "Close listing cells in a circle and compare county centers"],
  ["county", "Close a county", `All ${grouped(countyCount)} counties ranked by residents losing every listing in range`],
];

const comparison = compareNetworks(packed, twinFile("").meta);
const sideBySide = `<div class="winter-study" data-study="${studyDate}">
<div><h4>January 22, 2025 · two networks</h4>
<p>Three consecutive freezing days close a listing. Open cells can take ${comparison.extra}% more than their baseline count of nearest residents. Both rows hold these assumptions fixed. Moving the centers or rounding the listings changes who falls inside ten miles.</p>
<button type="button" class="btn sm" data-compare="${comparison.event.day}" disabled>Set the map to January 22${icon("pin")}</button></div>
<table><caption>Residents in the January 22 scenario</caption>
<thead><tr><th scope="col">Network</th><th scope="col">Newly out of range</th><th scope="col">Maximum recovered</th></tr></thead>
<tbody><tr data-network="tract"><th scope="row">Tract centers<br>In this tab</th><td>${grouped(comparison.tract.outside)}</td><td>${grouped(comparison.tract.best)}</td></tr>
<tr data-network="block"><th scope="row">Block groups<br><a class="txt" href="${repo}/blob/main/scripts/US_ATLAS.md">Static study</a></th><td>${grouped(comparison.fine.outside)}</td><td>${grouped(comparison.fine.best)}</td></tr></tbody></table>
<p>Only the tract model runs here. It uses ${grouped(meta.tracts)} census tract centers and ${grouped(meta.cells)} listing cells rounded to 0.01°. The study used ${grouped(comparison.blockGroups)} block groups and individual listings. The two rows stay fixed as you change the map.</p></div>`;

const lab = (url: string) =>
  figure({
    name: "lab",
    todo: "Pick a disaster",
    kind: "live",
    source: "scripts/us_headroom.py",
    data: ` data-twin="${url}"`,
    className: "lab-fig",
    note: "The solver maximizes displaced residents reassigned within ten straight-line miles. The cut bounds this network alone. Extra room models proximity. It says nothing about staffing, licensed capacity or available bays. Sources include [2020 Census](https://www.census.gov/geographies/reference-files/time-series/geo/centers-population.html), [NOAA GHCN-Daily](https://doi.org/10.7289/V5D21VHZ), and counts from [Overture Maps Foundation](https://docs.overturemaps.org/attribution/) Places.",
    body: `<div class="lab-top">${seg("mode", "What goes wrong", [["winter", "Play the winter"], ["circle", "Drop an outage"], ["county", "Close a county"]], "winter", true)}</div>
<div class="lab">
<div class="lab-map"><p class="lab-when" data-when>${when(longDate(PEAK), winterText("cold", 3))}</p><div class="lab-plate"><canvas role="img" aria-label="US tract centers and simulated closures. Color shows whether a rounded listing cell remains within ten straight-line miles. Totals follow the map."></canvas><img class="lab-still" src="/media/scene/twin-map.webp" width="1200" height="760" alt="" decoding="async"></div><p class="lab-wait" data-wait><i></i>Modeling ${grouped(meta.residents)} residents</p></div>
<div class="lab-side"><div data-out aria-live="polite">${readout(outcome, recovery, null)}</div><div class="lab-plan"><h4>Now make room</h4>${range("extra", "Extra room per open cell", 0, 200, 5, EXTRA, `${EXTRA}%`)}<div data-plan>${planView(outcome, recovery, null)}</div></div></div>
<div class="lab-deck" data-deck="winter"><button type="button" class="play" data-play disabled aria-pressed="false" aria-label="Play the winter">${icon("play")}${icon("pause")}</button><div class="season"><div class="season-plot" data-season>${season(winter, true)}</div><input type="range" data-scrub disabled aria-valuetext="${longDate(PEAK)}" aria-label="Day of the winter" min="0" max="${meta.days - 1}" step="1" value="${PEAK}" style="--p:${(PEAK / (meta.days - 1)) * 100}%"><p aria-hidden="true"><span>January</span><span>February</span><span>March 2025</span></p></div><div class="lab-rules"><p>Model closures after</p>${seg("hazard", "Weather", [["cold", "Freezing"], ["snow", "Snow"]], "cold", true)}${seg("rule", "How much", rules.cold.map(([v, text]) => [String(v), text]), "3", true)}</div></div>
<div class="lab-deck" data-deck="circle" hidden><div class="lab-set">${range("miles", "Radius of the outage", 5, 150, 5, 40, "40 miles")}<p>Press the map, drag or use the arrow keys. The list starts with the largest loss among ${grouped(countyCount)} county population centers and skips centers near a higher entry.</p></div><div class="lab-worst"><p><b>Residents losing nearby listings</b><span data-tried="circle" role="status">Trying ${grouped(countyCount)} centers</span></p><ol data-list="circle"></ol></div></div>
<div class="lab-deck" data-deck="county" hidden><div class="lab-set"><div class="finder-box"><label for="closure-q">County to close</label><input id="closure-q" type="text" role="combobox" autocomplete="off" spellcheck="false" aria-autocomplete="list" aria-expanded="false" aria-controls="closure-list" placeholder="Type a county or state code" disabled><ul id="closure-list" role="listbox" aria-label="Counties to close" hidden></ul></div><p>Choose a name or press the map to select a nearby county population center. The model compares all ${grouped(countyCount)} county closures one at a time.</p></div><div class="lab-worst"><p><b>Most residents losing proximity</b><span data-tried="county">Trying ${grouped(countyCount)} counties</span></p><ol data-list="county"></ol></div></div>
</div>${sideBySide}`,
  });

/* ---------- Five scales of one model ---------- */
const dots = (n: number, on: (i: number) => boolean) => Array.from({ length: n }, (_, i) => `<i class="${on(i) ? "on" : ""}"></i>`).join("");
const scales: [tone: string, to: string, name: string, n: string, what: string, art: string][] = [
  ["twin", "#lab", "The country", "331 million", "modeled residents in the interactive tract network", '<img src="/media/scene/twin-map.webp" width="1200" height="760" alt="" loading="lazy" decoding="async">'],
  ["twin", "#journey", "The road", "31.2 million", "precomputed two-stop trips over directed roads", '<svg viewBox="0 0 120 70"><path d="M8 58C28 58 26 34 46 34S62 12 82 14s18 26 32 20"/><circle cx="8" cy="58" r="5"/><circle class="b" cx="60" cy="25" r="5"/><circle class="c" cx="114" cy="34" r="5"/></svg>'],
  ["atlas", "#county", "The county", grouped(countyCount), "separate county cooler scenarios", '<svg viewBox="0 0 120 70"><path class="fill" d="M4 60C24 58 30 18 48 16s22 34 40 38 20 4 28 6V66H4Z"/><path class="cap" d="M4 13H116"/></svg>'],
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
    title: "Who loses *a nearby listing*?",
    kicker: `Under the three-day freeze rule, the model peaks on January 23, 2025. ${(outcome.out / 1e6).toFixed(0)} million residents would lose every listing within ten miles. Change the rule to explore the range of outcomes.`,
    body: lab(url),
  }) +
  section({
    id: "journey",
    title: "A funeral takes *two stops*.",
    kicker: "Inspect precomputed road totals for a trip to a funeral listing and then to a cremation listing. Choosing a step changes the display only. The tract map above never reroutes these journeys.",
    body: figure({
      name: "reach",
      todo: "Step through the stored totals",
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
    kicker: "These are separate calculations, studies and code examples. A map closure never changes a shift, a county estimate or a test result.",
    body: ladder,
  }) +
  chapterClose;
