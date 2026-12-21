/** A funeral takes two stops: each light is a million residents, and each test of the atlas's road journeys puts some of them out. */
import { $, $$, fmt, picker, reduced } from "./lib";

/** From scripts/US_ATLAS.md, Service journeys: residents at 2020 Census block group centers, by road. */
export const RESIDENTS = 331_449_281;
type Tone = "ok" | "dim" | "warm" | "rose" | "ring";
export interface Step {
  id: string;
  name: string;
  /** Who this test puts out, and how many. */
  lost?: [tone: Tone, people: number, label: string];
  say: string;
}
export const steps: Step[] = [
  { id: "all", name: "Everyone", say: "Every resident of the 50 states and DC, placed at one of 238,437 census block group centers." },
  {
    id: "first",
    name: "Drive to a funeral home",
    lost: ["dim", 28_743_581, "have no listed funeral home within a ten-mile drive"],
    say: "Trips follow real roads, one-way streets included. In Socorro County, New Mexico, a listing 5.4 miles away on the map is 55.6 miles by road.",
  },
  {
    id: "second",
    name: "Go on to a cremation service",
    lost: ["warm", 88_696_176, "reach a funeral home, with no cremation service in the next 25 miles"],
    say: "Both legs have to fit together. The atlas finds 31,195,407 pairs of stops that do.",
  },
  {
    id: "listing",
    name: "Lose any one listing",
    lost: ["rose", 44_057_765, "have a trip that a single closure would end"],
    say: "In one Ohio neighborhood six funeral homes are in range, and all six need the same second stop.",
  },
  {
    id: "county",
    name: "Lose any one county",
    lost: ["ring", 92_864_272, "can take any one closure, but not the loss of one county"],
    say: "The atlas closes all 3,144 counties, one at a time. Without Harris County, Texas, six million people have no complete trip, and 1.7 million of them live somewhere else.",
  },
];
export const remaining = (at: number) => RESIDENTS - steps.slice(0, at + 1).reduce((sum, s) => sum + (s.lost?.[1] ?? 0), 0);
if (remaining(steps.length - 1) !== 77_087_487) throw Error("The journeys don’t add up to the atlas’s own count");

const LIGHTS = Math.round(RESIDENTS / 1e6);
/** The step that puts each light out, or one past the last if none does. The last lights in the grid go first. */
export const fates: number[] = (() => {
  const out = Array<number>(LIGHTS).fill(steps.length);
  for (let at = 1, end = LIGHTS; at < steps.length; at++) {
    const start = Math.round((remaining(at) / RESIDENTS) * LIGHTS);
    out.fill(at, start, end);
    end = start;
  }
  return out;
})();
const tone = (fate: number, at: number): Tone => (fate <= at ? steps[fate]!.lost![0] : "ok");
export const field = (at: number) => `<div class="people" aria-hidden="true">${fates.map((f) => `<i class="${tone(f, at)}"></i>`).join("")}</div>`;
const millions = (n: number) => `${fmt(n / 1e6, 1)} million`;
const holds = ["people", "can drive to a funeral home", "have a complete trip", "still have a trip after any single closure", "still have a trip after losing any county"];
export const legend = (at: number) =>
  `<p class="reach-left"><b>${millions(remaining(at))}</b><span>${holds[at]}</span></p>
<ul class="reach-key">${steps
    .slice(1, at + 1)
    .map(({ lost }) => `<li class="${lost![0]}"><i></i><p><b>${millions(lost![1])}</b> ${lost![2]}</p></li>`)
    .join("")}</ul><p class="reach-say">${steps[at]!.say}</p>`;
export const buttons = (at: number) => steps.map((s, i) => `<button type="button" data-pick="${s.id}" aria-pressed="${i === at}"><i>${i + 1}</i><span>${s.name}</span><b>${fmt(remaining(i) / 1e6)}M</b></button>`).join("");

export default function mount(root: HTMLElement) {
  const spots = $$(root, ".people i");
  const key = $(root, "[data-out]");
  let shown = $$(root, "[data-pick]").findIndex((b) => b.getAttribute("aria-pressed") === "true");
  picker(root, (id) => {
    const at = steps.findIndex((s) => s.id === id);
    fates.forEach((f, i) => {
      // Going forward, the lights go out one after another.
      const wait = f <= at && f > shown && !reduced ? (spots.length - i) * 4 : 0;
      spots[i]!.style.transitionDelay = `${wait}ms`;
      spots[i]!.className = tone(f, at);
    });
    shown = at;
    key.innerHTML = legend(at);
  });
}
