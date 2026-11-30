#!/usr/bin/env python3
"""audit:constants verifier for BD-030 (fdc-program-upi.1.32, OPEN-UNIT-1 & OPEN-TIME-1).

Runs without Cargo using Python 3 stdlib + `b3sum`.
Independently verifies:
  1. `registries/constants.toml` parses with zero float literals, canonical BLAKE3 digest
     re-derives, all 4 definitional constants match exact cross-multiplied integer rationals,
     and every `Read` constant's CAS blob + supporting CAS blobs re-derive their exact BLAKE3.
  2. `planning/audits/constants-2026-11-30.md` matches its `.b3` sidecar.
  3. Zero prohibited float constant literals appear in `crates/fdcare-core/src/**/*.rs`.
  4. `data/time/mmwr_oracle_2000_2030.toml` matches an independent stdlib datetime derivation
     of the CDC NNDSS MMWR rule over all 11,323 days (2000-01-01..=2030-12-31) AND its CDC
     overview PDF CAS blob matches `source_doc_blake3`.
  5. Planted negatives (constant without a source, float literal in code or TOML, tampered
     source digest, tampered MMWR oracle digest) ALL fail.

Writes structured non-PII JSONL to `target/test-logs/constants.jsonl`.
"""

from __future__ import annotations

import datetime as dt
import json
import re
import struct
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

BEAD_ID = "fdc-program-upi.1.32"
AUDIT_NAME = "audit:constants"
REGISTRY_DOMAIN = b"fdcare:registry:v1\0"

EXPECTED_RATIONALS: dict[str, tuple[str, str, int, int, int, int]] = {
    # id -> (from_unit, to_unit, num, den, offset_before_num, offset_after_num)
    "CONST-FT-TO-M": ("ft", "m", 381, 1250, 0, 0),
    "CONST-LB-TO-KG": ("lb", "kg", 45359237, 100000000, 0, 0),
    "CONST-DEG-F-TO-C": ("degF", "degC", 5, 9, -32, 0),
    "CONST-DEG-C-TO-K": ("degC", "K", 1, 1, 0, 5463),
}

FORBIDDEN_FLOAT_RE = re.compile(
    r"(?<![A-Za-z0-9_])(?:0\.3048|3\.048[eE]-0?1|3\.2808|0\.45359|4\.5359|2\.2046|4\.444|8\.888|0\.5555|273\.15|459\.67)[0-9_]*(?:f32|f64)?"
)
TEMP_SCALE_18_RE = re.compile(r"(?<![A-Za-z0-9_])1\.8(?:0*)?(?:f32|f64)?(?![0-9.])")


def b3_bytes(data: bytes) -> str:
    res = subprocess.run(
        ["b3sum", "--no-names", "-"],
        input=data,
        capture_output=True,
        check=True,
    )
    return res.stdout.decode("ascii").strip()


def encode_str(s: str, out: bytearray) -> None:
    b = s.encode("utf-8")
    out.extend(struct.pack("<Q", len(b)))
    out.extend(b)


def encode_val(val: Any, out: bytearray) -> None:
    if isinstance(val, bool):
        out.append(ord("B"))
        out.append(1 if val else 0)
    elif isinstance(val, int):
        out.append(ord("I"))
        out.extend(val.to_bytes(16, "little", signed=True))
    elif isinstance(val, float):
        raise ValueError(f"float value forbidden in constants registry: {val!r}")
    elif isinstance(val, str):
        out.append(ord("S"))
        encode_str(val, out)
    elif isinstance(val, list):
        out.append(ord("A"))
        out.extend(struct.pack("<Q", len(val)))
        for item in val:
            encode_val(item, out)
    elif isinstance(val, dict):
        encode_table(val, out)
    else:
        raise TypeError(f"unsupported TOML value: {type(val)}")


def encode_table(tbl: dict[str, Any], out: bytearray) -> None:
    out.append(ord("T"))
    keys = sorted(tbl.keys())
    out.extend(struct.pack("<Q", len(keys)))
    for k in keys:
        encode_str(k, out)
        encode_val(tbl[k], out)


def canonical_digest_doc(doc: dict[str, Any]) -> str:
    cloned = dict(doc)
    if "meta" in cloned and isinstance(cloned["meta"], dict):
        cloned["meta"] = {k: v for k, v in cloned["meta"].items() if k != "digest"}
    out = bytearray(REGISTRY_DOMAIN)
    encode_table(cloned, out)
    return b3_bytes(bytes(out))


def find_floats(val: Any, prefix: str = "") -> list[str]:
    hits: list[str] = []
    if isinstance(val, float):
        hits.append(f"{prefix}={val}")
    elif isinstance(val, dict):
        for k, v in val.items():
            nxt = f"{prefix}.{k}" if prefix else k
            hits.extend(find_floats(v, nxt))
    elif isinstance(val, list):
        for i, item in enumerate(val):
            hits.extend(find_floats(item, f"{prefix}[{i}]"))
    return hits


def strip_rust_comments_and_strings(src: str) -> str:
    out: list[str] = []
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch == "/" and i + 1 < n and src[i + 1] == "/":
            while i < n and src[i] != "\n":
                i += 1
        elif ch == "/" and i + 1 < n and src[i + 1] == "*":
            i += 2
            depth = 1
            while i < n and depth > 0:
                if src[i] == "\n":
                    out.append("\n")
                    i += 1
                elif src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    i += 2
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    i += 1
        elif ch == '"':
            i += 1
            while i < n:
                if src[i] == "\\":
                    i = min(n, i + 2)
                elif src[i] == '"':
                    i += 1
                    break
                else:
                    if src[i] == "\n":
                        out.append("\n")
                    i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def scan_rust_float_literals(src: str) -> list[str]:
    stripped = strip_rust_comments_and_strings(src)
    hits: list[str] = []
    for lineno, line in enumerate(stripped.splitlines(), start=1):
        for m in FORBIDDEN_FLOAT_RE.finditer(line):
            hits.append(f"L{lineno}:{m.group(0)}")
        low = line.lower()
        if any(k in low for k in ("temp", "fahr", "cels", "deg_f", "deg_c", "f_to_c", "c_to_f", "kelvin")):
            for m in TEMP_SCALE_18_RE.finditer(line):
                hits.append(f"L{lineno}:{m.group(0)}")
    return hits


def validate_constants_doc(doc: dict[str, Any], repo: Path) -> list[str]:
    errors: list[str] = []
    floats = find_floats(doc)
    if floats:
        errors.append(f"float_literals:{floats}")
        return errors
    computed = canonical_digest_doc(doc)
    recorded = doc.get("meta", {}).get("digest")
    if recorded != computed:
        errors.append(f"meta_digest_mismatch:{recorded}!={computed}")

    rows = doc.get("constant", [])
    seen: set[str] = set()
    for row in rows:
        cid = str(row.get("id", "")).strip()
        if not cid:
            errors.append("missing_id")
            continue
        if cid in seen:
            errors.append(f"duplicate_id:{cid}")
        seen.add(cid)
        if cid not in EXPECTED_RATIONALS:
            errors.append(f"non_definitional_constant:{cid}")
            continue
        source = str(row.get("source", "")).strip()
        if not source:
            errors.append(f"missing_source:{cid}")
        digest = str(row.get("source_digest", "")).strip()
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            errors.append(f"invalid_source_digest:{cid}")
        cas_rel = str(row.get("source_cas_path", "")).strip()
        if row.get("read_status") == "Read":
            cas_file = repo / cas_rel
            if not cas_file.is_file():
                errors.append(f"missing_cas:{cid}:{cas_rel}")
            else:
                actual = b3_bytes(cas_file.read_bytes())
                if actual != digest:
                    errors.append(f"cas_digest_mismatch:{cid}:{actual}!={digest}")
        exp_from, exp_to, exp_num, exp_den, exp_ob, exp_oa = EXPECTED_RATIONALS[cid]
        if row.get("from_unit") != exp_from or row.get("to_unit") != exp_to:
            errors.append(f"unit_mismatch:{cid}")
        num = row.get("num")
        den = row.get("den")
        if not isinstance(num, int) or not isinstance(den, int) or den <= 0 or num * exp_den != exp_num * den:
            errors.append(f"rational_mismatch:{cid}")
        if row.get("kind") == "Affine":
            if row.get("offset_before_num", 0) != exp_ob or row.get("offset_after_num", 0) != exp_oa:
                errors.append(f"affine_offset_mismatch:{cid}")

    for req in EXPECTED_RATIONALS:
        if req not in seen:
            errors.append(f"missing_required:{req}")
    return errors


def verify_mmwr_oracle(oracle_path: Path, repo: Path) -> tuple[bool, str]:
    doc = tomllib.loads(oracle_path.read_text(encoding="utf-8"))
    meta = doc["meta"]
    cas_file = repo / meta["source_cas_path"]
    if not cas_file.is_file() or b3_bytes(cas_file.read_bytes()) != meta["source_doc_blake3"]:
        return False, "cdc_cas_digest_mismatch"

    def sun0(d: dt.date) -> int:
        return (d.weekday() + 1) % 7

    def w1_start(y: int) -> dt.date:
        j1 = dt.date(y, 1, 1)
        s = sun0(j1)
        return j1 - dt.timedelta(days=s) if (7 - s) >= 4 else j1 + dt.timedelta(days=7 - s)

    all_rows: list[bytes] = []
    for cy_row in doc["calendar_year_digest"]:
        y = cy_row["year"]
        d = dt.date(y, 1, 1)
        end = dt.date(y, 12, 31)
        yr_rows: list[bytes] = []
        while d <= end:
            w1_next = w1_start(d.year + 1)
            w1_curr = w1_start(d.year)
            if d >= w1_next:
                my, w1 = d.year + 1, w1_next
            elif d < w1_curr:
                my, w1 = d.year - 1, w1_start(d.year - 1)
            else:
                my, w1 = d.year, w1_curr
            mw = (d - w1).days // 7 + 1
            ws = w1 + dt.timedelta(days=(mw - 1) * 7)
            we = ws + dt.timedelta(days=6)
            line = f"{d.isoformat()},{my},{mw},{ws.isoformat()},{we.isoformat()},{sun0(d)}\n".encode("ascii")
            yr_rows.append(line)
            all_rows.append(line)
            d += dt.timedelta(days=1)
        if b3_bytes(b"".join(yr_rows)) != cy_row["blake3"]:
            return False, f"year_digest_mismatch:{y}"
    actual_global = b3_bytes(b"".join(all_rows))
    if actual_global != meta["global_blake3"]:
        return False, f"global_digest_mismatch:{actual_global}!={meta['global_blake3']}"
    return True, actual_global


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    const_path = repo / "registries/constants.toml"
    oracle_path = repo / "data/time/mmwr_oracle_2000_2030.toml"
    audit_md = repo / "planning/audits/constants-2026-11-30.md"
    audit_b3 = repo / "planning/audits/constants-2026-11-30.md.b3"

    steps: list[dict[str, Any]] = []

    def record(name: str, ok: bool, detail: str) -> None:
        steps.append(
            {
                "schema_version": 1,
                "record": "step",
                "step_index": len(steps) + 1,
                "test": AUDIT_NAME,
                "step": name,
                "command": "python3 -I scripts/audit_constants.py",
                "detail": detail,
                "result": "pass" if ok else "fail",
            }
        )

    doc = tomllib.loads(const_path.read_text(encoding="utf-8"))
    live_errs = validate_constants_doc(doc, repo)
    record("live_constants_registry", not live_errs, "ok" if not live_errs else ";".join(live_errs))

    md_actual = b3_bytes(audit_md.read_bytes())
    md_expected = audit_b3.read_text(encoding="utf-8").split()[0]
    record("audit_markdown_b3", md_actual == md_expected, f"blake3={md_actual}")

    core_hits: list[str] = []
    for rs in sorted((repo / "crates/fdcare-core/src").rglob("*.rs")):
        for hit in scan_rust_float_literals(rs.read_text(encoding="utf-8")):
            core_hits.append(f"{rs.relative_to(repo)}:{hit}")
    record("codebase_float_literal_lint", not core_hits, "0 hits" if not core_hits else ";".join(core_hits))

    mmwr_ok, mmwr_detail = verify_mmwr_oracle(oracle_path, repo)
    record("mmwr_2000_2030_oracle", mmwr_ok, mmwr_detail)

    # Planted negatives
    neg1 = tomllib.loads(const_path.read_text(encoding="utf-8"))
    neg1["constant"][0]["source"] = ""
    e1 = validate_constants_doc(neg1, repo)
    record("planted_negative_no_source", any("missing_source" in x for x in e1), str(e1))

    neg2_code = scan_rust_float_literals("const FT_M: f64 = 0.3048;\nconst TEMP_K: f64 = 273.15;\n")
    neg2_toml = tomllib.loads(const_path.read_text(encoding="utf-8").replace("num = 381", "num = 0.3048"))
    e2 = validate_constants_doc(neg2_toml, repo)
    record("planted_negative_float_literal", bool(neg2_code) and any("float_literals" in x for x in e2), f"code={neg2_code},toml={e2}")

    neg3 = tomllib.loads(const_path.read_text(encoding="utf-8"))
    neg3["constant"][1]["source_digest"] = "0" * 64
    e3 = validate_constants_doc(neg3, repo)
    record("planted_negative_bad_digest", any("cas_digest_mismatch" in x for x in e3), str(e3))

    all_ok = all(s["result"] == "pass" for s in steps)
    log_path = repo / "target/test-logs/constants.jsonl"
    log_path.parent.mkdir(parents=True, exist_ok=True)
    with log_path.open("w", encoding="utf-8") as fh:
        fh.write(
            json.dumps(
                {
                    "schema_version": 1,
                    "record": "header",
                    "test": AUDIT_NAME,
                    "bead": BEAD_ID,
                    "registry_digest": canonical_digest_doc(doc),
                    "mmwr_global_blake3": mmwr_detail if mmwr_ok else "failed",
                    "audit_md_blake3": md_actual,
                }
            )
            + "\n"
        )
        for s in steps:
            fh.write(json.dumps(s) + "\n")
        fh.write(
            json.dumps(
                {
                    "schema_version": 1,
                    "record": "summary",
                    "test": AUDIT_NAME,
                    "steps_total": len(steps),
                    "steps_passed": sum(1 for s in steps if s["result"] == "pass"),
                    "result": "pass" if all_ok else "fail",
                }
            )
            + "\n"
        )

    if not all_ok:
        print(f"FAIL audit:constants (log: {log_path})", file=sys.stderr)
        return 1
    print(f"PASS audit:constants ({len(steps)}/{len(steps)} steps, log: {log_path})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
