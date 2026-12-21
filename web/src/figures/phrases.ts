/** Type a sentence, and the project's own scanner marks what the software won't say and offers what it says in its place. */
import { $, $$, esc, kernel } from "./lib";

export const examples = [
  "The care trust is fully funded and this contract is GAAP-compliant.",
  "Identity verified. The body is authorized for cremation.",
  "Embalming is required by law in this county.",
  "The cooler read 38 °F at 2:40 am.",
];
export interface Answer {
  hits: { rule: string; phrase: string; start: number; end: number; instead: string[] }[];
}
export const request = (text: string) => ({ op: "words", text });
const slots = (s: string) => esc(s.replaceAll("`", "")).replace(/&lt;(.+?)&gt;/g, '<i class="slot">$1</i>');

export function view(text: string, a: Answer, phrases: number) {
  let at = 0;
  let marked = "";
  for (const h of [...a.hits].sort((x, y) => x.start - y.start)) {
    if (h.start < at) continue;
    marked += `${esc(text.slice(at, h.start))}<mark>${esc(text.slice(h.start, h.end))}</mark>`;
    at = h.end;
  }
  marked += esc(text.slice(at));
  const seen = [...new Map(a.hits.map((h) => [h.phrase, h])).values()];
  return `<p class="said">${marked || "&nbsp;"}</p>${
    seen.length
      ? `<ul class="swaps">${seen.map((h) => `<li><b>${esc(h.phrase)}</b><span>${slots(h.instead[0] ?? "")}</span></li>`).join("")}</ul>`
      : `<p class="call ok">Clear to send. None of the ${phrases} phrases appear here.</p>`
  }`;
}

export default async function mount(root: HTMLElement) {
  const phrases = Number(root.dataset.phrases);
  const out = $(root, "[data-out]");
  const input = $<HTMLTextAreaElement>(root, "textarea");
  const ask = await kernel(root);
  const draw = () => {
    out.innerHTML = view(input.value, ask<Answer>(request(input.value)), phrases);
  };
  input.addEventListener("input", draw);
  for (const b of $$<HTMLButtonElement>(root, "[data-try]"))
    b.addEventListener("click", () => {
      input.value = examples[Number(b.dataset.try)]!;
      draw();
    });
  draw();
}
