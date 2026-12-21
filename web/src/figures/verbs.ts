/** The command map: pick a command to see what it does and how it is called. */
import { $, $$, esc, onFind, picker, reveal } from "./lib";

export type Command = [name: string, active: boolean, milestone: string, summary: string, example: string];
/** Milestones in the plan, and the month each one is due. */
const WHEN: Record<string, string> = { M0: "first milestone", M1: "month 6", M2: "month 12", M3: "month 18" };
export const view = ([name, active, milestone, summary, example]: Command) =>
  `<div class="command"><p><b>${esc(name)}</b><span class="status ${active ? "today" : "design"}">${active ? "Works today" : `Planned, ${WHEN[milestone] ?? milestone}`}</span></p><p>${esc(summary)}</p><pre class="term-line" tabindex="0" aria-label="Example"><code><span aria-hidden="true">$ </span>${esc(example)}</code></pre></div>`;

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const response = await fetch(root.dataset.src!);
  if (!response.ok) throw Error(`The command file returned ${response.status}`);
  const all = new Map(((await response.json()) as Command[]).map((c) => [c[0], c]));
  const { set } = picker(root, (name) => {
    out.innerHTML = view(all.get(name)!);
    reveal(out);
  });
  onFind("verbs", (name) => {
    set(name);
    out.innerHTML = view(all.get(name)!);
    $$(root, `[data-pick="${name}"]`)[0]?.focus({ preventScroll: true });
  });
}
