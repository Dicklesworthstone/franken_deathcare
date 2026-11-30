//! Measurand families, derived causal identification (`ADR-CLAIM-09`, `498`),
//! `Representation`, `ReqView` / `Tri` / `IndetReason` (`ADR-CLAIM-07`), and `FMT-SCALAR-1`
//! canonical scalar validation (`248`) (plan §7.4–§7.5, §12.4; K layer rank 0).

use std::collections::BTreeSet;
use std::fmt;

use fdcare_core::acts::HumanActRef;
use fdcare_core::ids::{
    AssignmentRecordRef, ClaimId, Digest32, EditionId, EstimatorRef, ModelFamilyId, PolicyRef,
    ProjectionPolicyId, RealizationSpaceId, RuleRef, ScenarioId, TrialDesignId, WorldKind,
    WorldRef,
};
use fdcare_core::units::ExactQty;

use crate::refusal::{ClaimRefusal, ClaimRefusalCode};
use crate::support::{Support, encode_str};

/// Tolerance for categorical probability sums under `FMT-SCALAR-1` (§7.4, §12.4).
pub const PROBABILITY_SUM_TOLERANCE: f64 = 1e-9;

/// Named counterfactual branch specification (`ADR-CLAIM-02`, §7.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct BranchSpec {
    pub branch_id: String,
    pub crn_paired_sealed_world: bool,
}

impl BranchSpec {
    #[must_use]
    pub fn new(branch_id: impl Into<String>, crn_paired_sealed_world: bool) -> Self {
        Self {
            branch_id: branch_id.into(),
            crn_paired_sealed_world,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.branch_id, out);
        out.push(u8::from(self.crn_paired_sealed_world));
    }
}

/// Interference mapping for an interventional estimand (`ADR-CLAIM-09`, §7.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InterferenceMap {
    /// Explicit SUTVA / no-interference claim (itself a declared assumption).
    NoneDeclared,
    /// Interference restricted within named clusters (e.g. site or market clusters).
    Cluster { cluster_kind: String },
    /// General exposure mapping identified by name.
    ExposureMapping { map_id: String },
}

impl InterferenceMap {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::NoneDeclared => out.push(0),
            Self::Cluster { cluster_kind } => {
                out.push(1);
                encode_str(cluster_kind, out);
            }
            Self::ExposureMapping { map_id } => {
                out.push(2);
                encode_str(map_id, out);
            }
        }
    }
}

/// Potential-outcome target of an interventional estimand (`ADR-CLAIM-09`, §7.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PotentialOutcomeTarget {
    Itt,
    Ate,
    Att,
    ClusterItt { cluster_kind: String },
}

impl PotentialOutcomeTarget {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Itt => out.push(0),
            Self::Ate => out.push(1),
            Self::Att => out.push(2),
            Self::ClusterItt { cluster_kind } => {
                out.push(3);
                encode_str(cluster_kind, out);
            }
        }
    }
}

/// Named identification or transport assumption carried on an [`InterventionalEstimand`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct IdentAssumption(pub String);

impl IdentAssumption {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Verified assignment mechanism stored on a registered ledger [`AssignmentRecord`].
///
/// Only `RandomizedTrial`, `Transported`, and `SimulatedModel` identify an interventional
/// `Effect`; `ObservationalComparison` ALWAYS refuses `498 ObservationalAsInterventional` (exit `7`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AssignmentMechanism {
    /// Registered randomized trial / pilot (§27.9, §27.19) -> `ExperimentalItt`.
    RandomizedTrial { trial: TrialDesignId },
    /// Transported from an identified source support under explicit conditions -> `Transported`.
    Transported {
        from: Support,
        conditions: Vec<IdentAssumption>,
    },
    /// Model-dependent simulation assignment -> `SimulatedModelDependent`.
    SimulatedModel { model: ModelFamilyId },
    /// Observational comparison with no randomization/assignment record -> refuses `498`.
    ObservationalComparison { description: String },
}

/// Registered assignment record from which [`Identification`] is derived (`ADR-CLAIM-09`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AssignmentRecord {
    pub record_ref: AssignmentRecordRef,
    pub mechanism: AssignmentMechanism,
}

/// Causal identification kind of an `Effect{estimand}` claim (`ADR-CLAIM-09`, `NL-19`).
///
/// Strictly ordered: `ExperimentalItt > Transported > SimulatedModelDependent`.
/// Derived strictly from an [`AssignmentRecord`], never caller-set!
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Identification {
    SimulatedModelDependent {
        model: ModelFamilyId,
    },
    Transported {
        from: Support,
        conditions: Vec<IdentAssumption>,
    },
    ExperimentalItt {
        trial: TrialDesignId,
    },
}

impl Identification {
    /// Strength rank under NL-19 (`ExperimentalItt` = 2 > `Transported` = 1 > `SimulatedModelDependent` = 0).
    #[must_use]
    pub const fn strength_rank(&self) -> u8 {
        match self {
            Self::SimulatedModelDependent { .. } => 0,
            Self::Transported { .. } => 1,
            Self::ExperimentalItt { .. } => 2,
        }
    }

    /// Return `true` iff `self` is no stronger than `other` (`self <= other` under NL-19),
    /// and if both are `Transported`, `self` preserves every condition in `other`.
    #[must_use]
    pub fn no_stronger_than(&self, other: &Self) -> bool {
        if self.strength_rank() > other.strength_rank() {
            return false;
        }
        if let (
            Self::Transported {
                conditions: self_conds,
                ..
            },
            Self::Transported {
                conditions: other_conds,
                ..
            },
        ) = (self, other)
        {
            let set: BTreeSet<&str> = self_conds.iter().map(IdentAssumption::as_str).collect();
            return other_conds.iter().all(|c| set.contains(c.as_str()));
        }
        true
    }

    /// Compose two [`Identification`] values under **NL-19**:
    /// takes the weakest identification kind, and when transporting preserves the union of all
    /// transport conditions.
    #[must_use]
    pub fn compose_nl19(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::SimulatedModelDependent { model }, _)
            | (_, Self::SimulatedModelDependent { model }) => Self::SimulatedModelDependent {
                model: model.clone(),
            },
            (
                Self::Transported {
                    from,
                    conditions: c1,
                },
                Self::Transported { conditions: c2, .. },
            ) => {
                let mut merged: BTreeSet<IdentAssumption> = c1.iter().cloned().collect();
                merged.extend(c2.iter().cloned());
                Self::Transported {
                    from: from.clone(),
                    conditions: merged.into_iter().collect(),
                }
            }
            (t @ Self::Transported { .. }, Self::ExperimentalItt { .. })
            | (Self::ExperimentalItt { .. }, t @ Self::Transported { .. }) => t.clone(),
            (Self::ExperimentalItt { trial }, Self::ExperimentalItt { .. }) => {
                Self::ExperimentalItt {
                    trial: trial.clone(),
                }
            }
        }
    }

    /// Human-readable rendering qualification: a `Transported` effect ALWAYS renders
    /// `"conditional on ..."` naming every transport condition (NL-19, `GATE-CLAIM-01`).
    #[must_use]
    pub fn render_qualification(&self) -> String {
        match self {
            Self::ExperimentalItt { trial } => {
                format!("ExperimentalItt (trial={})", trial.as_str())
            }
            Self::Transported { conditions, .. } => {
                let joined: Vec<&str> = conditions.iter().map(IdentAssumption::as_str).collect();
                format!("conditional on [{}]", joined.join("; "))
            }
            Self::SimulatedModelDependent { model } => {
                format!("SimulatedModelDependent (model={})", model.as_str())
            }
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::SimulatedModelDependent { model } => {
                out.push(0);
                model.encode_canonical(out);
            }
            Self::Transported { from, conditions } => {
                out.push(1);
                from.encode_canonical(out);
                out.extend_from_slice(&(conditions.len() as u64).to_le_bytes());
                for c in conditions {
                    encode_str(c.as_str(), out);
                }
            }
            Self::ExperimentalItt { trial } => {
                out.push(2);
                trial.encode_canonical(out);
            }
        }
    }
}

/// Population interventional estimand (`ADR-CLAIM-09`, §7.4).
///
/// `identification` is strictly **private** and derived solely from [`AssignmentRecord`] via
/// [`InterventionalEstimand::derive`]; callers cannot construct or pass `identification`:
///
/// ```compile_fail,E0451
/// use fdcare_claim::measurand::{Identification, InterventionalEstimand};
/// fn forge_estimand(template: InterventionalEstimand, fake: Identification) -> InterventionalEstimand {
///     InterventionalEstimand { identification: fake, ..template }
/// }
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InterventionalEstimand {
    policy: PolicyRef,
    comparator: PolicyRef,
    population: Support,
    assignment: AssignmentRecordRef,
    interference: InterferenceMap,
    target: PotentialOutcomeTarget,
    assumptions: Vec<IdentAssumption>,
    estimator: EstimatorRef,
    identification: Identification,
}

impl InterventionalEstimand {
    /// Construct an [`InterventionalEstimand`] by deriving [`Identification`] from a registered
    /// [`AssignmentRecord`] (`ADR-CLAIM-09`).
    ///
    /// - `ObservationalComparison` ALWAYS refuses **`498 ObservationalAsInterventional` (exit `7`)**.
    /// - `Transported` with empty `conditions` refuses **`202 NonIdentifiable` (exit `3`)**.
    #[allow(clippy::too_many_arguments)]
    pub fn derive(
        policy: PolicyRef,
        comparator: PolicyRef,
        population: Support,
        assignment_record: &AssignmentRecord,
        interference: InterferenceMap,
        target: PotentialOutcomeTarget,
        assumptions: Vec<IdentAssumption>,
        estimator: EstimatorRef,
    ) -> Result<Self, ClaimRefusal> {
        let identification = match &assignment_record.mechanism {
            AssignmentMechanism::RandomizedTrial { trial } => Identification::ExperimentalItt {
                trial: trial.clone(),
            },
            AssignmentMechanism::Transported { from, conditions } => {
                if conditions.is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonIdentifiable,
                        "assignment.conditions",
                        "transported effect requires at least one named transport condition (NL-19)",
                    ));
                }
                Identification::Transported {
                    from: from.clone(),
                    conditions: conditions.clone(),
                }
            }
            AssignmentMechanism::SimulatedModel { model } => {
                Identification::SimulatedModelDependent {
                    model: model.clone(),
                }
            }
            AssignmentMechanism::ObservationalComparison { description } => {
                return Err(ClaimRefusal::with_field(
                    ClaimRefusalCode::ObservationalAsInterventional,
                    "estimand.assignment",
                    format!(
                        "observational comparison ({description}) cannot yield an interventional Effect without a randomization/assignment record (ADR-CLAIM-09)"
                    ),
                ));
            }
        };

        Ok(Self {
            policy,
            comparator,
            population,
            assignment: assignment_record.record_ref.clone(),
            interference,
            target,
            assumptions,
            estimator,
            identification,
        })
    }

    /// Compose a derived estimand whose identification is guaranteed no stronger than
    /// `parent_ident` under NL-19.
    #[must_use]
    pub fn with_weakened_identification(&self, weakest: Identification) -> Self {
        let mut cloned = self.clone();
        cloned.identification = cloned.identification.compose_nl19(&weakest);
        cloned
    }

    #[must_use]
    pub fn policy(&self) -> &PolicyRef {
        &self.policy
    }

    #[must_use]
    pub fn comparator(&self) -> &PolicyRef {
        &self.comparator
    }

    #[must_use]
    pub fn population(&self) -> &Support {
        &self.population
    }

    #[must_use]
    pub fn assignment(&self) -> &AssignmentRecordRef {
        &self.assignment
    }

    #[must_use]
    pub fn interference(&self) -> &InterferenceMap {
        &self.interference
    }

    #[must_use]
    pub fn target(&self) -> &PotentialOutcomeTarget {
        &self.target
    }

    #[must_use]
    pub fn assumptions(&self) -> &[IdentAssumption] {
        &self.assumptions
    }

    #[must_use]
    pub fn estimator(&self) -> &EstimatorRef {
        &self.estimator
    }

    #[must_use]
    pub fn identification(&self) -> &Identification {
        &self.identification
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        self.policy.encode_canonical(out);
        self.comparator.encode_canonical(out);
        self.population.encode_canonical(out);
        self.assignment.encode_canonical(out);
        self.interference.encode_canonical(out);
        self.target.encode_canonical(out);
        out.extend_from_slice(&(self.assumptions.len() as u64).to_le_bytes());
        for a in &self.assumptions {
            encode_str(a.as_str(), out);
        }
        self.estimator.encode_canonical(out);
        self.identification.encode_canonical(out);
    }
}

/// Coarse measurand family tag used for NL-9 renderer authorization.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FamilyKind {
    World,
    Contract,
    Counterfactual,
    Requirement,
    Effect,
    Scenario,
}

impl FamilyKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::World => "World",
            Self::Contract => "Contract",
            Self::Counterfactual => "Counterfactual",
            Self::Requirement => "Requirement",
            Self::Effect => "Effect",
            Self::Scenario => "Scenario",
        }
    }

    #[must_use]
    pub const fn is_factual(self) -> bool {
        matches!(
            self,
            Self::World | Self::Contract | Self::Requirement | Self::Effect
        )
    }
}

/// Registered NL-9 family renderer token allowing a lawful family transition.
///
/// Enforces NL-15 (no renderer may convert `Requirement` into a numeric family) and
/// NL-20 (no renderer may convert `Scenario` into any factual family).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisteredRenderer {
    renderer_id: String,
    from: FamilyKind,
    to: FamilyKind,
}

impl RegisteredRenderer {
    /// Register a family transition renderer (`from -> to`), refusing illegal NL-15 / NL-20
    /// transitions at registration time.
    pub fn new(
        renderer_id: impl Into<String>,
        from: FamilyKind,
        to: FamilyKind,
    ) -> Result<Self, ClaimRefusal> {
        let id = renderer_id.into();
        if id.trim().is_empty() {
            return Err(ClaimRefusal::new(
                ClaimRefusalCode::MeasurandFamilyMix,
                "NL-9 renderer_id must be non-empty",
            ));
        }
        if from == FamilyKind::Requirement && to != FamilyKind::Requirement {
            return Err(ClaimRefusal::new(
                ClaimRefusalCode::RequirementAsNumber,
                format!(
                    "NL-15 forbids registering a renderer from Requirement to {}",
                    to.as_str()
                ),
            ));
        }
        if from == FamilyKind::Scenario && to.is_factual() {
            return Err(ClaimRefusal::new(
                ClaimRefusalCode::MeasurandFamilyMix,
                format!(
                    "NL-20 forbids registering a renderer from Scenario to factual family {}",
                    to.as_str()
                ),
            ));
        }
        Ok(Self {
            renderer_id: id,
            from,
            to,
        })
    }

    #[must_use]
    pub fn renderer_id(&self) -> &str {
        &self.renderer_id
    }

    #[must_use]
    pub const fn from_kind(&self) -> FamilyKind {
        self.from
    }

    #[must_use]
    pub const fn to_kind(&self) -> FamilyKind {
        self.to
    }
}

/// Measurand family of a [`Claim`] (`ADR-CLAIM-02`, §7.4).
#[derive(Clone, PartialEq, Eq, Debug)]
#[allow(clippy::large_enum_variant)]
pub enum MeasurandFamily {
    World,
    Contract {
        rule: RuleRef,
    },
    Counterfactual {
        branch: BranchSpec,
    },
    Requirement {
        edition: EditionId,
    },
    Effect {
        estimand: InterventionalEstimand,
    },
    Scenario {
        overlay: ScenarioId,
        of: Option<ClaimId>,
    },
}

impl MeasurandFamily {
    #[must_use]
    pub const fn kind(&self) -> FamilyKind {
        match self {
            Self::World => FamilyKind::World,
            Self::Contract { .. } => FamilyKind::Contract,
            Self::Counterfactual { .. } => FamilyKind::Counterfactual,
            Self::Requirement { .. } => FamilyKind::Requirement,
            Self::Effect { .. } => FamilyKind::Effect,
            Self::Scenario { .. } => FamilyKind::Scenario,
        }
    }

    #[must_use]
    pub const fn is_scenario(&self) -> bool {
        matches!(self, Self::Scenario { .. })
    }

    #[must_use]
    pub const fn is_factual(&self) -> bool {
        self.kind().is_factual()
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::World => out.push(0),
            Self::Contract { rule } => {
                out.push(1);
                rule.encode_canonical(out);
            }
            Self::Counterfactual { branch } => {
                out.push(2);
                branch.encode_canonical(out);
            }
            Self::Requirement { edition } => {
                out.push(3);
                edition.encode_canonical(out);
            }
            Self::Effect { estimand } => {
                out.push(4);
                estimand.encode_canonical(out);
            }
            Self::Scenario { overlay, of } => {
                out.push(5);
                overlay.encode_canonical(out);
                match of {
                    None => out.push(0),
                    Some(cid) => {
                        out.push(1);
                        cid.encode_canonical(out);
                    }
                }
            }
        }
    }
}

// ============================================================================
// Representation, ReqView / Tri / IndetReason, and FMT-SCALAR-1 (248)
// ============================================================================

/// Reason a Sim requirement evaluation is `Indeterminate` (§7.4, B6 extended by `SourceOutage` & `BoundStraddled`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IndetReason {
    Missing,
    Stale,
    Conflicted,
    EditionUnverified,
    JurisdictionUnsupported,
    AwaitingHumanAct,
    SourceOutage,
    BoundStraddled,
}

impl IndetReason {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Missing => 0,
            Self::Stale => 1,
            Self::Conflicted => 2,
            Self::EditionUnverified => 3,
            Self::JurisdictionUnsupported => 4,
            Self::AwaitingHumanAct => 5,
            Self::SourceOutage => 6,
            Self::BoundStraddled => 7,
        }
    }
}

/// Tri-state requirement outcome in Sim (`ADR-CLAIM-07`, §7.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Tri {
    Met { evidence: Vec<ClaimId> },
    NotMet { evidence: Vec<ClaimId> },
    Indeterminate(IndetReason),
}

impl Tri {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Met { evidence } => {
                out.push(0);
                out.extend_from_slice(&(evidence.len() as u64).to_le_bytes());
                for cid in evidence {
                    cid.encode_canonical(out);
                }
            }
            Self::NotMet { evidence } => {
                out.push(1);
                out.extend_from_slice(&(evidence.len() as u64).to_le_bytes());
                for cid in evidence {
                    cid.encode_canonical(out);
                }
            }
            Self::Indeterminate(r) => {
                out.push(2);
                out.push(r.tag());
            }
        }
    }
}

/// Non-Sim requirement evidence state (`ADR-CLAIM-07`, §7.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EvidenceState {
    Current,
    Stale,
    Missing,
    Conflicted,
    NotApplicable { attested: HumanActRef },
}

impl EvidenceState {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Current => out.push(0),
            Self::Stale => out.push(1),
            Self::Missing => out.push(2),
            Self::Conflicted => out.push(3),
            Self::NotApplicable { attested } => {
                out.push(4);
                out.extend_from_slice(attested.digest().as_bytes());
            }
        }
    }
}

/// Requirement representation view (`ADR-CLAIM-07`, `INV-CLAIM-4`):
/// `Sim(Tri)` is constructed only for a `WorldKind::Sim` world via [`ReqView::sim_for_world`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ReqView {
    Sim(Tri),
    Evidence(EvidenceState),
}

impl ReqView {
    /// Construct a `ReqView::Sim(tri)` strictly for a `WorldKind::Sim` world (`INV-CLAIM-4`).
    ///
    /// Refuses `208 ClaimWorldMismatch` if `world.kind() != WorldKind::Sim`.
    pub fn sim_for_world(world: &WorldRef, tri: Tri) -> Result<Self, ClaimRefusal> {
        if world.kind() != WorldKind::Sim {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::ClaimWorldMismatch,
                "repr.requirement",
                format!(
                    "ReqView::Sim is permitted only in WorldKind::Sim, got {:?} (ADR-CLAIM-07, INV-CLAIM-4)",
                    world.kind()
                ),
            ));
        }
        Ok(Self::Sim(tri))
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Sim(tri) => {
                out.push(0);
                tri.encode_canonical(out);
            }
            Self::Evidence(ev) => {
                out.push(1);
                ev.encode_canonical(out);
            }
        }
    }
}

/// Interval bound under `FMT-SCALAR-1` (§7.4): open sides use `Unbounded`, NEVER IEEE infinity!
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bound {
    Finite(f64),
    Unbounded,
}

impl Bound {
    pub fn validate(&self, field: &str) -> Result<(), ClaimRefusal> {
        match *self {
            Self::Unbounded => Ok(()),
            Self::Finite(v) => validate_canonical_f64(v, field),
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Unbounded => out.push(0),
            Self::Finite(v) => {
                out.push(1);
                out.extend_from_slice(&canonical_f64_bits(v).to_le_bytes());
            }
        }
    }
}

/// Kind of interval representation (`FMT-SCALAR-1`, §7.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum IntervalKind {
    Enclosure,
    Manski,
    /// Confidence interval MUST name its statistical procedure (`GATE-CLAIM-01`, §7.4).
    Confidence {
        level_bps: u16,
        procedure: String,
    },
    Credible {
        level_bps: u16,
    },
}

impl IntervalKind {
    pub fn validate(&self, field: &str) -> Result<(), ClaimRefusal> {
        match self {
            Self::Enclosure | Self::Manski => Ok(()),
            Self::Confidence {
                level_bps,
                procedure,
            } => {
                if *level_bps == 0 || *level_bps >= 10_000 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        field,
                        format!("Confidence level_bps={level_bps} must be in 1..=9999"),
                    ));
                }
                if procedure.trim().is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        field,
                        "Confidence interval must name its statistical procedure (FMT-SCALAR-1)",
                    ));
                }
                Ok(())
            }
            Self::Credible { level_bps } => {
                if *level_bps == 0 || *level_bps >= 10_000 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        field,
                        format!("Credible level_bps={level_bps} must be in 1..=9999"),
                    ));
                }
                Ok(())
            }
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Enclosure => out.push(0),
            Self::Manski => out.push(1),
            Self::Confidence {
                level_bps,
                procedure,
            } => {
                out.push(2);
                out.extend_from_slice(&level_bps.to_le_bytes());
                encode_str(procedure, out);
            }
            Self::Credible { level_bps } => {
                out.push(3);
                out.extend_from_slice(&level_bps.to_le_bytes());
            }
        }
    }
}

/// Typed categorical code (`INV-CLAIM-3`, `G-CAT` refusal `495`: never mapped to a number).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CodeClass {
    pub scheme: String,
    pub code: String,
}

impl CodeClass {
    #[must_use]
    pub fn new(scheme: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            scheme: scheme.into(),
            code: code.into(),
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.scheme, out);
        encode_str(&self.code, out);
    }
}

/// Closed-form distribution specification validated by `FMT-SCALAR-1` (`248`).
#[derive(Clone, PartialEq, Debug)]
pub enum DistSpec {
    Normal { mean: f64, std_dev: f64 },
    LogNormal { mu: f64, sigma: f64 },
    Uniform { lo: f64, hi: f64 },
    Triangular { lo: f64, mode: f64, hi: f64 },
    Categorical { probs: Vec<f64> },
    Dirichlet { alphas: Vec<f64> },
}

impl DistSpec {
    pub fn validate(&self) -> Result<(), ClaimRefusal> {
        match self {
            Self::Normal { mean, std_dev } => {
                validate_canonical_f64(*mean, "repr.closed.normal.mean")?;
                validate_canonical_f64(*std_dev, "repr.closed.normal.std_dev")?;
                if *std_dev <= 0.0 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.normal.std_dev",
                        format!("Normal std_dev must be > 0, got {std_dev}"),
                    ));
                }
                Ok(())
            }
            Self::LogNormal { mu, sigma } => {
                validate_canonical_f64(*mu, "repr.closed.lognormal.mu")?;
                validate_canonical_f64(*sigma, "repr.closed.lognormal.sigma")?;
                if *sigma <= 0.0 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.lognormal.sigma",
                        format!("LogNormal sigma must be > 0, got {sigma}"),
                    ));
                }
                Ok(())
            }
            Self::Uniform { lo, hi } => {
                validate_canonical_f64(*lo, "repr.closed.uniform.lo")?;
                validate_canonical_f64(*hi, "repr.closed.uniform.hi")?;
                if *lo >= *hi {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.uniform",
                        format!("Uniform requires lo < hi, got [{lo}, {hi}]"),
                    ));
                }
                Ok(())
            }
            Self::Triangular { lo, mode, hi } => {
                validate_canonical_f64(*lo, "repr.closed.triangular.lo")?;
                validate_canonical_f64(*mode, "repr.closed.triangular.mode")?;
                validate_canonical_f64(*hi, "repr.closed.triangular.hi")?;
                if !(*lo <= *mode && *mode <= *hi && *lo < *hi) {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.triangular",
                        format!(
                            "Triangular requires lo <= mode <= hi and lo < hi, got ({lo}, {mode}, {hi})"
                        ),
                    ));
                }
                Ok(())
            }
            Self::Categorical { probs } => {
                if probs.is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.categorical.probs",
                        "Categorical probs must be non-empty",
                    ));
                }
                let mut sum = 0.0_f64;
                for (i, &p) in probs.iter().enumerate() {
                    validate_canonical_f64(p, "repr.closed.categorical.probs")?;
                    if !(0.0..=1.0).contains(&p) {
                        return Err(ClaimRefusal::with_field(
                            ClaimRefusalCode::NonCanonicalScalar,
                            "repr.closed.categorical.probs",
                            format!("probability[{i}]={p} outside [0, 1] (FMT-SCALAR-1)"),
                        ));
                    }
                    sum += p;
                }
                if (sum - 1.0).abs() > PROBABILITY_SUM_TOLERANCE {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.categorical.probs",
                        format!(
                            "probabilities sum to {sum} (outside 1.0 +/- {PROBABILITY_SUM_TOLERANCE}, FMT-SCALAR-1)"
                        ),
                    ));
                }
                Ok(())
            }
            Self::Dirichlet { alphas } => {
                if alphas.len() < 2 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.closed.dirichlet.alphas",
                        "Dirichlet requires at least 2 positive alphas",
                    ));
                }
                for (i, &a) in alphas.iter().enumerate() {
                    validate_canonical_f64(a, "repr.closed.dirichlet.alphas")?;
                    if a <= 0.0 {
                        return Err(ClaimRefusal::with_field(
                            ClaimRefusalCode::NonCanonicalScalar,
                            "repr.closed.dirichlet.alphas",
                            format!("Dirichlet alpha[{i}]={a} must be > 0"),
                        ));
                    }
                }
                Ok(())
            }
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Normal { mean, std_dev } => {
                out.push(0);
                out.extend_from_slice(&canonical_f64_bits(*mean).to_le_bytes());
                out.extend_from_slice(&canonical_f64_bits(*std_dev).to_le_bytes());
            }
            Self::LogNormal { mu, sigma } => {
                out.push(1);
                out.extend_from_slice(&canonical_f64_bits(*mu).to_le_bytes());
                out.extend_from_slice(&canonical_f64_bits(*sigma).to_le_bytes());
            }
            Self::Uniform { lo, hi } => {
                out.push(2);
                out.extend_from_slice(&canonical_f64_bits(*lo).to_le_bytes());
                out.extend_from_slice(&canonical_f64_bits(*hi).to_le_bytes());
            }
            Self::Triangular { lo, mode, hi } => {
                out.push(3);
                out.extend_from_slice(&canonical_f64_bits(*lo).to_le_bytes());
                out.extend_from_slice(&canonical_f64_bits(*mode).to_le_bytes());
                out.extend_from_slice(&canonical_f64_bits(*hi).to_le_bytes());
            }
            Self::Categorical { probs } => {
                out.push(4);
                out.extend_from_slice(&(probs.len() as u64).to_le_bytes());
                for &p in probs {
                    out.extend_from_slice(&canonical_f64_bits(p).to_le_bytes());
                }
            }
            Self::Dirichlet { alphas } => {
                out.push(5);
                out.extend_from_slice(&(alphas.len() as u64).to_le_bytes());
                for &a in alphas {
                    out.extend_from_slice(&canonical_f64_bits(a).to_le_bytes());
                }
            }
        }
    }
}

/// Value representation carried on a [`Claim`] (plan §7.4).
#[derive(Clone, PartialEq, Debug)]
pub enum Representation {
    Closed(DistSpec),
    Ensemble {
        space: RealizationSpaceId,
        artifact: Digest32,
    },
    Quantiles(Vec<(u16, f64)>),
    Interval {
        lo: Bound,
        hi: Bound,
        kind: IntervalKind,
    },
    Category(CodeClass),
    Projected {
        value: ExactQty,
        policy: ProjectionPolicyId,
        of: ClaimId,
    },
    Requirement(ReqView),
    Refused(ClaimRefusal),
}

impl Representation {
    /// Return `true` iff this representation is a numeric value/distribution/interval/ensemble.
    #[must_use]
    pub const fn is_numeric(&self) -> bool {
        matches!(
            self,
            Self::Closed(_)
                | Self::Ensemble { .. }
                | Self::Quantiles(_)
                | Self::Interval { .. }
                | Self::Projected { .. }
        )
    }

    /// Return `true` iff this representation is `Refused(_)`.
    #[must_use]
    pub const fn is_refused(&self) -> bool {
        matches!(self, Self::Refused(_))
    }

    /// Validate all `FMT-SCALAR-1` invariants (`248 NonCanonicalScalar`, exit `3`):
    /// - finite, never `NaN`, never IEEE infinity, never `-0.0`
    /// - quantile levels strictly increasing in `1..=9999`, values non-decreasing
    /// - categorical probabilities in `[0, 1]` summing to `1.0` within tolerance
    /// - interval `lo <= hi` and `Confidence` names its procedure
    pub fn validate_fmt_scalar_1(&self) -> Result<(), ClaimRefusal> {
        match self {
            Self::Closed(dist) => dist.validate(),
            Self::Ensemble { .. } => Ok(()),
            Self::Quantiles(pairs) => {
                if pairs.is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.quantiles",
                        "Quantiles must be non-empty (FMT-SCALAR-1)",
                    ));
                }
                let mut prev_q: Option<u16> = None;
                let mut prev_v: Option<f64> = None;
                for (i, &(q, v)) in pairs.iter().enumerate() {
                    if q == 0 || q >= 10_000 {
                        return Err(ClaimRefusal::with_field(
                            ClaimRefusalCode::NonCanonicalScalar,
                            "repr.quantiles.level",
                            format!("quantile[{i}] level {q} outside 1..=9999 (FMT-SCALAR-1)"),
                        ));
                    }
                    validate_canonical_f64(v, "repr.quantiles.value")?;
                    if let Some(pq) = prev_q
                        && q <= pq
                    {
                        return Err(ClaimRefusal::with_field(
                            ClaimRefusalCode::NonCanonicalScalar,
                            "repr.quantiles.level",
                            format!(
                                "quantile levels must be strictly increasing: {pq} then {q} (FMT-SCALAR-1)"
                            ),
                        ));
                    }
                    if let Some(pv) = prev_v
                        && v < pv
                    {
                        return Err(ClaimRefusal::with_field(
                            ClaimRefusalCode::NonCanonicalScalar,
                            "repr.quantiles.value",
                            format!(
                                "quantile values must be non-decreasing: {pv} then {v} (FMT-SCALAR-1)"
                            ),
                        ));
                    }
                    prev_q = Some(q);
                    prev_v = Some(v);
                }
                Ok(())
            }
            Self::Interval { lo, hi, kind } => {
                lo.validate("repr.interval.lo")?;
                hi.validate("repr.interval.hi")?;
                kind.validate("repr.interval.kind")?;
                if let (Bound::Finite(a), Bound::Finite(b)) = (*lo, *hi)
                    && a > b
                {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.interval",
                        format!("interval lo ({a}) > hi ({b}) (FMT-SCALAR-1)"),
                    ));
                }
                Ok(())
            }
            Self::Category(c) => {
                if c.scheme.trim().is_empty() || c.code.trim().is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::NonCanonicalScalar,
                        "repr.category",
                        "Category scheme and code must be non-empty",
                    ));
                }
                Ok(())
            }
            Self::Projected { .. } | Self::Requirement(_) | Self::Refused(_) => Ok(()),
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Closed(d) => {
                out.push(0);
                d.encode_canonical(out);
            }
            Self::Ensemble { space, artifact } => {
                out.push(1);
                space.encode_canonical(out);
                out.extend_from_slice(artifact.as_bytes());
            }
            Self::Quantiles(qs) => {
                out.push(2);
                out.extend_from_slice(&(qs.len() as u64).to_le_bytes());
                for &(q, v) in qs {
                    out.extend_from_slice(&q.to_le_bytes());
                    out.extend_from_slice(&canonical_f64_bits(v).to_le_bytes());
                }
            }
            Self::Interval { lo, hi, kind } => {
                out.push(3);
                lo.encode_canonical(out);
                hi.encode_canonical(out);
                kind.encode_canonical(out);
            }
            Self::Category(c) => {
                out.push(4);
                c.encode_canonical(out);
            }
            Self::Projected { value, policy, of } => {
                out.push(5);
                out.extend_from_slice(&value.mantissa().to_le_bytes());
                out.push(value.scale());
                encode_str(value.unit().code(), out);
                policy.encode_canonical(out);
                of.encode_canonical(out);
            }
            Self::Requirement(rv) => {
                out.push(6);
                rv.encode_canonical(out);
            }
            Self::Refused(r) => {
                out.push(7);
                r.encode_canonical(out);
            }
        }
    }
}

/// Validate a single `f64` under `FMT-SCALAR-1` (`248 NonCanonicalScalar`, exit `3`).
pub fn validate_canonical_f64(v: f64, field: &str) -> Result<(), ClaimRefusal> {
    if v.is_nan() {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::NonCanonicalScalar,
            field,
            "NaN forbidden by FMT-SCALAR-1",
        ));
    }
    if v.is_infinite() {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::NonCanonicalScalar,
            field,
            "IEEE infinity forbidden by FMT-SCALAR-1; use Bound::Unbounded for open interval sides",
        ));
    }
    if v == 0.0 && v.is_sign_negative() {
        return Err(ClaimRefusal::with_field(
            ClaimRefusalCode::NonCanonicalScalar,
            field,
            "signed negative zero (-0.0) forbidden by FMT-SCALAR-1",
        ));
    }
    Ok(())
}

#[must_use]
fn canonical_f64_bits(v: f64) -> u64 {
    if v == 0.0 {
        0.0_f64.to_bits()
    } else {
        v.to_bits()
    }
}

impl fmt::Display for Identification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render_qualification())
    }
}
