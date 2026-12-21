/** The Texas preneed arithmetic: what the seller keeps, what goes to trust, and what comes back on cancellation. */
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
const share = (part: bigint, whole: bigint) => (whole ? Number((part * 10000n) / whole) / 100 : 0);

export function view(s: State, e: Edition) {
  const price = BigInt(s.price) * 100n;
  const r = preneed(price, paymentsFor(s), BigInt(s.earnings) * 100n, s.cancel, e);
  const why = {
    "first-year": r.fromSeller
      ? "The first-year floor is 90% of what was paid. The trust holds less than that, so the seller makes up the rest."
      : "The trust already holds at least 90% of what was paid.",
    later: "The buyer gets back what was deposited and half of what it earned.",
    seller: "When the seller asked for the cancellation, the buyer gets back everything paid and everything earned.",
  }[s.cancel];
  return `<div class="ledger-flow"><div class="flow-row"><p><span>Paid so far</span><b>${dollars(r.paid)}</b></p><div class="bar2" aria-hidden="true"><i class="keep" style="width:${share(r.retained, r.paid)}%"></i><i class="trust" style="width:${share(r.deposited, r.paid)}%"></i></div><ul><li class="keep"><span>Seller keeps</span>${dollars(r.retained)}</li><li class="trust"><span>Goes to trust within 30 days</span>${dollars(r.deposited)}</li></ul></div>
<div class="flow-row refund"><p><span>Refund on canceling</span><b>${dollars(r.refund)}</b></p><div class="bar2" aria-hidden="true"><i class="trust" style="width:${share(r.fromTrust, r.refund)}%"></i><i class="keep" style="width:${share(r.fromSeller, r.refund)}%"></i></div><ul><li class="trust"><span>From the trust</span>${dollars(r.fromTrust)}</li><li class="keep"><span>From the seller</span>${dollars(r.fromSeller)}</li></ul></div>
<p class="flow-why">${why}</p>
<table class="sched"><caption>Each payment</caption><thead><tr><th scope="col">Payment</th><th scope="col">Paid</th><th scope="col">Kept</th><th scope="col">To trust</th></tr></thead><tbody>${r.payments
    .map((p, i) => `<tr><th scope="row">${i + 1}</th><td>${dollars(p.paid)}</td><td>${dollars(p.retained)}</td><td>${dollars(p.deposited)}</td></tr>`)
    .join("")}</tbody></table></div>`;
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
