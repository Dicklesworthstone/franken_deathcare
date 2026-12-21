/** Combine two claims: the result is never stronger than the weaker one. */
import { classes, meet, type Class } from "../model/evidence";
import { $ } from "./lib";

const words = (c: Class) => ({ ModelledCalibrated: "Scored model", ModelledUncalibrated: "Unscored model" })[c as string] ?? c;

export function view(a: Class, b: Class) {
  const r = meet(a, b);
  const odd = r !== a && r !== b;
  return `<div class="ladder" role="group" aria-label="Pick the class of each claim"><p class="ladder-head"><span>First claim</span><span></span><span>Second claim</span></p>${classes
    .map(
      ([c, , what]) =>
        `<div class="rung${c === r ? " result" : ""}"><button type="button" data-side="a" data-class="${c}" aria-pressed="${c === a}" aria-label="First claim: ${words(c)}"></button><p><b>${words(c)}</b><span>${what}</span></p><button type="button" data-side="b" data-class="${c}" aria-pressed="${c === b}" aria-label="Second claim: ${words(c)}"></button></div>`,
    )
    .join("")}</div><p class="ladder-say" aria-live="polite">The combined claim is <b>${words(r)}</b>. ${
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
