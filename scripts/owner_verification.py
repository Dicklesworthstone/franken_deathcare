#!/usr/bin/env python3
"""Internal DSR quality checks. No publishing, elevated operator execution or golden writes.

Use DSR_REPOS_FILE="$PWD/scripts/owner-verification.yaml" dsr quality
--tool fdcare-inputs --work-dir "$PWD" for the offline source check. The separate
fdcare-producer check requires the admitted fingerprint to match today's bytes.
"""

import argparse
import hashlib
import hmac
import io
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import sys
import time
import tomllib
import zipfile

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
GOLDENS = ROOT / "crates/fdcare-cli/tests/goldens/envelopes"
EXPORT_FILES = {
    "rules-candidates": ("rules_show", "rules_coverage", "rules_evaluate",
                         "rules_evaluate_09", "rules_show_stale"),
    "orientation-candidates": ("triage", "next"),
}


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
    # RCH uses shell_words::join, which can quote options containing '='.
    command_line = result.get("command")
    require(isinstance(command_line, str) and shlex.split(command_line) == argv,
            "worker command mismatch")
    require(result.get("outcome") == "completed" and result.get("location") == "remote",
            "remote completion unavailable")
    require(result.get("worker_id") == worker and worker, "wrong worker")
    code = result.get("remote_exit_code")
    require(type(code) is int and 0 <= code <= 255, "no terminal worker exit")
    require(status == code, "wrapper did not confirm delivery")
    # A completed, nonzero RCH exit can carry a diagnostic error code. It
    # still needs the same terminal acknowledgment as a successful command.
    require(result.get("api_version") == "1.0" and not result.get("fallback_reason")
            and (code != 0 or not result.get("error_code")), "invalid remote completion")
    admission = result.get("admission")
    require(isinstance(admission, dict) and admission.get("worker_id") == worker
            and admission.get("strict_remote") is True
            and admission.get("terminal_acknowledged") is True,
            "unconfirmed remote admission")
    wrapper = admission.get("local_wrapper_id")
    build = admission.get("remote_build_id")
    require(isinstance(wrapper, str) and re.fullmatch(
        r"rchw-[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}", wrapper)
        and isinstance(build, str) and re.fullmatch(r"[1-9][0-9]{0,18}", build)
        and int(build) < 2**63, "invalid remote job identity")
    fingerprint = admission.get("caller_command_fingerprint")
    require(isinstance(fingerprint, str)
            and hmac.compare_digest(fingerprint, "blake3:" + digest(command_line.encode())),
            "remote admission command mismatch")
    return code


def record_remote_result(evidence, result, status, argv, worker):
    """Retain a reported exit on delivery failure without certifying it as a worker result."""
    require(isinstance(result, dict), "invalid worker response")
    reported = result.get("remote_exit_code")
    if type(reported) is int and 0 <= reported <= 255:
        evidence["reported_remote_exit"] = reported
    code = remote_result(result, status, argv, worker)
    evidence.update(remote_exit=code, admission={field: result["admission"][field] for field in (
        "local_wrapper_id", "remote_build_id", "terminal_acknowledged", "strict_remote",
        "caller_command_fingerprint")})
    return code


def test_counts(job, output):
    """Cargo can succeed with zero tests. Count completed libtest suites, including doctests."""
    summaries = re.findall(rb"^test result: (.*)$", output, re.MULTILINE)
    passed = ignored = 0
    for line in summaries:
        counts = re.fullmatch(
            rb"ok\. ([0-9]+) passed; 0 failed; ([0-9]+) ignored; [0-9]+ measured; "
            rb"[0-9]+ filtered out; finished in [0-9]+\.[0-9]+s\r?", line)
        require(counts, "failed or malformed test summary")
        passed += int(counts[1])
        ignored += int(counts[2])
    require(passed > 0, "no passing tests observed")
    if job in EXPORT:
        require((len(summaries), passed, ignored) == (1, 1, 0)
                and output.splitlines().count(b"running 1 test") == 1, "expected exactly one exporter")
    if job == "measure":
        require(len(summaries) == 1 and passed >= 2, "incomplete measurement suite")
        before_summary = output.split(b"test result: ", 1)[0].splitlines()
        for test in (b"verify_control_requires_independent_targets_without_receipt_emission",
                     b"owner_control_reproduces_and_replays_the_identical_crossing"):
            results = [line for line in before_summary if line.startswith(b"test " + test + b" ... ")]
            require(results == [b"test " + test + b" ... ok"], "missing measurement test or conflicting result")
    return {"suites": len(summaries), "passed": passed, "ignored": ignored}


def compact_json(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":")).encode()


def verify_candidate(name, raw):
    """Recheck transport integrity independently of the native exporter's decode_and_verify."""
    require(len(raw) <= 32_768, "oversized candidate")
    candidate = read_json(raw)
    published = (GOLDENS / name).read_bytes()
    reference = read_json(published)
    require(isinstance(candidate, dict) and list(candidate) == list(reference)
            and compact_json(candidate) == raw, "noncanonical candidate")
    for field in ("v", "verb", "status", "exit", "world", "effect_state", "mandate"):
        require(compact_json(candidate[field]) == compact_json(reference[field]),
                "wrong candidate identity")
    require(candidate["anchor"]["as_of"] == reference["anchor"]["as_of"]
            and candidate["flags"] == reference["flags"]
            and all(v is False for v in candidate["flags"].values()), "invalid candidate scope")
    if reference["refusal"] is None:
        require(candidate["refusal"] is None, "unexpected candidate refusal")
    else:
        require(candidate["refusal"]["code"] == reference["refusal"]["code"],
                "wrong candidate refusal")
    if reference["verb"] == "rules evaluate":
        require(candidate["data"]["rules"]["inputs_ref"] == reference["data"]["rules"]["inputs_ref"],
                "wrong evaluation fixture")
    cert = candidate["certificate"]
    require(isinstance(cert, dict) and list(cert) == ["digest", "class"]
            and cert["class"] == "Exact", "invalid candidate certificate")
    candidate["certificate"] = {"class": cert["class"]}
    expected = digest(b"fdcare:fmt-env-1:certificate:v1\0" + compact_json(candidate))
    require(isinstance(cert["digest"], str) and hmac.compare_digest(cert["digest"], expected),
            "candidate certificate mismatch")
    return raw + b"\n" == published


def review_candidates(job, output):
    """Keep only complete, named native envelopes. Never use worker text as an output path."""
    group = job.split("-")[0].upper().encode()
    begin = group + b"_GOLDEN_BEGIN "
    end = group + b"_GOLDEN_END "
    expected = {stem + ".golden.json" for stem in EXPORT_FILES[job]}
    argv = command(job)
    label = b"test " + argv[argv.index("--") - 1].encode() + b" ... "
    lines = iter(output.splitlines())
    files = {}
    matches = {}
    running = started = finished = summarized = False
    for line in lines:
        if line == b"running 1 test":
            require(not running, "duplicate exporter suite")
            running = True
            continue
        if line.startswith(b"test result: "):
            require(finished and not summarized, "misplaced exporter summary")
            summarized = True
            continue
        if running and not summarized:
            require(line != b"FAILED" and (not line.startswith(b"test ") or line.startswith(label)),
                    "conflicting exporter result")
        # With one test thread libtest writes the name before uncaptured output.
        # With multiple threads the name and ok follow the final frame together.
        if line.startswith(label):
            require(running and not started, "misplaced or duplicate exporter")
            started = True
            line = line[len(label):]
            if not files:
                require(not line or line.startswith(begin), "invalid exporter start")
            else:
                require(line == b"ok", "invalid exporter completion")
        if running and line == b"ok":
            require(started and not finished and files.keys() == expected, "premature exporter completion")
            finished = True
        if line.startswith(begin):
            name = line[len(begin):].decode("ascii")
            require(running and name in expected and name not in files and not finished,
                    "unexpected or duplicate candidate")
            raw = next(lines, b"")
            require(raw and next(lines, b"") == end + name.encode(), "incomplete candidate")
            matches[name] = verify_candidate(name, raw)
            files[name] = raw + b"\n"
        elif b"_GOLDEN_" in line:
            raise Refused("unexpected candidate marker")
    require(summarized and files.keys() == expected, "incomplete native export")
    test_counts(job, output)
    return files, matches


def save_review(job, output, run_dir):
    files, matches = review_candidates(job, output)
    require(run_dir.is_absolute() and run_dir.is_dir() and not run_dir.is_symlink()
            and not run_dir.resolve().is_relative_to(ROOT), "external DSR directory required")
    bundle = io.BytesIO()
    with zipfile.ZipFile(bundle, "w") as archive:
        for name, data in sorted(files.items()):
            archive.writestr(zipfile.ZipInfo(name), data)
    path = run_dir / (job + ".zip")
    with path.open("xb") as destination:
        os.fchmod(destination.fileno(), 0o600)
        destination.write(bundle.getvalue())
    return {"file": path.name, "sha256": hashlib.sha256(bundle.getvalue()).hexdigest(),
            "matches_published": matches, "ratified": False}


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
    # The shim can fall back to local Cargo when its rch executable is absent.
    require(shutil.which("cargo") == str(Path.home() / ".rch/shims/cargo")
            and shutil.which("rch"), "managed shim and RCH required")
    require(not any(os.environ.get(k) for k in ("RCH_CARGO_WRAPPER_BYPASS", "RCH_REAL_CARGO",
                                                "RCH_SHIM_BYPASS", "RCH_SHIM_LOCAL_IDE", "RCH_WORKERS",
                                                "RUSTC_WORKSPACE_WRAPPER", "RUSTC_WRAPPER", "RUSTC",
                                                "CARGO_BUILD_TARGET", "RUSTUP_TOOLCHAIN",
                                                "RCH_CARGO_JSON_STDOUT", "RCH_SPEED_GATE_SHIM_PID")),
            "unexpected compiler override")
    require(os.environ.get("RCH_ENABLED", "1") == "1", "RCH disabled")
    subprocess.run(["sbh", "check", "--need", "20G"], cwd=ROOT, check=True,
                   stdout=subprocess.DEVNULL, timeout=30)
    subprocess.run(["df", "-h", os.environ["BUILD_SSD"]], check=True,
                   stdout=subprocess.DEVNULL, timeout=30)
    env = dict(os.environ, RCH_REQUIRE_REMOTE="1", RCH_OUTPUT_FORMAT="json", RCH_WORKER=worker,
               CARGO_TERM_COLOR="never")
    for variable in EXPORT.values():
        env.pop(variable, None)
    if job in EXPORT:
        require(os.environ.get("DSR_QUALITY_RUN_DIR"), "DSR review directory required")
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
    code = record_remote_result(evidence, read_json(proc.stdout), proc.returncode, argv, worker)
    require(git("rev-parse", "HEAD").decode().strip() == revision and
            not git("status", "--porcelain=v1", "--untracked-files=all") and
            inputs()["closure"] == evidence["closure"], "candidate moved")
    if code == 0:
        if argv[2] == "test" and "--no-run" not in argv:
            evidence["tests"] = test_counts(job, proc.stderr)
        if job in EXPORT:
            evidence["review"] = save_review(job, proc.stderr, Path(env["DSR_QUALITY_RUN_DIR"]))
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
