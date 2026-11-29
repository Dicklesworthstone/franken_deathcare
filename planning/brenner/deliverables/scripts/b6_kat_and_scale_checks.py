#!/usr/bin/env python3
"""B6 bounded checks (RS-20261128-how-should-frankendeathcare-be, pane sub_6).

Recomputes, with exact rational arithmetic, the deathcare known-answer tests (KAT-DC-*) and SCI FY2025
public-lane identities quoted in MOR_CASE E217-E221, E245-E257, E273 and R4 section 7, plus the scale
checks B6 relies on (entity budget, FA entry volume, custody-catastrophe detectability, priced-law
arithmetic, zero-failure bounds, rule-pack coverage). Inputs are only numbers already cited in MOR_CASE
or R4; nothing is fetched. Run: python3 -I b6_kat_and_scale_checks.py
"""
from fractions import Fraction as F
import math

fails = []


def check(name, got, want):
    ok = got == want
    print(f"{'PASS' if ok else 'FAIL'} {name}: got {got} want {want}")
    if not ok:
        fails.append(name)


def money(x):
    return F(x)


print("== KAT-DC-01..03 Florida s.497.458 (E245, E246) ==")
svc, item_price, item_whsl, cash_adv = money(6000), money(3000), money(1200), money(1000)
dep = F(7, 10) * svc + cash_adv + max(F(3, 10) * item_price, F(11, 10) * item_whsl)
check("KAT-DC-01 FL deposit", dep, 6520)
check("KAT-DC-01 FL retained", 10000 - dep, 3480)
per_item = max(F(3, 10) * 2000, F(11, 10) * 1000) + max(F(3, 10) * 1000, F(11, 10) * 200)
aggregate = max(F(3, 10) * 3000, F(11, 10) * 1200)
check("KAT-DC-02 FL per-item merchandise", per_item, 1400)
check("KAT-DC-02 aggregate (must be refused)", aggregate, 1320)
ratio = dep / 10000
check("KAT-DC-03 installment ratio", ratio, F(652, 1000))
check("KAT-DC-03 $2,000 down", ratio * 2000, 1304)
check("E247 dossier FL variant (single item)", F(7, 10) * 6000 + max(F(3, 10) * 4000, F(11, 10) * 2000), 6400)

print("== KAT-DC-04/05 Florida cancellation and default (R4:685-686) ==")
tr_svc_ca = F(7, 10) * 6000 + 1000            # services + cash-advance trust
earn = money(300)
oc_dr_svc = 6000 - F(7, 10) * 6000            # company-held services DR
refund = 6000 + 1000
check("KAT-DC-04 refund", refund, 7000)
check("KAT-DC-04 journal balances", (tr_svc_ca + earn) + oc_dr_svc, refund + earn)
paid = money(5000)
tr = (F(42, 100) * paid, F(10, 100) * paid, F(132, 1000) * paid)
check("KAT-DC-05 trusted split", tr, (2100, 500, 660))
ref5 = tr[0] + tr[1]
check("KAT-DC-05 refund", ref5, 2600)
check("KAT-DC-05 journal balances", sum(tr) + (paid - sum(tr)), ref5 + (paid - ref5))

print("== KAT-DC-07..11 NY, TX, CA, ON (E249-E252) ==")
check("KAT-DC-07 NY revoke", 9000 + 540, 9540)
check("KAT-DC-08 TX retain", min(F(1, 10) * 10000, F(1, 2) * 10000), 1000)
check("KAT-DC-08 TX refund yr3", 10000 + F(1, 2) * 600 - 1000, 9300)
retained, cap = F(0), F(1000)
for p in (1000, 500, 500):
    retained += min(F(1, 2) * p, cap - retained)
check("KAT-DC-09 TX retention reaches cap", retained, 1000)
check("KAT-DC-09 TX first-year floor", max(F(9, 10) * 2000, F(1000)), 1800)
check("KAT-DC-10 CA fee (income 300)", min(F(4, 100) * 10000, F(300)), 300)
check("KAT-DC-10 CA fee (income 600)", min(F(4, 100) * 10000, F(600)), 400)
on_ret = min(F(1, 10) * 10000, F(350))
check("KAT-DC-11 ON retain", on_ret, 350)
check("KAT-DC-11 ON refund", (10000 - on_ret) + 450, 10100)

print("== KAT-DC-12 perpetual care (E253, E254) ==")
check("FL $4,000 right", F(1, 10) * 4000, 400)
check("FL $150 right", max(F(1, 10) * 150, F(25)), 25)
check("TX 40 sq ft grave $2,000", max(F(175, 100) * 40, F(15, 100) * 2000), 300)
check("TX $8,000 crypt", max(F(105), F(7, 100) * 8000), 560)
check("CA $3,000 grave", min(max(F(1, 10) * 3000, F(250)), F(10000)), 300)
check("CA $1,200 niche", min(max(F(1, 10) * 1200, F(150)), F(10000)), 150)
check("CA $150,000 grave (cap)", min(max(F(1, 10) * 150000, F(250)), F(10000)), 10000)
check("NY $4,000 lot permanent+current", (F(1, 10) * 4000, F(15, 100) * 4000), (400, 600))
check("ON 24 sq ft grave $5,000", max(F(4, 10) * 5000, F(290)), 2000)
check("ON $12,000 crypt", max(F(2, 10) * 12000, F(830)), 2400)

print("== KAT-DC-13/14 care income, TX pre-construction (R4:713-723) ==")
check("TX total return 4% of 3-yr avg FMV", F(4, 100) * 2000000, 80000)
check("s.642(i) cap", 5 * 12000, 60000)
check("TX precon trust 40%", F(4, 10) * 12000, 4800)
check("TX crypt care", max(F(105), F(7, 100) * 12000), 840)
check("TX precon contract liability", 12000 - 840, 11160)
check("TX precon OC DR", 11160 - 4800, 6360)

print("== KAT-DC-15 relative-sales-value allocation (R4:725-728) ==")
r = F(1500000, 1200000 + 2400000)
check("cost ratio", r, F(5, 12))
check("premium per space", r * 6000, 2500)
check("standard per space", r * 3000, 1250)
check("conserved", 200 * r * 6000 + 800 * r * 3000, 1500000)

print("== KAT-DC-16/22 GA and QFT (E256, E257, R4:730-770) ==")
check("GA 25% of $9,000", F(25, 100) * 9000, 2250)
check("SCI 4% chargeback", F(25, 100) * 9000 * F(96, 100), 2160)
check("Carriage 90/10", (F(9, 10) * 2250, F(1, 10) * 2250), (2025, 225))
check("QFT $4,000 interest", 330 + F(24, 100) * (4000 - 3300), 498)
check("QFT bracket continuity 1", 330 + F(24, 100) * (11700 - 3300), 2346)
check("QFT bracket continuity 2", 2346 + F(35, 100) * (16000 - 11700), 3851)
check("QFT 2,000 x $500", 2000 * F(10, 100) * 500, 100000)

print("== KAT-DC-19 SCI FY2025 public-lane identities, $K (E217-E221, E273) ==")
roll = 6917695 + 1321645 + 10614 + 562045 - 565688 - 671862 - 19609 + 975 + 7849
check("contract-liability roll-forward", roll, 7563664)
check("= DR net + DRHIT", 1779266 + 5784398, 7563664)
check("trust FV = cost + gains - losses", 6672828 + 1488133 - 195951, 7965010)
check("trust investments incl insurance-backed", 7965010 + 232560, 8197570)
check("preneed trust investments", 8197570 - 2398613, 5798957)
check("+ preneed receivables", 5798957 + 1561836, 7360793)
check("DR net = gross - amounts due", 2790149 - 1010883, 1779266)
fun = 1209585 + 769136 + 107630 + 93195 + 225984
cem = 435682 + 896166 + 421696 + 150160
check("funeral revenue", fun, 2405530)
check("cemetery revenue", cem, 1903704)
check("total revenue", fun + cem, 4309234)
check("E215 atneed cemetery cross-source ($M, 1 dp)", round(145.3 + 290.3, 1), 435.6)
check("backlog trust FV ($10M units)", 178 + 101 + 578 - 29, 828)
check("backlog total FV", 828 + 873, 1701)
check("backlog at cost", 178 + 101 + 483 - 24 + 873, 1611)
check("funeral + cemetery backlog", 1197 + 504, 1701)
gap_pn = 5798957 - 5784398
gap_pc = 2398613 - 2381507
print(f"INFO R3 gap preneed trusts {gap_pn}K; perpetual care {gap_pc}K (unexplained; must not be plugged)")

print("== Scale checks ==")
# Entity budget for an SCI-like FS-3 (E200, E202; R4:457). US jurisdictions with SCI locations: 44 states + DC + PR.
us_j = 46
us_no_cem = 8           # NY, MI, MA, NJ, CT, ME, RI, NH have SCI funeral homes but no SCI cemetery (E202)
us_cem_j = us_j - us_no_cem
us_cems = 489           # SCI US cemeteries at 2026-09-30 (E200)
master = us_j + us_cem_j + us_cem_j          # PNF per jurisdiction, CMS and PC master per cemetery jurisdiction
per_cem = us_j + us_cem_j + us_cems          # PC trust per cemetery
opco = us_j                                   # one reporting entity per jurisdiction
print(f"INFO US entities, master trusts: {master} trusts + {opco} opco = {master + opco} (cap 256)")
print(f"INFO US entities, PC per cemetery: {per_cem} trusts + {opco} opco = {per_cem + opco}")
usable = int(256 * 0.75)                      # keep 25% spare codes for acquisitions
print(f"INFO books needed at <=75% fill: master {math.ceil((master + opco) / usable)}, "
      f"per-cemetery {math.ceil((per_cem + opco) / usable)}")
# FA entry volume (R4:532-534); trust families 4/month, opco families 14/month
r4 = 150 * 4 * 12 + 100 * 14 * 12
check("R4 entries/year", r4, 24000)
pc_vol = (per_cem) * 4 * 12 + opco * 14 * 12
print(f"INFO entries/yr per-cemetery topology {pc_vol}; years to 1e5 in one book {1e5 / pc_vol:.2f}; "
      f"split in 4 books {4e5 / pc_vol:.2f}")
print(f"INFO R4 topology years to 1e5 entries {1e5 / r4:.2f}")

# Custody catastrophe detectability (E304, E305): lambda0 = 2.5e-4/provider-year; detect a halving.
za, zb = 1.6448536269514722, 0.8416212335729143
l0, l1 = 2.5e-4, 1.25e-4
T = ((za * math.sqrt(l0) + zb * math.sqrt(l1)) / (l0 - l1)) ** 2
print(f"INFO provider-years to detect a halving of 2.5e-4 (one-sided 5%, 80%): {T:,.0f}")
for lo, hi in ((1.5e-4, 4.0e-4),):
    print(f"INFO FS-1 (15-20 providers x 10 yr) expected catastrophic events: {150 * lo:.4f}-{200 * hi:.4f}")
    print(f"INFO provider-years per expected event: {1 / hi:,.0f}-{1 / lo:,.0f}")

# Priced law (E237, E242): one sweep of 278 providers over ~15,401 homes; penalty $51,744 per violation.
audit = 278 / 15401
print(f"INFO sweep coverage {audit:.4%}; expected penalty per violating home-year if every hit were fined "
      f"${audit * 51744:,.0f}; realized outcome was warning letters (39), i.e. ~$0")
print(f"INFO sweep violation share 39/278 = {39 / 278:.2%}; after-hours no-price 73/278 = {73 / 278:.2%}")

# Zero-failure upper bounds (E062): 0/N successes, one-sided 95%.
for n in (20, 48, 220, 240, 299):
    print(f"INFO 0/{n} bypasses -> 95% upper bound {1 - 0.05 ** (1 / n):.2%}")

# Rule-pack coverage: 50 states + DC + PR + 13 provinces/territories; 13 topics (B6 topic list).
jur, topics = 52 + 13, 13
verified = 5 * 2   # FL, TX, CA(to 2023), NY, ON x {preneed trust, perpetual care} (E245-E253)
print(f"INFO rule-pack cells {jur * topics}; verified now ~{verified} = {verified / (jur * topics):.2%}")
fs3_j = 46 + 8
print(f"INFO FS-3 jurisdictions {fs3_j}; cells {fs3_j * topics}; FS-1 cells {1 * topics} + federal")

print("== Perpetual-care adequacy K = m/(r-g) (E390) ==")
for m in (8, 12, 20):
    print("INFO m=$%d:" % m, [str(F(m) / F(s, 100)) for s in (2, 3, 4)])

print("\nRESULT:", "ALL PASS" if not fails else f"{len(fails)} FAIL: {fails}")
