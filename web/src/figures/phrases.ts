/** Type a sentence and see which phrases the software won't say, and what it says in their place. */
import { flagged, type NoClaim } from "../model/evidence";
import { $, $$, embedded, esc } from "./lib";

export const examples = [
  "The care trust is fully funded and this contract is GAAP-compliant.",
  "Identity verified. The body is authorized for cremation.",
  "Embalming is required by law in this county.",
  "The cooler read 38 °F at 02:40.",
];
const slots = (s: string) => esc(s).replace(/&lt;(.+?)&gt;/g, '<i class="slot">$1</i>');

export function view(text: string, words: NoClaim[]) {
  const hits = flagged(text, words);
  let at = 0;
  let marked = "";
  for (const h of hits) {
    marked += esc(text.slice(at, h.from)) + `<mark>${esc(text.slice(h.from, h.to))}</mark>`;
    at = h.to;
  }
  marked += esc(text.slice(at));
  const seen = [...new Map(hits.map((h) => [h.word.phrase, h.word])).values()];
  return `<p class="said">${marked || "&nbsp;"}</p>${
    seen.length
      ? `<ul class="swaps">${seen.map((w) => `<li><b>${esc(w.phrase)}</b><span>${slots(w.permitted)}</span></li>`).join("")}</ul>`
      : `<p class="call ok">None of the ${words.length} phrases appear here.</p>`
  }`;
}

export default function mount(root: HTMLElement) {
  const words = embedded<NoClaim[]>(root, "words");
  const out = $(root, "[data-out]");
  const input = $<HTMLTextAreaElement>(root, "textarea");
  const draw = () => {
    out.innerHTML = view(input.value, words);
  };
  input.addEventListener("input", draw);
  for (const b of $$<HTMLButtonElement>(root, "[data-try]"))
    b.addEventListener("click", () => {
      input.value = examples[Number(b.dataset.try)]!;
      draw();
    });
}
