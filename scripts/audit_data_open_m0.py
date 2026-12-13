#!/usr/bin/env python3
"""audit:data-open-m0 verifier for BD-062 (fdc-program-upi.1.64): the Data OPENs due in M0.

Python 3.11+ stdlib plus `b3sum`. Audits, never rules. Checks the dated record
`planning/audits/data-open-m0-2026-12-02.toml`:

  1. The record's BLAKE3 re-derives against its `.b3` sidecar.
  2. Header: bead, audit name, ruler, ruler basis, scope, M0 start.
  3. Exactly OPEN-DATA-1, -2, -3, -6, -7, -9, each once.
  4. Each item: an ISO date (an item that states a default must carry one), a `due` that re-derives from the
     register's due token against the M0 start, date <= due, substantive fields, `kind` ruling |
     fail-closed-default (a fail-closed ruling equals its default), a default equal to the register row's default,
     the agent-prepared input marked `prepared`, and pinned source rows whose BLAKE3 re-derives.
  5. Live checks per item against registries/ and crates/ (see item_checks). A gap the live code does not close is
     reported as an OPEN FINDING (not a pass, not a failure) and must be recorded in the item as `enforcement_gap`.
  6. A ruling that changes a plan default must not leave an already-closed consumer bead un-rerun.
  7. Planted negatives: each mutation of the live record, or of the scanned tree held in memory (nothing is ever
     written into the repo), must fail with its expected code.

Writes JSONL (no personal data) to `target/test-logs/data-open-m0.jsonl`.
"""

from __future__ import annotations

import argparse
import copy
import datetime as dt
import functools
import json
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

BEAD_ID = "fdc-program-upi.1.64"
AUDIT_NAME = "audit:data-open-m0"
REQUIRED_ITEMS = ("OPEN-DATA-1", "OPEN-DATA-2", "OPEN-DATA-3", "OPEN-DATA-6", "OPEN-DATA-7", "OPEN-DATA-9")
KINDS = ("ruling", "fail-closed-default")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
PLACEHOLDER_RE = re.compile(r"^\s*(?:|tbd|todo|tbc|n/?a|none|\?+|-+|pending|to be (?:decided|ruled))\s*\.?\s*$", re.I)
OPENING_RE = re.compile(
    r"\b(?:enable|open|allow|permit)s?\b[^.]{0,40}\b(?:real deployment|external distribution|reserved act)",
    re.I,
)
DUE_RE = re.compile(r"M0\s+(wk|mo)\.?\s*(\d+)", re.I)
SCAN_ROOTS = ("registries", "crates", "closures", "xtask")
SCAN_SUFFIXES = {".rs", ".toml", ".json", ".yml", ".yaml", ".md"}
STORAGE_1_9_RES = (
    re.compile(r"Suppressed\s*\{\s*lo:\s*1\s*,\s*hi:\s*9\b"),
    re.compile(r"SUPPRESSED_LO\s*:\s*u64\s*=\s*1\s*;"),
    re.compile(r"\[\s*1\s*,\s*9\s*\]"),
    re.compile(r"\blo\s*=\s*1\b[^\n]*\bhi\s*=\s*9\b"),
)
EXTERNAL_SINKS = {"public_release", "upstream_patch", "fa_outbox", "fixture", "log", "error_text"}
OLD_DFS_RETIRES = dt.date(2027, 1, 26)


@functools.lru_cache(maxsize=256)
def b3_bytes(data: bytes) -> str:
    exe = shutil.which("b3sum")
    if exe is None:
        raise RuntimeError("b3sum not found on PATH")
    out = subprocess.run([exe, "--no-names"], input=data, capture_output=True, check=True, timeout=30).stdout
    digest = out.decode().strip()
    if not HEX64_RE.match(digest):
        raise RuntimeError(f"unexpected b3sum output: {digest!r}")
    return digest


def bead_statuses(beads_jsonl: Path) -> dict[str, str]:
    statuses: dict[str, str] = {}
    if beads_jsonl.is_file():
        for line in beads_jsonl.read_text(encoding="utf-8").splitlines():
            if line.strip():
                o = json.loads(line)
                statuses[o["id"]] = o.get("status", "?")
    return statuses


def blank(v: Any) -> bool:
    return not isinstance(v, str) or PLACEHOLDER_RE.match(v) is not None


def norm(s: str) -> str:
    return re.sub(r"\s+", " ", s.replace("`", "")).strip().rstrip(".").casefold()


def add_months(d: dt.date, n: int) -> dt.date:
    y, m = divmod(d.month - 1 + n, 12)
    y, m = d.year + y, m + 1
    last = (dt.date(y + (m == 12), m % 12 + 1, 1) - dt.timedelta(days=1)).day
    return dt.date(y, m, min(d.day, last))


def resolve_due(token: str, start: dt.date) -> dt.date | None:
    m = DUE_RE.search(token)
    if not m:
        return None
    n = int(m.group(2))
    return start + dt.timedelta(days=7 * n) if m.group(1).lower() == "wk" else add_months(start, n)


def load_context(repo: Path) -> dict[str, Any]:
    """Everything the live checks read, held in memory so planted negatives can mutate a copy."""
    files: dict[str, str] = {}
    for root in SCAN_ROOTS:
        base = repo / root
        if not base.is_dir():
            continue
        for p in sorted(base.rglob("*")):
            if p.is_file() and p.suffix in SCAN_SUFFIXES and "target" not in p.relative_to(repo).parts:
                try:
                    if p.stat().st_size <= 4_000_000:
                        files[p.relative_to(repo).as_posix()] = p.read_text(encoding="utf-8", errors="ignore")
                except OSError:
                    pass
    sources = tomllib.loads((repo / "registries/sources.toml").read_text(encoding="utf-8")).get("source", [])
    matrix = tomllib.loads((repo / "registries/lane_sink_matrix.toml").read_text(encoding="utf-8")).get("cell", [])
    return {"files": files, "sources": {s["id"]: s for s in sources}, "cells": matrix}


@functools.lru_cache(maxsize=2048)
def storage_violations(path: str, text: str) -> tuple[str, ...]:
    """Reuse unchanged file scans across plants. Mutations change the cache key."""
    return tuple(
        f"{path}: {ln.strip()[:80]}" for ln in text.splitlines()
        if not ln.lstrip().startswith(("//", "#")) and any(r.search(ln) for r in STORAGE_1_9_RES)
    )


def audit(rec: dict[str, Any], repo: Path, statuses: dict[str, str], ctx: dict[str, Any]) -> tuple[list[tuple[str, str]], list[tuple[str, str]]]:
    """Structural and semantic checks on a parsed record. Returns (failures, open findings)."""
    f: list[tuple[str, str]] = []
    findings: list[tuple[str, str]] = []
    if rec.get("bead") != BEAD_ID:
        f.append(("wrong_bead", f"bead={rec.get('bead')!r}"))
    if rec.get("audit") != AUDIT_NAME:
        f.append(("wrong_audit", f"audit={rec.get('audit')!r}"))
    if blank(rec.get("ruler")):
        f.append(("missing_ruler", "ruler is blank"))
    if blank(rec.get("ruler_basis")):
        f.append(("missing_ruler_basis", "ruler_basis is blank"))
    if blank(rec.get("scope")) or OPENING_RE.search(rec.get("scope", "")) and "no ruling" not in rec.get("scope", "").casefold():
        f.append(("scope_opens", "scope line missing or opens distribution/Real/reserved acts"))
    try:
        start = dt.date.fromisoformat(rec.get("m0_start", ""))
    except (TypeError, ValueError):
        start = None
        f.append(("bad_m0_start", f"m0_start={rec.get('m0_start')!r}"))
    if blank(rec.get("m0_start_basis")):
        f.append(("missing_m0_start_basis", "m0_start_basis is blank"))

    items = rec.get("item", [])
    ids = [it.get("id") for it in items]
    for req in REQUIRED_ITEMS:
        if ids.count(req) == 0:
            f.append(("missing_item", req))
        elif ids.count(req) > 1:
            f.append(("duplicate_item", req))
    for extra in sorted(set(i for i in ids if i not in REQUIRED_ITEMS), key=str):
        f.append(("unexpected_item", str(extra)))

    for it in items:
        iid = it.get("id", "?")
        d_item: dt.date | None = None
        try:
            d_item = dt.date.fromisoformat(it.get("date", ""))
        except (TypeError, ValueError):
            f.append(("bad_date", f"{iid}: date={it.get('date')!r}"))
            if not blank(it.get("default")):
                f.append(("default_without_date", f"{iid}: states a default but carries no valid date"))
        for key in ("ruling", "rationale", "question", "impact", "detail"):
            if key in ("detail",) and it.get("kind") != "fail-closed-default" and key not in it:
                continue
            if blank(it.get(key)):
                f.append((f"blank_{key}", iid))
        if it.get("prepared_status") != "prepared" or blank(it.get("prepared_by")):
            f.append(("prepared_unmarked", f"{iid}: prepared_status={it.get('prepared_status')!r}"))
        opts = it.get("options")
        if not isinstance(opts, list) or len(opts) < 2 or any(blank(o) for o in opts) or blank(it.get("default")):
            f.append(("prepared_incomplete", f"{iid}: options/default missing"))
        kind = it.get("kind")
        if kind not in KINDS:
            f.append(("bad_kind", f"{iid}: kind={kind!r}"))
        elif kind == "fail-closed-default" and isinstance(it.get("ruling"), str) and isinstance(it.get("default"), str):
            if norm(it["ruling"]) != norm(it["default"]):
                f.append(("fail_closed_mismatch", f"{iid}: ruling differs from the register default"))
        if isinstance(it.get("ruling"), str) and OPENING_RE.search(it["ruling"]):
            f.append(("ruling_opens", iid))

        sources = it.get("source", [])
        if not sources:
            f.append(("missing_source", iid))
        register_defaults: list[str] = []
        due_dates: list[dt.date] = []
        for src in sources:
            path = repo / src.get("path", "")
            if not path.is_file():
                f.append(("source_missing_file", f"{iid}: {src.get('path')}"))
                continue
            rows = [ln for ln in path.read_text(encoding="utf-8").splitlines() if ln.startswith(src.get("row_match", "\0"))]
            if len(rows) != 1:
                f.append(("source_row_not_unique", f"{iid}: {len(rows)} rows match {src.get('row_match')!r}"))
                continue
            if b3_bytes(rows[0].encode("utf-8")) != src.get("row_blake3"):
                f.append(("source_row_drift", f"{iid}: {src.get('path')} row digest differs"))
            cells = rows[0].split("|")
            if src.get("path", "").endswith(("P6_lead.md", "P5B.md")) and len(cells) >= 6:
                register_defaults.append(norm(cells[4]))
                if start is not None and (d := resolve_due(cells[3], start)) is not None:
                    due_dates.append(d)

        # Default and due-date checks.
        if isinstance(it.get("default"), str) and register_defaults and norm(it["default"]) not in register_defaults:
            f.append(("default_not_register", f"{iid}: default {it['default']!r} is in no pinned register row"))
        due: dt.date | None = None
        try:
            due = dt.date.fromisoformat(it.get("due", ""))
        except (TypeError, ValueError):
            f.append(("missing_due", f"{iid}: due={it.get('due')!r}"))
        if due is not None:
            if due_dates and due not in due_dates:
                f.append(("due_mismatch", f"{iid}: due {due} != register due {sorted(set(due_dates))}"))
            if not due_dates and start is not None:
                f.append(("due_unresolved", f"{iid}: no pinned register row carries an M0 due token"))
            if d_item is not None and d_item > due:
                f.append(("date_after_due", f"{iid}: record date {d_item} is after due {due}"))

        changes_default = kind == "ruling" and isinstance(it.get("ruling"), str) and isinstance(it.get("default"), str) \
            and norm(it["ruling"]) != norm(it["default"])
        for c in it.get("consumers", []):
            st = statuses.get(c)
            if st is None:
                f.append(("unknown_consumer", f"{iid}: {c}"))
            elif st == "closed" and changes_default:
                log = it.get("rerun_log")
                if not log or not (repo / log).is_file():
                    f.append(("consumer_closed_without_rerun", f"{iid}: {c} closed; ruling changes the default"))
        if not it.get("consumers"):
            f.append(("missing_consumers", iid))

        fi, fd = item_checks(it, repo, ctx)
        f.extend(fi)
        findings.extend(fd)
    return f, findings


def item_checks(it: dict[str, Any], repo: Path, ctx: dict[str, Any]) -> tuple[list[tuple[str, str]], list[tuple[str, str]]]:
    f: list[tuple[str, str]] = []
    findings: list[tuple[str, str]] = []
    iid = it.get("id")
    ruling = it.get("ruling") if isinstance(it.get("ruling"), str) else ""
    detail = it.get("detail") if isinstance(it.get("detail"), str) else ""
    files: dict[str, str] = ctx["files"]
    sources: dict[str, dict[str, Any]] = ctx["sources"]
    cells: list[dict[str, Any]] = ctx["cells"]

    if iid == "OPEN-DATA-1":
        count = files.get("crates/fdcare-core/src/count.rs", "")
        if not re.search(r"WONDER_SUPPRESSED_LO\s*:\s*u64\s*=\s*0\s*;", count) or not re.search(r"WONDER_SUPPRESSED_HI\s*:\s*u64\s*=\s*9\s*;", count):
            f.append(("data1_code_interval", "crates/fdcare-core/src/count.rs does not define the WONDER interval as [0, 9]"))
        gen = files.get("crates/fdcare-sealer/src/decedent_gen.rs", "")
        if "INV-SUP-2" not in gen or "[0, 9]" not in gen:
            f.append(("data1_sealer_interval", "decedent_gen.rs does not carry INV-SUP-2 with [0, 9]"))
        fw = files.get("crates/fdcare-core/src/rights/firewall.rs", "")
        if "lo: 0, hi: 9" not in fw:
            f.append(("data1_firewall_interval", "firewall.rs does not guard the { lo: 0, hi: 9 } interval"))
        hits = []
        for path, text in files.items():
            if not path.endswith((".rs", ".toml")):
                continue
            hits.extend(storage_violations(path, text))
        if hits:
            f.append(("data1_storage_1_9", "a [1, 9] WONDER storage interval is encoded: " + "; ".join(hits[:3])))
        if it.get("stored_interval") != [0, 9] or it.get("stated_support") != [1, 9]:
            f.append(("data1_record_interval", "record must store [0, 9] and keep [1, 9] as stated support"))
        if "[0, 9]" not in ruling or "support apart" not in ruling.casefold():
            f.append(("data1_ruling", "ruling must state [0, 9] and support apart"))
        if "per edition" not in detail.casefold():
            f.append(("data1_terms_per_edition", "detail must record the form's terms per edition"))
    elif iid == "OPEN-DATA-2":
        n103 = sources.get("1.03", {}).get("name", "")
        if "archived 2026-11-18" not in n103:
            f.append(("data2_vsrr_archive", "source 1.03's name does not record the 2026-11-18 archive"))
        s104 = sources.get("1.04", {})
        if s104.get("access") != "dashboard" or s104.get("verification") != "P":
            f.append(("data2_viser", "source 1.04 must be access 'dashboard', verification 'P'"))
        for sid in ("1.01", "1.02"):
            s = sources.get(sid, {})
            if s.get("tier") != "T1" or s.get("disposition") != "Admitted":
                f.append(("data2_wonder_rows", f"source {sid} is not T1 Admitted"))
        if any("delphi" in json.dumps(s).casefold() for s in sources.values()):
            f.append(("data2_delphi_adopted", "a registry source row names the Delphi archive"))
        low = ruling.casefold()
        if "national api" not in low or "county tsv" not in low:
            f.append(("data2_ruling", "ruling must name the national API and monthly county TSVs"))
        for token in ("2026-11-18", "2023-09-27", "not adopted", "not a fetch source"):
            if token not in detail:
                f.append(("data2_detail", f"detail lacks {token!r}"))
    elif iid == "OPEN-DATA-3":
        if sources.get("4.14", {}).get("tier") != "T1":
            f.append(("data3_tier", "source 4.14 is not tier T1"))
        ref = repo / it.get("reaffirms", "")
        row = ""
        if ref.is_file():
            row = next((ln for ln in ref.read_text(encoding="utf-8").splitlines() if ln.startswith("| 25 | OPEN-DATA-3:")), "")
        if "THC is T1 internal" not in row or "quarantine is withdrawn" not in row:
            f.append(("data3_lead_ruling", "LEAD_RULINGS.md row 25 does not rule THC T1 internal and withdraw the quarantine"))
        low = ruling.casefold()
        if "internal" not in low or "no export" not in low or "260" not in ruling:
            f.append(("data3_ruling", "ruling must state T1 internal use, no export, 260"))
        if "guard_260_terms_unconfirmed" not in files.get("crates/fdcare-core/src/rights/firewall.rs", ""):
            f.append(("data3_guard_missing", "firewall.rs has no guard_260_terms_unconfirmed"))
        raw = next((c for c in cells if c.get("id") == "cell-L-CORE-fixture-raw-ingest"), None)
        if raw is None or raw.get("refusal") != 260 or raw.get("verdict") != "forbidden" or "THC 4.14" not in raw.get("gap_note", ""):
            f.append(("data3_fixture_cell", "cell-L-CORE-fixture-raw-ingest must be forbidden (260) and name THC 4.14"))
        export = [c for c in cells if c.get("class") == "L-CORE" and c.get("sink") in ("public_release", "upstream_patch")]
        if not export or any(c.get("verdict") != "forbidden" for c in export):
            f.append(("data3_export_open", "an L-CORE public_release or upstream_patch cell is not forbidden"))
        codes = sorted({c.get("refusal") for c in export})
        if len(export) != 8 or codes != [259]:
            f.append(("data3_distribution", "the eight external L-CORE cells must retain ODR-07 refusal 259"))
        if blank(it.get("enforcement_gap")):
            f.append(("data3_gap_unrecorded", "the historical audit must retain the original 259-only finding"))
        if sources.get("4.14", {}).get("export_terms") != "Unconfirmed":
            f.append(("data3_enforcement_gap", "4.14 requires unconfirmed export terms independently of ODR-07"))
        result = ctx.get("source_terms")
        if result is None:
            findings.append(("data3_runtime_unverified", "run with --xtask PATH to exercise the source and distribution guards"))
        elif not isinstance(result, dict) or result != {
            "source": "4.14", "registry_digest": ctx["sources_digest"], "terms_260": 96, "distribution_259": 24,
        }:
            f.append(("data3_runtime", "source, joined labels or closed distribution failed verification"))
    elif iid == "OPEN-DATA-6":
        if "funeral, cemetery and consumer services" not in sources.get("3.11", {}).get("name", "").casefold():
            f.append(("data6_source_row", "source 3.11 is not the FL DFS Division of Funeral, Cemetery and Consumer Services row"))
        url = it.get("replacement_url", "")
        u = urlparse(url) if isinstance(url, str) else urlparse("")
        if u.scheme != "https" or (u.hostname or "") != "fccslicenseesearch.myfloridacfo.gov":
            f.append(("data6_url", f"replacement_url {url!r} is not an https fccslicenseesearch.MyFloridaCFO.gov URL"))
        if isinstance(url, str) and url not in ruling:
            f.append(("data6_ruling_url", "ruling does not pin the replacement URL"))
        for key in ("replacement_page_title", "old_url", "old_page_heading"):
            if blank(it.get(key)):
                f.append(("data6_observation", f"{key} is blank"))
        try:
            got = dt.date.fromisoformat(it.get("retrieved", ""))
            if got > dt.date.fromisoformat(it.get("date", "")):
                f.append(("data6_retrieved_after_record", "retrieved is after the record date"))
        except (TypeError, ValueError):
            f.append(("data6_retrieved", f"retrieved={it.get('retrieved')!r}"))
        if it.get("automated_access") is not False or "no automated scraping" not in ruling.casefold() or "manual checks only" not in ruling.casefold():
            f.append(("data6_automated", "the lookup must be manual checks only with no automated scraping"))
        try:
            rc = dt.date.fromisoformat(it.get("recheck_due", ""))
            if rc >= OLD_DFS_RETIRES or rc < dt.date.fromisoformat(it.get("date", "")):
                f.append(("data6_recheck", f"recheck_due {rc} must fall in [record date, {OLD_DFS_RETIRES})"))
        except (TypeError, ValueError):
            f.append(("data6_recheck", f"recheck_due={it.get('recheck_due')!r}"))
        if it.get("old_url_retires") != OLD_DFS_RETIRES.isoformat() or it.get("state_on_retirement") != "Moved" or "`Moved`" not in ruling:
            f.append(("data6_moved_state", "retirement must be 2027-01-26 and enter the `Moved` state"))
        for path, text in files.items():
            if path.endswith(".rs") and "myfloridacfo" in text.casefold():
                f.append(("data6_scraper", f"{path} references myfloridacfo: no automated lookup is admitted"))
    elif iid == "OPEN-DATA-7":
        if not sources.get("5.04", {}).get("name", "").startswith("USGS Water Data OGC API"):
            f.append(("data7_source_row", "source 5.04 is not 'USGS Water Data OGC API'"))
        banned = it.get("banned_host", "")
        if banned != "waterservices.usgs.gov":
            f.append(("data7_banned_host", f"banned_host={banned!r}"))
        refs = [p for p, t in files.items() if "waterservices.usgs.gov" in t.casefold()]
        if refs:
            f.append(("data7_legacy_host", "legacy host referenced in: " + ", ".join(refs[:3])))
    elif iid == "OPEN-DATA-9":
        internal = it.get("allowed_internal_sinks")
        if not isinstance(internal, list) or not internal or set(internal) & EXTERNAL_SINKS:
            f.append(("data9_record_external", "allowed_internal_sinks must be non-empty and name no external or export sink"))
            internal = internal if isinstance(internal, list) else []
        lsup = [c for c in cells if c.get("class") == "L-SUP"]
        if not lsup:
            f.append(("data9_no_lsup", "no L-SUP cells in the matrix"))
        for c in lsup:
            if c.get("verdict") == "allowed":
                if c.get("sink") in EXTERNAL_SINKS or c.get("sink") not in internal:
                    f.append(("data9_external_allowed", f"L-SUP cell {c.get('id')} is allowed at sink {c.get('sink')}, outside calibration/internal reads"))
                elif c.get("path") != "read" or c.get("encoding") != "derived":
                    f.append(("data9_external_allowed", f"L-SUP cell {c.get('id')} allows {c.get('encoding')} {c.get('path')}, not a derived internal read"))
    return f, findings


def planted(rec: dict[str, Any], raw: bytes, statuses: dict[str, str], ctx: dict[str, Any]) -> list[tuple[str, str, Any, dict[str, str], dict[str, Any]]]:
    """(name, expected failure code, mutated record or bytes, statuses, context) per planted negative."""
    out: list[tuple[str, str, Any, dict[str, str], dict[str, Any]]] = []

    def item(r: dict[str, Any], iid: str) -> dict[str, Any]:
        return next(it for it in r["item"] if it["id"] == iid)

    def mut(name: str, code: str, fn, st: dict[str, str] | None = None) -> None:
        r = copy.deepcopy(rec)
        fn(r)
        out.append((name, code, r, st if st is not None else statuses, ctx))

    def mut_ctx(name: str, code: str, fn) -> None:
        c = copy.deepcopy(ctx)
        fn(c)
        out.append((name, code, copy.deepcopy(rec), statuses, c))

    mut("missing_item", "missing_item", lambda r: r.update(item=[it for it in r["item"] if it["id"] != "OPEN-DATA-7"]))
    mut("duplicate_item", "duplicate_item", lambda r: r["item"].append(copy.deepcopy(r["item"][0])))
    mut("default_without_date", "default_without_date", lambda r: item(r, "OPEN-DATA-7").pop("date"))
    mut("bad_date", "bad_date", lambda r: item(r, "OPEN-DATA-1").update(date="2026-13-40"))
    mut("missing_due", "missing_due", lambda r: item(r, "OPEN-DATA-9").pop("due"))
    mut("date_after_due", "date_after_due", lambda r: item(r, "OPEN-DATA-9").update(date="2026-12-30"))
    mut("due_mismatch", "due_mismatch", lambda r: item(r, "OPEN-DATA-1").update(due="2027-02-28"))
    mut("blank_ruling", "blank_ruling", lambda r: item(r, "OPEN-DATA-2").update(ruling="  "))
    mut("tbd_ruling", "blank_ruling", lambda r: item(r, "OPEN-DATA-3").update(ruling="TBD"))
    mut("missing_source", "missing_source", lambda r: item(r, "OPEN-DATA-6").update(source=[]))
    mut("source_row_drift", "source_row_drift", lambda r: item(r, "OPEN-DATA-9")["source"][0].update(row_blake3="0" * 64))
    mut("prepared_marked_performed", "prepared_unmarked", lambda r: item(r, "OPEN-DATA-1").update(prepared_status="performed"))
    mut("fail_closed_mismatch", "fail_closed_mismatch", lambda r: item(r, "OPEN-DATA-7").update(ruling="OGC API host preferred; legacy tolerated"))
    mut("default_not_register", "default_not_register", lambda r: item(r, "OPEN-DATA-9").update(default="Calibration and public release"))
    mut("ruling_opens_real", "ruling_opens", lambda r: item(r, "OPEN-DATA-2").update(ruling="National API + TSVs; enables Real deployment"))
    mut("data1_ruling_narrows", "data1_record_interval", lambda r: item(r, "OPEN-DATA-1").update(stored_interval=[1, 9]))
    mut("data2_viser_fetched", "data2_ruling", lambda r: item(r, "OPEN-DATA-2").update(ruling="ViSER dashboard fetch"))
    mut("data3_gap_unrecorded", "data3_gap_unrecorded", lambda r: item(r, "OPEN-DATA-3").pop("enforcement_gap"))
    mut("data6_scrape_admitted", "data6_automated", lambda r: item(r, "OPEN-DATA-6").update(automated_access=True))
    mut("data6_foreign_url", "data6_url", lambda r: item(r, "OPEN-DATA-6").update(replacement_url="https://example.com/licensee-search"))
    mut("data6_recheck_late", "data6_recheck", lambda r: item(r, "OPEN-DATA-6").update(recheck_due="2027-01-27"))
    closed = dict(statuses)
    closed["fdc-program-upi.1.96"] = "closed"
    mut("consumer_closed_without_rerun", "consumer_closed_without_rerun", lambda r: None, closed)

    def plant_host(c: dict[str, Any]) -> None:
        c["files"]["crates/fdcare-ingest/src/planted.rs"] = 'const URL: &str = "https://waterservices.usgs.gov/nwis/gwlevels/";\n'

    def plant_1_9(c: dict[str, Any]) -> None:
        c["files"]["crates/fdcare-core/src/planted.rs"] = "const C: CountCell = CountCell::Suppressed { lo: 1, hi: 9 };\n"

    def plant_lsup(c: dict[str, Any]) -> None:
        for cell in c["cells"]:
            if cell.get("id") == "cell-L-SUP-public_release-derived-read":
                cell["verdict"] = "allowed"

    mut_ctx("planted_waterservices_reference", "data7_legacy_host", plant_host)
    mut_ctx("planted_1_9_storage_interval", "data1_storage_1_9", plant_1_9)
    mut_ctx("unrejected_test_interval", "data1_storage_1_9", lambda c: c["files"].update({
        "crates/example/tests/count.rs": "#[test]\nfn bad() {\n    cell.count = CountCell::Suppressed { lo: 1, hi: 9 };\n"
        "    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 251);\n}\n"
    }))
    mut_ctx("planted_lsup_public_release_allowed", "data9_external_allowed", plant_lsup)
    mut_ctx("planted_wonder_interval_changed", "data1_code_interval",
            lambda c: c["files"].update({"crates/fdcare-core/src/count.rs": c["files"]["crates/fdcare-core/src/count.rs"].replace("WONDER_SUPPRESSED_LO: u64 = 0;", "WONDER_SUPPRESSED_LO: u64 = 1;")}))
    mut_ctx("planted_thc_tier_changed", "data3_tier", lambda c: c["sources"]["4.14"].update(tier="T2"))
    mut_ctx("thc_259_only", "data3_enforcement_gap", lambda c: c["sources"]["4.14"].pop("export_terms", None))
    mut_ctx("thc_terms_promoted", "data3_enforcement_gap", lambda c: c["sources"]["4.14"].update(export_terms="Confirmed"))
    mut_ctx("thc_no_join_checks", "data3_runtime", lambda c: c.update(source_terms={
        "source": "4.14", "registry_digest": c["sources_digest"], "terms_260": 32, "distribution_259": 24,
    }))
    mut_ctx("thc_global_rule_replaced", "data3_distribution", lambda c: [
        cell.update(refusal=260) for cell in c["cells"]
        if cell.get("class") == "L-CORE" and cell.get("sink") == "public_release"
    ])
    mut_ctx("planted_ogc_row_renamed", "data7_source_row", lambda c: c["sources"]["5.04"].update(name="USGS WaterServices"))
    mut_ctx("planted_viser_fetchable", "data2_viser", lambda c: c["sources"]["1.04"].update(access="Socrata"))
    tampered = raw.replace(b"2026-12-13", b"2026-12-14", 1)
    out.append(("record_tamper", "digest_mismatch", tampered, statuses, ctx))
    return out


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    ap = argparse.ArgumentParser(description="Verify the BD-062 audit:data-open-m0 record and its planted negatives.")
    ap.add_argument("--record", type=Path, default=repo / "planning/audits/data-open-m0-2026-12-02.toml")
    ap.add_argument("--log", type=Path, default=repo / "target/test-logs/data-open-m0.jsonl")
    ap.add_argument("--xtask", type=Path, help="Run the compiled source-terms check against this repository")
    ap.add_argument("--write-sidecar", action="store_true", help="(re)pin the record's BLAKE3 in its .b3 sidecar")
    args = ap.parse_args()
    sidecar = args.record.with_name(args.record.name + ".b3")
    raw = args.record.read_bytes()
    digest = b3_bytes(raw)
    if args.write_sidecar:
        sidecar.write_text(f"{digest}  {args.record.name}\n", encoding="utf-8")
        print(f"pinned {digest} -> {sidecar}")
        return 0

    statuses = bead_statuses(repo / ".beads/issues.jsonl")
    rec = tomllib.loads(raw.decode("utf-8"))
    ctx = load_context(repo)
    ctx["sources_digest"] = tomllib.loads(ctx["files"]["registries/sources.toml"])["meta"]["digest"]
    if args.xtask is not None:
        try:
            check = subprocess.run(
                [str(args.xtask.resolve(strict=True)), "verify-firewall", "--source-terms", "4.14"],
                cwd=repo, capture_output=True, check=True, timeout=60,
            )
            ctx["source_terms"] = json.loads(check.stdout) or {}
        except (OSError, subprocess.SubprocessError, ValueError) as exc:
            ap.error(f"source-terms execution failed ({type(exc).__name__})")
    pinned = sidecar.read_text(encoding="utf-8").split()[0] if sidecar.is_file() else None
    now = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    live, findings = audit(rec, repo, statuses, ctx)
    if pinned != digest:
        live.insert(0, ("digest_mismatch", f"sidecar={pinned} actual={digest}"))
    entries: list[dict[str, Any]] = [{
        "bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "check": "live_record", "kind": "positive",
        "record_blake3": digest, "items": [it.get("id") for it in rec.get("item", [])],
        "status": "pass" if not live else "fail", "failures": [c for c, _ in live],
        "detail": "; ".join(f"{c}: {d}" for c, d in live),
    }]
    if args.xtask is not None:
        entries[0]["source_terms"] = ctx["source_terms"]
        entries[0]["xtask_blake3"] = b3_bytes(args.xtask.read_bytes())
    for code, detail in findings:
        entries.append({"bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "check": f"finding:{code}", "kind": "open_finding",
                        "status": "open", "detail": detail})

    for name, code, case, st, cctx in planted(rec, raw, statuses, ctx):
        if isinstance(case, bytes):
            got = [("digest_mismatch", "")] if b3_bytes(case) != pinned else []
        else:
            got = audit(case, repo, st, cctx)[0]
        codes = [c for c, _ in got]
        entries.append({
            "bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "check": f"planted:{name}", "kind": "negative",
            "expected": code, "observed": codes, "status": "pass" if code in codes else "fail",
        })

    neg = [e for e in entries if e["kind"] == "negative"]
    neg_ok = sum(e["status"] == "pass" for e in neg)
    ok = not live and neg_ok == len(neg)
    entries.append({"bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "summary": True, "live_pass": not live,
                    "planted_passed": neg_ok, "planted_total": len(neg), "open_findings": [c for c, _ in findings],
                    "record_blake3": digest, "status": "pass" if ok else "fail"})
    args.log.parent.mkdir(parents=True, exist_ok=True)
    args.log.write_text("".join(json.dumps(e, sort_keys=True) + "\n" for e in entries), encoding="utf-8")

    for code, detail in findings:
        print(f"OPEN FINDING {code}: {detail}")
    if not ok:
        print(f"FAIL {AUDIT_NAME}: live={'pass' if not live else live} planted={neg_ok}/{len(neg)} log={args.log}", file=sys.stderr)
        for e in neg:
            if e["status"] == "fail":
                print(f"  - {e['check']}: expected {e['expected']}, observed {e['observed']}", file=sys.stderr)
        return 1
    print(f"PASS {AUDIT_NAME}: blake3={digest} items={','.join(REQUIRED_ITEMS)} planted={neg_ok}/{len(neg)} "
          f"open_findings={len(findings)} log={args.log}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
