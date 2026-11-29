# Marching order: the cross-cutting parts (Part VI, Part VII, Appendices H, I, J)

Root `/Users/jemanuel/projects/franken_deathcare`. All section parts now exist in `planning/plan_parts/`:
P01_lead (Part 0, Part I), P2 (§7–§12), P3A (§13–§16), P3B (§17–§20), P3C (§21–§25), P4 (§26–§28), P5A (§29–§31,
§33), P5B (§32, App. E, F), PA_appendices_ABCDG. Follow `planning/plan_parts/MO-PLAN-WRITE.md` content rules and
`planning/PLAN_SPINE.md` (binding), plus `planning/brenner/analyses/ADJ_lead_X1-X7.md` and
`planning/brenner/distillations/disagreement_register.md` (D1–D11 dispositions amend ADJ where stated).

Your part is cross-cutting: it must be **generated from and consistent with the section parts**, not invented.
Extract with `python3 -I` scripts over the parts' `PART-REGISTERS` blocks and body tables (save scripts under
`planning/plan_parts/tools/` so the lead can re-run them at integration). Where two parts define the same ID
differently, or a disagreement-register ID landed under another name (e.g. D3 GATE-ACCT-PACK-01 vs OPEN-TRUST-8 /
GATE-FA-TOPO-01; D4 OPEN-LAW-POOL-1 vs OPEN-TRUST-1; D6 DECIDE-AUTH-HOLD-01 vs DECIDE-CUST-01), list it in a
`RECONCILE` table at the top of your file with a recommended canonical ID; do not silently pick.

| Part | Writer | Contents | Target lines |
|---|---|---|---|
| P6 | cc_2 | **Part VI.** §34 verification doctrine (four claims never conflated: forecast skill, class certificate, composition, conversation; pinned oracles; known answers KA/KAT; planted exploits PX; what a receipt does and does not say). §35 gate register: every GATE-* with milestone, statistic and threshold, arithmetic or script, and owning section, grouped by milestone. §36 decide records and kill criteria: every DECIDE-* (registered result, never an exit gate, ADJ-7) and every KILL-* with its trigger and pre-named fallback. §37 pre-mortem and risk register: PM-1…PM-n (B5's PM-1…5 + X4's PM-6/7 + new ones from the parts) and RISK-nn with likelihood basis, detection, mitigation, owner. §38 OPEN register: every OPEN-* with owner, deadline milestone and fail-closed default; owner questions (OPEN-OWNER-*) listed first. | 800–1,100 |
| P7 | cc_3 | **Part VII.** §39 milestones M0 (months 0–3) … M4 (24) with exit criteria that are machinery only (ADJ-7), the gates that must pass, the decide records registered, and the crate/verb allowlist per milestone (spine §S9 + P5A §30). §40 work packages WP-01…WP-nn: each with owner role, sections implemented, crates/modules, inputs, outputs, gates, dependencies, M-milestone. §41 bead table `| Bead | Title | Depends on | Done when |` BD-001…BD-nnn, granular enough that implementation agents can pick up ready work (typically 120–220 beads), with an explicit dependency DAG (no cycles; check with a script), M0 week-1 items first (Day-1 vintage snapshotter, verifier decision, TX statute fetch, SCI reproduction, registries, sealer skeleton, GATE-AS-RUN-01). Every bead names its acceptance test (gate, KA/KAT, or unit/e2e test with logging). | 900–1,300 |
| PHIJ | cc_1 | **Appendix H** registry schemas: TOML schemas (DESIGN) for `registries/{verbs, refusals, reserved_acts, action_classes, licence_classes, sources, lanes, editions, policy_objects, lifts, crates, gates, utterance_templates, feature_allowlist, consent_policy, deadline_rules}.toml`, each with fields, types, an example row and the generator/lint that consumes it. **Appendix I** refusal catalog: every `FDCARE-REF-nnn` defined anywhere in the parts (registers and body tables) — code, name, exit code, block, owning section, fix — sorted by code, with collisions flagged and the family→exit rule (spine §S10) checked by script. **Appendix J** reserved-act registry seed: one row per reserved act (ADJ-2 union, P4 §27, P3A §15, P3B, P3C §24) with: act id, who holds authority, legal basis per jurisdiction (FTC federal; TX, FL, CA, NY, ON; others Indeterminate ⇒ reserved), verification status (Verified/Partial/Unverified/[U]), what an agent may prepare, the HumanAct record fields, the interlocks that guard it, and the Sim persona behaviour. | 700–1,000 |

Rules: read-only everywhere except your output file and `planning/plan_parts/tools/`; no cargo; no deletions; never
invent IDs that no part defines (except BD-/WP-/RISK-/PM- in your own part); labels and anchors per the spine;
lines ≤ 118 columns; `##` section/appendix titles, `###` subsections; end with a `PART-REGISTERS` block of IDs you
defined. When done print exactly: `PART <id> DONE planning/plan_parts/<id>.md <line count>`.
