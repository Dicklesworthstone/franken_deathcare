import { flowAllowed, flowCount, flows, golden, lanes, refusal, refusalCount, refusalFamilies, refusals, sinks, verbCount, verbs, verbsActive } from "../data";
import { view as envelopeView, type Reply } from "../figures/envelope";
import { view as cellView, type Cell } from "../figures/firewall";
import { RECOVERY, SHOWN, TONE, view as codesView, type Item } from "../figures/refusals";
import { view as commandView, type Command } from "../figures/verbs";
import { escape } from "../layout";
import { chapterClose, chapterOpen, embed, figure, icon, section, seg, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "agents",
  number: "07",
  label: "Agents",
  title: "A command line *an agent can work from*.",
  thesis:
    "Every `fdcare` command returns one JSON envelope. It says what happened, what that rests on, whether it is fit for a decision, and which command to run next. A refusal names the way forward, or says that there isn’t one.",
  facts: [
    [`${verbsActive} of ${verbCount}`, "planned commands work today"],
    ["32 KB", "most a reply can weigh"],
    [String(refusalCount), `refusal codes in ${refusalFamilies} families`],
  ],
  sections: [
    ["envelope", "Read a reply"],
    ["refusals", `${refusalCount} ways to say no`],
    ["commands", "The command map"],
    ["firewall", "Where data may go"],
  ],
  blurb: "Typed commands, one JSON envelope per reply, and refusals that name the next step.",
  alt: "An office at night with three screens lit and two empty chairs, beside the words: A command line an agent can work from.",
};

/* ---------- Replies ---------- */
const reply = (id: string, command: string, why: string): Reply => ({ id, command, why, json: golden(id) });
export const replies: Reply[] = [
  reply("world_open", "fdcare world open real-prod-001", "The agent tries to open a real company instead of a simulated one."),
  reply("ops_capacity_show", "fdcare ops capacity show --site S-10", "The agent checks for a free cooler bay before it books a removal."),
  reply("case_show", "fdcare case show C-1-3", "The agent reads where one synthetic person is, and who holds them."),
  reply("next", "fdcare next", "An agent that has just arrived asks what to do first."),
  reply("replay", "fdcare replay", "Someone checks an earlier answer by computing it again."),
];
const names: Record<string, string> = {
  world_open: "Open a real company",
  ops_capacity_show: "Find a cooler bay",
  case_show: "Read a case",
  next: "Ask what’s next",
  replay: "Replay an answer",
};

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
export const commandItems: Command[] = verbs.map((v) => [v.name, v.active, v.milestone, v.summary, v.example]);
const SHOW = "clock explain";
const commandMap = `<div class="command-map">${Object.entries(clusters)
  .map(([id, name]) => [name, verbs.filter((v) => v.cluster === id)] as const)
  .sort((a, b) => b[1].length - a[1].length)
  .map(([name, list]) => `<div role="group" aria-label="${name}"><p>${name}<b>${list.filter((v) => v.active).length}/${list.length}</b></p><ul>${list.map((v) => `<li><button type="button" data-pick="${escape(v.name)}" aria-pressed="${v.name === SHOW}" class="${v.active ? "on" : "off"}">${escape(v.name)}</button></li>`).join("")}</ul></div>`)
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
    id: "envelope",
    title: "Read *what an agent reads*.",
    kicker: "These replies are test fixtures from the repository. A test fails if the real program’s output drifts from them.",
    body: figure({
      name: "envelope",
      todo: "Pick a request",
      kind: "registry",
      source: "crates/fdcare-cli/tests/goldens/envelopes",
      sourceLabel: "goldens/envelopes",
      body: `${embed("replies", replies)}<div class="envelope"><div class="controls"><ul class="picks row">${replies
        .map((r, i) => `<li><button type="button" data-pick="${r.id}" aria-pressed="${i === 0}">${names[r.id]}</button></li>`)
        .join("")}</ul>${seg("form", "Show the reply as", [["read", "Explained"], ["json", "JSON"]], "read")}</div><div data-out aria-live="polite">${envelopeView(replies[0]!, false)}</div></div>`,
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
    title: `${verbCount} commands, *${verbsActive} working*.`,
    kicker: "Solid commands run today. Outlined ones are registered, with their limits and refusals written down, and wait for their milestone.",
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
    kicker: `The project lists every route data could take: ${flowCount} combinations of source, destination and form. ${flowAllowed} are open. None leads to a public release.`,
    body: figure({
      name: "firewall",
      todo: "Pick a square",
      kind: "registry",
      source: "registries/lane_sink_matrix.toml",
      note: "Four ways per square: raw or derived, written or read.",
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
