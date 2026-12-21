/** Adding up counties when some counts are hidden or were never reported. */
import { HIDDEN, total, type Cell } from "../model/evidence";
import { $ } from "./lib";

/** Invented counts. A real file hides the small ones. */
const actual = [23, 6, 14, 3, 41, 17];
export const initial: Cell["kind"][] = ["observed", "suppressed", "observed", "suppressed", "observed", "observed"];
const cells = (kinds: Cell["kind"][]): Cell[] => kinds.map((kind, i) => (kind === "observed" ? { kind, n: actual[i]! } : { kind }));
const SAY = { observed: "Published", suppressed: "Hidden", missing: "No report" };
const TALLEST = 45;
const TOP = 135;

export function view(kinds: Cell["kind"][]) {
  const list = cells(kinds);
  const t = total(list);
  const known = list.reduce((sum, c) => sum + (c.kind === "observed" ? c.n : 0), 0);
  const hidden = kinds.filter((k) => k === "suppressed").length;
  return `<div class="cells">${list
    .map((c, i) => {
      const shown = c.kind === "observed" ? String(c.n) : c.kind === "suppressed" ? "0–9" : "?";
      const height = c.kind === "observed" ? c.n : c.kind === "suppressed" ? HIDDEN[1] : TALLEST;
      return `<button type="button" class="cell ${c.kind}" data-cell="${i}" aria-label="County ${"ABCDEF"[i]}: ${c.kind === "observed" ? shown : SAY[c.kind]}. Change it."><span class="col"><i style="height:${(height / TALLEST) * 100}%"></i></span><b>${shown}</b><span>County ${"ABCDEF"[i]}</span><small>${SAY[c.kind]}</small></button>`;
    })
    .join("")}</div>
<div class="sum" aria-live="polite">${
    t.kind === "missing"
      ? `<p class="sum-value unknown"><span>Total</span>Unknown</p><div class="sum-bar unknown" aria-hidden="true"></div><p>A county that never reported could have any count, so there is no total to give.</p>`
      : `<p class="sum-value"><span>Total</span>${t.lo === t.hi ? t.lo : `${t.lo} to ${t.hi}`}</p><div class="sum-bar" aria-hidden="true"><i style="width:${(t.lo / TOP) * 100}%"></i><i class="maybe" style="width:${((t.hi - t.lo) / TOP) * 100}%"></i></div><p>${
          hidden
            ? `Counting the hidden cells as zero would report ${known} as if it were exact. The code refuses that with <code>255</code>.`
            : "Every count is published, so the total is a single number."
        }</p>`
  }</div>`;
}

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const kinds = [...initial];
  const cycle = { observed: "suppressed", suppressed: "missing", missing: "observed" } as const;
  out.addEventListener("click", (event) => {
    const b = (event.target as Element).closest<HTMLButtonElement>("[data-cell]");
    if (!b) return;
    const i = Number(b.dataset.cell);
    // A count of ten or more is always published, so those cells only switch between published and unreported.
    const next = cycle[kinds[i]!];
    kinds[i] = next === "suppressed" && actual[i]! > 9 ? "missing" : next === "observed" && actual[i]! < 10 ? "suppressed" : next;
    out.innerHTML = view(kinds);
    out.querySelector<HTMLButtonElement>(`[data-cell="${i}"]`)!.focus({ preventScroll: true });
  });
}
