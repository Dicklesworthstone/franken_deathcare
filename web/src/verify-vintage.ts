/** Offline audit of the packaged mortality replay. Reads only the retained public arrays and local engine. */
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { bind } from "./client/engine";
import { carry, coverage, request, score, view, type Answer, type Reports } from "./figures/nowcast";

const sha = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
const formatted = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
const date = new Intl.DateTimeFormat("en-US", { timeZone: "UTC", month: "short", day: "numeric", year: "numeric" });

/** Refit directly from raw cells. For each adjacent lag pair the net multiplier is
 * sum(later) / sum(earlier) on the rows with both values. No kernel factor is reused. */
function projection(d: Reports, now: number, first: number) {
  let value = first;
  for (const [a, b] of [[1, 2], [2, 3], [3, 4], [4, 6], [6, 12]] as const) {
    let before = 0, after = 0;
    for (let i = Math.max(0, now - 52); i + b <= now; i++) {
      const x = d.rows[i]![a - 1];
      const y = d.rows[i]![b - 1];
      if (typeof x === "number" && typeof y === "number") {
        before += x;
        after += y;
      }
    }
    assert(before > 0, `no denominator for ages ${a}, ${b} at ${now}`);
    value *= after / before;
  }
  return value;
}

export function verifyVintage() {
  const input = readFileSync(join(import.meta.dir, "../data/deaths.json"));
  const bytes = readFileSync(join(import.meta.dir, "../wasm/pkg/engine.wasm"));
  const d: Reports = JSON.parse(input.toString("utf8")).reports;
  const ask = bind(new WebAssembly.Module(bytes));
  const observed = score(d, ask);
  const dates = coverage(d);
  const when = (w: number) => date.format(Date.parse(d.first) + w * 604_800_000);
  let firstMiss = 0, modelMiss = 0, carryMiss = 0;
  let matched = 0, noFirst = 0, unsettled = 0, olderCarry = 0;
  let slider = 0, sliderMatched = 0, positions = 0, absent = 0;
  for (let t = 40; t <= d.rows.length; t++) {
    const w = t - 1;
    const message = request(d, t);
    const answer = ask<Answer>(message);
    const first = d.rows[w]![0];
    const target = d.settled[w];
    // Independent walk, inclusive of an issue exactly at this cutoff.
    let previous: number | undefined;
    for (let i = t - 6; i >= Math.max(0, t - 52); i--) {
      const raw = d.rows[i]![5];
      if (typeof raw === "number") {
        previous = raw;
        if (i !== t - 6) olderCarry++;
        assert.deepEqual(carry(message), { week: i, count: raw });
        break;
      }
    }
    if (first == null) noFirst++;
    else if (target == null) unsettled++;
    else {
      assert(typeof first === "number" && typeof target === "number" && target > 0 && previous != null);
      const estimate = projection(d, t, first);
      const row = answer.rows.find((r) => r.id === String(w));
      assert.equal(row?.observed, first);
      assert(row?.final != null && Math.abs(estimate - row.final) < 1e-6, `estimate at cutoff ${t}`);
      matched++;
      if (t >= 52) sliderMatched++;
      firstMiss += Math.abs(first / target - 1);
      modelMiss += Math.abs(estimate / target - 1);
      carryMiss += Math.abs(previous / target - 1);
    }
    if (t < 52) continue;
    slider++;
    const html = view(d, t, answer, observed);
    const expected = typeof first === "number" ? formatted.format(first) : "No report";
    assert(html.includes(`aria-label="Reporting week ending ${when(t)}. Deaths for the week ending ${when(w)}. First report ${expected}.`));
    assert(html.includes(`<dt>First report</dt><dd>${expected}</dd>`));
    for (let i = t - 26; i < t; i++) {
      positions++;
      const index = d.rows[i]!.findLastIndex((cell, j) => i + j + 1 <= t && cell != null);
      const raw = d.rows[i]![index];
      const kind = raw == null ? "missing" : raw === 0 ? "zero" : "observed";
      const published = typeof raw === "number" ? formatted.format(raw) : "No report";
      if (index < 0) absent++;
      const bar = html.split(`data-week="${i}" `)[1]?.split("</div>")[0];
      assert(bar && bar.startsWith(`data-report="${kind}"`) && bar.includes(`Report ${published} ·`), `bar ${i} at ${t}`);
      assert.equal(bar.includes('class="got"'), index >= 0 && raw !== 0);
      assert(html.includes(`<th scope="row">${when(i)}</th><td>${index < 0 ? "—" : when(i + index + 1)}</td><td>${published}</td>`));
    }
  }
  assert(olderCarry > 0);
  assert.deepEqual([matched, noFirst, unsettled], [observed.n, observed.excluded.missing, observed.excluded.unsettled]);
  assert.deepEqual([slider, sliderMatched, positions, absent], [
    observed.slider.dates, observed.slider.matched, observed.slider.positions, observed.slider.missing,
  ]);
  const ppm = (total: number, score: number | null) => {
    assert(score != null && Math.abs(score - total / matched) < 1e-12);
    return Math.round(score * 1_000_000);
  };
  return {
    role: "browser-replay", input_sha256: sha(input), engine_sha256: sha(bytes),
    first_week: dates.first, last_week: dates.last, last_issue_week: dates.lastIssue, issue_weeks: dates.issues,
    cutoffs: observed.dates, matched, no_first: noFirst, unsettled, older_carry: olderCarry,
    first_ppm: ppm(firstMiss, observed.reported), model_ppm: ppm(modelMiss, observed.estimated),
    carry_ppm: ppm(carryMiss, observed.carried), slider, slider_matched: sliderMatched,
    positions, no_report: absent,
  };
}

if (import.meta.main) console.log(JSON.stringify(verifyVintage()));
