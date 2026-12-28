/** Six in the morning at the practice company: who is where, what the reader can try, and what the engine says back. */
import { latestAccepted, SIX_AM, type Entry, type Night } from "../client/practice";
import { BAYS, cellName, clock, explain, happened, matchedReplay, minute, moves as options, NIGHT, people, shiftDeadlines, type Move, type Person } from "../model/shift";
import { fdcare, move, moves, onByteEdit, replayAttempts, restart, watchNight } from "./_practice";
import { $, embedded, esc, fmt, reveal, showTook, took } from "./lib";

/** What the registry calls each refusal. */
export type Codes = Record<string, string>;

const waited = (p: Person, now: number) => {
  const m = now - p.since!;
  return `${Math.floor(m / 60)} h ${String(m % 60).padStart(2, "0")} min`;
};
function standing(p: Person, now: number): [tone: string, text: string] {
  if (p.spot === "released") return ["done", "Released to the crematory"];
  if (p.identityReview) return ["no", p.mismatch ? "Tag mismatch under review" : "Identity under review"];
  if (p.mismatch) return ["no", "Wrong tag seen at the bay"];
  if (p.objection) return ["no", "A relative objects"];
  if (p.spot === "between") {
    const elapsed = now > NIGHT ? ` · <span class="elapsed">${waited(p, now)}</span> out of the cooler` : "";
    return ["sign", `One signature of two${elapsed}`];
  }
  if (p.spot === "receiving") return ["sign", `Out of the cooler ${waited(p, now)}`];
  if (p.authorized && p.checked) return ["ok", "Authorized, checked twice"];
  return ["ok", "In care"];
}
function board(all: Person[], now: number, soldTwice: boolean) {
  const card = (p: Person) => {
    const [tone, text] = standing(p, now);
    return `<div class="soul ${tone}"><b>${p.id}</b><span>${text}</span></div>`;
  };
  const bay = (n: number) => all.find((p) => p.spot === n);
  const out = all.filter((p) => p.spot === "receiving" || p.spot === "between");
  const left = all.filter((p) => p.spot === "released");
  return `<div class="board"><div class="ward cold"><p>Cooler<b>${all.filter((p) => typeof p.spot === "number").length} of ${BAYS} bays</b></p><div class="bays">${Array.from({ length: BAYS }, (_, i) => {
    const p = bay(i + 1);
    return `<div class="bay${p ? " full" : ""}"><i>${i + 1}</i>${p ? card(p) : '<span class="free">Free</span>'}</div>`;
  }).join("")}</div></div>
<div class="ward warm"><p>Receiving<b>no refrigeration</b></p><div class="queue">${out.map(card).join("") || '<span class="free">Empty</span>'}</div></div>${left.length ? `<div class="ward gone"><p>Released<b>custody handed over</b></p><div class="queue">${left.map(card).join("")}</div></div>` : ""}
<div class="assets"><div class="${soldTwice ? "no" : ""}"><span>Grave 214</span><b>Sold once</b></div><div><span>Cemetery care fund</span><b>$412,000 <small>principal</small></b></div><div><span>Prepaid funeral</span><b>$9,000 <small>in trust</small></b></div></div></div>`;
}

function clockList(rows: ReturnType<typeof shiftDeadlines>) {
  if (!rows) return "Deadlines unavailable. Check the practice ledger in the auditor.";
  if (!rows.length) return "The case board lists no running clocks.";
  return `<ul>${rows.map(({ id, label, minutes }) => {
    const m = Math.abs(minutes);
    const span = [m >= 60 && `${Math.floor(m / 60)} h`, m % 60 && `${m % 60} min`].filter(Boolean).join(" ");
    const time = minutes ? `${span} ${minutes < 0 ? "overdue" : "left"}` : "Due now";
    return `<li${minutes < 0 ? ' class="past"' : ""}><span><b>${id}</b> ${label}</span><strong>${time}</strong></li>`;
  }).join("")}</ul>`;
}

const short = (digest: string) => `${digest.slice(0, 8)}…${digest.slice(-6)}`;
const record = (e: Entry) =>
  `<dl><dt>Ledger</dt><dd>${esc(cellName(e.cell))}, ${fmt(e.bytes)} bytes</dd><dt>Digest</dt><dd><code title="${e.digest}">${short(e.digest!)}</code></dd></dl>`;

// These two buttons submit fixed observations at fixed times. Once recorded,
// open that entry instead of asking the engine to record it a second time.
// After the later placement the earlier proposal goes back to the engine
// so it can refuse the backdated move. Releases and signatures always do.
const placement = (history: Entry[]) => history.findLast((e) => e.ok && (e.id === "cool-1004" || e.id === "late-1004"));
function receipt(e: Entry, number: number) {
  const when = clock(minute(e)) + (minute(e) > NIGHT ? " the next day" : "");
  return `<div class="verdict receipt"><p class="micro">Shift history, entry ${number}</p><p class="v-head">1004 in bay 1</p><p>Recorded at ${when}. Viewing this entry leaves the ledger unchanged.</p>${record(e)}</div>`;
}

// Until the practice ledger loads, the answer's place is shaped like the engine's first answer (verdict, below), so the
// figure keeps its height when the shift starts. As a bare line of text it was 150 px shorter on a phone and 113 on a
// desktop, and a reader who reloaded below it was put back that far from where they had been. Its heading and its
// sentence break into as many lines as the first answer's at every width from 320 to 1920 px: new words need the same.
const preview = `<div class="verdict idle"><p class="micro">The engine’s answer</p><p class="v-head">The scripted preview.</p><p>Moves open when the practice ledger loads in this tab. Then the engine records each move, or refuses it with its code.</p></div>`;
export function verdict(m: Move | undefined, e: (Entry & { ms?: number }) | undefined, codes: Codes, count: number) {
  if (!m || !e)
    return `<div class="verdict idle"><p class="micro">The engine’s answer</p><p class="v-head">Your shift starts now.</p><p>Five people came in overnight. Two of these moves are safe this minute. Find out what the ledger does with the others.</p></div>`;
  const [head, says] = explain(m, e);
  return `<div class="verdict ${e.ok ? "yes" : "no"}"><p class="micro">${e.ok ? `On the record, entry ${count}` : `Refusal ${e.code}`}${e.ms === undefined ? "" : `<span>${took(e.ms)}</span>`}</p><p class="v-head">${head}</p><p>${says}</p>${
    e.ok
      ? record(e)
      : `<dl><dt>In the registry</dt><dd><code>${codes[e.code!] ?? ""}</code></dd></dl><pre>${esc(e.detail!.replace(/^FDCARE-REF-/, "REF-"))}</pre>`
  }</div>`;
}

const tone: Record<string, string> = { "CELL-CUST": "custody", "CELL-CASE": "company", "CELL-SPACE": "atlas", "CELL-CONTRACT": "boundary", "CELL-TRUST": "money" };
/** The night's record as a chain: one link for each entry, in the color of the ledger it went to. */
export const chain = (entries: Entry[]) =>
  `<ol class="chain" aria-label="Shift history, ${entries.length} accepted events">${entries
    .map((e, i) => `<li class="on-${tone[e.cell] ?? "company"}${i >= 36 ? " mine" : ""}"><button type="button" data-link="${i}" aria-label="Entry ${i + 1}, ${clock(minute(e))}: ${esc(happened[e.id] ?? options.find((m) => m.id === e.id)?.name ?? e.id)}"></button></li>`)
    .join("")}</ol>`;
export const link = (e: Entry, i: number) =>
  `<b>${clock(minute(e))}</b><span>${esc(happened[e.id] ?? options.find((m) => m.id === e.id)!.name)}</span><code>#${i + 1} ${short(e.digest!)}</code>`;

/** Refusals belong in the reader's history, never in the accepted chain. */
function attempts(done: Entry[], prior: number) {
  if (!done.length) return "";
  let number = prior;
  const rows = done.map((entry) => {
    const option = options.find((m) => m.id === entry.id);
    const result = entry.ok ? `Recorded #${++number}` : `Refused ${entry.code}`;
    const outcome = option ? explain(option, entry)[0] : "";
    return `<li><div><b>${esc(option?.name ?? entry.id)}</b><span>${esc(outcome)}</span></div><strong class="${entry.ok ? "yes" : "no"}">${result}</strong></li>`;
  });
  return `<details class="attempts"><summary>Your choices <span>${fmt(done.length)} ${done.length === 1 ? "attempt" : "attempts"} · ${number - prior} recorded · ${done.length - number + prior} refused</span></summary>
<ol>${rows.join("")}</ol>
<p>Repeat these choices on a fresh copy of the practice company. Your shift stays as it is. The certificate covers only the original night.</p>
<button type="button" class="btn sm" data-rerun>Replay my attempts</button>
<p role="status" data-comparison></p></details>`;
}

export function view(n: Pick<Night, "entries">, done: Entry[] | undefined, codes: Codes, chosen?: string, last?: Entry & { ms?: number }) {
  const entries = [...n.entries, ...(done ?? []).filter((e) => e.ok)];
  const now = minute({ at: entries.reduce(latestAccepted, SIX_AM) });
  const day = !done ? "Scripted preview" : now > NIGHT ? "Next day · Dec 3" : "Your turn to run it";
  const used = new Set(entries.map((e) => e.id));
  const about = [...new Set(options.map((m) => m.about))];
  const stored = done && placement(done);
  const index = stored ? entries.lastIndexOf(stored) : -1;
  const reading = stored && chosen === stored.id && !last;
  const selected = reading ? index : entries.length - 1;
  const answer = reading ? receipt(stored, index + 1) : verdict(options.find((m) => m.id === chosen), last, codes, entries.length);
  return `<div class="shift"><div class="shift-board"><p class="shift-at"><b>${clock(now)}</b>${day}</p>${board(people(entries), now, last?.id === "resell-grave")}
<div class="shift-clocks"><button type="button" class="btn sm" data-deadlines aria-expanded="false" aria-controls="shift-times"${done ? "" : " disabled"}>Check deadlines</button><div id="shift-times" aria-live="polite"></div></div></div>
<div class="shift-moves" role="group" aria-label="Moves">${about
    .map(
      (a) =>
        `<div><p>${/^\d{4}$/.test(a) ? `Case ${a}` : a === "214" ? "Grave 214" : "Care fund"}</p>${options
          .filter((m) => m.about === a)
          .map((m) => {
            const saved = m.id === stored?.id;
            const label = saved ? `View 1004’s entry #${index + 1}` : m.name;
            return `<button type="button" data-move="${m.id}" aria-pressed="${m.id === chosen}"${done ? "" : " disabled"}${used.has(m.id) ? ' class="spent"' : ""}${saved ? " data-receipt" : ""}>${esc(label)}</button>`;
          })
          .join("")}</div>`,
    )
    .join("")}</div>
<div class="shift-out" aria-live="polite">${done ? answer : preview}</div>
<div class="shift-chain"><p>Shift history<b>${entries.length} accepted events</b></p>${chain(entries)}<p class="link" data-link-out>${link(entries[selected]!, selected)}</p>${done ? attempts(done, n.entries.length) : ""}</div></div>`;
}

export default function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const codes = embedded<Codes>(root, "codes");
  const status = $(root, "[data-took]");
  const preview = embedded<Entry[]>(document.body, "night");
  let entries = preview;
  let ready = false;
  let chosen: string | undefined;
  let last: (Entry & { ms: number }) | undefined;
  let busy = false;
  const reset = $<HTMLButtonElement>(root, "[data-restart]");
  let company: Night | undefined;
  let open = false;
  let revision = 0;
  let clocks = "";
  const paintClocks = () => {
    const button = $(out, "[data-deadlines]");
    button.setAttribute("aria-expanded", String(open));
    button.textContent = open ? "Hide deadlines" : "Check deadlines";
    $(out, "#shift-times").innerHTML = open ? clocks : "";
  };
  // Only an explicit request loads the CLI. Once open, keep the list on
  // the same ledger as the board, including changes made in the auditor.
  const refreshClocks = async () => {
    const started = ++revision;
    if (!open || !company) {
      clocks = "";
      paintClocks();
      return;
    }
    clocks = "Reading deadlines from the case board…";
    paintClocks();
    try {
      const result = await fdcare(["case", "board", "--focus", "clocks", "--json"]);
      if (started !== revision) return;
      clocks = clockList(shiftDeadlines(result, company, moves));
    } catch {
      if (started !== revision) return;
      clocks = "The command line didn’t load. Close and reopen the deadlines to retry.";
    }
    paintClocks();
  };
  let comparison = 0;
  const clearComparison = () => {
    comparison++;
    const result = out.querySelector<HTMLElement>("[data-comparison]");
    if (result) result.textContent = "";
    const button = out.querySelector<HTMLButtonElement>("[data-rerun]");
    button?.removeAttribute("aria-disabled");
  };
  const compare = async (button: HTMLButtonElement) => {
    if (!company || busy || button.hasAttribute("aria-disabled")) return;
    const started = ++comparison;
    const result = $(out, "[data-comparison]");
    // Keep keyboard focus on the button as the status is announced.
    button.setAttribute("aria-disabled", "true");
    result.textContent = "Replaying your choices on a fresh copy…";
    try {
      const replay = await replayAttempts();
      if (started !== comparison) return;
      const match = matchedReplay(company, moves, replay);
      result.textContent = match
        ? `Every attempt matched. ${match.recorded} recorded, ${match.refused} refused. All ${fmt(match.records)} records agree, including the operation journal.`
        : "The copy didn’t match this shift’s choices and records.";
    } catch (error) {
      if (started === comparison) result.textContent = `Couldn’t replay your attempts. ${error instanceof Error ? error.message : "Try again."}`;
    } finally {
      if (started === comparison) button.removeAttribute("aria-disabled");
    }
  };
  onByteEdit(() => {
    clearComparison();
    void refreshClocks();
  });
  const draw = (receiptOnly = false) => {
    const focus = document.activeElement?.closest<HTMLElement>("[data-move]")?.dataset.move;
    // On a phone the moves swipe sideways, and a redraw shouldn't send them back to the start.
    const along = out.querySelector(".shift-moves")?.scrollLeft ?? 0;
    const review = out.querySelector<HTMLDetailsElement>(".attempts");
    out.innerHTML = view({ entries }, ready ? moves : undefined, codes, chosen, last);
    // Looking up an existing receipt changes neither the choices nor
    // the records. Keep any running comparison attached to its button.
    if (receiptOnly && review) out.querySelector(".attempts")?.replaceWith(review);
    else if (review?.open) out.querySelector(".attempts")?.setAttribute("open", "");
    paintClocks();
    $(out, ".shift-moves").scrollLeft = along;
    if (focus) root.querySelector<HTMLElement>(`[data-move="${focus}"]`)?.focus({ preventScroll: true });
  };
  watchNight((n) => {
    clearComparison();
    if (n !== company) open = false;
    clocks = "";
    company = n;
    ready = !!n;
    entries = n?.entries ?? preview;
    if (!moves.length) chosen = last = undefined;
    reset.disabled = busy;
    draw();
    void refreshClocks();
    if (n) showTook(status, n.ms);
    else {
      status.textContent = "";
      $(out, ".shift-out").textContent = "The practice ledger is unavailable. Choose Start the shift again to retry.";
    }
  });
  out.addEventListener("click", async (event) => {
    const target = event.target as Element;
    const rerun = target.closest<HTMLButtonElement>("[data-rerun]");
    if (rerun) {
      await compare(rerun);
      return;
    }
    if (target.closest("[data-deadlines]") && ready) {
      open = !open;
      await refreshClocks();
      return;
    }
    const at = target.closest<HTMLElement>("[data-link]")?.dataset.link;
    if (at) {
      const all = [...entries, ...moves.filter((e) => e.ok)];
      $(out, "[data-link-out]").innerHTML = link(all[Number(at)]!, Number(at));
      return;
    }
    const id = target.closest<HTMLElement>("[data-move]")?.dataset.move;
    if (!ready || !id || busy) return;
    if (id === placement(moves)?.id) {
      chosen = id;
      last = undefined;
      draw(true);
      reveal($(out, ".receipt"));
      return;
    }
    clearComparison();
    reset.disabled = true;
    busy = true;
    try {
      last = await move(id);
      chosen = id;
      draw();
      reveal($(out, ".verdict"));
    } catch (error) {
      $(out, ".shift-out").textContent = `The engine stopped: ${error instanceof Error ? error.message : error}`;
    } finally {
      busy = reset.disabled = false;
    }
  });
  reset.addEventListener("click", async () => {
    if (busy) return;
    clearComparison();
    busy = reset.disabled = true;
    chosen = last = undefined;
    try {
      await restart();
    } catch (error) {
      $(out, ".shift-out").textContent = `Restart failed. ${error instanceof Error ? error.message : error}`;
    } finally {
      busy = reset.disabled = false;
    }
  });
}
