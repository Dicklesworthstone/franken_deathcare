"""Run with python3 -IB planning/plan_parts/tools/test_p7_milestones.py."""
import hashlib
import json
import os
import re
import sys
import tempfile
import unittest
from collections import Counter
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parents[2]
sys.path[:0] = [str(TOOLS), str(ROOT / "scripts")]
import p7_milestones as milestones  # noqa: E402
from planning_test_log import CommandLog  # noqa: E402

COMMAND = CommandLog(TOOLS / "p7_milestones.py")
SOURCE = (TOOLS.parent / "P6_lead.md").read_text(encoding="utf-8")
MILESTONES = (TOOLS.parent / "P7_lead.md").read_text(encoding="utf-8")
IDS = [rid for _, rid, _, _ in milestones.R.collect() if rid.startswith("OPEN-")]
DATES = {"M0": 23, "M1": 46, "M2": 83, "M3": 22, "M4": 1, "closed": 6, "never": 1}
# Six-column stdout at 8c6a383, before the schedule reader was introduced.
LEGACY = {
    "OPEN": (178, "bb10e01b7e32b3c92b24f22b808d47cbd06e349a70afe3bff1d66bfab11ec08d"),
    "GATE": (147, "1543348bb5d69e89fb435c47688f00262c79e509994f891a3278468e7f1efd15"),
}


class RegisterTests(unittest.TestCase):
    def test_section_registrations(self):
        # Cross-check all ten parts, including the two with no OPEN entries,
        # against the independent historical extractor before joining §38.
        found = []
        for part in milestones.R.PARTS:
            path = TOOLS.parent / (part + ".md")
            found.extend(milestones._registered_open_ids(path.name, path.read_text(encoding="utf-8")))
        self.assertEqual(found, IDS)
        self.assertEqual(len(found), 180)

    def test_registration_block_boundaries(self):
        row = "OPEN-LIC-1a | Build-time permission | App F.1"
        body = f"NOTE | refers to OPEN-A | §1\n{row}\nALIAS OPEN-OLD → OPEN-LIC-1a | note | §1"
        marker = "```PART-REGISTERS"
        block = f"{marker}\n{body}\n```\n"

        def read(text):
            return list(milestones._registered_open_ids("P5B.md", text))

        for opening in (marker, "```text PART-REGISTERS", "```text\nPART-REGISTERS"):
            self.assertEqual(read(block.replace(marker, opening)), ["OPEN-LIC-1a"])
        for case, text, reason in (
            ("missing", body, "exactly one"),
            ("duplicate", block + block, "exactly one"),
            ("hidden", "<!--\n" + block, "hidden"),
            ("example", "~~~~text\n" + block, "hidden"),
            ("unfenced", block.replace(marker, "PART-REGISTERS"), "opening"),
            ("unclosed", block.removesuffix("```\n"), "missing final"),
            ("early end", block.replace(row, "```\n" + row), "premature"),
        ):
            with self.subTest(case=case), self.assertRaisesRegex(ValueError, "P5B.md.*" + reason):
                read(text)
        for bad in ("OPEN-LIC-1a", "OPEN-LIC-1a |", "OPEN-LIC-1a |   | App F.1",
                    row + " | extra", row.replace("App F.1", "?"), row.replace("App F.1", "")):
            with self.subTest(row=bad), self.assertRaisesRegex(ValueError, "P5B.md:3: expected OPEN"):
                read(block.replace(row, bad))

    def test_source_and_deadlines(self):
        # Independent read of the columns, including every source location.
        rows = milestones.open_schedule(SOURCE, IDS)
        self.assertEqual(len(rows), 182)
        self.assertEqual(len(set(IDS)), 180)
        self.assertEqual(set(IDS), {r["id"] for r in rows})
        self.assertEqual(len({(r["id"], r["milestone"]) for r in rows}), len(rows))
        lines = SOURCE.splitlines()
        for row in rows:
            i = row["id"]
            with self.subTest(item=i):
                self.assertEqual(row["part"], "P6_lead.md")
                fields = lines[row["line"] - 1].split(" | ")
                self.assertEqual(fields, ["| " + i, row["question"], row["owner_due"], row["default"] + " |"])
                self.assertIn(row["owner"], fields[2])
                self.assertIn(row["timing"], fields[2])
                if row["milestone"] is None:
                    self.assertEqual(row["disposition"], fields[2].split(" · ")[-1])
                else:
                    self.assertEqual(row["disposition"], "due")
                    self.assertEqual(re.findall(r"M\d", row["timing"]), [row["milestone"]])
                    if i not in {"OPEN-TIME-2", "OPEN-TRUST-1"}:
                        self.assertEqual(fields[2], row["owner"] + " · " + row["timing"])
        self.assertEqual({r["id"] for r in rows if r["disposition"] == "closed"}, {
            "OPEN-OWNER-1", "OPEN-LIC-1a", "OPEN-LIC-1b", "OPEN-GYM-7", "OPEN-AUTH-1", "OPEN-GYM-11",
        })
        self.assertEqual([r["id"] for r in rows if r["disposition"] == "never"], ["OPEN-TRUST-2"])
        self.assertEqual(rows, milestones.open_schedule(SOURCE, reversed(IDS)))

    def test_split_roles_and_jurisdictions(self):
        rows = milestones.open_schedule(SOURCE, IDS)

        def stages(key):
            return [(r["owner"], r["timing"], r["milestone"]) for r in rows if r["id"] == key]

        self.assertEqual(stages("OPEN-TIME-2"), [("§24", "M0 TX", "M0"), ("§24", "M1 FL", "M1")])
        self.assertEqual(stages("OPEN-TRUST-1"), [
            ("curator", "M0 wk 2 (Assumed)", "M0"), ("verifier", "≤ M1, BD-309", "M1"),
        ])

    def test_milestone_lists(self):
        # A pair of transposed due dates can preserve all the totals.
        # §39.2 gives the whole M0 list. §§39.3–5 only list additions.
        rows = milestones.open_schedule(SOURCE, IDS)
        parts = MILESTONES.split("\n\n")
        for stage, count in (("M0", 23), ("M1", 10), ("M2", 27), ("M3", 5)):
            prefix = "**OPEN" if stage == "M0" else "**Further OPEN"
            block, = [p for p in parts if p.startswith(f"{prefix} due at {stage} (")]
            named = re.findall(r"OPEN-[A-Za-z0-9-]+", block)
            due = {r["id"] for r in rows if r["milestone"] == stage}
            if stage == "M0":
                # The paragraph also names four closures and one M1 item.
                for item in ("OPEN-OWNER-1", "OPEN-LIC-1b", "OPEN-LIC-1a", "OPEN-GYM-7", "OPEN-OWNER-LAW-1"):
                    named.remove(item)
                self.assertEqual(set(named), due)
            self.assertEqual(len(named), count)
            self.assertEqual(len(set(named)), count)
            self.assertFalse(set(named) - due, stage)
        self.assertEqual([r["id"] for r in rows if r["milestone"] == "M4"], ["OPEN-FSIM-6"])
        # §39.2 also distinguishes obligations within M0.
        early = {r["id"]: r["timing"] for r in rows if r["milestone"] == "M0" and r["timing"] != "M0"}
        self.assertEqual(early, {
            "OPEN-DET-2": "M0 wk 1", "OPEN-LAW-1": "M0 wk 1", "OPEN-PN-8": "M0 wk 1",
            "OPEN-TRUST-1": "M0 wk 2 (Assumed)", "OPEN-DATA-1": "M0 wk 2", "OPEN-DATA-2": "M0 wk 2",
            "OPEN-DATA-9": "M0 mo. 1", "OPEN-DATA-3": "M0 mo. 2", "OPEN-DATA-6": "M0 mo. 2",
            "OPEN-DATA-11": "M0 mo. 2", "OPEN-DATA-7": "M0 mo. 3", "OPEN-TIME-2": "M0 TX",
        })

    def test_ignore_milestones_in_questions_and_defaults(self):
        row = next(s for s in SOURCE.splitlines() if s.startswith("| OPEN-DET-2 |"))
        fields = row.split(" | ")
        fields[1] = "M4 instead?"
        fields[3] = "M3 if approved |"
        source = SOURCE.replace(row, " | ".join(fields))
        due = {r["id"]: r["milestone"] for r in milestones.open_schedule(source, IDS)}
        self.assertEqual([due[key] for key in ("OPEN-DET-2", "OPEN-LEDGER-1", "OPEN-SCOPE-1")],
                         ["M0", "M2", "M1"])

    def test_identity_join(self):
        row = next(s for s in SOURCE.splitlines() if s.startswith("| OPEN-LIC-1a |"))
        for case, replacement, reason in (
            ("missing", "", "missing.*OPEN-LIC-1a"),
            ("duplicate", row + "\n" + row, "duplicate row"),
            ("duplicate replacing sibling", row.replace("1a", "1b"), "duplicate row"),
            ("case swap", row.replace("1a", "1A"), "missing.*OPEN-LIC-1a.*unregistered.*OPEN-LIC-1A"),
            ("extra", row + "\n" + row.replace("1a", "1c"), "unregistered.*OPEN-LIC-1c"),
        ):
            with self.subTest(case=case), self.assertRaisesRegex(ValueError, reason):
                milestones.open_schedule(SOURCE.replace(row, replacement), IDS)
        with self.assertRaisesRegex(ValueError, "duplicate OPEN registration"):
            milestones.open_schedule(SOURCE, IDS + [IDS[0]])

    def test_malformed_register(self):
        for before, after, reason in (
            ("## 38. OPEN register", "## absent", "exactly one"),
            ("| OPEN | Item | Owner · due |", "| OPEN | Due | Item |", "four nonempty"),
            ("|---|---|---|---|\n| OPEN-OWNER-1", "|--|\n| OPEN-OWNER-1", "header"),
            ("| One each |", "|  |", "four nonempty"),
            ("| One each |", "| One | each |", "four nonempty"),
            ("§24 · M0 TX, M1 FL", "§24 · M0", "OPEN-TIME-2"),
            ("; verifier ≤ M1, BD-309", "", "OPEN-TRUST-1"),
            ("owner · closed", "owner · M5", "invalid owner"),
            ("owner · closed", "owner · M1 or M2", "invalid owner"),
            ("owner · closed", "· M1", "invalid owner"),
            ("owner · closed", "owner · M0 wk 0", "invalid owner"),
            ("owner · closed", "owner · M0 wk 15", "invalid owner"),
            ("owner · closed", "owner · M0 wk 9999", "invalid owner"),
            ("owner · closed", "owner · M0 mo. 4", "invalid owner"),
            ("owner · closed", "owner · M0 mo. 99", "invalid owner"),
            ("owner · closed", "?  · closed", "invalid owner"),
            ("owner · closed", "owner M1a · M3", "invalid owner"),
            ("owner · closed", "owner closed · M0", "invalid owner"),
            ("owner · closed", "never · M2", "invalid owner"),
            ("owner · closed", "\u200b · closed", "invisible separator"),
            ("owner · closed", "\x00 · closed", "invisible separator"),
        ):
            with self.subTest(change=after), self.assertRaisesRegex(ValueError, reason):
                milestones.open_schedule(SOURCE.replace(before, after), IDS)

    def test_table_structure_with_all_ids_intact(self):
        first = "| OPEN-OWNER-1 |"
        later = "| OPEN-LIC-1a |"
        for before, after, diagnostic in (
            (first, "\n" + first, "empty OPEN table"),
            (later, "\n" + later, "detached OPEN row OPEN-LIC-1a"),
            (later, "intervening prose\n" + later, "detached OPEN row"),
            (later, "|---|---|---|---|\n" + later, "unexpected OPEN table separator"),
            ("### 38.4 Part III", "### 38.3 Part III", "one OPEN table"),
            ("\n" + later, "\u2028" + later, "invisible separator"),
            ("\n" + later, "\x85" + later, "invisible separator"),
        ):
            with self.subTest(mutation=after), self.assertRaisesRegex(ValueError, diagnostic):
                milestones.open_schedule(SOURCE.replace(before, after, 1), IDS)

    def test_inactive_markdown(self):
        heading = "## 38. OPEN register"
        start = SOURCE.index("| OPEN | Item |", SOURCE.index(heading))
        table = SOURCE[start:SOURCE.index("\n\n", start)]
        prefix = "~~~~text\n~~~\n~~~~~\n<!-- note -->\n<pre></pre>\n"
        self.assertEqual(len(milestones.open_schedule(prefix + SOURCE, IDS)), 182)
        for opening in ("<!--", "~~~~md\n~~~", "<PRE>", "<![CDATA[", "<?xml"):
            with self.subTest(opening=opening), self.assertRaisesRegex(ValueError, "hidden OPEN heading"):
                milestones.open_schedule(SOURCE.replace(heading, opening + "\n" + heading, 1), IDS)
        for case, replacement in (
            ("comment", "<!--\n" + table + "\n-->"),
            ("backticks", "```text\n" + table + "\n```"),
            ("tildes", "  ~~~\n" + table + "\n  ~~~"),
            ("preformatted", "<pre>\n" + table + "\n</pre>"),
            ("indent", "\n".join("    " + row for row in table.splitlines())),
            ("tab", table.replace("| OPEN-LIC-1a", "\t| OPEN-LIC-1a")),
            ("escaped separator", table.replace(" | owner", r" \| owner")),
        ):
            with self.subTest(case=case), self.assertRaisesRegex(ValueError, "unsupported markup"):
                milestones.open_schedule(SOURCE.replace(table, replacement, 1), IDS)


class CommandTests(unittest.TestCase):
    def test_source_replay(self):
        # Run the unmodified CLI against an isolated source tree. Keep the
        # random scratch path out of the replay digest.
        base = Path(tempfile.mkdtemp(prefix="fdc-open-", dir=os.environ.get("BIG_SCRATCH")))
        tools = base / TOOLS.relative_to(ROOT)
        tools.mkdir(parents=True)
        for name in ("p7_registers.py", "p7_milestones.py"):
            (tools / name).write_bytes((TOOLS / name).read_bytes())
        for part in milestones.R.PARTS:
            name = part + ".md"
            if name != milestones.OPEN_PART:
                (tools.parent / name).symlink_to(TOOLS.parent / name)
        marker = "```text\nPART-REGISTERS"
        row = "| OPEN-LIC-1a |"
        line = SOURCE[:SOURCE.index(row)].count("\n") + 1
        cases = (
            ("direct fence", SOURCE.replace(marker, "```PART-REGISTERS"), ""),
            ("combined fence", SOURCE.replace(marker, "```text PART-REGISTERS"), ""),
            ("joined rows", SOURCE.replace("\n" + row, "\u2028" + row),
             f"P6_lead.md:{line - 1}: control or invisible separator in OPEN register"),
            ("substitution", SOURCE.replace(row, "| OPEN-LIC-1A |"),
             "OPEN register mismatch: missing ['OPEN-LIC-1a'], unregistered ['OPEN-LIC-1A']"),
            ("duplicate block", SOURCE + "\n" + marker + "\n```\n",
             "P6_lead.md: expected exactly one PART-REGISTERS block, found 2"),
        )
        for step, source, error in cases:
            with self.subTest(step=step):
                self.assertNotEqual(source, SOURCE)
                (tools.parent / milestones.OPEN_PART).write_bytes(source.encode())
                expected = {"exit": int(bool(error)), "rows": 0 if error else 182,
                            "stderr": "--open-schedule: " + error if error else ""}
                out, observed, _ = COMMAND.run(step, ["--open-schedule"], expected, timeout=60,
                                               cwd=base, source_sha256=hashlib.sha256(source.encode()).hexdigest())
                self.assertEqual(observed, expected)
                if error:
                    self.assertEqual(out, b"")
                else:
                    canonical = "".join(json.dumps(r, ensure_ascii=False, sort_keys=True) + "\n"
                                        for r in milestones.open_schedule(SOURCE, IDS))
                    self.assertEqual(out, canonical.encode())

    def command(self, step, flags, expected):
        stdout, observed, digest = COMMAND.run(step, flags, expected, timeout=60)
        if "sha256" in expected:
            observed["sha256"] = digest
        if "counts" in expected:
            try:
                rows = [json.loads(line) for line in stdout.splitlines()]
                observed["counts"] = dict(Counter(r["milestone"] or r["disposition"] for r in rows))
                observed["items"] = len({r["id"] for r in rows})
                observed["matches_source"] = rows == milestones.open_schedule(SOURCE, IDS)
            except (ValueError, KeyError, TypeError) as exc:
                observed["invalid_schedule"] = str(exc)
        self.assertEqual(observed, expected, step)
        return stdout

    def test_replay(self):
        expected = {"exit": 0, "stderr": "", "rows": 182, "counts": DATES, "items": 180, "matches_source": True}
        first = self.command("schedule", ["--open-schedule"], expected)
        self.command("replay", ["--open-schedule"], {**expected, "sha256": hashlib.sha256(first).hexdigest()})

    def test_incompatible_options(self):
        for flags in (["--family", "OPEN"], ["--unresolved"], ["--open-schedule"], ["--unknown"]):
            with self.subTest(flags=flags):
                self.command("reject " + flags[0], ["--open-schedule", *flags],
                             {"exit": 1, "rows": 0, "stderr": "--open-schedule must be used alone"})

    def test_legacy_cli(self):
        for family, (count, digest) in LEGACY.items():
            with self.subTest(family=family):
                self.command(family, ["--family", family],
                             {"exit": 0, "stderr": "", "rows": count, "sha256": digest})

    def test_missing_family_name(self):
        for flags in (["--family"], ["--family", "--unresolved"], ["--family", ""]):
            with self.subTest(flags=flags):
                self.command("missing family", flags, {"exit": 1, "rows": 0,
                                                      "stderr": "--family requires a family name"})


if __name__ == "__main__":
    raise SystemExit(COMMAND.run_suite(
        unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__]),
        ROOT / "target/test-logs/open-schedule.jsonl",
        source_sha256=hashlib.sha256(SOURCE.encode()).hexdigest(),
        milestones_sha256=hashlib.sha256(MILESTONES.encode()).hexdigest(),
    ))
