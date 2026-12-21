/** Put a funeral home in any US county: Census deaths and CDC seasons go in, and the project's queueing kernels size its cooler. */
import { counties, latest, nearest, type Seasons } from "./_counties";
import { countyLight, lightMap } from "./_glow";
import { $, esc, fit, fmt, kernel, plural, range, seg, soon } from "./lib";

export interface Lever {
  /** Percent of the county's deaths this home cares for. */
  share: number;
  /** Days a person stays. */
  days: number;
  /** The chance a family is turned away, in the worst week of the year. */
  target: number;
  sites: number;
}
export const lever: Lever = { share: 8, days: 6, target: 0.01, sites: 4 };
export const START = "Allegheny County, PA";

export interface Plan {
  mean: number;
  peak: number;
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
const callsFor = (l: Lever, deaths: number) => Math.max(1, (deaths * l.share) / 100);
export const request = (l: Lever, deaths: number, [swing]: Seasons[string]) => ({ op: "plan", cases: callsFor(l, deaths), amplitude: swing, days: l.days, target: l.target, sites: l.sites });

const date = (day: number) => new Date(Date.UTC(2026, 0, 1 + (((Math.round(day) % 365) + 365) % 365))).toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" });
const MONTHS = ["Jan", "Mar", "May", "Jul", "Sep", "Nov"];
const percent = (p: number) => (p < 0.001 ? "<0.1%" : p < 0.1 ? `${(p * 100).toFixed(1)}%` : `${Math.round(p * 100)}%`);

/** The year from January to December, with the bays it takes drawn over it. */
function year(p: Plan, peakDay: number) {
  const [W, H, L, B] = [640, 210, 38, 24];
  const top = Math.max(p.bays, p.peak) * 1.14;
  const y = (v: number) => 8 + (1 - v / top) * (H - B - 8);
  const x = (day: number) => L + (day / 365) * (W - L);
  const at = (day: number) => {
    const w = ((((day - peakDay + 365 / 4) % 365) + 365) % 365) / 7;
    const i = Math.min(51, Math.floor(w));
    return p.curve[i]! + (p.curve[i + 1]! - p.curve[i]!) * (w - i);
  };
  const line = Array.from({ length: 74 }, (_, i) => `${x(i * 5).toFixed(1)} ${y(at(i * 5)).toFixed(1)}`);
  let worst = 0;
  for (let d = 1; d < 365; d++) if (at(d) > at(worst)) worst = d;
  const step = [1, 2, 5, 10, 20, 50, 100, 200, 500].find((s) => top / s <= 5) ?? 1000;
  const grid = Array.from({ length: Math.floor(top / step) + 1 }, (_, i) => i * step);
  return {
    worst,
    svg: `<svg class="year" viewBox="0 0 ${W} ${H}" role="img" aria-label="People in care through the year: ${fmt(p.mean, 1)} on average, ${fmt(p.peak, 1)} around ${date(worst)}. It takes ${p.bays} bays."><defs><linearGradient id="yr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="var(--c)" stop-opacity=".5"/><stop offset="1" stop-color="var(--c)" stop-opacity=".04"/></linearGradient></defs>
${grid.map((v) => `<path class="g" d="M${L} ${y(v).toFixed(1)}H${W}"/><text x="${L - 8}" y="${(y(v) + 4).toFixed(1)}" text-anchor="end">${v}</text>`).join("")}${MONTHS.map((m, i) => `<text x="${x((i * 2 * 365) / 12 + 15).toFixed(1)}" y="${H - 5}" text-anchor="middle">${m}</text>`).join("")}
<path class="area" d="M${L} ${y(0)}L${line.join("L")}V${y(0)}Z"/><path class="line" d="M${line.join("L")}"/>
<path class="need" d="M${L} ${y(p.bays).toFixed(1)}H${W}"/><text class="need-t" x="${W - 4}" y="${(y(p.bays) - 7).toFixed(1)}" text-anchor="end">${plural(p.bays, "bay")}</text>
<path class="stem" d="M${x(worst).toFixed(1)} ${y(at(worst)).toFixed(1)}V${y(0)}"/><circle cx="${x(worst).toFixed(1)}" cy="${y(at(worst)).toFixed(1)}" r="4.5"/></svg>`,
  };
}

/** The cooler: people there on a usual day, the extra in the worst week, and the bays that keep the promise. */
function wall(p: Plan) {
  const usual = Math.round(p.mean);
  const most = Math.max(usual, Math.round(p.peak));
  const across = p.bays <= 24 ? 8 : p.bays <= 60 ? 12 : p.bays <= 160 ? 20 : 34;
  return `<div class="wall" style="--n:${across}" aria-hidden="true">${Array.from({ length: Math.min(p.bays, 760) }, (_, i) => `<i${i < usual ? ' class="in"' : i < most ? ' class="peak"' : ""}></i>`).join("")}</div><p class="wall-key"><span class="in">${fmt(usual)} on a usual day</span>${most > usual ? `<span class="peak">${fmt(most - usual)} more at the peak</span>` : ""}<span>${fmt(p.bays - most)} held open</span></p>`;
}

export function view(l: Lever, place: string, deaths: number, season: Seasons[string], p: Plan) {
  const { svg, worst } = year(p, season[1]);
  const first = Math.max(0, p.bays - 5);
  const chances = p.turnedAway.slice(first, p.bays + 3).map((v, i) => [first + i, v] as const);
  const tallest = Math.max(...chances.map(([, v]) => v), 1e-9);
  return `<dl class="plan-top"><div><dt>First calls a year</dt><dd>${fmt(callsFor(l, deaths))}</dd></div><div><dt>In care, on average</dt><dd>${fmt(p.mean, p.mean < 10 ? 1 : 0)}</dd></div><div><dt>In care around ${date(worst)}</dt><dd>${fmt(p.peak, p.peak < 10 ? 1 : 0)}</dd></div><div class="lead"><dt>Cooler bays to build</dt><dd>${fmt(p.bays)}</dd></div></dl>
<div class="plan-grid"><div class="tile wide"><h5>People in care, week by week</h5>${svg}</div>
<div class="tile"><h5>Chance of turning a family away in the worst week</h5><div class="odds">${chances.map(([n, v]) => `<div${n === p.bays ? ' class="on"' : v <= l.target ? ' class="fine"' : ""}><b>${percent(v)}</b><i style="height:${Math.max(2, (v / tallest) * 100).toFixed(1)}%"></i><span>${n}</span></div>`).join("")}</div><p class="tile-note">Bays in the cooler</p></div>
<div class="tile wide"><h5>The cooler</h5>${wall(p)}</div>
<div class="tile"><h5>${l.sites === 1 ? "One home on its own" : `${l.sites} homes like this one, sharing a cooler`}</h5><div class="pool"><p><span>One each</span><i style="--w:100%"></i><b>${fmt(p.separateBays)}</b></p><p class="on"><span>Shared</span><i style="--w:${((p.pooledBays / p.separateBays) * 100).toFixed(1)}%"></i><b>${fmt(p.pooledBays)}</b></p></div><p class="saved"><b>${plural(p.saved, "bay")}</b> nobody has to build</p></div></div>
<p class="plan-from">${esc(place)}: ${fmt(deaths)} residents died in the year to June 2025. In its worst week the state runs ${Math.round(season[0] * 100)}% above its yearly average.</p>`;
}

export default async function mount(root: HTMLElement) {
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const input = $<HTMLInputElement>(root, "input[role=combobox]");
  const list = $(root, "[role=listbox]");
  const out = $(root, "[data-out]");
  const [data, ask] = await Promise.all([counties(), kernel(root)]);
  const n = data.names.length;
  const label = Array.from({ length: n }, (_, i) => `${data.names[i]}, ${data.states[i]}`);
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const keys = label.map(fold);
  const rank = Array.from({ length: n }, (_, i) => i).sort((a, b) => latest(data, b) - latest(data, a));
  let chosen = Math.max(0, label.indexOf(START));
  const l: Lever = { ...lever };

  const plan = soon(() => {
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
  const draw = () => {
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
    picture = lightMap(
      canvas.width,
      canvas.height,
      rank.map((i) => {
        const [x, y] = at(i);
        return countyLight(x * ratio, y * ratio, latest(data, i), scale * ratio, 0);
      }),
    );
    draw();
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

  /* ---------- Levers ---------- */
  const set = (key: "share" | "days" | "sites" | "target") => (v: number) => {
    l[key] = v;
    plan();
  };
  range(root, "share", (v) => `${v}%`, set("share"));
  range(root, "days", (v) => plural(v, "day"), set("days"));
  range(root, "sites", (v) => plural(v, "home"), set("sites"));
  seg(root, "target", (v) => set("target")(Number(v)));
  choose(chosen);
}
