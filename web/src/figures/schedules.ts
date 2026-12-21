/** Three schedules whose daily counts are identical. Only the per-person record tells them apart. */
import { daily, findings, schedules, type ScheduleId, type Stay } from "../model/custody";
import { $, seg } from "./lib";

const HOURS = 72;
const pct = (h: number) => `${((h / HOURS) * 100).toFixed(3)}%`;
const DAYS = ["Day 1", "Day 2", "Day 3"];
const COLS = ["Taken in", "Released", "In care at day’s end", "Of those, refrigerated"];

const track = (s: Stay, bad: { warm: boolean; tag: boolean }) => {
  const warm = s.cold > s.intake;
  return `<div class="stay${bad.warm || bad.tag ? " bad" : ""}"><p class="stay-who">Person ${s.unit}<span>Tag ${s.tag}</span></p><div class="stay-track" role="img" aria-label="Person ${s.unit}: taken in at hour ${s.intake}${
    warm ? `, unrefrigerated for ${s.cold - s.intake} hours` : ", refrigerated on arrival"
  }, released at hour ${s.release} under tag ${s.releasedAs}">
${warm ? `<span class="warm${bad.warm ? " over" : ""}" style="left:${pct(s.intake)};width:${pct(s.cold - s.intake)}"><b>${s.cold - s.intake} h</b></span>` : ""}<span class="cold" style="left:${pct(s.cold)};width:${pct(s.release - s.cold)}"></span><span class="out${bad.tag ? " swapped" : ""}" style="left:${pct(s.release)}">${s.releasedAs}</span></div></div>`;
};

export function view(id: ScheduleId) {
  const stays = schedules[id];
  const found = findings(stays);
  const say = found.length
    ? found.map((f) =>
        f.code === 122
          ? `<li><code>122</code>Person ${f.unit} spent ${f.hours} hours outside refrigeration. The limit is 24.</li>`
          : `<li><code>121</code>Person ${f.unit} was released under someone else’s tag.</li>`,
      )
    : ["<li class='clean'>Every person was refrigerated in time and left under their own tag.</li>"];
  return `<div class="two-views"><div class="counts"><p class="view-name">What a daily count sees</p><table><thead><tr><th scope="col"><span class="sr">Measure</span></th>${DAYS.map((d) => `<th scope="col">${d}</th>`).join("")}</tr></thead><tbody>${COLS.map(
    (c, i) => `<tr><th scope="row">${c}</th>${daily(stays).map((d) => `<td>${d[i]}</td>`).join("")}</tr>`,
  ).join("")}</tbody></table><p class="call ok">The totals add up. Nothing to report.</p></div>
<div class="persons"><p class="view-name">What the custody ledger sees</p><div class="stays"><div class="stay-days" aria-hidden="true">${DAYS.map((d) => `<span>${d}</span>`).join("")}</div>${stays
    .map((s) => track(s, { warm: found.some((f) => f.unit === s.unit && f.code === 122), tag: found.some((f) => f.unit === s.unit && f.code === 121) }))
    .join("")}</div><ul class="call ${found.length ? "no" : "ok"}">${say.join("")}</ul></div></div>`;
}

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  seg(root, "schedule", (v) => {
    out.innerHTML = view(v as ScheduleId);
  });
}
