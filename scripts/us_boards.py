#!/usr/bin/env python3
"""Owner-only business credential evidence. Use a fresh directory on external storage.

python3 -IB scripts/us_boards.py capture NEW_CAPTURE
python3 -IB scripts/us_boards.py capture --illinois L-ODBL/NEW_IL_CAPTURE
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
ILLINOIS = {"IL": "3.06"}
ISSUERS = {**BOARDS, **ILLINOIS}
LEGACY = "business-credentials-v1"
STATUS_SCHEMA = "business-credentials-v2"
ACTION_SCHEMA = "business-credentials-v3"
SCHEMA = "business-credentials-v4"
ZONES = {"CT": "America/New_York", "CO": "America/Denver", "IL": "America/Chicago"}
# DORA's establishment and individual prefixes differ. The older public-domain
# snapshot asked about CRM and got zero business records. Never fetch people.
CLASSES = {"CT": ("FH", "CREM"), "CO": ("FES", "FH", "CM"),
           "IL": ("LICENSED CEMETERY AUTHORITY", "LICENSED CEMETERY EXEMPT",
                  "LICENSED CEMETERY PARTIALLY EXEMPT")}
KINDS = {"CT": "credentialtype", "CO": "licensetype", "IL": "description"}
CODES = {"CT": "fullcredentialcode", "CO": "licensenumber", "IL": "license_number"}
NAMES = {"CT": "businessname", "CO": "entityname", "IL": "business_name"}
STATUSES = {"CT": "status", "CO": "licensestatusdescription", "IL": "license_status"}
DETAIL = {"CT": "statusreason", "CO": "programaction", "IL": "action"}
# Closed categories only. Never ingest complaint narratives or discipline reasons.
DETAIL_VALUES = {
    "CT": {"APPLICATION PENDING", "APPLICATION SUBMITTED IN ERROR", "CURRENT", "EXPIRED APPLICATION",
           "INACTIVE", "ISSUED IN ERROR", "LAPSED DUE TO NON-RENEWAL",
           "LAPSED DUE TO NON-RENEWAL; PRIOR DISCIPLINE", "PRIOR DISCIPLINE", "REVOKED"},
    "CO": {"CLS Agreement", "CLS Application Denied", "CLS Cease & Desist Order",
           "CLS Combined w/other case for action", "CLS Final Agency Order", "CLS Letter of Admonition",
           "CLS Revocation", "CLS Stipulation", "CLS Suspension", "CLS Suspension Terminated",
           "CLS Voluntary Surrender/Relinquishment", "ID Hearing Formal Complaint/Charges Filed with OAC",
           "ITRM Cessation of Practice", "ITRM Stipulation in Abeyance", "ITRM Summary Suspension",
           "ITRM Suspension"},
    "IL": {"Cease and Desist", "Citation Fine", "Fine", "Probation", "Reprimand"},
}
CONTEXT = {"CT": "statusreason,recordrefreshedon",
           "CO": "programaction,disciplineeffectivedate,disciplinecompletedate",
           "IL": "ever_disciplined,action,discipline_start_date,discipline_end_date,lastmodifieddate"}
CO_SPECIALTIES = {
    "Human Remains Natural Reduction", "Legacy Secondary Services Offered",
    "Primary Lic Cremating", "Primary Lic Embalming", "Primary Lic HR Natural Reduction",
    "Primary Lic Provide FH Goods/Services", "Primary Lic Refrigerating", "Primary Lic Transporting",
    "Secondary Lic Cremating", "Secondary Lic Embalming", "Secondary Lic Provide FH Goods/Services",
    "Secondary Lic Refrigerating", "Secondary Lic Transporting", "Selling Preneed contracts",
}
FIELDS = {
    "CT": "credentialid,credentialtype,fullcredentialcode,type,businessname,dba,address,city,"
          "state,zip,issuedate,effectivedate,expirationdate,status,active",
    "CO": "licensetype,licensenumber,entityname,city,state,mailzipcode,licensefirstissuedate,"
          "licenselastreneweddate,licenseexpirationdate,licensestatusdescription",
    "IL": "license_type,description,license_number,license_status,business,business_name,businessdba,"
          "original_issue_date,effective_date,expiration_date,city,state,zip,county",
}
_OLD_CO = ("state='CO' AND licensetype in ('FES','CRM') AND entityname IS NOT NULL "
           "AND firstname IS NULL AND lastname IS NULL")
FILTERS = {
    "CT": "state='CT' AND credentialtype in ('FH','CREM') AND type in "
          "('BUSINESS','COMPANY','CORPORATION') AND businessname IS NOT NULL",
    "CO": "state='CO' AND licensetype in ('FES','FH','CM') AND entityname IS NOT NULL "
          "AND firstname IS NULL AND middlename IS NULL AND lastname IS NULL AND suffix IS NULL",
    "IL": "state='IL' AND license_type='CEMETERY OVERSIGHT' AND business='Y' AND description in ("
          + ",".join("'" + c + "'" for c in CLASSES["IL"]) + ") AND length(trim(business_name))>0 AND "
          + " AND ".join(f"({field} IS NULL OR length(trim({field}))=0)"
                         for field in ("title", "first_name", "middle", "last_name", "prefix", "suffix")),
}
PAGE = 500
ROW_LIMIT = 10000
BYTE_LIMIT = 4 * 1024 * 1024
EXCLUSIONS = "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab"


def admitted(expected):
    """Validate the publisher, terms, verified access and exclusions before reading source rows."""
    folder = HERE.parent / "registries"
    raw = (folder / "sources.toml").read_bytes()
    excluded = site.checked(folder / "excluded_sources.toml", EXCLUSIONS)
    blocked = {r["source_id"] for r in tomllib.loads(excluded.decode())["excluded"]}
    sources = tomllib.loads(raw.decode())["source"]
    for key, (name, tier, access) in expected.items():
        rows = [r for r in sources if r["id"] == key]
        require(key not in blocked and len(rows) == 1 and tier in {"T0", "T1", "T1-SA"}
                and (rows[0]["name"], rows[0]["tier"], rows[0]["access"]) == (name, tier, access)
                and rows[0]["status"] == "active" and rows[0]["disposition"] == "Admitted"
                and rows[0]["verification"] == "V" and rows[0]["fact"] is True, "source not admitted")
    return site.digest(raw)


def _catalog(issuers=BOARDS):
    names = {"IL": "IL IDFPR Professional Licensing", "CT": "CT State Licenses and Credentials",
             "CO": "CO DORA Professional and Occupational Licenses"}
    expected = {}
    for state, key in issuers.items():
        tier = "T1-SA" if state == "IL" else "T0"
        view = _endpoint(state).split("/")[-1][:-5]
        expected[key] = (f"{names[state]} ({view})", tier, "Socrata")
    return admitted(expected)


def _endpoint(state):
    if state == "IL":
        return "https://data.illinois.gov/resource/pzzh-kp68.json"
    return "https://" + site.AGENCIES[state.lower() + "-funeral"]


def _breakdowns(state, schema):
    require(state in ISSUERS and schema in {LEGACY, STATUS_SCHEMA, ACTION_SCHEMA, SCHEMA}
            and (schema != LEGACY or state in BOARDS), "unknown projection")
    fields = {}
    if schema != LEGACY:
        fields["status_counts"] = STATUSES[state]
    if schema in {ACTION_SCHEMA, SCHEMA}:
        fields["detail_counts"] = DETAIL[state]
    if schema == SCHEMA and state == "CO":
        fields["specialty_counts"] = "specialty"
    return fields


def query(state, offset=None, *, census=None, schema=SCHEMA):
    """Project organization fields only, or check an independent grouping against the pages."""
    groups = _breakdowns(state, schema)
    require(census is None or census in groups, "unexpected census")
    kind, code = KINDS[state], CODES[state]
    where = _OLD_CO if schema == LEGACY and state == "CO" else FILTERS[state]
    if schema == SCHEMA and state == "CO":
        where += " AND title IS NULL AND degrees IS NULL"
    if offset is None:
        group = kind + ("," + groups[census] if census else "")
        params = {"$select": f"{group},count(*) as n,count(distinct {code}) as codes",
                  "$where": where, "$group": group, "$order": group}
    else:
        require(census is None and type(offset) is int and 0 <= offset < ROW_LIMIT and offset % PAGE == 0,
                "invalid page offset")
        fields = FIELDS[state]
        if "detail_counts" in groups:
            fields += "," + CONTEXT[state]
        if "specialty_counts" in groups:
            fields += ",specialty"
        params = {"$select": ":id as row_id," + fields, "$where": where,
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
    require(set(revision) == {"url", "view", "license", "updated", "sha256", "fetched"}
            and revision["url"] == _endpoint(state).replace("/resource/", "/api/views/")
            and _endpoint(state).endswith("/" + revision["view"] + ".json")
            and revision["license"] == ("ODBL" if state == "IL" else "PUBLIC_DOMAIN")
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


def specialties(text):
    """Keep Colorado's exact wording and primary/secondary distinctions, including the legacy marker."""
    if text is None:
        return []
    tokens = text.split(", ")
    require(len(tokens) == len(set(tokens)) and set(tokens) <= CO_SPECIALTIES, "unexpected Colorado specialty")
    return tokens


def _counts(state, response, *, census=None, schema=SCHEMA):
    counts = {}
    fields = {KINDS[state], "n", "codes"}
    column = _breakdowns(state, schema).get(census)
    for row in _read(response, query(state, census=census, schema=schema)):
        kind = row[KINDS[state]]
        value = row.get(column)
        key = (kind, value) if column else kind
        expected = fields | {column} if value is not None else fields
        if census == "status_counts":
            require(value and value.strip(), "missing board status")
        elif census == "detail_counts":
            require(value is None or value in DETAIL_VALUES[state], "unexpected board category")
        elif census == "specialty_counts":
            specialties(value)
        require(set(row) == expected and kind in CLASSES[state] and (schema != LEGACY or state != "CO" or kind == "FES")
                and key not in counts and all(re.fullmatch("[0-9]+", row[k]) for k in ("n", "codes")),
                "unexpected class census")
        counts[key] = int(row["n"]), int(row["codes"])
        require(0 < counts[key][1] <= counts[key][0], "invalid distinct count")
    require(0 < sum(n for n, _ in counts.values()) <= ROW_LIMIT, "empty or oversized board")
    return counts


def _day(value):
    if value is None:
        return None
    require(re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}(?:T00:00:00(?:\.0+)?)?", value),
            "invalid board date")
    return date.fromisoformat(value[:10]).isoformat()


def _us_date(value):
    if value is None or value == "":
        return None
    require(re.fullmatch(r"[0-9]{2}/[0-9]{2}/[0-9]{4}", value), "invalid board date")
    return date(int(value[6:]), int(value[:2]), int(value[3:5])).isoformat()


def _context(state, row, as_of):
    detail = row.get(DETAIL[state])
    require(detail is None or detail in DETAIL_VALUES[state], "unexpected board category")
    if state == "CT":
        return dict(status_reason=detail, refreshed=_day(row.get("recordrefreshedon")))
    if state == "CO":
        start, end = _us_date(row.get("disciplineeffectivedate")), _us_date(row.get("disciplinecompletedate"))
        extras = {}
    else:
        start, end = _us_date(row.get("discipline_start_date")), _us_date(row.get("discipline_end_date"))
        marker = row.get("ever_disciplined")
        require(marker in {"Y", "N", None}, "unexpected history marker")
        extras = dict(ever_disciplined=marker, modified=_us_date(row.get("lastmodifieddate")))
    flags = []
    if detail and not start:
        flags.append("undated_action")
    if not detail and (start or end):
        flags.append("missing_action_label")
    if start and end and start > end:
        flags.append("action_date_conflict")
    if start and start > as_of:
        flags.append("future_action")
    if extras.get("ever_disciplined") == "N" and (detail or start or end):
        flags.append("action_marker_conflict")
    return dict(action=detail, start=start, end=end, flags=flags, **extras)


def observation(state, row, as_of):
    """Validate a business row before persistence. Retain first issue and renewal separately."""
    require(state in ISSUERS and as_of and as_of == _day(as_of), "invalid observation day")
    allowed = {"row_id", *FIELDS[state].split(","), *CONTEXT[state].split(",")}
    if state == "CO":
        allowed.add("specialty")
    require(set(row) <= allowed and row["state"] == state
            and row[KINDS[state]] in CLASSES[state] and all(isinstance(v, str) for v in row.values()),
            "outside business projection")
    name, code = row[NAMES[state]], row[CODES[state]]
    require(name.strip() and row["row_id"].strip() and ":" not in row["row_id"] and code,
            "missing or invalid business identifier")
    kind = row[KINDS[state]]
    status = row[STATUSES[state]]
    if state == "CT":
        require(row["type"] in {"BUSINESS", "COMPANY", "CORPORATION"} and row["active"] in {"1", "0"},
                "outside CT business scope")
        require(row["credentialid"].isdigit() and
                (code == kind or re.fullmatch(kind + r"\.[0-9]+", code)), "invalid CT number")
        active = row["active"] == "1"
        issued, effective, expires = map(_day, (row.get("issuedate"), row.get("effectivedate"),
                                              row.get("expirationdate")))
        fields = dict(dba=row.get("dba"), address=row.get("address"), zip=row.get("zip"),
                      effective=effective, active_marker=active, credential_id=row["credentialid"])
    elif state == "CO":
        require(re.fullmatch("[0-9]+", code), "invalid CO number")
        active = status in {"Active", "Active - With Conditions"}
        issued, renewed, expires = map(_day, (row.get("licensefirstissuedate"),
                                             row.get("licenselastreneweddate"),
                                             row.get("licenseexpirationdate")))
        effective = renewed or issued
        fields = dict(mail_zip=row.get("mailzipcode"), renewed=renewed)
    else:
        require(row["license_type"] == "CEMETERY OVERSIGHT" and row["business"] == "Y"
                and re.fullmatch(r"[0-9]{9}", code), "outside IL business scope")
        active = status == "ACTIVE"
        issued, effective, expires = map(_us_date, (row.get("original_issue_date"),
                                                   row.get("effective_date"), row.get("expiration_date")))
        fields = dict(effective=effective, dba=row.get("businessdba") or None, county=row.get("county") or None,
                      zip=row.get("zip") or None)
    require(status.strip(), "missing board status")
    flags = []
    if code == kind:
        flags.append("no_license_number")
    if not active:
        flags.append("not_active_marker")
    if "condition" in status.casefold() or status == "PROBATION":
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
    if any(key in row for key in CONTEXT[state].split(",")):
        fields["context"] = _context(state, row, as_of)
    if "specialty" in row:
        fields["specialties"] = specialties(row["specialty"])
    return dict(name=name, city=row.get("city"), status=status, issued=issued, expires=expires,
                flags=flags, **fields)


def histories(state, pages, counts, as_of, *, censuses=None, schema=SCHEMA):
    """Group by issuer, establishment class and credential only. Never pick a winning renewal."""
    groups = defaultdict(dict)
    seen = set()
    sizes = Counter()
    codes = defaultdict(set)
    fields = _breakdowns(state, schema)
    stats = {name: (Counter(), defaultdict(set)) for name in fields}
    total = sum(n for n, _ in counts.values())
    require(len(pages) == (total + PAGE - 1) // PAGE, "missing or extra page")
    for page, response in enumerate(pages):
        offset = page * PAGE
        rows = _read(response, query(state, offset, schema=schema))
        require(len(rows) == min(PAGE, total - offset), "truncated page")
        for pos, row in enumerate(rows, 1):
            value = observation(state, row, as_of)
            # Each source row can describe a separate action on the same term.
            # Do not turn action dates into renewals, or discard those rows as duplicates.
            context = value.pop("context", None)
            require(not context or "detail_counts" in fields, "unexpected historical fields")
            service_labels = value.pop("specialties", [])
            require(not service_labels or "specialty_counts" in fields, "unexpected specialty field")
            kind, code = row[KINDS[state]], row[CODES[state]]
            require(row["row_id"] not in seen, "repeated source row")
            seen.add(row["row_id"])
            sizes[kind] += 1
            codes[kind].add(code)
            for name, column in fields.items():
                size, distinct = stats[name]
                pair = kind, row.get(column)
                size[pair] += 1
                distinct[pair].add(code)
            # CT also reports applications with just "FH" or "CREM". The bare
            # class contributes to the publisher's distinct count but is not an ID.
            key = code if code != kind else "unassigned:" + row["row_id"]
            version = groups[kind, key].setdefault(site.encoded(value), dict(value, rows=[]))
            ref = dict(offset=offset, position=pos, source_id=row["row_id"])
            if context:
                ref["context"] = context
            if "specialty" in row:
                ref["specialties"] = service_labels
            version["rows"].append(ref)
    require({k: (n, len(codes[k])) for k, n in sizes.items()} == counts, "class census mismatch")
    if censuses is not None:
        require(censuses.keys() == fields.keys(), "incomplete censuses")
        for name, (size, distinct) in stats.items():
            require({k: (n, len(distinct[k])) for k, n in size.items()} == censuses[name],
                    f"{fields[name]} census mismatch")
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
        record = dict(id=identifier, state=state, source=ISSUERS[state], license_class=kind,
                      code=code, as_of=as_of, names=sorted({v["name"] for v in versions.values()}),
                      conflicting_versions=max(intervals.values()) > 1, versions=list(versions.values()))
        if "specialty_counts" in fields:
            record["specialty_queried"] = True
        records.append(record)
    if state == "CT":
        for record in records:
            for v in record["versions"]:
                key = (site.normalized(v["address"]), site.normalized(v["city"]))
                v["same_address_review"] = sorted(addresses.get(key, set()) - {record["id"]})
    return records


def check_lane(path, illinois):
    """Keep IDFPR in an external L-ODBL sibling, outside the installed road atlas."""
    path = Path(path)
    path = path.absolute()
    # The owner drive may be case-insensitive. A differently cased spelling
    # must never turn the restricted or installed directory into a valid target.
    parts = [part.casefold() for part in path.parts]
    require(path == path.resolve() and not {"l-int", "current"}.intersection(parts)
            and (path.parent.name == "L-ODBL" and parts.count("l-odbl") == 1
                 if illinois else "l-odbl" not in parts),
            "wrong board storage lane")


def replay(bundle, *, illinois=False):
    """Validate the projection version, every page and both publisher revisions."""
    issuers = ILLINOIS if illinois else BOARDS
    legacy = "schema" not in bundle
    schema = bundle.get("schema", LEGACY)
    if legacy:
        require(not illinois and set(bundle) == {"registry_sha256", "boards"}, "invalid prior capture")
    else:
        require(set(bundle) == {"registry_sha256", "boards", "schema", "lane"}
                and schema in {SCHEMA, STATUS_SCHEMA, ACTION_SCHEMA}
                and bundle["lane"] == ("L-ODBL" if illinois else "L-CORE"),
                "invalid capture schema or lane")
    require(bundle["registry_sha256"] == _catalog(issuers) and set(bundle["boards"]) == set(issuers),
            "unexpected registry or board set")
    records, sources = [], {}
    for state in issuers:
        board = bundle["boards"][state]
        grouped = _breakdowns(state, schema)
        require(set(board) == {"first", "before", "pages", "after", "last", *grouped},
                "unexpected board fields")
        first, last = board["first"], board["last"]
        for revision in (first, last):
            _validate_revision(state, revision)
        require(first["updated"] == last["updated"], "board revision changed")
        requests = [first, board["before"], *(board[k] for k in grouped), *board["pages"], board["after"], last]
        require(all(set(r) == {"url", "sha256", "fetched", "body"} and 0 < len(r["body"].encode()) <= BYTE_LIMIT
                    for r in requests[1:-1]), "unexpected response fields or size")
        times = [datetime.fromisoformat(r["fetched"]) for r in requests]
        require(all(t.tzinfo for t in times) and times == sorted(times)
                and first["updated"] <= times[0].timestamp() and times[-1] <= datetime.now(timezone.utc),
                "invalid capture clock")
        days = {t.astimezone(ZoneInfo(ZONES[state])).date().isoformat() for t in times}
        require(len(days) == 1, "capture crossed local midnight")
        as_of = days.pop()
        counts = _counts(state, board["before"], schema=schema)
        require(counts == _counts(state, board["after"], schema=schema), "board counts changed")
        censuses = {k: _counts(state, board[k], census=k, schema=schema) for k in grouped}
        cohort = histories(state, board["pages"], counts, as_of, censuses=censuses, schema=schema)
        records.extend(cohort)
        classes = ("FES", "CRM") if legacy and state == "CO" else CLASSES[state]
        sources[state] = dict(source=issuers[state], as_of=as_of, counts=counts,
                              numbered=Counter(r["license_class"] for r in cohort if r["code"]),
                              unnumbered=Counter(r["license_class"] for r in cohort if not r["code"]),
                              no_business_rows=sorted(set(classes) - counts.keys()),
                              requests=[{k: v for k, v in r.items() if k != "body"} for r in requests])
        if grouped:
            sources[state].update(schema=bundle["schema"], lane=bundle["lane"], license=first["license"],
                                  page_rows=[min(PAGE, sum(v[0] for v in counts.values()) - i*PAGE)
                                             for i in range(len(board["pages"]))])
        for key, census in censuses.items():
            label = {"detail_counts": "category", "status_counts": "status", "specialty_counts": "specialty"}[key]
            sources[state][key] = [
                {"license_class": kind, label: value, "rows": n, "codes": codes}
                for (kind, value), (n, codes) in sorted(census.items(), key=lambda x: (x[0][0], x[0][1] or ""))]
    return records, sources


def capture(directory, *, illinois=False):
    check_lane(directory, illinois)
    issuers = ILLINOIS if illinois else BOARDS
    bundle = dict(schema=SCHEMA, lane="L-ODBL" if illinois else "L-CORE", registry_sha256=_catalog(issuers), boards={})
    site.new_output(directory)
    for state in issuers:
        first = _revision(state)
        before = _fetch(query(state))
        total = sum(n for n, _ in _counts(state, before).values())
        censuses = {key: _fetch(query(state, census=key)) for key in _breakdowns(state, SCHEMA)}
        pages = [_fetch(query(state, offset)) for offset in range(0, total, PAGE)]
        bundle["boards"][state] = dict(first=first, before=before, **censuses, pages=pages,
                                      after=_fetch(query(state)), last=_revision(state))
    _, sources = replay(bundle, illinois=illinois)
    data = site.encoded(bundle)
    require(len(data) <= site.MAX_BYTES, "capture exceeds replay bound")
    return dict(capture_sha256=site.write_new(directory / "capture.json", data),
                counts={k: v["counts"] for k, v in sources.items()})


def build(snapshot, pin, directory):
    check_lane(snapshot, False)
    check_lane(directory, False)
    records, sources = replay(site.decode(site.checked(snapshot / "capture.json", pin)))
    site.new_output(directory, snapshot)
    return site.publish(directory, records, dict(capture_sha256=pin, sources=sources))


def find(directory, pin, state, name):
    check_lane(directory, False)
    term = site.normalized(name)
    require(term and state in BOARDS, "invalid search")
    index = site.decode(site.checked(directory / "index.json", pin))
    return [r for r in site.read_region(directory, index, state)
            if any(term in site.normalized(v.get(k)) for v in r["versions"] for k in ("name", "dba"))]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="action", required=True)
    collect = sub.add_parser("capture")
    collect.add_argument("directory", type=Path)
    collect.add_argument("--illinois", action="store_true", help="only IL cemetery businesses, separate L-ODBL directory")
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
            results = [capture(args.directory, illinois=args.illinois)]
        elif args.action == "build":
            results = [build(args.source, args.pin, args.directory)]
        else:
            results = find(args.source, args.pin, args.state, args.name)
        for result in results:
            sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, KeyError, OSError, TypeError, AttributeError, subprocess.SubprocessError) as exc:
        parser.error(str(exc) if type(exc) is ValueError or isinstance(exc, OSError)
                     else f"invalid board input ({type(exc).__name__})")
