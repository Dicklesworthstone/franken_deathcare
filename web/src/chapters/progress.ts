import { gateCount, gatesPassed, lines, m0Criteria, tests } from "../data";
import { planUrl, readmeUrl, repo } from "../layout";
import { chapterClose, chapterOpen, figure, grouped, icon, section, status, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "progress",
  number: "8",
  label: "Progress",
  title: "What works today, and *what doesn’t yet*.",
  thesis: `The project is in its first milestone. It has ${grouped(lines)} lines of Rust and ${grouped(tests)} tests, a custody ledger, a rule kernel, a command line and a first end-to-end demonstration. It doesn’t yet have a company an agent can run. Real operation stays closed through the fourth milestone.`,
  sections: [
    ["demo", "The first demonstration"],
    ["roadmap", "Milestones"],
    ["bets", "What would change the plan"],
  ],
  blurb: "The first milestone is under way: what runs, what is a stand-in, what comes next and what would make the project change course.",
  card: { figure: "stages", headline: "What works today, and *what doesn’t yet*.", line: "Eight stages from first call to receipt. Three are real, and five are stand-ins until the next milestone." },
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

const milestones: [when: string, name: string, what: string, state: "now" | "later"][] = [
  ["Months 0 to 3", "Foundations", "Registries, ledgers, the custody and rule kernels, the command line, and a first demonstration.", "now"],
  ["Month 6", "Eight funeral homes", "The first full world: cases, coolers, retorts, preneed and prices in one simulated Texas city. All eight demonstration stages become real.", "later"],
  ["Month 12", "The workbench", "Up to fifteen homes, packets a professional can review and sign, and a separate service that holds the authority to accept a signature.", "later"],
  ["Month 18", "A cemetery", "Eighty years of land, care spending and partly paper records, with books kept in FrankenAccounting.", "later"],
  ["Month 24", "A company", "Several regions, acquisitions, trust policy and consolidated accounts.", "later"],
];

/** The plan's section 2, in plain words. */
const bets: [claim: string, unless: string][] = [
  ["Most of the value an agent can add is outside the acts reserved for people.", "If half or more turns out to sit inside them, the project becomes a copilot with some autonomous operations."],
  ["Agents with evidence packets beat a lawful, well-run baseline by at least $25,000 per cluster each year.", "If the lower bound comes in under that, the tool ships as a workbench and claims no lift."],
  ["The score can’t be raised by leaving obligations for after the simulation ends.", "If the end-of-run valuation depends on the agent’s own policy, results are reported with that condition attached."],
  ["Free public data can support a national registry of cemeteries, funeral homes and crematories.", "If fewer than 57 of 60 sampled records resolve correctly, the atlas ships as a plain table."],
  ["Someone other than the author will check the Texas rule files by month 12.", "Until they do, every rule stays marked Synthetic and every world stays simulated."],
  ["A new agent can use the command line without human help.", "If that test fails twice, the interface is cut down to a minimum."],
];

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "demo",
    title: "Three of eight stages *are real*.",
    kicker: "The demonstration crosses the whole system once, from the first call to a receipt. The remaining stages use simple substitutes behind the same interfaces.",
    body: figure({
      name: "stages",
      todo: "One synthetic case, first call to receipt",
      kind: "registry",
      source: "gate_records/E2E-SKELETON-M0.toml",
      body: `<ol class="stages">${stages.map(([name, real, note]) => `<li class="${real ? "real" : "stand"}"><i aria-hidden="true"></i><b>${name}</b><span>${note}</span>${status(real ? "today" : "stand", real ? "Real" : "Stand-in")}</li>`).join("")}</ol><div class="gates"><div><p><b>${gatesPassed}</b> of ${gateCount} gate records passed</p><div class="gate-dots" aria-hidden="true">${Array.from({ length: gateCount }, (_, i) => `<i${i < gatesPassed ? "" : ' class="open"'}></i>`).join("")}</div><p class="small">The other record chooses a route for checking the law files, which is still to be engaged.</p></div><div><p><b>${m0Criteria.filter((c) => c.met).length}</b> of ${m0Criteria.length} exit conditions met</p><ul class="criteria">${m0Criteria.map((c) => `<li class="${c.met ? "met" : "open"}">${icon(c.met ? "check" : "none")}<span>${exits[c.id]}</span></li>`).join("")}</ul></div></div>`,
    }),
  }) +
  section({
    id: "roadmap",
    title: "Five milestones, *closed by tests*.",
    kicker: "A milestone closes when its tests pass. The months are targets.",
    more: ["Milestones in the plan", planUrl],
    body: `<ol class="roadmap reveal">${milestones.map(([when, name, what, state]) => `<li class="${state}"><p>${when}${state === "now" ? "<span>Now</span>" : ""}</p><h4>${name}</h4><p>${what}</p></li>`).join("")}</ol>`,
  }) +
  section({
    id: "bets",
    title: "What would *change the plan*.",
    kicker: "Each bet was written down with the result that would prove it wrong, before there was any data. Six of the nine:",
    more: ["All nine, with their thresholds", planUrl],
    body: `<ol class="bets reveal">${bets.map(([claim, unless]) => `<li><p>${claim}</p><p>${unless}</p></li>`).join("")}</ol>`,
  }) +
  chapterClose +
  `<section class="close"><div class="wrap reveal"><h2 class="d2">Read the plan, <em class="g">then argue with it</em>.</h2><p class="lede">The code, the registries behind this page and the full design are public. If you run a funeral home, hold a trust, inspect cemeteries or build agents, the places where the plan is wrong are the most useful thing you could send.</p><div class="cta"><a class="btn go" href="${repo}">See the source on GitHub${icon("out")}</a><a class="btn" href="${planUrl}">Read the plan</a><a class="btn" href="${readmeUrl}">Start with the README</a></div></div></section>`;
