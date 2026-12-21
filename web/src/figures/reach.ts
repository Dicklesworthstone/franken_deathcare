/** Ten miles, four ways: each light is a million residents, colored by what the atlas finds for them. */
import { $, $$, fmt, seg } from "./lib";

type Part = [tone: "ok" | "warm" | "ring" | "rose" | "dim", people: number, label: string];
export interface Test {
  name: string;
  parts: Part[];
  say: string;
}
/** From scripts/US_ATLAS.md: 331,449,281 residents at 2020 Census block group centers. */
export const RESIDENTS = 331_449_281;
export const tests: Record<string, Test> = {
  lists: {
    name: "Straight line",
    parts: [
      ["ok", 269_777_227, "Near a funeral home on both lists"],
      ["warm", 51_821_014, "Only on the Overture list"],
      ["ring", 836_157, "Only on OpenStreetMap"],
      ["dim", 9_014_883, "Near neither"],
    ],
    say: "The two public lists disagree about 52.7 million people. A single list would have hidden that.",
  },
  road: {
    name: "By road",
    parts: [
      ["ok", 302_705_700, "A listed funeral home within a ten-mile drive"],
      ["warm", 8_980_322, "Close on the map, over ten miles by road"],
      ["rose", 9_912_219, "Close on the map, and no route the model can confirm"],
      ["dim", 9_851_040, "More than ten miles away in a straight line"],
    ],
    say: "In Socorro County, New Mexico, one listing is 8.6 km away on the map and 89.5 km by road.",
  },
  shared: {
    name: "One second stop",
    parts: [
      ["rose", 34_400_000, "Several funeral homes nearby, all depending on one cremation listing"],
      ["ok", RESIDENTS - 34_400_000, "Everyone else"],
    ],
    say: "Counting nearby funeral homes makes these places look well served. Take away one cremation listing and every path within the limits goes with it.",
  },
  winter: {
    name: "A cold week",
    parts: [
      ["ok", 248_216_349, "Still within ten miles of a listing"],
      ["rose", 73_381_892, "Newly outside ten miles"],
      ["dim", 9_851_040, "Outside already"],
    ],
    say: "A what-if for January 22, 2025: it removes every listing whose nearest weather station had three straight days at or below freezing. No closures were observed.",
  },
};
for (const [id, t] of Object.entries(tests)) {
  const sum = t.parts.reduce((s, [, n]) => s + n, 0);
  if (sum !== RESIDENTS) throw Error(`The parts of "${id}" add up to ${sum}`);
}

const LIGHTS = Math.round(RESIDENTS / 1e6);
/** Rounds each part to whole lights, keeping the total exact. */
export function lights(t: Test): Part[0][] {
  const exact = t.parts.map(([, n]) => (n / RESIDENTS) * LIGHTS);
  const whole = exact.map(Math.floor);
  const order = exact.map((v, i) => [v - whole[i]!, i] as const).sort((a, b) => b[0] - a[0]);
  for (let left = LIGHTS - whole.reduce((a, b) => a + b, 0), k = 0; left > 0; left--, k++) whole[order[k]![1]]!++;
  return t.parts.flatMap(([tone], i) => Array<Part[0]>(whole[i]!).fill(tone));
}
export const field = (id: string) => `<div class="people" aria-hidden="true">${lights(tests[id]!).map((tone) => `<i class="${tone}"></i>`).join("")}</div>`;
export const legend = (id: string) =>
  `<ul class="reach-key">${tests[id]!.parts.map(([tone, n, label]) => `<li class="${tone}"><i></i><b>${n >= 1e6 ? `${fmt(n / 1e6, 1)} million` : fmt(n)}</b><span>${label}</span></li>`).join("")}</ul><p class="reach-say">${tests[id]!.say}</p>`;

export default function mount(root: HTMLElement) {
  const spots = $$(root, ".people i");
  const key = $(root, "[data-out]");
  seg(root, "test", (id) => {
    lights(tests[id]!).forEach((tone, i) => {
      spots[i]!.className = tone;
    });
    key.innerHTML = legend(id);
  });
}
