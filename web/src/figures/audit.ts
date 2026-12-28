/** Tamper with the ledger's own bytes, then let the project's command line find it. */
import { ROW, type Bytes, type Entry, type Night } from "../client/practice";
import type { Run } from "../client/wasi";
import { fdcare, flip, mend, moves, night, peek, watchNight } from "./_practice";
import { cellName } from "../model/shift";
import { $, $$, embedded, esc, fmt, reveal, took } from "./lib";

const hex = (n: number, wide = 2) => n.toString(16).padStart(wide, "0");
export function dump(b: Bytes, ready = true) {
  const rows = Array.from({ length: b.bytes.length / ROW }, (_, r) => {
    const from = b.from + r * ROW;
    const row = b.bytes.slice(r * ROW, r * ROW + ROW);
    return `<div role="row"><span role="rowheader">${hex(from, 5)}</span>${row
      .map((v, i) => {
        const bad = b.flipped.includes(from + i);
        return `<button type="button" role="gridcell" data-at="${from + i}"${ready ? "" : " disabled"}${bad ? ' class="bad"' : v ? "" : ' class="zero"'} aria-label="Byte ${from + i}, ${hex(v)}${bad ? ", changed" : ""}" tabindex="${r || i ? -1 : 0}">${hex(v)}</button>`;
      })
      .join("")}<span class="ascii" aria-hidden="true">${row.map((v) => (v > 31 && v < 127 ? esc(String.fromCharCode(v)) : "·")).join("")}</span></div>`;
  });
  return `<div class="hex" role="grid" aria-label="Bytes ${b.from} to ${b.from + b.bytes.length - 1} of the custody ledger">${rows.join("")}</div>`;
}

/** Every accepted event adds one record to its ledger and one to the operation journal. */
function verifiedCells(out: string, original: Night, changes: Entry[]) {
  if (!original.entries.length || original.entries.length * 2 !== original.records ||
      original.entries.some((e) => !e.ok)) return;
  const counts = new Map<string, number>();
  const count = (e: Entry) => {
    counts.set(e.cell, (counts.get(e.cell) ?? 0) + 1);
    counts.set("CELL-OPJ", (counts.get("CELL-OPJ") ?? 0) + 1);
  };
  original.entries.forEach(count);
  const heads = { ...original.heads };
  if (Object.keys(heads).length !== counts.size) return;
  for (const [cell, n] of counts) if (heads[cell]?.seq !== String(n - 1)) return;

  // Two different decisions can leave every count the same. Follow the
  // writer's journal in order and keep each affected cell's actual head.
  for (const e of changes) {
    if (!e.ok) continue;
    const receipt = e.commit;
    if (!receipt?.previousJournal || receipt.previousJournal !== heads["CELL-OPJ"]?.digest ||
        receipt.cell?.seq !== String(counts.get(e.cell)) || receipt.journal?.seq !== String(counts.get("CELL-OPJ"))) return;
    heads[e.cell] = receipt.cell;
    heads["CELL-OPJ"] = receipt.journal;
    count(e);
  }
  try {
    const { verb, status, exit, world, data, anchor, refusal } = JSON.parse(out);
    if (verb !== "ledger verify" || status !== "ok" || exit !== 0 || refusal !== null || world.kind !== "sim" ||
        world.instance !== "W-night" || world.tenant !== "operator-night" || data.verified !== true ||
        !Array.isArray(data.cells) || data.cells.length !== counts.size ||
        !Array.isArray(anchor.heads) || anchor.heads.length !== counts.size) return;
    const rows: [string, number][] = [];
    for (const row of data.cells) {
      const n = counts.get(row.cell);
      if (!n || row.record_count !== String(n) || row.head_seq !== String(n - 1) ||
          row.head_digest !== heads[row.cell]?.digest ||
          row.uncommitted_tail_bytes !== "0" || typeof row.head_digest !== "string" || !/^[0-9a-f]{64}$/.test(row.head_digest) ||
          !anchor.heads.some((h: { cell: string; seq: number; digest: string }) =>
            h.cell === row.cell && h.seq === n - 1 && h.digest === row.head_digest)) return;
      rows.push([row.cell, n]);
      counts.delete(row.cell);
    }
    return rows;
  } catch {
    return;
  }
}

export type Check = "preview" | "idle" | "verify" | "replay";
export function finding(what: Check, r?: Run, flipped = 0, expected?: Night, changes: Entry[] = []) {
  // Shaped like the auditor's first answer (below), so the figure keeps its height when the ledger loads: in two lines
  // it was 99 px shorter on a phone. Its heading and its sentence break into as many lines as the first answer's at
  // every width from 320 to 1920 px: new words need the same.
  if (what === "preview")
    return `<div class="finding idle"><p class="micro">The auditor</p><p class="v-head">Read-only preview.</p><p>Editing and checks open when the custody ledger loads in this tab. Then you can flip one bit of any byte and ask the command line to check the books.</p></div>`;
  if (what === "idle" || !r)
    return `<div class="finding idle"><p class="micro">The auditor</p><p class="v-head">Go on, change one.</p><p>These are the real bytes of the custody ledger you just worked in. Press any of them to flip one bit, then ask the command line to check the books.</p></div>`;
  if (r.code && (!flipped || r.code !== 8 || !r.err.startsWith("FDCARE-REF-235 ")))
    return `<div class="finding no"><p class="micro">Exit ${r.code}</p><p class="v-head">The check failed.</p><pre>${esc(r.err || r.out)}</pre></div>`;
  if (r.code)
    return `<div class="finding no"><p class="micro">Exit ${r.code}<span>${took(r.ms)}</span></p><p class="v-head">Caught.</p><p>${flipped === 1 ? "One bit changed" : `${fmt(flipped)} bits changed`} in the whole file, and the check stops at the damaged record. It never repairs one quietly.</p><pre>${esc(r.err.trim().replace(/ \[VERIFY[^\]]*\]/, ""))}</pre></div>`;
  if (what === "replay") {
    const [, cert, output, records] = /^match\s+([0-9a-f]{64})\s+output ([0-9a-f]{64})\s+records (\d+)\s*$/.exec(r.out) ?? [];
    if (flipped || !expected || cert !== expected.cert || output !== expected.output || Number(records) !== expected.records) {
      return `<div class="finding no"><p class="v-head">Replay could not be matched to this night.</p><pre>${esc(r.out)}</pre></div>`;
    }
    return `<div class="finding yes"><p class="micro">Exit 0<span>${took(r.ms)}</span></p><p class="v-head">The same night, again.</p><p>The original ${records} scripted records matched the certificate and digest. This replay covers the night up to 6 am. Check the books to include your later moves.</p><pre class="digest">${output}</pre></div>`;
  }
  const cells = expected && !flipped && verifiedCells(r.out, expected, changes);
  if (!cells) return `<div class="finding no"><p class="v-head">The result doesn’t match this shift’s ledger.</p></div>`;
  return `<div class="finding yes"><p class="micro">Exit 0<span>${took(r.ms)}</span></p><p class="v-head">Every record checks out.</p><ul class="cells">${cells.map(([cell, n]) => `<li><b>${n}</b><span>${esc(cellName(cell))}</span></li>`).join("")}</ul><p>Records in each ledger, with their checksums, links and keys verified.</p></div>`;
}

export default function mount(root: HTMLElement) {
  const box = $(root, "[data-bytes]");
  const out = $(root, "[data-out]");
  const buttons = $$<HTMLButtonElement>(root, "[data-check]");
  const preview = embedded<Bytes>(root, "bytes");
  let bytes = preview;
  let ready = false;
  let checking = false;
  let revision = 0;
  const controls = () => {
    for (const b of buttons) b.disabled = !ready || checking || (b.dataset.check === "mend" && !bytes.flipped.length);
  };
  const show = (b: Bytes) => {
    const focus = document.activeElement instanceof HTMLElement ? document.activeElement.dataset.at : undefined;
    bytes = b;
    box.innerHTML = dump(b);
    if (focus) box.querySelector<HTMLElement>(`[data-at="${focus}"]`)?.focus({ preventScroll: true });
    ready = true;
    out.innerHTML = finding("idle");
    controls();
  };
  const unavailable = () => {
    revision++;
    ready = false;
    controls();
    box.innerHTML = dump(preview, false);
    out.innerHTML = `<div class="finding no"><p class="v-head">The practice ledger is unavailable.</p><p>These are preview bytes. <a href="#shift">Start the shift again</a> to retry.</p></div>`;
  };
  const read = async (load: () => Promise<Bytes>) => {
    const started = ++revision;
    ready = false;
    controls();
    // A read lasts a frame or a few. On a phone the answer is as tall as its words, and the one line of the read took
    // it from 228 px to 95 and back on every press of a byte, the page below jumping 132 px up and down. The read keeps
    // the answer's height.
    const held = out.firstElementChild?.getBoundingClientRect().height;
    out.innerHTML = `<div class="finding idle"><p class="v-head">Reading the custody ledger…</p></div>`;
    if (held) (out.firstElementChild as HTMLElement).style.minHeight = `${held}px`;
    try {
      const next = await load();
      if (started === revision) show(next);
    } catch {
      if (started === revision) unavailable();
    }
  };
  watchNight((n) => n ? void read(peek) : unavailable());

  box.addEventListener("click", (event) => {
    const at = (event.target as Element).closest<HTMLElement>("[data-at]")?.dataset.at;
    if (at && ready) void read(() => flip(Number(at)));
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
      if (!ready || checking) return;
      const what = b.dataset.check!;
      if (what === "mend") {
        await read(mend);
        return;
      }
      const started = revision;
      checking = true;
      controls();
      out.classList.add("busy");
      try {
        const original = await night();
        const args = what === "replay" ? ["replay", original.cert] : ["ledger", "verify", "--json"];
        const r = await fdcare(args);
        if (started !== revision) return;
        out.innerHTML = finding(what as Check, r, bytes.flipped.length, original, moves);
        reveal(out);
      } catch (error) {
        if (started === revision) out.textContent = `The command line did not load: ${error instanceof Error ? error.message : error}`;
      } finally {
        out.classList.remove("busy");
        checking = false;
        controls();
      }
    });
}
