import { flowAllowed, flowCount, flows, golden, lanes, refusal, refusalCount, refusals, sinks, verbCount, verbsActive } from "../data";
import { view as envelopeView, type Reply } from "../figures/envelope";
import { view as cellView, type Cell } from "../figures/firewall";
import { RECOVERY, SHOWN, view as codesView, type Item } from "../figures/refusals";
import { escape } from "../layout";
import { chapterClose, chapterOpen, embed, figure, section, seg, type Chapter } from "../parts";

export const chapter: Chapter = {
  id: "agents",
  number: "7",
  label: "Agents",
  title: "A command line *an agent can work from*.",
  thesis: `Every \`fdcare\` command returns one JSON envelope of at most 32 KB. It says what happened, what that rests on, whether it is fit for a decision, and which command to run next. ${verbsActive} of ${verbCount} planned commands work today.`,
  sections: [
    ["envelope", "One reply, start to finish"],
    ["refusals", `${refusalCount} ways to say no`],
    ["firewall", "Where data may go"],
  ],
  blurb: "Typed commands, one JSON envelope per reply, and refusals that name the next step.",
  card: { figure: "envelope", headline: "A command line *an agent can work from*.", line: "Real output from the project’s test suite: what happened, what it rests on, and what to run next." },
};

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

/** Codes a visitor is most likely to care about lead the list; the rest follow in order. */
const lead = [340, 126, 462, 127, 255, 325, 128, 494];
export const refusalItems: Item[] = [...lead.map(refusal), ...refusals.filter((r) => !lead.includes(r.code))].map((r) => [r.code, r.name, r.family, r.hint, r.recovery]);
const recoveries = [...new Set(refusals.map((r) => r.recovery))];
for (const r of recoveries) if (!RECOVERY[r]) throw Error(`No words for the recovery ${r}`);

export const render = (refusalsUrl: string) =>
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
    kicker: "An agent that only hears “permission denied” will guess. These codes say what was wrong and how to recover: change the request, bring evidence, ask a person, or stop.",
    body: figure({
      name: "refusals",
      todo: "Search the codes",
      kind: "registry",
      source: "registries/refusals.toml",
      body: `<div class="controls"><label class="search"><span class="sr">Search refusals</span><input type="search" placeholder="custody, price, 340…" autocomplete="off" spellcheck="false"></label><label class="select"><span class="sr">How to recover</span><select><option value="">Any recovery</option>${recoveries.map((r) => `<option value="${r}">${RECOVERY[r]}</option>`).join("")}</select></label></div><div data-out aria-live="polite">${codesView(refusalItems.slice(0, SHOWN), refusalItems.length)}</div><button type="button" class="btn sm" data-more>Show more</button>`,
    }).replace('data-fig="refusals"', `data-fig="refusals" data-src="${refusalsUrl}"`),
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
