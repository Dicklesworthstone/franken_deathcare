"""Offline migration and failure tests. Historical Git bytes never enter the working tree."""

import hashlib
import io
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import owner_verification as owner


ADMITTED = "b6672c860c7988b465b743a13747d68bbe96f0c5"
FIXTURES = owner.ROOT / "xtask/tests/fixtures/owner_verification"
PINS = {
    "forecast-sources": "c1a8db7c9c1f8696116a9f36e3e55f7e6e461a55c4f0a9a1a16e06e08e7393ed",
    "mortality-sources": "9ea049a3ca21bb2182c7076690c4f653955fb2533440a399ead7bd36468ab9e9",
    "ingest-remeasurement": "a03d61f2a8200a6b8fd569193089483d279d23915297993be9b96ab68e2e9ace",
}


class ProducerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        raw = owner.git("archive", "--format=tar", ADMITTED,
                        *owner.ROOT_FILES, owner.S0, owner.INGEST, "registries/airlocks.toml")
        with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
            cls.files = {m.name: archive.extractfile(m).read() for m in archive if m.isfile()}
        registry = tomllib.loads(cls.files.pop("registries/airlocks.toml").decode())
        cls.row, = [r for r in registry["airlock"] if r["bin"] == "fdcare-ingest"
                    and r["status"] == "active"]

    def test_historical_source_matches_both_admitted_digests(self):
        owner.check_producer(self.row, owner.fingerprints(self.files))

    def test_s0_change_alone_invalidates_the_producer(self):
        source = f"{owner.S0}/src/lib.rs"
        changed = dict(self.files)
        changed[source] += b"\n// changed build input\n"
        self.assertEqual([p for p in changed if changed[p] != self.files[p]], [source])
        measured = owner.fingerprints(changed)
        self.assertNotEqual(measured[1], self.row["sibling_trees"][0]["digest"])
        with self.assertRaisesRegex(owner.Refused, "514 producer"):
            owner.check_producer(self.row, measured)

    def test_sibling_mismatch_and_missing_lock_fail_closed(self):
        with self.assertRaisesRegex(owner.Refused, "514 sibling"):
            owner.check_producer(dict(self.row, sibling_trees=[]), owner.fingerprints(self.files))
        with self.assertRaisesRegex(owner.Refused, "missing build input"):
            owner.fingerprints({p: data for p, data in self.files.items() if not p.endswith(".lock")})

    def test_unexpected_paths_are_not_discarded(self):
        for path in ["../outside", "crates/fdcare-core/../sibling", "closures/ingest/.git/config",
                     "closures/ingest/target/debug/binary", "crates/fdcare-core/.rch-target-pool/a"]:
            with self.subTest(path=path), self.assertRaises(owner.Refused):
                owner.fingerprints({**self.files, path: b""})

    def test_missing_or_changed_toolchains_are_refused(self):
        for path in ["rust-toolchain.toml", "closures/ingest/rust-toolchain.toml"]:
            files = dict(self.files)
            files.pop(path)
            with self.assertRaisesRegex(owner.Refused, "missing toolchain"):
                owner.check_toolchains(files)
            files[path] = b'[toolchain]\nchannel="stable"\n'
            with self.assertRaisesRegex(owner.Refused, "toolchain mismatch"):
                owner.check_toolchains(files)


class DispatcherTests(unittest.TestCase):
    def test_job_inventory_and_toolchains(self):
        owner.no_hosted_definitions(owner.ROOT)
        config = Path(__file__).with_name("owner-verification.yaml")
        tools = owner.read_json(subprocess.check_output(["yq", "-o=json", ".tools", str(config)],
                                                        timeout=15))
        expected = {"forecast-sources": "fdcare-forecast", "mortality-sources": "fdcare-mortality",
                    "ingest-remeasurement": "fdcare-measure"}
        # Diagnostic golden rewriting is deliberately never dispatched against the source tree.
        drift = "run --locked -p xtask -- check-parity --emit-goldens --json"
        for fixture, pin in PINS.items():
            raw = (FIXTURES / (fixture + ".yml.txt")).read_bytes()
            self.assertEqual(hashlib.sha256(raw).hexdigest(), pin)
            commands = re.findall(r"rch exec -- cargo ([^>\n]+)", raw.decode())
            checks = tools[expected[fixture]]["required_checks"]
            jobs = []
            for check in checks:
                prefix = "python3 -IB -Werror scripts/owner_verification.py "
                self.assertTrue(check.startswith(prefix))
                jobs.append(check.removeprefix(prefix))
            migrated = [c.strip() for c in commands if c.strip() != drift]
            if fixture == "ingest-remeasurement":
                self.assertEqual(migrated, ["run --locked -p xtask -- check-airlock --measure --alt-target"])
                migrated = ["test --locked -p xtask --test owner_verification"]
                script = (owner.ROOT / "xtask/src/e2e/script.rs").read_text()
                section = script.split("fn owner_verification_script()", 1)[1].split("\n}", 1)[0]
                for flag in ("check-airlock", "--measure", "--alt-target", "--verify-control"):
                    self.assertIn(f'"{flag}".into()', section)
            self.assertEqual([owner.JOBS[job] for job in jobs if job != "s0"], migrated)
            if fixture != "ingest-remeasurement":
                self.assertEqual(jobs[0], "s0")
        for job in owner.JOBS:
            argv = owner.command(job)
            self.assertEqual(argv[:2], ["cargo", "+1.100" if job == "s0" else "+nightly-2026-08-31"])
            self.assertIn("--locked", argv)
            self.assertNotIn("--emit-goldens", argv)
        self.assertIn("--no-run", owner.command("operator-build"))
        self.assertIn("owner_verification", owner.command("measure"))
        self.assertEqual(set(owner.EXPORT), {"rules-candidates", "orientation-candidates"})

    def test_wrong_host_or_platform_is_rejected(self):
        hosts = {"linux": {"platform": "linux/amd64"}, "other": {"platform": "darwin/arm64"},
                 "disabled": {"platform": "linux/amd64", "enabled": False}}
        self.assertEqual(owner.linux_worker(hosts, "linux"), "x86_64-unknown-linux-gnu")
        for name in ["", "absent", "other", "disabled", "linux,other"]:
            with self.subTest(name=name), self.assertRaises(owner.Refused):
                owner.linux_worker(hosts, name)

    def test_delivery_requires_remote_exit_command_and_worker(self):
        argv = owner.command("s0")
        data = completion(" ".join(argv))
        self.assertEqual(owner.remote_result(data, 0, argv, "linux"), 0)
        for code in [1, 101, 103]:
            self.assertEqual(owner.remote_result(dict(data, remote_exit_code=code),
                                                 code, argv, "linux"), code)
        for change in [dict(location="local"), dict(outcome="refused"), dict(outcome="transport_error"),
                       dict(outcome="collection_error"), dict(worker_id="other"), dict(command="other"),
                       dict(remote_exit_code=False), dict(remote_exit_code=None), dict(remote_exit_code=256)]:
            with self.subTest(change=change), self.assertRaises(owner.Refused):
                owner.remote_result({**data, **change}, 0, argv, "linux")
        with self.assertRaises(owner.Refused):
            owner.remote_result(data, 103, argv, "linux")

    def test_quoted_options_and_terminal_admission_must_match(self):
        argv = owner.command("law")
        line = " ".join(argv).replace("--test-threads=1", "'--test-threads=1'")
        result = completion(line)
        self.assertEqual(owner.remote_result(result, 0, argv, "linux"), 0)
        for invalid in [dict(worker_id="other"), dict(strict_remote=False),
                        dict(terminal_acknowledged=1), dict(terminal_acknowledged=False),
                        dict(local_wrapper_id=""), dict(remote_build_id="0"),
                        dict(remote_build_id=str(2**63)), dict(caller_command_fingerprint="other")]:
            with self.subTest(invalid=invalid), self.assertRaises(owner.Refused):
                owner.remote_result(dict(result, admission={**result["admission"], **invalid}),
                                    0, argv, "linux")
        for change in [dict(admission=None), dict(api_version="0.9"), dict(fallback_reason="local"),
                       dict(error_code="RCH-E301"), dict(command=line + " --lib")]:
            with self.subTest(change=change), self.assertRaises(owner.Refused):
                owner.remote_result({**result, **change}, 0, argv, "linux")

    def test_unknown_job_never_dispatches(self):
        with self.assertRaises(KeyError):
            owner.command("release")

    def test_failed_commands_also_require_acknowledged_admission(self):
        argv = owner.command("law")
        failed = dict(completion(" ".join(argv)), remote_exit_code=101)
        admission = failed["admission"]
        evidence = {}
        self.assertEqual(owner.record_remote_result(evidence, failed, 101, argv, "linux"), 101)
        self.assertEqual(evidence["remote_exit"], 101)
        self.assertEqual(evidence["admission"]["remote_build_id"], "42")
        self.assertTrue(evidence["admission"]["terminal_acknowledged"])
        for status, change in [
            (0, {}), (103, {}), (101, dict(api_version="0.9")), (101, dict(admission=None)),
            (101, dict(admission=dict(admission, worker_id="other"))),
            (101, dict(admission=dict(admission, strict_remote=False))),
            (101, dict(admission=dict(admission, terminal_acknowledged=False))),
            (101, dict(admission=dict(admission, caller_command_fingerprint="other"))),
            (101, dict(admission=dict(admission, remote_build_id="0"))),
            (101, dict(outcome="collection_error")), (101, dict(fallback_reason="local")),
        ]:
            with self.subTest(status=status, change=change):
                evidence = {}
                with self.assertRaises(owner.Refused):
                    owner.record_remote_result(evidence, {**failed, **change}, status, argv, "linux")
                self.assertEqual(evidence, {"reported_remote_exit": 101})
        evidence = {}
        with self.assertRaisesRegex(owner.Refused, "remote refused"):
            owner.record_remote_result(evidence, {"outcome": "refused"}, 103, argv, "linux")
        self.assertEqual(evidence, {})

    def test_ambiguous_or_partial_worker_result_is_not_success(self):
        for raw in [b'{"remote_exit_code":1,"remote_exit_code":0}', b'{"outcome":',
                    b'{}{}', b'\xff']:
            with self.assertRaises(owner.Refused):
                owner.read_json(raw)


def completion(line):
    # Protocol input to the parser only. Never supplied as worker evidence.
    return dict(command=line, location="remote", worker_id="linux", api_version="1.0",
                outcome="completed", remote_exit_code=0, admission=dict(
                    worker_id="linux", remote_build_id="42", strict_remote=True,
                    local_wrapper_id="rchw-12345678-1234-4123-8123-123456789012",
                    terminal_acknowledged=True,
                    caller_command_fingerprint="blake3:" + owner.digest(line.encode())))


RULES = "rules-candidates"
ORIENTATION = "orientation-candidates"
SUMMARY = b"test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.15s\n"


def framed(job, single_thread=False):
    """Exercise both libtest layouts with the checked-in canonical CLI bytes."""
    if job == RULES:
        label = b"test export_rule_envelope_candidates ... "
        group = b"RULES"
        names = ["rules_show", "rules_coverage", "rules_evaluate", "rules_evaluate_09",
                 "rules_show_stale"]
    else:
        label = b"test export_orientation_envelope_candidates ... "
        group = b"ORIENTATION"
        names = ["triage", "next"]
    lines = [b"running 1 test\n"]
    if single_thread:
        lines.append(label)
    for stem in names:
        path = owner.GOLDENS / (stem + ".golden.json")
        name = path.name.encode()
        lines.extend([group + b"_GOLDEN_BEGIN " + name + b"\n", path.read_bytes(),
                      group + b"_GOLDEN_END " + name + b"\n"])
    lines.extend([b"ok\n" if single_thread else label + b"ok\n", SUMMARY])
    return b"".join(lines)


class CandidateTests(unittest.TestCase):
    def test_nonzero_passes_and_named_measurement_are_required(self):
        empty = SUMMARY.replace(b"1 passed", b"0 passed")
        self.assertEqual(owner.test_counts("integration", empty + SUMMARY),
                         {"suites": 2, "passed": 1, "ignored": 0})
        for raw in [b"", empty, SUMMARY + b"test result: FAILED\n",
                    SUMMARY.replace(b"0 failed", b"1 failed"), SUMMARY + SUMMARY]:
            with self.subTest(raw=raw), self.assertRaises(owner.Refused):
                owner.test_counts(RULES, raw)
        with self.assertRaisesRegex(owner.Refused, "measurement"):
            owner.test_counts("measure", SUMMARY)
        names = (b"test verify_control_requires_independent_targets_without_receipt_emission ... ok\n"
                 b"test owner_control_reproduces_and_replays_the_identical_crossing ... ok\n")
        totals = SUMMARY.replace(b"1 passed", b"2 passed")
        self.assertEqual(owner.test_counts("measure", names + totals)["passed"], 2)
        with self.assertRaisesRegex(owner.Refused, "missing measurement"):
            owner.test_counts("measure", names.replace(b"reproduces", b"renamed") + totals)
        for bad in [totals + names, names * 2 + totals,
                    names.replace(b"... ok", b"... FAILED") + names + totals]:
            with self.subTest(bad=bad), self.assertRaises(owner.Refused):
                owner.test_counts("measure", bad)

    def test_export_frames_must_belong_to_one_successful_named_run(self):
        for job in (RULES, ORIENTATION):
            for serial in (False, True):
                raw = framed(job, serial)
                start = b"running 1 test\n"
                for bad in [
                    SUMMARY + raw.removesuffix(SUMMARY),
                    raw.removesuffix(SUMMARY),
                    raw.replace(start, b"") + start,
                    raw.replace(b"ok\n", b"FAILED\nok\n"),
                    raw.replace(b"ok\n", b"test other ... ok\nok\n"),
                    raw.replace(b"1 passed", b"0 passed"),
                ]:
                    self.assertNotEqual(raw, bad)
                    with self.subTest(job=job, serial=serial), self.assertRaises(owner.Refused):
                        owner.review_candidates(job, bad)

    def test_seven_published_envelopes_round_trip_as_review_only(self):
        root = Path(tempfile.mkdtemp(prefix="fdcare-review-", dir=os.environ.get("BIG_SCRATCH")))
        for job, count in [(RULES, 5), (ORIENTATION, 2)]:
            raw = framed(job)
            self.assertEqual(owner.test_counts(job, raw), {"suites": 1, "passed": 1, "ignored": 0})
            files, matches = owner.review_candidates(job, raw)
            self.assertEqual(len(files), count)
            self.assertTrue(all(matches.values()))
            self.assertEqual((files, matches), owner.review_candidates(job, framed(job, True)))
            review = owner.save_review(job, b"private diagnostic\n" + raw, root)
            self.assertFalse(review["ratified"])
            bundle = root / review["file"]
            self.assertEqual(bundle.stat().st_mode & 0o777, 0o600)
            self.assertEqual(hashlib.sha256(bundle.read_bytes()).hexdigest(), review["sha256"])
            with zipfile.ZipFile(bundle) as archive:
                self.assertEqual(archive.namelist(), sorted(files))
                for name in files:
                    self.assertEqual(archive.read(name), (owner.GOLDENS / name).read_bytes())
            with self.assertRaises(FileExistsError):
                owner.save_review(job, raw, root)
            with self.assertRaises(owner.Refused):
                owner.save_review(job, raw, owner.GOLDENS)

    def test_incomplete_duplicate_foreign_and_tampered_exports_are_rejected(self):
        raw = framed(ORIENTATION)
        first = raw[raw.index(b"ORIENTATION_GOLDEN_BEGIN"):raw.index(b"ORIENTATION_GOLDEN_BEGIN next")]
        for bad in [raw.replace(first, b""), raw.replace(first, first * 2), raw + first,
                    raw.replace(b"triage.golden", b"../triage.golden"),
                    raw.replace(b"ORIENTATION_GOLDEN_END next", b"ORIENTATION_GOLDEN_END triage"),
                    raw.replace(b"ORIENTATION_GOLDEN", b"RULES_GOLDEN"),
                    raw.replace(b"export_orientation", b"export_other"),
                    raw.replace(b'"unbound"', b'"changed"', 1),
                    raw.replace(b'"v":"1.0"', b'"v":"1.0","v":"1.0"', 1),
                    raw.replace(b'"execution_authorized":false', b'"execution_authorized":true', 1)]:
            self.assertNotEqual(raw, bad)
            with self.assertRaises(owner.Refused):
                owner.review_candidates(ORIENTATION, bad)
        swapped = framed(RULES).replace(b"rules_evaluate.", b"swap.").replace(
            b"rules_evaluate_09.", b"rules_evaluate.").replace(b"swap.", b"rules_evaluate_09.")
        with self.assertRaisesRegex(owner.Refused, "evaluation fixture"):
            owner.review_candidates(RULES, swapped)

    def test_drift_is_preserved_only_when_sealed_and_scoped(self):
        name = "triage.golden.json"
        original = (owner.GOLDENS / name).read_bytes()
        changed = owner.read_json(original)
        changed["anchor"]["heads"][0]["seq"] += 1
        changed["certificate"] = {"class": "Exact"}
        seal = owner.digest(b"fdcare:fmt-env-1:certificate:v1\0" + owner.compact_json(changed))
        changed["certificate"] = {"digest": seal, "class": "Exact"}
        new = owner.compact_json(changed) + b"\n"
        files, matches = owner.review_candidates(ORIENTATION, framed(ORIENTATION).replace(original, new))
        self.assertEqual(files[name], new)
        self.assertFalse(matches[name])
        self.assertEqual((owner.GOLDENS / name).read_bytes(), original)


if __name__ == "__main__":
    unittest.main(verbosity=2)
