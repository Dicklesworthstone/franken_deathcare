//! Evidence-backed, append-only national atlas skeleton (BD-043, plan §13).
//!
//! The ingest closure writes S0 reference-only crossings. Main authenticates the
//! crossing and resolves each reference to an already constructed `Claim`; a CSV
//! field can never manufacture a knowledge state. Catalog rows are supplied by
//! the caller's trusted source catalog, independently of the imported crossing.
//! This pure kernel performs no I/O and never links the ingest closure.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdcare_claim::guards::{RenderSink, guard_consumer_sink_forbidden};
use fdcare_claim::{
    Bound, Claim, CodeClass, EvidenceClass, IntervalKind, KnowledgeState, MeasurandFamily,
    Producer, RefClassRegistry, Representation, SensitivityTier, SupportUnit, UuTerm,
};
use fdcare_core::ids::{
    ClaimId, Digest32, ScenarioId, SiteId, SourceId, VintageRef, WorldKind, WorldRef,
};
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AssetbaseError, AssetbaseOdbl, AttributeRef, CatalogSource,
    CoreSiteRecord, OdblGeom, lint_core_artifact,
};
use fdcare_core::rights::{AccessState, ExportForm, LicenceLane, LicenceObligation, TermsStatus};
use fdcare_core::time::DcInstant;
use fdcare_core::units::ExactQty;

mod gaps;

pub use gaps::{
    CountRatio, FMT_ATLAS_2_MAGIC, FMT_ATLAS_2_VERSION, GapsCensus, GapsFilter, IgnoranceCell,
    JurisdictionFilter,
};
pub use fdcare_core::rights::assetbase::SiteKindTag as SiteKind;

/// Refusals contain fixed diagnostics, never source text or private claim values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasError {
    code: u16,
    reason: &'static str,
}

impl AtlasError {
    const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self.code {
            235 | 238 | 251 | 514 => 8,
            253..=260 | 265 | 308 | 325 | 469 | 492 => 7,
            _ => 3,
        }
    }
}

impl fmt::Display for AtlasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for AtlasError {}

impl From<AssetbaseError> for AtlasError {
    fn from(value: AssetbaseError) -> Self {
        Self::new(
            value.code(),
            "assetbase crossing failed authentication or validation",
        )
    }
}

/// Existing claim stores can implement this trait without a dependency on ingest.
/// A resolver returning the wrong claim for an ID is rejected before insertion.
pub trait ClaimResolver {
    fn resolve(&self, id: ClaimId) -> Option<&Claim>;

    /// Descriptive evidence authenticated for this inventory claim only.
    /// A bare claim map supplies no model. This never authorizes a decision.
    fn inventory_registry(&self, _id: ClaimId) -> Option<&RefClassRegistry> {
        None
    }
}

impl ClaimResolver for BTreeMap<ClaimId, Claim> {
    fn resolve(&self, id: ClaimId) -> Option<&Claim> {
        self.get(&id)
    }
}

/// Default operational status is explicitly unknown, never an activity probability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OperatingStatus {
    ActiveEvidenced(ClaimId),
    InactiveEvidenced(ClaimId),
    LikelyActive(ClaimId),
    #[default]
    Unknown,
}

/// Only `Known` may expose a scalar; `Estimated` exposes intervals only.
/// Non-numeric knowledge states carry no hidden numeric payload in this view.
#[derive(Clone, Debug, PartialEq)]
pub enum AttributeValue {
    Point(f64),
    Exact(ExactQty),
    Interval {
        lo: Bound,
        hi: Bound,
        kind: IntervalKind,
    },
    Category(CodeClass),
    State(KnowledgeState),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttributeView {
    pub claim: ClaimId,
    pub state: KnowledgeState,
    pub evidence: EvidenceClass,
    pub value: AttributeValue,
    pub access: AccessState,
    pub source_id: SourceId,
    pub source_vintage: VintageRef,
    pub unit: String,
    pub basis: String,
}

/// Scenario output always retains the independently rendered factual attribute.
#[derive(Clone, Debug, PartialEq)]
pub struct ScenarioAttributeView {
    pub overlay: ScenarioId,
    pub factual: AttributeView,
    pub scenario: AttributeView,
}

/// Counts are over explicitly declared attributes, not assumed national coverage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StateCounts {
    pub known: u64,
    pub estimated: u64,
    pub unknown: u64,
    pub conflicted: u64,
    pub stale: u64,
    pub not_observable: u64,
    pub redacted: u64,
    pub indeterminate: u64,
    pub not_applicable: u64,
}

impl StateCounts {
    fn add(&mut self, state: KnowledgeState) {
        let count = match state {
            KnowledgeState::Known => &mut self.known,
            KnowledgeState::Estimated => &mut self.estimated,
            KnowledgeState::Unknown => &mut self.unknown,
            KnowledgeState::Conflicted => &mut self.conflicted,
            KnowledgeState::Stale => &mut self.stale,
            KnowledgeState::NotObservable => &mut self.not_observable,
            KnowledgeState::Redacted => &mut self.redacted,
            KnowledgeState::Indeterminate => &mut self.indeterminate,
            KnowledgeState::NotApplicable => &mut self.not_applicable,
        };
        *count += 1;
    }

    #[must_use]
    pub fn total(&self) -> u64 {
        self.known
            + self.estimated
            + self.unknown
            + self.conflicted
            + self.stale
            + self.not_observable
            + self.redacted
            + self.indeterminate
            + self.not_applicable
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GapsCell {
    /// Absent unless a current factual jurisdiction claim supplies the category.
    pub jurisdiction: Option<String>,
    pub attribute: String,
    pub vintage: VintageRef,
    pub counts: StateCounts,
    /// Access-state counts cover every non-known declared attribute.
    pub by_access: BTreeMap<AccessState, u64>,
    pub decision_linked: u64,
}

struct AtlasSnapshot {
    core: AssetbaseCore,
    catalog: AssetbaseCatalog,
    by_site: BTreeMap<SiteId, usize>,
    claims: BTreeMap<ClaimId, Claim>,
    odbl: BTreeMap<Digest32, AssetbaseOdbl>,
}

/// Appending a new vintage preserves all earlier observations and joins.
/// Every import validates completely before modifying any atlas state.
pub struct Atlas {
    world: WorldRef,
    snapshots: BTreeMap<VintageRef, AtlasSnapshot>,
    overlays: BTreeMap<(ScenarioId, VintageRef, SiteId, String), Claim>,
}

impl Atlas {
    pub fn new(world: WorldRef) -> Result<Self, AtlasError> {
        if world.kind() == WorldKind::Real {
            return Err(AtlasError::new(325, "Real deployment remains closed"));
        }
        Ok(Self {
            world,
            snapshots: BTreeMap::new(),
            overlays: BTreeMap::new(),
        })
    }

    /// Authenticate manifest, CSV and independently supplied catalog before resolving claims.
    /// The snapshot identity is distinct from each referenced source's vintage.
    pub fn import_core(
        &mut self,
        vintage: VintageRef,
        manifest: &[u8],
        expected_manifest: Digest32,
        csv: &[u8],
        catalog: &AssetbaseCatalog,
        resolver: &impl ClaimResolver,
    ) -> Result<VintageRef, AtlasError> {
        let core = AssetbaseCore::open(manifest, expected_manifest, csv, catalog)?;
        self.import_opened(vintage, core, catalog, resolver)
    }

    /// The same import for a core its caller has opened, which is how a vintage in parts arrives.
    /// An [`AssetbaseCore`] exists only verified, so what remains is that this is its catalog.
    pub fn import_opened(
        &mut self,
        vintage: VintageRef,
        core: AssetbaseCore,
        catalog: &AssetbaseCatalog,
        resolver: &impl ClaimResolver,
    ) -> Result<VintageRef, AtlasError> {
        if core.catalog_digest() != catalog.digest() {
            return Err(AtlasError::new(
                235,
                "the core was sealed over another source catalog",
            ));
        }
        let mut claims = BTreeMap::new();
        let mut by_site = BTreeMap::new();
        for (index, site) in core.sites().iter().enumerate() {
            if by_site.insert(site.id, index).is_some() {
                return Err(AtlasError::new(
                    701,
                    "duplicate site cannot silently merge observations",
                ));
            }
            let source = catalog.source(&site.source)?;
            for id in std::iter::once(site.loc).chain(site.operator) {
                self.check_claim(site, id, source, resolver, &mut claims)?;
            }
            for (attribute, reference) in &site.attrs {
                let source = catalog.source(&reference.source)?;
                self.check_claim(site, reference.claim, source, resolver, &mut claims)?;
                if claims[&reference.claim].measurand().as_str() != attribute {
                    return Err(AtlasError::new(
                        102,
                        "attribute name differs from claim measurand",
                    ));
                }
                if attribute == "operating-status"
                    && matches!(
                        claims[&reference.claim].state(),
                        KnowledgeState::Known | KnowledgeState::Estimated
                    )
                    && !matches!(claims[&reference.claim].repr(), Representation::Category(code)
                        if code.scheme == "operating-status" && matches!(code.code.as_str(), "active" | "inactive"))
                {
                    return Err(AtlasError::new(
                        262,
                        "operating status requires categorical evidence, never a numeric activity probability",
                    ));
                }
                if attribute == "jurisdiction"
                    && claims[&reference.claim].state() == KnowledgeState::Known
                    && !matches!(claims[&reference.claim].repr(), Representation::Category(code)
                        if code.scheme == "jurisdiction" && valid_jurisdiction(&code.code))
                {
                    return Err(AtlasError::new(
                        262,
                        "known jurisdiction requires an evidenced jurisdiction category",
                    ));
                }
            }
            check_space(site, &claims, resolver)?;
        }
        if let Some(existing) = self.snapshots.get(&vintage) {
            if existing.core.digest() != core.digest() {
                return Err(AtlasError::new(
                    701,
                    "an existing atlas vintage cannot be overwritten",
                ));
            }
            return Ok(vintage);
        }
        self.snapshots.insert(
            vintage.clone(),
            AtlasSnapshot {
                core,
                catalog: catalog.clone(),
                by_site,
                claims,
                odbl: BTreeMap::new(),
            },
        );
        Ok(vintage)
    }

    fn check_claim(
        &self,
        site: &CoreSiteRecord,
        id: ClaimId,
        source: &CatalogSource,
        resolver: &impl ClaimResolver,
        claims: &mut BTreeMap<ClaimId, Claim>,
    ) -> Result<(), AtlasError> {
        check_public_source(source, true)?;
        let claim = resolver
            .resolve(id)
            .ok_or_else(|| AtlasError::new(235, "an atlas claim reference is unavailable"))?;
        if claim.id() != id {
            return Err(AtlasError::new(
                238,
                "claim resolver returned a different content identity",
            ));
        }
        if claim.world() != &self.world {
            return Err(AtlasError::new(308, "atlas claim belongs to another world"));
        }
        if claim.family() != &MeasurandFamily::World {
            return Err(AtlasError::new(
                262,
                "only factual World claims may enter the observed atlas",
            ));
        }
        // Knowledge state alone is not an observation certificate: the generic
        // claim algebra also permits assumptions and assertions with enclosure
        // representations. They must never become observed site attributes.
        if (claim.state() == KnowledgeState::Known
            && !matches!(
                claim.evidence(),
                EvidenceClass::Measured | EvidenceClass::Derived
            ))
            || (claim.state() == KnowledgeState::Estimated
                && (matches!(
                    claim.evidence(),
                    EvidenceClass::Assumed | EvidenceClass::Assertion { .. }
                ) || !matches!(claim.repr(), Representation::Interval { .. })))
        {
            return Err(AtlasError::new(
                262,
                "imputed or unsupported values cannot become factual observations",
            ));
        }
        if claim.support().unit != SupportUnit::Site(site.id)
            || claim.time().vintage.as_ref() != Some(&source.vintage)
        {
            return Err(AtlasError::new(
                102,
                "claim support or vintage differs from its site and source catalog",
            ));
        }
        let label = claim.confidentiality();
        if label.derived_lane(false) != Some(LicenceLane::CoreT0T1)
            || label.sensitivity != SensitivityTier::Public
            || !label.tenants.is_empty()
            || !label.walls.is_empty()
        {
            return Err(AtlasError::new(
                253,
                "non-public or ODbL claim cannot enter the core atlas",
            ));
        }
        // Dominance alone does not compare lineage or confirmed terms identity.
        // M0 accepts the pinned source's exact rights, not a newly asserted label.
        if label.rights != source.rights {
            return Err(AtlasError::new(
                265,
                "claim rights do not match the pinned source",
            ));
        }
        if let Producer::Public {
            source: producer_source,
            vintage,
        } = claim.producer()
            && (producer_source != &source.source || vintage != &source.vintage)
        {
            return Err(AtlasError::new(
                265,
                "claim producer differs from its source catalog row",
            ));
        }
        for text in [
            claim.provenance().transform.as_str(),
            claim.qty().quantity.as_str(),
            claim.qty().unit.as_str(),
            claim.qty().basis.as_str(),
        ] {
            lint_claim_text(text)?;
        }
        if let Representation::Category(code) = claim.repr() {
            lint_claim_text(&code.scheme)?;
            lint_claim_text(&code.code)?;
        }
        claims.entry(id).or_insert_with(|| claim.clone());
        Ok(())
    }

    #[must_use]
    pub fn vintages(&self) -> Vec<&VintageRef> {
        self.snapshots.keys().collect()
    }

    pub fn core_digest(&self, vintage: &VintageRef) -> Result<Digest32, AtlasError> {
        Ok(self.snapshot(vintage)?.core.digest())
    }

    pub fn sites(&self, vintage: &VintageRef) -> Result<&[CoreSiteRecord], AtlasError> {
        Ok(self.snapshot(vintage)?.core.sites())
    }

    /// Inspect an authenticated claim referenced by this exact site's snapshot.
    ///
    /// This preserves support, timing and provenance without resolving a newer
    /// claim or widening access to other sites. Renderers and consumer-sink
    /// guards still decide which values may leave the kernel.
    pub fn site_claim(
        &self,
        vintage: &VintageRef,
        site: SiteId,
        id: ClaimId,
    ) -> Result<&Claim, AtlasError> {
        let snapshot = self.snapshot(vintage)?;
        let record = Self::site(snapshot, site)?;
        if id != record.loc
            && record.operator != Some(id)
            && !record.attrs.values().any(|reference| reference.claim == id)
        {
            return Err(AtlasError::new(
                248,
                "claim is not referenced by this site in the selected atlas vintage",
            ));
        }
        snapshot
            .claims
            .get(&id)
            .ok_or_else(|| AtlasError::new(235, "a referenced atlas claim is unavailable"))
    }

    fn snapshot(&self, vintage: &VintageRef) -> Result<&AtlasSnapshot, AtlasError> {
        self.snapshots
            .get(vintage)
            .ok_or_else(|| AtlasError::new(235, "atlas vintage is unavailable"))
    }

    fn site(snapshot: &AtlasSnapshot, site: SiteId) -> Result<&CoreSiteRecord, AtlasError> {
        let index = snapshot
            .by_site
            .get(&site)
            .ok_or_else(|| AtlasError::new(248, "site is not in the selected atlas vintage"))?;
        Ok(&snapshot.core.sites()[*index])
    }

    fn attribute<'a>(
        &self,
        snapshot: &'a AtlasSnapshot,
        site: SiteId,
        attribute: &str,
    ) -> Result<(&'a AttributeRef, &'a Claim), AtlasError> {
        let record = Self::site(snapshot, site)?;
        let reference = record.attrs.get(attribute).ok_or_else(|| {
            AtlasError::new(700, "attribute has no declared evidence; request evidence")
        })?;
        Ok((reference, &snapshot.claims[&reference.claim]))
    }

    pub fn render_attribute(
        &self,
        vintage: &VintageRef,
        site: SiteId,
        attribute: &str,
        as_of: DcInstant,
        sink: RenderSink,
    ) -> Result<AttributeView, AtlasError> {
        guard_consumer_sink_forbidden(sink).map_err(|_| {
            AtlasError::new(469, "atlas claims cannot render to a consumer channel")
        })?;
        let snapshot = self.snapshot(vintage)?;
        let (reference, claim) = self.attribute(snapshot, site, attribute)?;
        Ok(render(
            claim,
            snapshot.catalog.source(&reference.source)?,
            as_of,
        ))
    }

    /// A scalar query has no interval midpoint, model mean or unknown-to-zero fallback.
    pub fn known_number(
        &self,
        vintage: &VintageRef,
        site: SiteId,
        attribute: &str,
        as_of: DcInstant,
        sink: RenderSink,
    ) -> Result<f64, AtlasError> {
        let view = self.render_attribute(vintage, site, attribute, as_of, sink)?;
        match (view.state, view.value) {
            (KnowledgeState::Known, AttributeValue::Point(value)) => Ok(value),
            _ => Err(AtlasError::new(
                700,
                "attribute is not a known scalar; request evidence",
            )),
        }
    }

    pub fn operating_status(
        &self,
        vintage: &VintageRef,
        site: SiteId,
        as_of: DcInstant,
    ) -> Result<OperatingStatus, AtlasError> {
        let snapshot = self.snapshot(vintage)?;
        let record = Self::site(snapshot, site)?;
        let Some(reference) = record.attrs.get("operating-status") else {
            return Ok(OperatingStatus::Unknown);
        };
        let claim = &snapshot.claims[&reference.claim];
        if effective_state(claim, as_of) != KnowledgeState::Known {
            return Ok(OperatingStatus::Unknown);
        }
        match claim.repr() {
            Representation::Category(code) if code.scheme == "operating-status" => {
                match code.code.as_str() {
                    "active" => Ok(OperatingStatus::ActiveEvidenced(claim.id())),
                    "inactive" => Ok(OperatingStatus::InactiveEvidenced(claim.id())),
                    _ => Ok(OperatingStatus::Unknown),
                }
            }
            _ => Ok(OperatingStatus::Unknown),
        }
    }

    /// Validate ODbL separately, retaining its own digest and licence label.
    /// The join cannot mutate a core site or supply a factual core coordinate.
    pub fn import_odbl(
        &mut self,
        vintage: &VintageRef,
        manifest: &[u8],
        expected_manifest: Digest32,
        jsonl: &[u8],
        catalog: &AssetbaseCatalog,
    ) -> Result<Digest32, AtlasError> {
        let snapshot = self
            .snapshots
            .get_mut(vintage)
            .ok_or_else(|| AtlasError::new(235, "core vintage is unavailable for ODbL join"))?;
        let odbl =
            AssetbaseOdbl::open(manifest, expected_manifest, jsonl, catalog, &snapshot.core)?;
        for (_, geometry) in odbl.by_site() {
            check_public_source(catalog.source(&geometry.source)?, false)?;
        }
        let digest = odbl.digest();
        snapshot.odbl.entry(digest).or_insert(odbl);
        Ok(digest)
    }

    /// Geometry remains explicitly ODbL even after joining by an opaque site ID.
    pub fn odbl_geometry(
        &self,
        vintage: &VintageRef,
        odbl_digest: Digest32,
        site: SiteId,
    ) -> Result<Option<(&OdblGeom, LicenceLane)>, AtlasError> {
        let snapshot = self.snapshot(vintage)?;
        Self::site(snapshot, site)?;
        let odbl = snapshot
            .odbl
            .get(&odbl_digest)
            .ok_or_else(|| AtlasError::new(235, "ODbL artifact is unavailable"))?;
        Ok(odbl
            .by_site()
            .iter()
            .find(|(id, _)| *id == site)
            .map(|(_, geometry)| (geometry, LicenceLane::OdblT1Sa)))
    }

    /// Append a labelled scenario for exactly one factual attribute. No replacement.
    pub fn add_scenario(
        &mut self,
        overlay: ScenarioId,
        vintage: VintageRef,
        site: SiteId,
        attribute: String,
        claim: Claim,
    ) -> Result<(), AtlasError> {
        let snapshot = self.snapshot(&vintage)?;
        let (_, factual) = self.attribute(snapshot, site, &attribute)?;
        if !matches!(claim.family(), MeasurandFamily::Scenario { overlay: id, of: Some(of) }
            if id == &overlay && *of == factual.id())
            || claim.measurand() != factual.measurand()
            || claim.qty() != factual.qty()
            || claim.subject() != factual.subject()
            || claim.support() != factual.support()
            || claim.time().vintage != factual.time().vintage
        {
            return Err(AtlasError::new(
                207,
                "scenario does not name the matching factual attribute",
            ));
        }
        if claim.world() != &self.world {
            return Err(AtlasError::new(308, "scenario belongs to another world"));
        }
        if claim.confidentiality() != factual.confidentiality() {
            return Err(AtlasError::new(
                265,
                "scenario changes source rights or confidentiality",
            ));
        }
        let key = (overlay, vintage, site, attribute);
        if let Some(existing) = self.overlays.get(&key) {
            if existing.id() != claim.id() {
                return Err(AtlasError::new(
                    701,
                    "scenario revisions require a new overlay identity",
                ));
            }
            return Ok(());
        }
        self.overlays.insert(key, claim);
        Ok(())
    }

    pub fn render_scenario(
        &self,
        overlay: &ScenarioId,
        vintage: &VintageRef,
        site: SiteId,
        attribute: &str,
        as_of: DcInstant,
        sink: RenderSink,
    ) -> Result<ScenarioAttributeView, AtlasError> {
        let factual = self.render_attribute(vintage, site, attribute, as_of, sink)?;
        let snapshot = self.snapshot(vintage)?;
        let (reference, _) = self.attribute(snapshot, site, attribute)?;
        let claim = self
            .overlays
            .get(&(overlay.clone(), vintage.clone(), site, attribute.to_owned()))
            .ok_or_else(|| AtlasError::new(248, "scenario attribute is unavailable"))?;
        Ok(ScenarioAttributeView {
            overlay: overlay.clone(),
            factual,
            scenario: render(claim, snapshot.catalog.source(&reference.source)?, as_of),
        })
    }

    /// Rebuild the gaps census from actual claims at an explicit observation time.
    /// Decision links count only non-known cells and cannot change their states.
    pub fn gaps(
        &self,
        vintage: &VintageRef,
        as_of: DcInstant,
        decision_reads: &BTreeSet<(SiteId, String)>,
    ) -> Result<Vec<GapsCell>, AtlasError> {
        let snapshot = self.snapshot(vintage)?;
        // A misspelled or dangling decision read must not silently disappear from
        // the denominator. Known cells are valid links, but are not gaps.
        for (site, attribute) in decision_reads {
            if !Self::site(snapshot, *site)?.attrs.contains_key(attribute) {
                return Err(AtlasError::new(
                    248,
                    "decision read names an undeclared atlas attribute",
                ));
            }
        }
        let mut cells: BTreeMap<(Option<String>, String), GapsCell> = BTreeMap::new();
        for site in snapshot.core.sites() {
            let jurisdiction = site.attrs.get("jurisdiction").and_then(|reference| {
                let claim = &snapshot.claims[&reference.claim];
                match (effective_state(claim, as_of), claim.repr()) {
                    (KnowledgeState::Known, Representation::Category(code))
                        if code.scheme == "jurisdiction" =>
                    {
                        Some(code.code.clone())
                    }
                    _ => None,
                }
            });
            for (attribute, reference) in &site.attrs {
                let state = effective_state(&snapshot.claims[&reference.claim], as_of);
                let cell = cells
                    .entry((jurisdiction.clone(), attribute.clone()))
                    .or_insert_with(|| GapsCell {
                        jurisdiction: jurisdiction.clone(),
                        attribute: attribute.clone(),
                        vintage: vintage.clone(),
                        counts: StateCounts::default(),
                        by_access: BTreeMap::new(),
                        decision_linked: 0,
                    });
                cell.counts.add(state);
                if state != KnowledgeState::Known {
                    let source = snapshot.catalog.source(&reference.source)?;
                    *cell.by_access.entry(source.access.clone()).or_default() += 1;
                    if decision_reads.contains(&(site.id, attribute.clone())) {
                        cell.decision_linked += 1;
                    }
                }
            }
        }
        Ok(cells.into_values().collect())
    }
}

/// Space that only the operator's own records show.
const OPERATOR_SPACE: [&str; 2] = ["columbarium-capacity", "mausoleum-capacity"];

/// INV-ATLAS-7. No public source says how much space a cemetery has left. A number for it stands
/// only at a site that evidence classes into an archetype, and then as an interval that names the
/// reference class it is taken from.
fn check_space(
    site: &CoreSiteRecord,
    claims: &BTreeMap<ClaimId, Claim>,
    resolver: &impl ClaimResolver,
) -> Result<(), AtlasError> {
    let held = |name: &str| {
        site.attrs
            .get(name)
            .map(|reference| &claims[&reference.claim])
    };
    if OPERATOR_SPACE
        .iter()
        .filter_map(|name| held(name))
        .any(|claim| claim.state() != KnowledgeState::NotObservable)
    {
        return Err(AtlasError::new(
            262,
            "mausoleum and columbarium space is not observable from public sources",
        ));
    }
    let Some(inventory) = held("inventory") else {
        return Ok(());
    };
    match inventory.state() {
        KnowledgeState::Known => Err(AtlasError::new(
            262,
            "no public source observes remaining inventory",
        )),
        KnowledgeState::Estimated => {
            if inventory.world().kind() == WorldKind::Sim
                && matches!(inventory.repr(), Representation::Interval { .. })
                && let Some(archetype) = held("archetype")
                && archetype.state() == KnowledgeState::Known
                && let Representation::Category(code) = archetype.repr()
                && code.scheme == "archetype"
                && let Some(UuTerm::ReferenceClass {
                    refclass,
                    epsilon_bps,
                }) = inventory.uu()
                && (1..=10_000).contains(epsilon_bps)
                && let Some(registry) = resolver.inventory_registry(inventory.id())
                && let Some(row) = registry.get(refclass)
                && row.domain == "cemetery-inventory"
                && row.population == code.code
                && row.epsilon_bps == *epsilon_bps
            {
                return Ok(());
            }
            Err(AtlasError::new(
                706,
                "an inventory interval needs an evidenced archetype and its matching reference class",
            ))
        }
        _ => Ok(()),
    }
}

fn check_public_source(source: &CatalogSource, core: bool) -> Result<(), AtlasError> {
    if source.manifest == Digest32::from_bytes([0; 32])
        || source.rights.lineage == Digest32::from_bytes([0; 32])
    {
        return Err(AtlasError::new(
            235,
            "atlas source has an empty provenance pin",
        ));
    }
    if !matches!(source.rights.terms, TermsStatus::Confirmed(digest)
        if digest != Digest32::from_bytes([0; 32]))
    {
        return Err(AtlasError::new(260, "atlas source terms are not confirmed"));
    }
    if source.rights.purposes.is_empty()
        || source.rights.export.is_empty()
        || (core && !source.rights.export.contains(&ExportForm::Raw))
        || matches!(
            source.access,
            AccessState::Licensed | AccessState::RestrictedPartner | AccessState::Forbidden { .. }
        )
        || source.rights.obligations.iter().any(|obligation| {
            matches!(
                obligation,
                LicenceObligation::AgreementTerms { .. }
                    | LicenceObligation::Suppression { .. }
                    | LicenceObligation::NoRedistribution
            )
        })
    {
        return Err(AtlasError::new(
            265,
            "atlas snapshot requires admitted public-source rights",
        ));
    }
    Ok(())
}

fn lint_claim_text(text: &str) -> Result<(), AtlasError> {
    lint_core_artifact(text.as_bytes())?;
    if text
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("osm"))
    {
        return Err(AtlasError::new(
            253,
            "ODbL-derived claim cannot enter the core atlas",
        ));
    }
    Ok(())
}

fn valid_jurisdiction(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 64
        && code
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
}

fn effective_state(claim: &Claim, as_of: DcInstant) -> KnowledgeState {
    // Never downgrade Redacted/Unknown/etc. to a state that could expose numbers.
    if matches!(
        claim.state(),
        KnowledgeState::Known | KnowledgeState::Estimated
    ) && !claim.validity().contains(as_of)
    {
        KnowledgeState::Stale
    } else {
        claim.state()
    }
}

fn render(claim: &Claim, source: &CatalogSource, as_of: DcInstant) -> AttributeView {
    let state = effective_state(claim, as_of);
    let value = match (state, claim.repr()) {
        (
            KnowledgeState::Known,
            Representation::Interval {
                lo: Bound::Finite(lo),
                hi: Bound::Finite(hi),
                ..
            },
        ) if lo == hi => AttributeValue::Point(*lo),
        (
            KnowledgeState::Known | KnowledgeState::Estimated,
            Representation::Interval { lo, hi, kind },
        ) => AttributeValue::Interval {
            lo: *lo,
            hi: *hi,
            kind: kind.clone(),
        },
        (KnowledgeState::Known, Representation::Projected { value, .. }) => {
            AttributeValue::Exact(value.clone())
        }
        (KnowledgeState::Known, Representation::Category(code)) => {
            AttributeValue::Category(code.clone())
        }
        _ => AttributeValue::State(state),
    };
    AttributeView {
        claim: claim.id(),
        state,
        evidence: claim.evidence(),
        value,
        access: source.access.clone(),
        source_id: source.source.clone(),
        source_vintage: source.vintage.clone(),
        unit: claim.qty().unit.clone(),
        basis: claim.qty().basis.clone(),
    }
}
