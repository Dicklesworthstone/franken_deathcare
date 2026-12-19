"""Offline migration and failure tests. Historical Git bytes never enter the working tree."""

import hashlib
import io
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tomllib
import unittest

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
        data = dict(command=" ".join(argv), location="remote", worker_id="linux",
                    outcome="completed", remote_exit_code=0)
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

    def test_unknown_job_never_dispatches(self):
        with self.assertRaises(KeyError):
            owner.command("release")

    def test_ambiguous_or_partial_worker_result_is_not_success(self):
        for raw in [b'{"remote_exit_code":1,"remote_exit_code":0}', b'{"outcome":',
                    b'{}{}', b'\xff']:
            with self.assertRaises(owner.Refused):
                owner.read_json(raw)


if __name__ == "__main__":
    unittest.main(verbosity=2)
