/** The scanner checks wording. A text receipt confers no authority. */
import { $, $$, esc, kernel, pendingResult } from "./lib";

export const examples = [
  "The care trust is fully funded and this contract is GAAP-compliant.",
  "Identity verified. The body is authorized for cremation.",
  "Embalming is required by law in this county.",
  "The cooler read 38 °F at 2:40 am.",
];
export interface Answer {
  hits: { rule: string; phrase: string; start: number; end: number; instead: string[] }[];
  receipt: string | null;
}
export const request = (text: string) => ({ op: "words", text });
const slots = (s: string) => esc(s.replaceAll("`", "")).replace(/&lt;(.+?)&gt;/g, '<i class="slot">$1</i>');
const unavailable = "No result for this sentence. Try the check again.";

export function view(text: string, a: Answer, phrases: number) {
  if (!text.trim()) return '<p class="call">Type a sample sentence or choose an example.</p>';
  if (!a.hits.length && (!Number.isSafeInteger(phrases) || phrases < 1 || !a.receipt || !/^[a-f0-9]{64}$/.test(a.receipt))) {
    return `<p class="call">${unavailable}</p>`;
  }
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
      : `<p class="call">No matches among the ${phrases} listed phrases. This check cannot approve a message or authorize an action.</p>`
  }`;
}

export default async function mount(root: HTMLElement) {
  const phrases = Number(root.dataset.phrases);
  const out = $(root, "[data-out]");
  const input = $<HTMLTextAreaElement>(root, "textarea");
  const loading = pendingResult(root, kernel(root), "Loading the wording check for this sentence…");
  let draw = loading.changed;
  input.addEventListener("input", () => draw());
  for (const b of $$<HTMLButtonElement>(root, "[data-try]")) {
    b.addEventListener("click", () => {
      input.value = examples[Number(b.dataset.try)]!;
      draw();
    });
    b.disabled = false;
  }
  input.disabled = false;
  if (input.value !== input.defaultValue) draw();
  const ask = await loading.ready;
  draw = () => {
    const text = input.value;
    try {
      out.innerHTML = view(text, ask<Answer>(request(text)), phrases);
    } catch {
      out.textContent = unavailable;
      root.querySelector("[data-took]")?.replaceChildren();
    }
  };
  draw();
}
