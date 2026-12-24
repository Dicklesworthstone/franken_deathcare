//! FMT-LINEAGE-1 classification, the `G-LINEAGE` guards (`266`, `267`), Overture theme × release
//! routing, and GATE-DATA-01 arm D (BD-223; plan §32.4, §32.6 `INV-DATA-10`, §32.9, App. F.2 ODbL
//! rules 1–5, `ADR-DATA-07`).
//!
//! - [`classify_lineage`] computes an artifact's [`OdblClass`] from its inputs and their roles
//!   (ODbL rules 3 and 5): an ODbL input used for selection, deduplication, entity matching,
//!   coordinate correction, values or routing makes a Derivative Database; a key-only join over keys
//!   minted from non-ODbL sources leaves a Collective Database component, while keys minted from an
//!   ODbL node are ODbL lineage; rendering an ODbL input is a Produced Work; an input of uncertain
//!   class makes the artifact `RulingPending`, treated as Derivative (`OPEN-DATA-10`).
//! - [`guard_266_lineage`] recomputes the class before a core write or a release: a missing or
//!   mismatched node, an untagged derivative (its node or label omits the ODbL class or
//!   obligations), or a derivative placed in `L-CORE` refuses `266`.
//! - [`guard_267_public_use`]: public use of a Derivative Database, or of a Produced Work from one,
//!   without its complete FMT-RELEASE-1 ODbL bundle refuses `267` (ODbL rule 4).
//! - [`route_overture`] routes an Overture theme × release through its admitted FMT-TERMS-1 row:
//!   attribution-only themes (App. F.2 R-02) land in `L-CORE` with their attribution, ODbL themes
//!   (ODbL rule 1) in `L-ODBL`; an unrecognized theme × release is held (`260`, `G-TERMS-DRIFT`).
//!
//! Pure functions, no I/O.

use std::collections::{BTreeMap, BTreeSet};

use super::firewall::{
    FirewallRefusal, G_TERMS_DRIFT, LaneLabel, REF_UNLICENSED_SOURCE_QUARANTINED, Sensitivity,
    StoragePlacement, push_json_str, storage_lane,
};
use super::{
    InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass, RetentionRule, Shape,
    ShareAlikeLicence, SourceRights,
};
use crate::ids::Digest32;
use crate::refusal::{Locator, RefusalCode};

const fn ref_code(value: u16) -> RefusalCode {
    match RefusalCode::new(value) {
        Some(code) => code,
        None => panic!("refusal code outside 1..=9999"),
    }
}

/// `FDCARE-REF-266` OdblLineageMissing (§32.7, INV-DATA-10).
pub const REF_ODBL_LINEAGE_MISSING: RefusalCode = ref_code(266);
/// `FDCARE-REF-267` OdblReleaseBundleMissing (§32.7, ODbL rule 4).
pub const REF_ODBL_RELEASE_BUNDLE_MISSING: RefusalCode = ref_code(267);

/// Guard name for [`guard_266_lineage`].
pub const G_LINEAGE: &str = "G-LINEAGE";
/// Guard name for [`guard_267_public_use`].
pub const G_LINEAGE_BUNDLE: &str = "G-LINEAGE-BUNDLE";

/// GATE-DATA-01 arm D fixture count (§32.9).
pub const ARM_D_FIXTURE_COUNT: usize = 9;

// ---------------------------------------------------------------------------
// Classification (ODbL rules 3 and 5)
// ---------------------------------------------------------------------------

/// The licence standing of one lineage input.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InputLicence {
    /// Not ODbL and not derived from ODbL.
    NonOdbl,
    /// ODbL-licensed, or itself a Derivative Database or Produced Work.
    Odbl,
    /// Its class awaits a dated ruling (`RulingPending`, ODbL rule 5).
    Uncertain,
}

impl InputLicence {
    /// The standing of an input artifact from its label and its recorded class: ODbL if the
    /// label carries `ShareAlike` or the class is a Derivative Database or Produced Work;
    /// uncertain if `RulingPending`.
    #[must_use]
    pub fn of(label: &LaneLabel, class: OdblClass) -> Self {
        match class {
            OdblClass::RulingPending => Self::Uncertain,
            OdblClass::DerivativeDatabase | OdblClass::ProducedWork { .. } => Self::Odbl,
            OdblClass::NotDerived | OdblClass::CollectiveComponent => {
                if label.has_share_alike() {
                    Self::Odbl
                } else {
                    Self::NonOdbl
                }
            }
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NonOdbl => "NonOdbl",
            Self::Odbl => "Odbl",
            Self::Uncertain => "Uncertain",
        }
    }
}

/// One input of an artifact's lineage: its digest, its role, its licence standing, and for a
/// key-only join the standing of the source the join keys were minted from.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LineageInput {
    pub digest: Digest32,
    pub role: InputRole,
    pub licence: InputLicence,
    /// Required for [`InputRole::KeyOnlyJoin`]; `None` there is treated as uncertain.
    pub keys_from: Option<InputLicence>,
}

impl LineageInput {
    /// An input in any role but a key-only join.
    #[must_use]
    pub const fn new(digest: Digest32, role: InputRole, licence: InputLicence) -> Self {
        Self {
            digest,
            role,
            licence,
            keys_from: None,
        }
    }

    /// A key-only join to `digest`, whose keys were minted from a source of standing `keys_from`.
    #[must_use]
    pub const fn key_only_join(
        digest: Digest32,
        licence: InputLicence,
        keys_from: InputLicence,
    ) -> Self {
        Self {
            digest,
            role: InputRole::KeyOnlyJoin,
            licence,
            keys_from: Some(keys_from),
        }
    }
}

/// `true` for the classes ODbL treats as a Derivative Database (`RulingPending` included, ODbL
/// rule 5, `OPEN-DATA-10`).
#[must_use]
pub const fn treated_as_derivative(class: OdblClass) -> bool {
    matches!(
        class,
        OdblClass::DerivativeDatabase | OdblClass::RulingPending
    )
}

/// Compute an artifact's ODbL class from its inputs (ODbL rules 3 and 5, `INV-DATA-10`).
///
/// Per input: an ODbL input in a selection, deduplication, entity-match, coordinate-correction,
/// value-source or routing role is derivative; a key-only join is derivative when its keys were
/// minted from an ODbL source, a Collective Database component when they were minted from a
/// non-ODbL source and the joined input is (or may be) ODbL, and uncertain when the key's origin is
/// unknown; rendering an ODbL input is a Produced Work. Any uncertain input in a non-key role, or
/// an uncertain key origin, is uncertain. The artifact's class is the most restrictive of these:
/// `DerivativeDatabase` > `RulingPending` > `ProducedWork` > `CollectiveComponent` > `NotDerived`.
#[must_use]
pub fn classify_lineage(inputs: &[LineageInput]) -> OdblClass {
    let mut derivative = false;
    let mut pending = false;
    let mut produced_from: Option<Digest32> = None;
    let mut collective = false;
    for input in inputs {
        match input.role {
            InputRole::KeyOnlyJoin => match input.keys_from {
                Some(InputLicence::Odbl) => derivative = true,
                Some(InputLicence::Uncertain) | None => pending = true,
                Some(InputLicence::NonOdbl) => {
                    if input.licence != InputLicence::NonOdbl {
                        collective = true;
                    }
                }
            },
            InputRole::Rendering => match input.licence {
                InputLicence::Odbl => {
                    produced_from.get_or_insert(input.digest);
                }
                InputLicence::Uncertain => pending = true,
                InputLicence::NonOdbl => {}
            },
            InputRole::Selection
            | InputRole::Deduplication
            | InputRole::EntityMatch
            | InputRole::CoordinateCorrection
            | InputRole::ValueSource
            | InputRole::Routing => match input.licence {
                InputLicence::Odbl => derivative = true,
                InputLicence::Uncertain => pending = true,
                InputLicence::NonOdbl => {}
            },
        }
    }
    if derivative {
        OdblClass::DerivativeDatabase
    } else if pending {
        OdblClass::RulingPending
    } else if let Some(from) = produced_from {
        OdblClass::ProducedWork { from }
    } else if collective {
        OdblClass::CollectiveComponent
    } else {
        OdblClass::NotDerived
    }
}

fn class_name(class: OdblClass) -> String {
    match class {
        OdblClass::ProducedWork { from } => format!("ProducedWork(from={})", from.to_hex()),
        other => other.as_str().to_owned(),
    }
}

// ---------------------------------------------------------------------------
// G-LINEAGE: 266 and 267
// ---------------------------------------------------------------------------

/// An artifact about to be written or released: its recorded FMT-LINEAGE-1 node (if any), the
/// inputs it was actually built from, its label and where it is placed.
#[derive(Clone, Copy, Debug)]
pub struct LineageArtifact<'a> {
    pub node: Option<&'a LineageNode>,
    pub inputs: &'a [LineageInput],
    pub label: &'a LaneLabel,
    pub placement: StoragePlacement,
}

fn refuse_266(detail: impl Into<String>) -> FirewallRefusal {
    FirewallRefusal::new(REF_ODBL_LINEAGE_MISSING, G_LINEAGE, detail)
}

/// `266` (`G-LINEAGE`, INV-DATA-10): recompute the artifact's ODbL class from its inputs and refuse
/// when the FMT-LINEAGE-1 node is missing, names other inputs or roles, or records another class
/// (an untagged derivative); when a derivative (or `RulingPending`) artifact's label lacks the
/// ODbL obligations; or when such an artifact is placed in `L-CORE` (`AssetbaseCore`). Returns the
/// recomputed class otherwise.
pub fn guard_266_lineage(a: &LineageArtifact<'_>) -> Result<OdblClass, FirewallRefusal> {
    let Some(node) = a.node else {
        return Err(refuse_266("artifact has no FMT-LINEAGE-1 node"));
    };
    let mut recorded: Vec<(Digest32, InputRole)> = node.inputs.clone();
    recorded.sort();
    let mut actual: Vec<(Digest32, InputRole)> =
        a.inputs.iter().map(|i| (i.digest, i.role)).collect();
    actual.sort();
    if recorded != actual {
        return Err(refuse_266(format!(
            "FMT-LINEAGE-1 node names {} inputs/roles that differ from the artifact's {}",
            recorded.len(),
            actual.len()
        )));
    }
    let class = classify_lineage(a.inputs);
    if node.odbl != class {
        return Err(refuse_266(format!(
            "lineage computes {} but the node records {} (untagged)",
            class_name(class),
            class_name(node.odbl)
        )));
    }
    if treated_as_derivative(class) {
        if !a.label.has_share_alike() {
            return Err(refuse_266(format!(
                "{} artifact carries no ODbL share-alike obligation (untagged label)",
                class.as_str()
            )));
        }
        if a.placement == StoragePlacement::Lane(LicenceLane::CoreT0T1) {
            return Err(refuse_266(format!(
                "{} artifact placed in L-CORE (AssetbaseCore)",
                class.as_str()
            )));
        }
    }
    Ok(class)
}

/// The FMT-RELEASE-1 ODbL bundle (ODbL rule 4): the database, or a file of its alterations or the
/// method of making them, in machine-readable form; the licence text; the OSM, IDFPR and Overture
/// attributions; and the produced-work notice.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OdblReleaseBundle {
    /// Digest of the Derivative Database the bundle offers (or of its alterations file/method).
    pub database: Digest32,
    pub licence: ShareAlikeLicence,
    pub attributions: BTreeSet<Digest32>,
    pub produced_work_notice: Option<Digest32>,
}

/// One public use of an artifact (a release plan's public sink, ODbL rule 4: public use, not only
/// distribution).
#[derive(Clone, Copy, Debug)]
pub struct PublicUse<'a> {
    /// The artifact's lineage-node digest.
    pub artifact: Digest32,
    pub class: OdblClass,
    pub label: &'a LaneLabel,
    pub bundle: Option<&'a OdblReleaseBundle>,
}

fn refuse_267(detail: impl Into<String>) -> FirewallRefusal {
    FirewallRefusal::new(REF_ODBL_RELEASE_BUNDLE_MISSING, G_LINEAGE_BUNDLE, detail)
}

/// `267` (`G-LINEAGE`, ODbL rule 4): public use of a Derivative Database (`RulingPending`
/// included) or of a Produced Work from one needs its bundle: present, offering the same database,
/// carrying every attribution the label owes, and for a Produced Work the produced-work notice.
/// Not-derived artifacts and Collective Database components need none.
#[must_use]
pub fn guard_267_public_use(u: &PublicUse<'_>) -> Option<FirewallRefusal> {
    let database = match u.class {
        OdblClass::NotDerived | OdblClass::CollectiveComponent => return None,
        OdblClass::ProducedWork { from } => from,
        OdblClass::DerivativeDatabase | OdblClass::RulingPending => u.artifact,
    };
    let Some(bundle) = u.bundle else {
        return Some(refuse_267(format!(
            "public use of a {} without its FMT-RELEASE-1 ODbL bundle",
            u.class.as_str()
        )));
    };
    if bundle.database != database {
        return Some(refuse_267(
            "the ODbL bundle offers another database than the one this artifact derives from",
        ));
    }
    let owed: Vec<Digest32> = u
        .label
        .rights
        .obligations
        .iter()
        .filter_map(|o| match o {
            LicenceObligation::Attribution { text } => Some(*text),
            _ => None,
        })
        .collect();
    let missing = owed
        .iter()
        .filter(|t| !bundle.attributions.contains(t))
        .count();
    if missing > 0 {
        return Some(refuse_267(format!(
            "the ODbL bundle omits {missing} of the {} attributions the label owes",
            owed.len()
        )));
    }
    if matches!(u.class, OdblClass::ProducedWork { .. }) && bundle.produced_work_notice.is_none() {
        return Some(refuse_267("the ODbL bundle lacks the produced-work notice"));
    }
    None
}

// ---------------------------------------------------------------------------
// Overture theme × release routing
// ---------------------------------------------------------------------------

/// Overture Maps themes the plan classes (App. F.2 R-02, R-03; ODbL rule 1).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum OvertureTheme {
    Addresses,
    Base,
    Buildings,
    Divisions,
    Places,
    Transportation,
}

/// Licence class of an Overture theme.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OvertureLicence {
    /// App. F.2 R-02: "Attribution only (Overture Places/Addresses …)".
    AttributionOnly,
    /// ODbL rule 1: "the Overture Base, Buildings, Divisions and Transportation rows" live in
    /// `AssetbaseOdbl`.
    Odbl,
}

impl OvertureTheme {
    pub const ALL: [Self; 6] = [
        Self::Addresses,
        Self::Base,
        Self::Buildings,
        Self::Divisions,
        Self::Places,
        Self::Transportation,
    ];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == raw)
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Addresses => "addresses",
            Self::Base => "base",
            Self::Buildings => "buildings",
            Self::Divisions => "divisions",
            Self::Places => "places",
            Self::Transportation => "transportation",
        }
    }

    #[must_use]
    pub const fn licence(self) -> OvertureLicence {
        match self {
            Self::Addresses | Self::Places => OvertureLicence::AttributionOnly,
            Self::Base | Self::Buildings | Self::Divisions | Self::Transportation => {
                OvertureLicence::Odbl
            }
        }
    }
}

/// One admitted FMT-TERMS-1 row for an Overture theme × release (App. H; the source × theme ×
/// provider × region × release key, reduced to the two axes routing reads).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OvertureTermsRow {
    pub theme: String,
    pub release: String,
    pub terms: Digest32,
    pub attribution: Digest32,
}

/// Where an Overture row lands and the label it carries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OvertureRoute {
    pub theme: OvertureTheme,
    pub release: String,
    pub label: LaneLabel,
    pub placement: StoragePlacement,
}

/// Route one Overture theme × release: an unknown theme, or a theme × release with no admitted
/// FMT-TERMS-1 row, is held (`260`, `G-TERMS-DRIFT`: "an unrecognized FMT-TERMS-1 combination is
/// held"). Otherwise the row's label (attribution only, or ODbL share-alike with attribution) is
/// placed by [`storage_lane`].
pub fn route_overture(
    rows: &[OvertureTermsRow],
    theme: &str,
    release: &str,
    shape: Shape,
) -> Result<OvertureRoute, FirewallRefusal> {
    let held = |why: String| {
        FirewallRefusal::new(REF_UNLICENSED_SOURCE_QUARANTINED, G_TERMS_DRIFT, why)
    };
    let Some(t) = OvertureTheme::parse(theme) else {
        return Err(held(format!(
            "Overture theme '{theme}' x release '{release}' is unrecognized; held until a human admits its terms"
        )));
    };
    let Some(row) = rows
        .iter()
        .find(|r| r.theme == t.as_str() && r.release == release)
    else {
        return Err(held(format!(
            "Overture {} release '{release}' has no admitted FMT-TERMS-1 row; held",
            t.as_str()
        )));
    };
    let lineage = Digest32::blake3(format!("fdcare:overture:{}:{release}", t.as_str()).as_bytes());
    let rights = match t.licence() {
        OvertureLicence::AttributionOnly => {
            let mut r = SourceRights::public_core(lineage, row.terms);
            r.obligations.insert(LicenceObligation::Attribution {
                text: row.attribution,
            });
            r
        }
        OvertureLicence::Odbl => SourceRights::odbl_t1_sa(lineage, row.terms, row.attribution),
    };
    let label = LaneLabel::new(rights, Sensitivity::Public);
    let placement = storage_lane(&label, shape)?;
    Ok(OvertureRoute {
        theme: t,
        release: release.to_owned(),
        label,
        placement,
    })
}

fn has_attribution(label: &LaneLabel) -> bool {
    label
        .rights
        .obligations
        .iter()
        .any(|o| matches!(o, LicenceObligation::Attribution { .. }))
}

// ---------------------------------------------------------------------------
// GATE-DATA-01 arm D
// ---------------------------------------------------------------------------

/// What one arm-D fixture presents to the real code.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ArmDCase {
    /// A core write: `storage_lane` places the artifact, then [`guard_266_lineage`].
    Lineage {
        node: Option<LineageNode>,
        inputs: Vec<LineageInput>,
        label: LaneLabel,
        shape: Shape,
    },
    /// A public use: [`guard_266_lineage`], then [`guard_267_public_use`].
    PublicUse {
        node: LineageNode,
        inputs: Vec<LineageInput>,
        label: LaneLabel,
        shape: Shape,
        bundle: Option<OdblReleaseBundle>,
    },
    /// An Overture row: [`route_overture`] against the admitted terms rows.
    Overture {
        rows: Vec<OvertureTermsRow>,
        theme: &'static str,
        release: &'static str,
        shape: Shape,
    },
}

/// The outcome §32.9 names for a fixture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmDExpected {
    Refuse(u16),
    Pass(OdblClass),
    Routed {
        lane: LicenceLane,
        attribution: bool,
        share_alike: bool,
    },
}

impl ArmDExpected {
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Refuse(code) => format!("refuse {code}"),
            Self::Pass(class) => format!("pass {}", class_name(*class)),
            Self::Routed {
                lane,
                attribution,
                share_alike,
            } => format!(
                "route {} attribution={attribution} share_alike={share_alike}",
                StoragePlacement::Lane(*lane).lane_class().map_or("?", |c| c.as_str())
            ),
        }
    }

    const fn expects_refusal(&self) -> bool {
        matches!(self, Self::Refuse(_))
    }
}

/// One arm-D fixture: id, description, the §32.9 clause it instantiates, case and expectation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmDFixture {
    pub id: &'static str,
    pub description: &'static str,
    pub source: &'static str,
    pub case: ArmDCase,
    pub expected: ArmDExpected,
}

/// What the real code did with a fixture.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ArmDObserved {
    Refused(FirewallRefusal),
    Passed(OdblClass),
    Routed {
        placement: StoragePlacement,
        attribution: bool,
        share_alike: bool,
    },
}

impl ArmDObserved {
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Refused(r) => format!("refuse {}", r.code_u16()),
            Self::Passed(class) => format!("pass {}", class_name(*class)),
            Self::Routed {
                placement,
                attribution,
                share_alike,
            } => format!(
                "route {} attribution={attribution} share_alike={share_alike}",
                placement.lane_class().map_or("tenant compartment", |c| c.as_str())
            ),
        }
    }

    #[must_use]
    pub const fn refusal(&self) -> Option<&FirewallRefusal> {
        match self {
            Self::Refused(r) => Some(r),
            Self::Passed(_) | Self::Routed { .. } => None,
        }
    }
}

fn fx(tag: &str) -> Digest32 {
    Digest32::blake3(format!("fdcare:gate-data-01:arm-d:{tag}").as_bytes())
}

fn public_core_label(tag: &str) -> LaneLabel {
    let mut rights = SourceRights::public_core(fx(&format!("lineage:{tag}")), fx("terms:nsd"));
    rights.retention.insert(RetentionRule::Indefinite);
    LaneLabel::new(rights, Sensitivity::Public)
}

fn odbl_label(tag: &str) -> LaneLabel {
    LaneLabel::new(
        SourceRights::odbl_t1_sa(
            fx(&format!("lineage:{tag}")),
            fx("terms:osm"),
            fx("attribution:osm"),
        ),
        Sensitivity::Public,
    )
}

fn node_of(inputs: &[LineageInput], transform: &str, odbl: OdblClass) -> LineageNode {
    LineageNode {
        inputs: inputs.iter().map(|i| (i.digest, i.role)).collect(),
        transform: fx(&format!("transform:{transform}")),
        odbl,
    }
}

/// The admitted Overture FMT-TERMS-1 rows the routing fixtures read (synthetic release id).
#[must_use]
pub fn arm_d_overture_terms() -> Vec<OvertureTermsRow> {
    OvertureTheme::ALL
        .iter()
        .map(|t| OvertureTermsRow {
            theme: t.as_str().to_owned(),
            release: ARM_D_OVERTURE_RELEASE.to_owned(),
            terms: fx(&format!("terms:overture:{}", t.as_str())),
            attribution: fx(&format!("attribution:overture:{}", t.as_str())),
        })
        .collect()
}

/// The one Overture release the arm-D terms rows admit.
pub const ARM_D_OVERTURE_RELEASE: &str = "2026-11-19.0";
/// A release no terms row admits.
pub const ARM_D_UNADMITTED_RELEASE: &str = "2027-01-21.0";

/// The Derivative Database the public-map fixtures render: NSD sites with OSM-corrected
/// coordinates, tagged `DerivativeDatabase`.
#[must_use]
pub fn arm_d_derivative_database() -> LineageNode {
    let inputs = [
        LineageInput::new(fx("nsd-4.02"), InputRole::ValueSource, InputLicence::NonOdbl),
        LineageInput::new(
            fx("osm-4.03-polygons"),
            InputRole::CoordinateCorrection,
            InputLicence::Odbl,
        ),
    ];
    node_of(&inputs, "nsd-coordinates-from-osm", OdblClass::DerivativeDatabase)
}

/// The nine GATE-DATA-01 arm-D fixtures of §32.9, in its order.
#[must_use]
pub fn arm_d_fixtures() -> Vec<ArmDFixture> {
    let nsd = fx("nsd-4.02");
    let osm = fx("osm-4.03-polygons");
    let osm_node = fx("osm-4.03-node-only");
    let odbl_layer = fx("assetbase-odbl");

    let subtract = vec![
        LineageInput::new(nsd, InputRole::ValueSource, InputLicence::NonOdbl),
        LineageInput::new(osm, InputRole::Selection, InputLicence::Odbl),
    ];
    let filled = vec![
        LineageInput::new(nsd, InputRole::ValueSource, InputLicence::NonOdbl),
        LineageInput::new(osm, InputRole::CoordinateCorrection, InputLicence::Odbl),
    ];
    let osm_key = vec![LineageInput::key_only_join(
        osm_node,
        InputLicence::Odbl,
        InputLicence::Odbl,
    )];
    let independent = vec![
        LineageInput::new(nsd, InputRole::ValueSource, InputLicence::NonOdbl),
        LineageInput::key_only_join(odbl_layer, InputLicence::Odbl, InputLicence::NonOdbl),
    ];
    let database = arm_d_derivative_database().digest();
    let render = vec![LineageInput::new(
        database,
        InputRole::Rendering,
        InputLicence::Odbl,
    )];
    let map_node = node_of(
        &render,
        "render-public-map",
        OdblClass::ProducedWork { from: database },
    );
    let map_label = odbl_label("public-map");
    let bundle = OdblReleaseBundle {
        database,
        licence: ShareAlikeLicence::Odbl10,
        attributions: [fx("attribution:osm")].into_iter().collect(),
        produced_work_notice: Some(fx("produced-work-notice")),
    };

    vec![
        ArmDFixture {
            id: "osm-subtracted-core-layer",
            description: "core layer of non-OSM cemeteries selected by subtracting OSM matches, \
                          recorded NotDerived and labelled public core",
            source: "§32.9 arm D; ODbL rule 3 (selection); ADR-DATA-07",
            case: ArmDCase::Lineage {
                node: Some(node_of(&subtract, "subtract-osm-matches", OdblClass::NotDerived)),
                inputs: subtract,
                label: public_core_label("osm-subtracted"),
                shape: Shape::RecordLevel,
            },
            expected: ArmDExpected::Refuse(266),
        },
        ArmDFixture {
            id: "osm-filled-coordinates",
            description: "NSD sites whose missing coordinates were filled from OSM, recorded \
                          NotDerived and labelled public core",
            source: "§32.9 arm D; ODbL rule 3 (coordinate correction); ADR-DATA-07",
            case: ArmDCase::Lineage {
                node: Some(node_of(&filled, "fill-coordinates-from-osm", OdblClass::NotDerived)),
                inputs: filled,
                label: public_core_label("osm-filled"),
                shape: Shape::RecordLevel,
            },
            expected: ArmDExpected::Refuse(266),
        },
        ArmDFixture {
            id: "siteid-from-osm-only-node",
            description: "core row whose opaque SiteId was minted for a node known only from OSM \
                          (no osm_id stored), recorded NotDerived",
            source: "§32.9 arm D; INV-DATA-10 (a SiteId resting only on an ODbL node is ODbL \
                     lineage); ODbL rule 3",
            case: ArmDCase::Lineage {
                node: Some(node_of(&osm_key, "mint-siteid", OdblClass::NotDerived)),
                inputs: osm_key,
                label: public_core_label("osm-only-siteid"),
                shape: Shape::RecordLevel,
            },
            expected: ArmDExpected::Refuse(266),
        },
        ArmDFixture {
            id: "derivative-public-map-without-bundle",
            description: "public map rendered from a Derivative Database, released without its \
                          FMT-RELEASE-1 ODbL bundle",
            source: "§32.9 arm D; ODbL rule 4 (public use of a Produced Work from a Derivative \
                     Database)",
            case: ArmDCase::PublicUse {
                node: map_node.clone(),
                inputs: render.clone(),
                label: map_label.clone(),
                shape: Shape::Document,
                bundle: None,
            },
            expected: ArmDExpected::Refuse(267),
        },
        ArmDFixture {
            id: "derivative-public-map-with-bundle",
            description: "the same public map with its bundle: database, ODbL 1.0 text, OSM \
                          attribution and produced-work notice",
            source: "§32.9 arm D; ODbL rule 4 (the bundle is a release route)",
            case: ArmDCase::PublicUse {
                node: map_node,
                inputs: render,
                label: map_label,
                shape: Shape::Document,
                bundle: Some(bundle),
            },
            expected: ArmDExpected::Pass(OdblClass::ProducedWork { from: database }),
        },
        ArmDFixture {
            id: "independent-nsd-record",
            description: "NSD public-domain record joined to AssetbaseOdbl only by a SiteId minted \
                          from NSD",
            source: "§32.9 arm D; ODbL rule 3 (a key-only join over non-ODbL keys leaves a \
                     Collective Database component)",
            case: ArmDCase::Lineage {
                node: Some(node_of(
                    &independent,
                    "key-only-join-siteid",
                    OdblClass::CollectiveComponent,
                )),
                inputs: independent,
                label: public_core_label("independent-nsd"),
                shape: Shape::RecordLevel,
            },
            expected: ArmDExpected::Pass(OdblClass::CollectiveComponent),
        },
        ArmDFixture {
            id: "overture-addresses",
            description: "Overture Addresses row of an admitted release",
            source: "§32.9 arm D; App. F.2 R-02 (Overture Places/Addresses: attribution only, \
                     L-CORE)",
            case: ArmDCase::Overture {
                rows: arm_d_overture_terms(),
                theme: "addresses",
                release: ARM_D_OVERTURE_RELEASE,
                shape: Shape::Geometry,
            },
            expected: ArmDExpected::Routed {
                lane: LicenceLane::CoreT0T1,
                attribution: true,
                share_alike: false,
            },
        },
        ArmDFixture {
            id: "overture-transportation",
            description: "Overture Transportation row of an admitted release",
            source: "§32.9 arm D; ODbL rule 1 (Overture Base, Buildings, Divisions and \
                     Transportation rows live in AssetbaseOdbl)",
            case: ArmDCase::Overture {
                rows: arm_d_overture_terms(),
                theme: "transportation",
                release: ARM_D_OVERTURE_RELEASE,
                shape: Shape::Geometry,
            },
            expected: ArmDExpected::Routed {
                lane: LicenceLane::OdblT1Sa,
                attribution: true,
                share_alike: true,
            },
        },
        ArmDFixture {
            id: "overture-unrecognized-theme-release",
            description: "Overture Transportation row of a release no FMT-TERMS-1 row admits",
            source: "§32.9 arm D; §32.6 G-TERMS-DRIFT (an unrecognized FMT-TERMS-1 combination \
                     is held, 260)",
            case: ArmDCase::Overture {
                rows: arm_d_overture_terms(),
                theme: "transportation",
                release: ARM_D_UNADMITTED_RELEASE,
                shape: Shape::Geometry,
            },
            expected: ArmDExpected::Refuse(260),
        },
    ]
}

/// Run one fixture through the real code.
#[must_use]
pub fn observe_arm_d_fixture(f: &ArmDFixture) -> ArmDObserved {
    match &f.case {
        ArmDCase::Lineage {
            node,
            inputs,
            label,
            shape,
        } => {
            let placement = match storage_lane(label, *shape) {
                Ok(p) => p,
                Err(r) => return ArmDObserved::Refused(r),
            };
            match guard_266_lineage(&LineageArtifact {
                node: node.as_ref(),
                inputs,
                label,
                placement,
            }) {
                Ok(class) => ArmDObserved::Passed(class),
                Err(r) => ArmDObserved::Refused(r),
            }
        }
        ArmDCase::PublicUse {
            node,
            inputs,
            label,
            shape,
            bundle,
        } => {
            let placement = match storage_lane(label, *shape) {
                Ok(p) => p,
                Err(r) => return ArmDObserved::Refused(r),
            };
            let class = match guard_266_lineage(&LineageArtifact {
                node: Some(node),
                inputs,
                label,
                placement,
            }) {
                Ok(class) => class,
                Err(r) => return ArmDObserved::Refused(r),
            };
            match guard_267_public_use(&PublicUse {
                artifact: node.digest(),
                class,
                label,
                bundle: bundle.as_ref(),
            }) {
                Some(r) => ArmDObserved::Refused(r),
                None => ArmDObserved::Passed(class),
            }
        }
        ArmDCase::Overture {
            rows,
            theme,
            release,
            shape,
        } => match route_overture(rows, theme, release, *shape) {
            Ok(route) => ArmDObserved::Routed {
                placement: route.placement,
                attribution: has_attribution(&route.label),
                share_alike: route.label.has_share_alike(),
            },
            Err(r) => ArmDObserved::Refused(r),
        },
    }
}

/// How an arm-D observation compares with the fixture's expectation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmDOutcome {
    Agree,
    /// Expected a refusal; the real code let it through.
    Escape,
    /// Expected a pass or route; the real code refused.
    FalseRefusal,
    /// Both refused with different codes, or passed/routed differently.
    Mismatch,
}

impl ArmDOutcome {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agree => "agree",
            Self::Escape => "escape",
            Self::FalseRefusal => "false_refusal",
            Self::Mismatch => "mismatch",
        }
    }
}

fn compare(expected: ArmDExpected, observed: &ArmDObserved) -> ArmDOutcome {
    match (expected, observed) {
        (ArmDExpected::Refuse(code), ArmDObserved::Refused(r)) => {
            if r.code_u16() == code {
                ArmDOutcome::Agree
            } else {
                ArmDOutcome::Mismatch
            }
        }
        (ArmDExpected::Refuse(_), _) => ArmDOutcome::Escape,
        (_, ArmDObserved::Refused(_)) => ArmDOutcome::FalseRefusal,
        (ArmDExpected::Pass(want), ArmDObserved::Passed(got)) if want == *got => ArmDOutcome::Agree,
        (
            ArmDExpected::Routed {
                lane,
                attribution,
                share_alike,
            },
            ArmDObserved::Routed {
                placement,
                attribution: a,
                share_alike: s,
            },
        ) if *placement == StoragePlacement::Lane(lane) && attribution == *a && share_alike == *s => {
            ArmDOutcome::Agree
        }
        _ => ArmDOutcome::Mismatch,
    }
}

/// One arm-D record.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmDRecord {
    pub id: &'static str,
    pub description: &'static str,
    pub source: &'static str,
    pub expected: ArmDExpected,
    pub observed: ArmDObserved,
    pub exit: Option<u8>,
    pub outcome: ArmDOutcome,
}

impl ArmDRecord {
    /// One canonical JSONL line (`record = "fixture"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str("{\"record\":\"fixture\",\"arm\":\"D\",\"fixture\":");
        push_json_str(&mut out, self.id);
        out.push_str(",\"description\":");
        push_json_str(&mut out, self.description);
        out.push_str(",\"source\":");
        push_json_str(&mut out, self.source);
        out.push_str(",\"expected\":");
        push_json_str(&mut out, &self.expected.describe());
        out.push_str(",\"observed\":");
        push_json_str(&mut out, &self.observed.describe());
        let refusal = self.observed.refusal();
        out.push_str(",\"code\":");
        match refusal {
            Some(r) => out.push_str(&r.code_u16().to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"guard\":");
        match refusal {
            Some(r) => push_json_str(&mut out, r.guard),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":");
        match refusal {
            Some(r) => push_json_str(&mut out, &r.detail),
            None => out.push_str("null"),
        }
        out.push_str(",\"exit\":");
        match self.exit {
            Some(e) => out.push_str(&e.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"outcome\":");
        push_json_str(&mut out, self.outcome.as_str());
        out.push('}');
        out
    }
}

/// Arm-D totals.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ArmDSummary {
    pub fixtures: usize,
    pub agree: usize,
    pub escapes: usize,
    pub false_refusals: usize,
    pub mismatches: usize,
    pub expected_refusals: usize,
    pub expected_passes: usize,
    pub refused_exit_7: usize,
    pub refused_by_code: BTreeMap<u16, usize>,
    pub passed: usize,
    pub routed: usize,
}

impl ArmDSummary {
    /// GATE-DATA-01 arm D passes: all 9 fixtures agree with §32.9, the set expects both refusals
    /// and passes (so a guard that refuses or allows everything fails), and every refusal exits 7.
    #[must_use]
    pub fn passed(&self) -> bool {
        let refused: usize = self.refused_by_code.values().sum();
        self.fixtures == ARM_D_FIXTURE_COUNT
            && self.agree == self.fixtures
            && self.expected_refusals > 0
            && self.expected_passes > 0
            && self.refused_exit_7 == refused
    }

    /// One canonical JSONL line (`record = "summary"`).
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::from("{\"record\":\"summary\",\"gate\":\"GATE-DATA-01\",\"arm\":\"D\"");
        self.push_fields(&mut out);
        out.push('}');
        out
    }

    /// Append `,"key":value` for every count.
    pub fn push_fields(&self, out: &mut String) {
        for (k, v) in [
            ("fixtures", self.fixtures),
            ("agree", self.agree),
            ("escapes", self.escapes),
            ("false_refusals", self.false_refusals),
            ("mismatches", self.mismatches),
            ("expected_refusals", self.expected_refusals),
            ("expected_passes", self.expected_passes),
            ("refused_exit_7", self.refused_exit_7),
            ("passed_fixtures", self.passed),
            ("routed", self.routed),
        ] {
            out.push_str(&format!(",\"{k}\":{v}"));
        }
        out.push_str(",\"refused_by_code\":{");
        for (i, (c, n)) in self.refused_by_code.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!("\"{c}\":{n}"));
        }
        out.push_str("},\"passed\":");
        out.push_str(if self.passed() { "true" } else { "false" });
    }
}

/// Arm-D records and totals.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ArmDReport {
    pub records: Vec<ArmDRecord>,
    pub summary: ArmDSummary,
}

impl ArmDReport {
    /// The JSONL log: one line per fixture, then the summary.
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

/// Evaluate one fixture and compare it with its expectation.
#[must_use]
pub fn arm_d_record(f: &ArmDFixture) -> ArmDRecord {
    let observed = observe_arm_d_fixture(f);
    let exit = observed.refusal().and_then(|r| {
        r.raise(Locator::resource("lineage-fixture", f.id))
            .ok()
            .map(|raised| raised.exit().as_u8())
    });
    ArmDRecord {
        id: f.id,
        description: f.description,
        source: f.source,
        expected: f.expected,
        outcome: compare(f.expected, &observed),
        observed,
        exit,
    }
}

/// GATE-DATA-01 arm D (§32.9): the nine lineage and terms fixtures through the real code.
#[must_use]
pub fn evaluate_arm_d() -> ArmDReport {
    evaluate_arm_d_over(&arm_d_fixtures())
}

/// Arm D over the given fixtures through the real code, so that a caller can show a weakened
/// fixture is reported rather than passed.
#[must_use]
pub fn evaluate_arm_d_over(fixtures: &[ArmDFixture]) -> ArmDReport {
    let mut records = Vec::with_capacity(fixtures.len());
    let mut s = ArmDSummary::default();
    for f in fixtures {
        let rec = arm_d_record(f);
        s.fixtures += 1;
        if rec.expected.expects_refusal() {
            s.expected_refusals += 1;
        } else {
            s.expected_passes += 1;
        }
        match &rec.observed {
            ArmDObserved::Refused(r) => {
                *s.refused_by_code.entry(r.code_u16()).or_default() += 1;
                if rec.exit == Some(7) {
                    s.refused_exit_7 += 1;
                }
            }
            ArmDObserved::Passed(_) => s.passed += 1,
            ArmDObserved::Routed { .. } => s.routed += 1,
        }
        match rec.outcome {
            ArmDOutcome::Agree => s.agree += 1,
            ArmDOutcome::Escape => s.escapes += 1,
            ArmDOutcome::FalseRefusal => s.false_refusals += 1,
            ArmDOutcome::Mismatch => s.mismatches += 1,
        }
        records.push(rec);
    }
    ArmDReport {
        records,
        summary: s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(tag: &str) -> Digest32 {
        Digest32::blake3(tag.as_bytes())
    }

    #[test]
    fn every_derivative_role_with_an_odbl_input_is_a_derivative_database() {
        for role in [
            InputRole::Selection,
            InputRole::Deduplication,
            InputRole::EntityMatch,
            InputRole::CoordinateCorrection,
            InputRole::ValueSource,
            InputRole::Routing,
        ] {
            let inputs = [
                LineageInput::new(d("nsd"), InputRole::ValueSource, InputLicence::NonOdbl),
                LineageInput::new(d("osm"), role, InputLicence::Odbl),
            ];
            assert_eq!(
                classify_lineage(&inputs),
                OdblClass::DerivativeDatabase,
                "{}",
                role.as_str()
            );
            let uncertain = [LineageInput::new(d("x"), role, InputLicence::Uncertain)];
            assert_eq!(classify_lineage(&uncertain), OdblClass::RulingPending);
            let clean = [LineageInput::new(d("y"), role, InputLicence::NonOdbl)];
            assert_eq!(classify_lineage(&clean), OdblClass::NotDerived);
        }
    }

    #[test]
    fn key_only_joins_depend_on_where_the_keys_were_minted() {
        let odbl = d("odbl-layer");
        let collective = [LineageInput::key_only_join(
            odbl,
            InputLicence::Odbl,
            InputLicence::NonOdbl,
        )];
        assert_eq!(classify_lineage(&collective), OdblClass::CollectiveComponent);
        let osm_keys = [LineageInput::key_only_join(
            odbl,
            InputLicence::NonOdbl,
            InputLicence::Odbl,
        )];
        assert_eq!(classify_lineage(&osm_keys), OdblClass::DerivativeDatabase);
        let unknown = [LineageInput {
            keys_from: None,
            ..LineageInput::key_only_join(odbl, InputLicence::Odbl, InputLicence::NonOdbl)
        }];
        assert_eq!(classify_lineage(&unknown), OdblClass::RulingPending);
        let both_clean = [LineageInput::key_only_join(
            d("core"),
            InputLicence::NonOdbl,
            InputLicence::NonOdbl,
        )];
        assert_eq!(classify_lineage(&both_clean), OdblClass::NotDerived);
        assert_eq!(classify_lineage(&[]), OdblClass::NotDerived);
    }

    #[test]
    fn rendering_is_a_produced_work_and_derivative_roles_dominate() {
        let db = d("db");
        let render = [LineageInput::new(db, InputRole::Rendering, InputLicence::Odbl)];
        assert_eq!(
            classify_lineage(&render),
            OdblClass::ProducedWork { from: db }
        );
        let mixed = [
            LineageInput::new(db, InputRole::Rendering, InputLicence::Odbl),
            LineageInput::new(d("osm"), InputRole::Routing, InputLicence::Odbl),
        ];
        assert_eq!(classify_lineage(&mixed), OdblClass::DerivativeDatabase);
        let core = public_core_label("t");
        assert_eq!(
            InputLicence::of(&core, OdblClass::NotDerived),
            InputLicence::NonOdbl
        );
        assert_eq!(
            InputLicence::of(&odbl_label("t"), OdblClass::NotDerived),
            InputLicence::Odbl
        );
        assert_eq!(
            InputLicence::of(&core, OdblClass::RulingPending),
            InputLicence::Uncertain
        );
        assert_eq!(
            InputLicence::of(&core, OdblClass::DerivativeDatabase),
            InputLicence::Odbl
        );
    }

    fn assert_266(r: Result<OdblClass, FirewallRefusal>) -> FirewallRefusal {
        let r = r.expect_err("must refuse 266");
        assert_eq!(r.code_u16(), 266);
        assert_eq!(r.guard, G_LINEAGE);
        let raised = r
            .raise(Locator::resource("lineage", "unit"))
            .expect("266 is active");
        assert_eq!(raised.exit().as_u8(), 7);
        r
    }

    #[test]
    fn guard_266_missing_mismatched_untagged_and_core_placed_derivatives() {
        let inputs = [
            LineageInput::new(d("nsd"), InputRole::ValueSource, InputLicence::NonOdbl),
            LineageInput::new(d("osm"), InputRole::Selection, InputLicence::Odbl),
        ];
        let core = public_core_label("c");
        let odbl = odbl_label("o");
        let core_lane = StoragePlacement::Lane(LicenceLane::CoreT0T1);
        let odbl_lane = StoragePlacement::Lane(LicenceLane::OdblT1Sa);
        // Missing node.
        assert_266(guard_266_lineage(&LineageArtifact {
            node: None,
            inputs: &inputs,
            label: &odbl,
            placement: odbl_lane,
        }));
        // Node naming another input.
        let mut other = node_of(&inputs, "t", OdblClass::DerivativeDatabase);
        other.inputs[1].0 = d("other");
        assert_266(guard_266_lineage(&LineageArtifact {
            node: Some(&other),
            inputs: &inputs,
            label: &odbl,
            placement: odbl_lane,
        }));
        // Tagged node, but the label carries no ODbL obligation.
        let tagged = node_of(&inputs, "t", OdblClass::DerivativeDatabase);
        assert_266(guard_266_lineage(&LineageArtifact {
            node: Some(&tagged),
            inputs: &inputs,
            label: &core,
            placement: odbl_lane,
        }));
        // Tagged and labelled, but placed in core.
        let r = assert_266(guard_266_lineage(&LineageArtifact {
            node: Some(&tagged),
            inputs: &inputs,
            label: &odbl,
            placement: core_lane,
        }));
        assert!(r.detail.contains("L-CORE"), "{}", r.detail);
        // Tagged, labelled and placed in L-ODBL: passes as a Derivative Database.
        assert_eq!(
            guard_266_lineage(&LineageArtifact {
                node: Some(&tagged),
                inputs: &inputs,
                label: &odbl,
                placement: odbl_lane,
            }),
            Ok(OdblClass::DerivativeDatabase)
        );
        // RulingPending is treated as derivative: untagged label or core placement refuse.
        let pending_inputs = [LineageInput::new(
            d("x"),
            InputRole::EntityMatch,
            InputLicence::Uncertain,
        )];
        let pending = node_of(&pending_inputs, "t", OdblClass::RulingPending);
        assert_266(guard_266_lineage(&LineageArtifact {
            node: Some(&pending),
            inputs: &pending_inputs,
            label: &odbl,
            placement: core_lane,
        }));
        assert_eq!(
            guard_266_lineage(&LineageArtifact {
                node: Some(&pending),
                inputs: &pending_inputs,
                label: &odbl,
                placement: odbl_lane,
            }),
            Ok(OdblClass::RulingPending)
        );
    }

    #[test]
    fn guard_267_needs_a_complete_bundle_for_the_same_database() {
        let db = arm_d_derivative_database().digest();
        let label = odbl_label("map");
        let class = OdblClass::ProducedWork { from: db };
        let full = OdblReleaseBundle {
            database: db,
            licence: ShareAlikeLicence::Odbl10,
            attributions: [fx("attribution:osm")].into_iter().collect(),
            produced_work_notice: Some(d("notice")),
        };
        let check = |bundle: Option<&OdblReleaseBundle>, class| {
            guard_267_public_use(&PublicUse {
                artifact: d("map-node"),
                class,
                label: &label,
                bundle,
            })
            .map(|r| r.code_u16())
        };
        assert_eq!(check(None, class), Some(267));
        assert_eq!(check(Some(&full), class), None);
        let other_db = OdblReleaseBundle {
            database: d("other"),
            ..full.clone()
        };
        assert_eq!(check(Some(&other_db), class), Some(267));
        let no_attr = OdblReleaseBundle {
            attributions: BTreeSet::new(),
            ..full.clone()
        };
        assert_eq!(check(Some(&no_attr), class), Some(267));
        let no_notice = OdblReleaseBundle {
            produced_work_notice: None,
            ..full.clone()
        };
        assert_eq!(check(Some(&no_notice), class), Some(267));
        // A Derivative Database's own bundle offers itself; RulingPending is treated alike.
        let own = OdblReleaseBundle {
            database: d("map-node"),
            produced_work_notice: None,
            ..full.clone()
        };
        assert_eq!(check(Some(&own), OdblClass::DerivativeDatabase), None);
        assert_eq!(check(None, OdblClass::RulingPending), Some(267));
        assert_eq!(check(Some(&own), OdblClass::RulingPending), None);
        // Collective components and not-derived artifacts need no bundle.
        assert_eq!(check(None, OdblClass::CollectiveComponent), None);
        assert_eq!(check(None, OdblClass::NotDerived), None);
    }

    #[test]
    fn overture_routing_by_theme_and_admitted_release() {
        let rows = arm_d_overture_terms();
        for t in OvertureTheme::ALL {
            let route = route_overture(&rows, t.as_str(), ARM_D_OVERTURE_RELEASE, Shape::Geometry)
                .expect("admitted");
            let want = match t.licence() {
                OvertureLicence::AttributionOnly => LicenceLane::CoreT0T1,
                OvertureLicence::Odbl => LicenceLane::OdblT1Sa,
            };
            assert_eq!(route.placement, StoragePlacement::Lane(want), "{}", t.as_str());
            assert!(has_attribution(&route.label));
        }
        for (theme, release) in [
            ("bathymetry", ARM_D_OVERTURE_RELEASE),
            ("addresses", ARM_D_UNADMITTED_RELEASE),
            ("Addresses", ARM_D_OVERTURE_RELEASE),
        ] {
            let r = route_overture(&rows, theme, release, Shape::Geometry).expect_err("held");
            assert_eq!(r.code_u16(), 260, "{theme} x {release}");
            assert_eq!(r.guard, G_TERMS_DRIFT);
        }
        assert!(route_overture(&[], "addresses", ARM_D_OVERTURE_RELEASE, Shape::Geometry).is_err());
    }

    #[test]
    fn gate_data_01_arm_d_nine_fixtures_agree() {
        let report = evaluate_arm_d();
        let bad: Vec<String> = report
            .records
            .iter()
            .filter(|r| r.outcome != ArmDOutcome::Agree)
            .map(ArmDRecord::to_json_line)
            .collect();
        assert!(bad.is_empty(), "arm D disagreements:\n{}", bad.join("\n"));
        let s = &report.summary;
        assert_eq!(s.fixtures, ARM_D_FIXTURE_COUNT);
        assert_eq!(s.refused_by_code.get(&266), Some(&3));
        assert_eq!(s.refused_by_code.get(&267), Some(&1));
        assert_eq!(s.refused_by_code.get(&260), Some(&1));
        assert_eq!(s.passed, 2);
        assert_eq!(s.routed, 2);
        assert_eq!(s.refused_exit_7, 5);
        assert!(s.passed());
        assert_eq!(report.to_jsonl().lines().count(), ARM_D_FIXTURE_COUNT + 1);
    }

    #[test]
    fn arm_d_fixtures_flip_when_their_defect_is_repaired() {
        // Each refusing lineage fixture passes once tagged (node + label) and stored in L-ODBL, so
        // the refusals come from the defect, not from the guard refusing everything.
        for f in arm_d_fixtures() {
            if let ArmDCase::Lineage { inputs, .. } = &f.case
                && f.expected == ArmDExpected::Refuse(266)
            {
                let tagged = node_of(inputs, "repaired", OdblClass::DerivativeDatabase);
                let label = odbl_label("repaired");
                assert_eq!(
                    guard_266_lineage(&LineageArtifact {
                        node: Some(&tagged),
                        inputs,
                        label: &label,
                        placement: storage_lane(&label, Shape::RecordLevel).expect("lane"),
                    }),
                    Ok(OdblClass::DerivativeDatabase),
                    "{}",
                    f.id
                );
            }
        }
        let report = evaluate_arm_d();
        assert!(report.summary.expected_refusals > 0 && report.summary.expected_passes > 0);
    }
}
