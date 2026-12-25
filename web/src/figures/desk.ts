/** The first-call desk at night: how many people it takes before families stop hanging up. */
import { $, fmt, kernel, pendingResult, range } from "./lib";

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
const CALLERS = 50;
const target = 1 / CALLERS;
export const request = (l: Lever) => ({ op: "desk", ...l, most: MOST });

function pct(p: number) {
  if (p < 0.001) return "&lt;0.1%";
  if (p >= 0.1) return `${Math.round(p * 100)}%`;
  const shown = (p * 100).toFixed(1);
  // The highlight uses the unrounded probability. Preserve its side of the cutoff in the label.
  if (shown === "2.0" && p !== target) return p > target ? "&gt;2%" : "&lt;2%";
  return `${shown}%`;
}
export function view(l: Lever, a: Answer) {
  const [solo] = a.staffed;
  if (!solo || solo.people !== 1 || a.staffed.length !== MOST) throw Error("Missing staffing comparison");
  const enough = a.staffed.find((s) => s.hangsUp <= target);
  return `<ol class="desk">${a.staffed
    .map((s) => {
      const lost = Math.round(s.hangsUp * CALLERS);
      return `<li class="${s === enough ? "on" : ""}"><p><b>${s.people}</b>${s.people === 1 ? "person" : "people"} on the desk</p><div class="callers" aria-hidden="true">${Array.from({ length: CALLERS }, (_, i) => `<i${i < lost ? ' class="lost"' : ""}></i>`).join("")}</div><p class="lost-n"><b>${pct(s.hangsUp)}</b>hang up</p></li>`;
    })
    .join("")}</ol><p class="desk-say">${
    enough
      ? `With ${enough.people === 1 ? "one person" : `${enough.people} people`} answering, the estimated hang-up rate is at most 2%. With one person, the model predicts <b>${fmt(l.calls * 8 * solo.hangsUp, 1)} hang-ups</b> per eight-hour night.`
      : "With these settings, the estimated hang-up rate exceeds 2% even with five people."
  }</p>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const loading = pendingResult(root, kernel(root), "Calculating the queue for these settings…");
  const l: Lever = { ...initial };
  let draw = loading.changed;
  for (const [key, shown] of [
    ["calls", (v: number) => `${v} an hour`],
    ["minutes", (v: number) => `${v} min`],
    ["patience", (v: number) => `${v} min`],
  ] as const)
    range(root, key, shown, (v) => {
      l[key] = v;
      draw();
    });
  const ask = await loading.ready;
  draw = () => {
    out.innerHTML = view(l, ask<Answer>(request(l)));
  };
  draw();
}
