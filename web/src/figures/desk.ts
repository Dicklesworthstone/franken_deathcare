/** The first-call desk at night: how many people it takes before families stop hanging up. */
import { $, fmt, kernel, range } from "./lib";

export interface Lever {
  /** Calls an hour, minutes to handle one, and minutes a caller will hold. */
  calls: number;
  minutes: number;
  patience: number;
}
export const initial: Lever = { calls: 6, minutes: 14, patience: 2 };
interface Staffed {
  people: number;
  waits: number;
  hangsUp: number;
}
export interface Answer {
  staffed: Staffed[];
}
const MOST = 5;
export const request = (l: Lever) => ({ op: "desk", ...l, most: MOST });

const pct = (p: number) => (p < 0.001 ? "<0.1%" : p < 0.1 ? `${(p * 100).toFixed(1)}%` : `${Math.round(p * 100)}%`);
export function view(l: Lever, a: Answer) {
  const lost = (s: Staffed) => s.hangsUp * 100;
  const enough = a.staffed.find((s) => s.hangsUp <= 0.02);
  return `<ol class="desk">${a.staffed
    .map((s) => {
      const n = Math.round(lost(s));
      return `<li class="${s === enough ? "on" : ""}"><p><b>${s.people}</b>${s.people === 1 ? "person" : "people"} on the desk</p><div class="callers" aria-hidden="true">${Array.from({ length: 50 }, (_, i) => `<i${i < Math.round(n / 2) ? ' class="lost"' : ""}></i>`).join("")}</div><p class="lost-n"><b>${pct(s.hangsUp)}</b>hang up</p></li>`;
    })
    .join("")}</ol><p class="desk-say">${
    enough
      ? `With ${enough.people === 1 ? "one person" : `${enough.people} people`} answering, fewer than one family in fifty gives up. One person alone would lose <b>${fmt(l.calls * 8 * a.staffed[0]!.hangsUp, 1)} calls</b> in an eight-hour night.`
      : "At this volume even five people lose more than one family in fifty."
  }</p>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const ask = await kernel(root);
  const l: Lever = { ...initial };
  const draw = () => {
    out.innerHTML = view(l, ask<Answer>(request(l)));
  };
  for (const [key, shown] of [
    ["calls", (v: number) => `${v} an hour`],
    ["minutes", (v: number) => `${v} min`],
    ["patience", (v: number) => `${v} min`],
  ] as const)
    range(root, key, shown, (v) => {
      l[key] = v;
      draw();
    });
  draw();
}
