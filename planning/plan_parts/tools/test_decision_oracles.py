"""Known answers and logged command replay for the finite decision examples."""

import hashlib
import json
import subprocess
import sys
import time
import unittest
from fractions import Fraction as F
from itertools import product
from math import comb
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parents[2]
sys.path[:0] = [str(TOOLS), str(ROOT / "scripts")]
import decision_oracles as oracle
from audit_tx_fetch import write_jsonl_log

LOG = ROOT / "target/test-logs/decision-oracles.jsonl"


class DecisionTests(unittest.TestCase):
    def test_fixed_tape(self):
        result = oracle.visibility()
        self.assertEqual(result, dict(cost=77900, perfect=73500, ties=10 * 10,
                                      before_review=0, after_review=1))
        self.assertEqual(result["cost"] - result["perfect"], 4400)

    def test_irrevocable_slot(self):
        self.assertEqual(oracle.routing(), dict(known_pair=80, commit=60, hindsight=F(105, 2),
                                               tied=False, feasible_leaves=2, common_actions=0))
        for p in (0, F(65, 100), F(2, 3), F(67, 100), 1):
            with self.subTest(p=p):
                result = oracle.routing(p)
                self.assertEqual(result["commit"], 25 + 70 * p if p <= F(2, 3) else 55 + 25 * p)
                self.assertEqual(result["tied"], p == F(2, 3))
                self.assertLessEqual(result["hindsight"], result["commit"])
        for p in (-1, F(11, 10), 0.5, True):
            with self.assertRaises(ValueError):
                oracle.routing(p)

    def test_two_reports(self):
        self.assertEqual(oracle.reports(), dict(single=17100, duplicate=0, independent=90,
                                              best=2250, guaranteed=0))
        grid = [F(i, 100) for i in range(11)]
        for x, y in [*product(grid, repeat=2), (F(1, 23), F(1, 11))]:
            with self.subTest(x=x, y=y):
                gains = oracle._pair_gains(x, y)
                self.assertEqual(len(gains), 16)
                self.assertEqual(max(gains) - 17100, abs(43000 * x - 45000 * y) / 2)

    def test_matched_summaries(self):
        result = oracle.deadlines()
        self.assertEqual(result["laws"], [
            dict(timely=[1, 0, 1, 8], assignments=9 * 9,
                 gross_by_rule=(0, -18000, -100, -18100), best_net=-3000),
            dict(timely=[2, 1, 0, 7], assignments=comb(9, 2) * comb(9, 7),
                 gross_by_rule=(0, -13600, 4300, -9300), best_net=1300),
        ])
        self.assertEqual(result["request_guarantee_net"], -3000)
        self.assertEqual(result["with_decline"], 0)
        self.assertEqual(result["buy_below"], F(13, 88))
        # t is the weight of the second timing law, independent of counts.
        for t in (0, F(1, 44), F(1, 2), F(31, 44), F(71, 100), 1):
            gains = [row["gross_by_rule"] for row in result["laws"]]
            best = max((1 - t) * a + t * b for a, b in zip(*gains))
            self.assertEqual(best > 0, t > F(1, 44))
            self.assertEqual(best > 3000, (1 - t) * F(1, 2) < result["buy_below"])
            if t == F(31, 44):
                self.assertEqual(best, 3000)

    def test_audit_price_and_sample(self):
        result = oracle.deadlines()
        self.assertEqual(result["fixed_iid_zero_event_n_at_5pct"], 19)
        self.assertGreater(F(75, 88) ** 18, F(1, 20))
        self.assertLess(F(75, 88) ** 19, F(1, 20))
        self.assertEqual(result["perfect_audit_ceiling_equal_prior"], 650)
        for i in range(89):
            q = F(i, 88)
            self.assertEqual(oracle.audit_ceiling(q), 1300 * q - max(0, 4400 * q - 3100))
        with self.assertRaises(ValueError):
            oracle.audit_ceiling(None)

    def test_noisy_audit(self):
        for n in range(21):
            with self.subTest(n=n):
                # Any full label identifies the adverse regime. Only the
                # all-spare outcome can justify a purchase in this example.
                gross = max(0, 650 - F(1550, 2 ** n))
                self.assertEqual(oracle.audit_net(n), gross - 50 * n)
        self.assertEqual(oracle.audit_net(5), F(5625, 16))
        result = oracle.deadlines()
        self.assertEqual(result["unconstrained_audit_at_50"], {"labels": 4, "net": F(2825, 8)})
        self.assertEqual(result["best_net_with_5pct_rule_and_decline"], 0)
        for n in (-1, 21, True, 1.5):
            with self.assertRaises(ValueError):
                oracle.audit_net(n)


class CommandTests(unittest.TestCase):
    events = []

    def _run(self, step, args, expected, timeout=30):
        argv = ["-IB", str((TOOLS / "decision_oracles.py").relative_to(ROOT)), *args]
        event = {"step": step, "argv": ["python3", *argv], "expected": expected}
        self.events.append(event)
        try:
            proc = subprocess.run([sys.executable, *argv], cwd=ROOT, capture_output=True,
                                  timeout=timeout, check=False)
        except (OSError, subprocess.SubprocessError) as exc:
            event["observed"] = {"error": type(exc).__name__}
            raise
        observed = {"exit": proc.returncode, "stderr": proc.stderr.decode().strip(),
                    "rows": len(proc.stdout.splitlines())}
        event["observed"] = observed
        digest = hashlib.sha256(proc.stdout).hexdigest()
        event["result_sha256"] = digest
        if "digest" in expected:
            observed["digest"] = digest
        if "answers" in expected:
            try:
                data = json.loads(proc.stdout)
                observed["answers"] = [data["scope"], data["visibility"]["ties"],
                                       data["routing"]["hindsight"], data["reports"]["best"],
                                       data["deadlines"]["buy_below"],
                                       data["deadlines"]["unconstrained_audit_at_50"],
                                       data["deadlines"]["best_net_with_5pct_rule_and_decline"],
                                       [r["best_net"] for r in data["deadlines"]["laws"]]]
            except (TypeError, ValueError, KeyError) as exc:
                observed["parse_error"] = str(exc)
        self.assertEqual(observed, expected)
        return digest

    def test_replay(self):
        expected = {"exit": 0, "stderr": "", "rows": 1,
                    "answers": ["assumed_sim_only", 100, "105/2", 2250, "13/88",
                                {"labels": 4, "net": "2825/8"}, 0, [-3000, 1300]]}
        digest = self._run("evaluate", [], expected)
        self._run("replay", [], {**expected, "digest": digest})

    def test_invalid_invocation(self):
        self._run("reject", ["--live"], {"exit": 1, "rows": 0,
                                         "stderr": "decision_oracles.py takes no arguments"})


def _run_suite(suite, log_path):
    started = time.monotonic()
    CommandTests.events = []
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    failed = [test.id() for test, _ in result.failures + result.errors + result.skipped]
    failed.extend(test.id() for test in result.unexpectedSuccesses)
    failed.extend(e["step"] for e in CommandTests.events if e.get("observed") != e["expected"])
    if not result.testsRun:
        failed.append("empty suite")
    write_jsonl_log(log_path, CommandTests.events, {
        "tests_run": result.testsRun,
        "elapsed_ms": round((time.monotonic() - started) * 1000),
        "failed_steps": failed,
    })
    return int(bool(failed) or not result.wasSuccessful())


if __name__ == "__main__":
    raise SystemExit(_run_suite(unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__]), LOG))
