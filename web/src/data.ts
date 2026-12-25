/** Everything the site quotes from the project, read from the checked-in registries, tests and evidence when the site is built. */
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import type { NoClaim } from "./model/evidence";
import type { Edition, Ratio } from "./model/preneed";

export const repoRoot = resolve(import.meta.dir, "../..");
const text = (path: string) => readFileSync(join(repoRoot, path), "utf8");
/** Registries are read as plain records and narrowed here. */
export type Row = Record<string, any>;
const toml = (path: string) => Bun.TOML.parse(text(path)) as Row;
/** The one array of tables a registry holds, or the one named. */
function rows(path: string, key?: string): Row[] {
  const file = toml(path);
  const list = key ? file[key] : Object.values(file).find((v) => Array.isArray(v));
  if (!Array.isArray(list) || !list.length) throw Error(`${path} has no ${key ?? "table"} rows`);
  return list as Row[];
}
export function need<T>(v: T | undefined | null, what: string): T {
  if (v === undefined || v === null) throw Error(`Missing ${what}`);
  return v;
}

/* ---------- Refusals ---------- */
export interface Refusal {
  code: number;
  name: string;
  family: string;
  hint: string;
  recovery: string;
}
const clean = (s: string) => s.replaceAll("`", "");
/** The registry shortens long names and hints with an ellipsis. The plan's refusal tables have them in full. */
const planRows = new Map<number, string[]>();
for (const [, code, rest] of text("COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md").matchAll(/^\| (\d{3}) \| (.+) \|$/gm))
  planRows.set(Number(code), [...(planRows.get(Number(code)) ?? []), ...clean(rest!).split(" | ").map((c) => c.replace(/^none \/ /, ""))]);
function whole(code: number, short: string) {
  if (!short.endsWith("…")) return short;
  const start = short.slice(0, -1).toLowerCase();
  const full = planRows.get(code)?.find((c) => !c.endsWith("…") && c.toLowerCase().startsWith(start));
  if (!full) return short;
  const plain = full.replace(/ \([^)]*(?:§|ADJ-|ADR-)[^)]*\)/, "");
  return plain[0]!.toUpperCase() + plain.slice(1);
}
export const refusals: Refusal[] = rows("registries/refusals.toml")
  .filter((r) => r.status === "active")
  .map((r) => ({ code: r.code, name: whole(r.code, clean(r.name)), family: r.family, hint: whole(r.code, clean(r.fix_hint ?? r.fix_cmd ?? "")), recovery: r.recovery }));
export const refusal = (code: number) => need(refusals.find((r) => r.code === code), `refusal ${code}`);
export const refusalCount = refusals.length;
export const refusalFamilies = new Set(refusals.map((r) => r.family)).size;

/* ---------- Reserved acts ---------- */
export interface Act {
  id: string;
  group: number;
  irreversible: boolean;
  /** Someone else observes or countersigns. */
  second: boolean;
  performer: string[];
  packet: string[];
  basis: string;
  /** The basis of the act's own Texas row, where it has one. */
  texas?: string;
  interlocks: string[];
  places: string[];
}
export const groups = ["Case and remains", "Families and rights", "Money", "Governance"] as const;
const grouping: string[][] = [
  "CaseAccepted IdentityVerified CustodyTransfer AuthorizationVerified EmbalmingAuthorization EmbalmingPerformed HazardClearance DeviceRemoved ContainerAssigned ProcessOutputRecorded EdrsFiled DispositionReleased CremainsReleased RemainsDivision RemainsReunited Disinterment".split(" "),
  "PublishPriceList PublishConsumerDoc ConsentCapture AtNeedRightSale TransferRight DesignateSaleable Reclaim SubstituteRight".split(" "),
  "PreneedContractExecution RefundApproved TrustWithdrawal TrustDistribution TrustPolicyAdopted PostingApproved CapitalApproved MaturityMatchAttested BenefitClaimSubmitted AssistanceAwarded".split(" "),
  "PolicyAdopted RegulatorResponse Override ObjectionResolved DiscrepancyClosed ResolutionVerified RestoreReconciled".split(" "),
];
const actRows = rows("registries/reserved_acts.toml");
const locks = rows("registries/interlocks.toml");
if (locks.some((l) => l.overridable !== false)) throw Error("An interlock is overridable: the page says none is.");
export const interlocks = locks.map((l) => ({
  id: l.id as string,
  code: l.refusal_code as number,
  clears: l.clears_on as string,
  blocks: (l.blocks as string[]).map((b) => b.split(":")[0]!),
}));
export const interlockCount = interlocks.length;
const plain = (s: string) => s.replaceAll("-", " ").replaceAll("_", " ");
/** Drops the section, evidence and refusal numbers that packet items carry for the implementers. */
const strip = (s: string) =>
  s
    .replace(/\s*\((?:\d{3}|[A-Z]+[\d.-]|§|row \d|discharges no clock)[^)]*\)/g, "")
    .replace(/§[\d.]+ /g, "")
    .replace(/ \[U\]$/, "")
    .trim();
export const acts: Act[] = grouping.flatMap((ids, group) =>
  ids.map((id) => {
    const mine = actRows.filter((a) => a.id === id);
    if (!mine.length) throw Error(`No reserved act ${id}`);
    const main = mine.find((a) => a.jurisdiction === "Any") ?? mine[0]!;
    const same = mine.filter((a) => a.jurisdiction === main.jurisdiction);
    return {
      id,
      group,
      irreversible: mine.some((a) => a.irreversible),
      second: mine.some((a) => (a.observer ?? []).length > 0 || (a.countersign && a.countersign !== "None")),
      performer: [...new Set((main.performer?.length ? main.performer : main.authorizer) as string[])].map(plain),
      packet: [...new Set(same.flatMap((a) => (a.packet as Row[]).map((p) => strip(p.item))))],
      basis: main.basis?.kind as string,
      texas: mine.find((a) => a.jurisdiction === "US-TX")?.basis?.kind as string | undefined,
      interlocks: interlocks.filter((l) => l.blocks.includes(id)).map((l) => l.id),
      places: [...new Set(mine.map((a) => a.jurisdiction as string).filter((j) => j !== "Any"))],
    };
  }),
);
export const actCount = acts.length;
if (new Set(actRows.map((a) => a.id)).size !== actCount) throw Error("The act groups on the page do not cover every reserved act.");
export const act = (id: string) => need(acts.find((a) => a.id === id), `act ${id}`);

/* ---------- Forged signatures: the compile_fail doctests in acts.rs ---------- */
export interface Forge {
  code: string;
  rust: string;
}
const actsRs = text("crates/fdcare-core/src/acts.rs");
export const forges: Forge[] = [...actsRs.matchAll(/^\/\/! ```compile_fail,(E\d{4})\n((?:\/\/!.*\n)*?)\/\/! ```/gm)].map((m) => ({
  code: m[1]!,
  rust: m[2]!.replace(/^\/\/! ?/gm, "").trimEnd(),
}));
if (forges.map((f) => f.code).join() !== "E0451,E0599,E0308,E0308") throw Error("The forged-act doctests in acts.rs changed: update the boundary chapter.");
/** The macro in acts.rs writes this test once for every reserved act. */
const conversion = need(/"```compile_fail,(E\d{4})\\n",\n([\s\S]+?)\s*"```\\n"/.exec(actsRs), "the per-act conversion doctest in acts.rs");
export const convert = (name: string): Forge => ({
  code: conversion[1]!,
  rust: [...conversion[2]!.matchAll(/"([^"]*)"|stringify!\(\$name\)/g)]
    .map((m) => (m[1] === undefined ? name : m[1].replaceAll("\\n", "\n")))
    .join("")
    .trimEnd(),
});

/* ---------- The data firewall ---------- */
const cells = rows("registries/lane_sink_matrix.toml", "cell");
export const lanes = [...new Set(cells.map((c) => c.class as string))];
export const sinks = [...new Set(cells.map((c) => c.sink as string))];
export interface Flow {
  lane: string;
  sink: string;
  allowed: string[];
  total: number;
  refusals: number[];
}
export const flows: Flow[] = lanes.flatMap((lane) =>
  sinks.map((sink) => {
    const mine = cells.filter((c) => c.class === lane && c.sink === sink);
    return {
      lane,
      sink,
      allowed: mine.filter((c) => c.verdict === "allowed").map((c) => `${c.encoding} ${c.path}`),
      total: mine.length,
      refusals: [...new Set(mine.filter((c) => c.verdict !== "allowed").map((c) => c.refusal as number))].sort(),
    };
  }),
);
export const flowCount = cells.length;
export const flowAllowed = cells.filter((c) => c.verdict === "allowed").length;

/* ---------- Words the system does not say ---------- */
// The packaged scanner compiles only the rows active at M0.
export const noClaims: NoClaim[] = rows("registries/no_claim_words.toml", "word")
  .filter((w) => w.status === "active" && w.milestone === "M0")
  .map((w) => ({ phrase: w.phrase, permitted: clean(w.permitted[0]) }));

/* ---------- The Texas preneed edition ---------- */
const edition = toml("registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml");
export const editionId = edition.id as string;
if (edition.verification !== "Synthetic") throw Error(`${editionId} is ${edition.verification}: the page says it is modeled on the statute.`);
const ratio = (name: string): Ratio => {
  const p = need((edition.params as Row[]).find((x) => x.name === name), `edition parameter ${name}`);
  return [BigInt(p.num), BigInt(p.den)];
};
export const preneedEdition: Edition = {
  cap: ratio("max_retention_rate"),
  perPayment: ratio("per_payment_retention_rate"),
  floor: ratio("first_year_refund_floor_rate"),
  purchaserShare: ratio("purchaser_cancel_earnings_share"),
  solicitedShare: ratio("seller_solicited_earnings_share"),
};
export const preneedKats: Record<string, bigint> = Object.fromEntries(
  (edition.kats as Row[]).map((k) => [k.kat_id as string, BigInt(k.expected_minor_units)]),
);

/* ---------- Command output ---------- */
const goldenDir = "crates/fdcare-cli/tests/goldens/envelopes";
export const golden = (name: string): Row => JSON.parse(text(`${goldenDir}/${name}.golden.json`)) as Row;
export interface Verb {
  name: string;
  cluster: string;
  active: boolean;
  milestone: string;
  summary: string;
  example: string;
}
export const verbs: Verb[] = rows("registries/verbs.toml").map((v) => ({
  name: v.name,
  cluster: v.cluster,
  active: v.status === "active",
  milestone: v.milestone,
  summary: clean(v.summary),
  example: v.examples?.[0] ?? `fdcare ${v.name}`,
}));
export const verbCount = verbs.length;
export const verbsActive = verbs.filter((v) => v.active).length;

/* ---------- Gates and the milestone ---------- */
const gateDir = join(repoRoot, "gate_records");
const outcomes = readdirSync(gateDir)
  .filter((f) => f.endsWith(".toml"))
  .map((f) => /^outcome\s*=\s*"(\w+)"/m.exec(readFileSync(join(gateDir, f), "utf8"))?.[1]);
export const gateCount = outcomes.length;
export const gatesPassed = outcomes.filter((o) => o === "Passed").length;
const m0 = toml("evidence/M0.toml");
if (m0.meta.exit_ready) throw Error("M0 is marked ready to exit: update the status chapter.");
export const m0Criteria = [...(m0.claim as Row[]).map((c) => ({ ...c, met: true })), ...(m0.open as Row[]).map((c) => ({ ...c, met: false }))].map(
  (c) => ({ id: (c as Row).id as string, text: strip(clean((c as Row).criterion)), met: c.met }),
);

/* ---------- The code ---------- */
const walk = (dir: string): string[] =>
  readdirSync(dir).flatMap((name) => {
    if (name === "target" || name.startsWith(".")) return [];
    const path = join(dir, name);
    return statSync(path).isDirectory() ? walk(path) : [path];
  });
/** Lines of Rust and tests in each crate, the largest first. */
const sizes = new Map<string, { lines: number; tests: number }>();
for (const dir of ["crates", "closures", "xtask"]) {
  if (!existsSync(join(repoRoot, dir))) continue;
  for (const f of walk(join(repoRoot, dir))) {
    if (!f.endsWith(".rs")) continue;
    const s = readFileSync(f, "utf8");
    const name = f.slice(repoRoot.length + 1).split("/")[dir === "crates" ? 1 : 0]!;
    const size = sizes.get(name) ?? { lines: 0, tests: 0 };
    size.tests += s.match(/^\s*#\[test\]/gm)?.length ?? 0;
    size.lines += s.split("\n").length - 1;
    sizes.set(name, size);
  }
}
export const crates = [...sizes].map(([name, size]) => ({ name, ...size })).sort((a, b) => b.lines - a.lines);
export const tests = crates.reduce((n, c) => n + c.tests, 0);
export const lines = crates.reduce((n, c) => n + c.lines, 0);

/* ---------- Census ---------- */
interface Counties {
  fields: string[];
  totals: { pop2025: number; deaths: number[] };
  counties: (string | number)[][];
}
export const census = JSON.parse(readFileSync(resolve(import.meta.dir, "../data/counties.json"), "utf8")) as Counties;
export const countyCount = census.counties.length;
