/** Check the exact engine the private site packages, including the distinction between a start and a deadline. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { bind } from "../client/engine";
import { refusal, request, START, starts, view, type Answer } from "./wait";

const ask = bind(new WebAssembly.Module(readFileSync(join(import.meta.dir, "../../wasm/pkg/engine.wasm"))));
const clock = (local: string) => ask<Answer>(request(local)!);

test("the field accepts complete minutes within its stated years without rounding", () => {
  expect(request("2007-01-01T00:00")).toEqual({ op: "clock", year: 2007, month: 1, day: 1, hour: 0, minute: 0 });
  expect(request(START + ":00.000")).toEqual(request(START));
  expect(clock("2060-12-31T23:59").binding).toBe("2061-01-02T23:59:00-06:00");
  for (const bad of ["", "2027-03-12T22:", START + "Z", START + ":01", START + ":00.001", "2006-12-31T23:59", "2061-01-01T00:00"]) {
    expect(request(bad)).toBeUndefined();
  }
});

test("the presets highlight the later deadline and both readings when they tie", () => {
  for (const [key, hours, deadline] of [
    ["spring", 47, "2027-03-14T23:00:00-05:00"],
    ["plain", 48, "2027-06-10T22:00:00-05:00"],
    ["autumn", 49, "2027-11-07T22:00:00-06:00"],
  ] as const) {
    const result = clock(starts[key]!);
    expect(result.elapsedMinutes).toBe(2880);
    expect(result.clockMinutes).toBe(60 * hours);
    expect(result.binding).toBe(deadline);
    expect(result.bindingMinutes).toBe(Math.max(48, hours) * 60);
    const html = view(result);
    expect(html).toContain(`<b>${hours} h</b>`);
    expect(html.match(/read-row binds/g)?.length).toBe(hours === 48 ? 2 : 1);
    expect(html).toContain(`class="read-row binds"><p><b>${hours === 49 ? "The clock on the wall" : "Hours that pass"}</b>`);
  }
});

test("a deadline in the skipped hour advances to its first valid minute, including a tie", () => {
  for (const minute of ["00", "01", "30", "59"]) {
    const result = clock("2027-03-12T02:" + minute);
    expect(result.onTheClock).toBe("2027-03-14T03:00:00-05:00");
    expect(result.clockMinutes).toBe(2880 - Number(minute));
    expect(result.binding).toBe(`2027-03-14T03:${minute}:00-05:00`);
    const html = view(result);
    expect(html).toContain("first valid minute");
    expect(html).not.toContain("No clock change");
    expect(html).toContain(minute === "00" ? "Both readings end together" : `47 h ${60 - Number(minute)} min`);
  }
});

test("a repeated deadline uses the later offset but an ambiguous or missing start refuses", () => {
  const autumn = clock("2027-11-05T01:30");
  expect(autumn.onTheClock).toBe("2027-11-07T01:30:00-06:00");
  expect(autumn.bindingMinutes).toBe(2940);
  for (const [local, reason, explanation] of [
    ["2027-03-14T02:30", "NonexistentGap", "skipped hour"],
    ["2027-11-07T01:30", "AmbiguousFoldWithoutOffset", "repeated hour"],
    ["2027-02-29T12:00", "InvalidDate", "valid Central date"],
  ] as const) {
    let message = "";
    try {
      clock(local);
    } catch (error) {
      if (error instanceof Error) message = error.message;
    }
    expect(message).toContain(reason);
    expect(refusal(message)).toContain(explanation);
    expect(refusal(message)).toContain("FDCARE-REF-109");
    expect(refusal(message)).not.toContain(reason);
    expect(clock(START).bindingMinutes).toBe(2880);
  }
  expect(refusal("unavailable")).toBeUndefined();
});
