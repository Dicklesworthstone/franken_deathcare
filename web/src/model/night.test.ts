/** The staffing figures and the hero run the same small queue, so it gets checked against slower, plainer counts. */
import { describe, expect, test } from "bun:test";
import { treemap } from "../chapters/progress";
import { busiest, DAY, DAYS, inCooler, NIGHT, places, run, simulate, YEARS } from "./night";

const lever = { calls: 900, crews: 2, bays: 14 };
const base = simulate(lever);

describe("the queue", () => {
  test("place shares add up, and volume is close to the setting", () => {
    expect(places.reduce((s, p) => s + p.share, 0)).toBeCloseTo(1, 12);
    expect(Math.abs(base.cases.length / YEARS - lever.calls)).toBeLessThan(30);
  });
  test("a smaller company gets some of the same calls", () => {
    const more = new Set(run({ calls: 1200, crews: 2 }).map((c) => c.call));
    expect(base.cases.every((c) => more.has(c.call))).toBe(true);
  });
  test("a crew is never in two places", () => {
    const home: number[] = [];
    for (const c of base.cases) {
      expect(c.out).toBeGreaterThanOrEqual(Math.max(c.call, home[c.crew] ?? 0));
      home[c.crew] = c.home;
    }
  });
  test("another crew never makes a call wait longer", () => {
    const three = run({ calls: 900, crews: 3 });
    expect(base.cases.every((c, i) => three[i]!.door <= c.door + 1e-6)).toBe(true);
  });
});

describe("the answers", () => {
  test("every call is in the chart, and nine in ten beat the slow mark", () => {
    expect(base.waits.reduce((a, b) => a + b, 0)).toBe(base.cases.length);
    const slower = base.cases.filter((c) => c.door - c.call > base.slow).length;
    expect(slower / base.cases.length).toBeLessThanOrEqual(0.1);
    expect(slower / base.cases.length).toBeGreaterThan(0.097);
  });
  test("each day's peak is the most people present at any arrival, or at midnight", () => {
    for (let day = 0; day < DAYS; day += 97) {
      const moments = [day * DAY, ...base.cases.filter((c) => c.home >= day * DAY && c.home < (day + 1) * DAY).map((c) => c.home)];
      expect(base.peak[day]).toBe(Math.max(...moments.map((m) => inCooler(base.cases, m))));
    }
  });
  test("more bays leave fewer days short, and the days are counted per year", () => {
    expect(base.over).toBe(base.peak.filter((n) => n > 14).length / YEARS);
    expect(simulate({ ...lever, bays: 16 }).over).toBeLessThan(base.over);
  });
  test("bays in use matches the average stay", () => {
    const minutes = base.cases.reduce((s, c) => s + Math.min(c.gone, DAYS * DAY) - Math.min(c.home, DAYS * DAY), 0);
    expect(base.bayBusy).toBeCloseTo(minutes / (14 * DAYS * DAY), 9);
  });
});

test("the busiest night holds the most calls of any night, whatever the crews", () => {
  const night = busiest(base.cases);
  const most = Math.max(...Array.from({ length: DAYS - 1 }, (_, d) => base.cases.filter((c) => c.call >= d * DAY + 1320 && c.call < d * DAY + 1320 + NIGHT).length));
  expect(night.calls.length).toBe(most);
  expect(busiest(run({ calls: 900, crews: 4 })).day).toBe(night.day);
});

test("the code map gives each part its share of the area", () => {
  const values = [106, 53, 51, 49, 34, 27, 24, 19, 13, 7];
  const sum = values.reduce((a, b) => a + b, 0);
  for (const aspect of [3, 0.62]) treemap(values, aspect).forEach((t, i) => expect(t.w * t.h).toBeCloseTo((values[i]! / sum) * 10000, 6));
});
