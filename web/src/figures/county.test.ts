import { expect, test } from "bun:test";
import census from "../../data/counties.json";
import deaths from "../../data/deaths.json";
import { ask } from "../kernel";
import { countySearch, type Seasons } from "./_counties";
import { lever, request, view, type Lever, type Plan } from "./county";

const name = census.fields.indexOf("name");
const state = census.fields.indexOf("state");
const last = census.fields.indexOf("deaths2025");
const rows = census.counties.map((row) => {
  const region = String(row[state]);
  const profile = deaths.seasons[region as keyof typeof deaths.seasons];
  if (!profile || profile.length !== 2 || !profile.every(Number.isFinite)) throw Error("Invalid season for " + region);
  const season: Seasons[string] = [profile[0]!, profile[1]!];
  return { place: `${row[name]}, ${region}`, count: Number(row[last]), season };
});

const findCounty = countySearch({
  names: census.counties.map((row) => String(row[name])),
  states: census.counties.map((row) => String(row[state])),
}, rows.map((_, i) => i).sort((a, b) => rows[b]!.count - rows[a]!.count));

test("every full county label selects its own row before larger namesakes", () => {
  expect(rows).toHaveLength(3144);
  for (const [i, { place }] of rows.entries()) {
    expect(findCounty(place)[0], place).toBe(i);
    expect(findCounty(place.replace(",", "").toLowerCase())[0], place).toBe(i);
  }
});

test("county search keeps state codes separate from words in the name", () => {
  const labels = (text: string) => findCounty(text).map((i) => rows[i]!.place);
  expect(labels("Washington, CO")).toEqual(["Washington County, CO"]);
  expect(labels("Franklin IN")).toEqual(["Franklin County, IN"]);
  expect(labels("  dona   ana, nm ")).toEqual(["Doña Ana County, NM"]);
  expect(labels("st louis, MO").sort()).toEqual(["St. Louis County, MO", "St. Louis city, MO"]);
  expect(labels("Washington County, ZZ")).toEqual([]);
  expect(labels(" , ")).toEqual([]);
  expect(labels("Washington")).toHaveLength(7);
  expect(labels("Washington")[0]).toBe("Washington County, OR");
  expect(labels("CO")).toHaveLength(7);
  expect(labels("CO").every((label) => label.endsWith(", CO"))).toBeTrue();
});

// Divide the truncated Poisson sum by its last term and sum backwards.
// This also works when the ordinary exponential and factorial would overflow.
function loss(a: number, n: number) {
  if (a === 0) return 0;
  let total = 1;
  let term = 1;
  for (let k = n; k > 0; k--) {
    term *= k / a;
    total += term;
  }
  return 1 / total;
}

function minimal(a: number, n: number, target: number, label: string) {
  if (a === 0) {
    expect(n, label).toBe(0);
    return;
  }
  expect(Number.isSafeInteger(n) && n >= 1, label).toBeTrue();
  expect(loss(a, n), label).toBeLessThanOrEqual(target);
  expect(loss(a, n - 1), label).toBeGreaterThan(target);
}

for (const l of [
  lever,
  { days: 2, sites: 1, share: 1, target: 0.05 },
  { days: 7, sites: 4, share: 20, target: 0.001 },
  { days: 14, sites: 12, share: 40, target: 0.01 },
]) {
  test(`all counties meet the loss target at the smallest sizes for ${JSON.stringify(l)}`, () => {
    expect(rows).toHaveLength(3144);
    for (const { place, count, season } of rows) {
      const q = request(l, count, season);
      const calls = (count * l.share) / 100;
      expect(q.cases, place).toBe(calls);
      const p = ask<Plan>(q);
      const mean = (calls * l.days) / 365;
      const phase = (Math.PI * l.days) / 365;
      const swing = mean * season[0] * Math.sin(phase) / phase;
      const peak = mean + swing;
      expect(p.mean, place).toBeCloseTo(mean, 9);
      expect(p.peak, place).toBeCloseTo(peak, 9);
      expect(p.peakLagDays, place).toBe(swing > 0 ? l.days / 2 : null);
      expect(p.curve, place).toHaveLength(53);
      expect(p.over, place).toHaveLength(53);
      expect(p.over.every((v) => Number.isFinite(v) && v >= 0 && v <= 1), place).toBeTrue();
      expect(p.curve.every((v, i) => Math.abs(v - mean - swing * Math.sin(2 * Math.PI * 7 * i / 365 - phase)) < 1e-9), place).toBeTrue();
      minimal(mean, p.averageBays, l.target, place);
      minimal(peak, p.bays, l.target, place);
      minimal(peak * l.sites, p.pooledBays, l.target, place);
      expect(p.separateBays, place).toBe(l.sites * p.bays);
      expect(p.saved, place).toBe(p.separateBays - p.pooledBays);
      for (let n = Math.max(0, p.bays - 1); n <= p.bays + 1; n++) {
        expect(p.turnedAway[n]!, place).toBeCloseTo(loss(peak, n), 10);
      }
    }
  }, 120_000);
}

function scenario(place: string, l: Lever = lever) {
  const { count, season } = rows.find((row) => row.place === place)!;
  const plan = ask<Plan>(request(l, count, season));
  const html = view(l, place, count, season, plan);
  expect(html).not.toMatch(/NaN|Infinity|undefined|−\d+ bays/);
  return { plan, html };
}

test("the atlas distinguishes a zero year from a fraction of one call", () => {
  const empty = scenario("Kalawao County, HI");
  expect(empty.plan).toMatchObject({ mean: 0, peak: 0, bays: 0, pooledBays: 0, saved: 0, peakLagDays: null });
  expect(empty.plan.turnedAway.every((value) => value === 0)).toBeTrue();
  expect(empty.html).toContain("zero expected calls");
  expect(empty.html).not.toMatch(/<svg|class="odds"|class="pool"|around Jan/);
  const small = scenario("McPherson County, NE");
  expect(small.plan).toMatchObject({ bays: 1, pooledBays: 2 });
  expect(small.html).toContain("Expected calls a year</dt><dd>0.16</dd>");
  expect(small.html).toContain("Average demand</dt><dd>&lt;0.01</dd>");
  expect(small.html).toContain("1 bay meets the 1% target");
});

test("between samples Bristol needs the fourth bay and Rankin the sixteenth shared bay", () => {
  const bristol = scenario("Bristol city, VA");
  expect(bristol.plan).toMatchObject({ bays: 4, pooledBays: 6 });
  expect(Math.max(...bristol.plan.curve)).toBeLessThan(bristol.plan.peak);
  expect(bristol.plan.turnedAway[3]!).toBeGreaterThan(0.01);
  expect(bristol.html).toContain("Demand around Jan 16");
  expect(bristol.html).toContain("<b>&gt;1%</b>");
  expect(bristol.html).toContain("Erlang B");
  const rankin = scenario("Rankin County, MS");
  expect(rankin.plan).toMatchObject({ bays: 7, pooledBays: 16 });
  expect(rankin.html).toContain("116.24");
  expect(rankin.html).toContain("<b>16</b>");
});

test("peak dates wrap, and a constant year has neither a peak marker nor a peak date", () => {
  for (const [season, days, peak] of [
    [[0.14, 364], 6, "Jan 3"], [[0.14, 362], 6, "Jan 1"], [[0, 0], 6, null], [[0.08, 12], 365, null],
  ] as const) {
    const s: Seasons[string] = [...season];
    const l = { ...lever, days };
    const p = ask<Plan>(request(l, 25, s));
    const html = view(l, "A & B", 25, s, p);
    expect(html).toContain("A &amp; B");
    expect(html).not.toMatch(/NaN|Infinity/);
    expect(html.includes('class="stem"')).toBe(peak !== null);
    if (peak !== null) expect(html).toContain("Demand around " + peak);
    else {
      expect(p.peakLagDays).toBeNull();
      expect(p.mean).toBe(p.peak);
      expect(html).not.toContain("around ");
    }
    const points = html.match(/<path class="line" d="M([^"]+)"/)![1]!.split("L");
    expect(points[0]!.split(" ")[1]).toBe(points.at(-1)!.split(" ")[1]);
  }
});

test("a target reached exactly counts, and the next tighter target requires another bay", () => {
  const at = (target: number) => ask<Plan>({ op: "plan", cases: 365, amplitude: 0, days: 1, sites: 1, target });
  expect(at(0.5)).toMatchObject({ mean: 1, peak: 1, bays: 1, pooledBays: 1 });
  expect(at(0.5 - Number.EPSILON)).toMatchObject({ bays: 2, pooledBays: 2 });
});

test("high load reports any shortfall and the number of bays omitted from the drawing", () => {
  const { plan, html } = scenario("Los Angeles County, CA", { days: 14, sites: 12, share: 40, target: 0.05 });
  expect(plan).toMatchObject({ bays: 1085, pooledBays: 12848 });
  expect(html).toContain("40 bays below rounded peak demand");
  expect(html).toContain("Showing the first 760 of 1,085 bays.");
});
