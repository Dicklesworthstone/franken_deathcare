/** The practice company the page runs: the same night every time, moves that only change the record when they should. */
import { describe, expect, setDefaultTimeout, test } from "bun:test";
import { treemap } from "../chapters/inside";
import { refusal } from "../data";
import { view } from "../figures/shift";
import { company, night } from "../kernel";
import { moment } from "../scene/night";
import { explain, happened, matchedReplay, minute, moves, NIGHT, people, shiftDeadlines, trips } from "./shift";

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
  test("the wrong tag holds bay 3 from the reading, a minute before the review opens", () => {
    const { entries } = night;
    const drives = trips(entries);
    const reading = entries.find((e) => e.id === "scan-1003")!;
    const review = entries.find((e) => e.id === "mismatch-1003")!;
    expect([minute(reading), minute(review)]).toEqual([495, 496]);
    expect(people(entries, minute(reading)).find((p) => p.id === "1003")?.mismatch).toBe(true);
    for (const now of [494, 495, 495.99, 496, 495, 494]) {
      const all = people(entries, now);
      expect(all.find((p) => p.id === "1003")).toMatchObject({
        spot: 3, mismatch: now >= 495, identityReview: now >= 496, checked: false,
      });
      expect(all.filter((p) => p.id !== "1003" && (p.mismatch || p.identityReview))).toEqual([]);
      const frame = moment(entries, drives, now);
      expect(frame.live.occupied).toBe(3);
      expect(frame.pins.find(([place]) => place === "cooler")?.slice(3)).toEqual([
        now >= 495 ? "Cooler · bay 3 on hold" : "Cooler", "Full, 1 waiting outside",
      ]);
    }
    const beforeReview = entries.filter((e) => minute(e) <= minute(reading));
    expect(view({ entries: beforeReview }, [], {})).toContain("Wrong tag seen at the bay");
    expect(view(night, [], {})).toContain("Tag mismatch under review");
    expect(people(entries).find((p) => p.id === "1001")).toMatchObject({ checked: true, mismatch: false, identityReview: false });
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
  test("a refused release leaves both identity holds and the cooler intact", () => {
    const c = company();
    const head = () => {
      const r = c.fdcare(["ledger", "head"]);
      expect(r.code).toBe(0);
      return r.out;
    };
    const before = head();
    const refused = c.move("release-1003");
    expect(refused).toMatchObject({ ok: false, code: 129 });
    expect(people([...c.night.entries, refused])).toEqual(people(c.night.entries));
    const html = view(c.night, [refused], {}, refused.id, refused);
    expect(html).toContain("Tag mismatch under review");
    expect(html).toContain("resolve the identity report, then verify the tag again");
    expect(head()).toBe(before);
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
  test("only the latest accepted storage move opens its original receipt", () => {
    const c = company();
    const history = [c.move("cool-1004")];
    const show = (id?: string) => view(c.night, history, {}, id);
    expect(history[0]).toMatchObject({ ok: false, code: 123 });
    expect(show()).not.toContain("data-receipt");
    const release = c.move("release-1001");
    const placed = c.move("cool-1004");
    const signed = c.move("countersign-1005");
    expect([release, placed, signed].every((e) => e.ok)).toBe(true);
    history.push(release, placed, signed, c.move("release-1002"));
    const prior = show(placed.id);
    expect(prior).toContain("View 1004’s entry #38");
    expect(prior).toContain("6:00 am");
    expect(prior).toContain(`title="${placed.digest}"`);
    expect(prior).not.toContain("View 1004’s entry #39");
    expect(prior).not.toContain("On the record, entry");
    const later = c.move("late-1004");
    const backdated = c.move("cool-1004");
    expect(later.ok).toBe(true);
    expect(backdated).toMatchObject({ ok: false, code: 120 });
    history.push(later, backdated);
    const next = show(later.id);
    expect(next).not.toContain("View 1004’s entry #38");
    expect(next).toContain("View 1004’s entry #40");
    expect(next).toContain("7:00 am the next day");
    expect(next).toContain(`title="${later.digest}"`);
    expect(next).toContain("Squeeze 1004 into the cooler");
    expect(view(c.night, history, {}, backdated.id, backdated)).toContain("Refusal 120");
    expect(view(c.night, [], {})).not.toContain("data-receipt");
  });
  test("the attempt list keeps refusals in order without giving them ledger positions", () => {
    const c = company();
    const before = c.fdcare(["ledger", "verify", "--json"]).out;
    expect(view(c.night, undefined, {})).not.toContain("data-rerun");
    expect(view(c.night, [], {})).not.toContain("data-rerun");
    const done = ["release-1003", "late-1004", "release-1003"].map((id) => c.move(id));
    expect(c.fdcare(["ledger", "verify", "--json"]).out).toBe(before);
    const first = view(c.night, done, {});
    expect(first).toContain("3 attempts");
    expect(first).toContain("36 accepted events");
    expect(first).toContain("data-rerun");
    expect(first).toMatch(/Refused 129.*Refused 122.*Refused 129/s);
    done.push(c.move("release-1001"), c.move("release-1001"), c.move("cool-1004"));
    const after = view(c.night, done, {});
    expect(after).toContain("6 attempts");
    expect(after).toContain("38 accepted events");
    expect(after).toMatch(/Recorded #37.*Refused 120.*Recorded #38/s);
    expect(after.match(/data-link="/g)).toHaveLength(38);
    expect(after.match(/data-move="/g)).toHaveLength(moves.length);
  });
  test("replaying attempts reproduces the writer, the journal and even the order of refusals", () => {
    const c = company();
    const read = () => c.fdcare(["ledger", "verify", "--json"]).out;
    const check = (ids: string[], recorded: number) => {
      c.restart();
      const attempts = ids.map((id) => c.move(id));
      const ledger = read();
      const initial = c.night;
      const replay = c.replayAttempts();
      expect(replay.verified).toBe(ledger);
      expect(read()).toBe(ledger);
      expect(c.night).toBe(initial);
      expect(replay.night).not.toBe(initial);
      expect(matchedReplay(initial, attempts, replay)).toEqual({
        recorded, refused: ids.length - recorded, records: initial.records + recorded * 2,
      });
      expect(c.fdcare(["replay", initial.cert]).out).toContain(initial.output);
      return { attempts, replay };
    };
    const path = ["release-1001", "cool-1004", "late-1004", "countersign-1005"];
    const straight = check(path, 4);
    const retry = check(["release-1003", "late-1004", ...path], 4);
    const refused = check(["release-1003", "release-1002"], 0);
    const reversed = check(["release-1002", "release-1003"], 0);
    const placed = check(["release-1001", "countersign-1005"], 2);
    const signed = check(["countersign-1005", "release-1001"], 2);
    expect(straight.replay.verified).toBe(retry.replay.verified);
    expect(refused.replay.verified).toBe(reversed.replay.verified);
    expect(placed.replay.verified).not.toBe(signed.replay.verified);
    for (const [left, right] of [[straight, retry], [refused, reversed], [placed, signed]] as const) {
      expect(matchedReplay(night, left.attempts, right.replay)).toBeUndefined();
      expect(matchedReplay(night, right.attempts, left.replay)).toBeUndefined();
    }
    expect(matchedReplay(night, signed.attempts, { ...signed.replay, verified: placed.replay.verified })).toBeUndefined();
    expect(matchedReplay(night, signed.attempts, { ...signed.replay, verified: "" })).toBeUndefined();
    expect(matchedReplay({ ...night, cert: night.output }, signed.attempts, signed.replay)).toBeUndefined();
    expect(matchedReplay(night, [], signed.replay)).toBeUndefined();

    const repeated = check(["release-1001", "release-1001", "release-1001"], 1);
    expect(repeated.attempts.map((e) => e.code)).toEqual([undefined, 120, 120]);
    const altered = structuredClone(repeated.attempts);
    altered[1]!.code = 122;
    expect(matchedReplay(night, altered, repeated.replay)).toBeUndefined();
    const changedReceipt = structuredClone(retry.attempts);
    changedReceipt[2]!.commit!.cell.digest = night.output;
    expect(matchedReplay(night, changedReceipt, retry.replay)).toBeUndefined();
  });

  test("an isolated replay leaves byte edits alone and starts over after a restart", () => {
    const c = company();
    expect(() => c.replayAttempts()).toThrow("Try a move first");
    const steps = [c.move("release-1003"), c.move("countersign-1005")];
    const ledger = c.fdcare(["ledger", "verify", "--json"]).out;
    const clean = c.peek();
    const edited = c.flip(clean.from);
    expect(() => c.replayAttempts()).toThrow("undo any byte edits");
    expect(c.peek()).toEqual(edited);
    expect(c.mend()).toEqual(clean);
    expect(matchedReplay(c.night, steps, c.replayAttempts())).toMatchObject({ recorded: 1, refused: 1 });
    expect(c.fdcare(["ledger", "verify", "--json"]).out).toBe(ledger);
    c.restart();
    expect(() => c.replayAttempts()).toThrow("Try a move first");
    expect(matchedReplay(c.night, [c.move("release-1002")], c.replayAttempts())).toMatchObject({ recorded: 0, refused: 1 });
  });
  test("the board shows elapsed time at the latest accepted move, including while a signature is missing", () => {
    const c = company();
    const history = [c.move("late-1004")];
    const screen = (id?: string) => view(c.night, history, {}, id);
    expect(history[0]?.code).toBe(122);
    expect(screen()).toContain('<p class="shift-at"><b>6:00 am</b>');
    expect(screen()).toContain("Out of the cooler 4 h 55 min");
    history.push(c.move("release-1001"), c.move("cool-1004"), c.move("late-1004"));
    expect(history.slice(1).every((e) => e.ok)).toBe(true);
    for (const html of [screen(), screen("late-1004")]) {
      expect(html).toContain('<p class="shift-at"><b>7:00 am</b>');
      expect(html).toContain("Next day");
      expect(html).toContain("One signature of two");
      expect(html).toContain("25 h 40 min");
    }
    const signed = c.move("countersign-1005");
    expect(signed.ok).toBe(true);
    history.push(signed, c.move("cool-1004"));
    expect(screen()).toContain('<p class="shift-at"><b>7:00 am</b>');
    expect(screen()).toContain("Out of the cooler 25 h 40 min");
    expect(screen()).not.toContain("One signature of two");
    c.restart();
    expect(view(c.night, [], {})).not.toContain("25 h 40 min");
  });
  test("the case board separates holding estimates from transfer deadlines on this shift", () => {
    const c = company();
    const history: ReturnType<typeof c.move>[] = [];
    const read = () => c.fdcare(["case", "board", "--focus", "clocks", "--json"]);
    const rows = () => shiftDeadlines(read(), c.night, history);
    const verify = () => c.fdcare(["ledger", "verify", "--json"]).out;
    const initial = [
      { id: "1005", label: "Countersignature", minutes: 15 },
      { id: "1004", label: "Holding estimate", minutes: 1145 },
      { id: "1005", label: "Holding estimate", minutes: 1400 },
    ];
    const start = verify();
    const before = read();
    expect(rows()).toEqual(initial);
    expect(verify()).toBe(start);
    history.push(c.move("late-1004"));
    expect(history[0]?.code).toBe(122);
    expect(rows()).toEqual(initial);
    history.push(c.move("release-1001"));
    expect(rows()).toEqual(initial);
    // Same read time, but the signed history and the released history
    // each have a different 74th record.
    const other = company();
    const signed = other.move("countersign-1005");
    expect(signed.ok).toBe(true);
    expect(shiftDeadlines(read(), other.night, [signed])).toBeUndefined();
    expect(shiftDeadlines(before, c.night, history)).toBeUndefined();
    history.push(c.move("cool-1004"));
    expect(rows()).toEqual(initial.filter((row) => row.id === "1005"));
    history.push(c.move("late-1004"));
    const late = [
      { id: "1005", label: "Countersignature", minutes: -1485 },
      { id: "1005", label: "Holding estimate", minutes: -100 },
    ];
    expect(rows()).toEqual(late);
    const old = read();
    history.push(c.move("countersign-1005"));
    expect(rows()).toEqual(late.slice(1));
    expect(shiftDeadlines(old, c.night, history)).toBeUndefined();
    const intact = verify();
    c.flip(c.peek().from);
    expect(read().code).toBe(8);
    expect(rows()).toBeUndefined();
    c.mend();
    expect(rows()).toEqual(late.slice(1));
    expect(verify()).toBe(intact);
    c.restart();
    expect(shiftDeadlines(read(), c.night, [])).toEqual(initial);
    expect(verify()).toBe(start);
  });
  test("a partial, contradictory or unbound clock reply cannot replace the current board", () => {
    const c = company();
    const run = c.fdcare(["case", "board", "--focus", "clocks", "--json"]);
    expect(run.code).toBe(0);
    const frame = JSON.parse(run.out);
    const { anchor, data: { board }, deadlines } = frame;
    const bad = [
      { verb: "case show" }, { status: "degraded" }, { exit: 8 }, { refusal: {} },
      { world: { ...frame.world, tenant: "other" } }, { page: {} },
      { anchor: { ...anchor, heads: anchor.heads.slice(1) } },
      { anchor: { ...anchor, as_of: "2026-12-03T13:00:00Z" } },
      { data: { board: { ...board, focus: "custody" } } },
      { data: { board: { ...board, past_due_clocks: "1" } } },
      { deadlines: deadlines.slice(0, 2) },
      { deadlines: [deadlines[0], deadlines[1], deadlines[1]] },
      { deadlines: [deadlines[0], deadlines[1], { ...deadlines[2], state: "Known" }] },
      { deadlines: [deadlines[0], deadlines[1], { ...deadlines[2], due: "unknown" }] },
    ];
    for (const patch of bad) {
      const out = JSON.stringify({ ...frame, ...patch });
      expect(shiftDeadlines({ ...run, out }, c.night, [])).toBeUndefined();
    }
    expect(shiftDeadlines({ ...run, out: run.out.slice(0, 90) }, c.night, [])).toBeUndefined();
    expect(shiftDeadlines({ ...run, code: 8 }, c.night, [])).toBeUndefined();
    expect(shiftDeadlines(run, c.night, [])).toHaveLength(3);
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
