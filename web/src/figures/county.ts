/** Put a funeral home in any US county: Census deaths and CDC seasons go in, and the project's queueing kernels size its cooler. */
import { counties, latest, nearest, type Seasons } from "./_counties";
import { countyLight, lightMap, lightMapSoon } from "./_glow";
import { $, esc, fit, fmt, kernel, pendingResult, plural, range, seg, soon } from "./lib";

export interface Lever {
  /** Percent of the county's deaths this home cares for. */
  share: number;
  /** Days a person stays. */
  days: number;
  /** Maximum stationary blocking probability at the modeled peak load. */
  target: number;
  sites: number;
}
export const lever: Lever = { share: 8, days: 6, target: 0.01, sites: 4 };
export const START = "Allegheny County, PA";

export interface Plan {
  mean: number;
  peak: number;
  /** Days from the arrival peak to peak demand, or null for a constant load. */
  peakLagDays: number | null;
  averageBays: number;
  bays: number;
  /** People in care on 53 days a week apart, starting a quarter of a year before arrivals peak. */
  curve: number[];
  /** The chance of being over the bays an average year would call for, on the same days. */
  over: number[];
  turnedAway: number[];
  separateBays: number;
  pooledBays: number;
  saved: number;
}
const callsFor = (l: Lever, deaths: number) => (deaths * l.share) / 100;
export const request = (l: Lever, deaths: number, [swing]: Seasons[string]) => ({ op: "plan", cases: callsFor(l, deaths), amplitude: swing, days: l.days, target: l.target, sites: l.sites });

const wrap = (day: number) => ((day % 365) + 365) % 365;
const date = (day: number) => new Date(Date.UTC(2026, 0, 1 + wrap(Math.round(day)))).toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" });
const MONTHS = ["Jan", "Mar", "May", "Jul", "Sep", "Nov"];
const expected = (v: number) => v > 0 && v < 0.01 ? "&lt;0.01" : v.toLocaleString("en-US", { maximumFractionDigits: 2 });

/** Keep the direction of a near miss visible even if both bars round to the target. */
function percent(p: number, target: number) {
  if (p === 0) return "0%";
  if (p < 0.001) return "&lt;0.1%";
  const rounded = Number((p * 100).toFixed(p < 0.1 ? 1 : 0));
  return `${p > target && rounded <= target * 100 ? "&gt;" : ""}${rounded}%`;
}

/** Plot the 53 weekly samples in calendar order with the exact maximum inserted. */
function year(p: Plan, peakDay: number) {
  const [W, H, L, B] = [640, 226, 64, 32];
  const top = Math.max(p.bays, p.peak) * 1.14;
  const y = (v: number) => 8 + (1 - v / top) * (H - B - 8);
  const x = (day: number) => L + (day / 365) * (W - L);
  const worst = p.peakLagDays === null ? null : wrap(peakDay + p.peakLagDays);
  const samples = p.curve.map((load, i) => ({ day: wrap(peakDay - 365 / 4 + 7 * i), load }));
  if (worst !== null) samples.push({ day: worst, load: p.peak });
  samples.sort((a, b) => a.day - b.day);
  // Close the year by interpolating across New Year, including the one-day gap after week 52.
  const first = samples[0]!;
  const last = samples.at(-1)!;
  const seam = first.load + (last.load - first.load) * first.day / (365 - last.day + first.day);
  const line = [{ day: 0, load: seam }, ...samples, { day: 365, load: seam }].map(({ day, load }) => `${x(day).toFixed(1)} ${y(load).toFixed(1)}`);
  const marker = worst === null ? "" : `<path class="stem" d="M${x(worst).toFixed(1)} ${y(p.peak).toFixed(1)}V${y(0)}"/><circle cx="${x(worst).toFixed(1)}" cy="${y(p.peak).toFixed(1)}" r="4.5"/>`;
  const description = worst === null ? "constant through the year" : `${expected(p.peak)} around ${date(worst)}`;
  const step = [1, 2, 5, 10, 20, 50, 100, 200, 500].find((s) => top / s <= 5) ?? 1000;
  const grid = Array.from({ length: Math.floor(top / step) + 1 }, (_, i) => i * step);
  return {
    worst,
    svg: `<svg class="year" viewBox="0 0 ${W} ${H}" role="img" aria-label="Modeled demand averages ${expected(p.mean)} people, ${description}. The model gives ${plural(p.bays, "bay")}."><defs><linearGradient id="yr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--c)" stop-opacity=".5"/><stop offset="1" stop-color="var(--c)" stop-opacity=".04"/></linearGradient></defs>
${grid.map((v) => `<path class="g" d="M${L} ${y(v).toFixed(1)}H${W}"/><text x="${L - 8}" y="${(y(v) + 4).toFixed(1)}" text-anchor="end">${v}</text>`).join("")}${MONTHS.map((m, i) => `<text x="${x((i * 2 * 365) / 12 + 15).toFixed(1)}" y="${H - 5}" text-anchor="middle">${m}</text>`).join("")}
<path class="area" d="M${L} ${y(0)}L${line.join("L")}V${y(0)}Z"/><path class="line" d="M${line.join("L")}"/>
<path class="need" d="M${L} ${y(p.bays).toFixed(1)}H${W}"/><text class="need-t" x="${W - 4}" y="${(y(p.bays) - 7).toFixed(1)}" text-anchor="end">${plural(p.bays, "bay")}</text>
${marker}</svg>`,
  };
}

/** Rounded demand in the modeled bays. At a loose target, peak demand can exceed capacity. */
function wall(p: Plan) {
  const usual = Math.round(p.mean);
  const most = Math.max(usual, Math.round(p.peak));
  const across = p.bays <= 24 ? 8 : p.bays <= 60 ? 12 : p.bays <= 160 ? 20 : 34;
  const shown = Math.min(p.bays, 760);
  const gap = p.bays - most;
  return `<div class="wall" style="--n:${across}" aria-hidden="true">${Array.from({ length: shown }, (_, i) => `<i${i < usual ? ' class="in"' : i < most ? ' class="peak"' : ""}></i>`).join("")}</div>
<p class="wall-key"><span class="in">${fmt(usual)} on average</span>${most > usual ? `<span class="peak">${fmt(most - usual)} more at the peak</span>` : ""}<span>${gap === 0 ? "Matches rounded peak demand" : `${plural(Math.abs(gap), "bay")} ${gap < 0 ? "below" : "above"} rounded peak demand`}</span></p>
${shown < p.bays ? `<p class="tile-note">Showing the first ${fmt(shown)} of ${plural(p.bays, "bay")}.</p>` : ""}`;
}

export function view(l: Lever, place: string, deaths: number, season: Seasons[string], p: Plan) {
  const calls = callsFor(l, deaths);
  const source = `<p class="plan-from">${esc(place)} recorded ${plural(deaths, "resident death")} in the year to June 2025. This scenario assigns ${l.share}% to one home.</p>`;
  const arrival = `<div><dt>Expected calls a year</dt><dd>${expected(calls)}</dd></div>`;
  const bays = `<div class="lead"><dt>Modeled bays per home</dt><dd>${fmt(p.bays)}</dd></div>`;
  if (calls === 0) {
    return `<dl class="plan-top">${arrival}<div><dt>Average demand</dt><dd>0</dd></div><div><dt>Peak demand</dt><dd>0</dd></div>${bays}</dl>
<p class="tile-note">With zero expected calls, this scenario needs no bays, even when homes share. There is no peak date or arrival to test against the target. Actual demand can vary from year to year.</p>${source}`;
  }
  const { svg, worst } = year(p, season[1]);
  const first = Math.max(0, p.bays - 4);
  const chances = p.turnedAway.slice(first, p.bays + 3).map((v, i) => [first + i, v] as const);
  const tallest = Math.max(...chances.map(([, v]) => v), 1e-9);
  const target = percent(l.target, l.target);
  return `<dl class="plan-top">${arrival}<div><dt>Average demand</dt><dd>${expected(p.mean)}</dd></div><div><dt>${worst === null ? "Steady demand" : `Demand around ${date(worst)}`}</dt><dd>${expected(p.peak)}</dd></div>${bays}</dl>
<div class="plan-grid"><div class="tile wide"><h5>Expected people in care with unlimited bays</h5>${svg}</div>
<div class="tile"><h5>Chance a call finds the cooler full</h5><div class="odds">${chances.map(([n, v]) => `<div${n === p.bays ? ' class="on"' : v <= l.target ? ' class="fine"' : ""}><b>${percent(v, l.target)}</b><i style="height:${Math.max(2, (v / tallest) * 100).toFixed(1)}%"></i><span>${n}</span></div>`).join("")}</div><p class="tile-note">${plural(p.bays, "bay")} ${p.bays === 1 ? "meets" : "meet"} the ${target} target. One fewer exceeds it.</p></div>
<div class="tile wide"><h5>The cooler at rounded demand</h5>${wall(p)}</div>
<div class="tile"><h5>${l.sites === 1 ? "One home on its own" : `${l.sites} homes with identical, independent demand`}</h5><div class="pool"><p><span>Separate</span><i style="--w:100%"></i><b>${fmt(p.separateBays)}</b></p><p class="on"><span>Shared</span><i style="--w:${((p.pooledBays / p.separateBays) * 100).toFixed(1)}%"></i><b>${fmt(p.pooledBays)}</b></p></div><p class="saved"><b>${plural(p.saved, "bay")}</b> saved by sharing</p></div></div>
<p class="tile-note">Each stay lasts ${plural(l.days, "day")}. Erlang B estimates blocking if demand held steady at its modeled peak. The chance on a particular day may differ.</p>${source}`;
}

export default async function mount(root: HTMLElement) {
  const map = $(root, ".county-map");
  const canvas = $<HTMLCanvasElement>(map, "canvas");
  const input = $<HTMLInputElement>(root, "input[role=combobox]");
  const list = $(root, "[role=listbox]");
  const out = $(root, "[data-out]");
  const loading = pendingResult(root, Promise.all([counties(), kernel(root)]), "Loading the county data and cooler model…");
  const l: Lever = { ...lever };
  let plan = loading.changed;
  const set = (key: keyof Lever) => (v: number) => {
    l[key] = v;
    plan();
  };
  range(root, "share", (v) => `${v}%`, set("share"));
  range(root, "days", (v) => plural(v, "day"), set("days"));
  range(root, "sites", (v) => plural(v, "home"), set("sites"));
  seg(root, "target", (v) => set("target")(Number(v)));

  const [data, ask] = await loading.ready;
  const n = data.names.length;
  const label = Array.from({ length: n }, (_, i) => `${data.names[i]}, ${data.states[i]}`);
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const keys = label.map(fold);
  const rank = Array.from({ length: n }, (_, i) => i).sort((a, b) => latest(data, b) - latest(data, a));
  let chosen = Math.max(0, label.indexOf(START));
  plan = soon(() => {
    const season = data.seasons[data.states[chosen]!]!;
    const deaths = latest(data, chosen);
    out.innerHTML = view(l, label[chosen]!, deaths, season, ask<Plan>(request(l, deaths, season)));
  });

  /* ---------- The map ---------- */
  let picture: HTMLCanvasElement | undefined;
  let at: (i: number) => [number, number] = () => [0, 0];
  let ratio = 1;
  let [w, h] = [0, 0];
  let hover = -1;
  /** Which size the map being built is for. */
  let built = 0;
  const draw = () => {
    // Nothing shows until the map does: a ring and a name in an empty box would be all there was.
    if (!picture) return;
    const g = canvas.getContext("2d")!;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.clearRect(0, 0, w, h);
    if (picture) g.drawImage(picture, 0, 0, w, h);
    const ring = (i: number, r: number, color: string) => {
      const [x, y] = at(i);
      for (const [style, width] of [["#07090d", 6], [color, 2]] as const) {
        g.strokeStyle = style;
        g.lineWidth = width;
        g.beginPath();
        g.arc(x, y, r, 0, 7);
        g.stroke();
      }
    };
    const named = hover >= 0 ? hover : chosen;
    if (named !== chosen) ring(named, 7, "rgb(255 255 255 / .6)");
    ring(chosen, 10, "#fff");
    const [x, y] = at(named);
    const text = label[named]!;
    g.font = "650 13px Inter, sans-serif";
    const wide = g.measureText(text).width;
    const left = Math.min(w - wide - 14, Math.max(8, x - wide / 2));
    const top = y > 46 ? y - 24 : y + 34;
    g.fillStyle = "rgb(7 9 13 / .82)";
    g.beginPath();
    g.roundRect(left - 7, top - 14, wide + 14, 21, 6);
    g.fill();
    g.fillStyle = "#fff";
    g.fillText(text, left, top + 1);
  };
  fit(canvas, (cw, ch, r) => {
    [w, h, ratio] = [cw, ch, r];
    const scale = Math.min(w * 0.98, (h * 0.97) / data.height);
    const [left, top] = [(w - scale) / 2, (h - scale * data.height) / 2];
    at = (i) => [left + data.x[i]! * scale, top + data.y[i]! * scale];
    const lit = rank.map((i) => {
      const [x, y] = at(i);
      return countyLight(x * ratio, y * ratio, latest(data, i), scale * ratio, 0);
    });
    const mine = ++built;
    // A new size once the map shows is drawn at once: setting the size cleared the canvas. The first is built a few
    // milliseconds a frame: built at once, it held a phone slowed four times for 130 ms as the reader scrolled to it.
    if (picture) {
      picture = lightMap(canvas.width, canvas.height, lit);
      draw();
      return;
    }
    void lightMapSoon(canvas.width, canvas.height, lit, () => mine !== built).then((made) => {
      if (!made || mine !== built) return;
      picture = made;
      draw();
      map.classList.add("drawn");
    });
  });
  const under = (event: MouseEvent) => {
    const box = canvas.getBoundingClientRect();
    return nearest(data, at, event.clientX - box.left, event.clientY - box.top, 24);
  };
  const point = (i: number) => {
    if (i === hover) return;
    hover = i;
    draw();
  };
  canvas.addEventListener("click", (event) => {
    const i = under(event);
    if (i >= 0) choose(i);
  });
  canvas.addEventListener("pointermove", (event) => {
    if (event.pointerType === "mouse") point(under(event));
  });
  canvas.addEventListener("pointerleave", () => point(-1));

  function choose(i: number) {
    chosen = i;
    hover = -1;
    input.value = label[i]!;
    shut();
    draw();
    plan();
  }

  /* ---------- Search ---------- */
  let matches: number[] = [];
  let active = 0;
  const paint = () => {
    list.innerHTML = matches.map((i, k) => `<li role="option" id="county-${k}" data-i="${i}" aria-selected="${k === active}">${esc(label[i]!)}</li>`).join("");
    list.hidden = !matches.length;
    input.setAttribute("aria-expanded", String(!!matches.length));
    if (matches.length) input.setAttribute("aria-activedescendant", `county-${active}`);
    else input.removeAttribute("aria-activedescendant");
  };
  function shut() {
    matches = [];
    paint();
  }
  const search = () => {
    const words = fold(input.value).replace(/[,.]/g, " ").split(/\s+/).filter(Boolean);
    active = 0;
    matches = [];
    if (words.length) {
      const hits = rank.filter((i) => words.every((q) => keys[i]!.includes(q)));
      // Names that begin with what was typed come first; larger counties lead within each group.
      matches = [...hits.filter((i) => keys[i]!.startsWith(words[0]!)), ...hits.filter((i) => !keys[i]!.startsWith(words[0]!))].slice(0, 7);
    }
    paint();
  };
  input.disabled = false;
  input.addEventListener("focus", () => input.select());
  input.addEventListener("input", search);
  input.addEventListener("blur", () => setTimeout(shut, 120));
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape") return shut();
    if (!matches.length) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      active = (active + (event.key === "ArrowDown" ? 1 : -1) + matches.length) % matches.length;
      paint();
    } else if (event.key === "Enter") {
      event.preventDefault();
      choose(matches[active]!);
    }
  });
  list.addEventListener("pointerdown", (event) => {
    const item = (event.target as Element).closest<HTMLElement>("[data-i]");
    if (!item) return;
    event.preventDefault();
    choose(Number(item.dataset.i));
  });
  // Somewhere with enough deaths that the answer isn't always one bay.
  $(root, "[data-any]").addEventListener("click", () => choose(rank[Math.floor(Math.random() * 900)]!));

  choose(chosen);
}
