/** Replay the national revision table by issue week. Saturdays label the weeks. */
import { engine, type Ask } from "../client/engine";
import { spread } from "./_frames";
import { $, embedded, kernel, loop, range, reduced, soon } from "./lib";

export type Count = number | "suppressed" | null;
export interface Reports {
  /** Saturday ending the first week of deaths. */
  first: string;
  /** Column j is the report issued j + 1 weeks later. Null has no reported value or reason. */
  rows: Count[][];
  /** Latest count on file at least 26 weeks later. Never a model input. */
  settled: Count[];
  /** The original snapshot did not retain the issue weeks of these later outcomes. */
  settledIssues?: (string | null)[];
}
const AGES = [1, 2, 3, 4, 6, 12];
const LEARN = 52;
const SHOWN = 26;
export const SCORE_FROM = 40;
export const SLIDER_FROM = LEARN;
export const START = 107;
export const startReport = (d: Reports) => Math.min(START, d.rows.length);

const weekMs = 7 * 864e5;
const saturday = (d: Reports, week: number) => new Date(Date.parse(`${d.first}T00:00:00Z`) + week * weekMs);
const shortDate = new Intl.DateTimeFormat("en-US", { timeZone: "UTC", month: "short", day: "numeric" });
const longDate = new Intl.DateTimeFormat("en-US", { timeZone: "UTC", month: "short", day: "numeric", year: "numeric" });
const count = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
export const reportDay = (d: Reports, now: number) => longDate.format(saturday(d, now));

/** The national archive has no connection to the state seasonality file's as-of date. */
export function coverage(d: Reports) {
  const issues = new Set<number>();
  for (const [w, row] of d.rows.entries()) {
    row.forEach((value, j) => {
      if (value != null) issues.add(w + j + 1);
    });
  }
  const dated = [...issues].sort((a, b) => a - b);
  const iso = (index: number | undefined) => index == null ? null : saturday(d, index).toISOString().slice(0, 10);
  return {
    weeks: d.rows.length, first: d.first, last: iso(d.rows.length ? d.rows.length - 1 : undefined),
    issues: dated.length, firstIssue: iso(dated[0]), lastIssue: iso(dated.at(-1)),
  };
}

const numeric = (v: Count | undefined) => {
  if (v == null || v === "suppressed") return null;
  if (!Number.isSafeInteger(v) || v < 0) throw Error("Invalid national death count");
  return v;
};

/** Transmit only numeric observations whose issue week is at or before the cutoff. */
export const request = (d: Reports, now: number) => {
  if (!Number.isInteger(now) || now < 1 || now > d.rows.length) throw Error("Invalid replay week");
  const start = Math.max(0, now - LEARN);
  return {
    op: "nowcast",
    rows: Array.from({ length: now - start }, (_, i) => {
      const w = start + i;
      return { id: String(w), counts: AGES.map((age) => w + age <= now ? numeric(d.rows[w]?.[age - 1]) : null) };
    }),
  };
};

export interface Answer {
  rows: { id: string; lag?: number; observed?: number; final?: number }[];
}

/** The kernel answers in text ID order. A missing projection has no numeric final. */
export const weeks = (d: Reports, a: Answer) =>
  a.rows.flatMap((r) => r.observed == null || r.final == null ? [] : [{
    week: Number(r.id), reported: r.observed, estimate: r.final, settled: d.settled[Number(r.id)] ?? null,
  }]).sort((x, y) => x.week - y.week);

/** Latest recorded issue for a week by this cutoff, including explicitly suppressed reports. */
export function published(d: Reports, w: number, now: number) {
  const row = d.rows[w];
  for (let age = Math.min(row?.length ?? 0, now - w); age > 0; age--) {
    const value = row?.[age - 1];
    if (value != null) return { value, issue: w + age };
  }
  return { value: null, issue: null };
}

/** Carry the most recent available six-week count in exactly the model's censored input window. */
export function carry(input: ReturnType<typeof request>) {
  const column = AGES.indexOf(6);
  const row = input.rows.findLast((r) => r.counts[column] != null);
  return row ? { week: Number(row.id), count: row.counts[column]! } : null;
}

const error = (v: number, target: number) => Math.abs(v - target) / target;
const windowAt = (now: number) => Array.from({ length: Math.min(SHOWN, now) }, (_, i) => Math.max(0, now - SHOWN) + i);

/** Each cutoff contributes to all three averages or to one exclusion, in the order below. The engine is asked once a
 *  cutoff, and the scoring pauses after each answer, so that a page can spread it over frames (`spread`). */
export function* scoring(d: Reports, ask: Ask) {
  const excluded = { missing: 0, suppressed: 0, unsettled: 0, zero: 0, noControl: 0, noEstimate: 0 };
  const slider = { dates: 0, matched: 0, positions: 0, missing: 0, suppressed: 0 };
  let reported = 0, estimated = 0, carried = 0, n = 0;
  for (let now = SCORE_FROM; now <= d.rows.length; now++) {
    if (now >= SLIDER_FROM) {
      slider.dates++;
      for (const w of windowAt(now)) {
        const { value } = published(d, w, now);
        slider.positions++;
        if (value == null) slider.missing++;
        if (value === "suppressed") slider.suppressed++;
      }
    }
    const w = now - 1;
    const first = d.rows[w]?.[0];
    const target = d.settled[w];
    if (first == null) excluded.missing++;
    else if (first === "suppressed" || target === "suppressed") excluded.suppressed++;
    else if (target == null) excluded.unsettled++;
    else if (target === 0) excluded.zero++;
    else {
      const input = request(d, now);
      const control = carry(input);
      if (control == null) {
        excluded.noControl++;
        continue;
      }
      const estimate = ask<Answer>(input).rows.find((row) => row.id === String(w))?.final;
      yield;
      if (estimate == null || !Number.isFinite(estimate)) {
        excluded.noEstimate++;
        continue;
      }
      reported += error(first, target);
      estimated += error(estimate, target);
      carried += error(control.count, target);
      n++;
      if (now >= SLIDER_FROM) slider.matched++;
    }
  }
  const mean = (sum: number) => n ? sum / n : null;
  return {
    reported: mean(reported), estimated: mean(estimated), carried: mean(carried), n, excluded, slider,
    dates: Math.max(0, d.rows.length - SCORE_FROM + 1),
  };
}

/** The scoring in one piece. */
export function score(d: Reports, ask: Ask) {
  const run = scoring(d, ask);
  for (;;) {
    const step = run.next();
    if (step.done) return step.value;
  }
}

export type Score = ReturnType<typeof score>;
export const percent = (rate: number | null) => rate == null ? "N/A" : `${(rate * 100).toFixed(2)}%`;
export const comparisons = (s: Score) => [
  { key: "got", label: "First report", value: s.reported },
  { key: "est", label: "Model", value: s.estimated },
  { key: "carry", label: "Six-week carry", value: s.carried },
];

const label = (value: Count, missing: string) => value === "suppressed" ? "Suppressed" : value == null ? missing : count.format(value);
const status = (value: Count) => value == null ? "missing" : value === "suppressed" ? "suppressed" : value === 0 ? "zero" : "observed";

/** The archive and carry need no model. Only show estimates and scores together, for a completed run. */
export function view(d: Reports, now: number, ...run: [answer: Answer, score: Score] | [state: "loading" | "unavailable"]) {
  const [answer, score] = run;
  const model = new Map(typeof answer === "string" ? [] : weeks(d, answer).map((w) => [w.week, w.estimate]));
  const points = windowAt(now).map((w) => {
    const { value, issue } = published(d, w, now);
    const estimate = typeof value === "number" ? model.get(w) ?? null : null;
    const target = d.settled[w] ?? null;
    return {
      w, value, estimate, target, day: reportDay(d, w), issued: issue == null ? "—" : reportDay(d, issue),
      got: label(value, "No report"), est: label(estimate, "Unavailable"), settled: label(target, "Unsettled"),
    };
  });
  const last = points.at(-1)!;
  const baseline = carry(request(d, now));
  const top = Math.ceil(Math.max(80_000, ...points.flatMap((p) =>
    [numeric(p.value) ?? 0, p.estimate ?? 0, numeric(p.target) ?? 0])) / 20_000) * 20_000;
  const height = (v: number) => ((v / top) * 100).toFixed(2);
  const x = (w: number) => (((w - points[0]!.w + 0.5) / points.length) * 100).toFixed(2);
  // Start a new line after every missing or suppressed outcome. A zero lies on the axis.
  const path = points.map(({ w, target }, i) => {
    if (typeof target !== "number") return "";
    const join = typeof points[i - 1]?.target === "number" ? "L" : "M";
    return `${join}${x(w)} ${(100 - Number(height(target))).toFixed(2)}`;
  }).join("");
  const summary = `Reporting week ending ${reportDay(d, now)}. Deaths for the week ending ${last.day}. First report ${last.got}. Model ${last.est}. Later count ${last.settled}.`;
  const bars = points.map(({ w, value, target, estimate, day, got, est, settled }) => {
    const marker = value == null ? "–" : value === "suppressed" ? "S" : value === 0 ? "0" : "";
    return `<div class="week" data-week="${w}" data-report="${status(value)}" data-target="${status(target)}" style="left:${x(w)}%" title="${day} · Report ${got} · Model ${est} · Later count ${settled}">${
      estimate == null ? "" : `<i class="est" style="height:${height(estimate)}%"></i>`
    }${marker ? `<span class="cast-marker">${marker}</span>` : `<i class="got" style="height:${height(value as number)}%"></i>`}</div>`;
  }).join("");
  const rows = points.map((p) => `<tr><th scope="row">${p.day}</th><td>${p.issued}</td><td>${p.got}</td><td>${p.est}</td><td>${p.settled}</td></tr>`).join("");
  const detail = last.value === null ? "The archive has no first count for this week."
    : last.value === "suppressed" || last.target === "suppressed" ? "A suppressed count is unavailable for comparison."
    : last.target == null ? "No settled count is on file for this week."
    : last.target === 0 ? "A settled zero has no percentage error."
    : last.estimate == null ? "The model has no estimate for this week."
    : `The model missed by <b>${percent(error(last.estimate, last.target))}</b> this week.`;
  const scores = score
    ? `<p>${score.n ? `Mean absolute percentage error · ${score.n} matched weeks` : "No matched weeks to score"}</p>` +
      comparisons(score).map(({ key, value, label }) =>
        `<p class="${key}"><i style="--w:${Math.min(100, (value ?? 0) * 100)}%"></i><b>${percent(value)}</b><span>${label}</span></p>`).join("")
    : `<p role="status">${answer === "loading" ? "Calculating estimates and errors…" : "The model could not load. You can still browse the archived counts."}</p>`;
  return `<div class="cast"><div class="cast-chart">
<div class="cast-plot" role="img" aria-label="${summary} Weekly values are in the table below.">
<div class="cast-grid" aria-hidden="true">${[1, 2, 3, 4].map((i) => `<i style="bottom:${25 * i}%"><span>${i * top / 4000}k</span></i>`).join("")}</div>
${bars}${path ? `<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><path d="${path}"/></svg>` : ""}
</div>
<div class="cast-axis" aria-hidden="true">${points.filter((_, i) => i % 5 === 2).map(({ w }) => `<span style="left:${x(w)}%">${shortDate.format(saturday(d, w))}</span>`).join("")}</div>
<p class="cast-key"><span class="got">Reported by cutoff</span>${score ? '<span class="est">Model at cutoff</span>' : ""}<span class="true">Later settled count</span></p>
<p class="cast-guide">A dash means no report. S means suppressed. A reported zero appears as 0.</p>
<details class="cast-table"><summary>Weekly values and issue weeks</summary>
<table><caption>Reporting cutoff ${reportDay(d, now)}</caption><thead><tr><th>Week ending</th><th>Latest issue week</th><th>Report</th><th>Model</th><th>Later count</th></tr></thead><tbody>${rows}</tbody></table></details>
</div><div class="cast-out"><p class="micro">Week ending ${last.day}</p><dl>
<div class="got"><dt>First report</dt><dd>${last.got}</dd></div>
<div class="est"><dt>Model</dt><dd>${last.est}</dd></div>
<div class="carry"><dt>Six-week carry</dt><dd>${label(baseline?.count ?? null, "Unavailable")}</dd></div>
<div class="true"><dt>Later count</dt><dd>${last.settled}</dd></div></dl>
<p class="cast-off">${detail}${baseline ? ` The carry uses the week ending ${reportDay(d, baseline.week)}.` : ""}</p>
<div class="score">${scores}</div>
</div></div>`;
}

export default async function mount(root: HTMLElement) {
  const d = embedded<Reports>(root, "reports");
  if (d.rows.length <= SLIDER_FROM) return;
  const out = $(root, "[data-out]");
  const play = $<HTMLButtonElement>(root, "[data-play]");
  // Install the controls before loading the engine. A restored, dragged or
  // playing slider is the single source of the cutoff, even during scoring.
  let render = (now: number) => view(d, now, "loading");
  let playing = false;
  let owed = 0;
  function paint() {
    const table = out.querySelector<HTMLDetailsElement>(".cast-table");
    const position = table?.open ? table.scrollLeft : null;
    out.innerHTML = render(slider.value);
    if (position !== null) {
      const next = $<HTMLDetailsElement>(out, ".cast-table");
      next.open = true;
      next.scrollLeft = position;
    }
  }
  const draw = soon(paint);
  const slider = range(root, "now", (v) => reportDay(d, v), () => {
    press(false);
    draw();
  });
  function press(on: boolean) {
    playing = on;
    play.setAttribute("aria-pressed", String(on));
    play.setAttribute("aria-label", on ? "Pause" : "Play the historical weeks");
  }
  play.addEventListener("click", () => {
    if (slider.value >= d.rows.length) {
      slider.set(SLIDER_FROM);
      draw();
    }
    press(!playing);
  });
  if (reduced) play.hidden = true;
  loop(root, (dt) => {
    if (!playing) return;
    owed += dt;
    if (owed < 0.16) return;
    owed = 0;
    slider.set(slider.value + 1);
    draw();
    if (slider.value >= d.rows.length) press(false);
  });
  if (slider.value !== startReport(d)) paint();
  $(root, ".controls").inert = false;

  const ask = await kernel(root).catch((error) => {
    console.warn("National replay model unavailable", error);
    return null;
  });
  if (ask) {
    // Recompute in slices. Only the selected week's calculation drives the clock.
    const scores = await spread(scoring(d, await engine()));
    render = (now) => view(d, now, ask<Answer>(request(d, now)), scores);
  } else {
    render = (now) => view(d, now, "unavailable");
  }
  paint();
}
