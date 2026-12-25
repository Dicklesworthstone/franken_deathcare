import { initial as coolerInitial, shown, view as coolerView } from "../figures/cooler";
import { initial, request, view as scheduleView, type Answer } from "../figures/schedules";
import { view as liftView } from "../figures/lift";
import { ask } from "../kernel";
import { chapterClose, chapterOpen, figure, range, section, seg, toggle, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "custody",
  number: "04",
  label: "Custody",
  title: "Every person, *one at a time*.",
  thesis:
    "Totals can look perfect on the day two people were swapped. The custody ledger follows each person’s tag, place, temperature and clock, and refuses any plan that puts one of them at risk, however much money the plan saves.",
  facts: [
    ["24 h", "holding limit in this simulation"],
    ["40 °F", "upper bound for a qualifying reading"],
    ["2", "signatures to move one person"],
    ["0", "harm a plan may trade for savings"],
  ],
  sections: [
    ["counts", "What the totals miss"],
    ["cooler", "What a thermometer proves"],
    ["lift", "Getting to the top bay"],
  ],
  blurb: "A custody ledger that follows each person’s tag, place, temperature and clock, and catches what daily totals can’t.",
  alt: "A tray rolling off a scissor lift into the top bay of a refrigerator, beside the words: Every person, one at a time. A chart shows one person spending 30 hours outside refrigeration.",
};

export const render = () =>
  chapterOpen(chapter) +
  section({
    id: "counts",
    title: "What can *daily totals* miss?",
    kicker: "Four people pass through one cooler over three days. Person 3 reaches refrigeration at hour 36. Change the intake time or swap two wristbands. A balanced count can hide either a missed deadline or a tag mismatch.",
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
    kicker: "A thermometer rounds to one decimal place. At 4.4 °C, part of the range is above 40 °F. Try 4.3 °C, then move the first reading from hour 24 to hour 25.",
    body: figure({
      name: "cooler",
      todo: "Set the first reading and the hours",
      kind: "live",
      source: "crates/fdcare-world/src/custody.rs",
      note: "This example starts the Sim clock at intake. Switching units converts the same reading. Move the temperature slider to take a new reading.",
      body: `<div data-out aria-live="polite">${coolerView(coolerInitial)}</div><div class="controls grid">${range("temp", "Display", 28, 62, 1, coolerInitial.reading.tenths, shown(coolerInitial.reading))}${range("hours", "Hours since intake", 0, 36, 1, coolerInitial.hours, `${coolerInitial.hours} h`)}${seg("scale", "Unit", [["C", "°C"], ["F", "°F"]], "C", true)}<div class="toggles">${toggle("reading", "Someone read it", true)}${toggle("fresh", "Read recently", true)}${toggle("calibrated", "Sensor calibrated", true)}</div></div>`,
    }),
  }) +
  section({
    id: "lift",
    title: "Getting somebody *to bay 6*.",
    kicker: "Every move between places is an entry in the ledger. This is what one looks like in the room: the lift comes up beside the top bay, waits for the door, docks, and rolls the tray across. Warm air gets in while the door is open, and the compressor answers it.",
    body: figure({
      name: "lift",
      todo: "Send the tray up, and look at how it gets there",
      kind: "rust",
      source: "web/works/src/cooler.rs",
      note: "The scissor arms, the ram and its pressure, the swing of the door and the refrigeration cycle all come from one engine built on [FrankenSim](https://frankensim.org/).",
      body: liftView(),
    }),
  }) +
  chapterClose;
