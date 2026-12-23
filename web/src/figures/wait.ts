/** A 48-hour wait across a clock change, read by the stopwatch and by the clock on the wall. The project's legal clock decides which applies. */
import { $, kernel, seg, whenStill } from "./lib";

const HOUR = 36e5;
const ZONE = "America/Chicago";
/** Local times in the form a date field uses. */
export const starts: Record<string, string> = { spring: "2027-03-12T22:00", plain: "2027-06-08T22:00", autumn: "2027-11-05T22:00" };
export const START = starts.spring!;

/** Local times with their offset from UTC, as the engine writes them. */
export interface Answer {
  start: string;
  elapsed: string;
  onTheClock: string;
  binding: string;
  bindingMinutes: number;
  byClock: boolean;
  elapsedMinutes: number;
  clockMinutes: number;
}
export function request(local: string) {
  const m = /^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d)/.exec(local);
  if (!m) return undefined;
  const [year, month, day, hour, minute] = m.slice(1).map(Number) as [number, number, number, number, number];
  return { op: "clock", year, month, day, hour, minute };
}

const named = new Intl.DateTimeFormat("en-US", { timeZone: ZONE, weekday: "short", month: "short", day: "numeric" });
const time = new Intl.DateTimeFormat("en-US", { timeZone: ZONE, hour: "numeric", minute: "2-digit", timeZoneName: "short" });
/** Browsers disagree about the space before AM and PM. */
const at = (ms: number) => `${named.format(ms)}, ${time.format(ms)}`.replace(/\u202f/g, " ");
const hourOf = new Intl.DateTimeFormat("en-US", { timeZone: ZONE, hour: "numeric", hourCycle: "h23" });
const hour = (ms: number) => Number(hourOf.format(ms));

export function view(a: Answer) {
  const [start, elapsed, wall] = [a.start, a.elapsed, a.onTheClock].map(Date.parse) as [number, number, number];
  const first = start - 3 * HOUR;
  const last = Math.max(elapsed, wall) + 5 * HOUR;
  const x = (ms: number) => ((ms - first) / (last - first)) * 100;
  const span = (from: number, to: number) => `left:${x(from).toFixed(3)}%;width:${(x(to) - x(from)).toFixed(3)}%`;
  // Nights run from six in the evening to six in the morning, by the clock on the wall.
  let nights = "";
  let days = "";
  let change = "";
  for (let ms = Math.floor(first / HOUR) * HOUR; ms < last; ms += HOUR) {
    const h = hour(ms);
    if (h >= 18 || h < 6) nights += `<i style="${span(Math.max(first, ms), Math.min(last, ms + HOUR + 6e4))}"></i>`;
    if (h === 12) days += `<span style="left:${x(ms).toFixed(2)}%">${named.format(ms).split(",")[0]}</span>`;
    const jump = (hour(ms + HOUR) - h + 24) % 24;
    if (jump !== 1) change = `<b class="change" style="left:${x(ms + HOUR).toFixed(2)}%"><span>${jump ? "2 am becomes 3 am" : "2 am becomes 1 am"}</span></b>`;
  }
  const row = (name: string, minutes: number, ms: number, binds: boolean) =>
    `<div class="read-row${binds ? " binds" : ""}"><p><b>${name}</b><span>${at(ms)}</span></p><div class="read-track"><i style="${span(start, ms)}"><b>${minutes / 60} h</b></i></div></div>`;
  const same = a.elapsedMinutes === a.clockMinutes;
  const say = same
    ? "No clock change falls inside this wait, so both readings end together."
    : a.byClock
      ? `The clocks went back during the wait, so the wall clock takes ${a.clockMinutes / 60} hours to come round. The engine holds to the later reading.`
      : `The clocks jumped forward during the wait. A calendar reminder set for the same time would go off after ${a.clockMinutes / 60} hours. The engine holds to 48.`;
  return `<div class="waits"><p class="from">Time of death on the certificate<b>${at(start)}</b></p><div class="wait-chart"><div class="sky" aria-hidden="true">${nights}${change}</div>${row("Hours that pass", a.elapsedMinutes, elapsed, same || !a.byClock)}${row("The clock on the wall", a.clockMinutes, wall, same || a.byClock)}<p class="axis" aria-hidden="true">${days}</p></div><p class="wait-say">${say}</p></div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const input = $<HTMLInputElement>(root, 'input[type="datetime-local"]');
  const ask = await kernel(root);
  let drawn = false;
  const draw = (local: string) => {
    drawn = true;
    const asked = request(local);
    if (asked && asked.year >= 2007 && asked.year <= 2060) out.innerHTML = view(ask<Answer>(asked));
  };
  const pick = seg(root, "start", (v) => {
    input.value = starts[v]!;
    draw(input.value);
  });
  input.addEventListener("input", () => {
    pick.set(Object.keys(starts).find((k) => starts[k] === input.value) ?? "");
    draw(input.value);
  });
  // The page arrives with this answer drawn (chapters/money.ts); asking again fills in how long the engine took. The
  // engine's first clock answer also reads its time-zone table, a tenth of a second or more on a phone, so that ask
  // waits for the reader to pause, and is dropped if they have chosen a time first.
  whenStill(() => drawn || draw(START));
}
