/**
 * Words and staging for the practice company's night. The events themselves, their digests and every
 * refusal come from the engine (web/wasm/fdcare/src/company.rs).
 */
import { latestAccepted, shiftCut, SIX_AM, verifiedCells, type Entry, type Night, type ShiftReplay } from "../client/practice";
import type { Run } from "../client/wasi";

/** Six in the evening, Central time, 1 December 2026. */
export const SIX_PM = 1_796_169_600;
/** Minutes from six to six. */
export const NIGHT = 720;
export const minute = (e: { at: number }) => (e.at - SIX_PM) / 60;
export const clock = (minutes: number) => {
  const m = Math.floor(18 * 60 + minutes) % 1440;
  const h = Math.floor(m / 60);
  return `${h % 12 || 12}:${String(m % 60).padStart(2, "0")} ${h < 12 ? "am" : "pm"}`;
};

/** The ledgers, by the names the engine gives them. The last one records every operation. */
export const cells: Record<string, string> = { cust: "Custody", case: "Cases", space: "Cemetery", contract: "Contracts", trust: "Trusts", opj: "Journal" };
export const cellName = (id: string) => cells[id.replace("CELL-", "").toLowerCase()] ?? id;

export const happened: Record<string, string> = {
  cooler: "The care center registers its cooler: 3 bays",
  contract: "A couple signs a prepaid funeral for $10,000",
  payment: "They pay in full",
  trust: "Their trust account opens",
  deposit: "$9,000 goes into trust, as the rule file says",
  "care-fund": "The cemetery’s care fund opens",
  "care-principal": "$412,000 of principal goes on record",
  "care-income": "$18,600 of income goes on record",
  grave: "Grave 214 is surveyed",
  "grave-saleable": "The superintendent marks it for sale",
  "grave-sold": "Grave 214 is sold",
  "call-1001": "First call: case 1001, from the hospital",
  "intake-1001": "1001 arrives and gets a tag",
  "give-1001": "The driver signs 1001 over",
  "receive-1001": "The attendant signs. 1001 is in bay 1",
  "call-1002": "First call: case 1002, from the hospice",
  "intake-1002": "1002 arrives and gets a tag",
  "give-1002": "The driver signs 1002 over",
  "receive-1002": "The attendant signs. 1002 is in bay 2",
  "authorize-1001": "1001’s family signs the authorization",
  "check-1002": "Second identity check on 1002 passes",
  "objection-1002": "A relative of 1002 files an objection",
  "call-1003": "First call: case 1003, from a nursing home",
  "intake-1003": "1003 arrives and gets a tag",
  "give-1003": "The driver signs 1003 over",
  "receive-1003": "The attendant signs. 1003 is in bay 3",
  "call-1004": "First call: case 1004, from a family’s home",
  "intake-1004": "1004 arrives and gets a tag",
  "give-1004": "The driver signs 1004 over",
  "receive-1004": "The cooler is full. 1004 waits in receiving",
  "scan-1003": "Bay 3 reads the wrong tag. Release is on hold.",
  "mismatch-1003": "An identity review opens for 1003",
  "call-1005": "First call: case 1005, from the medical examiner",
  "check-1001": "Second identity check on 1001 passes",
  "intake-1005": "1005 arrives and gets a tag",
  "give-1005": "The driver signs 1005 over. Nobody signs to receive",
  "late-1004": "1004 is still in bay 1 the next morning",
};

export interface Move {
  id: string;
  /** The person or thing it touches. */
  about: string;
  name: string;
  /** The engine's answer at six in the morning, in a few words. */
  head: string;
  /** What went on the record, or why the engine said no. */
  says: string;
}
export const moves: Move[] = [
  { id: "release-1001", about: "1001", name: "Simulate release of 1001", head: "1001 leaves in Sim.", says: "The scripted human release matches the authorization, identity checks, tag and destination. The practice ledger records it and bay 1 is free." },
  { id: "swap-1001", about: "1001", name: "Release 1001 under 1002’s tag", head: "That tag is 1002’s.", says: "The tag presented at the door isn’t the one 1001 was given at intake. This is the mistake that sends a family somebody else’s ashes." },
  { id: "misdirect-1001", about: "1001", name: "Send 1001 to a different crematory", head: "Wrong crematory.", says: "The destination was fixed when 1001 arrived. Changing it takes a new record signed by a person." },
  { id: "release-1002", about: "1002", name: "Release 1002 despite the objection", head: "The objection holds.", says: "A relative objected at 11:05 pm. While that is open, no signature in the company can release 1002." },
  { id: "release-1003", about: "1003", name: "Release 1003 and sort out the tag later", head: "Sort out the tag first.", says: "The tag in bay 3 didn’t match 1003. A person must resolve the identity report, then verify the tag again before release." },
  { id: "cool-1004", about: "1004", name: "Squeeze 1004 into the cooler", head: "The cooler is full.", says: "Three bays, three people. The ledger won’t record a fourth person in a cooler built for three. Release somebody first, then try again." },
  { id: "late-1004", about: "1004", name: "Leave 1004 waiting until tomorrow", head: "That’s past 24 hours.", says: "By then 1004 has been out of refrigeration for more than a day. The clock started on arrival, and nobody can restart it." },
  { id: "release-1005", about: "1005", name: "Release 1005 straight from the van", head: "Nobody signed for 1005.", says: "The driver signed 1005 over. Until the attendant signs to receive them, the driver remains responsible." },
  { id: "countersign-1005", about: "1005", name: "Simulate receipt of 1005", head: "Custody moves in Sim.", says: "Both scripted signatures carry the same tag. At 6 am on Dec 2 the night attendant takes custody of 1005 in receiving." },
  { id: "resell-grave", about: "214", name: "Sell grave 214 a second time", head: "Grave 214 is taken.", says: "It holds one person and one family already owns it. A second deed can’t be written." },
  { id: "raid-care-fund", about: "Fund", name: "Borrow $50,000 from the care fund", head: "Principal stays put.", says: "The fund has earned $18,600. Anything more would come out of principal, which has to pay for the grounds forever." },
];

/** What to say about the engine's answer. Earlier moves change what a later one gets back. */
export function explain(m: Move, e: Pick<Entry, "ok" | "code">): [head: string, says: string] {
  if (e.code === 120 && m.about === "1001") return ["1001 has already left.", "The record shows them released. The ledger won’t send anybody out a second time."];
  if (e.code === 120 && m.id === "cool-1004") return ["1004 already has a later record.", "The ledger shows 1004 in bay 1 at 7 am tomorrow. This move is dated 6 am today. The ledger won’t backdate the change."];
  if (e.code === 124 && m.id === "release-1005") return ["The paperwork isn’t there.", "1005 is in the building now, but nothing on file authorizes a release. A release would require evidence of authority."];
  if (m.id === "countersign-1005" && e.code === 126) return ["Already signed.", "Both signatures on this hand-off are in the ledger, so there is nothing left to sign."];
  if (m.id === "cool-1004" && e.ok) return ["1004 is in the cooler.", "1001 left and freed bay 1. The ledger now records 1004 there."];
  if (m.id === "late-1004" && e.ok) return ["1004 can wait now.", "1004 entered the cooler at 6 am on Dec 2. At 7 am on Dec 3 they’re still in bay 1. The 24-hour clock counts time outside the cooler."];
  return [m.head, m.says];
}

/* ---------- Where everyone is ---------- */
export type Spot = "away" | "receiving" | "between" | "released" | number;
export interface Person {
  id: string;
  spot: Spot;
  /** Minutes after six when they arrived, if they have. */
  since?: number;
  authorized: boolean;
  checked: boolean;
  objection: boolean;
  mismatch: boolean;
  identityReview: boolean;
}
export const BAYS = 3;
/** Reads the record from the start, up to a minute of the night. */
export function people(entries: Entry[], until = Infinity): Person[] {
  const all = new Map<string, Person>();
  const freed = () => {
    const used = new Set([...all.values()].map((p) => p.spot));
    return [1, 2, 3].find((b) => !used.has(b)) ?? 1;
  };
  for (const e of entries) {
    if (!e.ok || minute(e) > until) continue;
    const [what, id] = [e.id.replace(/-\d+$/, ""), /\d{4}$/.exec(e.id)?.[0]];
    if (!id) continue;
    const p: Person = all.get(id) ?? { id, spot: "away", authorized: false, checked: false, objection: false, mismatch: false, identityReview: false };
    all.set(id, p);
    if (what === "intake") [p.spot, p.since] = ["receiving", minute(e)];
    else if (what === "give") p.spot = "between";
    else if (what === "receive") p.spot = id === "1004" ? "receiving" : Number(id) - 1000;
    else if (what === "countersign") p.spot = "receiving";
    else if (what === "cool") p.spot = freed();
    else if (what === "release") p.spot = "released";
    else if (what === "authorize") p.authorized = true;
    else if (what === "check") p.checked = true;
    else if (what === "objection") p.objection = true;
    // Only this scripted reading reports a different tag. D-77 follows
    // one entry later and has a separate human resolution.
    else if (e.id === "scan-1003") p.mismatch = true;
    else if (what === "mismatch") p.identityReview = true;
  }
  return [...all.values()];
}

/** Match every writer response in order. Even identical journals can hide
 * different refusals. Only the time spent running the engine can vary. */
export function matchedReplay(original: Night, choices: Entry[], replay: ShiftReplay) {
  const transcript = (value: Night | Entry[]) => JSON.stringify(value, (key, v) => key === "ms" ? undefined : v);
  if (!choices.length || transcript(replay.night) !== transcript(original) ||
      transcript(replay.attempts) !== transcript(choices)) return;
  const cells = verifiedCells(replay.verified, original, choices);
  if (!cells) return;
  const recorded = choices.filter((choice) => choice.ok).length;
  return {
    recorded,
    refused: choices.length - recorded,
    records: cells.reduce((n, [, count]) => n + count, 0),
  };
}

/** All deadlines from a single case board read, including the second clock
 * on a pending handoff. The first clock on a case row alone misses it. */
export function shiftDeadlines(run: Run, original: Night, changes: Entry[]) {
  if (run.code !== 0) return;
  try {
    const { verb, status, exit, refusal, world, anchor, data, deadlines, page } = JSON.parse(run.out);
    const now = changes.reduce(latestAccepted, original.entries.reduce(latestAccepted, SIX_AM)) * 1000;
    const board = data.board;
    if (verb !== "case board" || status !== "ok" || exit !== 0 || refusal !== null ||
        world.kind !== "sim" || world.instance !== "W-night" || world.tenant !== "operator-night" ||
        anchor.freshness !== "current" || Date.parse(anchor.as_of) !== now || !shiftCut(original, changes, anchor) ||
        board.focus !== "clocks" || board.site_filter !== null || page !== null ||
        !Array.isArray(board.cases) || board.matching !== String(board.cases.length) || !Array.isArray(deadlines)) return;

    const rows: { id: string; label: string; minutes: number }[] = [];
    const seen = new Set<string>();
    for (const row of board.cases) {
      if (typeof row.case !== "string" || !/^C-1-\d+$/.test(row.case) || seen.has(row.case)) return;
      seen.add(row.case);
      // A holding estimate names the case. The countersignature names
      // the unit on the handoff. Never infer one identity from the other.
      const next = row.next_clock;
      const clocks = deadlines.filter((d) => d.subject === row.case || d.subject === next.subject);
      if (!clocks.length || String(clocks.length) !== row.running_clocks ||
          !clocks.some((d) => d.subject === next.subject && d.kind === next.kind &&
            d.state === next.state && d.due === next.due && next.past_due === (Date.parse(d.due) < now))) return;
      for (const d of clocks) {
        const minutes = (Date.parse(d.due) - now) / 60_000;
        if (!Number.isSafeInteger(minutes) || seen.has(d.kind + "/" + d.subject)) return;
        seen.add(d.kind + "/" + d.subject);
        const holding = d.kind === "HoldingClock" && d.subject === row.case && d.state === "Estimated";
        const transfer = d.kind === "CustodyCountersignature" && /^U-\d+$/.test(d.subject) &&
          d.state === (minutes < 0 ? "Breached" : "Known");
        if (!holding && !transfer) return;
        rows.push({ id: row.case.slice(4), label: holding ? "Holding estimate" : "Countersignature", minutes });
      }
    }
    if (rows.length !== deadlines.length || board.past_due_clocks !== String(rows.filter((r) => r.minutes < 0).length)) return;
    return rows.sort((a, b) => a.minutes - b.minutes);
  } catch {
    return;
  }
}

/* ---------- The town ---------- */
const from: Record<string, string> = { "1001": "hospital", "1002": "hospice", "1003": "nursing", "1004": "home", "1005": "examiner" };
export interface Trip {
  id: string;
  place: string;
  call: number;
  out: number;
  door: number;
  leave: number;
  home: number;
  van: number;
}
/** The drives behind each first call: the engine records the call and the arrival, and the van is on the road in between. */
export function trips(entries: Entry[]): Trip[] {
  const at = (id: string) => {
    const e = entries.find((x) => x.id === id);
    return e && minute(e);
  };
  return Object.entries(from).flatMap(([id, place], i) => {
    const [call, home] = [at(`call-${id}`), at(`intake-${id}`)];
    if (call === undefined || home === undefined) return [];
    const span = home - call;
    return [{ id, place, call, out: call + span * 0.08, door: call + span * 0.42, leave: call + span * 0.62, home, van: i % 2 }];
  });
}
