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
const data = (r: Run) => {
  expect(r.code).toBe(0);
  return JSON.parse(r.out).data as Row;
};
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
