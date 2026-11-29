#!/usr/bin/env python3
"""X-B2-6 (mix by channel) and X-B2-7 (gate arithmetic) for pass B2, pane cc_2.

X-B2-6 inputs: FACT E208 (Q3-26 core 69,571, SCI Direct 14,067, total comparable 83,638),
E209 (Q3-26 total comparable cremation 65.0%, core 58.2%; one-decimal rounding),
E210 (matured preneed 37.6% of core), E238 (CANA US 57.2% 2021, 62.8% 2025),
E205 (~10 years sale to death).
X-B2-7 inputs: E381/E383 (binomial and Poisson arithmetic), E387 (Erlang-B), X-B2-1
(FS-1 2,429 cases/y, catchment 9,715 deaths/y); ASSUMED parameters are marked.
Deterministic. Run with `python3 -I`.
"""
import math


def phi(z):
    return 0.5 * (1 + math.erf(z / math.sqrt(2)))


print("== X-B2-6 disposition mix by channel ==")
core, direct, total = 69_571, 14_067, 83_638
assert core + direct == total
for t_rate, c_rate, tag in ((0.650, 0.582, "as published"), (0.6495, 0.5825, "low edge"),
                            (0.6505, 0.5815, "high edge")):
    x = (t_rate * total - c_rate * core) / direct
    print(f"  implied SCI Direct cremation rate ({tag}): {x:.1%}")
dcrem = 0.650 * total - 0.582 * core
print(f"  SCI Direct share of SCI comparable cremations: {dcrem / (0.650 * total):.1%}")
print("  -> brand channel splits direct vs full-service at SCI; the direct share INSIDE core homes is")
print("     not disclosed, and no free source gives the direct-vs-ceremonial split sub-nationally.")

slope = (0.628 - 0.572) / 4
print(f"\n  CANA US trend 2021-2025: {slope * 100:.2f} pp/y (E238)")
book = 0.628 - 10 * slope
print(f"  market rate ~10 y before 2025 by linear back-extrapolation (ASSUMED linear): {book:.1%}")
blend = 0.376 * book + 0.624 * 0.628
print(f"  blended served mix if matured preneed (37.6%, E210) keeps its sale-year mix: {blend:.1%}")
print("  (SCI core Q3-26 is 58.2%; footprint differs from the nation, so this is consistency, not a test.)")
print("  -> elected disposition and items at sale are contract STATE; mix must be forecast per channel")
print("     (at-need vs matured preneed), and the backlog is a 10-year leading indicator of served mix.")

print("\n== X-B2-7 gate arithmetic ==")
# (a) weekly state nowcast gate: relative WIS improvement, weeks are the replicate blocks
J, sd, rho, delta = 52, 0.5, 0.3, math.log(1 / 0.9)   # ASSUMED sd and rho; target 10% lower WIS
for weeks in (26, 52, 78):
    n_eff = weeks * J / (1 + (J - 1) * rho)
    se = sd / math.sqrt(n_eff)
    power = phi(delta / se - 1.645)
    print(f"  weekly nowcast gate, {weeks} weeks x {J} jurisdictions: n_eff {n_eff:6.1f}, SE {se:.3f}, power {power:.2f}")
# (b) county annual hindcast: common-mode national shocks make years the replicate
for years, rho_y in ((5, 0.5), (5, 0.2), (10, 0.5)):
    n_eff = years * 50 / (1 + 49 * rho_y)
    print(f"  annual state-year blocks, {years} origin years, rho_year {rho_y}: n_eff {n_eff:5.1f}")
# (c) share detection, cluster vs single home (E383 formula)
for label, deaths, s in (("FS-1 cluster", 9_715, 0.25), ("single home", 800, 0.25)):
    se = math.sqrt(s * (1 - s) / deaths) * 100
    print(f"  {label}: share SE {se:.2f} pp/y; years to z=2.5 for 1 pp drop {(2.5 * se / 1) ** 2:5.1f}, "
          f"2 pp {(2.5 * se / 2) ** 2:4.1f}")


# (d) FS-1 cooler sizing check, Erlang-B
def erlang_b(c, a):
    b = 1.0
    for k in range(1, c + 1):
        b = a * b / (k + a * b)
    return b


lam = 2_428.8 / 365
print(f"\n  FS-1 arrivals {lam:.2f}/day (X-B2-1); E387 check B(10,18) = {erlang_b(18, 10):.4f}")
for hold in (2, 3, 4):     # ASSUMED mean days in refrigerated holding
    a = lam * hold
    c = next(c for c in range(1, 200) if erlang_b(c, a) <= 0.01)
    print(f"  mean hold {hold} d -> offered load {a:5.1f} E; slots for B<=1%: {c} (B={erlang_b(c, a):.4f})")


# (e) gate pass probabilities, stated before any run
def binom_tail(n, p, lo, hi=None):
    hi = n if hi is None else hi
    return sum(math.comb(n, k) * p ** k * (1 - p) ** (n - k) for k in range(lo, hi + 1))


print("\n  GATE-ATLAS-01 entity-resolution audit: pass iff >= 57 of 60 correct per state")
for p in (0.99, 0.97, 0.95, 0.90):
    print(f"    true precision {p:.2f}: P(pass) = {binom_tail(60, p, 57):.3f}")
print("  GATE-SPACE-01 coverage: pass iff 45..57 of 64 worlds have truth inside the 80% interval")
for c in (0.80, 0.70, 0.60, 0.95):
    print(f"    true coverage {c:.2f}: P(pass) = {binom_tail(64, c, 45, 57):.3f}")
print("  GATE-CUSTODY-01 planted residuals: pass iff 100 of 100 detected (deterministic checker)")
for miss in (0.0, 0.01, 0.03):
    print(f"    per-plant miss rate {miss:.2f}: P(pass) = {(1 - miss) ** 100:.3f}")
