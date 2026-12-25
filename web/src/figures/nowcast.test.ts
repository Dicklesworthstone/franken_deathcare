import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import data from "../../data/deaths.json";
import { bind } from "../client/engine";
import { verifyVintage } from "../verify-vintage";
import { carry, coverage, percent, published, reportDay, request, score, view, type Answer, type Reports } from "./nowcast";

const ask = bind(new WebAssembly.Module(readFileSync(join(import.meta.dir, "../../wasm/pkg/engine.wasm"))));
const archived: Reports = data.reports;

test("the national issue weeks, event weeks and state vintage are different clocks", () => {
  expect(coverage(archived)).toEqual({
    first: "2024-01-06", last: "2026-09-12", weeks: 141,
    firstIssue: "2024-01-20", lastIssue: "2026-09-19", issues: 115,
  });
  expect(data.asOf).toBe("2026-12-17");
  const rows = archived.rows.map((r) => [...r]);
  rows.at(-1)![1] = 42;
  expect(coverage({ ...archived, rows }).lastIssue).toBe("2026-09-26");
  expect(reportDay(archived, 51)).toBe("Dec 28, 2024");
  expect(reportDay(archived, 52)).toBe("Jan 4, 2025");
  expect(reportDay(archived, 141)).toBe("Sep 19, 2026");
  expect(() => request(archived, 142)).toThrow("Invalid replay week");
});

test("all eligible dates agree with raw paired sums, all 2340 chart cells agree with the dated source", () => {
  expect(verifyVintage()).toMatchObject({
    cutoffs: 102, matched: 60, no_first: 24, unsettled: 18, older_carry: 23,
    first_ppm: 614558, model_ppm: 68342, carry_ppm: 51751,
    slider: 90, slider_matched: 48, positions: 2340, no_report: 72,
  });
}, 60_000);

test("the built initial figure reports the same week, denominators and scores as the local engine", async () => {
  const { render, cast } = await import("../chapters/evidence");
  const built = render();
  const initial = view(archived, 107, ask<Answer>(request(archived, 107)), score(archived, ask));
  expect(built).toContain(`<div data-out>${initial}</div>`);
  expect(built).toContain('<div class="controls line" inert><button type="button" class="play" data-play');
  expect(built).toContain('min="52" max="141" step="1" value="107"');
  expect(built).toContain("60 of 102 cutoffs qualify");
  expect(built).toContain("90 cutoffs include 48 scored weeks");
  expect(built).toContain("72 of 2340 positions");
  expect(built).toContain("2026-09-19");
  expect(built).not.toContain(data.asOf);
  expect(cast.carried!).toBeLessThan(cast.estimated!);
  expect(built).toContain("after trying several lags");
}, 60_000);

test("the archive follows the requested cutoff before the model is ready or if it cannot load", () => {
  for (const phase of ["loading", "unavailable"] as const) {
    const missing = view(archived, 53, phase);
    expect(missing).toContain('aria-label="Reporting week ending Jan 11, 2025. Deaths for the week ending Jan 4, 2025. First report No report.');
    expect(missing).toContain("<caption>Reporting cutoff Jan 11, 2025</caption>");
    expect(missing).toContain('data-week="52" data-report="missing"');
    expect(missing).toContain("<dt>Later count</dt><dd>64,889</dd>");
    const last = view(archived, 141, phase);
    expect(last).toContain("<dt>First report</dt><dd>23,578</dd>");
    expect(last).toContain("<dt>Later count</dt><dd>Unsettled</dd>");
    const control = carry(request(archived, 141))!;
    expect(last).toContain(`<dt>Six-week carry</dt><dd>${control.count.toLocaleString("en-US")}</dd>`);
    for (const html of [missing, last]) {
      expect(html).toContain(phase === "loading" ? "Calculating estimates" : "The model could not load");
      expect(html).toContain("<dt>Model</dt><dd>Unavailable</dd>");
      expect(html).not.toMatch(/<i class="est"|mean absolute percentage error|NaN|Infinity|undefined/i);
    }
  }
});

test("neither later releases nor outcomes can change any as-of request or WebAssembly reply", () => {
  for (let t = 40; t <= archived.rows.length; t++) {
    const msg = request(archived, t);
    const reply = JSON.stringify(ask<Answer>(msg));
    // Change every unobservable slot, including missing slots and future rows.
    const rows = archived.rows.map((row, w) => row.map((v, j) => w + j + 1 > t ? 1_000_000 + 100 * w + j : v));
    const settled = archived.settled.map((_, w) => 2_000_000 + w);
    for (const altered of [{ ...archived, rows }, { ...archived, settled }]) {
      const query = request(altered, t);
      expect(JSON.stringify(query)).toBe(JSON.stringify(msg));
      expect(JSON.stringify(ask<Answer>(query))).toBe(reply);
      expect(carry(query)).toEqual(carry(msg));
    }
  }
}, 90_000);

function example(): Reports {
  const rows: Reports["rows"] = Array.from({ length: 40 }, () => Array(13).fill(null));
  const settled: Reports["settled"] = Array(40).fill(null);
  rows[0] = [10, 20, 30, 40, null, 50, null, null, null, null, null, 60, null];
  rows[34]![5] = 70; // observed exactly at 40
  rows[35]![5] = 999; // not until 41
  rows[39]![0] = 5;
  settled[39] = 40;
  return { first: "2024-01-06", rows, settled };
}

test("one paired history gives 5 × (60 / 10) = 30, compared with 5 and 70 against 40", () => {
  const sample = example();
  expect(carry(request(sample, 40))).toEqual({ week: 34, count: 70 });
  expect(score(sample, ask)).toMatchObject({ n: 1, reported: 35 / 40, estimated: 10 / 40, carried: 30 / 40 });
  sample.rows[34]![5] = null;
  expect(carry(request(sample, 40))).toEqual({ week: 0, count: 50 });
  sample.rows.push(...Array.from({ length: 14 }, () => Array(13).fill(null)));
  sample.rows[35]![5] = null;
  expect(carry(request(sample, 54))).toBeNull(); // week 0 is outside the model window
});

test("missing, suppressed, observed zero and unsettled each have their own rendering", () => {
  const sample = example();
  sample.rows[36]![0] = 0;
  sample.rows[37]![0] = "suppressed";
  sample.settled[36] = 0;
  sample.settled[37] = "suppressed";
  sample.settled[39] = null;
  const msg = request(sample, 40);
  expect(published(sample, 36, 40)).toEqual({ value: 0, issue: 37 });
  expect(published(sample, 37, 40)).toEqual({ value: "suppressed", issue: 38 });
  expect(published(sample, 38, 40)).toEqual({ value: null, issue: null });
  expect(msg.rows[36]!.counts[0]).toBe(0);
  expect(msg.rows[37]!.counts[0]).toBeNull();
  const html = view(sample, 40, ask<Answer>(msg), score(sample, ask));
  expect(html).toContain('data-week="36" data-report="zero" data-target="zero"');
  expect(html).toContain('data-week="37" data-report="suppressed" data-target="suppressed"');
  expect(html).toContain('data-week="38" data-report="missing"');
  expect(html).toContain("<td>Suppressed</td>");
  expect(html).toContain("<td>No report</td>");
  expect(html).toContain("<dt>Later count</dt><dd>Unsettled</dd>");
  expect(html).not.toMatch(/NaN|Infinity/);
});

test("a blank current week never borrows a previous week or bridges a settlement gap", () => {
  const sample = example();
  sample.rows[38]![0] = 17;
  sample.rows[39]![0] = null;
  sample.settled[37] = 13;
  const html = view(sample, 40, ask<Answer>(request(sample, 40)), score(sample, ask));
  expect(html).toContain(`Deaths for the week ending ${reportDay(sample, 39)}. First report No report.`);
  expect(html).toContain("<dt>First report</dt><dd>No report</dd>");
  expect(html).toContain("<dt>Model</dt><dd>Unavailable</dd>");
  expect(html).toMatch(/<path d="M[^L"]+M[^L"]+"/);
});

test("all methods share an empty sample when any requirement is unavailable", () => {
  for (const reason of ["missing", "zero", "unsettled", "suppressed", "noControl", "noEstimate"] as const) {
    const sample = example();
    switch (reason) {
      case "missing": sample.rows[39]![0] = null; break;
      case "zero": sample.settled[39] = 0; break;
      case "unsettled": sample.settled[39] = null; break;
      case "suppressed": sample.settled[39] = "suppressed"; break;
      case "noControl": sample.rows[34]![5] = sample.rows[0]![5] = null; break;
      case "noEstimate": sample.rows[0]![11] = null; break;
    }
    const s = score(sample, ask);
    expect(s.excluded[reason]).toBe(1);
    expect(s).toMatchObject({ n: 0, estimated: null, reported: null, carried: null });
    expect(percent(s.estimated)).toBe("N/A");
  }
  const zero = example();
  zero.rows[39]![0] = 0;
  expect(score(zero, ask)).toMatchObject({ n: 1, estimated: 1, reported: 1 });
});
