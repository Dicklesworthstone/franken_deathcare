/** Tamper with the ledger's own bytes, then let the project's command line find it. */
import { ROW, type Bytes, type Night } from "../client/practice";
import type { Run } from "../client/wasi";
import { fdcare, flip, mend, night, onChange, peek } from "./_practice";
import { cellName } from "../model/shift";
import { $, $$, embedded, esc, fmt, reveal, took } from "./lib";

const hex = (n: number, wide = 2) => n.toString(16).padStart(wide, "0");
export function dump(b: Bytes) {
  const rows = Array.from({ length: b.bytes.length / ROW }, (_, r) => {
    const from = b.from + r * ROW;
    const row = b.bytes.slice(r * ROW, r * ROW + ROW);
    return `<div role="row"><span role="rowheader">${hex(from, 5)}</span>${row
      .map((v, i) => {
        const bad = b.flipped.includes(from + i);
        return `<button type="button" role="gridcell" data-at="${from + i}"${bad ? ' class="bad"' : v ? "" : ' class="zero"'} aria-label="Byte ${from + i}, ${hex(v)}${bad ? ", changed" : ""}" tabindex="${r || i ? -1 : 0}">${hex(v)}</button>`;
      })
      .join("")}<span class="ascii" aria-hidden="true">${row.map((v) => (v > 31 && v < 127 ? esc(String.fromCharCode(v)) : "·")).join("")}</span></div>`;
  });
  return `<div class="hex" role="grid" aria-label="Bytes ${b.from} to ${b.from + b.bytes.length - 1} of the custody ledger">${rows.join("")}</div>`;
}

export type Check = "idle" | "verify" | "replay";
export function finding(what: Check, r?: Run, flipped = 0, expected?: Pick<Night, "cert" | "records" | "output">) {
  if (what === "idle" || !r)
    return `<div class="finding idle"><p class="micro">The auditor</p><p class="v-head">Go on, change one.</p><p>These are the real bytes of the custody ledger you just worked in. Press any of them to flip one bit, then ask the command line to check the books.</p></div>`;
  if (r.code && !flipped)
    return `<div class="finding no"><p class="micro">Exit ${r.code}</p><p class="v-head">The check failed.</p><pre>${esc(r.err || r.out)}</pre></div>`;
  if (r.code)
    return `<div class="finding no"><p class="micro">Exit ${r.code}<span>${took(r.ms)}</span></p><p class="v-head">Caught.</p><p>${flipped === 1 ? "One bit changed" : `${fmt(flipped)} bits changed`} in the whole file, and the check stops at the damaged record. It never repairs one quietly.</p><pre>${esc(r.err.trim().replace(/ \[VERIFY[^\]]*\]/, ""))}</pre></div>`;
  if (what === "replay") {
    const [, cert, output, records] = /^match\s+([0-9a-f]{64})\s+output ([0-9a-f]{64})\s+records (\d+)\s*$/.exec(r.out) ?? [];
    if (!expected || cert !== expected.cert || output !== expected.output || Number(records) !== expected.records) {
      return `<div class="finding no"><p class="v-head">Replay could not be matched to this night.</p><pre>${esc(r.out)}</pre></div>`;
    }
    return `<div class="finding yes"><p class="micro">Exit 0<span>${took(r.ms)}</span></p><p class="v-head">The same night, again.</p><p>The original ${records} scripted records matched the certificate and digest. This replay covers the night up to 6 am. Check the books to include your later moves.</p><pre class="digest">${output}</pre></div>`;
  }
  const lines = [...r.out.matchAll(/^(CELL-\S+)\s+verified.*?records (\d+)/gm)];
  return `<div class="finding yes"><p class="micro">Exit 0<span>${took(r.ms)}</span></p><p class="v-head">Every record checks out.</p><ul class="cells">${lines.map(([, cell, n]) => `<li><b>${n}</b><span>${esc(cellName(cell!))}</span></li>`).join("")}</ul><p>Records in each ledger, with their checksums, links and keys verified.</p></div>`;
}

export default function mount(root: HTMLElement) {
  const box = $(root, "[data-bytes]");
  const out = $(root, "[data-out]");
  const buttons = $$<HTMLButtonElement>(root, "[data-check]");
  let bytes = embedded<Bytes>(root, "bytes");
  const show = (b: Bytes) => {
    const focus = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.at : undefined;
    bytes = b;
    box.innerHTML = dump(b);
    if (focus) box.querySelector<HTMLElement>(`[data-at="${focus}"]`)?.focus({ preventScroll: true });
    $<HTMLButtonElement>(root, '[data-check="mend"]').disabled = !b.flipped.length;
  };
  let revision = 0;
  const invalidate = () => {
    revision++;
    out.innerHTML = finding("idle");
  };
  const refresh = () => {
    invalidate();
    void peek().then(show);
  };
  onChange(refresh);
  refresh();

  box.addEventListener("click", async (event) => {
    const at = (event.target as Element).closest<HTMLElement>("[data-at]")?.dataset.at;
    if (at) {
      invalidate();
      show(await flip(Number(at)));
    }
  });
  box.addEventListener("keydown", (event) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: ROW, ArrowUp: -ROW }[event.key];
    const at = (event.target as Element).closest<HTMLElement>("[data-at]")?.dataset.at;
    if (!step || !at) return;
    event.preventDefault();
    box.querySelector<HTMLElement>(`[data-at="${Number(at) + step}"]`)?.focus();
  });
  for (const b of buttons)
    b.addEventListener("click", async () => {
      const what = b.dataset.check!;
      if (what === "mend") {
        invalidate();
        show(await mend());
        return;
      }
      for (const x of buttons) x.disabled = true;
      out.classList.add("busy");
      try {
        const started = revision;
        const original = await night();
        const args = what === "replay" ? ["replay", original.cert] : ["ledger", "verify"];
        const r = await fdcare(args);
        if (started !== revision) return;
        out.innerHTML = finding(what as Check, r, bytes.flipped.length, original);
        reveal(out);
      } catch (error) {
        out.textContent = `The command line did not load: ${error instanceof Error ? error.message : error}`;
      } finally {
        out.classList.remove("busy");
        for (const x of buttons) x.disabled = x.dataset.check === "mend" && !bytes.flipped.length;
      }
    });
}
