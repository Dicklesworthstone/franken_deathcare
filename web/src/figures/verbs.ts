/** The command map: pick a command to see what it does and how it is called. */
import { $, $$, esc, onFind, picker, reduced, wanted } from "./lib";

// The registry describes other worlds too. Only offer reads exercised on
// the packaged Sim company. Never take a command line from the fetched file.
export const practiceExamples: ReadonlyMap<string, string> = new Map([
  ["clock explain", "clock explain US-TX-WAITING-2026-SYNTH --from 2026-03-07T22:00"],
  ["case show", "case show C-1-1003"],
  ["case board", "case board --focus clocks"],
  ["ops snapshot", "ops snapshot"],
  ["ops capacity show", "ops capacity show --site S-10"],
  ["ledger head", "ledger head"],
  ["ledger verify", "ledger verify --cell CELL-CUST"],
  ["cert show", "cert show $CERT"],
  ["replay", "replay $CERT"],
  ["why", "why 340"],
  ["scope status", "scope status"],
  ["capabilities", "capabilities"],
  ["robot-docs", "robot-docs guide"],
  ["crate contract", "crate contract fdcare-cli"],
  ["stack show", "stack show"],
  ["units cards", "units cards"],
  ["units dialect show", "units dialect show 1.02"],
  ["calendar show", "calendar show --mmwr"],
  ["refclass list", "refclass list"],
  ["atlas rules list", "atlas rules list"],
  ["ask list", "ask list --repo frankensim"],
  ["data verify-firewall", "data verify-firewall --matrix full"],
]);

export type Command = [name: string, summary: string, example: string];
const line = (label: string, text: string) =>
  `<pre class="term-line" tabindex="0" aria-label="${label}"><code><span aria-hidden="true">$ </span>${esc(text)}</code></pre>`;
export function view([name, summary, example]: Command, ready = false) {
  const sample = practiceExamples.get(name);
  const open = sample ? `<button type="button" class="btn sm" data-draft="${esc(name)}"${ready ? "" : " disabled"}>Open in terminal</button>` : "";
  const hint = sample?.includes("$CERT") ? "<p>The terminal fills in $CERT from your practice night when you run the command.</p>" : "";
  const registry = line("Registry example", example);
  const usage = sample
    ? line("Practice example", "fdcare " + sample) + hint +
      (example === "fdcare " + sample ? "" : `<details><summary>Registry example</summary>${registry}</details>`)
    : registry;
  return `<div class="command"><p><b>fdcare ${esc(name)}</b>${open}</p><p>${esc(summary)}</p>${usage}</div>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const response = await fetch(root.dataset.src!);
  if (!response.ok) throw Error(`The command file returned ${response.status}`);
  const all = new Map(((await response.json()) as Command[]).map((c) => [c[0], c]));
  const form = $<HTMLFormElement>(document, "#fig-terminal form");
  const open = out.querySelector<HTMLButtonElement>("[data-draft]");
  if (open) open.disabled = false;
  out.addEventListener("click", (event) => {
    const id = (event.target as Element).closest<HTMLElement>("[data-draft]")?.dataset.draft;
    if (!id || !all.has(id) || !practiceExamples.has(id)) return;
    // A direct visit to #commands can precede the lazy terminal mount.
    wanted.set("terminal", id);
    dispatchEvent(new CustomEvent("find", { detail: { figure: "terminal", id } }));
    form.scrollIntoView({ block: "center", behavior: "instant" });
  });
  const { set } = picker(root, (name) => {
    out.innerHTML = view(all.get(name)!, true);
    const rect = out.getBoundingClientRect();
    if (rect.top < 80 || rect.bottom > innerHeight) out.scrollIntoView({ block: "center", behavior: reduced ? "instant" : "smooth" });
  });
  onFind("verbs", (name) => {
    if (!all.has(name)) return;
    set(name);
    out.innerHTML = view(all.get(name)!, true);
    $$(root, "[data-pick]").find((button) => button.dataset.pick === name)?.focus({ preventScroll: true });
  });
}
