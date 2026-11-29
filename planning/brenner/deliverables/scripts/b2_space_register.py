#!/usr/bin/env python3
"""X-B2-4: FS-2 cemetery space register - sell-out arithmetic, phantom inventory and
the value of a section-level corruption belief (pass B2, pane cc_2).

Inputs: FACT E201 (SCI ~36,000 acres, ~66% developed, ~2,000 acres unsold developed),
E215 (2025 atneed property 145.3 + recognized preneed property 896.2 $M), E200 (500
cemeteries YE2025), E373 density HYPOTHESIS (1,000-1,200 graves/acre gross), E314
REPORT (1% of 'available' spaces actually unavailable, illustrative), E315 REPORT
(1,000 rights sold vs 600 interments a year grows the sold-unused base).
ASSUMED: FS-2 = 200 acres, 1,100 spaces/acre, average property price $4,000.
Deterministic. Run with `python3 -I`.
"""

ACRES = 200
DENS = 1_100
dev_frac = 0.66                      # E201
unsold_dev_frac_total = 2_000 / 36_000   # E201: unsold developed acres / total acres
prop_rev_per_cem = (145.3 + 896.2) * 1e6 / 500   # E215 / E200
PRICE = 4_000                        # ASSUMED

print("== X-B2-4 FS-2 space register ==")
dev_ac = ACRES * dev_frac
undev_ac = ACRES - dev_ac
unsold_dev_ac = ACRES * unsold_dev_frac_total
print(f"developed {dev_ac:.0f} ac, undeveloped {undev_ac:.0f} ac, unsold developed {unsold_dev_ac:.1f} ac (SCI ratios, E201)")
avail = unsold_dev_ac * DENS
undev_sp = undev_ac * DENS
print(f"available developed spaces {avail:,.0f}; undeveloped capacity {undev_sp:,.0f} (density HYP E373)")
sci_avg_sales = prop_rev_per_cem / PRICE
print(f"SCI property revenue per cemetery ${prop_rev_per_cem / 1e6:.2f}M/y -> {sci_avg_sales:,.0f} spaces/y at ${PRICE:,} (ASSUMED price)")
sci_avg_acres = 36_000 / 500
print(f"SCI average cemetery {sci_avg_acres:.0f} ac; FS-2 scale factor {ACRES / sci_avg_acres:.2f}")
for sales in (600, 1_200, 1_800):
    print(f"  sales {sales:>5}/y: developed stock lasts {avail / sales:5.1f} y; sell-out of all ground in {(avail + undev_sp) / sales:5.1f} y")

print("\nSold-unused base (E315 pattern): rights sold S, interments I per year")
for S, I in ((1_000, 600), (1_200, 900)):
    print(f"  S={S}, I={I}: sold-unused grows {S - I}/y; after 20 y +{20 * (S - I):,} rights outstanding")
print("  -> remaining life must be counted in space SALES; an interment-based clock overstates life.")

print("\nPhantom availability (records say available, ground says not)")
for q in (0.005, 0.01, 0.02):
    ph = avail * q
    print(f"  q={q:.1%}: phantom spaces in legacy available pool {ph:,.0f}; unverified selling of the whole pool -> E[double sales] = {ph:,.0f}")

print("\nWhere verification effort goes: uniform vs clustered corruption (same q = 1%)")
sections = 100
per_sec = avail / sections
ph_total = avail * 0.01
# clustered: 80% of phantoms in 10% of sections (ASSUMED shape, a misspecification axis)
bad, good = 10, 90
ph_bad = 0.8 * ph_total / bad
ph_good = 0.2 * ph_total / good
for frac_sections in (0.1, 0.3):
    k = int(sections * frac_sections)
    uniform_found = ph_total * frac_sections
    # an agent with a correct section-level belief verifies the worst sections first
    clustered_found = min(k, bad) * ph_bad + max(0, k - bad) * ph_good
    # an agent with only a space-level flat prior cannot rank sections
    clustered_flat = ph_total * frac_sections
    print(f"  verify {frac_sections:.0%} of sections ({k * per_sec:,.0f} spaces): uniform world finds "
          f"{uniform_found:,.0f}/{ph_total:,.0f}; clustered world with section belief finds {clustered_found:,.0f}, "
          f"with flat prior {clustered_flat:,.0f}")
print("  -> the decision-relevant latent is the SECTION-level corruption profile; it must be state")
print("     (a belief with evidence), and the gym's truth must seed it from a declared family.")
