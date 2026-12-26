/** The page's twin against the project's own solver: tools/twin.py asked scripts/us_headroom.py the same questions of the same network. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { gunzipSync } from "node:zlib";
import { geoAlbersUsa } from "d3-geo";
import check from "../../data/twin-check.json";
import meta from "../../data/twin.json";
import { planView } from "../figures/lab";
import { Flow, OUT, project, Twin, unproject, type Event } from "./twin";

const twin = new Twin(gunzipSync(readFileSync(`${import.meta.dir}/../../data/twin.bin`)), meta);

test("carries every resident and every listing", () => {
  expect(twin.people.reduce((a, b) => a + b, 0)).toBe(331_449_281);
  expect(twin.listings.reduce((a, b) => a + b, 0)).toBe(19_726);
  expect(twin.within + twin.apply({ kind: "none" }).far).toBe(331_449_281);
});

for (const want of check.answers)
  test(`agrees with us_headroom.py: ${JSON.stringify(want.ask)}`, () => {
    const got = twin.apply(want.ask as Event);
    expect(twin.closed.reduce((a, b) => a + b, 0)).toBe(want.sites);
    expect([twin.within, got.moved + got.out, got.out, got.moved]).toEqual([want.within, want.displaced, want.outside, want.reachable]);
    for (const [extra, best, nearest] of want.curve) {
      const r = twin.recover(extra!);
      expect([r.best, r.nearest, r.cut]).toEqual([best!, nearest!, best!]);
    }
  });

test("agrees with the solver through the winter", () => {
  for (const { day, sites, outside } of check.days) {
    const got = twin.apply({ kind: "cold", threshold: 3, day });
    expect([twin.closed.reduce((a, b) => a + b, 0), got.out]).toEqual([sites, outside]);
  }
});

test("looking over the winter leaves the event on show, and its plan, as they were", () => {
  const event: Event = { kind: "cold", threshold: 3, day: 22 };
  const outcome = twin.apply(event);
  const plan = twin.recover(50);
  const winter = twin.season("snow", 15);
  expect(winter).toHaveLength(90);
  expect(winter[50]).toBe(twin.apply({ kind: "snow", threshold: 15, day: 50 }).out);
  twin.apply(event);
  twin.season("cold", 5);
  expect(twin.recover(50)).toEqual(plan);
  expect(plan.reachable).toBe(outcome.moved);
});

test("the plan is described by what it does", () => {
  const outcome = { closed: 9, far: 0, same: 0, moved: 500, out: 100 };
  const said = (plan: Partial<Parameters<typeof planView>[1]>, o = outcome) => planView(o, { extra: 25, best: 0, nearest: 0, cut: 0, reachable: 500, ...plan });
  expect(said({ best: 300, nearest: 100 })).toContain("3.0 times");
  expect(said({ best: 102, nearest: 100 })).toContain("about as good as it gets");
  expect(said({ best: 300 })).toContain("would place nobody");
  expect(said({ extra: 0 })).toContain("With no extra room");
  expect(said({})).toContain("isn’t enough for anybody new");
  expect(said({ reachable: 0 }, { ...outcome, moved: 0 })).toContain("lost the rest too");
  expect(said({ reachable: 0 }, { ...outcome, moved: 0, out: 0 })).toContain("still open");
});

test("the county sweep gives what losing the county gives", () => {
  for (const county of [100, 1500, 2600, 3000, ...check.answers.flatMap((a) => ("county" in a.ask ? [a.ask.county!] : []))]) {
    expect(twin.loseCounty(county)).toBe(twin.apply({ kind: "county", county }).out);
  }
});

test("overlapping outage searches count each tract once and leave the displayed plan intact", () => {
  twin.apply({ kind: "cold", day: 21, threshold: 3 });
  const plan = twin.recover(25);
  const closed = twin.closed.slice(), state = twin.state.slice(), share = twin.share.slice();
  for (const { ask, outside } of check.answers) {
    if (ask.kind !== "circle" && ask.kind !== "county") continue;
    // Closing every cell visits even tracts with hundreds of nearby cells.
    // A leftover closure flag would also change the next, local answer.
    expect(twin.loseCircle(0, 0, 21_000)).toBe(twin.within);
    const lost = ask.kind === "circle" ? twin.loseCircle(ask.lat!, ask.lon!, ask.km!) : twin.loseCounty(ask.county!);
    expect(lost).toBe(outside);
  }
  expect(twin.closed).toEqual(closed);
  expect(twin.state).toEqual(state);
  expect(twin.share).toEqual(share);
  expect(twin.recover(25)).toEqual(plan);
});

test("a circle loses the same people either way", () => {
  for (const [lat, lon, km] of [[29.76, -95.37, 60], [41.88, -87.63, 40], [61.2, -149.9, 90]] as const)
    expect(twin.loseCircle(lat, lon, km)).toBe(twin.apply({ kind: "circle", lat, lon, km }).out);
});

test("outage circles match a full great-circle scan down to the last cell", () => {
  const rad = Math.PI / 180;
  const earth = 6371.0088;
  const y = twin.cellLat[0]! / meta.grid, x = twin.cellLon[0]! / meta.grid;
  // Independent haversine distances, with one cell a millimetre inside
  // and then outside the circle. A coarse search alone would admit both.
  for (const [lat, lon, km] of [
    [y, x, 0], [y + 1, x, earth * rad + 0.000001], [y + 1, x, earth * rad - 0.000001],
    [39.5, -119.8, 5 * 1.609344], [40.7, -74, 40 * 1.609344], [61.2, -149.9, 150 * 1.609344],
    [52, 179.9, 1500], [90, 0, 3000], [-90, 0, 21_000],
  ] as const) {
    const expected = new Uint8Array(twin.cellLat.length);
    for (let j = 0; j < expected.length; j++) {
      const a = twin.cellLat[j]! / meta.grid, b = twin.cellLon[j]! / meta.grid;
      const h = Math.sin((a - lat) * rad / 2) ** 2 + Math.cos(a * rad) * Math.cos(lat * rad) * Math.sin((b - lon) * rad / 2) ** 2;
      if (2 * earth * Math.asin(Math.sqrt(h)) <= km) expected[j] = 1;
    }
    const lost = twin.loseCircle(lat, lon, km);
    expect(twin.apply({ kind: "circle", lat, lon, km }).out).toBe(lost);
    expect(twin.closed).toEqual(expected);
  }
});

test("the tracts the plan places add up to the plan", () => {
  twin.apply({ kind: "cold", threshold: 3, day: 22 });
  const plan = twin.recover(25);
  let placed = 0;
  twin.share.forEach((s, i) => (placed += (s / 255) * twin.people[i]!));
  expect(Math.abs(placed / plan.best - 1)).toBeLessThan(0.01);
});

test("nobody marked out has anywhere open", () => {
  const o = twin.apply({ kind: "circle", lat: 39.96, lon: -83, km: 80 });
  let n = 0;
  twin.state.forEach((s, i) => (n += s === OUT ? twin.people[i]! : 0));
  expect(n).toBe(o.out);
  expect(o.far + o.same + o.moved + o.out).toBe(331_449_281);
});

test("maximum flow on a graph small enough to do by hand", () => {
  const f = new Flow(6, 7);
  for (const [a, b, room] of [[0, 1, 10], [0, 2, 10], [1, 3, 4], [1, 4, 8], [2, 4, 9], [3, 5, 10], [4, 5, 10]] as const) f.add(a, b, room);
  expect(f.maximum()).toEqual({ value: 14, cut: 14 });
});

test("the map matches d3’s, both ways", () => {
  const d3 = geoAlbersUsa().scale(1).translate([0, 0]);
  for (const [lon, lat] of [[-74, 40.7], [-122.4, 37.8], [-95.4, 29.8], [-149.9, 61.2], [-157.9, 21.3], [-80.2, 25.8], [-131.6, 55.3]] as const) {
    const [x, y] = project(lon, lat);
    const want = d3([lon, lat])!;
    expect(x).toBeCloseTo(want[0], 6);
    expect(y).toBeCloseTo(want[1], 6);
    const [backLon, backLat] = unproject(x, y);
    expect(backLon).toBeCloseTo(lon, 6);
    expect(backLat).toBeCloseTo(lat, 6);
  }
});

test("a point far off the map is still a place", () => {
  for (const [x, y] of [[0, -0.9], [0, -2], [3, 3], [-2, 0]] as const) for (const v of unproject(x, y)) expect(Number.isFinite(v)).toBe(true);
});
