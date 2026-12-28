/** The page's command line on the practice company: it catches an edited ledger, and every command on offer runs. */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Run } from "../client/wasi";
import { need, repoRoot, verbs, type Row } from "../data";
import { esc } from "../figures/lib";
import { entry, starts } from "../figures/terminal";
import { view as commandView } from "../figures/verbs";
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
const pageLinks = (html: string) => Array.from(html.matchAll(/data-run="([^"]+)">Next page<\/button>/g), (m) => m[1]!);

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
  test("the directory offers working practice reads and keeps registry usage separate", () => {
    const c = company();
    const rows = registry("verbs").verb as Row[];
    const ledger = () => data(c.fdcare(["ledger", "verify", "--json"]));
    const before = ledger();
    const offered = new Map<string, string>();
    for (const { name, summary, example } of verbs.filter((v) => v.active)) {
      const html = commandView([name, summary, example]);
      expect(html).toContain(esc(example));
      expect(html).not.toContain("data-run");
      if (!html.includes("data-draft")) continue;
      expect(html).toContain(`data-draft="${name}" disabled`);
      const row = need(rows.find((r) => r.name === name), name);
      expect(["read", "explain"]).toContain(row.kind);
      expect(row.worlds).toContain("sim");
      const sample = need(html.match(/aria-label="Practice example"><code>.*?<\/span>fdcare ([^<]+)<\/code>/)?.[1], name);
      expect(sample === name || sample.startsWith(name + " "), sample).toBe(true);
      expect(sample).not.toMatch(/&|--world/);
      offered.set(name, sample);
    }
    const run = (name: string) => {
      const sample = need(offered.get(name), name);
      const r = c.fdcare(sample.replace("$CERT", c.night.cert).split(" "));
      expect(r.code, sample).toBe(0);
      expect(r.out.trim().length, sample).toBeGreaterThan(0);
      return r.out;
    };
    expect(run("clock explain")).toContain("US-TX-WAITING-2026-SYNTH");
    expect(run("case show")).toContain("C-1-1003");
    expect(run("units dialect show")).toContain("1.02");
    expect(run("cert show")).toContain(c.night.cert);
    expect(run("replay")).toContain(c.night.output);
    for (const name of offered.keys()) run(name);
    expect(ledger()).toEqual(before);

    const full = run("ops capacity show");
    expect(c.move("release-1001").ok).toBe(true);
    const after = ledger();
    expect(run("ops capacity show")).not.toEqual(full);
    expect(run("replay")).toContain(c.night.output);
    expect(ledger()).toEqual(after);
    c.restart();
    expect(run("ops capacity show")).toEqual(full);
    expect(ledger()).toEqual(before);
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
  test("board pages and operations pages reproduce the full read in both text and JSON", () => {
    const c = company();
    const run = (cmd: string) => c.fdcare(cmd.split(" "));
    const before = data(run("ledger verify --json"));
    const rows = (d: Row): unknown[] => d.snapshot ? [...d.snapshot.cases, ...d.snapshot.sites]
      : d.capacity?.sites ?? d.board?.cases ?? d.custody.units;
    for (const [selection, count] of [
      ["case board", 5], ["case board --focus custody", 3], ["case board --focus clocks", 2],
      ["case board --site S-11", 2], ["ops snapshot", 9], ["ops capacity show --class cooler-bay", 4],
      ["ops capacity show --site S-10 --class cooler-bay", 1], ["case show C-1-1003", 1],
    ] as const) {
      const full = rows(data(run(selection + " --json --limit 1000")));
      expect(full.length).toBe(count);
      const over = run(selection + " --limit 1001");
      expect(over.code).toBe(2);
      expect(over.err).toContain("FDCARE-REF-346");
      const seen: unknown[] = [];
      let command = selection + " --limit 1 --json";
      for (let i = 0; i < count; i++) {
        const machine = run(command);
        const frame = envelope(machine, command);
        seen.push(...rows(frame.data));
        const html = entry({ command, run: machine });
        expect(html).toContain("<pre>" + esc(machine.out) + "</pre>");
        const plain = command.replace(" --json", "");
        const reply = run(plain);
        expect(reply.code).toBe(0);
        const text = entry({ command: plain, run: reply });
        expect(text.replace(/data-run="[^"]*"/g, "")).not.toContain("cu1:");
        const expected = reply.out.match(/^more rows: fdcare (.+)$/m)?.[1];
        if (i + 1 === count) {
          expect(frame.page.next_cursor).toBeNull();
          expect(expected).toBeUndefined();
          expect(pageLinks(html)).toEqual([]);
          expect(pageLinks(text)).toEqual([]);
        } else {
          command = need(expected, "the ordinary row continuation");
          expect(command).toBe(selection + " --world sim:W-night --json --limit 1 --cursor " + frame.page.next_cursor);
          expect(pageLinks(html)).toEqual([command]);
          expect(pageLinks(text)).toEqual([command.replace(" --json", "")]);
        }
      }
      expect(seen).toEqual(full);
    }
    expect(data(run("ledger verify --json"))).toEqual(before);
  }, 90_000);
  test("a row continuation keeps the CLI spelling for case-insensitive filters and global options", () => {
    const c = company();
    for (const [command, selection] of [
      ["--json case board --limit 1 --site s-11", "case board --site S-11"],
      ["--world sim:W-night ops capacity show --class COOLER-BAY --limit 1", "ops capacity show --class cooler-bay"],
      ["--limit 1 case board --json", "case board"],
    ] as const) {
      const run = c.fdcare(command.split(" "));
      expect(run.code).toBe(0);
      const links = pageLinks(entry({ command, run }));
      expect(links).toHaveLength(1);
      const next = need(links[0], "the canonical selection");
      expect(next).toStartWith(selection + " --world sim:W-night");
      expect(next.includes(" --json ")).toBe(command.includes("--json"));
      expect(c.fdcare(next.split(" ")).code).toBe(0);
    }
  }, 60_000);
  test("attached options and the end of options keep the same practice pages", () => {
    const c = company();
    const run = (s: string) => c.fdcare(s.split(" "));
    const before = data(run("ledger verify --json"));
    for (const [original, alternate] of [
      ["case board --focus custody", "--focus=custody -- case board"],
      ["case board --site s-11", "case --site=s-11 -- board"],
      ["ops snapshot", "-- ops snapshot"],
      ["ops capacity show --class COOLER-BAY", "ops capacity show --class=COOLER-BAY"],
      ["capabilities", "-- capabilities"],
      ["ask list --repo frankensim", "--repo=frankensim -- ask list"],
      ["ask list --repo franken_accounting", "ask list --repo=franken_accounting"],
    ] as const) for (const mode of ["", "--json "]) {
      const plain = mode + original + " --world sim:W-night --limit 1";
      const command = mode + "--world=sim:W-night --limit=1 " + alternate;
      const reply = run(plain);
      const same = run(command);
      expect(same.code, command).toBe(0);
      expect(same.out).toBe(reply.out);
      const expected = pageLinks(entry({ command: plain, run: reply }));
      expect(expected).toHaveLength(1);
      const html = entry({ command, run: same });
      expect(pageLinks(html), command).toEqual(expected);
      expect(html).toContain('<span class="term-flag">--limit</span>=1');
      expect(pageLinks(entry({ command, run: { ...same, code: 2 } }))).toEqual([]);
      const next = need(expected[0], "first continuation");
      const second = run(next);
      const attached = next.replace(/ --cursor /, " --cursor=");
      const read = run(attached);
      expect(read.code).toBe(0);
      expect(read.out).toBe(second.out);
      expect(pageLinks(entry({ command: attached, run: read }))).toEqual(pageLinks(entry({ command: next, run: second })));
      for (const invalid of ["--limit 1 " + command, "--world sim:W-night " + command,
        command.replace("--limit=1", "--limit="), command + " --unknown=1", command.replace("--limit=1", "--limit=1=2"),
        command.replace("--world=sim:W-night", "--world=sim:elsewhere"), command + " -- --limit=1"]) {
        expect(pageLinks(entry({ command: invalid, run: same })), invalid).toEqual([]);
      }
    }
    expect(data(run("ledger verify --json"))).toEqual(before);
  }, 90_000);
  test("a row continuation stays pinned across a refusal and offers a fresh read only after a change", () => {
    const c = company();
    const run = (cmd: string) => c.fdcare(cmd.split(" "));
    const selection = "case board --focus custody";
    const page = (command: string) => need(pageLinks(entry({ command, run: run(command) }))[0], "a second page");
    const next = page(selection + " --limit 1");
    const json = page(selection + " --json --limit 1");
    expect(json.replace(" --json", "")).toBe(next);
    const before = run(next);
    expect(before.code).toBe(0);
    expect(run(next.replace("custody", "clocks")).code).toBe(2);
    expect(run(next.replace("--limit 1", "--limit 2")).code).toBe(2);
    expect(c.move("release-1003")).toMatchObject({ ok: false, code: 129 });
    expect(run(next).out).toBe(before.out);
    expect(c.move("release-1001").ok).toBe(true);
    const cut = data(run("ledger verify --json"));
    for (const command of [next, json]) {
      const stale = run(command);
      expect(stale.code).toBe(2);
      expect(stale.err).toContain("FDCARE-REF-346");
      const html = entry({ command, run: stale });
      expect(pageLinks(html)).toEqual([]);
      const first = command.split(" --cursor ")[0]!;
      expect(html).toContain('data-run="' + first + '">Read the first page again</button>');
      expect(page(first)).not.toBe(command);
      const cursor = command.split(" --cursor ")[1]!;
      const again = (command === json ? "--json " : "") + "--limit=1 --focus=custody -- case board";
      const typed = "--cursor=" + cursor + " " + again;
      const old = run(typed);
      expect(old.code).toBe(2);
      const retry = entry({ command: typed, run: old });
      expect(pageLinks(retry)).toEqual([]);
      expect(retry).toContain('data-run="' + again + '">Read the first page again</button>');
      expect(page(again)).toBe(page(first));
    }
    expect(data(run("ledger verify --json"))).toEqual(cut);
  }, 60_000);
  test("a row action cannot repeat the current page or jump over an intervening page", () => {
    const c = company();
    const run = (command: string) => c.fdcare(command.split(" "));
    const before = data(run("ledger verify --json"));
    const links = (command: string, reply: Run) => pageLinks(entry({ command, run: reply }));
    for (const name of ["case board", "case board --focus custody", "ops snapshot", "ops capacity show"]) {
      for (const mode of ["", " --json"]) {
        const first = name + " --limit 1" + mode;
        const a = run(first);
        const second = need(links(first, a)[0], "page two");
        const b = run(second);
        const third = need(links(second, b)[0], "page three");
        expect(second).toEndWith(":1");
        expect(third).toEndWith(":2");
        expect(links(first, b)).toEqual([]);
        expect(links(second, a)).toEqual([]);
        expect(links(third, b)).toEqual([]);
        if (mode) {
          const start = envelope(a, first);
          const middle = envelope(b, second);
          const changed = (patch: Row) => links(first, { ...a, out: JSON.stringify({ ...start, ...patch }) });
          expect(changed({ next_actions: [...start.next_actions, ...middle.next_actions] })).toEqual([]);
          expect(changed({ next_actions: middle.next_actions, page: { ...start.page, next_cursor: middle.page.next_cursor } })).toEqual([]);
        } else {
          expect(links(first, { ...a, out: a.out + b.out })).toEqual([]);
        }
      }
    }
    expect(data(run("ledger verify --json"))).toEqual(before);

    // This page spans the last case and first site. A new shift can have
    // the same number of rows and a different observation time.
    const snapshot = "ops snapshot --limit 3";
    const second = () => need(links(snapshot, run(snapshot))[0], "the mixed case and site page");
    const yesterday = second();
    const old = run(yesterday);
    expect(links(yesterday, old)[0]).toEndWith(":6");
    for (const move of ["release-1001", "cool-1004", "late-1004"] as const) expect(c.move(move).ok).toBe(true);
    const today = second();
    expect(today.split(":").at(-2)).not.toBe(yesterday.split(":").at(-2));
    const current = run(today);
    expect(links(today, current)[0]).toEndWith(":6");
    expect(links(today, old)).toEqual([]);
    expect(links(yesterday, current)).toEqual([]);
  }, 60_000);
  test("a row continuation must match the selection and the frame, never a case or protected action", () => {
    const c = company();
    const command = "case board --focus custody --limit 1 --json";
    const run = c.fdcare(command.split(" "));
    const frame = envelope(run, command);
    const action = need((frame.next_actions as Row[]).find((a) => a.command.verb === "case board"), "board action");
    const cmd = action.command;
    const show = (patch: Row) => entry({ command, run: { ...run, out: JSON.stringify({ ...frame, ...patch }) } });
    const original = cmd.verb + " " + cmd.argv.join(" ");
    expect(pageLinks(show({}))).toEqual([original]);
    for (const patch of [
      { world: { ...frame.world, tenant: "other" } }, { verb: "ops snapshot" }, { exit: 2 },
      { page: { ...frame.page, next_cursor: frame.page.next_cursor + "2" } },
      { page: { ...frame.page, truncated: false } }, { page: { ...frame.page, limit: 2 } },
      { next_actions: [action, action] }, { next_actions: [null, { command: { argv: null } }] },
    ]) expect(pageLinks(show(patch))).toEqual([]);
    for (const changed of [
      original.replace("custody", "clocks"), original.replace("W-night", "other"), original.replace("--limit 1", "--limit 1001"),
      original.replace("--cursor", "--protected-after"), original + " --extra", original + '" <tag>&', original.slice(0, -1),
    ]) {
      const out = "more rows: fdcare " + changed;
      const text = entry({ command: command.replace(" --json", ""), run: { ...run, out } });
      expect(text).not.toContain("data-run=");
      expect(text).toContain(esc(out));
      const argv = changed.slice(cmd.verb.length + 1).split(" ");
      expect(pageLinks(show({ next_actions: [{ command: { verb: cmd.verb, argv } }] }))).toEqual([]);
    }
    const malformed = '{"note":"fdcare next';
    const html = entry({ command, run: { ...run, out: malformed } });
    expect(html).toContain(esc(malformed));
    expect(html).not.toContain("data-run=");
  }, 60_000);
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
  test("the digest mismatch template offers separate custody and case checks on the actual ledger", () => {
    const c = company();
    const run = (command: string) => c.fdcare(command.split(" "));
    const checks = (html: string) => Array.from(html.matchAll(/data-run="(ledger verify[^"]*)"/g), (m) => m[1]!);
    const before = data(run("ledger verify --json"));
    const explanation = run("why 235");
    const html = entry({ command: "why 235", run: explanation });
    expect(html).toContain("fdcare ledger verify --cell C");
    const actions = checks(html);
    expect(actions).toEqual(["ledger verify --cell CELL-CUST", "ledger verify --cell CELL-CASE"]);
    expect(html).toContain('data-run="ledger verify --cell CELL-CUST">Check custody (CELL-CUST)</button>');
    expect(html).toContain('data-run="ledger verify --cell CELL-CASE">Check cases (CELL-CASE)</button>');
    expect(html).toContain(Buffer.byteLength(explanation.out + explanation.err).toLocaleString("en-US") + " bytes");
    const custody = need(actions[0], "custody check");
    const cases = need(actions[1], "case check");
    expect(run(custody).out).toStartWith("CELL-CUST  verified");
    expect(run(cases).out).toStartWith("CELL-CASE  verified");
    expect(data(run("ledger verify --json"))).toEqual(before);

    const damaged = c.flip(c.peek().from);
    const refused = run(custody);
    expect(refused.code).toBe(8);
    expect(refused.err).toContain("FDCARE-REF-235");
    expect(checks(entry({ command: custody, run: refused }))).toEqual(actions);
    const unaffected = run(cases);
    expect(unaffected.code).toBe(0);
    expect(unaffected.out).toStartWith("CELL-CASE  verified");
    expect(unaffected.out).not.toContain("CELL-CUST");
    expect(run("ledger verify").code).toBe(8);
    expect(c.peek()).toEqual(damaged);
    c.mend();
    expect(run(custody).code).toBe(0);
    expect(data(run("ledger verify --json"))).toEqual(before);
  }, 60_000);
  test("diagnostic links preserve a whole known command and never discard trailing arguments", () => {
    const show = (out: string) => entry({ command: "help", run: { code: 0, out, err: "" } });
    const actions = (text: string) => Array.from(show(text).matchAll(/data-run="([^"]+)"/g), (m) => m[1]);
    for (const cmd of [
      "ledger verify", "ledger head", "why 235", "triage", "next",
      "triage --focus custody", "ledger verify --cell CELL-CUST", "ledger head --cell CELL-CASE",
    ]) {
      expect(actions("fdcare " + cmd)).toEqual([cmd]);
      expect(actions("fdcare " + cmd + " --unknown")).toEqual([]);
    }
    const unknown = 'fdcare ledger verify --cell CELL-CUST" <extra>&';
    expect(actions(unknown)).toEqual([]);
    expect(show(unknown)).toContain("&quot; &lt;extra&gt;&amp;");
    expect(actions("fdcare ledger verify --cell")).toEqual([]);
    expect(actions("fdcare ledger head --cell C")).toEqual([]);
    expect(actions("FDCARE-REF-235")).toEqual(["why 235"]);
    expect(show("É🧊")).toContain("6 bytes");
  });
  test("directory pages reach every active verb, reachable refusal and upstream request in both formats", () => {
    const c = company();
    const run = (command: string) => c.fdcare(command.split(" "));
    const before = data(run("ledger verify --json"));
    const active = (registry("verbs").verb as Row[]).filter((v) => v.status === "active");
    const reachable = new Set(active.flatMap((v) => v.refusals));
    const catalog = (registry("refusals").refusal as Row[]).filter((r) => r.status === "active" && reachable.has(r.code));
    const capabilities = [...active.map((v) => v.name), ...catalog.map((r) => r.code as number)
      .sort((a, b) => a - b).map((code) => "FDCARE-REF-" + code)];
    const asks = (repo: string) => (registry("upstream_asks").ask as Row[])
      .filter((a) => a.status === "active" && a.repo === repo).map((a) => a.id);
    for (const [initial, expected] of [
      ["capabilities", capabilities],
      ["--limit 1000 capabilities", capabilities],
      ["ask list --repo frankensim", asks("frankensim")],
      ["--world sim:W-night ask list --limit 7 --repo franken_accounting", asks("franken_accounting")],
    ] as const) {
      let command = initial + " --json";
      const seen: string[] = [];
      while (seen.length < expected.length) {
        const runJson = run(command);
        const frame = envelope(runJson, command);
        const { capabilities: caps, ask } = frame.data;
        const rows: string[] = caps
          ? [...caps.verbs.map((v: Row) => v.name), ...caps.refusals.map((r: Row) => r.code)]
          : ask.asks.map((a: Row) => a.id);
        expect(rows.length).toBeGreaterThan(0);
        const plain = command.replace(" --json", "");
        const reply = run(plain);
        expect(reply.code).toBe(0);
        for (const id of rows) expect(reply.out).toContain(id);
        seen.push(...rows);
        const html = entry({ command, run: runJson });
        expect(html).toContain("<pre>" + esc(runJson.out) + "</pre>");
        const text = entry({ command: plain, run: reply });
        if (seen.length === expected.length) {
          expect(frame.page.next_cursor).toBeNull();
          expect(pageLinks(html)).toEqual([]);
          expect(pageLinks(text)).toEqual([]);
          break;
        }
        const action = need((frame.next_actions as Row[]).find((a) =>
          a.command.verb === frame.verb && a.command.argv.includes("--cursor")), "the directory continuation");
        const next = [action.command.verb, ...action.command.argv].join(" ");
        expect(next).toContain(" --cursor " + frame.page.next_cursor);
        expect(pageLinks(html), command).toEqual([next]);
        expect(pageLinks(text), plain).toEqual([next.replace(" --json", "")]);
        expect(text.replace(/data-run="[^"]*"/g, "")).not.toContain("asks1:");
        command = next;
      }
      expect(seen).toEqual(expected);
    }
    expect(data(run("ledger verify --json"))).toEqual(before);
  }, 90_000);
  test("directory pages bind the entire read and reject failed, ambiguous and mismatched continuations", () => {
    const c = company();
    const run = (s: string) => c.fdcare(s.split(" "));
    const padded = "--json capabilities --limit 04 --cursor 001";
    expect(pageLinks(entry({ command: padded, run: run(padded) }))).toEqual([
      "capabilities --cursor 5 --limit 4 --world sim:W-night --json",
    ]);
    for (const plain of ["ask list --repo frankensim --limit 2", "capabilities --limit 2"]) {
      const command = plain + " --json";
      const machine = run(command);
      const frame = envelope(machine, command);
      const reply = run(plain);
      const show = (change: Row) => pageLinks(entry({ command, run: { ...machine, out: JSON.stringify({ ...frame, ...change }) } }));
      expect(show({})).toHaveLength(1);
      expect(show({ world: { ...frame.world, instance: "W-other" } })).toEqual([]);
      expect(show({ world: { ...frame.world, tenant: "operator-night" } })).toEqual([]);
      expect(show({ status: "error" })).toEqual([]);
      expect(show({ exit: 2 })).toEqual([]);
      expect(show({ data: {} })).toEqual([]);
      expect(show({ page: { ...frame.page, truncated: false } })).toEqual([]);
      expect(show({ page: { ...frame.page, cursor: "1" } })).toEqual([]);
      expect(show({ page: { ...frame.page, next_cursor: null } })).toEqual([]);
      const action = frame.next_actions.find((a: Row) => a.command.argv.includes("--cursor"));
      const change = (...argv: string[]) => ({ ...action, command: { ...action.command, argv } });
      expect(show({ next_actions: [...frame.next_actions, action] })).toEqual([]);
      expect(show({ next_actions: [change(...action.command.argv, "--extra")] })).toEqual([]);
      expect(show({ next_actions: [change(action.command.argv.join(" "))] })).toEqual([]);
      const cursor = frame.page.next_cursor;
      if (frame.data.ask) {
        const other = data(run("ask list --repo franken_accounting --limit 2 --json")).ask;
        expect(show({ data: { ask: other } })).toEqual([]);
        expect(show({ data: { ask: { ...frame.data.ask, asks: other.asks } } })).toEqual([]);
        const second = plain + " --cursor " + cursor;
        const result = run(second);
        const next = envelope(run(second + " --json"), second);
        const foreign = envelope(run("ask list --repo franken_accounting --limit 2 --json"), "other repo").page.next_cursor;
        const wrong = second.replace(cursor, foreign);
        expect(pageLinks(entry({ command: second, run: result }))).toHaveLength(1);
        expect(pageLinks(entry({ command: wrong, run: result }))).toEqual([]);
        next.page.cursor = foreign;
        expect(pageLinks(entry({ command: wrong + " --json", run: { ...machine, out: JSON.stringify(next) } }))).toEqual([]);
        const refused = run(wrong);
        expect(refused.code).toBe(2);
        expect(pageLinks(entry({ command: wrong, run: refused }))).toEqual([]);
      }
      const skipped = cursor.replace(/2$/, "3");
      expect(show({ page: { ...frame.page, next_cursor: skipped },
        next_actions: [change(...action.command.argv.map((arg: string) => arg === cursor ? skipped : arg))] })).toEqual([]);
      const hint = need(reply.out.match(/^Continue with --cursor .+$/m)?.[0], "the text continuation");
      for (const out of [reply.out + hint, reply.out.replace(hint, hint + " --extra"), reply.out.replace(hint, "Continue with --cursor " + skipped),
        hint, reply.out.slice(reply.out.indexOf("\n") + 1)]) {
        expect(pageLinks(entry({ command: plain, run: { ...reply, out } }))).toEqual([]);
      }
      for (const other of ["doctor", "ask list --repo franken_accounting --limit 2", plain + " --world sim:elsewhere",
        plain + " --limit 2", plain + " --extra", plain.replace("--limit 2", "--limit 1")]) {
        expect(pageLinks(entry({ command: other, run: reply }))).toEqual([]);
        expect(pageLinks(entry({ command: other + " --json", run: machine }))).toEqual([]);
      }
      expect(pageLinks(entry({ command, run: { ...machine, code: 2 } }))).toEqual([]);
      expect(pageLinks(entry({ command: plain, run: { ...reply, code: 2 } }))).toEqual([]);
    }
  }, 60_000);
  test("a JSON page keeps the original reply but never offers a conflicting next command", () => {
    const c = company();
    const run = (s: string) => c.fdcare(s.split(" "));
    const before = data(run("ledger verify --json"));
    for (const name of ["capabilities", "ask list --repo frankensim", "ask list --repo franken_accounting",
      "robot-docs refusals", "case board", "ops snapshot", "ops capacity show"]) {
      const command = name + " --limit 1 --json";
      const reply = run(command);
      const frame = envelope(reply, command);
      const actions = frame.next_actions as Row[];
      const action = need(actions.find((a) =>
        a.command.verb === frame.verb && a.command.argv.includes("--cursor")), "ordinary continuation");
      const argv: string[] = action.command.argv;
      const next = [frame.verb, ...argv].join(" ");
      expect(pageLinks(entry({ command, run: reply }))).toEqual([next]);
      const reject = (patch: Row) => {
        const out = JSON.stringify({ ...frame, ...patch });
        const html = entry({ command, run: { ...reply, out } });
        expect(html).toContain("<pre>" + esc(out) + "</pre>");
        expect(pageLinks(html), command).toEqual([]);
      };
      const replace = (change: Row) => reject({
        next_actions: actions.map((a) => a === action ? { ...action, ...change } : a),
      });
      const i = argv.indexOf("--cursor");
      const attached = [...argv.slice(0, i), "--cursor=" + argv[i + 1], ...argv.slice(i + 2)];
      reject({ next_actions: [...actions, { ...action, command: { ...action.command, argv: attached } }] });
      replace({ requires: "confirmation" });
      replace({ command: { ...action.command, program: "other" } });
      reject({ refusal: { code: 346 } });
      if (frame.world.tenant === null) {
        const [head] = frame.anchor.heads;
        expect(head.cell).toBe("CELL-REG");
        reject({ anchor: { ...frame.anchor, heads: [{ ...head, digest: "0".repeat(64) }] } });
        reject({ anchor: { ...frame.anchor, heads: [head, head] } });
      }
    }
    expect(data(run("ledger verify --json"))).toEqual(before);
  }, 60_000);
  test("robot-docs pages cover every active refusal and keep the retired codes separate", () => {
    const rows = registry("refusals").refusal as Row[];
    const codes = (status: string) => rows.filter((r) => r.status === status).map((r) => r.id).sort();
    const active = codes("active");
    const retired = codes("tombstoned");
    const c = company();
    const run = (s: string) => c.fdcare(s.split(" "));
    const before = data(run("ledger verify --json"));
    const plain = "robot-docs refusals";
    const text = run(plain);
    expect(text.code).toBe(0);
    expect(run(plain + " --cursor 1 --limit 1").out).toBe(text.out);
    expect(pageLinks(entry({ command: plain, run: text }))).toEqual([]);
    for (const [start, limit] of [
      ["robot-docs refusals --json", 30],
      ["--json --limit=1000 --world=sim:W-night -- robot-docs refusals", 45],
      ["robot-docs refusals --cursor=+000 --limit=017 --json", 17],
    ] as const) {
      let command: string = start;
      const seen: string[] = [];
      while (seen.length < active.length) {
        const reply = run(command);
        const page = envelope(reply, command);
        const docs = page.data.robot_docs;
        const ids = (docs.items as Row[]).map((r) => r.id);
        expect(page.page.limit).toBe(limit);
        expect(page.page.cursor).toBe(String(seen.length));
        expect(ids).toEqual(active.slice(seen.length, seen.length + limit));
        expect((docs.tombstones as Row[]).map((r) => r.id)).toEqual(retired);
        expect(docs.active_count).toBe(String(active.length));
        expect(docs.tombstoned_count).toBe(String(retired.length));
        const html = entry({ command, run: reply });
        expect(html).toContain("<pre>" + esc(reply.out) + "</pre>");
        seen.push(...ids);
        const next = pageLinks(html);
        if (seen.length === active.length) {
          expect(page.page.next_cursor).toBeNull();
          expect(next).toEqual([]);
        } else {
          const action = page.next_actions[0].command;
          expect(page.page.next_cursor).toBe(String(seen.length));
          expect(next).toEqual([action.verb + " " + action.argv.join(" ")]);
          command = need(next[0], "next refusal page");
        }
      }
      expect(seen).toEqual(active);
    }
    expect(data(run("ledger verify --json"))).toEqual(before);
  }, 60_000);
  test("a refusal continuation belongs to the topic, registry, offset and exact command", () => {
    const c = company();
    const run = (s: string) => c.fdcare(s.split(" "));
    const command = "robot-docs refusals --cursor=1 --limit=2 --json";
    const reply = run(command);
    const frame = envelope(reply, command);
    const docs = frame.data.robot_docs;
    const action = frame.next_actions[0];
    const show = (patch: Row) => pageLinks(entry({ command, run: { ...reply, out: JSON.stringify({ ...frame, ...patch }) } }));
    expect(show({})).toEqual(["robot-docs refusals --cursor 3 --limit 2 --world sim:W-night --json"]);
    for (const change of [
      { topic: "guide" }, { page_offset: "0" }, { active_count: "3" }, { page_count: "3" },
      { items: [docs.items[0], docs.items[0]] }, { items: [null, null] },
      { refusals_digest: docs.families_digest }, { tombstoned_count: "0" },
    ]) expect(show({ data: { robot_docs: { ...docs, ...change } } })).toEqual([]);
    for (const patch of [
      { anchor: null }, { world: { ...frame.world, instance: "W-other" } }, { world: { ...frame.world, tenant: "operator-night" } },
      { page: { ...frame.page, cursor: "0" } }, { page: { ...frame.page, next_cursor: "4" } },
      { next_actions: [action, action] }, { next_actions: [] }, { next_actions: [{ ...action, requires: "confirmation" }] },
      ...["guide", "refusals --extra"].map((topic) => ({ next_actions: [{ ...action, command: { ...action.command,
        argv: [topic, ...action.command.argv.slice(1)] } }] })),
    ]) expect(show(patch)).toEqual([]);
    for (const request of [command.replace("refusals", "guide"), command.replace("=2", "=1"),
      command + " --cursor 1", command + " --repo frankensim", command + " --world=sim:W-other"]) {
      expect(pageLinks(entry({ command: request, run: reply }))).toEqual([]);
    }
    expect(pageLinks(entry({ command, run: { ...reply, code: 2 } }))).toEqual([]);
    for (const query of ["--limit 0", "--cursor -1", "--cursor 99999"]) {
      const request = "robot-docs refusals --json " + query;
      expect(pageLinks(entry({ command: request, run: run(request) }))).toEqual([]);
    }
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
