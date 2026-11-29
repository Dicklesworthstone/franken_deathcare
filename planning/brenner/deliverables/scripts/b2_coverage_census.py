#!/usr/bin/env python3
"""X-B2-5: evidence coverage of national asset-graph attributes (pass B2, pane cc_2).

Two parts.
(1) Arithmetic on MOR_CASE counts: for each node class and attribute, how many nodes
    could carry DIRECT evidence (an observation about that site), as an upper bound
    (joins to NSD points are assumed perfect, which they are not).
(2) A parse of planning/research/R6_public_data_catalog.csv (path passed as argv[1]):
    site-level sources by licence tier.
Run with `python3 -I b2_coverage_census.py <R6 catalog csv>`.
"""
import csv
import collections
import sys

NSD = 187_289                     # E330
CBP_FH = 15_183                   # E335
US_CREM_HYP = 3_000               # E331 HYPOTHESIS

status_sources = {                # cemetery operating-status evidence, per site
    "NY DOS locations (active/abandoned/dissolved)": 1_767,   # E343
    "VA cemeteries list Open/Closed (stale 2019)": 170,       # E334
    "FL FGDL OPERATING field (some fields from Find a Grave)": 3_880,  # E353
    "IL IDFPR authorities + exempt + partially exempt (no street address)": 187 + 800 + 991,  # E347
}
s_up = sum(status_sources.values())
print("== X-B2-5 national coverage census (upper bounds) ==")
print("Cemetery operating status, direct per-site evidence:")
for k, v in status_sources.items():
    print(f"  {v:>7,}  {k}")
print(f"  {s_up:>7,}  total = {s_up / NSD:.1%} of NSD {NSD:,} points (upper bound, no de-duplication)")
print(f"Cemetery remaining inventory, direct evidence: 0 sites (E373) = 0.0%")
print(f"Cemetery interment activity proxy: VA Gravesite Locator, 148,139 distinct cemetery NAMES, frozen 2022,"
      f" veterans with VA markers since 1997 only (E334) - activity signal, not inventory")
tx = 208
print(f"Crematory annual volume, direct evidence: TX {tx} numeric rows (E345) = {tx / US_CREM_HYP:.1%} of ~{US_CREM_HYP:,} (HYP)")
fh_geo_open = {"CT DPH active funeral homes": 291, "NY DOH mortuary facilities (T2)": 1_544}
fh_up = sum(fh_geo_open.values())
print(f"Funeral-home located register rows (CT {291} + NY {1_544}; CA DCA count OPEN): {fh_up:,} = {fh_up / CBP_FH:.1%} of CBP {CBP_FH:,}")
print(f"  plus OSM shop=funeral_directors 5,796 (ODbL layer) = {5_796 / CBP_FH:.1%} (E332)")
print("Funeral-home annual case volume, direct evidence: 0 sites (E374) = 0.0%")
print("Per-entity preneed or care trust balance: 0 entities published (E279, E375); aggregates only (ON, SCI, CSV)")

print("\n-- R6 catalog: site-level sources by tier --")
site_words = ("licensee", "facility", "establishment", "point", "polygon", "cemetery", "record",
              "memorial", "site", "crematory", "entity", "parcel", "organization")
rows = list(csv.DictReader(open(sys.argv[1], newline="")))
site_rows = [r for r in rows if any(w in r["geo_granularity"].lower() for w in site_words)]
by_tier = collections.Counter(r["tier"] for r in site_rows)
print(f"catalog rows {len(rows)}; site-level rows {len(site_rows)}; by tier: {dict(sorted(by_tier.items()))}")
kw = {"volume": ("volume", "cremations", "case"), "status": ("status", "active", "open/closed", "abandon"),
      "inventory": ("inventory", "unsold", "remaining")}
for name, words in kw.items():
    hits = [r["id"] for r in site_rows if any(w in (r["frankendeathcare_use"] + " " + r["role"]).lower() for w in words)]
    print(f"  site-level rows whose use/role mentions {name!r}: {len(hits)} {hits[:12]}")
