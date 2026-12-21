import { view as stepView, type Step } from "../figures/firstcall";
import { planUrl } from "../layout";
import { chapterClose, chapterOpen, copy, embed, figure, section, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "company",
  number: "1",
  label: "Company",
  title: "Practice on *synthetic people* first.",
  thesis:
    "A funeral company runs a 24-hour dispatch desk, refrigerated storage with legal deadlines, a trust business and land it must look after for good. A bad staffing rule or a rushed trust decision lands on a family. FrankenDeathcare lets an operator try the decision on simulated cases, over ten years or eighty, and read what happened to each one.",
  sections: [
    ["who", "Who it is for"],
    ["first-call", "A first call at 02:10"],
    ["worlds", "Three simulated companies"],
  ],
  blurb: "Try staffing, cooler, preneed and capital decisions on synthetic cases before any family depends on them.",
  card: { figure: "firstcall", headline: "Practice on *synthetic people* first.", line: "One first call, step by step: what the agent does, what a person signs, and what runs today." },
};

const users: [who: string, gets: string][] = [
  ["Owners and operators", "Test a second retort, a new on-call schedule or an acquisition over years of simulated cases before you spend the money. The report includes the versions of the world where the idea loses."],
  ["Funeral directors and embalmers", "Open a packet with the tag match, the permits, the objections and the clock already gathered. Then sign it, or don’t."],
  ["Cemetery superintendents", "See which spaces have conflicting paper records before anyone sells one. Marking a space for sale stays your act."],
  ["Trustees and controllers", "Follow each preneed dollar from payment to trust to refund, under a dated edition of the rule, in whole cents."],
  ["Auditors and regulators", "Replay a run and get the same bytes. Read which rule was applied, which version, and who acted."],
  ["People building agents", "Work in a serious business with hard limits: typed commands, refusals that name the next step, and a score that charges for obligations left past the end of the run."],
];

export const steps: Step[] = [
  { id: "call", who: "world", name: "The phone rings", state: "stand", text: "A hospice nurse reports a death at 02:10. The world opens a case for a synthetic person and shows it on the intake board.", leaves: "A case, under a key that holds no name" },
  { id: "crew", who: "agent", name: "The agent books a crew and a van", state: "stand", text: "Dispatch is ordinary operations, so the agent can do it alone: it reads which crews, vans and cooler bays are free and books the removal.", leaves: "A reservation, and the snapshot it was planned on" },
  { id: "packet", who: "agent", name: "The agent prepares two packets", state: "design", text: "Accepting the case and transferring custody are both reserved. The agent collects what each one needs and stops there.", leaves: "Two unsigned packets, each with a digest of its contents" },
  { id: "accept", who: "person", name: "A licensed director accepts the case", state: "stand", text: "In simulation, a model of a human plays the director and takes a realistic time to answer. If the packet changes after the decision, the signature no longer applies to it.", leaves: "A human act bound to that exact packet" },
  { id: "hand", who: "person", name: "Two people sign the hand-off", state: "today", text: "The nurse’s side releases and the crew’s side receives. Custody moves when both signatures carry the same tag.", leaves: "One transfer in the custody ledger, with two signers" },
  { id: "clock", who: "kernel", name: "The holding clock starts", state: "today", text: "It counts from the recorded time of death. A calibrated reading from the right cooler can stop it. A thermostat setting can’t.", leaves: "A deadline that every later plan has to meet" },
  { id: "receipt", who: "kernel", name: "The night can be replayed", state: "today", text: "Running the certified commands again reproduces the output digest exactly, so anyone can check what the agent saw and did.", leaves: "A receipt that names every input" },
];

const worlds: [name: string, when: string, years: [number, number], size: string, asks: string][] = [
  ["A city cluster", "Month 6 with 8 homes, month 12 in full", [10, 10], "8 to 15 funeral homes, 2 to 4 cemeteries, a crematory with 2 or 3 retorts and a shared fleet", "Who is on call tonight, which retort runs when, whether to rent cooler space, what the price list should say"],
  ["A cemetery", "Month 18", [30, 80], "150 to 250 acres with graves, crypts, niches, a care trust and partly paper records", "When to develop the next section, how much to spend on care, what happens after the last space is sold"],
  ["A public company", "Month 24", [10, 20], "Several regions across the US and Canada, on the scale of today’s largest operators", "What to buy or sell, how to fund preneed, where the trust money goes, what to tell shareholders"],
];
const YEARS = 80;

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "who",
    title: "Built for the people who *answer for the outcome*.",
    kicker: "This is what the finished system is for. The [progress chapter](#progress) says which parts exist today.",
    body: `<dl class="who reveal">${users.map(([who, gets]) => `<div><dt>${who}</dt><dd>${copy(gets)}</dd></div>`).join("")}</dl>`,
  }) +
  section({
    id: "first-call",
    title: "A first call at *02:10*.",
    kicker: "The plan works through this night from the first ring to the receipt. Steps marked as stand-ins use a simple substitute in today’s demonstration until the real part is built.",
    more: ["Read the worked journeys in the plan", planUrl],
    body: figure({
      name: "firstcall",
      todo: "Walk through the night",
      kind: "example",
      source: "crates/fdcare-runtime/lab/skeleton_m0.rs",
      body: `${embed("steps", steps)}<div class="night"><ol class="night-steps">${steps
        .map((s, i) => `<li class="${s.who}"><button type="button" data-pick="${s.id}" aria-pressed="${i === 0}"><i aria-hidden="true"></i><span>${s.name}</span></button></li>`)
        .join("")}</ol><div class="night-out" data-out aria-live="polite">${stepView(steps[0]!)}</div></div>`,
    }),
  }) +
  section({
    id: "worlds",
    title: "From one city to *eighty years of a cemetery*.",
    kicker: "Each world is generated, so no real operator’s records are inside. The dates are targets, counted from the first commit in 2026.",
    body: `<div class="worlds reveal">${worlds
      .map(
        ([name, when, [lo, hi], size, asks]) => `<article><header><h4>${name}</h4><p>${when}</p></header><div class="horizon"><span aria-hidden="true"><i style="width:${(lo / YEARS) * 100}%"></i>${hi > lo ? `<i class="maybe" style="width:${((hi - lo) / YEARS) * 100}%"></i>` : ""}</span><b>${lo === hi ? lo : `${lo} to ${hi}`} years</b></div><dl><dt>Size</dt><dd>${size}</dd><dt>Decisions</dt><dd>${asks}</dd></dl></article>`,
      )
      .join("")}</div>`,
  }) +
  chapterClose;
