/** What comes back when a buyer cancels a prepaid funeral in Texas, computed by the project's law kernel and drawn as a flow. */
import { $, $$, dollars, kernel, pendingResult, range, seg } from "./lib";

export interface State {
  /** Dollars. */
  price: number;
  plan: "full" | "parts";
  earnings: number;
  cancel: "first-year" | "standard" | "seller";
}
export const initial: State = { price: 10000, plan: "parts", earnings: 0, cancel: "first-year" };
/** Cents. */
export interface Answer {
  paid: number;
  retained: number;
  deposited: number;
  refund: number;
  fromTrust: number;
  fromSeller: number;
  digest: string;
  schedule: { paid: number; retained: number; deposited: number }[];
}
/** Three installments of 10%, 5% and 5% of the price, or all of it at once. */
export const request = (s: State) => {
  const price = s.price * 100;
  return { op: "texas", price, payments: s.plan === "full" ? [price] : [price / 10, price / 20, price / 20], earnings: s.earnings * 100, cancel: s.cancel };
};

interface Box {
  x: number;
  top: number;
  size: number;
}
/** A band from the right edge of one box to the left edge of another. */
function ribbon(a: Box, b: Box, from: number, to: number, size: number, tone: string) {
  if (size <= 0) return "";
  const [x0, x1, y0, y1] = [a.x + 1.6, b.x, a.top + from, b.top + to];
  const mid = (x0 + x1) / 2;
  return `<path class="${tone}" d="M${x0} ${y0}C${mid} ${y0} ${mid} ${y1} ${x1} ${y1}V${y1 + size}C${mid} ${y1 + size} ${mid} ${y0 + size} ${x0} ${y0 + size}Z"/>`;
}

export function view(s: State, r: Answer) {
  const earned = s.earnings * 100;
  const inTrust = r.deposited + earned;
  const left = r.retained - r.fromSeller;
  const stays = inTrust - r.fromTrust;
  // Only the buyer's share of earnings goes toward the first-year floor.
  // Take it from the actual payout so the kernel owns the split and rounding.
  const share = r.fromTrust - r.deposited;
  const source = !earned ? "from deposits" : share === earned
    ? `including all ${dollars(share)} in earnings`
    : `including ${dollars(share)} of the ${dollars(earned)} earned`;
  const payout = `The trust pays ${dollars(r.fromTrust)} ${source}.`;
  const why = payout + " " + {
    "first-year": r.fromSeller
      ? `The seller adds ${dollars(r.fromSeller)} to reach the first-year minimum of ${dollars(r.refund)} (90% of payments).`
      : "That covers the first-year minimum of 90% of payments. The seller pays nothing toward the refund.",
    standard: "After the first year, the buyer receives the deposits and half the earnings.",
    seller: `The seller requested cancellation and returns the ${dollars(r.fromSeller)} held back. The buyer gets every payment and all earnings.`,
  }[s.cancel];
  const description = `${dollars(r.paid)} paid. The seller initially held back ${dollars(r.retained)} and deposited ${dollars(r.deposited)}. With ${dollars(earned)} in earnings, the trust balance is ${dollars(inTrust)}. The refund is ${dollars(r.refund)}. The trust pays ${dollars(r.fromTrust)} and the seller pays ${dollars(r.fromSeller)}. The seller retains ${dollars(left)} of the payments. Earnings outside the refund total ${dollars(stays)}.`;

  // Center each stack. At most three destinations share 52 units of flow
  // and two 14-unit label gaps. Leave room for the last label on a phone.
  const gap = 14;
  const scale = 52 / (r.paid + earned);
  const h = (v: number) => v * scale;
  const paid: Box = { x: 0, top: 22, size: h(r.paid) };
  const earnings: Box = { x: 0, top: paid.top + paid.size + gap, size: h(earned) };
  const seller: Box = { x: 46, top: 15, size: h(r.retained) };
  const trust: Box = { x: 46, top: 15 + seller.size + 19, size: h(inTrust) };
  const gaps = Number(left > 0) + Number(stays > 0);
  const refund: Box = { x: 98.4, top: 20 - gaps * gap / 2, size: h(r.refund) };
  const kept: Box = { x: 98.4, top: refund.top + refund.size + gap, size: h(left) };
  const rest: Box = { x: 98.4, top: kept.top + (left ? kept.size + gap : 0), size: h(stays) };
  const box = (b: Box, tone: string) => (b.size > 0 ? `<rect class="${tone}" x="${b.x}" y="${b.top}" width="1.6" height="${b.size}" rx=".4"/>` : "");
  const label = (b: Box, at: "l" | "m" | "r", name: string, value: number, tone: string) => `<p class="${at} ${tone}" style="top:${b.top}%"><span>${name}</span><b>${dollars(value)}</b></p>`;
  return `<div class="sankey"><svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="${description}">
${ribbon(paid, seller, 0, 0, seller.size, "keep")}${ribbon(paid, trust, seller.size, 0, h(r.deposited), "trust")}${ribbon(earnings, trust, 0, h(r.deposited), earnings.size, "trust")}
${ribbon(seller, refund, 0, 0, h(r.fromSeller), "keep back")}${ribbon(trust, refund, 0, h(r.fromSeller), h(r.fromTrust), "trust back")}${left ? ribbon(seller, kept, h(r.fromSeller), 0, kept.size, "keep rest") : ""}${ribbon(trust, rest, h(r.fromTrust), 0, rest.size, "trust rest")}
${box(paid, "paid")}${box(earnings, "trust")}${box(seller, "keep")}${box(trust, "trust")}${box(refund, "refund")}${box(kept, "keep")}${box(rest, "trust")}</svg>
${label(paid, "l", "Paid so far", r.paid, "")}${earned ? label(earnings, "l", "Earnings", earned, "trust") : ""}
${label(seller, "m", "Held back", r.retained, "keep")}${label(trust, "m", "Trust balance", inTrust, "trust")}${label(refund, "r", "Refund", r.refund, "refund")}${left ? label(kept, "r", "Seller retains", left, "keep") : ""}${stays > 0 ? label(rest, "r", "Other earnings", stays, "trust") : ""}</div>
<p class="flow-why">${why}</p><p class="flow-proof"><span>Digest of this calculation</span><code>${r.digest.slice(0, 16)}…${r.digest.slice(-8)}</code></p>`;
}

export default async function mount(root: HTMLElement) {
  const out = $(root, "[data-out]");
  const loading = pendingResult(root, kernel(root), "Calculating the refund for this cancellation…");
  const s: State = { ...initial };
  let draw = loading.changed;
  for (const key of ["price", "earnings"] as const)
    range(root, key, (v) => dollars(v * 100), (v) => {
      s[key] = v;
      draw();
    });
  seg(root, "plan", (v) => {
    s.plan = v as State["plan"];
    draw();
  });
  seg(root, "cancel", (v) => {
    s.cancel = v as State["cancel"];
    draw();
  });
  for (const button of $$<HTMLButtonElement>(root, "[data-seg] button")) button.disabled = false;
  const ask = await loading.ready;
  draw = () => {
    out.innerHTML = view(s, ask<Answer>(request(s)));
  };
  draw();
}
