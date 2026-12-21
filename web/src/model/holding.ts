/**
 * The holding clock's temperature rule, ported from `evaluate_holding_clock_status` in
 * crates/fdcare-world/src/custody.rs. A display that shows one decimal place stands for a range of
 * temperatures, and the whole range has to be at or below 40 °F before the clock stops.
 */
export const BOUND_F = 40;
export const LIMIT_HOURS = 24;

export type Reading = { scale: "C" | "F"; tenths: number };
export type Probe = { reading: boolean; fresh: boolean; calibrated: boolean };

/** The range a displayed value stands for, in exact hundredths of a degree on its own scale. */
export const span = (r: Reading): [number, number] => [r.tenths * 10 - 5, r.tenths * 10 + 5];
const toF = (hundredths: number) => (hundredths * 9) / 500 + 32;
export const spanF = (r: Reading): [number, number] => {
  const [lo, hi] = span(r);
  return r.scale === "C" ? [toF(lo), toF(hi)] : [lo / 100, hi / 100];
};

/** Exact integer comparison against 40 °F, which is 4000/9 hundredths of a degree Celsius. */
function bound(r: Reading): "cold" | "warm" | "straddles" {
  const [lo, hi] = span(r);
  const k = r.scale === "C" ? 9 : 1;
  // The displayed interval is half-open, [lo, hi), so hi may equal the bound.
  if (hi * k <= 4000) return "cold";
  if (lo * k > 4000) return "warm";
  return "straddles";
}

export type Outcome = {
  stops: boolean;
  reason: "cold" | "warm" | "straddles" | "stale" | "uncalibrated" | "setpoint";
  breached: boolean;
};
export function holding(r: Reading, p: Probe, hours: number): Outcome {
  const reason = !p.calibrated ? "uncalibrated" : !p.reading ? "setpoint" : !p.fresh ? "stale" : bound(r);
  const stops = reason === "cold";
  return { stops, reason, breached: !stops && hours > LIMIT_HOURS };
}
