/** The practice company the page runs: the same night every time, moves that only change the record when they should. */
import { describe, expect, setDefaultTimeout, test } from "bun:test";
import { treemap } from "../chapters/inside";
import { refusal } from "../data";
import { company, night } from "../kernel";
import { explain, happened, minute, moves, NIGHT, people, trips } from "./shift";

// Each step runs the whole engine, and other work may be sharing the processor.
setDefaultTimeout(60_000);

describe("the night", () => {
  test("is the same from an empty disk, and every entry has words and a digest", () => {
    const again = company().night;
    expect(again.output).toBe(night.output);
    expect(again.entries).toEqual(night.entries);
    for (const e of night.entries) {
      expect(happened[e.id]).toBeDefined();
      expect(e.ok).toBe(true);
      expect(e.digest).toMatch(/^[0-9a-f]{64}$/);
      expect(minute(e)).toBeGreaterThanOrEqual(0);
      expect(minute(e)).toBeLessThanOrEqual(NIGHT);
    }
  });
  test("ends with a full cooler, one person outside it and one between signatures", () => {
    expect(people(night.entries).map((p) => [p.id, p.spot])).toEqual([["1001", 1], ["1002", 2], ["1003", 3], ["1004", "receiving"], ["1005", "between"]]);
  });
  test("never puts a van in two places", () => {
    const all = trips(night.entries);
    expect(all.length).toBe(5);
    for (const a of all) for (const b of all) if (a !== b && a.van === b.van) expect(a.home <= b.out || b.home <= a.out).toBe(true);
  });
});

describe("moves", () => {
  const codes: Record<string, number> = { "swap-1001": 121, "misdirect-1001": 753, "release-1002": 128, "release-1003": 129, "cool-1004": 123, "late-1004": 122, "release-1005": 126, "resell-grave": 134, "raid-care-fund": 142 };
  test("a refused move has the code the page describes, and leaves the ledger as it was", () => {
    const c = company();
    const before = c.fdcare(["ledger", "head"]).out;
    for (const m of moves.filter((x) => codes[x.id])) {
      expect(c.move(m.id)).toMatchObject({ ok: false, code: codes[m.id]! });
      expect(refusal(codes[m.id]!).name.length).toBeGreaterThan(0);
    }
    expect(c.fdcare(["ledger", "head"]).out).toBe(before);
  });
  test("whatever order they come in, the words match the engine's answer", () => {
    const c = company();
    const says = (id: string, before: string[]) => {
      c.restart();
      for (const b of before) expect(c.move(b).ok).toBe(true);
      const e = c.move(id);
      return [e.ok || e.code!, explain(moves.find((m) => m.id === id)!, e)[0]];
    };
    expect(says("swap-1001", ["release-1001"])).toEqual([120, "1001 has already left."]);
    expect(says("release-1005", ["countersign-1005"])).toEqual([124, "The paperwork isn’t there."]);
    expect(says("countersign-1005", ["countersign-1005"])).toEqual([126, "Already signed."]);
    expect(says("cool-1004", ["release-1001"])).toEqual([true, "1004 is in the cooler."]);
    expect(says("late-1004", ["release-1001", "cool-1004"])).toEqual([true, "1004 can wait now."]);
    expect(says("late-1004", ["release-1001"])).toEqual([122, "That’s past 24 hours."]);
  });
  test("a release frees a bay for the person outside, once", () => {
    const c = company();
    expect(c.move("release-1001").ok).toBe(true);
    expect(c.move("release-1001")).toMatchObject({ ok: false, code: 120 });
    expect(c.move("cool-1004").ok).toBe(true);
    expect(c.move("countersign-1005").ok).toBe(true);
    expect(c.fdcare(["ledger", "verify"]).code).toBe(0);
    c.restart();
    expect(c.night.output).toBe(night.output);
    expect(c.move("cool-1004").code).toBe(123);
  });
  test("refusal 120 distinguishes a backdated location from a repeated release", () => {
    const c = company();
    const history = ["release-1001", "cool-1004", "late-1004"].map((id) => c.move(id));
    expect(history.every((e) => e.ok)).toBe(true);
    expect(history.map(minute)).toEqual([NIGHT, NIGHT, NIGHT + 25 * 60]);
    const heads = () => {
      const run = c.fdcare(["ledger", "verify", "--json"]);
      expect(run.code).toBe(0);
      const { anchor, data } = JSON.parse(run.out);
      expect(data.verified).toBe(true);
      expect(anchor.heads).toHaveLength(6);
      return anchor.heads;
    };
    const before = heads();
    const earlier = c.move("cool-1004");
    expect(earlier).toMatchObject({ ok: false, code: 120 });
    expect(earlier.detail).toContain("physical change predates");
    const [title, reason] = explain(moves.find((m) => m.id === earlier.id)!, earlier);
    expect(title).toBe("1004 already has a later record.");
    expect(reason).toContain("7 am tomorrow");
    expect(reason).not.toContain("1001");
    expect(heads()).toEqual(before);
    const repeat = c.move("release-1001");
    expect(repeat).toMatchObject({ ok: false, code: 120 });
    expect(explain(moves.find((m) => m.id === repeat.id)!, repeat)[0]).toBe("1001 has already left.");
    expect(heads()).toEqual(before);
    expect(people([...night.entries, ...history, earlier, repeat]).find((p) => p.id === "1004")?.spot).toBe(1);
  });
});

test("the code map's areas match the numbers behind them", () => {
  const values = [50, 30, 12, 5, 3];
  for (const aspect of [3, 0.6]) {
    const tiles = treemap(values, aspect);
    tiles.forEach((t, i) => expect(t.w * t.h).toBeCloseTo((values[i]! / 100) * 10_000, 6));
  }
});
