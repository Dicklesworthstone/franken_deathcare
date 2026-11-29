# Milestone M3 (month 18): the FS-2 cemetery estate and FA posting

Plan §39.5, verbatim (milestone discipline is §39.1; exits are on machinery only, ADJ-7).

### 39.5 M3 (month 18): the FS-2 cemetery estate and FA posting

**Scope.** FS-2 (150–250 acres, ground burial, mausoleum crypts, columbaria, a perpetual-care trust, a partly paper
register; 30–80 year horizon; §5); FA as the book of record for Shadow from M3 (spine §S7 item 9) after the
admission record; the `fdcare1:` key frozen before the first retained post (FA never erases); the second
entity-resolution audit on the full graph; timed independent review of packets; the estate asset graph (T-E), the
settlement workbench (T-F) and the erasure red team (T-G).

**Exit criteria (machinery only).** (1) Every gate in the table passes. (2) A synthetic Shadow month posts through
the signed outbox within 24 h of evidence-complete, or KILL-ACCT-1's fallback is in force and recorded. (3) FS-2
spawns and runs a ConfirmationRequest with harness marks over its horizon. (4) The decide records below are read.

| Gate | Statistic and threshold | Owner |
|---|---|---|
| GATE-FA-KEY-01 | freeze record: format unchanged since the M2 run; precondition of the first post | §33.10 |
| GATE-FA-DC-01 | §33.9 in full at the pin (INT-FA-DC-001): cases (1)–(21); scale measured | §33.9 |
| GATE-ATLAS-01 | run 2: ≥ 57/60 `SameAs::Site` per state; ≤ 2 frozen attempts; cross-border | §13.8 sel |
| GATE-REVIEW-DC-01 | reviewers catch 29/29 defective, approve ≥ 27/29 clean, escalate ≥ 8/10 ambiguous | §27.19 dis |
| GATE-ESTATE-01 | FS-2 estate graph: KA-DC-62; cemetery A $300,000 vs B $607,264 | §18.8 |
| GATE-SETTLE-01 | 59 planted incomplete packets refuse (< 4.95%); 45-day delay tracked | §19.8 |
| GATE-ERASE-01 | 0 of ≥ 50 targets re-identified; erase-then-restore stays erased | §12.6 dis |
| GATE-SEAL-01 | re-run: ≥ 25 attacks, 0 successes | §26.18 |

GATE-PROMOTE-<class> (L2→L3, deployment only) is designed at M3 and is never an exit gate (§27.19).

**Decide records read at M3:** DECIDE-GYM-03 (compiled artifacts ≥ 95% of the strategic lane's value, read with value
per call, review burden and authority demand, else company claims stay discovery-only), DECIDE-PN-02 (funding sign
stable over r, g, k, d, clawback, lapse and SOA/LIMRA, else flip-margin cards), DECIDE-SPACE-01 (KILL-SPACE-1),
DECIDE-SPACE-02 (KILL-SPACE-2), DECIDE-TRUST-01 (sign-stable over return regimes and failure members, else stress
cards only), DECIDE-ATLAS-01 (lane T admissible at a share within 2 pp with P95 time, top-5, top-1 and worst-case
reads, else lane O internal), DECIDE-ACCT-01 (registered M2; it tunes the CloseCalendar and sample rate and never
fires KILL-ACCT-1), DECIDE-SVC-01 (no component improves ⇒ the specification stays the record of promises and the
quality lane leaves scoring) and DECIDE-DATA-01 (recorded either way; a low count retires purchases, never the public
lanes). Registered for M4: DECIDE-ESTATE-01 and DECIDE-SETTLE-01 (BD-301).

**Kills armed at M3.** KILL-ACCT-1, KILL-TRUST-1, KILL-ATLAS-2, KILL-ESTATE-1 and KILL-SETTLE-1 (both read at M4).

**Crate allowlist (M3).** No crate is added by plan; any addition needs an ADR. Stack row FD-FA-00 moves from lab
to Shadow at the admitted pin.

**Verb allowlist (M3).** One new noun, `benefits` (`benefits show|claim prepare`, §19, T-F), and `cemetery
estate assets|plan` (§18, T-E). `fa` verbs bind Shadow books once GATE-FA-DC-01 passes; promotion pilots run
under GATE-PROMOTE-<class>; Real stays closed (§28.12; INV-P3).

**Further OPEN due at M3 (BD-302).** OPEN-SPACE-8, OPEN-ESTATE-1, OPEN-PN-13, OPEN-SETTLE-1, OPEN-AUTH-11.

## Design notes



## Hard rules (program-wide; see the program epic)

- Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or grave, release of cremated remains, trust money movement, price-list publication, legally required consumer disclosures) are unrepresentable as agent actions; HumanActs are minted only by fdcare-authd (Shadow/Real) or the sealer's HumanActModel (Sim). Never add an agent path that performs one (ADR-PROG-01, INV-P8).
- Consumer-facing bytes come only from the template/price kernel; LLM text goes to staff only (ADR-PROG-05, ADJ-10). No per-family price discrimination, no grief targeting, no voice cloning.
- Real deployment is closed in this plan (INV-P3, ODR-02): Sim and Shadow only. Sim/Replay/Shadow receipts never satisfy a Real release guard.
- Custody-harm margin is 0 (ODR-03): a promotion may not raise any custody-harm channel's hazard.
- Rider-licensed suite code (asupersync, franken_accounting, FrankenSim, fsqlite, fastmcp, frankenscipy, franken_mining) is not built, run or tested by agents until the licensor's permission record exists (OPEN-LIC-1a, BD-001; refusal 521). Agents may draft.
- ≤ 12 main crates through M1; a crate, verb, bin or capability is usable only when its allowlist row, gate record and owner-ratified exit record admit it (GATE-SCOPE-01; readiness is not admission).
- Never delete files or run destructive git/filesystem commands; cargo builds go through the rch offload; big scratch on $BUILD_SSD, never /tmp.

---
## Design


## Acceptance
- [ ] Exit bead BD-205 closed with its evidence bundle and owner-ratified exit record
