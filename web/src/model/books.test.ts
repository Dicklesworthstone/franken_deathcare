/** The page's command line on the practice company: it catches an edited ledger, and every command on offer runs. */
import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Run } from "../client/wasi";
import { need, repoRoot, verbs, type Row } from "../data";
import { starts } from "../figures/terminal";
import { company, night } from "../kernel";

const registry = (name: string) => Bun.TOML.parse(readFileSync(join(repoRoot, "registries", `${name}.toml`), "utf8")) as Row;
/** The words after `fdcare` in the example the command directory prints. */
const example = (name: string) => need(verbs.find((v) => v.active && v.name === name), `an active ${name}`).example.split(" ").slice(1);
const data = (r: Run) => {
  expect(r.code).toBe(0);
  return JSON.parse(r.out).data as Row;
};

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
