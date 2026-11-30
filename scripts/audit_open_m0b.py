#!/usr/bin/env python3
"""audit:open-m0b verifier for BD-229 (fdc-program-upi.1.78): the further M0 OPEN rulings of plan §39.2.

Python 3.11+ stdlib plus `b3sum`. Audits, never rules. Checks the dated record
`planning/audits/open-m0b-2026-11-30.toml`:

  1. The record's BLAKE3 re-derives against its `.b3` sidecar.
  2. Header: bead, audit name, ruler and ruler basis present.
  3. Exactly the four §39.2 items (OPEN-DEMAND-6, OPEN-GYM-14, OPEN-SUB-5, OPEN-DATA-11), each once.
  4. Each item: an ISO date, a substantive ruling, a rationale, `kind` ruling | fail-closed-default (a
     fail-closed default must equal the plan default verbatim), the agent-prepared input marked `prepared`
     with options and a default, and at least one pinned source row whose BLAKE3 re-derives from the plan part.
  5. Item invariants: OPEN-GYM-14's probabilities are recomputed by exact binomial; OPEN-DATA-11 keeps rows
     held under 260; OPEN-SUB-5 agrees with the BD-018 record it reaffirms; OPEN-DEMAND-6 keeps an unstated
     edition `Unknown` and names the < 20 rule.
  6. A ruling that changes a plan default must not leave an already-closed consumer bead un-rerun: a closed
     consumer requires `rerun_log` naming an existing log.
  7. Planted negatives: each mutation of the live record must fail with its expected code.

Writes JSONL (no personal data) to `target/test-logs/open-m0b.jsonl`.
"""

from __future__ import annotations

import argparse
import copy
import datetime as dt
import json
import math
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

BEAD_ID = "fdc-program-upi.1.78"
AUDIT_NAME = "audit:open-m0b"
REQUIRED_ITEMS = ("OPEN-DEMAND-6", "OPEN-GYM-14", "OPEN-SUB-5", "OPEN-DATA-11")
KINDS = ("ruling", "fail-closed-default")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
PLACEHOLDER_RE = re.compile(r"^\s*(?:|tbd|todo|tbc|n/?a|none|\?+|-+|pending|to be (?:decided|ruled))\s*\.?\s*$", re.I)
OPENING_RE = re.compile(
    r"\b(?:enable|open|allow|permit)s?\b[^.]{0,40}\b(?:real deployment|external distribution|reserved act)",
    re.I,
)


def b3_bytes(data: bytes) -> str:
    exe = shutil.which("b3sum")
    if exe is None:
        raise RuntimeError("b3sum not found on PATH")
    out = subprocess.run([exe, "--no-names"], input=data, capture_output=True, check=True, timeout=30).stdout
    digest = out.decode().strip()
    if not HEX64_RE.match(digest):
        raise RuntimeError(f"unexpected b3sum output: {digest!r}")
    return digest


def binom_tail_above(n: int, k: int, p: float) -> float:
    """P(X > k) for X ~ Binomial(n, p), summed exactly in log space."""
    total = 0.0
    for j in range(k + 1, n + 1):
        log_term = (math.lgamma(n + 1) - math.lgamma(j + 1) - math.lgamma(n - j + 1)
                    + j * math.log(p) + (n - j) * math.log1p(-p))
        total += math.exp(log_term)
    return total


def decimals(x: float) -> int:
    s = repr(x)
    return len(s.split(".")[1]) if "." in s else 0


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
    return re.sub(r"\s+", " ", s).strip().rstrip(".").casefold()


def audit(rec: dict[str, Any], repo: Path, statuses: dict[str, str]) -> list[tuple[str, str]]:
    """Structural and semantic checks on a parsed record. Returns (code, detail) failures."""
    f: list[tuple[str, str]] = []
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
        try:
            dt.date.fromisoformat(it.get("date", ""))
        except (TypeError, ValueError):
            f.append(("bad_date", f"{iid}: date={it.get('date')!r}"))
        if blank(it.get("ruling")):
            f.append(("blank_ruling", iid))
        if blank(it.get("rationale")):
            f.append(("blank_rationale", iid))
        if blank(it.get("question")):
            f.append(("blank_question", iid))
        if it.get("prepared_status") != "prepared" or blank(it.get("prepared_by")):
            f.append(("prepared_unmarked", f"{iid}: prepared_status={it.get('prepared_status')!r}"))
        if not it.get("options") or blank(it.get("default")):
            f.append(("prepared_incomplete", f"{iid}: options/default missing"))
        kind = it.get("kind")
        if kind not in KINDS:
            f.append(("bad_kind", f"{iid}: kind={kind!r}"))
        elif kind == "fail-closed-default" and isinstance(it.get("ruling"), str) and isinstance(it.get("default"), str):
            if norm(it["ruling"]) != norm(it["default"]):
                f.append(("fail_closed_mismatch", f"{iid}: ruling differs from the plan default"))
        if isinstance(it.get("ruling"), str) and OPENING_RE.search(it["ruling"]):
            f.append(("ruling_opens", iid))

        sources = it.get("source", [])
        if not sources:
            f.append(("missing_source", iid))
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

        f.extend(item_invariants(it, repo))
    return f


def item_invariants(it: dict[str, Any], repo: Path) -> list[tuple[str, str]]:
    f: list[tuple[str, str]] = []
    iid = it.get("id")
    ruling = it.get("ruling") if isinstance(it.get("ruling"), str) else ""
    if iid == "OPEN-GYM-14":
        try:
            n, k = int(it["observations"]), int(it["max_correct"])
            null_p, acc, leak_p = float(it["null_exceed_probability"]), float(it["leak_accuracy"]), float(it["leak_exceed_probability"])
        except (KeyError, TypeError, ValueError) as e:
            return [("gym14_fields", f"missing/invalid field: {e}")]
        if not (0 < k < n) or f"{k}/{n}" not in ruling:
            f.append(("gym14_threshold", f"ruling {ruling!r} does not state {k}/{n}"))
        got_null = binom_tail_above(n, k, 0.5)
        got_leak = binom_tail_above(n, k, acc)
        if round(got_null, decimals(null_p)) != null_p:
            f.append(("gym14_null_probability", f"recorded {null_p}, exact {got_null:.6f}"))
        if round(got_leak, decimals(leak_p)) != leak_p:
            f.append(("gym14_leak_probability", f"recorded {leak_p}, exact {got_leak:.6f}"))
        if got_null > 0.05:
            f.append(("gym14_false_alarm_too_high", f"no-leak exceed probability {got_null:.4f} > 0.05"))
        if blank(it.get("rotation")):
            f.append(("gym14_rotation", "rotation missing"))
    elif iid == "OPEN-DATA-11":
        low = ruling.casefold()
        if "260" not in ruling or "held" not in low or "not admitted" not in low:
            f.append(("data11_not_held", f"ruling {ruling!r} must keep rows held under 260 and not admitted"))
    elif iid == "OPEN-SUB-5":
        ref = repo / it.get("reaffirms", "")
        if not ref.is_file():
            f.append(("sub5_reaffirm_missing", str(it.get("reaffirms"))))
        else:
            text = ref.read_text(encoding="utf-8")
            row = next((ln for ln in text.splitlines() if ln.startswith("| OPEN-SUB-5 |")), "")
            if "local `xtask` only" not in row.casefold() or "local `xtask` only" not in ruling.casefold():
                f.append(("sub5_contradicts", "ruling disagrees with the BD-018 record it reaffirms"))
        if re.search(r"hosted (?:github )?actions? (?:are|is) (?:used|allowed|enabled)", ruling, re.I):
            f.append(("sub5_contradicts", "ruling enables hosted Actions"))
    elif iid == "OPEN-DEMAND-6":
        if it.get("min_deaths_rule") != 20 or "20" not in ruling:
            f.append(("demand6_rule", "the < 20 deaths rule is not named"))
        if it.get("unstated_renders") != "Unknown" or "`Unknown`" not in ruling or "never reliable" not in ruling.casefold():
            f.append(("demand6_unknown", "an edition stating no criterion must render `Unknown`, never Reliable"))
    return f


def planted(rec: dict[str, Any], raw: bytes, statuses: dict[str, str]) -> list[tuple[str, str, Any, dict[str, str]]]:
    """(name, expected failure code, mutated record or mutated bytes, statuses) for each planted negative."""
    out: list[tuple[str, str, Any, dict[str, str]]] = []

    def mut(name: str, code: str, fn, st: dict[str, str] | None = None) -> None:
        r = copy.deepcopy(rec)
        fn(r)
        out.append((name, code, r, st if st is not None else statuses))

    def item(r: dict[str, Any], iid: str) -> dict[str, Any]:
        return next(it for it in r["item"] if it["id"] == iid)

    mut("missing_item", "missing_item", lambda r: r.update(item=[it for it in r["item"] if it["id"] != "OPEN-DATA-11"]))
    mut("duplicate_item", "duplicate_item", lambda r: r["item"].append(copy.deepcopy(r["item"][0])))
    mut("blank_ruling", "blank_ruling", lambda r: item(r, "OPEN-SUB-5").update(ruling="  "))
    mut("tbd_ruling", "blank_ruling", lambda r: item(r, "OPEN-DEMAND-6").update(ruling="TBD"))
    mut("bad_date", "bad_date", lambda r: item(r, "OPEN-GYM-14").update(date="2026-13-40"))
    mut("missing_date", "bad_date", lambda r: item(r, "OPEN-DATA-11").pop("date"))
    mut("missing_ruler", "missing_ruler", lambda r: r.update(ruler=""))
    mut("missing_source", "missing_source", lambda r: item(r, "OPEN-GYM-14").update(source=[]))
    mut("source_row_drift", "source_row_drift", lambda r: item(r, "OPEN-DATA-11")["source"][0].update(row_blake3="0" * 64))
    mut("prepared_marked_performed", "prepared_unmarked", lambda r: item(r, "OPEN-DEMAND-6").update(prepared_status="performed"))
    mut("fail_closed_mismatch", "fail_closed_mismatch", lambda r: item(r, "OPEN-GYM-14").update(ruling="240/400; yearly rotation"))
    mut("data11_admits", "data11_not_held",
        lambda r: item(r, "OPEN-DATA-11").update(kind="ruling", ruling="Admitted under the theme licence"))
    mut("gym14_wrong_probability", "gym14_null_probability", lambda r: item(r, "OPEN-GYM-14").update(null_exceed_probability=0.0012))
    mut("gym14_loose_threshold", "gym14_false_alarm_too_high",
        lambda r: item(r, "OPEN-GYM-14").update(max_correct=205, ruling="205/400; yearly rotation", default="205/400; yearly rotation",
                                                null_exceed_probability=0.2946, leak_exceed_probability=1.0))
    mut("sub5_hosted", "sub5_contradicts", lambda r: item(r, "OPEN-SUB-5").update(ruling="Hosted GitHub Actions are used."))
    mut("demand6_reliable_when_unstated", "demand6_unknown",
        lambda r: item(r, "OPEN-DEMAND-6").update(ruling=item(r, "OPEN-DEMAND-6")["ruling"].replace("never Reliable", "Reliable")))
    mut("ruling_opens_real", "ruling_opens", lambda r: item(r, "OPEN-DATA-11").update(ruling="Held (260); not admitted; enables Real deployment"))
    closed = dict(statuses)
    closed["fdc-program-upi.1.69"] = "closed"
    mut("consumer_closed_without_rerun", "consumer_closed_without_rerun", lambda r: None, closed)
    tampered = raw.replace(b"222/400", b"223/400", 1)
    out.append(("record_tamper", "digest_mismatch", tampered, statuses))
    return out


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    ap = argparse.ArgumentParser(description="Verify the BD-229 audit:open-m0b record and its planted negatives.")
    ap.add_argument("--record", type=Path, default=repo / "planning/audits/open-m0b-2026-11-30.toml")
    ap.add_argument("--log", type=Path, default=repo / "target/test-logs/open-m0b.jsonl")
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
    pinned = sidecar.read_text(encoding="utf-8").split()[0] if sidecar.is_file() else None
    now = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    live = audit(rec, repo, statuses)
    if pinned != digest:
        live.insert(0, ("digest_mismatch", f"sidecar={pinned} actual={digest}"))
    entries: list[dict[str, Any]] = [{
        "bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "check": "live_record", "kind": "positive",
        "record_blake3": digest, "items": [it.get("id") for it in rec.get("item", [])],
        "status": "pass" if not live else "fail", "failures": [c for c, _ in live],
        "detail": "; ".join(f"{c}: {d}" for c, d in live),
    }]

    for name, code, case, st in planted(rec, raw, statuses):
        if isinstance(case, bytes):
            got = [("digest_mismatch", "")] if b3_bytes(case) != pinned else []
        else:
            got = audit(case, repo, st)
        codes = [c for c, _ in got]
        entries.append({
            "bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "check": f"planted:{name}", "kind": "negative",
            "expected": code, "observed": codes, "status": "pass" if code in codes else "fail",
        })

    neg = [e for e in entries if e["kind"] == "negative"]
    neg_ok = sum(e["status"] == "pass" for e in neg)
    ok = not live and neg_ok == len(neg)
    entries.append({"bead": BEAD_ID, "audit": AUDIT_NAME, "ts": now, "summary": True, "live_pass": not live,
                    "planted_passed": neg_ok, "planted_total": len(neg), "record_blake3": digest,
                    "status": "pass" if ok else "fail"})
    args.log.parent.mkdir(parents=True, exist_ok=True)
    args.log.write_text("".join(json.dumps(e, sort_keys=True) + "\n" for e in entries), encoding="utf-8")

    if not ok:
        print(f"FAIL {AUDIT_NAME}: live={'pass' if not live else live} planted={neg_ok}/{len(neg)} log={args.log}", file=sys.stderr)
        for e in neg:
            if e["status"] == "fail":
                print(f"  - {e['check']}: expected {e['expected']}, observed {e['observed']}", file=sys.stderr)
        return 1
    print(f"PASS {AUDIT_NAME}: blake3={digest} items={','.join(REQUIRED_ITEMS)} planted={neg_ok}/{len(neg)} log={args.log}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
