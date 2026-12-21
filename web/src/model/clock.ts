/** A waiting period read two ways across a daylight-saving change (ADR-TIME-03): elapsed hours, or the wall clock. */
export const ZONE = "America/Chicago";
const parts = new Intl.DateTimeFormat("en-US", {
  timeZone: ZONE,
  hourCycle: "h23",
  year: "numeric",
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
});
export interface Civil {
  y: number;
  m: number;
  d: number;
  h: number;
  min: number;
}
export function civil(ms: number): Civil {
  const p = Object.fromEntries(parts.formatToParts(ms).map((x) => [x.type, Number(x.value)]));
  return { y: p.year!, m: p.month!, d: p.day!, h: p.hour!, min: p.minute! };
}
const asUtc = (c: Civil) => Date.UTC(c.y, c.m - 1, c.d, c.h, c.min);
export const offset = (ms: number) => asUtc(civil(ms)) - ms;
/** The first instant showing this civil time, and whether the clocks skipped over it. */
export function instant(c: Civil): { ms: number; gap: boolean } {
  const naive = asUtc(c);
  const options = [offset(naive - 864e5), offset(naive + 864e5)].map((o) => naive - o);
  const exact = options.filter((ms) => asUtc(civil(ms)) === naive);
  return exact.length ? { ms: Math.min(...exact), gap: false } : { ms: Math.max(...options), gap: true };
}
export interface Wait {
  start: number;
  elapsed: number;
  wall: number;
  wallHours: number;
  binding: "elapsed" | "wall" | "same";
}
/** A minimum wait binds at the later of the two readings. */
export function wait(from: Civil, hours: number): Wait {
  const start = instant(from).ms;
  const elapsed = start + hours * 36e5;
  const target = new Date(asUtc(from) + hours * 36e5);
  const wall = instant({
    y: target.getUTCFullYear(),
    m: target.getUTCMonth() + 1,
    d: target.getUTCDate(),
    h: target.getUTCHours(),
    min: target.getUTCMinutes(),
  }).ms;
  return {
    start,
    elapsed,
    wall,
    wallHours: (wall - start) / 36e5,
    binding: wall === elapsed ? "same" : elapsed > wall ? "elapsed" : "wall",
  };
}
