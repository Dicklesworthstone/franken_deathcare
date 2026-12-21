/** One first call as swim lanes: who acts at each step, and whether that step runs today. */
import { $, embedded, esc, picker, reveal } from "./lib";

export interface Step {
  id: string;
  who: "world" | "agent" | "person" | "kernel";
  name: string;
  text: string;
  leaves: string;
  state: "today" | "stand" | "design";
}
export const LANES: [Step["who"], string][] = [
  ["world", "The simulated world"],
  ["agent", "The agent"],
  ["person", "A person"],
  ["kernel", "The rules"],
];
const STATE = { today: "Runs today", stand: "Stand-in today", design: "In design" };

export function lanes(steps: Step[], on: string) {
  const row = (s: Step) => LANES.findIndex(([id]) => id === s.who);
  // The line runs through the numbered circles, a third of the way down each lane.
  const points = steps.map((s, i) => [i * 100 + 50, row(s) * 100 + 34] as const);
  const path = points.map(([x, y], i) => (i ? `C${points[i - 1]![0] + 50} ${points[i - 1]![1]} ${x - 50} ${y} ${x} ${y}` : `M${x} ${y}`)).join("");
  return `<div class="lanes" style="--steps:${steps.length}"><ul class="lane-names" aria-hidden="true">${LANES.map(([id, name]) => `<li class="${id}">${name}</li>`).join("")}</ul><svg viewBox="0 0 ${steps.length * 100} ${LANES.length * 100}" preserveAspectRatio="none" aria-hidden="true"><path d="${path}"/></svg><ol>${steps
    .map((s, i) => `<li class="${s.who}" style="--col:${i + 1};--row-at:${row(s) + 1}"><button type="button" data-pick="${s.id}" aria-pressed="${s.id === on}"><i aria-hidden="true">${i + 1}</i><span>${esc(s.name)}</span></button></li>`)
    .join("")}</ol></div>`;
}
export const view = (s: Step) =>
  `<div class="step ${s.who}"><div><p class="step-who">${LANES.find(([id]) => id === s.who)![1]}<span class="status ${s.state}">${STATE[s.state]}</span></p><h4>${esc(s.name)}</h4><p>${esc(s.text)}</p></div><p class="leaves"><span>What it leaves behind</span>${esc(s.leaves)}</p></div>`;

export default function mount(root: HTMLElement) {
  const steps = embedded<Step[]>(root, "steps");
  const out = $(root, "[data-out]");
  picker(root, (id) => {
    out.innerHTML = view(steps.find((s) => s.id === id)!);
    reveal(out);
  });
}
