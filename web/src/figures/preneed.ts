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
  const why = {
    "first-year": r.fromSeller
      ? "The first-year floor is 90% of what was paid. The trust holds less than that, so the seller makes up the rest."
      : "The trust already holds at least 90% of what was paid.",
    standard: "The buyer gets back what was deposited and half of what it earned.",
    seller: "The seller asked for the cancellation, so the buyer gets back everything paid and everything earned.",
  }[s.cancel];

  // Heights are shares of a 100-unit picture; the most money there is takes 62 of them.
  const scale = 62 / (r.paid + earned);
  const h = (v: number) => v * scale;
  const inTrust = r.deposited + earned;
  const paid: Box = { x: 0, top: 22, size: h(r.paid) };
  const seller: Box = { x: 46, top: 15, size: h(r.retained) };
  const trust: Box = { x: 46, top: 15 + seller.size + 19, size: h(inTrust) };
  const refund: Box = { x: 98.4, top: 15, size: h(r.refund) };
  const left = Math.max(0, r.retained - r.fromSeller);
  const stays = inTrust - r.fromTrust;
  const kept: Box = { x: 98.4, top: refund.top + refund.size + 17, size: h(left) };
  const rest: Box = { x: 98.4, top: kept.top + (left ? kept.size + 15 : 0), size: h(stays) };
  const box = (b: Box, tone: string) => (b.size > 0 ? `<rect class="${tone}" x="${b.x}" y="${b.top}" width="1.6" height="${b.size}" rx=".4"/>` : "");
  const label = (b: Box, at: "l" | "m" | "r", name: string, value: number, tone: string) => `<p class="${at} ${tone}" style="top:${b.top}%"><span>${name}</span><b>${dollars(value)}</b></p>`;
  return `<div class="sankey"><svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="${dollars(r.paid)} paid. The seller keeps ${dollars(r.retained)} and ${dollars(r.deposited)} goes to trust. The refund is ${dollars(r.refund)}: ${dollars(r.fromTrust)} from the trust and ${dollars(r.fromSeller)} from the seller.">
${ribbon(paid, seller, 0, 0, seller.size, "keep")}${ribbon(paid, trust, seller.size, 0, h(r.deposited), "trust")}${ribbon(seller, refund, 0, 0, h(r.fromSeller), "keep back")}${ribbon(trust, refund, 0, h(r.fromSeller), h(r.fromTrust), "trust back")}${left ? ribbon(seller, kept, h(r.fromSeller), 0, kept.size, "keep rest") : ""}${ribbon(trust, rest, h(r.fromTrust), 0, rest.size, "trust rest")}
${box(paid, "paid")}${box(seller, "keep")}${box(trust, "trust")}${box(refund, "refund")}${box(kept, "keep")}${box(rest, "trust")}</svg>
${label(paid, "l", "Paid so far", r.paid, "")}${label(seller, "m", "Seller keeps", r.retained, "keep")}${label(trust, "m", earned ? "In trust, with earnings" : "To trust in 30 days", inTrust, "trust")}${label(refund, "r", "Refund on canceling", r.refund, "refund")}${left ? label(kept, "r", "Left with the seller", left, "keep") : ""}${stays > 0 ? label(rest, "r", "Left in the trust", stays, "trust") : ""}</div>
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
