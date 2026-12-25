/** The compiled engine against the project's fixtures and known answers, and against plainer copies of the same arithmetic. */
import { describe, expect, test } from "bun:test";
import deaths from "../../data/deaths.json";
import { golden, noClaims, preneedEdition, preneedKats, refusal } from "../data";
import { jobs, request as dayRequest, type Answer as Day } from "../figures/day";
import { request as countyRequest, type Plan } from "../figures/county";
import { request as deskRequest, view as deskView, type Answer as Desk } from "../figures/desk";
import { request as castRequest, weeks, type Answer as Cast, type Reports } from "../figures/nowcast";
import type { Answer as Words } from "../figures/phrases";
import type { Answer as Refund } from "../figures/preneed";
import { request as custodyRequest, view as custodyView, type Answer as Custody } from "../figures/schedules";
import { cases, request as tradeRequest, SLOTS, view as tradeView, type Answer as Trade } from "../figures/trade";
import { initial as flInitial, request as flRequest, view as flView, type Answer as Florida, type Lever } from "../figures/trust";
import type { Answer as Wait } from "../figures/wait";
import { ask } from "../kernel";
import { clockDays, stays } from "./custody";
import { classes, flagged, meet, rank, total } from "./evidence";
import { displayTenths, holding, spanF } from "./holding";
import { preneed, times, type Cancel } from "./preneed";
import { mulberry } from "./random";

const good = { reading: true, fresh: true, calibrated: true };

describe("custody schedules", () => {
  const run = (ambient: number, swap = false) => ask<Custody>({ op: "custody", ambient, swap });
  test("the daily counts never change, whatever happened to one person", () => {
    for (const a of [run(18), run(30), run(18, true), run(30, true)]) {
      expect(a.countPassed).toBe(true);
      expect(a.days).toEqual([[3, 0, 3, 2], [1, 2, 2, 2], [0, 2, 0, 0]]);
    }
  });
  test("clock days follow intake across hour 24 while the count-only control keeps its source groups", () => {
    for (let ambient = 1; ambient <= 30; ambient++) for (const swap of [false, true]) {
      const l = { ambient, swap };
      const control = ask<Custody>(custodyRequest(l));
      const people = stays(ambient, swap);
      const secondDay = ambient <= 12;
      const totals: Custody["days"] = secondDay ? [[2, 0, 2, 2], [2, 2, 2, 2], [0, 2, 0, 0]] : [[3, 0, 3, 2], [1, 2, 2, 2], [0, 2, 0, 0]];
      expect(control.countPassed).toBe(true);
      expect(control.days).toEqual([[3, 0, 3, 2], [1, 2, 2, 2], [0, 2, 0, 0]]);
      expect(control.passed).toBe(!swap && ambient <= 24);
      expect(control.codes).toEqual([...(ambient > 24 ? [122] : []), ...(swap ? [121, 121] : [])]);
      expect(people[2]).toMatchObject({ intake: 36 - ambient, cold: 36, release: 53 });
      expect(clockDays(people)).toEqual(totals);
      const html = custodyView(l, control);
      const cells = [...html.matchAll(/<td>(\d+)<\/td>/g)].map((m) => Number(m[1]));
      expect(cells).toEqual(([0, 1, 2, 3] as const).flatMap((i) => totals.map((d) => d[i])));
      expect(html).toContain(secondDay ? `arrives at hour ${36 - ambient} on day 2` : "match the engine’s groups");
      expect(html.includes("original intake groups (3, 1, 0)")).toBe(secondDay);
      expect(html.includes("<code>121</code>")).toBe(swap);
      expect(html.includes("<code>122</code>")).toBe(ambient > 24);
      expect(html.includes("Every person was refrigerated in time")).toBe(control.passed);
    }
    // A move or release at the boundary belongs to the next day as well.
    const one = { ...stays(18, false)[2]!, cold: 24, release: 48 };
    expect(clockDays([one])).toEqual([[1, 0, 1, 0], [0, 0, 1, 1], [0, 1, 0, 0]]);
  });
  test("only the per-person checks tell them apart, and 24 hours is still inside the limit", () => {
    expect(run(18)).toMatchObject({ passed: true, codes: [] });
    expect(run(24).passed).toBe(true);
    expect(run(25).codes).toEqual([122]);
    expect(run(30)).toMatchObject({ passed: false, codes: [122], hours: 30 });
    expect(run(18, true).codes).toEqual([121, 121]);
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
  test("a first cold reading ends exposure but preserves the same late hours as the packaged custody schedule", () => {
    for (let hours = 1; hours <= 30; hours++) {
      const schedule = ask<Custody>({ op: "custody", ambient: hours, swap: false });
      const late = hours > 24;
      expect(schedule.codes.includes(122)).toBe(late);
      for (const reading of [{ scale: "C", tenths: 43 }, { scale: "F", tenths: 399 }] as const) {
        expect(holding(reading, good, hours)).toEqual({ stops: true, reason: "cold", breached: late });
        for (const key of ["reading", "fresh", "calibrated"] as const) {
          expect(holding(reading, { ...good, [key]: false }, hours)).toMatchObject({ stops: false, breached: late });
        }
      }
    }
    const cold = { scale: "C", tenths: 43 } as const;
    const microsecond = 1 / 3_600_000_000;
    expect(holding(cold, good, 24 - microsecond).breached).toBe(false);
    expect(holding(cold, good, 24 + microsecond).breached).toBe(true);
  });
  test("converting the control does not turn a rounded value into a new sensor reading", () => {
    const c = { scale: "C", tenths: 44 } as const;
    const f = { scale: "F", tenths: 399 } as const;
    expect(displayTenths(c, "F")).toBe(399);
    expect(displayTenths(f, "C")).toBe(44);
    expect(displayTenths(c, "C")).toBe(44);
    expect(displayTenths(f, "F")).toBe(399);
    expect(holding(c, good, 24).reason).toBe("straddles");
    expect(holding(f, good, 24).reason).toBe("cold");
    expect(displayTenths({ scale: "C", tenths: 28 }, "F")).toBe(370);
    expect(displayTenths({ scale: "C", tenths: 62 }, "F")).toBe(432);
    expect(displayTenths({ scale: "F", tenths: 432 }, "C")).toBe(62);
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
  });
  test("hidden counts add as ranges and a missing one hides the total", () => {
    expect(total([{ kind: "observed", n: 23 }, { kind: "suppressed" }, { kind: "suppressed" }])).toEqual({ kind: "range", lo: 23, hi: 41 });
    expect(total([{ kind: "observed", n: 23 }, { kind: "missing" }])).toEqual({ kind: "missing" });
  });
  test("the scanner finds every registered phrase, and agrees with a plain search", () => {
    const scan = (text: string) => ask<Words>({ op: "words", text }).hits;
    for (const w of noClaims) expect(scan(`We say ${w.phrase} here.`).map((h) => h.phrase)).toEqual([w.phrase]);
    for (const s of ["The body is authorized for cremation.", "It was unauthorized and inadequate.", "Fully funded, and GAAP-compliant", "Café: the trust is audited."]) {
      expect(scan(s).map((h) => h.phrase)).toEqual(flagged(s, noClaims).map((h) => h.word.phrase));
      // Offsets are in characters of the text the page holds, not in bytes.
      for (const h of scan(s)) expect(s.slice(h.start, h.end).toLowerCase()).toBe(h.phrase.toLowerCase());
    }
  });
});

describe("preneed in Texas", () => {
  const texas = (price: number, payments: number[], earnings: number, cancel: string) => ask<Refund>({ op: "texas", price, payments, earnings, cancel });
  test("reproduces the edition's three known answers", () => {
    expect(texas(1_000_000, [1_000_000], 60_000, "standard").refund).toBe(Number(preneedKats["KAT-DC-08"]!));
    expect(texas(1_000_000, [100_000, 50_000, 50_000], 0, "first-year").refund).toBe(Number(preneedKats["KAT-DC-09"]!));
    expect(texas(1_000_000, [1_000_000], 60_000, "seller").refund).toBe(Number(preneedKats["KAT-DC-34"]!));
  });
  test("agrees with a second copy of the arithmetic on 200 contracts", () => {
    const random = mulberry(7);
    const cents = (most: number) => 1 + Math.floor(random() * most);
    for (let i = 0; i < 200; i++) {
      const price = 100_000 + cents(1_900_000);
      const payments = Array.from({ length: 1 + (i % 4) }, () => cents(price / 5));
      const earnings = cents(300_000);
      const cancel = (["first-year", "standard", "seller"] as const)[i % 3]!;
      const mine = preneed(BigInt(price), payments.map(BigInt), BigInt(earnings), (cancel === "standard" ? "later" : cancel) as Cancel, preneedEdition);
      const r = texas(price, payments, earnings, cancel);
      expect([r.retained, r.deposited, r.refund, r.fromTrust, r.fromSeller]).toEqual([mine.retained, mine.deposited, mine.refund, mine.fromTrust, mine.fromSeller].map(Number));
    }
  });
  test("rounds half to even", () => {
    expect([times(1n, [1n, 2n]), times(3n, [1n, 2n]), times(5n, [1n, 2n])]).toEqual([0n, 2n, 2n]);
  });
});

test("Florida's floors are taken item by item", () => {
  const l = { services: 3500, casket: 4000, casketCost: 900, marker: 1200, markerCost: 700, contracts: 400 };
  // 70% of services, then the larger floor for each item: 30% of 4,000 and 110% of 700.
  const mine = 245_000 + Math.max(120_000, 99_000) + Math.max(36_000, 77_000);
  const pooled = 245_000 + Math.max(0.3 * 520_000, 1.1 * 160_000);
  expect(ask<Florida>(flRequest(l))).toEqual({ perItem: mine, pooled, short: mine - pooled, cohort: (mine - pooled) * 400 });
});

test("the Florida example keeps wholesale cost independent of retail across both slider grids", () => {
  // An independent cents calculation using the settings, never the request sent to WASM.
  const compare = (l: Lever) => {
    const floor = (price: number, cost: number) => Math.max(price * 30, cost * 110);
    const perItem = l.services * 70 + floor(l.casket, l.casketCost) + floor(l.marker, l.markerCost);
    const pooled = l.services * 70 + floor(l.casket + l.marker, l.casketCost + l.markerCost);
    const short = perItem - pooled;
    const result = ask<Florida>(flRequest(l));
    expect(result).toEqual({ perItem, pooled, short, cohort: short * l.contracts });
    return result;
  };
  for (let casket = 500; casket <= 9000; casket += 100)
    for (let casketCost = 100; casketCost <= 6000; casketCost += 50)
      compare({ ...flInitial, casket, casketCost });
  for (let marker = 200; marker <= 4000; marker += 100)
    for (let markerCost = 100; markerCost <= 3000; markerCost += 50)
      compare({ ...flInitial, marker, markerCost });

  const both = { ...flInitial, casketCost: 6000, markerCost: 3000 };
  const equal = compare(both);
  expect(equal).toEqual({ perItem: 1_235_000, pooled: 1_235_000, short: 0, cohort: 0 });
  const html = flView(both, equal);
  for (const amount of ["$6,600", "$3,300", "$12,350"]) expect(html).toContain(amount);
  expect(html).toContain("the shortcut happens to agree");
  const tie = { ...flInitial, casket: 1100, casketCost: 300 };
  expect(flView(tie, compare(tie)).match(/class="on"><i [^>]+><\/i><span>[^<]+<\/span><b>\$330<\/b>/g)).toHaveLength(2);
  const mixed = { ...flInitial, casket: 500, casketCost: 6000, marker: 4000, markerCost: 100, contracts: 10 };
  expect(compare(mixed)).toEqual({ perItem: 1_025_000, pooled: 916_000, short: 109_000, cohort: 1_090_000 });
}, 60_000);

test("the 48-hour wait matches the command line across the clock change", () => {
  const g = golden("clock_explain").data;
  const wait = (year: number, month: number, day: number) => ask<Wait>({ op: "clock", year, month, day, hour: 22, minute: 0 });
  const w = wait(2026, 3, 7);
  expect(Date.parse(w.start)).toBe(Date.parse(g.from.utc));
  expect(Date.parse(w.elapsed)).toBe(Date.parse(g.readings.elapsed.utc));
  expect(Date.parse(w.onTheClock)).toBe(Date.parse(g.readings.wall_clock.utc));
  expect(w.clockMinutes / 60).toBe(Number(g.readings.wall_clock_hours));
  expect(w.byClock).toBe(false);
  expect(wait(2026, 10, 31)).toMatchObject({ clockMinutes: 49 * 60, elapsedMinutes: 48 * 60, byClock: true });
  expect(wait(2026, 6, 9)).toMatchObject({ clockMinutes: 48 * 60, elapsedMinutes: 48 * 60 });
});

describe("operations", () => {
  test("no schedule beats the exact one, and it never double-books a retort", () => {
    for (let seed = 1; seed <= 60; seed++) {
      const l = { seed, cases: 3 + (seed % 5), best: true };
      const a = ask<Day>(dayRequest(l));
      expect(a.makespan).toBeLessThanOrEqual(a.inOrder.makespan);
      for (const side of [a, a.inOrder]) {
        expect(side.cycles.map((c) => c.id).sort()).toEqual(jobs(l).map((j) => j.id));
        expect(Math.max(...side.cycles.map((c) => c.end))).toBe(side.makespan);
        for (const r of [0, 1]) {
          const mine = side.cycles.filter((c) => c.retort === r).sort((x, y) => x.start - y.start);
          for (let i = 1; i < mine.length; i++) expect(mine[i]!.start).toBeGreaterThanOrEqual(mine[i - 1]!.end);
        }
        for (const c of side.cycles) expect(c.start).toBeGreaterThanOrEqual(jobs(l).find((j) => j.id === c.id)!.ready);
      }
    }
  });
  test("the trade solver matches a check of every subset", () => {
    let best = Infinity;
    for (let mask = 0; mask < 1 << cases.length; mask++) {
      const keep = cases.filter((_, i) => mask & (1 << i));
      if (keep.length <= SLOTS) best = Math.min(best, cases.reduce((sum, [id, own, out]) => sum + (keep.some(([k]) => k === id) ? own : out), 0));
    }
    expect(ask<Trade>(tradeRequest).best.cost).toBe(best);
  });
  test("every legal routing pick shows the actual cost and the four largest savings", () => {
    const plan = ask<Trade>(tradeRequest);
    expect(plan.best).toEqual({ cost: 263_000, inHouse: ["C", "E", "F", "G"] });
    expect(plan.inOrder).toEqual({ cost: 317_000, inHouse: ["A", "B", "C", "D"] });
    const price = (cents: number) => "$" + (cents / 100).toLocaleString("en-US");
    let checked = 0;
    for (let mask = 0; mask < 1 << cases.length; mask++) {
      const keep = cases.filter((_, i) => mask & (1 << i)).map(([id]) => id);
      if (keep.length > SLOTS) continue;
      const cost = cases.reduce((sum, [, own, out], i) => sum + (mask & (1 << i) ? own : out), 0);
      const html = tradeView(keep, plan, true, true);
      expect(html).not.toContain(" disabled");
      expect(html.match(/aria-pressed="true"/g) ?? []).toHaveLength(keep.length);
      expect(html).toContain("C, E, F and G");
      expect(html).toContain("ranks each case");
      expect(html).not.toMatch(/checks every way|nothing beats/i);
      expect(html).toContain("<b>$2,630</b>");
      if (keep.length) expect(html).toContain(`<b>${price(cost)}</b>`);
      const delta = (keep.length ? cost : plan.inOrder.cost) - plan.best.cost;
      expect(html).toContain(delta ? `<b>${price(delta)}</b>` : "You matched the lowest cost");
      checked++;
    }
    expect(checked).toBe(163);
  });
  test("the desk matches a direct solution of the queue", () => {
    const l = { calls: 6, minutes: 14, patience: 2 };
    for (const most of [0, 4]) {
      const partial = ask<Desk>({ ...deskRequest(l), most });
      expect(() => deskView(l, partial)).toThrow("Missing staffing comparison");
    }
    const [arrive, serve, leave] = [l.calls / 60, 1 / l.minutes, 1 / l.patience];
    for (const s of ask<Desk>(deskRequest(l)).staffed) {
      const p = [1];
      for (let n = 1; n < 400; n++) p.push((p[n - 1]! * arrive) / (Math.min(n, s.people) * serve + Math.max(0, n - s.people) * leave));
      const sum = p.reduce((a, b) => a + b, 0);
      const lost = p.reduce((a, v, n) => a + (v / sum) * Math.max(0, n - s.people) * leave, 0) / arrive;
      expect(s.hangsUp).toBeCloseTo(lost, 6);
    }
  });
  test("the desk rounds each row once and keeps the 2% cutoff visible across the slider grid", () => {
    let above = 0;
    let below = 0;
    for (let calls = 1; calls <= 20; calls++) for (let minutes = 4; minutes <= 30; minutes++) for (let patience = 1; patience <= 10; patience++) {
      const settings = { calls, minutes, patience };
      const answer = ask<Desk>(deskRequest(settings));
      const html = deskView(settings, answer);
      const rows = html.split("<li ").slice(1);
      expect(rows).toHaveLength(5);
      let first = 0;
      for (const [i, row] of rows.entries()) {
        // Balance arrivals against completions and callers leaving the queue.
        const people = i + 1;
        let weight = 1, total = 1, queued = 0;
        for (let n = 1; n <= 160; n++) {
          const waiting = Math.max(0, n - people);
          weight *= (calls / 60) / (Math.min(n, people) / minutes + waiting / patience);
          total += weight;
          queued += waiting * weight;
        }
        const loss = queued / total / patience / (calls / 60);
        expect(answer.staffed[i]?.hangsUp).toBeCloseTo(loss, 8);
        if (!first && loss <= 0.02) first = people;
        expect(row.startsWith('class="on"')).toBe(people === first);
        expect(row.match(/<i[ >]/g)).toHaveLength(50);
        expect(row.match(/class="lost"/g) ?? []).toHaveLength(Math.round(loss * 50));
        if (loss > 0.02 && loss < 0.0205) {
          expect(row).toContain("<b>&gt;2%</b>");
          above++;
        } else if (loss < 0.02 && loss >= 0.0195) {
          expect(row).toContain("<b>&lt;2%</b>");
          below++;
        }
      }
      expect(html).toContain(first ? "at most 2%" : "exceeds 2%");
    }
    expect([above, below]).toEqual([37, 48]);
  }, 60_000);
  test("a cooler keeps its promise at the size given, and one bay fewer does not", () => {
    const l = { share: 8, days: 6, target: 0.01, sites: 4 };
    const p = ask<Plan>(countyRequest(l, 15_000, [0.12, 20]));
    expect(p.turnedAway[p.bays]!).toBeLessThanOrEqual(l.target);
    expect(p.turnedAway[p.bays - 1]!).toBeGreaterThan(l.target);
    expect(p.mean).toBeCloseTo((15_000 * 0.08 * 6) / 365, 9);
    expect(p.saved).toBe(p.separateBays - p.pooledBays);
    // Erlang's loss formula, from its recursion.
    let b = 1;
    for (let n = 1; n <= p.bays; n++) b = (p.peak * b) / (n + p.peak * b);
    expect(p.turnedAway[p.bays]!).toBeCloseTo(b, 9);
  });
  test("the newest week on the chart is the one the report was about", () => {
    const d = deaths.reports as Reports;
    for (let now = 60; now <= d.rows.length; now++) {
      const asked = castRequest(d, now).rows.filter((r) => r.counts.some((c) => c !== null));
      const newest = asked.at(-1)!;
      const last = weeks(d, ask<Cast>(castRequest(d, now))).at(-1)!;
      expect([last.week, last.reported]).toEqual([Number(newest.id), newest.counts.findLast((c) => c !== null)!]);
    }
  });
  test("an estimate uses only what had been published by its date", () => {
    const d = deaths.reports as Reports;
    const later: Reports = { ...d, rows: d.rows.map((r, week) => r.map((v, i) => (week + i + 1 > 105 ? 1 : v))) };
    expect(ask<Cast>(castRequest(later, 105))).toEqual(ask<Cast>(castRequest(d, 105)));
  });
});
