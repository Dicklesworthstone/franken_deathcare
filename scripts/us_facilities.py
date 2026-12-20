#!/usr/bin/env python3
"""Extract research candidates from the official US EPA ECHO Exporter ZIP.

Usage: python3 -IB scripts/us_facilities.py ARCHIVE SHA256 NEW_DIRECTORY
Use scripts/us_sites.py find NEW_DIRECTORY INDEX_SHA256 PA --name 'funeral'.
All selections are historical regulatory observations, never verified service or capacity.
"""
import argparse
from collections import Counter
import csv
import hashlib
import hmac
import io
from pathlib import Path
import re
import sys
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_sites as site
from us_sites import require

SOURCE = "https://echo.epa.gov/files/echodownloads/echo_exporter.zip"
MEMBER = "ECHO_EXPORTER.csv"
NAICS = ("FAC_NAICS_CODES", "CAA_NAICS", "CWA_NAICS", "RCRA_NAICS")
SIC = ("FAC_SIC_CODES", "CAA_SICS", "CWA_SICS")
PROGRAMS = ("AIR_IDS", "NPDES_IDS", "RCRA_IDS", "SDWA_IDS", "TRI_IDS", "GHG_IDS")
FIELDS = ("REGISTRY_ID", "FAC_NAME", "FAC_STREET", "FAC_CITY", "FAC_STATE", "FAC_ZIP",
          "FAC_LAT", "FAC_LONG", "FAC_COLLECTION_METHOD", "FAC_ACCURACY_METERS",
          "FAC_ACTIVE_FLAG", "CAA_PERMIT_TYPES", *PROGRAMS, *NAICS, *SIC)
WORDS = re.compile(r"\b(cremat(?:ory|ories|orium|oria|ion|ions|or|ors|ing)|funeral(?:s)?|"
                   r"mortuar(?:y|ies)|cemeter(?:y|ies))\b", re.I)
ANIMAL = re.compile(r"\b(?:pets?|equine|animals?|canine|feline|veterinar\w*|companion animals?)\b", re.I)


def selection(row):
    codes = sorted(set(re.findall(r"\b(?:812210|812220)\b", " ".join(row[key] for key in NAICS))))
    sics = sorted(set(re.findall(r"\b(?:7261|6553)\b", " ".join(row[key] for key in SIC))))
    words = sorted(set(m.group().casefold() for m in WORDS.finditer(row["FAC_NAME"])))
    if codes or sics or words:
        return dict(naics=codes, sic=sics, words=words)
    return None


def candidate(row, number):
    reason = selection(row)
    if not reason:
        return None
    state, registry = row["FAC_STATE"], row["REGISTRY_ID"]
    require(not registry or re.fullmatch("[0-9]{12}", registry), "invalid EPA Registry ID")
    issues = []
    if not registry:
        issues.append("missing_registry")
    if state not in site.REGIONS:
        issues.append("unresolved_state")
    if not row["FAC_NAME"].strip():
        issues.append("missing_name")
    point = site.optional_point(row["FAC_LAT"], row["FAC_LONG"])
    if point is None:
        issues.append("missing_point")
    programs = {key: row[key] for key in PROGRAMS if row[key]}
    return dict(id="epa:" + registry if registry else f"unlinked:{number}", registry=registry or None,
                source=MEMBER, row=number, name=row["FAC_NAME"], address=row["FAC_STREET"],
                city=row["FAC_CITY"], zip=row["FAC_ZIP"], state=state, lat_lon=point,
                method=row["FAC_COLLECTION_METHOD"], accuracy_m=row["FAC_ACCURACY_METERS"] or None,
                air_permit_types=row["CAA_PERMIT_TYPES"] or None, programs=programs,
                classification={k: row[k] for k in (*NAICS, *SIC) if row[k]},
                regulatory_flag=row["FAC_ACTIVE_FLAG"], selected=reason, gaps=issues,
                animal_term=bool(ANIMAL.search(row["FAC_NAME"])), review="unreviewed")


def extract(stream):
    rows = csv.reader(stream, strict=True)
    header = next(rows, [])
    require(set(FIELDS) <= set(header) and len(set(header)) == len(header), "invalid ECHO columns")
    keys = [header.index(key) for key in FIELDS]
    code_fields = [header.index(key) for key in (*NAICS, *SIC)]
    name = header.index("FAC_NAME")
    records, unresolved = [], []
    seen = set()
    total = 0
    for total, row in enumerate(rows, 1):
        if len(row) != len(header):
            raise ValueError(f"wrong ECHO width at record {total}")
        if not WORDS.search(row[name]) and not any(
                prefix in row[k] for k in code_fields for prefix in ("8122", "7261", "6553")):
            continue
        observation = candidate(dict(zip(FIELDS, (row[k] for k in keys))), total)
        if observation is None:
            continue
        require(observation["id"] not in seen, "duplicate EPA facility")
        seen.add(observation["id"])
        if not observation["registry"] or observation["state"] not in site.REGIONS:
            unresolved.append(observation)
        else:
            records.append(observation)
    require(records, "no ECHO candidates")
    return total, records, unresolved


def build(archive, pin, directory):
    site.new_output(directory, archive)
    require(archive.is_file(), "expected regular archive")
    with archive.open("rb") as src:
        sha = hashlib.sha256()
        for data in iter(lambda: src.read(1024**2), b""):
            sha.update(data)
        require(hmac.compare_digest(sha.hexdigest(), pin), "EPA digest mismatch")
        src.seek(0)
        with zipfile.ZipFile(src) as z:
            require(z.namelist() == [MEMBER] and z.getinfo(MEMBER).file_size <= 4 * 1024**3,
                    "unexpected ECHO archive")
            with z.open(MEMBER) as raw, io.TextIOWrapper(raw, encoding="latin1", newline="") as stream:
                total, records, unresolved = extract(stream)
    unresolved_pin = site.write_new(directory / "unlinked.json", site.encoded(unresolved))
    counts = {}
    for state in sorted(site.REGIONS):
        found = [r for r in records if r["state"] == state]
        counts[state] = dict(candidates=len(found), animal_terms=sum(r["animal_term"] for r in found),
                             programs=Counter(k for r in found for k in r["programs"]))
    receipt = site.publish(directory, records, dict(url=SOURCE, sha256=pin, rows=total,
                           unlinked_sha256=unresolved_pin, unlinked=len(unresolved), by_state=counts))
    return dict(receipt, rows=total, unlinked=len(unresolved))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("sha256")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        sys.stdout.buffer.write(site.encoded(build(args.archive, args.sha256, args.directory)))
    except (OSError, ValueError, csv.Error, zipfile.BadZipFile) as exc:
        parser.error(str(exc))
