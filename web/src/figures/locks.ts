/** Twelve interlocks against forty-one acts: which act each one can hold, and what clears it. */
import { $, embedded, esc, onFind, picker, reveal } from "./lib";

export interface Lock {
  id: string;
  code: number;
  text: string;
  /** Positions of the acts it can hold. */
  holds: number[];
  clears: string;
}
export const view = (l: Lock, acts: string[]) =>
  `<p class="lock-say"><code>${l.code}</code><b>${esc(l.text)}.</b></p><div class="lock-more"><p><span>Holds</span>${l.holds.length === acts.length ? "Every act, until the restore is reconciled" : l.holds.map((i) => esc(acts[i]!)).join(", ")}</p><p><span>Clears when</span>${esc(l.clears)}</p></div>`;

export default function mount(root: HTMLElement) {
  const { locks, acts } = embedded<{ locks: Lock[]; acts: string[] }>(root, "locks");
  const out = $(root, "[data-out]");
  const show = (id: string) => {
    out.innerHTML = view(locks.find((l) => l.id === id)!, acts);
  };
  const { set } = picker(root, (id) => {
    show(id);
    reveal(out);
  });
  onFind("locks", (id) => {
    set(id);
    show(id);
  });
}
