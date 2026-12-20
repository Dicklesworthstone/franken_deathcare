#!/usr/bin/env python3
"""Owner-only business credential evidence. Use a fresh directory on external storage.

python3 -IB scripts/us_boards.py capture NEW_CAPTURE
python3 -IB scripts/us_boards.py build CAPTURE CAPTURE_SHA256 NEW_INDEX
python3 -IB scripts/us_boards.py find INDEX INDEX_SHA256 CT --name cremation

Only capture uses the network. Dates screen the board's own statements at retrieval.
Neither the printed status nor the date screen establishes present authority or operation.
"""
import argparse
from collections import Counter, defaultdict
from datetime import date, datetime, timezone
from hmac import compare_digest
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from urllib.parse import urlencode
from zoneinfo import ZoneInfo

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_sites as site
from us_sites import require

BOARDS = {"CT": "3.08", "CO": "3.09"}
ZONES = {"CT": "America/New_York", "CO": "America/Denver"}
CLASSES = {"CT": ("FH", "CREM"), "CO": ("FES", "CRM")}
KINDS = {"CT": "credentialtype", "CO": "licensetype"}
CODES = {"CT": "fullcredentialcode", "CO": "licensenumber"}
NAMES = {"CT": "businessname", "CO": "entityname"}
FIELDS = {
    "CT": "credentialid,credentialtype,fullcredentialcode,type,businessname,dba,address,city,"
          "state,zip,issuedate,effectivedate,expirationdate,status,active",
    "CO": "licensetype,licensenumber,entityname,city,state,mailzipcode,licensefirstissuedate,"
          "licenselastreneweddate,licenseexpirationdate,licensestatusdescription",
}
FILTERS = {
    "CT": "state='CT' AND credentialtype in ('FH','CREM') AND type in "
          "('BUSINESS','COMPANY','CORPORATION') AND businessname IS NOT NULL",
    "CO": "state='CO' AND licensetype in ('FES','CRM') AND entityname IS NOT NULL "
          "AND firstname IS NULL AND lastname IS NULL",
}
PAGE = 500
ROW_LIMIT = 10000
BYTE_LIMIT = 4 * 1024 * 1024


def _catalog():
    raw = (HERE.parent / "registries/sources.toml").read_bytes()
    sources = tomllib.loads(raw.decode())["source"]
    for state, key in BOARDS.items():
        rows = [r for r in sources if r["id"] == key]
        require(len(rows) == 1 and rows[0]["tier"] == "T0" and rows[0]["status"] == "active"
                and rows[0]["disposition"] == "Admitted" and rows[0]["access"] == "Socrata"
                and _endpoint(state).split("/")[-1][:-5] in rows[0]["name"], "board not admitted")
    return site.digest(raw)


def _endpoint(state):
    return "https://" + site.AGENCIES[state.lower() + "-funeral"]


def query(state, offset=None):
    """Exact business projection, or an independently counted class census."""
    kind, code = KINDS[state], CODES[state]
    if offset is None:
        params = {"$select": f"{kind},count(*) as n,count(distinct {code}) as codes",
                  "$where": FILTERS[state], "$group": kind, "$order": kind}
    else:
        params = {"$select": ":id as row_id," + FIELDS[state], "$where": FILTERS[state],
                  "$order": ":id", "$limit": PAGE, "$offset": offset}
    return _endpoint(state) + "?" + urlencode(params)


def _fetch(url):
    result = subprocess.run(["curl", "-q", "--proto", "=https", "--silent", "--show-error",
                             "--fail", "--max-time", "30", "--max-filesize", str(BYTE_LIMIT),
                             "--write-out", "%{http_code}", url],
                            stdout=subprocess.PIPE, check=True, timeout=35)
    data = result.stdout[:-3]
    require(result.stdout[-3:] == b"200" and 0 < len(data) <= BYTE_LIMIT, "invalid response")
    return dict(url=url, fetched=datetime.now(timezone.utc).isoformat(), sha256=site.digest(data),
                body=data.decode())


def _revision(state):
    url = _endpoint(state).replace("/resource/", "/api/views/")
    response = _fetch(url)
    # Catalog metadata can contain contact information. Keep only the version evidence.
    meta = site.decode(response.pop("body"))
    revision = dict(response, view=meta["id"], license=meta["licenseId"], updated=meta["rowsUpdatedAt"])
    _validate_revision(state, revision)
    return revision


def _validate_revision(state, revision):
    require(revision["url"] == _endpoint(state).replace("/resource/", "/api/views/")
            and _endpoint(state).endswith("/" + revision["view"] + ".json")
            and revision["license"] == "PUBLIC_DOMAIN"
            and re.fullmatch("[a-f0-9]{64}", revision["sha256"])
            and type(revision["updated"]) is int and revision["updated"] > 0,
            "unexpected board metadata")


def _read(response, url):
    require(response["url"] == url and compare_digest(site.digest(response["body"].encode()),
                                                      response["sha256"]),
            "query or response digest changed")
    rows = site.decode(response["body"])
    require(isinstance(rows, list), "invalid board response")
    return rows


def _counts(state, response):
    counts = {}
    for row in _read(response, query(state)):
        kind = row[KINDS[state]]
        require(set(row) == {KINDS[state], "n", "codes"} and kind in CLASSES[state]
                and kind not in counts and all(re.fullmatch("[0-9]+", row[k]) for k in ("n", "codes")),
                "unexpected class census")
        counts[kind] = int(row["n"]), int(row["codes"])
        require(0 <= counts[kind][1] <= counts[kind][0], "invalid distinct count")
    require(0 < sum(n for n, _ in counts.values()) <= ROW_LIMIT, "empty or oversized board")
    return counts


def _day(value):
    if value is None:
        return None
    require(re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}(?:T00:00:00(?:\.0+)?)?", value),
            "invalid board date")
    return date.fromisoformat(value[:10]).isoformat()


def observation(state, row, as_of):
    """Validate a business row before persistence. Retain first issue and renewal separately."""
    require(set(row) <= {"row_id", *FIELDS[state].split(",")} and row["state"] == state
            and row[KINDS[state]] in CLASSES[state] and all(isinstance(v, str) for v in row.values()),
            "outside business projection")
    name, code = row[NAMES[state]], row[CODES[state]]
    require(name.strip() and row["row_id"].strip() and ":" not in row["row_id"] and code,
            "missing or invalid business identifier")
    kind = row[KINDS[state]]
    if state == "CT":
        require(row["type"] in {"BUSINESS", "COMPANY", "CORPORATION"} and row["active"] in {"1", "0"},
                "outside CT business scope")
        require(row["credentialid"].isdigit() and
                (code == kind or re.fullmatch(kind + r"\.[0-9]+", code)), "invalid CT number")
        status = row["status"]
        active = row["active"] == "1"
        issued, effective, expires = map(_day, (row.get("issuedate"), row.get("effectivedate"),
                                              row.get("expirationdate")))
        fields = dict(dba=row.get("dba"), address=row.get("address"), zip=row.get("zip"),
                      effective=effective, active_marker=active, credential_id=row["credentialid"])
    else:
        require(re.fullmatch("[0-9]+", code), "invalid CO number")
        status = row["licensestatusdescription"]
        active = status in {"Active", "Active - With Conditions"}
        issued, renewed, expires = map(_day, (row.get("licensefirstissuedate"),
                                             row.get("licenselastreneweddate"),
                                             row.get("licenseexpirationdate")))
        effective = renewed or issued
        fields = dict(mail_zip=row.get("mailzipcode"), renewed=renewed)
    require(status.strip(), "missing board status")
    flags = []
    if code == kind:
        flags.append("no_license_number")
    if not active:
        flags.append("not_active_marker")
    if "condition" in status.casefold():
        flags.append("conditional")
    if not effective or not expires:
        flags.append("incomplete_dates")
    if expires and expires < as_of:
        flags.append("past_expiration")
        if active:
            flags.append("status_date_conflict")
    if (effective and effective > as_of) or (issued and issued > as_of):
        flags.append("future_date")
    if (issued and effective and issued > effective) or (effective and expires and effective > expires):
        flags.append("date_order_conflict")
    return dict(name=name, city=row.get("city"), status=status, issued=issued, expires=expires,
                flags=flags, **fields)


def histories(state, pages, counts, as_of):
    """Group by issuer, establishment class and credential only. Never pick a winning renewal."""
    groups = defaultdict(dict)
    seen = set()
    sizes = Counter()
    codes = defaultdict(set)
    total = sum(n for n, _ in counts.values())
    require(len(pages) == (total + PAGE - 1) // PAGE, "missing or extra page")
    for page, response in enumerate(pages):
        offset = page * PAGE
        rows = _read(response, query(state, offset))
        require(len(rows) == min(PAGE, total - offset), "truncated page")
        for pos, row in enumerate(rows, 1):
            value = observation(state, row, as_of)
            kind, code = row[KINDS[state]], row[CODES[state]]
            require(row["row_id"] not in seen, "repeated source row")
            seen.add(row["row_id"])
            sizes[kind] += 1
            codes[kind].add(code)
            # CT also reports applications with just "FH" or "CREM". The bare
            # class contributes to the publisher's distinct count but is not an ID.
            key = code if code != kind else "unassigned:" + row["row_id"]
            version = groups[kind, key].setdefault(site.encoded(value), dict(value, rows=[]))
            version["rows"].append(dict(offset=offset, position=pos, source_id=row["row_id"]))
    require({k: (n, len(codes[k])) for k, n in sizes.items()} == counts, "class census mismatch")
    records = []
    addresses = defaultdict(set)
    for (kind, key), versions in sorted(groups.items()):
        identifier = f"board:{state}:{kind}:{key}"
        code = None if key.startswith("unassigned:") else key
        intervals = Counter()
        for v in versions.values():
            intervals[v.get("effective", v.get("renewed") or v["issued"]), v["expires"]] += 1
            if state == "CT":
                key = (site.normalized(v["address"]), site.normalized(v["city"]))
                if all(key):
                    addresses[key].add(identifier)
        records.append(dict(id=identifier, state=state, source=BOARDS[state], license_class=kind,
                            code=code, as_of=as_of, names=sorted({v["name"] for v in versions.values()}),
                            conflicting_versions=max(intervals.values()) > 1, versions=list(versions.values())))
    if state == "CT":
        for record in records:
            for v in record["versions"]:
                key = (site.normalized(v["address"]), site.normalized(v["city"]))
                v["same_address_review"] = sorted(addresses.get(key, set()) - {record["id"]})
    return records


def replay(bundle):
    """Check both journals completely before publishing any credential."""
    require(bundle["registry_sha256"] == _catalog() and set(bundle["boards"]) == set(BOARDS),
            "unexpected registry or board set")
    records, sources = [], {}
    for state in BOARDS:
        board = bundle["boards"][state]
        first, last = board["first"], board["last"]
        for revision in (first, last):
            _validate_revision(state, revision)
        require(first["updated"] == last["updated"], "board revision changed")
        requests = [first, board["before"], *board["pages"], board["after"], last]
        times = [datetime.fromisoformat(r["fetched"]) for r in requests]
        require(all(t.tzinfo for t in times) and times == sorted(times)
                and first["updated"] <= times[0].timestamp(), "invalid capture clock")
        days = {t.astimezone(ZoneInfo(ZONES[state])).date().isoformat() for t in times}
        require(len(days) == 1, "capture crossed local midnight")
        as_of = days.pop()
        counts = _counts(state, board["before"])
        require(counts == _counts(state, board["after"]), "board counts changed")
        cohort = histories(state, board["pages"], counts, as_of)
        records.extend(cohort)
        sources[state] = dict(source=BOARDS[state], as_of=as_of, counts=counts,
                              numbered=Counter(r["license_class"] for r in cohort if r["code"]),
                              unnumbered=Counter(r["license_class"] for r in cohort if not r["code"]),
                              no_business_rows=sorted(set(CLASSES[state]) - counts.keys()),
                              requests=[{k: v for k, v in r.items() if k != "body"} for r in requests])
    return records, sources


def capture(directory):
    site.new_output(directory)
    bundle = dict(registry_sha256=_catalog(), boards={})
    for state in BOARDS:
        first = _revision(state)
        before = _fetch(query(state))
        total = sum(n for n, _ in _counts(state, before).values())
        pages = [_fetch(query(state, offset)) for offset in range(0, total, PAGE)]
        bundle["boards"][state] = dict(first=first, before=before, pages=pages,
                                      after=_fetch(query(state)), last=_revision(state))
    _, sources = replay(bundle)
    data = site.encoded(bundle)
    require(len(data) <= site.MAX_BYTES, "capture exceeds replay bound")
    return dict(capture_sha256=site.write_new(directory / "capture.json", data),
                counts={k: v["counts"] for k, v in sources.items()})


def build(snapshot, pin, directory):
    records, sources = replay(site.decode(site.checked(snapshot / "capture.json", pin)))
    site.new_output(directory, snapshot)
    return site.publish(directory, records, dict(capture_sha256=pin, sources=sources))


def find(directory, pin, state, name):
    term = site.normalized(name)
    require(term and state in BOARDS, "invalid search")
    index = site.decode(site.checked(directory / "index.json", pin))
    return [r for r in site.read_region(directory, index, state)
            if any(term in site.normalized(v.get(k)) for v in r["versions"] for k in ("name", "dba"))]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="action", required=True)
    sub.add_parser("capture").add_argument("directory", type=Path)
    make = sub.add_parser("build")
    search = sub.add_parser("find")
    for cmd in (make, search):
        cmd.add_argument("source", type=Path)
        cmd.add_argument("pin")
    make.add_argument("directory", type=Path)
    search.add_argument("state", choices=BOARDS)
    search.add_argument("--name", required=True)
    args = parser.parse_args()
    try:
        if args.action == "capture":
            results = [capture(args.directory)]
        elif args.action == "build":
            results = [build(args.source, args.pin, args.directory)]
        else:
            results = find(args.source, args.pin, args.state, args.name)
        for result in results:
            sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, KeyError, OSError, TypeError, AttributeError, subprocess.SubprocessError) as exc:
        parser.error(str(exc))
