/**
 * The Texas preneed trust arithmetic, ported from crates/fdcare-law/src/kernel.rs: whole cents, exact
 * fractions, half-even rounding. The parameters come from the edition file, never from this module.
 */
export type Ratio = [num: bigint, den: bigint];
export interface Edition {
  cap: Ratio;
  perPayment: Ratio;
  floor: Ratio;
  purchaserShare: Ratio;
  solicitedShare: Ratio;
}
export type Cancel = "first-year" | "later" | "seller";
export interface Payment {
  paid: bigint;
  retained: bigint;
  deposited: bigint;
}
export interface Result {
  payments: Payment[];
  paid: bigint;
  retained: bigint;
  deposited: bigint;
  cap: bigint;
  refund: bigint;
  fromTrust: bigint;
  fromSeller: bigint;
}

/** `amount × ratio`, rounded half to even. Amounts here are never negative. */
export function times(amount: bigint, [num, den]: Ratio): bigint {
  const n = amount * num;
  const q = n / den;
  const twice = (n % den) * 2n;
  return twice > den || (twice === den && q % 2n === 1n) ? q + 1n : q;
}
const min = (...v: bigint[]) => v.reduce((a, b) => (b < a ? b : a));
const max = (a: bigint, b: bigint) => (a > b ? a : b);

export function preneed(price: bigint, payments: bigint[], earnings: bigint, cancel: Cancel, e: Edition): Result {
  const cap = times(price, e.cap);
  let retained = 0n;
  const rows = payments.map((paid): Payment => {
    const kept = min(times(paid, e.perPayment), cap - retained, paid);
    retained += kept;
    return { paid, retained: kept, deposited: paid - kept };
  });
  const paid = payments.reduce((a, b) => a + b, 0n);
  const deposited = paid - retained;
  const share = times(earnings, cancel === "seller" ? e.solicitedShare : e.purchaserShare);
  const trust = deposited + share;
  const refund = cancel === "seller" ? paid + share : cancel === "first-year" ? max(times(paid, e.floor), trust) : trust;
  const fromTrust = min(refund, trust);
  return { payments: rows, paid, retained, deposited, cap, refund, fromTrust, fromSeller: refund - fromTrust };
}

export const dollars = (cents: bigint) => {
  const whole = (cents / 100n).toLocaleString("en-US");
  const rest = cents % 100n;
  return `$${whole}${rest ? `.${String(rest).padStart(2, "0")}` : ""}`;
};
