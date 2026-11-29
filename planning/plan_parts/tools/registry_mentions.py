#!/usr/bin/env python3
"""Appendix H source finder: where each Appendix-H registry (and its synonyms) is defined or used in the parts.

Usage:  python3 -I planning/plan_parts/tools/registry_mentions.py [--all]
        python3 -I planning/plan_parts/tools/registry_mentions.py --files   # every *.toml / registries/ path named
Prints, per registry: file names the parts actually use, the FMT- id if any, and part:line (§) hits for the
synonyms below. A registry with no `registries/<name>.toml` mention is reported as NAME-ABSENT so the lead can
reconcile the MO's name with the parts' names. Read-only.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PARTS_DIR = os.path.dirname(HERE)
SPINE = os.path.join(os.path.dirname(PARTS_DIR), "PLAN_SPINE.md")
PARTS = ["P01_lead.md", "P2.md", "P3A.md", "P3B.md", "P3C.md", "P4.md", "P5A.md", "P5B.md",
         "PA_appendices_ABCDG.md"]

SYN = {
    "verbs": [r"verbs\.toml", r"FMT-VERBS-1", r"VerbRow"],
    "refusals": [r"refusals\.toml", r"ADR-GUARD-0[12]"],
    "reserved_acts": [r"reserved_acts\.toml", r"FMT-RESACT-1", r"ReservedActRow"],
    "action_classes": [r"action_classes\.toml", r"ActionClass\b"],
    "licence_classes": [r"licence_classes", r"LicenceBinding", r"CredentialClass", r"licence class"],
    "sources": [r"sources\.toml", r"excluded_sources\.toml", r"SourceManifest", r"R6 source"],
    "lanes": [r"lanes\.toml", r"LicenceLane", r"distribution_targets\.toml", r"L-CORE\b"],
    "lane_sink_matrix": [r"lane_sink_matrix\.toml", r"224-cell", r"GATE-DATA-01"],
    "licence_permissions": [r"licence_permissions\.toml", r"operator_class", r"G-RIDER", r"OPEN-LIC-1a"],
    "kernels": [r"kernels\.toml", r"BitwisePortable", r"KernelUnregistered", r"OPEN-DET-[12]"],
    "books": [r"books\.toml", r"entities\.toml", r"FMT-BOOKPLAN-1", r"BookPlan\b", r"EntityPlan"],
    "fa_verbs": [r"fa_verbs\.toml", r"FMT-FAVERBS-1", r"FaCommand", r"verb_allowlist"],
    "editions": [r"editions\.toml", r"registries/editions/", r"FMT-EDITION-1", r"coverage\.toml"],
    "policy_objects": [r"policy_objects\.toml", r"PolicyObject", r"PolicyAdopted", r"ReportingBasis",
                       r"GATE-ACCT-INVAR-01"],
    "lifts": [r"lifts\.toml", r"FMT-LIFT-1"],
    "crates": [r"crates\.toml", r"crate atlas", r"deny\.toml", r"allowlist\.toml", r"FMT-ALLOW-1",
               r"franken-stack\.lock", r"FMT-STACK-1"],
    "gates": [r"gates\.toml", r"gate record", r"GateRecord", r"GATE-REG-01"],
    "utterance_templates": [r"utterance_templates", r"TemplateId", r"FMT-UTTER-1", r"ConsumerDelivery",
                            r"CatalogueEntryId", r"PublishedDocRef", r"DeliveryScope"],
    "feature_allowlist": [r"feature_allowlist", r"feature allowlist", r"MarketPriceFeatures", r"allowlist\.toml",
                          r"FMT-ALLOW-1"],
    "consent_policy": [r"consent_policy", r"ConsentRecord", r"ConsentScope", r"channels\.toml", r"G-CONSENT"],
    "deadline_rules": [r"deadline_rules", r"DeadlineObligation", r"DeadlineKind", r"HoldingClock",
                       r"WaitingPeriod"],
}
HEAD = re.compile(r"^#{2,3}\s+(S?\d+(?:\.\d+)?)")


def scan(path, label):
    section = "?"
    hits = []
    for i, l in enumerate(open(path, encoding="utf-8").read().split("\n")):
        h = HEAD.match(l)
        if h:
            section = h.group(1)
        hits.append((label, i + 1, section, l))
    return hits


def files_mode(lines):
    """Every registry-like file the parts and spine name, with the first few part:line (§) hits."""
    seen = {}
    pat = re.compile(r"(registries/[A-Za-z0-9_/<>{}.,*-]+|(?<![/\w])[a-z_]+\.toml|franken-stack\.lock)")
    for label, ln, sec, l in lines:
        for m in pat.finditer(l):
            name = m.group(1).rstrip(".,;:)`")
            if name.startswith("registries/"):
                name = name[len("registries/"):]
            if name in ("Cargo.toml",) or name.endswith("argo.toml"):
                continue
            seen.setdefault(name, []).append("%s:%d (§%s)" % (label, ln, sec))
    for name in sorted(seen):
        hits = seen[name]
        print("%-40s %3d  %s" % (name, len(hits), "; ".join(hits[:4])))


def main():
    lines = []
    for p in PARTS:
        lines += scan(os.path.join(PARTS_DIR, p), p)
    lines += scan(SPINE, "PLAN_SPINE.md")
    if "--files" in sys.argv:
        files_mode(lines)
        return
    show_all = "--all" in sys.argv
    for reg, pats in SYN.items():
        files = set()
        hits = []
        for label, ln, sec, l in lines:
            for m in re.finditer(r"registries/([A-Za-z0-9_/<>{}.-]+)", l):
                if reg.split("_")[0] in m.group(1):
                    files.add(m.group(1).rstrip(".,;:)`"))
            for m in re.finditer(r"(?<![/\w])(%s\.toml)" % re.escape(reg), l):
                files.add(m.group(1) + " (bare)")
            if any(re.search(p, l) for p in pats):
                hits.append("%s:%d (§%s)" % (label, ln, sec))
        exact = any(f.startswith(reg + ".toml") or f.startswith(reg + "/") for f in files)
        print("== %s%s" % (reg, "" if exact else "  NAME-ABSENT (no registries/%s.toml in any part)" % reg))
        print("   files:", ", ".join(sorted(files)) or "—")
        print("   hits: %d  %s" % (len(hits), "; ".join(hits if show_all else hits[:8])))


if __name__ == "__main__":
    main()
