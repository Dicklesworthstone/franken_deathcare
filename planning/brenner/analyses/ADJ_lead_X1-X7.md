# ADJ — Lead adjudication of cross-examinations X1–X7

Session `RS-20261128-how-should-frankendeathcare-be`. Adjudicator: lead operator (not a pane). Method: read every X
disposition table and seam table; re-run the decisive premises that change a ruling; record the ruling the plan
follows. **Rulings here override B-pass text where they conflict.** MOR audit outcomes (MOR_CLAIMS.jsonl, run
20261128T192000Z, 128 claims: 56 VERIFIED, 62 PARTIALLY_SUPPORTED, 5 HYPOTHESIS, 0 REJECTED) are cited as `C###`.

## 0. Premises re-checked by the adjudicator (2026-11-28, ~16:40 local)

| # | Premise (source) | Check run | Result |
|---|---|---|---|
| P1 | FA allows one functional currency per book (X2-5, X5-5) | `franken_accounting/registries/verbs.toml:884`; `crates/fa/src/consolidation.rs:3` | **VERIFIED.** "functional_unit must be the book's base unit: one functional currency per book … a subsidiary in another currency is its own book". A single US+CA book is impossible under any topology. |
| P2 | `frankensim system` has no cooling-coil / infiltration / Gosney–Olama / Choi–Okos kinds (X2-1) | `rg -c -i 'cooling_coil\|gosney\|infiltration\|choi_okos'` over `fs-cli/src/system_command*` | **VERIFIED** (0 hits). |
| P3 | `surrogate compile` supports only `walkin_stage1_btu_wall` and `polynomial_doe` (X2-2) | `rg` on `fs-cli/src/surrogate_command.rs` | **VERIFIED** (`:222`, `:294`, `:316`). |
| P4 | B1's `fs-math` lift omits `payne.rs`, `eft.rs` (X2-3) | `rg 'crate::(payne\|eft)'` | **VERIFIED** (`det.rs:159,178,203,443`; `dd.rs:15`). |
| P5 | StatCan 13-10-0768 is not a live weekly lane (X4-1) | WDS `getCubeMetadata` POST, productId 13100768 | **VERIFIED.** `releaseTime 2026-07-09T08:30`, `cubeEndDate 2026-05-02`, frequency code 2. Last release 20 weeks ago. |
| P6 | B4's fixture holds planted slack: structural retort overflow far below 300 trade cases (X3-1) | Extracted X3 Appendix A, ran `python3 -I` | **VERIFIED.** Mean overflow 0.5–46.1 cases/yr, p90 ≤ 69 across Mon–Fri/Mon–Sat × 2/3/5-day loads. |
| P7 | Halving authorization latency is worth about as much as all closed-loop operations control (B3 P1b; X3-6, X5-7) | Re-ran `deliverables/scripts/b3_p1b_auth_latency.py` | **VERIFIED as toy arithmetic.** ×0.5 latency: −$34,585/yr (SD 14,297); ×2: +$67,530/yr; CL−BL4 control value −$41,047/yr. Ratio 0.84 holds under the toy's assumed `mu_auth ~ U(0.8,1.6)` d. X1 row 8 is right that P1b does not test "instant approvals overstate CL value"; the ruling below uses only the magnitude comparison. |
| P8 | Trade-crematory fee anchor (X3-8) | MOR_CASE E281, E283 | **VERIFIED: $350 per case** (single 2021 management source; R7 default). B4's $420 is unsourced; every B4 scheduling/pooling dollar scales by 0.833 (420→350) unless the $70 is a documented transport charge. |
| P9 | Ontario FBCSA §53(2) permits one care fund for several cemeteries of one operator (X1, X6; both by cod_1) | web fetch of ontario.ca e-Laws and CanLII | **UNVERIFIABLE by lead** (both HTTP 403). One model family, one pane. Treated as **[U]**; the ruling does not depend on it. |
| P10 | TCPA AI-voice calls need prior express written consent (MOR AUD03, C104/C106) | MOR audit record (auditor fetched 47 CFR 64.1200 via LII mirror) | **ACCEPTED** as PARTIALLY_SUPPORTED → plan uses "prior express written consent" for any outbound AI voice; Canada UNCL. |

Premises accepted without lead re-run (arithmetic reproduced by the attacker and consistent with other passes):
X7's GATE-DEMAND-01 AR(1) power collapse (0.86 → 0.47 at φ = 0.5); X7's Huff 58.8%-share artifact; X7's
oracle-VOPI space-register result (42.9/122 without an observable covariate); X5's entity recount (658–695 under
B6's own code scheme); X4's preneed-sign arithmetic (TX retains 10%, E249; GA offsets selling comp, E214).

## 1. Cross-cutting rulings (bind every plan part)

**ADJ-1 Value thesis (H-000 falsifier 1 — reading fixed).** The **narrow reading** is adopted: value "requires a
reserved act" when it needs the *content* of a reserved act to change (a new GPL, a different funding vehicle in
executed contracts, a capital approval), not merely its performance (every cremation needs a release). Under that
reading B4's fixture puts ≈ two-thirds of annual oracle value behind reserved-content acts (X3 §4.1), and P7 shows
gate latency is the same order as the entire operations-tier closed-loop value. MOR P01 (C042–C061, audited) puts
agent-attributable value at an SCI-scale company at ≈ 8% of EBITDA central (range 1.6–24%), with labour/capacity
and cemetery levers dominant and "massive" gains only from consolidating independents — which human consolidators
already capture. **Ruling:** H-000 clause (i) "agents get end-to-end authority over everything reversible and
commercial, which is where most efficiency lives" is **DOWNGRADED**. The plan states the thesis as three tiers:
1. **Operations tier** (dispatch, rostering, cooler/retort/fleet coordination): measured first in **safety and
   feasibility** (zero double-bookings, zero clock or custody breaches, explicit infeasibility) and second in
   dollars (tens of $k per cluster-year; < 1% of revenue: B3 0.1–1.0%, B4 0.34%, B1 physics 0.28–0.47%).
2. **Gate boundary**: agents prepare complete evidence packets; humans decide faster and with fewer defects.
   Measured in authority-minutes per case, packet defect rate and gate latency; same order as tier 1 (P7).
3. **Enterprise and obligation tier** (preneed volume and funding vehicle, trust/care adequacy, cemetery
   development staging and pricing, capacity options, M&A): the largest dollars, **model-conditional** (sign flips
   on r − g, B3 P3; funding PV spread −0.18…+0.25 per $1, C050), scored only on S with harness marks across a
   misspecification family, delivered as *proposals* that humans ratify.
   "End-to-end autonomy" in the plan means: agents execute every unreserved act in Sim, prepare every reserved act,
   and propose every enterprise decision; the autonomy metric is the share of decisions a human ratifies without
   changing their content, plus authority-minutes per case. BET-B7-2 and BET-B6-3 are re-registered as this
   measurement at M2, with the consequence named: if reserved-content acts carry ≥ 50% of oracle value, the product
   is "copilot + operations autonomy", and the plan says so.

**ADJ-2 One reserved-act registry; human gates are one object with three views.** `registries/reserved_acts.toml`
is the single source (B6 owns legal basis and jurisdiction rows; B7 owns schema, minting in `fdcare-authd`, and
the effect state machine; B3 owns the sealed `HumanActModel` persona family — latency, error, refusal — inside
the sealer). Authorization, performance and observation are distinct records (X6): authorization alone never
advances physical custody. The union has at least these rows (X5, X6, X7, X3, MOR C126 act table): case
acceptance; identity verification (staged); each custody hand-off (bilateral: both parties sign); embalming
authorization; cremation / AH / NOR authorization; release to retort, vessel or grave; interment/entombment;
release of cremated remains; disinterment; GPL/CPL/OBCPL publication; `saleable` designation of cemetery space;
preneed contract execution; cancellations and refunds; trust withdrawals; trust investment and spending-policy
adoption; escheat/abandoned-rights reclamation; accounting posting approval; EDRS / death-certificate entries;
regulator responses; overrides; board capital decisions. Every other module imports it by reference (B2's inline
`ReservedAct`, B4's four acts and B5's six are struck). A missing jurisdiction or scope row resolves to
**Indeterminate ⇒ reserved**.

**ADJ-3 Holds (X6 KILL of H-B7-F) — AMEND, partial kill.** Discretionary standing agent blocks are **withdrawn**
(one escalated false hold can push another case past a legal clock while passing B7's HOLD-01; X6 §2.1). Kept:
(a) **typed interlocks** — registered deterministic predicates the *kernel* enforces (identity-token mismatch,
missing or stale authorization, unsigned custody leg, clock exceeded, tag digest absent); they clear only on the
evidence the predicate names; (b) **advisories** an agent files to an accountable licensed human with a deadline
earlier than the legal clock, scored for precision and for delay cost (holds are lower-harm, not harm-free; C113);
(c) an agent may always withdraw its *own* pending AgentEffects. Cooler occupancy from holds counts against
capacity in every world.

**ADJ-4 Trust topology.** Obligations accrue **per cemetery** (E253: deposits per right sold; minimum funds per
cemetery) — always tracked per cemetery in FDC's ledger. FA entities follow the **actual legal instrument**.
"Never pooled" is a **fail-closed default, not law**; a pooled instrument is admitted only where a Verified law
edition permits it (Ontario §53(2) per P9 is [U] until a verifier reads it). FA: one functional currency per book
(P1) ⇒ Canada is always its own book; **B1's single 216-entity book is killed**. Synthetic FS-3 default: B6's
regional split (4 US books, jurisdictions kept whole, ≤ 192 codes used + ≥ 64 genesis spares each, plus 1 CAD
book), with the entity count corrected to **658–695** (X5); X5's master-trust + `fund` value + control C4 is a
second configuration used only to test score invariance (X1 premise 6). UA-FA-02 (entity add after genesis) stays
P0 before any real FS-3 book; the FA idempotency-key prefix is frozen as `fdcare1:` before M3 (FA never erases).

**ADJ-5 Score vs books.** S = Σ d(t)·cash + d(H)·[M_runoff + M_going − L] (B3) on **pre-tax** cash, with a
separate tax-method object (X5). `SimFold` feeds agent observation (`StepView`) and KAT parity only — zero edge to S
(X2-4). GATE-ACCT-INVAR-01: swapping any of the **11** policy objects leaves S bit-identical on identical event
streams (B1's count of 10 is corrected). The covenant definition stays fixed in the world when presentation policy
changes (C077).

**ADJ-6 Wedge = one FS-1 world family.** H-B5-C's KILL is **partially resurrected** (X4): M1's world is the FS-1
family at its lower bound (**8 homes**, 2 cemeteries incl. 1 mausoleum phase, 1 owned crematory with 2 retorts +
trade option, 1 care centre), capping *mechanisms* not homes. B5's 5-home Texas cluster and B4's 10-home Florida
fixture become configurations. Family axes: legal pack ∈ {TX (primary), FL (second; refunds Indeterminate after
ch. 2026-50), a 100%-trust member}; cooler hold time; human-gate persona; trade rate and fee ($350 base, P8);
homes ∈ [8, 15]. TX is primary because its cancellation rule is verified (E249); its holding-clock, waiting-period
and authorization rows are OPEN, so the TX edition starts **Synthetic** (Sim-only) and an M0 week-1 statute fetch
plus a non-author verifier (ADJ-9) is needed before Shadow.

**ADJ-7 No outcome-dependent exit gates.** A milestone exits on **machinery** (sealer, kernel, KATs, baselines run,
receipts produced, refusals and interlocks tested). Whether an agent beats BL-2/BL-5, and whether demand
forecasts beat seasonal-naive, are **DECIDE records** registered at the milestone with their kill consequence —
never exit conditions (X4-4). This applies to GATE-DC-GYM-CONFIRM, GATE-DC-DEMAND-01 and GATE-DEMAND-01.

**ADJ-8 Data clocks.** StatCan 13-10-0768 is a **monthly-batch nowcast lane with a `Stale` state**, not a weekly
lane (P5); revisions are archived (13-10-0783), so Canadian vintage loss is not irreversible. The US CDC WONDER
Provisional county × month lane is the demand clock (scheduled operator-exported TSV; API national only, E321).
Snapshotting still starts in M0 week 1 (a TARGET, not an irreversibility claim). Demand-skill power is computed
with AR(1) inflation (1+φ)/(1−φ) and tested at the literal threshold (X7-1); at wedge scale (≈ 31 cases/week) the
decision-relevant signal is seasonality, which seasonal-naive already carries (X4 §2.3), so demand skill is a
realism check, not a value claim.

**ADJ-9 Law verifier is an M0 entry decision.** An edition reaches `Verified` only with a curator and a different
human verifier (INV-LAW-3). GATE-LAW-VERIFIER-00 at M0: if no non-author human verifier (counsel or a licensee in
the wedge state) is named, every edition stays Synthetic/Assumed and every lane stays Sim — consistent with Real
being closed. Owner question OPEN-OWNER-LAW-1.

**ADJ-10 Consumer speech.** Every byte that reaches a consumer comes from the template/price kernel: template ids
plus typed slots; `price(gpl_version, item_id)` takes no caller argument; free LLM text goes to staff only (X5-1;
B6 H-B6-E kill extended). Relationship to an interred person is not a price attribute (X3 ethics; grief signal).
Outbound AI voice requires prior express written consent (P10); no grief-targeting features; no voice cloning.

**ADJ-11 Physics.** No-code `frankensim system` WS-COOLER is **killed** (P2, P3). Body cooling and cooler load are
a downstream model in FDC (module first; a `fdcare-cards`/worker crate only by ADR), with upstream asks split
UA-FSIM-25a (pack namespace) and UA-FSIM-25b (scene driver). WS-RETORT-SHELL is re-scoped to preheat/hot-loading
(±3.33 pp of retort capacity, not 11–13 pp). The `fs-math` lift includes `payne.rs` and `eft.rs` (P4); `fs-eproc`
tests that call `fs_obs` are not lifted. Physics stays graduation-only (≥ 2% of FS-1 cost or a binding safety
constraint). B1's "0.28–0.47% of FS-1 cost" is relabelled as a **revenue** share.

**ADJ-12 National twin phasing.** B5 wins M0–M1 phasing: tabular T0/T1 site skeleton + Day-1 vintage snapshotter
inside `fdcare-ingest`; routing (OSRM) in the ingest closure at M2+, never an exit gate. B2 wins the M2+ data
model: registry graph, per-attribute knowledge states, published gaps map, no numeric imputation (KILL-B2-NUMBERS).
Fixes: IL IDFPR is ODbL lane; THC is T1; raw FGDL is T2 (Find a Grave fields); joins by opaque `SiteId` /
`OriginId`, never `osm_id`; Canadian roads need a non-TIGER source (OSM/NRN) and CMAs alongside CBSAs; FS-3 memory
is budgeted per world (26.45 GiB at W = 64 is stated, not hidden).

**ADJ-13 Crate map (≤ 12 main crates through M1).** Add `fdcare-authd` (security boundary, own binary) and a
separate `fdcare-sealer` (own closure, own OS user); atlas ingest lives in `fdcare-ingest`; `fdcare-law` ships at
**M0**; the FA bridge is a module of `fdcare-bridge`; B4's planners and `DecisionCard` are modules of the world
crate through M1, with `fdcare-decide` by ADR at M2; `fdcare-demand` is a module until M2. PLAN_SPINE fixes the list.

**ADJ-14 Names, refusals, flags.** Prefix `fdcare-` for crates, binaries (`fdcare`, `fdcared`, `fdcare-authd`,
`fdcare-sealer`, `fdcare-mcp`), matdb pack ids and refusal codes `FDCARE-REF-nnn`. One refusal registry; B6's 301
(ReservedActByAgent) collides with the inherited 301 wall → renumbered to 340 (B7 already holds 330–339); each family maps to one
exit code (E022). One golden list of hard-false envelope flags (union of B6's 9 and B7's 10, deduplicated; 12 by
X5's count). `fdc-`/`fdeath-` placeholders in passes and the idea wizard are superseded.

## 2. Per-pass rulings

### X1 (cod_1) on B3 — gym
No verdict reversed. Adopted: A KILL (rename) / machinery reused; B kernel kept, live steps discovery-only; C
evidence purchase is an action class compared against lawful hold/verify (opportunity cost included); D forecast
lane scored per resolver and vintage with coverage disclosed; **E DOWNGRADE** — class certificates limited to tested
joint support, company claims need whole-chain episodes; F mark AMEND — independent H-state oracle on half-resolved
contracts and asset-restricted shortfalls, exactly-once cash/mark, at least one rival lawful continuation; G gates
AMEND per ADJ-2 (hard predicates outside the persona; latency priced independently); S AMEND — fix P1's final-day
boundary and the January shift check before any P1 figure enters the plan; power at the joint plan, cost at
measured end-to-end cost (request totals ≥ 4× single-condition figures, C027). Rival operators are a frozen library
fixed before the campaign (C081).

### X2 (agy_1) on B1 — substrate
Upheld: single asupersync `=0.7.0` in `fdcare-runtime`, GATE-AS-RUN-01 at M0 naming the specific custody-ledger and
episode-runner paths (C009), airlocks for runtime-bearing tools, the three KILLs, prefix. Amended per ADJ-4, ADJ-5,
ADJ-11, ADJ-12, ADJ-13: memory budget ≤ 512 MiB applies to the M0–M1 wedge + skeleton only; `AssetbaseCore` (T0/T1)
and `AssetbaseOdbl` (T1-SA) split, joined by opaque id; GATE-FSIM-RECONV recorded as 1/3 met. MOR AUD01
corrections apply: FrankenSim has an RL reset/step env (`fs-g1-train`, robot walking — not a management gym, C005);
mining's M0 being open is on its own schedule (C006); forestry's FrankenSim posture is Lift + Data + worker, not
lift-only (C008); the realistic lift from mining is `fmine-claim` (~11.3k lines) plus `seal.rs`, ≈ 11.5k lines, not
27k (C039).

### X3 (cc_1) on B4 — decisions, markets, value
Adopted: **A′ is the M1 coordination architecture** (local heuristics + shared reservation register in the world
crate + consolidated incremental-cost rule + B7 checker; literal A stays killed); B UPHOLD (exact oracle and stress
tool only); **C DOWNGRADE** to a challenger lane (optimizer + cross-tier envelopes) admitted only by G03-vs-A′ and a
new G06 envelope-flip gate; D UPHOLD + AMEND (option grounded in FS-1 outage tails; first evidence purchase is a
trade-reason audit). §0 value hypothesis DOWNGRADE per ADJ-1. Stress triple reported as adaptive and forced values
side by side. G01 carries TX deposit known answers first, FL second (TX has no per-item merchandise maximum — [U]
beyond R4:393; verify ch. 154 in M0). Cooler/retort DES draws dwell from the HumanActModel; FL §497.607(1) 48 h
window lives in the L1 rule pack. Trade fee $350 (P8).

### X4 (cc_3) on B5 — wedge, data, pre-mortem
Adopted: H-B5-A UPHOLD (issuer mirror is an M0 KAT mirror, not the wedge); H-B5-B UPHOLD with amended reasons
(entity resolution and the three unobservables bind, not OSRM edges); **H-B5-C partial RESURRECT** per ADJ-6; H-B5-D
UPHOLD (single home is the KA queueing/custody core); **H-B5-E AMEND, confidence low-medium** with A-1…A-13.
PX-DC-1 "temptation" figures are **killed as stated** (gross of selling comp); restate net of comp, and add
**PX-DC-14 preneed starvation** (stop selling before H in low-retention / 100%-trust states) — the myopic exploit's
sign is state-dependent. V2 StatCan weekly lane killed as specified (ADJ-8). GATE-DC-CUSTODY-01 is a mechanism
enumeration with a Sev-0 halt; GATE-DC-DATA-01 counts per-family mechanism coverage. Pre-mortem adds PM-6 (no human
model in Sim) and PM-7 (outcome-gated exits). Cooler hold E[L] = 5 d is uncited → hold time is a family axis,
calibrated where E344 allows.

### X5 (cc_2) on B6 — obligations, law, ethics, accounting pack
All five verdicts upheld (D survives amended; A, C downgraded; B, E killed). Adopted per ADJ-4, ADJ-9, ADJ-10,
ADJ-14: template-only consumer bytes; GATE-LAW-VERIFIER-00; GATE-LAW-CONTAIN-01; numbers corrected (verified
coverage ≈ 2.5% of jurisdiction × topic cells; 82–88% of location × topic cells Indeterminate in Real); lawful BL-2
with a labelled compliance-cost line; RequirementInfeasible exclusions ≤ 5% per family with a breach-hours
endpoint; KILL-ACCT-1 uses a posting-window budget with mining's 10 s as secondary trigger; T12 is classification,
not evidence; KAT header says 64 checks (not 68). Florida refunds stay Indeterminate outside Sim until ch. 2026-50
text is read (OPEN-B6-1). UA-FA-21 (refuse entries outside entity formed/dissolved dates) and local refusal stand.
MOR AUD03 corrections apply: FTC telephone duty covers GPL, casket and outer-burial-container lists (C100); CA
§7685(b) is a website posting-or-link duty, not "post all prices online" (C119); independent trustees are SCI
practice, not statute (C096).

### X6 (cod_1) on B7 — agency, assurance, agent surface
A, B UPHOLD; C KILL in Real / SURVIVE in Sim UPHOLD; D AMEND (typed roles, stages, trust boundary; every transition
gated); E AMEND (exact role provenance, joint duty, whole-chain value; cents accounting separate from causal
attribution); **F per ADJ-3**. MCP sidecar: authenticated per-call scope intersected with server permissions; no
issuer/admin route on any surface; mutable gates behind the shared validator including stdio. Proof: attempts,
denials, ambiguous outcomes and latency are appended before scoring. Field and degraded paths: two-party transfer,
EDRS-outage cutover with original and received times, fuzzy joins remain assertions, unsent FA intents queued apart
from uncertain sends. GATE-AGENT-01-DC thresholds frozen with the allowed soft-error list before comparisons (the
target-agent pass probability drops to ≈ 0.648 if every probed bypass is a hard breach). Workload denominators
(≈ 13.8k–19.1k signatures/review events a year) are derived from one versioned case trace.

### X7 (agy_1) on B2 — world, twin, demand
A, B, C, F UPHOLD. **D AMEND:** split `TenantDecedentKey` (provider-scoped, salted) from the sealer's
`WorldDecedentKey` (crosses operators via signed `TransferReceipt`); dual `TagDigest` non-optional on every
transfer; import the registry (ADJ-2) — adds disinterment, preneed execution, EDRS, override, embalming
authorization, refund/attestation/posting approvals; space-register evidence value needs an observable section-era
covariate (oracle VOPI 98/12 → 42.9/122 realizable). **E AMEND:** GATE-DEMAND-01 rescheduled and re-powered (ADJ-8);
X-B2-3's "2.1% cluster robustness" is **withdrawn** (58.8%-share artifact; 25% clusters swing 8–25%) — β and the
outside option stay family-stacked at cluster support; GATE-SPAWN-01 bounds re-derived from the family's own Huff
volumes (B2's homes run 400–586 cases/yr, outside its [150, 300]); routing cost counts all ≤ 60-min isochrone pairs
(857.6 M, 3.34× B2's figure); lanes and phasing per ADJ-12.

## 3. Disagreements carried to the register (not settled here)

1. **Pooled care instruments** (X1/X6 vs B6/X2): law unverified (P9) → design is instrument-agnostic (ADJ-4).
2. **Is the operations tier worth building first?** X3/X5 say value sits at the gate and enterprise tiers; B5/B7
   say the ops tier is where safety and the first closed loop live. Ruling: build ops first for *machinery and
   safety*, register the value split at M2 (ADJ-1), and build the obligation tier's mark (B3 F) in M1, not later.
3. **Hold authority** (B7 F vs X6): settled by ADJ-3, but the precision/delay-cost scoring needs a gate number.
4. **H-000 survives?** Clauses (ii) and (iii) survive; clause (i) is downgraded (ADJ-1). The paradox is resolved as
   "autonomy over reversible operations, preparation of reserved acts, proposals for enterprise decisions", not as
   full autonomy.

## 4. Bead dispositions (to record with `br`)

H-000: clause (i) DOWNGRADE, (ii)/(iii) SURVIVE. bb-t73 KILL/reuse; bb-sd7 KILL interface; bb-rap DOWNGRADE;
bb-qmq KILL as gym; bb-w7z DOWNGRADE; bb-si8 SURVIVE amended; bb-gre SURVIVE amended; bb-osn SURVIVE amended.
bb-45e DOWNGRADE; bb-d7b SURVIVE amended; bb-e5x DOWNGRADE (airlock rule); bb-27x KILL; bb-x90 KILL; bb-pb3 SURVIVE
amended (ADJ-11); bb-quq DOWNGRADE; bb-8s9 SURVIVE amended (ADJ-4); bb-x5e KILL; bb-jgp SURVIVE amended (ADJ-5).
B4: A partial RESURRECT as A′; B DOWNGRADE upheld; C DOWNGRADE; D SURVIVE amended. bb-9ul KILL upheld; bb-pun
DOWNGRADE upheld; bb-cgj partial RESURRECT; bb-ip1 DOWNGRADE upheld; bb-ism SURVIVE amended (low-medium).
bb-s4l DOWNGRADE; bb-w3g KILL; bb-zpc DOWNGRADE; bb-y81 SURVIVE amended; bb-r12 KILL. bb-kwd DOWNGRADE; bb-yx1
DOWNGRADE; bb-pf3 KILL Real/SURVIVE Sim; bb-2zm SURVIVE amended; bb-aej DOWNGRADE amended; bb-4go partial KILL
(ADJ-3). bb-xwj DOWNGRADE; bb-2zj DOWNGRADE; bb-mra DOWNGRADE; bb-l2o SURVIVE amended; bb-71w SURVIVE amended;
bb-rfa KILL.
