#!/usr/bin/env python3
"""Build and search separate owner-only readers of issuer and environmental evidence.

build RUN SITES INSPECTIONS PIN PREVIOUS PIN CURRENT PIN NEW_OUTPUT
illinois IL_CAPTURE PIN L-ODBL/NEW_OUTPUT
verify DIRECTORY INDEX_SHA256
states DIRECTORY INDEX_SHA256 [--state PA]
services DIRECTORY INDEX_SHA256 [--specialty LABEL ...]
show DIRECTORY INDEX_SHA256 [--id ID] [--query TEXT] [--state CO] [--source 3.09] [--flag FLAG]
     [--specialty LABEL ...]

All commands are offline. The Illinois reader and its extracts stay under L-ODBL.
See US_BOARD_HISTORY.md for acquisition, date conventions and review examples.
"""
import argparse
import base64
from collections import Counter, defaultdict
import csv
from datetime import datetime
import hashlib
from pathlib import Path
import sys
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_board_inspections as inspections
import us_board_timeline as timeline
import us_boards as boards
import us_license_review as review
import us_markets as market
import us_sites as site
from us_sites import require

SCHEMA = "business-evidence/1"
CENSUS = {"2.01": ("County Business Patterns 2023 (+ZIP detail)", "T0", "bulk")}
IL_RIGHTS = dict(lane="L-ODBL", source="3.06", tier="T1-SA", terms="Open Database License 1.0",
                 attribution="Illinois Department of Financial and Professional Regulation, Professional Licensing",
                 publisher="https://data.illinois.gov/Business-and-Workforce/Professional-Licensing/pzzh-kp68",
                 license="https://opendatacommons.org/licenses/odbl/1-0/",
                 obligations="Preserve attribution and share alike. Keep the derivative and extracts in L-ODBL.")
CORE_RIGHTS = dict(lane="L-CORE", attribution="US Census Bureau, Connecticut, Colorado DORA, "
                   "New York State Department of State and US EPA",
                   obligations="Owner research only. Preserve sources and dates. No operational use.")
NOTES = {
    "CT": "Business credentials only. The state also lists filings without a number.",
    "CO": "Review specialties independently of the FES, FH and CM classes. Some terms have ended.",
    "NY": "Public cemetery corporations are separate. Mortuary facility data is restricted to internal aggregates.",
    "TX": "The crematory reports are aggregate only. A human must handle the paid mailing list.",
    "PA": "PALS is an individual lookup. No reusable establishment file in this capture.",
    "CA": "List and lookup access does not grant permission to include the names here.",
    "OH": "A human must review the eLicense lookup. No projected establishment roster.",
    "IL": "Cemetery credentials have a separate share-alike reader. The PLACE lookup provides no roster here.",
    "FL": "A human must request lists. Individual search results stay outside this reader.",
    "NC": "A human must handle records requests. No enumeration of the lookup or cremation portal.",
    "MN": "The project catalog records HTTP 403 for the roster. Access and scope need manual review.",
    "WA": "County totals and individual lookups cannot replace a state establishment list.",
    "OR": "Published licensing actions cover a subset of records. No complete roster here.",
}


def _capture(directory, pin, *, illinois=False, previous=False):
    boards.check_lane(directory, illinois)
    bundle = site.decode(site.checked(directory/"capture.json", pin))
    require(previous or bundle.get("schema") == boards.SCHEMA
            or illinois and bundle.get("schema") == boards.ACTION_SCHEMA, "current observation needs full censuses")
    rows, sources = boards.replay(bundle, illinois=illinois)
    return rows, dict(sha256=pin, registry_sha256=bundle["registry_sha256"], sources=sources)


def _controls(root):
    capture = site.Capture(root, timeline.SITES)
    rows = []
    for stem, pin in review.PINS.items():
        name = f"cbp23{stem}.zip"
        data = capture.raw(name, market.CENSUS + name)
        require(capture.sources[name]["sha256"] == pin, "wrong Census vintage")
        rows.extend(market.cbp_rows(stem, data))
    return review.reconcile(rows), dict(source="2.01", vintage=2023, requests=capture.sources)


def _environment(rows):
    values = [r["evidence"]["inspection"] for r in rows]
    return dict(candidates=len(rows), dated=sum(v["last"] is not None for v in values),
                missing_date=sum(v["last"] is None for v in values),
                positive_window=sum(bool(v["total"]) for v in values),
                zero_window=sum(v["total"] == 0 for v in values),
                unknown_window=sum(v["total"] is None for v in values),
                animal_terms=sum("animal_term" in r["flags"] for r in rows))


def _states(cbp, catalog, sources, records):
    result = review.priorities(cbp, catalog, sources)
    grouped = defaultdict(list)
    for r in records:
        grouped[r["state"]].append(r)
    for s in result:
        state = s["state"]
        rows = grouped[state]
        s["environmental"] = _environment([r for r in rows if r["source"] == "6.01"])
        s["corporations"] = sum(r["source"] == "3.01" for r in rows) if state == "NY" else None
        s["records"] = len(rows)
        s["note"] = NOTES.get(state, "Only restricted or manual sources are catalogued for this state."
                               if s["lanes"] else "No state roster adapter in the admitted source catalog.")
    require(sum(s["records"] for s in result) == len(records), "unaccounted jurisdiction")
    return result


def _check_history(first, last):
    for state in boards.BOARDS:
        a = first["sources"][state]["requests"][-1]
        b = last["sources"][state]["requests"][0]
        require(datetime.fromisoformat(a["fetched"]) < datetime.fromisoformat(b["fetched"])
                and a["updated"] <= b["updated"], "observations overlap or run backwards")


def _matches(r, required):
    return (not required or r["state"] == "CO" and "prior_only" not in r["flags"]
            and any(required.issubset(labels) for labels in r["specialty_sets"]))


def services(rows, required=()):
    """Count each current Colorado key once. Multiple requested labels must occur on one row."""
    wanted = set(required)
    require(wanted <= boards.CO_SPECIALTIES, "unrecognized specialty")
    current = [r for r in rows if r["state"] == "CO" and r["source"] == "3.09" and "prior_only" not in r["flags"]]
    require(current and all(r["specialty_sets"] for r in current), "missing Colorado specialty projection")
    matching = [r for r in current if _matches(r, wanted)]

    def counts(group):
        return dict(credentials=len(group), classes=Counter(r["license_class"] for r in group),
                    past_expiration=sum("past_expiration" in r["flags"] for r in group),
                    conditional=sum("conditional" in r["flags"] for r in group),
                    status_date_conflict=sum("status_date_conflict" in r["flags"] for r in group))

    labels = {k for r in current for values in r["specialty_sets"] for k in values}
    require(labels <= boards.CO_SPECIALTIES, "unrecognized specialty")
    return dict(required=sorted(wanted), matches=counts(matching), missing=sum(
                not any(r["specialty_sets"]) for r in matching),
                labels={key: counts([r for r in matching if _matches(r, wanted | {key})])
                        for key in sorted(labels)})


def _summary(rows, illinois):
    issuer = boards.ILLINOIS if illinois else boards.BOARDS
    index = {r["id"]: r for r in rows}
    require(rows and len(rows) == len(index), "missing or repeated record")
    pairs = {state: Counter() for state in issuer}
    links = {(r["id"], e["id"]) for r in rows for e in r["related"]}
    require(len(links) == sum(len(r["related"]) for r in rows), "repeated review link")
    for r in rows:
        source, state = r["source"], r["state"]
        if source in issuer.values():
            require(issuer.get(state) == source and (state, r["license_class"]) in timeline.SCOPES
                    and r["evidence"]["state"] == state and r["evidence"]["source"] == source,
                    "unrecognized issuer or class")
        else:
            require(not illinois and ((source == "3.01" and state == "NY" and r["id"].startswith("ny:"))
                    or (source == "6.01" and state in site.US and r["id"].startswith("epa:"))),
                    "outside source scope")
        for link in r["related"]:
            other = index.get(link["id"])
            require(other and other is not r and (other["state"], other["source"]) == (state, source),
                    "invalid review link")
            require((other["id"], r["id"]) in links, "missing reverse link")
            if source in issuer.values():
                dates = timeline.compare_terms(r, other)
                require(dates == link["dates"], "inconsistent term dates")
                if r["id"] < other["id"]:
                    pairs[state][dates["relation"]] += 1
    current = [r for r in rows if r["source"] in issuer.values() and "prior_only" not in r["flags"]]
    actions = [p["context"] for r in current for v in r["evidence"]["versions"] for p in v["rows"]
               if p.get("context", {}).get("action")]
    return dict(records=len(rows), numbered=sum(bool(r["code"]) for r in current),
                unnumbered=sum(r["code"] is None for r in current),
                action_rows=len(actions), actions_with_start=sum(bool(a["start"]) for a in actions),
                actions_with_end=sum(bool(a["end"]) for a in actions),
                term_pairs=pairs,
                colorado=services(current) if any(r["state"] == "CO" for r in current) else None,
                prior_only=sum("prior_only" in r["flags"] for r in rows),
                sources=Counter(r["source"] for r in rows), categories=Counter(r["category"] for r in rows),
                flags=Counter(f for r in rows for f in r["flags"]),
                changes=Counter(r["change"] for r in rows),
                environmental=None if illinois else _environment([r for r in rows if r["source"] == "6.01"]))


def _render(payload):
    template = Path(__file__).with_suffix(".html").read_bytes()
    script = Path(__file__).with_suffix(".js").read_bytes()
    require(b"</script" not in script.lower() and b"\r" not in script, "unexpected script delimiter")
    sha = base64.b64encode(hashlib.sha256(script).digest())
    # Insert untrusted text last, without interpreting marker strings inside a source name.
    for marker, value in ((b"__HASH__", sha), (b"__CODE__", script),
                          (b"__DATA__", site.encoded(payload).replace(b"<", b"\\u003c"))):
        require(template.count(marker) == 1, "invalid history template")
        template = template.replace(marker, value)
    return template


def _receipt(payload, pin, html):
    return dict(lane=payload["rights"]["lane"], index_sha256=pin, html_sha256=html,
                jurisdictions=len(payload["states"]) if payload["states"] else 1,
                gaps=sum(r["missing_funeral_roster"] for r in payload["states"]) if payload["states"] else None,
                summary=payload["summary"])


def _publish(output, parents, rows, provenance, *, states=None, national=None, illinois=False):
    boards.check_lane(output, illinois)
    rights = IL_RIGHTS if illinois else CORE_RIGHTS
    payload = dict(schema=SCHEMA, rights=rights, records=rows, summary=_summary(rows, illinois),
                   provenance=provenance, states=states or [], national=national)
    html = _render(payload)
    html_pin = site.digest(html)
    index = site.encoded(dict(payload, html_sha256=html_pin))
    require(max(len(html), len(index)) <= site.MAX_BYTES, "reader exceeds verification limit")
    site.new_output(output, *parents)
    site.write_new(output/"index.html", html)
    return _receipt(payload, site.write_new(output/"index.json", index), html_pin)


def build(run, sites, inspection_dir, inspection_pin, previous, previous_pin, current, current_pin, output):
    """Join the two business captures by credential key. Keep NY and EPA records at their original grains."""
    for folder in (run, sites, inspection_dir, previous, current, output):
        boards.check_lane(folder, False)
    catalog, registry = review.registry()
    require(boards.admitted({**CENSUS, **timeline.NY_SOURCE, **inspections.SOURCE}) == registry,
            "registry changed during replay")
    old, first = _capture(previous, previous_pin, previous=True)
    new, last = _capture(current, current_pin)
    require(registry == first["registry_sha256"] == last["registry_sha256"], "changed source registry")
    _check_history(first, last)
    rows = timeline.credentials(new, old, first["sources"])
    ny, ny_proof = timeline.new_york(sites)
    epa, epa_proof = inspections.read(run, inspection_dir, inspection_pin)
    rows.extend(ny)
    rows.extend(timeline.environmental(epa))
    cbp, census = _controls(sites)
    states = _states(cbp, catalog, last["sources"], rows)
    provenance = dict(registry_sha256=registry, excluded_sha256=boards.EXCLUSIONS,
                      previous=first, current=last, corporations=ny_proof, environmental=epa_proof, census=census)
    return _publish(output, (run/"facilities", run/"bulk", sites, inspection_dir, previous, current),
                    rows, provenance, states=states, national=cbp["US"])


def illinois(capture, pin, output):
    """Keep even the standalone index and its HTML derivative under L-ODBL."""
    boards.check_lane(output, True)
    rows, source = _capture(capture, pin, illinois=True)
    provenance = dict(registry_sha256=source["registry_sha256"], excluded_sha256=boards.EXCLUSIONS, current=source)
    return _publish(output, (capture,), timeline.credentials(rows), provenance, illinois=True)


def read(directory, pin):
    """Check the independent index digest, lane, current source policy and exact offline page."""
    is_il = directory.parent.name == "L-ODBL"
    boards.check_lane(directory, is_il)
    data = site.checked(directory/"index.json", pin)
    payload = site.decode(data)
    html_pin = payload.pop("html_sha256")
    source = payload["provenance"]
    require(payload["schema"] == SCHEMA and payload["rights"] == (IL_RIGHTS if is_il else CORE_RIGHTS)
            and source["excluded_sha256"] == boards.EXCLUSIONS
            and source["registry_sha256"] == boards._catalog(boards.ILLINOIS if is_il else boards.BOARDS),
            "reader terms or catalog changed")
    if is_il:
        require(set(source) == {"registry_sha256", "excluded_sha256", "current"}
                and set(source["current"]["sources"]) == {"IL"} and payload["states"] == []
                and payload["national"] is None, "mixed Illinois reader")
    else:
        require(boards.admitted({**CENSUS, **timeline.NY_SOURCE, **inspections.SOURCE}) == source["registry_sha256"]
                and all(set(source[k]["sources"]) == set(boards.BOARDS) for k in ("previous", "current"))
                and len(payload["states"]) == 51 and {s["state"] for s in payload["states"]} == site.US,
                "invalid national scope")
        _check_history(source["previous"], source["current"])
    require(payload["summary"] == _summary(payload["records"], is_il), "changed summary")
    require(site.checked(directory/"index.html", html_pin) == _render(payload), "reader content changed")
    return payload, _receipt(payload, pin, html_pin)


def _terms(r):
    yield from (r["name"], r["id"], r["code"], *r["aliases"])
    e = r["evidence"]
    if r["source"] == "6.01":
        yield from (e["city"], e["zip"], e["address"])
    elif r["source"] == "3.01":
        yield e["company"].get("county")
        for loc in e["locations"]:
            yield from (loc["location"].get("citytownname"), loc["location"].get("villagename"))
    else:
        for obs in (e, r["previous"]):
            if obs:
                for v in obs["versions"]:
                    yield from (v.get(k) for k in ("city", "county", "address", "mail_zip", "zip", "credential_id"))
                    yield from (p["source_id"] for p in v["rows"])


def select(rows, *, state=None, source=None, flag=None, identifier=None, query=None, specialties=()):
    """Search current and former labels, location fields, source IDs and credential numbers."""
    term = site.normalized(query)
    require(query is None or term, "empty search")
    wanted = set(specialties)
    require(wanted <= boards.CO_SPECIALTIES, "unrecognized specialty")
    for r in rows:
        if ((state is None or state == r["state"]) and (source is None or source == r["source"])
                and (identifier is None or identifier == r["id"]) and (flag is None or flag in r["flags"])
                and _matches(r, wanted)
                and (not term or any(term in site.normalized(v) for v in _terms(r)))):
            yield r


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="action", required=True)
    core = sub.add_parser("build")
    for name in ("run", "sites", "inspections", "previous", "current"):
        core.add_argument(name, type=Path)
        if name not in {"run", "sites"}:
            core.add_argument(name + "_pin")
    core.add_argument("output", type=Path)
    for action in ("illinois", "verify", "states", "services", "show"):
        cmd = sub.add_parser(action)
        cmd.add_argument("directory", type=Path)
        cmd.add_argument("pin")
        if action == "illinois":
            cmd.add_argument("output", type=Path)
        if action in {"states", "show"}:
            cmd.add_argument("--state", choices=sorted(site.US))
        if action in {"services", "show"}:
            cmd.add_argument("--specialty", action="append", choices=sorted(boards.CO_SPECIALTIES), default=[])
        if action == "show":
            for key in ("source", "flag", "id", "query"):
                cmd.add_argument("--" + key)
    a = parser.parse_args()
    try:
        if a.action == "build":
            results = [build(a.run, a.sites, a.inspections, a.inspections_pin, a.previous, a.previous_pin,
                             a.current, a.current_pin, a.output)]
        elif a.action == "illinois":
            results = [illinois(a.directory, a.pin, a.output)]
        else:
            payload, receipt = read(a.directory, a.pin)
            if a.action == "verify":
                results = [receipt]
            elif a.action == "states":
                require(payload["states"], "no national controls in the separate Illinois reader")
                results = (s for s in payload["states"] if not a.state or s["state"] == a.state)
            elif a.action == "services":
                results = [services(payload["records"], a.specialty)]
            else:
                results = select(payload["records"], state=a.state, source=a.source, flag=a.flag,
                                 identifier=a.id, query=a.query, specialties=a.specialty)
        for item in results:
            sys.stdout.buffer.write(site.encoded(item))
    except (ValueError, OSError, TypeError, AttributeError, KeyError, IndexError, csv.Error, zipfile.BadZipFile) as exc:
        parser.error(str(exc) if type(exc) is ValueError else f"invalid history input ({type(exc).__name__})")


if __name__ == "__main__":
    main()
