#!/usr/bin/env python3
"""Historical VA inventory and locator counts. Only capture uses the network.

python3 -IB scripts/us_va_cemeteries.py capture NEW_EXTERNAL_DIRECTORY
python3 -IB scripts/us_va_cemeteries.py find DIRECTORY INDEX_SHA256 NY [--name Calverton]

The locator is grouped at the publisher. Neither individual records nor unmatched
locator names are saved. A shared label is a lead, never a resolved identity.
"""
import argparse
from collections import Counter, defaultdict
from hmac import compare_digest
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from urllib.parse import urlencode

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_boards as board
import us_sites as site
from us_sites import require

BASE = "https://www.datahub.va.gov"
INVENTORY, LOCATOR = "53xn-r2pz", "3u66-fxug"
VIEWS = {
    INVENTORY: ("4.07", "VA Cemeteries - Address, Location, Contact Information, Burial Space",
                1568324842, 1797016044),
    LOCATOR: ("4.06", "National Cemetery Administration - Gravesite Locator", 1667920504, 1786483277),
}
CC0 = "https://creativecommons.org/publicdomain/zero/1.0/"
PERIOD = "2017-01-01T05:00:00Z/2017-02-03T05:00:00Z"
SPACE = {"Open", "Closed", "Cremation Only"}
REGIONS = site.US | {"PR"}
STATE_CODES = dict(pair.split(":") for pair in (
    "Alabama:AL Alaska:AK Arizona:AZ Arkansas:AR California:CA Colorado:CO Connecticut:CT Delaware:DE "
    "District_of_Columbia:DC Florida:FL Georgia:GA Hawaii:HI Idaho:ID Illinois:IL Indiana:IN Iowa:IA "
    "Kansas:KS Kentucky:KY Louisiana:LA Maine:ME Maryland:MD Massachusetts:MA Michigan:MI Minnesota:MN "
    "Mississippi:MS Missouri:MO Montana:MT Nebraska:NE Nevada:NV New_Hampshire:NH New_Jersey:NJ "
    "New_Mexico:NM New_York:NY North_Carolina:NC North_Dakota:ND Ohio:OH Oklahoma:OK Oregon:OR "
    "Pennsylvania:PA Puerto_Rico:PR Rhode_Island:RI South_Carolina:SC South_Dakota:SD Tennessee:TN "
    "Texas:TX Utah:UT Vermont:VT Virginia:VA Washington:WA West_Virginia:WV Wisconsin:WI Wyoming:WY"
).split())
MIN_GROUP = 10
GROUP_LIMIT = 50000
COUNTS = "count(*) as n,count(cem_name) as named,count(distinct cem_name) as labels,count(location_point) as geo"
QUERIES = {
    "inventory": (INVENTORY, {"$select": "state,cemetery_name,longitude,latitude,burial_space", "$order": ":id"}),
    "spaces": (INVENTORY, {"$select": "burial_space,count(*) as n", "$group": "burial_space",
                           "$order": "burial_space"}),
    "total": (LOCATOR, {"$select": COUNTS}),
    "states": (LOCATOR, {"$select": "state," + COUNTS, "$group": "state", "$order": "state", "$limit": 500}),
    "coverage": (LOCATOR, {"$query": "SELECT state,cem_name,count(*) as n,count(location_point) as geo "
                           f"GROUP BY state,cem_name HAVING count(*) >= {MIN_GROUP} "
                           "|> SELECT state,count(*) as groups,sum(n) as n,sum(geo) as geo "
                           "GROUP BY state ORDER BY state LIMIT 500"}),
    "groups": (LOCATOR, {"$select": "state,cem_name,count(*) as n,count(location_point) as geo",
                         "$group": "state,cem_name", "$having": f"count(*) >= {MIN_GROUP}",
                         "$order": "state,cem_name", "$limit": GROUP_LIMIT, "$offset": 0}),
}
PINS = {
    "inventory": "301c57caeb3a50e93e791759b6e72fe49369f85a9eee3e6ddd0477c37b2d91b9",
    "spaces": "5010d210e941baffd14915f8951cf3e6743720c522f89707bf17cf47cbff5403",
    "total": "a09bb74ad127d2ec5992f708daf9bd417e9961799e80f23d502855777a0c1441",
    "states": "be012bb328ce39eaa9badc45959baf2e29b261e747866ddc97a8dad8be277910",
    "coverage": "da3d0260f604f08c433cbf63152bf4d169adb03b9d6775c0d727b5f377b1ddc3",
    "groups": "d10b308adf39a3fe4b2cbf0513ddcb789eb9c870f85096aa423a88f6d8c2dde1",
}
LIMITATIONS = ("2017 inventory, rows updated 2019-09-12. Locator rows updated 2022-11-08. "
               "A candidate shares a normalized name and state among groups of at least 10 records. "
               "Archive counts cannot establish annual interments, identity, operation or current space.")


def _registry():
    folder = HERE.parent / "registries"
    registry = (folder / "sources.toml").read_bytes()
    sources = tomllib.loads(registry.decode())["source"]
    excluded = site.checked(folder / "excluded_sources.toml",
                            "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    blocked = {r["source_id"] for r in tomllib.loads(excluded.decode())["excluded"]}
    for view, (key, *_) in VIEWS.items():
        rows = [r for r in sources if r["id"] == key]
        require(key not in blocked and len(rows) == 1, "excluded or missing VA source")
        r = rows[0]
        require(view in r["name"] and r["publisher"] == "VA" and r["access"] == "Socrata"
                and r["verification"] == "V" and r["status"] == "active"
                and r["tier"] == "T0" and r["disposition"] == "Admitted", "VA admission changed")
    return site.digest(registry)


def _revision(view, meta):
    source, name, updated, modified = VIEWS[view]
    fields = meta["metadata"]["custom_fields"]["Common Core 3"]
    require(meta["id"] == view and meta["name"] == name and meta["rowsUpdatedAt"] == updated
            and meta["viewLastModified"] == modified and fields["Publisher"] == "Department of Veterans Affairs"
            and fields["License"] == CC0 and fields["Public Access Level"] == "public"
            and fields.get("Temporal Applicability") == (PERIOD if view == INVENTORY else None),
            "unreviewed VA source revision")
    return dict(source=source, view=view, name=name, rows_updated=updated, modified=modified,
                publisher=fields["Publisher"], license=CC0, period=fields.get("Temporal Applicability"))


def _number(text):
    require(isinstance(text, str) and re.fullmatch(r"0|[1-9][0-9]{0,8}", text), "invalid VA count")
    return int(text)


def _control(row):
    n, named, labels, geo = (_number(row[k]) for k in ("n", "named", "labels", "geo"))
    require(n == named and 0 < labels <= n and geo <= n, "invalid locator control")
    return dict(records=n, labels=labels, geocoded=geo)


def _inventory(rows, spaces):
    expected = {r["burial_space"]: _number(r["n"]) for r in spaces}
    require(expected.keys() == SPACE and len(expected) == len(spaces), "invalid space controls")
    seen = set()
    result = []
    for position, row in enumerate(rows, 1):
        require(set(row) == {"state", "cemetery_name", "latitude", "longitude", "burial_space"},
                "unexpected inventory projection")
        state = STATE_CODES.get(row["state"].replace(" ", "_"))
        name = row["cemetery_name"]
        point = site.optional_point(row["latitude"], row["longitude"])
        key = (state, name, tuple(point or []))
        require(state in REGIONS and site.normalized(name) and key not in seen, "invalid or repeated VA entry")
        seen.add(key)
        result.append(dict(row=position, state=state, name=name, lat_lon=point, historical_space=row["burial_space"]))
    require(Counter(r["historical_space"] for r in result) == expected, "VA space counts disagree")
    return result


def _groups(states, groups, total, coverage):
    require(0 < len(states) < 500 and 0 < len(coverage) < 500 and 0 < len(groups) < GROUP_LIMIT,
            "incomplete or capped locator page")
    controls = {r.get("state"): _control(r) for r in states}
    require(len(states) == len(controls) and REGIONS <= controls.keys(), "missing or duplicate jurisdiction")
    for key in ("records", "geocoded"):
        require(sum(x[key] for x in controls.values()) == total[key], "locator control mismatch")
    require(max(x["labels"] for x in controls.values()) <= total["labels"] <=
            sum(x["labels"] for x in controls.values()), "impossible distinct-name control")
    seen = set()
    candidates = defaultdict(list)
    large = defaultdict(Counter)
    for row in groups:
        state, name = row.get("state"), row["cem_name"]
        require(state in controls and (state, name) not in seen and isinstance(name, str)
                and not set(row) - {"state", "cem_name", "n", "geo"}, "invalid or repeated locator group")
        seen.add((state, name))
        n, geo = _number(row["n"]), _number(row["geo"])
        require(n >= MIN_GROUP and geo <= n, "invalid locator group size")
        large[state].update(records=n, geocoded=geo, labels=1)
        if state in REGIONS:
            candidates[state, site.normalized(name)].append(dict(records=n, geocoded=geo))
    # An omitted large group can fit inside the small-group remainder. Cross-check
    # against an independent server-side rollup before calculating that remainder.
    expected = {r.get("state"): dict(records=_number(r["n"]), geocoded=_number(r["geo"]),
                                     labels=_number(r["groups"])) for r in coverage}
    require(len(expected) == len(coverage) and expected == large, "incomplete locator groups")
    for state, row in controls.items():
        included = large[state]
        small = row["records"] - included["records"]
        labels = row["labels"] - included["labels"]
        require(0 <= labels <= small <= (MIN_GROUP - 1) * labels
                and 0 <= row["geocoded"] - included["geocoded"] <= small, "unreconciled locator remainder")
        row.update(below_threshold=small, below_threshold_labels=labels)
    return controls, candidates


def reconcile(inventory, spaces, total, states, groups, coverage):
    """Count archive labels separately from inventory rows. Retain no unmatched locator names."""
    require(len(total) == 1, "missing locator total")
    overall = _control(total[0])
    archive, candidates = _groups(states, groups, overall, coverage)
    observations = _inventory(inventory, spaces)
    occurrences = Counter((r["state"], site.normalized(r["name"])) for r in observations)
    for row in observations:
        key = row["state"], site.normalized(row["name"])
        hits = candidates.get(key, [])
        if not hits:
            match = "unmatched"
        elif occurrences[key] != 1 or len(hits) != 1:
            match = "ambiguous"
        else:
            match = "candidate"
        row.update(match=match, locator=hits[0] if match == "candidate" else None)
    # Distinct labels are not additive across states. Keep the all-source control separate.
    other = {k: sum(r[k] for code, r in archive.items() if code not in REGIONS)
             for k in ("records", "geocoded", "below_threshold")}
    overall.update(groups_at_threshold=len(groups), below_threshold=sum(r["below_threshold"] for r in archive.values()))
    return dict(archive=overall, jurisdictions={k: archive[k] for k in sorted(REGIONS)},
                other_or_missing=other, inventory=observations, limitations=LIMITATIONS)


def _render(data):
    template = Path(__file__).with_suffix(".html").read_bytes()
    require(template.count(b"__DATA__") == 1, "invalid VA template")
    return template.replace(b"__DATA__", site.encoded(data).replace(b"<", b"\\u003c"))


def capture(directory):
    """Publish a self-contained offline browser and a deterministic index with separate retrieval evidence."""
    registry = _registry()
    site.new_output(directory)
    receipts = {}

    def read(key, url, pin=None):
        response = board._fetch(url)
        raw = response.pop("body")
        receipts[key] = response
        require(pin is None or compare_digest(response["sha256"], pin), "unexpected VA response digest")
        return site.decode(raw)

    def versions(step):
        return {view: _revision(view, read(step + view, BASE + "/api/views/" + view)) for view in VIEWS}

    before = versions("before-")
    inputs = {}
    for key, (view, query) in QUERIES.items():
        url = BASE + "/resource/" + view + ".json?" + urlencode(query)
        inputs[key] = read(key, url, PINS[key])
    data = reconcile(**inputs)
    require(versions("after-") == before and _registry() == registry, "VA source changed during capture")
    data["provenance"] = dict(views=before, registry_sha256=registry, pins=PINS,
                              queries={key: receipts[key]["url"] for key in QUERIES})
    html = site.write_new(directory / "index.html", _render(data))
    index = site.write_new(directory / "index.json", site.encoded(dict(data, html_sha256=html)))
    receipt = site.write_new(directory / "receipt.json", site.encoded(dict(requests=receipts, index_sha256=index)))
    return dict(index_sha256=index, html_sha256=html, receipt_sha256=receipt,
                matches=Counter(r["match"] for r in data["inventory"]))


def find(directory, pin, state, name=None):
    """Return the unfiltered jurisdiction control alongside matching inventory rows."""
    require(state in REGIONS and (name is None or site.normalized(name)), "invalid VA search")
    data = site.decode(site.checked(directory / "index.json", pin))
    require(data["provenance"]["registry_sha256"] == _registry() and data["provenance"]["pins"] == PINS,
            "VA source revision changed")
    rows = [r for r in data["inventory"] if r["state"] == state
            and (name is None or site.normalized(name) in site.normalized(r["name"]))]
    return dict(state=state, archive=data["jurisdictions"][state], inventory=rows,
                limitations=data["limitations"], views=data["provenance"]["views"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture").add_argument("directory", type=Path)
    search = commands.add_parser("find")
    search.add_argument("directory", type=Path)
    search.add_argument("pin")
    search.add_argument("state")
    search.add_argument("--name")
    args = parser.parse_args()
    try:
        result = (capture(args.directory) if args.command == "capture"
                  else find(args.directory, args.pin, args.state, args.name))
    except (ValueError, KeyError, TypeError, AttributeError, OSError, subprocess.SubprocessError) as exc:
        parser.error(f"VA verification failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(result))
