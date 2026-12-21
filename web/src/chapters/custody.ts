import { initial as coolerInitial, shown, view as coolerView } from "../figures/cooler";
import { initial, request, view as scheduleView, type Answer } from "../figures/schedules";
import { ask } from "../kernel";
import { chapterClose, chapterOpen, figure, range, section, seg, toggle, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "custody",
  number: "03",
  label: "Custody",
  title: "Every person, *one at a time*.",
  thesis:
    "Totals can look perfect on the day two people were swapped. The custody ledger follows each person’s tag, place, temperature and clock, and refuses any plan that puts one of them at risk, however much money the plan saves.",
  facts: [
    ["24 h", "longest anyone may be out of refrigeration"],
    ["40 °F", "or colder stops the clock"],
    ["2", "signatures to move one person"],
    ["0", "harm a plan may trade for savings"],
  ],
  sections: [
    ["counts", "What the totals miss"],
    ["cooler", "What a thermometer proves"],
  ],
  blurb: "A custody ledger that follows each person’s tag, place, temperature and clock, and catches what daily totals can’t.",
  alt: "A cooler room at night with eleven of fourteen bays lit, beside the words: Every person, one at a time. A chart shows one person spending 30 hours outside refrigeration.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "counts",
    title: "The totals say *everything is fine*.",
    kicker: "Four people pass through one cooler over three days. Leave somebody outside for thirty hours, or swap two wristbands. The daily report never changes.",
    body: figure({
      name: "schedules",
      todo: "Make something go wrong",
      kind: "rust",
      source: "crates/fdcare-world/src/custody.rs",
      body: `<div class="controls line">${range("ambient", "Person 3 waits outside the cooler for", 1, 30, 1, initial.ambient, `${initial.ambient} hours`)}${toggle("swap", "Swap two wristbands", initial.swap)}</div><div data-out aria-live="polite">${scheduleView(initial, ask<Answer>(request(initial)))}</div>`,
    }),
  }) +
  section({
    id: "cooler",
    layout: "split",
    title: "A display that says 4.4\u00a0°C *may be too warm*.",
    kicker: "The clock stops at 40 °F, which is 4.44 °C. A display with one decimal place stands for a small range, and at 4.4 the top of that range is over the line. The ledger waits for a reading that settles it.",
    body: figure({
      name: "cooler",
      todo: "Set the reading and the hours",
      kind: "live",
      source: "crates/fdcare-world/src/custody.rs",
      body: `<div data-out aria-live="polite">${coolerView(coolerInitial)}</div><div class="controls grid">${range("temp", "Display", 28, 62, 1, coolerInitial.reading.tenths, shown(coolerInitial.reading))}${range("hours", "Hours since death", 0, 36, 1, coolerInitial.hours, `${coolerInitial.hours} h`)}${seg("scale", "Unit", [["C", "°C"], ["F", "°F"]], "C")}<div class="toggles">${toggle("reading", "Someone read it", true)}${toggle("fresh", "Read recently", true)}${toggle("calibrated", "Sensor calibrated", true)}</div></div>`,
    }),
  }) +
  chapterClose;
