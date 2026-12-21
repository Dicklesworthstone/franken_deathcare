import { initial as coolerInitial, shown, view as coolerView } from "../figures/cooler";
import { initial as handInitial, view as handView } from "../figures/handoff";
import { view as scheduleView } from "../figures/schedules";
import { chapterClose, chapterOpen, figure, range, section, seg, toggle, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "custody",
  number: "03",
  label: "Custody",
  title: "Every person, *one at a time*.",
  thesis:
    "A person in the wrong place, under the wrong name, or left too long: daily totals can’t show any of those. The custody ledger follows each person, and it refuses a plan that puts one of them at risk, however much money the plan saves.",
  facts: [
    ["24 h", "default limit outside refrigeration"],
    ["40 °F", "or colder stops the clock"],
    ["2", "signatures to move one person"],
  ],
  sections: [
    ["counts", "Same totals, different nights"],
    ["cooler", "What a thermometer proves"],
    ["handoff", "Two signatures"],
  ],
  blurb: "A custody ledger that follows each person’s tag, place, temperature and clock, where a hand-off takes two signatures.",
  alt: "A cooler room at night with eleven of fourteen bays lit, beside the words: Every person, one at a time.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "counts",
    title: "Three schedules with *the same totals*.",
    kicker: "Four people pass through one cooler over three days. Switch between them: the daily count never changes, and the record of each person does.",
    body: figure({
      name: "schedules",
      todo: "Switch the schedule",
      kind: "live",
      source: "crates/fdcare-world/src/registers.rs",
      note: "Synthetic cases, from the fixture behind the project’s first custody gate. A check that only counts passes all three.",
      body: `<div class="controls">${seg("schedule", "Schedule", [["S0", "A good week"], ["S1", "A long wait"], ["S2", "Swapped tags"]], "S1")}</div><div data-out aria-live="polite">${scheduleView("S1")}</div>`,
    }),
  }) +
  section({
    id: "cooler",
    layout: "split",
    title: "A display that says 4.4 °C *may be too warm*.",
    kicker: "The clock stops at 40 °F, which is 4.44 °C. A display with one decimal place stands for a small range, and at 4.4 the top of that range is over the line. The ledger waits for a reading that settles it.",
    body: figure({
      name: "cooler",
      todo: "Set the reading and the hours",
      kind: "live",
      source: "crates/fdcare-world/src/custody.rs",
      note: "The 24-hour limit is the project’s strict default while the rules of each state are being read and checked.",
      body: `<div data-out aria-live="polite">${coolerView(coolerInitial)}</div><div class="controls grid">${range("temp", "Display", 28, 62, 1, coolerInitial.reading.tenths, shown(coolerInitial.reading))}${range("hours", "Hours since death", 0, 36, 1, coolerInitial.hours, `${coolerInitial.hours} h`)}${seg("scale", "Unit", [["C", "°C"], ["F", "°F"]], "C")}<div class="toggles">${toggle("reading", "Someone read it", true)}${toggle("fresh", "Read recently", true)}${toggle("calibrated", "Sensor calibrated", true)}</div></div>`,
    }),
  }) +
  section({
    id: "handoff",
    layout: "flip",
    title: "One signature *moves nobody*.",
    kicker: "People get lost between holders, when each believes the other has them. A transfer here needs a release and a receipt. If the second never comes, the ledger marks custody unknown and stops.",
    body: figure({
      name: "handoff",
      todo: "Sign for either side",
      kind: "live",
      source: "registries/interlocks.toml",
      body: `<div data-out>${handView(handInitial)}</div>`,
    }),
  }) +
  chapterClose;
