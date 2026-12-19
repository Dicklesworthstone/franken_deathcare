"""Log real planning-tool invocations and the result of the entire unittest suite."""

import hashlib
import subprocess
import sys
import time
import unittest
from pathlib import Path

from audit_tx_fetch import write_jsonl_log

ROOT = Path(__file__).resolve().parents[3]


class CommandLog:
    def __init__(self, script: Path):
        self.script = str(script.relative_to(ROOT))
        self.events = []

    def run(self, step, args, expected, timeout, *, cwd=ROOT, source_sha256=None):
        argv = ["-IB", "-Wd", self.script, *args]
        observed = {}
        event = {"step": step, "argv": ["python3", *argv], "expected": expected, "observed": observed}
        if source_sha256 is not None:
            event["source_sha256"] = source_sha256
        self.events.append(event)
        try:
            proc = subprocess.run([sys.executable, *argv], cwd=cwd, capture_output=True,
                                  timeout=timeout, check=False)
        except (OSError, subprocess.SubprocessError) as exc:
            observed["error"] = type(exc).__name__
            raise
        observed.update(exit=proc.returncode, rows=len(proc.stdout.splitlines()),
                        stderr=proc.stderr.decode(errors="backslashreplace").strip())
        event["result_sha256"] = hashlib.sha256(proc.stdout).hexdigest()
        return proc.stdout, observed, event["result_sha256"]

    def run_suite(self, suite, path, **metadata):
        started = time.monotonic()
        self.events.clear()
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        incomplete = result.failures + result.errors + result.skipped + result.expectedFailures
        failed = [test.id() for test, _ in incomplete]
        failed.extend(test.id() for test in result.unexpectedSuccesses)
        failed.extend(e["step"] for e in self.events if e["observed"] != e["expected"])
        if not result.testsRun:
            failed.append("empty suite")
        # The shared writer hashes the step records, excluding the final
        # summary. Bind unit failures to the digest even if every CLI passed.
        self.events.append({"step": "suite", "tests_run": result.testsRun,
                            "expected": [], "observed": failed})
        write_jsonl_log(path, self.events, {
            **metadata, "tests_run": result.testsRun,
            "elapsed_ms": round((time.monotonic() - started) * 1000),
            "failed_steps": failed,
        })
        return int(bool(failed) or not result.wasSuccessful())
