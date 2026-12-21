/** The reserved acts: pick one to see what the agent gathers, who signs, and what can still block it. */
import { $, $$, embedded, esc, onFind, picker, reveal } from "./lib";

export interface ActView {
  id: string;
  name: string;
  what: string;
  who: string;
  second: boolean;
  irreversible: boolean;
  packet: string[];
  locks: string[];
  basis: string;
}
const upper = (s: string) => s[0]!.toUpperCase() + s.slice(1);
const flame = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.8c3.4 4 5.2 7 5.2 10a5.2 5.2 0 0 1-10.4 0c0-3 1.8-6 5.2-10z"/></svg>';
const list = (items: string[]) => `<ul>${items.map((p) => `<li>${esc(upper(p))}</li>`).join("")}</ul>`;

export const view = (a: ActView) => `<div class="act"><header><div><h4>${esc(a.name)}</h4><p>${esc(a.what)}</p></div><p class="act-id">${a.irreversible ? '<span class="irr">Can’t be undone</span>' : ""}<code>${a.id}</code></p></header>
<ol class="flow"><li class="gather"><p class="flow-name">The agent gathers</p>${list(a.packet)}</li>
<li class="sign"><p class="flow-name">A person signs</p>${flame}<b>${esc(upper(a.who))}</b>${a.second ? "<span>A second person witnesses or countersigns.</span>" : ""}<span>${esc(a.basis)}</span></li>
<li class="hold"><p class="flow-name">Interlocks can still hold it</p>${list([...a.locks, "A restored system is still in quarantine"])}</li></ol></div>`;

export default function mount(root: HTMLElement) {
  const acts = embedded<ActView[]>(root, "acts");
  const out = $(root, "[data-out]");
  const { set } = picker(root, (id) => {
    out.innerHTML = view(acts.find((a) => a.id === id)!);
    reveal(out);
  });
  onFind("acts", (id) => {
    set(id);
    out.innerHTML = view(acts.find((a) => a.id === id)!);
    $$(root, `[data-pick="${id}"]`)[0]?.focus({ preventScroll: true });
  });
}
