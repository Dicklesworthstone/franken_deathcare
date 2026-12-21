/** The Texas preneed arithmetic as a flow: what the seller keeps, what goes to trust, and what comes back on cancellation. */
import { dollars, preneed, type Cancel, type Edition, type Ratio } from "../model/preneed";
import { $, embedded, range, seg } from "./lib";

/** BigInt has no JSON form, so ratios travel as strings. */
export type Wire = Record<keyof Edition, [string, string]>;
export const pack = (e: Edition): Wire => Object.fromEntries(Object.entries(e).map(([k, [n, d]]) => [k, [String(n), String(d)]])) as Wire;
const unpack = (w: Wire): Edition => Object.fromEntries(Object.entries(w).map(([k, [n, d]]) => [k, [BigInt(n), BigInt(d)] as Ratio])) as unknown as Edition;

export interface State {
  price: number;
  plan: "full" | "parts";
  earnings: number;
  cancel: Cancel;
}
export const initial: State = { price: 10000, plan: "parts", earnings: 0, cancel: "first-year" };
/** Three installments of 10%, 5% and 5% of the price, as in the edition's own first-year test. */
export const paymentsFor = (s: State) => {
  const price = BigInt(s.price) * 100n;
  return s.plan === "full" ? [price] : [price / 10n, price / 20n, price / 20n];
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

export function view(s: State, e: Edition) {
  const earned = BigInt(s.earnings) * 100n;
  const r = preneed(BigInt(s.price) * 100n, paymentsFor(s), earned, s.cancel, e);
  const why = {
    "first-year": r.fromSeller
      ? "The first-year floor is 90% of what was paid. The trust holds less than that, so the seller makes up the rest."
      : "The trust already holds at least 90% of what was paid.",
    later: "The buyer gets back what was deposited and half of what it earned.",
    seller: "The seller asked for the cancellation, so the buyer gets back everything paid and everything earned.",
  }[s.cancel];

  // Heights are shares of a 100-unit picture; the most money there is takes 62 of them.
  const scale = 62 / Number(r.paid + earned);
  const h = (v: bigint) => Number(v) * scale;
  const inTrust = r.deposited + earned;
  const paid: Box = { x: 0, top: 22, size: h(r.paid) };
  const seller: Box = { x: 46, top: 15, size: h(r.retained) };
  const trust: Box = { x: 46, top: 15 + seller.size + 19, size: h(inTrust) };
  const refund: Box = { x: 98.4, top: 15, size: h(r.refund) };
  const left = r.retained - r.fromSeller;
  const stays = inTrust - r.fromTrust;
  const kept: Box = { x: 98.4, top: refund.top + refund.size + 17, size: h(left > 0n ? left : 0n) };
  const rest: Box = { x: 98.4, top: kept.top + (left > 0n ? kept.size + 15 : 0), size: h(stays) };
  const box = (b: Box, tone: string) => (b.size > 0 ? `<rect class="${tone}" x="${b.x}" y="${b.top}" width="1.6" height="${b.size}" rx=".4"/>` : "");
  const label = (b: Box, at: "l" | "m" | "r", name: string, value: bigint, tone: string) =>
    `<p class="${at} ${tone}" style="top:${b.top}%"><span>${name}</span><b>${dollars(value)}</b></p>`;
  return `<div class="sankey"><svg viewBox="0 0 100 100" preserveAspectRatio="none" role="img" aria-label="${dollars(r.paid)} paid. The seller keeps ${dollars(r.retained)} and ${dollars(r.deposited)} goes to trust. The refund is ${dollars(r.refund)}: ${dollars(r.fromTrust)} from the trust and ${dollars(r.fromSeller)} from the seller.">
${ribbon(paid, seller, 0, 0, seller.size, "keep")}${ribbon(paid, trust, seller.size, 0, h(r.deposited), "trust")}${ribbon(seller, refund, 0, 0, h(r.fromSeller), "keep back")}${ribbon(trust, refund, 0, h(r.fromSeller), h(r.fromTrust), "trust back")}${left > 0n ? ribbon(seller, kept, h(r.fromSeller), 0, kept.size, "keep rest") : ""}${ribbon(trust, rest, h(r.fromTrust), 0, rest.size, "trust rest")}
${box(paid, "paid")}${box(seller, "keep")}${box(trust, "trust")}${box(refund, "refund")}${box(kept, "keep")}${box(rest, "trust")}</svg>
${label(paid, "l", "Paid so far", r.paid, "")}${label(seller, "m", "Seller keeps", r.retained, "keep")}${label(trust, "m", earned ? "In trust, with earnings" : "To trust in 30 days", inTrust, "trust")}${label(refund, "r", "Refund on canceling", r.refund, "refund")}${left > 0n ? label(kept, "r", "Left with the seller", left, "keep") : ""}${stays > 0n ? label(rest, "r", "Left in the trust", stays, "trust") : ""}</div>
<p class="flow-why">${why}</p>
<table class="sched"><caption>Each payment</caption><thead><tr><th scope="col">Payment</th><th scope="col">Paid</th><th scope="col">Kept</th><th scope="col">To trust</th></tr></thead><tbody>${r.payments
    .map((p, i) => `<tr><th scope="row">${i + 1}</th><td>${dollars(p.paid)}</td><td>${dollars(p.retained)}</td><td>${dollars(p.deposited)}</td></tr>`)
    .join("")}</tbody></table>`;
}

export default function mount(root: HTMLElement) {
  const edition = unpack(embedded<Wire>(root, "edition"));
  const s: State = { ...initial };
  const out = $(root, "[data-out]");
  const draw = () => {
    out.innerHTML = view(s, edition);
  };
  const money = (v: number) => `$${v.toLocaleString("en-US")}`;
  range(root, "price", money, (v) => {
    s.price = v;
    draw();
  });
  range(root, "earnings", money, (v) => {
    s.earnings = v;
    draw();
  });
  seg(root, "plan", (v) => {
    s.plan = v as State["plan"];
    draw();
  });
  seg(root, "cancel", (v) => {
    s.cancel = v as Cancel;
    draw();
  });
}
