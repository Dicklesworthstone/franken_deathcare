/** Compare a proposed two-retort schedule with first come, first served. */
import { mulberry } from "../model/random";
import { $, fmt, kernel, pendingResult, range, toggle } from "./lib";

export interface Job {
  id: string;
  /** Minutes after eight in the morning when the paperwork clears. */
  ready: number;
  large: boolean;
}
interface Cycle {
  retort: number;
  id: string;
  preheat: number | null;
  start: number;
  end: number;
  hot: boolean;
  therms: number;
}
interface Side {
  makespan: number;
  therms: number;
  cycles: Cycle[];
}
export interface Answer extends Side {
  evaluated: number;
  hot: number;
  cold: number;
  inOrder: Side;
}
export interface Lever {
  seed: number;
  cases: number;
  best: boolean;
}
export const initial: Lever = { seed: 50, cases: 7, best: true };

/** A morning's list: when each case is cleared to go, and the odd one that only the larger retort can take. */
export function jobs({ seed, cases }: Lever): Job[] {
  const random = mulberry(seed);
  return Array.from({ length: 8 }, () => ({ ready: Math.round((random() * 420) / 15) * 15, large: random() < 0.2 }))
    .slice(0, cases)
    .sort((a, b) => a.ready - b.ready)
    .map((j, i) => ({ ...j, id: String.fromCharCode(65 + i) }));
}
export const request = (l: Lever) => ({ op: "day", jobs: jobs(l) });

const time = (m: number) => {
  const t = 8 * 60 + m;
  const h = Math.floor(t / 60) % 24;
  return `${h % 12 || 12}:${String(t % 60).padStart(2, "0")} ${h < 12 ? "am" : "pm"}`;
};
const span = (m: number) => {
  const [h, r] = [Math.floor(m / 60), m % 60];
  return [h && `${h} h`, r && `${r} min`].filter(Boolean).join(" ") || "0 min";
};

export function view(l: Lever, a: Answer) {
  const list = jobs(l);
  const side = l.best ? a : a.inOrder;
  const last = Math.max(a.makespan, a.inOrder.makespan) + 30;
  const x = (m: number) => ((m / last) * 100).toFixed(3);
  const hours = Array.from({ length: Math.floor(last / 120) + 1 }, (_, i) => i * 120);
  /** The row each marker sits in, so two that clear within `gap` minutes of each other don't overlap. */
  const rows = (gap: number) => {
    const ends: number[] = [];
    return list.map((j) => {
      const free = ends.findIndex((e) => j.ready - e >= gap);
      const row = free < 0 ? ends.length : free;
      ends[row] = j.ready;
      return row;
    });
  };
  const [wide, narrow] = [rows(22), rows(62)];
  const saved = a.inOrder.makespan - a.makespan;
  const therms = a.inOrder.therms - a.therms;
  const finish = saved ? "Time saved by the proposal" : "Same finish time";
  const gas = therms > 0 ? "Gas saved by the proposal" : therms < 0 ? "Extra gas for the earlier finish" : "Same gas use";
  const lane = (retort: number) =>
    `<div class="lane"><p>${retort ? "Retort 2" : "Retort 1"}<span>${retort ? "standard" : "takes any size"}</span></p><div class="lane-track">${side.cycles
      .filter((c) => c.retort === retort)
      .map((c) => {
        const j = list.find((q) => q.id === c.id)!;
        return `${c.preheat === null ? "" : `<i class="heat" style="left:${x(c.preheat)}%;width:${x(c.start - c.preheat)}%"></i>`}<b class="${c.hot ? "hot" : "cold"}${j.large ? " large" : ""}" style="left:${x(c.start)}%;width:${x(c.end - c.start)}%" title="${c.id}: ${time(c.start)} to ${time(c.end)}"><span>${c.id}</span></b>`;
      })
      .join("")}</div></div>`;
  return `<div class="day"><div class="gantt" role="img" aria-label="${l.best ? "The exact schedule" : "First come, first served"} finishes at ${time(side.makespan)} and burns ${side.therms} therms.">
<div class="lane ready"><p>Cleared to go</p><div class="lane-track" style="--wide:${Math.max(...wide)};--narrow:${Math.max(...narrow)}">${list.map((j, i) => `<u style="left:${x(j.ready)}%;--w:${wide[i]};--n:${narrow[i]}"${j.large ? ' class="large"' : ""}>${j.id}</u>`).join("")}</div></div>${lane(0)}${lane(1)}
<div class="lane hours" aria-hidden="true"><p></p><div class="lane-track">${hours.map((h) => `<span style="left:${x(h)}%">${time(h).replace(":00", "")}</span>`).join("")}<em style="left:${x(side.makespan)}%"><b>${time(side.makespan)}</b></em></div></div></div>
<dl class="day-out"><div class="${saved ? "good" : ""}"><dt>${finish}</dt><dd>${saved ? span(saved) : time(a.makespan)}</dd></div><div class="${therms > 0 ? "good" : ""}"><dt>${gas}</dt><dd>${therms ? Math.abs(therms) : a.therms} therms</dd></div><div><dt>Started from cold</dt><dd>${side.cycles.filter((c) => c.preheat !== null).length} of ${list.length}</dd></div><div><dt>Job orders covered</dt><dd>${fmt(a.evaluated)}</dd></div></dl></div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const loading = pendingResult(root, kernel(root), "Loading the scheduler for this morning…");
  const l: Lever = { ...initial };
  let draw = loading.changed;
  range(root, "cases", (v) => `${v}`, (v) => {
    l.cases = v;
    draw();
  });
  toggle(root, "best", (on) => {
    l.best = on;
    draw();
  });
  const shuffle = $<HTMLButtonElement>(root, "[data-shuffle]");
  shuffle.addEventListener("click", () => {
    l.seed = 1 + Math.floor(Math.random() * 1e6);
    draw();
  });
  shuffle.disabled = false;
  const ask = await loading.ready;
  draw = () => {
    out.innerHTML = view(l, ask<Answer>(request(l)));
  };
  draw();
}
