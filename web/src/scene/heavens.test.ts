import { expect, test } from "bun:test";
import { SIX_PM } from "../model/shift";
import { heavens } from "./heavens";

/** The first minute after `from` at which `now` first holds. */
const first = (from: number, now: (t: number) => boolean) => {
  for (let t = from; t < from + 86400; t += 60) if (now(t)) return t;
  throw Error("never");
};
const utc = (s: string) => Date.parse(s) / 1000;

test("the sun sets over Greenwich when the almanac says", () => {
  // 21 June 2026, sunset 20:21 UTC at 51.48 N, 0 W; the disc's edge refracted to the horizon is -0.833.
  const down = first(utc("2026-06-21T18:00:00Z"), (t) => heavens(t, 51.48, 0).sun.height < -0.833);
  expect(Math.abs(down - utc("2026-06-21T20:21:00Z"))).toBeLessThan(180);
});
test("the noon sun stands due south at the right height", () => {
  // Memphis at the December solstice: 90 - 35.15 - 23.44.
  const noon = [...Array(240)].map((_, i) => heavens(utc("2026-12-21T16:00:00Z") + i * 60, 35.15, -90.05).sun).reduce((a, b) => (b.height > a.height ? b : a));
  expect(noon.height).toBeCloseTo(31.41, 1);
  expect(Math.abs(noon.round)).toBeLessThan(0.5);
});
test("the sun sets in the west, which is toward -x", () => {
  const { round } = heavens(utc("2026-03-20T23:30:00Z"), 35.15, -90.05).sun;
  expect(Math.sin((round * Math.PI) / 180)).toBeLessThan(-0.9);
});
test("the moon is half lit at last quarter and full at full moon", () => {
  // Last quarter 1 December 2026 06:09 UTC; full moon 24 December 2026 01:28 UTC.
  expect(Math.abs(heavens(utc("2026-12-01T06:09:00Z"), 0, 0).moon.lit - 0.5)).toBeLessThan(0.01);
  expect(heavens(utc("2026-12-24T01:28:00Z"), 0, 0).moon.lit).toBeGreaterThan(0.99);
});
test("on the practice night it is dark by six and the moon rises near midnight", () => {
  expect(heavens(SIX_PM, 35.15, -90.05).sun.height).toBeLessThan(-12);
  const up = first(SIX_PM, (t) => heavens(t, 35.15, -90.05).moon.height > -0.3);
  expect((up - SIX_PM) / 3600).toBeGreaterThan(5);
  expect((up - SIX_PM) / 3600).toBeLessThan(7);
});
