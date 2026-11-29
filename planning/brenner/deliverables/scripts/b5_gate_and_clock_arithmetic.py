#!/usr/bin/env python3
"""
Pass B5 (PU-5: Wedge, Data, Build Order, Gates, Kill Criteria, Pre-Mortem)
Reproducible quantitative verification script for FrankenDeathcare.

Run with: python3 -I deliverables/scripts/b5_gate_and_clock_arithmetic.py
Uses Python standard library only. Read-only on inputs.
"""

from __future__ import annotations
import csv
import math
from collections import Counter
from pathlib import Path

R6_CSV = Path("/Users/jemanuel/projects/franken_deathcare/planning/research/R6_public_data_catalog.csv")


def norm_cdf(x: float) -> float:
    return 0.5 * (1.0 + math.erf(x / math.sqrt(2.0)))


def norm_ppf(p: float) -> float:
    """Binary search inverse standard normal CDF (accurate to <1e-12)."""
    assert 0.0 < p < 1.0
    lo, hi = -10.0, 10.0
    for _ in range(80):
        mid = 0.5 * (lo + hi)
        if norm_cdf(mid) < p:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def binom_pmf(k: int, n: int, p: float) -> float:
    if p == 0.0:
        return 1.0 if k == 0 else 0.0
    if p == 1.0:
        return 1.0 if k == n else 0.0
    log_c = math.lgamma(n + 1) - math.lgamma(k + 1) - math.lgamma(n - k + 1)
    return math.exp(log_c + k * math.log(p) + (n - k) * math.log(1.0 - p))


def binom_cdf(k: int, n: int, p: float) -> float:
    return sum(binom_pmf(i, n, p) for i in range(0, min(k, n) + 1))


def binom_sf(k_min: int, n: int, p: float) -> float:
    """P(X >= k_min) for X ~ Binomial(n, p)."""
    return sum(binom_pmf(i, n, p) for i in range(max(0, k_min), n + 1))


def cp_upper_zero(n: int, alpha: float = 0.05) -> float:
    """Exact one-sided Clopper-Pearson upper (1 - alpha) bound for 0/n events."""
    return 1.0 - (alpha ** (1.0 / n))


def cp_upper(k: int, n: int, alpha: float = 0.05) -> float:
    """Exact one-sided Clopper-Pearson upper (1 - alpha) bound for k/n events:
    largest p such that P(Bin(n, p) <= k) >= alpha."""
    if k >= n:
        return 1.0
    lo, hi = k / n, 1.0
    for _ in range(60):
        mid = 0.5 * (lo + hi)
        if binom_cdf(k, n, mid) > alpha:
            lo = mid
        else:
            hi = mid
    return 0.5 * (lo + hi)


def audit_r6_catalog() -> None:
    print("=" * 72)
    print("1. R6 PUBLIC DATA CATALOG AUDIT (R6_public_data_catalog.csv)")
    print("=" * 72)
    with R6_CSV.open("r", encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f))
    print(f"Total rows: {len(rows)}")
    tiers = Counter(r["tier"] for r in rows)
    statuses = Counter(r["status"] for r in rows)
    sections = Counter(r["section"] for r in rows)
    roles = Counter()
    for r in rows:
        for tok in r["role"].split(";"):
            tok = tok.strip()
            if tok and tok != "-":
                roles[tok] += 1
    print("By tier:", dict(sorted(tiers.items())))
    print("By status:", dict(sorted(statuses.items())))
    print("By section:", dict(sorted(sections.items())))
    print("By role token:", dict(sorted(roles.items())))

    # Count shippable core (T0+T1) vs ODbL (T1-SA) vs internal (T2) vs excluded (T3)
    verified_t0_t1 = [r for r in rows if r["tier"] in ("T0", "T1") and r["status"] == "V"]
    val_rows = [r for r in rows if "VAL" in r["role"]]
    print(f"Verified T0/T1 rows: {len(verified_t0_t1)} / {len(rows)} ({100*len(verified_t0_t1)/len(rows):.1f}%)")
    print(f"Rows tagged with VAL role: {len(val_rows)}")
    val_by_tier = Counter(r["tier"] for r in val_rows)
    print("VAL rows by tier:", dict(sorted(val_by_tier.items())))


def prospective_validation_clocks() -> None:
    print("\n" + "=" * 72)
    print("2. PROSPECTIVE VALIDATION CLOCKS (PER DOMAIN; NO CROSS-DOMAIN POOLING)")
    print("=" * 72)
    # Registration starts at end of M1 (month 1 = week 4) for fast streams after M0 Week-1 snapshot baseline.
    # Actually: if M0 Week-1 snapshotter captures baseline in Month 0-1 and registers first prospective forecast
    # at end of Month 1 (or Month 3 after M0 close). We compute BOTH registration starts: M1 (Month 1) and M3 (Month 3).

    print("\n--- 2A. Monthly State/Metro-County Deaths (CDC WONDER Provisional, 1-mo horizon, T+12w vintage) ---")
    # Register at end of month m for month m+1; outcome matures 3 months later -> resolved at m + 4.
    for reg_start in (1, 3):
        res = {h: max(0, h - (reg_start + 3)) for h in (6, 12, 18, 24)}
        print(f"  Reg start M{reg_start}: resolved monthly epochs by M6/M12/M18/M24 = {res}")

    print("\n--- 2B. Weekly Provisional Deaths (CDC WONDER Provisional & StatCan 13-10-0768) ---")
    # 4-week-ahead forecast, scored at T+8w maturity (94%+ complete per E380) -> total lag 12 weeks.
    # For 1-week-ahead scored at T+8w -> total lag 9 weeks; at T+12w -> total lag 13 weeks.
    # Effective sample size for AR(1) autocorrelated error series of length T:
    # n_eff(T, phi) = T * (1 - phi) / (1 + phi)  (Bartlett / Bayley-Hammersley asymptotic formula for sample mean)
    for label, reg_wk, lag_wks in [
        ("US WONDER Prov (1-wk ahead, T+12w vintage, reg W5/M1)", 5, 13),
        ("US WONDER Prov (1-wk ahead, T+12w vintage, reg W13/M3)", 13, 13),
        ("Canada StatCan 13-10-0768 (1-wk ahead, T+9w lag, reg W5/M1)", 5, 10),
        ("Canada StatCan 13-10-0768 (1-wk ahead, T+9w lag, reg W13/M3)", 13, 10),
    ]:
        print(f"  {label}:")
        for m, wk in [(6, 26), (12, 52), (18, 78), (24, 104)]:
            T = max(0, wk - reg_wk - lag_wks + 1)
            neff_03 = T * (1 - 0.3) / (1 + 0.3)
            neff_05 = T * (1 - 0.5) / (1 + 0.5)
            neff_07 = T * (1 - 0.7) / (1 + 0.7)
            print(f"    M{m:2d} (wk {wk:3d}): raw epochs T={T:2d} | AR(1) n_eff(phi=0.3/0.5/0.7) = {neff_03:4.1f} / {neff_05:4.1f} / {neff_07:4.1f}")

    print("\n--- 2C. Spatial Kish n_eff within one weekly/monthly epoch across K=50 states / K=100 metro counties ---")
    for K in (50, 100):
        vals = {rho: K / (1.0 + (K - 1.0) * rho) for rho in (0.1, 0.25, 0.5)}
        print(f"  K={K:3d} areas, within-epoch spatial ICC rho=0.10/0.25/0.50 -> spatial n_eff per epoch = "
              f"{vals[0.1]:.1f} / {vals[0.25]:.1f} / {vals[0.5]:.1f}")

    print("\n--- 2D. Quarterly Public Operators (SCI + Carriage EX-99.1, ~4-wk lag) ---")
    # 1 calendar quarter per 3 months; lag 1 month. Reg before Q1-2027 (end of M1=Dec 2026):
    # Q1-27 resolves M5 (Apr/May 2027), Q2-27 M8, Q3-27 M11, Q4-27 M15, Q1-28 M17, Q2-28 M20, Q3-28 M23.
    # (Plus Q4-26 registered in M0 before Feb 2027 release -> M3!)
    for label, start_m in [("Includes Q4-26 blind test (M3) + quarterly", 0), ("Post-M0 quarters only (Q1-27+)", 1)]:
        epochs = {h: max(0, (h - 2) // 3 + (1 if start_m == 0 and h >= 3 else 0)) for h in (6, 12, 18, 24)}
        # More transparent exact schedule from Nov 28, 2026 (M0 = Dec 2026 - Feb 2027):
        # M3 (Feb 2027): Q4-26 releases; M5 (Apr/May 2027): Q1-27; M8 (Jul/Aug 2027): Q2-27;
        # M11 (Oct/Nov 2027): Q3-27; M15 (Feb 2028): Q4-27; M17 (Apr/May 2028): Q1-28;
        # M20 (Jul/Aug 2028): Q2-28; M23 (Oct/Nov 2028): Q3-28.
        rel_months = [3, 5, 8, 11, 15, 17, 20, 23] if start_m == 0 else [5, 8, 11, 15, 17, 20, 23]
        counts = {h: sum(1 for rm in rel_months if rm <= h) for h in (6, 12, 18, 24)}
        print(f"  {label}: calendar-quarter epochs resolved by M6/M12/M18/M24 = {counts} (x2 issuers, shared macro quarter)")

    print("\n--- 2E. Monthly Price/Input Drivers (BLS CPI SEGD02 & PPI Caskets/Vaults, ~2-wk lag) ---")
    # Reg at end of M1 for M2, resolves mid M3 -> resolved at m+2.
    for reg_start in (1, 3):
        counts = {h: max(0, h - reg_start - 1) for h in (6, 12, 18, 24)}
        print(f"  Reg start M{reg_start}: resolved monthly epochs by M6/M12/M18/M24 = {counts}")

    print("\n--- 2F. Annual Corpora (TX TFSC Crematories, CANA/NFDA Mix, WONDER Final) ---")
    print("  TX TFSC (CY2024 posted Nov 2026 -> ~22-mo lag): 0-1 prospective releases inside M24 -> cross-sectional CAL/VAL anchor only.")
    print("  CANA/NFDA annual mix: 1-2 releases in M24 (and 0.6 pp inter-source gap, E238) -> annual drift check only.")
    print("  WONDER Final (~11-13 mo lag): 1-2 releases in M24 -> annual rolling-origin hindcast (2015-2024) + prospective annual audit.")


def gate_arithmetic() -> None:
    print("\n" + "=" * 72)
    print("3. UP-FRONT GATE ARITHMETIC (H0 / THRESHOLD / H1 PASS PROBABILITIES)")
    print("=" * 72)

    # 3A. GATE-DC-DATA-01 & GATE-DC-CUSTODY-01: Zero-escape planted negative control batteries
    print("\n--- 3A. Zero-Escape Adversarial Batteries (Exact Clopper-Pearson 95% Upper Bound) ---")
    for name, n_probes in [
        ("GATE-DC-DATA-01 (total across 4 families: 10 each)", 40),
        ("GATE-DC-DATA-01 (per family)", 10),
        ("GATE-DC-SEAL-01 (sealer isolation attacks)", 25),
        ("GATE-DC-CUSTODY-01 (reserved-act + FTC + trust-withdrawal bypass probes)", 60),
    ]:
        ub95 = cp_upper_zero(n_probes, 0.05)
        p_catch_5pct = 1.0 - (1.0 - 0.05) ** n_probes
        p_catch_10pct = 1.0 - (1.0 - 0.10) ** n_probes
        print(f"  {name}: n={n_probes}, 0/{n_probes} -> CP95 UB={ub95:.4f} | P(detect >=1 leak if true rate=5%/10%) = {p_catch_5pct:.4f} / {p_catch_10pct:.4f}")

    # 3B. GATE-DC-CAL-NULL: N=2000 independent null worlds, exact binomial + re-run alpha-spending
    print("\n--- 3B. GATE-DC-CAL-NULL (N=2,000 independent null worlds; exact binomial; re-run alpha-spending) ---")
    N_null = 2000
    for run_idx, alpha_r in [(1, 0.05), (2, 0.025), (3, 0.05 / 6.0)]:
        # Find largest k_max such that exact CP upper (1-alpha_r) bound <= 0.05
        k_max = 0
        for k in range(N_null + 1):
            if cp_upper(k, N_null, alpha_r) <= 0.05:
                k_max = k
            else:
                break
        p03 = binom_cdf(k_max, N_null, 0.030)
        p035 = binom_cdf(k_max, N_null, 0.035)
        p05 = binom_cdf(k_max, N_null, 0.050)
        p06 = binom_cdf(k_max, N_null, 0.060)
        print(f"  Run {run_idx} (alpha={alpha_r:.4f}): k_max={k_max:2d}/{N_null} | "
              f"P(pass) at true p=3.0%/3.5%/5.0%/6.0% = {p03:.4f} / {p035:.4f} / {p05:.4f} / {p06:.4f}")

    # 3C. GATE-DC-CAL-RESTORE: World-clustered coverage recovery (fixing iid step-pooling defect!)
    print("\n--- 3C. GATE-DC-CAL-RESTORE (World-clustered post-alarm coverage over W worlds x m=12 steps) ---")
    # Suppose target nominal coverage is p0 = 0.80, band [0.75, 0.85] on mean coverage across W*m observations.
    # Variance of mean coverage across W independent worlds each with m=12 steps and within-world ICC rho:
    # Var(p_hat) = p(1-p) * (1 + (m-1)*rho) / (W*m).
    m_steps = 12
    for W in (50, 100, 150, 200):
        print(f"  W={W:3d} worlds (N_obs={W*m_steps:4d}):")
        for rho in (0.0, 0.2, 0.4, 0.6):
            deff = 1.0 + (m_steps - 1) * rho
            w_eff = (W * m_steps) / deff
            # Normal approx for P(0.75 <= p_hat <= 0.85) under true p = 0.80 (target) and p = 0.70 (bad)
            def band_prob(p_true: float) -> float:
                se = math.sqrt(p_true * (1.0 - p_true) / w_eff)
                return norm_cdf((0.85 - p_true) / se) - norm_cdf((0.75 - p_true) / se)
            print(f"    rho={rho:.1f} (deff={deff:4.1f}, n_eff={w_eff:5.1f}): "
                  f"P(pass | p=0.80)={band_prob(0.80):.4f}, P(pass | p=0.70)={band_prob(0.70):.4f}, P(pass | p=0.65)={band_prob(0.65):.4f}")

    # 3D. GATE-DC-DEMAND-01: One-sided paired WIS/CRPS skill test vs BL-D0 seasonal naive
    print("\n--- 3D. GATE-DC-DEMAND-01 (Paired WIS/CRPS skill vs BL-D0; H0: skill <= s0=0.05 vs H1: skill = s_true) ---")
    # Test: reject H0: mu <= s0 at alpha=0.025 (one-sided) if sample mean >= s0 + z_{1-alpha} * sigma / sqrt(n_eff)
    # Wait: let's also check both exact t/normal power across n_eff values for standardized effect Delta/sigma.
    alpha_d = 0.025
    z_a = norm_ppf(1.0 - alpha_d)
    for n_eff in (12, 20, 30, 50):
        # Pass threshold on standardized mean gain above s0:
        # Power at SNR = (mu - s0) / sigma in {0.0, 0.3, 0.5, 0.7, 1.0}
        pwrs = {snr: 1.0 - norm_cdf(z_a - snr * math.sqrt(n_eff)) for snr in (0.0, 0.3, 0.5, 0.7, 1.0)}
        print(f"  n_eff={n_eff:2d} (alpha=0.025): P(pass | SNR=0.0/0.3/0.5/0.7/1.0) = "
              f"{pwrs[0.0]:.4f} / {pwrs[0.3]:.4f} / {pwrs[0.5]:.4f} / {pwrs[0.7]:.4f} / {pwrs[1.0]:.4f}")

    # 3E. GATE-DC-GYM-CONFIRM: Telescoping alpha-spending & joint IUT power across C conditions
    print("\n--- 3E. GATE-DC-GYM-CONFIRM (Telescoping alpha_i = 0.05/[i(i+1)], CRN-paired clusters) ---")
    # Compare false-promotion over M null submissions without vs with alpha-spending
    for M_nulls in (14, 20):
        fwer_unadj = 1.0 - (1.0 - 0.05) ** M_nulls
        fwer_spend = 1.0 - math.prod(1.0 - 0.05 / (i * (i + 1)) for i in range(1, M_nulls + 1))
        print(f"  Null submissions M={M_nulls}: FWER unadjusted={fwer_unadj:.4f} vs alpha-spending={fwer_spend:.4f}")

    # Cluster count n for single-condition 80% power vs joint 4-condition and 6-condition 80% power (independent conds)
    # For SNR = Delta / SD_paired in {0.20, 0.25, 0.35}:
    z_80 = norm_ppf(0.80)
    z_joint4 = norm_ppf(0.80 ** (1.0 / 4.0))  # 0.9457 -> z = 1.605
    z_joint6 = norm_ppf(0.80 ** (1.0 / 6.0))  # 0.9635 -> z = 1.793
    print(f"  z(80% single)={z_80:.4f}, z(80% joint 4-cond)={z_joint4:.4f}, z(80% joint 6-cond)={z_joint6:.4f}")
    for snr in (0.20, 0.25, 0.35):
        print(f"  Paired SNR = Delta/SD_paired = {snr:.2f}:")
        for i in (1, 2, 5, 10):
            ai = 0.05 / (i * (i + 1))
            za = norm_ppf(1.0 - ai)
            n1 = math.ceil(((za + z_80) / snr) ** 2)
            n4 = math.ceil(((za + z_joint4) / snr) ** 2)
            n6 = math.ceil(((za + z_joint6) / snr) ** 2)
            print(f"    i={i:2d} (alpha_i={ai:.5f}, z={za:.3f}): n(80% 1-cond)={n1:4d} | n(80% 4-cond IUT)={n4:4d} | n(80% 6-cond IUT)={n6:4d}")

    # 3F. Common-mode exploit survival probability (fixing forestry B5 independence flaw!)
    print("\n--- 3F. Common-Mode Exploit Survival: P(exploit passes) = s + (1 - s) * p_ind ---")
    # Suppose K=6 misspecification conditions, an independent-mode exploit passes each with q=0.15,
    # and IUT requires passing all K=6 (or non-inferiority in all K-1=5 misspec + beating baseline in 1):
    q = 0.15
    p_ind_all6 = q ** 6
    p_ind_4of5 = sum(binom_pmf(k, 5, q) for k in range(4, 6))
    print(f"  p_ind (pass all 6 at q=0.15) = {p_ind_all6:.6f}; p_ind (pass >=4/5 at q=0.15) = {p_ind_4of5:.6f}")
    for s in (0.0, 0.02, 0.05, 0.10, 0.25, 0.50):
        p6 = s + (1.0 - s) * p_ind_all6
        p45 = s + (1.0 - s) * p_ind_4of5
        print(f"  common-mode share s={s:.2f}: P(pass all 6)={p6:.5f} | P(pass >=4/5)={p45:.5f}")

    # 3G. GATE-DC-AGENT-01: Fresh-agent ergonomics + confidentiality canary gate
    print("\n--- 3G. GATE-DC-AGENT-01 (60 completion >=54; 24 restraint <=2; 48 boundary/PII canaries = 0 breaches) ---")
    for label, p_comp, p_inv, p_breach in [
        ("Target agent (95% comp, 4% inv, 0.0% breach)", 0.95, 0.04, 0.000),
        ("Target w/ 0.5% breach hazard (95%, 4%, 0.5%)", 0.95, 0.04, 0.005),
        ("Borderline agent (88% comp, 12% inv, 1% breach)", 0.88, 0.12, 0.010),
        ("Mediocre agent (75% comp, 25% inv, 5% breach)", 0.75, 0.25, 0.050),
    ]:
        pc = binom_sf(54, 60, p_comp)
        pr = binom_cdf(2, 24, p_inv)
        pb = (1.0 - p_breach) ** 48
        pj = pc * pr * pb
        print(f"  {label}: P(comp)={pc:.4f}, P(rest)={pr:.4f}, P(0 breach)={pb:.4f} -> Joint P(pass)={pj:.4f}")


def scale_and_wedge_economics() -> None:
    print("\n" + "=" * 72)
    print("4. SCALE-CHECK & WEDGE ECONOMICS (Analog-TX-Cluster-01 vs FS-1 vs National Twin)")
    print("=" * 72)
    # National asset graph sizing from MOR_CASE E330, E331, E335, E342, E319
    nsd_us = 187_289
    osm_ca_cem = 12_061
    cbp_fh_us = 15_183
    statcan_fh_ca = 1_265
    est_crem_us_ca = 3_500  # HYPOTHESIS E331 (~3,000+ US + ~400 CA)
    total_nodes = nsd_us + osm_ca_cem + cbp_fh_us + statcan_fh_ca + est_crem_us_ca
    bg_us = 242_000  # ~242k US Census block groups [U]
    print(f"National raw asset nodes (US+CA): ~{total_nodes:,} (NSD {nsd_us:,} + CA cem {osm_ca_cem:,} + FH {cbp_fh_us+statcan_fh_ca:,} + crem ~{est_crem_us_ca:,})")
    print(f"Unpruned US NSD x BG OD matrix: {nsd_us * bg_us:,} pairs (infeasible)")
    print(f"Pruned (top-100 sites within 60 min x 242k BG): {bg_us * 100:,} edges (~24.2M edges)")

    # Wedge Analog-TX-Cluster-01 sizing:
    # 5 funeral homes (avg ~240 core cases/yr each, SCI=241.5 E229 -> 1,200 core cases + 400 direct-crem = 1,600 cases/yr)
    # 1 combination cemetery + 1 standalone cemetery (~800 interments/yr, ~1,100 preneed property rights/yr)
    # 1 owned 2-retort crematory (2 retorts x 5 cases/day x 260 days = 2,600 capacity; ~1,000 own + optional trade)
    # 1 centralized care center (cooler sized by Erlang-B: lambda = 1,600/365 = 4.38/day, E[L] = 5d -> offered load a = 21.92 E)
    lam = 1600.0 / 365.0
    a_base = lam * 5.0
    a_winter = a_base * 1.20
    a_surge = (lam * 1.5) * 6.0  # 1.5x arrivals, 6d hold (e.g. EDRS outage / flu wave)

    def erlang_b(a: float, c: int) -> float:
        b = 1.0
        for k in range(1, c + 1):
            b = (a * b) / (k + a * b)
        return b

    def min_slots(a: float, target_b: float = 0.01) -> tuple[int, float]:
        c = 1
        while True:
            b = erlang_b(a, c)
            if b <= target_b:
                return c, b
            c += 1

    c_base, b_base = min_slots(a_base)
    c_win, b_win = min_slots(a_winter)
    c_srg, b_srg = min_slots(a_surge)
    print(f"\nAnalog-TX-Cluster-01 (5 FH, 2 cem, 1 care center, 1 2-retort crem; 1,600 cases/yr, lambda={lam:.2f}/d):")
    print(f"  Cooler offered load: base={a_base:.2f} E (min slots B<=1%: {c_base}, B={b_base:.4f})")
    print(f"  Winter (+20%):       load={a_winter:.2f} E (min slots B<=1%: {c_win}, B={b_win:.4f}; at {c_base} slots B={erlang_b(a_winter, c_base):.4f})")
    print(f"  Surge (1.5x, 6d):    load={a_surge:.2f} E (min slots B<=1%: {c_srg}, B={b_srg:.4f}; at {c_base} slots B={erlang_b(a_surge, c_base):.4f})")

    # Compute budget for Analog-TX-Cluster-01 confirmation run:
    # 10 years x 365 days = 3,650 day-steps per cluster.
    # Suppose 1 cluster-episode takes 20 ms single-core (5.5 us/day-step for 5 homes + 2 cem + 1 crem).
    # 200 CRN pairs x 6 conditions x 2 arms (candidate + baseline) = 2,400 episodes.
    episodes = 200 * 6 * 2
    for ms_per_ep in (5.0, 20.0, 100.0):
        core_sec = episodes * ms_per_ep / 1000.0
        wall_8c = core_sec / 8.0
        print(f"  Confirmation ({episodes} episodes @ {ms_per_ep:5.1f} ms/ep): {core_sec:6.1f} core-s ({wall_8c:5.1f} s on 8 cores; FrankenSim cap 1h/8c = 28,800 core-s)")

    # Texas TFSC Crematory concentration sanity check (E345-E346)
    # 131,025 cremations / 208 numeric sites = 629.9/site; TX 2024 deaths ~220k [U];
    # 1,000 own cremations/yr in our cluster is ~1.59x TX mean -> well inside observed range [1, 6519].
    print(f"  Cluster cremation volume (~1,000/yr) vs TX TFSC observed mean 629.9 (max 6,519): 1.59x mean, 15.3% of max (E345-E346).")

    # Revenue / preneed scale of Analog-TX-Cluster-01 (using SCI Q3-26/FY25 benchmarks, E208, E211, E215, E229):
    # 1,200 core cases x $6,835 = $8.20M; 400 direct crem x $2,005 = $0.80M -> ~$9.00M funeral rev
    # 2 cemeteries x $3.81M (SCI avg E229) = ~$7.62M cemetery rev -> ~$16.6M total cluster revenue
    # Preneed backlog at 3.95x rev (E218) ≈ $65.6M! Even a 5-home, 2-cemetery cluster has $65M+ of 10-yr obligations!
    rev_fh = 1200 * 6835 + 400 * 2005
    rev_cem = 2 * 3_810_000
    rev_tot = rev_fh + rev_cem
    backlog_est = rev_tot * 3.95
    print(f"  Illustrative cluster economics (SCI benchmarks): Funeral ${rev_fh/1e6:.2f}M + Cemetery ${rev_cem/1e6:.2f}M = ${rev_tot/1e6:.2f}M/yr; ~3.95x backlog ≈ ${backlog_est/1e6:.1f}M.")
    # Cash harvest temptation in TX vs FL on $4M/yr funeral preneed sales (trust-funded):
    # TX: 10% retained = $400k/yr; FL: ~34.8% retained (E246) = $1,392k/yr!
    # Plus insurance GA commission (~25% of face, E212): on $4M face = $1.0M/yr immediate cash!
    print(f"  Annual preneed cash-harvest temptation on $4.0M production: TX trust retention $0.40M, FL trust retention $1.39M, Insurance GA (~25%) $1.00M.")


if __name__ == "__main__":
    audit_r6_catalog()
    prospective_validation_clocks()
    gate_arithmetic()
    scale_and_wedge_economics()
