#!/usr/bin/env python3
"""B1 substrate probe for FrankenDeathcare (read-only; run with `python3 -I`).

Usage:
    python3 -I b1_substrate_probe.py [CRATESIO_CACHE_DIR]

Sections
  P1  asupersync universe check: which in-process compositions of published suite
      crates resolve to ONE asupersync package id, for candidate 0.6.2 vs 0.7.0.
      Requirements were fetched from https://crates.io/api/v1/crates/<c>/<v>/dependencies
      on 2026-11-28 (generic User-Agent). If a cache dir with <crate>_<ver>_deps.json
      files is given, the table is re-derived from those files and compared.
  P2  FS-1 Fermi: share of operating cost that is physics-sensitive (what FrankenSim
      could move) versus total revenue.
  P3  FS-1 retort capacity: retort-hours needed vs available, sensitivity to cycle time.
  P4  FA legal-entity counts per flagship under two trust topologies (256 cap, E078).
  P5  National asset graph in-memory Fermi (is a projection DB needed at M0?).
  P6  asupersync spawn overhead per gym campaign: task per episode vs task per event.

Every input is tagged with its MOR_CASE id or ASSUMED. Nothing here is a measurement
of FrankenDeathcare; it is arithmetic on cited inputs.
"""
import json
import os
import sys

# ---------------------------------------------------------------- P1 ----
# (crate, version, req, optional, role)  -- normal-kind edges only
PUBLISHED = [
    ("fsqlite-core", "0.5.1", "^0.6.2", False, "projection DB (via fsqlite 0.5.1)"),
    ("fastmcp-rust", "0.14.0", "=0.6.2", False, "MCP server"),
    ("frankensearch", "0.8.0", "^0.6.2", False, "search"),
    ("franken_markdown", "0.9.0", "^0.6.2", True, "report rendering (batch feature only)"),
    ("ftui-runtime", "0.11.1", "^0.7.0", True, "TUI (asupersync-executor feature only)"),
    ("fp-runtime", "0.7.1", "^0.7.0", True, "frames (asupersync feature only)"),
    ("fnx-runtime", "0.4.1", ">=0.3.4,<0.7", True, "graphs (asupersync-integration only)"),
    ("ftts-core", "0.1.12", "^0.7.0", False, "TTS (out of process anyway)"),
    ("fsci-opt", "0.5.1", None, False, "optimisation"),
    ("fsci-stats", "0.5.1", None, False, "statistics"),
    ("franken-decision", "0.7.0", None, False, "decision/evidence types"),
]


def parse(v):
    return tuple(int(x) for x in v.split("."))


def satisfies(ver, req):
    """Minimal Cargo semver matcher for the forms that occur above."""
    v = parse(ver)
    for clause in req.split(","):
        c = clause.strip()
        if c.startswith("^"):
            b = parse(c[1:])
            # caret on 0.y.z: >=0.y.z, <0.(y+1).0
            upper = (0, b[1] + 1, 0) if b[0] == 0 else (b[0] + 1, 0, 0)
            if not (b <= v < upper):
                return False
        elif c.startswith("="):
            if v != parse(c[1:]):
                return False
        elif c.startswith(">="):
            if not v >= parse(c[2:]):
                return False
        elif c.startswith("<"):
            if not v < parse(c[1:]):
                return False
        else:
            raise ValueError(c)
    return True


def p1(cache_dir):
    print("P1  asupersync universes (normal edges; optional edges counted only if enabled)")
    if cache_dir:
        mism = 0
        for crate, ver, req, opt, _ in PUBLISHED:
            path = os.path.join(cache_dir, f"{crate}_{ver}_deps.json")
            if not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as fh:
                deps = json.load(fh).get("dependencies", [])
            got = sorted({(d["req"].replace(" ", ""), d["optional"]) for d in deps
                          if d.get("crate_id") == "asupersync" and d.get("kind") == "normal"})
            want = [] if req is None else [(req, opt)]
            if got != want:
                mism += 1
                print(f"    CACHE MISMATCH {crate} {ver}: cache={got} table={want}")
        print(f"    cache re-check: {mism} mismatches")
    for cand in ("0.6.2", "0.7.0"):
        ok, bad = [], []
        for crate, ver, req, opt, role in PUBLISHED:
            if req is None:
                ok.append(f"{crate} (no asupersync edge)")
                continue
            tag = " [optional]" if opt else ""
            (ok if satisfies(cand, req) else bad).append(f"{crate}{tag}")
        print(f"    candidate {cand}: compatible in-process = {len(ok)}; incompatible = {len(bad)}")
        print(f"      incompatible: {', '.join(bad) or '-'}")
    # required (non-optional) runtime-bearing edges per candidate
    for cand in ("0.6.2", "0.7.0"):
        req_bad = [c for c, v, r, o, _ in PUBLISHED if r and not o and not satisfies(cand, r)]
        print(f"    candidate {cand}: REQUIRED edges that force out-of-process: {req_bad}")


# ---------------------------------------------------------------- P2 ----
def p2():
    print("\nP2  FS-1 physics-sensitive opex share (Fermi)")
    homes = (8, 15)                    # QoR FS-1
    cems = (2, 4)                      # QoR FS-1
    services_per_home = 241.5          # E229 (SCI 2025)
    rev_per_home = 1.62e6              # E229
    rev_per_cem = 3.81e6               # E229
    crem_share = 0.628                 # E238 CANA US 2025
    therms = (12, 25)                  # E283 warm/cold start
    gas_price = (0.8, 1.6)             # ASSUMED $/therm [U]; R7 states none (E284)
    wear = 14.29 + 21.67               # E284 hearth + reline per case
    cooler_kw = 5275 / 2.65 / 1000     # E180 q_nom / COP -> electrical kW at full duty
    duty = (0.3, 0.6)                  # ASSUMED
    kwh_price = (0.10, 0.20)           # ASSUMED $/kWh [U]
    coolers = (3, 6)                   # ASSUMED walk-ins + cabinets across the cluster
    for lo_hi in (0, 1):
        h, c = homes[lo_hi], cems[lo_hi]
        services = h * services_per_home
        cremations = services * crem_share
        revenue = h * rev_per_home + c * rev_per_cem
        gas = cremations * therms[lo_hi] * gas_price[lo_hi]
        wear_cost = cremations * wear
        cool = coolers[lo_hi] * cooler_kw * duty[lo_hi] * 8760 * kwh_price[lo_hi]
        phys = gas + wear_cost + cool
        print(f"    {'low' if lo_hi == 0 else 'high'}: homes={h} cems={c} services={services:,.0f} "
              f"cremations={cremations:,.0f} revenue=${revenue/1e6:,.1f}M")
        print(f"      gas=${gas/1e3:,.0f}k wear=${wear_cost/1e3:,.0f}k cooler-energy=${cool/1e3:,.1f}k "
              f"-> physics-sensitive=${phys/1e3:,.0f}k = {100*phys/revenue:.2f}% of revenue")


# ---------------------------------------------------------------- P3 ----
def p3():
    print("\nP3  FS-1 retort capacity vs cycle time")
    cremations = (8 * 241.5 * 0.628, 15 * 241.5 * 0.628)   # from P2 inputs
    retorts = (2, 3)                   # QoR FS-1
    days, shift_h = 250, 10            # ASSUMED one long shift, weekdays
    bariatric = 0.10                   # ASSUMED share of 3.0 h cases
    for cyc in (1.5, 2.0, 2.5):        # E280/E283: 45-150 min range; 2.0 h default
        for i in (0, 1):
            need = cremations[i] * ((1 - bariatric) * cyc + bariatric * 3.0)
            have = retorts[i] * days * shift_h
            print(f"    cycle={cyc:.1f}h cremations={cremations[i]:,.0f} retorts={retorts[i]} "
                  f"need={need:,.0f}h have={have:,}h utilisation={100*need/have:.0f}%")


# ---------------------------------------------------------------- P4 ----
def p4():
    print("\nP4  FA legal entities per flagship (cap 256, E078)")
    fs1 = {"opcos": (1, 3), "preneed funeral trust": (1, 1),
           "cemetery merch/service trust": (1, 1), "perpetual-care trusts (per cemetery)": (2, 4),
           "pre-construction trust": (0, 1)}
    lo = sum(v[0] for v in fs1.values()); hi = sum(v[1] for v in fs1.values())
    print(f"    FS-1: {lo}-{hi} entities")
    print("    FS-2: 3-5 entities (opco, care trust, preneed trust, pre-construction trust, nonprofit affiliate)")
    juris = 44 + 1 + 1 + 8             # E200: 44 states, DC, PR, 8 provinces
    cemeteries = 506                   # E200 (2026-09-30)
    opcos = juris                      # ASSUMED one reporting entity per jurisdiction
    master = opcos + juris * 3         # funeral preneed, cemetery preneed, care per jurisdiction
    per_cem = opcos + juris * 2 + cemeteries
    print(f"    FS-3 SCI-scale, master trusts per (jurisdiction, type): {master} "
          f"({'fits' if master <= 256 else 'exceeds'} 256)")
    print(f"    FS-3 SCI-scale, care trust per cemetery: {per_cem} "
          f"({'fits' if per_cem <= 256 else 'exceeds'} 256; x{per_cem/256:.1f})")


# ---------------------------------------------------------------- P5 ----
def p5():
    print("\nP5  national asset graph held in memory (projection DB needed at M0?)")
    cem_points = 187_289               # E330 NSD
    fh_us, fh_ca = 15_401, 1_674       # E237 NFDA; E352 StatCan with+without employees
    crem = 3_500                       # ASSUMED upper prior (E331 HYPOTHESIS ~3,000+)
    bg_us, da_ca = 242_000, 58_000     # ASSUMED [U] 2020 block groups; 2021 dissemination areas
    k = 500                            # ASSUMED catchment pairs per service site
    sites = fh_us + fh_ca + crem
    pair_b = 12                        # u32 site, u32 area, f32 minutes
    pairs = sites * k
    node_b = 128                       # ASSUMED per-node record
    nodes = cem_points + sites + bg_us + da_ca
    print(f"    nodes={nodes:,} x {node_b} B = {nodes*node_b/2**20:,.0f} MiB")
    print(f"    service-site pairs={pairs:,} x {pair_b} B = {pairs*pair_b/2**20:,.0f} MiB")
    cem_pairs = cem_points * 50        # ASSUMED 50 nearest areas per cemetery
    print(f"    cemetery pairs={cem_pairs:,} x {pair_b} B = {cem_pairs*pair_b/2**20:,.0f} MiB")


# ---------------------------------------------------------------- P6 ----
def p6():
    print("\nP6  asupersync spawn overhead per confirmation request")
    spawn_us = (4.4, 10.7)             # E113 spawn+join on 4 workers
    n = (242, 532)                     # E058 forestry power register episodes per request
    events = 10 * 2_700 * 20           # ASSUMED FS-1: 10 years x ~2,700 cases/yr x 20 events
    for i in (0, 1):
        per_ep = n[i] * spawn_us[i] / 1e6
        per_ev = n[i] * events * spawn_us[i] / 1e6
        print(f"    n={n[i]} spawn={spawn_us[i]}us: task/episode={per_ep*1e3:.1f} ms; "
              f"task/event={per_ev/60:,.1f} min overhead")


if __name__ == "__main__":
    p1(sys.argv[1] if len(sys.argv) > 1 else None)
    p2()
    p3()
    p4()
    p5()
    p6()
