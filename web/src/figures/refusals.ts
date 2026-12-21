/** Every active refusal code, searchable, with the step that gets past it. */
import { $, esc } from "./lib";

export type Item = [code: number, name: string, family: string, hint: string, recovery: string];
export const RECOVERY: Record<string, string> = {
  ReviseRequest: "Change the request",
  ProduceEvidence: "Bring evidence",
  CapabilityUnavailable: "Not available yet",
  RefreshSnapshot: "Read again, then retry",
  RequestHumanAct: "Ask a person to act",
  Terminal: "Stop here",
  Reconcile: "Reconcile the records",
  RetryIdentical: "Try the same again",
};
export const SHOWN = 8;
export const view = (items: Item[], total: number) =>
  items.length
    ? `<ul class="codes">${items.map(([code, name, , hint, recovery]) => `<li class="${recovery}"><code>${code}</code><div><b>${esc(name)}</b><span>${esc(hint)}</span></div><i>${RECOVERY[recovery] ?? recovery}</i></li>`).join("")}</ul><p class="codes-more">${total > items.length ? `${items.length} of ${total} shown` : `${total} shown`}</p>`
    : '<p class="codes-none">No code matches. Try “custody”, “price”, “trust” or a number such as 340.</p>';

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const input = $<HTMLInputElement>(root, "input");
  const select = $<HTMLSelectElement>(root, "select");
  const more = $<HTMLButtonElement>(root, "[data-more]");
  const response = await fetch(root.dataset.src!);
  if (!response.ok) throw Error(`The refusal file returned ${response.status}`);
  const all = (await response.json()) as Item[];
  let limit = SHOWN;
  const draw = () => {
    const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = all.filter(
      ([code, name, family, hint, recovery]) =>
        (!select.value || recovery === select.value) &&
        words.every((q) => (/^\d+$/.test(q) ? String(code).startsWith(q) : `${name} ${family} ${hint}`.toLowerCase().includes(q))),
    );
    out.innerHTML = view(hits.slice(0, limit), hits.length);
    more.hidden = hits.length <= limit;
  };
  const reset = () => {
    limit = SHOWN;
    draw();
  };
  input.addEventListener("input", reset);
  select.addEventListener("change", reset);
  more.addEventListener("click", () => {
    limit += 24;
    draw();
  });
  draw();
}
