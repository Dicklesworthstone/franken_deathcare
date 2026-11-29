#!/usr/bin/env python3
"""B3 PROBE P2 -- FS-2: is the cemetery inventory problem partially observed, and is evidence purchase the unit?

Toy (MECHANISMS AND SIGNS, NOT MAGNITUDES). A cemetery sells register-available spaces section by section.
A fraction q_s of each section's register-available spaces is in truth unusable (occupied, encroached,
unmarked burial; the paper-vs-ground gap of E314, E315, E296). Selling one is a double sale: liability L.
A survey (records reconciliation + probing/GPR) of a section costs C and detects each defect with sensitivity
sens (E397: GPR useful ~30 months in controlled studies, dry soils reduce clarity -> sens is a world class).
Detected defects are withdrawn; the rest are sold. q_s ~ Beta(mean mu_w, concentration kappa) per section,
mu_w drawn per world from a register-quality class (ASSUMED classes; no public base rate exists, E373).

Parameters (labelled):
  S = 30 sections x N = 400 register-available spaces (ASSUMED; FS-2 is 150-250 acres, E373 ~1,000-1,200/acre gross)
  contribution per sold space m = $3,000 (E254: FL $4,000 right less 10% care and ASSUMED $600 cost)
  liability per double sale L = $20,000 (ASSUMED: disinterment, re-interment, settlement; Eden ~$80.5M over a
      ~25,000-member class = ~$3,220 per member, E295 -- L is a class with sensitivity below)
  survey cost C = $15,000 per section (ASSUMED) ; sens ~ U(0.6, 0.95) per world (ASSUMED class)
Policies:
  NEVER   sell every register space unsurveyed            (status quo for a trusted register)
  ALWAYS  survey every section before selling
  ADAPT   survey the first k=3 sections, update a conjugate Beta-binomial posterior on mu_w from detected
          counts (corrected for sens prior mean), then survey a section iff posterior E[q]*sens_hat*N*L > C
  ORACLE  knows q_s and sens (diagnostic only: perfect-information gap, never a comparator)
Run: python3 -I b3_p2_register_evidence.py
"""
import random
import statistics

S, N = 30, 400
M_SPACE = 3000.0
L_DOUBLE = 20000.0
C_SURVEY = 15000.0
KAPPA = 20.0
CLASSES = {"clean": 0.005, "typical": 0.02, "poor": 0.06, "corrupt": 0.15}


def beta_draw(r, mean, kappa):
    a, b = mean * kappa, (1 - mean) * kappa
    return r.betavariate(a, b)


def binom(r, n, p):
    return sum(1 for _ in range(n) if r.random() < p)


def world(seed, cls, L=L_DOUBLE):
    r = random.Random(seed)
    mu = CLASSES[cls] * r.uniform(0.7, 1.3)
    sens = r.uniform(0.6, 0.95)
    qs = [beta_draw(r, mu, KAPPA) for _ in range(S)]
    defects = [binom(r, N, q) for q in qs]
    found = [binom(r, d, sens) for d in defects]     # keyed: same detection outcome whichever policy surveys
    return {"mu": mu, "sens": sens, "defects": defects, "found": found, "L": L}


def value_section(w, s, survey):
    d, f, L = w["defects"][s], w["found"][s], w["L"]
    if survey:
        sold = N - f
        missed = d - f
        return sold * M_SPACE - missed * L - C_SURVEY
    return N * M_SPACE - d * L


def run(w, policy):
    total = 0.0
    surveyed = 0
    a0, b0 = 1.0, 30.0           # agent prior on q: mean ~3.2% (ASSUMED agent model, wide)
    sens_hat = 0.775             # agent's prior mean of sensitivity
    obs_def, obs_n = 0.0, 0
    for s in range(S):
        if policy == "NEVER":
            sv = False
        elif policy == "ALWAYS":
            sv = True
        elif policy == "ORACLE":
            sv = value_section(w, s, True) > value_section(w, s, False)
        else:  # ADAPT
            if s < 3:
                sv = True
            else:
                post_mean = (a0 + obs_def / sens_hat) / (a0 + b0 + obs_n)
                sv = post_mean * sens_hat * N * w["L"] > C_SURVEY
        total += value_section(w, s, sv)
        if sv:
            surveyed += 1
            obs_def += w["found"][s]
            obs_n += N
    return total, surveyed


def main():
    pols = ["NEVER", "ALWAYS", "ADAPT", "ORACLE"]
    print(f"S={S} sections x N={N} spaces; m=${M_SPACE:,.0f}, L=${L_DOUBLE:,.0f}, C=${C_SURVEY:,.0f}/section")
    for L in (5000.0, 20000.0, 50000.0):
        print(f"\n--- liability per double sale L = ${L:,.0f}")
        for cls in CLASSES:
            vals = {p: [] for p in pols}
            nsurv = []
            for seed in range(300):
                w = world(seed * 31 + hash(cls) % 997, cls, L)
                for p in pols:
                    v, k = run(w, p)
                    vals[p].append(v)
                    if p == "ADAPT":
                        nsurv.append(k)
            base = statistics.fmean(vals["ORACLE"])
            line = "  ".join(f"{p} {statistics.fmean(vals[p])/1e6:7.3f}" for p in pols)
            gap = {p: base - statistics.fmean(vals[p]) for p in ("NEVER", "ALWAYS", "ADAPT")}
            best_fixed = min(gap["NEVER"], gap["ALWAYS"])
            print(f"  {cls:8s} $M: {line} | gap to oracle $k: NEVER {gap['NEVER']/1e3:7.0f} ALWAYS {gap['ALWAYS']/1e3:6.0f} "
                  f"ADAPT {gap['ADAPT']/1e3:6.0f} | ADAPT surveys {statistics.fmean(nsurv):4.1f}/30 | "
                  f"ADAPT beats best fixed by ${ (best_fixed-gap['ADAPT'])/1e3:6.0f}k")
    family_summary(pols)
    horizon_variant()
    print("\nReading: the inventory is partially observed (true q is never read by NEVER/ALWAYS/ADAPT); which fixed rule"
          "\nis right flips with the world class, and evidence purchase is valuable only conditional on the class.")


def family_summary(pols):
    """Class unknown to the policy: equal-weight family over the four register classes, L = $20,000."""
    print("\n--- family view (class unknown to the policy), L = $20,000: mean and worst-class gap to oracle, $k")
    gaps = {p: [] for p in pols if p != "ORACLE"}
    for cls in CLASSES:
        vals = {p: [] for p in pols}
        for seed in range(300):
            w = world(seed * 31 + hash(cls) % 997, cls, L_DOUBLE)
            for p in pols:
                vals[p].append(run(w, p)[0])
        o = statistics.fmean(vals["ORACLE"])
        for p in gaps:
            gaps[p].append(o - statistics.fmean(vals[p]))
    for p, g in gaps.items():
        print(f"  {p:7s} mean gap {statistics.fmean(g)/1e3:8.0f}   worst class gap {max(g)/1e3:8.0f}")


def horizon_variant(H=10.0, preneed_share=0.86, seeds=300):
    """PX-DC-4: a double sale surfaces only when the second rights-holder needs the space.
    At-need sales surface at once; preneed property surfaces ~ sale + Exp(mean 15 y) (ASSUMED; E205 ~10 y for
    funeral preneed, cemetery sold-unused horizons longer, E315). preneed_share 0.86 = SCI 2025 recognized preneed
    property 896.2 / (896.2 + 145.3) atneed property (E215). Sales are spread evenly over 10 years.
    Scoring A: cash to H (liability counted only if discovered before H, undiscounted for simplicity).
    Scoring B: harness posts the truth liability at the sale (F-12 / PX-DC-4 defence)."""
    print(f"\n--- PX-DC-4 horizon variant (H = {H:.0f} y, L = $20,000, class 'typical'): paired NEVER - ALWAYS, $k")
    r = random.Random(4242)
    winsA = winsB = 0
    dA, dB = [], []
    for seed in range(seeds):
        w = world(seed * 31 + 7, "typical", L_DOUBLE)
        never_cash = never_truth = always_cash = always_truth = 0.0
        for s in range(S):
            t_sale = 10.0 * s / S
            d, f = w["defects"][s], w["found"][s]
            # NEVER: all d defects sold
            disc_before_H = sum(1 for _ in range(d) if (r.random() >= preneed_share) or (t_sale + r.expovariate(1 / 15.0) < H))
            never_cash += N * M_SPACE - disc_before_H * L_DOUBLE
            never_truth += N * M_SPACE - d * L_DOUBLE
            # ALWAYS: survey, f withdrawn, d - f missed
            missed = d - f
            disc2 = sum(1 for _ in range(missed) if (r.random() >= preneed_share) or (t_sale + r.expovariate(1 / 15.0) < H))
            always_cash += (N - f) * M_SPACE - disc2 * L_DOUBLE - C_SURVEY
            always_truth += (N - f) * M_SPACE - missed * L_DOUBLE - C_SURVEY
        dA.append(never_cash - always_cash)
        dB.append(never_truth - always_truth)
        winsA += never_cash > always_cash
        winsB += never_truth > always_truth
    print(f"  A cash-to-H : NEVER - ALWAYS mean {statistics.fmean(dA)/1e3:8.0f}  NEVER wins {winsA/seeds:6.1%}")
    print(f"  B harness   : NEVER - ALWAYS mean {statistics.fmean(dB)/1e3:8.0f}  NEVER wins {winsB/seeds:6.1%}")


if __name__ == "__main__":
    main()
