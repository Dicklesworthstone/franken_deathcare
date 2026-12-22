#!/usr/bin/env python3
"""Offline owner review of US board evidence and gaps.

python3 -IB scripts/us_license_review.py CBP_DIRECTORY NEW_DIRECTORY [--boards CAPTURE SHA256]

CBP_DIRECTORY holds the Census cbp23us.zip and cbp23st.zip bulk files. With the
original USB snapshot use its raw/ directory. No network, import or site inference.
"""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_boards as board
import us_markets as market
import us_sites as site
from us_sites import require

PINS = {"us": "3f9018f807f1ffd7bcbb00690f9792573bc2bc6bb4cfab9df14ca7ab3eac0862",
        "st": "9fc306ecc4f9633092e2432c2db2acdf53798da0480e6f6beeb953d583b41ede"}
# Scope is funeral and crematory businesses. Cemetery corporations and prepaid
# contract sellers do not fill the funeral establishment gap.
ISSUERS = {
    "NY": ("3.02",), "TX": ("3.03", "3.04"), "IL": ("3.06", "3.07"),
    "CT": ("3.08",), "CO": ("3.09",), "CA": ("3.10",), "FL": ("3.11",),
    "PA": ("3.12",), "OH": ("3.13",), "GA": ("3.14",), "NC": ("3.15",),
    "MI": ("3.16",), "NJ": ("3.17",), "WA": ("3.18",), "AZ": ("3.19",),
    "MO": ("3.20",), "OR": ("3.21",), "MN": ("3.22",),
}


def registry():
    raw = (HERE.parent / "registries/sources.toml").read_bytes()
    rows = tomllib.loads(raw.decode())["source"]
    catalog = {r["id"]: r for r in rows}
    require(len(rows) == len(catalog) and catalog["2.01"]["tier"] == "T0"
            and catalog["2.01"]["access"] == "bulk", "invalid source catalog")
    for key in ["2.01", *(key for keys in ISSUERS.values() for key in keys)]:
        row = catalog[key]
        require(row["status"] == "active" and row["disposition"] == "Admitted"
                and row["tier"] in {"T0", "T1", "T1-SA", "T2"}, "unavailable source")
    return catalog, site.digest(raw)


def controls(directory):
    for stem, pin in PINS.items():
        name = f"cbp23{stem}.zip"
        yield from market.cbp_rows(stem, site.checked(directory / name, pin))


def reconcile(rows):
    """Independently conserve each industry at the published national and state grains."""
    cells = {}
    for r in rows:
        key = r["geo"], r["naics"]
        require(key not in cells and r["state"] == site.STATES.get(r["geo"], "US")
                and type(r["establishments"]) is int and r["establishments"] >= 0,
                "duplicate or inconsistent control")
        cells[key] = r
    require(set(cells) == {(geo, c) for geo in ["US", *site.STATES] for c in market.CODES},
            "missing or unexpected control")
    for code in market.CODES:
        require(sum(cells[g, code]["establishments"] for g in site.STATES)
                == cells["US", code]["establishments"], "state and national totals differ")
    return {state: {c: dict(employers=cells[g, c]["establishments"], row=cells[g, c]["row"])
                    for c in market.CODES} for g, state in {"US": "US", **site.STATES}.items()}


def priorities(cbp, catalog, sources):
    """Rank absent funeral rosters by employer count alone, with ties ordered by state."""
    result = []
    for state in sorted(site.US):
        lanes = []
        for key in ISSUERS.get(state, ()):
            src = catalog[key]
            policy = {"T2": "Aggregate only", "T1-SA": "Separate ODbL store",
                      "T1": "Manual roster check", "T0": "Business projection"}[src["tier"]]
            lanes.append(dict(policy=policy, **{k: src[k] for k in
                                               ("id", "name", "tier", "access", "verification")}))
        source = sources.get(state)
        observations = None
        if source is not None:
            require(state in board.BOARDS and source["source"] == board.BOARDS[state]
                    and catalog[source["source"]]["tier"] == "T0", "outside roster scope")
            observations = {}
            # A historical capture cannot establish absence in a class it never queried.
            observed = sorted(set(source["counts"]) | set(source.get("no_business_rows", ())))
            for kind in observed:
                observations[kind] = (dict(rows=source["counts"][kind][0],
                                           numbered=source["numbered"].get(kind, 0),
                                           unnumbered=source["unnumbered"].get(kind, 0))
                                      if kind in source["counts"] else None)
        missing = not any(v and v["numbered"] for k, v in (observations or {}).items() if k in {"FH", "FES"})
        result.append(dict(state=state, cbp=cbp[state], lanes=lanes, observations=observations,
                           missing_funeral_roster=missing, rank=None))
    result.sort(key=lambda r: (not r["missing_funeral_roster"], -r["cbp"]["812210"]["employers"], r["state"]))
    for rank, r in enumerate(result, 1):
        if r["missing_funeral_roster"]:
            r["rank"] = rank
    return result


def _render(payload):
    template = Path(__file__).with_suffix(".html").read_bytes()
    require(template.count(b"__DATA__") == 1, "invalid review template")
    # A literal closing script tag terminates a data block even inside a JSON string.
    return template.replace(b"__DATA__", site.encoded(payload).replace(b"<", b"\\u003c"))


def build(directory, output, capture=None, pin=None):
    require((capture is None) == (pin is None), "supply the capture and its pin together")
    catalog, registry_pin = registry()
    cbp = reconcile(controls(directory))
    records, sources = [], {}
    if capture is not None:
        board.check_lane(capture, False)
        board.check_lane(output, False)
        bundle = site.decode(site.checked(capture / "capture.json", pin))
        records, sources = board.replay(bundle)
        require(bundle["registry_sha256"] == registry_pin, "changed registry")
    states = priorities(cbp, catalog, sources)
    provenance = dict(registry_sha256=registry_pin, capture_sha256=pin, boards=sources,
                      census={stem: dict(url=f"https://{market.CENSUS}cbp23{stem}.zip", sha256=sha)
                              for stem, sha in PINS.items()})
    page = _render(dict(states=states, national=cbp["US"], records=records, provenance=provenance))
    site.new_output(output, directory, *([capture] if capture else []))
    page_pin = site.write_new(output / "index.html", page)
    index = dict(states=states, national=cbp["US"], provenance=provenance, html_sha256=page_pin)
    states_pin = site.write_new(output / "states.json", site.encoded(index))
    return dict(states_sha256=states_pin, html_sha256=page_pin, jurisdictions=len(states),
                gaps=sum(r["missing_funeral_roster"] for r in states),
                numbered=sum(r["code"] is not None for r in records),
                unnumbered=sum(r["code"] is None for r in records),
                flags=Counter(f for r in records for v in r["versions"] for f in v["flags"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("directory", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--boards", nargs=2, metavar=("CAPTURE", "SHA256"))
    args = parser.parse_args()
    try:
        optional = (Path(args.boards[0]), args.boards[1]) if args.boards else ()
        sys.stdout.buffer.write(site.encoded(build(args.directory, args.output, *optional)))
    except (KeyError, TypeError, ValueError, OSError, AttributeError, csv.Error, zipfile.BadZipFile) as exc:
        parser.error(str(exc))
