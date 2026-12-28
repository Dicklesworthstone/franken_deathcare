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
  title: "Six in the morning. *Try the Sim shift.*",
  thesis: `Five people arrived during a scripted night. Your shift, the audit and the terminal share a practice ledger in this tab. Restarting the shift restores its ${night.records} records. Each event also has a journal record. The planners below and the US map keep separate state.`,
  facts: [
    [String(night.entries.length), "scripted events before your shift"],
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
  blurb: "Try a scripted shift using a local WebAssembly ledger. A simulated human supplies the signatures. Restart to discard changes.",
  alt: "A brick funeral home at night with its windows lit and a van in the drive, with six example moves. The practice ledger refuses five and accepts a scripted Sim release.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "shift",
    title: "Take the *practice shift*.",
    kicker: "Try moving 1004 into the full cooler. A refusal leaves the ledger alone. After a move, open *Your choices* to review your attempts. For a release or a receipt, you play back a scripted human decision. This grants no legal authority and signs nothing outside the simulation.",
    body: figure({
      name: "shift",
      todo: "Pick a move",
      kind: "rust",
      source: "crates/fdcare-world/src/custody.rs",
      className: "bare",
      body: `${embed("codes", codes)}<div data-out>${shiftView(night, undefined, codes)}</div><button type="button" class="btn sm" data-restart disabled>${icon("redo")}Start the shift again</button>`,
    }),
  }) +
  section({
    id: "audit",
    title: "Now try to *cook the books*.",
    kicker: "These bytes come from your shift’s in-memory custody ledger. Editing them also affects the terminal. Restart the shift to restore the original night. Each record carries a checksum and the digest of the one before it, so a quiet edit breaks the chain.",
    body: figure({
      name: "audit",
      todo: "Press a byte, then check the books",
      kind: "rust",
      source: "crates/fdcare-ledger/src/ledger.rs",
      body: `${embed("bytes", bytes)}<div class="audit"><div><div data-bytes>${dump(bytes, false)}</div></div><div class="audit-side"><div class="audit-do"><button type="button" class="btn go" data-check="verify" disabled>${icon("shield")}Check the books</button><button type="button" class="btn" data-check="replay" disabled>${icon("redo")}Replay the night</button><button type="button" class="btn" data-check="mend" disabled>Undo my edits</button></div><div data-out aria-live="polite">${finding("preview")}</div></div></div>`,
    }),
  }) +
  section({
    id: "day",
    title: "The same finish can take *less gas*.",
    kicker: "Paperwork clears at different hours. Waiting a few minutes before one cycle can keep the retort warm for the next. For three to eight jobs on two modeled retorts, the planner minimizes finish time, then gas for that finish. Changing the schedule leaves your shift alone.",
    body: figure({
      name: "day",
      todo: "Shuffle the morning",
      kind: "rust",
      source: "crates/fdcare-world/src/ops/retort.rs",
      body: `<div class="controls line">${range("cases", "Cases today", 3, 8, 1, dayInitial.cases, String(dayInitial.cases))}${toggle("best", "Use the exact schedule", true)}<button type="button" class="btn sm" data-shuffle disabled>${icon("redo")}Another morning</button></div><div data-out aria-live="polite">${dayView(dayInitial, day)}</div>`,
    }),
  }) +
  duo(
    section({
      id: "trade",
      layout: "half",
      title: "Think you can *beat the solver*?",
      kicker: "Eight example cases, four in-house slots. Each case uses one slot and the partner can take all eight. Pick the four that save the most at these prices.",
      body: figure({
        name: "trade",
        todo: "Pick four to keep in house",
        kind: "rust",
        source: "crates/fdcare-world/src/ops/trade.rs",
        body: `<div data-out aria-live="polite">${tradeView([], ask<Trade>(tradeRequest), false)}</div><div class="fig-do"><button type="button" class="btn go sm" data-solve disabled>Show the solver’s answer</button><button type="button" class="btn sm" data-clear disabled>Clear</button></div>`,
      }),
    }),
    section({
      id: "desk",
      layout: "half",
      title: "How many people *answer at 2 am*?",
      kicker: "The Erlang A model assumes a steady call rate. Try different average call lengths and patience levels. Each row rounds the estimated hang-ups to the nearest call in 50.",
      body: figure({
        name: "desk",
        todo: "Set the night",
        kind: "rust",
        source: "crates/fdcare-world/src/ops/queues.rs",
        body: `<div class="controls stack">${range("calls", "Calls", 1, 20, 1, deskInitial.calls, `${deskInitial.calls} an hour`)}${range("minutes", "Average call length", 4, 30, 1, deskInitial.minutes, `${deskInitial.minutes} min`)}${range("patience", "Average caller patience", 1, 10, 1, deskInitial.patience, `${deskInitial.patience} min`)}</div><div data-out aria-live="polite">${deskView(deskInitial, ask<Desk>(deskRequest(deskInitial)))}</div>`,
      }),
    }),
  ) +
  chapterClose;
if (cases.length <= SLOTS) throw Error("The solver needs a choice to make");
