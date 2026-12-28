/** The page's command line on the practice company: it catches an edited ledger, and every command on offer runs. */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Run } from "../client/wasi";
import { need, repoRoot, verbs, type Row } from "../data";
import { entry, starts } from "../figures/terminal";
import { company, night } from "../kernel";

const registry = (name: string) => Bun.TOML.parse(readFileSync(join(repoRoot, "registries", `${name}.toml`), "utf8")) as Row;
/** The words after `fdcare` in the example the command directory prints. */
const example = (name: string) => need(verbs.find((v) => v.active && v.name === name), `an active ${name}`).example.split(" ").slice(1);
const envelope = (r: Run, command: string, code = 0) => {
  expect(r.code, command).toBe(code);
  try {
    return JSON.parse(r.out) as Row;
  } catch (cause) {
    throw new Error(`Expected a JSON envelope from fdcare ${command}`, { cause });
  }
};
const data = (r: Run) => envelope(r, "--json").data as Row;
const caseLinks = (html: string) => Array.from(html.matchAll(/data-run="(case show [^"]+)"/g), (m) => m[1]!);

describe("the books", () => {
  test("one flipped bit is caught wherever it is, and undoing it clears the check", () => {
    const c = company();
    const { from, bytes } = c.peek();
    // Each check runs the whole command line, so this samples the window the page shows.
    for (let i = 0; i < bytes.length; i += 23) {
      const at = from + i;
      expect(c.flip(at).bytes[i]).toBe(bytes[i]! ^ 1);
      expect(c.fdcare(["ledger", "verify"]).code).not.toBe(0);
      expect(c.mend().bytes).toEqual(bytes);
    }
    expect(c.fdcare(["ledger", "verify"]).code).toBe(0);
  }, 60_000);
  test("every command the terminal offers runs, and the replay ends on the night's digest", () => {
    const c = company();
    for (const [command] of starts) {
      const r = c.fdcare(command.replace("$CERT", c.night.cert).split(" "));
      expect([command, [0, 4].includes(r.code)]).toEqual([command, true]);
      if (command.startsWith("replay")) expect(r.out).toContain(night.output);
    }
  }, 60_000);
  test("next and triage buttons keep the page the CLI selected, even after a move", () => {
    const c = company();
    const ledger = () => data(c.fdcare(["ledger", "verify", "--json"]));
    const before = ledger();
    const links = (command: string) => {
      const run = c.fdcare(command.split(" "));
      expect(run.code).toBe(4);
      const printed = Array.from(run.out.matchAll(/fdcare (case show C-1-\d+ --world sim:W-night --json --limit \d+ --cursor \S+)/g), (m) => m[1]!);
      expect(printed.length).toBeGreaterThan(0);
      const html = entry({ command, run });
      const actions = caseLinks(html);
      expect(actions).toEqual(printed.map((cmd) => cmd.replace(" --json", "")));
      expect(html.replace(/data-run="[^"]*"/g, "")).not.toContain("cu1:");
      return need(actions.find((cmd) => cmd.startsWith("case show C-1-1003 ")), "the bay 3 link");
    };
    const page = links("next");
    expect(links("triage --focus custody")).toBe(page);
    const follow = (cmd: string) => c.fdcare(cmd.split(" "));
    const original = follow(page);
    expect(original.code).toBe(0);
    expect(original.out).toContain("D-77 identity_mismatch");
    expect(original.out).toContain("TAG-U-1003 identity_token_mismatch");
    expect(c.move("release-1003")).toMatchObject({ ok: false, code: 129 });
    expect(follow(page).out).toBe(original.out);
    expect(ledger()).toEqual(before);

    expect(c.move("release-1001").ok).toBe(true);
    const changed = ledger();
    expect(changed).not.toEqual(before);
    const stale = follow(page);
    expect(stale.code).toBe(2);
    expect(stale.err).toContain("FDCARE-REF-346");
    const notice = entry({ command: page, run: stale });
    expect(notice).toContain('data-run="why 346"');
    expect(notice).not.toContain("cu1:");
    expect(caseLinks(notice)).toEqual(["case show C-1-1003"]);
    const fresh = links("next");
    expect(fresh).not.toBe(page);
    const refreshed = follow(fresh);
    const current = follow(caseLinks(notice)[0]!);
    expect(refreshed.code).toBe(0);
    expect(current.code).toBe(0);
    expect(current.out).toContain("D-77 identity_mismatch");
    expect(refreshed.out).toBe(current.out);
    expect(ledger()).toEqual(changed);
  }, 60_000);
  test("the latest accepted instant governs the case, board and queue even after an earlier signature", () => {
    const c = company();
    const read = (command: string, code = 0, source = c) =>
      envelope(source.fdcare([...command.split(" "), "--json"]), command, code);
    const morning = "2026-12-02T12:00:00Z";
    const tomorrow = "2026-12-03T13:00:00Z";
    const original = read("ledger verify").anchor;
    expect(original.as_of).toBe(morning);
    const page = () => {
      const moves = read("next", 4).data.next.moves as Row[];
      const command: string = need(moves.find((m) => m.argv[0] === "C-1-1005"), "handoff page").command;
      return command.split(" ").slice(1);
    };
    const check = (at: string, overdue: number, signed: boolean) => {
      const board = read("case board");
      expect(board.anchor.as_of).toBe(at);
      expect(board.data.board.past_due_clocks).toBe(String(overdue));
      expect(board.data.board.cases[0]).toMatchObject({
        case: "C-1-1005",
        next_clock: {
          kind: signed ? "HoldingClock" : "CustodyCountersignature",
          state: signed ? "Estimated" : overdue ? "Breached" : "Known",
          past_due: overdue > 0,
        },
      });
      const unit = read("case show C-1-1005").data.custody.units[0];
      expect(unit.holder).toBe(signed ? "night-attendant" : "removal-tech");
      expect(unit.holding_clock).toMatchObject({
        since: "2026-12-02T11:20:00Z",
        due_at_default_limit: "2026-12-03T11:20:00Z",
        due_state: "Estimated",
      });
      if (signed) expect(unit.pending_transfer).toBeUndefined();
      else expect(unit.pending_transfer).toMatchObject({
        countersign_by: "2026-12-02T12:15:00Z",
        due_state: overdue ? "Breached" : "Known",
      });
    };
    expect(c.move("late-1004")).toMatchObject({ ok: false, code: 122 });
    expect(read("ledger verify").anchor).toEqual(original);
    check(morning, 0, false);
    const place = () => {
      expect(c.move("release-1001").ok).toBe(true);
      expect(c.move("cool-1004").ok).toBe(true);
      expect(read("ledger verify").anchor.as_of).toBe(morning);
    };
    place();
    const before = page();
    expect(c.move("late-1004")).toMatchObject({ ok: true, at: Date.parse(tomorrow) / 1000 });
    const cut = read("ledger verify").anchor;
    expect(cut.as_of).toBe(tomorrow);
    check(tomorrow, 2, false);
    for (const [command, code] of [["ops snapshot", 0], ["triage", 4], ["next", 4]] as const)
      expect(read(command, code).anchor.as_of).toBe(tomorrow);
    const stale = c.fdcare(before);
    expect(stale.code).toBe(2);
    expect(stale.out + stale.err).toContain("FDCARE-REF-346");
    const current = page();
    expect(current).not.toEqual(before);
    expect(data(c.fdcare(current)).custody.units[0].pending_transfer.due_state).toBe("Breached");
    expect(c.move("cool-1004")).toMatchObject({ ok: false, code: 120 });
    expect(read("ledger verify").anchor).toEqual(cut);
    expect(c.fdcare(current).code).toBe(0);
    expect(c.move("countersign-1005")).toMatchObject({ ok: true, at: Date.parse(morning) / 1000 });
    check(tomorrow, 1, true);
    const signed = read("ledger verify").anchor;
    expect(signed.as_of).toBe(tomorrow);
    expect(signed.heads).not.toEqual(cut.heads);
    const replay = read("replay " + c.night.cert).data;
    expect(replay.output).toBe(night.output);
    expect(read("ledger verify").anchor).toEqual(signed);
    const other = company();
    expect(read("ledger verify", 0, other).anchor).toEqual(original);
    expect(read("ledger verify").anchor).toEqual(signed);
    c.restart();
    expect(read("ledger verify").anchor).toEqual(original);
    check(morning, 0, false);
    place();
    expect(c.move("countersign-1005").ok).toBe(true);
    expect(c.move("late-1004").ok).toBe(true);
    check(tomorrow, 1, true);
  }, 90_000);
  test("an incomplete or unfamiliar case link never becomes a different command", () => {
    const run = company().fdcare(["next"]);
    const page = need(run.out.match(/fdcare case show C-1-1003 [^\n]*?--cursor \S+/)?.[0], "printed case page");
    const show = (out: string) => entry({ command: "next", run: { ...run, out } });
    for (const unrecognized of [
      page.split(" --cursor")[0]!, page.slice(0, -1), page.replace("W-night", "W-other"),
      page + " --unknown", page + '" <extra>&',
    ]) {
      expect(caseLinks(show(unrecognized))).toEqual([]);
    }
    expect(show(page + '" <extra>&')).toContain("&quot; &lt;extra&gt;&amp;");
    expect(caseLinks(show("fdcare case show C-1-1002"))).toEqual(["case show C-1-1002"]);
    const otherPage = page.replace("--limit 16", "--limit 7").replace(/:\d+:0$/, ":1796212800000001us:7");
    expect(caseLinks(show(otherPage))).toEqual([otherPage.replace("fdcare ", "").replace(" --json", "")]);
  }, 60_000);
  test("the case, board and triage keep the tag check separate from the identity review", () => {
    const c = company();
    const read = (args: string[]) => {
      const answer = envelope(c.fdcare(args), args.join(" "));
      expect(answer.world).toMatchObject({ kind: "sim", instance: "W-night", tenant: "operator-night" });
      return answer;
    };
    const verify = () => read(["ledger", "verify", "--json"]).data;
    const before = verify();
    expect(before.verified).toBe(true);
    const id = "C-1-1003";
    const shown = read(["case", "show", id, "--json"]);
    expect(shown.data.custody.units).toHaveLength(1);
    expect(shown.data.custody.units[0]).toMatchObject({
      unit: "U-1003", state: "InCustody", bay: "B-3", stage2_identity_act_recorded: false,
      observations: "1", observation_mismatches: "1",
    });
    const report = { id: "D-77", predicate: "identity_mismatch", clears_on: "DiscrepancyClosed" };
    const scan = { id: "TAG-U-1003", predicate: "identity_token_mismatch", clears_on: "IdentityVerified(stage 2)" };
    expect(shown.holds).toHaveLength(2);
    expect(shown.holds).toContainEqual({ ...report, kind: "identity_discrepancy" });
    expect(shown.holds).toContainEqual({ ...scan, kind: "interlock" });

    const board = read(["case", "board", "--json"]);
    const cases = board.data.board.cases as Row[];
    const row = need(cases.find((r) => r.case === id), id);
    expect(Number(row.interlock_count)).toBe(2);
    expect(row.interlocks).toHaveLength(2);
    for (const hold of [scan, report]) expect(row.interlocks).toContainEqual(hold);
    for (const hold of shown.holds) expect(board.holds).toContainEqual(hold);

    // Triage spans the world. Its custody evidence and its case links must agree with this ledger.
    const triage = envelope(c.fdcare(["triage", "--focus", "custody", "--json"]), "triage", 4);
    expect(triage.world).toMatchObject({ kind: "sim", instance: "W-night", tenant: null });
    expect(triage.status).toBe("degraded");
    const evidence = triage.data.context.custody_snapshot;
    const view = read(["ops", "snapshot", "--json"]).data.snapshot;
    expect(evidence.state_digest).toBe(view.state_digest);
    expect(evidence.projection_digest).toBe(view.projection_digest);
    expect(evidence.heads).toHaveLength(6);
    expect(board.anchor.heads).toEqual(shown.anchor.heads);
    for (const { cell, seq, digest } of shown.anchor.heads)
      expect(evidence.heads).toContainEqual({ cell, seq: String(seq), digest });
    const tiers = triage.data.next_actions as Row[];
    const source = tiers.flatMap((tier) => tier.sources as Row[]).find((s) => s.id === "identity_discrepancies");
    expect(source).toMatchObject({ state: "live", items_count: "2" });
    const items = tiers.flatMap((tier) => tier.items as Row[]);
    for (const hold of [scan, report]) {
      const alert = need(items.find((item) => item.id === hold.id), hold.id);
      expect(alert.source).toBe("identity_discrepancies");
      if (hold === scan) expect(alert.why).toContain("FDCARE-REF-121");
      const args = alert.command.split(" ") as string[];
      expect(args.slice(0, 4)).toEqual(["fdcare", "case", "show", id]);
      expect(args).toContain("--cursor");
      const linked = read(args.slice(1));
      expect(linked.anchor.heads).toEqual(shown.anchor.heads);
      expect(linked.holds).toEqual(shown.holds);
      expect(linked.data.custody.units).toEqual(shown.data.custody.units);
    }
    expect(c.move("release-1003")).toMatchObject({ ok: false, code: 129 });
    expect(verify()).toEqual(before);
  }, 60_000);

  test("the packaged command line was compiled from the commands and refusals this site lists", () => {
    const { versions } = data(company().fdcare(["capabilities", "--json"])).capabilities;
    const listed = [registry("verbs").meta.digest, registry("refusals").meta.digest];
    expect([versions.verbs_digest, versions.refusals_digest], "run: bun run wasm fdcare-cli").toEqual(listed);
  }, 60_000);
  test("the board, the requests and the atlas filters answer as the directory shows them", () => {
    const c = company();
    const { board } = data(c.fdcare(example("case board")));
    const row = need((board.cases as Row[]).find((r) => r.case === "C-1-1002"), "case C-1-1002 on the board");
    // The board and the case's own page read the same registers.
    const states: Row = {};
    for (const unit of data(c.fdcare(["case", "show", "C-1-1002", "--json"])).custody.units) states[unit.state] = (states[unit.state] ?? 0) + 1;
    expect(Object.fromEntries(Object.entries(row.custody).map(([state, n]) => [state, Number(n)]))).toEqual(states);

    const ask = example("ask list");
    const at = ask.indexOf("--repo");
    const repo = need(at < 0 ? undefined : ask[at + 1], "the repository the ask list example names");
    const asked = (registry("upstream_asks").ask as Row[]).filter((r) => r.repo === repo && r.status === "active").map((r) => r.id);
    const list = data(c.fdcare(ask)).ask;
    const shown = (list.asks as Row[]).map((r) => r.id);
    expect(Number(list.matching)).toBe(asked.length);
    expect(shown.length).toBeGreaterThan(0);
    expect(shown.filter((id) => !asked.includes(id))).toEqual([]);

    const rules = c.fdcare(example("atlas rules list"));
    expect(rules.code).toBe(0);
    for (const id of ["site-kind", "jurisdiction", "attribute", "access"]) expect(rules.out).toContain(id);
  }, 60_000);
});
