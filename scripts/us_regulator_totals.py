#!/usr/bin/env python3
"""Internal R-08 moments only. Capture requires pdftotext and pypdf (tested with 6.4.2).

python3 -IB scripts/us_regulator_totals.py capture NEW_EXTERNAL_DIRECTORY
python3 -IB scripts/us_regulator_totals.py show DIRECTORY RECEIPT_SHA256 [--county 36001]

Only capture contacts the publishers. Keep the two files together on owner storage.
No source documents, identifiers, names or per-facility measures are persisted.
"""
import argparse
from datetime import date, datetime, timezone
from hmac import compare_digest
from io import BytesIO
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from urllib.parse import urlencode

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_sites as site
from us_sites import require

NY = "https://pubgis.health.ny.gov/arcgis/rest/services/mortuaries/MapServer/0"
TX = "https://tfsc.texas.gov/wp-content/uploads/2026/11/"
FIELDS = ("FID", "Fac_Type", "State", "FIPS", "Capacity")
COUNTIES = frozenset(f"36{n:03d}" for n in range(1, 124, 2))
NY_VINTAGE = date(2026, 7, 20)
REPORTS = {
    2023: ("2023-CREMATORY-ANNUAL-REPORT.pdf", "License # Name TOTAL", "Not Reported",
           (38, 39, 39, 39, 39, 11)),
    2024: ("2024-Crematory-Report-List.pdf", "License # Name #", "--", (43, 44, 44, 44, 39)),
}
# A changed exclusion set requires checking the domains and URLs again before any fetch.
EXCLUSIONS = "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab"
SOURCES = {
    "3.02": ("NY DOH registered mortuary facilities", "NY Department of Health", "ArcGIS REST"),
    "3.03": ("TX TFSC annual crematory report list", "Texas Funeral Service Commission", "PDF"),
}
PINS = {
    "layer": "8b74fb68d6976303344d1964274207aa4b3ecffc634bdd99d709c578518d1b0b",
    "count": "f57eb5882a917e8535e0e77fb11a13f9c2718be14f7005102f7a0da062bf6bc2",
    "ids": "f618553776072b7e854b8a815bebe2022ba59040b6d4e5a43c91f0314e465083",
    "features": "a8afcc0797add8a8a459d3786f97d318b1e86cb59b9f0a95622403b631587bf1",
    "2023": "717735f52ee65ccec807faf690a152b4838551864763bd5fd85dabed32f4d9e8",
    "2024": "40642d4069430d0d63b7c4e1be690bb21c7dbfd6f6714692c827bd7f1bf55b87",
}
R6_2024 = dict(rows=210, numeric=208, reported_episodes=131025)
RIGHTS = dict(tier="T2", lane="L-INT", rule="R-08", sensitivity="Internal",
              obligations=["NoRedistribution"], purposes=["Calibration"], form="Moments",
              retention="Indefinite", public=False)


def _check_sources(rows, excluded):
    for key, expected in SOURCES.items():
        require(all(r["source_id"] != key for r in excluded), "excluded regulator")
        matches = [r for r in rows if r["id"] == key]
        require(len(matches) == 1, "missing or repeated regulator")
        row = matches[0]
        require((row["name"], row["publisher"], row["access"]) == expected
                and row["tier"] == "T2" and row["status"] == "active" and row["fact"] is True
                and row["verification"] == "V" and row["disposition"] == "Admitted",
                "source admission changed")


def _provenance():
    folder = HERE.parent / "registries"
    excluded = site.checked(folder / "excluded_sources.toml", EXCLUSIONS)
    registry = (folder / "sources.toml").read_bytes()
    _check_sources(tomllib.loads(registry.decode())["source"], tomllib.loads(excluded.decode())["excluded"])

    def query(**options):
        return NY + "/query?" + urlencode(dict(where="1=1", **options, f="json"))

    urls = dict(layer=NY + "?f=json", count=query(returnCountOnly="true"),
                ids=query(returnIdsOnly="true"), features=query(returnGeometry="false", outFields=",".join(FIELDS)))
    urls.update({str(year): TX + report[0] for year, report in REPORTS.items()})
    inputs = {}
    for key, url in urls.items():
        source = "3.03" if key in {"2023", "2024"} else "3.02"
        inputs[key] = dict(source=source, publisher=SOURCES[source][1], url=url, sha256=PINS[key])
    return dict(inputs=inputs, registry_sha256=site.digest(registry), excluded_sha256=EXCLUSIONS)


def _verified(key, response):
    data = response[:-3]
    require(response[-3:] == b"200" and compare_digest(site.digest(data), PINS[key]),
            f"unexpected response or source drift for {key}")
    return data


def _fetch(key, url):
    # No redirect, curl configuration, cache file or response body on error.
    result = subprocess.run(["curl", "-q", "--proto", "=https", "--silent", "--fail",
                             "--max-time", "30", "--max-filesize", "262144", "--write-out", "%{http_code}", url],
                            capture_output=True, check=True, timeout=35)
    return _verified(key, result.stdout)


def _ny_header(layer, count, ids, page):
    require(layer["id"] == 0 and layer["name"] == "mortuaries" and layer["type"] == "Feature Layer",
            "wrong NY layer")
    vintage = re.search(r"Updated ([0-9]{2}/[0-9]{2}/[0-9]{4})\.$", layer["description"])
    require(vintage and datetime.strptime(vintage[1], "%m/%d/%Y").date() == NY_VINTAGE,
            "unexpected NY vintage")
    require(type(count) is int and 0 < count <= layer["maxRecordCount"]
            and ids["objectIdFieldName"] == "FID" and len(ids["objectIds"]) == count
            and len(page["features"]) == count, "incomplete NY count")
    expected = {key: "esriFieldTypeString" for key in FIELDS}
    expected["FID"] = "esriFieldTypeOID"
    for obj in (layer, page):
        fields = {f["name"]: f["type"] for f in obj["fields"]}
        require(len(fields) == len(obj["fields"]) and expected.items() <= fields.items(), "NY field drift")
    require(len(page["fields"]) == len(expected), "unexpected NY projection")
    for obj in (ids, page):
        require("error" not in obj and obj.get("exceededTransferLimit", False) is False,
                "truncated NY query")
    keys = ids["objectIds"]
    require(all(type(k) is int and k >= 0 for k in keys) and len(set(keys)) == count, "invalid NY IDs")
    return set(keys)


def new_york(layer, count, ids, page):
    """Count published features, with an explicit denominator for capacity availability."""
    pending = _ny_header(layer, count, ids, page)
    by_county = {}
    for feature in page["features"]:
        row = feature["attributes"]
        require(set(feature) == {"attributes"} and set(row) == set(FIELDS)
                and row["Fac_Type"] == "mortuary" and row["State"] == "NY"
                and row["FIPS"] in COUNTIES, "unexpected NY feature")
        key = row["FID"]
        require(type(key) is int and key in pending, "duplicate or unexpected NY feature ID")
        pending.remove(key)
        value = row["Capacity"]
        missing = value in ("-", "", None)
        require(missing or (isinstance(value, str) and re.fullmatch(r"[0-9]{1,9}", value)),
                "unknown NY capacity token")
        county = by_county.setdefault(row["FIPS"], dict(features=0, capacity_missing=0,
                                                       capacity_numeric=0, capacity_zero=0))
        county["features"] += 1
        county["capacity_missing" if missing else "capacity_numeric"] += 1
        county["capacity_zero"] += int(not missing and int(value) == 0)
    require(not pending, "incomplete NY IDs")
    return _ny_summary(by_county)


def _ny_summary(by_county):
    require(by_county.keys() == COUNTIES, "incomplete NY county coverage")
    total = dict(features=0, capacity_missing=0, capacity_numeric=0, capacity_zero=0)
    for county in by_county.values():
        require(county.keys() == total.keys() and all(type(x) is int and x >= 0 for x in county.values())
                and county["capacity_missing"] + county["capacity_numeric"] == county["features"] > 0
                and county["capacity_zero"] <= county["capacity_numeric"], "invalid NY aggregate")
        for key in total:
            total[key] += county[key]
    return dict(source="3.02", updated=NY_VINTAGE.isoformat(), unit="MortuaryRegistrationFeature",
                state=total, counties=by_county, capacity_estimate=None,
                limitation="Registration features do not establish operation or the units of capacity.")


def _parse_report(year, pages):
    require(type(year) is int and year in REPORTS, "unsupported Texas calendar year")
    _, header, unknown, sizes = REPORTS[year]
    lines = [[" ".join(s.split()) for s in p.splitlines() if s.strip()] for p in pages]
    # The 2023 spreadsheet export includes three empty pages and three detached marks.
    trailer = [[], [], [], ["X", "x"], ["x"]] if year == 2023 else []
    require(lines[len(sizes):] == trailer and tuple(map(len, lines[:len(sizes)])) == (sizes[0] + 1, *sizes[1:]),
            "Texas report page layout changed")
    require(lines[0].pop(0) == header, "wrong Texas header")
    seen = set()
    result = []
    for page in lines[:len(sizes)]:
        values = []
        for line in page:
            match = re.fullmatch(r"([0-9]{3,4}) (.+) ([0-9]{1,9}|" + re.escape(unknown) + ")", line)
            require(match is not None, "invalid Texas report row")
            key = int(match[1])
            require(key > 0 and key not in seen, "invalid or duplicate Texas identifier")
            seen.add(key)
            values.append((key, None if match[3] == unknown else int(match[3])))
        result.append(values)
    return result


def texas(year, poppler, pypdf):
    """Compare independent page transcripts in memory. Return only aggregate measurements."""
    rows = _parse_report(year, poppler)
    require(rows == _parse_report(year, pypdf), "Texas decoders disagree")
    observations = [value for page in rows for _, value in page if value is not None]
    count = sum(map(len, rows))
    return _tx_summary(year, len(observations), observations.count(0),
                       sum(observations) if observations else None, count)


def _tx_summary(year, numeric, zero, episodes, count):
    require(type(count) is int and count == sum(REPORTS[year][3])
            and type(zero) is int and type(numeric) is int and 0 <= zero <= numeric <= count
            and (episodes is None if not numeric else type(episodes) is int
                 and episodes >= numeric - zero and (episodes == 0) == (numeric == zero)),
            "invalid Texas aggregate")
    measured = dict(rows=count, numeric=numeric, missing=count - numeric,
                    zero=zero, reported_episodes=episodes)
    comparison = None
    if year == 2024:
        delta = {k: measured[k] - n if measured[k] is not None else None for k, n in R6_2024.items()}
        comparison = dict(reference=R6_2024, observed_minus_reference=delta,
                          status="conflict" if any(d != 0 for d in delta.values()) else "matched")
    return dict(source="3.03", calendar_year=year, unit="ServiceEpisodes", stage="Cremation",
                measured=measured, r6=comparison, calibration_estimate=None,
                limitation="Reported episodes only. Missing rows are unknown. No death or funeral case inference.")


def _decode_pdf(year, data):
    from pypdf import PdfReader
    from pypdf.errors import PyPdfError

    poppler = subprocess.run(["pdftotext", "-layout", "-", "-"], input=data, capture_output=True,
                             timeout=20, check=True)
    require(not poppler.stderr and poppler.stdout.endswith(b"\f"), "incomplete PDF decode")
    try:
        pages = [page.extract_text() for page in PdfReader(BytesIO(data), strict=True).pages]
    except PyPdfError:
        raise ValueError("failed independent PDF decode") from None
    return texas(year, poppler.stdout.decode().split("\f")[:-1], pages)


def capture(directory):
    """Pin each response before decoding. Only the receipt contains the retrieval clock."""
    provenance = _provenance()
    site.new_output(directory)
    directory.chmod(0o700)
    fetched = {}

    def read(key):
        data = _fetch(key, provenance["inputs"][key]["url"])
        fetched[key] = datetime.now(timezone.utc).isoformat()
        return data

    ny = new_york(site.decode(read("layer")), site.decode(read("count"))["count"],
                  site.decode(read("ids")), site.decode(read("features")))
    tx = {str(year): _decode_pdf(year, read(str(year))) for year in REPORTS}
    moments = dict(rights=RIGHTS, provenance=provenance, NY=ny, TX=tx)
    pin = site.write_new(directory / "moments.json", site.encoded(moments))
    receipt = dict(moments_sha256=pin, fetched_utc=fetched)
    return dict(receipt_sha256=site.write_new(directory / "receipt.json", site.encoded(receipt)),
                moments_sha256=pin)


def show(directory, pin, county=None):
    """Read a receipt-pinned internal aggregate or one NY county, without network access."""
    require(county is None or county in COUNTIES, "invalid NY county FIPS")
    receipt = site.decode(site.checked(directory / "receipt.json", pin))
    times = receipt["fetched_utc"]
    require(times.keys() == PINS.keys(), "incomplete receipt")
    for stamp in times.values():
        parsed = datetime.fromisoformat(stamp)
        require(parsed.tzinfo == timezone.utc and parsed.date() >= NY_VINTAGE
                and parsed <= datetime.now(timezone.utc), "invalid capture time")
    raw = site.checked(directory / "moments.json", receipt["moments_sha256"])
    data = site.decode(raw)
    # Reconstruct the permitted shape, including the conflict decision. Even a newly
    # pinned file cannot inject extra fields or relax the terms on offline reads.
    ny = _ny_summary(data["NY"]["counties"])
    tx = {}
    for year in REPORTS:
        measured = data["TX"][str(year)]["measured"]
        tx[str(year)] = _tx_summary(year, measured["numeric"], measured["zero"],
                                    measured["reported_episodes"], measured["rows"])
    allowed = dict(rights=RIGHTS, provenance=_provenance(), NY=ny, TX=tx)
    require(site.encoded(allowed) == raw, "changed source, rights or aggregate")
    if county is not None:
        return dict(rights=RIGHTS, source=ny["source"], unit=ny["unit"], updated=ny["updated"],
                    county_fips=county, observed=ny["counties"][county], limitation=ny["limitation"],
                    provenance=data["provenance"])
    return allowed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture").add_argument("directory", type=Path)
    query = commands.add_parser("show")
    query.add_argument("directory", type=Path)
    query.add_argument("pin")
    query.add_argument("--county")
    args = parser.parse_args()
    try:
        result = (capture(args.directory) if args.command == "capture"
                  else show(args.directory, args.pin, args.county))
    except ImportError:
        parser.error("capture requires pypdf and pdftotext")
    except (OSError, ValueError, KeyError, TypeError, AttributeError, subprocess.SubprocessError) as exc:
        # Never forward a decoder, HTTP or malformed input exception to a replay log.
        parser.error(f"regulator verification failed ({type(exc).__name__})")
    sys.stdout.buffer.write(site.encoded(result))


if __name__ == "__main__":
    main()
