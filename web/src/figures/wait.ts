/** A 48-hour wait across a clock change, read by the stopwatch and by the clock on the wall. */
import { civil, instant, offset, wait, ZONE, type Civil } from "../model/clock";
import { $, seg } from "./lib";

export const HOURS = 48;
const HOUR = 36e5;
const starts: Record<string, Civil> = {
  spring: { y: 2026, m: 3, d: 7, h: 22, min: 0 },
  plain: { y: 2026, m: 6, d: 9, h: 22, min: 0 },
  autumn: { y: 2026, m: 10, d: 31, h: 22, min: 0 },
};
const day = new Intl.DateTimeFormat("en-US", { timeZone: ZONE, weekday: "short", month: "short", day: "numeric" });
const time = new Intl.DateTimeFormat("en-US", { timeZone: ZONE, hour: "numeric", minute: "2-digit", timeZoneName: "short" });
/** Browsers disagree about the space before AM and PM. */
const at = (ms: number) => `${day.format(ms)}, ${time.format(ms)}`.replace(/\u202f/g, " ");

export function parse(v: string): Civil | undefined {
  const m = /^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d)/.exec(v);
  return m ? { y: +m[1]!, m: +m[2]!, d: +m[3]!, h: +m[4]!, min: +m[5]! } : undefined;
}
export const local = (c: Civil) => `${c.y}-${[c.m, c.d].map((n) => String(n).padStart(2, "0")).join("-")}T${[c.h, c.min].map((n) => String(n).padStart(2, "0")).join(":")}`;

export function view(c: Civil) {
  const w = wait(c, HOURS);
  const first = w.start - 3 * HOUR;
  const last = Math.max(w.elapsed, w.wall) + 5 * HOUR;
  const x = (ms: number) => ((ms - first) / (last - first)) * 100;
  const span = (from: number, to: number) => `left:${x(from).toFixed(3)}%;width:${(x(to) - x(from)).toFixed(3)}%`;
  // Nights run from six in the evening to six in the morning, by the clock on the wall.
  const nights: string[] = [];
  const days: string[] = [];
  const zero = civil(first);
  for (let d = -1; d < 4; d++) {
    const date = new Date(Date.UTC(zero.y, zero.m - 1, zero.d + d));
    const on = (h: number, more = 0) => {
      const n = new Date(date.getTime() + more * 864e5);
      return instant({ y: n.getUTCFullYear(), m: n.getUTCMonth() + 1, d: n.getUTCDate(), h, min: 0 }).ms;
    };
    const [dusk, dawn] = [Math.max(first, on(18)), Math.min(last, on(6, 1))];
    if (dawn > dusk) nights.push(`<i style="${span(dusk, dawn)}"></i>`);
    const noon = on(12);
    if (noon > first && noon < last) days.push(`<span style="left:${x(noon).toFixed(2)}%">${day.format(noon).split(",")[0]}</span>`);
  }
  let change = "";
  for (let ms = first; ms < last; ms += HOUR)
    if (offset(ms) !== offset(ms + HOUR)) {
      const forward = offset(ms + HOUR) > offset(ms);
      change = `<b class="change" style="left:${x(ms + HOUR).toFixed(2)}%"><span>${forward ? "2 am becomes 3 am" : "2 am becomes 1 am"}</span></b>`;
      break;
    }
  const row = (name: string, hours: number, ms: number, binds: boolean) =>
    `<div class="read-row${binds ? " binds" : ""}"><p><b>${name}</b><span>${at(ms)}</span></p><div class="read-track"><i style="${span(w.start, ms)}"><b>${hours} h</b></i></div></div>`;
  const say =
    w.binding === "same"
      ? "No clock change falls inside this wait, so both readings end together."
      : w.binding === "elapsed"
        ? `The clocks jumped forward during the wait. Going by the wall clock would release the person after ${w.wallHours} hours.`
        : `The clocks went back during the wait, so the wall clock takes ${w.wallHours} hours to come round. The rule file doesn’t say which reading it means, so the later one applies.`;
  return `<div class="waits"><p class="from">Time of death on the certificate<b>${at(w.start)}</b></p><div class="wait-chart"><div class="sky" aria-hidden="true">${nights.join("")}${change}</div>${row("Counting elapsed hours", HOURS, w.elapsed, w.binding !== "wall")}${row("Reading the wall clock", w.wallHours, w.wall, w.binding !== "elapsed")}<p class="axis" aria-hidden="true">${days.join("")}</p></div><p class="wait-say">${say}</p></div>`;
}
export const first = starts.spring!;

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const input = $<HTMLInputElement>(root, 'input[type="datetime-local"]');
  const pick = seg(root, "start", (v) => {
    out.innerHTML = view(starts[v]!);
    input.value = local(starts[v]!);
  });
  input.addEventListener("input", () => {
    const c = parse(input.value);
    if (!c || c.y < 2007 || c.y > 2060) return;
    pick.set(Object.keys(starts).find((k) => local(starts[k]!) === local(c)) ?? "");
    out.innerHTML = view(c);
  });
}
