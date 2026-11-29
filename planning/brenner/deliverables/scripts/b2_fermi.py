#!/usr/bin/env python3
"""X-B2-1: Fermi cost of B2 world representations (pass B2, pane cc_2).

Deterministic arithmetic only; no I/O except stdout. Run with `python3 -I`.
Every input carries a label: FACT(E###) from MOR_CASE, U (unverified literature
or public count not re-fetched here), or ASSUMED (a planning assumption).
"""

GiB = 1024 ** 3


def line(label, value, note=""):
    print(f"{label:<64} {value:>18} {note}")


def fmt(x):
    if isinstance(x, float):
        if abs(x) >= 1e4:
            return f"{x:,.0f}"
        return f"{x:,.3f}"
    return f"{x:,}"


# ---------------------------------------------------------------- inputs
US_DEATHS_2025 = 3_094_593          # FACT E237/E320 (2025 provisional)
CA_DEATHS_2024 = 326_779            # FACT E326
NSD_CEMETERIES = 187_289            # FACT E330
CBP_FUNERAL_HOMES = 15_183          # FACT E335 (NAICS 812210, 2023)
CA_FUNERAL_HOMES = 1_265 + 409      # FACT E342 (with + without employees)
US_CREMATORIES = 3_000              # HYPOTHESIS E331 ("~3,000+ real US")
CA_CREMATORIES = 80 + 60            # ASSUMED: Ontario 80 (E350) + ~60 rest of Canada
CA_CEMETERIES_ON_ACTIVE = 3_021     # FACT E350 (Ontario only; national Canada count OPEN)
US_COUNTIES = 3_144                 # U: county equivalents incl. CT planning regions
CA_CDS = 293                        # U: 2021 census divisions
US_BLOCK_GROUPS = 242_335           # U: 2020 census block groups
CA_DAS = 57_936                     # U: 2021 dissemination areas
CBSAS = 935                         # U: CBSAs (metro + micro); markets for "distance to markets"
AGE_BANDS = 19                      # ASSUMED: 0,1-4,5-9,...,85+ (5-year; 85+ open)
SEXES = 2
YEARS = 25                          # ASSUMED: 2026-2050 forecast horizon
MONTHS = 12
W = 64                              # ASSUMED: world-level ensemble draws (forestry B2 precedent)
EVENTS_PER_CASE = 12                # ASSUMED: first call, removal, intake/ID, hold, prep, arrangement,
                                    # permit, ceremony, transport, disposition, return/inter, close
BYTES_PER_EVENT = 48                # ASSUMED: ids, type, time, location, digest prefix
NS_PER_EVENT = 200                  # ASSUMED: sim cost per event incl. bookkeeping (not measured)

print("== X-B2-1 Fermi (inputs labelled in source) ==\n")

# ---------------------------------------------------------------- nodes
sites_us = NSD_CEMETERIES + CBP_FUNERAL_HOMES + US_CREMATORIES
sites_ca = CA_CEMETERIES_ON_ACTIVE + CA_FUNERAL_HOMES + CA_CREMATORIES
sites = sites_us + sites_ca
origins = US_BLOCK_GROUPS + CA_DAS
line("Sites US (NSD + CBP 812210 + crematories HYP)", fmt(sites_us))
line("Sites Canada (ON active cemeteries + FH + crematories, partial)", fmt(sites_ca))
line("Sites total", fmt(sites))
line("Origins (US BG + CA DA)", fmt(origins))

# ---------------------------------------------------------------- OD matrix
dense_pairs = sites * origins
line("Dense site x origin pairs", fmt(dense_pairs))
line("  dense f32 storage (GiB)", fmt(dense_pairs * 4 / GiB))
K = 25
TYPES = 4  # cemetery, funeral home, crematory, AH/NOR/care centre
knn_pairs = origins * K * TYPES
line(f"K-nearest per origin per type (K={K}, types={TYPES}) pairs", fmt(knn_pairs))
line("  storage at 8 B/pair (u32 site + f32 minutes) (GiB)", fmt(knn_pairs * 8 / GiB))
for reach in (500, 1_500, 3_000):
    sp = sites * reach
    line(f"Sparse <=60 min, mean reach {reach} origins/site: pairs", fmt(sp),
         f"({sp * 8 / GiB:,.2f} GiB)")
market_pairs = sites * CBSAS
line("Site x CBSA principal-city pairs ('distance to markets')", fmt(market_pairs),
     f"({market_pairs * 4 / GiB:,.2f} GiB)")
for rate in (1e5, 1e6):  # U: many-to-many CH table throughput, routes per second per core
    cand = origins * 200 + market_pairs   # 200 straight-line-prefiltered candidates per origin
    line(f"Routing time at {rate:,.0f} routes/s/core (U), 1 core (h)", fmt(cand / rate / 3600))

# ---------------------------------------------------------------- demand cube
geos = US_COUNTIES + CA_CDS
cube = geos * AGE_BANDS * SEXES * MONTHS * YEARS
line("\nDemand cube county/CD x age x sex x month x year (cells)", fmt(cube))
line("  x W ensemble (cells)", fmt(cube * W), f"({cube * W * 4 / GiB:,.2f} GiB f32)")
bg_cube = origins * AGE_BANDS * SEXES * MONTHS * YEARS * W
line("Same at block-group support x W (cells)", fmt(bg_cube), f"({bg_cube * 4 / GiB:,.0f} GiB f32)")
print("  -> BG support is a projection computed on demand from county cells x static BG age shares,")
print("     never stored; storing it is ~", f"{bg_cube / (cube * W):,.0f}", "x the county cube.")

# ---------------------------------------------------------------- H-B2-B national ABM
deaths = US_DEATHS_2025 + CA_DEATHS_2024
ev_year = deaths * EVENTS_PER_CASE
ev_real = ev_year * YEARS
ev_all = ev_real * W
line("\nH-B2-B national ABM: deaths per year (US 2025 + CA 2024)", fmt(deaths))
line("  events per year", fmt(ev_year))
line("  events per realization (25 y)", fmt(ev_real))
line("  events for W realizations", fmt(ev_all))
line("  CPU hours for W realizations at 200 ns/event (ASSUMED)", fmt(ev_all * NS_PER_EVENT * 1e-9 / 3600))
line("  storage if persisted (TiB)", fmt(ev_all * BYTES_PER_EVENT / 1024 ** 4))
print("  -> compute is NOT the binding constraint for H-B2-B; storage and, above all, node-level")
print("     identifiability are (see X-B2-5).")

# ---------------------------------------------------------------- FS-1 focal world
homes = 12                         # FS-1: 8-15 homes (question_of_record)
cases_per_home = 202.4             # FACT E338 (deaths per CBP establishment, 2024/2023)
fs1_cases = homes * cases_per_home
fs1_years = 10
fs1_events = fs1_cases * fs1_years * EVENTS_PER_CASE
line("\nFS-1: 12 homes x 202.4 cases/home/y (E338) = cases/y", fmt(fs1_cases))
line("  share 0.25 (ASSUMED) -> catchment deaths/y", fmt(fs1_cases / 0.25))
line("  events per world (10 y)", fmt(fs1_events))
line("  events x W", fmt(fs1_events * W), f"({fs1_events * W * BYTES_PER_EVENT / GiB:,.2f} GiB)")
pre_ratio = (160_342 + 57_295 + 4_249) / 358_621   # FACT E211 contracts 2025 / E207 services 2025
line("  preneed funeral contracts per service at SCI 2025 (E211/E207)", fmt(pre_ratio))
line("  FS-1 preneed contracts written per year at that ratio", fmt(fs1_cases * pre_ratio))
line("  FS-1 active contracts at ~10 y mean to maturity (E205)", fmt(fs1_cases * pre_ratio * 10))

# ---------------------------------------------------------------- FS-3 company
sci_contracts_y = 160_342 + 57_295 + 4_249     # FACT E211
sci_active = sci_contracts_y * 10              # DERIVATION with E205 "~10 years"
line("\nFS-3: SCI funeral preneed contracts/y (E211)", fmt(sci_contracts_y))
line("  active funeral contracts at ~10 y to maturity", fmt(sci_active))
line("  contract-realizations x W", fmt(sci_active * W), f"({sci_active * 200 / GiB:,.2f} GiB/world @200 B)")
vint, fund, guar, juris, prod, ageb = 20, 3, 2, 55, 4, 8   # ASSUMED cohort key cardinalities
cells = vint * fund * guar * juris * prod * ageb
line("  cohort cells vintage x funding x guarantee x jurisdiction x product x age", fmt(cells))
print("  -> at SCI scale cohort cells (~211k) are ~10x fewer than contracts; for a 12-home FS-1")
print("     cluster contracts (~", f"{fs1_cases * pre_ratio * 10:,.0f}", ") are fewer than cells. One Contract schema,")
print("     cohort = projection; FS-3 may sample contracts at a declared fraction with weights.")

# ---------------------------------------------------------------- FS-2 cemetery
for acres, dens in ((150, 1_000), (200, 1_100), (250, 1_200)):   # E373 density HYPOTHESIS
    gross = acres * dens
    line(f"FS-2 gross ground spaces {acres} ac x {dens}/ac (E373 HYP)", fmt(gross),
         f"x W bits-pair: {gross * W * 2 / 8 / 1024**2:,.1f} MiB")
months = 80 * 12
line("FS-2 steps at month cadence over 80 y", fmt(months))
