/** The CDC's weekly death counts as they were first reported, and what the project's kernel made of them the same day. */
import { $, embedded, fmt, kernel, loop, range, reduced, soon } from "./lib";

export interface Reports {
  /** The Saturday that ends the first week. */
  first: string;
  /** For each week, the count published one week later, two weeks later and so on. */
  rows: (number | null)[][];
  /** What the count had settled to at least 26 weeks later. */
  settled: (number | null)[];
}
/** Report ages the kernel works with, in weeks. */
const AGES = [1, 2, 3, 4, 6, 12];
/** Weeks of history it learns from, and weeks on the chart. */
const LEARN = 52;
const SHOWN = 26;

/** What was public on the day of report `now`: only counts already published by then. */
export const request = (d: Reports, now: number) => ({
  op: "nowcast",
  rows: Array.from({ length: Math.min(LEARN, now) }, (_, i) => {
    const week = now - Math.min(LEARN, now) + i;
    return { id: String(week), counts: AGES.map((age) => (age <= now - week ? d.rows[week]![age - 1]! : null)) };
  }),
});
export interface Answer {
  rows: { id: string; lag?: number; observed?: number; final?: number }[];
}
interface Week {
  week: number;
  reported: number;
  estimate: number;
  settled: number | null;
}
/** The kernel answers in the order of its text ids, so "99" comes after "104". */
export const weeks = (d: Reports, a: Answer): Week[] =>
  a.rows.flatMap((r) => (r.observed === undefined ? [] : [{ week: Number(r.id), reported: r.observed, estimate: r.final!, settled: d.settled[Number(r.id)]! }])).sort((x, y) => x.week - y.week);
/** The newest count published for a week by the day of report `now`. Some reports never came out. */
const published = (d: Reports, week: number, now: number) => d.rows[week]?.slice(0, now - week).findLast((v) => v !== null) ?? 0;

const saturday = (d: Reports, week: number) => new Date(Date.parse(`${d.first}T00:00:00Z`) + week * 7 * 864e5);
const day = (t: Date, year = false) => t.toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC", ...(year ? { year: "numeric" } : {}) });
export const reportDay = (d: Reports, now: number) => day(saturday(d, now), true);

/** The newest week with a report, on every date that allows a check: how far off the first report was, and how far off the estimate. */
export function score(d: Reports, ask: <T>(r: object) => T) {
  let [reported, estimated, n] = [0, 0, 0];
  for (let now = 40; now <= d.rows.length; now++) {
    const w = weeks(d, ask<Answer>(request(d, now))).at(-1);
    if (!w || w.week !== now - 1 || !w.settled) continue;
    reported += Math.abs(w.reported / w.settled - 1);
    estimated += Math.abs(w.estimate / w.settled - 1);
    n++;
  }
  return { reported: reported / n, estimated: estimated / n, n };
}
export type Score = ReturnType<typeof score>;

export function view(d: Reports, now: number, a: Answer, s: Score) {
  const list = weeks(d, a);
  const newest = list.at(-1)!;
  const [LO, HI] = [0, 80_000];
  const h = (v: number) => (((v - LO) / (HI - LO)) * 100).toFixed(2);
  const first = now - SHOWN;
  const x = (week: number) => (((week - first + 0.5) / SHOWN) * 100).toFixed(2);
  const window = Array.from({ length: SHOWN }, (_, i) => first + i).filter((w) => w >= 0);
  const guess = new Map(list.map((w) => [w.week, w.estimate]));
  const truth = window
    .filter((w) => d.settled[w])
    .map((w) => `${x(w)} ${(100 - Number(h(d.settled[w]!))).toFixed(2)}`);
  const off = newest.settled ? Math.abs(newest.estimate / newest.settled - 1) : undefined;
  return `<div class="cast"><div class="cast-chart"><div class="cast-plot" role="img" aria-label="Deaths by week as known on ${day(saturday(d, now), true)}. The newest week shows ${fmt(newest.reported)} reported and an estimate of ${fmt(newest.estimate)}."><div class="cast-grid" aria-hidden="true">${[20, 40, 60, 80].map((v) => `<i style="bottom:${h(v * 1000)}%"><span>${v}k</span></i>`).join("")}</div>${window
    .map((w) => `<div class="week" style="left:${x(w)}%">${guess.has(w) ? `<i class="est" style="height:${h(guess.get(w)!)}%"></i>` : ""}<i class="got" style="height:${h(published(d, w, now))}%"></i></div>`)
    .join("")}${truth.length > 1 ? `<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path d="M${truth.join("L")}"/></svg>` : ""}</div><div class="cast-axis" aria-hidden="true">${[0, 1, 2, 3, 4].map((i) => `<span style="left:${x(first + 2 + i * 5)}%">${day(saturday(d, first + 2 + i * 5))}</span>`).join("")}</div><p class="cast-key"><span class="got">Reported by that day</span><span class="est">The kernel’s estimate, that day</span><span class="true">What the count settled to, months later</span></p></div>
<div class="cast-out"><p class="micro">Week ending ${day(saturday(d, newest.week))}</p><dl><div class="got"><dt>${newest.week === now - 1 ? "First report" : "Newest report"}</dt><dd>${fmt(newest.reported)}</dd></div><div class="est"><dt>Kernel’s estimate</dt><dd>${fmt(newest.estimate)}</dd></div><div class="true"><dt>Settled count</dt><dd>${newest.settled ? fmt(newest.settled) : "Still coming in"}</dd></div></dl><p class="cast-off">${off === undefined ? "This week is too recent to have settled." : `Off by <b>${(off * 100).toFixed(1)}%</b>, from a report that had ${Math.round((newest.reported / newest.settled!) * 100)}% of the deaths.`}</p><div class="score"><p>Average miss over ${s.n} first reports</p><p class="got"><i style="--w:${s.reported * 100}%"></i><b>${Math.round(s.reported * 100)}%</b><span>as published</span></p><p class="est"><i style="--w:${s.estimated * 100}%"></i><b>${Math.round(s.estimated * 100)}%</b><span>with the kernel</span></p></div></div></div>`;
}

export const START = 107;
export default async function mount(root: HTMLElement) {
  const d = embedded<Reports>(root, "reports");
  const out = $(root, "[data-out]");
  const play = $<HTMLButtonElement>(root, "[data-play]");
  const ask = await kernel(root);
  const s = score(d, ask);
  let now = START;
  let playing = false;
  let owed = 0;
  const draw = soon(() => {
    out.innerHTML = view(d, now, ask<Answer>(request(d, now)), s);
  });
  const slider = range(root, "now", (v) => reportDay(d, v), (v) => {
    now = v;
    press(false);
    draw();
  });
  function press(on: boolean) {
    playing = on;
    play.setAttribute("aria-pressed", String(on));
    play.setAttribute("aria-label", on ? "Pause" : "Play the reports");
  }
  play.addEventListener("click", () => {
    if (now >= d.rows.length) now = LEARN;
    press(!playing);
  });
  if (reduced) play.hidden = true;
  loop(root, (dt) => {
    if (!playing) return;
    owed += dt;
    if (owed < 0.16) return;
    owed = 0;
    now++;
    slider.set(now);
    draw();
    if (now >= d.rows.length) press(false);
  });
  draw();
}
