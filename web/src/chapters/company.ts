import { need, refusals } from "../data";
import { dump, finding } from "../figures/audit";
import { initial as dayInitial, request as dayRequest, view as dayView, type Answer as Day } from "../figures/day";
import { initial as deskInitial, request as deskRequest, view as deskView, type Answer as Desk } from "../figures/desk";
import { view as shiftView, type Codes } from "../figures/shift";
import { cases, request as tradeRequest, SLOTS, view as tradeView, type Answer as Trade } from "../figures/trade";
import { ask, company, night } from "../kernel";
import { moves } from "../model/shift";
import { chapterClose, chapterOpen, duo, embed, figure, icon, range, section, toggle, type Chapter } from "../parts";

/** The same company the reader's browser builds, with every move tried once, so the page knows each code's name in advance. */
const trial = company();
const codes: Codes = {};
const learn = (code: number) => {
  codes[code] = need(refusals.find((x) => x.code === code), `refusal ${code}`).name;
};
for (const m of moves) {
  const e = trial.move(m.id);
  // A move that goes through changes the answers after it, so the next one gets a fresh six o'clock.
  if (e.ok) trial.restart();
  else learn(e.code!);
}
export const bytes = company().peek();
export const day = ask<Day>(dayRequest(dayInitial));
const refused = Object.keys(codes).length;
// Two more only come up once another move has gone through.
[120, 124].forEach(learn);

export const chapter: Chapter = {
  id: "company",
  number: "02",
  label: "Company",
  title: "It’s six in the morning. *You have the keys.*",
  thesis: `Five people came in overnight. The cooler is full, a relative has objected, one tag doesn’t match and nobody signed for the last van. Everything below runs the project’s own Rust, compiled for your browser. Make a move and the engine answers.`,
  facts: [
    [String(night.entries.length), "ledger entries since six last night"],
    [String(moves.length), "moves to try"],
    [String(refused), "kinds of refusal waiting for you"],
    [String(day.evaluated.toLocaleString("en-US")), "eligible job orders for one crematory day"],
  ],
  sections: [
    ["shift", "Take the shift"],
    ["audit", "Tamper with the books"],
    ["day", "Plan the crematory"],
    ["trade", "Beat the solver"],
    ["desk", "Staff the phones"],
  ],
  blurb: "Take over a funeral company at six in the morning. Every move goes to the project’s own Rust engine, running in your browser.",
  alt: "A brick funeral home at night with its windows lit and a van in the drive, beside the words: It’s six in the morning. You have the keys. Below are six moves: five refused with a code, one allowed.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "shift",
    title: "Run it for *five minutes*.",
    kicker: "Try the reckless ones first. Each refusal comes from the engine with a code and a reason, and a refused move leaves the ledger exactly as it was.",
    body: figure({
      name: "shift",
      todo: "Pick a move",
      kind: "rust",
      source: "crates/fdcare-world/src/custody.rs",
      className: "bare",
      body: `${embed("codes", codes)}<div data-out>${shiftView(night, [], codes)}</div><button type="button" class="btn sm" data-restart>${icon("redo")}Start the shift again</button>`,
    }),
  }) +
  section({
    id: "audit",
    title: "Now try to *cook the books*.",
    kicker: "These bytes are the custody ledger from your shift, as they sit on disk. Each record carries a checksum and the digest of the one before it, so a quiet edit breaks the chain.",
    body: figure({
      name: "audit",
      todo: "Press a byte, then check the books",
      kind: "rust",
      source: "crates/fdcare-ledger/src/ledger.rs",
      body: `${embed("bytes", bytes)}<div class="audit"><div><div data-bytes>${dump(bytes)}</div></div><div class="audit-side"><div class="audit-do"><button type="button" class="btn go" data-check="verify">${icon("shield")}Check the books</button><button type="button" class="btn" data-check="replay">${icon("redo")}Replay the night</button><button type="button" class="btn" data-check="mend" disabled>Undo my edits</button></div><div data-out aria-live="polite">${finding("idle")}</div></div></div>`,
    }),
  }) +
  section({
    id: "day",
    title: "The same finish can take *less gas*.",
    kicker: "Paperwork clears at different hours. Waiting a few minutes before one cycle can keep the retort warm for the next. The planner finds the earliest finish, then the least gas for that finish. An operator decides when to start each cycle.",
    body: figure({
      name: "day",
      todo: "Shuffle the morning",
      kind: "rust",
      source: "crates/fdcare-world/src/ops/retort.rs",
      body: `<div class="controls line">${range("cases", "Cases today", 3, 8, 1, dayInitial.cases, String(dayInitial.cases))}${toggle("best", "Use the exact schedule", true)}<button type="button" class="btn sm" data-shuffle>${icon("redo")}Another morning</button></div><div data-out aria-live="polite">${dayView(dayInitial, day)}</div>`,
    }),
  }) +
  duo(
    section({
      id: "trade",
      layout: "half",
      title: "Think you can *beat the solver*?",
      kicker: "A busy day, eight cases and room for four. Keep the ones that save the most and send the rest to a partner.",
      body: figure({
        name: "trade",
        todo: "Pick four to keep in house",
        kind: "rust",
        source: "crates/fdcare-world/src/ops/trade.rs",
        body: `<div data-out aria-live="polite">${tradeView([], ask<Trade>(tradeRequest), false)}</div><div class="fig-do"><button type="button" class="btn go sm" data-solve>Show the solver’s answer</button><button type="button" class="btn sm" data-clear>Clear</button></div>`,
      }),
    }),
    section({
      id: "desk",
      layout: "half",
      title: "How many people *answer at 2 am*?",
      kicker: "A family that can’t get through calls somebody else. Set the night and see how many hang up.",
      body: figure({
        name: "desk",
        todo: "Set the night",
        kind: "rust",
        source: "crates/fdcare-world/src/ops/queues.rs",
        body: `<div class="controls stack">${range("calls", "Calls", 1, 20, 1, deskInitial.calls, `${deskInitial.calls} an hour`)}${range("minutes", "Time on each call", 4, 30, 1, deskInitial.minutes, `${deskInitial.minutes} min`)}${range("patience", "A caller will hold for", 1, 10, 1, deskInitial.patience, `${deskInitial.patience} min`)}</div><div data-out aria-live="polite">${deskView(deskInitial, ask<Desk>(deskRequest(deskInitial)))}</div>`,
      }),
    }),
  ) +
  chapterClose;
if (cases.length <= SLOTS) throw Error("The solver needs a choice to make");
