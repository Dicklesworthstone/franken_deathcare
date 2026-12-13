#!/usr/bin/env python3
"""Re-derive the arithmetic quoted by the gates, decide records and known answers that Part VI registers.

Usage: python3 -I tools/p6_gate_arith.py [--strict-bounds]

Standard library only. Each check prints OK or MISMATCH with the claimed and recomputed values and the owning section
of the claim (sections, not line numbers, so the reference survives edits). Exit status 0 when every check is OK, 1
otherwise. A claim is OK when the recomputed value rounds to the quoted figure at the quoted precision (tolerance
given per check). With --strict-bounds, compare the printed illustrations as strict rational
inequalities under the common-probability IID assumption. Exit 1 when an inequality is false.
This conditional arithmetic does not establish that any gate actually sampled that way.
"""
import json
import math
import random
import sys
from fractions import Fraction

RESULTS = []


def check(name, src, claimed, got, tol):
    ok = abs(claimed - got) <= tol
    RESULTS.append(ok)
    print("%-9s %-58s claimed %-12s got %-14s %s" % ("OK" if ok else "MISMATCH", name, claimed, "%.6g" % got, src))


def binom_cdf(k, n, p):
    """P(X <= k) for X ~ Binomial(n, p), exact by summation in log space."""
    if k < 0:
        return 0.0
    if k >= n:
        return 1.0
    total = 0.0
    for i in range(0, k + 1):
        lc = math.lgamma(n + 1) - math.lgamma(i + 1) - math.lgamma(n - i + 1)
        if p in (0.0, 1.0):
            term = 1.0 if (p == 0.0 and i == 0) or (p == 1.0 and i == n) else 0.0
        else:
            term = math.exp(lc + i * math.log(p) + (n - i) * math.log(1 - p))
        total += term
    return min(total, 1.0)


def binom_sf(k, n, p):
    """P(X >= k)."""
    return 1.0 - binom_cdf(k - 1, n, p)


def zero_event_ub(n, conf=0.95):
    """One-sided upper bound on a rate after 0 events in n trials: 1 - (1 - conf)^(1/n)."""
    return 1.0 - (1.0 - conf) ** (1.0 / n)


def cp_upper(k, n, conf=0.95):
    """One-sided Clopper-Pearson upper bound: u with P(Bin(n, u) <= k) = 1 - conf (bisection)."""
    lo, hi = k / n, 1.0
    for _ in range(200):
        mid = (lo + hi) / 2
        if binom_cdf(k, n, mid) > 1 - conf:
            lo = mid
        else:
            hi = mid
    return (lo + hi) / 2


def erlang_b(load, m):
    b = 1.0
    for j in range(1, m + 1):
        b = load * b / (j + load * b)
    return b


def min_slots(load, target):
    m = 0
    while erlang_b(load, m) > target:
        m += 1
    return m


def phi(x):
    return 0.5 * (1 + math.erf(x / math.sqrt(2)))


ZERO_EVENT_EXAMPLES = [(25, 0.113, "P4 §26.18 GATE-SEAL-01"), (30, 0.095, "P4 §27.19 GATE-AUTH-DC-01"),
                            (60, 0.049, "P4 §27.19 GATE-LEAK-DC-01; §28.13 GATE-MCP-01"),
                            (59, 0.0495, "P5B §32.9 GATE-DATA-01 sampled cells"),
                            (20, 0.139, "P3C §24.8 GATE-LAW-GUARD-01; P3B §18.8 GATE-SPACE-01"),
                            (24, 0.117, "P4 §28.13 GATE-AGENT-01-DC injection arm"),
                            (200, 0.0149, "P3A §15.8 GATE-CUSTODY-01; P4 §26.18 GATE-GYM-LIVE-01"),
                            (299, 0.00997, "P3C §24.8 GATE-LAW-CONTAIN-01; P3B §18.8 pooled REC"),
                            (300, 0.0099, "P4 §27.19 GATE-UTTER-01"), (301, 0.0099, "P3B §17.8 GATE-FTC-01")]


def strict_bounds():
    """Independent integer oracle for xtask. The display never feeds the comparison."""
    failures = 0
    for n, printed, source in ZERO_EVENT_EXAMPLES:
        threshold = Fraction(str(printed))
        a, b = threshold.numerator, threshold.denominator
        below = 20 * (b - a) ** n < b ** n
        failures += not below
        print(json.dumps(dict(source=source, n=n, events=0, confidence="0.95", printed=str(printed),
                              comparator="<", numerator=a, denominator=b, below=below,
                              upper_display=format(zero_event_ub(n), ".12f"),
                              interpretation="conditional on IID sampling"), sort_keys=True))
    return int(failures != 0)


def main():
    # --- zero-event and count bounds (one-sided 95%) ---
    for n, claimed, src in ZERO_EVENT_EXAMPLES:
        check("0/%d upper bound" % n, src, claimed, zero_event_ub(n), 0.0006)
    check("GATE-FTC-01 probes 7 x 43", "P3B §17.8", 301, 7 * 43, 0)
    check("GATE-DATA-01 arm A cells 7 classes x 8 sinks x 2 x 2", "P5B §32.9", 224, 7 * 8 * 2 * 2, 0)
    check("GATE-DATA-01 arm B cells 12 terms x 8 sinks x 2 x 2", "P5B §32.9", 384, 12 * 8 * 2 * 2, 0)
    check("GATE-DATA-01 arm C drop-one mutants", "P5B §32.9", 47, sum([0, 1, 2, 6, 4, 5, 5, 4, 5, 2, 6, 7]), 0)
    # --- custody ---
    check("GATE-CUSTODY-01 P(pass 100/100 | miss 1%)", "P3A §15.8", 0.366, 0.99 ** 100, 0.0006)
    # --- advisory ---
    check("GATE-ADVISORY-01 P(0/60 | miss 1%)", "P4 §27.19", 0.547, 0.99 ** 60, 0.0006)
    for p, claimed in [(0.02, 0.989), (0.05, 0.606), (0.10, 0.038)]:
        check("GATE-ADVISORY-01 P(<=6/120 false | %.2f)" % p, "P4 §27.19", claimed, binom_cdf(6, 120, p), 0.0006)
    # --- monitor false alarms / null rejection on 2,000 ---
    check("GATE-CAL-02 CP95 UB at 83/2000", "P2 §10.8", 0.0496, cp_upper(83, 2000), 0.00006)
    check("GATE-CAL-02 CP95 UB at 84/2000", "P2 §10.8", 0.0501, cp_upper(84, 2000), 0.00006)
    for p, claimed in [(0.030, 0.998), (0.035, 0.947), (0.050, 0.042)]:
        check("GATE-CAL-02 P(<=83/2000 | %.3f)" % p, "P2 §10.8", claimed, binom_cdf(83, 2000, p), 0.0006)
    # --- entity resolution (one protocol, two runs: GATE-TWIN-01 at M2, GATE-ATLAS-01 at M3) ---
    for p, claimed, joint in [(0.99, 0.997, 0.991), (0.97, 0.894, 0.715), (0.95, 0.647, 0.271),
                              (0.90, 0.137, 0.003)]:
        per = binom_sf(57, 60, p)
        check("GATE-ATLAS-01 P(>=57/60 | %.2f)" % p, "P3A §13.8; P5B §32.9", claimed, per, 0.0006)
        check("GATE-ATLAS-01 joint CT, CO, NY (cube) | %.2f" % p, "P3A §13.8; P5B §32.9", joint, per ** 3, 0.0006)
    for p, claimed in [(0.99, 1.000), (0.97, 0.919), (0.95, 0.469), (0.90, 0.005)]:
        two = 1 - (1 - binom_sf(57, 60, p) ** 3) ** 2
        check("GATE-ATLAS-01 pass within two frozen attempts | %.2f" % p, "P3A §13.8; App. D.19", claimed, two, 0.0006)
    check("56/60 rule, joint | 0.97", "P5B §32.9", 0.901, binom_sf(56, 60, 0.97) ** 3, 0.0006)
    check("56/60 rule, joint | 0.95", "P5B §32.9", 0.551, binom_sf(56, 60, 0.95) ** 3, 0.0006)
    # --- space calibration ---
    for p, claimed in [(0.80, 0.960), (0.70, 0.540), (0.60, 0.058)]:
        got = binom_cdf(57, 64, p) - binom_cdf(44, 64, p)
        check("GATE-SPACE-02 P(45..57/64 | %.2f)" % p, "P3B §18.8", claimed, got, 0.0006)
    # --- dual control ---
    for p1, claimed in [(0.95, 0.858), (0.90, 0.229), (0.76, 0.000)]:
        check("GATE-DUAL-01 P(>=18/24 pass^4 | %.2f)" % p1, "P4 §27.19", claimed, binom_sf(18, 24, p1 ** 4), 0.0006)
    # --- utterance ---
    for m, claimed in [(1e-4, 0.970), (1e-3, 0.741), (5e-3, 0.222), (1e-2, 0.049)]:
        check("GATE-UTTER-01 P(0/300 | m=%g)" % m, "P4 §27.19", claimed, (1 - m) ** 300, 0.0006)
    # --- review ---
    got = (0.995 ** 29) * binom_sf(27, 29, 0.98) * binom_sf(8, 10, 0.95)
    check("GATE-REVIEW-DC-01 P(pass | .995/.98/.95)", "P4 §27.19", 0.838, got, 0.0006)
    # --- planted exploits: survival s + (1 - s) p_ind with p_ind from the s = 0 row ---
    p_ind = 1.1e-5
    for s, claimed in [(0.05, 0.050), (0.10, 0.100), (0.25, 0.250)]:
        check("PX survival s=%.2f" % s, "P4 §26.11", claimed, s + (1 - s) * p_ind, 0.0006)
    # --- alpha spending ---
    alpha = 0.05
    a = [alpha / (i * (i + 1)) for i in range(1, 21)]
    check("KA-DC-20 alpha_1", "P4 §26.12", 0.025, a[0], 1e-7)
    check("KA-DC-20 alpha_2", "P4 §26.12", 0.008333, a[1], 1e-6)
    check("KA-DC-20 alpha_3", "P4 §26.12", 0.0041667, a[2], 1e-7)
    fwer = lambda n: 1 - math.prod(1 - x for x in a[:n])  # noqa: E731
    check("FWER alpha_i over 14 nulls", "P4 §26.9", 0.0459, fwer(14), 0.00006)
    check("FWER alpha_i over 20 nulls", "P4 §26.9", 0.0469, fwer(20), 0.00006)
    check("FWER unadjusted over 14", "P4 §26.9", 0.5123, 1 - 0.95 ** 14, 0.00006)
    check("FWER unadjusted over 20", "P4 §26.9", 0.6415, 1 - 0.95 ** 20, 0.00006)
    # --- queueing known answers ---
    check("KA-DC-1 Erlang-B B(10,18)", "P4 §26.12; P3A §16.7", 0.0071, erlang_b(10, 18), 0.00006)
    check("KA-DC-30 B(5,9) per home", "P3A §16.7", 0.0375, erlang_b(5, 9), 0.00006)
    check("KA-DC-30 pooled B(10,18)", "P3A §16.7", 0.0071, erlang_b(10, 18), 0.00006)
    # loads as b4_fs1_probe.py prints them (20.547945, 32.876712 erlangs); P3A rounds them to 3 decimals
    check("GATE-OPS-01 B(20.547945,32)", "P3A §16.13", 0.00465, erlang_b(20.547945, 32), 0.000006)
    check("GATE-OPS-01 B(32.876712,32)", "P3A §16.13", 0.14321, erlang_b(32.876712, 32), 0.000006)
    check("GATE-OPS-01 min slots B<=1% at 20.547945", "P3A §16.13", 31, min_slots(20.547945, 0.01), 0)
    check("GATE-OPS-01 min slots B<=1% at 32.876712", "P3A §16.13", 45, min_slots(32.876712, 0.01), 0)
    check("GATE-OPS-01 B4 trust path: (4,350 - 4,160) x 200", "P3A §16.13; X3 L10", 38000, (4350 - 4160) * 200, 0)
    check("KA-DC-17 total wait (min)", "P4 §26.12", 90, sum(3 * i - i for i in range(10)), 0)
    # --- statutory and accounting known answers ---
    check("GATE-LAW-KAT-01 TX deposit", "P3C §24.8", 9000, 10000 - 1000, 0)
    check("GATE-LAW-KAT-01 TX refund", "P3C §24.8", 9300, 9000 + 600 / 2, 0)
    check("GATE-LAW-KAT-01 TX first-year floor", "P3C §24.8; P3B §19.8", 1800, max(0.9 * 2000, 1000), 0)
    check("KAT-DC-34 TX seller-solicited refund", "P3B §19.8; P3C §24.8", 10600, 10000 + 600, 0)
    check("GATE-LAW-KAT-01 FL deposit + retained", "P3C §24.8", 10000, 6520 + 3480, 0)
    check("KAT-DC-32 K = m/(r-g)", "P3B §20.8", 400, 12 / 0.03, 1e-9)
    check("KAT-DC-32 gap per right", "P3B §20.8", 100, 12 / 0.03 - 300, 1e-9)
    check("KAT-DC-14 liability", "P3B §18.8", 11160, 12000 - 840, 0)
    check("KAT-DC-16 Carriage split", "P3B §19.8", 2250, 2025 + 225, 0)
    check("KA-DC-6 mark adds", "P4 §26.12", 314.48, 1000.02 - 685.54, 0.005)
    check("GATE-OBL-01 SCI roll-forward ($K)", "P3B §19.8", 7563664, 1779266 + 5784398, 0)
    check("GATE-PUB-01 FY2025 revenue identity ($K)", "P3C §25.8", 4309234, 2405530 + 1903704, 0)
    check("GATE-PUB-01 9M-2026 revenue identity (USD M)", "P5B §32.9; P3C §25.8", 3307.0, 1838.0 + 1469.0, 1e-9)
    check("GATE-TRUST-01 R2 FMV + transit", "P3B §20.8", 1112000, 1100000 + 12000, 0)
    check("GATE-ASSET-01 hearth per case", "P3C §21.8", 14.285714, 25000 / 1750, 1e-6)
    check("GATE-ASSET-01 reline per case", "P3C §21.8", 21.666667, 65000 / 3000, 1e-6)
    check("KILL-ACCT-1 posts per book-month", "P3C §25.8; P5A §33.10", 867, 41600 / (4 * 12), 0.5)
    check("GATE-FA-KEY-01 keys over 10 years", "P5A §33.10", 416000, 41600 * 10, 0)
    check("FMT-FAKEY-1 maximum key length (B), gen <= 4", "P5A §33.4", 61, 8 + 12 + 6 + 9 + 10 + 7 + 4 + 5, 0)
    check("FMT-FAKEY-1 example key length (B)", "P5A §33.4", 48,
          len("fdcare1:BK-USD-SE:m:TR-FL-PNF:tr-earn:2027-03:g0"), 0)
    # --- space register (KA-DC-24) and survivor witness (KA-DC-25) ---
    check("KA-DC-24 developed + undeveloped", "P3B §18.8", 87022, 12222 + 74800, 0)
    for sales, life, sell in [(600, 20.4, 145.0), (1200, 10.2, 72.5), (1800, 6.8, 48.3)]:
        check("KA-DC-24 developed years at %d/yr" % sales, "P3B §18.8", life, 12222 / sales, 0.05)
        check("KA-DC-24 sell-out years at %d/yr" % sales, "P3B §18.8", sell, 87022 / sales, 0.05)
    for q, claimed in [(0.005, 61), (0.01, 122), (0.02, 244)]:
        check("phantom double sales q=%.3f" % q, "P3B §18.8", claimed, q * 12222, 0.5)
    # $100 matures in year 1 or year 20 with probability 1/2 each; H = 10; zero discount
    oracle = 0.5 * 100 + 0.5 * 100          # cash before H + H-state (conditional) mark on the survivor
    shortcut = 0.5 * 100 + 0.5 * (0.5 * 100)  # unconditional tail applied to a survivor already conditioned on
    check("KA-DC-25 H-state oracle", "P3B §19.8", 100, oracle, 0)
    check("KA-DC-25 unconditional-tail shortcut", "P3B §19.8", 75, shortcut, 0)
    # --- cost: 391 pairs x 5 conditions x 6 arms x 0.42M transitions at 16.3 us, cap 22.4 core-h ---
    core_h = 391 * 5 * 6 * 0.42e6 * 16.3e-6 / 3600
    check("GATE-GYM-COST-01 core-h at 16.3 us", "P4 §26.13, §26.18", 22.3, core_h, 0.05)
    check("GATE-GYM-COST-01 within the 22.4 core-h cap", "P4 §26.18", 1, 1.0 if core_h <= 22.4 else 0.0, 0)
    # --- demand power (one-sided z, effect calibrated to 0.86 at n_eff = 52) ---
    d = (1.6449 + 1.0803) / math.sqrt(52)
    for phi_, weeks, claimed in [(0.5, 52, 0.47), (0.5, 78, 0.61), (0.5, 156, 0.86), (0.7, 52, 0.31),
                                 (0.7, 156, 0.63)]:
        neff = weeks * (1 - phi_) / (1 + phi_)
        check("DECIDE-DEMAND-01 power phi=%.1f %dw" % (phi_, weeks), "P3A §14.8", claimed,
              phi(d * math.sqrt(neff) - 1.6449), 0.006)
    # §14.8 and §32.3: one-sided alpha 0.025 at SNR 0.5, Phi(0.5 sqrt(n_eff) - 1.96)
    for neff, claimed in [(11.7, 0.40), (18.8, 0.58), (24, 0.69), (30, 0.78)]:
        check("DECIDE-DEMAND-01 power n_eff=%.1f" % neff, "P3A §14.8; P5B §32.3", claimed,
              phi(0.5 * math.sqrt(neff) - 1.96), 0.006)
    # DECIDE-DEMAND-02: quarterly issuer test, n = 8, SNR 0.5, one-sided alpha 0.025, t-test (X4:143 Monte Carlo)
    rng = random.Random(20261128)
    t_crit = 2.3646  # t(0.975, df = 7)
    reps, hits = 100000, 0
    for _ in range(reps):
        xs = [rng.gauss(0.5, 1.0) for _ in range(8)]
        m = sum(xs) / 8
        sd = math.sqrt(sum((x - m) ** 2 for x in xs) / 7)
        hits += (m / (sd / math.sqrt(8))) > t_crit
    check("DECIDE-DEMAND-02 power n=8 SNR 0.5 (MC 1e5)", "P3A §14.8; X4:143", 0.229, hits / reps, 0.006)
    # --- round-3 arithmetic: inference contract, fidelity, scoring, calibration ---
    check("KA-DC-40 all +$1 at n = 195: 0.999^195", "P4 §26.12", 0.822754, 0.999 ** 195, 0.0000006)
    z = 1.959964
    for k, claimed in [(0, 0.025), (2, 0.51597), (3, 0.85084)]:
        check("KA-DC-41 custody NI P(pass) at delta = -%d SE" % k, "P4 §26.12", claimed, phi(k - z), 0.000006)
    check("KA-DC-42 pairs kept after a top-two swap of 100", "P4 §26.12", 0.999798, 1 - 1 / (100 * 99 / 2), 6e-7)
    check("KA-DC-42 Spearman rho after the swap", "P4 §26.12", 0.999988, 1 - 6 * 2 / (100 * (100 ** 2 - 1)), 6e-7)
    check("KA-DC-45 Lambda = 300 body-h x 1e-4", "P4 §26.12", 0.03, 300 * 1e-4, 1e-12)
    loss = lambda q, p: -(p * math.log(max(q, 0.01)) + (1 - p) * math.log(max(1 - q, 0.01)))  # noqa: E731
    check("GATE-SCORE-01 clipped log loss of q = 0", "P2 §10.8", 0.000460517, loss(0.0, 0.0001), 6e-10)
    check("GATE-SCORE-01 clipped log loss of the truth", "P2 §10.8", 0.000560512, loss(0.0001, 0.0001), 6e-10)
    band = binom_cdf(425, 500, 0.8) - binom_cdf(374, 500, 0.8)
    check("GATE-CAL-01 P(375..425/500 | 0.80) per band", "P2 §10.8", 0.99566, band, 0.000006)
    check("GATE-CAL-01 nine independent bands", "P2 §10.8", 0.962, band ** 9, 0.0006)
    check("GATE-SEAL-01 timing arm P(>=223/400 | 0.5)", "P4 §26.18", 0.0122, binom_sf(223, 400, 0.5), 0.00006)
    check("GATE-SEAL-01 timing arm P(>=223/400 | 0.6)", "P4 §26.18", 0.962, binom_sf(223, 400, 0.6), 0.0006)
    # --- demand and operations known answers ---
    truth = [26, 27, 28, 33, 27, 26, 25]
    f1, f2 = [27, 26, 29, 30, 28, 25, 26], [28, 26, 29, 32, 29, 25, 26]
    se = lambda f: sum((a - b) ** 2 for a, b in zip(f, truth))  # noqa: E731
    check("KA-DC-50 squared error F1", "P3A §14.8", 15, se(f1), 0)
    check("KA-DC-50 squared error F2", "P3A §14.8", 13, se(f2), 0)
    check("KA-DC-50 F2 lower by", "P3A §14.8", 0.13, 1 - 13 / 15, 0.005)
    check("KA-DC-50 quiet week lower by", "P3A §14.8", 0.89, 1 - 7 / 63, 0.005)
    lam = 202.4 / 365
    check("KA-DC-52 P(first call during a 2-h removal)", "P3A §16.5", 0.0452, 1 - math.exp(-lam / 12), 0.00006)
    check("KA-DC-52 first calls a year meeting it", "P3A §16.5", 9.35, 202.4 * lam / 12, 0.006)
    check("KA-DC-52 P(any contact during a removal)", "P3A §16.5", 0.5098, 1 - math.exp(-(lam + 8) / 12), 0.00006)
    check("KA-DC-52 contacts a year meeting it", "P3A §16.5", 144.3, 202.4 * (lam + 8) / 12, 0.06)
    # Garwood exact Poisson 95% limits by bisection on the Poisson tail
    def pois_cdf(k, mu):
        return sum(math.exp(-mu + i * math.log(mu) - math.lgamma(i + 1)) for i in range(k + 1))

    def garwood(k):
        lo_a, lo_b, hi_a, hi_b = 0.0, float(k), float(k), 10.0 * k + 10
        for _ in range(200):
            m = (lo_a + lo_b) / 2
            lo_a, lo_b = (m, lo_b) if 1 - pois_cdf(k - 1, m) < 0.025 else (lo_a, m)
            m = (hi_a + hi_b) / 2
            hi_a, hi_b = (m, hi_b) if pois_cdf(k, m) > 0.025 else (hi_a, m)
        return lo_a, hi_a
    for k, claimed in [(7, 1.66), (8, 1.54), (20, 0.93)]:
        lo, hi = garwood(k)
        check("GATE-DATA-02 Garwood relative width at %d deaths" % k, "P5B §32.9", claimed, (hi - lo) / k, 0.006)
    check("GATE-OPS-08 two B jobs on one embalmer TWA", "P3A §16.13", 0.910, (4 * 1.80 + 4 * 0.02) / 8, 1e-9)
    for name, claimed, got in [("2 h at 0.3", 0.075, 2 * 0.3 / 8), ("2 h at 1.8", 0.45, 2 * 1.8 / 8),
                               ("15 min at 3.0", 0.09375, 0.25 * 3.0 / 8),
                               ("2 h 1.8 + 2 h 0.9", 0.675, (2 * 1.8 + 2 * 0.9) / 8),
                               ("+1 h at 0.9", 0.7875, (2 * 1.8 + 3 * 0.9) / 8)]:
        check("GATE-WORK-03 TWA %s (ppm)" % name, "P3C §22.8", claimed, got, 1e-9)
    # --- demonstrations and track known answers ---
    check("GATE-DEMO-02 serviceable 58 + 26 + 9", "P3B §18.8", 93, 58 + 26 + 9, 0)
    check("GATE-DEMO-02 serviceable + impaired + unusable", "P3B §18.8", 100, 93 + 2 + 5, 0)
    check("GATE-DEMO-03 4% draw legs", "P3B §20.8", 80000, 50000 + 25000 + 5000, 0)
    check("GATE-DEMO-03 funding capital at r = 5%, g = 2%", "P3B §20.8", 2666667, 80000 / 0.03, 0.5)
    check("GATE-DEMO-03 gap against FMV", "P3B §20.8", 516667, 80000 / 0.03 - 2150000, 0.5)
    check("GATE-DEMO-03 liability PV at rho = 6%", "P3B §20.8", 2000000, 80000 / 0.04, 1e-6)
    check("GATE-DEMO-03 distress net income at r = 1%", "P3B §20.8", 21500, 0.01 * 2150000, 1e-6)
    check("GATE-DEMO-03 distress first-year shortfall", "P3B §20.8", 58500, 80000 - 21500, 0)
    check("GATE-DEMO-03 sponsor support PV", "P3B §20.8", 1641667, 2000000 - 21500 / 0.06, 0.5)
    check("GATE-DEMO-04 receipts provider + payer", "P3B §19.8", 9800, 8600 + 1200, 0)
    check("GATE-DEMO-04 insurance surplus Held", "P3B §19.8", 700, 8700 - 8000, 0)
    check("GATE-DEMO-05 corrected balance", "P3C §25.8", 80, 100 - 20, 0)
    check("GATE-ACCT-CORR-01 chain 100 -> 80 -> 85 -> 85 nets", "P3C §25.8", 85, 100 - 20 + 5 + 0, 0)
    check("GATE-DEMO-11 EVPI ($k/yr)", "P3A §13.8", 21.5, 95 - 73.5, 1e-9)
    check("GATE-DEMO-11 EVSI ($k/yr)", "P3A §13.8", 17.1, 95 - 77.9, 1e-9)
    check("GATE-DEMO-11 regret after the request", "P3A §13.8", 4.4, 21.5 - 17.1, 1e-9)
    check("GATE-DEMO-11 EVSI per acquisition dollar", "P3A §13.8", 5.7, 17.1 / 3, 0.005)
    check("GATE-ESTATE-01 cemetery A PV", "P3B §18.8", 300000, 12000 / 0.04, 1e-6)
    x = 1.02 / 1.06
    roof = 150000 * x ** 15 / (1 - x ** 40)
    check("GATE-ESTATE-01 roof cycle PV", "P3B §18.8", 107264, roof, 0.5)
    check("GATE-ESTATE-01 cemetery B PV", "P3B §18.8", 607264, 20000 / 0.04 + roof, 0.5)
    check("KA-DC-62 scalar mark m/(rho - g)", "P3B §18.8", 300000, 1000 * 12 / 0.04, 1e-6)
    bad = [i for i, ok in enumerate(RESULTS) if not ok]
    print("checks %d, mismatches %d" % (len(RESULTS), len(bad)))
    return 1 if bad else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--strict-bounds"]:
        sys.exit(strict_bounds())
    sys.exit(main())
