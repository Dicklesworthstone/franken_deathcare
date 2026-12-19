#!/usr/bin/env python3
"""Internal DSR quality checks. No publishing, elevated operator execution or golden writes.

Use DSR_REPOS_FILE="$PWD/scripts/owner-verification.yaml" dsr quality
--tool fdcare-inputs --work-dir "$PWD" for the offline source check. The separate
fdcare-producer check requires the admitted fingerprint to match today's bytes.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import tomllib

ROOT = Path(__file__).resolve().parents[1]
NIGHTLY = "nightly-2026-08-31"
STABLE = "1.100"
S0 = "crates/fdcare-core"
INGEST = "closures/ingest"
ROOT_FILES = ("Cargo.toml", "LICENSE", "rust-toolchain.toml")
REQUIRED = (*ROOT_FILES, f"{S0}/Cargo.toml", f"{S0}/src/lib.rs",
            *(f"{INGEST}/{s}" for s in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
                                        "src/lib.rs", "src/main.rs", "build.rs")))
MANIFEST = "--manifest-path closures/ingest/Cargo.toml"
SERIAL = "-- --test-threads=1"

# Fixed arguments only. Archived inputs are never interpreted or executed.
JOBS = {
    "s0": "check --locked -p fdcare-core --all-targets",
    "cli-build": "build --locked -p fdcare-cli -p xtask --bins",
    "lint": ("clippy --locked -p fdcare-core -p fdcare-world -p fdcare-ledger -p fdcare-law "
             "-p fdcare-runtime -p fdcare-cli -p xtask --all-targets -- -D warnings"),
    "law": f"test --locked -p fdcare-law {SERIAL}",
    "runtime": f"test --locked -p fdcare-runtime --lib {SERIAL}",
    "rules-candidates": ("test --locked -p fdcare-cli --test rules_reads "
                         "export_rule_envelope_candidates -- --ignored --exact --nocapture"),
    "orientation-candidates": ("test --locked -p fdcare-cli --test orientation "
                               "export_orientation_envelope_candidates -- --ignored --exact --nocapture"),
    "parity": "run --locked -p xtask -- check-parity --json",
    "envelopes": "run --locked -p xtask -- check-envelopes --json",
    "cli": f"test --locked -p fdcare-cli {SERIAL}",
    "operator-build": ("test --locked -p fdcare-cli --test forecast_resolve_operator "
                       "--no-run --message-format=json"),
    "lab": "build --locked -p fdcare-runtime --bin fdcare-lab",
    "sealer": "build --locked -p fdcare-sealer --bin fdcare-sealer",
    "ingest-build": f"build --locked {MANIFEST} --bin fdcare-ingest",
    "artifact-admission": f"test --locked -p xtask --test ingest_artifact_admission {SERIAL}",
    "integration": f"test --locked -p fdcare-core -p fdcare-world -p fdcare-ledger -p fdcare-law -p xtask {SERIAL}",
    "formats": "run --locked -p xtask -- freeze-formats --check --json",
    "ingest-lint": f"clippy --locked {MANIFEST} --all-targets -- -D warnings",
    "ingest-test": f"test --locked {MANIFEST} {SERIAL}",
    "mortality": f"test --locked {MANIFEST}",
    "measure": "test --locked -p xtask --test owner_verification",
    "airlock-inputs": "run --locked -p xtask -- check-airlock --inputs-only",
}
EXPORT = {"rules-candidates": "FDCARE_RULES_EXPORT_GOLDENS",
          "orientation-candidates": "FDCARE_ORIENTATION_EXPORT_GOLDENS"}


class Refused(ValueError):
    """A missing prerequisite or evidence mismatch. Messages carry no process output."""


def require(condition, detail):
    if not condition:
        raise Refused(detail)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, stderr=subprocess.DEVNULL, timeout=60)


def read_json(raw):
    def distinct(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "duplicate response field")
        return obj

    try:
        return json.loads(raw, object_pairs_hook=distinct)
    except (UnicodeError, json.JSONDecodeError):
        raise Refused("malformed JSON response") from None


def digest(data):
    value = subprocess.check_output(["b3sum", "--no-names"], input=data, timeout=60).decode().strip()
    require(re.fullmatch("[0-9a-f]{64}", value), "invalid BLAKE3 output")
    return value


def frame(data):
    return len(data).to_bytes(8, "little") + data


def fingerprints(files):
    """Independently reproduce the v2 build producer and the depth-first S0 tree digest."""
    require(set(REQUIRED) <= files.keys(), "missing build input")
    closure = bytearray(b"fdcare:ingest-closure:v2\0")
    for name, content in sorted(files.items()):
        parts = name.split("/")
        require(name in ROOT_FILES or name.startswith((S0 + "/", INGEST + "/")),
                "unexpected closure input")
        require("\\" not in name and "\0" not in name and all(
            p not in ("", ".", "..", ".git", "target") and not p.startswith(".rch-target")
            for p in parts), "invalid closure path")
        closure.extend(frame(name.encode()))
        closure.extend(frame(content))
    sibling = bytearray(f"fdcare:airlock-tree:v1:{S0}\0".encode())
    for name in sorted(files, key=lambda n: n.split("/")):
        if name.startswith(S0 + "/"):
            sibling.extend(name[len(S0) + 1:].encode() + b"\0" + frame(files[name]))
    return digest(closure), digest(sibling)


def source_files(root):
    files = {}

    def visit(path):
        require(not path.is_symlink(), "symlink in build inputs")
        if path.is_dir():
            for child in path.iterdir():
                if child.name not in ("target", ".git") and not child.name.startswith(".rch-target"):
                    visit(child)
        else:
            require(path.is_file(), "unreadable build input")
            files[path.relative_to(root).as_posix()] = path.read_bytes()

    for name in (*ROOT_FILES, INGEST, S0):
        require(not (root / name).parent.is_symlink(), "redirected input directory")
        visit(root / name)
    check_toolchains(files)
    return files


def check_toolchains(files):
    for name in ("rust-toolchain.toml", f"{INGEST}/rust-toolchain.toml"):
        require(name in files, "missing toolchain")
        require(tomllib.loads(files[name].decode())["toolchain"]["channel"] == NIGHTLY,
                "toolchain mismatch")


def check_producer(row, measured):
    closure, sibling = measured
    require(row["closure"] == row["producer"] == closure, "514 producer mismatch")
    require(row["sibling_trees"] == [{"path": S0, "digest": sibling}], "514 sibling mismatch")


def no_hosted_definitions(root):
    directory = root / ".github/workflows"
    require(not directory.is_symlink() and not directory.parent.is_symlink(), "redirected configuration")
    if directory.exists():
        require(all(p.suffix.lower() not in (".yaml", ".yml") for p in directory.iterdir()),
                "hosted workflow present")


def inputs():
    no_hosted_definitions(ROOT)
    files = source_files(ROOT)
    measured = fingerprints(files)
    rows = tomllib.loads((ROOT / "registries/airlocks.toml").read_text())["airlock"]
    active = [r for r in rows if r["bin"] == "fdcare-ingest" and r["status"] == "active"]
    require(len(active) == 1, "expected one active ingest airlock")
    match = True
    try:
        check_producer(active[0], measured)
    except Refused:
        match = False
    return {"inputs": len(files), "closure": measured[0], "sibling": measured[1],
            "matches_airlock": match, "artifact_admission": False}


def command(job):
    channel = STABLE if job == "s0" else NIGHTLY
    return ["cargo", "+" + channel, *JOBS[job].split()]


def remote_result(result, status, argv, worker):
    """Never infer a build result from the wrapper exit alone."""
    if result.get("outcome") == "refused":
        raise Refused("remote refused")
    require(result.get("command") == " ".join(argv), "worker command mismatch")
    require(result.get("outcome") == "completed" and result.get("location") == "remote",
            "remote completion unavailable")
    require(result.get("worker_id") == worker and worker, "wrong worker")
    code = result.get("remote_exit_code")
    require(type(code) is int and 0 <= code <= 255, "no terminal worker exit")
    require(code or status == 0, "wrapper did not confirm delivery")
    return code


def linux_worker(hosts, worker):
    require(re.fullmatch(r"[A-Za-z0-9_.-]+", worker), "single owner worker required")
    host = hosts.get(worker)
    require(isinstance(host, dict) and host.get("platform") == "linux/amd64"
            and host.get("enabled", True) is True, "worker not enabled for owner Linux verification")
    return "x86_64-unknown-linux-gnu"


def overlay_digest():
    changes = git("diff", "--binary", "--no-ext-diff", "--no-textconv", "--no-renames", "HEAD")
    overlay = bytearray(frame(changes))
    for name in sorted(git("ls-files", "--others", "--exclude-standard", "-z").split(b"\0")):
        if name:
            path = ROOT / os.fsdecode(name)
            require(not path.is_symlink() and path.is_file(), "unexpected overlay input")
            overlay.extend(frame(name) + frame(path.read_bytes()))
    return hashlib.sha256(overlay).hexdigest()


def run_remote(job, revision, worker, evidence):
    argv = command(job)
    evidence.update(command=argv, toolchain=argv[1][1:], role="dispatcher")
    require(os.environ.get("FDCARE_OWNER_REVISION") == revision, "candidate revision mismatch")
    require(not git("status", "--porcelain=v1", "--untracked-files=all"), "clean candidate required")
    inventory = Path.home() / ".config/dsr/hosts.yaml"
    hosts = read_json(subprocess.check_output(["yq", "-o=json", ".hosts", str(inventory)],
                                              stderr=subprocess.DEVNULL, timeout=15))
    require(isinstance(hosts, dict), "invalid owner inventory")
    evidence.update(target=linux_worker(hosts, worker), worker=worker)
    require(shutil.which("cargo") == str(Path.home() / ".rch/shims/cargo"), "managed shim required")
    require(not any(os.environ.get(k) for k in ("RCH_CARGO_WRAPPER_BYPASS", "RCH_REAL_CARGO",
                                                "RCH_SHIM_BYPASS", "RCH_SHIM_LOCAL_IDE", "RCH_WORKERS",
                                                "RUSTC_WORKSPACE_WRAPPER", "RUSTC_WRAPPER", "RUSTC",
                                                "CARGO_BUILD_TARGET", "RUSTUP_TOOLCHAIN")),
            "unexpected compiler override")
    require(os.environ.get("RCH_ENABLED", "1") == "1", "RCH disabled")
    subprocess.run(["sbh", "check", "--need", "20G"], cwd=ROOT, check=True,
                   stdout=subprocess.DEVNULL, timeout=30)
    subprocess.run(["df", "-h", os.environ["BUILD_SSD"]], check=True,
                   stdout=subprocess.DEVNULL, timeout=30)
    env = dict(os.environ, RCH_REQUIRE_REMOTE="1", RCH_OUTPUT_FORMAT="json", RCH_WORKER=worker)
    for variable in EXPORT.values():
        env.pop(variable, None)
    if job in EXPORT:
        env[EXPORT[job]] = "1"
        env["RCH_ENV_ALLOWLIST"] = EXPORT[job]
    # The managed shim dispatches directly to RCH. Never replay a failed command locally.
    try:
        proc = subprocess.run(argv, cwd=ROOT, env=env, capture_output=True,
                              timeout=int(os.environ.get("DSR_QUALITY_TIMEOUT", "3600")))
    except subprocess.TimeoutExpired:
        raise Refused("completion unconfirmed, reconcile existing RCH job before retry") from None
    evidence.update(wrapper_exit=proc.returncode, result_sha256=hashlib.sha256(proc.stdout).hexdigest(),
                    diagnostics_sha256=hashlib.sha256(proc.stderr).hexdigest())
    result = read_json(proc.stdout)
    require(isinstance(result, dict), "invalid worker response")
    code = remote_result(result, proc.returncode, argv, worker)
    evidence.update(remote_exit=code)
    require(git("rev-parse", "HEAD").decode().strip() == revision and
            not git("status", "--porcelain=v1", "--untracked-files=all") and
            inputs()["closure"] == evidence["closure"], "candidate moved")
    return code


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("job", choices=["inputs", "producer", *JOBS])
    job = parser.parse_args().job
    start = time.monotonic_ns()
    evidence = {"step": job, "role": "source-check", "artifact_admission": False,
                "operator_verified": False}
    try:
        revision = git("rev-parse", "HEAD").decode().strip()
        evidence.update(revision=revision, overlay_sha256=overlay_digest())
        evidence.update(inputs())
        if job == "producer" and not evidence["matches_airlock"]:
            evidence["refusal"] = 514
            raise Refused("514 producer or sibling mismatch")
        code = 0
        if job in JOBS:
            code = run_remote(job, revision, os.environ.get("FDCARE_OWNER_WORKER", ""), evidence)
        require(git("rev-parse", "HEAD").decode().strip() == revision and
                overlay_digest() == evidence["overlay_sha256"], "source changed during verification")
        evidence["outcome"] = "failed" if code else "passed"
    except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        evidence.update(outcome="unverified",
                        reason=str(exc) if isinstance(exc, Refused) else type(exc).__name__)
        code = 8 if evidence.get("refusal") == 514 else 2
    evidence.update(exit=code, elapsed_ms=(time.monotonic_ns() - start) // 1_000_000)
    print(json.dumps(evidence, sort_keys=True))
    return code


if __name__ == "__main__":
    sys.exit(main())
