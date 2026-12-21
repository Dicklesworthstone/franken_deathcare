/** The project's own command line, compiled for the browser and pointed at the reader's practice company. */
import type { Run } from "../client/wasi";
import { fdcare, night, onChange } from "./_practice";
import { $, $$, esc, fmt, took } from "./lib";

/** `$CERT` stands for the certificate of the reader's own night. */
export const starts: [command: string, does: string][] = [
  ["next", "What needs attention first"],
  ["case show C-1-1002", "Why 1002 can’t leave"],
  ["ops capacity show --site S-10", "Is there a free bay?"],
  ["why 235", "Explain a refusal"],
  ["ledger verify", "Check every record"],
  ["replay $CERT", "Run the night again"],
  ["data verify-firewall --matrix full", "Test the data firewall"],
];

const linked = (s: string) =>
  esc(s)
    .replace(/fdcare ((?:case show C-1-\d+|why \d+|ledger verify|ledger head|next|triage)(?![\w-]))[^\n(`]*/g, (all, command) => `<button type="button" data-run="${command}">${all.trim()}</button> `)
    .replace(/\b(FDCARE-REF-)(\d{3})\b/g, '<button type="button" data-run="why $2">$1$2</button>')
    .replace(/\brefuses (\d{3})\b/g, 'refuses <button type="button" data-run="why $1">$1</button>');
/** What the program printed. Cursors and long hashes are shortened so a phone can show them. */
const tidy = (s: string) => s.replace(/ --world sim:W-night --json --limit 16 --cursor \S+/g, "").replace(/\b([0-9a-f]{12})[0-9a-f]{46}([0-9a-f]{6})\b/g, "$1…$2").trimEnd();

export interface Shown {
  command: string;
  /** A reply printed while the site was built has no time to show. */
  run?: Omit<Run, "ms"> & { ms?: number };
}
export function entry({ command, run }: Shown) {
  const text = run && tidy(run.code === 134 ? "This command needs an operating system underneath it." : run.out + run.err);
  return `<div class="ran"><p class="term-line"><span aria-hidden="true">$ </span>fdcare ${esc(command)}</p>${
    run ? `<pre>${linked(text!)}</pre><p class="term-meta"><b class="${run.code ? "warn" : ""}">exit ${run.code}</b>${run.ms === undefined ? "" : took(run.ms)}<span>${fmt(run.out.length + run.err.length)} bytes</span></p>` : '<p class="term-wait">Running</p>'
  }</div>`;
}

export default function mount(root: HTMLElement) {
  const screen = $(root, "[data-screen]");
  const form = $<HTMLFormElement>(root, "form");
  const input = $<HTMLInputElement>(form, "input");
  const buttons = $$<HTMLButtonElement>(root, ".term-starts [data-run]");
  const past: string[] = [];
  let at = 0;
  let busy = false;
  async function run(line: string) {
    const command = line.trim().replace(/^fdcare\s+/, "");
    if (!command || busy) return;
    busy = true;
    root.classList.add("busy");
    past.push(command);
    at = past.length;
    input.value = "";
    for (const b of buttons) b.setAttribute("aria-pressed", String(b.dataset.run === command));
    screen.insertAdjacentHTML("beforeend", entry({ command }));
    const spot = screen.lastElementChild as HTMLElement;
    const top = () => screen.scrollTo({ top: spot.offsetTop - screen.offsetTop - 8, behavior: "instant" });
    top();
    try {
      const { cert } = await night();
      const result = await fdcare(command.replaceAll("$CERT", cert).split(/\s+/));
      spot.outerHTML = entry({ command: command.replaceAll("$CERT", `${cert.slice(0, 12)}…`), run: result });
    } catch (error) {
      spot.outerHTML = `<div class="ran"><p class="term-line"><span aria-hidden="true">$ </span>fdcare ${esc(command)}</p><pre>${esc(error instanceof Error ? error.message : String(error))}</pre></div>`;
    } finally {
      busy = false;
      root.classList.remove("busy");
      const last = screen.lastElementChild as HTMLElement;
      screen.scrollTo({ top: last.offsetTop - screen.offsetTop - 8, behavior: "instant" });
    }
  }
  root.addEventListener("click", (event) => {
    const command = (event.target as Element).closest<HTMLElement>("[data-run]")?.dataset.run;
    if (command) void run(command);
  });
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    void run(input.value);
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    at = Math.min(past.length, Math.max(0, at + (event.key === "ArrowUp" ? -1 : 1)));
    input.value = past[at] ?? "";
  });
  // A move on the shift board changes what these commands see.
  onChange(() => root.classList.add("moved"));
}
