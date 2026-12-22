#!/usr/bin/env python3
"""Historical state cremation rates for the owner-only US research atlas.

capture NEW_DIRECTORY downloads EPA section 29. verify DIRECTORY checks both parsers
offline. Only these commands require pypdf and Poppler's pdftotext.
"""
import argparse
import csv
from decimal import Decimal
from hmac import compare_digest
from io import BytesIO
from pathlib import Path
import re
import subprocess
import sys
import tomllib

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_sites as site
from us_sites import require
from us_va_cemeteries import STATE_CODES

FOLDER = "epa-mix-2020-nei"
URL = "https://www.epa.gov/system/files/documents/2023-04/NEI2020_TSD_Section29_Cremation.pdf"
PDF = "37ae7c75849450f4b99b8544a9692450b2ac544072d726d2feef17651cd6d37a"
TABLE = "f4ee727683db5ef1dd3e418ac4b97e602555f1244c76eb58fd0cb6c6bd26c317"
REGISTRY_ROW = "601ca16746301b5133eba52db60ef503cf13ea9d20cbba8bfa8ca6e7b27f2bda"
CATALOG_ROW = "5a84cf82ec2fe875f7efbe1f10ffa4713b48ff2e2191b645b23d87cf1dbcf49d"
EXCLUSIONS = "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab"
SOURCE = "6.04"
TITLE = "EPA 2020 NEI TSD Section 29 Cremation"
HEADING = "Table 29-2: Human cremation rate by state"
COLUMNS = "State Cremation Rate"
PAGE = "29-3"
LIMIT = 512 * 1024
NAMES = {key.replace("_", " "): code for key, code in STATE_CODES.items() if code in site.US}


def _admitted(registry, catalog, excluded):
    def one(rows, expected):
        matches = [r for r in rows if r["id"] == SOURCE]
        require(len(matches) == 1 and expected.items() <= matches[0].items(), "EPA mix source changed")
        return matches[0]

    require(not any(r["source_id"] == SOURCE for r in excluded), "EPA mix source excluded")
    source = one(registry, dict(name=TITLE, publisher="US EPA", tier="T0", disposition="Admitted",
                                status="active", access="PDF", verification="V", fact=True, milestone="M0"))
    row = one(catalog, dict(source=TITLE, publisher="US EPA", url=URL, tier="T0", access="PDF", format="PDF",
                            licence="public domain (NFDA-derived rates cite)", status="V", role="CAL"))
    # Pin the scope, dates and citations too, without pinning unrelated catalog entries.
    require(compare_digest(site.digest(site.encoded(source)), REGISTRY_ROW) and
            compare_digest(site.digest(site.encoded(row)), CATALOG_ROW),
            "EPA mix scope changed")
    return dict(source_row=REGISTRY_ROW, catalog_row=CATALOG_ROW, exclusions=EXCLUSIONS)


def _registry():
    root = HERE.parent
    excluded = site.checked(root/"registries/excluded_sources.toml", EXCLUSIONS)
    with (root/"registries/sources.toml").open("rb") as src, (
            root/"planning/research/R6_public_data_catalog.csv").open(encoding="utf-8", newline="") as catalog:
        return _admitted(tomllib.load(src)["source"], csv.DictReader(catalog, strict=True),
                         tomllib.loads(excluded.decode())["excluded"])


def _page(text):
    """Read each exact state label in the source's column order. Preserve tenths of a percent."""
    lines = [" ".join(line.split()) for line in text.splitlines() if line.strip()]
    require(lines[:3] == [PAGE, HEADING, COLUMNS], "wrong EPA table or page")
    rates = {}
    for line in lines[3:]:
        match = re.fullmatch(r"([A-Za-z ]+) ([0-9]{1,2})(?:\.([0-9]))?%", line)
        require(match and match[1] in NAMES and NAMES[match[1]] not in rates, "bad or duplicate EPA rate")
        rates[NAMES[match[1]]] = int(match[2])*10+int(match[3] or 0)
    require(list(rates) == [NAMES[k] for k in sorted(NAMES)] and rates.keys() == site.US,
            "EPA table incomplete or out of order")
    return rates


def _columns(text):
    """Read the two side-by-side columns by their physical rows, independently of PDF text order."""
    lines = [v.strip() for v in text.splitlines() if v.strip()]
    require(len(lines) == 29 and lines[0] == HEADING and lines[-1] == PAGE, "wrong EPA layout")
    columns = [[], []]
    for i, line in enumerate(lines[1:-1]):
        cells = re.split(r" {2,}", line)
        require(len(cells) == (4 if i < 25 else 2), "wrong EPA cell count")
        for col in range(len(cells)//2):
            columns[col].append(cells[2*col:2*col+2])
    require(columns[0][0] == ["State", "Cremation Rate"], "wrong EPA column heading")
    rows = columns[0][1:]+columns[1]
    require([r[0] for r in rows] == sorted(NAMES), "invalid EPA state columns")
    rates = {}
    for name, cell in rows:
        require(re.fullmatch(r"[0-9]{1,2}(\.[0-9])?%", cell), "invalid EPA percent")
        rates[NAMES[name]] = int(Decimal(cell[:-1])*10)
    return rates


def _extract(raw):
    from pypdf import PdfReader

    require(compare_digest(site.digest(raw), PDF), "EPA source digest changed")
    pdf = PdfReader(BytesIO(raw), strict=True)
    require(len(pdf.pages) == 17, "EPA document length changed")
    rates = _page(pdf.pages[6].extract_text())
    layout = subprocess.run(["pdftotext", "-layout", "-f", "7", "-l", "7", "-", "-"],
                            input=raw, check=True, stdout=subprocess.PIPE, timeout=30)
    require(_columns(layout.stdout.decode()) == rates, "independent EPA readings differ")
    _validate(rates)
    return rates


def _validate(rates):
    require(isinstance(rates, dict) and rates.keys() == site.US and
            all(type(n) is int and 0 <= n <= 1000 for n in rates.values()) and
            compare_digest(site.digest(site.encoded(rates)), TABLE), "wrong historical rate table")


def evidence(rates):
    """Validate the embedded table and the current source admission before a replay."""
    _validate(rates)
    return dict(source=SOURCE, title=TITLE, url=URL, pdf_sha256=PDF, table_sha256=TABLE, registry=_registry(),
                citation="US EPA, 2020 NEI technical support document, March 2023, table 29-2, p. 29-3. "
                         "EPA cites the National Funeral Directors Association's 2020 report (reference 2).",
                basis="Historical state cremation shares per 1,000 deaths. Assumed for resident estimates. "
                      "No county or current measurements, company volumes, observed episodes or market shares.",
                per_thousand=rates)


def read(directory, *, extract=False):
    """Verify both immutable files. Full verification independently re-extracts all 51 values."""
    raw = site.checked(directory/"section29.pdf", PDF, LIMIT)
    rates = site.decode(site.checked(directory/"per_thousand.json", TABLE, 1024))
    if extract:
        require(_extract(raw) == rates, "EPA replay differs")
    return evidence(rates)


def capture(directory):
    _registry()
    require(not directory.exists() and not directory.is_symlink(), "use a fresh capture folder")
    response = subprocess.run(["curl", "-q", "--proto", "=https", "--fail", "--silent", "--show-error",
                               "--max-time", "45", "--max-filesize", str(LIMIT), "--write-out", "%{http_code}", URL],
                              stdout=subprocess.PIPE, check=True, timeout=50)
    raw = response.stdout[:-3]
    require(response.stdout[-3:] == b"200" and len(raw) <= LIMIT, "EPA retrieval failed")
    rates = _extract(raw)
    site.new_output(directory)
    site.write_new(directory/"section29.pdf", raw)
    site.write_new(directory/"per_thousand.json", site.encoded(rates))
    return read(directory)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("capture", "verify"))
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        result = capture(args.directory) if args.command == "capture" else read(args.directory, extract=True)
    except (OSError, ImportError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        parser.error(str(exc))
    sys.stdout.buffer.write(site.encoded(result))


if __name__ == "__main__":
    main()
