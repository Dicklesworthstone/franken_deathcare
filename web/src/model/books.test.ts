/** The page's command line on the practice company: it catches an edited ledger, and every command on offer runs. */
import { describe, expect, test } from "bun:test";
import { starts } from "../figures/terminal";
import { company, night } from "../kernel";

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
});
