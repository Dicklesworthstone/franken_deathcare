/** Which cases to handle in house and which to send to a trade partner. The reader picks; the exact solver answers. */
import { $, dollars, kernel } from "./lib";

/** Cents. Sample costs for one busy day. */
export const cases: [id: string, inHouse: number, trade: number][] = [
  ["A", 21000, 32500],
  ["B", 38500, 41000],
  ["C", 24500, 61000],
  ["D", 21000, 29500],
  ["E", 29500, 58500],
  ["F", 33000, 47500],
  ["G", 21000, 54000],
  ["H", 45500, 52000],
];
export const SLOTS = 4;
export interface Answer {
  best: { cost: number; inHouse: string[] };
  inOrder: { cost: number; inHouse: string[] };
}
export const request = { op: "route", slots: SLOTS, tradeSlots: cases.length, cases: cases.map(([id, inHouse, trade]) => ({ id, inHouse, trade })) };
const cost = (keep: string[]) => cases.reduce((sum, [id, own, out]) => sum + (keep.includes(id) ? own : out), 0);

export function view(keep: string[], a: Answer, shown: boolean) {
  const mine = cost(keep);
  const [low, high] = [a.best.cost, Math.max(a.inOrder.cost, shown && !keep.length ? 0 : mine)];
  const extra = mine - a.best.cost;
  const bar = (name: string, v: number, tone: string) => `<p class="${tone}"><span>${name}</span><i style="--w:${28 + (72 * (v - low)) / Math.max(1, high - low)}%"></i><b>${dollars(v)}</b></p>`;
  return `<ul class="trade-cases">${cases
    .map(([id, own, out]) => {
      const kept = keep.includes(id);
      const right = shown && a.best.inHouse.includes(id);
      return `<li><button type="button" data-case="${id}" aria-pressed="${kept}"${right ? ' class="best"' : ""}><b>${id}</b><span><i>In house</i>${dollars(own)}</span><span><i>Send out</i>${dollars(out)}</span></button></li>`;
    })
    .join("")}</ul>
<div class="trade-out"><p class="slots">${Array.from({ length: SLOTS }, (_, i) => `<i${i < keep.length || (shown && !keep.length) ? ' class="on"' : ""}></i>`).join("")}<span>${shown && !keep.length ? "The solver’s four are marked in green" : keep.length < SLOTS ? `${SLOTS - keep.length} of your ${SLOTS} slots still open` : `All ${SLOTS} slots taken`}</span></p><div class="bars">${shown && !keep.length ? "" : bar("You", mine, extra ? "you" : "you win")}${bar("First come", a.inOrder.cost, "dim")}${shown ? bar("The solver", a.best.cost, "solver") : ""}</div><p class="trade-say">${
    shown
      ? !keep.length
        ? `The solver keeps ${a.best.inHouse.slice(0, -1).join(", ")} and ${a.best.inHouse.at(-1)}, and saves <b>${dollars(a.inOrder.cost - a.best.cost)}</b> over first come, first served. It checks every way to split the day, so nothing beats it.`
        : extra
          ? `The solver spends <b>${dollars(extra)}</b> less than you. It checks every way to split the day, so nothing beats it.`
          : "You matched the solver. It checks every way to split the day, so nothing beats that."
      : keep.length < SLOTS
        ? "Pick the four cases to keep. The rest go to a partner."
        : "Now see what the solver would do."
  }</p></div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const ask = await kernel(root);
  let keep: string[] = [];
  let shown = false;
  let answer = ask<Answer>(request);
  const draw = () => {
    out.innerHTML = view(keep, answer, shown);
  };
  out.addEventListener("click", (event) => {
    const id = (event.target as Element).closest<HTMLElement>("[data-case]")?.dataset.case;
    if (!id) return;
    keep = keep.includes(id) ? keep.filter((k) => k !== id) : [...keep, id].slice(-SLOTS);
    draw();
    out.querySelector<HTMLElement>(`[data-case="${id}"]`)!.focus({ preventScroll: true });
  });
  $(root, "[data-solve]").addEventListener("click", () => {
    answer = ask<Answer>(request);
    shown = true;
    draw();
  });
  $(root, "[data-clear]").addEventListener("click", () => {
    keep = [];
    shown = false;
    draw();
  });
}
