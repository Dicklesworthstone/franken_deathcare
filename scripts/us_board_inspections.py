"""Recover environmental inspection evidence at the original EPA registry grain.

python3 -IB scripts/us_board_inspections.py RUN NEW_INSPECTIONS

RUN must contain the original bulk/ ECHO Exporter and facilities/ selection.
The output is an owner-local projection keyed by source row and EPA registry ID.
"""
import argparse
from collections import Counter
import csv
from datetime import date
import hashlib
from hmac import compare_digest
import io
from pathlib import Path
import re
import sys
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_boards as boards
import us_facilities as facilities
import us_sites as site
from us_sites import require

EXPORT = "6604c4190c130e8a0bc3d9e28cbd9009f8bb2bc50f0a77a81d76dde568999f95"
HEADERS = "3a3ccc031ce1027d0db911ee85869bc7f219309a468e18066e046e9fb4f22609"
CATALOG = "cc7eaae02cae83ca7a6e6216ba499baa07ce4c435956ba0d199157a8196c29db"
DICTIONARY = "https://echo.epa.gov/system/files/echo_exporter_columns_7-16-2025_0.xlsx"
DATES = ("FAC_DATE_LAST_INSPECTION", "FAC_DATE_LAST_INSPECTION_EPA", "FAC_DATE_LAST_INSPECTION_STATE")
COUNTS = ("FAC_INSPECTION_COUNT", "CAA_EVALUATION_COUNT", "CWA_INSPECTION_COUNT", "RCRA_INSPECTION_COUNT")
EVIDENCE = dict(source="6.01", url=facilities.SOURCE, sha256=EXPORT, selection_sha256=CATALOG,
                headers_sha256=HEADERS, dictionary=DICTIONARY,
                dictionary_sha256="5539bdbd581de4ed3a66467a8151dd6274ce2b74b2a44f9f5712f633dd84c47f",
                published="2026-12-13T05:36:13Z", response="2026-12-20T08:24:04Z",
                fields=[*DATES, *COUNTS], unit="EPA facility registry record",
                window="20 completed quarters plus the current partial quarter at refresh",
                limitation="Environmental inspections or compliance evaluations. An air evaluation can include "
                           "off-site work. No licensing, board inspection, compliance or site identity inference.")
FILE = "inspections.json"
SOURCE = {"6.01": ("EPA ECHO (REST, Exporter, ICIS-Air)", "T0", "bulk/REST")}


def _date(value):
    if not value:
        return None
    require(re.fullmatch(r"[0-9]{2}/[0-9]{2}/[0-9]{4}", value), "invalid environmental date")
    return date(int(value[6:]), int(value[:2]), int(value[3:5])).isoformat()


def _number(value):
    if value == "":
        return None
    require(re.fullmatch("[0-9]{1,8}", value), "invalid environmental count")
    return int(value)


def observation(row):
    """Differentiate the last recorded date from counts within the publisher's window."""
    last, federal, state = (_date(row[k]) for k in DATES)
    total, air, water, waste = (_number(row[k]) for k in COUNTS)
    flags = []
    known = [d for d in (federal, state) if d]
    if last is None:
        flags.append("no_inspection_date")
    if known and last != max(known):
        flags.append("agency_date_difference")
    if any(d and d > EVIDENCE["response"][:10] for d in (last, federal, state)):
        flags.append("future_date")
    if total == 0 and last:
        flags.append("date_with_zero_window")
    if total and not last:
        flags.append("count_without_date")
    if total is not None and all(n is not None for n in (air, water, waste)) and total != air+water+waste:
        flags.append("program_count_difference")
    return dict(last=last, federal=federal, state_agency=state, total=total, air=air, water=water,
                waste=waste, flags=flags)


def _facilities(run):
    boards.admitted(SOURCE)
    folder = run/"facilities"
    index = site.decode(site.checked(folder/"index.json", CATALOG))
    source = index["provenance"]
    require(source["url"] == facilities.SOURCE and source["sha256"] == EXPORT
            and set(index["shards"]) <= site.REGIONS, "wrong ECHO selection")
    selected = {}
    for state in sorted(index["shards"]):
        count = 0
        for item in site.read_region(folder, index, state):
            count += 1
            if state in site.US:
                require(item["row"] not in selected, "duplicate source line")
                selected[item["row"]] = item
        require(count == source["by_state"][state]["candidates"], "wrong state selection count")
    require(len(selected) == sum(source["by_state"][k]["candidates"] for k in site.US),
            "missing state projection")
    details = dict(EVIDENCE, rows=source["rows"], linked_in_scope=len(selected),
                   outside_scope=index["counts"]["epa"]-len(selected), unlinked=source["unlinked"])
    return selected, details


def extract(stream, selected):
    """Check the original selected records byte for byte as structures before attaching new fields."""
    reader = csv.reader(stream, strict=True)
    header = next(reader, [])
    require(len(set(header)) == len(header) and set((*facilities.FIELDS, *COUNTS, *DATES)) <= set(header),
            "missing or ambiguous environmental fields")
    records = []
    number = 0
    for number, values in enumerate(reader, 1):
        require(len(values) == len(header), "invalid ECHO record width")
        if number not in selected:
            continue
        row = dict(zip(header, values, strict=True))
        prior = selected[number]
        require(facilities.candidate(row, number) == prior, "facility identity or selection changed")
        records.append(dict(id=prior["id"], row=number, **observation(row)))
    require(records and len(records) == len(selected), "incomplete ECHO evidence")
    return number, records


def build(run, output):
    """Stream the pinned ZIP without writing the full CSV or modifying earlier facility evidence."""
    for p in (run, output):
        boards.check_lane(p, False)
    selected, provenance = _facilities(run)
    path = run/"bulk"/"echo_exporter.zip"
    site.checked(path.with_suffix(".zip.headers"), HEADERS)
    require(path.is_file() and path.absolute() == path.resolve(strict=True), "unsafe ECHO archive")
    with path.open("rb") as source:
        require(compare_digest(hashlib.file_digest(source, "sha256").hexdigest(), EXPORT), "incorrect ECHO archive")
        source.seek(0)
        with zipfile.ZipFile(source) as z:
            require(z.namelist() == [facilities.MEMBER] and z.getinfo(facilities.MEMBER).file_size == 2166964607,
                    "unexpected Exporter member")
            with z.open(facilities.MEMBER) as raw, io.TextIOWrapper(raw, encoding="latin1", newline="") as text:
                total, records = extract(text, selected)
    require(total == provenance["rows"], "incomplete ECHO file")
    data = site.encoded(dict(provenance=provenance, inspections=records))
    site.new_output(output, run/"bulk", run/"facilities")
    return dict(inspections_sha256=site.write_new(output/FILE, data), facilities=len(records), source_rows=total,
                dated=sum(bool(r["last"]) for r in records), flags=Counter(f for r in records for f in r["flags"]))


def read(run, folder, pin):
    """Rejoin only the corresponding registry row. Do not match by a business name or address."""
    for p in (run, folder):
        boards.check_lane(p, False)
    selected, provenance = _facilities(run)
    snapshot = site.decode(site.checked(folder/FILE, pin))
    require(set(snapshot) == {"provenance", "inspections"} and snapshot["provenance"] == provenance,
            "unexpected inspection provenance")
    rows = []
    for i, existing in zip(sorted(selected), snapshot["inspections"], strict=True):
        prior = selected[i]
        require(existing["id"] == prior["id"] and existing["row"] == i, "wrong facility observation")
        # Reject foreign columns, malformed dates and drift in the derived flags as well as hash changes.
        raw = {}
        for field, name in zip(DATES, ("last", "federal", "state_agency"), strict=True):
            d = existing[name]
            raw[field] = date.fromisoformat(d).strftime("%m/%d/%Y") if d is not None else ""
        for field, name in zip(COUNTS, ("total", "air", "water", "waste"), strict=True):
            n = existing[name]
            raw[field] = str(n) if n is not None else ""
        check = dict(id=prior["id"], row=i, **observation(raw))
        require(site.encoded(check) == site.encoded(existing), "unrecognized inspection row")
        rows.append(dict(prior, inspection=check))
    return rows, dict(provenance, projection_sha256=pin)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("run", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        sys.stdout.buffer.write(site.encoded(build(args.run, args.output)))
    except (ValueError, OSError, KeyError, TypeError, AttributeError, csv.Error, zipfile.BadZipFile) as exc:
        parser.error(str(exc) if type(exc) is ValueError else f"invalid environmental evidence ({type(exc).__name__})")
