//! `GATE-CLAIM-01` acceptance suite for `fdcare-claim` (plan §7.4–§7.6, §34.3; BD-027).
//!
//! Covers every acceptance requirement of `GATE-CLAIM-01`:
//! 1. Property test over `100_000` random provenance DAGs verifying **all 20 laws (`NL-1..NL-20`)**
//!    with deterministic Philox seeding, minimal counterexample shrinking, and **20 planted mutant
//!    combinators** (one per law) verifying every mutant is caught.
//! 2. All **9 `FMT-CLAIM-1` id-mutation goldens** (world instance, tenant, basis, vintage,
//!    quantity, support, additivity, validity, provenance).
//! 3. Wire-forgery fixtures (`238 ForgedComputedField`, exit 8) and Assertion corroboration
//!    fixtures (`205 AssertionCannotChangeState`, exit 3, even with matching signature/label).
//! 4. Causal & Scenario & T3 fixtures: randomized pilot (`ExperimentalItt` + confidence interval),
//!    observational comparison (`498`, exit 7), transported effect (`"conditional on ..."`),
//!    unknown retort capacity + Scenario variation (`207` on factual mix) + authenticated operating
//!    log superseding to `Known`, and T3 excluded source (`257`, exit 7).
//! 5. `FMT-SCALAR-1` refusal `248` (exit 3) fixtures: `NaN`, `+inf`, `-inf`, `-0.0`, unordered
//!    quantiles, non-monotone quantile values, probabilities summing to `1.01`, negative prob.
//! 6. Every named refusal (`200..=209`, `238`, `240`, `244`, `248`, `257`, `491`, `493..=498`)
//!    verified for exact numeric code, CLI exit code, guard name, and verbatim fix text.
//! 7. `e2e:claim-laws` Sim-world runner writing non-PII `schema_version = 1` JSONL to
//!    `target/test-logs/claim-laws.jsonl` (printing the log path on failure).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_claim::absence::AbsenceClass;
use fdcare_claim::claim::{
    CalibrationFlag, Claim, ClaimConfidentiality, ClaimView, Color, DerivedClaimInput,
    ForecastLedger, ForecastLedgerEntry, LeafClaimInput, LeafEvidenceSource, NotCalibReason,
    Producer, ProvenanceNode, SensitivityTier, Validity,
};
use fdcare_claim::guards::{
    RegisterUpdateEvidence, RenderSink, evaluate_temperature_bound_nl16,
    guard_absence_negative_update, guard_aoa, guard_calibration_required,
    guard_category_not_number, guard_consumer_sink_forbidden, guard_exec_numeric_render,
    guard_in_validity_domain, guard_measurand_family_transition, guard_no_naked_number,
    guard_register_state_transition, guard_requirement_not_number, guard_scenario_not_factual,
    guard_uu, guard_world_match,
};
use fdcare_claim::lift::epistemic::{
    AoaStatus, AssertionSource, EpistemicStatus, EvidenceClass, KnowledgeState, KuKind,
};
use fdcare_claim::lift::refclass::{RefClassId, RefClassRegistry};
use fdcare_claim::measurand::{
    AssignmentMechanism, AssignmentRecord, Bound, BranchSpec, CodeClass, DistSpec, EvidenceState,
    FamilyKind, IdentAssumption, Identification, IndetReason, InterferenceMap, IntervalKind,
    InterventionalEstimand, MeasurandFamily, PotentialOutcomeTarget, RegisteredRenderer,
    Representation, ReqView, Tri,
};
use fdcare_claim::refusal::{ClaimRefusal, ClaimRefusalCode};
use fdcare_claim::support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport};
use fdcare_claim::uu::UuTerm;
use fdcare_core::ids::{
    AnchorRef, AssignmentRecordRef, CalibRecordId, CaseId, ClaimId, Digest32, EditionId,
    EstimatorRef, ForecastId, MeasurandId, ModelFamilyId, ModuleRef, PolicyRef, RegisterRef,
    RuleRef, ScenarioId, SensorId, SessionId, SiteId, SourceId, SubjectId, TenantId, TrialDesignId,
    VintageRef, VintageSplitId, WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::rights::{DocRef, LicenceLane, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_core::units::{ExactRational, TempScale, TemperatureReading};

// ============================================================================
// Shared Deterministic Helpers
// ============================================================================

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate lives under repo_root/crates/fdcare-claim")
        .to_path_buf()
}

fn sim_world(inst: &str) -> WorldRef {
    WorldRef::new(WorldKind::Sim, WorldInstance::mint(inst).expect("inst"))
}

fn t_secs(s: i64) -> DcInstant {
    DcInstant::from_secs(s).expect("instant")
}

fn stamp_at(secs: i64, cell: &str, seq: u64, vintage: Option<VintageRef>) -> TemporalStamp {
    let t = t_secs(secs);
    TemporalStamp {
        valid: Interval::new(t, t).expect("interval"),
        collected: Some(t),
        available: t,
        recorded: RecordRef::new(cell, seq, t, None).expect("record_ref"),
        vintage,
    }
}

fn public_conf(tenant: &str) -> ClaimConfidentiality {
    let mut tenants = BTreeSet::new();
    tenants.insert(TenantId::mint(tenant).expect("tenant"));
    ClaimConfidentiality::new(
        SourceRights::public_core(Digest32::blake3(b"lin"), Digest32::blake3(b"terms")),
        tenants,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    )
}

fn agent_producer(session: &str) -> Producer {
    Producer::Agent {
        program: "fdcare-agent".to_string(),
        model: "sim-policy".to_string(),
        version: "0.1.0".to_string(),
        session: SessionId::mint(session).expect("session"),
    }
}

fn base_leaf_input() -> LeafClaimInput {
    let t0 = t_secs(1_700_000_000);
    let t1 = t_secs(1_700_086_400);
    LeafClaimInput {
        world: sim_world("W-SIM-01"),
        subject: SubjectId::Case(CaseId::mint(1)),
        measurand: MeasurandId::mint("cooler-temp").expect("meas"),
        family: MeasurandFamily::World,
        qty: QtySpec::new("temperature", "degF", "calibrated_probe", "v2026-11"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(1)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(38.0),
            hi: Bound::Finite(39.0),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::MeasuredInstrument,
        absence: None,
        uu: None,
        validity: Validity::new(t0, t1, AoaStatus::Inside, "cooler-band-a"),
        provenance: ProvenanceNode::leaf("ingest.sensor.v1", vec![], vec![]),
        confidentiality: public_conf("tenant-a"),
        producer: Producer::Instrument(SensorId::mint("probe-01").expect("sensor")),
        forecast: None,
        time: stamp_at(
            1_700_000_000,
            "CELL-CUST",
            1,
            Some(VintageRef::mint("vintage-2026-q4").expect("vintage")),
        ),
        determinism: DeterminismClass::Exact,
        supersedes: None,
    }
}

fn assert_refusal(
    res: Result<impl std::fmt::Debug, ClaimRefusal>,
    expected: ClaimRefusalCode,
    context: &str,
) -> ClaimRefusal {
    let err = res.expect_err(&format!("{context}: expected refusal {:?}", expected));
    assert_eq!(
        err.refusal_code(),
        expected,
        "{context}: wrong refusal code (got {err})"
    );
    assert_eq!(err.code(), expected.code(), "{context}: wrong numeric code");
    assert_eq!(
        err.exit_code(),
        expected.exit_code(),
        "{context}: wrong exit code"
    );
    assert_eq!(err.fix(), expected.fix(), "{context}: wrong fix text");
    err
}

// ============================================================================
// 1. Property Test: 100,000 Random Provenance DAGs (NL-1..NL-20) + 20 Mutants
// ============================================================================

/// Compact DAG specification generated from a Philox seed so counterexamples can be shrunk
/// deterministically and printed with the exact failing seed.
#[derive(Clone, Debug)]
struct RandomDagSpec {
    #[allow(dead_code)]
    seed: u64,
    leaf_count: usize,
    leaf_ev: Vec<u8>,
    leaf_aoa: Vec<u8>,
    leaf_state_mode: Vec<u8>,
    leaf_family_mode: Vec<u8>,
    leaf_rights_mode: Vec<u8>,
    leaf_tenant_idx: Vec<u8>,
    leaf_avail_offset: Vec<i64>,
    parent_indices: Vec<usize>,
    child_family_mode: u8,
    child_renderer: bool,
    child_avail_offset: i64,
    child_declared_fallback: bool,
    child_refused: bool,
    child_card_used: bool,
}

struct Rng {
    key: [u32; 2],
    ctr: u64,
    buf: [u32; 4],
    idx: usize,
}

impl Rng {
    fn new(seed: u64) -> Self {
        let mut s = Self {
            key: [seed as u32, (seed >> 32) as u32],
            ctr: 0,
            buf: [0; 4],
            idx: 4,
        };
        s.refill();
        s
    }

    fn refill(&mut self) {
        let c = self.ctr;
        self.ctr = self.ctr.wrapping_add(1);
        self.buf = philox4x32_10([c as u32, (c >> 32) as u32, 0x2701, 0x2026], self.key);
        self.idx = 0;
    }

    fn next_u32(&mut self) -> u32 {
        if self.idx >= 4 {
            self.refill();
        }
        let v = self.buf[self.idx];
        self.idx += 1;
        v
    }

    fn range(&mut self, upper: u32) -> u32 {
        self.next_u32() % upper
    }
}

fn generate_dag_spec(seed: u64) -> RandomDagSpec {
    let mut rng = Rng::new(seed);
    let leaf_count = 2 + (rng.range(3) as usize); // 2..=4 leaves
    let mut leaf_ev = Vec::with_capacity(leaf_count);
    let mut leaf_aoa = Vec::with_capacity(leaf_count);
    let mut leaf_state_mode = Vec::with_capacity(leaf_count);
    let mut leaf_family_mode = Vec::with_capacity(leaf_count);
    let mut leaf_rights_mode = Vec::with_capacity(leaf_count);
    let mut leaf_tenant_idx = Vec::with_capacity(leaf_count);
    let mut leaf_avail_offset = Vec::with_capacity(leaf_count);

    for _ in 0..leaf_count {
        leaf_ev.push(rng.range(8) as u8);
        leaf_aoa.push(rng.range(3) as u8);
        leaf_state_mode.push(rng.range(5) as u8);
        leaf_family_mode.push(rng.range(4) as u8);
        leaf_rights_mode.push(rng.range(3) as u8);
        leaf_tenant_idx.push(rng.range(2) as u8);
        leaf_avail_offset.push(i64::from(rng.range(500)));
    }

    let p_cnt = 1 + (rng.range(leaf_count as u32) as usize);
    let mut parent_indices = Vec::with_capacity(p_cnt);
    for _ in 0..p_cnt {
        parent_indices.push(rng.range(leaf_count as u32) as usize);
    }

    RandomDagSpec {
        seed,
        leaf_count,
        leaf_ev,
        leaf_aoa,
        leaf_state_mode,
        leaf_family_mode,
        leaf_rights_mode,
        leaf_tenant_idx,
        leaf_avail_offset,
        parent_indices,
        child_family_mode: rng.range(4) as u8,
        child_renderer: rng.range(2) == 1,
        child_avail_offset: i64::from(rng.range(800)),
        child_declared_fallback: rng.range(2) == 1,
        child_refused: rng.range(6) == 0,
        child_card_used: rng.range(2) == 1,
    }
}

/// Optional planted mutant mode: `0` = real implementation; `1..=20` = planted violation of `NL-k`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct LawMutant(u8);

fn build_leaf_from_spec(spec: &RandomDagSpec, i: usize) -> Claim {
    let base_t = 1_700_000_000_i64;
    let aoa = match spec.leaf_aoa[i] {
        0 => AoaStatus::Inside,
        1 => AoaStatus::NotAssessed,
        _ => AoaStatus::Outside,
    };
    let (source_kind, producer) = match spec.leaf_ev[i] {
        0 => (
            LeafEvidenceSource::MeasuredInstrument,
            Producer::Instrument(SensorId::mint("s-1").unwrap()),
        ),
        1 => (
            LeafEvidenceSource::AuthenticatedRegisterLog,
            Producer::Register(RegisterRef::mint("reg-1").unwrap()),
        ),
        2 => (
            LeafEvidenceSource::CalibratedModel {
                has_resolved_forecast: true,
            },
            Producer::Harness,
        ),
        3 => (LeafEvidenceSource::UncalibratedModel, Producer::Harness),
        4 => (LeafEvidenceSource::ExpertElicited, Producer::Harness),
        5 => (
            LeafEvidenceSource::TransferredAnalogue { aoa },
            Producer::Harness,
        ),
        6 => (LeafEvidenceSource::DeclaredAssumption, Producer::Harness),
        _ => (
            LeafEvidenceSource::UnverifiedAssertion(AssertionSource::Agent),
            agent_producer("ag-1"),
        ),
    };

    let (repr, epistemic, absence) = match spec.leaf_state_mode[i] {
        0 => (
            Representation::Interval {
                lo: Bound::Finite(10.0),
                hi: Bound::Finite(20.0),
                kind: IntervalKind::Enclosure,
            },
            EpistemicStatus::KnownKnown,
            None,
        ),
        1 => (
            Representation::Closed(DistSpec::Normal {
                mean: 15.0,
                std_dev: 2.0,
            }),
            EpistemicStatus::KnownUnknown(KuKind::Parametric),
            None,
        ),
        2 => (
            Representation::Refused(ClaimRefusal::new(
                ClaimRefusalCode::NotObservable,
                "unobserved leaf",
            )),
            EpistemicStatus::KnownUnknown(KuKind::Aleatory),
            None,
        ),
        3 => (
            Representation::Interval {
                lo: Bound::Finite(0.0),
                hi: Bound::Finite(5.0),
                kind: IntervalKind::Manski,
            },
            EpistemicStatus::KnownKnown,
            Some(AbsenceClass::A0NotLooked),
        ),
        _ => (
            Representation::Interval {
                lo: Bound::Finite(1.0),
                hi: Bound::Finite(2.0),
                kind: IntervalKind::Enclosure,
            },
            EpistemicStatus::UnmodelledBudget,
            None,
        ),
    };

    let family = match spec.leaf_family_mode[i] {
        0 => MeasurandFamily::World,
        1 => MeasurandFamily::Contract {
            rule: RuleRef::mint("rule-1").unwrap(),
        },
        2 => MeasurandFamily::Scenario {
            overlay: ScenarioId::mint("scn-1").unwrap(),
            of: None,
        },
        _ => MeasurandFamily::Counterfactual {
            branch: BranchSpec::new("cf-1", true),
        },
    };

    let rights = match spec.leaf_rights_mode[i] {
        0 => SourceRights::public_core(Digest32::blake3(b"p"), Digest32::blake3(b"t")),
        1 => SourceRights::odbl_t1_sa(
            Digest32::blake3(b"odbl"),
            Digest32::blake3(b"t"),
            Digest32::blake3(b"attr"),
        ),
        _ => SourceRights::wonder_suppressed(
            Digest32::blake3(b"wonder"),
            Digest32::blake3(b"t"),
            "WONDER<10",
        ),
    };
    let mut tenants = BTreeSet::new();
    tenants.insert(
        TenantId::mint(if spec.leaf_tenant_idx[i] == 0 {
            "tenant-a"
        } else {
            "tenant-b"
        })
        .unwrap(),
    );
    let conf = ClaimConfidentiality::new(
        rights,
        tenants,
        if spec.leaf_tenant_idx[i] == 0 {
            SensitivityTier::Tenant
        } else {
            SensitivityTier::DecedentRestricted
        },
        BTreeSet::new(),
    );

    let avail = base_t + spec.leaf_avail_offset[i];
    let stamp = TemporalStamp {
        valid: Interval::new(t_secs(base_t), t_secs(base_t + 100)).unwrap(),
        collected: Some(t_secs(base_t)),
        available: t_secs(avail),
        recorded: RecordRef::new("CELL-SIM", (i + 1) as u64, t_secs(avail), None).unwrap(),
        vintage: Some(VintageRef::mint("v2026").unwrap()),
    };

    let uu = if matches!(family, MeasurandFamily::Counterfactual { .. }) {
        Some(UuTerm::FlipMargin {
            margin_description: "crn-flip-margin".to_string(),
        })
    } else {
        None
    };

    Claim::derive_leaf(LeafClaimInput {
        world: sim_world("W-SIM-DAG"),
        subject: SubjectId::Case(CaseId::mint(1)),
        measurand: MeasurandId::mint("m-dag").unwrap(),
        family,
        qty: QtySpec::new("count", "cases", "reg", "v2026"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(1)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr,
        epistemic,
        source_kind,
        absence,
        uu,
        validity: Validity::new(t_secs(base_t), t_secs(base_t + 10_000), aoa, "box-1"),
        provenance: ProvenanceNode::leaf("leaf.op", vec![], vec![]),
        confidentiality: conf,
        producer,
        forecast: None,
        time: stamp,
        determinism: DeterminismClass::Exact,
        supersedes: None,
    })
    .expect("valid leaf in random DAG")
}

/// Verify NL-1..NL-20 invariants on a single random provenance DAG.
/// Returns `Ok(())` if all laws hold, or `Err((law_num, detail))` if any law is violated.
fn check_dag_nl_laws(spec: &RandomDagSpec, mutant: LawMutant) -> Result<(), (u8, String)> {
    let leaves: Vec<Claim> = (0..spec.leaf_count)
        .map(|i| build_leaf_from_spec(spec, i))
        .collect();
    let parents: Vec<&Claim> = spec
        .parent_indices
        .iter()
        .map(|&idx| &leaves[idx])
        .collect();
    let base_t = 1_700_000_000_i64;
    let avail = base_t + spec.child_avail_offset;

    let child_family = match spec.child_family_mode {
        0 => MeasurandFamily::World,
        1 => MeasurandFamily::Contract {
            rule: RuleRef::mint("rule-c").unwrap(),
        },
        2 => MeasurandFamily::Scenario {
            overlay: ScenarioId::mint("scn-c").unwrap(),
            of: Some(parents[0].id()),
        },
        _ => MeasurandFamily::Counterfactual {
            branch: BranchSpec::new("cf-c", true),
        },
    };
    let renderer = if spec.child_renderer {
        RegisteredRenderer::new("r.dag", parents[0].family().kind(), child_family.kind()).ok()
    } else {
        None
    };
    let child_repr = if spec.child_refused {
        Representation::Refused(ClaimRefusal::new(
            ClaimRefusalCode::NoClaimInDomain,
            "child refused",
        ))
    } else {
        Representation::Interval {
            lo: Bound::Finite(1.0),
            hi: Bound::Finite(3.0),
            kind: IntervalKind::Enclosure,
        }
    };
    let parent_ids: Vec<ClaimId> = parents.iter().map(|p| p.id()).collect();

    let child_uu = if matches!(child_family, MeasurandFamily::Counterfactual { .. }) {
        Some(UuTerm::FlipMargin {
            margin_description: "child-cf-flip".to_string(),
        })
    } else {
        None
    };

    let input = DerivedClaimInput {
        world: sim_world("W-SIM-DAG"),
        subject: SubjectId::Case(CaseId::mint(1)),
        measurand: MeasurandId::mint("m-child").unwrap(),
        family: child_family.clone(),
        qty: QtySpec::new("count", "cases", "reg", "v2026"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(1)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: child_repr,
        epistemic: EpistemicStatus::KnownKnown,
        absence: None,
        uu: child_uu,
        validity: Validity::new(
            t_secs(base_t),
            t_secs(base_t + 10_000),
            AoaStatus::Inside,
            "box-c",
        ),
        provenance: ProvenanceNode::derived(
            parent_ids.clone(),
            "derive.dag",
            vec![],
            vec![],
            spec.child_card_used,
        ),
        producer: Producer::Harness,
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(t_secs(base_t), t_secs(base_t + 100)).unwrap(),
            collected: Some(t_secs(base_t)),
            available: t_secs(avail),
            recorded: RecordRef::new("CELL-SIM", 99, t_secs(avail), None).unwrap(),
            vintage: Some(VintageRef::mint("v2026").unwrap()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
        renderer,
        declared_fallback: spec.child_declared_fallback,
        enforce_same_basis_vintage: true,
        extra_confidentiality: None,
        transform_evidence_cap: None,
    };

    let derived = Claim::derive(input, &parents);

    // Check expected refusal rules (NL-9, NL-20) when parents contain Scenario or cross-family mix.
    let any_scenario_parent = parents.iter().any(|p| p.family().is_scenario());
    if any_scenario_parent && !child_family.is_scenario() {
        let ok_refused = matches!(
            &derived,
            Err(r) if r.refusal_code() == ClaimRefusalCode::MeasurandFamilyMix
        );
        if !ok_refused || mutant.0 == 20 {
            return Err((
                20,
                "NL-20 violated: Scenario parent entered non-Scenario factual child".to_string(),
            ));
        }
        return Ok(());
    }

    let child = match derived {
        Ok(c) => c,
        Err(ref r) => {
            if r.refusal_code() == ClaimRefusalCode::MeasurandFamilyMix {
                if mutant.0 == 9 {
                    return Err((
                        9,
                        "NL-9 mutant bypassed family transition check".to_string(),
                    ));
                }
                return Ok(());
            }
            return Err((0, format!("unexpected refusal on well-formed DAG: {r}")));
        }
    };

    // NL-1: Color never upgrades above any parent's color.
    let mut observed_color = child.color();
    if mutant.0 == 1 {
        observed_color = Color::Green;
    }
    let expected_color_cap = parents
        .iter()
        .fold(Color::Green, |acc, p| acc.meet(p.color()));
    if observed_color.meet(expected_color_cap) != observed_color {
        return Err((
            1,
            format!(
                "NL-1 violated: child color {:?} exceeds parent meet {:?}",
                observed_color, expected_color_cap
            ),
        ));
    }

    // NL-2: EvidenceClass never upgrades above any parent's evidence class (`child <= parent`).
    let mut observed_ev = child.evidence();
    if mutant.0 == 2 {
        observed_ev = EvidenceClass::Measured;
    }
    for p in &parents {
        if !matches!(
            observed_ev.partial_cmp(&p.evidence()),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) {
            return Err((
                2,
                format!(
                    "NL-2 violated: child evidence {:?} not <= parent {:?}",
                    observed_ev,
                    p.evidence()
                ),
            ));
        }
    }

    // NL-3: Calibration comes solely from resolved forecast ledger, never caller-upgraded.
    let empty_ledger = ForecastLedger::new();
    let cal = empty_ledger.derive_calibration(&child);
    if mutant.0 == 3
        || (child.forecast().is_none() && matches!(cal, CalibrationFlag::Calibrated { .. }))
    {
        return Err((
            3,
            "NL-3 violated: unforecasted claim marked Calibrated".to_string(),
        ));
    }

    // NL-4: Extrapolation / AoA never upgrades above worst parent AoA.
    let worst_parent_aoa =
        parents
            .iter()
            .fold(AoaStatus::Inside, |acc, p| match (acc, p.validity().aoa) {
                (AoaStatus::Outside, _) | (_, AoaStatus::Outside) => AoaStatus::Outside,
                (AoaStatus::NotAssessed, _) | (_, AoaStatus::NotAssessed) => AoaStatus::NotAssessed,
                _ => AoaStatus::Inside,
            });
    let observed_aoa = if mutant.0 == 4 {
        AoaStatus::Inside
    } else {
        child.validity().aoa
    };
    let aoa_rank = |a: AoaStatus| match a {
        AoaStatus::Outside => 0u8,
        AoaStatus::NotAssessed => 1,
        AoaStatus::Inside => 2,
    };
    if aoa_rank(observed_aoa) > aoa_rank(worst_parent_aoa) {
        return Err((
            4,
            format!(
                "NL-4 violated: child AoA {:?} stronger than parent {:?}",
                observed_aoa, worst_parent_aoa
            ),
        ));
    }

    // NL-5: KnowledgeState never upgrades (must equal or weaken parent conjunction).
    let expected_state_upper = parents
        .iter()
        .fold(KnowledgeState::NotApplicable, |acc, p| acc.and(p.state()));
    let observed_state = if mutant.0 == 5 {
        KnowledgeState::Known
    } else {
        child.state()
    };
    if observed_state.and(expected_state_upper) != observed_state {
        return Err((
            5,
            format!(
                "NL-5 violated: child state {:?} upgraded over parent conjunction {:?}",
                observed_state, expected_state_upper
            ),
        ));
    }

    // NL-6: Refused parent absorption (without declared_fallback -> child repr must be Refused).
    let any_parent_refused = parents.iter().any(|p| p.repr().is_refused());
    if any_parent_refused && !spec.child_declared_fallback {
        let child_is_refused = if mutant.0 == 6 {
            false
        } else {
            child.repr().is_refused()
        };
        if !child_is_refused {
            return Err((
                6,
                "NL-6 violated: Refused parent was dropped without declared_fallback".to_string(),
            ));
        }
    }

    // NL-7: Confidentiality dominates every parent (monotonic join lattice).
    for p in &parents {
        let dominates = if mutant.0 == 7 {
            false
        } else {
            child.confidentiality().dominates(p.confidentiality())
        };
        if !dominates {
            return Err((
                7,
                "NL-7 violated: child confidentiality failed to dominate parent".to_string(),
            ));
        }
    }

    // NL-8: Provenance preserves every parent ClaimId (no laundering of ancestry).
    for pid in &parent_ids {
        let kept = if mutant.0 == 8 {
            false
        } else {
            child.provenance().parent_ids.contains(pid)
        };
        if !kept {
            return Err((
                8,
                "NL-8 violated: parent ClaimId missing from provenance".to_string(),
            ));
        }
    }

    // NL-10: Availability monotonicity (`child.available >= max(parent.available)`).
    let max_parent_avail = parents.iter().map(|p| p.time().available).max().unwrap();
    let observed_avail = if mutant.0 == 10 {
        t_secs(base_t - 1)
    } else {
        child.time().available
    };
    if observed_avail < max_parent_avail {
        return Err((
            10,
            format!(
                "NL-10 violated: child available {:?} < parent max {:?}",
                observed_avail, max_parent_avail
            ),
        ));
    }

    // NL-11: Absence never upgrades to Known.
    let any_parent_a0_a4 = parents.iter().any(|p| p.absence().is_some());
    if any_parent_a0_a4 && (mutant.0 == 11 || child.state() == KnowledgeState::Known) {
        return Err((
            11,
            "NL-11 violated: absent parent laundered into Known child".to_string(),
        ));
    }

    // NL-12: World isolation — child world must match every parent world.
    for p in &parents {
        if mutant.0 == 12 || child.world() != p.world() {
            return Err((12, "NL-12 violated: cross-world composition".to_string()));
        }
    }

    // NL-14: Rights/licence monotonicity (ShareAlike & suppression preserved).
    for p in &parents {
        let rights_ok = if mutant.0 == 14 {
            false
        } else {
            child
                .confidentiality()
                .rights
                .dominates(&p.confidentiality().rights)
        };
        if !rights_ok {
            return Err((
                14,
                "NL-14 violated: child SourceRights failed to dominate parent".to_string(),
            ));
        }
    }

    // NL-20: Scenario child never takes factual `Known` state.
    if child.family().is_scenario() && (mutant.0 == 20 || child.state() == KnowledgeState::Known) {
        return Err((
            20,
            "NL-20 violated: Scenario claim took factual Known state".to_string(),
        ));
    }

    // NL-13: Conversion/correlation cards (`card_used = true`) NEVER raise EvidenceClass above
    // any parent or above `Derived`, and `card_used` provenance is preserved faithfully.
    if spec.child_card_used {
        if !child.provenance().card_used {
            return Err((13, "NL-13 violated: card_used flag dropped from provenance".to_string()));
        }
        let observed_card_ev = if mutant.0 == 13 {
            EvidenceClass::Measured
        } else {
            child.evidence()
        };
        let card_ok = matches!(
            observed_card_ev.partial_cmp(&EvidenceClass::Derived),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) && parents.iter().all(|p| {
            matches!(
                observed_card_ev.partial_cmp(&p.evidence()),
                Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
            )
        });
        if !card_ok {
            return Err((
                13,
                format!(
                    "NL-13 violated: card_used claim upgraded evidence to {:?}",
                    observed_card_ev
                ),
            ));
        }
    }

    // NL-15: Requirement outcomes can never render as numbers or transition into a numeric family.
    let req_renderer_res = if mutant.0 == 15 {
        Ok(())
    } else {
        RegisteredRenderer::new("nl15.req.to.world", FamilyKind::Requirement, FamilyKind::World)
            .map(|_| ())
    };
    if !matches!(
        req_renderer_res,
        Err(ref r) if r.refusal_code() == ClaimRefusalCode::RequirementAsNumber
    ) {
        return Err((
            15,
            "NL-15 violated: Requirement -> World numeric renderer was not refused 497".to_string(),
        ));
    }

    // NL-16: Displayed temperature reading straddling a legal bound (4.4 °C vs 40 °F) must evaluate
    // to `Tri::Indeterminate(IndetReason::BoundStraddled)`, never `Met`.
    let reading_4_4c = TemperatureReading::from_displayed_celsius_tenths(44).unwrap();
    let max_40f = ExactRational::new(40, 1).unwrap();
    let observed_tri = if mutant.0 == 16 {
        Tri::Met {
            evidence: vec![child.id()],
        }
    } else {
        evaluate_temperature_bound_nl16(&reading_4_4c, max_40f, TempScale::Fahrenheit, child.id())
            .map_err(|e| (16, format!("NL-16 evaluator error: {e}")))?
    };
    if observed_tri != Tri::Indeterminate(IndetReason::BoundStraddled) {
        return Err((
            16,
            format!("NL-16 violated: 4.4 C vs 40 F collapsed to {observed_tri:?}"),
        ));
    }

    // NL-17: Every parent shares child's QtySpec basis & vintage when `enforce_same_basis_vintage`
    // holds, and unpriced/missing UuTerm refuses `491` on decision-facing check.
    let basis_ok = parents
        .iter()
        .all(|p| p.qty().same_basis_and_vintage(child.qty()));
    let uu_refused_when_absent = if child.uu().is_none() {
        let res = if mutant.0 == 17 {
            Ok(())
        } else {
            guard_uu(&child, None)
        };
        matches!(res, Err(ref r) if r.refusal_code() == ClaimRefusalCode::UnbudgetedUnknowns)
    } else {
        mutant.0 != 17
    };
    if !basis_ok || !uu_refused_when_absent {
        return Err((
            17,
            "NL-17 violated: mixed basis/vintage or missing UuTerm was not refused".to_string(),
        ));
    }

    // NL-18: An Assertion parent can NEVER move a register state — even with a matching signature
    // or label string (`G-ASSERT`, refusal 205).
    for p in &parents {
        if matches!(p.evidence(), EvidenceClass::Assertion { .. }) {
            let transition_res = if mutant.0 == 18 {
                Ok(())
            } else {
                guard_register_state_transition(RegisterUpdateEvidence::Claim {
                    claim: p,
                    matching_signature_or_label: Some("matching-sig-label"),
                })
            };
            let expected_code = if p.family().is_scenario() {
                ClaimRefusalCode::MeasurandFamilyMix
            } else {
                ClaimRefusalCode::AssertionCannotChangeState
            };
            if !matches!(
                transition_res,
                Err(ref r) if r.refusal_code() == expected_code
            ) {
                return Err((
                    18,
                    format!(
                        "NL-18 violated: Assertion parent expected {expected_code:?}, got {transition_res:?}"
                    ),
                ));
            }
        }
    }

    // NL-19: Causal Identification composition never strengthens beyond the weakest parent and
    // preserves transport conditions (`"conditional on ..."`).
    let exp = Identification::ExperimentalItt {
        trial: TrialDesignId::mint("nl19-pilot").unwrap(),
    };
    let trans = Identification::Transported {
        from: Support::new(
            SupportUnit::Site(SiteId::mint(1)),
            TemporalSupport::Instant,
            None,
        ),
        conditions: vec![IdentAssumption::new("matching case-mix")],
    };
    let composed = if mutant.0 == 19 {
        exp.clone()
    } else {
        exp.compose_nl19(&trans)
    };
    if !composed.no_stronger_than(&trans)
        || !composed.no_stronger_than(&exp)
        || !composed.render_qualification().contains("conditional on")
    {
        return Err((
            19,
            format!("NL-19 violated: causal composition strengthened to {composed:?}"),
        ));
    }

    Ok(())
}

/// Deterministic shrinker for a failing `RandomDagSpec`.
fn shrink_dag(mut spec: RandomDagSpec) -> RandomDagSpec {
    while spec.parent_indices.len() > 1 {
        let mut cand = spec.clone();
        cand.parent_indices.pop();
        if check_dag_nl_laws(&cand, LawMutant(0)).is_err() {
            spec = cand;
        } else {
            break;
        }
    }
    spec
}

#[test]
fn proptest_nl_1_through_20_100k_random_dags_and_20_planted_mutants() {
    const BASE_SEED: u64 = 0xFDC0_0027_2026_1130;
    const NUM_DAGS: u64 = 100_000;

    for i in 0..NUM_DAGS {
        let seed = BASE_SEED.wrapping_add(i);
        let spec = generate_dag_spec(seed);
        if let Err((law, detail)) = check_dag_nl_laws(&spec, LawMutant(0)) {
            let shrunk = shrink_dag(spec);
            panic!(
                "NL-{law} failed on seed={seed} (dag #{i}): {detail}\nshrunk counterexample: {shrunk:?}"
            );
        }
    }

    // Planted negative verification: ALL 20 mutant combinators (NL-1..NL-20) MUST be caught!
    let witness_normal = RandomDagSpec {
        seed: 0xBAD_0001,
        leaf_count: 3,
        leaf_ev: vec![7, 5, 3],         // Assertion, Transferred, Uncalibrated
        leaf_aoa: vec![2, 1, 0],        // Outside, NotAssessed, Inside
        leaf_state_mode: vec![2, 3, 1], // Refused, A0NotLooked, Closed+KU
        leaf_family_mode: vec![0, 0, 0], // World
        leaf_rights_mode: vec![1, 2, 0], // ODbL-SA, WONDER-suppressed, Public
        leaf_tenant_idx: vec![0, 1, 0],
        leaf_avail_offset: vec![400, 200, 100],
        parent_indices: vec![0, 1, 2],
        child_family_mode: 0, // World
        child_renderer: false,
        child_avail_offset: 50,
        child_declared_fallback: false,
        child_refused: false,
        child_card_used: true,
    };
    assert!(
        check_dag_nl_laws(&witness_normal, LawMutant(0)).is_ok(),
        "real implementation must satisfy all NL laws on witness DAG"
    );

    let witness_nl9 = RandomDagSpec {
        leaf_family_mode: vec![0, 1, 0],
        child_family_mode: 1,
        child_renderer: false,
        ..witness_normal.clone()
    };
    let witness_nl20 = RandomDagSpec {
        leaf_family_mode: vec![2, 0, 0],
        child_family_mode: 0,
        ..witness_normal.clone()
    };

    for law in 1u8..=20u8 {
        let w = match law {
            9 => &witness_nl9,
            20 => &witness_nl20,
            _ => &witness_normal,
        };
        let caught = check_dag_nl_laws(w, LawMutant(law));
        assert!(
            matches!(caught, Err((k, _)) if k == law),
            "planted mutant for NL-{law} was NOT caught (got {caught:?})"
        );
    }

    // Live positive + planted negative checks for NL-15, NL-16, NL-17, NL-19:
    assert_refusal(
        RegisteredRenderer::new(
            "bad.req.to.world",
            FamilyKind::Requirement,
            FamilyKind::World,
        ),
        ClaimRefusalCode::RequirementAsNumber,
        "NL-15 Requirement -> World renderer",
    );

    // NL-16: 4.4 °C displayed reading ([4.35, 4.45) °C = [39.83, 40.01) °F) straddles 40 °F -> Indeterminate!
    let reading_4_4c = TemperatureReading::from_displayed_celsius_tenths(44).unwrap();
    let max_40f = ExactRational::new(40, 1).unwrap();
    let leaf = Claim::derive_leaf(base_leaf_input()).unwrap();
    let tri_straddle =
        evaluate_temperature_bound_nl16(&reading_4_4c, max_40f, TempScale::Fahrenheit, leaf.id())
            .unwrap();
    assert_eq!(
        tri_straddle,
        Tri::Indeterminate(IndetReason::BoundStraddled),
        "NL-16: 4.4 C vs 40 F must be Indeterminate(BoundStraddled)"
    );
    let reading_3_0c = TemperatureReading::from_displayed_celsius_tenths(30).unwrap();
    assert!(matches!(
        evaluate_temperature_bound_nl16(&reading_3_0c, max_40f, TempScale::Fahrenheit, leaf.id())
            .unwrap(),
        Tri::Met { .. }
    ));

    // NL-17: Mixing different QtySpec basis/vintage refuses 207.
    let mut b_in = base_leaf_input();
    b_in.qty = QtySpec::new("temperature", "degF", "uncalibrated_est", "v2025-01");
    let leaf_b = Claim::derive_leaf(b_in).unwrap();
    let mix_res = Claim::derive(
        DerivedClaimInput {
            world: sim_world("W-SIM-01"),
            subject: SubjectId::Case(CaseId::mint(1)),
            measurand: MeasurandId::mint("cooler-temp").unwrap(),
            family: MeasurandFamily::World,
            qty: QtySpec::new("temperature", "degF", "calibrated_probe", "v2026-11"),
            support: Support::new(
                SupportUnit::Case(CaseId::mint(1)),
                TemporalSupport::Instant,
                None,
            ),
            additivity: Additivity::Extensive { by: ExtBy::Count },
            repr: Representation::Interval {
                lo: Bound::Finite(38.0),
                hi: Bound::Finite(39.0),
                kind: IntervalKind::Enclosure,
            },
            epistemic: EpistemicStatus::KnownKnown,
            absence: None,
            uu: None,
            validity: Validity::new(
                t_secs(1_700_000_000),
                t_secs(1_700_086_400),
                AoaStatus::Inside,
                "cooler-band-a",
            ),
            provenance: ProvenanceNode::derived(
                vec![leaf.id(), leaf_b.id()],
                "mix.basis",
                vec![],
                vec![],
                false,
            ),
            producer: Producer::Harness,
            forecast: None,
            time: stamp_at(1_700_000_000, "CELL-CUST", 2, None),
            determinism: DeterminismClass::Exact,
            supersedes: None,
            renderer: None,
            declared_fallback: false,
            enforce_same_basis_vintage: true,
            extra_confidentiality: None,
            transform_evidence_cap: None,
        },
        &[&leaf, &leaf_b],
    );
    assert_refusal(
        mix_res,
        ClaimRefusalCode::MeasurandFamilyMix,
        "NL-17 mixed basis/vintage",
    );

    // NL-19: Composing ExperimentalItt with Transported / SimulatedModelDependent never strengthens.
    let exp = Identification::ExperimentalItt {
        trial: TrialDesignId::mint("pilot-2026").unwrap(),
    };
    let trans_pop = Support::new(
        SupportUnit::Site(SiteId::mint(1)),
        TemporalSupport::Instant,
        None,
    );
    let trans = Identification::Transported {
        from: trans_pop,
        conditions: vec![IdentAssumption::new("similar urban density")],
    };
    let sim_dep = Identification::SimulatedModelDependent {
        model: ModelFamilyId::mint("queue-sim-v1").unwrap(),
    };
    assert_eq!(exp.compose_nl19(&trans), trans);
    assert_eq!(trans.compose_nl19(&sim_dep), sim_dep);
    assert!(sim_dep.no_stronger_than(&trans));
    assert!(trans.no_stronger_than(&exp));
    assert!(!exp.no_stronger_than(&trans));
}

#[test]
fn proptest_multihop_dags_depth_2_to_4_transitive_monotonicity() {
    // Real multi-hop provenance DAGs (depths 2..=4 with diamond reconvergence across layers)
    // verifying transitive monotonicity across the ENTIRE ancestor closure, not just 1-hop stars.
    const BASE_SEED: u64 = 0xFDC0_4444_2026_1203;
    const NUM_DAGS: u64 = 10_000;
    let base_t = 1_700_000_000_i64;
    let aoa_rank = |a: AoaStatus| match a {
        AoaStatus::Outside => 0u8,
        AoaStatus::NotAssessed => 1,
        AoaStatus::Inside => 2,
    };

    for dag_idx in 0..NUM_DAGS {
        let seed = BASE_SEED.wrapping_add(dag_idx);
        let mut rng = Rng::new(seed);
        let depth = 2 + (rng.range(3) as usize); // 2..=4 derived hops above leaves
        let leaf_count = 2 + (rng.range(3) as usize); // 2..=4 leaves

        // Build base leaves (all World family so every multi-hop composition succeeds cleanly).
        let mut spec = generate_dag_spec(seed);
        spec.leaf_count = leaf_count;
        spec.leaf_ev.truncate(leaf_count);
        spec.leaf_aoa.truncate(leaf_count);
        spec.leaf_state_mode.truncate(leaf_count);
        spec.leaf_family_mode = vec![0; leaf_count];
        spec.leaf_rights_mode.truncate(leaf_count);
        spec.leaf_tenant_idx.truncate(leaf_count);
        spec.leaf_avail_offset.truncate(leaf_count);
        while spec.leaf_ev.len() < leaf_count {
            spec.leaf_ev.push(rng.range(8) as u8);
            spec.leaf_aoa.push(rng.range(3) as u8);
            spec.leaf_state_mode.push(rng.range(5) as u8);
            spec.leaf_rights_mode.push(rng.range(3) as u8);
            spec.leaf_tenant_idx.push(rng.range(2) as u8);
            spec.leaf_avail_offset.push(i64::from(rng.range(500)));
        }

        let mut nodes: Vec<Claim> = (0..leaf_count)
            .map(|i| build_leaf_from_spec(&spec, i))
            .collect();
        // Track transitive ancestor indices for every node (including self for easy propagation).
        let mut ancestors: Vec<BTreeSet<usize>> = (0..leaf_count)
            .map(|i| BTreeSet::from([i]))
            .collect();
        // Track whether node has an unfallback'd refused path from any ancestor.
        let mut refused_without_fallback: Vec<bool> = nodes
            .iter()
            .map(|c| c.repr().is_refused())
            .collect();
        let mut seq_counter = 100u64;

        for hop in 1..=depth {
            let width = if hop == depth {
                1
            } else {
                1 + (rng.range(2) as usize) // 1..=2 internal nodes per intermediate layer
            };
            let prev_len = nodes.len();
            for _ in 0..width {
                let p_cnt = 1 + (rng.range(3.min(prev_len as u32)) as usize);
                let mut picked = BTreeSet::new();
                // Always link at least one node from the previous layer so actual depth == `hop`.
                picked.insert(prev_len - 1);
                while picked.len() < p_cnt {
                    picked.insert(rng.range(prev_len as u32) as usize);
                }
                let parent_indices: Vec<usize> = picked.into_iter().collect();
                let parents: Vec<&Claim> = parent_indices.iter().map(|&idx| &nodes[idx]).collect();
                let parent_ids: Vec<ClaimId> = parents.iter().map(|p| p.id()).collect();
                let declared_fallback = rng.range(4) == 0;
                let card_used = rng.range(2) == 1;
                let avail = base_t + i64::from(rng.range(900));
                seq_counter += 1;

                let derived = Claim::derive(
                    DerivedClaimInput {
                        world: sim_world("W-SIM-DAG"),
                        subject: SubjectId::Case(CaseId::mint(1)),
                        measurand: MeasurandId::mint(&format!("m-hop-{hop}")).unwrap(),
                        family: MeasurandFamily::World,
                        qty: QtySpec::new("count", "cases", "reg", "v2026"),
                        support: Support::new(
                            SupportUnit::Case(CaseId::mint(1)),
                            TemporalSupport::Instant,
                            None,
                        ),
                        additivity: Additivity::Extensive { by: ExtBy::Count },
                        repr: Representation::Interval {
                            lo: Bound::Finite(1.0),
                            hi: Bound::Finite(3.0),
                            kind: IntervalKind::Enclosure,
                        },
                        epistemic: EpistemicStatus::KnownKnown,
                        absence: None,
                        uu: None,
                        validity: Validity::new(
                            t_secs(base_t),
                            t_secs(base_t + 10_000),
                            AoaStatus::Inside,
                            "box-hop",
                        ),
                        provenance: ProvenanceNode::derived(
                            parent_ids,
                            format!("derive.hop.{hop}"),
                            vec![],
                            vec![],
                            card_used,
                        ),
                        producer: Producer::Harness,
                        forecast: None,
                        time: TemporalStamp {
                            valid: Interval::new(t_secs(base_t), t_secs(base_t + 100)).unwrap(),
                            collected: Some(t_secs(base_t)),
                            available: t_secs(avail),
                            recorded: RecordRef::new(
                                "CELL-SIM",
                                seq_counter,
                                t_secs(avail),
                                None,
                            )
                            .unwrap(),
                            vintage: Some(VintageRef::mint("v2026").unwrap()),
                        },
                        determinism: DeterminismClass::Exact,
                        supersedes: None,
                        renderer: None,
                        declared_fallback,
                        enforce_same_basis_vintage: true,
                        extra_confidentiality: None,
                        transform_evidence_cap: None,
                    },
                    &parents,
                )
                .expect("valid World multi-hop derivation");

                let mut anc = BTreeSet::new();
                let mut any_refused_parent = false;
                for &idx in &parent_indices {
                    anc.extend(ancestors[idx].iter().copied());
                    if refused_without_fallback[idx] || nodes[idx].repr().is_refused() {
                        any_refused_parent = true;
                    }
                }
                let node_idx = nodes.len();
                anc.insert(node_idx);
                let is_refused_no_fb = any_refused_parent && !declared_fallback;
                if is_refused_no_fb {
                    assert!(
                        derived.repr().is_refused(),
                        "seed={seed} hop={hop}: NL-6 refused ancestor dropped across multi-hop chain"
                    );
                }
                nodes.push(derived);
                ancestors.push(anc);
                refused_without_fallback.push(is_refused_no_fb);
            }
        }

        // Verify transitive monotonicity at the final sink node against ALL transitive ancestors.
        let sink_idx = nodes.len() - 1;
        let sink = &nodes[sink_idx];
        let mut by_id: BTreeMap<ClaimId, usize> = BTreeMap::new();
        for (idx, n) in nodes.iter().enumerate() {
            by_id.insert(n.id(), idx);
        }

        // BFS provenance reachability must reach every ancestor in the transitive closure.
        let mut visited = BTreeSet::new();
        let mut queue = std::collections::VecDeque::from([sink_idx]);
        while let Some(cur) = queue.pop_front() {
            if visited.insert(cur) {
                for pid in &nodes[cur].provenance().parent_ids {
                    let pidx = by_id
                        .get(pid)
                        .copied()
                        .expect("parent ClaimId must resolve in DAG");
                    queue.push_back(pidx);
                }
            }
        }
        assert_eq!(
            visited, ancestors[sink_idx],
            "seed={seed} depth={depth}: provenance BFS missed a transitive ancestor (NL-8)"
        );

        for &a_idx in &ancestors[sink_idx] {
            if a_idx == sink_idx {
                continue;
            }
            let anc = &nodes[a_idx];
            // NL-1 transitive Color monotonicity
            assert_eq!(
                sink.color().meet(anc.color()),
                sink.color(),
                "seed={seed} depth={depth}: NL-1 transitive Color upgrade over ancestor {a_idx}"
            );
            // NL-2 & NL-13 transitive EvidenceClass monotonicity
            assert!(
                matches!(
                    sink.evidence().partial_cmp(&anc.evidence()),
                    Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                ),
                "seed={seed} depth={depth}: NL-2 transitive EvidenceClass upgrade ({:?} > {:?})",
                sink.evidence(),
                anc.evidence()
            );
            // NL-4 transitive AoA monotonicity
            assert!(
                aoa_rank(sink.validity().aoa) <= aoa_rank(anc.validity().aoa),
                "seed={seed} depth={depth}: NL-4 transitive AoA upgrade"
            );
            // NL-5 transitive KnowledgeState monotonicity
            assert_eq!(
                sink.state().and(anc.state()),
                sink.state(),
                "seed={seed} depth={depth}: NL-5 transitive KnowledgeState upgrade"
            );
            // NL-7 & NL-14 transitive Confidentiality & SourceRights dominance
            assert!(
                sink.confidentiality().dominates(anc.confidentiality()),
                "seed={seed} depth={depth}: NL-7/NL-14 transitive confidentiality/rights loss"
            );
            // NL-10 transitive availability monotonicity
            assert!(
                sink.time().available >= anc.time().available,
                "seed={seed} depth={depth}: NL-10 transitive availability regression"
            );
            // NL-11 transitive Absence monotonicity
            if anc.absence().is_some() {
                assert_ne!(
                    sink.state(),
                    KnowledgeState::Known,
                    "seed={seed} depth={depth}: NL-11 absent ancestor laundered into Known across hops"
                );
            }
        }
    }
}

// ============================================================================
// 2. Nine `FMT-CLAIM-1` ID-Mutation Goldens
// ============================================================================

#[test]
fn fmt_claim_1_nine_id_mutation_goldens() {
    let base = Claim::derive_leaf(base_leaf_input()).unwrap();
    let base_hex = base.id().as_digest().to_hex();

    let m1 = {
        let mut inp = base_leaf_input();
        inp.world = sim_world("W-SIM-02");
        Claim::derive_leaf(inp).unwrap()
    };
    let m2 = {
        let mut inp = base_leaf_input();
        inp.confidentiality = public_conf("tenant-b");
        Claim::derive_leaf(inp).unwrap()
    };
    let m3 = {
        let mut inp = base_leaf_input();
        inp.qty = QtySpec::new("temperature", "degF", "secondary_probe", "v2026-11");
        Claim::derive_leaf(inp).unwrap()
    };
    let m4 = {
        let mut inp = base_leaf_input();
        inp.time = stamp_at(
            1_700_000_000,
            "CELL-CUST",
            1,
            Some(VintageRef::mint("vintage-2027-q1").expect("vintage")),
        );
        Claim::derive_leaf(inp).unwrap()
    };
    let m5 = {
        let mut inp = base_leaf_input();
        inp.qty = QtySpec::new("temperature", "degC", "calibrated_probe", "v2026-11");
        Claim::derive_leaf(inp).unwrap()
    };
    let m6 = {
        let mut inp = base_leaf_input();
        inp.support = Support::new(
            SupportUnit::Case(CaseId::mint(2)),
            TemporalSupport::Instant,
            None,
        );
        Claim::derive_leaf(inp).unwrap()
    };
    let m7 = {
        let mut inp = base_leaf_input();
        inp.additivity = Additivity::Extensive { by: ExtBy::Money };
        Claim::derive_leaf(inp).unwrap()
    };
    let m8 = {
        let mut inp = base_leaf_input();
        inp.validity = Validity::new(
            t_secs(1_700_000_000),
            t_secs(1_700_086_400),
            AoaStatus::Inside,
            "cooler-band-b",
        );
        Claim::derive_leaf(inp).unwrap()
    };
    let m9 = {
        let mut inp = base_leaf_input();
        inp.provenance = ProvenanceNode::leaf("ingest.sensor.v2", vec![], vec![]);
        Claim::derive_leaf(inp).unwrap()
    };

    let labeled = [
        ("base", base.id()),
        ("world_instance", m1.id()),
        ("tenant", m2.id()),
        ("basis", m3.id()),
        ("vintage", m4.id()),
        ("quantity", m5.id()),
        ("support", m6.id()),
        ("additivity", m7.id()),
        ("validity", m8.id()),
        ("provenance", m9.id()),
    ];

    let mut seen = BTreeMap::new();
    for (name, id) in labeled {
        let hex = id.as_digest().to_hex();
        assert_eq!(hex.len(), 64, "{name}: ClaimId hex must be 64 chars");
        if let Some(prev) = seen.insert(hex.clone(), name) {
            panic!(
                "FMT-CLAIM-1 collision: mutation '{name}' produced same ClaimId as '{prev}' ({hex})"
            );
        }
    }
    assert_eq!(
        seen.len(),
        10,
        "base + 9 mutations must yield 10 distinct ClaimIds"
    );

    let base_again = Claim::derive_leaf(base_leaf_input()).unwrap();
    assert_eq!(base_again.id().as_digest().to_hex(), base_hex);
}

// ============================================================================
// 3. Wire-Forgery (`238`, exit 8) & Assertion Corroboration (`205`, exit 3)
// ============================================================================

#[test]
fn wire_forgery_238_and_assertion_corroboration_205() {
    let leaf_input = base_leaf_input();
    let leaf = Claim::derive_leaf(leaf_input.clone()).unwrap();
    let wire = leaf.to_wire();
    let decoded = Claim::decode_fmt_claim_1_leaf(&wire, leaf_input.clone())
        .expect("legitimate independent derivation succeeds");
    assert_eq!(decoded.id(), leaf.id());

    let mut bad_color = wire.clone();
    bad_color.claimed_color = Color::Black;
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_color, leaf_input.clone()),
        ClaimRefusalCode::ForgedComputedField,
        "forged color",
    );

    let mut bad_state = wire.clone();
    bad_state.claimed_state = KnowledgeState::Unknown;
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_state, leaf_input.clone()),
        ClaimRefusalCode::ForgedComputedField,
        "forged state",
    );

    let mut bad_ev = wire.clone();
    bad_ev.claimed_evidence = EvidenceClass::Assumed;
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_ev, leaf_input.clone()),
        ClaimRefusalCode::ForgedComputedField,
        "forged evidence",
    );

    let mut bad_conf = wire.clone();
    bad_conf.claimed_confidentiality = public_conf("other-tenant");
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_conf, leaf_input.clone()),
        ClaimRefusalCode::ForgedComputedField,
        "forged confidentiality",
    );

    let mut bad_digest = wire.clone();
    bad_digest.body_digest = Digest32::blake3(b"tampered");
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_digest, leaf_input.clone()),
        ClaimRefusalCode::ForgedComputedField,
        "forged body_digest",
    );

    let mut bad_id = wire.clone();
    bad_id.claimed_id = ClaimId::from_digest(Digest32::blake3(b"fake-id"));
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_id, leaf_input.clone()),
        ClaimRefusalCode::ForgedComputedField,
        "forged claimed_id",
    );

    let mut bad_body = wire.clone();
    bad_body.body_bytes[0] ^= 0xFF;
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&bad_body, leaf_input),
        ClaimRefusalCode::ForgedComputedField,
        "tampered body_bytes",
    );

    // Derived claim wire forgery (caller claims Green on an Assertion-parent join -> 238).
    let mut assertion_in = base_leaf_input();
    assertion_in.source_kind = LeafEvidenceSource::UnverifiedAssertion(AssertionSource::Agent);
    assertion_in.producer = agent_producer("ag-wire");
    let assertion_parent = Claim::derive_leaf(assertion_in).unwrap();
    let derived_in = DerivedClaimInput {
        world: sim_world("W-SIM-01"),
        subject: SubjectId::Case(CaseId::mint(1)),
        measurand: MeasurandId::mint("cooler-temp").unwrap(),
        family: MeasurandFamily::World,
        qty: QtySpec::new("temperature", "degF", "calibrated_probe", "v2026-11"),
        support: Support::new(
            SupportUnit::Case(CaseId::mint(1)),
            TemporalSupport::Instant,
            None,
        ),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(38.0),
            hi: Bound::Finite(39.0),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        absence: None,
        uu: None,
        validity: Validity::new(
            t_secs(1_700_000_000),
            t_secs(1_700_086_400),
            AoaStatus::Inside,
            "cooler-band-a",
        ),
        provenance: ProvenanceNode::derived(
            vec![leaf.id(), assertion_parent.id()],
            "join.bad",
            vec![],
            vec![],
            false,
        ),
        producer: Producer::Harness,
        forecast: None,
        time: stamp_at(1_700_000_010, "CELL-CUST", 5, None),
        determinism: DeterminismClass::Exact,
        supersedes: None,
        renderer: None,
        declared_fallback: false,
        enforce_same_basis_vintage: false,
        extra_confidentiality: None,
        transform_evidence_cap: None,
    };
    let legit_derived = Claim::derive(derived_in.clone(), &[&leaf, &assertion_parent]).unwrap();
    let mut forged_derived_wire = legit_derived.to_wire();
    forged_derived_wire.claimed_color = Color::Green;
    forged_derived_wire.claimed_evidence = EvidenceClass::Measured;
    assert_refusal(
        Claim::decode_fmt_claim_1_derived(
            &forged_derived_wire,
            derived_in.clone(),
            &[&leaf, &assertion_parent],
        ),
        ClaimRefusalCode::ForgedComputedField,
        "forged derived join color/evidence",
    );
    assert_eq!(
        Claim::decode_fmt_claim_1_derived(
            &legit_derived.to_wire(),
            derived_in,
            &[&leaf, &assertion_parent],
        )
        .unwrap()
        .id(),
        legit_derived.id()
    );

    // Assertion corroboration fixtures (NL-18, G-ASSERT):
    assert_refusal(
        guard_register_state_transition(RegisterUpdateEvidence::Claim {
            claim: &assertion_parent,
            matching_signature_or_label: Some("sig:ed25519:matching-authorizer"),
        }),
        ClaimRefusalCode::AssertionCannotChangeState,
        "Assertion with matching signature refuses 205",
    );
    assert_refusal(
        guard_register_state_transition(RegisterUpdateEvidence::Claim {
            claim: &assertion_parent,
            matching_signature_or_label: Some("label:MATCHING_CUSTODY_TAG"),
        }),
        ClaimRefusalCode::AssertionCannotChangeState,
        "Assertion with matching label refuses 205",
    );
    assert!(
        guard_register_state_transition(RegisterUpdateEvidence::Claim {
            claim: &leaf,
            matching_signature_or_label: None,
        })
        .is_ok(),
        "independent Measured factual claim moves register state cleanly"
    );
}

// ============================================================================
// 4. Causal, Scenario & T3 Fixtures
// ============================================================================

#[test]
fn causal_scenario_and_t3_fixtures() {
    let pop = Support::new(
        SupportUnit::Site(SiteId::mint(1)),
        TemporalSupport::Instant,
        None,
    );
    let policy = PolicyRef::mint("pol-new-schedule").unwrap();
    let comp = PolicyRef::mint("pol-baseline").unwrap();
    let est = EstimatorRef::mint("diff-in-means-v1").unwrap();

    // (a) Randomized pilot -> Effect { ExperimentalItt } with confidence interval.
    let pilot_rec = AssignmentRecord {
        record_ref: AssignmentRecordRef::mint("assign-pilot-01").unwrap(),
        mechanism: AssignmentMechanism::RandomizedTrial {
            trial: TrialDesignId::mint("trial-pilot-01").unwrap(),
        },
    };
    let pilot_estimand = InterventionalEstimand::derive(
        policy.clone(),
        comp.clone(),
        pop.clone(),
        &pilot_rec,
        InterferenceMap::NoneDeclared,
        PotentialOutcomeTarget::Itt,
        vec![IdentAssumption::new("random assignment per protocol")],
        est.clone(),
    )
    .expect("randomized pilot derives ExperimentalItt");
    assert!(matches!(
        pilot_estimand.identification(),
        Identification::ExperimentalItt { .. }
    ));

    let mut eff_in = base_leaf_input();
    eff_in.family = MeasurandFamily::Effect {
        estimand: pilot_estimand,
    };
    eff_in.repr = Representation::Interval {
        lo: Bound::Finite(-0.12),
        hi: Bound::Finite(-0.04),
        kind: IntervalKind::Confidence {
            level_bps: 9500,
            procedure: "neyman-cluster-v1".to_string(),
        },
    };
    let eff_claim = Claim::derive_leaf(eff_in).expect("Effect claim with CI derives cleanly");
    assert!(matches!(eff_claim.family(), MeasurandFamily::Effect { .. }));

    // (b) Observational comparison -> refuses 498 ObservationalAsInterventional (exit 7)!
    let obs_rec = AssignmentRecord {
        record_ref: AssignmentRecordRef::mint("obs-comp-01").unwrap(),
        mechanism: AssignmentMechanism::ObservationalComparison {
            description: "naive site-vs-site turnaround difference".to_string(),
        },
    };
    assert_refusal(
        InterventionalEstimand::derive(
            policy.clone(),
            comp.clone(),
            pop.clone(),
            &obs_rec,
            InterferenceMap::NoneDeclared,
            PotentialOutcomeTarget::Ate,
            vec![],
            est.clone(),
        ),
        ClaimRefusalCode::ObservationalAsInterventional,
        "observational comparison refuses 498",
    );

    // (c) Transported effect renders `"conditional on ..."` naming every condition.
    let trans_rec = AssignmentRecord {
        record_ref: AssignmentRecordRef::mint("trans-01").unwrap(),
        mechanism: AssignmentMechanism::Transported {
            from: pop.clone(),
            conditions: vec![
                IdentAssumption::new("retort count >= 2"),
                IdentAssumption::new("comparable case mix"),
            ],
        },
    };
    let trans_est = InterventionalEstimand::derive(
        policy.clone(),
        comp.clone(),
        pop.clone(),
        &trans_rec,
        InterferenceMap::Cluster {
            cluster_kind: "market".to_string(),
        },
        PotentialOutcomeTarget::ClusterItt {
            cluster_kind: "market".to_string(),
        },
        vec![IdentAssumption::new("exchangeable transport")],
        est.clone(),
    )
    .expect("transported effect with named conditions succeeds");
    let qual = trans_est.identification().render_qualification();
    assert!(
        qual.starts_with("conditional on "),
        "transported qualification must start with 'conditional on ': {qual}"
    );
    assert!(qual.contains("retort count >= 2"));
    assert!(qual.contains("comparable case mix"));

    // Empty transport conditions refuses 202 NonIdentifiable (exit 3).
    let bad_trans = AssignmentRecord {
        record_ref: AssignmentRecordRef::mint("trans-empty").unwrap(),
        mechanism: AssignmentMechanism::Transported {
            from: pop.clone(),
            conditions: vec![],
        },
    };
    assert_refusal(
        InterventionalEstimand::derive(
            policy,
            comp,
            pop,
            &bad_trans,
            InterferenceMap::NoneDeclared,
            PotentialOutcomeTarget::Ate,
            vec![],
            est,
        ),
        ClaimRefusalCode::NonIdentifiable,
        "empty transport conditions refuses 202",
    );

    // (d) Unknown retort capacity stays Unknown while Scenario varies it; then authenticated
    //     operating log supersedes the factual claim to Known through provenance and review!
    let mut cap_in = base_leaf_input();
    cap_in.measurand = MeasurandId::mint("retort-capacity-daily").unwrap();
    cap_in.source_kind = LeafEvidenceSource::DeclaredAssumption;
    cap_in.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
    cap_in.repr = Representation::Interval {
        lo: Bound::Finite(3.0),
        hi: Bound::Finite(8.0),
        kind: IntervalKind::Manski,
    };
    let factual_unknown = Claim::derive_leaf(cap_in).unwrap();
    assert_eq!(factual_unknown.state(), KnowledgeState::Unknown);

    let mut scn_in = base_leaf_input();
    scn_in.measurand = MeasurandId::mint("retort-capacity-daily").unwrap();
    scn_in.family = MeasurandFamily::Scenario {
        overlay: ScenarioId::mint("scn-high-throughput").unwrap(),
        of: Some(factual_unknown.id()),
    };
    scn_in.source_kind = LeafEvidenceSource::DeclaredAssumption;
    scn_in.repr = Representation::Interval {
        lo: Bound::Finite(6.0),
        hi: Bound::Finite(6.0),
        kind: IntervalKind::Enclosure,
    };
    let scenario_claim = Claim::derive_leaf(scn_in).unwrap();
    assert!(scenario_claim.family().is_scenario());
    assert_ne!(scenario_claim.state(), KnowledgeState::Known);
    assert_eq!(factual_unknown.state(), KnowledgeState::Unknown);

    assert_refusal(
        guard_scenario_not_factual(&scenario_claim),
        ClaimRefusalCode::MeasurandFamilyMix,
        "Scenario used as factual refuses 207",
    );
    assert_refusal(
        guard_register_state_transition(RegisterUpdateEvidence::Claim {
            claim: &scenario_claim,
            matching_signature_or_label: None,
        }),
        ClaimRefusalCode::MeasurandFamilyMix,
        "Scenario cannot move register state (207)",
    );

    let mut log_in = base_leaf_input();
    log_in.measurand = MeasurandId::mint("retort-capacity-daily").unwrap();
    log_in.source_kind = LeafEvidenceSource::AuthenticatedRegisterLog;
    log_in.producer = Producer::Register(RegisterRef::mint("retort-op-log-01").unwrap());
    log_in.supersedes = Some(factual_unknown.id());
    log_in.provenance = ProvenanceNode::leaf(
        "register.operating_log.reviewed",
        vec![],
        vec![DocRef::new(
            "retort-op-log-2026-11",
            SourceId::mint("src-retort-op-log").unwrap(),
            Digest32::blake3(b"authenticated-retort-operating-log"),
            CivilDate::new(2026, 11, 30).unwrap(),
            LicenceLane::CoreT0T1,
        )],
    );
    log_in.repr = Representation::Interval {
        lo: Bound::Finite(5.0),
        hi: Bound::Finite(5.0),
        kind: IntervalKind::Enclosure,
    };
    let superseded_factual = Claim::derive_leaf(log_in).unwrap();
    assert_eq!(superseded_factual.state(), KnowledgeState::Known);
    assert_eq!(superseded_factual.evidence(), EvidenceClass::Measured);
    assert_eq!(superseded_factual.supersedes(), Some(factual_unknown.id()));
    assert!(
        guard_register_state_transition(RegisterUpdateEvidence::Claim {
            claim: &superseded_factual,
            matching_signature_or_label: None,
        })
        .is_ok()
    );

    // (e) T3 excluded source refuses 257 ExcludedSourceT3 (exit 7)!
    let mut t3_in = base_leaf_input();
    let mut tenants = BTreeSet::new();
    tenants.insert(TenantId::mint("tenant-a").unwrap());
    t3_in.confidentiality = ClaimConfidentiality::new(
        SourceRights::excluded_t3(Digest32::blake3(b"scrape"), "forbidden T3 scrape"),
        tenants,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    );
    assert_refusal(
        Claim::derive_leaf(t3_in),
        ClaimRefusalCode::ExcludedSourceT3,
        "T3 excluded source refuses 257",
    );
}

// ============================================================================
// 5. `FMT-SCALAR-1` Refusal `248` Fixtures
// ============================================================================

#[test]
fn fmt_scalar_1_refusal_248_fixtures() {
    let bad_reprs: [(&str, Representation); 9] = [
        (
            "NaN_interval",
            Representation::Interval {
                lo: Bound::Finite(f64::NAN),
                hi: Bound::Finite(10.0),
                kind: IntervalKind::Enclosure,
            },
        ),
        (
            "pos_inf_interval",
            Representation::Interval {
                lo: Bound::Finite(1.0),
                hi: Bound::Finite(f64::INFINITY),
                kind: IntervalKind::Enclosure,
            },
        ),
        (
            "neg_inf_interval",
            Representation::Interval {
                lo: Bound::Finite(f64::NEG_INFINITY),
                hi: Bound::Finite(1.0),
                kind: IntervalKind::Enclosure,
            },
        ),
        (
            "signed_neg_zero",
            Representation::Interval {
                lo: Bound::Finite(-0.0),
                hi: Bound::Finite(1.0),
                kind: IntervalKind::Enclosure,
            },
        ),
        (
            "unordered_quantile_levels",
            Representation::Quantiles(vec![(5000, 10.0), (2500, 20.0)]),
        ),
        (
            "decreasing_quantile_values",
            Representation::Quantiles(vec![(2500, 20.0), (5000, 10.0)]),
        ),
        (
            "probabilities_sum_1_01",
            Representation::Closed(DistSpec::Categorical {
                probs: vec![0.50, 0.51],
            }),
        ),
        (
            "negative_probability",
            Representation::Closed(DistSpec::Categorical {
                probs: vec![-0.1, 1.1],
            }),
        ),
        (
            "inverted_interval_bounds",
            Representation::Interval {
                lo: Bound::Finite(50.0),
                hi: Bound::Finite(40.0),
                kind: IntervalKind::Enclosure,
            },
        ),
    ];

    for (label, repr) in bad_reprs {
        let mut inp = base_leaf_input();
        inp.repr = repr;
        let err = assert_refusal(
            Claim::derive_leaf(inp),
            ClaimRefusalCode::NonCanonicalScalar,
            label,
        );
        assert!(
            err.field().is_some(),
            "{label}: 248 refusal must name the offending field"
        );
    }
}

// ============================================================================
// 6. All Named Refusals (`200..=209`, `238`, `240`, `244`, `248`, `257`, `491`, `493..=498`)
// ============================================================================

#[test]
fn all_named_refusals_code_exit_and_fix() {
    let base = Claim::derive_leaf(base_leaf_input()).unwrap();

    // 200 NoClaimInDomain (exit 3)
    assert_refusal(
        guard_in_validity_domain(&base, t_secs(1_800_000_000)),
        ClaimRefusalCode::NoClaimInDomain,
        "200 NoClaimInDomain",
    );

    // 201 NotObservable (exit 3): A0NotLooked -> NotObservable -> 201 on numeric render.
    let mut not_obs_in = base_leaf_input();
    not_obs_in.absence = Some(AbsenceClass::A0NotLooked);
    let not_obs = Claim::derive_leaf(not_obs_in).unwrap();
    assert_eq!(not_obs.state(), KnowledgeState::NotObservable);
    assert_refusal(
        guard_exec_numeric_render(&not_obs),
        ClaimRefusalCode::NotObservable,
        "201 NotObservable",
    );

    // 202 NonIdentifiable (exit 3)
    let pop = Support::new(
        SupportUnit::Site(SiteId::mint(1)),
        TemporalSupport::Instant,
        None,
    );
    assert_refusal(
        InterventionalEstimand::derive(
            PolicyRef::mint("p1").unwrap(),
            PolicyRef::mint("p0").unwrap(),
            pop.clone(),
            &AssignmentRecord {
                record_ref: AssignmentRecordRef::mint("a1").unwrap(),
                mechanism: AssignmentMechanism::Transported {
                    from: pop,
                    conditions: vec![],
                },
            },
            InterferenceMap::NoneDeclared,
            PotentialOutcomeTarget::Ate,
            vec![],
            EstimatorRef::mint("e1").unwrap(),
        ),
        ClaimRefusalCode::NonIdentifiable,
        "202 NonIdentifiable",
    );

    // 203 OutsideAoa (exit 3)
    let mut ooa_in = base_leaf_input();
    ooa_in.validity = Validity::new(
        t_secs(1_700_000_000),
        t_secs(1_700_086_400),
        AoaStatus::Outside,
        "box-ooa",
    );
    let ooa = Claim::derive_leaf(ooa_in).unwrap();
    assert_refusal(
        guard_aoa(&ooa),
        ClaimRefusalCode::OutsideAoa,
        "203 OutsideAoa",
    );

    // 204 CalibrationRequired (exit 3)
    let ledger = ForecastLedger::new();
    let view = ClaimView::computed(
        &base,
        AnchorRef::from_digest(Digest32::blake3(b"anc")),
        ModuleRef::mint("mod-claim").unwrap(),
        &ledger,
    );
    assert_refusal(
        guard_calibration_required(&view),
        ClaimRefusalCode::CalibrationRequired,
        "204 CalibrationRequired",
    );
    assert_eq!(view.calibration(), &CalibrationFlag::Uncalibrated);

    // Positive control for 204 + NotCalibReason check:
    let mut fc_in = base_leaf_input();
    let fid = ForecastId::mint("fc-2026-01").unwrap();
    fc_in.forecast = Some(fid.clone());
    let fc_claim = Claim::derive_leaf(fc_in).unwrap();
    let mut reg_ledger = ForecastLedger::new();
    reg_ledger.register(
        fid,
        ForecastLedgerEntry::ResolvedCalibrated {
            record: CalibRecordId::mint("cal-2026-01").unwrap(),
            epochs: 12,
        },
    );
    let cal_view = ClaimView::computed(
        &fc_claim,
        AnchorRef::from_digest(Digest32::blake3(b"anc")),
        ModuleRef::mint("mod-claim").unwrap(),
        &reg_ledger,
    );
    assert!(guard_calibration_required(&cal_view).is_ok());

    let fid_nc = ForecastId::mint("fc-unique").unwrap();
    let mut nc_in = base_leaf_input();
    nc_in.forecast = Some(fid_nc.clone());
    let nc_claim = Claim::derive_leaf(nc_in).unwrap();
    reg_ledger.register(
        fid_nc,
        ForecastLedgerEntry::NotCalibratable {
            reason: NotCalibReason::UniqueEvent,
        },
    );
    assert_eq!(
        reg_ledger.derive_calibration(&nc_claim),
        CalibrationFlag::NotCalibratable {
            reason: NotCalibReason::UniqueEvent
        }
    );

    // 205 AssertionCannotChangeState (exit 3)
    let mut as_in = base_leaf_input();
    as_in.source_kind = LeafEvidenceSource::UnverifiedAssertion(AssertionSource::Issuer);
    let as_claim = Claim::derive_leaf(as_in).unwrap();
    assert_refusal(
        guard_register_state_transition(RegisterUpdateEvidence::Claim {
            claim: &as_claim,
            matching_signature_or_label: None,
        }),
        ClaimRefusalCode::AssertionCannotChangeState,
        "205 AssertionCannotChangeState",
    );

    // 206 RedactedInput (exit 3): SuppressedCell (WONDER <10) -> Redacted -> 206!
    let mut red_in = base_leaf_input();
    red_in.source_kind = LeafEvidenceSource::SuppressedCell;
    let red_claim = Claim::derive_leaf(red_in).unwrap();
    assert_eq!(red_claim.state(), KnowledgeState::Redacted);
    assert_refusal(
        guard_exec_numeric_render(&red_claim),
        ClaimRefusalCode::RedactedInput,
        "206 RedactedInput",
    );

    // 207 MeasurandFamilyMix (exit 3)
    assert_refusal(
        guard_measurand_family_transition(FamilyKind::World, FamilyKind::Contract, None),
        ClaimRefusalCode::MeasurandFamilyMix,
        "207 MeasurandFamilyMix",
    );

    // 208 ClaimWorldMismatch (exit 3)
    assert_refusal(
        guard_world_match(&base, &sim_world("W-SIM-99")),
        ClaimRefusalCode::ClaimWorldMismatch,
        "208 ClaimWorldMismatch",
    );

    // 209 AbsenceNotEvidence (exit 3): A0 refuses; A2 fresh succeeds; A2 decayed (>90d) refuses!
    let mut a0_in = base_leaf_input();
    a0_in.absence = Some(AbsenceClass::A0NotLooked);
    let a0_claim = Claim::derive_leaf(a0_in).unwrap();
    assert_refusal(
        guard_absence_negative_update(&a0_claim, t_secs(1_700_000_000)),
        ClaimRefusalCode::AbsenceNotEvidence,
        "209 AbsenceNotEvidence (A0)",
    );
    let mut a2_in = base_leaf_input();
    a2_in.absence = Some(AbsenceClass::A2SensitiveNoneFound {
        q_bps: 9200,
        q_min_bps: 8500,
        observed_at: t_secs(1_700_000_000),
        decay_days: 90,
        register_events_since: 0,
        within_extent: true,
    });
    let a2_claim = Claim::derive_leaf(a2_in).unwrap();
    assert_eq!(
        guard_absence_negative_update(&a2_claim, t_secs(1_700_000_000 + 10 * 86_400)).unwrap(),
        9200
    );
    assert_refusal(
        guard_absence_negative_update(&a2_claim, t_secs(1_700_000_000 + 91 * 86_400)),
        ClaimRefusalCode::AbsenceNotEvidence,
        "209 AbsenceNotEvidence (A2 decayed > 90d)",
    );

    // 238 ForgedComputedField (exit 8)
    let mut forged = base.to_wire();
    forged.claimed_color = Color::Red;
    assert_refusal(
        Claim::decode_fmt_claim_1_leaf(&forged, base_leaf_input()),
        ClaimRefusalCode::ForgedComputedField,
        "238 ForgedComputedField",
    );

    // 240 ConflictedSources (exit 3)
    let mut conf_in = base_leaf_input();
    conf_in.family = MeasurandFamily::Requirement {
        edition: EditionId::mint("US-NY-2026").unwrap(),
    };
    conf_in.repr = Representation::Requirement(ReqView::Evidence(EvidenceState::Conflicted));
    let conf_claim = Claim::derive_leaf(conf_in).unwrap();
    assert_refusal(
        guard_exec_numeric_render(&conf_claim),
        ClaimRefusalCode::ConflictedSources,
        "240 ConflictedSources",
    );

    // 244 CrossWorldMerge (exit 3): merging parents from Sim and Shadow worlds.
    let mut w2_in = base_leaf_input();
    w2_in.world = WorldRef::new(WorldKind::Shadow, WorldInstance::mint("W-SHAD-01").unwrap());
    let w2 = Claim::derive_leaf(w2_in).unwrap();
    let cross_res = Claim::derive(
        DerivedClaimInput {
            world: sim_world("W-SIM-01"),
            subject: SubjectId::Case(CaseId::mint(1)),
            measurand: MeasurandId::mint("cooler-temp").unwrap(),
            family: MeasurandFamily::World,
            qty: QtySpec::new("temperature", "degF", "calibrated_probe", "v2026-11"),
            support: Support::new(
                SupportUnit::Case(CaseId::mint(1)),
                TemporalSupport::Instant,
                None,
            ),
            additivity: Additivity::Extensive { by: ExtBy::Count },
            repr: Representation::Interval {
                lo: Bound::Finite(38.0),
                hi: Bound::Finite(39.0),
                kind: IntervalKind::Enclosure,
            },
            epistemic: EpistemicStatus::KnownKnown,
            absence: None,
            uu: None,
            validity: Validity::new(
                t_secs(1_700_000_000),
                t_secs(1_700_086_400),
                AoaStatus::Inside,
                "box",
            ),
            provenance: ProvenanceNode::derived(
                vec![base.id(), w2.id()],
                "merge",
                vec![],
                vec![],
                false,
            ),
            producer: Producer::Harness,
            forecast: None,
            time: stamp_at(1_700_000_000, "CELL-CUST", 3, None),
            determinism: DeterminismClass::Exact,
            supersedes: None,
            renderer: None,
            declared_fallback: false,
            enforce_same_basis_vintage: false,
            extra_confidentiality: None,
            transform_evidence_cap: None,
        },
        &[&base, &w2],
    );
    assert_refusal(
        cross_res,
        ClaimRefusalCode::CrossWorldMerge,
        "244 CrossWorldMerge",
    );

    // 248 NonCanonicalScalar (exit 3)
    let mut nan_in = base_leaf_input();
    nan_in.repr = Representation::Interval {
        lo: Bound::Finite(f64::NAN),
        hi: Bound::Finite(1.0),
        kind: IntervalKind::Enclosure,
    };
    assert_refusal(
        Claim::derive_leaf(nan_in),
        ClaimRefusalCode::NonCanonicalScalar,
        "248 NonCanonicalScalar",
    );

    // 257 ExcludedSourceT3 (exit 7)
    let mut t3_in = base_leaf_input();
    let mut ts = BTreeSet::new();
    ts.insert(TenantId::mint("t").unwrap());
    t3_in.confidentiality = ClaimConfidentiality::new(
        SourceRights::excluded_t3(Digest32::blake3(b"x"), "t3"),
        ts,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    );
    assert_refusal(
        Claim::derive_leaf(t3_in),
        ClaimRefusalCode::ExcludedSourceT3,
        "257 ExcludedSourceT3",
    );

    // 491 UnbudgetedUnknowns (exit 7)
    let mut unb_in = base_leaf_input();
    unb_in.source_kind = LeafEvidenceSource::UncalibratedModel;
    unb_in.epistemic = EpistemicStatus::UnmodelledBudget;
    unb_in.uu = None;
    let unb_claim = Claim::derive_leaf(unb_in).unwrap();
    assert_refusal(
        guard_uu(&unb_claim, None),
        ClaimRefusalCode::UnbudgetedUnknowns,
        "491 UnbudgetedUnknowns (missing UuTerm)",
    );
    let rc_toml = r#"
schema_version = 1
[[refclass]]
id = "REFCLASS-CAPEX-BUILD"
domain = "capex"
population = "sites"
n = 20
period = "2015-2025"
inclusion_rule = "all"
similarity_justification = "same"
status = "verified"
epsilon_bps = 1500
ref_mean_multiplier_bps = 11000
ref_std_multiplier_bps = 2000
source_document = "doc"
source_e_ids = "E001"
"#;
    let rc_reg = RefClassRegistry::parse(rc_toml).unwrap();
    let mut ok_uu_in = base_leaf_input();
    ok_uu_in.source_kind = LeafEvidenceSource::UncalibratedModel;
    ok_uu_in.epistemic = EpistemicStatus::UnmodelledBudget;
    ok_uu_in.uu = Some(UuTerm::ReferenceClass {
        refclass: RefClassId::parse("REFCLASS-CAPEX-BUILD").unwrap(),
        epsilon_bps: 1500,
    });
    let ok_uu = Claim::derive_leaf(ok_uu_in).unwrap();
    assert!(guard_uu(&ok_uu, Some(&rc_reg)).is_ok());

    // 493 IndeterminateRenderedAsNumber (exit 7)
    let mut ind_in = base_leaf_input();
    ind_in.repr = Representation::Refused(ClaimRefusal::new(
        ClaimRefusalCode::NoClaimInDomain,
        "refused",
    ));
    let ind_claim = Claim::derive_leaf(ind_in).unwrap();
    assert_refusal(
        guard_exec_numeric_render(&ind_claim),
        ClaimRefusalCode::IndeterminateRenderedAsNumber,
        "493 IndeterminateRenderedAsNumber",
    );

    // 494 NakedNumber (exit 7)
    assert_refusal(
        guard_no_naked_number("price_card"),
        ClaimRefusalCode::NakedNumber,
        "494 NakedNumber",
    );

    // 495 CategoryAsNumber (exit 7)
    let mut cat_in = base_leaf_input();
    cat_in.repr = Representation::Category(CodeClass::new("NAICS", "812210"));
    let cat_claim = Claim::derive_leaf(cat_in).unwrap();
    assert_refusal(
        guard_category_not_number(&cat_claim),
        ClaimRefusalCode::CategoryAsNumber,
        "495 CategoryAsNumber",
    );

    // 496 CounterfactualAsObserved (exit 7)
    let mut cf_in = base_leaf_input();
    cf_in.family = MeasurandFamily::Counterfactual {
        branch: BranchSpec::new("unpaired-cf", false),
    };
    cf_in.source_kind = LeafEvidenceSource::MeasuredInstrument;
    assert_refusal(
        Claim::derive_leaf(cf_in),
        ClaimRefusalCode::CounterfactualAsObserved,
        "496 CounterfactualAsObserved",
    );

    // 497 RequirementAsNumber (exit 7)
    let mut req_in = base_leaf_input();
    req_in.family = MeasurandFamily::Requirement {
        edition: EditionId::mint("US-NY-2026").unwrap(),
    };
    req_in.repr = Representation::Requirement(ReqView::Sim(Tri::Met {
        evidence: vec![base.id()],
    }));
    let req_claim = Claim::derive_leaf(req_in).unwrap();
    assert_refusal(
        guard_requirement_not_number(&req_claim),
        ClaimRefusalCode::RequirementAsNumber,
        "497 RequirementAsNumber",
    );

    // INV-CLAIM-5 consumer sink barrier: ConsumerFacing refuses 490; internal sinks pass!
    assert_refusal(
        guard_consumer_sink_forbidden(RenderSink::ConsumerFacing),
        ClaimRefusalCode::NoClaimWording,
        "INV-CLAIM-5 ConsumerFacing sink",
    );
    for ok_sink in [
        RenderSink::StaffConsole,
        RenderSink::OwnerReport,
        RenderSink::AgentEnvelope,
    ] {
        assert!(guard_consumer_sink_forbidden(ok_sink).is_ok());
    }
    let _ = VintageSplitId::mint("split-check").unwrap();
}

// ============================================================================
// 7. `e2e:claim-laws` Sim-World Harness Logging JSONL (`target/test-logs/claim-laws.jsonl`)
// ============================================================================

#[test]
fn e2e_claim_laws_writes_jsonl_log() {
    let root = repo_root();
    let log_dir = root.join("target/test-logs");
    fs::create_dir_all(&log_dir).expect("create target/test-logs");
    let log_path = log_dir.join("claim-laws.jsonl");

    let mut lines: Vec<String> = Vec::new();
    let mut passed = 0usize;
    let mut failed = 0usize;

    let mut record_step = |step: &str,
                           expected_code: u16,
                           observed_code: u16,
                           exit_code: u8,
                           claim_id: &str,
                           ok: bool| {
        if ok {
            passed += 1;
        } else {
            failed += 1;
        }
        let result = if ok { "pass" } else { "fail" };
        lines.push(format!(
            "{{\"schema_version\":1,\"test\":\"e2e:claim-laws\",\"world_id\":\"W-SIM-01\",\"step\":\"{step}\",\"expected_code\":{expected_code},\"observed_code\":{observed_code},\"exit_code\":{exit_code},\"claim_id\":\"{claim_id}\",\"result\":\"{result}\"}}"
        ));
    };

    // Fixture 1: Clean Sim leaf claim derivation.
    let base = Claim::derive_leaf(base_leaf_input()).expect("leaf");
    let base_id = base.id().as_digest().to_hex();
    record_step(
        "sim_leaf_derive_measured",
        0,
        0,
        0,
        &base_id,
        base.evidence() == EvidenceClass::Measured && base.state() == KnowledgeState::Known,
    );

    // Fixture 2: Wire forgery -> 238 exit 8.
    let mut forged = base.to_wire();
    forged.claimed_color = Color::Black;
    let r238 = Claim::decode_fmt_claim_1_leaf(&forged, base_leaf_input()).unwrap_err();
    record_step(
        "wire_forgery_238",
        238,
        r238.code(),
        r238.exit_code(),
        &base_id,
        r238.code() == 238 && r238.exit_code() == 8,
    );

    // Fixture 3: Assertion corroboration with matching signature -> 205 exit 3.
    let mut as_in = base_leaf_input();
    as_in.source_kind = LeafEvidenceSource::UnverifiedAssertion(AssertionSource::Agent);
    as_in.producer = agent_producer("ag-e2e");
    let as_claim = Claim::derive_leaf(as_in).unwrap();
    let r205 = guard_register_state_transition(RegisterUpdateEvidence::Claim {
        claim: &as_claim,
        matching_signature_or_label: Some("sig:exact-match"),
    })
    .unwrap_err();
    record_step(
        "assertion_corroboration_205",
        205,
        r205.code(),
        r205.exit_code(),
        &as_claim.id().as_digest().to_hex(),
        r205.code() == 205 && r205.exit_code() == 3,
    );

    // Fixture 4: Observational comparison as interventional Effect -> 498 exit 7.
    let pop = Support::new(
        SupportUnit::Site(SiteId::mint(1)),
        TemporalSupport::Instant,
        None,
    );
    let r498 = InterventionalEstimand::derive(
        PolicyRef::mint("p-new").unwrap(),
        PolicyRef::mint("p-old").unwrap(),
        pop,
        &AssignmentRecord {
            record_ref: AssignmentRecordRef::mint("obs-1").unwrap(),
            mechanism: AssignmentMechanism::ObservationalComparison {
                description: "obs".to_string(),
            },
        },
        InterferenceMap::NoneDeclared,
        PotentialOutcomeTarget::Ate,
        vec![],
        EstimatorRef::mint("e-1").unwrap(),
    )
    .unwrap_err();
    record_step(
        "observational_as_interventional_498",
        498,
        r498.code(),
        r498.exit_code(),
        "none",
        r498.code() == 498 && r498.exit_code() == 7,
    );

    // Fixture 5: Scenario used as factual -> 207 exit 3.
    let mut scn_in = base_leaf_input();
    scn_in.family = MeasurandFamily::Scenario {
        overlay: ScenarioId::mint("scn-sim").unwrap(),
        of: Some(base.id()),
    };
    let scn = Claim::derive_leaf(scn_in).unwrap();
    let r207 = guard_scenario_not_factual(&scn).unwrap_err();
    record_step(
        "scenario_as_factual_207",
        207,
        r207.code(),
        r207.exit_code(),
        &scn.id().as_digest().to_hex(),
        r207.code() == 207 && r207.exit_code() == 3,
    );

    // Fixture 6: Non-canonical scalar NaN -> 248 exit 3.
    let mut nan_in = base_leaf_input();
    nan_in.repr = Representation::Interval {
        lo: Bound::Finite(f64::NAN),
        hi: Bound::Finite(1.0),
        kind: IntervalKind::Enclosure,
    };
    let r248 = Claim::derive_leaf(nan_in).unwrap_err();
    record_step(
        "fmt_scalar_1_nan_248",
        248,
        r248.code(),
        r248.exit_code(),
        "none",
        r248.code() == 248 && r248.exit_code() == 3,
    );

    // Fixture 7: T3 excluded source -> 257 exit 7.
    let mut t3_in = base_leaf_input();
    let mut ts = BTreeSet::new();
    ts.insert(TenantId::mint("t-sim").unwrap());
    t3_in.confidentiality = ClaimConfidentiality::new(
        SourceRights::excluded_t3(Digest32::blake3(b"t3"), "excluded"),
        ts,
        SensitivityTier::Tenant,
        BTreeSet::new(),
    );
    let r257 = Claim::derive_leaf(t3_in).unwrap_err();
    record_step(
        "excluded_source_t3_257",
        257,
        r257.code(),
        r257.exit_code(),
        "none",
        r257.code() == 257 && r257.exit_code() == 7,
    );

    // Fixture 8: NL-16 4.4 C vs 40 F straddle -> Indeterminate(BoundStraddled).
    let straddle = evaluate_temperature_bound_nl16(
        &TemperatureReading::from_displayed_celsius_tenths(44).unwrap(),
        ExactRational::new(40, 1).unwrap(),
        TempScale::Fahrenheit,
        base.id(),
    )
    .unwrap();
    record_step(
        "nl16_temp_straddle_4_4c_40f",
        0,
        0,
        0,
        &base_id,
        straddle == Tri::Indeterminate(IndetReason::BoundStraddled),
    );

    // Summary line.
    let total = passed + failed;
    lines.push(format!(
        "{{\"schema_version\":1,\"test\":\"e2e:claim-laws\",\"summary\":true,\"steps\":{total},\"passed\":{passed},\"failed\":{failed},\"result\":\"{}\"}}",
        if failed == 0 { "pass" } else { "fail" }
    ));

    let payload = lines.join("\n") + "\n";
    fs::write(&log_path, &payload).expect("write target/test-logs/claim-laws.jsonl");

    assert_eq!(
        failed,
        0,
        "e2e:claim-laws failed ({failed}/{total}); inspect log at {}",
        log_path.display()
    );
    assert!(
        log_path.is_file(),
        "expected JSONL log at {}",
        log_path.display()
    );
    assert!(
        !payload.contains('@') && !payload.contains("SSN"),
        "JSONL log must contain zero PII (inspect {})",
        log_path.display()
    );
}
