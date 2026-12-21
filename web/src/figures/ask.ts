/** The hero console: put a request to the agent and see what the project's rules do with it. */
import { $, embedded, esc, picker, reveal } from "./lib";

export type Verdict = "agent" | "person" | "refused" | "absent";
export interface Ask {
  id: string;
  q: string;
  verdict: Verdict;
  headline: string;
  body: string;
  list?: { title: string; items: string[] };
  next: [label: string, text: string];
  tag: string;
}
const ICON: Record<Verdict, string> = {
  agent: '<rect x="5" y="7" width="14" height="11" rx="3"/><path d="M12 3v4M9.5 12h.01M14.5 12h.01M9 15h6"/>',
  person: '<path d="M12 2.8c3.4 4 5.2 7 5.2 10a5.2 5.2 0 0 1-10.4 0c0-3 1.8-6 5.2-10z"/>',
  refused: '<path d="M6 6l12 12M18 6 6 18"/>',
  absent: '<circle cx="12" cy="12" r="8.2"/><path d="m6.3 17.7 11.4-11.4"/>',
};
const SAY: Record<Verdict, string> = { agent: "The agent may", person: "A person signs", refused: "Refused", absent: "No such input" };

export const view = (a: Ask) => `<div class="answer ${a.verdict}"><p class="verdict"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICON[a.verdict]}</svg>${SAY[a.verdict]}<span>${esc(a.tag)}</span></p>
<h4>${esc(a.headline)}</h4><p class="why">${esc(a.body)}</p>${
  a.list ? `<div class="needs"><p>${esc(a.list.title)}</p><ul>${a.list.items.map((i) => `<li>${esc(i)}</li>`).join("")}</ul></div>` : ""
}<p class="next"><span>${esc(a.next[0])}</span>${esc(a.next[1])}</p></div>`;

export default function mount(root: HTMLElement) {
  const asks = embedded<Ask[]>(root, "asks");
  const out = $(root, "[data-out]");
  picker(root, (id) => {
    out.innerHTML = view(asks.find((a) => a.id === id)!);
    reveal(out);
  });
}
