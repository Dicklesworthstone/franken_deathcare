import { crates, gateCount, gatesPassed, lines, m0Criteria, tests } from "../data";
import { planUrl } from "../layout";
import { chapterClose, chapterOpen, figure, grouped, icon, section, status, type Chapter } from "../parts";

const met = m0Criteria.filter((c) => c.met).length;
export const chapter: Chapter = {
  id: "progress",
  number: "08",
  label: "Progress",
  title: "What works today, and *what doesn’t yet*.",
  thesis:
    "The project is in its first milestone. It has a custody ledger, a rule kernel, a command line and one end-to-end demonstration. It doesn’t yet have a company an agent can run. Real operation stays closed through the fourth milestone.",
  facts: [
    [`${met} of ${m0Criteria.length}`, "exit conditions met for the first milestone"],
    [`${gatesPassed} of ${gateCount}`, "gate records passed"],
    [grouped(lines), "lines of Rust"],
    [grouped(tests), "tests"],
  ],
  sections: [
    ["demo", "The first demonstration"],
    ["code", "Where the code is"],
    ["roadmap", "Milestones"],
    ["bets", "What would change the plan"],
  ],
  blurb: "The first milestone is under way: what runs, what is a stand-in, what comes next and what would make the project change course.",
  alt: "The whole model town seen from above at night, beside the words: What works today, and what doesn’t yet.",
};

/** From gate_records/E2E-SKELETON-M0.toml. */
const stages: [name: string, real: boolean, note: string][] = [
  ["First call", false, "A scripted case"],
  ["Cooler reservation", false, "A fixed booking"],
  ["Human act", false, "A stand-in signer"],
  ["Custody hand-off", true, "Two signatures, nobody lost"],
  ["Service completed", false, "A scripted event"],
  ["Cash and trust", false, "Texas rule file, Synthetic"],
  ["Replay", true, "Same bytes, every time"],
  ["Receipt", true, "Names every input"],
];

/** The first milestone's exit conditions from evidence/M0.toml, in plain words. */
const exits: Record<string, string> = {
  "EXIT-M0-1": "Every gate in the table has passed, with a record.",
  "EXIT-M0-2": "The file formats are frozen, with reference examples.",
  "EXIT-M0-3": "The built-in docs describe every first-milestone command, and a new shell can open a simulated world.",
  "EXIT-M0-4": "The route for checking the rules is chosen, and the owner’s first decisions are recorded.",
  "EXIT-M0-5": "The next milestone’s command list is drafted, and test commands planted outside it fail.",
  "EXIT-M0-6": "The demonstration replays, is labeled a demonstration, and has its evidence on file.",
};
for (const c of m0Criteria) if (!exits[c.id]) throw Error(`No words for ${c.id}`);

/* ---------- The code, sized by lines ---------- */
const parts: Record<string, string> = {
  xtask: "Checks and generators",
  "fdcare-core": "Units, acts, records",
  "fdcare-cli": "Command line",
  "fdcare-ledger": "Ledger and replay",
  "fdcare-world": "Simulated worlds",
  "fdcare-claim": "Claims and evidence",
  "fdcare-runtime": "Planning and effects",
  closures: "Data import",
  "fdcare-law": "Rules and clocks",
  "fdcare-sealer": "Sealed scoring",
  "fdcare-gym": "",
};
for (const c of crates) if (parts[c.name] === undefined) throw Error(`No words for the crate ${c.name}`);
interface Tile {
  x: number;
  y: number;
  w: number;
  h: number;
}
/** Splits a box so each tile's area matches its value, always cutting the longer side. Values come largest first. `aspect` is the box's width over its height on screen. */
export function treemap(values: number[], aspect: number, box: Tile = { x: 0, y: 0, w: 100, h: 100 }): Tile[] {
  if (values.length < 2) return values.length ? [box] : [];
  const sum = values.reduce((a, b) => a + b, 0);
  let cut = 1;
  let head = values[0]!;
  while (cut < values.length - 1 && Math.abs(head + values[cut]! - sum / 2) < Math.abs(head - sum / 2)) head += values[cut++]!;
  const share = head / sum;
  const wide = box.w * aspect > box.h * 1.15;
  const [a, b] = wide
    ? [{ ...box, w: box.w * share }, { ...box, x: box.x + box.w * share, w: box.w * (1 - share) }]
    : [{ ...box, h: box.h * share }, { ...box, y: box.y + box.h * share, h: box.h * (1 - share) }];
  return [...treemap(values.slice(0, cut), aspect, a), ...treemap(values.slice(cut), aspect, b)];
}
const big = crates.filter((c) => parts[c.name]);
/** One arrangement for a wide screen and one for a phone. */
const [across, tall] = [3, 0.62].map((aspect) => treemap(big.map((c) => c.lines), aspect)) as [Tile[], Tile[]];
const place = (t: Tile, prefix: string) => `--${prefix}x:${t.x.toFixed(2)}%;--${prefix}y:${t.y.toFixed(2)}%;--${prefix}w:${t.w.toFixed(2)}%;--${prefix}h:${t.h.toFixed(2)}%`;
const codeMap = `<ul class="treemap reveal">${big
  .map((c, i) => {
    const side = c.name === "xtask" || c.name === "closures";
    return `<li class="${side ? "tool" : ""}" style="${place(across[i]!, "")};${place(tall[i]!, "p")}"><div><b>${parts[c.name]}</b><code>${c.name}</code><span>${grouped(c.lines)} lines<small>${grouped(c.tests)} tests</small></span></div></li>`;
  })
  .join("")}</ul>`;

const milestones: [month: number, when: string, name: string, what: string][] = [
  [0, "Months 0 to 3", "Foundations", "Registries, ledgers, the custody and rule kernels, the command line and a first demonstration."],
  [6, "Month 6", "Eight funeral homes", "The first full world: cases, coolers, retorts, preneed and prices in one simulated Texas city."],
  [12, "Month 12", "The workbench", "Up to fifteen homes, packets a professional can sign, and a separate service that holds the authority to accept a signature."],
  [18, "Month 18", "A cemetery", "Eighty years of land, care spending and partly paper records, with books in FrankenAccounting."],
  [24, "Month 24", "A company", "Several regions, acquisitions, trust policy and consolidated accounts."],
];

/** The plan's section 2, in plain words. */
const bets: [bar: string, claim: string, unless: string][] = [
  ["Half", "Most of the value an agent can add is outside the acts reserved for people.", "If half or more sits inside them, the project becomes a copilot."],
  ["$25,000", "Agents with evidence packets beat a lawful, well-run baseline by at least this much per cluster each year.", "If the lower bound comes in under that, the tool ships as a workbench and claims no lift."],
  ["57 of 60", "Free public data can support a national registry of cemeteries, funeral homes and crematories.", "If fewer sampled records resolve correctly, the atlas ships as a plain table."],
  ["Month 12", "Someone other than the author will have checked the Texas rule files.", "Until then, every rule stays marked Synthetic and every world stays simulated."],
  ["Zero", "Leaving obligations for after the simulation ends adds nothing to the score.", "If the end-of-run valuation depends on the agent’s policy, results are reported with that condition."],
  ["2 failures", "A new agent can use the command line without human help.", "If that test fails twice, the interface is cut down to a minimum."],
];

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "demo",
    title: "Three of eight stages *are real*.",
    kicker: "The demonstration crosses the whole system once, from the first call to a receipt. The other five stages use simple substitutes behind the same interfaces.",
    body: figure({
      name: "stages",
      todo: "One synthetic case, first call to receipt",
      kind: "registry",
      source: "gate_records/E2E-SKELETON-M0.toml",
      body: `<ol class="stages">${stages.map(([name, real, note]) => `<li class="${real ? "real" : "stand"}"><i aria-hidden="true"></i><b>${name}</b><span>${note}</span>${status(real ? "today" : "stand", real ? "Real" : "Stand-in")}</li>`).join("")}</ol><div class="gates"><div><p class="gate-head"><b>${gatesPassed}</b> of ${gateCount} gate records passed</p><div class="gate-dots" aria-hidden="true">${Array.from({ length: gateCount }, (_, i) => `<i${i < gatesPassed ? "" : ' class="open"'}></i>`).join("")}</div><p class="small">The other record chooses a route for checking the law files, which is still to be engaged.</p></div><div><p class="gate-head"><b>${met}</b> of ${m0Criteria.length} exit conditions met</p><ul class="criteria">${m0Criteria.map((c) => `<li class="${c.met ? "met" : "open"}">${icon(c.met ? "check" : "none")}<span>${exits[c.id]}</span></li>`).join("")}</ul></div></div>`,
    }),
  }) +
  section({
    id: "code",
    title: `${grouped(lines)} lines, *by what they do*.`,
    kicker: "Areas are to scale. The largest block holds the generators and checks that keep the registries, the code and the evidence in step.",
    body: codeMap,
  }) +
  section({
    id: "roadmap",
    title: "Five milestones, *closed by tests*.",
    kicker: "A milestone closes when its tests pass. The months are targets, counted from the first commit in 2026.",
    more: ["Milestones in the plan", planUrl],
    body: `<ol class="roadmap reveal">${milestones.map(([, when, name, what], i) => `<li class="${i ? "later" : "now"}"><p>${when}${i ? "" : "<span>Now</span>"}</p><h4>${name}</h4><p>${what}</p></li>`).join("")}</ol>`,
  }) +
  section({
    id: "bets",
    title: "What would *change the plan*.",
    kicker: "Each bet was written down with the result that would prove it wrong, before there was any data. Six of the nine:",
    more: ["All nine, with their thresholds", planUrl],
    body: `<ol class="bets reveal">${bets.map(([bar, claim, unless]) => `<li><b>${bar}</b><p>${claim}</p><p>${unless}</p></li>`).join("")}</ol>`,
  }) +
  chapterClose;
