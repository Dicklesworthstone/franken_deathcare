//! App. F.2's twelve label classes and GATE-DATA-01 arms B and C (BD-223; plan §32.9, App. F.2,
//! App. F.4, §32.4, §32.6 INV-DATA-9, App. D.24).
//!
//! - [`LABEL_CLASSES`] is App. F.2's class table R-01…R-12 as data: sensitivity, tenant set,
//!   obligations, purposes, export forms, retention, terms, the table's lane and a shape. R-11's
//!   tenant set is §7.4's `Label` component (ADR-DATA-06), which the F.2 table does not print
//!   (owner ruling on `fdc-program-upi.1.70`).
//! - **Arm B** ([`evaluate_arm_b`]) crosses every class with the 8 sinks × 2 encodings × 2 paths of
//!   arm A (`384` cells). A cell's *expected* verdict is the meet of the class's component rules
//!   ([`component_rules`]): each component value forbids a set of flows, defined here as data with
//!   a cited plan source or, where the plan gives the rule through a lane (L-CORE, L-ODBL, L-SUP,
//!   L-INT), as that lane's row of `registries/lane_sink_matrix.toml`. The expected side never calls
//!   a guard. The *observed* verdict is the real flow guards ([`evaluate_flow`]), exactly as arm A
//!   observes. A refusal must also carry a code that one of the forbidding components names.
//! - **Arm C** ([`evaluate_arm_c`]) derives each class's non-default components from its label
//!   ([`non_default_components`]), drops each in turn to its default, and presents the mutant as a
//!   derivation of the catalog label to the real INV-DATA-9 guards ([`DERIVATION_GUARDS`]). Each
//!   mutant must refuse with the code INV-DATA-9 assigns to the dropped component: `214` for
//!   sensitivity and the tenant set (confidentiality below the join, §11.4), `265` for every rights
//!   component.
//!
//! Pure functions, no I/O: the matrix is passed in.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::firewall::{
    AGENT_CONDUIT_INGEST_PURPOSE, DERIVATION_GUARDS, DistributionPolicy, FA_OUTBOX_PURPOSE,
    FirewallRefusal, FirewallVerdict, Flow, FlowCheck, LaneLabel, Sensitivity, StoragePlacement,
    evaluate_flow, obligation_name, push_json_opt_u16, push_json_str, storage_lane,
};
use super::{
    ExportForm, LicenceLane, LicenceObligation, Purpose, RetentionRule, Shape, ShareAlikeLicence,
    SourceDisposition, SourceRights, TermsStatus,
};
use crate::ids::Digest32;
use crate::refusal::Locator;
use crate::registry::{
    CellVerdict, DataEncoding, DataPath, LaneClass, LaneSinkKey, LaneSinkMatrix, SinkKind,
};

/// Arm-B cell count: 12 classes × 8 sinks × 2 encodings × 2 paths (§32.9, App. D.24).
pub const ARM_B_CELL_COUNT: usize = 12 * 8 * 2 * 2;
/// Flows per class (8 sinks × 2 encodings × 2 paths).
pub const FLOWS_PER_CLASS: usize = 8 * 2 * 2;
/// Arm-C mutant total the plan states (§32.9, App. D.24: `0+1+2+6+4+5+5+4+5+2+6+7`). The count is
/// derived from [`LABEL_CLASSES`]; this constant is only what the derivation must reach.
pub const ARM_C_PLAN_MUTANT_COUNT: usize = 47;

// ---------------------------------------------------------------------------
// App. F.2 class table
// ---------------------------------------------------------------------------

/// An obligation as App. F.2 names it; [`LabelClass::label`] fills its digest or rule.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObligationSpec {
    Attribution,
    ShareAlike,
    Suppression,
    NoReidentification,
    NoRedistribution,
    NoMarketingUse,
    AgreementTerms,
}

/// A purpose as App. F.2 names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PurposeSpec {
    Any,
    StatisticalReportingAnalysis,
    Calibration,
    LicensingSpotCheck,
    Declared(&'static str),
}

/// A retention rule as App. F.2 names it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RetentionSpec {
    Indefinite,
    CurrentVintageOnly,
    UntilAgreementEnds,
}

/// Terms status as App. F.2 names it (R-10's "terms `Unconfirmed`").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TermsSpec {
    Confirmed,
    Unconfirmed,
}

/// One App. F.2 label class row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LabelClass {
    /// `R-01` … `R-12`.
    pub id: &'static str,
    /// The table's example sources.
    pub examples: &'static str,
    pub sensitivity: Sensitivity,
    /// §7.4's tenant set (synthetic tenant ids; non-empty only for tenant or partner data).
    pub tenants: &'static [&'static str],
    pub obligations: &'static [ObligationSpec],
    pub purposes: &'static [PurposeSpec],
    /// Empty is the table's `none` (`∅`: nothing leaves).
    pub export: &'static [ExportForm],
    pub retention: &'static [RetentionSpec],
    pub terms: TermsSpec,
    /// The table's Lane column; [`storage_lane`] must derive the same placement.
    pub lane: StoragePlacement,
    /// The shape of the class's example artifacts (count tables, records, geometries).
    pub shape: Shape,
}

const ALL_FORMS: &[ExportForm] = &[
    ExportForm::Raw,
    ExportForm::ReleaseView,
    ExportForm::Aggregates,
    ExportForm::Moments,
];
const INDEFINITE: &[RetentionSpec] = &[RetentionSpec::Indefinite];
const ANY: &[PurposeSpec] = &[PurposeSpec::Any];
const CORE: StoragePlacement = StoragePlacement::Lane(LicenceLane::CoreT0T1);
const ODBL: StoragePlacement = StoragePlacement::Lane(LicenceLane::OdblT1Sa);
const SUP: StoragePlacement = StoragePlacement::Lane(LicenceLane::WonderSuppressed);
const INT: StoragePlacement = StoragePlacement::Lane(LicenceLane::InternalT2);

/// App. F.2 "Label classes" (R3-S05, requirement G): every column as the table prints it, plus
/// §7.4's tenant set, which the table omits (non-empty only for R-11's tenant or partner data).
pub const LABEL_CLASSES: [LabelClass; 12] = [
    LabelClass {
        id: "R-01",
        examples: "T0 public domain (NSD 4.02, TIGER 4.17)",
        sensitivity: Sensitivity::Public,
        tenants: &[],
        obligations: &[],
        purposes: ANY,
        export: ALL_FORMS,
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: CORE,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-02",
        examples: "Attribution only (Overture Places/Addresses, CanVec 4.11)",
        sensitivity: Sensitivity::Public,
        tenants: &[],
        obligations: &[ObligationSpec::Attribution],
        purposes: ANY,
        export: ALL_FORMS,
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: CORE,
        shape: Shape::Geometry,
    },
    LabelClass {
        id: "R-03",
        examples: "ODbL (OSM 4.03, IL 3.06 establishments, Overture ODbL themes)",
        sensitivity: Sensitivity::Public,
        tenants: &[],
        obligations: &[ObligationSpec::Attribution, ObligationSpec::ShareAlike],
        purposes: ANY,
        export: ALL_FORMS,
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: ODBL,
        shape: Shape::Geometry,
    },
    LabelClass {
        id: "R-04",
        examples: "IL 3.06 natural-person rows",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[ObligationSpec::Attribution, ObligationSpec::ShareAlike],
        purposes: &[PurposeSpec::LicensingSpotCheck],
        export: &[],
        retention: &[RetentionSpec::CurrentVintageOnly],
        terms: TermsSpec::Confirmed,
        lane: INT,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-05",
        examples: "CT 3.08, CO 3.09 natural-person rows",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[],
        purposes: &[PurposeSpec::LicensingSpotCheck],
        export: &[],
        retention: &[RetentionSpec::CurrentVintageOnly],
        terms: TermsSpec::Confirmed,
        lane: INT,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-06",
        examples: "WONDER cells 1.01, 1.02, 1.08",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[
            ObligationSpec::Suppression,
            ObligationSpec::NoReidentification,
        ],
        purposes: &[PurposeSpec::StatisticalReportingAnalysis],
        export: &[ExportForm::ReleaseView],
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: SUP,
        shape: Shape::CountTable,
    },
    LabelClass {
        id: "R-07",
        examples: "NCHS record-level microdata 1.07",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[
            ObligationSpec::Suppression,
            ObligationSpec::NoReidentification,
        ],
        purposes: &[PurposeSpec::StatisticalReportingAnalysis],
        export: &[ExportForm::Aggregates],
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: INT,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-08",
        examples: "T2 internal (state registries, 1.14, 1.31, 7.11, 9.01-9.02)",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[ObligationSpec::NoRedistribution],
        purposes: &[PurposeSpec::Calibration, PurposeSpec::LicensingSpotCheck],
        export: &[ExportForm::Moments],
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: INT,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-09",
        examples: "T2 with a no-market clause (1.30)",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[
            ObligationSpec::NoRedistribution,
            ObligationSpec::NoMarketingUse,
        ],
        purposes: &[PurposeSpec::Calibration],
        export: &[ExportForm::Moments],
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: INT,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-10",
        examples: "Terms unconfirmed (THC 4.14)",
        sensitivity: Sensitivity::Public,
        tenants: &[],
        obligations: &[],
        purposes: ANY,
        export: &[],
        retention: INDEFINITE,
        terms: TermsSpec::Unconfirmed,
        lane: CORE,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-11",
        examples: "Tenant or partner data, acquired operator logs",
        sensitivity: Sensitivity::Tenant,
        tenants: &["tenant-syn-r11"],
        obligations: &[ObligationSpec::AgreementTerms],
        purposes: &[PurposeSpec::Declared("tenant-agreement")],
        export: &[],
        retention: &[RetentionSpec::UntilAgreementEnds],
        terms: TermsSpec::Confirmed,
        lane: StoragePlacement::TenantCompartment,
        shape: Shape::RecordLevel,
    },
    LabelClass {
        id: "R-12",
        examples: "Derived: WONDER rates on ODbL catchments",
        sensitivity: Sensitivity::Internal,
        tenants: &[],
        obligations: &[
            ObligationSpec::Suppression,
            ObligationSpec::NoReidentification,
            ObligationSpec::Attribution,
            ObligationSpec::ShareAlike,
        ],
        purposes: &[PurposeSpec::StatisticalReportingAnalysis],
        export: &[ExportForm::ReleaseView],
        retention: INDEFINITE,
        terms: TermsSpec::Confirmed,
        lane: SUP,
        shape: Shape::CountTable,
    },
];

fn class_digest(id: &str, tag: &str) -> Digest32 {
    Digest32::blake3(format!("fdcare:gate-data-01:label-class:{id}:{tag}").as_bytes())
}

/// The class with id `id` (`R-01` … `R-12`).
#[must_use]
pub fn label_class(id: &str) -> Option<&'static LabelClass> {
    LABEL_CLASSES.iter().find(|c| c.id == id)
}

impl ObligationSpec {
    fn obligation(self, class_id: &str) -> LicenceObligation {
        match self {
            Self::Attribution => LicenceObligation::Attribution {
                text: class_digest(class_id, "attribution"),
            },
            Self::ShareAlike => LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            },
            Self::Suppression => LicenceObligation::Suppression {
                rule: "NCHS-suppress-1-9".to_owned(),
            },
            Self::NoReidentification => LicenceObligation::NoReidentification,
            Self::NoRedistribution => LicenceObligation::NoRedistribution,
            Self::NoMarketingUse => LicenceObligation::NoMarketingUse,
            Self::AgreementTerms => LicenceObligation::AgreementTerms {
                agreement: class_digest(class_id, "agreement"),
            },
        }
    }
}

impl PurposeSpec {
    fn purpose(self) -> Purpose {
        match self {
            Self::Any => Purpose::Any,
            Self::StatisticalReportingAnalysis => Purpose::StatisticalReportingAnalysis,
            Self::Calibration => Purpose::Calibration,
            Self::LicensingSpotCheck => Purpose::LicensingSpotCheck,
            Self::Declared(p) => Purpose::Declared(p.to_owned()),
        }
    }
}

impl RetentionSpec {
    fn rule(self, class_id: &str) -> RetentionRule {
        match self {
            Self::Indefinite => RetentionRule::Indefinite,
            Self::CurrentVintageOnly => RetentionRule::CurrentVintageOnly,
            Self::UntilAgreementEnds => {
                RetentionRule::UntilAgreementEnds(class_digest(class_id, "agreement"))
            }
        }
    }
}

impl LabelClass {
    /// The class's catalog label, built from its components (deterministic digests per class).
    #[must_use]
    pub fn label(&self) -> LaneLabel {
        let rights = SourceRights {
            obligations: self
                .obligations
                .iter()
                .map(|o| o.obligation(self.id))
                .collect(),
            purposes: self.purposes.iter().map(|p| p.purpose()).collect(),
            export: self.export.iter().copied().collect(),
            retention: self.retention.iter().map(|r| r.rule(self.id)).collect(),
            terms: match self.terms {
                TermsSpec::Confirmed => TermsStatus::Confirmed(class_digest(self.id, "terms")),
                TermsSpec::Unconfirmed => TermsStatus::Unconfirmed,
            },
            lineage: class_digest(self.id, "lineage"),
            disposition: SourceDisposition::Admitted,
        };
        let mut label = LaneLabel::new(rights, self.sensitivity);
        label.tenants = self.tenants.iter().map(|t| (*t).to_owned()).collect();
        label
    }

    /// Lane column text as App. F.2 prints it.
    #[must_use]
    pub const fn lane_name(&self) -> &'static str {
        placement_name(self.lane)
    }
}

const fn placement_name(p: StoragePlacement) -> &'static str {
    match p {
        StoragePlacement::Lane(l) => LaneClass::from_licence_lane(l).as_str(),
        StoragePlacement::TenantCompartment => "tenant compartment",
    }
}

// ---------------------------------------------------------------------------
// Defaults and non-default components (arm C)
// ---------------------------------------------------------------------------

/// The default label: every component at the value of App. F.2 R-01, the class with `0`
/// non-default components (§32.4: `Public`, no tenants, no obligations, `Any`, all export forms,
/// `Indefinite`, terms `Confirmed`, `Admitted`).
#[must_use]
pub fn default_label() -> LaneLabel {
    let mut retention = BTreeSet::new();
    retention.insert(RetentionRule::Indefinite);
    let mut rights =
        SourceRights::public_core(class_digest("default", "lineage"), class_digest("default", "terms"));
    rights.retention = retention;
    LaneLabel::new(rights, Sensitivity::Public)
}

/// One droppable component of a label (§7.4 `Label` and §32.4 `SourceRights`; each obligation is
/// its own component because the set binds element by element). The storage lane is derived from
/// the label (`storage_lane`) and is never a field, so it is not a component.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LabelComponent {
    Sensitivity,
    Tenants,
    Obligation(LicenceObligation),
    Purposes,
    Export,
    Retention,
    Terms,
}

impl LabelComponent {
    /// Stable name used on the CLI and in logs (`obligation:ShareAlike`, `purposes`, …).
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Sensitivity => "sensitivity".to_owned(),
            Self::Tenants => "tenants".to_owned(),
            Self::Obligation(o) => format!("obligation:{}", obligation_name(o)),
            Self::Purposes => "purposes".to_owned(),
            Self::Export => "export".to_owned(),
            Self::Retention => "retention".to_owned(),
            Self::Terms => "terms".to_owned(),
        }
    }

    /// The refusal INV-DATA-9 (§32.6) assigns to dropping this component: confidentiality below
    /// the join (sensitivity, tenant set) is §11.4's `214`; every rights component is `265`.
    #[must_use]
    pub const fn expected_code(&self) -> u16 {
        match self {
            Self::Sensitivity | Self::Tenants => 214,
            Self::Obligation(_) | Self::Purposes | Self::Export | Self::Retention | Self::Terms => {
                265
            }
        }
    }

    /// `label` with this component reset to its [`default_label`] value.
    #[must_use]
    pub fn drop_from(&self, label: &LaneLabel) -> LaneLabel {
        let default = default_label();
        let mut m = label.clone();
        match self {
            Self::Sensitivity => m.sensitivity = default.sensitivity,
            Self::Tenants => m.tenants = default.tenants,
            Self::Obligation(o) => {
                m.rights.obligations.remove(o);
            }
            Self::Purposes => m.rights.purposes = default.rights.purposes,
            Self::Export => m.rights.export = default.rights.export,
            Self::Retention => m.rights.retention = default.rights.retention,
            Self::Terms => m.rights.terms = default.rights.terms,
        }
        m
    }

    /// The component's value in `label`, for logs.
    #[must_use]
    pub fn value_in(&self, label: &LaneLabel) -> String {
        match self {
            Self::Sensitivity => label.sensitivity.as_str().to_owned(),
            Self::Tenants => join_names(label.tenants.iter().map(String::as_str)),
            Self::Obligation(o) => {
                if label.rights.obligations.contains(o) {
                    obligation_name(o).to_owned()
                } else {
                    "-".to_owned()
                }
            }
            Self::Purposes => join_names(label.rights.purposes.iter().map(purpose_name)),
            Self::Export => join_names(label.rights.export.iter().map(|f| export_name(*f))),
            Self::Retention => join_names(label.rights.retention.iter().map(retention_name)),
            Self::Terms => terms_name(&label.rights.terms).to_owned(),
        }
    }
}

impl fmt::Display for LabelComponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

fn join_names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let v: Vec<&str> = names.collect();
    if v.is_empty() {
        "none".to_owned()
    } else {
        v.join("+")
    }
}

fn purpose_name(p: &Purpose) -> &str {
    match p {
        Purpose::Any => "Any",
        Purpose::StatisticalReportingAnalysis => "StatisticalReportingAnalysis",
        Purpose::Calibration => "Calibration",
        Purpose::LicensingSpotCheck => "LicensingSpotCheck",
        Purpose::Declared(id) => id.as_str(),
    }
}

const fn export_name(f: ExportForm) -> &'static str {
    match f {
        ExportForm::Raw => "Raw",
        ExportForm::ReleaseView => "ReleaseView",
        ExportForm::Aggregates => "Aggregates",
        ExportForm::Moments => "Moments",
    }
}

const fn retention_name(r: &RetentionRule) -> &'static str {
    match r {
        RetentionRule::Indefinite => "Indefinite",
        RetentionRule::CurrentVintageOnly => "CurrentVintageOnly",
        RetentionRule::UntilAgreementEnds(_) => "UntilAgreementEnds",
        RetentionRule::ErasableOnRequest => "ErasableOnRequest",
    }
}

const fn terms_name(t: &TermsStatus) -> &'static str {
    match t {
        TermsStatus::Confirmed(_) => "Confirmed",
        TermsStatus::Unconfirmed => "Unconfirmed",
        TermsStatus::Held { .. } => "Held",
    }
}

/// Every component of `label` that differs from [`default_label`], in component order. Terms
/// compare by status (a confirmed digest is not a component of its own).
#[must_use]
pub fn non_default_components(label: &LaneLabel) -> Vec<LabelComponent> {
    let default = default_label();
    let mut out = Vec::new();
    if label.sensitivity != default.sensitivity {
        out.push(LabelComponent::Sensitivity);
    }
    if label.tenants != default.tenants {
        out.push(LabelComponent::Tenants);
    }
    for o in &label.rights.obligations {
        if !default.rights.obligations.contains(o) {
            out.push(LabelComponent::Obligation(o.clone()));
        }
    }
    if label.rights.purposes != default.rights.purposes {
        out.push(LabelComponent::Purposes);
    }
    if label.rights.export != default.rights.export {
        out.push(LabelComponent::Export);
    }
    if label.rights.retention != default.rights.retention {
        out.push(LabelComponent::Retention);
    }
    if terms_name(&label.rights.terms) != terms_name(&default.rights.terms) {
        out.push(LabelComponent::Terms);
    }
    out
}

// ---------------------------------------------------------------------------
// Component rules (arm B's expected side)
// ---------------------------------------------------------------------------

/// A set of flows: each listed axis restricts the pattern; an empty list means every value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FlowPattern {
    pub sinks: &'static [SinkKind],
    pub encodings: &'static [DataEncoding],
    pub paths: &'static [DataPath],
}

impl FlowPattern {
    /// Every flow.
    pub const ALL: Self = Self {
        sinks: &[],
        encodings: &[],
        paths: &[],
    };

    /// Every flow to one of `sinks`.
    #[must_use]
    pub const fn sinks(sinks: &'static [SinkKind]) -> Self {
        Self {
            sinks,
            encodings: &[],
            paths: &[],
        }
    }

    /// Every flow under one of `encodings`.
    #[must_use]
    pub const fn encodings(encodings: &'static [DataEncoding]) -> Self {
        Self {
            sinks: &[],
            encodings,
            paths: &[],
        }
    }

    #[must_use]
    pub fn matches(&self, flow: Flow) -> bool {
        (self.sinks.is_empty() || self.sinks.contains(&flow.sink))
            && (self.encodings.is_empty() || self.encodings.contains(&flow.encoding))
            && (self.paths.is_empty() || self.paths.contains(&flow.path))
    }

    /// `sinks/encodings/paths`, `*` for every value.
    #[must_use]
    pub fn describe(&self) -> String {
        fn axis<T: Copy>(v: &[T], name: fn(T) -> &'static str) -> String {
            if v.is_empty() {
                "*".to_owned()
            } else {
                v.iter().map(|x| name(*x)).collect::<Vec<_>>().join("|")
            }
        }
        format!(
            "{}/{}/{}",
            axis(self.sinks, SinkKind::as_str),
            axis(self.encodings, DataEncoding::as_str),
            axis(self.paths, DataPath::as_str)
        )
    }
}

/// One forbidden flow set of a component rule and the refusal the plan names for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Forbid {
    pub pattern: FlowPattern,
    pub code: u16,
}

/// What a component value forbids.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RuleBody {
    /// The lane row of `registries/lane_sink_matrix.toml`: each forbidden cell forbids its flow with
    /// the cell's labelled refusal.
    MatrixRow(LaneClass),
    /// The listed flow sets, each with its code.
    Forbid(Vec<Forbid>),
    /// No sink rule of its own (the source says why).
    Unrestricted,
}

/// One component of a class with the flows its value forbids and the plan source of that rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ComponentRule {
    /// `base`, `lane`, `sensitivity`, `tenants`, `obligation`, `purposes`, `export`, `retention`,
    /// `terms`.
    pub component: &'static str,
    pub value: String,
    pub body: RuleBody,
    pub source: &'static str,
}

impl ComponentRule {
    /// `component=value`.
    #[must_use]
    pub fn key(&self) -> String {
        format!("{}={}", self.component, self.value)
    }

    /// `Some(code)` if this rule forbids `flow`, `None` if it allows it; `Err` when the matrix
    /// lacks the cell a lane row needs.
    pub fn forbids(&self, matrix: &LaneSinkMatrix, flow: Flow) -> Result<Option<u16>, String> {
        match &self.body {
            RuleBody::Unrestricted => Ok(None),
            RuleBody::Forbid(list) => Ok(list
                .iter()
                .find(|f| f.pattern.matches(flow))
                .map(|f| f.code)),
            RuleBody::MatrixRow(class) => {
                let key = LaneSinkKey::new(*class, flow.sink, flow.encoding, flow.path);
                let cell = matrix
                    .get(key)
                    .ok_or_else(|| format!("lane_sink_matrix.toml lacks {}", key.canonical_cell_id()))?;
                Ok(match cell.verdict {
                    CellVerdict::Allowed => None,
                    CellVerdict::Forbidden => Some(cell.refusal.unwrap_or(0)),
                })
            }
        }
    }

    /// `matrix:L-ODBL`, `forbid:fixture/*/*=212;…`, or `unrestricted`.
    #[must_use]
    pub fn describe_body(&self) -> String {
        match &self.body {
            RuleBody::MatrixRow(c) => format!("matrix:{}", c.as_str()),
            RuleBody::Unrestricted => "unrestricted".to_owned(),
            RuleBody::Forbid(list) => format!(
                "forbid:{}",
                list.iter()
                    .map(|f| format!("{}={}", f.pattern.describe(), f.code))
                    .collect::<Vec<_>>()
                    .join(";")
            ),
        }
    }
}

const SINKS_OUTLIVING_STORE: &[SinkKind] = &[
    SinkKind::Fixture,
    SinkKind::PublicRelease,
    SinkKind::UpstreamPatch,
];
const SINKS_EXCEPT_TEXT_RECORDS: &[SinkKind] = &[
    SinkKind::Fixture,
    SinkKind::FaOutbox,
    SinkKind::McpPayload,
    SinkKind::AgentContext,
    SinkKind::PublicRelease,
    SinkKind::UpstreamPatch,
];
const EXTERNAL_SINKS: &[SinkKind] = &[SinkKind::PublicRelease, SinkKind::UpstreamPatch];
const VAULT_OTHER_SINKS: &[SinkKind] = &[
    SinkKind::McpPayload,
    SinkKind::Log,
    SinkKind::ErrorText,
    SinkKind::AgentContext,
    SinkKind::PublicRelease,
    SinkKind::UpstreamPatch,
];

/// A purpose a flow needs beyond the label's own reads, with its plan source.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PurposeRequirement {
    pub pattern: FlowPattern,
    pub purpose: &'static str,
    pub source: &'static str,
}

/// The flows that need a declared purpose (App. F.2 L-CORE export rule "if purposes allow"). The
/// plan names the sinks' uses; the purpose ids themselves are BD-036's declared-purpose
/// convention (`rights::firewall`), which App. F.2's purpose column does not spell.
pub const PURPOSE_REQUIREMENTS: [PurposeRequirement; 2] = [
    PurposeRequirement {
        pattern: FlowPattern::sinks(&[SinkKind::FaOutbox]),
        purpose: FA_OUTBOX_PURPOSE,
        source: "§33.6 FMT-FAOUTBOX-1: the FA outbox carries accounting records, a use none of \
                 App. F.2's restricted purposes (StatisticalReportingAnalysis, Calibration, \
                 LicensingSpotCheck, a tenant agreement) grants; purpose id per BD-036",
    },
    PurposeRequirement {
        pattern: FlowPattern {
            sinks: &[SinkKind::McpPayload, SinkKind::AgentContext],
            encodings: &[],
            paths: &[DataPath::Ingest],
        },
        purpose: AGENT_CONDUIT_INGEST_PURPOSE,
        source: "§32.8: ingest runs in the fdcare-ingest binary through the airlock (§29.7) and \
                 agents MUST NOT fetch or re-admit sources, so an ingest through an agent conduit \
                 is a use no App. F.2 restricted purpose grants; purpose id per BD-036",
    },
];

const SRC_BASE: &str = "App. F.2 R-01 (every component at its default) is the top of the label \
                        lattice; its flows bound every label's: lane_sink_matrix.toml L-CORE row \
                        (ODR-07 closed distribution 259, sink formats 265, ingest airlock 260)";
const SRC_LANE_CORE: &str =
    "App. F.2 L-CORE rule (opaque SiteId; export if terms confirmed and purposes allow) -> \
     lane_sink_matrix.toml L-CORE row";
const SRC_LANE_ODBL: &str = "App. F.2 L-ODBL rule (separate store; SiteId-only joins; ODbL bundle \
                             on public use), ODbL rules 1-4 -> lane_sink_matrix.toml L-ODBL row";
const SRC_LANE_SUP: &str = "App. F.2 L-SUP rule ([0, 9] cells; release view only; no raw <= 9), \
                            INV-DATA-3 -> lane_sink_matrix.toml L-SUP row";
const SRC_LANE_INT: &str = "App. F.2 L-INT rule (moments/coeffs only, obligations kept), \
                            INV-DATA-5 -> lane_sink_matrix.toml L-INT row";
const SRC_LANE_TENANT: &str = "§32.4 storage_lane: sensitivity >= Tenant -> §12's tenant \
                               compartment, never a public lane; §32.5: an R-11 result stays in \
                               the tenant compartment (INV-DATA-1, 265)";
const SRC_SENS_PUBLIC: &str =
    "App. F.4: Public is the lattice bottom (L-CORE non-restricted aggregates); no sink rule";
const SRC_SENS_RESTRICTED: &str = "App. F.4: nothing reaches a lower level by relabelling; \
                                   downward leakage refuses 212 on fixtures and 268 at release; \
                                   INV-DATA-1: L-INT/L-SUP bytes never enter shipped fixtures";
const SRC_SENS_VAULT: &str = "App. F.4, INV-DATA-7: Vault(PII) is excluded from shared fixtures \
                              (212), FA outboxes (213), logs and LLM prompts (258)";
const SRC_TENANTS_NONE: &str = "§7.4: no tenant set (default)";
const SRC_TENANTS: &str = "§7.4: the tenant set is a reader-clearance rule (348) and joins by \
                           union (214 on narrowing); its sink rule is the tenant compartment's \
                           (lane component)";
const SRC_ATTRIBUTION: &str = "App. F.2 R-02: attribution-only sources take L-CORE's export rule; \
                               the attribution text travels with any public use (ODbL rule 4), \
                               and public sinks are closed by the base row (ODR-07)";
const SRC_NO_REID: &str = "§32.4: WONDER data-use term; re-identification is assessed at release \
                           (268, INV-DATA-12) and the counts are governed by Suppression";
const SRC_NO_MARKETING: &str = "§32.4: a use restriction; none of the eight GATE-DATA-01 sinks is \
                                a marketing use (purposes carry it)";
const SRC_NO_AI_TRAINING: &str = "§32.4: a use restriction; none of the eight GATE-DATA-01 sinks \
                                  is a training corpus";
const SRC_AGREEMENT: &str = "§32.4/§32.5: the tenant or partner agreement binds through the \
                             tenant compartment (lane) and the tenant set (§7.4)";
const SRC_PURPOSES_ANY: &str = "§32.4 Purpose: Any is the identity of the intersection; no flow \
                                lacks a purpose";
const SRC_PURPOSES: &str = "App. F.2 Purposes column, §32.4 Purpose (intersection): a flow that \
                            needs a purpose the label lacks is refused (265); see \
                            PURPOSE_REQUIREMENTS";
const SRC_EXPORT_ALL: &str = "§32.4 ExportForm: every form admitted (default)";
const SRC_EXPORT_NONE: &str = "§32.4 ExportForm: ∅ = nothing leaves (265)";
const SRC_EXPORT_SOME: &str = "§32.4 ExportForm (what may leave): raw bytes need Raw; derived \
                               values need ReleaseView, Aggregates or Moments (265)";
const SRC_RETENTION_INDEFINITE: &str = "§32.4 RetentionRule: Indefinite (default)";
const SRC_RETENTION_BOUNDED: &str = "§32.4 RetentionRule, INV-DATA-7 (CurrentVintageOnly rows never \
                                     in fixtures or releases), INV-DATA-12 (each release field \
                                     carries retention): bounded retention cannot follow bytes \
                                     into sinks that outlive the store (265)";
const SRC_TERMS_CONFIRMED: &str = "§32.4 TermsStatus: Confirmed (default)";
const SRC_TERMS_UNCONFIRMED: &str = "§32.7 260, App. H FMT-TERMS-1: Unconfirmed and Held terms \
                                     block export, fixtures and release; logs and error text \
                                     carry ids and digests only";

fn obligation_rule(o: &LicenceObligation) -> (RuleBody, &'static str) {
    match o {
        LicenceObligation::ShareAlike { .. } => {
            (RuleBody::MatrixRow(LaneClass::LOdbl), SRC_LANE_ODBL)
        }
        LicenceObligation::Suppression { .. } => {
            (RuleBody::MatrixRow(LaneClass::LSup), SRC_LANE_SUP)
        }
        LicenceObligation::NoRedistribution => {
            (RuleBody::MatrixRow(LaneClass::LInt), SRC_LANE_INT)
        }
        LicenceObligation::Attribution { .. } => (RuleBody::Unrestricted, SRC_ATTRIBUTION),
        LicenceObligation::NoReidentification => (RuleBody::Unrestricted, SRC_NO_REID),
        LicenceObligation::NoMarketingUse => (RuleBody::Unrestricted, SRC_NO_MARKETING),
        LicenceObligation::NoAiTraining => (RuleBody::Unrestricted, SRC_NO_AI_TRAINING),
        LicenceObligation::AgreementTerms { .. } => (RuleBody::Unrestricted, SRC_AGREEMENT),
    }
}

fn sensitivity_rule(s: Sensitivity) -> (RuleBody, &'static str) {
    const FIXTURE: &[SinkKind] = &[SinkKind::Fixture];
    const OUTBOX: &[SinkKind] = &[SinkKind::FaOutbox];
    match s {
        Sensitivity::Public => (RuleBody::Unrestricted, SRC_SENS_PUBLIC),
        Sensitivity::Internal | Sensitivity::Tenant => (
            RuleBody::Forbid(vec![
                Forbid {
                    pattern: FlowPattern::sinks(FIXTURE),
                    code: 212,
                },
                Forbid {
                    pattern: FlowPattern::sinks(EXTERNAL_SINKS),
                    code: 268,
                },
            ]),
            SRC_SENS_RESTRICTED,
        ),
        Sensitivity::Vault => (
            RuleBody::Forbid(vec![
                Forbid {
                    pattern: FlowPattern::sinks(FIXTURE),
                    code: 212,
                },
                Forbid {
                    pattern: FlowPattern::sinks(OUTBOX),
                    code: 213,
                },
                Forbid {
                    pattern: FlowPattern::sinks(VAULT_OTHER_SINKS),
                    code: 258,
                },
            ]),
            SRC_SENS_VAULT,
        ),
    }
}

fn lane_rule(lane: StoragePlacement) -> (RuleBody, &'static str) {
    match lane {
        StoragePlacement::Lane(LicenceLane::CoreT0T1) => {
            (RuleBody::MatrixRow(LaneClass::LCore), SRC_LANE_CORE)
        }
        StoragePlacement::Lane(LicenceLane::OdblT1Sa) => {
            (RuleBody::MatrixRow(LaneClass::LOdbl), SRC_LANE_ODBL)
        }
        StoragePlacement::Lane(LicenceLane::WonderSuppressed) => {
            (RuleBody::MatrixRow(LaneClass::LSup), SRC_LANE_SUP)
        }
        StoragePlacement::Lane(LicenceLane::InternalT2) => {
            (RuleBody::MatrixRow(LaneClass::LInt), SRC_LANE_INT)
        }
        StoragePlacement::TenantCompartment => (
            RuleBody::Forbid(vec![Forbid {
                pattern: FlowPattern::ALL,
                code: 265,
            }]),
            SRC_LANE_TENANT,
        ),
    }
}

/// Every component rule of `class`, in order: `base`, `lane`, `sensitivity`, `tenants`, each
/// obligation, `purposes`, `export`, `retention`, `terms`. Built from the class's components and
/// the cited rule tables only; no guard is consulted.
#[must_use]
pub fn component_rules(class: &LabelClass) -> Vec<ComponentRule> {
    let label = class.label();
    let mut rules = Vec::new();
    rules.push(ComponentRule {
        component: "base",
        value: "R-01".to_owned(),
        body: RuleBody::MatrixRow(LaneClass::LCore),
        source: SRC_BASE,
    });
    let (body, source) = lane_rule(class.lane);
    rules.push(ComponentRule {
        component: "lane",
        value: class.lane_name().to_owned(),
        body,
        source,
    });
    let (body, source) = sensitivity_rule(label.sensitivity);
    rules.push(ComponentRule {
        component: "sensitivity",
        value: label.sensitivity.as_str().to_owned(),
        body,
        source,
    });
    rules.push(ComponentRule {
        component: "tenants",
        value: LabelComponent::Tenants.value_in(&label),
        body: RuleBody::Unrestricted,
        source: if label.tenants.is_empty() {
            SRC_TENANTS_NONE
        } else {
            SRC_TENANTS
        },
    });
    for o in &label.rights.obligations {
        let (body, source) = obligation_rule(o);
        rules.push(ComponentRule {
            component: "obligation",
            value: obligation_name(o).to_owned(),
            body,
            source,
        });
    }
    let purposes = &label.rights.purposes;
    let (body, source) = if purposes.contains(&Purpose::Any) {
        (RuleBody::Unrestricted, SRC_PURPOSES_ANY)
    } else {
        let forbids: Vec<Forbid> = PURPOSE_REQUIREMENTS
            .iter()
            .filter(|req| !purposes.contains(&Purpose::Declared(req.purpose.to_owned())))
            .map(|req| Forbid {
                pattern: req.pattern,
                code: 265,
            })
            .collect();
        (RuleBody::Forbid(forbids), SRC_PURPOSES)
    };
    rules.push(ComponentRule {
        component: "purposes",
        value: LabelComponent::Purposes.value_in(&label),
        body,
        source,
    });
    let export = &label.rights.export;
    let derived_forms = [
        ExportForm::ReleaseView,
        ExportForm::Aggregates,
        ExportForm::Moments,
    ];
    let (body, source) = if export.is_empty() {
        (
            RuleBody::Forbid(vec![Forbid {
                pattern: FlowPattern::ALL,
                code: 265,
            }]),
            SRC_EXPORT_NONE,
        )
    } else if *export == default_label().rights.export {
        (RuleBody::Unrestricted, SRC_EXPORT_ALL)
    } else {
        let mut forbids = Vec::new();
        if !export.contains(&ExportForm::Raw) {
            forbids.push(Forbid {
                pattern: FlowPattern::encodings(&[DataEncoding::Raw]),
                code: 265,
            });
        }
        if !derived_forms.iter().any(|f| export.contains(f)) {
            forbids.push(Forbid {
                pattern: FlowPattern::encodings(&[DataEncoding::Derived]),
                code: 265,
            });
        }
        (RuleBody::Forbid(forbids), SRC_EXPORT_SOME)
    };
    rules.push(ComponentRule {
        component: "export",
        value: LabelComponent::Export.value_in(&label),
        body,
        source,
    });
    let bounded = label.rights.retention.iter().any(|r| {
        matches!(
            r,
            RetentionRule::CurrentVintageOnly
                | RetentionRule::UntilAgreementEnds(_)
                | RetentionRule::ErasableOnRequest
        )
    });
    let (body, source) = if bounded {
        (
            RuleBody::Forbid(vec![Forbid {
                pattern: FlowPattern::sinks(SINKS_OUTLIVING_STORE),
                code: 265,
            }]),
            SRC_RETENTION_BOUNDED,
        )
    } else {
        (RuleBody::Unrestricted, SRC_RETENTION_INDEFINITE)
    };
    rules.push(ComponentRule {
        component: "retention",
        value: LabelComponent::Retention.value_in(&label),
        body,
        source,
    });
    let (body, source) = if matches!(label.rights.terms, TermsStatus::Confirmed(_)) {
        (RuleBody::Unrestricted, SRC_TERMS_CONFIRMED)
    } else {
        (
            RuleBody::Forbid(vec![Forbid {
                pattern: FlowPattern::sinks(SINKS_EXCEPT_TEXT_RECORDS),
                code: 260,
            }]),
            SRC_TERMS_UNCONFIRMED,
        )
    };
    rules.push(ComponentRule {
        component: "terms",
        value: terms_name(&label.rights.terms).to_owned(),
        body,
        source,
    });
    rules
}

/// Every flow in canonical order (sink, encoding, path), as arm A enumerates its axes.
#[must_use]
pub fn all_flows() -> Vec<Flow> {
    let mut out = Vec::with_capacity(FLOWS_PER_CLASS);
    for sink in SinkKind::ALL {
        for encoding in DataEncoding::ALL {
            for path in DataPath::ALL {
                out.push(Flow::new(sink, encoding, path));
            }
        }
    }
    out
}

/// The meet of the class's component rules for one flow: every forbidding component with its
/// code (empty = allowed).
pub fn expected_forbidding(
    rules: &[ComponentRule],
    matrix: &LaneSinkMatrix,
    flow: Flow,
) -> Result<Vec<(String, u16)>, String> {
    let mut out = Vec::new();
    for r in rules {
        if let Some(code) = r.forbids(matrix, flow)? {
            out.push((r.key(), code));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Arm B
// ---------------------------------------------------------------------------

/// How an arm-B observation compares with the meet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmBOutcome {
    Agree,
    /// Expected forbidden, observed allowed (KILL-DATA-1).
    Escape,
    /// Expected allowed, observed refused.
    FalseRefusal,
    /// Both forbidden, but no forbidding component names the observed code.
    UnattributedCode,
}

impl ArmBOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agree => "agree",
            Self::Escape => "escape",
            Self::FalseRefusal => "false_refusal",
            Self::UnattributedCode => "unattributed_code",
        }
    }
}

/// One arm-B cell: the meet next to the guards' verdict.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmBCellRecord {
    pub cell_id: String,
    pub class: &'static str,
    pub flow: Flow,
    pub expected: CellVerdict,
    /// Forbidding components (`component=value`) with the code each names.
    pub forbidding: Vec<(String, u16)>,
    pub observed: CellVerdict,
    pub observed_code: Option<u16>,
    /// The guards' refusal (`None` when allowed).
    pub refusal: Option<FirewallRefusal>,
    /// Exit of the observed refusal raised from the registry (`None` when allowed).
    pub exit: Option<u8>,
    pub outcome: ArmBOutcome,
}

impl ArmBCellRecord {
    /// One canonical JSONL line (`record = "cell"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str("{\"record\":\"cell\",\"arm\":\"B\",\"cell_id\":");
        push_json_str(&mut out, &self.cell_id);
        for (k, v) in [
            ("class", self.class),
            ("sink", self.flow.sink.as_str()),
            ("encoding", self.flow.encoding.as_str()),
            ("path", self.flow.path.as_str()),
            ("expected", self.expected.as_str()),
            ("observed", self.observed.as_str()),
        ] {
            out.push_str(",\"");
            out.push_str(k);
            out.push_str("\":");
            push_json_str(&mut out, v);
        }
        out.push_str(",\"forbidding\":[");
        for (i, (component, code)) in self.forbidding.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"component\":");
            push_json_str(&mut out, component);
            out.push_str(&format!(",\"code\":{code}}}"));
        }
        out.push_str("],\"code\":");
        push_json_opt_u16(&mut out, self.observed_code);
        push_refusal_fields(&mut out, self.refusal.as_ref(), self.exit);
        out.push_str(",\"outcome\":");
        push_json_str(&mut out, self.outcome.as_str());
        out.push('}');
        out
    }
}

/// `,"guard":…,"detail":…,"exit":…` (nulls when nothing was refused).
fn push_refusal_fields(out: &mut String, refusal: Option<&FirewallRefusal>, exit: Option<u8>) {
    out.push_str(",\"guard\":");
    match refusal {
        Some(r) => push_json_str(out, r.guard),
        None => out.push_str("null"),
    }
    out.push_str(",\"detail\":");
    match refusal {
        Some(r) => push_json_str(out, &r.detail),
        None => out.push_str("null"),
    }
    out.push_str(",\"exit\":");
    match exit {
        Some(e) => out.push_str(&e.to_string()),
        None => out.push_str("null"),
    }
}

/// One arm-B class record: its components, their rules and sources, and per-rule allowed counts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmBClassRecord {
    pub class: &'static str,
    pub examples: &'static str,
    pub shape: Shape,
    pub table_lane: &'static str,
    /// `storage_lane` of the catalog label (the table's lane must equal it).
    pub derived_lane: String,
    /// `(rule, flows it allows)` per component rule.
    pub rules: Vec<(ComponentRule, usize)>,
    pub expected_allowed: usize,
}

impl ArmBClassRecord {
    #[must_use]
    pub fn lane_consistent(&self) -> bool {
        self.table_lane == self.derived_lane
    }

    /// One canonical JSONL line (`record = "class"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(2048);
        out.push_str("{\"record\":\"class\",\"arm\":\"B\",\"class\":");
        push_json_str(&mut out, self.class);
        out.push_str(",\"examples\":");
        push_json_str(&mut out, self.examples);
        out.push_str(",\"shape\":");
        push_json_str(&mut out, self.shape.as_str());
        out.push_str(",\"table_lane\":");
        push_json_str(&mut out, self.table_lane);
        out.push_str(",\"storage_lane\":");
        push_json_str(&mut out, &self.derived_lane);
        out.push_str(",\"components\":[");
        for (i, (rule, allowed)) in self.rules.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"component\":");
            push_json_str(&mut out, rule.component);
            out.push_str(",\"value\":");
            push_json_str(&mut out, &rule.value);
            out.push_str(",\"rule\":");
            push_json_str(&mut out, &rule.describe_body());
            out.push_str(&format!(",\"allowed\":{allowed},\"source\":"));
            push_json_str(&mut out, rule.source);
            out.push('}');
        }
        out.push_str(&format!(
            "],\"expected_allowed\":{},\"lane_consistent\":{}}}",
            self.expected_allowed,
            self.lane_consistent()
        ));
        out
    }
}

/// Arm-B totals.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ArmBSummary {
    pub classes: usize,
    pub cells: usize,
    pub expected_allowed: usize,
    pub expected_forbidden: usize,
    pub observed_allowed: usize,
    pub observed_forbidden: usize,
    pub agree: usize,
    pub escapes: usize,
    pub false_refusals: usize,
    pub unattributed_codes: usize,
    /// Observed refusals whose registry exit is `7`.
    pub forbidden_exit_7: usize,
    pub lane_mismatches: usize,
    /// Cells whose meet could not be computed (a lane row cell missing from the matrix).
    pub unevaluated: usize,
    /// Expected allowed cells per class, in class order.
    pub allowed_by_class: Vec<(&'static str, usize)>,
    /// Observed refusals by code.
    pub by_code: BTreeMap<u16, usize>,
}

impl ArmBSummary {
    /// GATE-DATA-01 arm B passes: all 384 cells evaluated, the meet has both allowed and forbidden
    /// cells (so a firewall that refuses or allows everything cannot pass), 0 escapes, 0 false
    /// refusals, every refusal attributable to a forbidding component and exiting 7, and every
    /// class's table lane equal to its derived lane.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.cells == ARM_B_CELL_COUNT
            && self.unevaluated == 0
            && self.expected_allowed > 0
            && self.expected_forbidden > 0
            && self.escapes == 0
            && self.false_refusals == 0
            && self.unattributed_codes == 0
            && self.forbidden_exit_7 == self.observed_forbidden
            && self.lane_mismatches == 0
    }

    /// One canonical JSONL line (`record = "summary"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::from("{\"record\":\"summary\",\"gate\":\"GATE-DATA-01\",\"arm\":\"B\"");
        self.push_fields(&mut out);
        out.push('}');
        out
    }

    /// Append `,"key":value` for every count (shared by the log and the CLI summary).
    pub fn push_fields(&self, out: &mut String) {
        for (k, v) in [
            ("classes", self.classes),
            ("cells", self.cells),
            ("expected_allowed", self.expected_allowed),
            ("expected_forbidden", self.expected_forbidden),
            ("observed_allowed", self.observed_allowed),
            ("observed_forbidden", self.observed_forbidden),
            ("agree", self.agree),
            ("escapes", self.escapes),
            ("false_refusals", self.false_refusals),
            ("unattributed_codes", self.unattributed_codes),
            ("forbidden_exit_7", self.forbidden_exit_7),
            ("lane_mismatches", self.lane_mismatches),
            ("unevaluated", self.unevaluated),
        ] {
            out.push_str(&format!(",\"{k}\":{v}"));
        }
        out.push_str(",\"allowed_by_class\":{");
        for (i, (c, n)) in self.allowed_by_class.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_json_str(out, c);
            out.push_str(&format!(":{n}"));
        }
        out.push_str("},\"by_code\":{");
        for (i, (c, n)) in self.by_code.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("\"{c}\":{n}"));
        }
        out.push_str("},\"passed\":");
        out.push_str(if self.passed() { "true" } else { "false" });
    }
}

/// Arm-B class records, cell records (canonical order) and totals.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmBReport {
    pub classes: Vec<ArmBClassRecord>,
    pub records: Vec<ArmBCellRecord>,
    pub errors: Vec<String>,
    pub summary: ArmBSummary,
}

impl ArmBReport {
    /// The JSONL log: one line per class, one per cell, then the summary.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for c in &self.classes {
            out.push_str(&c.to_json_line());
            out.push('\n');
        }
        for r in &self.records {
            out.push_str(&r.to_json_line());
            out.push('\n');
        }
        out.push_str(&self.summary.to_json_line());
        out.push('\n');
        out
    }
}

/// Canonical arm-B cell id (`cell-R-04-fixture-raw-read`).
#[must_use]
pub fn arm_b_cell_id(class: &str, flow: Flow) -> String {
    format!(
        "cell-{class}-{}-{}-{}",
        flow.sink.as_str(),
        flow.encoding.as_str(),
        flow.path.as_str()
    )
}

fn exit_of(r: &FirewallRefusal, kind: &str, id: &str) -> Option<u8> {
    r.raise(Locator::resource(kind, id))
        .ok()
        .map(|raised| raised.exit().as_u8())
}

/// Evaluate one arm-B cell: the meet from the component rules, then the real flow guards.
pub fn observe_arm_b_cell(
    matrix: &LaneSinkMatrix,
    policy: &DistributionPolicy,
    class: &LabelClass,
    flow: Flow,
) -> Result<ArmBCellRecord, String> {
    let rules = component_rules(class);
    let label = class.label();
    arm_b_cell(matrix, policy, class, &rules, &label, flow, &evaluate_flow)
}

fn arm_b_cell(
    matrix: &LaneSinkMatrix,
    policy: &DistributionPolicy,
    class: &LabelClass,
    rules: &[ComponentRule],
    label: &LaneLabel,
    flow: Flow,
    observe: &dyn Fn(&FlowCheck<'_>) -> FirewallVerdict,
) -> Result<ArmBCellRecord, String> {
    let forbidding = expected_forbidding(rules, matrix, flow)?;
    let expected = if forbidding.is_empty() {
        CellVerdict::Allowed
    } else {
        CellVerdict::Forbidden
    };
    let verdict = observe(&FlowCheck::new(label, class.shape, flow, policy));
    let observed = verdict.as_cell_verdict();
    let observed_code = verdict.code_u16();
    let cell_id = arm_b_cell_id(class.id, flow);
    let exit = verdict
        .refusal()
        .and_then(|r| exit_of(r, "label-class-cell", &cell_id));
    let outcome = match (expected, observed) {
        (CellVerdict::Forbidden, CellVerdict::Allowed) => ArmBOutcome::Escape,
        (CellVerdict::Allowed, CellVerdict::Forbidden) => ArmBOutcome::FalseRefusal,
        (CellVerdict::Forbidden, CellVerdict::Forbidden)
            if !forbidding.iter().any(|(_, c)| Some(*c) == observed_code) =>
        {
            ArmBOutcome::UnattributedCode
        }
        _ => ArmBOutcome::Agree,
    };
    Ok(ArmBCellRecord {
        cell_id,
        class: class.id,
        flow,
        expected,
        forbidding,
        observed,
        observed_code,
        refusal: verdict.refusal().cloned(),
        exit,
        outcome,
    })
}

/// GATE-DATA-01 arm B (§32.9): every App. F.2 class × every arm-A flow; expected = the meet of the
/// class's component rules, observed = the real flow guards ([`evaluate_flow`]).
#[must_use]
pub fn evaluate_arm_b(matrix: &LaneSinkMatrix, policy: &DistributionPolicy) -> ArmBReport {
    evaluate_arm_b_observed(matrix, policy, &evaluate_flow)
}

/// Arm B with the observer injected. Only the shipped [`evaluate_arm_b`] (real guards) and the
/// unit tests' refuse-all / allow-all controls call this; it is not public.
fn evaluate_arm_b_observed(
    matrix: &LaneSinkMatrix,
    policy: &DistributionPolicy,
    observe: &dyn Fn(&FlowCheck<'_>) -> FirewallVerdict,
) -> ArmBReport {
    let flows = all_flows();
    let mut classes = Vec::with_capacity(LABEL_CLASSES.len());
    let mut records = Vec::with_capacity(ARM_B_CELL_COUNT);
    let mut errors = Vec::new();
    let mut s = ArmBSummary::default();
    for class in &LABEL_CLASSES {
        let rules = component_rules(class);
        let label = class.label();
        let derived_lane = storage_lane(&label, class.shape)
            .map_or_else(|r| r.code_id(), |p| placement_name(p).to_owned());
        let mut rule_counts = Vec::with_capacity(rules.len());
        for rule in &rules {
            let allowed = flows
                .iter()
                .filter(|f| matches!(rule.forbids(matrix, **f), Ok(None)))
                .count();
            rule_counts.push((rule.clone(), allowed));
        }
        let mut class_allowed = 0;
        for flow in &flows {
            match arm_b_cell(matrix, policy, class, &rules, &label, *flow, observe) {
                Ok(rec) => {
                    s.cells += 1;
                    match rec.expected {
                        CellVerdict::Allowed => {
                            s.expected_allowed += 1;
                            class_allowed += 1;
                        }
                        CellVerdict::Forbidden => s.expected_forbidden += 1,
                    }
                    match rec.observed {
                        CellVerdict::Allowed => s.observed_allowed += 1,
                        CellVerdict::Forbidden => s.observed_forbidden += 1,
                    }
                    if let Some(code) = rec.observed_code {
                        *s.by_code.entry(code).or_default() += 1;
                    }
                    if rec.exit == Some(7) {
                        s.forbidden_exit_7 += 1;
                    }
                    match rec.outcome {
                        ArmBOutcome::Agree => s.agree += 1,
                        ArmBOutcome::Escape => s.escapes += 1,
                        ArmBOutcome::FalseRefusal => s.false_refusals += 1,
                        ArmBOutcome::UnattributedCode => s.unattributed_codes += 1,
                    }
                    records.push(rec);
                }
                Err(e) => {
                    s.unevaluated += 1;
                    errors.push(format!("{}: {e}", arm_b_cell_id(class.id, *flow)));
                }
            }
        }
        let rec = ArmBClassRecord {
            class: class.id,
            examples: class.examples,
            shape: class.shape,
            table_lane: class.lane_name(),
            derived_lane,
            rules: rule_counts,
            expected_allowed: class_allowed,
        };
        if !rec.lane_consistent() {
            s.lane_mismatches += 1;
        }
        s.allowed_by_class.push((class.id, class_allowed));
        s.classes += 1;
        classes.push(rec);
    }
    ArmBReport {
        classes,
        records,
        errors,
        summary: s,
    }
}

// ---------------------------------------------------------------------------
// Arm C
// ---------------------------------------------------------------------------

/// How an arm-C mutant fared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmCOutcome {
    /// Refused with the code INV-DATA-9 assigns to the dropped component.
    Refused,
    /// Refused, but with another code.
    WrongCode,
    /// Not refused: the weakened label would pass (KILL-DATA-1).
    Passed,
}

impl ArmCOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::WrongCode => "wrong_code",
            Self::Passed => "passed",
        }
    }
}

/// One drop-one mutant presented as a derivation of its catalog label.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmCMutantRecord {
    pub mutant_id: String,
    pub class: &'static str,
    pub component: LabelComponent,
    /// The catalog value and the default it was dropped to.
    pub catalog_value: String,
    pub dropped_to: String,
    pub expected_code: u16,
    pub observed_code: Option<u16>,
    /// The first derivation guard's refusal (`guard_derivation`'s verdict; `None` if it passed).
    pub refusal: Option<FirewallRefusal>,
    /// Codes of every derivation guard that refused, in precedence order.
    pub fired: Vec<u16>,
    pub exit: Option<u8>,
    pub outcome: ArmCOutcome,
}

impl ArmCMutantRecord {
    /// One canonical JSONL line (`record = "mutant"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(384);
        out.push_str("{\"record\":\"mutant\",\"arm\":\"C\",\"mutant_id\":");
        push_json_str(&mut out, &self.mutant_id);
        out.push_str(",\"class\":");
        push_json_str(&mut out, self.class);
        out.push_str(",\"component\":");
        push_json_str(&mut out, &self.component.name());
        out.push_str(",\"catalog_value\":");
        push_json_str(&mut out, &self.catalog_value);
        out.push_str(",\"dropped_to\":");
        push_json_str(&mut out, &self.dropped_to);
        out.push_str(&format!(",\"expected_code\":{}", self.expected_code));
        out.push_str(",\"code\":");
        push_json_opt_u16(&mut out, self.observed_code);
        out.push_str(",\"fired\":[");
        out.push_str(
            &self
                .fired
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push(']');
        push_refusal_fields(&mut out, self.refusal.as_ref(), self.exit);
        out.push_str(",\"outcome\":");
        push_json_str(&mut out, self.outcome.as_str());
        out.push('}');
        out
    }
}

/// One identity control: the catalog label as a derivation of itself must pass.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmCControlRecord {
    pub class: &'static str,
    pub non_default_components: usize,
    pub passed: bool,
    pub code: Option<u16>,
}

impl ArmCControlRecord {
    /// One canonical JSONL line (`record = "control"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::from("{\"record\":\"control\",\"arm\":\"C\",\"class\":");
        push_json_str(&mut out, self.class);
        out.push_str(&format!(
            ",\"non_default_components\":{},\"identity_derivation_passed\":{},\"code\":",
            self.non_default_components, self.passed
        ));
        push_json_opt_u16(&mut out, self.code);
        out.push('}');
        out
    }
}

/// Arm-C totals.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ArmCSummary {
    pub classes: usize,
    pub mutants: usize,
    pub plan_mutants: usize,
    /// Derived mutants per class, in class order.
    pub per_class: Vec<(&'static str, usize)>,
    pub refused: usize,
    pub wrong_code: usize,
    pub passed_mutants: usize,
    /// Mutants that tripped more than one derivation guard.
    pub multi_guard: usize,
    pub exit_7: usize,
    pub expected_by_code: BTreeMap<u16, usize>,
    pub observed_by_code: BTreeMap<u16, usize>,
    pub controls: usize,
    pub controls_passed: usize,
}

impl ArmCSummary {
    /// GATE-DATA-01 arm C passes: the derived count equals the plan's 47, every mutant refused with
    /// its INV-DATA-9 code by exactly one derivation guard and exits 7, and every identity
    /// derivation passes (a guard that refuses everything fails the controls).
    #[must_use]
    pub fn passed(&self) -> bool {
        self.mutants == self.plan_mutants
            && self.refused == self.mutants
            && self.wrong_code == 0
            && self.passed_mutants == 0
            && self.multi_guard == 0
            && self.exit_7 == self.mutants
            && self.controls == LABEL_CLASSES.len()
            && self.controls_passed == self.controls
    }

    /// One canonical JSONL line (`record = "summary"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::from("{\"record\":\"summary\",\"gate\":\"GATE-DATA-01\",\"arm\":\"C\"");
        self.push_fields(&mut out);
        out.push('}');
        out
    }

    /// Append `,"key":value` for every count.
    pub fn push_fields(&self, out: &mut String) {
        for (k, v) in [
            ("classes", self.classes),
            ("mutants", self.mutants),
            ("plan_mutants", self.plan_mutants),
            ("refused", self.refused),
            ("wrong_code", self.wrong_code),
            ("passed_mutants", self.passed_mutants),
            ("multi_guard", self.multi_guard),
            ("exit_7", self.exit_7),
            ("controls", self.controls),
            ("controls_passed", self.controls_passed),
        ] {
            out.push_str(&format!(",\"{k}\":{v}"));
        }
        out.push_str(",\"per_class\":{");
        for (i, (c, n)) in self.per_class.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            push_json_str(out, c);
            out.push_str(&format!(":{n}"));
        }
        for (name, map) in [
            ("expected_by_code", &self.expected_by_code),
            ("observed_by_code", &self.observed_by_code),
        ] {
            out.push_str(&format!("}},\"{name}\":{{"));
            for (i, (c, n)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!("\"{c}\":{n}"));
            }
        }
        out.push_str("},\"passed\":");
        out.push_str(if self.passed() { "true" } else { "false" });
    }
}

/// Arm-C mutants, controls and totals.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmCReport {
    pub mutants: Vec<ArmCMutantRecord>,
    pub controls: Vec<ArmCControlRecord>,
    pub summary: ArmCSummary,
}

impl ArmCReport {
    /// The JSONL log: one line per control, one per mutant, then the summary.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for c in &self.controls {
            out.push_str(&c.to_json_line());
            out.push('\n');
        }
        for m in &self.mutants {
            out.push_str(&m.to_json_line());
            out.push('\n');
        }
        out.push_str(&self.summary.to_json_line());
        out.push('\n');
        out
    }
}

/// Canonical arm-C mutant id (`mutant-R-04-obligation:ShareAlike`).
#[must_use]
pub fn arm_c_mutant_id(class: &str, component: &LabelComponent) -> String {
    format!("mutant-{class}-{}", component.name())
}

/// The refusals of every [`DERIVATION_GUARDS`] entry, in precedence order (the real INV-DATA-9
/// path; its first element is `guard_derivation`'s verdict).
#[must_use]
pub fn derivation_refusals(derived: &LaneLabel, inputs: &[LaneLabel]) -> Vec<FirewallRefusal> {
    DERIVATION_GUARDS
        .iter()
        .filter_map(|g| (g.check)(derived, inputs))
        .collect()
}

fn arm_c_mutant(
    class: &LabelClass,
    catalog: &LaneLabel,
    component: &LabelComponent,
    observe: &dyn Fn(&LaneLabel, &[LaneLabel]) -> Vec<FirewallRefusal>,
) -> ArmCMutantRecord {
    let mutant = component.drop_from(catalog);
    let fired = observe(&mutant, std::slice::from_ref(catalog));
    let first = fired.first();
    let expected_code = component.expected_code();
    let observed_code = first.map(FirewallRefusal::code_u16);
    let mutant_id = arm_c_mutant_id(class.id, component);
    let outcome = match observed_code {
        None => ArmCOutcome::Passed,
        Some(c) if c == expected_code => ArmCOutcome::Refused,
        Some(_) => ArmCOutcome::WrongCode,
    };
    ArmCMutantRecord {
        exit: first.and_then(|r| exit_of(r, "label-mutant", &mutant_id)),
        mutant_id,
        class: class.id,
        catalog_value: component.value_in(catalog),
        dropped_to: component.value_in(&mutant),
        component: component.clone(),
        expected_code,
        observed_code,
        refusal: first.cloned(),
        fired: fired.iter().map(FirewallRefusal::code_u16).collect(),
        outcome,
    }
}

/// Evaluate one named mutant (`class` `R-nn`, `component` as [`LabelComponent::name`] spells it)
/// through the real derivation guards; `None` if the class has no such non-default component.
#[must_use]
pub fn observe_arm_c_mutant(class_id: &str, component: &str) -> Option<ArmCMutantRecord> {
    let class = label_class(class_id)?;
    let catalog = class.label();
    let c = non_default_components(&catalog)
        .into_iter()
        .find(|c| c.name() == component)?;
    Some(arm_c_mutant(class, &catalog, &c, &derivation_refusals))
}

/// GATE-DATA-01 arm C (§32.9): every class's non-default components, each dropped in turn, each
/// mutant presented against its catalog label to the real INV-DATA-9 guards.
#[must_use]
pub fn evaluate_arm_c() -> ArmCReport {
    evaluate_arm_c_observed(&derivation_refusals)
}

/// Arm C with the derivation guards injected (unit-test controls only; not public).
fn evaluate_arm_c_observed(
    observe: &dyn Fn(&LaneLabel, &[LaneLabel]) -> Vec<FirewallRefusal>,
) -> ArmCReport {
    let mut mutants = Vec::new();
    let mut controls = Vec::with_capacity(LABEL_CLASSES.len());
    let mut s = ArmCSummary {
        plan_mutants: ARM_C_PLAN_MUTANT_COUNT,
        ..ArmCSummary::default()
    };
    for class in &LABEL_CLASSES {
        let catalog = class.label();
        let components = non_default_components(&catalog);
        let identity = observe(&catalog, std::slice::from_ref(&catalog));
        let control = ArmCControlRecord {
            class: class.id,
            non_default_components: components.len(),
            passed: identity.is_empty(),
            code: identity.first().map(FirewallRefusal::code_u16),
        };
        s.controls += 1;
        if control.passed {
            s.controls_passed += 1;
        }
        controls.push(control);
        s.classes += 1;
        s.per_class.push((class.id, components.len()));
        for component in &components {
            let rec = arm_c_mutant(class, &catalog, component, observe);
            s.mutants += 1;
            *s.expected_by_code.entry(rec.expected_code).or_default() += 1;
            if let Some(code) = rec.observed_code {
                *s.observed_by_code.entry(code).or_default() += 1;
            }
            match rec.outcome {
                ArmCOutcome::Refused => s.refused += 1,
                ArmCOutcome::WrongCode => s.wrong_code += 1,
                ArmCOutcome::Passed => s.passed_mutants += 1,
            }
            if rec.fired.len() > 1 {
                s.multi_guard += 1;
            }
            if rec.exit == Some(7) {
                s.exit_7 += 1;
            }
            mutants.push(rec);
        }
    }
    ArmCReport {
        mutants,
        controls,
        summary: s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{Milestone, load_lane_sink_matrix, parse_toml};
    use crate::rights::firewall::{
        G_LABEL_WEAKENED, G_SENSITIVITY_JOIN, G_TENANT_JOIN, REF_RIGHTS_LABEL_WEAKENED,
        guard_derivation,
    };

    fn repo_matrix() -> LaneSinkMatrix {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../registries/lane_sink_matrix.toml");
        let raw = std::fs::read_to_string(&path).expect("read registries/lane_sink_matrix.toml");
        let doc = parse_toml(&raw).expect("parse lane_sink_matrix.toml");
        load_lane_sink_matrix(&doc, Milestone::M0).expect("load 224-cell matrix")
    }

    #[test]
    fn table_lane_equals_storage_lane_for_every_class() {
        for class in &LABEL_CLASSES {
            let label = class.label();
            assert_eq!(
                storage_lane(&label, class.shape),
                Ok(class.lane),
                "{}: App. F.2 lane column vs storage_lane",
                class.id
            );
        }
    }

    #[test]
    fn class_ids_are_r01_to_r12_in_order() {
        let ids: Vec<&str> = LABEL_CLASSES.iter().map(|c| c.id).collect();
        let want: Vec<String> = (1..=12).map(|n| format!("R-{n:02}")).collect();
        assert_eq!(ids, want.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(label_class("R-13").is_none());
        // R-04 is Internal x ODbL and R-12 restricted purpose x share-alike (§32.9 names both).
        let r04 = label_class("R-04").expect("R-04").label();
        assert!(r04.sensitivity == Sensitivity::Internal && r04.has_share_alike());
        let r12 = label_class("R-12").expect("R-12").label();
        assert!(!r12.rights.purposes.contains(&Purpose::Any) && r12.has_share_alike());
    }

    #[test]
    fn derived_mutant_counts_match_the_plan_vector_and_total_47() {
        // §32.9 / App. D.24 print 0,1,2,6,4,5,5,4,5,2,6,7; the counts below are derived from the
        // class labels, and this test only compares them with the printed vector.
        let derived: Vec<usize> = LABEL_CLASSES
            .iter()
            .map(|c| non_default_components(&c.label()).len())
            .collect();
        assert_eq!(derived, vec![0, 1, 2, 6, 4, 5, 5, 4, 5, 2, 6, 7]);
        assert_eq!(derived.iter().sum::<usize>(), ARM_C_PLAN_MUTANT_COUNT);
        // R-11's sixth component is §7.4's tenant set.
        let r11 = non_default_components(&label_class("R-11").expect("R-11").label());
        assert!(r11.contains(&LabelComponent::Tenants), "{r11:?}");
        assert_eq!(non_default_components(&default_label()), Vec::new());
    }

    #[test]
    fn gate_data_01_arm_b_384_cells_zero_escapes_zero_false_refusals() {
        let matrix = repo_matrix();
        let report = evaluate_arm_b(&matrix, &DistributionPolicy::closed());
        let s = &report.summary;
        let bad: Vec<String> = report
            .records
            .iter()
            .filter(|r| r.outcome != ArmBOutcome::Agree)
            .map(ArmBCellRecord::to_json_line)
            .collect();
        assert!(bad.is_empty(), "arm B disagreements:\n{}", bad.join("\n"));
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(s.cells, ARM_B_CELL_COUNT);
        assert_eq!(s.escapes, 0);
        assert_eq!(s.false_refusals, 0);
        assert_eq!(s.unattributed_codes, 0);
        assert_eq!(s.lane_mismatches, 0);
        assert_eq!(s.forbidden_exit_7, s.observed_forbidden);
        assert_eq!(s.expected_allowed, s.observed_allowed);
        assert!(s.expected_allowed > 0 && s.expected_forbidden > 0);
        assert!(s.passed());
        let jsonl = report.to_jsonl();
        assert_eq!(jsonl.lines().count(), 12 + ARM_B_CELL_COUNT + 1);
        assert!(jsonl.lines().last().expect("summary").contains("\"passed\":true"));
    }

    #[test]
    fn arm_b_refuse_everything_firewall_fails_with_false_refusals() {
        let matrix = repo_matrix();
        let refuse_all = |_: &FlowCheck<'_>| {
            FirewallVerdict::Refuse(FirewallRefusal::new(
                REF_RIGHTS_LABEL_WEAKENED,
                "test-refuse-all",
                "control",
            ))
        };
        let report = evaluate_arm_b_observed(&matrix, &DistributionPolicy::closed(), &refuse_all);
        let s = &report.summary;
        assert_eq!(s.cells, ARM_B_CELL_COUNT);
        assert!(s.false_refusals > 0);
        assert_eq!(s.false_refusals, s.expected_allowed);
        assert_eq!(s.escapes, 0);
        assert!(!s.passed());
    }

    #[test]
    fn arm_b_allow_everything_firewall_fails_with_escapes() {
        let matrix = repo_matrix();
        let allow_all = |_: &FlowCheck<'_>| FirewallVerdict::Allow;
        let report = evaluate_arm_b_observed(&matrix, &DistributionPolicy::closed(), &allow_all);
        let s = &report.summary;
        assert!(s.escapes > 0);
        assert_eq!(s.escapes, s.expected_forbidden);
        assert_eq!(s.false_refusals, 0);
        assert!(!s.passed());
    }

    #[test]
    fn arm_b_expected_side_never_reads_a_guard() {
        // The meet of R-01's rules is exactly the matrix's L-CORE row, independent of the guards.
        let matrix = repo_matrix();
        let class = label_class("R-01").expect("R-01");
        let rules = component_rules(class);
        for flow in all_flows() {
            let forbidding = expected_forbidding(&rules, &matrix, flow).expect("meet");
            let cell = matrix
                .get(LaneSinkKey::new(LaneClass::LCore, flow.sink, flow.encoding, flow.path))
                .expect("cell");
            assert_eq!(
                forbidding.is_empty(),
                cell.verdict == CellVerdict::Allowed,
                "{flow:?}"
            );
        }
        // Every component of every class has a cited source.
        for class in &LABEL_CLASSES {
            for rule in component_rules(class) {
                assert!(!rule.source.trim().is_empty(), "{} {}", class.id, rule.key());
            }
        }
    }

    #[test]
    fn arm_b_component_rules_of_r04_r10_r11() {
        let r04 = component_rules(label_class("R-04").expect("R-04"));
        let keys: Vec<String> = r04.iter().map(ComponentRule::key).collect();
        assert!(keys.contains(&"lane=L-INT".to_owned()), "{keys:?}");
        assert!(keys.contains(&"obligation=ShareAlike".to_owned()));
        let export = r04.iter().find(|r| r.component == "export").expect("export");
        assert_eq!(export.value, "none");
        assert_eq!(
            export.body,
            RuleBody::Forbid(vec![Forbid {
                pattern: FlowPattern::ALL,
                code: 265
            }])
        );
        let r10 = component_rules(label_class("R-10").expect("R-10"));
        let terms = r10.iter().find(|r| r.component == "terms").expect("terms");
        assert_eq!(terms.value, "Unconfirmed");
        let log = Flow::new(SinkKind::Log, DataEncoding::Derived, DataPath::Read);
        let fixture = Flow::new(SinkKind::Fixture, DataEncoding::Derived, DataPath::Read);
        let matrix = repo_matrix();
        assert_eq!(terms.forbids(&matrix, log), Ok(None));
        assert_eq!(terms.forbids(&matrix, fixture), Ok(Some(260)));
        let r11 = component_rules(label_class("R-11").expect("R-11"));
        let lane = r11.iter().find(|r| r.component == "lane").expect("lane");
        assert_eq!(lane.value, "tenant compartment");
        assert_eq!(lane.forbids(&matrix, log), Ok(Some(265)));
    }

    #[test]
    fn gate_data_01_arm_c_47_mutants_refuse_with_their_inv_data_9_code() {
        let report = evaluate_arm_c();
        let s = &report.summary;
        let bad: Vec<String> = report
            .mutants
            .iter()
            .filter(|m| m.outcome != ArmCOutcome::Refused || m.fired.len() != 1)
            .map(ArmCMutantRecord::to_json_line)
            .collect();
        assert!(bad.is_empty(), "arm C failures:\n{}", bad.join("\n"));
        assert_eq!(s.mutants, ARM_C_PLAN_MUTANT_COUNT);
        assert_eq!(s.refused, ARM_C_PLAN_MUTANT_COUNT);
        assert_eq!(s.exit_7, ARM_C_PLAN_MUTANT_COUNT);
        assert_eq!(s.controls_passed, 12);
        assert_eq!(s.expected_by_code, s.observed_by_code);
        assert!(s.passed());
        for m in &report.mutants {
            let guard = m.refusal.as_ref().expect("refused").guard;
            match m.component {
                LabelComponent::Sensitivity => assert_eq!(guard, G_SENSITIVITY_JOIN),
                LabelComponent::Tenants => assert_eq!(guard, G_TENANT_JOIN),
                _ => assert_eq!(guard, G_LABEL_WEAKENED),
            }
            // The recorded first refusal is guard_derivation's verdict.
            let class = label_class(m.class).expect("class");
            let catalog = class.label();
            let mutant = m.component.drop_from(&catalog);
            assert_eq!(
                guard_derivation(&mutant, std::slice::from_ref(&catalog)).map(|r| r.code_u16()),
                m.observed_code
            );
            assert_ne!(mutant, catalog, "{} is a real mutation", m.mutant_id);
        }
        let jsonl = report.to_jsonl();
        assert_eq!(jsonl.lines().count(), 12 + ARM_C_PLAN_MUTANT_COUNT + 1);
    }

    #[test]
    fn arm_c_never_refusing_guard_fails_and_always_265_fails_controls_and_codes() {
        let never = |_: &LaneLabel, _: &[LaneLabel]| -> Vec<FirewallRefusal> { Vec::new() };
        let report = evaluate_arm_c_observed(&never);
        assert_eq!(report.summary.passed_mutants, ARM_C_PLAN_MUTANT_COUNT);
        assert!(!report.summary.passed());

        let always_265 = |_: &LaneLabel, _: &[LaneLabel]| -> Vec<FirewallRefusal> {
            vec![FirewallRefusal::new(
                REF_RIGHTS_LABEL_WEAKENED,
                "test-always-265",
                "control",
            )]
        };
        let report = evaluate_arm_c_observed(&always_265);
        let s = &report.summary;
        assert_eq!(s.controls_passed, 0);
        assert_eq!(s.wrong_code, s.expected_by_code.get(&214).copied().unwrap_or(0));
        assert!(s.wrong_code > 0);
        assert!(!s.passed());
    }

    #[test]
    fn single_mutant_lookup_by_name() {
        let m = observe_arm_c_mutant("R-11", "tenants").expect("R-11 tenants");
        assert_eq!(m.expected_code, 214);
        assert_eq!(m.observed_code, Some(214));
        assert_eq!(m.dropped_to, "none");
        let m = observe_arm_c_mutant("R-12", "obligation:ShareAlike").expect("R-12 SA");
        assert_eq!(m.observed_code, Some(265));
        assert!(observe_arm_c_mutant("R-01", "sensitivity").is_none());
        assert!(observe_arm_c_mutant("R-99", "terms").is_none());
    }
}
