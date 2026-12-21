/** Every active refusal code as a mosaic colored by how to recover, with a search and the step that gets past each one. */
import { $, $$, esc, onFind } from "./lib";

export type Item = [code: number, name: string, family: string, hint: string, recovery: string];
export const RECOVERY: Record<string, string> = {
  ReviseRequest: "Change the request",
  Terminal: "Stop here",
  ProduceEvidence: "Bring evidence",
  RefreshSnapshot: "Read again, then retry",
  RequestHumanAct: "Ask a person to act",
  CapabilityUnavailable: "Not available yet",
  Reconcile: "Reconcile the records",
  RetryIdentical: "Try the same again",
};
export const TONE: Record<string, string> = {
  ReviseRequest: "t-revise",
  Terminal: "t-stop",
  ProduceEvidence: "t-evidence",
  RefreshSnapshot: "t-refresh",
  RequestHumanAct: "t-person",
  CapabilityUnavailable: "t-other",
  Reconcile: "t-other",
  RetryIdentical: "t-other",
};
export const SHOWN = 5;
export const view = (items: Item[], total: number) =>
  items.length
    ? `<ul class="codes">${items.map(([code, name, , hint, recovery]) => `<li class="${TONE[recovery]}"><code>${code}</code><div><b>${esc(name)}</b><span>${esc(hint)}</span></div><i>${RECOVERY[recovery]}</i></li>`).join("")}</ul><p class="codes-more">${total > items.length ? `${items.length} of ${total} shown` : `${total} shown`}</p>`
    : '<p class="codes-none">No code matches. Try “custody”, “price”, “trust” or a number such as 340.</p>';

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const input = $<HTMLInputElement>(root, "input");
  const more = $<HTMLButtonElement>(root, "[data-more]");
  const filters = $$<HTMLButtonElement>(root, "[data-recovery]");
  const squares = new Map($$(root, ".mosaic i").map((el) => [Number(el.dataset.code), el]));
  const response = await fetch(root.dataset.src!);
  if (!response.ok) throw Error(`The refusal file returned ${response.status}`);
  const all = (await response.json()) as Item[];
  let limit = SHOWN;
  let tone = "";
  const draw = () => {
    const words = input.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = all.filter(
      ([code, name, family, hint, recovery]) =>
        (!tone || TONE[recovery] === tone) &&
        words.every((q) => (/^\d+$/.test(q) ? String(code).startsWith(q) : `${name} ${family} ${hint}`.toLowerCase().includes(q))),
    );
    const lit = new Set(hits.map(([code]) => code));
    for (const [code, el] of squares) el.classList.toggle("off", !lit.has(code));
    out.innerHTML = view(hits.slice(0, limit), hits.length);
    more.hidden = hits.length <= limit;
    for (const b of filters) b.setAttribute("aria-pressed", String(b.dataset.recovery === tone));
  };
  const reset = () => {
    limit = SHOWN;
    draw();
  };
  const show = (code: string) => {
    tone = "";
    input.value = code;
    reset();
  };
  input.addEventListener("input", reset);
  for (const b of filters)
    b.addEventListener("click", () => {
      tone = tone === b.dataset.recovery ? "" : b.dataset.recovery!;
      reset();
    });
  $(root, ".mosaic").addEventListener("click", (event) => {
    const code = (event.target as HTMLElement).dataset.code;
    if (code) show(input.value === code ? "" : code);
  });
  more.addEventListener("click", () => {
    limit += 20;
    draw();
  });
  onFind("refusals", show);
  draw();
}
