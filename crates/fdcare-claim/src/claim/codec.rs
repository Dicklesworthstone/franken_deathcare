//! `FMT-CLAIM-1` body decoder: the inverse of [`Claim::canonical_body_bytes`] (plan §7.4,
//! `INV-CLAIM-3`, `GATE-CLAIM-01`).
//!
//! A stored claim is its canonical body. Decoding is two steps:
//!
//! 1. **Parse.** The body is read back field by field into the non-computed derivation inputs
//!    ([`LeafClaimInput`] or [`DerivedClaimInput`]) plus the four computed fields the body
//!    *claims* (`evidence`, `color`, `state`, `confidentiality`). A truncated body, a trailing
//!    byte, an unknown tag or an out-of-range length refuses **`238 ForgedComputedField`**, naming
//!    the field and byte offset. Lengths are checked against the remaining bytes before any
//!    allocation.
//! 2. **Re-derive.** The inputs go through [`Claim::decode_fmt_claim_1_leaf`] or
//!    [`Claim::decode_fmt_claim_1_derived`], which re-run `derive_leaf`/`derive` and compare every
//!    computed field and the whole body byte for byte. A caller-set evidence class, colour, state
//!    or confidentiality refuses `238`.
//!
//! The body does not name everything a derivation consumed, so a [`ClaimDecodeContext`] supplies
//! the verified identities: the leaf's source kind from its producer (`derive_leaf_evidence` never
//! reads it from the body), the derived claim's parents by id and its transform's registered
//! parameters, `AssignmentRecord`s for `Effect` estimands, `HumanActRef`s (the body carries only
//! their digests) and registered wall ids. An unresolved reference is
//! [`ClaimDecodeError::Unresolved`]. Two `FMT-CLAIM-1` v1 fields are not invertible and refuse
//! [`ClaimDecodeError::NotInvertible`] rather than guess: a `Projected` value (the body carries the
//! unit code without its version) and a `ContractLife` support that has ended (the body carries
//! the terminal instant without the `ContractEnd` kind).
//!
//! A leaf claim's confidentiality label is an input to `derive_leaf`, not a computed field, so a
//! leaf body's label is taken as stored; its integrity is the ledger's (content address plus the
//! MAC'd `CELL-CLAIM` chain). A derived claim's label is the join of its parents' and is checked.
//!
//! Parent order: the body records parent ids sorted and deduplicated, and `Claim::derive` folds
//! every order-sensitive step (the non-associative confidentiality join among them) over its
//! parents in that same id order, so any argument order derives the claim this decoder rebuilds.

use std::collections::BTreeSet;

use fdcare_core::acts::HumanActRef;
use fdcare_core::ids::{
    AssignmentRecordRef, BgId, CaseId, CatchmentDefId, CbsaId, CdUid, ClaimId, ClusterId, CmaId,
    CohortKey, ContractId, Country, DaId, Digest32, DrawId, EditionId, EstimatorRef, FamilyDigest,
    Fips, ForecastId, IdError, IssuerId, MarketDefId, MeasurandId, MixRuleId, ModelFamilyId,
    OperatorId, OriginId, PeriodId, PolicyRef, ProvCode, RealizationSpaceId, RegisterRef,
    RemainsUnitId, ResourceId, RoleId, RuleRef, ScenarioId, SectionId, SensorId, SessionId,
    SiteCalendarId, SiteId, SourceId, SpaceId, StateCode, SubjectId, TenantDecedentKey, TenantId,
    ToolRef, TrialDesignId, TrustId, VintageRef, WorldRef,
};
use fdcare_core::ids::AnchorRef;
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::{
    DocRef, ExclusionGround, ExportForm, LicenceLane, LicenceObligation, Purpose, RetentionRule,
    ShareAlikeLicence, SourceDisposition, SourceRights, TermsStatus,
};
use fdcare_core::time::{CivilDate, ContractEnd, ContractLife, DcInstant, Interval, MmwrWeek};
use fdcare_core::time::{RecordRef, TemporalStamp};
use fdcare_core::units::ExactRational;

use super::{
    Claim, ClaimConfidentiality, Color, DerivedClaimInput, FMT_CLAIM_1_DOMAIN, FmtClaim1Wire,
    LeafClaimInput, LeafEvidenceSource, Producer, ProvenanceNode, SensitivityTier, Validity,
};
use crate::absence::AbsenceClass;
use crate::lift::bridge::fmine_core::id::{ObjectId, PrefixKind};
use crate::lift::epistemic::{
    AoaStatus, AssertionSource, EpistemicStatus, EvidenceClass, HypothesisSetId, KnowledgeState,
    KuKind,
};
use crate::lift::label::WallId;
use crate::lift::refclass::RefClassId;
use crate::measurand::{
    AssignmentRecord, Bound, BranchSpec, CodeClass, DistSpec, EvidenceState, IdentAssumption,
    IndetReason, InterferenceMap, IntervalKind, InterventionalEstimand,
    MeasurandFamily, PotentialOutcomeTarget, RegisteredRenderer, Representation, ReqView, Tri,
};
use crate::refusal::{ClaimRefusal, ClaimRefusalCode};
use crate::support::{
    Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport, WeightKind,
};
use crate::uu::UuTerm;

/// Registered parameters of one derivation transform: everything [`DerivedClaimInput`] takes
/// beyond what the `FMT-CLAIM-1` body records. Looked up by `provenance.transform`.
#[derive(Clone, Debug, Default)]
pub struct TransformSpec {
    /// The registered NL-9 renderer the transform uses to change family, if any.
    pub renderer: Option<RegisteredRenderer>,
    /// Whether the transform declares a fallback for a `Refused` parent (NL-6).
    pub declared_fallback: bool,
    /// Whether parents must share basis and vintage (NL-17).
    pub enforce_same_basis_vintage: bool,
    /// Restrictions the transform adds to the parents' joined label (NL-7).
    pub extra_confidentiality: Option<ClaimConfidentiality>,
    /// The weakest class the transform's own model or assumption admits (never strengthens).
    pub transform_evidence_cap: Option<EvidenceClass>,
}

/// Why a stored `FMT-CLAIM-1` body did not decode to a verified [`Claim`].
#[derive(Clone, Debug, PartialEq)]
pub enum ClaimDecodeError {
    /// The body is malformed or forged (`238`), or re-derivation refused (`248`, `257`, `207`, …).
    Refused(ClaimRefusal),
    /// The context could not resolve a reference the body cites (a parent, transform, producer,
    /// assignment record, HumanAct or wall).
    Unresolved {
        /// What kind of reference.
        what: &'static str,
        /// The reference as text (an id, digest or name).
        reference: String,
    },
    /// The body carries a field `FMT-CLAIM-1` v1 does not encode invertibly.
    NotInvertible {
        /// The field.
        field: &'static str,
        /// What the body lacks.
        detail: String,
    },
}

impl From<ClaimRefusal> for ClaimDecodeError {
    fn from(r: ClaimRefusal) -> Self {
        Self::Refused(r)
    }
}

impl std::fmt::Display for ClaimDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(r) => write!(
                f,
                "FDCARE-REF-{} {}: {}",
                r.code(),
                r.field().unwrap_or("claim"),
                r.detail()
            ),
            Self::Unresolved { what, reference } => {
                write!(f, "unresolved {what} '{reference}' cited by the claim body")
            }
            Self::NotInvertible { field, detail } => {
                write!(f, "FMT-CLAIM-1 v1 field '{field}' is not invertible: {detail}")
            }
        }
    }
}

/// Verified identities a decoder needs that the body names but does not carry.
///
/// Every method defaults to [`ClaimDecodeError::Unresolved`]; a context implements what it can
/// verify.
pub trait ClaimDecodeContext {
    /// The verified source kind behind a leaf's producer (never read from the body).
    fn leaf_source(
        &self,
        producer: &Producer,
        _provenance: &ProvenanceNode,
    ) -> Result<LeafEvidenceSource, ClaimDecodeError> {
        Err(ClaimDecodeError::Unresolved {
            what: "leaf producer",
            reference: format!("{producer:?}"),
        })
    }

    /// The registered parameters of a derivation transform.
    fn transform(&self, transform: &str) -> Result<TransformSpec, ClaimDecodeError> {
        Err(ClaimDecodeError::Unresolved {
            what: "transform",
            reference: transform.to_owned(),
        })
    }

    /// A parent claim, itself decoded and verified.
    fn parent(&self, id: ClaimId) -> Result<Claim, ClaimDecodeError> {
        Err(ClaimDecodeError::Unresolved {
            what: "parent claim",
            reference: id.as_digest().to_hex(),
        })
    }

    /// The registered assignment record an `Effect` estimand cites (ADR-CLAIM-09).
    fn assignment_record(
        &self,
        record: &AssignmentRecordRef,
    ) -> Result<AssignmentRecord, ClaimDecodeError> {
        Err(ClaimDecodeError::Unresolved {
            what: "assignment record",
            reference: record.as_str().to_owned(),
        })
    }

    /// The performed HumanAct whose digest the body carries.
    fn human_act(&self, digest: Digest32) -> Result<HumanActRef, ClaimDecodeError> {
        Err(ClaimDecodeError::Unresolved {
            what: "HumanAct",
            reference: digest.to_hex(),
        })
    }

    /// A registered wall id (walls are minted only by a `LabelRegistry`).
    fn wall(&self, name: &str) -> Result<WallId, ClaimDecodeError> {
        Err(ClaimDecodeError::Unresolved {
            what: "wall",
            reference: name.to_owned(),
        })
    }
}

/// The computed fields a body claims, kept apart from the derivation inputs.
struct Claimed {
    evidence: EvidenceClass,
    color: Color,
    state: KnowledgeState,
    confidentiality: ClaimConfidentiality,
}

/// The non-computed fields of a body, in body order.
struct Inputs {
    world: WorldRef,
    subject: SubjectId,
    measurand: MeasurandId,
    family: MeasurandFamily,
    qty: QtySpec,
    support: Support,
    additivity: Additivity,
    repr: Representation,
    epistemic: EpistemicStatus,
    absence: Option<AbsenceClass>,
    uu: Option<UuTerm>,
    validity: Validity,
    provenance: ProvenanceNode,
    producer: Producer,
    forecast: Option<ForecastId>,
    time: TemporalStamp,
    determinism: DeterminismClass,
    supersedes: Option<ClaimId>,
}

impl Claim {
    /// Decode a stored `FMT-CLAIM-1` body and verify it by re-derivation (`INV-CLAIM-3`).
    ///
    /// The claim id is the BLAKE3 of `body`, so a body read from its content address decodes to
    /// the claim that address names or refuses.
    pub fn decode_fmt_claim_1(
        body: &[u8],
        ctx: &dyn ClaimDecodeContext,
    ) -> Result<Self, ClaimDecodeError> {
        let (inputs, claimed) = parse_body(body, ctx)?;
        let digest = Digest32::blake3(body);
        let wire = FmtClaim1Wire {
            claimed_id: ClaimId::from_digest(digest),
            claimed_evidence: claimed.evidence,
            claimed_color: claimed.color,
            claimed_state: claimed.state,
            claimed_confidentiality: claimed.confidentiality.clone(),
            body_bytes: body.to_vec(),
            body_digest: digest,
        };
        if inputs.provenance.parent_ids.is_empty() {
            let source_kind = ctx.leaf_source(&inputs.producer, &inputs.provenance)?;
            let input = LeafClaimInput {
                world: inputs.world,
                subject: inputs.subject,
                measurand: inputs.measurand,
                family: inputs.family,
                qty: inputs.qty,
                support: inputs.support,
                additivity: inputs.additivity,
                repr: inputs.repr,
                epistemic: inputs.epistemic,
                source_kind,
                absence: inputs.absence,
                uu: inputs.uu,
                validity: inputs.validity,
                provenance: inputs.provenance,
                confidentiality: claimed.confidentiality,
                producer: inputs.producer,
                forecast: inputs.forecast,
                time: inputs.time,
                determinism: inputs.determinism,
                supersedes: inputs.supersedes,
            };
            return Ok(Self::decode_fmt_claim_1_leaf(&wire, input)?);
        }
        let parents = inputs
            .provenance
            .parent_ids
            .iter()
            .map(|id| ctx.parent(*id))
            .collect::<Result<Vec<_>, _>>()?;
        for (id, parent) in inputs.provenance.parent_ids.iter().zip(&parents) {
            if parent.id() != *id {
                return Err(ClaimDecodeError::Unresolved {
                    what: "parent claim",
                    reference: id.as_digest().to_hex(),
                });
            }
        }
        let spec = ctx.transform(&inputs.provenance.transform)?;
        let input = DerivedClaimInput {
            world: inputs.world,
            subject: inputs.subject,
            measurand: inputs.measurand,
            family: inputs.family,
            qty: inputs.qty,
            support: inputs.support,
            additivity: inputs.additivity,
            repr: inputs.repr,
            epistemic: inputs.epistemic,
            absence: inputs.absence,
            uu: inputs.uu,
            validity: inputs.validity,
            provenance: inputs.provenance,
            producer: inputs.producer,
            forecast: inputs.forecast,
            time: inputs.time,
            determinism: inputs.determinism,
            supersedes: inputs.supersedes,
            renderer: spec.renderer,
            declared_fallback: spec.declared_fallback,
            enforce_same_basis_vintage: spec.enforce_same_basis_vintage,
            extra_confidentiality: spec.extra_confidentiality,
            transform_evidence_cap: spec.transform_evidence_cap,
        };
        let refs: Vec<&Self> = parents.iter().collect();
        Ok(Self::decode_fmt_claim_1_derived(&wire, input, &refs)?)
    }
}

fn parse_body(
    body: &[u8],
    ctx: &dyn ClaimDecodeContext,
) -> Result<(Inputs, Claimed), ClaimDecodeError> {
    let mut r = Reader { buf: body, pos: 0 };
    let domain = r.take(FMT_CLAIM_1_DOMAIN.len(), "domain")?;
    if domain != FMT_CLAIM_1_DOMAIN {
        return Err(r.malformed("domain", "not an FMT-CLAIM-1 v1 body"));
    }
    let world = r.core("world", WorldRef::decode_canonical)?;
    let subject = r.core("subject", SubjectId::decode_canonical)?;
    let measurand = r.core("measurand", MeasurandId::decode_canonical)?;
    let family = family(&mut r, ctx)?;
    let qty = QtySpec {
        quantity: r.string("qty.quantity")?,
        unit: r.string("qty.unit")?,
        basis: r.string("qty.basis")?,
        vintage: r.string("qty.vintage")?,
        pop_vintage: r.opt("qty.pop_vintage", |r| r.string("qty.pop_vintage"))?,
    };
    let support = support(&mut r, "support")?;
    let additivity = additivity(&mut r)?;
    let repr = representation(&mut r, ctx)?;
    let epistemic = epistemic(&mut r)?;
    let evidence = evidence_class(&mut r)?;
    let color = match r.u8("color")? {
        0 => Color::Black,
        1 => Color::Red,
        2 => Color::Amber,
        3 => Color::Green,
        t => return Err(r.bad_tag("color", t)),
    };
    let state = knowledge_state(&mut r)?;
    let absence = r.opt("absence", absence)?;
    let uu = r.opt("uu", uu_term)?;
    let validity = Validity {
        valid_from: r.instant("validity.valid_from")?,
        valid_to: r.instant("validity.valid_to")?,
        aoa: aoa(&mut r, "validity.aoa")?,
        domain_tag: r.string("validity.domain_tag")?,
    };
    let provenance = provenance(&mut r, ctx)?;
    let confidentiality = confidentiality(&mut r, ctx)?;
    let producer = producer(&mut r)?;
    let forecast = r.opt("forecast", |r| r.core("forecast", ForecastId::decode_canonical))?;
    let time = temporal_stamp(&mut r)?;
    let determinism = match r.u8("determinism")? {
        0 => DeterminismClass::Exact,
        1 => DeterminismClass::BitwisePortable,
        2 => DeterminismClass::DeterministicPerIsa,
        3 => DeterminismClass::ThreadVariant,
        t => return Err(r.bad_tag("determinism", t)),
    };
    let supersedes = r.opt("supersedes", |r| r.core("supersedes", ClaimId::decode_canonical))?;
    if r.pos != body.len() {
        return Err(r.malformed(
            "body",
            &format!("{} trailing byte(s) after the last field", body.len() - r.pos),
        ));
    }
    Ok((
        Inputs {
            world,
            subject,
            measurand,
            family,
            qty,
            support,
            additivity,
            repr,
            epistemic,
            absence,
            uu,
            validity,
            provenance,
            producer,
            forecast,
            time,
            determinism,
            supersedes,
        },
        Claimed {
            evidence,
            color,
            state,
            confidentiality,
        },
    ))
}

/// Byte cursor over one body. Every read is bounds-checked; failures name the field and offset.
struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

type Res<T> = Result<T, ClaimDecodeError>;

impl<'a> Reader<'a> {
    fn malformed(&self, field: &str, detail: &str) -> ClaimDecodeError {
        ClaimDecodeError::Refused(ClaimRefusal::with_field(
            ClaimRefusalCode::ForgedComputedField,
            field.to_owned(),
            format!(
                "FMT-CLAIM-1 body malformed at byte {} of {}: {detail}",
                self.pos,
                self.buf.len()
            ),
        ))
    }

    fn bad_tag(&self, field: &str, tag: u8) -> ClaimDecodeError {
        self.malformed(field, &format!("unknown tag {tag}"))
    }

    fn take(&mut self, n: usize, field: &str) -> Res<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&end| end <= self.buf.len())
            .ok_or_else(|| self.malformed(field, &format!("truncated: needs {n} more byte(s)")))?;
        let out = &self.buf[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    fn array<const N: usize>(&mut self, field: &str) -> Res<[u8; N]> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.take(N, field)?);
        Ok(out)
    }

    fn u8(&mut self, field: &str) -> Res<u8> {
        Ok(self.take(1, field)?[0])
    }

    fn u16(&mut self, field: &str) -> Res<u16> {
        Ok(u16::from_le_bytes(self.array(field)?))
    }

    fn u32(&mut self, field: &str) -> Res<u32> {
        Ok(u32::from_le_bytes(self.array(field)?))
    }

    fn u64(&mut self, field: &str) -> Res<u64> {
        Ok(u64::from_le_bytes(self.array(field)?))
    }

    fn i16(&mut self, field: &str) -> Res<i16> {
        Ok(i16::from_le_bytes(self.array(field)?))
    }

    fn i64(&mut self, field: &str) -> Res<i64> {
        Ok(i64::from_le_bytes(self.array(field)?))
    }

    fn i128(&mut self, field: &str) -> Res<i128> {
        Ok(i128::from_le_bytes(self.array(field)?))
    }

    fn f64(&mut self, field: &str) -> Res<f64> {
        Ok(f64::from_bits(self.u64(field)?))
    }

    fn instant(&mut self, field: &str) -> Res<DcInstant> {
        Ok(DcInstant::from_micros(self.i64(field)?))
    }

    fn digest(&mut self, field: &str) -> Res<Digest32> {
        Ok(Digest32::from_bytes(self.array(field)?))
    }

    fn bool(&mut self, field: &str) -> Res<bool> {
        match self.u8(field)? {
            0 => Ok(false),
            1 => Ok(true),
            t => Err(self.bad_tag(field, t)),
        }
    }

    /// A `u64` element count, refused before allocation if the rest of the body cannot hold it.
    fn count(&mut self, field: &str) -> Res<usize> {
        let n = self.u64(field)?;
        let left = (self.buf.len() - self.pos) as u64;
        if n > left {
            return Err(self.malformed(field, &format!("count {n} exceeds the {left} bytes left")));
        }
        usize::try_from(n).map_err(|_| self.malformed(field, "count overflows usize"))
    }

    /// A `u64`-length-prefixed UTF-8 string (`support::encode_str`, `rights::encode_str`).
    fn string(&mut self, field: &str) -> Res<String> {
        let n = self.count(field)?;
        let bytes = self.take(n, field)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| self.malformed(field, "string is not UTF-8"))
    }

    fn opt<T>(&mut self, field: &str, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<Option<T>> {
        match self.u8(field)? {
            0 => Ok(None),
            1 => f(self).map(Some),
            t => Err(self.bad_tag(field, t)),
        }
    }

    fn list<T>(&mut self, field: &str, mut f: impl FnMut(&mut Self) -> Res<T>) -> Res<Vec<T>> {
        let n = self.count(field)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(f(self)?);
        }
        Ok(out)
    }

    /// An S0 value through its own `decode_canonical`.
    fn core<T>(
        &mut self,
        field: &str,
        decode: impl FnOnce(&'a [u8]) -> Result<(T, &'a [u8]), IdError>,
    ) -> Res<T> {
        let input = &self.buf[self.pos..];
        let (value, rest) = decode(input).map_err(|e| self.malformed(field, &e.to_string()))?;
        self.pos += input.len() - rest.len();
        Ok(value)
    }

    /// A string-encoded S0 id (`u64` length, as `rights::encode_str` writes `DocRef.source`).
    fn minted<T, E: std::fmt::Display>(
        &mut self,
        field: &str,
        mint: impl FnOnce(&str) -> Result<T, E>,
    ) -> Res<T> {
        let s = self.string(field)?;
        mint(&s).map_err(|e| self.malformed(field, &e.to_string()))
    }
}

fn aoa(r: &mut Reader<'_>, field: &str) -> Res<AoaStatus> {
    match r.u8(field)? {
        0 => Ok(AoaStatus::Outside),
        1 => Ok(AoaStatus::NotAssessed),
        2 => Ok(AoaStatus::Inside),
        t => Err(r.bad_tag(field, t)),
    }
}

fn family(r: &mut Reader<'_>, ctx: &dyn ClaimDecodeContext) -> Res<MeasurandFamily> {
    Ok(match r.u8("family")? {
        0 => MeasurandFamily::World,
        1 => MeasurandFamily::Contract {
            rule: r.core("family.contract.rule", RuleRef::decode_canonical)?,
        },
        2 => MeasurandFamily::Counterfactual {
            branch: BranchSpec::new(
                r.string("family.counterfactual.branch_id")?,
                r.bool("family.counterfactual.crn_paired")?,
            ),
        },
        3 => MeasurandFamily::Requirement {
            edition: r.core("family.requirement.edition", EditionId::decode_canonical)?,
        },
        4 => MeasurandFamily::Effect {
            estimand: estimand(r, ctx)?,
        },
        5 => MeasurandFamily::Scenario {
            overlay: r.core("family.scenario.overlay", ScenarioId::decode_canonical)?,
            of: r.opt("family.scenario.of", |r| {
                r.core("family.scenario.of", ClaimId::decode_canonical)
            })?,
        },
        t => return Err(r.bad_tag("family", t)),
    })
}

/// Read an estimand and rebuild it from its cited assignment record: the identification the body
/// carries is never trusted (ADR-CLAIM-09); re-derivation compares the result byte for byte.
fn estimand(r: &mut Reader<'_>, ctx: &dyn ClaimDecodeContext) -> Res<InterventionalEstimand> {
    let policy = r.core("estimand.policy", PolicyRef::decode_canonical)?;
    let comparator = r.core("estimand.comparator", PolicyRef::decode_canonical)?;
    let population = support(r, "estimand.population")?;
    let assignment = r.core("estimand.assignment", AssignmentRecordRef::decode_canonical)?;
    let interference = match r.u8("estimand.interference")? {
        0 => InterferenceMap::NoneDeclared,
        1 => InterferenceMap::Cluster {
            cluster_kind: r.string("estimand.interference.cluster_kind")?,
        },
        2 => InterferenceMap::ExposureMapping {
            map_id: r.string("estimand.interference.map_id")?,
        },
        t => return Err(r.bad_tag("estimand.interference", t)),
    };
    let target = match r.u8("estimand.target")? {
        0 => PotentialOutcomeTarget::Itt,
        1 => PotentialOutcomeTarget::Ate,
        2 => PotentialOutcomeTarget::Att,
        3 => PotentialOutcomeTarget::ClusterItt {
            cluster_kind: r.string("estimand.target.cluster_kind")?,
        },
        t => return Err(r.bad_tag("estimand.target", t)),
    };
    let assumptions = r.list("estimand.assumptions", |r| {
        r.string("estimand.assumptions").map(IdentAssumption::new)
    })?;
    let estimator = r.core("estimand.estimator", EstimatorRef::decode_canonical)?;
    // The stored identification is read (to keep the cursor exact) and then discarded.
    match r.u8("estimand.identification")? {
        0 => {
            r.core("estimand.identification.model", ModelFamilyId::decode_canonical)?;
        }
        1 => {
            support(r, "estimand.identification.from")?;
            r.list("estimand.identification.conditions", |r| {
                r.string("estimand.identification.conditions")
            })?;
        }
        2 => {
            r.core("estimand.identification.trial", TrialDesignId::decode_canonical)?;
        }
        t => return Err(r.bad_tag("estimand.identification", t)),
    }
    let record = ctx.assignment_record(&assignment)?;
    if record.record_ref != assignment {
        return Err(ClaimDecodeError::Unresolved {
            what: "assignment record",
            reference: assignment.as_str().to_owned(),
        });
    }
    Ok(InterventionalEstimand::derive(
        policy,
        comparator,
        population,
        &record,
        interference,
        target,
        assumptions,
        estimator,
    )?)
}

fn support(r: &mut Reader<'_>, field: &'static str) -> Res<Support> {
    let unit = match r.u8(field)? {
        0 => SupportUnit::Space(r.core(field, SpaceId::decode_canonical)?),
        1 => SupportUnit::Section(r.core(field, SectionId::decode_canonical)?),
        2 => SupportUnit::Site(r.core(field, SiteId::decode_canonical)?),
        3 => SupportUnit::Resource(r.core(field, ResourceId::decode_canonical)?),
        4 => SupportUnit::Cluster(r.core(field, ClusterId::decode_canonical)?),
        5 => SupportUnit::Catchment(r.core(field, CatchmentDefId::decode_canonical)?),
        6 => SupportUnit::Market(r.core(field, MarketDefId::decode_canonical)?),
        7 => SupportUnit::Origin(r.core(field, OriginId::decode_canonical)?),
        8 => SupportUnit::OriginSite {
            origin: r.core(field, OriginId::decode_canonical)?,
            site: r.core(field, SiteId::decode_canonical)?,
        },
        9 => SupportUnit::BlockGroup(r.core(field, BgId::decode_canonical)?),
        10 => SupportUnit::DisseminationArea(r.core(field, DaId::decode_canonical)?),
        11 => SupportUnit::County(r.core(field, Fips::decode_canonical)?),
        12 => SupportUnit::CensusDivision(r.core(field, CdUid::decode_canonical)?),
        13 => SupportUnit::Cbsa(r.core(field, CbsaId::decode_canonical)?),
        14 => SupportUnit::Cma(r.core(field, CmaId::decode_canonical)?),
        15 => SupportUnit::State(r.core(field, StateCode::decode_canonical)?),
        16 => SupportUnit::Province(r.core(field, ProvCode::decode_canonical)?),
        17 => SupportUnit::Nation(r.core(field, Country::decode_canonical)?),
        18 => SupportUnit::Case(r.core(field, CaseId::decode_canonical)?),
        19 => SupportUnit::Decedent(r.core(field, TenantDecedentKey::decode_canonical)?),
        20 => SupportUnit::Unit(r.core(field, RemainsUnitId::decode_canonical)?),
        21 => SupportUnit::Contract(r.core(field, ContractId::decode_canonical)?),
        22 => SupportUnit::Cohort(r.core(field, CohortKey::decode_canonical)?),
        23 => SupportUnit::Trust(r.core(field, TrustId::decode_canonical)?),
        24 => SupportUnit::Operator(r.core(field, OperatorId::decode_canonical)?),
        25 => SupportUnit::NonSpatial,
        26 => SupportUnit::SealedWorld {
            family: r.core(field, FamilyDigest::decode_canonical)?,
            draw: r.core(field, DrawId::decode_canonical)?,
        },
        t => return Err(r.bad_tag(field, t)),
    };
    let time = match r.u8(field)? {
        0 => TemporalSupport::Instant,
        1 => {
            let cal = r.core(field, SiteCalendarId::decode_canonical)?;
            let days = r.i64(field)?;
            let date = CivilDate::from_unix_days(days)
                .map_err(|e| r.malformed(field, &e.to_string()))?;
            TemporalSupport::Day { cal, date }
        }
        2 => {
            let (year, week) = (r.i16(field)?, r.u8(field)?);
            TemporalSupport::MmwrWeek(
                MmwrWeek::new(year, week).map_err(|e| r.malformed(field, &e.to_string()))?,
            )
        }
        3 => TemporalSupport::SourceWeek {
            source: r.core(field, SourceId::decode_canonical)?,
            label: r.string(field)?,
        },
        4 => TemporalSupport::Month {
            year: r.i16(field)?,
            month: r.u8(field)?,
        },
        5 => TemporalSupport::Quarter {
            year: r.i16(field)?,
            quarter: r.u8(field)?,
        },
        6 => TemporalSupport::Year(r.i16(field)?),
        7 => TemporalSupport::FiscalPeriod {
            issuer: r.core(field, IssuerId::decode_canonical)?,
            period: r.core(field, PeriodId::decode_canonical)?,
        },
        8 => {
            let contract = r.core(field, ContractId::decode_canonical)?;
            let from = r.instant(field)?;
            if r.opt(field, |r| r.i64(field))?.is_some() {
                return Err(ClaimDecodeError::NotInvertible {
                    field: "support.time.contract_life",
                    detail: "an ended ContractLife is stored as its terminal instant without the \
                             ContractEnd kind (Fulfilled, Cancelled or Transferred)"
                        .to_owned(),
                });
            }
            TemporalSupport::ContractLife(ContractLife {
                contract,
                from,
                to: ContractEnd::Open,
            })
        }
        9 => TemporalSupport::Perpetual,
        t => return Err(r.bad_tag(field, t)),
    };
    let cluster = r.opt(field, |r| r.core(field, ClusterId::decode_canonical))?;
    Ok(Support::new(unit, time, cluster))
}

fn additivity(r: &mut Reader<'_>) -> Res<Additivity> {
    let f = "additivity";
    Ok(match r.u8(f)? {
        0 => Additivity::Extensive {
            by: match r.u8(f)? {
                0 => ExtBy::Count,
                1 => ExtBy::Money,
                2 => ExtBy::Duration,
                t => return Err(r.bad_tag(f, t)),
            },
        },
        1 => Additivity::Intensive {
            weight: match r.u8(f)? {
                0 => WeightKind::Deaths,
                1 => WeightKind::Cases,
                2 => WeightKind::Population,
                3 => WeightKind::Money,
                4 => WeightKind::Time,
                t => return Err(r.bad_tag(f, t)),
            },
        },
        2 => Additivity::NonAdditive {
            rule: r.opt(f, |r| r.core(f, MixRuleId::decode_canonical))?,
        },
        3 => Additivity::Quantile,
        4 => Additivity::ExpectedCount,
        t => return Err(r.bad_tag(f, t)),
    })
}

fn bound(r: &mut Reader<'_>, field: &str) -> Res<Bound> {
    match r.u8(field)? {
        0 => Ok(Bound::Unbounded),
        1 => Ok(Bound::Finite(r.f64(field)?)),
        t => Err(r.bad_tag(field, t)),
    }
}

fn claim_ids(r: &mut Reader<'_>, field: &str) -> Res<Vec<ClaimId>> {
    r.list(field, |r| r.core(field, ClaimId::decode_canonical))
}

fn representation(r: &mut Reader<'_>, ctx: &dyn ClaimDecodeContext) -> Res<Representation> {
    let f = "repr";
    let floats = |r: &mut Reader<'_>, n: usize| -> Res<Vec<f64>> {
        (0..n).map(|_| r.f64("repr.closed")).collect()
    };
    Ok(match r.u8(f)? {
        0 => Representation::Closed(match r.u8("repr.closed")? {
            0 => {
                let v = floats(r, 2)?;
                DistSpec::Normal {
                    mean: v[0],
                    std_dev: v[1],
                }
            }
            1 => {
                let v = floats(r, 2)?;
                DistSpec::LogNormal {
                    mu: v[0],
                    sigma: v[1],
                }
            }
            2 => {
                let v = floats(r, 2)?;
                DistSpec::Uniform { lo: v[0], hi: v[1] }
            }
            3 => {
                let v = floats(r, 3)?;
                DistSpec::Triangular {
                    lo: v[0],
                    mode: v[1],
                    hi: v[2],
                }
            }
            4 => DistSpec::Categorical {
                probs: r.list("repr.closed.probs", |r| r.f64("repr.closed.probs"))?,
            },
            5 => DistSpec::Dirichlet {
                alphas: r.list("repr.closed.alphas", |r| r.f64("repr.closed.alphas"))?,
            },
            t => return Err(r.bad_tag("repr.closed", t)),
        }),
        1 => Representation::Ensemble {
            space: r.core("repr.ensemble.space", RealizationSpaceId::decode_canonical)?,
            artifact: r.digest("repr.ensemble.artifact")?,
        },
        2 => Representation::Quantiles(r.list("repr.quantiles", |r| {
            Ok((r.u16("repr.quantiles")?, r.f64("repr.quantiles")?))
        })?),
        3 => Representation::Interval {
            lo: bound(r, "repr.interval.lo")?,
            hi: bound(r, "repr.interval.hi")?,
            kind: match r.u8("repr.interval.kind")? {
                0 => IntervalKind::Enclosure,
                1 => IntervalKind::Manski,
                2 => IntervalKind::Confidence {
                    level_bps: r.u16("repr.interval.kind")?,
                    procedure: r.string("repr.interval.kind")?,
                },
                3 => IntervalKind::Credible {
                    level_bps: r.u16("repr.interval.kind")?,
                },
                t => return Err(r.bad_tag("repr.interval.kind", t)),
            },
        },
        4 => Representation::Category(CodeClass::new(
            r.string("repr.category.scheme")?,
            r.string("repr.category.code")?,
        )),
        5 => {
            return Err(ClaimDecodeError::NotInvertible {
                field: "repr.projected",
                detail: "a Projected value is stored with its unit code but not the unit version"
                    .to_owned(),
            });
        }
        6 => Representation::Requirement(match r.u8("repr.requirement")? {
            0 => ReqView::Sim(match r.u8("repr.requirement.sim")? {
                0 => Tri::Met {
                    evidence: claim_ids(r, "repr.requirement.met")?,
                },
                1 => Tri::NotMet {
                    evidence: claim_ids(r, "repr.requirement.not_met")?,
                },
                2 => Tri::Indeterminate(indet_reason(r)?),
                t => return Err(r.bad_tag("repr.requirement.sim", t)),
            }),
            1 => ReqView::Evidence(match r.u8("repr.requirement.evidence")? {
                0 => EvidenceState::Current,
                1 => EvidenceState::Stale,
                2 => EvidenceState::Missing,
                3 => EvidenceState::Conflicted,
                4 => EvidenceState::NotApplicable {
                    attested: ctx.human_act(r.digest("repr.requirement.attested")?)?,
                },
                t => return Err(r.bad_tag("repr.requirement.evidence", t)),
            }),
            t => return Err(r.bad_tag("repr.requirement", t)),
        }),
        7 => {
            let raw = r.u16("repr.refused.code")?;
            let code = refusal_code(raw).ok_or_else(|| {
                r.malformed("repr.refused.code", &format!("unknown claim refusal code {raw}"))
            })?;
            let field = r.opt("repr.refused.field", |r| r.string("repr.refused.field"))?;
            let detail = r.string("repr.refused.detail")?;
            Representation::Refused(match field {
                Some(field) => ClaimRefusal::with_field(code, field, detail),
                None => ClaimRefusal::new(code, detail),
            })
        }
        t => return Err(r.bad_tag(f, t)),
    })
}

fn indet_reason(r: &mut Reader<'_>) -> Res<IndetReason> {
    const ALL: [IndetReason; 8] = [
        IndetReason::Missing,
        IndetReason::Stale,
        IndetReason::Conflicted,
        IndetReason::EditionUnverified,
        IndetReason::JurisdictionUnsupported,
        IndetReason::AwaitingHumanAct,
        IndetReason::SourceOutage,
        IndetReason::BoundStraddled,
    ];
    let t = r.u8("repr.requirement.indeterminate")?;
    ALL.into_iter()
        .find(|x| x.tag() == t)
        .ok_or_else(|| r.bad_tag("repr.requirement.indeterminate", t))
}

fn refusal_code(raw: u16) -> Option<ClaimRefusalCode> {
    use ClaimRefusalCode as C;
    [
        C::NoClaimInDomain,
        C::NotObservable,
        C::NonIdentifiable,
        C::OutsideAoa,
        C::CalibrationRequired,
        C::AssertionCannotChangeState,
        C::RedactedInput,
        C::MeasurandFamilyMix,
        C::ClaimWorldMismatch,
        C::AbsenceNotEvidence,
        C::ForgedComputedField,
        C::ConflictedSources,
        C::CrossWorldMerge,
        C::NonCanonicalScalar,
        C::ExcludedSourceT3,
        C::NoClaimWording,
        C::UnbudgetedUnknowns,
        C::IndeterminateRenderedAsNumber,
        C::NakedNumber,
        C::CategoryAsNumber,
        C::CounterfactualAsObserved,
        C::RequirementAsNumber,
        C::ObservationalAsInterventional,
    ]
    .into_iter()
    .find(|c| c.code() == raw)
}

fn epistemic(r: &mut Reader<'_>) -> Res<EpistemicStatus> {
    let tag: [u8; 18] = r.array("epistemic")?;
    let status = match tag[0] {
        0 => EpistemicStatus::KnownKnown,
        1 => EpistemicStatus::KnownUnknown(KuKind::Aleatory),
        2 => EpistemicStatus::KnownUnknown(KuKind::Parametric),
        3 => {
            const KINDS: [PrefixKind; 16] = [
                PrefixKind::Claim,
                PrefixKind::Anchor,
                PrefixKind::Evidence,
                PrefixKind::Decision,
                PrefixKind::Refusal,
                PrefixKind::Forecast,
                PrefixKind::Calibration,
                PrefixKind::Discrepancy,
                PrefixKind::Cell,
                PrefixKind::Model,
                PrefixKind::CorrelationCard,
                PrefixKind::Obligation,
                PrefixKind::Lot,
                PrefixKind::Hole,
                PrefixKind::Domain,
                PrefixKind::Scenario,
            ];
            let kind = KINDS
                .into_iter()
                .find(|k| *k as u8 == tag[1])
                .ok_or_else(|| r.bad_tag("epistemic.structural.kind", tag[1]))?;
            let mut bytes = [0u8; 16];
            bytes.copy_from_slice(&tag[2..]);
            EpistemicStatus::KnownUnknown(KuKind::Structural {
                set: HypothesisSetId(ObjectId { kind, bytes }),
            })
        }
        4 => EpistemicStatus::UnmodelledBudget,
        t => return Err(r.bad_tag("epistemic", t)),
    };
    if status.tag() != tag {
        return Err(r.malformed("epistemic", "non-canonical padding in the status tag"));
    }
    Ok(status)
}

fn evidence_class(r: &mut Reader<'_>) -> Res<EvidenceClass> {
    let f = "evidence";
    Ok(match r.u8(f)? {
        0 => EvidenceClass::Measured,
        1 => EvidenceClass::Derived,
        2 => EvidenceClass::ModelledCalibrated,
        3 => EvidenceClass::ModelledUncalibrated,
        4 => EvidenceClass::Elicited,
        5 => EvidenceClass::Transferred {
            aoa: aoa(r, "evidence.transferred.aoa")?,
        },
        6 => EvidenceClass::Assumed,
        7 => EvidenceClass::Assertion {
            source: match r.u8("evidence.assertion.source")? {
                0 => AssertionSource::Agent,
                1 => AssertionSource::Extraction,
                2 => AssertionSource::Issuer,
                3 => AssertionSource::Secondary,
                t => return Err(r.bad_tag("evidence.assertion.source", t)),
            },
        },
        t => return Err(r.bad_tag(f, t)),
    })
}

fn knowledge_state(r: &mut Reader<'_>) -> Res<KnowledgeState> {
    Ok(match r.u8("state")? {
        0 => KnowledgeState::Known,
        1 => KnowledgeState::Estimated,
        2 => KnowledgeState::Unknown,
        3 => KnowledgeState::Conflicted,
        4 => KnowledgeState::Stale,
        5 => KnowledgeState::NotObservable,
        6 => KnowledgeState::Redacted,
        7 => KnowledgeState::Indeterminate,
        8 => KnowledgeState::NotApplicable,
        t => return Err(r.bad_tag("state", t)),
    })
}

fn absence(r: &mut Reader<'_>) -> Res<AbsenceClass> {
    let f = "absence";
    Ok(match r.u8(f)? {
        0 => AbsenceClass::A0NotLooked,
        1 => AbsenceClass::A1Insensitive {
            hazard_logged: r.bool("absence.a1.hazard_logged")?,
        },
        2 => AbsenceClass::A2SensitiveNoneFound {
            q_bps: r.u16("absence.a2.q_bps")?,
            q_min_bps: r.u16("absence.a2.q_min_bps")?,
            observed_at: r.instant("absence.a2.observed_at")?,
            decay_days: r.u16("absence.a2.decay_days")?,
            register_events_since: r.u32("absence.a2.register_events_since")?,
            within_extent: r.bool("absence.a2.within_extent")?,
        },
        3 => {
            let (num, den) = (r.i128("absence.a3")?, r.i128("absence.a3")?);
            let margin = ExactRational::new(num, den)
                .map_err(|e| r.malformed("absence.a3", &e.to_string()))?;
            if margin.num() != num || margin.den() != den {
                return Err(r.malformed("absence.a3", "bound margin is not in lowest terms"));
            }
            AbsenceClass::A3SubThreshold {
                bound_margin: margin,
            }
        }
        4 => AbsenceClass::A4UnrecordedEffort,
        t => return Err(r.bad_tag(f, t)),
    })
}

fn uu_term(r: &mut Reader<'_>) -> Res<UuTerm> {
    Ok(match r.u8("uu")? {
        0 => UuTerm::ReferenceClass {
            refclass: r.minted("uu.refclass", RefClassId::parse)?,
            epsilon_bps: r.u16("uu.epsilon_bps")?,
        },
        1 => UuTerm::CatchAll {
            h0_bps: r.u16("uu.h0_bps")?,
            floor_bps: r.u16("uu.floor_bps")?,
        },
        2 => UuTerm::FlipMargin {
            margin_description: r.string("uu.margin_description")?,
        },
        3 => UuTerm::NotDecisionRelevant {
            justification: r.string("uu.justification")?,
        },
        t => return Err(r.bad_tag("uu", t)),
    })
}

fn provenance(r: &mut Reader<'_>, ctx: &dyn ClaimDecodeContext) -> Res<ProvenanceNode> {
    let parent_ids = claim_ids(r, "provenance.parents")?;
    let input_set_digest = r.opt("provenance.input_set", |r| r.digest("provenance.input_set"))?;
    let transform = r.string("provenance.transform")?;
    let act_digests = r.list("provenance.human_acts", |r| r.digest("provenance.human_acts"))?;
    let human_acts = act_digests
        .into_iter()
        .map(|d| ctx.human_act(d))
        .collect::<Result<Vec<_>, _>>()?;
    let doc_refs = r.list("provenance.doc_refs", |r| {
        let doc_id = r.string("provenance.doc_refs.doc_id")?;
        let source = r.minted("provenance.doc_refs.source", SourceId::mint)?;
        let digest = r.digest("provenance.doc_refs.digest")?;
        let days = r.i64("provenance.doc_refs.as_of")?;
        let as_of = CivilDate::from_unix_days(days)
            .map_err(|e| r.malformed("provenance.doc_refs.as_of", &e.to_string()))?;
        let lane = match r.u8("provenance.doc_refs.lane")? {
            0 => LicenceLane::CoreT0T1,
            1 => LicenceLane::OdblT1Sa,
            2 => LicenceLane::WonderSuppressed,
            3 => LicenceLane::InternalT2,
            t => return Err(r.bad_tag("provenance.doc_refs.lane", t)),
        };
        Ok(DocRef::new(doc_id, source, digest, as_of, lane))
    })?;
    let card_used = r.bool("provenance.card_used")?;
    Ok(ProvenanceNode {
        parent_ids,
        input_set_digest,
        transform,
        human_acts,
        doc_refs,
        card_used,
    })
}

fn source_rights(r: &mut Reader<'_>) -> Res<SourceRights> {
    let obligations = r.list("rights.obligations", |r| {
        Ok(match r.u8("rights.obligations")? {
            0 => LicenceObligation::Attribution {
                text: r.digest("rights.obligations.attribution")?,
            },
            1 => LicenceObligation::ShareAlike {
                licence: match r.u8("rights.obligations.share_alike")? {
                    0 => ShareAlikeLicence::Odbl10,
                    t => return Err(r.bad_tag("rights.obligations.share_alike", t)),
                },
            },
            2 => LicenceObligation::Suppression {
                rule: r.string("rights.obligations.suppression")?,
            },
            3 => LicenceObligation::NoReidentification,
            4 => LicenceObligation::NoRedistribution,
            5 => LicenceObligation::NoMarketingUse,
            6 => LicenceObligation::NoAiTraining,
            7 => LicenceObligation::AgreementTerms {
                agreement: r.digest("rights.obligations.agreement")?,
            },
            t => return Err(r.bad_tag("rights.obligations", t)),
        })
    })?;
    let purposes = r.list("rights.purposes", |r| {
        Ok(match r.u8("rights.purposes")? {
            0 => Purpose::Any,
            1 => Purpose::StatisticalReportingAnalysis,
            2 => Purpose::Calibration,
            3 => Purpose::LicensingSpotCheck,
            4 => Purpose::Declared(r.string("rights.purposes.declared")?),
            t => return Err(r.bad_tag("rights.purposes", t)),
        })
    })?;
    let export = r.list("rights.export", |r| {
        Ok(match r.u8("rights.export")? {
            0 => ExportForm::Raw,
            1 => ExportForm::ReleaseView,
            2 => ExportForm::Aggregates,
            3 => ExportForm::Moments,
            t => return Err(r.bad_tag("rights.export", t)),
        })
    })?;
    let retention = r.list("rights.retention", |r| {
        Ok(match r.u8("rights.retention")? {
            0 => RetentionRule::Indefinite,
            1 => RetentionRule::CurrentVintageOnly,
            2 => RetentionRule::UntilAgreementEnds(r.digest("rights.retention")?),
            3 => RetentionRule::ErasableOnRequest,
            t => return Err(r.bad_tag("rights.retention", t)),
        })
    })?;
    let terms = match r.u8("rights.terms")? {
        0 => TermsStatus::Confirmed(r.digest("rights.terms")?),
        1 => TermsStatus::Unconfirmed,
        2 => TermsStatus::Held {
            since: r.instant("rights.terms")?,
        },
        t => return Err(r.bad_tag("rights.terms", t)),
    };
    let lineage = r.digest("rights.lineage")?;
    let disposition = match r.u8("rights.disposition")? {
        0 => SourceDisposition::Admitted,
        1 => SourceDisposition::Excluded {
            ground: match r.u8("rights.disposition.ground")? {
                0 => ExclusionGround::PolicyForbidden {
                    reason: r.string("rights.disposition.ground")?,
                },
                1 => ExclusionGround::LicenceRequired {
                    licensor: r.string("rights.disposition.ground")?,
                },
                t => return Err(r.bad_tag("rights.disposition.ground", t)),
            },
        },
        t => return Err(r.bad_tag("rights.disposition", t)),
    };
    Ok(SourceRights {
        obligations: set(obligations),
        purposes: set(purposes),
        export: set(export),
        retention: set(retention),
        terms,
        lineage,
        disposition,
    })
}

/// Collect into a set; a duplicate or misordered element changes the re-encoded body, which
/// re-derivation then refuses (`238`).
fn set<T: Ord>(items: Vec<T>) -> BTreeSet<T> {
    items.into_iter().collect()
}

fn confidentiality(
    r: &mut Reader<'_>,
    ctx: &dyn ClaimDecodeContext,
) -> Res<ClaimConfidentiality> {
    let rights = source_rights(r)?;
    let tenants = r.list("confidentiality.tenants", |r| {
        r.core("confidentiality.tenants", TenantId::decode_canonical)
    })?;
    let sensitivity = match r.u8("confidentiality.sensitivity")? {
        0 => SensitivityTier::Public,
        1 => SensitivityTier::Internal,
        2 => SensitivityTier::Tenant,
        3 => SensitivityTier::DecedentRestricted,
        t => return Err(r.bad_tag("confidentiality.sensitivity", t)),
    };
    let wall_names = r.list("confidentiality.walls", |r| r.string("confidentiality.walls"))?;
    let walls = wall_names
        .iter()
        .map(|w| ctx.wall(w))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ClaimConfidentiality::new(
        rights,
        set(tenants),
        sensitivity,
        set(walls),
    ))
}

fn producer(r: &mut Reader<'_>) -> Res<Producer> {
    let f = "producer";
    Ok(match r.u8(f)? {
        0 => Producer::Instrument(r.core(f, SensorId::decode_canonical)?),
        1 => Producer::Register(r.core(f, RegisterRef::decode_canonical)?),
        2 => Producer::Extraction {
            tool: r.core(f, ToolRef::decode_canonical)?,
        },
        3 => Producer::Agent {
            program: r.string("producer.agent.program")?,
            model: r.string("producer.agent.model")?,
            version: r.string("producer.agent.version")?,
            session: r.core(f, SessionId::decode_canonical)?,
        },
        4 => Producer::Human {
            role: r.core(f, RoleId::decode_canonical)?,
        },
        5 => Producer::Harness,
        6 => Producer::Public {
            source: r.core(f, SourceId::decode_canonical)?,
            vintage: r.core(f, VintageRef::decode_canonical)?,
        },
        t => return Err(r.bad_tag(f, t)),
    })
}

fn temporal_stamp(r: &mut Reader<'_>) -> Res<TemporalStamp> {
    let lo = r.instant("time.valid")?;
    let hi = r.instant("time.valid")?;
    let valid = Interval::new(lo, hi).map_err(|e| r.malformed("time.valid", &e.to_string()))?;
    let collected = r.opt("time.collected", |r| r.instant("time.collected"))?;
    let available = r.instant("time.available")?;
    let cell_id = r.string("time.recorded.cell")?;
    let seq = r.u64("time.recorded.seq")?;
    let recorded_at = r.instant("time.recorded.at")?;
    let anchor_ref = r.opt("time.recorded.anchor", |r| {
        r.core("time.recorded.anchor", AnchorRef::decode_canonical)
    })?;
    let recorded = RecordRef::new(&cell_id, seq, recorded_at, anchor_ref)
        .map_err(|e| r.malformed("time.recorded", &e.to_string()))?;
    let vintage = r.opt("time.vintage", |r| r.core("time.vintage", VintageRef::decode_canonical))?;
    Ok(TemporalStamp {
        valid,
        collected,
        available,
        recorded,
        vintage,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use fdcare_core::ids::{
        AssignmentRecordRef, CaseId, Digest32, EditionId, EstimatorRef, MeasurandId, PolicyRef,
        RegisterRef, RoleId, ScenarioId, SensorId, SourceId, TenantId, TrialDesignId, VintageRef,
        WorldInstance, WorldKind,
    };
    use fdcare_core::time::{CivilDate, DcInstant, Interval, RecordRef, TemporalStamp};

    use super::*;
    use crate::claim::LeafEvidenceSource as Src;
    use crate::measurand::AssignmentMechanism;

    /// A context that verifies what these fixtures cite: producers by kind, one registered
    /// transform, parents by id, and assignment records.
    #[derive(Default)]
    struct Ctx {
        parents: BTreeMap<ClaimId, Claim>,
        records: BTreeMap<String, AssignmentRecord>,
    }

    impl ClaimDecodeContext for Ctx {
        fn leaf_source(
            &self,
            producer: &Producer,
            _provenance: &ProvenanceNode,
        ) -> Result<LeafEvidenceSource, ClaimDecodeError> {
            match producer {
                Producer::Register(_) => Ok(Src::AuthenticatedRegisterLog),
                Producer::Instrument(_) => Ok(Src::MeasuredInstrument),
                Producer::Harness => Ok(Src::UncalibratedModel),
                other => Err(ClaimDecodeError::Unresolved {
                    what: "leaf producer",
                    reference: format!("{other:?}"),
                }),
            }
        }

        fn transform(&self, transform: &str) -> Result<TransformSpec, ClaimDecodeError> {
            match transform {
                "test.max/v1" => Ok(TransformSpec {
                    enforce_same_basis_vintage: true,
                    ..TransformSpec::default()
                }),
                other => Err(ClaimDecodeError::Unresolved {
                    what: "transform",
                    reference: other.to_owned(),
                }),
            }
        }

        fn parent(&self, id: ClaimId) -> Result<Claim, ClaimDecodeError> {
            self.parents
                .get(&id)
                .cloned()
                .ok_or(ClaimDecodeError::Unresolved {
                    what: "parent claim",
                    reference: id.as_digest().to_hex(),
                })
        }

        fn assignment_record(
            &self,
            record: &AssignmentRecordRef,
        ) -> Result<AssignmentRecord, ClaimDecodeError> {
            self.records
                .get(record.as_str())
                .cloned()
                .ok_or(ClaimDecodeError::Unresolved {
                    what: "assignment record",
                    reference: record.as_str().to_owned(),
                })
        }
    }

    fn at(secs: i64) -> DcInstant {
        DcInstant::from_secs(secs).unwrap()
    }

    fn world() -> WorldRef {
        WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-codec").unwrap())
    }

    fn stamp(secs: i64, cell: &str, seq: u64) -> TemporalStamp {
        TemporalStamp {
            valid: Interval::new(at(secs), at(secs)).unwrap(),
            collected: Some(at(secs - 60)),
            available: at(secs),
            recorded: RecordRef::new(cell, seq, at(secs), None).unwrap(),
            vintage: Some(VintageRef::mint("2026-W01-codec").unwrap()),
        }
    }

    fn label(tenant: &str) -> ClaimConfidentiality {
        let mut rights = SourceRights::wonder_suppressed(
            Digest32::blake3(b"lineage"),
            Digest32::blake3(b"terms"),
            "NCHS-9",
        );
        rights
            .retention
            .insert(RetentionRule::UntilAgreementEnds(Digest32::blake3(b"agreement")));
        ClaimConfidentiality::new(
            rights,
            BTreeSet::from([TenantId::mint(tenant).unwrap()]),
            SensitivityTier::Tenant,
            BTreeSet::new(),
        )
    }

    fn leaf(value: f64, seq: u64, absence: Option<AbsenceClass>) -> LeafClaimInput {
        let mut confidentiality = label("tenant-a");
        confidentiality.rights.lineage = Digest32::blake3(&seq.to_le_bytes());
        LeafClaimInput {
            world: world(),
            subject: SubjectId::Case(CaseId::mint(seq)),
            measurand: MeasurandId::mint("codec.age").unwrap(),
            family: MeasurandFamily::World,
            qty: QtySpec::new("duration", "s", "cut-minus-captured", "2026-W01"),
            support: Support::new(
                SupportUnit::Case(CaseId::mint(seq)),
                TemporalSupport::MmwrWeek(MmwrWeek::new(2026, 1).unwrap()),
                None,
            ),
            additivity: Additivity::NonAdditive { rule: None },
            repr: Representation::Interval {
                lo: Bound::Finite(value),
                hi: Bound::Finite(value),
                kind: IntervalKind::Enclosure,
            },
            epistemic: EpistemicStatus::KnownKnown,
            source_kind: Src::AuthenticatedRegisterLog,
            absence,
            uu: None,
            validity: Validity::new(at(1_000), at(2_000), AoaStatus::Inside, "codec"),
            provenance: ProvenanceNode {
                input_set_digest: Some(Digest32::blake3(b"manifest")),
                ..ProvenanceNode::leaf(
                    "test.leaf/v1",
                    vec![],
                    vec![DocRef::new(
                        "snap-w01",
                        SourceId::mint("1.22").unwrap(),
                        Digest32::blake3(b"content"),
                        CivilDate::new(2026, 1, 3).unwrap(),
                        LicenceLane::CoreT0T1,
                    )],
                )
            },
            confidentiality,
            producer: Producer::Register(RegisterRef::mint("CELL-TAPE").unwrap()),
            forecast: None,
            time: stamp(1_500, "CELL-TAPE", seq),
            determinism: DeterminismClass::Exact,
            supersedes: None,
        }
    }

    fn derived(parents: &[&Claim], value: f64) -> Claim {
        let input = DerivedClaimInput {
            world: world(),
            subject: SubjectId::Batch(Digest32::blake3(b"batch")),
            measurand: MeasurandId::mint("codec.max-age").unwrap(),
            family: MeasurandFamily::World,
            qty: QtySpec::new("duration", "s", "cut-minus-captured", "2026-W01"),
            support: Support::new(SupportUnit::NonSpatial, TemporalSupport::Instant, None),
            additivity: Additivity::NonAdditive { rule: None },
            repr: Representation::Interval {
                lo: Bound::Finite(value),
                hi: Bound::Finite(value),
                kind: IntervalKind::Enclosure,
            },
            epistemic: EpistemicStatus::KnownKnown,
            absence: None,
            uu: Some(UuTerm::FlipMargin {
                margin_description: "a newer capture of the oldest lane".to_owned(),
            }),
            validity: Validity::new(at(1_000), at(2_000), AoaStatus::Inside, "codec"),
            provenance: ProvenanceNode::derived(vec![], "test.max/v1", vec![], vec![], false),
            producer: Producer::Harness,
            forecast: None,
            time: stamp(1_600, "CELL-CLAIM", 9),
            determinism: DeterminismClass::Exact,
            supersedes: None,
            renderer: None,
            declared_fallback: false,
            enforce_same_basis_vintage: true,
            extra_confidentiality: None,
            transform_evidence_cap: None,
        };
        Claim::derive(input, parents).unwrap()
    }

    /// Two register leaves (one an A2 absence), a third leaf under another tenant with an A3
    /// mark, and a derived max over all three, through the real `derive_leaf`/`derive` paths.
    fn fixture() -> (Ctx, Vec<Claim>) {
        let a = Claim::derive_leaf(leaf(0.0, 1, None)).unwrap();
        let b = Claim::derive_leaf(leaf(
            8_600_000.0,
            2,
            Some(AbsenceClass::A2SensitiveNoneFound {
                q_bps: 10_000,
                q_min_bps: 9_000,
                observed_at: at(1_400),
                decay_days: 90,
                register_events_since: 0,
                within_extent: true,
            }),
        ))
        .unwrap();
        let mut c_in = leaf(42.0, 3, None);
        c_in.confidentiality = label("tenant-b");
        c_in.absence = Some(AbsenceClass::A3SubThreshold {
            bound_margin: ExactRational::new(1, 2).unwrap(),
        });
        let c = Claim::derive_leaf(c_in).unwrap();
        let mut parents = [&a, &b, &c];
        parents.sort_by_key(|p| p.id());
        let d = derived(&parents, 8_600_000.0);
        let mut ctx = Ctx::default();
        for p in [&a, &b, &c] {
            ctx.parents.insert(p.id(), p.clone());
        }
        (ctx, vec![a, b, c, d])
    }

    fn code(e: &ClaimDecodeError) -> (u16, Option<String>) {
        match e {
            ClaimDecodeError::Refused(r) => (r.code(), r.field().map(str::to_owned)),
            other => panic!("expected a refusal, got {other}"),
        }
    }

    #[test]
    fn round_trips_leaf_absence_and_derived_claims_to_the_same_claim_and_id() {
        let (ctx, claims) = fixture();
        for claim in &claims {
            let body = claim.canonical_body_bytes();
            let decoded = Claim::decode_fmt_claim_1(&body, &ctx).unwrap();
            assert_eq!(&decoded, claim);
            assert_eq!(decoded.id(), ClaimId::from_digest(Digest32::blake3(&body)));
        }
        assert_eq!(claims[3].provenance().parent_ids.len(), 3);
        assert_eq!(claims[3].evidence(), EvidenceClass::Derived);
        assert_eq!(claims[1].state(), KnowledgeState::Estimated);
        // The derived label joins both tenants (NL-7).
        assert_eq!(claims[3].confidentiality().tenants.len(), 2);
    }

    #[test]
    fn every_parent_order_derives_the_same_claim_and_each_round_trips() {
        // Three parents with distinct lineages (the pairwise lineage join is not associative),
        // derived in all six argument orders: one id, one label, and every result re-derives.
        let (ctx, claims) = fixture();
        let [a, b, c] = [&claims[0], &claims[1], &claims[2]];
        let lineages: BTreeSet<Digest32> =
            [a, b, c].iter().map(|p| p.confidentiality().rights.lineage).collect();
        assert_eq!(lineages.len(), 3);
        let orders = [[a, b, c], [a, c, b], [b, a, c], [b, c, a], [c, a, b], [c, b, a]];
        for order in orders {
            let d = derived(&order, 8_600_000.0);
            assert_eq!(d.id(), claims[3].id());
            assert_eq!(d.confidentiality(), claims[3].confidentiality());
            let decoded = Claim::decode_fmt_claim_1(&d.canonical_body_bytes(), &ctx).unwrap();
            assert_eq!(decoded, d);
        }
        // A parent passed twice counts once, as the body's deduplicated parent ids record it.
        assert_eq!(derived(&[c, a, b, a], 8_600_000.0).id(), claims[3].id());
    }

    #[test]
    fn round_trips_an_effect_claim_rebuilt_from_its_assignment_record() {
        let record = AssignmentRecord {
            record_ref: AssignmentRecordRef::mint("assign-pilot-1").unwrap(),
            mechanism: AssignmentMechanism::RandomizedTrial {
                trial: TrialDesignId::mint("trial-1").unwrap(),
            },
        };
        let estimand = InterventionalEstimand::derive(
            PolicyRef::mint("policy-a").unwrap(),
            PolicyRef::mint("policy-b").unwrap(),
            Support::new(SupportUnit::NonSpatial, TemporalSupport::Year(2026), None),
            &record,
            InterferenceMap::Cluster {
                cluster_kind: "site".to_owned(),
            },
            PotentialOutcomeTarget::Itt,
            vec![IdentAssumption::new("sutva-within-site")],
            EstimatorRef::mint("est-diff-means").unwrap(),
        )
        .unwrap();
        let mut input = leaf(1.5, 7, None);
        input.family = MeasurandFamily::Effect { estimand };
        input.repr = Representation::Quantiles(vec![(500, 1.0), (5_000, 1.5), (9_500, 2.0)]);
        input.producer = Producer::Instrument(SensorId::mint("probe-1").unwrap());
        input.uu = Some(UuTerm::CatchAll {
            h0_bps: 500,
            floor_bps: 100,
        });
        let claim = Claim::derive_leaf(input).unwrap();
        let mut ctx = Ctx::default();
        let body = claim.canonical_body_bytes();
        // Without the record the identification cannot be re-derived.
        assert!(matches!(
            Claim::decode_fmt_claim_1(&body, &ctx),
            Err(ClaimDecodeError::Unresolved {
                what: "assignment record",
                ..
            })
        ));
        // A record with a weaker mechanism re-derives a different identification: forged.
        ctx.records.insert(
            "assign-pilot-1".to_owned(),
            AssignmentRecord {
                record_ref: record.record_ref.clone(),
                mechanism: AssignmentMechanism::SimulatedModel {
                    model: ModelFamilyId::mint("model-1").unwrap(),
                },
            },
        );
        assert_eq!(code(&Claim::decode_fmt_claim_1(&body, &ctx).unwrap_err()).0, 238);
        ctx.records.insert("assign-pilot-1".to_owned(), record);
        assert_eq!(Claim::decode_fmt_claim_1(&body, &ctx).unwrap(), claim);
    }

    #[test]
    fn round_trips_requirement_scenario_category_and_closed_representations() {
        let ctx = Ctx::default();
        let mut req = leaf(0.0, 11, None);
        req.family = MeasurandFamily::Requirement {
            edition: EditionId::mint("tx-synthetic-2026").unwrap(),
        };
        req.repr = Representation::Requirement(ReqView::Sim(Tri::Indeterminate(
            IndetReason::BoundStraddled,
        )));
        let mut scen = leaf(0.0, 12, None);
        scen.family = MeasurandFamily::Scenario {
            overlay: ScenarioId::mint("overlay-1").unwrap(),
            of: Some(ClaimId::from_digest(Digest32::blake3(b"factual"))),
        };
        scen.repr = Representation::Closed(DistSpec::Triangular {
            lo: 1.0,
            mode: 2.0,
            hi: 4.0,
        });
        scen.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
        let mut cat = leaf(0.0, 13, None);
        cat.repr = Representation::Category(CodeClass::new("lane-state", "Stale"));
        cat.uu = Some(UuTerm::NotDecisionRelevant {
            justification: "register fact".to_owned(),
        });
        cat.support = Support::new(
            SupportUnit::Nation(Country::Ca),
            TemporalSupport::SourceWeek {
                source: SourceId::mint("1.22").unwrap(),
                label: "2026-W01".to_owned(),
            },
            None,
        );
        for input in [req, scen, cat] {
            let claim = Claim::derive_leaf(input).unwrap();
            let decoded = Claim::decode_fmt_claim_1(&claim.canonical_body_bytes(), &ctx).unwrap();
            assert_eq!(decoded, claim);
        }
    }

    #[test]
    fn every_truncation_and_any_trailing_byte_refuses_238() {
        let (ctx, claims) = fixture();
        for claim in &claims {
            let body = claim.canonical_body_bytes();
            for len in 0..body.len() {
                let err = Claim::decode_fmt_claim_1(&body[..len], &ctx).unwrap_err();
                assert_eq!(code(&err).0, 238, "prefix of {len}/{} bytes", body.len());
            }
            for extra in [0u8, 1, 0xff] {
                let mut long = body.clone();
                long.push(extra);
                let err = Claim::decode_fmt_claim_1(&long, &ctx).unwrap_err();
                assert_eq!(code(&err), (238, Some("body".to_owned())));
            }
        }
    }

    #[test]
    fn forged_evidence_colour_state_or_label_refuses_238_naming_the_field() {
        let (ctx, claims) = fixture();
        let [leaf_a, _, _, derived] = claims.as_slice() else {
            unreachable!()
        };
        type Forge = Box<dyn Fn(&mut Claim)>;
        let cases: Vec<(&Claim, &str, Forge)> = vec![
            (leaf_a, "evidence", Box::new(|c| c.evidence = EvidenceClass::Derived)),
            (derived, "evidence", Box::new(|c| c.evidence = EvidenceClass::Measured)),
            (leaf_a, "color", Box::new(|c| c.color = Color::Amber)),
            (derived, "color", Box::new(|c| c.color = Color::Black)),
            (leaf_a, "state", Box::new(|c| c.state = KnowledgeState::Estimated)),
            (derived, "state", Box::new(|c| c.state = KnowledgeState::Unknown)),
            // A weaker label than the parents' join (one tenant dropped) fails NL-7.
            (
                derived,
                "confidentiality",
                Box::new(|c| c.confidentiality = label("tenant-a")),
            ),
            // A stricter label dominates the join but is still not the derived body.
            (
                derived,
                "id",
                Box::new(|c| {
                    c.confidentiality
                        .rights
                        .obligations
                        .insert(LicenceObligation::NoAiTraining);
                }),
            ),
        ];
        for (claim, field, forge) in cases {
            let mut forged = claim.clone();
            forge(&mut forged);
            let body = forged.canonical_body_bytes();
            assert_ne!(body, claim.canonical_body_bytes());
            let err = Claim::decode_fmt_claim_1(&body, &ctx).unwrap_err();
            assert_eq!(code(&err), (238, Some(field.to_owned())), "forged {field}");
        }
    }

    #[test]
    fn bad_domain_oversized_counts_and_unresolved_references_refuse() {
        let (mut ctx, claims) = fixture();
        let mut bad = claims[0].canonical_body_bytes();
        bad[0] ^= 0x20;
        let err = Claim::decode_fmt_claim_1(&bad, &ctx).unwrap_err();
        assert_eq!(code(&err), (238, Some("domain".to_owned())));
        // A count far beyond the body is refused before any allocation.
        let mut huge = claims[0].canonical_body_bytes();
        let qty_at = huge
            .windows(8)
            .position(|w| w == 8u64.to_le_bytes())
            .expect("the 8-byte `duration` length prefix");
        huge[qty_at..qty_at + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(code(&Claim::decode_fmt_claim_1(&huge, &ctx).unwrap_err()).0, 238);
        // A derived body whose parent is not resolvable is unresolved, never accepted.
        let derived = claims[3].canonical_body_bytes();
        ctx.parents.clear();
        assert!(matches!(
            Claim::decode_fmt_claim_1(&derived, &ctx),
            Err(ClaimDecodeError::Unresolved {
                what: "parent claim",
                ..
            })
        ));
        // A leaf whose producer the context cannot verify is unresolved.
        let mut human = claims[0].clone();
        human.producer = Producer::Human {
            role: RoleId::mint("director").unwrap(),
        };
        assert!(matches!(
            Claim::decode_fmt_claim_1(&human.canonical_body_bytes(), &ctx),
            Err(ClaimDecodeError::Unresolved {
                what: "leaf producer",
                ..
            })
        ));
    }
}
