/** Florida's trust floors, taken item by item as the statute reads, beside the shortcut of adding the items up first. */
import { $, dollars, fmt, kernel, range } from "./lib";

export interface Lever {
  services: number;
  casket: number;
  casketCost: number;
  marker: number;
  markerCost: number;
  contracts: number;
}
/** Dollars. */
export const initial: Lever = { services: 3500, casket: 4000, casketCost: 900, marker: 1200, markerCost: 700, contracts: 400 };
export interface Answer {
  perItem: number;
  pooled: number;
  short: number;
  cohort: number;
}
export const request = (l: Lever) => ({
  op: "florida",
  services: l.services * 100,
  items: [
    { retail: l.casket * 100, cost: Math.min(l.casketCost, l.casket) * 100 },
    { retail: l.marker * 100, cost: Math.min(l.markerCost, l.marker) * 100 },
  ],
  advances: 0,
  contracts: l.contracts,
});

const floors = (name: string, retail: number, cost: number, most: number) => {
  const [a, b] = [retail * 0.3, cost * 1.1];
  const w = (v: number) => `${((v / most) * 100).toFixed(2)}%`;
  return `<div class="floor"><p>${name}</p><div class="${a >= b ? "on" : ""}"><i style="width:${w(a)}"></i><span>30% of the price</span><b>${dollars(Math.round(a * 100))}</b></div><div class="${b > a ? "on" : ""}"><i style="width:${w(b)}"></i><span>110% of its cost</span><b>${dollars(Math.round(b * 100))}</b></div></div>`;
};
export function view(l: Lever, a: Answer) {
  const costs = [Math.min(l.casketCost, l.casket), Math.min(l.markerCost, l.marker)] as const;
  const most = Math.max(l.casket * 0.3, costs[0] * 1.1, l.marker * 0.3, costs[1] * 1.1, 1);
  return `<div class="fl"><div class="floors">${floors("Casket", l.casket, costs[0], most)}${floors("Marker", l.marker, costs[1], most)}<p class="floor-note">The larger floor counts for each item. Services add 70% of their price.</p></div>
<div class="fl-out"><dl><div class="ok"><dt>Owed to trust, item by item</dt><dd>${dollars(a.perItem)}</dd></div><div><dt>Items added up first</dt><dd>${dollars(a.pooled)}</dd></div></dl><div class="hole ${a.short ? "" : "none"}"><p>${a.short ? "The shortcut leaves the trust short by" : "On these numbers the shortcut happens to agree"}</p><b>${dollars(a.cohort)}</b><span>${a.short ? `${dollars(a.short)} a contract, on ${fmt(l.contracts)} contracts` : `across ${fmt(l.contracts)} contracts`}</span><div class="stack" aria-hidden="true">${Array.from({ length: 40 }, (_, i) => `<i${i < Math.min(40, Math.ceil(a.cohort / 100 / 5000)) ? ' class="on"' : ""}></i>`).join("")}</div></div></div></div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const ask = await kernel(root);
  const l: Lever = { ...initial };
  const draw = () => {
    out.innerHTML = view(l, ask<Answer>(request(l)));
  };
  for (const key of ["casket", "casketCost", "marker", "markerCost"] as const)
    range(root, key, (v) => dollars(v * 100), (v) => {
      l[key] = v;
      draw();
    });
  range(root, "contracts", (v) => fmt(v), (v) => {
    l.contracts = v;
    draw();
  });
  draw();
}
