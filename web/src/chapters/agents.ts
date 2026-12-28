import { flowAllowed, flowCount, flows, lanes, refusal, refusalCount, refusalFamilies, refusals, sinks, verbs, verbsActive } from "../data";
import { view as cellView, type Cell } from "../figures/firewall";
import { RECOVERY, SHOWN, TONE, view as codesView, type Item } from "../figures/refusals";
import { entry, starts } from "../figures/terminal";
import { view as commandView, type Command } from "../figures/verbs";
import { company } from "../kernel";
import { escape } from "../layout";
import { chapterClose, chapterOpen, figure, embed, icon, section, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "agents",
  number: "08",
  label: "Agents",
  title: "Try the *Sim terminal*.",
  thesis:
    "You choose each command. Run `fdcare next` to see a ranked list from the practice ledger. This WebAssembly build runs inside your tab. Autonomous policies, independent operating-system isolation and native deployment are outside this exercise.",
  facts: [
    [String(verbsActive), "active registry entries"],
    [String(refusalCount), `refusal codes in ${refusalFamilies} families`],
    ["32 KB", "most a reply can weigh"],
    [String(flowCount), "data routes checked, one by one"],
  ],
  sections: [
    ["terminal", "Run it yourself"],
    ["refusals", `${refusalCount} ways to say no`],
    ["commands", "The command map"],
    ["firewall", "Where data may go"],
  ],
  blurb: "Use the WebAssembly command line with a local Sim ledger. You run the commands yourself. Browse the registry separately.",
  alt: "Lit office windows and the first three suggestions from fdcare next on the scripted Sim night.",
};

/* ---------- The terminal's first screen ---------- */
const FIRST_COMMAND = starts[0]![0];
const { ms: _, ...firstRun } = company().fdcare(FIRST_COMMAND.split(" "));

/* ---------- Refusals ---------- */
/** Codes a visitor is most likely to care about lead the list; the rest follow in order. */
const lead = [340, 126, 462, 127, 255, 325, 128, 494];
export const refusalItems: Item[] = [...lead.map(refusal), ...refusals.filter((r) => !lead.includes(r.code))].map((r) => [r.code, r.name, r.family, r.hint, r.recovery]);
for (const r of new Set(refusals.map((x) => x.recovery))) if (!RECOVERY[r]) throw Error(`No words for the recovery ${r}`);
const byTone = [...new Set(Object.values(TONE))].map((tone) => {
  const kinds = Object.keys(TONE).filter((r) => TONE[r] === tone);
  return { tone, n: refusals.filter((r) => kinds.includes(r.recovery)).length, name: kinds.length > 1 ? "Something else" : RECOVERY[kinds[0]!]! };
});

/* ---------- Commands ---------- */
const clusters: Record<string, string> = {
  surface: "Finding the way",
  world: "Worlds",
  scope: "Scope",
  ops: "Operations",
  custody: "Custody",
  auth: "Acts and effects",
  law: "Rules and clocks",
  claim: "Claims and units",
  ledger: "Ledger and replay",
  data: "Data",
  demand: "Demand",
  forecast: "Forecasts",
  atlas: "Atlas",
  comms: "Families and prices",
  finance: "Preneed and trust",
  cemetery: "Cemetery",
  gym: "Scoring",
  substrate: "Build stack",
  fa: "Accounting",
};
for (const v of verbs) if (!clusters[v.cluster]) throw Error(`No words for the cluster ${v.cluster}`);
const live = verbs.filter((v) => v.active);
export const commandItems: Command[] = live.map((v) => [v.name, v.summary, v.example]);
const SHOW = "clock explain";
const commandMap = `<div class="command-map">${Object.entries(clusters)
  .map(([id, name]) => [name, live.filter((v) => v.cluster === id)] as const)
  .filter(([, list]) => list.length)
  .sort((a, b) => b[1].length - a[1].length)
  .map(([name, list]) => `<div role="group" aria-label="${name}"><p>${name}<b>${list.length}</b></p><ul>${list.map((v) => `<li><button type="button" data-pick="${escape(v.name)}" aria-pressed="${v.name === SHOW}" class="on">${escape(v.name)}</button></li>`).join("")}</ul></div>`)
  .join("")}</div>`;

/* ---------- The data firewall ---------- */
const laneNames: Record<string, string> = {
  "L-CORE": "Open government data",
  "L-ODBL": "OpenStreetMap data",
  "L-SUP": "CDC small-area cells",
  "L-INT": "Internal research files",
  "L-BAN": "Excluded sources",
  PII: "Personal information",
  RiderBound: "License-restricted files",
};
const sinkNames: Record<string, string> = {
  fixture: "Test files",
  fa_outbox: "Accounting",
  mcp_payload: "Tool replies",
  log: "Logs",
  error_text: "Error messages",
  agent_context: "Agent’s context",
  public_release: "Public release",
  upstream_patch: "Upstream patches",
};
for (const k of [...lanes.filter((l) => !laneNames[l]), ...sinks.filter((s) => !sinkNames[s])]) throw Error(`No words for ${k}`);
const cells: Cell[] = flows.map((f) => ({
  lane: laneNames[f.lane]!,
  sink: sinkNames[f.sink]!,
  allowed: f.allowed.map((a) => a.replace("ingest", "write")),
  total: f.total,
  refusals: f.refusals.map((c) => [c, refusal(c).name]),
}));
const FIRST = flows.findIndex((f) => f.lane === "PII" && f.sink === "agent_context");

export const render = (urls: { refusals: string; verbs: string }) =>
  chapterOpen(chapter) +
  section({
    id: "terminal",
    title: "Ask the *practice company*.",
    kicker: "Check free bays, simulate the release of 1001 on the shift board, then check again. This terminal shares the shift and audit disk. Restarting the shift clears changes, while earlier replies remain in the scrollback. Reload to clear the tab.",
    body: figure({
      name: "terminal",
      todo: "Run a command",
      kind: "rust",
      source: "crates/fdcare-cli/src/lib.rs",
      className: "bare",
      body: `<div class="terminal"><div class="term-starts" role="group" aria-label="Commands for this Sim ledger">${starts
        .map(([command, does], i) => `<button type="button" data-run="${escape(command)}" aria-pressed="${i === 0}"><b>${does}</b><code>${escape(command.replace(" $CERT", ""))}</code></button>`)
        .join("")}</div><div class="term-window"><p class="term-bar" aria-hidden="true"><i></i><i></i><i></i><span>fdcare, in this tab</span></p><div class="term-screen" data-screen tabindex="0" role="log" aria-label="Sim terminal history, including past states">${entry({ command: FIRST_COMMAND, run: firstRun })}</div><div><p class="term-bar" data-draft-notice role="status" hidden><span>Your draft is still here. Clear it to open another example.</span></p><form class="term-form"><label><span aria-hidden="true">$ fdcare</span><span class="sr">A command for fdcare</span><input type="text" disabled autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="why 126"></label><button type="submit" class="btn go sm" disabled>Run</button></form></div></div></div>`,
    }),
  }) +
  section({
    id: "refusals",
    title: `${refusalCount} refusals, *each with a next step*.`,
    kicker: "An agent that only hears “permission denied” will guess. Each square is a code, colored by how to recover from it.",
    body: figure({
      name: "refusals",
      todo: "Press a color or a square, or search",
      kind: "registry",
      source: "registries/refusals.toml",
      data: ` data-src="${urls.refusals}"`,
      body: `<div class="refusals"><div><div class="mosaic" aria-hidden="true">${[...refusals]
        .sort((a, b) => a.code - b.code)
        .map((r) => `<i class="${TONE[r.recovery]}" data-code="${r.code}" title="${r.code} ${escape(r.name)}"></i>`)
        .join("")}</div><div class="tones" role="group" aria-label="How to recover">${byTone.map((t) => `<button type="button" class="${t.tone}" data-recovery="${t.tone}" aria-pressed="false"><i></i>${t.name}<b>${t.n}</b></button>`).join("")}</div></div><div><label class="search">${icon("search")}<span class="sr">Search refusals</span><input type="search" placeholder="custody, price, 340…" autocomplete="off" spellcheck="false"></label><div data-out aria-live="polite">${codesView(refusalItems.slice(0, SHOWN), refusalItems.length)}</div><button type="button" class="btn sm" data-more>Show more</button></div></div>`,
    }),
  }) +
  section({
    id: "commands",
    title: `${verbsActive} commands *in the registry*.`,
    kicker: "Pick an entry to see how it works. For practice reads, open the example in the terminal, edit it if you like, then choose Run. Other entries may need a different build or world.",
    body: figure({
      name: "verbs",
      todo: "Pick a command",
      kind: "registry",
      source: "registries/verbs.toml",
      data: ` data-src="${urls.verbs}"`,
      body: `<div class="command-out" data-out aria-live="polite">${commandView(commandItems.find(([name]) => name === SHOW)!)}</div>${commandMap}`,
    }),
  }) +
  section({
    id: "firewall",
    title: "Personal data has *no open route*.",
    kicker: `The policy table covers ${flowCount} combinations of source, destination and form. It admits ${flowAllowed}. None admits personal data or public release. This view reads rules without moving data or testing host isolation.`,
    body: figure({
      name: "firewall",
      todo: "Pick a square",
      kind: "registry",
      source: "registries/lane_sink_matrix.toml",
      body: `${embed("cells", cells)}<div class="firewall"><div class="matrix-wrap"><table class="matrix" data-width="${sinks.length}"><thead><tr><td></td>${sinks.map((s) => `<th scope="col"><span>${sinkNames[s]}</span></th>`).join("")}</tr></thead><tbody>${lanes
        .map(
          (l, r) =>
            `<tr><th scope="row">${laneNames[l]}</th>${sinks
              .map((_, c) => {
                const i = r * sinks.length + c;
                const f = flows[i]!;
                return `<td><button type="button" data-cell="${i}" aria-pressed="${i === FIRST}" tabindex="${i === FIRST ? 0 : -1}" class="${f.allowed.length ? "open" : "shut"}" style="--open:${f.allowed.length / f.total}" aria-label="${escape(`${laneNames[l]} to ${sinkNames[f.sink]}: ${f.allowed.length ? `${f.allowed.length} of ${f.total} ways open` : "refused"}`)}"><i></i></button></td>`;
              })
              .join("")}</tr>`,
        )
        .join("")}</tbody></table></div><div class="firewall-out" data-out aria-live="polite">${cellView(cells[FIRST]!)}</div></div>`,
    }),
  }) +
  chapterClose;
if (flows.some((f) => (f.lane === "PII" || f.sink === "public_release") && f.allowed.length)) throw Error("The firewall copy no longer matches the registry");
