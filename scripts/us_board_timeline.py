"""Dated board observations with issuer-bounded keys and reversible review links."""
from collections import Counter, defaultdict
from datetime import date, datetime
from pathlib import Path
import re
import sys
from zoneinfo import ZoneInfo

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_boards as boards
import us_board_inspections as inspections
import us_sites as site
from us_sites import require

SITES = "4c9742d6797641a31fc8eb643316d4ac98c2fa7003b9c849e09252601965a098"
SCOPES = {
    ("CT", "FH"): ("Funeral home", "Connecticut funeral home credential"),
    ("CT", "CREM"): ("Crematory", "Connecticut crematory credential"),
    ("CO", "FH"): ("Funeral home", "Colorado funeral home class FH"),
    ("CO", "CM"): ("Crematory", "Colorado crematory class CM"),
    ("CO", "FES"): ("Funeral establishment", "Colorado FES registration. Review specialty fields separately"),
    ("IL", "LICENSED CEMETERY AUTHORITY"): ("Cemetery authority", "Illinois cemetery authority class"),
    ("IL", "LICENSED CEMETERY EXEMPT"): ("Exempt cemetery", "Full exemption category on the Illinois register"),
    ("IL", "LICENSED CEMETERY PARTIALLY EXEMPT"): ("Partially exempt cemetery", "Partial exemption category on the Illinois register"),
}
NY_STATUS = {"Active", "Abandoned to Cemetery", "Abandoned to Town", "Dissolved", "Other"}
NY_CORP = "ny-cemetery-corps"
NY_LOCATION = "ny-cemetery-locations"
NY_SOURCE = {"3.01": ("NY DOS Public Cemetery Corporations / Locations", "T1", "Socrata")}


def _labels(r):
    return sorted({t.strip() for v in r["versions"] for t in (v["name"], v.get("dba")) if t and t.strip()})


def _key(r):
    if r["code"]:
        return r["state"], r["license_class"], "number", r["code"]
    # Socrata row identifiers can change at refresh. A filing gets no license
    # number merely because its name or premises coincide with a numbered record.
    ids = {v.get("credential_id") for v in r["versions"]}
    require(r["state"] == "CT" and len(ids) == 1 and None not in ids, "ambiguous filing key")
    return r["state"], r["license_class"], "filing", ids.pop()


def _group(records):
    out = {}
    for r in records:
        key = _key(r)
        require(key not in out, "duplicate issuer key")
        out[key] = r
    return out


def _facts(r):
    # A page move or another repeated discipline row does not establish a new term.
    return {site.encoded({k: x for k, x in v.items() if k not in ("rows", "same_address_review", "flags")})
            for v in r["versions"]}


def _term(v):
    # A missing effective date on a CT or IL term cannot be reconstructed from first issue.
    return v["effective"] if "effective" in v else v.get("renewed") or v.get("issued")


def _compare(r, earlier, flags):
    if set(_labels(earlier)) != set(_labels(r)):
        flags.add("name_changed")
    if _facts(r) == _facts(earlier):
        if {f for v in earlier["versions"] for f in v["flags"]} != {f for v in r["versions"] for f in v["flags"]}:
            flags.add("date_screen_changed")
        return "Same credential fields"
    flags.add("changed_fields")
    if len(r["versions"]) == len(earlier["versions"]) == 1:
        a, b = earlier["versions"][0], r["versions"][0]
        if r["code"] and _term(a) and _term(b) and a["expires"] and b["expires"]:
            if (_term(b) > _term(a) and b["expires"] > a["expires"]
                    and _term(b) <= b["expires"] and _term(a) <= a["expires"]
                    and "date_order_conflict" not in set(a["flags"] + b["flags"])):
                flags.add("later_term")
            if b["expires"] < a["expires"]:
                flags.add("expiration_moved_earlier")
    return "Different credential fields"


def _annotations(record, flags):
    contexts = [p.get("context", {}) for v in record["versions"] for p in v["rows"]]
    for c in contexts:
        flags.update(c.get("flags", []))
    if any("PRIOR DISCIPLINE" in (c.get("status_reason") or "") for c in contexts):
        flags.add("prior_discipline_marker")
    if any("ERROR" in (c.get("status_reason") or "") for c in contexts):
        flags.add("error_marker")
    if any(c.get("action") for c in contexts):
        flags.add("action_reported")
    # The same combination can occur more than once. Count source rows, not cases.
    actions = {(c.get("action"), c.get("start"), c.get("end")) for c in contexts if c.get("action")}
    if len(actions) > 1:
        flags.add("distinct_action_fields")
    if any(c.get("end") for c in contexts):
        flags.add("action_end_reported")


def _credential(r, prior=None, *, only_before=False, comparison=None):
    kind = r["license_class"]
    category, scope = SCOPES[r["state"], kind]
    flags = {f for v in r["versions"] for f in v["flags"]}
    _annotations(r, flags)
    services = {}
    if r["state"] == "CO":
        # Never union two versions to satisfy a multi-service search.
        variants = {tuple(sorted(p.get("specialties", []))) for v in r["versions"] for p in v["rows"]
                    if r.get("specialty_queried")}
        services["specialty_sets"] = [list(v) for v in sorted(variants)]
        if () in variants:
            flags.add("missing_specialty")
        if len(variants) > 1:
            flags.add("different_specialties")
    if r["conflicting_versions"]:
        flags.add("conflicting_versions")
    if len(r["versions"]) > 1:
        flags.add("multiple_versions")
    if len(r["names"]) > 1:
        flags.add("multiple_names")
    if any(len(v["rows"]) > 1 for v in r["versions"]):
        flags.add("repeated_term")
    if any(v.get("dba") for v in r["versions"]):
        flags.add("trade_name")
    if kind.endswith("PARTIALLY EXEMPT"):
        flags.add("partial_exemption")
    elif kind.endswith("EXEMPT"):
        flags.add("full_exemption")
    if any(v["status"] == "CHANGE OF OWNERSHIP" for v in r["versions"]):
        flags.add("ownership_marker")
    if only_before:
        flags.add("prior_only")
        change = "Earlier capture only"
    elif prior:
        require(prior["as_of"] <= r["as_of"], "backward credential history")
        change = _compare(r, prior, flags)
    elif comparison is not None:
        observed = set(comparison["counts"]) | set(comparison["no_business_rows"])
        expanded = kind not in observed
        flags.add("expanded_scope" if expanded else "current_only")
        change = "Class added to projection" if expanded else "Later capture only"
    else:
        change = "One capture"
    previous_names = _labels(prior) if prior else []
    aliases = sorted(set(_labels(r) + previous_names))
    return dict(id=("prior:" if only_before else "") + r["id"], source=r["source"], state=r["state"],
                category=category, scope=scope, code=r["code"], license_class=kind, as_of=r["as_of"],
                name=" / ".join(r["names"]), aliases=aliases, change=change, flags=sorted(flags),
                statuses=sorted({v["status"] for v in r["versions"]}), evidence=r, previous=prior, related=[],
                **services)


def _relate(row, other, reason):
    if row["id"] != other["id"]:
        row["related"].append(dict(id=other["id"], reason=reason))


def _bounds(row):
    versions = row["evidence"]["versions"]
    if not row["code"] or len(versions) != 1 or "error_marker" in row["flags"]:
        return None
    v = versions[0]
    # Compare explicit term fields only. First issue could precede several renewals.
    start, end = v.get("effective") or v.get("renewed"), v["expires"]
    if not start or not end or end < start or "date_order_conflict" in v["flags"]:
        return None
    return [start, end]


def compare_terms(row, other):
    """Compare published date ranges without inferring continuity, ownership or simultaneous operation."""
    a, b = _bounds(row), _bounds(other)
    if a is None or b is None:
        relation = "unknown"
    else:
        first, last = max(a[0], b[0]), min(a[1], b[1])
        relation = "overlap" if first < last else "touch" if first == last else "apart"
    return dict(relation=relation, selected=a, related=b)


def _places(records):
    """Surface co-location and exact name leads. No equivalences or successor edges are inferred."""
    index = {r["id"]: r for r in records}
    labels = defaultdict(set)
    for r in records:
        if "prior_only" in r["flags"]:
            continue
        for v in r["evidence"]["versions"]:
            for key in v.get("same_address_review", ()):
                require(key in index and index[key]["state"] == r["state"] == "CT", "unmatched address lead")
                _relate(r, index[key], "Same reported street and city")
            if r["state"] in {"CO", "IL"}:
                for name in (v["name"], v.get("dba")):
                    key = r["state"], site.normalized(name), site.normalized(v.get("city"))
                    if all(key):
                        labels[key].add(r["id"])
    for ids in labels.values():
        for left in ids:
            for right in ids - {left}:
                _relate(index[left], index[right], "Same normalized business label and city")
    for r in records:
        distinct = sorted({(x["id"], x["reason"]) for x in r["related"]})
        r["related"] = [dict(id=key, reason=why, dates=compare_terms(r, index[key])) for key, why in distinct]
        if distinct:
            r["flags"].append("address_review" if r["state"] == "CT" else "label_review")
            r["flags"].extend({"term_ranges_" + e["dates"]["relation"] for e in r["related"]})
        r["flags"].sort()


def credentials(current, earlier=(), previous_sources=None):
    """Retain every observation, including earlier-only credentials and unnumbered filings."""
    latest, first = _group(current), _group(earlier)
    require(bool(first) == bool(previous_sources), "missing prior source")
    result = []
    for key, r in latest.items():
        prior = first.get(key)
        comparison = previous_sources[r["state"]] if previous_sources else None
        result.append(_credential(r, prior, comparison=comparison))
    for key in sorted(first.keys() - latest.keys()):
        result.append(_credential(first[key], only_before=True))
    require(len(result) == len(first.keys() | latest.keys())
            and len(set(r["id"] for r in result)) == len(result), "ambiguous credential identity")
    _places(result)
    return result


def _ny_date(text):
    if text is None:
        return None
    # The source includes both local wall dates and timestamps with 04:00/05:00.
    # Preserve the supplied civil date and expose the complete value in evidence.
    require(re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T(?:00|04|05):00:00\.000", text),
            "unexpected NY date")
    return date.fromisoformat(text[:10]).isoformat()


def corporations(companies, locations, as_of):
    """Use the state's CEMID for the corporation. Preserve all locations and explicit takeover references."""
    require(as_of == date.fromisoformat(as_of).isoformat(), "invalid NY as-of date")
    result = {}
    for n, c in enumerate(companies, 1):
        number = c["cemid"]
        require(set(c) <= {"cemid", "cemetery_name", "county", "crematory", "communitymausoleum", "status",
                           "activesince", "abandonedormergedon", "takenoverbycemetery"}
                and re.fullmatch("[0-9]{5}", number) and number not in result and c["status"] in NY_STATUS
                and c["crematory"] in {"0", "1"} and c["communitymausoleum"] in {"0", "1"},
                "invalid NY corporation")
        started, ended = _ny_date(c.get("activesince")), _ny_date(c.get("abandonedormergedon"))
        flags = []
        if c["status"] != "Active":
            flags.append("other_corporation_status")
        if not c.get("cemetery_name"):
            flags.append("missing_name")
        if c.get("takenoverbycemetery"):
            flags.append("takeover_reference")
        if not started or (not ended and c["status"] != "Active"):
            flags.append("incomplete_dates")
        if ended and (c["status"] == "Active" or started and ended < started):
            flags.append("status_date_conflict")
        if any(d and d > as_of for d in (started, ended)):
            flags.append("future_date")
        if c["crematory"] == "1":
            flags.append("crematory_marker")
        if c["communitymausoleum"] == "1":
            flags.append("mausoleum_marker")
        result[number] = dict(id="ny:"+number, source="3.01", state="NY", code=number, category="Public cemetery",
                              scope="New York public cemetery corporation. Markers describe the corporation.",
                              as_of=as_of, name=c.get("cemetery_name") or "Name absent", aliases=[],
                              statuses=[c["status"]], change="One capture", flags=flags, related=[],
                              evidence=dict(row=n, company=c, started=started, ended=ended, locations=[]))
    for n, loc in enumerate(locations, 1):
        require(set(loc) <= {"cemid", "cemeteryname", "latitude", "longitude", "swis", "taxparcel", "citytownmunicode",
                            "citytownname", "citytowntype", "villagename"} and loc["cemid"] in result,
                "invalid or orphaned NY location")
        r = result[loc["cemid"]]
        r["evidence"]["locations"].append(dict(row=n, location=loc))
    for key, r in result.items():
        e = r["evidence"]
        r["aliases"] = sorted({loc["location"]["cemeteryname"] for loc in e["locations"]
                               if loc["location"].get("cemeteryname") and loc["location"]["cemeteryname"] != r["name"]})
        if not e["locations"]:
            r["flags"].append("no_listed_location")
        if len(e["locations"]) > 1:
            r["flags"].append("multiple_locations")
        target = e["company"].get("takenoverbycemetery")
        if target:
            require(target in result and target != key, "invalid NY takeover reference")
            _relate(r, result[target], "Named by the state as takeover reference")
            _relate(result[target], r, "State takeover reference points here")
        r["flags"].sort()
    require(sum(len(r["evidence"]["locations"]) for r in result.values()) == len(locations),
            "unbalanced NY locations")
    return list(result.values())


def new_york(root):
    boards.check_lane(root, False)
    boards.admitted(NY_SOURCE)
    capture = site.Capture(root, SITES)
    companies, locations = (capture.records(stem) for stem in (NY_CORP, NY_LOCATION))
    sources = capture.sources
    days = {datetime.fromisoformat(m["retrieved"]).astimezone(ZoneInfo("America/New_York")).date().isoformat()
            for m in sources.values()}
    require(len(days) == 1, "NY sources span different dates")
    rows = corporations(companies, locations, days.pop())
    return rows, dict(source="3.01", manifest_sha256=SITES, requests=sources, corporations=len(rows),
                      locations=len(locations), listed_corporations=len({r["cemid"] for r in locations}),
                      statuses=Counter(c["status"] for c in companies))


def environmental(records):
    """Environmental activity and state board history remain separate search results."""
    result = []
    for r in records:
        flags = list(r["inspection"]["flags"])
        if r["animal_term"]:
            flags.append("animal_term")
        if not r["name"].strip():
            flags.append("missing_name")
        result.append(dict(id=r["id"], code=r["registry"], state=r["state"], source="6.01",
                           category="Environmental record", name=r["name"].strip() or "Name absent", aliases=[],
                           scope="Environmental inspection or compliance evaluation. Service scope unknown.",
                           flags=sorted(flags), as_of=inspections.EVIDENCE["response"][:10], change="One capture",
                           statuses=[], related=[],
                           evidence=r))
    return result
