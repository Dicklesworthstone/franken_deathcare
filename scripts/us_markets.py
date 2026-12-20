#!/usr/bin/env python3
"""Build owner research controls, never attribute a county or organization amount to a site.

finance SNAPSHOT PIN NEW_PROJECTION fetches only the same IRS vintage as SNAPSHOT.
build SNAPSHOT PIN CBP23CO_ZIP ZIP_PIN PROJECTION PROJECTION_PIN NEW_DIRECTORY is offline.
Use us_sites.py find DIRECTORY INDEX_PIN NY --id cbp:36001:812210 for Albany County.
"""
import argparse
from collections import Counter
import csv
import hmac
import io
from pathlib import Path
import re
import subprocess
import sys
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_sites as site
from us_sites import require

CODES = ("812210", "812220")
CENSUS = "www2.census.gov/programs-surveys/cbp/datasets/2023/"
MONEY = ("ASSET_AMT", "INCOME_AMT", "REVENUE_AMT")
BANDS = ("n<5", "n5_9", "n10_19")


def table(stream, columns):
    rows = csv.DictReader(stream, strict=True)
    keys = rows.fieldnames
    require(keys and len(keys) == len(set(keys)) and set(columns) <= set(keys), "invalid CSV schema")
    for row in rows:
        require(None not in row and None not in row.values(), "truncated or extra CSV field")
        yield row


def _irs_source(capture, i):
    base = f"derived/irs-subsection13-region{i}"
    meta = site.decode(capture.read(base + ".metadata.json"))
    url = f"https://www.irs.gov/pub/irs-soi/eo{i}.csv"
    require(meta["filter"] == "SUBSECTION=13" and meta["url"] == url and meta["source"] == "7.09",
            "invalid IRS source")
    return base, meta


def amount(value):
    if not value:
        return None
    require(re.fullmatch("-?[0-9]+", value), "malformed dollar amount")
    return int(value)


def finance(capture, directory):
    """Verify the complete IRS response in memory. Never persist unrelated or contact fields."""
    site.new_output(directory, capture.root)
    result = {}
    for i in (1, 2, 3):
        _, meta = _irs_source(capture, i)
        data = subprocess.run(["curl", "-q", "--proto", "=https", "--fail", "--silent", "--show-error",
                               "--max-filesize", "320000000", "--max-time", "240", meta["url"]],
                              stdout=subprocess.PIPE, check=True, timeout=250).stdout
        require(len(data) == meta["bytes"] and hmac.compare_digest(site.digest(data), meta["sha256"]),
                "IRS vintage changed, capture a matching new snapshot")
        rows = []
        with io.TextIOWrapper(io.BytesIO(data), encoding="latin1", newline="") as stream:
            for line, row in enumerate(table(stream, ("SUBSECTION", "EIN", *MONEY)), 1):
                if row["SUBSECTION"] == "13":
                    rows.append(dict(row=line, ein=row["EIN"],
                                     usd={key: amount(row[key]) for key in MONEY}))
        del data
        require(len(rows) == meta["records"], "IRS region count changed")
        result[str(i)] = rows
    return site.write_new(directory / "amounts.json",
                          site.encoded(dict(capture=capture.pin, regions=result)))


def organizations(capture, directory, pin):
    data = site.decode(site.checked(directory / "amounts.json", pin))
    require(data["capture"] == capture.pin and set(data["regions"]) == {"1", "2", "3"},
            "unrelated IRS projection")
    unique = set()
    for i in (1, 2, 3):
        base, meta = _irs_source(capture, i)
        raw = capture.read(base + ".csv")
        projected = data["regions"][str(i)]
        require(hmac.compare_digest(site.digest(raw), meta["projection_sha256"]) and
                len(projected) == meta["records"],
                "unreconciled IRS projection")
        amounts = {r["ein"]: r for r in projected}
        columns = ("EIN", "SUBSECTION", "STATE", "NAME", "CITY", "TAX_PERIOD", "STATUS")
        previous = 0
        for row in table(io.StringIO(raw.decode()), columns):
            ein = row["EIN"]
            require(re.fullmatch("[0-9]{9}", ein) and ein not in unique and ein in amounts and
                    row["SUBSECTION"] == "13" and row["STATE"] in site.US and row["NAME"].strip(),
                    "unmatched or duplicate EIN")
            unique.add(ein)
            entry = amounts.pop(ein)
            require(type(entry["row"]) is int and entry["row"] > previous and
                    set(entry["usd"]) == set(MONEY) and
                    all(value is None or type(value) is int for value in entry["usd"].values()),
                    "invalid IRS observation")
            previous = entry["row"]
            yield dict(id="org:" + ein, name=row["NAME"], state=row["STATE"], filing_city=row["CITY"],
                       tax_period=row["TAX_PERIOD"] or None, status=row["STATUS"], usd=entry["usd"],
                       source=f"eo{i}.csv", row=entry["row"])
        require(not amounts, "extra IRS records")
        capture.sources[f"eo{i}.csv"] = meta


def _band(value):
    if value in ("N", ""):
        return None
    require(re.fullmatch("[0-9]+", value), "invalid size band")
    return int(value)


def establishment(row, geo):
    total = _band(row["est"])
    small = [_band(row[k]) for k in BANDS]
    require(total is not None and sum(n for n in small if n is not None) <= total, "invalid size total")
    large = total - sum(small) if None not in small else None
    code = row["naics"]
    require(code in CODES and (geo == "US" or (geo[:2] in site.STATES and
            (len(geo) == 2 or re.fullmatch("[0-9]{5}", geo)))), "invalid market")
    return dict(id=f"cbp:{geo}:{code}", name=f"CBP 2023 {geo} {code}", geo=geo,
                state="US" if geo == "US" else site.STATES[geo[:2]], naics=code,
                establishments=total, size_20_plus=large, reported_bands={k: row[k] for k in BANDS})


def cbp_rows(stem, data):
    columns = ["naics", "est", *BANDS]
    if stem != "us":
        columns.append("fipstate")
    columns.append("fipscty" if stem == "co" else "lfo")
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        name = "cbp23" + stem + ".txt"
        require(archive.namelist() == [name] and archive.getinfo(name).file_size <= 256 * 1024**2,
                "unexpected CBP archive")
        with archive.open(name) as raw, io.TextIOWrapper(raw, encoding="ascii", newline="") as stream:
            for n, r in enumerate(table(stream, columns), 1):
                if r["naics"] not in CODES or r.get("lfo", "-") != "-":
                    continue
                geo = r.get("fipstate", "US") + r.get("fipscty", "")
                require(len(geo) == (5 if stem == "co" else 2), "wrong geography")
                yield dict(establishment(r, geo), source=f"cbp23{stem}.zip", row=n)


def reconcile(records):
    lookup, sums = {}, Counter()
    for r in records:
        geo, code = r["geo"], r["naics"]
        require((geo, code) not in lookup, "duplicate CBP geography")
        lookup[geo, code] = r
        if geo != "US":
            parent = "US" if len(geo) == 2 else geo[:2]
            sums[parent, code] += r["establishments"]
    for geo in ["US", *site.STATES]:
        for code in CODES:
            require((geo, code) in lookup, "missing state or national control")
            row = lookup[geo, code]
            residual = row["establishments"] - sums[geo, code]
            require(residual >= 0 and (geo != "US" or residual == 0), "inconsistent CBP controls")
            if geo != "US":
                row.update(published_county_sum=sums[geo, code], unallocated=residual)
    return list(lookup.values())


def build(capture, county, county_pin, amounts, amounts_pin, directory):
    site.new_output(directory, capture.root, county, amounts)
    records = []
    for stem in ("us", "st", "co"):
        name = "cbp23" + stem + ".zip"
        if stem == "co":
            data = site.checked(county, county_pin)
            capture.sources[name] = dict(url="https://" + CENSUS + name, sha256=county_pin, bytes=len(data))
        else:
            data = capture.raw(name, CENSUS + name)
        records.extend(cbp_rows(stem, data))
    controls = reconcile(records)
    orgs = list(organizations(capture, amounts, amounts_pin))
    return site.publish(directory, controls + orgs,
                        dict(capture_sha256=capture.pin, projection_sha256=amounts_pin,
                             sources=capture.sources))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["finance", "build"])
    parser.add_argument("snapshot", type=Path)
    parser.add_argument("pin")
    parser.add_argument("inputs", nargs="*")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        capture = site.Capture(args.snapshot, args.pin)
        if args.action == "finance":
            require(not args.inputs, "unexpected arguments")
            result = dict(projection_sha256=finance(capture, args.directory))
        else:
            require(len(args.inputs) == 4, "expected CBP23CO_ZIP ZIP_PIN PROJECTION PROJECTION_PIN")
            county, county_pin, amounts, amounts_pin = args.inputs
            result = build(capture, Path(county), county_pin, Path(amounts), amounts_pin, args.directory)
        sys.stdout.buffer.write(site.encoded(result))
    except (OSError, ValueError, KeyError, TypeError, csv.Error, zipfile.BadZipFile,
            subprocess.SubprocessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
