/** What one more crew or two more bays would buy, over the ten years in model/night.ts. Shares its controls with the opening scene. */
import { simulate, STEP, STEPS, YEARS, type Lever, type Result } from "../model/night";
import { change, current, listen, people } from "./_lever";
import { $, fmt, range } from "./lib";

const WEEKS = 52;
const wait = (m: number) => (m < 90 ? `${Math.round(m)} min` : `${fmt(m / 60, 1)} h`);
const days = (n: number) => `${fmt(n)} ${Math.round(n) === 1 ? "day" : "days"}`;

/** Ten rows of 52 weeks, one path per tone, so 520 squares cost three elements. */
function weeks({ peak }: Result, bays: number) {
  const tones = { calm: "", full: "", over: "" };
  for (let y = 0; y < YEARS; y++)
    for (let w = 0; w < WEEKS; w++) {
      const from = y * 365 + w * 7;
      const most = Math.max(...peak.subarray(from, w === WEEKS - 1 ? (y + 1) * 365 : from + 7));
      tones[most > bays ? "over" : most > bays * 0.8 ? "full" : "calm"] += `M${w * 10 + 1} ${y * 10 + 1}h8v8h-8z`;
    }
  return `<svg class="weeks" viewBox="0 0 ${WEEKS * 10} ${YEARS * 10}" role="img" aria-label="Ten rows of 52 weeks. Red weeks had more people than bays on at least one day."><path class="calm" d="${tones.calm}"/><path class="full" d="${tones.full}"/><path class="over" d="${tones.over}"/></svg>`;
}
function waits({ waits: bins, slow, typical }: Result) {
  const top = Math.max(...bins);
  const at = (m: number) => `${Math.min(99, (m / STEP / STEPS) * 100)}%`;
  return `<div class="waits-chart" role="img" aria-label="Waits from the call to the door. Half are under ${wait(typical)}, and one in ten is over ${wait(slow)}."><div class="bars">${bins
    .map((n, i) => `<i class="${i * STEP >= slow ? "tail" : ""}" style="height:${n ? Math.max(1.5, (n / top) * 100) : 0}%"></i>`)
    .join("")}</div><span class="mark-line" style="left:${at(typical)}"><b>Half</b></span><span class="mark-line tail" style="left:${at(slow)}"><b>9 in 10</b></span><p class="axis"><span>0</span><span>1 h</span><span>2 h</span><span>3 h +</span></p></div>`;
}

export function view({ lever, result: r }: { lever: Lever; result: Result }) {
  const more = simulate({ ...lever, crews: lever.crews + 1 });
  const room = simulate({ ...lever, bays: lever.bays + 2 });
  const buy = (was: string, now: string, what: string, good: boolean) => `<p class="buy${good ? "" : " flat"}"><span>${what}</span><b>${was}</b><i aria-hidden="true"></i><b>${now}</b></p>`;
  return `<div class="staff-grid"><section><h4>From the call to the door</h4>${waits(r)}${buy(wait(r.slow), wait(more.slow), "One more crew: one call in ten waits longer than", r.slow - more.slow > 4)}</section>
<section><h4>The cooler, week by week</h4>${weeks(r, lever.bays)}<p class="week-key"><span class="calm">Room to spare</span><span class="full">Over 80% full</span><span class="over">More people than bays</span></p>${buy(days(r.over), days(room.over), "Two more bays: days a year over capacity", r.over - room.over >= 1)}</section></div>`;
}

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const { lever } = current();
  range(root, "crews", people, (v) => change({ crews: v })).set(lever.crews);
  range(root, "bays", (v) => `${v} bays`, (v) => change({ bays: v })).set(lever.bays);
  range(root, "calls", (v) => fmt(v), (v) => change({ calls: v })).set(lever.calls);
  const draw = () => {
    out.innerHTML = view(current());
  };
  listen(() => {
    for (const [name, v] of Object.entries(current().lever)) {
      const input = $<HTMLInputElement>(root, `[data-range="${name}"] input`);
      if (Number(input.value) === v) continue;
      input.value = String(v);
      input.dispatchEvent(new Event("input"));
    }
    draw();
  });
  draw();
}
