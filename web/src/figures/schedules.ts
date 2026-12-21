/** Two checks on the same three days: one adds up the daily counts, the other follows each person. Both are the project's own. */
import { stays, type Stay } from "../model/custody";
import { $, kernel, range, toggle } from "./lib";

export interface Lever {
  ambient: number;
  swap: boolean;
}
export const initial: Lever = { ambient: 30, swap: false };
export interface Answer {
  countPassed: boolean;
  days: [taken: number, released: number, inCare: number, cold: number][];
  passed: boolean;
  codes: number[];
  hours: number;
}
export const request = (l: Lever) => ({ op: "custody", ...l });

const HOURS = 72;
const pct = (h: number) => `${((h / HOURS) * 100).toFixed(3)}%`;
const DAYS = ["Day 1", "Day 2", "Day 3"];
const COLS = ["Taken in", "Released", "In care at day’s end", "Of those, refrigerated"];

const track = (s: Stay, late: boolean) => {
  const warm = s.cold - s.intake;
  const swapped = s.tag !== s.releasedAs;
  return `<div class="stay${late || swapped ? " bad" : ""}"><p class="stay-who">Person ${s.unit}<span>Tag ${s.tag}</span></p><div class="stay-track" role="img" aria-label="Person ${s.unit}: taken in at hour ${s.intake}${
    warm ? `, unrefrigerated for ${warm} hours` : ", refrigerated on arrival"
  }, released at hour ${s.release} under tag ${s.releasedAs}">
${warm ? `<span class="warm${late ? " over" : ""}" style="left:${pct(s.intake)};width:${pct(warm)}"><b>${warm} h</b></span>` : ""}<span class="cold" style="left:${pct(s.cold)};width:${pct(s.release - s.cold)}"></span><span class="out${swapped ? " swapped" : ""}" style="left:${pct(s.release)}">${s.releasedAs}</span></div></div>`;
};

export function view(l: Lever, a: Answer) {
  const late = a.codes.includes(122);
  const say = [
    ...(late ? [`<li><code>122</code>Person 3 spent ${a.hours} hours outside refrigeration. The limit is 24.</li>`] : []),
    ...(a.codes.includes(121) ? ["<li><code>121</code>Persons 1 and 2 left under each other’s tags.</li>"] : []),
  ];
  return `<div class="two-views"><div class="counts"><p class="view-name">What a daily count sees</p><table><thead><tr><th scope="col"><span class="sr">Measure</span></th>${DAYS.map((d) => `<th scope="col">${d}</th>`).join("")}</tr></thead><tbody>${COLS.map(
    (c, i) => `<tr><th scope="row">${c}</th>${a.days.map((d) => `<td>${d[i]}</td>`).join("")}</tr>`,
  ).join("")}</tbody></table><p class="call ${a.countPassed ? "ok" : "no"}">${a.countPassed ? "The totals add up. Nothing to report." : "The totals don’t add up."}</p></div>
<div class="persons"><p class="view-name">What the custody ledger sees</p><div class="stays"><div class="stay-days" aria-hidden="true">${DAYS.map((d) => `<span>${d}</span>`).join("")}</div>${stays(l.ambient, l.swap)
    .map((s) => track(s, late && s.unit === 3))
    .join("")}</div><ul class="call ${a.passed ? "ok" : "no"}">${say.join("") || "<li class='clean'>Every person was refrigerated in time and left under their own tag.</li>"}</ul></div></div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const ask = await kernel(root);
  const l: Lever = { ...initial };
  const draw = () => {
    out.innerHTML = view(l, ask<Answer>(request(l)));
  };
  range(root, "ambient", (v) => `${v} hours`, (v) => {
    l.ambient = v;
    draw();
  });
  toggle(root, "swap", (on) => {
    l.swap = on;
    draw();
  });
  draw();
}
