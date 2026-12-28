/** The project's own command line, compiled for the browser and pointed at the reader's practice company. */
import type { Run } from "../client/wasi";
import { fdcare, night, onChange } from "./_practice";
import { $, $$, esc, fmt, onFind, took, wanted } from "./lib";
import { practiceExamples } from "./verbs";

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

// Only accept complete commands the practice reader emits. The CLI owns the
// cursor and checks it against the selection and ledger when the reader clicks.
const selection = /^(?:case show C-1-\d+|case board(?: --site S-\d+)?(?: --focus (?:clocks|custody))?|ops snapshot|ops capacity show(?: --site S-\d+)?(?: --class cooler-bay)?)$/;
const retained = /^(.+) --world sim:W-night (?:--json )?--limit (\S+) --cursor (\S+)$/;
const rowLimit = /^(?:[1-9]\d{0,2}|1000)$/;
const rowCursor = (s: string) => s.length <= 128 && /^cu1:[0-9a-f]{64}:(?:0|-?[1-9]\d*(?:us)?):(?:0|[1-9]\d*)$/.test(s);
function pageLink(command: string) {
  const [, name, limit, cursor] = retained.exec(command) ?? [];
  if (!name || !selection.test(name) || !limit || !rowLimit.test(limit) || !cursor || !rowCursor(cursor)) return;
  const verb = name.startsWith("case show ") ? "case show" : name.split(" --")[0]!;
  return { name, verb, limit: Number(limit), cursor };
}

// Readers can type options in any order. Compare every selection option
// without changing the command returned by the CLI or creating a new cursor.
function options(request: string, allowed: RegExp) {
  const words = request.trim().split(/\s+/);
  const args: string[] = [];
  const flags = new Map<string, string>();
  let first: string | undefined;
  for (let i = 0; i < words.length; i++) {
    const word = words[i]!;
    if (word === "--json") continue;
    if (word === "--") {
      const rest = words.slice(i + 1);
      if (rest.some((arg) => arg.startsWith("-"))) return;
      args.push(...rest);
      break;
    }
    if (!word.startsWith("--")) {
      args.push(word);
      continue;
    }
    const start = i;
    const at = word.indexOf("=");
    const flag = at < 0 ? word : word.slice(0, at);
    const value = at < 0 ? words[++i] : word.slice(at + 1);
    if (!value || value.startsWith("-") || flags.has(flag) || !allowed.test(flag)) return;
    flags.set(flag, value);
    if (flag === "--cursor") first = words.slice(0, start).concat(words.slice(i + 1)).join(" ");
  }
  if ((flags.get("--world") ?? "sim:W-night") !== "sim:W-night") return;
  return { args, flags, first };
}
function rowRead(request: string) {
  const query = options(request, /^--(?:world|limit|cursor|site|focus|class)$/);
  if (!query) return;
  const { args, flags } = query;
  // Only identifiers and the capacity class are case insensitive in the CLI.
  let name = args.join(" ").replace(/^case show c-/, "case show C-");
  const site = flags.get("--site");
  const focus = flags.get("--focus");
  const capacity = flags.get("--class");
  if (site) name += " --site " + site.toUpperCase();
  if (focus) name += " --focus " + focus;
  if (capacity) name += " --class " + capacity.toLowerCase();
  const limit = flags.get("--limit") ?? "50";
  const current = flags.get("--cursor") ?? null;
  if (!selection.test(name) || !rowLimit.test(limit) || (current && !rowCursor(current))) return;
  return { name, limit: Number(limit), current, first: query.first };
}
type RowRead = ReturnType<typeof rowRead>;
function continuation(read: NonNullable<RowRead>, command: string, count: number) {
  const page = pageLink(command);
  if (!page || !command.includes(" --json ") || count < 1 || count > read.limit) return;
  if (read.name !== page.name || read.limit !== page.limit) return;
  // Each offset gets a new digest. Only the CLI can check that digest, but
  // the button must advance by the rows just shown at the same observation.
  const [, , at, start = "0"] = read.current?.split(":") ?? [];
  const [, , nextAt, end] = page.cursor.split(":");
  if (at && at !== nextAt) return;
  if (!Number.isSafeInteger(Number(end)) || Number(end) !== Number(start) + count) return;
  return page;
}

function textRowPage(read: RowRead, out: string) {
  if (!read || out.match(/^more rows:/gm)?.length !== 1) return;
  const next = /^more rows: fdcare (.+)$/m.exec(out)?.[1];
  if (!next) return;
  // Snapshot countersignature warnings start with a case id too. Only
  // the case status and capacity lines belong to the ordinary page.
  const row = read.name === "ops snapshot" ? /^(?:C-1-\d+  \S+  site S-\d+$|S-\d+  cooler-bay  refrigerated )/gm
    : read.name.startsWith("case show ") ? /^  U-\d+  /gm
    : read.name.startsWith("case board") ? /^C-1-\d+  S-\d+  /gm
    : /^S-\d+  cooler-bay  rated /gm;
  return continuation(read, next, out.match(row)?.length ?? 0) ? next : undefined;
}

// Discovery reads belong to the practice world, without a custody tenant.
// A byte limit can stop a page early. Check the actual row count and keep
// the CLI's cursor, including the repository and registry pin on ask lists.
const askCursor = /^(asks1:[0-9a-f]{64}:)(0|[1-9]\d*)$/;
function directory(request: string) {
  const query = options(request, /^--(?:world|limit|cursor|repo)$/);
  if (!query) return;
  const topic = query.args.join(" ");
  const repo = query.flags.get("--repo");
  const docs = !repo && topic === "robot-docs refusals";
  if (!docs && topic !== (repo ? "ask list" : "capabilities")) return;
  if (repo && repo !== "frankensim" && repo !== "franken_accounting") return;
  const verb = docs ? "robot-docs" : topic;
  // The JSON refusal catalogue defaults to 30 and caps the requested size at 45.
  const raw = query.flags.get("--limit") ?? (docs ? "30" : "50");
  const requested = Number(raw);
  if (!/^\+?\d+$/.test(raw) || !Number.isSafeInteger(requested) || requested < 1 || (!docs && requested > 1000)) return;
  const limit = docs ? Math.min(requested, 45) : requested;
  const cursor = query.flags.get("--cursor");
  const pin = cursor && repo ? askCursor.exec(cursor) : null;
  if (cursor && (repo ? !pin : !/^\+?\d+$/.test(cursor))) return;
  const start = Number(pin?.[2] ?? cursor ?? 0);
  const current = cursor ? (repo ? cursor : String(start)) : null;
  const name = repo ? topic + " --repo " + repo : topic;
  function next(token: unknown, count: number, total?: string) {
    if (typeof token !== "string" || count < 1 || count > limit) return;
    const after = repo ? askCursor.exec(token) : null;
    if (repo ? !after || (pin && after[1] !== pin[1]) : !/^[1-9]\d*$/.test(token)) return;
    const end = Number(after?.[2] ?? token);
    if (!Number.isSafeInteger(end) || end !== start + count) return;
    if ((repo || docs) && (typeof total !== "string" || !/^[1-9]\d*$/.test(total) || Number(total) <= end)) return;
    const flags = repo ? " --limit " + limit + " --cursor " + token : " --cursor " + token + " --limit " + limit;
    return name + flags + " --world sim:W-night";
  }
  const prefix = repo === "frankensim" ? "UA-FSIM-" : "UA-FA-";
  return { name, verb, repo, docs, prefix, limit, current, next };
}

type Directory = NonNullable<ReturnType<typeof directory>>;
function textDirectoryPage(read: Directory, out: string) {
  if (read.docs) return; // The plain refusal catalogue is already complete.
  const lines = out.trimEnd().split("\n");
  const hints = lines.filter((line) => line.startsWith("Continue with --cursor"));
  if (hints.length !== 1) return;
  const hint = hints[0]!;
  if (read.repo) {
    const header = /^([1-9]\d*) upstream requests for (\S+)$/.exec(lines[0]!);
    if (!header || header[2] !== read.repo || lines.at(-2) !== hint) return;
    const rows = lines.filter((line) => line.startsWith("UA-"));
    if (rows.some((line) => !line.startsWith(read.prefix) || !/^UA-\S+  \S+  needed by /.test(line))) return;
    return read.next(/^Continue with --cursor (\S+)$/.exec(hint)?.[1], rows.length, header[1]);
  }
  if (!/^fdcare \S+ · \S+ · sim:W-night · allowlist /.test(lines[0]!) || lines.at(-1) !== hint) return;
  const more = /^Continue with --cursor (\d+) --limit (\d+)\.$/.exec(hint);
  if (!more || more[2] !== String(read.limit)) return;
  return read.next(more[1], lines.filter((line) => line.startsWith("  ")).length);
}

// Count both accepted flag spellings when looking for competing actions.
// Only the exact command emitted by the CLI can become a button.
const cursorFlag = (arg: string) => arg === "--cursor" || arg.startsWith("--cursor=");

// A snapshot may also point at a case or have a protected continuation.
// Only the ordinary row cursor of this reply can advance the current read.
function jsonPage(rows: RowRead, out: string, read: Directory | undefined) {
  let frame;
  try {
    frame = JSON.parse(out);
  } catch {
    return;
  }
  const world = frame?.world;
  const page = frame?.page;
  if (world?.kind !== "sim" || world.instance !== "W-night"
    || frame.status !== "ok" || frame.exit !== 0 || frame.refusal !== null
    || page?.truncated !== true || !Array.isArray(frame.next_actions)) return;
  if (world.tenant === null) {
    if (!read || read.verb !== frame.verb || read.limit !== page.limit
      || (read.current ?? (read.docs ? "0" : null)) !== page.cursor) return;
    const heads = frame.anchor?.heads;
    const digest = read.docs ? frame.data?.robot_docs?.refusals_digest
      : read.repo ? frame.data?.ask?.registry_digest : frame.data?.capabilities?.versions?.verbs_digest;
    if (!Array.isArray(heads) || heads.length !== 1 || heads[0]?.cell !== "CELL-REG"
      || typeof digest !== "string" || !/^[0-9a-f]{64}$/.test(digest) || heads[0].digest !== digest) return;
    let next: string | undefined;
    if (read.docs) {
      const doc = frame.data?.robot_docs;
      if (doc?.topic !== "refusals" || doc.schema !== "fdcare.robot_docs.refusals/1"
        || doc.page_offset !== page.cursor
        || !Array.isArray(doc.items) || doc.page_count !== String(doc.items.length)
        || !Array.isArray(doc.tombstones) || doc.tombstoned_count !== String(doc.tombstones.length)
        || frame.next_actions.length !== 1) return;
      // Only active rows advance the cursor. Retired codes repeat on every page.
      let previous = 0;
      for (const row of doc.items) {
        if (typeof row?.code !== "string" || !/^\d{3}$/.test(row.code)
          || row.id !== "FDCARE-REF-" + row.code || Number(row.code) <= previous) return;
        previous = Number(row.code);
      }
      next = read.next(page.next_cursor, doc.items.length, doc.active_count);
    } else if (read.repo) {
      const ask = frame.data?.ask;
      if (ask?.repo !== read.repo || !Array.isArray(ask.asks)
        || !ask.asks.every((row: { id?: unknown } | null) => typeof row?.id === "string" && row.id.startsWith(read.prefix))) return;
      next = read.next(page.next_cursor, ask.asks.length, ask.matching);
    } else {
      const caps = frame.data?.capabilities;
      if (caps?.world !== "sim:W-night" || !Array.isArray(caps.verbs) || !Array.isArray(caps.refusals)) return;
      next = read.next(page.next_cursor, caps.verbs.length + caps.refusals.length);
    }
    if (!next) return;
    const expected = next + " --json";
    let found = false;
    for (const action of frame.next_actions) {
      const cmd = action?.command;
      if (cmd?.verb !== read.verb) continue;
      if (!Array.isArray(cmd.argv) || !cmd.argv.every((a: unknown) => typeof a === "string" && /^\S+$/.test(a))) return;
      if (!cmd.argv.some(cursorFlag)) continue;
      if (found || cmd.program !== undefined || action.requires !== "none"
        || cmd.verb + " " + cmd.argv.join(" ") !== expected) return;
      found = true;
    }
    return found ? expected : undefined;
  }
  if (world.tenant !== "operator-night" || !rows || rows.current !== page.cursor || rows.limit !== page.limit) return;
  const { snapshot, board, custody, capacity } = frame.data ?? {};
  const lists = frame.verb === "ops snapshot" ? [snapshot?.cases, snapshot?.sites]
    : frame.verb === "case board" ? [board?.cases]
    : frame.verb === "case show" ? [custody?.units] : [capacity?.sites];
  if (!lists.every(Array.isArray)) return;
  const count = lists.reduce((total, list) => total + list.length, 0);
  let found: string | undefined;
  for (const action of frame.next_actions) {
    const cmd = action?.command;
    if (typeof cmd?.verb !== "string" || cmd.verb !== frame.verb) continue;
    if (!Array.isArray(cmd.argv) || !cmd.argv.every((a: unknown) => typeof a === "string" && /^\S+$/.test(a))) return;
    if (cmd.argv.includes("--protected-after") && !cmd.argv.some(cursorFlag)) continue;
    if (cmd.program !== undefined || action.requires !== "unchanged world, tenant, register heads and deadline state") return;
    const command = cmd.verb + " " + cmd.argv.join(" ");
    const next = continuation(rows, command, count);
    if (found || !next || next.verb !== frame.verb || next.cursor !== page.next_cursor) return;
    found = command;
  }
  return found;
}

const button = (command: string, label: string, kind: "inline" | "action" = "inline") =>
  `<button type="button"${kind === "action" ? ' class="term-action"' : ""} data-run="${esc(command)}">${esc(label)}</button>`;
const pageButton = (command: string, label = "Next page") => button(command, label, "action");
const diagnostic = /^(?:why \d{3}|ledger (?:verify|head)(?: --cell CELL-[A-Z0-9]+(?:-[A-Z0-9]+)*)?|next|triage(?: --focus custody)?)$/;
const utf8 = new TextEncoder();
function linked(s: string, more?: string) {
  let chooseCell = false;
  const text = s.trimEnd().split(/(^more rows: fdcare [^\n]*|\bfdcare (?:case show|why|ledger verify|ledger head|next|triage)\b[^\n`]*?)(?=  \(tier \d+:|\n|`|$)/gm).map((part, i) => {
    if (i % 2) {
      if (part.startsWith("more rows: fdcare ")) {
        const next = part.slice("more rows: fdcare ".length);
        return next === more ? pageButton(next.replace(" --json", "")) : esc(part);
      }
      const command = part.slice("fdcare ".length).trimEnd();
      const page = pageLink(command);
      if (page) return button(command.replace(" --json", ""), `fdcare ${page.name}`);
      if (/^case show C-1-\d+$/.test(command) || diagnostic.test(command)) return button(command, part);
      // The refusal catalog prints a template. C is not an id on this ledger.
      if (command === "ledger verify --cell C") chooseCell = true;
      return esc(part);
    }
    return esc(part)
      .replace(/\b([0-9a-f]{12})[0-9a-f]{46}([0-9a-f]{6})\b/g, "$1…$2")
      .replace(/\b(FDCARE-REF-)(\d{3})\b/g, '<button type="button" data-run="why $2">$1$2</button>')
      .replace(/\brefuses (\d{3})\b/g, 'refuses <button type="button" data-run="why $1">$1</button>');
  }).join("");
  if (!chooseCell) return text;
  return [
    text, "", "C stands for a ledger cell. Choose one to check in this shift.",
    button("ledger verify --cell CELL-CUST", "Check custody (CELL-CUST)", "action"),
    button("ledger verify --cell CELL-CASE", "Check cases (CELL-CASE)", "action"),
  ].join("\n");
}

export interface Shown {
  command: string;
  /** A reply printed while the site was built has no time to show. */
  run?: Omit<Run, "ms"> & { ms?: number };
}
export function entry({ command, run }: Shown) {
  const rows = rowRead(command);
  const read = directory(command);
  const name = rows?.current ? rows.name : read?.current ? read.name : undefined;
  const label = name ? `${name} (linked page)` : command;
  const shown = esc(label).replace(/(^|\s)(--[a-z][a-z0-9-]*)(?=[=\s]|$)/g, '$1<span class="term-flag">$2</span>');
  const line = `<p class="term-line"><span aria-hidden="true">$ </span>fdcare ${shown}</p>`;
  if (!run) return `<div class="ran">${line}<p class="term-wait">Running</p></div>`;
  const json = command.split(/\s+/).includes("--json");
  let body: string;
  if (run.code === 134) {
    body = "<pre>This command needs an operating system underneath it.</pre>";
  } else if (json) {
    const next = run.code === 0 && jsonPage(rows, run.out, read);
    body = (next ? pageButton(next) : "") + `<pre>${esc(run.out)}</pre>`;
    if (run.err) body += `<pre>${linked(run.err)}</pre>`;
  } else {
    const next = run.code === 0 && read && textDirectoryPage(read, run.out);
    const out = next ? run.out.replace(/^Continue with --cursor .+\n?/m, "") : run.out;
    const more = run.code === 0 ? textRowPage(rows, out) : undefined;
    body = (next ? pageButton(next) : "") + `<pre>${linked(out + run.err, more)}</pre>`;
  }
  if (rows?.first && rows.current && run.code === 2 && run.err.includes("invalid or stale custody cursor")) {
    body += rows.name.startsWith("case show ") && rows.current.endsWith(":0") && !json
      ? pageButton(rows.name, "Read the current case")
      : pageButton(rows.first, "Read the first page again");
  }
  const bytes = utf8.encode(run.out).byteLength + utf8.encode(run.err).byteLength;
  return `<div class="ran">${line}${body}<p class="term-meta"><b class="${run.code ? "warn" : ""}">exit ${run.code}</b>${run.ms === undefined ? "" : took(run.ms)}<span>${fmt(bytes)} bytes</span></p></div>`;
}

export default function mount(root: HTMLElement) {
  const screen = $(root, "[data-screen]");
  const form = $<HTMLFormElement>(root, "form");
  const input = $<HTMLInputElement>(form, "input");
  const submit = $<HTMLButtonElement>(form, "button");
  const notice = $(root, "[data-draft-notice]");
  const buttons = $$<HTMLButtonElement>(root, ".term-starts [data-run]");
  const past: string[] = [];
  let at = 0;
  let draft = "";
  async function run(line: string) {
    const command = line.trim().replace(/^fdcare\s+/, "");
    if (!command || submit.disabled) return;
    submit.disabled = true;
    notice.hidden = true;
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
      const message = document.createElement("pre");
      message.textContent = error instanceof Error ? error.message : String(error);
      $(spot, ".term-wait").replaceWith(message);
    } finally {
      submit.disabled = false;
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
  input.addEventListener("input", () => {
    notice.hidden = true;
    at = past.length;
  });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
    event.preventDefault();
    notice.hidden = true;
    if (at === past.length) draft = input.value;
    at = Math.min(past.length, Math.max(0, at + (event.key === "ArrowUp" ? -1 : 1)));
    input.value = past[at] ?? draft;
  });
  input.disabled = submit.disabled = false;
  onFind("terminal", (name) => {
    wanted.delete("terminal");
    const sample = practiceExamples.get(name);
    if (!sample) return;
    // Opening a directory example must never submit or replace a draft.
    notice.hidden = !input.value || input.value === sample;
    if (!input.value) {
      at = past.length;
      input.value = sample;
      input.setSelectionRange(0, 0);
    }
    input.focus({ preventScroll: true });
  });
  // A move on the shift board changes what these commands see.
  onChange(() => root.classList.add("moved"));
}
