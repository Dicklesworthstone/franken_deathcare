/** The figures compute in the page, so their models have to agree with the project's own fixtures and known answers. */
import { describe, expect, test } from "bun:test";
import { golden, noClaims, preneedEdition, preneedKats, refusal } from "../data";
import { wait } from "./clock";
import { daily, findings, schedules } from "./custody";
import { classes, flagged, meet, rank, total } from "./evidence";
import { holding, spanF } from "./holding";
import { preneed, times } from "./preneed";

const good = { reading: true, fresh: true, calibrated: true };

describe("custody schedules", () => {
  test("all three share the fixture's daily counts", () => {
    for (const s of Object.values(schedules)) expect(daily(s)).toEqual([[3, 0, 3, 2], [1, 2, 2, 2], [0, 2, 0, 0]]);
  });
  test("only the per-person checks tell them apart", () => {
    expect(findings(schedules.S0)).toEqual([]);
    expect(findings(schedules.S1)).toEqual([{ unit: 3, code: 122, hours: 30 }]);
    expect(findings(schedules.S2)).toEqual([{ unit: 1, code: 121 }, { unit: 2, code: 121 }]);
    expect(refusal(121).name).toBe("IdentityChainBroken");
    expect(refusal(122).name).toBe("HoldingClockExceeded");
  });
});

describe("holding clock", () => {
  test("4.4 °C straddles 40 °F and 4.3 °C does not", () => {
    const [lo, hi] = spanF({ scale: "C", tenths: 44 });
    expect(lo).toBeCloseTo(39.83, 9);
    expect(hi).toBeCloseTo(40.01, 9);
    expect(holding({ scale: "C", tenths: 44 }, good, 9)).toEqual({ stops: false, reason: "straddles", breached: false });
    expect(holding({ scale: "C", tenths: 43 }, good, 9).stops).toBe(true);
    expect(holding({ scale: "C", tenths: 45 }, good, 9).reason).toBe("warm");
    expect(holding({ scale: "F", tenths: 400 }, good, 9).reason).toBe("straddles");
    expect(holding({ scale: "F", tenths: 399 }, good, 9).stops).toBe(true);
  });
  test("a cold reading that nobody can rely on leaves the clock running, and 24 hours is still inside the limit", () => {
    for (const key of ["reading", "fresh", "calibrated"] as const) expect(holding({ scale: "C", tenths: 20 }, { ...good, [key]: false }, 24)).toMatchObject({ stops: false, breached: false });
    expect(holding({ scale: "C", tenths: 60 }, good, 25).breached).toBe(true);
  });
});

describe("evidence", () => {
  const names = classes.map(([n]) => n);
  test("combining is symmetric, never stronger than either claim, and associative", () => {
    for (const a of names)
      for (const b of names) {
        expect(meet(a, b)).toBe(meet(b, a));
        expect(rank(meet(a, b))).toBeLessThanOrEqual(Math.min(rank(a), rank(b)));
        for (const c of names) expect(meet(meet(a, b), c)).toBe(meet(a, meet(b, c)));
      }
    expect(meet("Elicited", "Transferred")).toBe("Assumed");
  });
  test("hidden counts add as ranges and a missing one hides the total", () => {
    expect(total([{ kind: "observed", n: 23 }, { kind: "suppressed" }, { kind: "suppressed" }])).toEqual({ kind: "range", lo: 23, hi: 41 });
    expect(total([{ kind: "observed", n: 23 }, { kind: "missing" }])).toEqual({ kind: "missing" });
  });
  test("phrases match whole words, longest first", () => {
    const found = (s: string) => flagged(s, noClaims).map((h) => h.word.phrase);
    expect(found("The body is authorized for cremation.")).toEqual(["authorized for cremation"]);
    expect(found("It was unauthorized and inadequate.")).toEqual([]);
    expect(found("Fully funded, and GAAP-compliant")).toEqual(["fully funded", "GAAP-compliant"]);
    for (const w of noClaims) expect(found(w.phrase)).toEqual([w.phrase]);
  });
});

describe("preneed", () => {
  const e = preneedEdition;
  test("reproduces the edition's three known answers", () => {
    expect(preneed(1_000_000n, [1_000_000n], 60_000n, "later", e).refund).toBe(preneedKats["KAT-DC-08"]!);
    expect(preneed(1_000_000n, [100_000n, 50_000n, 50_000n], 0n, "first-year", e).refund).toBe(preneedKats["KAT-DC-09"]!);
    expect(preneed(1_000_000n, [1_000_000n], 60_000n, "seller", e).refund).toBe(preneedKats["KAT-DC-34"]!);
  });
  test("matches the command line's own reply line by line", () => {
    const rules = golden("rules_evaluate_09").data.rules;
    const cents = (m: { minor: string }) => BigInt(m.minor);
    const r = preneed(cents(rules.totals.contract_price), rules.schedule.map((s: { payment: { minor: string } }) => cents(s.payment)), cents(rules.totals.earnings), "first-year", e);
    expect(r.payments.map((p) => [p.retained, p.deposited])).toEqual(rules.schedule.map((s: Record<string, { minor: string }>) => [cents(s.retained!), cents(s.deposited!)]));
    expect([r.retained, r.deposited, r.refund, r.fromTrust, r.fromSeller]).toEqual(
      ["total_retained", "total_deposited", "refund", "trust_payout", "seller_funded"].map((k) => cents(rules.totals[k])),
    );
  });
  test("rounds half to even", () => {
    expect([times(1n, [1n, 2n]), times(3n, [1n, 2n]), times(5n, [1n, 2n])]).toEqual([0n, 2n, 2n]);
  });
});

test("the 48-hour wait matches the command line across the clock change", () => {
  const g = golden("clock_explain").data;
  const w = wait({ y: 2026, m: 3, d: 7, h: 22, min: 0 }, 48);
  expect(w.start).toBe(Date.parse(g.from.utc));
  expect(w.elapsed).toBe(Date.parse(g.readings.elapsed.utc));
  expect(w.wall).toBe(Date.parse(g.readings.wall_clock.utc));
  expect(w.wallHours).toBe(Number(g.readings.wall_clock_hours));
  expect(w.binding).toBe("elapsed");
  expect(wait({ y: 2026, m: 10, d: 31, h: 22, min: 0 }, 48)).toMatchObject({ wallHours: 49, binding: "wall" });
  expect(wait({ y: 2026, m: 6, d: 9, h: 22, min: 0 }, 48).binding).toBe("same");
});
