import { current, start } from "../figures/_lever";
import { lanes, view as stepView, type Step } from "../figures/firstcall";
import { view as staffView } from "../figures/staffing";
import { planUrl } from "../layout";
import { chapterClose, chapterOpen, embed, figure, range, section, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "company",
  number: "01",
  label: "Company",
  title: "Practice on *synthetic people* first.",
  thesis:
    "A bad staffing rule or a rushed trust decision lands on a family. FrankenDeathcare lets an operator try the decision on generated cases, over ten years or eighty, and read what happened to each one.",
  facts: [
    ["3", "kinds of company to simulate"],
    ["10 to 80", "years in a run"],
    ["0", "real people in the data"],
  ],
  sections: [
    ["staffing", "Staff it"],
    ["first-call", "A first call at 02:10"],
    ["horizon", "Minutes to decades"],
  ],
  blurb: "Try staffing, cooler, preneed and capital decisions on synthetic cases before any family depends on them.",
  alt: "A model funeral home at night with its rooms open to view, beside the words: Practice on synthetic people first.",
};

export const steps: Step[] = [
  { id: "call", who: "world", name: "The phone rings", state: "stand", text: "A hospice nurse reports a death at 02:10. The world opens a case for a synthetic person.", leaves: "A case, under a key that holds no name" },
  { id: "crew", who: "agent", name: "Books a crew and a van", state: "stand", text: "Dispatch is ordinary operations, so the agent does it alone. It reads which crews, vans and cooler bays are free.", leaves: "A reservation, and the snapshot it was planned on" },
  { id: "packet", who: "agent", name: "Prepares two packets", state: "design", text: "Accepting the case and transferring custody are both reserved. The agent collects what each one needs and stops there.", leaves: "Two unsigned packets, each with a digest of its contents" },
  { id: "accept", who: "person", name: "A director accepts the case", state: "stand", text: "In simulation, a model of a human plays the director and takes a realistic time to answer. If the packet changes afterwards, the signature no longer applies.", leaves: "A human act bound to that exact packet" },
  { id: "hand", who: "person", name: "Two people sign the hand-off", state: "today", text: "The nurse’s side releases and the crew’s side receives. Custody moves when both signatures carry the same tag.", leaves: "One transfer in the custody ledger, with two signers" },
  { id: "clock", who: "kernel", name: "The holding clock starts", state: "today", text: "It counts from the recorded time of death. A calibrated reading from the right cooler can stop it. A thermostat setting can’t.", leaves: "A deadline that every later plan has to meet" },
  { id: "receipt", who: "kernel", name: "The night can be replayed", state: "today", text: "Running the certified commands again reproduces the output digest exactly, so anyone can check what the agent saw and did.", leaves: "A receipt that names every input" },
];

/* ---------- Minutes to decades, on a logarithmic axis ---------- */
const [MINUTE, HOUR, DAY, YEAR] = [1, 60, 1440, 525_600];
const LAST = 100 * YEAR;
const along = (minutes: number) => (Math.log(minutes) / Math.log(LAST)) * 100;
type Row = [tone: "agent" | "rule" | "world", name: string, from: number, to: number, shown: string, what: string];
const horizons: Row[] = [
  ["agent", "Send a crew", MINUTE, 20 * MINUTE, "minutes", "Which crew, which van, which bay"],
  ["rule", "Refrigerate", MINUTE, 24 * HOUR, "24 hours", "The project’s default holding limit"],
  ["rule", "Wait before cremation", MINUTE, 48 * HOUR, "48 hours", "Texas, unless an official waives it"],
  ["rule", "Deposit preneed money", MINUTE, 30 * DAY, "30 days", "From the payment to the trust, in Texas"],
  ["rule", "Honor a preneed contract", MINUTE, 10 * YEAR, "about 10 years", "The average reported by the largest operator"],
  ["world", "Simulate a city cluster", MINUTE, 10 * YEAR, "10 years", "8 to 15 homes, 2 to 4 cemeteries, one crematory. Month 12"],
  ["world", "Simulate a cemetery", 30 * YEAR, 80 * YEAR, "30 to 80 years", "150 to 250 acres, a care trust, partly paper records. Month 18"],
  ["world", "Simulate a public company", 10 * YEAR, 20 * YEAR, "10 to 20 years", "Several regions across the US and Canada. Month 24"],
];
const marks: [number, string][] = [[HOUR, "hour"], [DAY, "day"], [30 * DAY, "month"], [YEAR, "year"], [10 * YEAR, "decade"]];
const horizon = `<div class="horizon-chart panel reveal"><div class="axis" aria-hidden="true">${marks.map(([m, name]) => `<span style="left:${along(m).toFixed(2)}%">${name}</span>`).join("")}</div><ul>${horizons
  .map(([tone, name, from, to, shown, what]) => {
    const [a, b] = [along(from), along(to)];
    return `<li class="${tone}"><p><b>${name}</b><span>${what}</span></p><div class="track"><i style="left:0;width:${b.toFixed(2)}%${from > MINUTE ? `;--solid:${((a / b) * 100).toFixed(1)}%` : ""}"></i><em style="left:${b.toFixed(2)}%">${shown}</em></div></li>`;
  })
  .join("")}</ul><p class="keys"><span class="agent">The agent decides</span><span class="rule">A rule or contract sets it</span><span class="world">A world in the plan, with its target month</span></p></div>`;

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "staffing",
    title: "What does *one more crew* buy?",
    kicker: "Every setting replays the same ten years of calls, so a change in the answer comes from the change you made. Crews are idle most of the day because two calls can still land in the same hour.",
    body: figure({
      name: "staffing",
      todo: "Move a slider",
      kind: "live",
      note: "Invented inputs: five kinds of place, 14 to 38 minutes away, and a median stay of 3.2 days. The scene at the top of the page uses the same settings. The project’s own company simulation is still being built.",
      body: `<div class="controls thirds">${range("crews", "Crews on call", 1, 4, 1, start.crews, `${start.crews} crews`)}${range("bays", "Cooler bays", 4, 24, 1, start.bays, `${start.bays} bays`)}${range("calls", "Calls a year", 200, 1500, 50, start.calls, String(start.calls))}</div><div data-out aria-live="polite">${staffView(current())}</div>`,
    }),
  }) +
  section({
    id: "first-call",
    title: "A first call at *02:10*.",
    kicker: "Seven steps from the first ring to the receipt, in the lane of whoever acts. Stand-ins use a simple substitute in today’s demonstration.",
    more: ["Worked journeys in the plan", planUrl],
    body: figure({
      name: "firstcall",
      todo: "Walk through the night",
      kind: "example",
      source: "crates/fdcare-runtime/lab/skeleton_m0.rs",
      body: `${embed("steps", steps)}${lanes(steps, "crew")}<div data-out aria-live="polite">${stepView(steps[1]!)}</div>`,
    }),
  }) +
  section({
    id: "horizon",
    title: "From twenty minutes to *eighty years*.",
    kicker: "The same company answers a phone tonight and owes care to a grave in 2106. Each mark to the right is a longer promise.",
    body: horizon,
  }) +
  chapterClose;
