/** A 48-hour wait across a clock change, read by the stopwatch and by the clock on the wall. The project's legal clock decides which applies. */
import type { ClockQuery, ClockReply } from "../client/clock";
import { engineModule, moduleUrl } from "../client/engine";
import { $, seg, showTook, whenStill } from "./lib";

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
  // The calculator accepts whole minutes only. Never silently round a later start down.
  const m = /^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d)(?::00(?:\.0{1,3})?)?$/.exec(local);
  if (!m) return undefined;
  const [year, month, day, hour, minute] = m.slice(1).map(Number) as [number, number, number, number, number];
  if (year < 2007 || year > 2060) return undefined;
  return { op: "clock", year, month, day, hour, minute } as const;
}

/** Only a calendar refusal means the input is at fault. Never render raw engine or worker errors. */
export function refusal(error: string) {
  if (!error.startsWith("FDCARE-REF-109 ")) return undefined;
  if (error.includes("NonexistentGap")) return "The clocks skip this Central time. Choose a time outside the skipped hour. (FDCARE-REF-109)";
  if (error.includes("AmbiguousFoldWithoutOffset")) return "This Central time occurs twice. Choose a time outside the repeated hour. (FDCARE-REF-109)";
  return "Choose a valid Central date and time. (FDCARE-REF-109)";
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
    if (jump !== 1 && ms + HOUR < last) {
      const mark = x(ms + HOUR);
      // The sky clips its children. A change near the deadline needs the label on its left.
      const side = mark > 50 ? ' style="left:auto;right:0.6rem"' : "";
      change = `<b class="change" style="left:${mark.toFixed(2)}%"><span${side}>${jump ? "2 am becomes 3 am" : "2 am becomes 1 am"}</span></b>`;
    }
  }
  const duration = (minutes: number) => `${Math.floor(minutes / 60)} h` + (minutes % 60 ? ` ${minutes % 60} min` : "");
  const row = (name: string, minutes: number, ms: number, binds: boolean) =>
    `<div class="read-row${binds ? " binds" : ""}"><p><b>${name}</b><span>${at(ms)}</span></p><div class="read-track"><i style="${span(start, ms)}"><b>${duration(minutes)}</b></i></div></div>`;
  const same = a.elapsedMinutes === a.clockMinutes;
  const skipped = a.start.slice(11, 16) !== a.onTheClock.slice(11, 16);
  const say = skipped
    ? "Two days later the clocks skip that time. The wall clock moves to the first valid minute. " +
      (same ? "Both readings end together." : "The engine waits for the full 48 hours.")
    : same
      ? "Both readings end together after 48 hours."
      : a.byClock
        ? `The clocks went back during the wait. The engine holds to the later wall-clock reading, after ${a.clockMinutes / 60} hours.`
        : `The clocks jumped forward during the wait. The wall clock reaches the same time after ${a.clockMinutes / 60} hours. The engine waits for the full 48 hours.`;
  return `<div class="waits"><p class="from">Time of death on the certificate<b>${at(start)}</b></p><div class="wait-chart"><div class="sky" aria-hidden="true">${nights}${change}</div>${row("Hours that pass", a.elapsedMinutes, elapsed, same || !a.byClock)}${row("The clock on the wall", a.clockMinutes, wall, same || a.byClock)}<p class="axis" aria-hidden="true">${days}</p></div><p class="wait-say">${say}</p></div>`;
}

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const input = $<HTMLInputElement>(root, 'input[type="datetime-local"]');
  const took = root.querySelector("[data-took]");
  let worker: Worker | undefined;
  let revision = 0;
  // The answer usually comes back within a frame or two. Shown at once, the one line saying so stood in for the chart
  // for that frame, and on a phone slowed four times the figure fell from 791 px to 393 and back. The chart stays
  // until the answer replaces it. An answer slower than a tenth of a second brings the line, at the chart's height.
  let slow = 0;
  const notice = (message: string, invalid = false) => {
    const p = document.createElement("p");
    p.className = "wait-say";
    p.textContent = message;
    out.replaceChildren(p);
    if (invalid) input.setAttribute("aria-invalid", "true");
  };
  const settled = () => {
    clearTimeout(slow);
    out.style.minHeight = "";
    out.removeAttribute("aria-busy");
  };
  const unavailable = () => {
    worker?.terminate();
    worker = undefined;
    if (out.getAttribute("aria-busy") !== "true") return;
    notice("The clock calculator couldn’t load. Choose a time to try again.");
    settled();
  };
  function startWorker() {
    const w = new Worker(moduleUrl("clock"), { type: "module" });
    w.onmessage = ({ data }: MessageEvent<ClockReply>) => {
      if (worker !== w || data.n !== revision) return;
      if ("error" in data) {
        const message = refusal(data.error);
        if (!message) return unavailable();
        notice(message, true);
      } else {
        out.innerHTML = view(data.answer);
        showTook(took, data.ms);
      }
      settled();
    };
    w.onerror = w.onmessageerror = () => {
      if (worker === w) unavailable();
    };
    return w;
  }
  const draw = async (initial = false) => {
    // Even clearing the field cancels a pending download or an earlier worker reply.
    const n = ++revision;
    const question = request(input.value);
    if (took) took.textContent = "";
    input.removeAttribute("aria-invalid");
    if (!question) {
      notice("Enter a complete Central date and time from 2007 through 2060, to the minute.", true);
      settled();
      return;
    }
    out.setAttribute("aria-busy", "true");
    clearTimeout(slow);
    if (!initial)
      slow = window.setTimeout(() => {
        if (n !== revision) return;
        out.style.minHeight = `${out.getBoundingClientRect().height}px`;
        notice("Calculating the wait…");
      }, 100);
    try {
      const module = worker ? undefined : await engineModule();
      if (n !== revision) return;
      worker ??= startWorker();
      worker.postMessage({ n, question, module } satisfies ClockQuery);
    } catch {
      if (n === revision) unavailable();
    }
  };
  const pick = seg(root, "start", (v) => {
    input.value = starts[v]!;
    void draw();
  });
  const changed = () => {
    pick.set(Object.keys(starts).find((k) => starts[k] === input.value) ?? "");
    void draw();
  };
  input.addEventListener("input", changed);
  // Only START has an answer drawn by chapters/money.ts. A restored or edited field takes precedence.
  if (input.value !== START) changed();
  else whenStill(() => {
    if (revision === 0) void draw(input.value === START);
  });
}
