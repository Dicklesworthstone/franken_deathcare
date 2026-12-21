/** The reserved acts: pick one to see who performs it, what the agent has to gather, and what can still block it. */
import { $, embedded, esc, picker, reveal } from "./lib";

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

export const view = (a: ActView) => `<div class="act"><p class="act-id"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.8c3.4 4 5.2 7 5.2 10a5.2 5.2 0 0 1-10.4 0c0-3 1.8-6 5.2-10z"/></svg><code>${a.id}</code>${a.irreversible ? '<span class="irr">Can’t be undone</span>' : ""}</p>
<h4>${esc(a.name)}</h4><p>${esc(a.what)}</p>
<dl><dt>Performed by</dt><dd>${esc(upper(a.who))}${a.second ? ", with a second person witnessing or countersigning" : ""}</dd>
<dt>Why a person</dt><dd>${esc(a.basis)}</dd></dl>
<div class="needs"><p>What the agent has to put in the packet</p><ul>${a.packet.map((p) => `<li>${esc(upper(p))}</li>`).join("")}</ul></div>
${a.locks.length ? `<div class="locks"><p>What can still block it, with no override</p><ul>${a.locks.map((l) => `<li>${esc(l)}</li>`).join("")}</ul></div>` : ""}</div>`;

export default function mount(root: HTMLElement) {
  const acts = embedded<ActView[]>(root, "acts");
  const out = $(root, "[data-out]");
  picker(root, (id) => {
    out.innerHTML = view(acts.find((a) => a.id === id)!);
    reveal(out);
  });
}
