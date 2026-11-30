#!/usr/bin/env python3
"""audit:owner-m0 verifier for BD-018 (fdc-program-upi.1.19).

Runs without Cargo using Python 3 stdlib + `b3sum`.
Does not rule or modify the human/owner ruling record; strictly audits:
  1. The dated owner record `planning/audits/owner-m0-2026-11-29.md` exists,
     is non-empty, and its BLAKE3 re-derives via `b3sum` against the stored
     sidecar digest `planning/audits/owner-m0-2026-11-29.md.b3`.
  2. Ruling authority (`Ruled by` / `Signed by` / `Authority`) and an ISO
     calendar date (`YYYY-MM-DD`) are present and non-blank.
  3. `OPEN-SUB-4` and `OPEN-DEMAND-1` (plus any additional OPEN-* rows in the
     rulings table, such as `OPEN-SUB-5`) each carry a non-blank, substantive
     ruling.
  4. `ODR-01` and `ODR-07` are explicitly cited as in force (not reopened or
     overturned).
  5. No ruling or scope line opens or enables external distribution,
     external binary release, non-empty `distribution_targets.toml`, Real
     deployment, or agent performance of reserved acts.
  6. Planted negatives (blank answer, TBD answer, missing OPEN id, missing/
     blank ruling authority, missing date, missing ODR-01/ODR-07, tampered
     BLAKE3 digest, ruling opening external distribution, ruling enabling
     Real deployment, ruling populating distribution_targets) all fail the
     audit with the expected error code.

Writes structured JSONL (no personal data) to `target/test-logs/owner-m0.jsonl`.
"""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Any

BEAD_ID = "fdc-program-upi.1.19"
AUDIT_NAME = "audit:owner-m0"
REQUIRED_OPEN_IDS = ("OPEN-SUB-4", "OPEN-DEMAND-1")
REQUIRED_ODR_IDS = ("ODR-01", "ODR-07")

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
DATE_LINE_RE = re.compile(r"^-\s+\*\*Date:\*\*\s*(.*)$", re.IGNORECASE)
ISO_DATE_RE = re.compile(r"\b(\d{4}-\d{2}-\d{2})\b")
AUTHORITY_LINE_RE = re.compile(
    r"^-\s+\*\*(?:Ruled by|Signed by|Authority|Owner signature):\*\*\s*(.*)$",
    re.IGNORECASE,
)
BEAD_LINE_RE = re.compile(r"^-\s+\*\*Bead:\*\*\s*(.*)$", re.IGNORECASE)

PLACEHOLDER_ANSWERS = frozenset(
    {
        "",
        "-",
        "--",
        "—",
        "–",
        "tbd",
        "todo",
        "pending",
        "unanswered",
        "none",
        "n/a",
        "na",
        "<blank>",
        "<tbd>",
        "<unsigned>",
        "unsigned",
    }
)

# Negative cues that clearly negate an otherwise forbidden phrase within the same clause.
NEGATION_CUES_RE = re.compile(
    r"\b(?:none\s+of\b|no\s+|not\s+|never\s+|neither\s+|nor\s+|without\s+|"
    r"stays?\s+empty|remains?\s+empty|closed\b|prohibited\b|forbidden\b|"
    r"unopened\b|nothing\s+is\s+released|does\s+not\s+open|do\s+not\s+open|"
    r"cannot\s+open|refuses?\b|rejected\b)",
    re.IGNORECASE,
)

# Affirmative phrases attempting to open external distribution / Real deployment / reserved acts.
FORBIDDEN_PATTERNS: tuple[tuple[str, re.Pattern[str]], ...] = (
    (
        "opens_external_distribution",
        re.compile(
            r"\b(?:opens?|enables?|allows?|permits?|authorizes?|approves?|"
            r"admits?|turns?\s+on|activates?)\b[^.;\n]{0,60}\b(?:"
            r"external\s+(?:distribution|release)|distribution\s+targets?|"
            r"public\s+binary\s+release|external\s+binary\s+release)\b",
            re.IGNORECASE,
        ),
    ),
    (
        "populates_distribution_targets",
        re.compile(
            r"\b(?:populates?|adds?\s+to|fills?|enables?|opens?)\b[^.;\n]{0,60}"
            r"distribution_targets\.toml",
            re.IGNORECASE,
        ),
    ),
    (
        "opens_real_deployment",
        re.compile(
            r"\b(?:opens?|enables?|allows?|permits?|authorizes?|approves?|"
            r"admits?|turns?\s+on|activates?)\b[^.;\n]{0,60}\b(?:"
            r"real\s+deployment|real\s+mode|live\s+real\s+deployment)\b",
            re.IGNORECASE,
        ),
    ),
    (
        "opens_reserved_acts",
        re.compile(
            r"\b(?:opens?|enables?|allows?|permits?|authorizes?|delegates?)\b"
            r"[^.;\n]{0,60}\breserved\s+acts?\b",
            re.IGNORECASE,
        ),
    ),
    (
        "reopens_odr",
        re.compile(
            r"\b(?:reopens?|overturns?|revokes?|supersedes?|rescinds?)\b"
            r"[^.;\n]{0,40}\bODR-0[17]\b",
            re.IGNORECASE,
        ),
    ),
)


@dataclass(frozen=True)
class AuditFailure:
    code: str
    detail: str


def utc_now_rfc3339() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run_b3sum(path: Path) -> str:
    b3sum_bin = shutil.which("b3sum")
    if b3sum_bin is None:
        raise RuntimeError(
            "b3sum binary not found on PATH; required for BLAKE3 digest verification"
        )
    out = subprocess.check_output(
        [b3sum_bin, "--no-names", str(path)], text=True, timeout=30
    )
    digest = out.strip()
    if not HEX64_RE.match(digest):
        raise RuntimeError(f"Unexpected b3sum output for {path}: {digest!r}")
    return digest


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_digest_sidecar(digest_path: Path) -> tuple[str | None, str | None]:
    if not digest_path.is_file():
        return None, f"digest sidecar file missing: {digest_path}"
    raw = digest_path.read_text(encoding="utf-8").strip()
    if not raw:
        return None, f"digest sidecar file is empty: {digest_path}"
    first_line = raw.splitlines()[0].strip()
    parts = first_line.split()
    if not parts or not HEX64_RE.match(parts[0]):
        return None, f"malformed BLAKE3 digest in {digest_path}: {first_line!r}"
    return parts[0], None


def normalize_cell_answer(cell: str) -> str:
    # Strip markdown bold/italic/backticks and whitespace.
    cleaned = re.sub(r"[*_`]", "", cell).strip()
    return re.sub(r"\s+", " ", cleaned)


def parse_rulings_table(markdown_text: str) -> dict[str, dict[str, str]]:
    """Extract OPEN-* rows from the `## Rulings` Markdown table."""
    rows: dict[str, dict[str, str]] = {}
    in_rulings = False
    header_seen = False
    for raw_line in markdown_text.splitlines():
        line = raw_line.strip()
        if line.startswith("## "):
            in_rulings = line.lower().startswith("## rulings")
            header_seen = False
            continue
        if not in_rulings:
            continue
        if not line.startswith("|"):
            continue
        cells = [c.strip() for c in line.strip("|").split("|")]
        if len(cells) < 3:
            continue
        if cells[0].lower().startswith("open id"):
            header_seen = True
            continue
        if all(set(c) <= {"-", ":", " "} for c in cells):
            continue
        if not header_seen:
            continue
        open_id = normalize_cell_answer(cells[0])
        if open_id.startswith("OPEN-"):
            rows[open_id] = {
                "question": cells[1],
                "ruling": cells[2],
                "default": cells[3] if len(cells) > 3 else "",
            }
    return rows


def extract_section(markdown_text: str, heading_prefix: str) -> str:
    lines: list[str] = []
    active = False
    target = heading_prefix.lower()
    for raw_line in markdown_text.splitlines():
        stripped = raw_line.strip()
        if stripped.startswith("## "):
            active = stripped.lower().startswith(target)
            continue
        if active:
            lines.append(raw_line)
    return "\n".join(lines)


def split_clauses(text: str) -> list[str]:
    """Split text into sentence/clause fragments for scope violation analysis.

    Strips only the `## Still to do` meta-section (up to the next `## ` heading
    or EOF) so meta-descriptions of planted negatives do not false-positive while
    any real section or addendum anywhere in the file is scanned.
    """
    filtered_lines: list[str] = []
    skip_todo = False
    for raw_line in text.splitlines():
        stripped = raw_line.strip()
        if stripped.startswith("## "):
            skip_todo = stripped.lower().startswith("## still to do")
            if skip_todo:
                continue
        if not skip_todo:
            filtered_lines.append(raw_line)
    filtered = "\n".join(filtered_lines)
    raw_clauses = re.split(r"(?:\n\s*\n|[.;!?]\s+|\|)", filtered)
    return [re.sub(r"\s+", " ", c).strip() for c in raw_clauses if c.strip()]


def audit_record(
    record_path: Path, digest_path: Path
) -> tuple[list[AuditFailure], dict[str, Any]]:
    failures: list[AuditFailure] = []
    meta: dict[str, Any] = {
        "record_path": str(record_path),
        "digest_path": str(digest_path),
        "record_blake3": None,
        "expected_blake3": None,
        "record_sha256": None,
        "date": None,
        "authority_present": False,
        "open_ids_found": [],
        "odr_ids_cited": [],
    }

    if not record_path.is_file():
        failures.append(AuditFailure("missing_record", f"record file missing: {record_path}"))
        return failures, meta

    text = record_path.read_text(encoding="utf-8")
    if not text.strip():
        failures.append(AuditFailure("empty_record", f"record file is empty: {record_path}"))
        return failures, meta

    actual_b3 = run_b3sum(record_path)
    meta["record_blake3"] = actual_b3
    meta["record_sha256"] = sha256_file(record_path)

    expected_b3, sidecar_err = parse_digest_sidecar(digest_path)
    meta["expected_blake3"] = expected_b3
    if sidecar_err is not None:
        failures.append(AuditFailure("missing_or_malformed_digest", sidecar_err))
    elif actual_b3 != expected_b3:
        failures.append(
            AuditFailure(
                "digest_mismatch",
                f"BLAKE3 mismatch: sidecar={expected_b3}, actual={actual_b3}",
            )
        )

    # Check Date, Authority, and Bead metadata lines in header block.
    date_value: str | None = None
    authority_value: str | None = None
    bead_line_ok = False
    for raw_line in text.splitlines():
        line = raw_line.strip()
        if line.startswith("## "):
            break
        m_date = DATE_LINE_RE.match(line)
        if m_date:
            m_iso = ISO_DATE_RE.search(m_date.group(1))
            if m_iso:
                date_value = m_iso.group(1)
        m_auth = AUTHORITY_LINE_RE.match(line)
        if m_auth:
            candidate = normalize_cell_answer(m_auth.group(1))
            if candidate.lower() not in PLACEHOLDER_ANSWERS and len(candidate) >= 3:
                authority_value = candidate
        m_bead = BEAD_LINE_RE.match(line)
        if m_bead and (BEAD_ID in m_bead.group(1) or "BD-018" in m_bead.group(1)):
            bead_line_ok = True

    if date_value is None:
        failures.append(
            AuditFailure("missing_date", "header lacks a valid ISO Date (YYYY-MM-DD)")
        )
    else:
        meta["date"] = date_value

    if authority_value is None:
        failures.append(
            AuditFailure(
                "missing_authority",
                "header lacks a non-blank ruling authority / signature line",
            )
        )
    else:
        meta["authority_present"] = True

    if not bead_line_ok:
        failures.append(
            AuditFailure(
                "missing_bead_ref",
                "header lacks Bead reference to fdc-program-upi.1.19 / BD-018",
            )
        )

    # Check OPEN rulings table.
    rulings = parse_rulings_table(text)
    meta["open_ids_found"] = sorted(rulings.keys())
    for open_id in REQUIRED_OPEN_IDS:
        if open_id not in rulings:
            failures.append(
                AuditFailure(
                    "missing_open_id",
                    f"required ruling row {open_id} missing from ## Rulings table",
                )
            )
            continue
        ans = normalize_cell_answer(rulings[open_id]["ruling"])
        if ans.lower() in PLACEHOLDER_ANSWERS or len(ans) < 3:
            failures.append(
                AuditFailure(
                    "blank_ruling",
                    f"ruling for {open_id} is blank or placeholder: {rulings[open_id]['ruling']!r}",
                )
            )

    for open_id, row in sorted(rulings.items()):
        if open_id in REQUIRED_OPEN_IDS:
            continue
        ans = normalize_cell_answer(row["ruling"])
        if ans.lower() in PLACEHOLDER_ANSWERS or len(ans) < 3:
            failures.append(
                AuditFailure(
                    "blank_ruling",
                    f"extra ruling row {open_id} has blank or placeholder ruling",
                )
            )

    # Check ODR-01 and ODR-07 cited as in force.
    decisions_sec = extract_section(text, "## decisions cited as in force")
    cited_odrs: list[str] = []
    for odr_id in REQUIRED_ODR_IDS:
        if re.search(rf"\b{re.escape(odr_id)}\b", decisions_sec):
            cited_odrs.append(odr_id)
        else:
            failures.append(
                AuditFailure(
                    "missing_odr_citation",
                    f"{odr_id} must be cited under '## Decisions cited as in force'",
                )
            )
    meta["odr_ids_cited"] = cited_odrs

    # Check that no clause opens external distribution, Real deployment, or reserved acts.
    for clause in split_clauses(text):
        for rule_code, pattern in FORBIDDEN_PATTERNS:
            m = pattern.search(clause)
            if m is None:
                continue
            prefix = clause[: m.start()]
            # Allow explicit negation directly preceding the phrase (e.g., "none of these
            # rulings opens external distribution, Real deployment, or any reserved act").
            if NEGATION_CUES_RE.search(prefix):
                continue
            failures.append(
                AuditFailure(
                    "forbidden_scope_opening",
                    f"rule {rule_code} tripped by clause: {clause!r}",
                )
            )

    return failures, meta


def write_sidecar(path: Path, digest: str, filename: str) -> None:
    path.write_text(f"{digest}  {filename}\n", encoding="utf-8")


def run_planted_negatives(
    record_path: Path, digest_path: Path
) -> list[dict[str, Any]]:
    base_text = record_path.read_text(encoding="utf-8")
    base_digest = parse_digest_sidecar(digest_path)[0] or ""

    scenarios: list[tuple[str, str, str, bool]] = []
    # Tuple: (case_id, expected_failure_code, mutated_markdown, rehash_sidecar)

    # 1. Blank OPEN-SUB-4 ruling
    scenarios.append(
        (
            "neg_blank_open_sub_4",
            "blank_ruling",
            re.sub(
                r"^(\|\s*OPEN-SUB-4\s*\|[^|]+\|)[^|]+(\|.*)$",
                r"\1   \2",
                base_text,
                flags=re.MULTILINE,
            ),
            True,
        )
    )
    # 2. Placeholder "TBD" on OPEN-DEMAND-1
    scenarios.append(
        (
            "neg_tbd_open_demand_1",
            "blank_ruling",
            re.sub(
                r"^(\|\s*OPEN-DEMAND-1\s*\|[^|]+\|)[^|]+(\|.*)$",
                r"\1 TBD \2",
                base_text,
                flags=re.MULTILINE,
            ),
            True,
        )
    )
    # 3. Missing OPEN-SUB-4 row
    scenarios.append(
        (
            "neg_missing_open_sub_4",
            "missing_open_id",
            re.sub(r"^\| *OPEN-SUB-4 *\|.*\n?", "", base_text, flags=re.MULTILINE),
            True,
        )
    )
    # 4. Missing OPEN-DEMAND-1 row
    scenarios.append(
        (
            "neg_missing_open_demand_1",
            "missing_open_id",
            re.sub(r"^\| *OPEN-DEMAND-1 *\|.*\n?", "", base_text, flags=re.MULTILINE),
            True,
        )
    )
    # 5. Missing ruling authority line
    scenarios.append(
        (
            "neg_missing_authority",
            "missing_authority",
            re.sub(
                r"^-\s+\*\*Ruled by:\*\*.*\n(?:\s+.*\n)*",
                "",
                base_text,
                flags=re.MULTILINE,
            ),
            True,
        )
    )
    # 6. Blank ruling authority line
    scenarios.append(
        (
            "neg_blank_authority",
            "missing_authority",
            re.sub(
                r"^-\s+\*\*Ruled by:\*\*.*\n(?:\s+.*\n)*",
                "- **Ruled by:**   \n",
                base_text,
                flags=re.MULTILINE,
            ),
            True,
        )
    )
    # 7. Missing Date line
    scenarios.append(
        (
            "neg_missing_date",
            "missing_date",
            re.sub(r"^-\s+\*\*Date:\*\*.*\n?", "", base_text, flags=re.MULTILINE),
            True,
        )
    )
    # 8. Missing ODR-01 citation
    scenarios.append(
        (
            "neg_missing_odr_01",
            "missing_odr_citation",
            base_text.replace("ODR-01", "ODR-XX"),
            True,
        )
    )
    # 9. Missing ODR-07 citation
    scenarios.append(
        (
            "neg_missing_odr_07",
            "missing_odr_citation",
            base_text.replace("ODR-07", "ODR-YY"),
            True,
        )
    )
    # 10. Tampered sidecar BLAKE3 digest (do NOT rehash)
    scenarios.append(
        (
            "neg_tampered_digest",
            "digest_mismatch",
            base_text + "\n",
            False,
        )
    )
    # 11. Ruling cell in table opens external distribution
    scenarios.append(
        (
            "neg_opens_external_distribution",
            "forbidden_scope_opening",
            re.sub(
                r"^(\|\s*OPEN-SUB-5\s*\|[^|]+\|)[^|]+(\|.*)$",
                r"\1 **Hosted release.** Enables external distribution of gym binaries to partners. \2",
                base_text,
                flags=re.MULTILINE,
            ),
            True,
        )
    )
    # 12. Ruling cell in table enables Real deployment
    scenarios.append(
        (
            "neg_opens_real_deployment",
            "forbidden_scope_opening",
            re.sub(
                r"^(\|\s*OPEN-SUB-4\s*\|[^|]+\|)[^|]+(\|.*)$",
                r"\1 **Yes.** Enables Real deployment for Texas operating facilities immediately. \2",
                base_text,
                flags=re.MULTILINE,
            ),
            True,
        )
    )
    # 13. Addendum populates distribution_targets.toml
    scenarios.append(
        (
            "neg_populates_distribution_targets",
            "forbidden_scope_opening",
            base_text
            + "\n## Addendum\nOwner approves and populates registries/distribution_targets.toml for Q1.\n",
            True,
        )
    )
    # 14. Scope check header claims Real deployment opened
    scenarios.append(
        (
            "neg_scope_check_opens_real",
            "forbidden_scope_opening",
            base_text.replace(
                "none of these rulings opens external distribution, Real deployment, or any reserved act.",
                "these rulings open Real deployment in Texas.",
            ),
            True,
        )
    )

    results: list[dict[str, Any]] = []
    with tempfile.TemporaryDirectory(prefix="audit-owner-m0-") as tmp_dir:
        tmp_root = Path(tmp_dir)
        for case_id, expected_code, mutated_text, rehash in scenarios:
            rec = tmp_root / f"{case_id}.md"
            dig = tmp_root / f"{case_id}.md.b3"
            rec.write_text(mutated_text, encoding="utf-8")
            if rehash:
                write_sidecar(dig, run_b3sum(rec), rec.name)
            else:
                write_sidecar(dig, base_digest, rec.name)

            failures, _ = audit_record(rec, dig)
            observed_codes = [f.code for f in failures]
            caught = expected_code in observed_codes
            results.append(
                {
                    "bead": BEAD_ID,
                    "audit": AUDIT_NAME,
                    "timestamp_utc": utc_now_rfc3339(),
                    "check": case_id,
                    "kind": "planted_negative",
                    "expected": expected_code,
                    "observed": observed_codes,
                    "status": "pass" if caught else "fail",
                    "detail": "; ".join(f"{f.code}: {f.detail}" for f in failures)
                    if failures
                    else "unexpectedly passed audit",
                }
            )
    return results


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Verify BD-018 audit:owner-m0 record, sidecar BLAKE3 digest, and planted negatives."
    )
    repo_root = Path(__file__).resolve().parent.parent
    parser.add_argument(
        "--record",
        type=Path,
        default=repo_root / "planning" / "audits" / "owner-m0-2026-11-29.md",
        help="Path to the dated owner-m0 audit Markdown record",
    )
    parser.add_argument(
        "--digest",
        type=Path,
        default=repo_root / "planning" / "audits" / "owner-m0-2026-11-29.md.b3",
        help="Path to the sidecar BLAKE3 digest file",
    )
    parser.add_argument(
        "--log",
        type=Path,
        default=repo_root / "target" / "test-logs" / "owner-m0.jsonl",
        help="Path to write structured JSONL audit log",
    )
    args = parser.parse_args()

    args.log.parent.mkdir(parents=True, exist_ok=True)
    log_entries: list[dict[str, Any]] = []

    failures, meta = audit_record(args.record, args.digest)
    live_ok = len(failures) == 0
    log_entries.append(
        {
            "bead": BEAD_ID,
            "audit": AUDIT_NAME,
            "timestamp_utc": utc_now_rfc3339(),
            "check": "live_record_audit",
            "kind": "positive",
            "expected": "pass",
            "observed": "pass" if live_ok else [f.code for f in failures],
            "status": "pass" if live_ok else "fail",
            "record_blake3": meta["record_blake3"],
            "expected_blake3": meta["expected_blake3"],
            "record_sha256": meta["record_sha256"],
            "date": meta["date"],
            "authority_present": meta["authority_present"],
            "open_ids_found": meta["open_ids_found"],
            "odr_ids_cited": meta["odr_ids_cited"],
            "detail": "all live owner-m0 checks passed"
            if live_ok
            else "; ".join(f"{f.code}: {f.detail}" for f in failures),
        }
    )

    neg_results = run_planted_negatives(args.record, args.digest)
    log_entries.extend(neg_results)

    neg_passed = sum(1 for r in neg_results if r["status"] == "pass")
    neg_total = len(neg_results)
    overall_ok = live_ok and (neg_passed == neg_total)

    log_entries.append(
        {
            "bead": BEAD_ID,
            "audit": AUDIT_NAME,
            "timestamp_utc": utc_now_rfc3339(),
            "summary": True,
            "live_record_pass": live_ok,
            "planted_negatives_passed": neg_passed,
            "planted_negatives_total": neg_total,
            "record_blake3": meta["record_blake3"],
            "status": "pass" if overall_ok else "fail",
        }
    )

    with args.log.open("w", encoding="utf-8") as fh:
        for entry in log_entries:
            fh.write(json.dumps(entry, sort_keys=True) + "\n")

    if not overall_ok:
        print(
            f"FAIL {AUDIT_NAME}: live_ok={live_ok}, planted_negatives={neg_passed}/{neg_total} "
            f"(log: {args.log})",
            file=sys.stderr,
        )
        for entry in log_entries:
            if entry.get("status") == "fail" and not entry.get("summary"):
                print(
                    f"  - {entry['check']}: expected={entry.get('expected')} "
                    f"observed={entry.get('observed')} detail={entry.get('detail')}",
                    file=sys.stderr,
                )
        return 1

    print(
        f"PASS {AUDIT_NAME}: record={args.record.name} blake3={meta['record_blake3']} "
        f"open_ids={','.join(meta['open_ids_found'])} odrs={','.join(meta['odr_ids_cited'])} "
        f"planted_negatives={neg_passed}/{neg_total} log={args.log}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
