/** The holding clock: what a displayed temperature stands for, and whether it stops the clock. */
import { BOUND_F, LIMIT_HOURS, holding, spanF, type Outcome, type Probe, type Reading } from "../model/holding";
import { $, fmt, range, seg, toggle } from "./lib";

export interface State {
  reading: Reading;
  probe: Probe;
  hours: number;
}
export const initial: State = { reading: { scale: "C", tenths: 44 }, probe: { reading: true, fresh: true, calibrated: true }, hours: 9 };

const WHY: Record<Outcome["reason"], string> = {
  cold: "The whole range is at or below 40 °F, from a calibrated sensor that was read recently.",
  warm: "The whole range is above 40 °F. The ledger opens a discrepancy for the storage unit.",
  straddles: "Part of the range is above 40 °F, so the reading can’t show the cooler was cold enough.",
  stale: "The last reading is too old to describe the cooler now.",
  uncalibrated: "The sensor’s calibration isn’t current, so its reading can’t be relied on.",
  setpoint: "A thermostat setting says what the cooler was asked to do. Nobody has read the temperature.",
};
const LO = 36.5;
const HI = 43.5;
const pos = (f: number) => `${(((Math.min(HI, Math.max(LO, f)) - LO) / (HI - LO)) * 100).toFixed(3)}%`;
export const shown = (r: Reading) => `${(r.tenths / 10).toFixed(1)} °${r.scale}`;

export function view(s: State) {
  const o = holding(s.reading, s.probe, s.hours);
  const [lo, hi] = spanF(s.reading);
  const state = o.stops ? "stopped" : o.breached ? "breached" : "running";
  return `<div class="cooler ${state}"><div class="scale" role="img" aria-label="The display covers ${fmt(lo, 2)} to ${fmt(hi, 2)} degrees Fahrenheit. The limit is 40."><span class="safe" style="width:${pos(BOUND_F)}"></span><span class="limit" style="left:${pos(BOUND_F)}"><b>40 °F</b></span><span class="band" style="left:${pos(lo)};right:calc(100% - ${pos(hi)})"></span></div>
<p class="scale-read">A display showing <b>${shown(s.reading)}</b> covers <b>${fmt(lo, 2)} °F</b> up to <b>${fmt(hi, 2)} °F</b>.</p>
<div class="clock-row"><div class="dial" style="--turn:${Math.min(1, s.hours / LIMIT_HOURS)}"><b>${s.hours}</b><span>of ${LIMIT_HOURS} h</span></div><div><p class="clock-state">${
    o.stops ? "The clock stops" : o.breached ? "The limit has passed" : "The clock keeps running"
  }${o.breached ? " <code>122</code>" : ""}</p><p>${WHY[o.reason]}</p></div></div></div>`;
}

export default function mount(root: HTMLElement) {
  const s: State = structuredClone(initial);
  const out = $(root, "[data-out]");
  const draw = () => {
    out.innerHTML = view(s);
  };
  const temp = range(
    root,
    "temp",
    (v) => shown({ scale: s.reading.scale, tenths: v }),
    (v) => {
      s.reading.tenths = v;
      draw();
    },
  );
  seg(root, "scale", (v) => {
    if (v === s.reading.scale) return;
    s.reading.scale = v as "C" | "F";
    const was = s.reading.tenths / 10;
    s.reading.tenths = Math.round((v === "F" ? was * 1.8 + 32 : (was - 32) / 1.8) * 10);
    if (v === "F") temp.set(s.reading.tenths, 370, 430);
    else temp.set(s.reading.tenths, 28, 62);
    s.reading.tenths = temp.value;
    draw();
  });
  range(root, "hours", (v) => `${v} h`, (v) => {
    s.hours = v;
    draw();
  });
  for (const key of ["reading", "fresh", "calibrated"] as const)
    toggle(root, key, (on) => {
      s.probe[key] = on;
      draw();
    });
}
