/** Two checks on the same three days: one adds up the daily counts, the other follows each person. Both are the project's own. */
import { clockDays, stays, type DayCounts, type Stay } from "../model/custody";
import { $, kernel, pendingResult, range, toggle } from "./lib";

export interface Lever {
  ambient: number;
  swap: boolean;
}
export const initial: Lever = { ambient: 30, swap: false };
export interface Answer {
  countPassed: boolean;
  days: DayCounts[];
  passed: boolean;
  codes: number[];
  hours: number;
}
export const request = (l: Lever) => ({ op: "custody", ...l });

const HOURS = 72;
const pct = (h: number) => `${((h / HOURS) * 100).toFixed(3)}%`;
const DAYS = ["Day 1", "Day 2", "Day 3"];
const COLS = ["Taken in", "Released", "In care at day’s end", "Of those, refrigerated"];
const duration = (hours: number) => hours === 1 ? "1 hour" : `${hours} hours`;

const track = (s: Stay, late: boolean) => {
  const warm = s.cold - s.intake;
  const swapped = s.tag !== s.releasedAs;
  return `<div class="stay${late || swapped ? " bad" : ""}"><p class="stay-who">Person ${s.unit}<span>Tag ${s.tag}</span></p><div class="stay-track" role="img" aria-label="Person ${s.unit}: taken in at hour ${s.intake}${
    warm ? `, unrefrigerated for ${duration(warm)}` : ", refrigerated on arrival"
  }, released at hour ${s.release} under tag ${s.releasedAs}">
${warm ? `<span class="warm${late ? " over" : ""}" style="left:${pct(s.intake)};width:${pct(warm)}"><b>${warm} h</b></span>` : ""}<span class="cold" style="left:${pct(s.cold)};width:${pct(s.release - s.cold)}"></span><span class="out${swapped ? " swapped" : ""}" style="left:${pct(s.release)}">${s.releasedAs}</span></div></div>`;
};

export function view(l: Lever, a: Answer) {
  const people = stays(l.ambient, l.swap);
  const days = clockDays(people);
  const third = people.find((s) => s.unit === 3);
  if (!third) throw Error("Missing intake for Person 3");
  const { intake } = third;
  const matches = a.days.length === days.length && days.every((row, i) => row.every((count, k) => count === a.days[i]![k]));
  const counts = !a.countPassed
    ? "The engine’s grouped counts failed the balance check."
    : matches
      ? "These counts match the engine’s groups. Totals alone cannot check the tags or the 24-hour limit."
      : `The engine keeps the original intake groups (${a.days.map(([taken]) => taken).join(", ")}). The table follows the clock. Person 3 arrives at hour ${intake} on day ${1 + Math.floor(intake / 24)}.`;
  const late = a.codes.includes(122);
  const say = [
    ...(late ? [`<li><code>122</code>Person 3 spent ${a.hours} hours outside refrigeration. The limit is 24.</li>`] : []),
    ...(a.codes.includes(121) ? ["<li><code>121</code>Persons 1 and 2 left under each other’s tags.</li>"] : []),
  ];
  return `<div class="two-views"><div class="counts"><p class="view-name">Totals by 24-hour day</p><table aria-label="Daily counts from the timeline"><thead><tr><th scope="col"><span class="sr">Measure</span></th>${DAYS.map((d) => `<th scope="col">${d}</th>`).join("")}</tr></thead><tbody>${COLS.map(
    (c, i) => `<tr><th scope="row">${c}</th>${days.map((d) => `<td>${d[i]}</td>`).join("")}</tr>`,
  ).join("")}</tbody></table><p class="call ${a.countPassed && matches ? "ok" : "no"}">${counts}</p></div>
<div class="persons"><p class="view-name">What the custody ledger sees</p><div class="stays"><div class="stay-days" aria-hidden="true">${DAYS.map((d) => `<span>${d}</span>`).join("")}</div>${people
    .map((s) => track(s, late && s.unit === 3))
    .join("")}</div><ul class="call ${a.passed ? "ok" : "no"}">${say.join("") || (a.passed ? "<li class='clean'>Every person was refrigerated in time and left under their own tag.</li>" : "<li>The individual check failed.</li>")}</ul></div></div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const loading = pendingResult(root, kernel(root), "Checking the times and tags…");
  const l: Lever = { ...initial };
  let draw = loading.changed;
  range(root, "ambient", duration, (v) => {
    l.ambient = v;
    draw();
  });
  toggle(root, "swap", (on) => {
    l.swap = on;
    draw();
  });
  const ask = await loading.ready;
  draw = () => {
    out.innerHTML = view(l, ask<Answer>(request(l)));
  };
  draw();
}
