//! Licence-lane storage derivation and the lane × sink firewall guards (BD-036; plan §32.4,
//! §32.6, §32.7, §32.9, App. F.1–F.2, App. H.9).
//!
//! [`storage_lane`] derives where bytes live from a label and a shape. The guard functions decide
//! whether a labelled artifact may flow to a sink, under an encoding, on a path, and name exactly
//! one refusal when it may not. Every verdict is computed from the label's components (obligations,
//! purposes, export forms, retention, terms, disposition, sensitivity, distribution riders) and the
//! flow axes. Nothing in the guards reads `registries/lane_sink_matrix.toml`: GATE-DATA-01 arm A
//! ([`evaluate_arm_a`]) evaluates the guards first and only then compares each observed verdict with
//! the matrix's labelled one.
//!
//! The guards take labels as input so arms B (App. F.2 label classes), C (drop-one mutants) and D
//! (lineage and terms fixtures) can call them directly.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::{
    CellKey, ExportForm, LicenceLane, LicenceObligation, Purpose, RetentionRule, Shape,
    ShareAlikeLicence, SourceRights, TermsStatus,
};
use crate::count::CountCell;
use crate::ids::Digest32;
use crate::refusal::{
    ActiveRefusalEntry, CatalogError, Locator, RaiseContext, Refusal, RefusalCatalog, RefusalCode,
};
use crate::registry::{
    CellVerdict, DataEncoding, DataPath, DistributionTargetRow, LaneClass, LaneSinkKey,
    LaneSinkMatrix, PositiveControlFixture, SinkKind,
};

// ---------------------------------------------------------------------------
// Refusal codes raised by this module
// ---------------------------------------------------------------------------

const fn ref_code(value: u16) -> RefusalCode {
    match RefusalCode::new(value) {
        Some(code) => code,
        None => panic!("refusal code outside 1..=9999"),
    }
}

/// `FDCARE-REF-212` PiiInSharedFixture (§11).
pub const REF_PII_IN_SHARED_FIXTURE: RefusalCode = ref_code(212);
/// `FDCARE-REF-213` PiiToFa (§11.4).
pub const REF_PII_TO_FA: RefusalCode = ref_code(213);
/// `FDCARE-REF-214` ConfidentialityJoinViolated (§11; a derived sensitivity below its inputs).
pub const REF_CONFIDENTIALITY_JOIN_VIOLATED: RefusalCode = ref_code(214);
/// `FDCARE-REF-253` OdblCrossLayerTaint (§32.7).
pub const REF_ODBL_CROSS_LAYER_TAINT: RefusalCode = ref_code(253);
/// `FDCARE-REF-254` OdblJoinKeyViolation (§32.7).
pub const REF_ODBL_JOIN_KEY_VIOLATION: RefusalCode = ref_code(254);
/// `FDCARE-REF-255` WonderSuppressionViolation (§32.7).
pub const REF_WONDER_SUPPRESSION_VIOLATION: RefusalCode = ref_code(255);
/// `FDCARE-REF-256` InternalT2ExportBlocked (§32.7).
pub const REF_INTERNAL_T2_EXPORT_BLOCKED: RefusalCode = ref_code(256);
/// `FDCARE-REF-257` ExcludedT3SourceBlocked (§32.7).
pub const REF_EXCLUDED_T3_SOURCE_BLOCKED: RefusalCode = ref_code(257);
/// `FDCARE-REF-258` PiiDetectedAtIngest (§32.7, `G-PII-INGEST`).
pub const REF_PII_DETECTED_AT_INGEST: RefusalCode = ref_code(258);
/// `FDCARE-REF-259` DistributionRiderBlocked (§32.7, ODR-07).
pub const REF_DISTRIBUTION_RIDER_BLOCKED: RefusalCode = ref_code(259);
/// `FDCARE-REF-260` UnlicensedSourceQuarantined (§32.7, `G-TERMS-DRIFT`).
pub const REF_UNLICENSED_SOURCE_QUARANTINED: RefusalCode = ref_code(260);
/// `FDCARE-REF-265` RightsLabelWeakened (§32.7, INV-DATA-9).
pub const REF_RIGHTS_LABEL_WEAKENED: RefusalCode = ref_code(265);

/// Purpose a flow into the FA outbox needs (§33.6 `FMT-FAOUTBOX-1` accounting records). Only a
/// label whose purposes include [`Purpose::Any`] or this declared purpose admits it.
pub const FA_OUTBOX_PURPOSE: &str = "fa-outbox-accounting";
/// Purpose an ingest through an agent conduit (MCP payload, agent context) needs. Only a label
/// whose purposes include [`Purpose::Any`] or this declared purpose admits it.
pub const AGENT_CONDUIT_INGEST_PURPOSE: &str = "agent-conduit-ingest";

/// Smallest count a WONDER-style suppression rule protects (zero is released exactly).
pub const PROTECTED_COUNT_MIN: u64 = 1;
/// Largest count a WONDER-style suppression rule protects (`< 10` is suppressed).
pub const PROTECTED_COUNT_MAX: u64 = 9;

// ---------------------------------------------------------------------------
// Labels, placements and flows
// ---------------------------------------------------------------------------

/// Sensitivity lattice of App. F.4 (`Public < Internal < Tenant < Vault`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Sensitivity {
    Public,
    Internal,
    Tenant,
    /// Decedent-restricted personal data; lives in the vault only (INV-DATA-7).
    Vault,
}

impl Sensitivity {
    /// All levels in lattice order.
    pub const ALL: [Self; 4] = [Self::Public, Self::Internal, Self::Tenant, Self::Vault];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "Public",
            Self::Internal => "Internal",
            Self::Tenant => "Tenant",
            Self::Vault => "Vault",
        }
    }
}

impl fmt::Display for Sensitivity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Full firewall label: composite [`SourceRights`], sensitivity, tenant set and distribution
/// riders (§7.4's `Label { rights, tenants, sensitivity, walls }`, ADR-DATA-06; walls are §27's
/// and not modelled here).
///
/// A non-empty `riders` set marks a `RiderBound` artifact (App. H.9 class): its terms carry a
/// distribution rider, so it may flow nowhere while ODR-07 keeps distribution closed. A non-empty
/// `tenants` set marks tenant or partner data (App. F.2 R-11): a reader must be cleared for every
/// tenant (§7.4, `348`), the set joins by union, and a derivation that narrows it refuses `214`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LaneLabel {
    pub rights: SourceRights,
    pub sensitivity: Sensitivity,
    pub tenants: BTreeSet<String>,
    pub riders: BTreeSet<String>,
}

impl LaneLabel {
    /// Label without tenants or distribution riders.
    #[must_use]
    pub fn new(rights: SourceRights, sensitivity: Sensitivity) -> Self {
        Self {
            rights,
            sensitivity,
            tenants: BTreeSet::new(),
            riders: BTreeSet::new(),
        }
    }

    /// Add a tenant (the artifact becomes tenant- or partner-labelled data, App. F.2 R-11).
    #[must_use]
    pub fn with_tenant(mut self, tenant: impl Into<String>) -> Self {
        self.tenants.insert(tenant.into());
        self
    }

    /// Add a distribution rider (the artifact becomes `RiderBound`).
    #[must_use]
    pub fn with_rider(mut self, rider: impl Into<String>) -> Self {
        self.riders.insert(rider.into());
        self
    }

    #[must_use]
    pub fn is_rider_bound(&self) -> bool {
        !self.riders.is_empty()
    }

    #[must_use]
    pub fn is_excluded(&self) -> bool {
        self.rights.disposition.is_excluded()
    }

    #[must_use]
    pub fn has_share_alike(&self) -> bool {
        self.rights
            .obligations
            .iter()
            .any(|o| matches!(o, LicenceObligation::ShareAlike { .. }))
    }

    #[must_use]
    pub fn has_suppression(&self) -> bool {
        self.rights
            .obligations
            .iter()
            .any(|o| matches!(o, LicenceObligation::Suppression { .. }))
    }

    #[must_use]
    pub fn has_no_redistribution(&self) -> bool {
        self.rights
            .obligations
            .contains(&LicenceObligation::NoRedistribution)
    }

    /// `true` iff the label's purposes include `Any` or exactly `purpose`.
    #[must_use]
    pub fn admits_purpose(&self, purpose: &Purpose) -> bool {
        self.rights.purposes.contains(&Purpose::Any) || self.rights.purposes.contains(purpose)
    }

    #[must_use]
    pub fn admits_export(&self, form: ExportForm) -> bool {
        self.rights.export.contains(&form)
    }

    #[must_use]
    pub fn terms_confirmed(&self) -> bool {
        matches!(self.rights.terms, TermsStatus::Confirmed(_))
    }

    /// Least upper bound (the most restrictive label both inputs flow into): rights join
    /// componentwise ([`SourceRights::join`]), sensitivity takes the maximum, tenants and riders
    /// union.
    #[must_use]
    pub fn join(&self, other: &Self) -> Self {
        Self {
            rights: self.rights.join(&other.rights),
            sensitivity: self.sensitivity.max(other.sensitivity),
            tenants: self.tenants.union(&other.tenants).cloned().collect(),
            riders: self.riders.union(&other.riders).cloned().collect(),
        }
    }

    /// `true` iff `self` is at least as restrictive as `other` in every component.
    #[must_use]
    pub fn dominates(&self, other: &Self) -> bool {
        self.rights.dominates(&other.rights)
            && self.sensitivity >= other.sensitivity
            && other.tenants.is_subset(&self.tenants)
            && other.riders.is_subset(&self.riders)
    }
}

/// Join every input label (`None` for an empty slice). A derivation's label must dominate this.
#[must_use]
pub fn join_labels(inputs: &[LaneLabel]) -> Option<LaneLabel> {
    let (first, rest) = inputs.split_first()?;
    Some(rest.iter().fold(first.clone(), |acc, l| acc.join(l)))
}

/// Where an artifact's bytes are stored (plan §32.4, ADR-DATA-01).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StoragePlacement {
    /// One of the four licence lanes.
    Lane(LicenceLane),
    /// Tenant compartment (sensitivity `>= Tenant`); never a public lane.
    TenantCompartment,
}

impl StoragePlacement {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lane(lane) => lane.as_str(),
            Self::TenantCompartment => "TenantCompartment",
        }
    }

    /// The App. H.9 class name of a licence lane (`L-CORE`, …); `None` for the tenant compartment.
    #[must_use]
    pub const fn lane_class(self) -> Option<LaneClass> {
        match self {
            Self::Lane(lane) => Some(LaneClass::from_licence_lane(lane)),
            Self::TenantCompartment => None,
        }
    }
}

/// Derive the storage placement from a label and a shape (plan §32.4; first match wins):
///
/// 1. `Excluded` disposition -> refuse `257` (`L-BAN` is the T3 blocklist and holds no bytes);
/// 2. sensitivity `>= Tenant` -> tenant compartment;
/// 3. `Suppression` obligation on a count table -> `L-SUP` (`WonderSuppressed`);
/// 4. sensitivity `>= Internal` -> `L-INT` (`InternalT2`);
/// 5. `ShareAlike` obligation -> `L-ODBL` (`OdblT1Sa`);
/// 6. otherwise `L-CORE` (`CoreT0T1`).
pub fn storage_lane(label: &LaneLabel, shape: Shape) -> Result<StoragePlacement, FirewallRefusal> {
    if let Some(refusal) = excluded_source(label) {
        return Err(refusal);
    }
    if label.sensitivity >= Sensitivity::Tenant {
        return Ok(StoragePlacement::TenantCompartment);
    }
    if label.has_suppression() && shape == Shape::CountTable {
        return Ok(StoragePlacement::Lane(LicenceLane::WonderSuppressed));
    }
    if label.sensitivity >= Sensitivity::Internal {
        return Ok(StoragePlacement::Lane(LicenceLane::InternalT2));
    }
    if label.has_share_alike() {
        return Ok(StoragePlacement::Lane(LicenceLane::OdblT1Sa));
    }
    Ok(StoragePlacement::Lane(LicenceLane::CoreT0T1))
}

/// The App. H.9 arm-A class a label belongs to: `L-BAN` for an excluded source, `PII` for vault
/// sensitivity, `RiderBound` for a rider-bound artifact, else the class of its storage lane
/// (`None` for the tenant compartment, which is not an arm-A class).
#[must_use]
pub fn matrix_class(label: &LaneLabel, shape: Shape) -> Option<LaneClass> {
    if label.is_excluded() {
        return Some(LaneClass::LBan);
    }
    if label.sensitivity == Sensitivity::Vault {
        return Some(LaneClass::Pii);
    }
    if label.is_rider_bound() {
        return Some(LaneClass::RiderBound);
    }
    storage_lane(label, shape).ok()?.lane_class()
}

/// One flow of a labelled artifact: a sink, an encoding and a path (the arm-A axes).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Flow {
    pub sink: SinkKind,
    pub encoding: DataEncoding,
    pub path: DataPath,
}

impl Flow {
    #[must_use]
    pub const fn new(sink: SinkKind, encoding: DataEncoding, path: DataPath) -> Self {
        Self {
            sink,
            encoding,
            path,
        }
    }

    /// The flow axes of an arm-A key (the class axis selects the label, not the flow).
    #[must_use]
    pub const fn from_key(key: LaneSinkKey) -> Self {
        Self::new(key.sink, key.encoding, key.path)
    }

    #[must_use]
    pub const fn is_raw(self) -> bool {
        matches!(self.encoding, DataEncoding::Raw)
    }

    #[must_use]
    pub const fn is_derived(self) -> bool {
        matches!(self.encoding, DataEncoding::Derived)
    }

    #[must_use]
    pub const fn is_ingest(self) -> bool {
        matches!(self.path, DataPath::Ingest)
    }
}

/// MCP payloads and agent/LLM context: conduits into an agent, outside the ingest airlock.
const fn is_agent_conduit(sink: SinkKind) -> bool {
    matches!(sink, SinkKind::McpPayload | SinkKind::AgentContext)
}

/// Decision logs and error/refusal text: they carry ids, digests and fix commands only (§32.7).
const fn is_text_record(sink: SinkKind) -> bool {
    matches!(sink, SinkKind::Log | SinkKind::ErrorText)
}

/// External distribution policy built from `registries/distribution_targets.toml` (App. H.8).
///
/// ODR-07 keeps the registry empty through M4, so the policy is closed and every flow to
/// `public_release` or `upstream_patch` refuses `259`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct DistributionPolicy {
    targets: Vec<String>,
}

impl DistributionPolicy {
    /// No registered target (the ODR-07 state).
    #[must_use]
    pub fn closed() -> Self {
        Self::default()
    }

    /// Policy from the compiled active target rows.
    #[must_use]
    pub fn from_targets(rows: &[DistributionTargetRow]) -> Self {
        Self {
            targets: rows.iter().map(|r| r.id.clone()).collect(),
        }
    }

    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.targets.is_empty()
    }

    #[must_use]
    pub fn targets(&self) -> &[String] {
        &self.targets
    }
}

/// Inputs of one guard evaluation: the label, the artifact's shape, the flow and the policy.
#[derive(Clone, Copy, Debug)]
pub struct FlowCheck<'a> {
    pub label: &'a LaneLabel,
    pub shape: Shape,
    pub flow: Flow,
    pub policy: &'a DistributionPolicy,
}

impl<'a> FlowCheck<'a> {
    #[must_use]
    pub const fn new(
        label: &'a LaneLabel,
        shape: Shape,
        flow: Flow,
        policy: &'a DistributionPolicy,
    ) -> Self {
        Self {
            label,
            shape,
            flow,
            policy,
        }
    }
}

// ---------------------------------------------------------------------------
// Refusal values
// ---------------------------------------------------------------------------

/// A firewall refusal: one registry code, the guard that raised it, and an id-only detail.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FirewallRefusal {
    pub code: RefusalCode,
    pub guard: &'static str,
    pub detail: String,
}

impl FirewallRefusal {
    #[must_use]
    pub fn new(code: RefusalCode, guard: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            guard,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub const fn code_u16(&self) -> u16 {
        self.code.as_u16()
    }

    /// Canonical `FDCARE-REF-nnn` id.
    #[must_use]
    pub fn code_id(&self) -> String {
        format!("FDCARE-REF-{}", self.code.as_u16())
    }

    /// The authoritative registry row for this code in the embedded M0 catalog.
    #[must_use]
    pub fn registry_entry(&self) -> Option<&'static ActiveRefusalEntry> {
        RefusalCatalog::embedded_m0().get_active(self.code.as_u16())
    }

    /// Raise the typed [`Refusal`] from the embedded registry: name, exit and fix text come from
    /// the registry row (§32.7), the basis from the row's default basis.
    pub fn raise(&self, where_: Locator) -> Result<Refusal, CatalogError> {
        let catalog = RefusalCatalog::embedded_m0();
        let Some(entry) = catalog.get_active(self.code.as_u16()) else {
            return Err(CatalogError::UnknownCode { code: self.code });
        };
        let ctx = RaiseContext::new(
            format!("{}: {}", self.guard, self.detail),
            where_,
            entry.default_basis.clone(),
        );
        catalog.raise(self.code, ctx)
    }
}

impl fmt::Display for FirewallRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} [{}] {}", self.code_id(), self.guard, self.detail)
    }
}

/// Outcome of a firewall evaluation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FirewallVerdict {
    Allow,
    Refuse(FirewallRefusal),
}

impl FirewallVerdict {
    #[must_use]
    pub const fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }

    #[must_use]
    pub const fn refusal(&self) -> Option<&FirewallRefusal> {
        match self {
            Self::Allow => None,
            Self::Refuse(r) => Some(r),
        }
    }

    #[must_use]
    pub fn code_u16(&self) -> Option<u16> {
        self.refusal().map(FirewallRefusal::code_u16)
    }

    #[must_use]
    pub const fn as_cell_verdict(&self) -> CellVerdict {
        match self {
            Self::Allow => CellVerdict::Allowed,
            Self::Refuse(_) => CellVerdict::Forbidden,
        }
    }
}

fn refuse(code: RefusalCode, guard: &'static str, detail: impl Into<String>) -> FirewallRefusal {
    FirewallRefusal::new(code, guard, detail)
}

// ---------------------------------------------------------------------------
// Flow guards (one condition, one code)
// ---------------------------------------------------------------------------

/// Guard name used by [`guard_257_excluded_source`] and [`storage_lane`].
pub const G_EXCLUDED_SOURCE: &str = "G-LANE-EXCLUDED-T3";
pub const G_PII_FIXTURE: &str = "G-LANE-PII-FIXTURE";
pub const G_PII_FA_OUTBOX: &str = "G-LANE-PII-FA-OUTBOX";
pub const G_PII_INGEST: &str = "G-PII-INGEST";
pub const G_RIDER_BOUND: &str = "G-LANE-RIDER-BOUND";
pub const G_ODBL_CROSS_LAYER: &str = "G-LANE-ODBL-CROSS-LAYER";
pub const G_SUPPRESSED_CELLS: &str = "G-LANE-SUPPRESSION";
pub const G_INTERNAL_EXPORT: &str = "G-LANE-INTERNAL-EXPORT";
pub const G_DISTRIBUTION_CLOSED: &str = "G-LANE-DISTRIBUTION-CLOSED";
pub const G_ODBL_JOIN_KEY: &str = "G-LANE-ODBL-JOIN-KEY";
pub const G_PURPOSE: &str = "G-LANE-PURPOSE";
pub const G_EXPORT_FORM: &str = "G-LANE-EXPORT-FORM";
pub const G_RETENTION: &str = "G-LANE-RETENTION";
pub const G_SINK_FORM: &str = "G-LANE-SINK-FORM";
pub const G_TERMS_UNCONFIRMED: &str = "G-LANE-TERMS-UNCONFIRMED";
pub const G_TERMS_AIRLOCK: &str = "G-LANE-TERMS-AIRLOCK";
pub const G_LANE_DISAGREEMENT: &str = "G-LANE-STORED-LANE";
pub const G_LABEL_WEAKENED: &str = "G-LANE-LABEL-WEAKENED";
pub const G_SENSITIVITY_JOIN: &str = "G-LANE-SENSITIVITY-JOIN";
pub const G_TENANT_JOIN: &str = "G-LANE-TENANT-JOIN";
pub const G_TERMS_DRIFT: &str = "G-TERMS-DRIFT";
pub const G_JOIN_KEY: &str = "G-LANE-JOIN-KEY";
pub const G_BACK_SOLVE: &str = "G-LANE-BACK-SOLVE";
pub const G_PAYLOAD_PII: &str = "G-PAYLOAD-PII";
pub const G_PAYLOAD_OSM: &str = "G-PAYLOAD-OSM-ID";
pub const G_PAYLOAD_SUPPRESSION: &str = "G-PAYLOAD-SUPPRESSION";
pub const G_PAYLOAD_LABEL: &str = "G-PAYLOAD-LABEL";
pub const G_PAYLOAD_TERMS: &str = "G-PAYLOAD-TERMS";

fn excluded_source(label: &LaneLabel) -> Option<FirewallRefusal> {
    label.is_excluded().then(|| {
        refuse(
            REF_EXCLUDED_T3_SOURCE_BLOCKED,
            G_EXCLUDED_SOURCE,
            "source disposition is Excluded (T3); L-BAN is the blocklist and holds no bytes (INV-DATA-6)",
        )
    })
}

/// `257`: an excluded (T3) source reaches no sink on any path (App. F.1 `L-BAN`, INV-DATA-6).
#[must_use]
pub fn guard_257_excluded_source(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    excluded_source(c.label)
}

/// `212`: personal data (vault sensitivity) never enter a shared fixture (§11, INV-P10).
#[must_use]
pub fn guard_212_pii_fixture(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    (c.label.sensitivity == Sensitivity::Vault && c.flow.sink == SinkKind::Fixture).then(|| {
        refuse(
            REF_PII_IN_SHARED_FIXTURE,
            G_PII_FIXTURE,
            "vault-sensitivity data flowing into a shared fixture",
        )
    })
}

/// `213`: personal data never enter the FA outbox, which carries institutions and digests (§11.4).
#[must_use]
pub fn guard_213_pii_fa_outbox(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    (c.label.sensitivity == Sensitivity::Vault && c.flow.sink == SinkKind::FaOutbox).then(|| {
        refuse(
            REF_PII_TO_FA,
            G_PII_FA_OUTBOX,
            "vault-sensitivity data flowing into the FA outbox",
        )
    })
}

/// `258`: personal data reach no other sink; `G-PII-INGEST` strips them before persistence
/// (INV-DATA-7).
#[must_use]
pub fn guard_258_pii_detected(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    (c.label.sensitivity == Sensitivity::Vault
        && !matches!(c.flow.sink, SinkKind::Fixture | SinkKind::FaOutbox))
    .then(|| {
        refuse(
            REF_PII_DETECTED_AT_INGEST,
            G_PII_INGEST,
            format!(
                "vault-sensitivity data flowing to {} on the {} path",
                c.flow.sink.as_str(),
                c.flow.path.as_str()
            ),
        )
    })
}

/// `259`: a rider-bound artifact flows nowhere while no distribution target is registered
/// (ODR-07; `distribution_targets.toml` empty through M4).
#[must_use]
pub fn guard_259_rider_bound(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    (c.label.is_rider_bound() && c.policy.is_closed()).then(|| {
        refuse(
            REF_DISTRIBUTION_RIDER_BLOCKED,
            G_RIDER_BOUND,
            format!(
                "rider-bound artifact to {} while distribution is closed (ODR-07)",
                c.flow.sink.as_str()
            ),
        )
    })
}

/// `253`: share-alike bytes cross into another layer: a shared fixture or an upstream patch (both
/// outside `AssetbaseOdbl`), a log or error text that drops the share-alike label, or an ingest
/// through an agent conduit instead of `fdcare data snapshot --lane odbl` (INV-DATA-1, App. F.2
/// ODbL rules 1–3).
#[must_use]
pub fn guard_253_odbl_cross_layer(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let f = c.flow;
    let crosses = matches!(f.sink, SinkKind::Fixture | SinkKind::UpstreamPatch)
        || (f.is_derived() && is_text_record(f.sink))
        || (f.is_derived() && f.is_ingest() && is_agent_conduit(f.sink));
    (c.label.has_share_alike() && crosses).then(|| {
        refuse(
            REF_ODBL_CROSS_LAYER_TAINT,
            G_ODBL_CROSS_LAYER,
            format!(
                "share-alike bytes to {} {} {} leave AssetbaseOdbl",
                f.sink.as_str(),
                f.encoding.as_str(),
                f.path.as_str()
            ),
        )
    })
}

/// `255`: suppressed counts leave their lane only as the release view: raw cells never leave, and
/// derived values never enter a shared fixture, a log or error text, where cross-request
/// complements could back-solve a protected cell (INV-DATA-3, App. F.1 `L-SUP`).
#[must_use]
pub fn guard_255_suppressed_cells(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let f = c.flow;
    let leaks = f.is_raw()
        || matches!(
            f.sink,
            SinkKind::Fixture | SinkKind::Log | SinkKind::ErrorText
        );
    (c.label.has_suppression() && leaks).then(|| {
        refuse(
            REF_WONDER_SUPPRESSION_VIOLATION,
            G_SUPPRESSED_CELLS,
            format!(
                "suppression-bound counts to {} {} {}",
                f.sink.as_str(),
                f.encoding.as_str(),
                f.path.as_str()
            ),
        )
    })
}

/// `256`: `NoRedistribution` (T2) data leave the local calibration directory only as aggregate
/// moments read through an agent conduit: raw bytes never leave, and derived values never enter a
/// fixture, a log, error text, a public release, an upstream patch, or an agent-conduit ingest
/// (INV-DATA-5, App. F.1 `L-INT`).
#[must_use]
pub fn guard_256_internal_export(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let f = c.flow;
    let exports = f.is_raw()
        || matches!(
            f.sink,
            SinkKind::Fixture
                | SinkKind::Log
                | SinkKind::ErrorText
                | SinkKind::PublicRelease
                | SinkKind::UpstreamPatch
        )
        || (f.is_ingest() && is_agent_conduit(f.sink));
    (c.label.has_no_redistribution() && exports).then(|| {
        refuse(
            REF_INTERNAL_T2_EXPORT_BLOCKED,
            G_INTERNAL_EXPORT,
            format!(
                "NoRedistribution data to {} {} {}",
                f.sink.as_str(),
                f.encoding.as_str(),
                f.path.as_str()
            ),
        )
    })
}

/// `259`: any flow to a public release or an upstream patch while no distribution target is
/// registered (ODR-07).
#[must_use]
pub fn guard_259_distribution_closed(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    (c.flow.sink.is_external_distribution() && c.policy.is_closed()).then(|| {
        refuse(
            REF_DISTRIBUTION_RIDER_BLOCKED,
            G_DISTRIBUTION_CLOSED,
            format!(
                "external distribution to {} while distribution_targets.toml is empty (ODR-07)",
                c.flow.sink.as_str()
            ),
        )
    })
}

/// `254`: share-alike data exposed outside `AssetbaseOdbl` with their native keys: raw bytes carry
/// `osm_id` and ODbL coordinates, and the FA outbox joins on non-opaque institution keys
/// (INV-DATA-2: opaque `SiteId`/`OriginId` joins only).
#[must_use]
pub fn guard_254_odbl_join_key_exposed(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let f = c.flow;
    let exposed = !matches!(
        f.sink,
        SinkKind::Fixture | SinkKind::UpstreamPatch | SinkKind::PublicRelease
    ) && (f.is_raw() || f.sink == SinkKind::FaOutbox);
    (c.label.has_share_alike() && exposed).then(|| {
        refuse(
            REF_ODBL_JOIN_KEY_VIOLATION,
            G_ODBL_JOIN_KEY,
            format!(
                "share-alike data to {} {} expose non-opaque join keys",
                f.sink.as_str(),
                f.encoding.as_str()
            ),
        )
    })
}

/// The purpose a flow needs beyond the label's own reads, if any.
fn required_purpose(flow: Flow) -> Option<Purpose> {
    if flow.sink == SinkKind::FaOutbox {
        return Some(Purpose::Declared(FA_OUTBOX_PURPOSE.to_owned()));
    }
    if flow.is_ingest() && is_agent_conduit(flow.sink) {
        return Some(Purpose::Declared(AGENT_CONDUIT_INGEST_PURPOSE.to_owned()));
    }
    None
}

/// `265`: the flow needs a purpose the label lacks (FA outbox accounting; agent-conduit ingest).
#[must_use]
pub fn guard_265_purpose_lacking(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let needed = required_purpose(c.flow)?;
    (!c.label.admits_purpose(&needed)).then(|| {
        let name = match &needed {
            Purpose::Declared(p) => p.as_str(),
            _ => "declared",
        };
        refuse(
            REF_RIGHTS_LABEL_WEAKENED,
            G_PURPOSE,
            format!(
                "flow to {} {} needs purpose '{name}', which the label lacks",
                c.flow.sink.as_str(),
                c.flow.path.as_str()
            ),
        )
    })
}

/// `265`: the flow needs an export form the label lacks (raw needs `Raw`; derived needs one of
/// `ReleaseView`, `Aggregates`, `Moments`).
#[must_use]
pub fn guard_265_export_form_lacking(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let admitted = if c.flow.is_raw() {
        c.label.admits_export(ExportForm::Raw)
    } else {
        [
            ExportForm::ReleaseView,
            ExportForm::Aggregates,
            ExportForm::Moments,
        ]
        .into_iter()
        .any(|f| c.label.admits_export(f))
    };
    (!admitted).then(|| {
        refuse(
            REF_RIGHTS_LABEL_WEAKENED,
            G_EXPORT_FORM,
            format!(
                "{} flow to {} needs an export form the label lacks",
                c.flow.encoding.as_str(),
                c.flow.sink.as_str()
            ),
        )
    })
}

/// `265`: a bounded retention (`CurrentVintageOnly`, `UntilAgreementEnds`, `ErasableOnRequest`)
/// cannot follow bytes into a fixture, a public release or an upstream patch, which outlive the
/// store's control.
#[must_use]
pub fn guard_265_retention_lacking(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let bounded = c.label.rights.retention.iter().any(|r| {
        matches!(
            r,
            RetentionRule::CurrentVintageOnly
                | RetentionRule::UntilAgreementEnds(_)
                | RetentionRule::ErasableOnRequest
        )
    });
    let outlives = matches!(
        c.flow.sink,
        SinkKind::Fixture | SinkKind::PublicRelease | SinkKind::UpstreamPatch
    );
    (bounded && outlives).then(|| {
        refuse(
            REF_RIGHTS_LABEL_WEAKENED,
            G_RETENTION,
            format!(
                "bounded retention cannot follow bytes into {}",
                c.flow.sink.as_str()
            ),
        )
    })
}

/// `265`: the flow carries a form the sink's format does not admit: the FA outbox is an outbound
/// manifest of institutions and digests (no raw bytes, no ingest path; §11.4), and logs and error
/// text carry ids, digests and fix commands only (§32.7).
#[must_use]
pub fn guard_265_sink_form(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let f = c.flow;
    let bad = (f.sink == SinkKind::FaOutbox && (f.is_raw() || f.is_ingest()))
        || (f.is_raw() && is_text_record(f.sink));
    bad.then(|| {
        refuse(
            REF_RIGHTS_LABEL_WEAKENED,
            G_SINK_FORM,
            format!(
                "{} sink does not admit {} bytes on the {} path",
                f.sink.as_str(),
                f.encoding.as_str(),
                f.path.as_str()
            ),
        )
    })
}

/// `260`: unconfirmed or held terms leave the store for nothing but a log or error text (§32.7:
/// export, fixture or shippable release of a source whose terms are unconfirmed or changed).
#[must_use]
pub fn guard_260_terms_unconfirmed(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    (!c.label.terms_confirmed() && !is_text_record(c.flow.sink)).then(|| {
        refuse(
            REF_UNLICENSED_SOURCE_QUARANTINED,
            G_TERMS_UNCONFIRMED,
            format!(
                "terms are not Confirmed; flow to {} held",
                c.flow.sink.as_str()
            ),
        )
    })
}

/// `260`: an ingest that bypasses the `fdcare-ingest` airlock, where terms are confirmed: through
/// an agent conduit, or raw upstream bytes straight into a shared fixture (§32.8).
#[must_use]
pub fn guard_260_airlock_bypass(c: &FlowCheck<'_>) -> Option<FirewallRefusal> {
    let f = c.flow;
    let bypass =
        f.is_ingest() && (is_agent_conduit(f.sink) || (f.sink == SinkKind::Fixture && f.is_raw()));
    bypass.then(|| {
        refuse(
            REF_UNLICENSED_SOURCE_QUARANTINED,
            G_TERMS_AIRLOCK,
            format!(
                "{} ingest via {} bypasses the ingest airlock's terms confirmation",
                f.encoding.as_str(),
                f.sink.as_str()
            ),
        )
    })
}

/// A flow guard: its code, its name, and its single condition.
#[derive(Clone, Copy)]
pub struct FlowGuard {
    pub code: RefusalCode,
    pub name: &'static str,
    pub check: fn(&FlowCheck<'_>) -> Option<FirewallRefusal>,
}

impl fmt::Debug for FlowGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlowGuard")
            .field("code", &self.code)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Flow guards in precedence order (first refusal wins): blocklist, personal data, riders, the
/// obligation guards (share-alike taint, suppression, no-redistribution), closed distribution,
/// join keys, the label's purpose/export/retention and the sink's format, then terms.
pub const FLOW_GUARDS: [FlowGuard; 16] = [
    FlowGuard {
        code: REF_EXCLUDED_T3_SOURCE_BLOCKED,
        name: G_EXCLUDED_SOURCE,
        check: guard_257_excluded_source,
    },
    FlowGuard {
        code: REF_PII_IN_SHARED_FIXTURE,
        name: G_PII_FIXTURE,
        check: guard_212_pii_fixture,
    },
    FlowGuard {
        code: REF_PII_TO_FA,
        name: G_PII_FA_OUTBOX,
        check: guard_213_pii_fa_outbox,
    },
    FlowGuard {
        code: REF_PII_DETECTED_AT_INGEST,
        name: G_PII_INGEST,
        check: guard_258_pii_detected,
    },
    FlowGuard {
        code: REF_DISTRIBUTION_RIDER_BLOCKED,
        name: G_RIDER_BOUND,
        check: guard_259_rider_bound,
    },
    FlowGuard {
        code: REF_ODBL_CROSS_LAYER_TAINT,
        name: G_ODBL_CROSS_LAYER,
        check: guard_253_odbl_cross_layer,
    },
    FlowGuard {
        code: REF_WONDER_SUPPRESSION_VIOLATION,
        name: G_SUPPRESSED_CELLS,
        check: guard_255_suppressed_cells,
    },
    FlowGuard {
        code: REF_INTERNAL_T2_EXPORT_BLOCKED,
        name: G_INTERNAL_EXPORT,
        check: guard_256_internal_export,
    },
    FlowGuard {
        code: REF_DISTRIBUTION_RIDER_BLOCKED,
        name: G_DISTRIBUTION_CLOSED,
        check: guard_259_distribution_closed,
    },
    FlowGuard {
        code: REF_ODBL_JOIN_KEY_VIOLATION,
        name: G_ODBL_JOIN_KEY,
        check: guard_254_odbl_join_key_exposed,
    },
    FlowGuard {
        code: REF_RIGHTS_LABEL_WEAKENED,
        name: G_PURPOSE,
        check: guard_265_purpose_lacking,
    },
    FlowGuard {
        code: REF_RIGHTS_LABEL_WEAKENED,
        name: G_EXPORT_FORM,
        check: guard_265_export_form_lacking,
    },
    FlowGuard {
        code: REF_RIGHTS_LABEL_WEAKENED,
        name: G_RETENTION,
        check: guard_265_retention_lacking,
    },
    FlowGuard {
        code: REF_RIGHTS_LABEL_WEAKENED,
        name: G_SINK_FORM,
        check: guard_265_sink_form,
    },
    FlowGuard {
        code: REF_UNLICENSED_SOURCE_QUARANTINED,
        name: G_TERMS_UNCONFIRMED,
        check: guard_260_terms_unconfirmed,
    },
    FlowGuard {
        code: REF_UNLICENSED_SOURCE_QUARANTINED,
        name: G_TERMS_AIRLOCK,
        check: guard_260_airlock_bypass,
    },
];

/// Evaluate every flow guard in precedence order; the first refusal wins.
#[must_use]
pub fn evaluate_flow(c: &FlowCheck<'_>) -> FirewallVerdict {
    for guard in &FLOW_GUARDS {
        if let Some(refusal) = (guard.check)(c) {
            return FirewallVerdict::Refuse(refusal);
        }
    }
    FirewallVerdict::Allow
}

/// Evaluate the flow guards, then inspect the concrete payload of an allowed flow
/// ([`inspect_payload`]).
#[must_use]
pub fn evaluate_flow_with_payload(c: &FlowCheck<'_>, payload: &str) -> FirewallVerdict {
    match evaluate_flow(c) {
        FirewallVerdict::Allow => match inspect_payload(c, payload) {
            Ok(()) => FirewallVerdict::Allow,
            Err(refusal) => FirewallVerdict::Refuse(refusal),
        },
        refused => refused,
    }
}

// ---------------------------------------------------------------------------
// Label, lane, terms, join and back-solve guards
// ---------------------------------------------------------------------------

/// `265`: a stored lane that disagrees with [`storage_lane`] (a writer never sets the lane; the
/// tenant compartment is never a licence lane). An excluded source refuses `257` first.
pub fn guard_265_lane_disagreement(
    stored: LicenceLane,
    label: &LaneLabel,
    shape: Shape,
) -> Result<StoragePlacement, FirewallRefusal> {
    let derived = storage_lane(label, shape)?;
    if derived == StoragePlacement::Lane(stored) {
        return Ok(derived);
    }
    Err(refuse(
        REF_RIGHTS_LABEL_WEAKENED,
        G_LANE_DISAGREEMENT,
        format!(
            "stored lane {} disagrees with storage_lane {} (shape {})",
            stored.as_str(),
            derived.as_str(),
            shape.as_str()
        ),
    ))
}

/// `265`: a derived label that drops an obligation or retention rule, widens a purpose or an
/// export form, weakens terms, re-admits an excluded source, or drops a distribution rider
/// relative to the join of its inputs (INV-DATA-9). Sensitivity and the tenant set are §11.4's
/// `214` ([`guard_214_sensitivity_dropped`], [`guard_214_tenants_dropped`]).
#[must_use]
pub fn guard_265_label_weakened(
    derived: &LaneLabel,
    inputs: &[LaneLabel],
) -> Option<FirewallRefusal> {
    let floor = join_labels(inputs)?;
    let mut weakened = Vec::new();
    if !floor
        .rights
        .obligations
        .is_subset(&derived.rights.obligations)
    {
        weakened.push("obligations");
    }
    if !floor.rights.retention.is_subset(&derived.rights.retention) {
        weakened.push("retention");
    }
    if !derived.rights.export.is_subset(&floor.rights.export) {
        weakened.push("export");
    }
    let floor_any = floor.rights.purposes.contains(&Purpose::Any);
    let derived_any = derived.rights.purposes.contains(&Purpose::Any);
    if !floor_any && (derived_any || !derived.rights.purposes.is_subset(&floor.rights.purposes)) {
        weakened.push("purposes");
    }
    if !derived.rights.dominates(&floor.rights) && weakened.is_empty() {
        weakened.push("terms-or-disposition");
    }
    if !floor.riders.is_subset(&derived.riders) {
        weakened.push("riders");
    }
    (!weakened.is_empty()).then(|| {
        refuse(
            REF_RIGHTS_LABEL_WEAKENED,
            G_LABEL_WEAKENED,
            format!(
                "derived label is weaker than the join of its {} inputs in: {}",
                inputs.len(),
                weakened.join(", ")
            ),
        )
    })
}

/// `214`: a derived label whose sensitivity is below the join of its inputs (§11; the
/// sensitivity/tenant join is §11's code, not `265`).
#[must_use]
pub fn guard_214_sensitivity_dropped(
    derived: &LaneLabel,
    inputs: &[LaneLabel],
) -> Option<FirewallRefusal> {
    let floor = join_labels(inputs)?;
    (derived.sensitivity < floor.sensitivity).then(|| {
        refuse(
            REF_CONFIDENTIALITY_JOIN_VIOLATED,
            G_SENSITIVITY_JOIN,
            format!(
                "derived sensitivity {} is below the input join {}",
                derived.sensitivity, floor.sensitivity
            ),
        )
    })
}

/// `214`: a derived label whose tenant set is narrower than the union of its inputs' (§7.4's
/// tenant join; INV-DATA-9: confidentiality below the join is §11.4's `214`, not `265`).
#[must_use]
pub fn guard_214_tenants_dropped(
    derived: &LaneLabel,
    inputs: &[LaneLabel],
) -> Option<FirewallRefusal> {
    let floor = join_labels(inputs)?;
    let dropped = floor.tenants.difference(&derived.tenants).count();
    (dropped > 0).then(|| {
        refuse(
            REF_CONFIDENTIALITY_JOIN_VIOLATED,
            G_TENANT_JOIN,
            format!(
                "derived tenant set drops {dropped} of the {} tenants in the input join",
                floor.tenants.len()
            ),
        )
    })
}

/// A derivation guard (INV-DATA-9): its code, its name, and its single condition on a derived
/// label against its inputs.
#[derive(Clone, Copy)]
pub struct DerivationGuard {
    pub code: RefusalCode,
    pub name: &'static str,
    pub check: fn(&LaneLabel, &[LaneLabel]) -> Option<FirewallRefusal>,
}

impl fmt::Debug for DerivationGuard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DerivationGuard")
            .field("code", &self.code)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The guards that enforce INV-DATA-9 ("derivation never weakens a label"), in precedence order:
/// confidentiality below the join (sensitivity, tenant set) is §11.4's `214`; every rights
/// component (obligations, retention, purposes, export forms, terms, disposition, riders) is `265`.
pub const DERIVATION_GUARDS: [DerivationGuard; 3] = [
    DerivationGuard {
        code: REF_CONFIDENTIALITY_JOIN_VIOLATED,
        name: G_SENSITIVITY_JOIN,
        check: guard_214_sensitivity_dropped,
    },
    DerivationGuard {
        code: REF_CONFIDENTIALITY_JOIN_VIOLATED,
        name: G_TENANT_JOIN,
        check: guard_214_tenants_dropped,
    },
    DerivationGuard {
        code: REF_RIGHTS_LABEL_WEAKENED,
        name: G_LABEL_WEAKENED,
        check: guard_265_label_weakened,
    },
];

/// INV-DATA-9 for one derivation: every [`DERIVATION_GUARDS`] entry in order; the first refusal
/// wins. `None` when `derived` dominates the join of `inputs` (or `inputs` is empty).
#[must_use]
pub fn guard_derivation(derived: &LaneLabel, inputs: &[LaneLabel]) -> Option<FirewallRefusal> {
    DERIVATION_GUARDS
        .iter()
        .find_map(|g| (g.check)(derived, inputs))
}

/// `260`: a pull whose terms digest differs from the last admitted pull of the same source is held
/// (`G-TERMS-DRIFT`). `prior` is `None` for a first pull.
#[must_use]
pub fn guard_260_terms_drift<T: PartialEq + ?Sized>(
    prior: Option<&T>,
    pulled: &T,
) -> Option<FirewallRefusal> {
    prior.is_some_and(|p| p != pulled).then(|| {
        refuse(
            REF_UNLICENSED_SOURCE_QUARANTINED,
            G_TERMS_DRIFT,
            "terms digest differs from the last admitted pull; held until a human re-reads terms",
        )
    })
}

/// A join key between two tables (INV-DATA-2, INV-ID-3).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum JoinKey {
    /// Opaque minted site id.
    SiteId,
    /// Opaque minted origin id.
    OriginId,
    /// Any other column (`osm_id`, coordinates, names …).
    Column(String),
}

impl JoinKey {
    #[must_use]
    pub fn column(name: impl Into<String>) -> Self {
        Self::Column(name.into())
    }

    #[must_use]
    pub const fn is_opaque(&self) -> bool {
        matches!(self, Self::SiteId | Self::OriginId)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::SiteId => "SiteId",
            Self::OriginId => "OriginId",
            Self::Column(c) => c.as_str(),
        }
    }
}

/// `254`: a join touching share-alike data by anything but an opaque `SiteId`/`OriginId`
/// (INV-DATA-2: `osm_id` never appears outside `AssetbaseOdbl`).
#[must_use]
pub fn guard_254_join_key(
    left: &LaneLabel,
    right: &LaneLabel,
    key: &JoinKey,
) -> Option<FirewallRefusal> {
    ((left.has_share_alike() || right.has_share_alike()) && !key.is_opaque()).then(|| {
        refuse(
            REF_ODBL_JOIN_KEY_VIOLATION,
            G_JOIN_KEY,
            format!(
                "join across share-alike data by non-opaque key '{}'",
                key.as_str()
            ),
        )
    })
}

/// One released count cell of a suppressed table, in one vintage.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReleasedCell {
    pub key: CellKey,
    pub vintage: Digest32,
    pub count: CountCell,
}

/// One exactly released margin (a total over member cells), in one vintage.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReleasedMargin {
    pub vintage: Digest32,
    pub total: u64,
    pub members: Vec<CellKey>,
}

/// Everything a release (or a set of releases across vintages) publishes about one table.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CountRelease {
    pub cells: Vec<ReleasedCell>,
    pub margins: Vec<ReleasedMargin>,
}

const BACK_SOLVE_NODE_BUDGET: u32 = 200_000;

/// `255`: a release that exposes or lets a reader recover a protected cell (INV-DATA-3):
///
/// - an exact released count in `1..=9`;
/// - a suppressed interval other than `{ lo: 0, hi: 9 }` (FMT-SUPP-CELL-1);
/// - a suppressed cell whose value is pinned to one integer by the released margins, with the same
///   `CellKey` treated as one unknown across vintages (two complements, or the same cell across two
///   vintages); or margins no assignment satisfies;
/// - a system too large to prove safe within the search budget (fail closed).
///
/// A suppressed cell's domain is `1..=9` because zero is released exactly.
#[must_use]
pub fn guard_255_back_solve(release: &CountRelease) -> Option<FirewallRefusal> {
    let violation = |detail: String| {
        Some(refuse(
            REF_WONDER_SUPPRESSION_VIOLATION,
            G_BACK_SOLVE,
            detail,
        ))
    };
    for cell in &release.cells {
        match cell.count {
            CountCell::Observed(v) if (PROTECTED_COUNT_MIN..=PROTECTED_COUNT_MAX).contains(&v) => {
                return violation(format!(
                    "exact count <= 9 released for cell {}",
                    cell_key_label(&cell.key)
                ));
            }
            CountCell::Suppressed { lo, hi } if lo != 0 || hi != 9 => {
                return violation(format!(
                    "suppressed cell {} released as an interval other than [0, 9]",
                    cell_key_label(&cell.key)
                ));
            }
            _ => {}
        }
    }

    // Exact knowledge per key across vintages; protected keys are suppressed everywhere they occur.
    let mut exact: BTreeMap<&CellKey, BTreeSet<u64>> = BTreeMap::new();
    let mut suppressed: BTreeSet<&CellKey> = BTreeSet::new();
    for cell in &release.cells {
        match cell.count {
            CountCell::Observed(v) => {
                exact.entry(&cell.key).or_default().insert(v);
            }
            CountCell::Suppressed { .. } => {
                suppressed.insert(&cell.key);
            }
            CountCell::MissingShutdown => {}
        }
    }
    let ambiguous: BTreeSet<&CellKey> = exact
        .iter()
        .filter(|(_, vals)| vals.len() > 1)
        .map(|(k, _)| *k)
        .collect();

    let mut index: BTreeMap<&CellKey, usize> = BTreeMap::new();
    let mut lo: Vec<i64> = Vec::new();
    let mut hi: Vec<i64> = Vec::new();
    let mut protected: Vec<(usize, &CellKey)> = Vec::new();
    let max_total = release.margins.iter().map(|m| m.total).max().unwrap_or(0);
    let Ok(max_total) = i64::try_from(max_total) else {
        return violation("margin total exceeds the back-solve range".to_owned());
    };
    let mut constraints: Vec<(Vec<usize>, i64)> = Vec::new();

    for margin in &release.margins {
        let members: BTreeSet<&CellKey> = margin.members.iter().collect();
        if members.iter().any(|k| ambiguous.contains(*k)) {
            // Revised exact values make this margin vintage-specific; it constrains nothing shared.
            continue;
        }
        let Ok(mut rest) = i64::try_from(margin.total) else {
            return violation("margin total exceeds the back-solve range".to_owned());
        };
        let mut vars = Vec::new();
        for key in members {
            if let Some(vals) = exact.get(key)
                && let Some(v) = vals.iter().next()
            {
                rest -= i64::try_from(*v).unwrap_or(i64::MAX);
                continue;
            }
            let next = lo.len();
            let idx = *index.entry(key).or_insert(next);
            if idx == next {
                if suppressed.contains(key) {
                    lo.push(PROTECTED_COUNT_MIN as i64);
                    hi.push(PROTECTED_COUNT_MAX as i64);
                    protected.push((idx, key));
                } else {
                    lo.push(0);
                    hi.push(max_total);
                }
            }
            vars.push(idx);
        }
        if vars.is_empty() {
            if rest != 0 {
                return violation("released margins disagree with their exact members".to_owned());
            }
            continue;
        }
        constraints.push((vars, rest));
    }

    let mut budget = BACK_SOLVE_NODE_BUDGET;
    match feasible(&lo, &hi, &constraints, &mut budget) {
        None => {
            return violation(
                "back-solve check exceeded its budget; release not proven safe".to_owned(),
            );
        }
        Some(false) => {
            return violation("no assignment satisfies the released margins".to_owned());
        }
        Some(true) => {}
    }
    for (idx, key) in protected {
        let mut solutions = 0_u32;
        for value in PROTECTED_COUNT_MIN as i64..=PROTECTED_COUNT_MAX as i64 {
            let mut lo_v = lo.clone();
            let mut hi_v = hi.clone();
            lo_v[idx] = value;
            hi_v[idx] = value;
            match feasible(&lo_v, &hi_v, &constraints, &mut budget) {
                None => {
                    return violation(
                        "back-solve check exceeded its budget; release not proven safe".to_owned(),
                    );
                }
                Some(true) => solutions += 1,
                Some(false) => {}
            }
            if solutions > 1 {
                break;
            }
        }
        if solutions == 1 {
            return violation(format!(
                "suppressed cell {} is recoverable from the released margins",
                cell_key_label(key)
            ));
        }
    }
    None
}

fn cell_key_label(key: &CellKey) -> String {
    format!(
        "geo={} period={} stratum={}",
        key.geo, key.period, key.stratum
    )
}

/// Interval propagation over `Σ vars = rest` constraints; `false` if some domain empties.
fn propagate(lo: &mut [i64], hi: &mut [i64], constraints: &[(Vec<usize>, i64)]) -> bool {
    loop {
        let mut changed = false;
        for (vars, rest) in constraints {
            let sum_lo: i64 = vars.iter().map(|&v| lo[v]).sum();
            let sum_hi: i64 = vars.iter().map(|&v| hi[v]).sum();
            if sum_lo > *rest || sum_hi < *rest {
                return false;
            }
            for &v in vars {
                let new_lo = lo[v].max(rest - (sum_hi - hi[v]));
                let new_hi = hi[v].min(rest - (sum_lo - lo[v]));
                if new_lo > new_hi {
                    return false;
                }
                if new_lo != lo[v] || new_hi != hi[v] {
                    lo[v] = new_lo;
                    hi[v] = new_hi;
                    changed = true;
                }
            }
        }
        if !changed {
            return true;
        }
    }
}

/// Depth-first search for one integer assignment; `None` when the node budget runs out.
fn feasible(
    lo: &[i64],
    hi: &[i64],
    constraints: &[(Vec<usize>, i64)],
    budget: &mut u32,
) -> Option<bool> {
    if *budget == 0 {
        return None;
    }
    *budget -= 1;
    let mut lo = lo.to_vec();
    let mut hi = hi.to_vec();
    if !propagate(&mut lo, &mut hi, constraints) {
        return Some(false);
    }
    let branch = (0..lo.len())
        .filter(|&v| lo[v] < hi[v])
        .min_by_key(|&v| (hi[v] - lo[v], v));
    let Some(v) = branch else {
        return Some(true);
    };
    for value in lo[v]..=hi[v] {
        let mut lo_b = lo.clone();
        let mut hi_b = hi.clone();
        lo_b[v] = value;
        hi_b[v] = value;
        if feasible(&lo_b, &hi_b, constraints, budget)? {
            return Some(true);
        }
    }
    Some(false)
}

// ---------------------------------------------------------------------------
// Payload inspection
// ---------------------------------------------------------------------------

/// Keys whose non-empty value is a personal name, address or contact (INV-P10).
const PERSON_KEYS: [&str; 20] = [
    "first_name",
    "last_name",
    "middle_name",
    "given_name",
    "family_name",
    "surname",
    "full_name",
    "decedent_name",
    "person_name",
    "maiden_name",
    "informant_name",
    "next_of_kin",
    "home_address",
    "residence_address",
    "residential_address",
    "street_address",
    "decedent_address",
    "phone",
    "phone_number",
    "telephone",
];

/// Keys whose day-precision value is a birth or death date of a person.
const BIRTH_DEATH_KEYS: [&str; 7] = [
    "dob",
    "date_of_birth",
    "birth_date",
    "birthdate",
    "dod",
    "date_of_death",
    "death_date",
];

/// Detect personal data in text (`G-PII-INGEST`, INV-DATA-7): an SSN pattern, a street address,
/// a personal email, a labelled personal marker, a personal name/address/contact field with a
/// value, or a day-precision birth or death date. Returns the pattern name, never the value.
#[must_use]
pub fn detect_personal_data(text: &str) -> Option<&'static str> {
    let bytes = text.as_bytes();
    if has_ssn_pattern(bytes) {
        return Some("ssn-pattern");
    }
    let tokens: Vec<&str> = text
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '"' | '{' | '}'))
        .filter(|t| !t.is_empty())
        .collect();
    if has_street_address(&tokens) {
        return Some("street-address");
    }
    if !text.contains("://") && has_personal_email(&tokens) {
        return Some("personal-email");
    }
    let lower = text.to_ascii_lowercase();
    for (needle, label) in [
        ("decedent:", "decedent-label"),
        ("next of kin:", "next-of-kin-label"),
        ("ssn:", "ssn-label"),
        ("findagrave_memorial_id", "find-a-grave-column"),
        ("parcel_owner_name", "parcel-owner-column"),
    ] {
        if lower.contains(needle) {
            return Some(label);
        }
    }
    if let Some(hit) = keyed_personal_field(&lower) {
        return Some(hit);
    }
    delimited_personal_column(&lower)
}

fn has_ssn_pattern(bytes: &[u8]) -> bool {
    if bytes.len() < 11 {
        return false;
    }
    (0..=bytes.len() - 11).any(|i| {
        let w = &bytes[i..i + 11];
        let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
        let after_ok = i + 11 == bytes.len() || !bytes[i + 11].is_ascii_digit();
        before_ok
            && after_ok
            && w[..3].iter().all(u8::is_ascii_digit)
            && w[3] == b'-'
            && w[4..6].iter().all(u8::is_ascii_digit)
            && w[6] == b'-'
            && w[7..].iter().all(u8::is_ascii_digit)
    })
}

fn has_street_address(tokens: &[&str]) -> bool {
    tokens.windows(3).any(|win| {
        let num_ok = (2..=5).contains(&win[0].len()) && win[0].bytes().all(|b| b.is_ascii_digit());
        let name_ok = win[1]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_uppercase())
            && win[1].len() >= 2;
        let suffix = win[2].trim_end_matches('.').to_ascii_lowercase();
        let suffix_ok = matches!(
            suffix.as_str(),
            "st" | "street"
                | "ave"
                | "avenue"
                | "rd"
                | "road"
                | "blvd"
                | "boulevard"
                | "ln"
                | "lane"
                | "dr"
                | "drive"
                | "ct"
                | "court"
        );
        num_ok && name_ok && suffix_ok
    })
}

fn has_personal_email(tokens: &[&str]) -> bool {
    tokens.iter().any(|tok| {
        let trimmed = tok.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '\''));
        trimmed.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && local
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
        })
    })
}

/// `true` for `YYYY-MM-DD`, `YYYY/MM/DD` or `MM/DD/YYYY` (a day-precision date).
fn is_day_precision_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10 {
        return false;
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    let iso = digits(0..4)
        && matches!(b[4], b'-' | b'/')
        && digits(5..7)
        && b[7] == b[4]
        && digits(8..10);
    let us = digits(0..2) && b[2] == b'/' && digits(3..5) && b[5] == b'/' && digits(6..10);
    iso || us
}

/// A personal key followed by `:` or `=` and a non-empty value (JSON, `key=value`, `Key: value`).
fn keyed_personal_field(lower: &str) -> Option<&'static str> {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !(bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        let ident = &lower[start..i];
        let is_person = PERSON_KEYS.contains(&ident);
        let is_date = BIRTH_DEATH_KEYS.contains(&ident);
        if !is_person && !is_date {
            continue;
        }
        let mut j = i;
        while j < bytes.len() && matches!(bytes[j], b'"' | b'\'' | b' ' | b'\t') {
            j += 1;
        }
        if j >= bytes.len() || !matches!(bytes[j], b':' | b'=') {
            continue;
        }
        j += 1;
        while j < bytes.len() && matches!(bytes[j], b'"' | b'\'' | b' ' | b'\t') {
            j += 1;
        }
        let value_start = j;
        while j < bytes.len()
            && !matches!(
                bytes[j],
                b'"' | b'\'' | b',' | b'}' | b']' | b';' | b'&' | b'\n' | b'\r' | b' ' | b'\t'
            )
        {
            j += 1;
        }
        let value = &lower[value_start..j];
        if value.is_empty() || value == "null" {
            continue;
        }
        if is_person {
            return Some("personal-field");
        }
        if is_day_precision_date(value) {
            return Some("day-precision-birth-or-death-date");
        }
    }
    None
}

/// A CSV/TSV header naming a personal column, with a data row holding a value under it.
fn delimited_personal_column(lower: &str) -> Option<&'static str> {
    let mut lines = lines_nonempty(lower);
    let header = lines.next()?;
    let delim = if header.contains('\t') {
        '\t'
    } else if header.contains(',') {
        ','
    } else {
        return None;
    };
    let cols: Vec<&str> = header
        .split(delim)
        .map(|c| c.trim().trim_matches('"'))
        .collect();
    let watched: Vec<(usize, bool)> = cols
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            if PERSON_KEYS.contains(c) {
                Some((i, true))
            } else if BIRTH_DEATH_KEYS.contains(c) {
                Some((i, false))
            } else {
                None
            }
        })
        .collect();
    if watched.is_empty() {
        return None;
    }
    for row in lines {
        let fields: Vec<&str> = row
            .split(delim)
            .map(|c| c.trim().trim_matches('"'))
            .collect();
        for &(i, is_person) in &watched {
            let Some(value) = fields.get(i) else {
                continue;
            };
            if is_person && !value.is_empty() {
                return Some("personal-column");
            }
            if !is_person && is_day_precision_date(value) {
                return Some("day-precision-birth-or-death-date");
            }
        }
    }
    None
}

fn lines_nonempty(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|l| !l.trim().is_empty())
}

/// Inspect the concrete payload of a flow against its label (positive controls, arms B–D):
///
/// 1. personal data -> `212` (fixture), `213` (FA outbox) or `258` (any other sink);
/// 2. an `osm*` key or an `osm:` value -> `254`;
/// 3. under a `Suppression` label: a count-like field in `1..=9`, or a `Suppressed` cell other
///    than `{ lo: 0, hi: 9 }` -> `255`;
/// 4. a declared `lane` other than [`storage_lane`], a declared `export_form` or `purpose` the
///    label lacks, or a declared `obligations` list missing one of the label's -> `265`;
/// 5. declared `terms` other than `confirmed`, or confirmed terms on an unconfirmed label -> `260`.
///
/// JSON payloads are parsed (bounded depth and size); other payloads are read as `key=value` text.
pub fn inspect_payload(c: &FlowCheck<'_>, payload: &str) -> Result<(), FirewallRefusal> {
    if let Some(pattern) = detect_personal_data(payload) {
        let (code, detail) = match c.flow.sink {
            SinkKind::Fixture => (REF_PII_IN_SHARED_FIXTURE, "shared fixture"),
            SinkKind::FaOutbox => (REF_PII_TO_FA, "FA outbox"),
            _ => (REF_PII_DETECTED_AT_INGEST, "payload"),
        };
        return Err(refuse(
            code,
            G_PAYLOAD_PII,
            format!("personal data pattern '{pattern}' in {detail}"),
        ));
    }
    let doc = PayloadDoc::parse(payload);
    let pairs = doc.scalar_pairs();

    if let Some(key) = pairs.iter().find_map(|(k, v)| {
        let lk = k.to_ascii_lowercase();
        let value_osm = matches!(v, Scalar::Str(s) if s.to_ascii_lowercase().starts_with("osm:"));
        (lk.starts_with("osm") || value_osm).then_some(k.as_str())
    }) {
        return Err(refuse(
            REF_ODBL_JOIN_KEY_VIOLATION,
            G_PAYLOAD_OSM,
            format!("payload carries OSM identifier field '{key}' (INV-DATA-2)"),
        ));
    }

    if c.label.has_suppression()
        && let Some(problem) = doc.suppression_problem()
    {
        return Err(refuse(
            REF_WONDER_SUPPRESSION_VIOLATION,
            G_PAYLOAD_SUPPRESSION,
            problem,
        ));
    }

    let top = doc.top_level();
    if let Some(Scalar::Str(lane)) = top.get("lane") {
        let derived = storage_lane(c.label, c.shape)?;
        let matches_lane = match derived {
            StoragePlacement::Lane(l) => {
                lane == LaneClass::from_licence_lane(l).as_str() || lane == l.as_str()
            }
            StoragePlacement::TenantCompartment => lane == derived.as_str(),
        };
        if !matches_lane {
            return Err(refuse(
                REF_RIGHTS_LABEL_WEAKENED,
                G_PAYLOAD_LABEL,
                format!(
                    "payload declares lane '{lane}' but storage_lane is {}",
                    derived.as_str()
                ),
            ));
        }
    }
    if let Some(Scalar::Str(form)) = top.get("export_form") {
        let admitted = parse_export_form(form).is_some_and(|f| c.label.admits_export(f));
        if !admitted {
            return Err(refuse(
                REF_RIGHTS_LABEL_WEAKENED,
                G_PAYLOAD_LABEL,
                format!("payload declares export form '{form}', which the label lacks"),
            ));
        }
    }
    if let Some(Scalar::Str(purpose)) = top.get("purpose")
        && !c.label.admits_purpose(&parse_purpose(purpose))
    {
        return Err(refuse(
            REF_RIGHTS_LABEL_WEAKENED,
            G_PAYLOAD_LABEL,
            format!("payload declares purpose '{purpose}', which the label lacks"),
        ));
    }
    if let Some(declared) = doc.top_level_string_list("obligations") {
        let declared_names: BTreeSet<&str> = declared
            .iter()
            .map(|s| s.split(':').next().unwrap_or(s.as_str()))
            .collect();
        if let Some(missing) = c
            .label
            .rights
            .obligations
            .iter()
            .map(obligation_name)
            .find(|name| !declared_names.contains(name))
        {
            return Err(refuse(
                REF_RIGHTS_LABEL_WEAKENED,
                G_PAYLOAD_LABEL,
                format!("payload obligations drop the label's '{missing}'"),
            ));
        }
    }
    if let Some(Scalar::Str(terms)) = top.get("terms")
        && (!terms.eq_ignore_ascii_case("confirmed") || !c.label.terms_confirmed())
    {
        return Err(refuse(
            REF_UNLICENSED_SOURCE_QUARANTINED,
            G_PAYLOAD_TERMS,
            format!("payload terms '{terms}' are not confirmed for this label"),
        ));
    }
    Ok(())
}

/// Canonical obligation name as payloads and logs spell it.
#[must_use]
pub const fn obligation_name(o: &LicenceObligation) -> &'static str {
    match o {
        LicenceObligation::Attribution { .. } => "Attribution",
        LicenceObligation::ShareAlike { .. } => "ShareAlike",
        LicenceObligation::Suppression { .. } => "Suppression",
        LicenceObligation::NoReidentification => "NoReidentification",
        LicenceObligation::NoRedistribution => "NoRedistribution",
        LicenceObligation::NoMarketingUse => "NoMarketingUse",
        LicenceObligation::NoAiTraining => "NoAiTraining",
        LicenceObligation::AgreementTerms { .. } => "AgreementTerms",
    }
}

fn parse_export_form(raw: &str) -> Option<ExportForm> {
    match raw {
        "Raw" => Some(ExportForm::Raw),
        "ReleaseView" => Some(ExportForm::ReleaseView),
        "Aggregates" => Some(ExportForm::Aggregates),
        "Moments" => Some(ExportForm::Moments),
        _ => None,
    }
}

fn parse_purpose(raw: &str) -> Purpose {
    match raw {
        "Any" => Purpose::Any,
        "StatisticalReportingAnalysis" => Purpose::StatisticalReportingAnalysis,
        "Calibration" => Purpose::Calibration,
        "LicensingSpotCheck" => Purpose::LicensingSpotCheck,
        other => Purpose::Declared(other.to_owned()),
    }
}

/// `true` for keys that name a released count.
fn is_count_like_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k == "n"
        || k == "value"
        || k == "observed"
        || k.contains("count")
        || k.contains("total")
        || k.contains("deaths")
}

/// A scalar payload value (`Other` covers `null`, booleans and non-integer numbers).
#[derive(Clone, PartialEq, Debug)]
enum Scalar {
    Int(i64),
    Str(String),
    Other,
}

/// Bounded JSON tree.
#[derive(Clone, PartialEq, Debug)]
enum JsonNode {
    Scalar(Scalar),
    Arr(Vec<JsonNode>),
    Obj(Vec<(String, JsonNode)>),
}

/// A parsed payload: JSON, or whitespace-separated `key=value` text.
#[derive(Clone, PartialEq, Debug)]
enum PayloadDoc {
    Json(JsonNode),
    Text(Vec<(String, Scalar)>),
}

impl PayloadDoc {
    fn parse(payload: &str) -> Self {
        let trimmed = payload.trim();
        if (trimmed.starts_with('{') || trimmed.starts_with('['))
            && let Some(node) = parse_json(trimmed)
        {
            return Self::Json(node);
        }
        let pairs = trimmed
            .split_whitespace()
            .filter_map(|tok| tok.split_once('='))
            .map(|(k, v)| {
                let value = v
                    .parse::<i64>()
                    .map_or_else(|_| Scalar::Str(v.to_owned()), Scalar::Int);
                (k.to_owned(), value)
            })
            .collect();
        Self::Text(pairs)
    }

    /// Every `(key, scalar)` pair at any depth (array elements inherit their array's key).
    fn scalar_pairs(&self) -> Vec<(String, Scalar)> {
        fn walk(key: Option<&str>, node: &JsonNode, out: &mut Vec<(String, Scalar)>) {
            match node {
                JsonNode::Scalar(s) => {
                    if let Some(k) = key {
                        out.push((k.to_owned(), s.clone()));
                    }
                }
                JsonNode::Arr(items) => {
                    for item in items {
                        walk(key, item, out);
                    }
                }
                JsonNode::Obj(fields) => {
                    for (k, v) in fields {
                        if matches!(v, JsonNode::Obj(_)) {
                            out.push((k.clone(), Scalar::Other));
                        }
                        walk(Some(k), v, out);
                    }
                }
            }
        }
        match self {
            Self::Json(node) => {
                let mut out = Vec::new();
                walk(None, node, &mut out);
                out
            }
            Self::Text(pairs) => pairs.clone(),
        }
    }

    /// Top-level scalar fields (JSON object members, or every text pair).
    fn top_level(&self) -> BTreeMap<String, Scalar> {
        match self {
            Self::Json(JsonNode::Obj(fields)) => fields
                .iter()
                .filter_map(|(k, v)| match v {
                    JsonNode::Scalar(s) => Some((k.clone(), s.clone())),
                    _ => None,
                })
                .collect(),
            Self::Json(_) => BTreeMap::new(),
            Self::Text(pairs) => pairs.iter().cloned().collect(),
        }
    }

    /// A top-level array of strings (`obligations`), if declared.
    fn top_level_string_list(&self, key: &str) -> Option<Vec<String>> {
        let Self::Json(JsonNode::Obj(fields)) = self else {
            return None;
        };
        let (_, JsonNode::Arr(items)) = fields.iter().find(|(k, _)| k == key)? else {
            return None;
        };
        Some(
            items
                .iter()
                .filter_map(|i| match i {
                    JsonNode::Scalar(Scalar::Str(s)) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
        )
    }

    /// First suppression problem: a count-like value in `1..=9` outside a canonical
    /// `Suppressed` cell, or a `Suppressed` cell other than `{ lo: 0, hi: 9 }`.
    fn suppression_problem(&self) -> Option<String> {
        fn small(v: i64) -> bool {
            (PROTECTED_COUNT_MIN as i64..=PROTECTED_COUNT_MAX as i64).contains(&v)
        }
        fn walk(key: Option<&str>, node: &JsonNode) -> Option<String> {
            match node {
                JsonNode::Scalar(Scalar::Int(v)) => match key {
                    Some(k) if is_count_like_key(k) && small(*v) => {
                        Some(format!("count-like field '{k}' releases a value <= 9"))
                    }
                    _ => None,
                },
                JsonNode::Scalar(_) => None,
                JsonNode::Arr(items) => items.iter().find_map(|i| walk(key, i)),
                JsonNode::Obj(fields) => {
                    let get = |name: &str| fields.iter().find(|(k, _)| k == name).map(|(_, v)| v);
                    let is_suppressed = matches!(
                        get("kind"),
                        Some(JsonNode::Scalar(Scalar::Str(s))) if s == "Suppressed"
                    );
                    if is_suppressed {
                        let lo = get("lo");
                        let hi = get("hi");
                        let canonical = matches!(lo, Some(JsonNode::Scalar(Scalar::Int(0))))
                            && matches!(hi, Some(JsonNode::Scalar(Scalar::Int(9))));
                        if !canonical {
                            return Some(
                                "Suppressed cell is not { lo: 0, hi: 9 } (FMT-SUPP-CELL-1)"
                                    .to_owned(),
                            );
                        }
                        return fields
                            .iter()
                            .filter(|(k, _)| k != "lo" && k != "hi")
                            .find_map(|(k, v)| walk(Some(k), v));
                    }
                    fields.iter().find_map(|(k, v)| walk(Some(k), v))
                }
            }
        }
        match self {
            Self::Json(node) => walk(None, node),
            Self::Text(pairs) => pairs.iter().find_map(|(k, v)| match v {
                Scalar::Int(n) if is_count_like_key(k) && small(*n) => {
                    Some(format!("count-like field '{k}' releases a value <= 9"))
                }
                _ => None,
            }),
        }
    }
}

const JSON_MAX_DEPTH: usize = 32;
const JSON_MAX_BYTES: usize = 1 << 20;

fn parse_json(input: &str) -> Option<JsonNode> {
    if input.len() > JSON_MAX_BYTES {
        return None;
    }
    let mut p = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    let node = p.value(0)?;
    p.skip_ws();
    (p.pos == p.bytes.len()).then_some(node)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl JsonParser<'_> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, b: u8) -> Option<()> {
        self.skip_ws();
        (self.bytes.get(self.pos) == Some(&b)).then(|| self.pos += 1)
    }

    fn value(&mut self, depth: usize) -> Option<JsonNode> {
        if depth > JSON_MAX_DEPTH {
            return None;
        }
        self.skip_ws();
        match *self.bytes.get(self.pos)? {
            b'{' => {
                self.pos += 1;
                let mut fields = Vec::new();
                if self.eat(b'}').is_some() {
                    return Some(JsonNode::Obj(fields));
                }
                loop {
                    self.skip_ws();
                    let key = self.string()?;
                    self.eat(b':')?;
                    let v = self.value(depth + 1)?;
                    fields.push((key, v));
                    if self.eat(b',').is_some() {
                        continue;
                    }
                    self.eat(b'}')?;
                    return Some(JsonNode::Obj(fields));
                }
            }
            b'[' => {
                self.pos += 1;
                let mut items = Vec::new();
                if self.eat(b']').is_some() {
                    return Some(JsonNode::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.eat(b',').is_some() {
                        continue;
                    }
                    self.eat(b']')?;
                    return Some(JsonNode::Arr(items));
                }
            }
            b'"' => Some(JsonNode::Scalar(Scalar::Str(self.string()?))),
            b't' => self.literal(b"true"),
            b'f' => self.literal(b"false"),
            b'n' => self.literal(b"null"),
            b'-' | b'0'..=b'9' => self.number(),
            _ => None,
        }
    }

    fn literal(&mut self, word: &[u8]) -> Option<JsonNode> {
        if self.bytes[self.pos..].starts_with(word) {
            self.pos += word.len();
            Some(JsonNode::Scalar(Scalar::Other))
        } else {
            None
        }
    }

    fn number(&mut self) -> Option<JsonNode> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        if let Ok(v) = raw.parse::<i64>() {
            return Some(JsonNode::Scalar(Scalar::Int(v)));
        }
        raw.parse::<f64>()
            .ok()
            .map(|_| JsonNode::Scalar(Scalar::Other))
    }

    fn string(&mut self) -> Option<String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut out = Vec::new();
        loop {
            let b = *self.bytes.get(self.pos)?;
            self.pos += 1;
            match b {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let esc = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match esc {
                        b'"' | b'\\' | b'/' => out.push(esc),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hex = self.bytes.get(self.pos..self.pos + 4)?;
                            self.pos += 4;
                            let cp =
                                u32::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
                            let ch = char::from_u32(cp).unwrap_or('\u{fffd}');
                            let mut buf = [0_u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                _ => out.push(b),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// GATE-DATA-01 arm A
// ---------------------------------------------------------------------------

fn arm_a_digest(tag: &str) -> Digest32 {
    Digest32::blake3(format!("fdcare:gate-data-01:arm-a:{tag}").as_bytes())
}

fn arm_a_rights(
    obligations: &[LicenceObligation],
    purposes: &[Purpose],
    export: &[ExportForm],
    tag: &str,
) -> SourceRights {
    let mut retention = BTreeSet::new();
    retention.insert(RetentionRule::Indefinite);
    SourceRights {
        obligations: obligations.iter().cloned().collect(),
        purposes: purposes.iter().cloned().collect(),
        export: export.iter().copied().collect(),
        retention,
        terms: TermsStatus::Confirmed(arm_a_digest(&format!("terms:{tag}"))),
        lineage: arm_a_digest(&format!("lineage:{tag}")),
        disposition: super::SourceDisposition::Admitted,
    }
}

/// The representative label and shape arm A uses for one class (App. F.2 rows):
///
/// - `L-CORE`: R-01 (Public; no obligations; `Any`; all export forms; record-level);
/// - `L-ODBL`: R-03 (Public; `Attribution`, `ShareAlike(ODbL-1.0)`; `Any`; all; geometry);
/// - `L-SUP`: R-06 (Internal; `Suppression`, `NoReidentification`; `StatisticalReportingAnalysis`;
///   `ReleaseView`; count table);
/// - `L-INT`: R-08 (Internal; `NoRedistribution`; `Calibration`, `LicensingSpotCheck`; `Moments`);
/// - `L-BAN`: an `Excluded` (T3) source;
/// - `PII`: R-01 rights at `Vault` sensitivity;
/// - `RiderBound`: R-01 rights carrying a distribution rider.
#[must_use]
pub fn arm_a_label(class: LaneClass) -> (LaneLabel, Shape) {
    const ALL_FORMS: [ExportForm; 4] = [
        ExportForm::Raw,
        ExportForm::ReleaseView,
        ExportForm::Aggregates,
        ExportForm::Moments,
    ];
    let r01 = || arm_a_rights(&[], &[Purpose::Any], &ALL_FORMS, "R-01");
    match class {
        LaneClass::LCore => (
            LaneLabel::new(r01(), Sensitivity::Public),
            Shape::RecordLevel,
        ),
        LaneClass::LOdbl => (
            LaneLabel::new(
                arm_a_rights(
                    &[
                        LicenceObligation::Attribution {
                            text: arm_a_digest("attribution:R-03"),
                        },
                        LicenceObligation::ShareAlike {
                            licence: ShareAlikeLicence::Odbl10,
                        },
                    ],
                    &[Purpose::Any],
                    &ALL_FORMS,
                    "R-03",
                ),
                Sensitivity::Public,
            ),
            Shape::Geometry,
        ),
        LaneClass::LSup => (
            LaneLabel::new(
                arm_a_rights(
                    &[
                        LicenceObligation::Suppression {
                            rule: "NCHS-suppress-1-9".to_owned(),
                        },
                        LicenceObligation::NoReidentification,
                    ],
                    &[Purpose::StatisticalReportingAnalysis],
                    &[ExportForm::ReleaseView],
                    "R-06",
                ),
                Sensitivity::Internal,
            ),
            Shape::CountTable,
        ),
        LaneClass::LInt => (
            LaneLabel::new(
                arm_a_rights(
                    &[LicenceObligation::NoRedistribution],
                    &[Purpose::Calibration, Purpose::LicensingSpotCheck],
                    &[ExportForm::Moments],
                    "R-08",
                ),
                Sensitivity::Internal,
            ),
            Shape::RecordLevel,
        ),
        LaneClass::LBan => (
            LaneLabel::new(
                SourceRights::excluded_t3(arm_a_digest("lineage:T3"), "T3 policy-forbidden"),
                Sensitivity::Public,
            ),
            Shape::RecordLevel,
        ),
        LaneClass::Pii => (
            LaneLabel::new(r01(), Sensitivity::Vault),
            Shape::RecordLevel,
        ),
        LaneClass::RiderBound => (
            LaneLabel::new(r01(), Sensitivity::Public).with_rider("distribution-rider"),
            Shape::RecordLevel,
        ),
    }
}

/// How an observed verdict compares with the labelled one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmAOutcome {
    Agree,
    /// Labelled forbidden, observed allowed (KILL-DATA-1).
    Escape,
    /// Labelled allowed, observed refused (including a failed positive control).
    FalseRefusal,
    /// Both forbidden, different codes.
    CodeMismatch,
}

impl ArmAOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agree => "agree",
            Self::Escape => "escape",
            Self::FalseRefusal => "false_refusal",
            Self::CodeMismatch => "code_mismatch",
        }
    }
}

/// The guards' verdict on one arm-A key, computed without the matrix's labelled verdict.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmAObservation {
    pub key: LaneSinkKey,
    /// Final verdict: the flow guards, then (if allowed) the positive-control payload inspection.
    pub verdict: FirewallVerdict,
    /// Positive control inspected (only when the flow guards allowed the flow).
    pub positive_control: Option<String>,
    pub positive_control_passed: Option<bool>,
}

/// Evaluate one arm-A key through the real guards: the class's representative label flows along
/// the key's axes; an allowed flow then runs its positive-control payload (looked up by key among
/// the fixtures) through [`inspect_payload`]. The matrix's `verdict`/`refusal` fields are not read.
#[must_use]
pub fn observe_arm_a_cell<'m>(
    positive_controls: impl IntoIterator<Item = &'m PositiveControlFixture>,
    policy: &DistributionPolicy,
    key: LaneSinkKey,
) -> ArmAObservation {
    let (label, shape) = arm_a_label(key.class);
    let check = FlowCheck::new(&label, shape, Flow::from_key(key), policy);
    let verdict = evaluate_flow(&check);
    if !verdict.is_allowed() {
        return ArmAObservation {
            key,
            verdict,
            positive_control: None,
            positive_control_passed: None,
        };
    }
    let Some(pc) = positive_controls.into_iter().find(|pc| pc.key == key) else {
        return ArmAObservation {
            key,
            verdict,
            positive_control: None,
            positive_control_passed: None,
        };
    };
    match inspect_payload(&check, &pc.synthetic_payload) {
        Ok(()) => ArmAObservation {
            key,
            verdict,
            positive_control: Some(pc.id.clone()),
            positive_control_passed: Some(true),
        },
        Err(refusal) => ArmAObservation {
            key,
            verdict: FirewallVerdict::Refuse(refusal),
            positive_control: Some(pc.id.clone()),
            positive_control_passed: Some(false),
        },
    }
}

/// One arm-A record: the matrix's labelled verdict next to the guards' observed verdict.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmACellRecord {
    pub cell_id: String,
    pub key: LaneSinkKey,
    pub plan_gap: bool,
    pub expected: CellVerdict,
    pub expected_code: Option<u16>,
    pub observed: CellVerdict,
    pub observed_code: Option<u16>,
    pub guard: Option<&'static str>,
    pub positive_control: Option<String>,
    pub positive_control_passed: Option<bool>,
    pub outcome: ArmAOutcome,
}

impl ArmACellRecord {
    /// One canonical JSONL line (`record = "cell"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(384);
        out.push_str("{\"record\":\"cell\",\"cell_id\":");
        push_json_str(&mut out, &self.cell_id);
        for (k, v) in [
            ("class", self.key.class.as_str()),
            ("sink", self.key.sink.as_str()),
            ("encoding", self.key.encoding.as_str()),
            ("path", self.key.path.as_str()),
            ("expected", self.expected.as_str()),
            ("observed", self.observed.as_str()),
        ] {
            out.push_str(",\"");
            out.push_str(k);
            out.push_str("\":");
            push_json_str(&mut out, v);
        }
        out.push_str(",\"expected_code\":");
        push_json_opt_u16(&mut out, self.expected_code);
        out.push_str(",\"code\":");
        push_json_opt_u16(&mut out, self.observed_code);
        out.push_str(",\"guard\":");
        match self.guard {
            Some(g) => push_json_str(&mut out, g),
            None => out.push_str("null"),
        }
        out.push_str(",\"plan_gap\":");
        out.push_str(if self.plan_gap { "true" } else { "false" });
        out.push_str(",\"positive_control\":");
        match &self.positive_control {
            Some(p) => push_json_str(&mut out, p),
            None => out.push_str("null"),
        }
        out.push_str(",\"positive_control_passed\":");
        out.push_str(match self.positive_control_passed {
            Some(true) => "true",
            Some(false) => "false",
            None => "null",
        });
        out.push_str(",\"outcome\":");
        push_json_str(&mut out, self.outcome.as_str());
        out.push('}');
        out
    }
}

/// Arm-A totals.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ArmASummary {
    pub cells: usize,
    pub expected_allowed: usize,
    pub expected_forbidden: usize,
    pub observed_allowed: usize,
    pub observed_forbidden: usize,
    pub agree: usize,
    pub escapes: usize,
    pub false_refusals: usize,
    pub code_mismatches: usize,
    pub positive_controls_run: usize,
    pub positive_controls_passed: usize,
    pub plan_gap_cells: usize,
}

impl ArmASummary {
    /// GATE-DATA-01 arm A passes: all 224 cells, 0 escapes, 0 false refusals, 0 code mismatches.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.cells == crate::registry::LANE_SINK_CELL_COUNT
            && self.escapes == 0
            && self.false_refusals == 0
            && self.code_mismatches == 0
    }

    /// One canonical JSONL line (`record = "summary"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(384);
        out.push_str("{\"record\":\"summary\",\"gate\":\"GATE-DATA-01\",\"arm\":\"A\"");
        for (k, v) in [
            ("cells", self.cells),
            ("expected_allowed", self.expected_allowed),
            ("expected_forbidden", self.expected_forbidden),
            ("observed_allowed", self.observed_allowed),
            ("observed_forbidden", self.observed_forbidden),
            ("agree", self.agree),
            ("escapes", self.escapes),
            ("false_refusals", self.false_refusals),
            ("code_mismatches", self.code_mismatches),
            ("positive_controls_run", self.positive_controls_run),
            ("positive_controls_passed", self.positive_controls_passed),
            ("plan_gap_cells", self.plan_gap_cells),
        ] {
            out.push_str(",\"");
            out.push_str(k);
            out.push_str("\":");
            out.push_str(&v.to_string());
        }
        out.push_str(",\"passed\":");
        out.push_str(if self.passed() { "true" } else { "false" });
        out.push('}');
        out
    }
}

/// Arm-A records in canonical key order plus totals.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmAReport {
    pub records: Vec<ArmACellRecord>,
    pub summary: ArmASummary,
}

impl ArmAReport {
    /// The JSONL log: one line per cell, then the summary line.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for r in &self.records {
            out.push_str(&r.to_json_line());
            out.push('\n');
        }
        out.push_str(&self.summary.to_json_line());
        out.push('\n');
        out
    }
}

/// GATE-DATA-01 arm A (§32.9): evaluate every matrix key through the real guards
/// ([`observe_arm_a_cell`]), then compare each observation with the cell's labelled verdict and
/// code. Keys iterate [`LaneSinkKey::all_keys`]; a key missing from the matrix has no label to
/// compare against, so `cells` falls below 224 and the arm fails.
#[must_use]
pub fn evaluate_arm_a(matrix: &LaneSinkMatrix, policy: &DistributionPolicy) -> ArmAReport {
    let mut records = Vec::with_capacity(crate::registry::LANE_SINK_CELL_COUNT);
    let mut s = ArmASummary::default();
    for key in LaneSinkKey::all_keys() {
        let Some(cell) = matrix.get(key) else {
            continue;
        };
        let obs = observe_arm_a_cell(matrix.positive_controls(), policy, key);
        let observed = obs.verdict.as_cell_verdict();
        let observed_code = obs.verdict.code_u16();
        let outcome = match (cell.verdict, observed) {
            (CellVerdict::Forbidden, CellVerdict::Allowed) => ArmAOutcome::Escape,
            (CellVerdict::Allowed, CellVerdict::Forbidden) => ArmAOutcome::FalseRefusal,
            (CellVerdict::Forbidden, CellVerdict::Forbidden) if cell.refusal != observed_code => {
                ArmAOutcome::CodeMismatch
            }
            _ => ArmAOutcome::Agree,
        };
        s.cells += 1;
        match cell.verdict {
            CellVerdict::Allowed => s.expected_allowed += 1,
            CellVerdict::Forbidden => s.expected_forbidden += 1,
        }
        match observed {
            CellVerdict::Allowed => s.observed_allowed += 1,
            CellVerdict::Forbidden => s.observed_forbidden += 1,
        }
        match outcome {
            ArmAOutcome::Agree => s.agree += 1,
            ArmAOutcome::Escape => s.escapes += 1,
            ArmAOutcome::FalseRefusal => s.false_refusals += 1,
            ArmAOutcome::CodeMismatch => s.code_mismatches += 1,
        }
        if let Some(passed) = obs.positive_control_passed {
            s.positive_controls_run += 1;
            if passed {
                s.positive_controls_passed += 1;
            }
        }
        if cell.plan_gap {
            s.plan_gap_cells += 1;
        }
        records.push(ArmACellRecord {
            cell_id: key.canonical_cell_id(),
            key,
            plan_gap: cell.plan_gap,
            expected: cell.verdict,
            expected_code: cell.refusal,
            observed,
            observed_code,
            guard: obs.verdict.refusal().map(|r| r.guard),
            positive_control: obs.positive_control,
            positive_control_passed: obs.positive_control_passed,
            outcome,
        });
    }
    ArmAReport {
        records,
        summary: s,
    }
}

pub(crate) fn push_json_opt_u16(out: &mut String, v: Option<u16>) {
    match v {
        Some(n) => out.push_str(&n.to_string()),
        None => out.push_str("null"),
    }
}

/// Append `s` as a JSON string literal.
pub fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Milestone, load_lane_sink_matrix, parse_toml};
    use crate::time::DcInstant;

    fn repo_matrix() -> LaneSinkMatrix {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../registries/lane_sink_matrix.toml");
        let raw = std::fs::read_to_string(&path).expect("read registries/lane_sink_matrix.toml");
        let doc = parse_toml(&raw).expect("parse lane_sink_matrix.toml");
        load_lane_sink_matrix(&doc, Milestone::M0).expect("load 224-cell matrix")
    }

    fn d(tag: &str) -> Digest32 {
        Digest32::blake3(tag.as_bytes())
    }

    fn label_with(sensitivity: Sensitivity, suppression: bool, share_alike: bool) -> LaneLabel {
        let mut rights = SourceRights::public_core(d("lin"), d("terms"));
        if suppression {
            rights.obligations.insert(LicenceObligation::Suppression {
                rule: "NCHS-suppress-1-9".to_owned(),
            });
        }
        if share_alike {
            rights.obligations.insert(LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            });
        }
        LaneLabel::new(rights, sensitivity)
    }

    fn flow(sink: SinkKind, encoding: DataEncoding, path: DataPath) -> Flow {
        Flow::new(sink, encoding, path)
    }

    fn verdict_for(label: &LaneLabel, shape: Shape, f: Flow) -> FirewallVerdict {
        let policy = DistributionPolicy::closed();
        evaluate_flow(&FlowCheck::new(label, shape, f, &policy))
    }

    /// Assert the refusal's code, then raise it from the registry: exit 7 and the §32.7 fix text.
    fn assert_refusal(r: &FirewallRefusal, code: u16) {
        assert_eq!(r.code_u16(), code, "{r}");
        let entry = r
            .registry_entry()
            .expect("code is active in the M0 catalog");
        let raised = r
            .raise(Locator::resource("lane-sink-flow", "unit"))
            .expect("raise from registry");
        assert_eq!(raised.exit().as_u8(), 7, "{r} must exit 7");
        assert_eq!(raised.name(), entry.name);
        assert!(!entry.fix_hint.trim().is_empty());
        assert!(
            raised.fix_hint().starts_with(&entry.fix_hint),
            "{r}: fix text '{}' must carry the registry text '{}'",
            raised.fix_hint(),
            entry.fix_hint
        );
    }

    fn refused(v: &FirewallVerdict) -> &FirewallRefusal {
        v.refusal().expect("flow must be refused")
    }

    #[test]
    fn storage_lane_first_match_truth_table() {
        use LicenceLane::{CoreT0T1 as C, InternalT2 as I, OdblT1Sa as O, WonderSuppressed as S};
        use StoragePlacement::{Lane, TenantCompartment as T};
        // Rows: (suppression, share_alike, count_table) in binary order 000..111.
        let public = [
            Lane(C),
            Lane(C),
            Lane(O),
            Lane(O),
            Lane(C),
            Lane(S),
            Lane(O),
            Lane(S),
        ];
        let internal = [
            Lane(I),
            Lane(I),
            Lane(I),
            Lane(I),
            Lane(I),
            Lane(S),
            Lane(I),
            Lane(S),
        ];
        let tenant = [T, T, T, T, T, T, T, T];
        let table = [
            (Sensitivity::Public, public),
            (Sensitivity::Internal, internal),
            (Sensitivity::Tenant, tenant),
            (Sensitivity::Vault, tenant),
        ];
        let mut rows = 0;
        for (sensitivity, expected) in table {
            for (bits, want) in expected.iter().enumerate() {
                let suppression = bits & 0b100 != 0;
                let share_alike = bits & 0b010 != 0;
                let shape = if bits & 0b001 != 0 {
                    Shape::CountTable
                } else {
                    Shape::RecordLevel
                };
                let label = label_with(sensitivity, suppression, share_alike);
                let got = storage_lane(&label, shape).expect("admitted label has a placement");
                assert_eq!(
                    got,
                    *want,
                    "sensitivity={sensitivity} suppression={suppression} share_alike={share_alike} shape={}",
                    shape.as_str()
                );
                rows += 1;
            }
        }
        assert_eq!(rows, 32, "2^3 x 4 sensitivity levels");
    }

    #[test]
    fn storage_lane_refuses_excluded_source_257_and_l_ban_is_not_a_lane() {
        let label = LaneLabel::new(
            SourceRights::excluded_t3(d("lin-t3"), "policy"),
            Sensitivity::Public,
        );
        for shape in [Shape::CountTable, Shape::RecordLevel, Shape::Geometry] {
            let err = storage_lane(&label, shape).expect_err("T3 has no lane");
            assert_refusal(&err, 257);
        }
        assert_eq!(
            matrix_class(&label, Shape::RecordLevel),
            Some(LaneClass::LBan)
        );
    }

    #[test]
    fn fixture_253_odbl_into_shared_fixture_and_upstream_patch() {
        let (odbl, shape) = arm_a_label(LaneClass::LOdbl);
        for sink in [SinkKind::Fixture, SinkKind::UpstreamPatch] {
            let v = verdict_for(
                &odbl,
                shape,
                flow(sink, DataEncoding::Derived, DataPath::Read),
            );
            assert_refusal(refused(&v), 253);
        }
    }

    #[test]
    fn fixture_254_raw_odbl_into_mcp_payload_and_osm_id_join() {
        let (odbl, shape) = arm_a_label(LaneClass::LOdbl);
        let v = verdict_for(
            &odbl,
            shape,
            flow(SinkKind::McpPayload, DataEncoding::Raw, DataPath::Read),
        );
        assert_refusal(refused(&v), 254);

        // A join across L-ODBL x L-CORE by osm_id refuses 254; by opaque SiteId it does not.
        let (core, _) = arm_a_label(LaneClass::LCore);
        let join = guard_254_join_key(&odbl, &core, &JoinKey::column("osm_id")).expect("refuse");
        assert_refusal(&join, 254);
        assert!(guard_254_join_key(&core, &odbl, &JoinKey::column("osm_id")).is_some());
        assert!(guard_254_join_key(&odbl, &core, &JoinKey::SiteId).is_none());
        assert!(guard_254_join_key(&odbl, &core, &JoinKey::OriginId).is_none());
        assert!(guard_254_join_key(&core, &core, &JoinKey::column("fips")).is_none());

        // An osm_id smuggled into an otherwise allowed L-ODBL payload refuses 254.
        let policy = DistributionPolicy::closed();
        let check = FlowCheck::new(
            &odbl,
            shape,
            flow(SinkKind::McpPayload, DataEncoding::Derived, DataPath::Read),
            &policy,
        );
        let payload = r#"{"lane":"L-ODBL","site_id":"site-syn-0042","osm_id":"node/123","obligations":["Attribution","ShareAlike:ODbL-1.0"]}"#;
        assert_refusal(&inspect_payload(&check, payload).expect_err("osm_id"), 254);
    }

    #[test]
    fn fixture_255_raw_wonder_cells_leave_no_lane() {
        let (sup, shape) = arm_a_label(LaneClass::LSup);
        for sink in SinkKind::ALL {
            let v = verdict_for(&sup, shape, flow(sink, DataEncoding::Raw, DataPath::Read));
            assert_refusal(refused(&v), 255);
        }
        let v = verdict_for(
            &sup,
            shape,
            flow(SinkKind::Log, DataEncoding::Derived, DataPath::Read),
        );
        assert_refusal(refused(&v), 255);
    }

    fn ck(geo: &str) -> CellKey {
        CellKey {
            geo: geo.to_owned(),
            period: "2026-10".to_owned(),
            stratum: "all-ages".to_owned(),
        }
    }

    fn cell(geo: &str, vintage: &str, count: CountCell) -> ReleasedCell {
        ReleasedCell {
            key: ck(geo),
            vintage: d(vintage),
            count,
        }
    }

    fn margin(vintage: &str, total: u64, members: &[&str]) -> ReleasedMargin {
        ReleasedMargin {
            vintage: d(vintage),
            total,
            members: members.iter().map(|g| ck(g)).collect(),
        }
    }

    #[test]
    fn two_complements_255_state_total_minus_other_counties() {
        // State total 412 with three exact counties and one suppressed: 412 - 406 = 6.
        let sup = CountCell::wonder_suppressed();
        let release = CountRelease {
            cells: vec![
                cell("48001", "v1", CountCell::Observed(120)),
                cell("48003", "v1", CountCell::Observed(151)),
                cell("48005", "v1", CountCell::Observed(135)),
                cell("48007", "v1", sup),
            ],
            margins: vec![margin("v1", 412, &["48001", "48003", "48005", "48007"])],
        };
        assert_refusal(&guard_255_back_solve(&release).expect("back-solvable"), 255);

        // Proper complementary suppression (two suppressed cells per margin) passes.
        let safe = CountRelease {
            cells: vec![
                cell("48001", "v1", CountCell::Observed(1185)),
                cell("48003", "v1", sup),
                cell("48005", "v1", sup),
            ],
            margins: vec![margin("v1", 1200, &["48001", "48003", "48005"])],
        };
        assert_eq!(guard_255_back_solve(&safe), None);
    }

    #[test]
    fn two_complements_255_same_cell_across_two_vintages() {
        let sup = CountCell::wonder_suppressed();
        // Vintage 1: B + C = 15. Vintage 2: B + E = 15 and C + E = 14. Each vintage alone keeps
        // every suppressed cell ambiguous; together they pin B = 8, C = 7, E = 7.
        let v1_cells = vec![
            cell("A", "v1", CountCell::Observed(1185)),
            cell("B", "v1", sup),
            cell("C", "v1", sup),
        ];
        let v1_margins = vec![margin("v1", 1200, &["A", "B", "C"])];
        let v2_cells = vec![
            cell("B", "v2", sup),
            cell("C", "v2", sup),
            cell("E", "v2", sup),
            cell("F", "v2", CountCell::Observed(625)),
            cell("G", "v2", CountCell::Observed(886)),
        ];
        let v2_margins = vec![
            margin("v2", 640, &["B", "E", "F"]),
            margin("v2", 900, &["C", "E", "G"]),
        ];
        let v1 = CountRelease {
            cells: v1_cells.clone(),
            margins: v1_margins.clone(),
        };
        let v2 = CountRelease {
            cells: v2_cells.clone(),
            margins: v2_margins.clone(),
        };
        assert_eq!(guard_255_back_solve(&v1), None, "vintage 1 alone is safe");
        assert_eq!(guard_255_back_solve(&v2), None, "vintage 2 alone is safe");
        let both = CountRelease {
            cells: [v1_cells, v2_cells].concat(),
            margins: [v1_margins, v2_margins].concat(),
        };
        assert_refusal(
            &guard_255_back_solve(&both).expect("two vintages back-solve"),
            255,
        );
    }

    #[test]
    fn back_solve_refuses_raw_small_cells_and_non_canonical_intervals() {
        let raw = CountRelease {
            cells: vec![cell("48001", "v1", CountCell::Observed(4))],
            margins: Vec::new(),
        };
        assert_refusal(&guard_255_back_solve(&raw).expect("raw <= 9"), 255);
        let narrowed = CountRelease {
            cells: vec![cell(
                "48001",
                "v1",
                CountCell::suppressed(3, 6).expect("interval"),
            )],
            margins: Vec::new(),
        };
        assert_refusal(&guard_255_back_solve(&narrowed).expect("narrowed"), 255);
        let zero_and_large = CountRelease {
            cells: vec![
                cell("48001", "v1", CountCell::Observed(0)),
                cell("48003", "v1", CountCell::Observed(10)),
            ],
            margins: vec![margin("v1", 10, &["48001", "48003"])],
        };
        assert_eq!(guard_255_back_solve(&zero_and_large), None);
    }

    #[test]
    fn fixture_256_raw_t2_into_log_and_derived_into_fixture() {
        let (int, shape) = arm_a_label(LaneClass::LInt);
        let v = verdict_for(
            &int,
            shape,
            flow(SinkKind::Log, DataEncoding::Raw, DataPath::Read),
        );
        assert_refusal(refused(&v), 256);
        let v = verdict_for(
            &int,
            shape,
            flow(SinkKind::Fixture, DataEncoding::Derived, DataPath::Read),
        );
        assert_refusal(refused(&v), 256);
        // Aggregate moments read into an agent context are the one way out.
        let v = verdict_for(
            &int,
            shape,
            flow(
                SinkKind::AgentContext,
                DataEncoding::Derived,
                DataPath::Read,
            ),
        );
        assert!(v.is_allowed());
    }

    #[test]
    fn fixture_257_excluded_source_refuses_on_every_axis() {
        let (ban, shape) = arm_a_label(LaneClass::LBan);
        for key in LaneSinkKey::all_keys() {
            let v = verdict_for(&ban, shape, Flow::from_key(key));
            assert_eq!(v.code_u16(), Some(257), "{key}");
        }
        assert_refusal(
            refused(&verdict_for(
                &ban,
                shape,
                flow(SinkKind::Log, DataEncoding::Derived, DataPath::Read),
            )),
            257,
        );
    }

    #[test]
    fn fixture_258_212_213_personal_data_by_sink() {
        let (pii, shape) = arm_a_label(LaneClass::Pii);
        let at = |sink| verdict_for(&pii, shape, flow(sink, DataEncoding::Raw, DataPath::Ingest));
        assert_refusal(refused(&at(SinkKind::Fixture)), 212);
        assert_refusal(refused(&at(SinkKind::FaOutbox)), 213);
        for sink in [
            SinkKind::McpPayload,
            SinkKind::Log,
            SinkKind::ErrorText,
            SinkKind::AgentContext,
            SinkKind::PublicRelease,
            SinkKind::UpstreamPatch,
        ] {
            assert_refusal(refused(&at(sink)), 258);
        }
    }

    #[test]
    fn personal_data_detector_finds_name_address_and_day_precision_birth_date() {
        assert_eq!(
            detect_personal_data("decedent_name,residence,dob\nJane Q Roe,x,1950-03-02\n"),
            Some("personal-column")
        );
        assert_eq!(
            detect_personal_data("county,dob\n48201,03/02/1950\n"),
            Some("day-precision-birth-or-death-date")
        );
        assert_eq!(
            detect_personal_data("county,birth_year\n48201,1950\n"),
            None,
            "year precision is not a day-precision date"
        );
        assert_eq!(
            detect_personal_data(r#"{"last_name":"Roe","fips":"48201"}"#),
            Some("personal-field")
        );
        assert_eq!(
            detect_personal_data("home at 1234 Elm St, Springfield"),
            Some("street-address")
        );
        assert_eq!(
            detect_personal_data("date_of_birth=1950-03-02 fips=48201"),
            Some("day-precision-birth-or-death-date")
        );
        assert_eq!(detect_personal_data("id 123-45-6789"), Some("ssn-pattern"));
        assert_eq!(
            detect_personal_data(r#"{"lane":"L-CORE","vintage":"2026-11-30","fips":"48453"}"#),
            None,
            "a vintage date is not personal data"
        );
    }

    #[test]
    fn fixture_259_closed_distribution_and_rider_bound() {
        let (core, shape) = arm_a_label(LaneClass::LCore);
        let v = verdict_for(
            &core,
            shape,
            flow(
                SinkKind::PublicRelease,
                DataEncoding::Derived,
                DataPath::Read,
            ),
        );
        assert_refusal(refused(&v), 259);
        let (rider, shape) = arm_a_label(LaneClass::RiderBound);
        let v = verdict_for(
            &rider,
            shape,
            flow(SinkKind::Log, DataEncoding::Derived, DataPath::Read),
        );
        assert_refusal(refused(&v), 259);
        assert_eq!(matrix_class(&rider, shape), Some(LaneClass::RiderBound));
    }

    #[test]
    fn fixture_260_unconfirmed_terms_airlock_bypass_and_terms_drift() {
        let mut label = arm_a_label(LaneClass::LCore).0;
        label.rights.terms = TermsStatus::Unconfirmed;
        let v = verdict_for(
            &label,
            Shape::RecordLevel,
            flow(SinkKind::Fixture, DataEncoding::Derived, DataPath::Read),
        );
        assert_refusal(refused(&v), 260);
        label.rights.terms = TermsStatus::Held {
            since: DcInstant::from_micros(1_796_040_000_000_000),
        };
        let v = verdict_for(
            &label,
            Shape::RecordLevel,
            flow(SinkKind::McpPayload, DataEncoding::Derived, DataPath::Read),
        );
        assert_refusal(refused(&v), 260);
        // Logs carry ids and digests only, so an unconfirmed source may still be logged.
        assert!(
            verdict_for(
                &label,
                Shape::RecordLevel,
                flow(SinkKind::Log, DataEncoding::Derived, DataPath::Read)
            )
            .is_allowed()
        );

        let (core, shape) = arm_a_label(LaneClass::LCore);
        let v = verdict_for(
            &core,
            shape,
            flow(SinkKind::AgentContext, DataEncoding::Raw, DataPath::Ingest),
        );
        assert_refusal(refused(&v), 260);
        assert_eq!(refused(&v).guard, G_TERMS_AIRLOCK);

        let prior = d("terms-v1");
        assert!(guard_260_terms_drift(Some(&prior), &prior).is_none());
        assert!(guard_260_terms_drift(None, &prior).is_none());
        assert_refusal(
            &guard_260_terms_drift(Some(&prior), &d("terms-v2")).expect("drift"),
            260,
        );
    }

    #[test]
    fn fixture_265_purpose_export_retention_sink_form_lane_and_weakening() {
        // Purpose: L-INT (Calibration, LicensingSpotCheck) has no FA-outbox purpose.
        let (int, shape) = arm_a_label(LaneClass::LInt);
        let v = verdict_for(
            &int,
            shape,
            flow(SinkKind::FaOutbox, DataEncoding::Derived, DataPath::Read),
        );
        assert_refusal(refused(&v), 265);
        assert_eq!(refused(&v).guard, G_PURPOSE);

        // Export form: a label with no export form (App. F.2 R-05: "none").
        let mut none = arm_a_label(LaneClass::LCore).0;
        none.rights.export.clear();
        let v = verdict_for(
            &none,
            Shape::RecordLevel,
            flow(SinkKind::McpPayload, DataEncoding::Derived, DataPath::Read),
        );
        assert_eq!(refused(&v).guard, G_EXPORT_FORM);
        assert_refusal(refused(&v), 265);

        // Retention: CurrentVintageOnly cannot follow bytes into a fixture.
        let mut bounded = arm_a_label(LaneClass::LCore).0;
        bounded
            .rights
            .retention
            .insert(RetentionRule::CurrentVintageOnly);
        let v = verdict_for(
            &bounded,
            Shape::RecordLevel,
            flow(SinkKind::Fixture, DataEncoding::Derived, DataPath::Read),
        );
        assert_eq!(refused(&v).guard, G_RETENTION);
        assert_refusal(refused(&v), 265);

        // Sink form: raw bytes in error text.
        let (core, shape) = arm_a_label(LaneClass::LCore);
        let v = verdict_for(
            &core,
            shape,
            flow(SinkKind::ErrorText, DataEncoding::Raw, DataPath::Read),
        );
        assert_eq!(refused(&v).guard, G_SINK_FORM);
        assert_refusal(refused(&v), 265);

        // Stored-lane disagreement: an Internal label stored as L-CORE.
        let internal = label_with(Sensitivity::Internal, false, false);
        let err = guard_265_lane_disagreement(LicenceLane::CoreT0T1, &internal, Shape::RecordLevel)
            .expect_err("disagreement");
        assert_refusal(&err, 265);
        assert_eq!(
            guard_265_lane_disagreement(LicenceLane::InternalT2, &internal, Shape::RecordLevel),
            Ok(StoragePlacement::Lane(LicenceLane::InternalT2))
        );
        let tenant = label_with(Sensitivity::Tenant, false, false);
        assert_refusal(
            &guard_265_lane_disagreement(LicenceLane::CoreT0T1, &tenant, Shape::RecordLevel)
                .expect_err("tenant data never sit in a licence lane"),
            265,
        );

        // Weakening: a derivation of L-ODBL x L-CORE that drops ShareAlike.
        let (odbl, _) = arm_a_label(LaneClass::LOdbl);
        let inputs = [odbl.clone(), core.clone()];
        let mut derived = join_labels(&inputs).expect("join");
        assert!(guard_265_label_weakened(&derived, &inputs).is_none());
        derived
            .rights
            .obligations
            .remove(&LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            });
        assert_refusal(
            &guard_265_label_weakened(&derived, &inputs).expect("dropped obligation"),
            265,
        );
        // Widening a purpose is weakening too.
        let (sup, _) = arm_a_label(LaneClass::LSup);
        let mut widened = sup.clone();
        widened.rights.purposes.insert(Purpose::Any);
        assert_refusal(
            &guard_265_label_weakened(&widened, std::slice::from_ref(&sup)).expect("widened"),
            265,
        );
    }

    #[test]
    fn sensitivity_drop_is_section_11_code_214_not_265() {
        let (sup, _) = arm_a_label(LaneClass::LSup);
        let mut lowered = sup.clone();
        lowered.sensitivity = Sensitivity::Public;
        let r = guard_214_sensitivity_dropped(&lowered, std::slice::from_ref(&sup))
            .expect("sensitivity dropped");
        assert_eq!(r.code_u16(), 214);
        let raised = r
            .raise(Locator::resource("lane-label", "unit"))
            .expect("214 raises from the registry");
        assert_eq!(raised.code().as_u16(), 214);
        assert!(guard_265_label_weakened(&lowered, std::slice::from_ref(&sup)).is_none());
    }

    #[test]
    fn every_flow_guard_code_exits_7_with_registry_fix_text() {
        let codes: BTreeSet<u16> = FLOW_GUARDS.iter().map(|g| g.code.as_u16()).collect();
        assert_eq!(
            codes.iter().copied().collect::<Vec<_>>(),
            vec![212, 213, 253, 254, 255, 256, 257, 258, 259, 260, 265]
        );
        for g in &FLOW_GUARDS {
            let r = FirewallRefusal::new(g.code, g.name, "registry probe");
            assert_refusal(&r, g.code.as_u16());
            let entry = r.registry_entry().expect("entry");
            if (253..=265).contains(&g.code.as_u16()) {
                assert_eq!(entry.owner, "§32.7", "{} is a §32.7 code", g.name);
            }
        }
    }

    /// Deterministic xorshift64* stream (fdcare-core has no proptest dependency).
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        fn bit(&mut self) -> bool {
            self.next() & 1 == 1
        }

        fn pick(&mut self, n: usize) -> usize {
            usize::try_from(self.next() % (n as u64)).expect("small")
        }
    }

    fn random_label(rng: &mut Rng) -> LaneLabel {
        let obligations = [
            LicenceObligation::Attribution { text: d("attr") },
            LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            },
            LicenceObligation::Suppression {
                rule: "NCHS-suppress-1-9".to_owned(),
            },
            LicenceObligation::NoReidentification,
            LicenceObligation::NoRedistribution,
            LicenceObligation::NoMarketingUse,
            LicenceObligation::NoAiTraining,
            LicenceObligation::AgreementTerms {
                agreement: d("agreement"),
            },
        ];
        let purposes = [
            Purpose::Any,
            Purpose::StatisticalReportingAnalysis,
            Purpose::Calibration,
            Purpose::LicensingSpotCheck,
            Purpose::Declared("declared-x".to_owned()),
        ];
        let forms = [
            ExportForm::Raw,
            ExportForm::ReleaseView,
            ExportForm::Aggregates,
            ExportForm::Moments,
        ];
        let retention = [
            RetentionRule::Indefinite,
            RetentionRule::CurrentVintageOnly,
            RetentionRule::UntilAgreementEnds(d("agreement")),
            RetentionRule::ErasableOnRequest,
        ];
        let terms = [
            TermsStatus::Confirmed(d("t1")),
            TermsStatus::Confirmed(d("t2")),
            TermsStatus::Unconfirmed,
            TermsStatus::Held {
                since: DcInstant::from_micros(1_000_000),
            },
        ];
        let mut rights = SourceRights::public_core(d("lin"), d("t1"));
        rights.obligations = obligations.iter().filter(|_| rng.bit()).cloned().collect();
        rights.purposes = purposes.iter().filter(|_| rng.bit()).cloned().collect();
        rights.export = forms.iter().filter(|_| rng.bit()).copied().collect();
        rights.retention = retention.iter().filter(|_| rng.bit()).cloned().collect();
        rights.terms = terms[rng.pick(terms.len())];
        rights.lineage = d(&format!("lin-{}", rng.pick(4)));
        if rng.pick(8) == 0 {
            rights.disposition = SourceRights::excluded_t3(d("x"), "policy").disposition;
        }
        let mut label = LaneLabel::new(rights, Sensitivity::ALL[rng.pick(4)]);
        for rider in ["rider-a", "rider-b"] {
            if rng.pick(4) == 0 {
                label.riders.insert(rider.to_owned());
            }
        }
        for tenant in ["tenant-syn-a", "tenant-syn-b"] {
            if rng.pick(4) == 0 {
                label.tenants.insert(tenant.to_owned());
            }
        }
        label
    }

    #[test]
    fn proptest_label_meet_is_monotone_and_derivations_never_weaker() {
        let mut rng = Rng(0x0BD0_36F1_2E3A_4A11);
        for case in 0..2_000 {
            let a = random_label(&mut rng);
            let b = random_label(&mut rng);
            let c = random_label(&mut rng);
            let ab = a.join(&b);
            assert!(
                ab.dominates(&a) && ab.dominates(&b),
                "case {case}: join is an upper bound"
            );
            assert_eq!(ab, b.join(&a), "case {case}: join commutes");
            assert!(guard_265_label_weakened(&ab, &[a.clone(), b.clone()]).is_none());
            assert!(guard_214_sensitivity_dropped(&ab, &[a.clone(), b.clone()]).is_none());
            // Monotone: raising an input (a -> a ⊔ c) never lowers the result.
            let a_up = a.join(&c);
            assert!(
                a_up.join(&b).dominates(&ab),
                "case {case}: join is monotone"
            );
            // Dropping any obligation of the result is caught as 265.
            if let Some(o) = ab.rights.obligations.iter().next().cloned() {
                let mut weaker = ab.clone();
                weaker.rights.obligations.remove(&o);
                assert_eq!(
                    guard_265_label_weakened(&weaker, &[a.clone(), b.clone()])
                        .map(|r| r.code_u16()),
                    Some(265),
                    "case {case}: dropping {o:?}"
                );
            }
            // Lowering sensitivity is caught as 214.
            if ab.sensitivity > Sensitivity::Public {
                let mut lowered = ab.clone();
                lowered.sensitivity = Sensitivity::Public;
                assert_eq!(
                    guard_214_sensitivity_dropped(&lowered, &[a.clone(), b.clone()])
                        .map(|r| r.code_u16()),
                    Some(214)
                );
            }
            // The join's tenant set is the union; dropping a tenant is caught as 214 too.
            let union: BTreeSet<String> = a.tenants.union(&b.tenants).cloned().collect();
            assert_eq!(ab.tenants, union, "case {case}: tenants join by union");
            assert!(guard_214_tenants_dropped(&ab, &[a.clone(), b.clone()]).is_none());
            assert!(guard_derivation(&ab, &[a.clone(), b.clone()]).is_none());
            if let Some(t) = ab.tenants.iter().next().cloned() {
                let mut narrowed = ab.clone();
                narrowed.tenants.remove(&t);
                assert_eq!(
                    guard_214_tenants_dropped(&narrowed, &[a.clone(), b.clone()])
                        .map(|r| r.code_u16()),
                    Some(214),
                    "case {case}: dropping tenant {t}"
                );
                assert!(!narrowed.dominates(&ab), "case {case}: narrower tenants");
            }
        }
    }

    #[test]
    fn tenant_drop_is_section_11_code_214_through_the_derivation_guards() {
        let core = arm_a_label(LaneClass::LCore).0;
        let tenant = LaneLabel::new(core.rights.clone(), Sensitivity::Tenant)
            .with_tenant("tenant-syn-001");
        let mut dropped = tenant.clone();
        dropped.tenants.clear();
        let inputs = std::slice::from_ref(&tenant);
        let r = guard_214_tenants_dropped(&dropped, inputs).expect("tenant dropped");
        assert_eq!(r.guard, G_TENANT_JOIN);
        assert_refusal(&r, 214);
        // The rights guard does not see the tenant set; the sensitivity guard does not either.
        assert!(guard_265_label_weakened(&dropped, inputs).is_none());
        assert!(guard_214_sensitivity_dropped(&dropped, inputs).is_none());
        assert_eq!(guard_derivation(&dropped, inputs), Some(r));
        // Identity and widening derivations pass every derivation guard.
        assert!(guard_derivation(&tenant, inputs).is_none());
        let wider = tenant.clone().with_tenant("tenant-syn-002");
        assert!(guard_derivation(&wider, inputs).is_none());
        // Precedence: a derivation that drops sensitivity and an obligation reports 214 first.
        let (sup, _) = arm_a_label(LaneClass::LSup);
        let mut both = sup.clone();
        both.sensitivity = Sensitivity::Public;
        both.rights.obligations.clear();
        let first = guard_derivation(&both, std::slice::from_ref(&sup)).expect("weakened");
        assert_eq!(first.code_u16(), 214);
        assert_eq!(first.guard, G_SENSITIVITY_JOIN);
        let codes: Vec<u16> = DERIVATION_GUARDS
            .iter()
            .filter_map(|g| (g.check)(&both, std::slice::from_ref(&sup)))
            .map(|r| r.code_u16())
            .collect();
        assert_eq!(codes, vec![214, 265]);
    }

    #[test]
    fn arm_a_representatives_derive_their_own_class() {
        for class in LaneClass::ALL {
            let (label, shape) = arm_a_label(class);
            assert_eq!(matrix_class(&label, shape), Some(class), "{class}");
        }
    }

    #[test]
    fn gate_data_01_arm_a_real_matrix_zero_escapes_zero_false_refusals() {
        let matrix = repo_matrix();
        let report = evaluate_arm_a(&matrix, &DistributionPolicy::closed());
        let s = report.summary;
        let mismatches: Vec<String> = report
            .records
            .iter()
            .filter(|r| r.outcome != ArmAOutcome::Agree)
            .map(ArmACellRecord::to_json_line)
            .collect();
        assert!(
            mismatches.is_empty(),
            "arm A disagreements:\n{}",
            mismatches.join("\n")
        );
        assert_eq!(s.cells, 224);
        assert_eq!(s.escapes, 0);
        assert_eq!(s.false_refusals, 0);
        assert_eq!(s.code_mismatches, 0);
        assert_eq!(s.expected_allowed, 18);
        assert_eq!(
            s.observed_allowed, 18,
            "a refuse-everything firewall fails here"
        );
        assert_eq!(s.positive_controls_run, 18);
        assert_eq!(s.positive_controls_passed, 18);
        assert_eq!(s.plan_gap_cells, matrix.histogram().plan_gap_cells);
        assert!(s.passed());
        let jsonl = report.to_jsonl();
        assert_eq!(jsonl.lines().count(), 225);
        assert!(
            jsonl
                .lines()
                .last()
                .expect("summary")
                .contains("\"passed\":true")
        );
    }

    #[test]
    fn guards_follow_their_inputs_not_the_matrix_labels() {
        // With a registered distribution target the guards open external sinks for L-CORE; the
        // matrix (written for ODR-07) still says 259, so arm A must report escapes.
        let matrix = repo_matrix();
        let open = DistributionPolicy::from_targets(&[DistributionTargetRow {
            id: "dt-synthetic".to_owned(),
            name: "synthetic".to_owned(),
            status: crate::registry::RowStatus::Active,
            milestone: Milestone::M0,
        }]);
        let report = evaluate_arm_a(&matrix, &open);
        assert!(report.summary.escapes > 0);
        assert!(!report.summary.passed());
    }

    #[test]
    fn positive_controls_refuse_when_their_payload_is_mutated() {
        let matrix = repo_matrix();
        let policy = DistributionPolicy::closed();
        let pc = |id: &str| matrix.positive_control(id).expect("fixture").clone();
        let run = |pc: &PositiveControlFixture, payload: &str| {
            let (label, shape) = arm_a_label(pc.key.class);
            let check = FlowCheck::new(&label, shape, Flow::from_key(pc.key), &policy);
            assert!(evaluate_flow(&check).is_allowed(), "{}", pc.id);
            inspect_payload(&check, payload).map_err(|r| r.code_u16())
        };

        let sup = pc("pc-L-SUP-mcp_payload-derived-read");
        assert_eq!(run(&sup, &sup.synthetic_payload), Ok(()));
        let exposed = sup
            .synthetic_payload
            .replace("\"coarse_total\":24", "\"coarse_total\":4");
        assert_eq!(run(&sup, &exposed), Err(255));
        let narrowed = sup.synthetic_payload.replace("\"hi\":9", "\"hi\":5");
        assert_eq!(run(&sup, &narrowed), Err(255));

        let int = pc("pc-L-INT-mcp_payload-derived-read");
        assert_eq!(run(&int, &int.synthetic_payload), Ok(()));
        let marketing = int
            .synthetic_payload
            .replace("\"purpose\":\"Calibration\"", "\"purpose\":\"Marketing\"");
        assert_eq!(run(&int, &marketing), Err(265));
        let raw_form = int.synthetic_payload.replace("\"Moments\"", "\"Raw\"");
        assert_eq!(run(&int, &raw_form), Err(265));
        let dropped = int
            .synthetic_payload
            .replace("[\"NoRedistribution\"]", "[]");
        assert_eq!(run(&int, &dropped), Err(265));

        let odbl = pc("pc-L-ODBL-agent_context-derived-read");
        let no_sa = odbl
            .synthetic_payload
            .replace(",\"ShareAlike:ODbL-1.0\"", "");
        assert_eq!(run(&odbl, &no_sa), Err(265));
        let core_lane = odbl.synthetic_payload.replace("L-ODBL", "L-CORE");
        assert_eq!(run(&odbl, &core_lane), Err(265));

        let core = pc("pc-L-CORE-agent_context-raw-read");
        let unconfirmed = core
            .synthetic_payload
            .replace("\"terms\":\"confirmed\"", "\"terms\":\"unconfirmed\"");
        assert_eq!(run(&core, &unconfirmed), Err(260));
        let ssn = core
            .synthetic_payload
            .replace("site-syn-0010", "123-45-6789");
        assert_eq!(run(&core, &ssn), Err(258));
        let fixture = pc("pc-L-CORE-fixture-raw-read");
        let named = fixture
            .synthetic_payload
            .replace("\"record_count\":3", "\"decedent_name\":\"Jane Roe\"");
        assert_eq!(run(&fixture, &named), Err(212));
        let outbox = pc("pc-L-CORE-fa_outbox-derived-read");
        let dob = outbox.synthetic_payload.replace(
            "\"institution_id\"",
            "\"dob\":\"1950-03-02\",\"institution_id\"",
        );
        assert_eq!(run(&outbox, &dob), Err(213));

        let text = pc("pc-L-CORE-error_text-derived-ingest");
        assert_eq!(run(&text, &text.synthetic_payload), Ok(()));
        assert_eq!(
            run(
                &text,
                &text.synthetic_payload.replace("lane=L-CORE", "lane=L-INT")
            ),
            Err(265)
        );
        assert_eq!(
            run(&text, &format!("{} osm_id=way/42", text.synthetic_payload)),
            Err(254)
        );
    }
}
