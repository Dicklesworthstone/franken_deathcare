/** Combine two claims: the result is never stronger than the weaker one. */
import { classes, meet, rank, type Class } from "../model/evidence";
import { $ } from "./lib";

const words = (c: Class) => ({ ModelledCalibrated: "Scored model", ModelledUncalibrated: "Unscored model" })[c as string] ?? c;
const strength = (c: Class) => `<i class="strength" style="--n:${rank(c)}" aria-hidden="true"></i>`;

export function view(a: Class, b: Class) {
  const r = meet(a, b);
  const odd = r !== a && r !== b;
  return `<div class="sumline" aria-live="polite"><p class="a"><span>First claim</span>${strength(a)}<b>${words(a)}</b></p><p class="b"><span>Second claim</span>${strength(b)}<b>${words(b)}</b></p><p class="r"><span>Together</span>${strength(r)}<b>${words(r)}</b></p></div>
<div class="ladder" role="group" aria-label="Pick the class of each claim">${classes
    .map(
      ([c, , what]) =>
        `<div class="rung${c === r ? " result" : ""}"><button type="button" class="a" data-side="a" data-class="${c}" aria-pressed="${c === a}" aria-label="First claim: ${words(c)}"></button><p>${strength(c)}<b>${words(c)}</b><span>${what}</span></p><button type="button" class="b" data-side="b" data-class="${c}" aria-pressed="${c === b}" aria-label="Second claim: ${words(c)}"></button></div>`,
    )
    .join("")}</div><p class="ladder-say">The combined claim is <b>${words(r)}</b>. ${
    odd
      ? "These two kinds of evidence can’t be ranked against each other, so the result drops to the class below both."
      : a === b
        ? "Two claims of the same class stay in it. Agreement doesn’t promote them."
        : "The weaker input sets the class. The stronger one can’t lift it."
  }</p>`;
}

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  let a: Class = "Measured";
  let b: Class = "ModelledUncalibrated";
  out.addEventListener("click", (event) => {
    const pick = (event.target as Element).closest<HTMLButtonElement>("[data-class]");
    if (!pick) return;
    if (pick.dataset.side === "a") a = pick.dataset.class as Class;
    else b = pick.dataset.class as Class;
    out.innerHTML = view(a, b);
    out.querySelector<HTMLButtonElement>(`[data-side="${pick.dataset.side}"][data-class="${pick.dataset.class}"]`)!.focus({ preventScroll: true });
  });
}
