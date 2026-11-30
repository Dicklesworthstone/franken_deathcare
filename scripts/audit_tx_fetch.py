#!/usr/bin/env python3
"""audit:tx-fetch verifier for BD-005 (fdc-program-upi.1.6).

Runs without Cargo using Python 3 stdlib + `b3sum`.
Verifies:
  1. Every manifest row and provision row has a non-empty CAS blob whose BLAKE3
     re-derives via `b3sum` and whose SHA-256 matches `content_sha256`.
  2. Every provision carries a citation, as-of date, URL, retrieval timestamp,
     topic (`row_informed`), status (`Read` | `Unread`), and `Synthetic/Assumed`
     label (never `Verified`).
  3. All four required topics (`holding`, `waiting`, `signers`, `ch.154`) have
     at least one `Read` or explicit `Unread` (with attempts) row.
  4. Every `Read` quote in `data/law/tx/provisions.json` and every
     `<!-- verify-blob: <blake3> -->` blockquote in the dated Markdown audit
     record appears verbatim in the normalized text of its cited CAS blob.
  5. `OPEN-LAW-1` and `OPEN-PN-8` carry dispositions with citations, as-of
     dates, and `Synthetic/Assumed` labels (never `Verified`).
  6. Planted negatives (missing digest, tampered digest, `Verified` label,
     missing topic for each of the four topics, `Unread` without attempts,
     fabricated quote, missing OPEN disposition) all fail the audit.

Writes structured JSONL to `target/test-logs/tx-fetch.jsonl`.
"""

from __future__ import annotations

import argparse
import copy
import datetime as dt
import hashlib
import html
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any

REQUIRED_TOPICS = ("holding", "waiting", "signers", "ch.154")
REQUIRED_OPENS = ("OPEN-LAW-1", "OPEN-PN-8")
ALLOWED_LABELS = frozenset({"Synthetic/Assumed", "Synthetic", "Assumed"})
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
VERIFY_BLOB_RE = re.compile(r"^<!--\s*verify-blob:\s*([0-9a-f]{64})\s*-->$")


def utc_now_rfc3339() -> str:
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def run_b3sum(path: Path) -> str:
    b3sum_bin = shutil.which("b3sum")
    if b3sum_bin is None:
        raise RuntimeError("b3sum binary not found on PATH; required for BLAKE3 verification")
    out = subprocess.check_output([b3sum_bin, "--no-names", str(path)], text=True)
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


def normalize_blob_text(raw: bytes) -> str:
    text = raw.decode("utf-8", errors="replace")
    text = re.sub(r"<br\s*/?>", "\n", text, flags=re.IGNORECASE)
    text = re.sub(r"</p>", "\n", text, flags=re.IGNORECASE)
    text = re.sub(r"<[^>]+>", "", text)
    text = html.unescape(text)
    return re.sub(r"\s+", " ", text).strip()


def normalize_quote(quote: str) -> str:
    return re.sub(r"\s+", " ", quote).strip()


class CasCache:
    """Lazy verifier/cache of CAS blobs under data/law/tx/cas/."""

    def __init__(self, cas_dir: Path) -> None:
        self.cas_dir = cas_dir
        self._b3: dict[str, str] = {}
        self._sha256: dict[str, str] = {}
        self._size: dict[str, int] = {}
        self._norm: dict[str, str] = {}

    def verify_file_digest(self, blob_path: Path, expected_b3: str) -> tuple[bool, str]:
        if not isinstance(expected_b3, str) or not HEX64_RE.match(expected_b3):
            return False, f"invalid or missing BLAKE3 digest: {expected_b3!r}"
        if not blob_path.is_file():
            return False, f"CAS blob missing: {blob_path}"
        size = blob_path.stat().st_size
        if size <= 0:
            return False, f"CAS blob is empty: {blob_path}"
        actual = run_b3sum(blob_path)
        if actual != expected_b3:
            return False, f"BLAKE3 mismatch for {blob_path}: expected {expected_b3}, got {actual}"
        return True, "ok"

    def verify_digest(self, expected_b3: str) -> tuple[bool, str]:
        if not isinstance(expected_b3, str) or not HEX64_RE.match(expected_b3):
            return False, f"invalid or missing BLAKE3 digest: {expected_b3!r}"
        blob_path = self.cas_dir / f"{expected_b3}.bin"
        if not blob_path.is_file():
            return False, f"CAS blob missing: {blob_path}"
        size = blob_path.stat().st_size
        if size <= 0:
            return False, f"CAS blob is empty: {blob_path}"
        if expected_b3 not in self._b3:
            self._b3[expected_b3] = run_b3sum(blob_path)
            self._sha256[expected_b3] = sha256_file(blob_path)
            self._size[expected_b3] = size
        actual = self._b3[expected_b3]
        if actual != expected_b3:
            return False, f"BLAKE3 mismatch for {blob_path}: expected {expected_b3}, got {actual}"
        return True, "ok"

    def get_sha256(self, b3: str) -> str:
        ok, msg = self.verify_digest(b3)
        if not ok:
            raise ValueError(msg)
        return self._sha256[b3]

    def get_size(self, b3: str) -> int:
        ok, msg = self.verify_digest(b3)
        if not ok:
            raise ValueError(msg)
        return self._size[b3]

    def get_normalized_text(self, b3: str) -> str:
        ok, msg = self.verify_digest(b3)
        if not ok:
            raise ValueError(msg)
        if b3 not in self._norm:
            blob_path = self.cas_dir / f"{b3}.bin"
            self._norm[b3] = normalize_blob_text(blob_path.read_bytes())
        return self._norm[b3]


def validate_label(label: Any, ctx: str, errors: list[str]) -> None:
    if not isinstance(label, str) or not label.strip():
        errors.append(f"{ctx}: missing label")
        return
    if "verified" in label.lower():
        errors.append(f"{ctx}: forbidden Verified label ({label!r}); must be Synthetic/Assumed")
        return
    if label not in ALLOWED_LABELS:
        errors.append(f"{ctx}: unexpected label {label!r}; allowed={sorted(ALLOWED_LABELS)}")


def validate_manifest(
    manifest_rows: list[dict[str, Any]],
    cas: CasCache,
    expected_terms_sha256: str,
) -> list[str]:
    errors: list[str] = []
    if not manifest_rows:
        return ["manifest.jsonl is empty"]
    seen_ids: set[str] = set()
    for idx, row in enumerate(manifest_rows):
        ctx = f"manifest[{idx}] ({row.get('source_id', '<unknown>')})"
        sid = row.get("source_id")
        if not isinstance(sid, str) or not sid.strip():
            errors.append(f"{ctx}: missing source_id")
        elif sid in seen_ids:
            errors.append(f"{ctx}: duplicate source_id {sid!r}")
        else:
            seen_ids.add(sid)

        if row.get("edition") != "tx-pack-draft":
            errors.append(f"{ctx}: edition must be 'tx-pack-draft', got {row.get('edition')!r}")
        validate_label(row.get("label"), ctx, errors)

        for field in ("pull_date_utc", "retrieved_utc", "url", "as_of", "access", "blob_kind"):
            val = row.get(field)
            if not isinstance(val, str) or not val.strip():
                errors.append(f"{ctx}: missing required string field {field!r}")

        if row.get("terms_sha256") != expected_terms_sha256:
            errors.append(f"{ctx}: terms_sha256 does not match terms-snapshot.txt")

        b3 = row.get("cas_blake3")
        ok, msg = cas.verify_digest(b3)
        if not ok:
            errors.append(f"{ctx}: {msg}")
        else:
            expected_sha = row.get("content_sha256")
            actual_sha = cas.get_sha256(b3)
            if expected_sha != actual_sha:
                errors.append(f"{ctx}: content_sha256 mismatch (expected {expected_sha}, got {actual_sha})")
            if row.get("byte_length") != cas.get_size(b3):
                errors.append(f"{ctx}: byte_length mismatch (expected {row.get('byte_length')}, got {cas.get_size(b3)})")
    return errors


def validate_provisions_doc(
    doc: dict[str, Any],
    cas: CasCache,
) -> tuple[list[str], list[dict[str, Any]]]:
    """Validate provisions.json structure, digests, quotes, topics, and OPEN dispositions."""
    errors: list[str] = []
    events: list[dict[str, Any]] = []

    validate_label(doc.get("label"), "provisions.json[root]", errors)
    if doc.get("edition") != "tx-pack-draft":
        errors.append(f"provisions.json: expected edition 'tx-pack-draft', got {doc.get('edition')!r}")

    cur = doc.get("currency_source")
    if not isinstance(cur, dict):
        errors.append("provisions.json: missing currency_source")
    else:
        ok, msg = cas.verify_digest(cur.get("cas_blake3"))
        if not ok:
            errors.append(f"currency_source: {msg}")
        else:
            norm = cas.get_normalized_text(cur["cas_blake3"])
            if normalize_quote(str(cur.get("text", ""))) not in norm:
                errors.append("currency_source: text does not appear in archived CAS blob")

    provisions = doc.get("provisions")
    if not isinstance(provisions, list) or not provisions:
        errors.append("provisions.json: provisions list missing or empty")
        return errors, events

    covered_topics: set[str] = set()
    seen_ids: set[str] = set()

    for idx, prov in enumerate(provisions):
        row_errors: list[str] = []
        pid = prov.get("id", f"<row-{idx}>")
        ctx = f"provision[{pid}]"

        if not isinstance(pid, str) or not pid.strip():
            row_errors.append(f"{ctx}: missing id")
        elif pid in seen_ids:
            row_errors.append(f"{ctx}: duplicate provision id")
        else:
            seen_ids.add(pid)

        for field in ("provision", "citation", "as_of", "url", "retrieval_utc", "row_informed"):
            val = prov.get(field)
            if not isinstance(val, str) or not val.strip():
                row_errors.append(f"{ctx}: missing required field {field!r}")

        validate_label(prov.get("label"), ctx, row_errors)

        status = prov.get("status")
        if status not in ("Read", "Unread"):
            row_errors.append(f"{ctx}: status must be 'Read' or 'Unread', got {status!r}")

        b3 = prov.get("cas_blake3")
        ok, msg = cas.verify_digest(b3)
        if not ok:
            row_errors.append(f"{ctx}: {msg}")

        if status == "Read":
            quotes = prov.get("verified_quotes")
            if not isinstance(quotes, list) or not quotes:
                row_errors.append(f"{ctx}: Read row must include non-empty verified_quotes")
            elif ok:
                norm = cas.get_normalized_text(b3)
                for q_idx, q in enumerate(quotes):
                    if not isinstance(q, str) or not q.strip():
                        row_errors.append(f"{ctx}: verified_quotes[{q_idx}] is empty")
                        continue
                    if normalize_quote(q) not in norm:
                        row_errors.append(
                            f"{ctx}: verified_quotes[{q_idx}] not found verbatim in CAS blob {b3}"
                        )
        elif status == "Unread":
            attempts = prov.get("attempts")
            reason = prov.get("reason")
            if not isinstance(reason, str) or not reason.strip():
                row_errors.append(f"{ctx}: Unread row must include non-empty reason")
            if not isinstance(attempts, list) or not attempts:
                row_errors.append(f"{ctx}: Unread row must list explicit fetch attempts")
            else:
                for a_idx, att in enumerate(attempts):
                    if not isinstance(att, dict):
                        row_errors.append(f"{ctx}: attempts[{a_idx}] must be an object")
                        continue
                    for af in ("url", "timestamp_utc", "detail"):
                        if not isinstance(att.get(af), str) or not att[af].strip():
                            row_errors.append(f"{ctx}: attempts[{a_idx}] missing {af!r}")
                    if not isinstance(att.get("http_status"), int):
                        row_errors.append(f"{ctx}: attempts[{a_idx}] missing integer http_status")

        topic = prov.get("row_informed")
        if not row_errors and isinstance(topic, str) and topic in REQUIRED_TOPICS:
            covered_topics.add(topic)

        errors.extend(row_errors)
        events.append(
            {
                "event": "provision_audit",
                "provision": pid,
                "citation": prov.get("citation", ""),
                "row_informed": topic or "",
                "digest": b3 or "",
                "status": status or "",
                "label": prov.get("label", ""),
                "result": "pass" if not row_errors else "fail",
                "errors": row_errors,
            }
        )

    for topic in REQUIRED_TOPICS:
        if topic not in covered_topics:
            errors.append(f"required topic {topic!r} has no valid Read or explicit Unread row")

    disps = doc.get("open_dispositions")
    if not isinstance(disps, dict):
        errors.append("provisions.json: missing open_dispositions")
    else:
        for oid in REQUIRED_OPENS:
            d = disps.get(oid)
            d_errors: list[str] = []
            if not isinstance(d, dict):
                d_errors.append(f"missing disposition for {oid}")
            else:
                validate_label(d.get("label"), f"open_dispositions[{oid}]", d_errors)
                for field in ("citation", "as_of", "disposition", "status"):
                    val = d.get(field)
                    if not isinstance(val, str) or not val.strip():
                        d_errors.append(f"open_dispositions[{oid}]: missing {field!r}")
            errors.extend(d_errors)
            events.append(
                {
                    "event": "open_disposition",
                    "open_id": oid,
                    "citation": d.get("citation", "") if isinstance(d, dict) else "",
                    "as_of": d.get("as_of", "") if isinstance(d, dict) else "",
                    "label": d.get("label", "") if isinstance(d, dict) else "",
                    "result": "pass" if not d_errors else "fail",
                    "errors": d_errors,
                }
            )

    return errors, events


def validate_markdown_audit(
    md_text: str,
    provisions_doc: dict[str, Any],
    cas: CasCache,
) -> list[str]:
    """Validate the dated Markdown audit record against CAS blobs and provisions.json."""
    errors: list[str] = []
    lines = md_text.splitlines()

    # 1. Check Provision Audit Table rows
    in_table = False
    table_rows: list[list[str]] = []
    for line in lines:
        if line.startswith("## 2. Provision Audit Table"):
            in_table = True
            continue
        if in_table and line.startswith("## "):
            break
        if in_table and line.startswith("|"):
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            if cells and cells[0] == "Provision":
                continue
            if cells and all(set(c) <= {"-", ":"} for c in cells):
                continue
            table_rows.append(cells)

    expected_count = len(provisions_doc.get("provisions", []))
    if len(table_rows) != expected_count:
        errors.append(
            f"audit markdown table row count {len(table_rows)} != provisions.json count {expected_count}"
        )

    for idx, cells in enumerate(table_rows):
        if len(cells) < 9:
            errors.append(f"audit markdown table row {idx} has {len(cells)} columns, expected 9")
            continue
        digest_cell = cells[5].strip("`")
        topic_cell = cells[6].strip("`")
        status_cell = cells[7].strip("`")
        label_cell = cells[8].strip("`")
        ok, msg = cas.verify_digest(digest_cell)
        if not ok:
            errors.append(f"audit markdown table row {idx}: {msg}")
        if topic_cell not in REQUIRED_TOPICS:
            errors.append(f"audit markdown table row {idx}: unknown topic {topic_cell!r}")
        if status_cell not in ("Read", "Unread"):
            errors.append(f"audit markdown table row {idx}: invalid status {status_cell!r}")
        validate_label(label_cell, f"audit markdown table row {idx}", errors)

    # 2. Check every verified blockquote against its cited CAS blob
    checked_quotes = 0
    i = 0
    while i < len(lines):
        m = VERIFY_BLOB_RE.match(lines[i].strip())
        if m:
            b3 = m.group(1)
            ok, msg = cas.verify_digest(b3)
            if not ok:
                errors.append(f"markdown line {i + 1}: {msg}")
                i += 1
                continue
            if i + 1 >= len(lines) or not lines[i + 1].lstrip().startswith("> "):
                errors.append(f"markdown line {i + 1}: verify-blob marker not followed by blockquote")
                i += 1
                continue
            quote_text = lines[i + 1].lstrip()[2:].strip()
            norm = cas.get_normalized_text(b3)
            if normalize_quote(quote_text) not in norm:
                errors.append(
                    f"markdown line {i + 2}: quoted line not found verbatim in CAS blob {b3}: {quote_text!r}"
                )
            checked_quotes += 1
            i += 2
            continue
        i += 1

    if checked_quotes == 0:
        errors.append("audit markdown contains zero verify-blob checked quotes")

    # 3. Check OPEN headings and ensure neither is labelled Verified
    for oid in REQUIRED_OPENS:
        if f"### {oid}" not in md_text:
            errors.append(f"audit markdown missing section heading '### {oid}'")
    if re.search(r"-\s*\*\*Label:\*\*\s*`[^`]*verified[^`]*`", md_text, re.IGNORECASE):
        errors.append("audit markdown contains a Verified disposition label")

    return errors


def run_planted_negatives(
    provisions_doc: dict[str, Any],
    md_text: str,
    cas: CasCache,
) -> tuple[list[str], list[dict[str, Any]]]:
    """Run every required planted negative and confirm each fails as expected."""
    neg_failures: list[str] = []
    events: list[dict[str, Any]] = []

    def check_negative(name: str, errs: list[str], expected_substr: str) -> None:
        matched = any(expected_substr.lower() in e.lower() for e in errs)
        ok = bool(errs) and matched
        if not ok:
            neg_failures.append(
                f"planted negative {name!r} did not fail with {expected_substr!r}; got errors={errs!r}"
            )
        events.append(
            {
                "event": "planted_negative",
                "case": name,
                "expected": f"fail containing {expected_substr!r}",
                "observed": errs[0] if errs else "unexpected pass",
                "result": "pass" if ok else "fail",
            }
        )

    # 1. Missing digest on a provision row
    d1 = copy.deepcopy(provisions_doc)
    d1["provisions"][0]["cas_blake3"] = ""
    e1, _ = validate_provisions_doc(d1, cas)
    check_negative("neg_missing_digest", e1, "invalid or missing BLAKE3 digest")

    # 2. Tampered digest on a provision row
    d2 = copy.deepcopy(provisions_doc)
    orig = d2["provisions"][0]["cas_blake3"]
    flipped = ("0" if orig[0] != "0" else "1") + orig[1:]
    d2["provisions"][0]["cas_blake3"] = flipped
    e2, _ = validate_provisions_doc(d2, cas)
    check_negative("neg_tampered_digest", e2, "CAS blob missing")

    # 3. Provision row labelled Verified
    d3 = copy.deepcopy(provisions_doc)
    d3["provisions"][0]["label"] = "Verified"
    e3, _ = validate_provisions_doc(d3, cas)
    check_negative("neg_verified_label_row", e3, "forbidden Verified label")

    # 4. OPEN disposition labelled Verified
    d4 = copy.deepcopy(provisions_doc)
    d4["open_dispositions"]["OPEN-LAW-1"]["label"] = "Verified"
    e4, _ = validate_provisions_doc(d4, cas)
    check_negative("neg_verified_label_disposition", e4, "forbidden Verified label")

    # 5. Missing each of the four required topics
    for topic in REQUIRED_TOPICS:
        dt_doc = copy.deepcopy(provisions_doc)
        dt_doc["provisions"] = [p for p in dt_doc["provisions"] if p.get("row_informed") != topic]
        et, _ = validate_provisions_doc(dt_doc, cas)
        check_negative(f"neg_missing_topic_{topic}", et, f"required topic {topic!r}")

    # 6. Unread row without fetch attempts
    d6 = copy.deepcopy(provisions_doc)
    unread_idx = next(i for i, p in enumerate(d6["provisions"]) if p["status"] == "Unread")
    d6["provisions"][unread_idx]["attempts"] = []
    e6, _ = validate_provisions_doc(d6, cas)
    check_negative("neg_unread_without_attempts", e6, "explicit fetch attempts")

    # 7. Fabricated quote not present in CAS blob
    d7 = copy.deepcopy(provisions_doc)
    read_idx = next(i for i, p in enumerate(d7["provisions"]) if p["status"] == "Read")
    d7["provisions"][read_idx]["verified_quotes"] = [
        "Sec. 999.999. FABRICATED STATUTE TEXT THAT DOES NOT EXIST IN ANY BLOB."
    ]
    e7, _ = validate_provisions_doc(d7, cas)
    check_negative("neg_fabricated_quote", e7, "not found verbatim in CAS blob")

    # 8. Missing OPEN-PN-8 disposition
    d8 = copy.deepcopy(provisions_doc)
    del d8["open_dispositions"]["OPEN-PN-8"]
    e8, _ = validate_provisions_doc(d8, cas)
    check_negative("neg_missing_open_pn8", e8, "missing disposition for OPEN-PN-8")

    # 9. Verified label injected into Markdown table
    md_verified = md_text.replace("| `Read` | `Synthetic/Assumed` |", "| `Read` | `Verified` |", 1)
    e9 = validate_markdown_audit(md_verified, provisions_doc, cas)
    check_negative("neg_verified_label_markdown", e9, "forbidden Verified label")

    # 10. Fabricated quote injected into Markdown verify-blob blockquote
    md_fake_quote = re.sub(
        r"(<!-- verify-blob: [0-9a-f]{64} -->\n)> [^\n]+",
        r"\1> FABRICATED QUOTE NOT PRESENT IN STORED CAS BLOB.",
        md_text,
        count=1,
    )
    e10 = validate_markdown_audit(md_fake_quote, provisions_doc, cas)
    check_negative("neg_fabricated_quote_markdown", e10, "not found verbatim in CAS blob")

    # 11. Real b3sum mismatch on an existing non-empty CAS blob (simulating byte corruption)
    first_b3 = provisions_doc["provisions"][0]["cas_blake3"]
    wrong_b3 = ("0" if first_b3[0] != "0" else "1") + first_b3[1:]
    ok11, msg11 = cas.verify_file_digest(cas.cas_dir / f"{first_b3}.bin", wrong_b3)
    e11 = [] if ok11 else [msg11]
    check_negative("neg_corrupted_cas_bytes", e11, "BLAKE3 mismatch")

    return neg_failures, events


def write_jsonl_log(log_path: Path, records: list[dict[str, Any]], summary_base: dict[str, Any]) -> str:
    log_path.parent.mkdir(parents=True, exist_ok=True)
    ts = utc_now_rfc3339()
    stamped: list[dict[str, Any]] = []
    deterministic_lines: list[str] = []
    for idx, rec in enumerate(records):
        item = {"schema_version": 1, "step_index": idx, "ts": ts, **rec}
        stamped.append(item)
        det = dict(item)
        det["ts"] = "1970-01-01T00:00:00Z"
        deterministic_lines.append(json.dumps(det, sort_keys=True))

    det_payload = ("\n".join(deterministic_lines) + "\n").encode("utf-8")
    log_digest = hashlib.sha256(det_payload).hexdigest()
    summary = {
        "schema_version": 1,
        "step_index": len(stamped),
        "ts": ts,
        "event": "summary",
        "log_path": str(log_path),
        "log_digest_sha256": log_digest,
        **summary_base,
    }
    stamped.append(summary)

    with log_path.open("w", encoding="utf-8") as fh:
        for item in stamped:
            fh.write(json.dumps(item, sort_keys=True) + "\n")
    return log_digest


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify BD-005 audit:tx-fetch artifacts and planted negatives.")
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="Path to the franken_deathcare repository root",
    )
    parser.add_argument(
        "--audit-md",
        type=Path,
        default=None,
        help="Path to the dated Markdown audit record (default: planning/audits/tx-fetch-2026-11-29.md)",
    )
    parser.add_argument(
        "--log",
        type=Path,
        default=None,
        help="Path to JSONL test log (default: <repo-root>/target/test-logs/tx-fetch.jsonl)",
    )
    parser.add_argument(
        "--skip-negatives",
        action="store_true",
        help="Skip planted-negative self-tests",
    )
    args = parser.parse_args(argv)

    repo_root: Path = args.repo_root.resolve()
    data_dir = repo_root / "data" / "law" / "tx"
    cas_dir = data_dir / "cas"
    manifest_path = data_dir / "manifest.jsonl"
    provisions_path = data_dir / "provisions.json"
    terms_path = data_dir / "terms-snapshot.txt"
    audit_md_path = (args.audit_md or (repo_root / "planning" / "audits" / "tx-fetch-2026-11-29.md")).resolve()
    log_path = (args.log or (repo_root / "target" / "test-logs" / "tx-fetch.jsonl")).resolve()

    all_errors: list[str] = []
    log_records: list[dict[str, Any]] = []

    for req_path in (manifest_path, provisions_path, terms_path, audit_md_path):
        if not req_path.is_file():
            all_errors.append(f"required file missing: {req_path}")

    if all_errors:
        write_jsonl_log(
            log_path,
            [{"event": "preflight", "result": "fail", "errors": all_errors}],
            {"result": "fail", "failures": len(all_errors)},
        )
        print(f"FAIL audit:tx-fetch ({len(all_errors)} errors); log: {log_path}", file=sys.stderr)
        for err in all_errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    cas = CasCache(cas_dir)
    expected_terms_sha256 = sha256_file(terms_path)
    try:
        manifest_rows = [
            json.loads(line)
            for line in manifest_path.read_text(encoding="utf-8").splitlines()
            if line.strip()
        ]
        provisions_doc = json.loads(provisions_path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        err = f"JSON parse error: {exc}"
        write_jsonl_log(
            log_path,
            [{"event": "json_parse", "result": "fail", "errors": [err]}],
            {"result": "fail", "failures": 1},
        )
        print(f"FAIL audit:tx-fetch (1 error); log: {log_path}\n  - {err}", file=sys.stderr)
        return 1
    md_text = audit_md_path.read_text(encoding="utf-8")

    manifest_errors = validate_manifest(manifest_rows, cas, expected_terms_sha256)
    all_errors.extend(manifest_errors)
    log_records.append(
        {
            "event": "manifest_audit",
            "manifest_rows": len(manifest_rows),
            "terms_sha256": expected_terms_sha256,
            "result": "pass" if not manifest_errors else "fail",
            "errors": manifest_errors,
        }
    )

    prov_errors, prov_events = validate_provisions_doc(provisions_doc, cas)
    all_errors.extend(prov_errors)
    log_records.extend(prov_events)

    md_errors = validate_markdown_audit(md_text, provisions_doc, cas)
    all_errors.extend(md_errors)
    log_records.append(
        {
            "event": "markdown_audit",
            "audit_md": str(audit_md_path.relative_to(repo_root))
            if audit_md_path.is_relative_to(repo_root)
            else str(audit_md_path),
            "result": "pass" if not md_errors else "fail",
            "errors": md_errors,
        }
    )

    neg_events: list[dict[str, Any]] = []
    if not args.skip_negatives:
        neg_errors, neg_events = run_planted_negatives(provisions_doc, md_text, cas)
        all_errors.extend(neg_errors)
        log_records.extend(neg_events)

    read_count = sum(1 for p in provisions_doc.get("provisions", []) if p.get("status") == "Read")
    unread_count = sum(1 for p in provisions_doc.get("provisions", []) if p.get("status") == "Unread")
    neg_passed = sum(1 for e in neg_events if e.get("result") == "pass")

    summary_base = {
        "audit_id": "audit:tx-fetch",
        "bead_id": "fdc-program-upi.1.6",
        "edition": provisions_doc.get("edition", ""),
        "label": provisions_doc.get("label", ""),
        "manifest_rows": len(manifest_rows),
        "provisions_checked": len(provisions_doc.get("provisions", [])),
        "read_count": read_count,
        "unread_count": unread_count,
        "planted_negatives_total": len(neg_events),
        "planted_negatives_passed": neg_passed,
        "failures": len(all_errors),
        "result": "pass" if not all_errors else "fail",
    }
    write_jsonl_log(log_path, log_records, summary_base)

    if all_errors:
        print(f"FAIL audit:tx-fetch ({len(all_errors)} errors); log: {log_path}", file=sys.stderr)
        for err in all_errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    distinct_blobs = len({m.get("cas_blake3") for m in manifest_rows if m.get("cas_blake3")})
    print(
        f"PASS audit:tx-fetch: {summary_base['provisions_checked']} provisions "
        f"({read_count} Read, {unread_count} Unread), {len(manifest_rows)} manifest rows "
        f"({distinct_blobs} distinct CAS blobs) verified via b3sum, "
        f"{neg_passed}/{len(neg_events)} planted negatives failed as expected; log: {log_path}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
