import { initial as coolerInitial, shown, view as coolerView } from "../figures/cooler";
import { initial as handInitial, view as handView } from "../figures/handoff";
import { view as scheduleView } from "../figures/schedules";
import { chapterClose, chapterOpen, figure, range, section, seg, toggle, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "custody",
  number: "3",
  label: "Custody",
  title: "Every person, *one at a time*.",
  thesis:
    "The worst failures in this business are a person in the wrong place, under the wrong name, or left too long. Daily totals can’t show any of those. The custody ledger follows each person’s tag, location, temperature and clock, and it refuses a plan that puts any one of them at risk, however much money the plan saves.",
  sections: [
    ["counts", "Same totals, different nights"],
    ["cooler", "What a thermometer proves"],
    ["handoff", "Two signatures"],
  ],
  blurb: "A custody ledger that follows each person’s tag, place, temperature and clock, where a hand-off takes two signatures.",
  card: { figure: "schedules", crop: ".persons", steps: [{ click: '[data-v="S1"]' }], headline: "Every person, *one at a time*.", line: "Three schedules with identical daily totals. In one, somebody waited 30 hours outside refrigeration." },
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "counts",
    title: "Three schedules with *the same totals*.",
    kicker: "Four people pass through one cooler over three days. Switch between the schedules and watch the table: it never changes.",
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
    kicker: "The simulation stops the holding clock at 40 °F or below, which is 4.44 °C. A display with one decimal place stands for a small range, and here the top of the range is over the line. The ledger waits for a reading that settles it.",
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
    layout: "split",
    title: "One signature *moves nobody*.",
    kicker: "People get lost between holders, when each believes the other has them. Here a transfer needs a release and a receipt. If the second never comes, the ledger says so and stops.",
    body: figure({
      name: "handoff",
      todo: "Sign for either side",
      kind: "live",
      source: "registries/interlocks.toml",
      body: `<div data-out>${handView(handInitial)}</div>`,
    }),
  }) +
  chapterClose;
