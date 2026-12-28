/** The synthetic trust balance and the buyer's payout are different amounts. */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { bind } from "../client/engine";
import { dollars } from "./lib";
import { initial, request, view, type Answer, type State } from "./preneed";

const ask = bind(new WebAssembly.Module(readFileSync(join(import.meta.dir, "../../wasm/pkg/engine.wasm"))));

function refund(state: State) {
  const result = ask<Answer>(request(state));
  const html = view(state, result);
  const why = html.match(/<p class="flow-why">([^<]+)<\/p>/)?.[1] ?? "";
  const spoken = html.match(/role="img" aria-label="([^"]+)"/)?.[1] ?? "";
  return { result, html, why, spoken };
}

test("a balance above the floor can still need seller funding", () => {
  const { result, html, why, spoken } = refund({ ...initial, earnings: 1000 });
  expect([result.paid, result.retained, result.deposited, result.fromTrust, result.fromSeller, result.refund])
    .toEqual([200000, 100000, 100000, 150000, 30000, 180000]);
  for (const text of [why, spoken]) {
    expect(text).toContain("$1,500");
    expect(text).toContain("$300");
    expect(text).toContain("$1,800");
    expect(text).not.toContain("trust holds less");
  }
  expect(why).toContain("$500");
  expect(html).toContain("Earnings</span><b>$1,000");
  expect(html).toContain("Trust balance</span><b>$2,000");
  expect(html).toContain("Seller retains</span><b>$700");
  expect(spoken).toContain("$700");
  expect(spoken).not.toContain("seller keeps $1,000");
});

test("the first-year top-up ends when the buyer's share reaches the floor", () => {
  for (const [earnings, payout, seller] of [[0, 1000, 800], [1550, 1775, 25], [1600, 1800, 0], [1650, 1825, 0]] as const) {
    const { result, why } = refund({ ...initial, earnings });
    expect(result.fromTrust).toBe(100 * payout);
    expect(result.fromSeller).toBe(100 * seller);
    expect(why).toContain(dollars(100 * payout));
    expect(why.includes("seller adds")).toBe(seller > 0);
    if (seller) expect(why).toContain(dollars(100 * seller));
  }
});

test("the source labels match the kernel and the full flow fits inside the chart", () => {
  for (const plan of ["parts", "full"] as const) for (const cancel of ["first-year", "standard", "seller"] as const) {
    for (const price of [2000, 10000, 20000]) for (const earnings of [0, 50, 1000, 3000]) {
      const { result: r, why, html, spoken } = refund({ price, plan, cancel, earnings });
      expect(r.fromTrust + r.fromSeller).toBe(r.refund);
      expect(why).toContain(dollars(r.fromTrust));
      expect(spoken).toContain(`refund is ${dollars(r.refund)}`);
      expect(spoken).toContain(`trust pays ${dollars(r.fromTrust)}`);
      expect(spoken).toContain(`seller pays ${dollars(r.fromSeller)}`);
      expect(why.includes("first-year")).toBe(cancel === "first-year");
      if (cancel === "seller") expect(r.fromSeller).toBe(r.retained);
      if (cancel === "standard") expect(r.fromSeller).toBe(0);
      const bars = [...html.matchAll(/<rect [^>]* x="([^"]+)" y="([^"]+)" [^>]*height="([^"]+)"/g)];
      const keeps = Number(r.retained > r.fromSeller);
      const surplus = Number(r.deposited + earnings * 100 > r.fromTrust);
      expect(bars).toHaveLength(4 + Number(earnings > 0) + keeps + surplus);
      expect(html.match(/<path /g)).toHaveLength(3 + Number(earnings > 0) + Number(r.fromSeller > 0) + keeps + surplus);
      const stacks = new Map<string, number>();
      for (const [, x, y, height] of bars) {
        stacks.set(x!, (stacks.get(x!) ?? 0) + Number(height));
        expect(Number(y)).toBeGreaterThanOrEqual(0);
        expect(Number(height)).toBeGreaterThan(0);
        expect(Number(y) + Number(height)).toBeLessThanOrEqual(100);
      }
      expect(stacks.size).toBe(3);
      for (const height of stacks.values()) expect(height).toBeCloseTo(stacks.get("0")!, 9);
    }
  }
});
