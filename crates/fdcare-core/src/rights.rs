//! Composite `SourceRights`, `LicenceLane`, `LineageNode`, `CrossingContract`,
//! `VerificationStatus`, `WonderCell`, `DocRef`, `AccessState`, `FreshnessState`, and
//! licence/disposition lattice (plan §7.4, §12.4, §13.4, §32.4; shared S0 types consumed
//! by `fdcare-claim`, `fdcare-ledger`, and `fdcare-ingest`).
//!
//! # Layer law (S0)
//!
//! Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, stable `1.100` compatible.
//! Pure data types and canonical encodings (BD-009). BD-036 adds [`firewall`]:
//! `storage_lane(label, shape)`, the lane × sink guard functions (one condition, one code) and the
//! GATE-DATA-01 arm-A evaluator. BD-223 adds [`label_classes`] (App. F.2's twelve label classes,
//! arms B and C) and [`lineage`] (FMT-LINEAGE-1 classification, `266`/`267`, Overture routing,
//! arm D); still pure functions, no I/O. fdc-97uu freezes the two §32.4 formats these types carry:
//! [`LineageNode::decode_canonical`] is the `FMT-LINEAGE-1` binary decoder next to its encoder, and
//! [`terms`] is the `FMT-TERMS-1` strict-TOML `TermsRow` codec.

use std::collections::BTreeSet;
use std::fmt;

use crate::count::CountCell;
use crate::ids::{Digest32, PolicyRef, SourceId};
use crate::kernelctl::DeterminismClass;
use crate::time::{CivilDate, DcInstant};

pub mod assetbase;
pub mod closure;
pub mod firewall;
pub mod issuer_mirror;
pub mod label_classes;
pub mod lineage;
#[doc(hidden)]
pub mod native_delimited;
pub mod native_wonder;
pub mod native_statcan;
pub mod vintage;
pub mod source_manifest;
pub mod terms;

pub use firewall::{
    DistributionPolicy, FirewallRefusal, FirewallVerdict, Flow, FlowCheck, LaneLabel, Sensitivity,
    StoragePlacement, evaluate_flow, storage_lane,
};

/// Derived storage lane for source bytes (plan §32.4, ADR-DATA-01).
///
/// The lane is derived from composite [`SourceRights`] and sensitivity, never set directly.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LicenceLane {
    CoreT0T1,
    OdblT1Sa,
    WonderSuppressed,
    InternalT2,
}

impl LicenceLane {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CoreT0T1 => "CoreT0T1",
            Self::OdblT1Sa => "OdblT1Sa",
            Self::WonderSuppressed => "WonderSuppressed",
            Self::InternalT2 => "InternalT2",
        }
    }

    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::CoreT0T1 => 0,
            Self::OdblT1Sa => 1,
            Self::WonderSuppressed => 2,
            Self::InternalT2 => 3,
        }
    }
}

/// Share-alike licence family (plan §32.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ShareAlikeLicence {
    Odbl10,
}

impl ShareAlikeLicence {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Odbl10 => 0,
        }
    }
}

/// Individual binding licence/terms obligation (plan §32.4, NL-14).
///
/// Obligations form a set that joins strictly by **union**: once present on any input,
/// an obligation never disappears on a derivative without a dated human ruling.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LicenceObligation {
    Attribution { text: Digest32 },
    ShareAlike { licence: ShareAlikeLicence },
    Suppression { rule: String },
    NoReidentification,
    NoRedistribution,
    NoMarketingUse,
    NoAiTraining,
    AgreementTerms { agreement: Digest32 },
}

impl LicenceObligation {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Attribution { text } => {
                out.push(0);
                out.extend_from_slice(text.as_bytes());
            }
            Self::ShareAlike { licence } => {
                out.push(1);
                out.push(licence.tag());
            }
            Self::Suppression { rule } => {
                out.push(2);
                encode_str(rule, out);
            }
            Self::NoReidentification => out.push(3),
            Self::NoRedistribution => out.push(4),
            Self::NoMarketingUse => out.push(5),
            Self::NoAiTraining => out.push(6),
            Self::AgreementTerms { agreement } => {
                out.push(7);
                out.extend_from_slice(agreement.as_bytes());
            }
        }
    }
}

/// Permitted processing purpose (plan §32.4). Joins by **intersection** (`Any` is identity).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Purpose {
    Any,
    StatisticalReportingAnalysis,
    Calibration,
    LicensingSpotCheck,
    Declared(String),
}

impl Purpose {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Any => out.push(0),
            Self::StatisticalReportingAnalysis => out.push(1),
            Self::Calibration => out.push(2),
            Self::LicensingSpotCheck => out.push(3),
            Self::Declared(id) => {
                out.push(4);
                encode_str(id, out);
            }
        }
    }
}

/// Permitted export form (plan §32.4). Joins by **intersection** (`∅` = nothing leaves).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ExportForm {
    Raw,
    ReleaseView,
    Aggregates,
    Moments,
}

impl ExportForm {
    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Raw => 0,
            Self::ReleaseView => 1,
            Self::Aggregates => 2,
            Self::Moments => 3,
        }
    }
}

/// Data retention obligation (plan §32.4). Joins by **union** (every constraint binds).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RetentionRule {
    Indefinite,
    CurrentVintageOnly,
    UntilAgreementEnds(Digest32),
    ErasableOnRequest,
}

impl RetentionRule {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Indefinite => out.push(0),
            Self::CurrentVintageOnly => out.push(1),
            Self::UntilAgreementEnds(d) => {
                out.push(2);
                out.extend_from_slice(d.as_bytes());
            }
            Self::ErasableOnRequest => out.push(3),
        }
    }
}

/// Terms confirmation status (plan §32.4).
///
/// Join: `Confirmed` only if every input is `Confirmed`; `Held` dominates `Unconfirmed`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TermsStatus {
    Confirmed(Digest32),
    Unconfirmed,
    Held { since: DcInstant },
}

impl TermsStatus {
    #[must_use]
    pub fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Held { since: a }, Self::Held { since: b }) => Self::Held { since: a.min(b) },
            (Self::Held { since }, _) | (_, Self::Held { since }) => Self::Held { since },
            (Self::Unconfirmed, _) | (_, Self::Unconfirmed) => Self::Unconfirmed,
            (Self::Confirmed(a), Self::Confirmed(b)) => {
                if a == b {
                    Self::Confirmed(a)
                } else {
                    let mut buf = Vec::with_capacity(72);
                    buf.extend_from_slice(b"fdcare:terms:join:v1\0");
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    buf.extend_from_slice(lo.as_bytes());
                    buf.extend_from_slice(hi.as_bytes());
                    Self::Confirmed(Digest32::blake3(&buf))
                }
            }
        }
    }

    #[must_use]
    const fn restriction_rank(self) -> u8 {
        match self {
            Self::Confirmed(_) => 0,
            Self::Unconfirmed => 1,
            Self::Held { .. } => 2,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Confirmed(d) => {
                out.push(0);
                out.extend_from_slice(d.as_bytes());
            }
            Self::Unconfirmed => out.push(1),
            Self::Held { since } => {
                out.push(2);
                out.extend_from_slice(&since.as_micros().to_le_bytes());
            }
        }
    }
}

/// Ground for excluding a T3 / forbidden source (plan §32.4, refusal `257`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ExclusionGround {
    PolicyForbidden { reason: String },
    LicenceRequired { licensor: String },
}

impl ExclusionGround {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::PolicyForbidden { reason } => {
                out.push(0);
                encode_str(reason, out);
            }
            Self::LicenceRequired { licensor } => {
                out.push(1);
                encode_str(licensor, out);
            }
        }
    }
}

/// Source admission vs T3 exclusion disposition (plan §32.4; policy, not licence).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SourceDisposition {
    Admitted,
    Excluded { ground: ExclusionGround },
}

impl SourceDisposition {
    #[must_use]
    pub const fn is_excluded(&self) -> bool {
        matches!(self, Self::Excluded { .. })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Admitted => out.push(0),
            Self::Excluded { ground } => {
                out.push(1);
                ground.encode_canonical(out);
            }
        }
    }
}

/// Composite source rights lattice element carried in `Confidentiality` (plan §7.4, §32.4, NL-14).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SourceRights {
    pub obligations: BTreeSet<LicenceObligation>,
    pub purposes: BTreeSet<Purpose>,
    pub export: BTreeSet<ExportForm>,
    pub retention: BTreeSet<RetentionRule>,
    pub terms: TermsStatus,
    pub lineage: Digest32,
    pub disposition: SourceDisposition,
}

/// OPEN-DATA-3, lead ruling 25. Admitted for internal use only.
pub const THC_SOURCE_ID: &str = "4.14";

// Bind the project's internal-use restriction in the existing obligation
// vocabulary. This identifies the ruling and grants no publisher licence.
fn thc_restriction() -> LicenceObligation {
    LicenceObligation::AgreementTerms {
        agreement: Digest32::blake3(b"fdcare:OPEN-DATA-3:4.14:T1-internal:export-unconfirmed:v1"),
    }
}

impl SourceRights {
    /// Apply the source floor before signing or persisting a fresh capture.
    /// Internal terms and drift checks are independent and remain mandatory.
    #[must_use]
    pub fn for_source(mut self, source_id: &str) -> Self {
        if source_id == THC_SOURCE_ID {
            self.export.clear();
            self.obligations.insert(thc_restriction());
        }
        self
    }

    /// True even for a derivation that no longer carries the original source id.
    #[must_use]
    pub fn has_unconfirmed_export_terms(&self) -> bool {
        !self.obligations.is_empty() && self.obligations.contains(&thc_restriction())
    }

    /// Verify the submitted label as-is. Never repair untrusted bytes on read.
    #[must_use]
    pub fn respects_source_terms(&self, source_id: &str) -> bool {
        if self.has_unconfirmed_export_terms() {
            self.export.is_empty()
        } else {
            source_id != THC_SOURCE_ID
        }
    }

    /// Bottom public T0/T1 rights with `Purpose::Any` and confirmed terms.
    #[must_use]
    pub fn public_core(lineage: Digest32, terms_digest: Digest32) -> Self {
        let mut purposes = BTreeSet::new();
        purposes.insert(Purpose::Any);
        let mut export = BTreeSet::new();
        export.insert(ExportForm::Raw);
        export.insert(ExportForm::ReleaseView);
        export.insert(ExportForm::Aggregates);
        export.insert(ExportForm::Moments);
        Self {
            obligations: BTreeSet::new(),
            purposes,
            export,
            retention: BTreeSet::new(),
            terms: TermsStatus::Confirmed(terms_digest),
            lineage,
            disposition: SourceDisposition::Admitted,
        }
    }

    /// WONDER suppressed sub-national count rights (`Suppression` + `NoReidentification`, NL-14).
    #[must_use]
    pub fn wonder_suppressed(
        lineage: Digest32,
        terms_digest: Digest32,
        suppression_rule: &str,
    ) -> Self {
        let mut obligations = BTreeSet::new();
        obligations.insert(LicenceObligation::Suppression {
            rule: suppression_rule.to_string(),
        });
        obligations.insert(LicenceObligation::NoReidentification);
        let mut purposes = BTreeSet::new();
        purposes.insert(Purpose::StatisticalReportingAnalysis);
        let mut export = BTreeSet::new();
        export.insert(ExportForm::ReleaseView);
        Self {
            obligations,
            purposes,
            export,
            retention: BTreeSet::new(),
            terms: TermsStatus::Confirmed(terms_digest),
            lineage,
            disposition: SourceDisposition::Admitted,
        }
    }

    /// ODbL 1.0 share-alike rights (`ShareAlike(Odbl10)` + `Attribution`, NL-14).
    #[must_use]
    pub fn odbl_t1_sa(lineage: Digest32, terms_digest: Digest32, attribution: Digest32) -> Self {
        let mut obligations = BTreeSet::new();
        obligations.insert(LicenceObligation::ShareAlike {
            licence: ShareAlikeLicence::Odbl10,
        });
        obligations.insert(LicenceObligation::Attribution { text: attribution });
        let mut purposes = BTreeSet::new();
        purposes.insert(Purpose::Any);
        let mut export = BTreeSet::new();
        export.insert(ExportForm::ReleaseView);
        export.insert(ExportForm::Aggregates);
        Self {
            obligations,
            purposes,
            export,
            retention: BTreeSet::new(),
            terms: TermsStatus::Confirmed(terms_digest),
            lineage,
            disposition: SourceDisposition::Admitted,
        }
    }

    /// A T2 source, kept internal (rights class R-08): aggregate moments may leave, for calibration
    /// and licensing spot checks, and nothing may be redistributed.
    #[must_use]
    pub fn internal_t2(lineage: Digest32, terms_digest: Digest32) -> Self {
        Self {
            obligations: BTreeSet::from([LicenceObligation::NoRedistribution]),
            purposes: BTreeSet::from([Purpose::Calibration, Purpose::LicensingSpotCheck]),
            export: BTreeSet::from([ExportForm::Moments]),
            ..Self::public_core(lineage, terms_digest)
        }
    }

    /// T3 / policy-excluded source rights (refused `257` before entering any lane or claim).
    #[must_use]
    pub fn excluded_t3(lineage: Digest32, reason: &str) -> Self {
        let mut obligations = BTreeSet::new();
        obligations.insert(LicenceObligation::NoRedistribution);
        Self {
            obligations,
            purposes: BTreeSet::new(),
            export: BTreeSet::new(),
            retention: BTreeSet::new(),
            terms: TermsStatus::Unconfirmed,
            lineage,
            disposition: SourceDisposition::Excluded {
                ground: ExclusionGround::PolicyForbidden {
                    reason: reason.to_string(),
                },
            },
        }
    }

    /// Componentwise least-upper-bound join (`ADR-DATA-06`, NL-7, NL-14):
    /// - obligations: union (never drops)
    /// - purposes: intersection (`Purpose::Any` is identity)
    /// - export: intersection (only forms allowed by BOTH inputs survive)
    /// - retention: union (every constraint binds)
    /// - terms: `Confirmed` iff both confirmed
    /// - disposition: `Excluded` absorbs `Admitted`
    #[must_use]
    pub fn join(&self, other: &Self) -> Self {
        let obligations: BTreeSet<LicenceObligation> = self
            .obligations
            .union(&other.obligations)
            .cloned()
            .collect();
        let purposes = join_purposes(&self.purposes, &other.purposes);
        let export: BTreeSet<ExportForm> =
            self.export.intersection(&other.export).copied().collect();
        let retention: BTreeSet<RetentionRule> =
            self.retention.union(&other.retention).cloned().collect();
        let terms = self.terms.join(other.terms);
        let disposition = match (&self.disposition, &other.disposition) {
            (SourceDisposition::Excluded { ground }, _)
            | (_, SourceDisposition::Excluded { ground }) => SourceDisposition::Excluded {
                ground: ground.clone(),
            },
            (SourceDisposition::Admitted, SourceDisposition::Admitted) => {
                SourceDisposition::Admitted
            }
        };
        let lineage = if self.lineage == other.lineage {
            self.lineage
        } else {
            let mut buf = Vec::with_capacity(88);
            buf.extend_from_slice(b"fdcare:rights:lineage:v1\0");
            let (lo, hi) = if self.lineage <= other.lineage {
                (self.lineage, other.lineage)
            } else {
                (other.lineage, self.lineage)
            };
            buf.extend_from_slice(lo.as_bytes());
            buf.extend_from_slice(hi.as_bytes());
            Digest32::blake3(&buf)
        };
        Self {
            obligations,
            purposes,
            export,
            retention,
            terms,
            lineage,
            disposition,
        }
    }

    /// Return `true` iff `self` is at least as restrictive as `other` (`self >= other`, NL-7/NL-14).
    #[must_use]
    pub fn dominates(&self, other: &Self) -> bool {
        // Obligations and retention only grow.
        if !other.obligations.is_subset(&self.obligations) {
            return false;
        }
        if !other.retention.is_subset(&self.retention) {
            return false;
        }
        // Export forms only shrink.
        if !self.export.is_subset(&other.export) {
            return false;
        }
        // Purposes only shrink (`Any` is top/identity of intersection).
        let other_has_any = other.purposes.contains(&Purpose::Any);
        let self_has_any = self.purposes.contains(&Purpose::Any);
        if !other_has_any && (self_has_any || !self.purposes.is_subset(&other.purposes)) {
            return false;
        }
        // Terms status never weakens.
        if self.terms.restriction_rank() < other.terms.restriction_rank() {
            return false;
        }
        // Excluded never upgrades to Admitted.
        if other.disposition.is_excluded() && !self.disposition.is_excluded() {
            return false;
        }
        true
    }

    /// Derive the storage lane per plan §32.4 (`None` if source is T3 `Excluded`, refusal `257`).
    #[must_use]
    pub fn derived_lane(
        &self,
        is_internal_or_above: bool,
        is_count_table: bool,
    ) -> Option<LicenceLane> {
        if self.disposition.is_excluded() {
            return None;
        }
        let has_suppression = self
            .obligations
            .iter()
            .any(|o| matches!(o, LicenceObligation::Suppression { .. }));
        let has_share_alike = self
            .obligations
            .iter()
            .any(|o| matches!(o, LicenceObligation::ShareAlike { .. }));
        if has_suppression && is_count_table {
            Some(LicenceLane::WonderSuppressed)
        } else if is_internal_or_above {
            Some(LicenceLane::InternalT2)
        } else if has_share_alike {
            Some(LicenceLane::OdblT1Sa)
        } else {
            Some(LicenceLane::CoreT0T1)
        }
    }

    /// Canonical binary serialization for `FMT-CLAIM-1` hashing.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(self.obligations.len() as u64).to_le_bytes());
        for o in &self.obligations {
            o.encode_canonical(out);
        }
        out.extend_from_slice(&(self.purposes.len() as u64).to_le_bytes());
        for p in &self.purposes {
            p.encode_canonical(out);
        }
        out.extend_from_slice(&(self.export.len() as u64).to_le_bytes());
        for e in &self.export {
            out.push(e.tag());
        }
        out.extend_from_slice(&(self.retention.len() as u64).to_le_bytes());
        for r in &self.retention {
            r.encode_canonical(out);
        }
        self.terms.encode_canonical(out);
        out.extend_from_slice(self.lineage.as_bytes());
        self.disposition.encode_canonical(out);
    }
}

fn join_purposes(a: &BTreeSet<Purpose>, b: &BTreeSet<Purpose>) -> BTreeSet<Purpose> {
    let a_any = a.contains(&Purpose::Any);
    let b_any = b.contains(&Purpose::Any);
    match (a_any, b_any) {
        (true, true) => {
            let mut s = BTreeSet::new();
            s.insert(Purpose::Any);
            s
        }
        (true, false) => b.clone(),
        (false, true) => a.clone(),
        (false, false) => a.intersection(b).cloned().collect(),
    }
}

/// Content-addressed primary document reference carried in `Claim` provenance (§7.4, §12.4, §32).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DocRef {
    pub doc_id: String,
    pub source: SourceId,
    pub digest: Digest32,
    pub as_of: CivilDate,
    pub lane: LicenceLane,
}

impl DocRef {
    #[must_use]
    pub fn new(
        doc_id: impl Into<String>,
        source: SourceId,
        digest: Digest32,
        as_of: CivilDate,
        lane: LicenceLane,
    ) -> Self {
        Self {
            doc_id: doc_id.into(),
            source,
            digest,
            as_of,
            lane,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.doc_id, out);
        encode_str(self.source.as_str(), out);
        out.extend_from_slice(self.digest.as_bytes());
        out.extend_from_slice(&self.as_of.to_unix_days().to_le_bytes());
        out.push(self.lane.tag());
    }
}

impl fmt::Display for DocRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DocRef({}@{}[{}]:{})",
            self.doc_id,
            self.source.as_str(),
            self.as_of,
            self.digest.to_hex()
        )
    }
}

/// Content-addressed lineage root reference (`FMT-LINEAGE-1`, plan §32.4).
pub type LineageRef = Digest32;

/// Data freshness state of a public source lane (plan §32.4 → §10 `LaneState`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FreshnessState {
    Current,
    MonthlyBatchPending,
    Stale { silent_days: u32 },
}

impl FreshnessState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Current => "Current",
            Self::MonthlyBatchPending => "MonthlyBatchPending",
            Self::Stale { .. } => "Stale",
        }
    }

    #[must_use]
    pub const fn is_stale(self) -> bool {
        matches!(self, Self::Stale { .. })
    }

    #[must_use]
    pub const fn silent_days(self) -> Option<u32> {
        match self {
            Self::Stale { silent_days } => Some(silent_days),
            Self::Current | Self::MonthlyBatchPending => None,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Current => out.push(0),
            Self::MonthlyBatchPending => out.push(1),
            Self::Stale { silent_days } => {
                out.push(2);
                out.extend_from_slice(&silent_days.to_le_bytes());
            }
        }
    }
}

/// Source access classification (plan §13.4, §32.4, ADR-ATLAS-08).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AccessState {
    BulkDownload,
    PublicIndividualDocument,
    PublicOnRequest,
    OperatorControlled,
    Licensed,
    RestrictedPartner,
    NotCollected,
    UnknownAvailability,
    Forbidden { policy: PolicyRef },
}

impl AccessState {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BulkDownload => "BulkDownload",
            Self::PublicIndividualDocument => "PublicIndividualDocument",
            Self::PublicOnRequest => "PublicOnRequest",
            Self::OperatorControlled => "OperatorControlled",
            Self::Licensed => "Licensed",
            Self::RestrictedPartner => "RestrictedPartner",
            Self::NotCollected => "NotCollected",
            Self::UnknownAvailability => "UnknownAvailability",
            Self::Forbidden { .. } => "Forbidden",
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::BulkDownload => out.push(0),
            Self::PublicIndividualDocument => out.push(1),
            Self::PublicOnRequest => out.push(2),
            Self::OperatorControlled => out.push(3),
            Self::Licensed => out.push(4),
            Self::RestrictedPartner => out.push(5),
            Self::NotCollected => out.push(6),
            Self::UnknownAvailability => out.push(7),
            Self::Forbidden { policy } => {
                out.push(8);
                encode_str(policy.as_str(), out);
            }
        }
    }
}

/// Opaque identifier of a §13.4 `AcquisitionOpportunity` answered by a pull (`ADR-DATA-11`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AcquisitionId(String);

impl AcquisitionId {
    /// Validate and construct an `AcquisitionId` (non-empty printable ASCII without whitespace).
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.len() > 128
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
        {
            return Err("invalid AcquisitionId (must be 1..=128 ASCII [A-Za-z0-9-_.:])");
        }
        Ok(Self(trimmed.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.0, out);
    }
}

impl fmt::Display for AcquisitionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Artifact physical data shape used with `SourceRights` to derive storage lane (plan §32.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum Shape {
    CountTable = 0,
    RecordLevel = 1,
    Geometry = 2,
    Matrix = 3,
    Document = 4,
}

impl Shape {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CountTable => "CountTable",
            Self::RecordLevel => "RecordLevel",
            Self::Geometry => "Geometry",
            Self::Matrix => "Matrix",
            Self::Document => "Document",
        }
    }

    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }
}

/// Role an input artifact plays inside a `LineageNode` transform (plan §32.4, `FMT-LINEAGE-1`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum InputRole {
    Selection = 0,
    Deduplication = 1,
    EntityMatch = 2,
    CoordinateCorrection = 3,
    ValueSource = 4,
    Routing = 5,
    KeyOnlyJoin = 6,
    Rendering = 7,
}

impl InputRole {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Selection => "Selection",
            Self::Deduplication => "Deduplication",
            Self::EntityMatch => "EntityMatch",
            Self::CoordinateCorrection => "CoordinateCorrection",
            Self::ValueSource => "ValueSource",
            Self::Routing => "Routing",
            Self::KeyOnlyJoin => "KeyOnlyJoin",
            Self::Rendering => "Rendering",
        }
    }

    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    /// The role a canonical tag names; `None` for a tag outside `0..=7`.
    #[must_use]
    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::Selection),
            1 => Some(Self::Deduplication),
            2 => Some(Self::EntityMatch),
            3 => Some(Self::CoordinateCorrection),
            4 => Some(Self::ValueSource),
            5 => Some(Self::Routing),
            6 => Some(Self::KeyOnlyJoin),
            7 => Some(Self::Rendering),
            _ => None,
        }
    }
}

/// ODbL 1.0 derivation classification recorded in `LineageNode` (plan §32.4, `ADR-DATA-07`).
///
/// `RulingPending` is treated conservatively as `DerivativeDatabase` (`OPEN-DATA-10`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum OdblClass {
    NotDerived,
    CollectiveComponent,
    DerivativeDatabase,
    ProducedWork { from: Digest32 },
    RulingPending,
}

impl OdblClass {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotDerived => "NotDerived",
            Self::CollectiveComponent => "CollectiveComponent",
            Self::DerivativeDatabase => "DerivativeDatabase",
            Self::ProducedWork { .. } => "ProducedWork",
            Self::RulingPending => "RulingPending",
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::NotDerived => out.push(0),
            Self::CollectiveComponent => out.push(1),
            Self::DerivativeDatabase => out.push(2),
            Self::ProducedWork { from } => {
                out.push(3);
                out.extend_from_slice(from.as_bytes());
            }
            Self::RulingPending => out.push(4),
        }
    }

    /// Read one canonical class (tag, plus the 32-byte source digest for `ProducedWork`) and return
    /// it with the bytes after it.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), LineageDecodeError> {
        let (&tag, rest) = input
            .split_first()
            .ok_or(LineageDecodeError::Truncated { field: "odbl class" })?;
        match tag {
            0 => Ok((Self::NotDerived, rest)),
            1 => Ok((Self::CollectiveComponent, rest)),
            2 => Ok((Self::DerivativeDatabase, rest)),
            3 => {
                let (from, rest) = take_digest(rest, "produced-work source")?;
                Ok((Self::ProducedWork { from }, rest))
            }
            4 => Ok((Self::RulingPending, rest)),
            _ => Err(LineageDecodeError::BadOdblTag { tag }),
        }
    }
}

/// Domain prefix of canonical `FMT-LINEAGE-1` node bytes (version 1, the frozen version).
pub const FMT_LINEAGE_1_DOMAIN: &[u8] = b"fdcare:lineage-node:v1\0";

/// The frozen `FMT-LINEAGE-1` version.
pub const FMT_LINEAGE_1_VERSION: u16 = 1;

/// Domain stem shared by every `FMT-LINEAGE-*` version (`fdcare:lineage-node:v<N>\0`).
const FMT_LINEAGE_DOMAIN_STEM: &[u8] = b"fdcare:lineage-node:v";

/// Bytes per encoded input: a 32-byte digest and a 1-byte role tag.
const LINEAGE_INPUT_LEN: usize = 33;

/// Fewest bytes after the inputs: the 32-byte transform and the 1-byte class tag.
const LINEAGE_TRAILER_MIN_LEN: usize = 33;

/// Why bytes were refused as a canonical `FMT-LINEAGE-1` node ([`LineageNode::decode_canonical`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineageDecodeError {
    /// The input ends inside the named field.
    Truncated { field: &'static str },
    /// The input does not start with the `fdcare:lineage-node:` domain.
    BadDomain,
    /// A `fdcare:lineage-node:v<N>` domain other than the frozen `v1` (an N+1 or unknown version).
    UnsupportedVersion,
    /// The declared input count needs more bytes than remain; refused before anything is allocated.
    InputCountExceedsInput { declared: u64, max: u64 },
    /// An input role tag outside `0..=7`.
    BadRoleTag { index: usize, tag: u8 },
    /// An `OdblClass` tag outside `0..=4`.
    BadOdblTag { tag: u8 },
    /// Bytes remain after the class.
    TrailingBytes { count: usize },
}

impl fmt::Display for LineageDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { field } => write!(f, "FMT-LINEAGE-1 truncated in {field}"),
            Self::BadDomain => f.write_str("FMT-LINEAGE-1 bad domain (expected fdcare:lineage-node:v1)"),
            Self::UnsupportedVersion => {
                f.write_str("FMT-LINEAGE-1 unsupported version domain (only v1 is frozen)")
            }
            Self::InputCountExceedsInput { declared, max } => write!(
                f,
                "FMT-LINEAGE-1 declares {declared} inputs but the remaining bytes hold at most {max}; refused before allocation"
            ),
            Self::BadRoleTag { index, tag } => {
                write!(f, "FMT-LINEAGE-1 input {index} has unknown role tag {tag}")
            }
            Self::BadOdblTag { tag } => write!(f, "FMT-LINEAGE-1 unknown OdblClass tag {tag}"),
            Self::TrailingBytes { count } => {
                write!(f, "FMT-LINEAGE-1 has {count} trailing byte(s) after the node")
            }
        }
    }
}

impl std::error::Error for LineageDecodeError {}

fn take_digest<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(Digest32, &'a [u8]), LineageDecodeError> {
    let Some((head, rest)) = input.split_first_chunk::<32>() else {
        return Err(LineageDecodeError::Truncated { field });
    };
    Ok((Digest32::from_bytes(*head), rest))
}

/// Content-addressed lineage node (`FMT-LINEAGE-1`, plan §32.4, `INV-DATA-10`).
///
/// `inputs` is an ordered sequence, not a set: adapter profiles bind each role to a position and
/// `ingest_crossing_lineage_digest` binds ordered manifest references, so order and repetition are
/// part of the content address and the codec never reorders or deduplicates them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LineageNode {
    pub inputs: Vec<(Digest32, InputRole)>,
    pub transform: Digest32,
    pub odbl: OdblClass,
}

impl LineageNode {
    /// Append canonical binary representation (domain-separated for `FMT-LINEAGE-1`):
    /// `domain || count:u64le || (digest:32 || role:u8)*count || transform:32 || class`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(FMT_LINEAGE_1_DOMAIN);
        out.extend_from_slice(&(self.inputs.len() as u64).to_le_bytes());
        for (digest, role) in &self.inputs {
            out.extend_from_slice(digest.as_bytes());
            out.push(role.tag());
        }
        out.extend_from_slice(self.transform.as_bytes());
        self.odbl.encode_canonical(out);
    }

    /// The canonical `FMT-LINEAGE-1` bytes of this node.
    #[must_use]
    pub fn to_canonical_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(
            FMT_LINEAGE_1_DOMAIN.len() + 8 + self.inputs.len() * LINEAGE_INPUT_LEN + 65,
        );
        self.encode_canonical(&mut buf);
        buf
    }

    /// Decode one whole canonical `FMT-LINEAGE-1` node, the exact inverse of
    /// [`encode_canonical`](Self::encode_canonical): every accepted input re-encodes to itself.
    ///
    /// Refuses a missing or other-version domain, truncation, an input count the remaining bytes
    /// cannot hold (checked before the input vector is allocated), unknown role or class tags and
    /// trailing bytes.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, LineageDecodeError> {
        let Some(rest) = input.strip_prefix(FMT_LINEAGE_1_DOMAIN) else {
            if FMT_LINEAGE_1_DOMAIN.starts_with(input) {
                return Err(LineageDecodeError::Truncated { field: "domain" });
            }
            if input.starts_with(FMT_LINEAGE_DOMAIN_STEM) {
                return Err(LineageDecodeError::UnsupportedVersion);
            }
            return Err(LineageDecodeError::BadDomain);
        };
        let Some((count_bytes, rest)) = rest.split_first_chunk::<8>() else {
            return Err(LineageDecodeError::Truncated {
                field: "input count",
            });
        };
        let declared = u64::from_le_bytes(*count_bytes);
        let max_inputs = rest.len().saturating_sub(LINEAGE_TRAILER_MIN_LEN) / LINEAGE_INPUT_LEN;
        let max = u64::try_from(max_inputs).unwrap_or(u64::MAX);
        if declared > max {
            return Err(LineageDecodeError::InputCountExceedsInput { declared, max });
        }
        // `declared <= max_inputs`, so it fits in usize and the reservation is bounded by the input.
        let count = usize::try_from(declared).unwrap_or(max_inputs);
        let mut inputs = Vec::with_capacity(count);
        let mut rest = rest;
        for index in 0..count {
            let (digest, after_digest) = take_digest(rest, "input digest")?;
            let (&tag, after_role) = after_digest
                .split_first()
                .ok_or(LineageDecodeError::Truncated { field: "input role" })?;
            let role =
                InputRole::from_tag(tag).ok_or(LineageDecodeError::BadRoleTag { index, tag })?;
            inputs.push((digest, role));
            rest = after_role;
        }
        let (transform, rest) = take_digest(rest, "transform")?;
        let (odbl, rest) = OdblClass::decode_canonical(rest)?;
        if !rest.is_empty() {
            return Err(LineageDecodeError::TrailingBytes { count: rest.len() });
        }
        Ok(Self {
            inputs,
            transform,
            odbl,
        })
    }

    /// Compute canonical BLAKE3 content digest of this lineage node.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(64 + self.inputs.len() * 33);
        self.encode_canonical(&mut buf);
        Digest32::blake3(&buf)
    }
}

/// Single suite maturity scale carried by `CrossingContract` (plan §32.3–§32.4, `ADR-DATA-13`).
///
/// Strictly ordered: `SourceInspected < Compiled < ContractTested < FaultTested < OperationallyObserved`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum VerificationStatus {
    SourceInspected = 0,
    Compiled = 1,
    ContractTested = 2,
    FaultTested = 3,
    OperationallyObserved = 4,
}

impl VerificationStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SourceInspected => "SourceInspected",
            Self::Compiled => "Compiled",
            Self::ContractTested => "ContractTested",
            Self::FaultTested => "FaultTested",
            Self::OperationallyObserved => "OperationallyObserved",
        }
    }

    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        match raw.trim() {
            "SourceInspected" => Ok(Self::SourceInspected),
            "Compiled" => Ok(Self::Compiled),
            "ContractTested" => Ok(Self::ContractTested),
            "FaultTested" => Ok(Self::FaultTested),
            "OperationallyObserved" => Ok(Self::OperationallyObserved),
            _ => Err("unknown VerificationStatus"),
        }
    }
}

/// Minimal S0 uncertainty representation form carried on `CrossingContract` (plan §7, §32.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum UncertaintyForm {
    Exact = 0,
    Interval = 1,
    Distribution = 2,
    StateOnly = 3,
    Mixed = 4,
}

impl UncertaintyForm {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "Exact",
            Self::Interval => "Interval",
            Self::Distribution => "Distribution",
            Self::StateOnly => "StateOnly",
            Self::Mixed => "Mixed",
        }
    }

    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        match raw.trim() {
            "Exact" => Ok(Self::Exact),
            "Interval" => Ok(Self::Interval),
            "Distribution" => Ok(Self::Distribution),
            "StateOnly" => Ok(Self::StateOnly),
            "Mixed" => Ok(Self::Mixed),
            _ => Err("unknown UncertaintyForm"),
        }
    }
}

/// Header contract carried by every `FMT-CROSS-1` ingest-to-main crossing manifest
/// (plan §32.3–§32.4, `ADR-DATA-13`, `INV-SUB-1`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CrossingContract {
    pub schema: Digest32,
    pub rights: Digest32,
    pub lineage: LineageRef,
    pub manifests: Vec<Digest32>,
    pub determinism: DeterminismClass,
    pub producer: Digest32,
    pub uncertainty: UncertaintyForm,
    pub status: VerificationStatus,
}

impl CrossingContract {
    /// Append canonical binary encoding of this `CrossingContract`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"fdcare:crossing-contract:v1\0");
        out.extend_from_slice(self.schema.as_bytes());
        out.extend_from_slice(self.rights.as_bytes());
        out.extend_from_slice(self.lineage.as_bytes());
        out.extend_from_slice(&(self.manifests.len() as u64).to_le_bytes());
        for m in &self.manifests {
            out.extend_from_slice(m.as_bytes());
        }
        out.push(self.determinism as u8);
        out.extend_from_slice(self.producer.as_bytes());
        out.push(self.uncertainty.tag());
        out.push(self.status.tag());
    }

    /// Compute canonical BLAKE3 digest of this `CrossingContract`.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(176 + self.manifests.len() * 32);
        self.encode_canonical(&mut buf);
        Digest32::blake3(&buf)
    }
}

/// Identifier of a CDC/WONDER source database edition and help-page digest
/// (plan §32.4, `ADR-DATA-09`, `INV-DATA-11`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SourceEditionId {
    pub source: String,
    pub edition: String,
}

impl SourceEditionId {
    pub fn new(source: impl Into<String>, edition: impl Into<String>) -> Result<Self, &'static str> {
        let source = source.into();
        let edition = edition.into();
        if source.trim().is_empty() || edition.trim().is_empty() {
            return Err("SourceEditionId requires non-empty source and edition");
        }
        Ok(Self { source, edition })
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.source, out);
        encode_str(&self.edition, out);
    }
}

/// Source-side reliability rule bound to a WONDER edition (plan §32.4, `ADR-DATA-09`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ReliabilityRule {
    MinDeaths(u32),
    MaxRelativeCiWidth { pct: u32 },
}

impl ReliabilityRule {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::MinDeaths(n) => {
                out.push(0);
                out.extend_from_slice(&n.to_le_bytes());
            }
            Self::MaxRelativeCiWidth { pct } => {
                out.push(1);
                out.extend_from_slice(&pct.to_le_bytes());
            }
        }
    }
}

/// Reason a WONDER count or rate cell was withheld by the source (plan §32.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NotShownReason {
    Suppressed,
    Unreliable,
    Unavailable,
    Other(String),
}

impl NotShownReason {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Suppressed => out.push(0),
            Self::Unreliable => out.push(1),
            Self::Unavailable => out.push(2),
            Self::Other(s) => {
                out.push(3);
                encode_str(s, out);
            }
        }
    }
}

/// Status of one WONDER count cell as reported by its source edition (plan §32.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CellStatus {
    Released,
    SuppressedBySource,
    NotShown(NotShownReason),
    Withdrawn,
}

impl CellStatus {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Released => out.push(0),
            Self::SuppressedBySource => out.push(1),
            Self::NotShown(reason) => {
                out.push(2);
                reason.encode_canonical(out);
            }
            Self::Withdrawn => out.push(3),
        }
    }
}

/// Exact fixed-point representation of a WONDER rate cell (micros per 100,000 population;
/// avoids float nondeterminism in S0; plan §32.4, `ADR-DATA-09`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RateCell {
    Released {
        value_per_100k_micros: i64,
        ci95_lo_micros: i64,
        ci95_hi_micros: i64,
    },
    UnreliableBySource,
    NotShown(NotShownReason),
}

impl RateCell {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Released {
                value_per_100k_micros,
                ci95_lo_micros,
                ci95_hi_micros,
            } => {
                out.push(0);
                out.extend_from_slice(&value_per_100k_micros.to_le_bytes());
                out.extend_from_slice(&ci95_lo_micros.to_le_bytes());
                out.extend_from_slice(&ci95_hi_micros.to_le_bytes());
            }
            Self::UnreliableBySource => out.push(1),
            Self::NotShown(reason) => {
                out.push(2);
                reason.encode_canonical(out);
            }
        }
    }
}

/// Cause-of-death coding scheme version carried by `WonderCell` (plan §32.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CodingVersion {
    Icd10,
    Icd10Provisional,
    Icd11,
    Other(String),
}

impl CodingVersion {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::Icd10 => out.push(0),
            Self::Icd10Provisional => out.push(1),
            Self::Icd11 => out.push(2),
            Self::Other(s) => {
                out.push(3);
                encode_str(s, out);
            }
        }
    }
}

/// Canonical `(geo, period, stratum)` key for a `WonderCell` row (plan §32.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CellKey {
    pub geo: String,
    pub period: String,
    pub stratum: String,
}

impl CellKey {
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_str(&self.geo, out);
        encode_str(&self.period, out);
        encode_str(&self.stratum, out);
    }
}

/// Edition-bound WONDER cell row (`FMT-SUPP-CELL-1` row type in S0 `rights`, plan §32.4,
/// `ADR-DATA-09`, `INV-DATA-11`).
///
/// One row per `(CellKey, vintage)`, never rewritten; decreases between vintages are recorded
/// as signed `revision: Some(-delta)` rather than negative incidence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WonderCell {
    pub key: CellKey,
    pub vintage: Digest32,
    pub edition: SourceEditionId,
    pub count: CountCell,
    pub source_support: Option<(u64, u64)>,
    pub status: CellStatus,
    pub rate: RateCell,
    pub pop_vintage: String,
    pub report_lag_weeks: u16,
    pub coding: CodingVersion,
    pub revision: Option<i64>,
}

impl WonderCell {
    /// Append canonical binary encoding of this `WonderCell`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(b"fdcare:wonder-cell:v1\0");
        self.key.encode_canonical(out);
        out.extend_from_slice(self.vintage.as_bytes());
        self.edition.encode_canonical(out);
        match self.count {
            CountCell::Observed(n) => {
                out.push(0);
                out.extend_from_slice(&n.to_le_bytes());
            }
            CountCell::Suppressed { lo, hi } => {
                out.push(1);
                out.extend_from_slice(&lo.to_le_bytes());
                out.extend_from_slice(&hi.to_le_bytes());
            }
            CountCell::MissingShutdown => {
                out.push(2);
            }
        }
        match self.source_support {
            Some((lo, hi)) => {
                out.push(1);
                out.extend_from_slice(&lo.to_le_bytes());
                out.extend_from_slice(&hi.to_le_bytes());
            }
            None => out.push(0),
        }
        self.status.encode_canonical(out);
        self.rate.encode_canonical(out);
        encode_str(&self.pop_vintage, out);
        out.extend_from_slice(&self.report_lag_weeks.to_le_bytes());
        self.coding.encode_canonical(out);
        match self.revision {
            Some(delta) => {
                out.push(1);
                out.extend_from_slice(&delta.to_le_bytes());
            }
            None => out.push(0),
        }
    }

    /// Compute canonical BLAKE3 content digest of this `WonderCell`.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut buf = Vec::with_capacity(256);
        self.encode_canonical(&mut buf);
        Digest32::blake3(&buf)
    }
}

fn encode_str(s: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_rights_join_preserves_suppression_and_share_alike_nl14() {
        let lin_a = Digest32::blake3(b"lin-a");
        let lin_b = Digest32::blake3(b"lin-b");
        let terms = Digest32::blake3(b"terms-v1");
        let attr = Digest32::blake3(b"odbl-attr");

        let core = SourceRights::public_core(lin_a, terms);
        let wonder = SourceRights::wonder_suppressed(lin_b, terms, "NCHS-9");
        let odbl = SourceRights::odbl_t1_sa(lin_a, terms, attr);

        let j1 = core.join(&wonder);
        assert!(j1.dominates(&core));
        assert!(j1.dominates(&wonder));
        assert_eq!(
            j1.derived_lane(false, true),
            Some(LicenceLane::WonderSuppressed)
        );
        assert!(
            !core.dominates(&j1),
            "NL-14: suppression tag must never declassify"
        );

        let j2 = j1.join(&odbl);
        assert!(j2.dominates(&j1));
        assert!(j2.dominates(&odbl));
        assert!(j2.obligations.contains(&LicenceObligation::ShareAlike {
            licence: ShareAlikeLicence::Odbl10
        }));
        assert!(j2.obligations.contains(&LicenceObligation::Suppression {
            rule: "NCHS-9".to_string()
        }));

        // T3 excluded stays excluded under join and yields None lane.
        let t3 = SourceRights::excluded_t3(lin_b, "T3 policy forbidden");
        let jt = core.join(&t3);
        assert!(jt.disposition.is_excluded());
        assert_eq!(jt.derived_lane(false, false), None);
        assert!(!core.dominates(&jt));
    }

    #[test]
    fn bd009_s0_rights_types_encode_deterministically_and_preserve_ordering() {
        assert!(VerificationStatus::SourceInspected < VerificationStatus::Compiled);
        assert!(VerificationStatus::Compiled < VerificationStatus::ContractTested);
        assert!(VerificationStatus::ContractTested < VerificationStatus::FaultTested);
        assert!(VerificationStatus::FaultTested < VerificationStatus::OperationallyObserved);

        let lineage = LineageNode {
            inputs: vec![
                (Digest32::blake3(b"in-1"), InputRole::ValueSource),
                (Digest32::blake3(b"in-2"), InputRole::KeyOnlyJoin),
            ],
            transform: Digest32::blake3(b"xform-snapshot-v1"),
            odbl: OdblClass::NotDerived,
        };
        let d1 = lineage.digest();
        let d2 = lineage.digest();
        assert_eq!(d1, d2);

        let contract = CrossingContract {
            schema: Digest32::blake3(b"FMT-VINTAGE-1"),
            rights: Digest32::blake3(b"rights-core"),
            lineage: d1,
            manifests: vec![Digest32::blake3(b"manifest-1")],
            determinism: DeterminismClass::Exact,
            producer: Digest32::blake3(b"closure-ingest-v1"),
            uncertainty: UncertaintyForm::Exact,
            status: VerificationStatus::FaultTested,
        };
        assert_eq!(contract.digest(), contract.digest());

        let edition = SourceEditionId::new("1.02", "2026-02-provisional-v1").expect("valid edition");
        let cell = WonderCell {
            key: CellKey {
                geo: "48201".to_owned(),
                period: "2026-10".to_owned(),
                stratum: "all-ages".to_owned(),
            },
            vintage: Digest32::blake3(b"vintage-1"),
            edition,
            count: CountCell::wonder_suppressed(),
            source_support: Some((1, 9)),
            status: CellStatus::SuppressedBySource,
            rate: RateCell::NotShown(NotShownReason::Suppressed),
            pop_vintage: "PEP-2025".to_owned(),
            report_lag_weeks: 8,
            coding: CodingVersion::Icd10Provisional,
            revision: Some(-1),
        };
        assert_eq!(cell.digest(), cell.digest());
        assert_eq!(FreshnessState::Stale { silent_days: 50 }.silent_days(), Some(50));
        assert!(FreshnessState::Stale { silent_days: 50 }.is_stale());
        assert!(!FreshnessState::Current.is_stale());

        let acq = AcquisitionId::parse("ACQ-TX-2026-001").expect("valid acquisition id");
        assert_eq!(acq.as_str(), "ACQ-TX-2026-001");
        assert!(AcquisitionId::parse("bad id with spaces").is_err());

        let forbidden = AccessState::Forbidden {
            policy: PolicyRef::mint("pol-t3-excluded").expect("valid policy ref"),
        };
        assert_eq!(forbidden.as_str(), "Forbidden");
    }

    fn lineage_samples() -> Vec<LineageNode> {
        let d = |tag: &str| Digest32::blake3(tag.as_bytes());
        let all_roles: Vec<(Digest32, InputRole)> = (0u8..8)
            .map(|t| {
                (
                    d(&format!("role-{t}")),
                    InputRole::from_tag(t).expect("tag in range"),
                )
            })
            .collect();
        vec![
            LineageNode {
                inputs: Vec::new(),
                transform: d("xform-empty"),
                odbl: OdblClass::NotDerived,
            },
            LineageNode {
                inputs: vec![
                    (d("nsd"), InputRole::ValueSource),
                    (d("osm"), InputRole::CoordinateCorrection),
                ],
                transform: d("xform-fill"),
                odbl: OdblClass::DerivativeDatabase,
            },
            LineageNode {
                inputs: all_roles,
                transform: d("xform-all-roles"),
                odbl: OdblClass::ProducedWork { from: d("db") },
            },
            // Order and repetition are content: the same pair twice, out of digest order.
            LineageNode {
                inputs: vec![
                    (d("z"), InputRole::Selection),
                    (d("a"), InputRole::Selection),
                    (d("z"), InputRole::Selection),
                ],
                transform: d("xform-positional"),
                odbl: OdblClass::RulingPending,
            },
            LineageNode {
                inputs: vec![(d("keys"), InputRole::KeyOnlyJoin)],
                transform: d("xform-join"),
                odbl: OdblClass::CollectiveComponent,
            },
        ]
    }

    #[test]
    fn fmt_lineage_1_round_trips_every_role_and_class_and_keeps_order() {
        for node in lineage_samples() {
            let bytes = node.to_canonical_bytes();
            let mut via_append = Vec::new();
            node.encode_canonical(&mut via_append);
            assert_eq!(bytes, via_append);
            assert!(bytes.starts_with(FMT_LINEAGE_1_DOMAIN));
            let decoded = LineageNode::decode_canonical(&bytes).expect("canonical node decodes");
            assert_eq!(decoded, node);
            assert_eq!(decoded.to_canonical_bytes(), bytes);
            assert_eq!(decoded.digest(), node.digest());
            assert_eq!(Digest32::blake3(&bytes), node.digest());
        }
        for t in 0u8..=255 {
            match InputRole::from_tag(t) {
                Some(role) => assert_eq!(role.tag(), t),
                None => assert!(t > 7),
            }
        }
    }

    #[test]
    fn fmt_lineage_1_refuses_domain_version_truncation_tags_and_trailing_bytes() {
        let nodes = lineage_samples();
        let two = nodes[1].to_canonical_bytes();
        let produced = nodes[2].to_canonical_bytes();
        let empty = nodes[0].to_canonical_bytes();
        let head = FMT_LINEAGE_1_DOMAIN.len();

        let mut bad_domain = two.clone();
        bad_domain[..6].copy_from_slice(b"NOPE!!");
        assert_eq!(
            LineageNode::decode_canonical(&bad_domain),
            Err(LineageDecodeError::BadDomain)
        );
        let mut v2 = b"fdcare:lineage-node:v2\0".to_vec();
        v2.extend_from_slice(&two[head..]);
        assert_eq!(
            LineageNode::decode_canonical(&v2),
            Err(LineageDecodeError::UnsupportedVersion)
        );
        let mut v10 = b"fdcare:lineage-node:v10\0".to_vec();
        v10.extend_from_slice(&two[head..]);
        assert_eq!(
            LineageNode::decode_canonical(&v10),
            Err(LineageDecodeError::UnsupportedVersion)
        );
        assert_eq!(
            LineageNode::decode_canonical(&[]),
            Err(LineageDecodeError::Truncated { field: "domain" })
        );
        assert_eq!(
            LineageNode::decode_canonical(&two[..head - 1]),
            Err(LineageDecodeError::Truncated { field: "domain" })
        );
        assert_eq!(
            LineageNode::decode_canonical(&two[..head + 4]),
            Err(LineageDecodeError::Truncated {
                field: "input count"
            })
        );
        // Every strict prefix past the count is refused (count check or a truncated field).
        for cut in head + 8..two.len() {
            assert!(LineageNode::decode_canonical(&two[..cut]).is_err(), "cut {cut}");
        }
        assert_eq!(
            LineageNode::decode_canonical(&produced[..produced.len() - 1]),
            Err(LineageDecodeError::Truncated {
                field: "produced-work source"
            })
        );

        let mut trailing = two.clone();
        trailing.push(0);
        assert_eq!(
            LineageNode::decode_canonical(&trailing),
            Err(LineageDecodeError::TrailingBytes { count: 1 })
        );

        let mut bad_role = two.clone();
        bad_role[head + 8 + 32] = 8;
        assert_eq!(
            LineageNode::decode_canonical(&bad_role),
            Err(LineageDecodeError::BadRoleTag { index: 0, tag: 8 })
        );
        let mut bad_class = empty.clone();
        let last = bad_class.len() - 1;
        bad_class[last] = 5;
        assert_eq!(
            LineageNode::decode_canonical(&bad_class),
            Err(LineageDecodeError::BadOdblTag { tag: 5 })
        );
    }

    #[test]
    fn fmt_lineage_1_refuses_oversized_counts_before_allocation() {
        let empty = lineage_samples()[0].to_canonical_bytes();
        let head = FMT_LINEAGE_1_DOMAIN.len();
        for declared in [1u64, 2, 1 << 32, u64::MAX / 33, u64::MAX] {
            let mut bomb = empty.clone();
            bomb[head..head + 8].copy_from_slice(&declared.to_le_bytes());
            assert_eq!(
                LineageNode::decode_canonical(&bomb),
                Err(LineageDecodeError::InputCountExceedsInput { declared, max: 0 }),
                "declared {declared}"
            );
        }
        // One more input than the bytes hold is refused with the exact capacity.
        let two = lineage_samples()[1].to_canonical_bytes();
        let mut overstated = two.clone();
        overstated[head..head + 8].copy_from_slice(&3u64.to_le_bytes());
        assert_eq!(
            LineageNode::decode_canonical(&overstated),
            Err(LineageDecodeError::InputCountExceedsInput {
                declared: 3,
                max: 2
            })
        );
    }

    #[test]
    fn fmt_lineage_1_every_single_bit_flip_is_refused_or_reencodes_identically() {
        // Exhaustive over one node of every class: an accepted mutant must be the canonical
        // encoding of what it decodes to (no second encoding of any node is accepted).
        for node in lineage_samples() {
            let bytes = node.to_canonical_bytes();
            for pos in 0..bytes.len() {
                for bit in 0..8 {
                    let mut m = bytes.clone();
                    m[pos] ^= 1 << bit;
                    if let Ok(decoded) = LineageNode::decode_canonical(&m) {
                        assert_eq!(decoded.to_canonical_bytes(), m, "pos {pos} bit {bit}");
                    }
                }
            }
            for extra in 1..=40usize {
                let mut longer = bytes.clone();
                longer.extend(std::iter::repeat_n(0xA5u8, extra));
                assert!(LineageNode::decode_canonical(&longer).is_err());
            }
        }
    }
}
