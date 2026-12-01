//! Composite `SourceRights`, `LicenceLane`, `DocRef`, and licence/disposition lattice
//! (plan §7.4, §12.4, §32.4; shared S0 types consumed by `fdcare-claim` and `fdcare-ingest`).
//!
//! # Layer law (S0)
//!
//! Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, stable `1.100` compatible.
//! Minimal §12.4/§32.4 S0 data types populated by BD-027 so `fdcare-claim` stays cleanly
//! decoupled from `[H]`-gated BD-009; BD-009 / BD-036 extend this module with lane-crossing
//! and manifest verification logic.

use std::collections::BTreeSet;
use std::fmt;

use crate::ids::{Digest32, SourceId};
use crate::time::{CivilDate, DcInstant};

pub mod vintage;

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

impl SourceRights {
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
}
