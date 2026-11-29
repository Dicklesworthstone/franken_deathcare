# X4 — cc_3 (Claude) cross-examines B5 (agy_1, Gemini): wedge, data, build order, gates, pre-mortem

| Field | Value |
|---|---|
| Pass | X4, Phase 5 wave 1, session `RS-20261128-how-should-frankendeathcare-be` |
| Attacker / target | cc_3 (`%440`, Claude) → `analyses/B5_wedge_data_premortem.md` (381 lines, 83 KB, mtime 15:06 local) |
| Inputs read | B5 end to end; `intake/MO-X-cross-exam.md`; `intake/question_of_record.md:28–64, 104–124`; `MOR_CASE.md` rows behind every §1 claim, plus E214, E230, E283, E399 and line 782; R6 `:233`, catalog rows 3.03, 3.04, 4.14; B1/B2/B4/B6/B7 by grep (§0, §8 and seam terms); B3 is my own pass |
| Commands run | `python3 -I deliverables/scripts/b5_gate_and_clock_arithmetic.py` (rc 0; all numbers reproduce); inline `python3 -I` arithmetic (§2); StatCan WDS `getCubeMetadata` (13100768, 13100783, 13100708) and `getChangedCubeList` on 11 dates; `git -C franken_mining log -1` → `11c5ca27` (2026-11-28), README still "M0 open"; TX H&S ch. 716 fetch returned a JS shell only. |
| Writes | This file, plus bead appends to `bb-9ul`, `bb-pun`, `bb-cgj`, `bb-ip1` and `bb-ism`. No scripts, deletions, cargo or Agent Mail. |
| Independence note | Where I cite B3 (P1/P1b/P3) I am citing my own pass. Those rows are flagged **[B3=attacker]**. The decisive attacks below rest on MOR_CASE rows, B5's own text, live StatCan metadata and new arithmetic, not on B3. |
| Labels | **VERIFIED** / **WRONG** (with what the source says) / **UNVERIFIABLE** · **[U]** unverified literature or law · FIRED = attack succeeds · FAILED = attack does not land |

## 0. Verdict (one screen)

**Overall.** B5's core holds:
- a sealed metro-cluster gym as the first end-to-end journey;
- an early public-data clock;
- a strict licence and privacy firewall;
- anti-open-M0 discipline;
- a staged FS-1 → FS-2 → FS-3 ladder.

Five load-bearing specifics are wrong or missing, and two of them change what M1 builds:

1. **WRONG: the Canadian "weekly automated" lane is not weekly and has been silent for 20 weeks.** On 2026-11-28, StatCan 13-10-0768 reports `releaseTime 2026-07-09T08:30` and `cubeEndDate 2026-05-02` (live WDS). On the sampled dates the 2026 releases were monthly. B5's V2 numbers do not describe this stream:
   - 12/38/64/90 epochs;
   - "T+9w";
   - n_eff 20.5 at M12;
   - "cleanest automated weekly prospective demand lane".

   B5's own text also says revisions are archived (13-10-0783), so Canadian vintage loss is not "irreversible".
2. **WRONG: the preneed "temptation" arithmetic has the wrong sign in B5's own primary state.** The $0.40M (TX), $1.39M (FL) and $1.00M (insurance) figures are retained cash gross of selling compensation.
   - E214 records SCI's claim that GA commissions offset selling comp. The insurance "temptation" is therefore ≈ $0.
   - Texas retains only 10% (E249), so trust-funded TX preneed is cash-negative at sale for any comp above 10%.
   - The myopic exploit in TX and in 100%-trust states is to *stop selling* before H, not to harvest.
   - B5's exclusion row "PX-DC-1 active: CA/NY/ON NO" is false: those states have the largest cash-to-H distortion, in the starvation direction.
3. **MISSING: the gym has no model of the human who performs reserved acts.**
   - B5 makes reserved acts "type-unrepresentable" yet "returns FDC-REF-3xx/4xx" (B5:190). These cannot both hold.
   - B5 never models who performs a reserved act, when, or with what error. "persona", "approver", "latency", "HumanActModel" and "authority load" have 0 relevant hits in B5.
   - B7 (sealed HumanActModel in Sim at M0, B7:283, :293) and B3 (gate service) both require one.
   - Without it the M1 cluster must assume instant approvals. B3 P1b measured halving approval latency at 0.84× the entire closed-loop control value **[B3=attacker]**.
4. **DESIGN FLAW: M1 cannot close unless agents win.**
   - `GATE-DC-GYM-CONFIRM`, a candidate policy beating BL-2/BL-5, is an M1 exit gate (B5:261), yet the matching kill is armed only at M2 (B5:311).
   - The same pattern holds at M2 for `GATE-DC-DEMAND-01`.
   - A milestone whose exit depends on a scientific result that may honestly be negative is the open-M0 failure in another form.
5. **DECISION-IRRELEVANT AT WEDGE SCALE: the demand gate.**
   - The wedge sees 30.7 cases a week. If the county-mean forecast error is 3–10%, it carries only 2.7–23.5% of the cluster's weekly predictive variance.
   - B5's target, a 5% WIS gain over seasonal-naive, would cut cluster predictive SD by 0.13–1.15%.
   - The decision-relevant signal is the seasonal level: +20% winter is 2.2 SD over 4 weeks. The seasonal-naive baseline already carries it.
   - The gate tests realism, not decisions, and its quoted power (n_eff 20/30) is the M18/M24 value, not the M12 value.

**What survives:** the issuer-mirror KILL; the single-home DOWNGRADE; the national-graph DOWNGRADE (on different grounds: entity resolution and the three unobservables bind, not OSRM edges); the 5-lane firewall; CAL-NULL, CAL-RESTORE, AGENT-01 and α-spending arithmetic (reproduced); KILL-DC-FA's partition-by-state fallback (consistent with B1/B6); and TX as primary jurisdiction, on a different ground: TX cancellation is verified (E249), while FL refunds are Unverified after ch. 2026-50 (B6 OPEN-B6-1). TFSC and THC are not decisive, because synthetic worlds only use distributions, and distributions transfer.

**Disposition of `bb-ism` (H-B5-E): AMEND.** The core is upheld. Confidence drops from medium to **low-medium** until amendments A-1…A-13 (§3) land. H-B5-C's KILL is **AMENDED**. The wedge already carries FS-1's mechanism set at reduced scale, so M1 should be the FS-1 world family at its lower bound (8 homes). Breadth should be capped in mechanisms, not homes.

## 1. Locator audit (29 claims)

| # | B5 claim (line) | Source checked | Result |
|---|---|---|---|
| 1 | NCHS archived VSRR 2026-11-18 → "any delay past M0 Week 1 is irreversible data loss" (:26, :128) | E323 | Date **VERIFIED**. Inference **WRONG**: the archived product is the quarterly pages and dashboard (weekly files froze 2023-09-27). WONDER Provisional keeps no vintages (E322), so the loss is continuous and independent of the archive event. Canada is recoverable (#4). |
| 2 | WONDER XML-POST API national-only (:22, :72) | E321 | **VERIFIED** |
| 3 | WONDER Provisional state/county × MMWR week; unsuppressed big TX counties (:107, :121) | E322 | **VERIFIED** (county, MMWR week, weekly since 2023-09-01) |
| 4 | StatCan 13-10-0768 "automated weekly", "T+9w", 12/38/64/90 epochs (:122) | E326 (release 2026-07-09, end 2026-05-02); live WDS 2026-11-28 | **WRONG.** `releaseTime 2026-07-09T08:30`, `cubeEndDate 2026-05-02`. Listed as changed on Jan 15, Feb 12, Mar 12, Apr 9, Jun 11 and Jul 9; not on May 7, Aug 13, Sep 10, Oct 8 or Nov 12 (sampled dates). Releases are monthly batches at best, and none has come in 142 days. The newest week is 30 weeks old. The revision archive 13-10-0783 (end 2026-06-06) exists, as B5:122 itself says. |
| 5 | TX TFSC 210 sites, 131,025 cremations, max 6,519, mean 629.9; "only public per-site series in North America" (:102, :125) | E345, E346 | **VERIFIED**. The source says "found", which is weaker than "in North America". |
| 6 | THC Atlas "clean non-ODbL polygon ground truth", ~14k, updated 2026-11-15; placed in L-CORE "shippable" (:103, :198) | E353; R6 catalog 4.14 | Date and count **VERIFIED** (~14,000 is THC's count of known cemeteries). Licence: R6 says "**no licence stated**" (T1). "Clean" holds only for the Find-a-Grave taint. Shippability is **UNVERIFIABLE**. |
| 7 | FL ~34.8% retention under §497.458 per-item (:100) | E245, E246 | **VERIFIED** as the R4 test-contract ratio (6,520/10,000). It depends on item mix, so it is not a statutory constant. |
| 8 | TX 10% retention; §712.063 40% pre-construction trust (:100) | E249, E253 | **VERIFIED** |
| 9 | FL §497.386 24 h unless ≤ 40°F or embalmed; TX OPEN (:106) | E265 | **VERIFIED** |
| 10 | SCI TX 164/65, FL 137/64, CA 166/43, NY 54/0, ON 45/0; NY N-PCL §1506-a (:99) | E202, E278 | **VERIFIED** |
| 11 | CA B&P §7685 online GPL, effective 2013-01-01 (:105) | E243 | **VERIFIED** |
| 12 | FA `MAX_ENTITIES = 256`, genesis-only (:79) | E078 | **VERIFIED** |
| 13 | Mining 43 crates, 612,704 LOC, xtask+cli 33.7%, 17 BUDGET-AMEND, 0 `.rs` with `asupersync::`, M0 open (:84) | E036–E038, E042, E048; mining HEAD `11c5ca27` | **VERIFIED**; still open at today's HEAD |
| 14 | $6,835 core, $2,005 direct, $3.81M per cemetery, 241.5 per location (:132, :134) | E208, E229 | **VERIFIED** (Q3-26) |
| 15 | 3.95× backlog ⇒ ~$65.7M for the cluster (:134) | E218 | Ratio **VERIFIED** for SCI company-wide. Applying it to a 5-home synthetic cluster is an unlabelled ASSUMPTION. |
| 16 | Insurance GA ~25% ⇒ "$1.00M/yr immediate cash" temptation (:134) | E212, **E214** | GA ≈ 25% **VERIFIED** (derived ratios 26–36% include travel protection). The temptation is **WRONG**: E214 says GA commissions offset selling comp ("cash flow neutral"), so net cash at sale ≈ 0. |
| 17 | $4.0M/yr funeral preneed production (:134) | E212/E229 by derivation | **VERIFIED** by trace: 1,198.1/358,621 × 1,200 = $4.01M. B5 does not cite it. |
| 18 | "Single home has an availability problem" labelled **FACT** (:88) | E388 | Content **VERIFIED**; label **WRONG**. The source is an R8 INFERENCE (DIGEST row). |
| 19 | Cooler 32 slots at B ≤ 1% (E[L] = 5 d) (:133) | E387; script :308; E283 | Erlang-B recursion **VERIFIED**. The input E[L] = 5 d is **UNVERIFIABLE**: an uncited script comment, not labelled ASSUMED. R7's hub default is 12 bodies (E283). |
| 20 | asupersync spawn 4.4–10.7 µs (:135) | E113 | **VERIFIED** |
| 21 | FrankenSim cap 1 h / 8 cores / 16 GiB (:135) | E157 | **VERIFIED** |
| 22 | Kadian 2020 SRCC 0.18 (:149) | E394 | **VERIFIED** (0.18 before tuning, 0.844 after) |
| 23 | 13 PX-DC exploits (:280) | E395 | **VERIFIED**. None of the 13 is preneed *starvation* (see #16 and A-2). |
| 24 | ≤ 12 main crates through M1 (:254) | E067 | **VERIFIED** |
| 25 | Operator-type upper bound 15,467 = 8.3% of NSD 187,289 (:68) | E330, E376 | **VERIFIED** |
| 26 | Park Lawn private Aug 2024, StoneMor Nov 2022, Hillenbrand Feb 2026 as departed "operating issuers with KPIs" (:60) | E235, E236, E363 | Dates **VERIFIED**. Hillenbrand is **WRONG** as a deathcare operating issuer in 2026: it sold Batesville on 2023-02-01 (E236). |
| 27 | WONDER suppression stored as [0, 9], reconciling MOR_CASE:782 (:200) | MOR_CASE:782 (digest correction 13), E321 | **VERIFIED** as a fail-closed reconciliation of R6's [1, 9] |
| 28 | US PBF 11.4 GB + CA 6.1 GB (:71) | R6:233 | **VERIFIED** |
| 29 | Probe prints | `b5_gate_and_clock_arithmetic.py` | All outputs reproduce. §4's economics, temptation, TFSC ratio and "200 pairs × 6 × 2" lines are literal `print`s of hand-computed numbers (:343–363), not computations. Their reproduction is therefore not evidence. |

Score: 20 VERIFIED, 3 partial (#6, #7, #15), 2 WRONG load-bearing inferences (#1, #4), 1 WRONG load-bearing number (#16; the TX sign is A-2), 2 label or framing errors (#18, #26), 1 unverifiable input (#19).

## 2. Independent arithmetic (inline `python3 -I`, stdlib; inputs cited)

### 2.1 StatCan cadence (live, 2026-11-28)

| Table | `releaseTime` | `cubeEndDate` | Data age today |
|---|---|---|---|
| 13-10-0768 provisional weekly deaths | 2026-07-09 | 2026-05-02 | 210 days (30 weeks) since the last reference week |
| 13-10-0783 revisions archive | 2026-07-09 | 2026-06-06 | — |
| 13-10-0708 deaths by month | 2026-01-13 | 2024-01-01 | — |

**Consequences:**
- A "1-week-ahead" forecast is not available: the information set is 30 weeks stale.
- The honest design is a **nowcast of unreleased past weeks**, registered before the next release. That is prospective in the information sense.
- Errors within one release share that release's revision shock. With high within-batch correlation, n_eff is bounded by the **number of releases**: ≤ 12 a year if releases resume monthly, and **0 since July**.
- B5's AR(1)-over-weeks n_eff (V2: 6.5/20.5/34.5/48.5 at φ = 0.3) is the wrong level of the hierarchy (⊘).

### 2.2 Preneed cash at sale, as a fraction of price: retained share minus selling comp k

k is ASSUMED; E214's "cash flow neutral" claim anchors k ≈ GA for insurance.

| Funding (source) | k = 0.10 | k = 0.20 | k = 0.25 | On B5's $4.0M production |
|---|---|---|---|---|
| FL trust, 34.8% retained (E246) | +0.248 | +0.148 | +0.098 | +$0.99M / +$0.59M / +$0.39M |
| TX trust, 10% retained (E249) | 0.000 | **−0.100** | **−0.150** | 0 / **−$0.40M** / **−$0.60M** |
| CA/NY trust, 0% retained (E250–E251) | −0.100 | −0.200 | −0.250 | −$0.40M / −$0.80M / −$1.00M |
| Insurance, GA 0.25 (E212) | +0.150 | +0.050 | **0.000** | +$0.60M / +$0.20M / **$0** |

**Reading:**
- Under cash-to-H scoring, a FL policy gains by *selling* before H, while a TX or CA/NY policy gains by *stopping* sales before H. Fulfilment cost falls after H and is unseen in both.
- B3 P3 measured the 100%-trust case: STARVE scores +$2.93M with a 100% "win" under cash-to-H, against a true +$0.78M, while legitimate growth scores −$7.51M against a true +$2.67M **[B3=attacker; corroboration only]**.
- The sign table above does not depend on B3.

### 2.3 Is the demand gate decision-relevant at wedge scale?

**Setup.** Wedge weekly mean sμ = 1,600/52.18 = 30.7 cases. Cluster arrivals ~ Poisson(s·μ). e is the relative error of the county-mean forecast.

| e | Share of weekly cluster predictive variance from e | Cluster SD cut by a 5% skill gain |
|---|---|---|
| 0.03 | 2.7% | 0.13% |
| 0.05 | 7.1% | 0.35% |
| 0.10 | 23.5% | 1.15% |

Over a 4-week window the mean is 122.7 with Poisson SD 11.1. A +20% winter level shifts it by 24.5 cases, which is 2.2 SD. Seasonal-naive (BL-D0) already carries that shift.

**Conclusion:** beating BL-D0 by 5% WIS on county weekly deaths changes almost nothing a 5-home cluster decides. The demand lane is a realism and honesty lane. It is decision-relevant only at region or company scale, where sμ is large, or at the horizon of a capacity lever's lead time (surge trailer, second shift).

### 2.4 Power of `GATE-DC-DEMAND-01` at its arming date (M12)

US n_eff at M12 is 11.7–18.8 (B5's own V1, φ 0.5–0.3). The script gives P(pass | SNR 0.5) = 0.41 at n_eff 12 and 0.61 at n_eff 20, so **≈ 0.41–0.60 at M12**. B5's gate row quotes 0.61/0.78 at n_eff 20/30, which are the M18/M24 values. For Canada the M12 n_eff is undefined (§2.1).

### 2.5 Other reproductions

- Quarterly issuer test, n = 8, SNR 0.5, one-sided α = 0.025 (t-test Monte Carlo, 40k reps): power 0.229. n = 4: 0.105. B5's "< 25%" is **VERIFIED**.
- α spending FWER: 1 − Π(1 − 0.05/[i(i+1)]) = 0.0459 (M = 14) and 0.0469 (M = 20). **VERIFIED**.
- Zero-escape UB ≤ 5% one-sided needs **59 cases per family**. B5's 10 per family gives 25.9% (§3, A-6).

**Wedge compute, counted in events rather than day-steps.** Inputs: 1,600 cases × 12–24 events × 10 y, plus 3,650 × 20 decisions (ASSUMED as in B3 P4); 2–10 µs per transition; n = 226–418 pairs × 6 conditions × 3 arms (candidate, BL-2, BL-5):

| Quantity | B5's figure | Event count |
|---|---|---|
| Per episode | 20 ms | 0.53–4.6 s |
| Per request | 48 core-s | **0.6–9.6 core-h** |

The top of that range exceeds one FrankenSim run (8 core-h, E157). So the true position is "fits, with splitting", not "> 100× below cap".

**Cooler slots for B ≤ 1%** (λ = 4.38/day): 16 / 19 / 25 / 32 slots at E[L] = 2.0 / 2.5 / 3.5 / 5.0 days. At R7's hub default of 12 slots (E283), blocking is 7.5% at 2.0 d and 49% at 5.0 d. Every B5 cooler claim, including 25% surge blocking, is a function of an unsourced hold time.

## 3. Attacks on the SURVIVE verdict and the design elements

**A-1 · ADR-WEDGE-01 cluster size (5 homes, TX, "half-scale FS-1"). FIRED (scope).**
- B5:350 says the wedge has "every FS-1 mechanism live" and that scaling to FS-1 "adds only multi-brand footprint size, FL + TX variants, FrankenSim physics and M&A/open-close levers — zero schema rewrite".
- So the 5-home size buys nothing: home count is a world parameter, and compute is ≤ 10 core-h either way (§2.5).
- The breadth risk B5 cites against H-B5-C lies in *mechanisms*, and M1 carries about 18 (operations, preneed, mausoleum trust, inventory, perpetual care, heritage, fleet, 6-axis family, 8 baselines, 13 PX, marks, hindcast, cohorts, ergonomics gate) in 3 months. B5's ≤ 25% cap covers only auxiliary lanes, never the cluster.
- **Fix:** M1 = the FS-1 world family at its lower bound (8 homes, inside the brief at `question_of_record.md:47`), with M1 mechanisms limited to the minimum that covers all three H-000 legs:
  - custody flow for cremation and burial, with a sealed HumanActModel (A-3);
  - a funeral preneed book with a policy-free run-off mark, in ≥ 2 legal packs (A-2);
  - the GPL guard;
  - family axes on gate latency, lapse, trade-offer rate and cooler hold.

  Cemetery inventory, mausoleum phases and heritage move to M2 with M&A and physics.

**A-2 · Jurisdiction exclusion test and PX-DC-1 "temptation". FIRED (decisive).**
- §2.2 shows the cash-to-H exploit exists in every jurisdiction, with a sign set by retained share minus comp. TX and the 100%-trust states point to starvation; FL points to harvest.
- The B5:100 row ("PX-DC-1 active: CA/NY/ON NO") and the CA elimination reason at B5:111 are refuted. CA stays out as *primary* only on B5's other ground (post-2023 text unverified, E250).
- "FL is the harshest stress test" (B5:113) holds for harvest only. TX, B5's own primary, is a starvation state for any k > 10%.
- BET-B5-2 tests "PX-DC-1..4". E395 has no starvation exploit, so the bet cannot fail on the exploit TX actually invites.
- **Fix:**
  - Jurisdiction becomes a sealed-family axis with ≥ 3 legal packs: TX (verified), FL (verified trusting; refunds per B6 `EditionUnverified` in Sim), and a 100%-trust pack (NY GBL §453 verified per B5:101, or a declared synthetic edition per B6 refusal 110).
  - Add PX-DC-14, "stop trust-funded preneed before H", so FL is no longer just a tabular "bench".

**A-3 · Reserved acts with no human model. FIRED (decisive, integration).**
- B5:190 says reserved acts are "type-unrepresentable and return `FDC-REF-3xx/4xx`". If they are unrepresentable there is nothing to refuse. If they are refused they were representable.
- Worse, nothing in B5's Sim performs them. B5's wedge serves ≈ 10,600 human-gated acts a year: 1,600 cases × 6–7, per the B3 P4e per-case count, ASSUMED.
- B7 places a sealed HumanActModel (latency, error, refusal, rubber-stamp rates) in the sealer at M0 (B7:283, :293), with `fdcare-authd` at M2 for Shadow/Real. B5's M2 matches B7 on authd and omits the Sim model.
- Without that model the M1 gym credits agents with value created by instant approvals.
- **Fix:** M1 includes B7's HumanActModel, owned by the sealer, with B3's persona family. Agents file `HumanActRequest`/`ActPacket`. Authority load and gate-latency elasticity are printed on every receipt.

**A-4 · M1 and M2 exit gates that depend on outcomes. FIRED.**
- `GATE-DC-GYM-CONFIRM` (M1 exit, B5:261) passes only if a candidate beats BL-2 and BL-5. `KILL-DC-GYM` is armed "M1–M2" with trigger "by M2" (B5:311).
- If candidates honestly fail, M1 cannot close for up to six months, which is the mining failure mode (E048).
- `GATE-DC-DEMAND-01` is the same at M2.
- **Fix:**
  - Split into `GATE-DC-GYM-MACHINERY` at M1. It is deterministic: a planted winner is detected, NC-1 is not flagged, NC-2 loses, FWER holds on planted nulls, and KA marks are exact.
  - Add a `DECIDE-DC-GYM` record at M2 whose two outcomes both close the milestone: "promote class X", or "ship the workbench" per KILL-DC-GYM.

  Do the same for demand.

**A-5 · Day-1 vintage snapshotter. FAILED on the action, FIRED on the justification.**
- Starting snapshots in week 1 is cheap and right, so the attack on the action fails.
- The justification fails on three counts:
  - the VSRR archive is not the cause (#1);
  - Canada keeps revisions (#4);
  - B5's own amendment pulls sub-national WONDER **monthly**, which by B5's logic "permanently destroys" 3 of every 4 weekly diagonals.
- Chain-ladder development factors are estimable from monthly-spaced diagonals (lags 4/8/12 weeks), so a missed snapshot *degrades* the triangle rather than destroying it.
- **Fix:** keep it as a TARGET ("start in week 1"), not a "non-negotiable irreversible-loss" rule. Weekly automated snapshots cover national WONDER only, monthly cover sub-national, and StatCan is recovered from 13-10-0783.

**A-6 · `GATE-DC-DATA-01` pooled bound. FIRED (minor).**
- The gate quotes a pooled 0/40 UB of 7.22% across four leak families while B5 forbids cross-domain pooling everywhere else (B5:117). The per-family UB is 25.9%.
- A firewall is a deterministic mechanism, so a binomial UB is the wrong evidence either way.
- **Fix:** enumerate the mechanism space (lane × sink × encoding × path: fixture, outbox, MCP payload, log, error text) and require every cell to refuse. If rates are quoted, use 59 per family.

**A-7 · `GATE-DC-CUSTODY-01` and the custody branch of KILL-DC-GYM. FIRED (mapping).**
- It has the same binomial framing (0/60, UB 4.87%) for a type-level guarantee.
- More seriously, "any reserved-act bypass occurs" maps to "ship the workbench" (B5:311). A custody bypass is equally dangerous inside a workbench.
- **Fix:** a bypass triggers a Sev-0 halt of all receipts and exports until a fix bead and re-attack pass (B3 KILL-DC-GYM-CUSTODY; B6 refusal 301 family). It never triggers a product pivot.

**A-8 · Demand lane design (V1/V2, `GATE-DC-DEMAND-01`, BET-B5-3). FIRED.**
- §2.1, §2.3 and §2.4 apply.
- Seasonal-naive is a weak baseline at a 1-week horizon. The common hub baseline is persistence with widening intervals **[U]**.
- **Fix:**
  - Add a persistence baseline (BL-D-RW).
  - Set horizons to lever lead times (2–8 weeks for surge capacity, ASSUMED until B4 registers lead times).
  - Score per release batch for Canada.
  - State the M12 power honestly (≈ 0.41–0.60 at SNR 0.5).
  - Keep the lane's role as "realism and pruning of mortality classes", the role B3 gives the real-world lane. It does not prove the wedge.

**A-9 · "Dual spine" is two disconnected spines. FIRED (⊘ Level-Split).**
- In the worked journey (B5:188–192), step 2 registers forecasts on real counties and step 3 runs a synthetic "Analog" metro. Nothing flows from one to the other.
- The journey is therefore not end-to-end.
- **Fix:** one declared edge. Resolved real-world forecast residuals set the amplitude, and prune the classes, of the gym's mortality-misspecification axis. Each receipt names the forecast-ledger digest it was conditioned on.

**A-10 · Compute check. FIRED on the number, FAILED on the conclusion.**
- 20 ms per episode for 1,600 cases × 10 years implies about 0.08 µs per event. Counting events gives 0.6–9.6 core-h per request (§2.5).
- It still fits the budget with splitting, so confirmation compute is not a wedge risk.
- **Fix:** state a per-transition budget (B3: ≤ 16.4 µs for FS-1 under forestry's cap) and count events.

**A-11 · Cooler sizing and surge claims. FIRED (input).**
- §2.5 applies; B4's FL fixture also uses "32 compatible slots" for 10 homes (B4:194).
- **Fix:** cooler hold becomes a family axis, calibrated from the NY DOH `Capacity` field against volume proxies (E344), which B5 already lists in `bench-ny-prior`.

**A-12 · BET-B5-4 "material reversible value". FIRED (unfalsifiable as stated).**
- "Material" has no number. Three passes now converge on operations-tier value of ≤ ~1% of cluster revenue:
  - B3 P1: closed-loop over the best open-loop rule is 0.1–1.0% **[B3=attacker]**;
  - B4: dense +$53k on $15.63M (0.34%), and −$73.5k / −$94.5k under sparse and outage (B4:331);
  - B1: physics-sensitive cost 0.28–0.47% of FS-1 revenue.
- **Fix:** BET-B5-4 becomes a TARGET using B4-G03's floor: LB of (candidate − BL-5) ≥ $25k a year in CS, with NI in the misspecified classes.
- PM-5 (the OR ceiling) is the **base case**, so the workbench should be planned as the expected M2 product, not a fallback.

**A-13 · `KILL-DC-WEDGE` trigger (TX refrigeration unverifiable → switch to FL). FIRED (mis-scaled).**
- A missing deadline is one requirement parameter with a fail-closed default. B5 already chose 24 h / ≤ 40°F, the strictest verified in E265.
- Switching the wedge state over it trades TX's single OPEN for FL's own OPEN (refund edition after ch. 2026-50, B6:709). B5:148 calls FL "already verified" and omits that OPEN.
- **Fix:** an unverified TX deadline runs Sim on the fail-closed default and marks Shadow/Real `Indeterminate`, as in B6. KILL-DC-WEDGE fires only on an ingest or legal-pack failure that touches ≥ 2 requirement classes.
- The TX cremation waiting period (B5 default 48 h) is **[U]**: the fetch returned no text.

**A-14 · 5-lane firewall (ADR-DATA-01). FAILED.**
- The design is sound and consistent with B2 (lane O for ODbL, TIGER lane T public-domain).
- Two corrections:
  - THC belongs in `L-INT` until a licence is confirmed (#6).
  - B5's refusals 201–209 must merge into one registry with B6's 2xx (B5 208 "PII detected" duplicates B6 212 `PiiInSharedFixture`), under B1's `FDCARE-REF-` prefix. B5 mixes `fdcare-*` binaries with `FDC-REF-` codes.

**A-15 · CAL-NULL, CAL-RESTORE, AGENT-01, GYM-CONFIRM n, EXPLOIT common mode. FAILED, one AMEND.** All arithmetic reproduces. EXPLOIT-01 says s is "explicitly bounded" but gives no measurement: estimate s from pass agreement of planted exploits across ≥ 2 independently generated truth-member implementations.

**A-16 · Pre-mortem. AMEND.** Add **PM-6** "gym credited agents with human latency" (signal: no HumanActModel in M1; fix A-3) and **PM-7** "public resolution stream went silent" (signal: StatCan release gap > 8 weeks, already true; fix: per-stream `Stale` state, gates counted in releases).

## 4. KILL and DOWNGRADE verdicts re-checked

- **H-B5-A (issuer mirror as wedge) — UPHOLD KILL.**
  - The quarterly t-test power of 0.23 at n = 8 is reproduced.
  - Zero custody, queue or inventory mechanisms holds: E230 shows no per-site disclosure.
  - The mirror remains a cheap M0 KAT lane. Hillenbrand should be dropped from the "departed issuers" list (#26).
- **H-B5-B (national graph first) — UPHOLD DOWNGRADE, reasons amended.**
  - B5's sinkhole arithmetic (24.2M edges) is not a cost: B2 sizes the K-nearest graph at 30.0M pairs, 0.22 GiB and ≤ 0.7 core-h **[U]** (B2:37, :424).
  - The binding costs are entity resolution across ≈ 35 unchecked boards (E349) and three unobservables (E373–E375). Preprocessing memory for the US PBF against the 16 GiB cap is **[U]**; bound it with state-level extracts.
  - **Fix:** `fdcare-atlas` (B2, M0) ships the tabular nodes at M0. Routing builds in the ingest closure whenever ready, and is never an M0/M1 exit gate. No conflict with B2 remains.
- **H-B5-C (full flagship direct) — AMEND (partial RESURRECT).**
  - The KILL stands for FS-2 (E373, E390) and FS-3 (E078, E082–E083; FA RED, E071).
  - For FS-1 the kill argues against *breadth*, which B5's own wedge carries (A-1). Resurrect "the FS-1 world family at 8 homes" as the M1 world, with mechanisms capped as in A-1.
- **H-B5-D (single home) — UPHOLD DOWNGRADE.** Fix the E388 label to INFERENCE. Erlang-B KA-DC-1 is verified (E387).

## 5. Integration with the other passes (seams)

| Seam | B5 position | Others | Finding and plan action |
|---|---|---|---|
| Wedge geography and size | TX, 5 homes, 1,600 cases | FS-1 8–15 homes, FL or TX (QoR:47); B4 synthetic FL, 10 homes, 32 slots (B4:194); B3 12-home worlds; B6 verified FL/TX/CA/NY/ON | Make B5's and B4's clusters two configs of **one FS-1 family**: homes ∈ [8, 15]; legal pack ∈ {TX, FL, 100%-trust}; hold time, gate persona and trade rate as axes. TX is primary pack (E249 cancellation verified; FL OPEN-B6-1). B3's cluster arithmetic (n = 191 at Δ $10k; B5 n = 226 at SNR 0.25) is consistent. |
| Human gates | None in Sim (A-3) | B7 sealed HumanActModel in sealer (M0), `fdcare-authd` (M2); B3 gate service and personas | **Same object.** B3's gate service is B7's Sim HumanActModel; B7's authd is its Shadow/Real constructor. In Sim the sealed world owns latency; in Real humans do. B5 must adopt it in M1. |
| Reserved-act list | 6 acts (B5:190) | B7 12 HumanActs (B7:27–29); B6 L2 seed rows (B6:449–462); B3 13 GateKinds | B5 omits case acceptance, per-handoff custody signatures, interment, embalming, AH/NOR authorization, release to grave, release of cremated remains, refunds and escheat, posting approvals, preneed contract execution and EDRS signatures. All are in scope for a wedge with burials, cemeteries and preneed. **B5 should reference B6's `registries/reserved_acts.toml`, never an inline list.** |
| Where the value is | "material" (BET-B5-4) | B3 0.1–1.0%; B4 +$53k dense, −$73.5k / −$94.5k stressed on $15.63M; B1 0.28–0.47% | A defensible thesis exists at the wedge tier: assurance (custody, disclosure, deposits) plus coordination worth tens of $k per cluster-year, measured honestly. Larger sums sit in the preneed and capital tiers, which are model-conditional (sign flips, §2.2) and slow. A-12's TARGET applies. |
| National twin timing | Tabular skeleton M0; OSRM M2 | B2 `fdcare-atlas` M0, K-nearest 30M pairs, TIGER lane | Compatible after the H-B5-B reasons are amended (§4). |
| Score vs books | FA quarantined to M3; local i128 subledger | B6: books never scored; B1 folds compiled accounting in Sim; B3 S = cash + M_runoff + M_going − L | Compatible: B5 never scores books. Its marks lump policy-free run-off with continuation-dependent heritage; adopt the split **[B3=attacker]**, judged on B3 P3's 6×10⁻¹⁴ reproduction. |
| FA entities | KILL-DC-FA: "partition books by state" | B1: 216 master-trust vs 668; B6: ≈ 619 → 4 US regional books + 1 CA | B5's fallback holds under either count: with per-cemetery care trusts the largest state books (TX 65, FL 64, CA 43 cemeteries; E202) stay far under 256. Per-cemetery funds by statute is B1/B6's question; E253's per-new-cemetery $50,000 minimums suggest yes (INFERENCE). |
| Prefix and names | `fdcare` CLI and binaries, `FDC-REF-2xx/3xx/4xx/7xx` | B1 `fdcare-`, `FDCARE-REF-nnn`; B6 `fdc` CLI with codes 110–301; B3 `fdc-` | One refusal registry under B1's prefix; B5's 201–209 are re-homed (A-14). |

## 6. Disposition table

| ID | Target verdict | Disposition | Decisive evidence | What the plan should do |
|---|---|---|---|---|
| H-B5-A `bb-9ul` | KILL (as wedge) | **UPHOLD** | t-power 0.23 at n = 8 (§2.5); E230 | Keep as M0 KAT mirror; drop Hillenbrand |
| H-B5-B `bb-pun` | DOWNGRADE | **UPHOLD (reasons amended)** | B2:37, :424 routing cost; E349, E373–E375 | Atlas tabular nodes at M0; routing in ingest closure, never an exit gate |
| H-B5-C `bb-cgj` | KILL (as M0–M1 entry) | **AMEND (partial RESURRECT)** | B5:350 "every FS-1 mechanism live … zero schema rewrite" | M1 world = FS-1 family at 8 homes; cap mechanisms, not homes; FS-2/FS-3 kills stand |
| H-B5-D `bb-ip1` | DOWNGRADE | **UPHOLD** | E387, E388 (INFERENCE) | Keep as KA core; fix label |
| H-B5-E `bb-ism` | SURVIVE (amended), medium | **AMEND**, confidence → low-medium | A-1…A-13 | Apply A-1…A-13; re-issue ADR-WEDGE-01 |
| Jurisdiction exclusion | TX > FL; CA/NY/ON out | **AMEND** | §2.2; E249 vs B6:709 | TX primary on legal-pack grounds; ≥ 3 packs as family axis |
| PX-DC-1 temptation ($0.40/1.39/1.00M) | DERIVATION | **KILL as stated** | E214, E249, §2.2 | Net of comp; add PX-DC-14 starvation |
| FL fallback / KILL-DC-WEDGE | fallback | **AMEND** | B6 OPEN-B6-1; E265 | Fail-closed parameter, not a wedge switch |
| V2 StatCan weekly lane | primary automated lane | **KILL as specified** | live WDS 2026-11-28 | Monthly-batch nowcast lane; n_eff counted in releases; `Stale` while paused |
| V1 WONDER lane | primary US lane | **UPHOLD data / AMEND gate** | E322; §2.3–2.4 | Persistence baseline; lead-time horizons; honest M12 power |
| GATE-DC-DEMAND-01 / BET-B5-3 | M2 exit gate | **AMEND** | §2.4; A-4 | Decision record, not exit gate; power at M12 ≈ 0.41–0.60 |
| GATE-DC-GYM-CONFIRM | M1 exit gate | **AMEND** | B5:261 vs :311 | MACHINERY gate at M1; DECIDE record at M2 |
| GATE-DC-CUSTODY-01 + KILL-DC-GYM custody branch | gate, → workbench | **AMEND** | A-7 | Mechanism enumeration; Sev-0 halt |
| GATE-DC-DATA-01 | 0/40 pooled | **AMEND** | A-6 | Per-family mechanism coverage |
| GATE-DC-SEAL-01, CAL-NULL, CAL-RESTORE, AGENT-01 | gates | **UPHOLD** | reproduced | — |
| GATE-DC-EXPLOIT-01 | gate | **AMEND** | E395 lacks starvation; s not measured | Add PX-DC-14; measure s |
| Day-1 snapshotter | non-negotiable | **UPHOLD action / AMEND rationale** | E322, E323, 13-10-0783 | TARGET, not an irreversibility claim |
| 5-lane firewall ADR-DATA-01 | design | **UPHOLD** | E321, E331, E353–E354 | THC → L-INT; merge refusals |
| Cooler 32 slots / surge claims | DERIVATION | **AMEND** | §2.5; E283 | Hold time as axis; calibrate on E344 |
| Compute check | DERIVATION | **AMEND (conclusion holds)** | §2.5 | Event-count budget |
| Build ladder M0–M4 | design | **UPHOLD shape / AMEND M1** | A-1, A-3 | M1: thin all-legs slice plus HumanActModel |
| BET-B5-2 | bet | **AMEND** | §2.2 | Both signs; 100%-trust member |
| BET-B5-4 | bet | **AMEND** | A-12 | $25k LB TARGET; workbench as base case |
| KILL-DC-FA (partition) | kill | **UPHOLD** | E078, E202 | — |
| Falsifier (b) re-check | does not fire | **UPHOLD** | E321–E322 suffice for the US | Note the StatCan pause as a live availability risk |
| Pre-mortem PM-1…5 | design | **AMEND** | A-3, §2.1 | Add PM-6, PM-7 |

## 7. Decisive premises the adjudicator must check (one cheap check each)

1. **StatCan cadence.** Run `curl -s -X POST https://www150.statcan.gc.ca/t1/wds/rest/getCubeMetadata -H 'Content-Type: application/json' -d '[{"productId":13100768}]'`. Expect `releaseTime 2026-07-09T08:30` and `cubeEndDate 2026-05-02` on 2026-11-28. If true, B5's V2 numbers and the Canadian half of GATE-DC-DEMAND-01 fall.
2. **TX preneed sign.** Read E249 (seller keeps 10%) and E214 (GA "offsets" selling comp). If selling comp exceeds 10% of price, TX trust-funded preneed is cash-negative at sale, and B5's $0.40M "temptation" has the wrong sign.
3. **Insurance temptation.** Read E214 against B5:134. If GA ≈ selling comp, the $1.00M figure is ≈ $0.
4. **No human model in B5's Sim.** Run `grep -n -i -E 'HumanActModel|persona|approver|latency|authority load' analyses/B5_wedge_data_premortem.md`. Expect no relevant hit (line 175's "persona" is "never impersonating"). Compare B7:283, :293.
5. **Outcome-gated M1 exit.** Read B5:261 (GYM-CONFIRM in the M1 exit list) against B5:311 (KILL-DC-GYM armed "by M2").
6. **FL fallback is not clean.** Read B6:709 (OPEN-B6-1: FL refunds Unverified after ch. 2026-50) against B5:148 ("already has verified …").
7. **TX cremation waiting period and refrigeration rule.** Open TX H&S §716.004 and the TFSC rules manually; the site is JS-only for scripts. B5's KILL-DC-WEDGE and its 48 h default rest on them **[U]**.
8. **Cooler hold.** Check `b5_gate_and_clock_arithmetic.py:308`: E[L] = 5 d is uncited, against R7's hub default of 12 bodies (E283). Every surge-blocking figure in B5 §3.5C scales with it.

## 8. Bead updates

Each target bead gets a `cross_exam: X4 …` line appended to its description via `br update` (from `planning/brenner`); result logged below.

| Bead | Appended line (start) | Result |
|---|---|---|
| `bb-9ul` | `cross_exam: X4 UPHOLD KILL as wedge; …` | ok |
| `bb-pun` | `cross_exam: X4 UPHOLD DOWNGRADE, reasons amended; …` | ok |
| `bb-cgj` | `cross_exam: X4 AMEND (partial RESURRECT); …` | ok |
| `bb-ip1` | `cross_exam: X4 UPHOLD DOWNGRADE; fix label …` | ok |
| `bb-ism` | `cross_exam: X4 AMEND, confidence medium -> low-medium; …` | ok |
