import { expect, test } from "bun:test";
import type { Trip } from "../model/shift";
import { Clock, type Drives } from "./night";

const trip = { van: 0, place: "home", call: 95, out: 100, door: 120, leave: 150, home: 170 } as Trip;
const never: Drives = () => {
  throw Error("no van is out");
};
const at = (minutes: number) => {
  const clock = new Clock([trip], minutes);
  clock.playing = true;
  return clock;
};

test("a frame that takes no time, or less than none, leaves the clock alone", () => {
  const clock = at(20);
  clock.run(0, never);
  clock.run(-0.4, never);
  expect(clock.minutes).toBe(20);
});

test("the clock stops for the moment a van sets off, however long the frame", () => {
  const clock = at(99.9);
  clock.run(5, never);
  expect(clock.minutes).toBe(100);
});

test("on the road the clock goes by how far the van has come, and never back", () => {
  const clock = at(110);
  clock.run(0.016, () => 0.75);
  const then = clock.minutes;
  expect(then).toBeGreaterThan(110);
  clock.run(0.016, () => 0.2);
  expect(clock.minutes).toBe(then);
});
