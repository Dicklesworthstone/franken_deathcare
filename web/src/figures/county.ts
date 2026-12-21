/** Look up a county: five years of resident deaths, and its place on the map. */
import { counties, glow, latest, nearest } from "./_counties";
import { $, esc, fit, fmt } from "./lib";

const YEARS = [2021, 2022, 2023, 2024, 2025];
const START = "Bexar County, TX";

export default async function mount(root: HTMLElement) {
  const canvas = $<HTMLCanvasElement>(root, "canvas");
  const input = $<HTMLInputElement>(root, "input");
  const list = $(root, "[role=listbox]");
  const out = $(root, "[data-out]");
  const data = await counties();
  const n = data.names.length;
  const label = Array.from({ length: n }, (_, i) => `${data.names[i]}, ${data.states[i]}`);
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const keys = label.map(fold);
  const rate = (i: number) => (latest(data, i) / data.pop[i]!) * 1000;
  const national = (data.deaths.reduce((s, v, k) => (k % 5 === 4 ? s + v : s), 0) / data.pop.reduce((a, b) => a + b, 0)) * 1000;
  const rank = Array.from({ length: n }, (_, i) => i).sort((a, b) => latest(data, b) - latest(data, a));
  const place = new Map(rank.map((i, k) => [i, k + 1]));
  let chosen = label.indexOf(START);

  /* ---------- The map: lighter where a larger share of residents died ---------- */
  const dim = glow(48, "rgba(166,142,118,.9)", "rgba(120,98,78,.55)", "rgba(70,56,44,.16)");
  const warm = glow(48, "rgba(255,214,150,1)", "rgba(226,150,66,.7)", "rgba(150,82,28,.18)");
  let at: (i: number) => [number, number] = () => [0, 0];
  let ratio = 1;
  let [w, h] = [0, 0];
  const draw = () => {
    const g = canvas.getContext("2d")!;
    g.setTransform(ratio, 0, 0, ratio, 0, 0);
    g.clearRect(0, 0, w, h);
    g.globalCompositeOperation = "lighter";
    for (const i of rank) {
      const [x, y] = at(i);
      const s = (3.4 + Math.sqrt(latest(data, i)) * 0.085) * Math.min(1.2, w / 720) * 1.5;
      g.globalAlpha = 0.85;
      g.drawImage(rate(i) > national * 1.15 ? warm : dim, x - s, y - s, s * 2, s * 2);
    }
    if (chosen < 0) return;
    const [x, y] = at(chosen);
    g.globalCompositeOperation = "source-over";
    g.globalAlpha = 1;
    g.strokeStyle = "#0b0c0e";
    g.lineWidth = 6;
    g.beginPath();
    g.arc(x, y, 10, 0, 7);
    g.stroke();
    g.strokeStyle = "#f2ede2";
    g.lineWidth = 2;
    g.stroke();
  };
  fit(canvas, (cw, ch, r) => {
    [w, h, ratio] = [cw, ch, r];
    const scale = Math.min(w * 0.98, (h * 0.97) / data.height);
    const [left, top] = [(w - scale) / 2, (h - scale * data.height) / 2];
    at = (i) => [left + data.x[i]! * scale, top + data.y[i]! * scale];
    draw();
  });
  canvas.addEventListener("click", (event) => {
    const box = canvas.getBoundingClientRect();
    const i = nearest(data, at, event.clientX - box.left, event.clientY - box.top, 24);
    if (i >= 0) choose(i);
  });

  /* ---------- The county's numbers ---------- */
  function choose(i: number) {
    chosen = i;
    const years = data.deaths.slice(i * 5, i * 5 + 5);
    const top = Math.max(...years, 1);
    const change = years[0] ? ((years[4]! - years[0]) / years[0]) * 100 : 0;
    const r = rate(i);
    const against = r / national;
    out.innerHTML = `<h4>${esc(label[i]!)}</h4><p class="county-sub">${fmt(data.pop[i]!)} residents in July 2025</p>
<div class="years" role="img" aria-label="${YEARS.map((y, k) => `${y}: ${fmt(years[k]!)}`).join(", ")}">${YEARS.map((y, k) => `<div><b>${fmt(years[k]!)}</b><span><i style="height:${(years[k]! / top) * 100}%"></i></span><small>${y}</small></div>`).join("")}</div>
<dl><dt>Deaths per 1,000 residents</dt><dd>${fmt(r, 1)}<span>${against > 1.02 ? `${fmt((against - 1) * 100)}% above` : against < 0.98 ? `${fmt((1 - against) * 100)}% below` : "about"} the national ${fmt(national, 1)}</span></dd><dt>Change since 2021</dt><dd>${change > 0 ? "+" : ""}${fmt(change, 0)}%</dd><dt>Rank by deaths</dt><dd>${fmt(place.get(i)!)} of ${fmt(n)}</dd></dl>`;
    input.value = label[i]!;
    shut();
    draw();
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
  choose(chosen < 0 ? rank[0]! : chosen);
}
