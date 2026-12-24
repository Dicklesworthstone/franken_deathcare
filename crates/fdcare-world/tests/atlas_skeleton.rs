//! Real claim/algebra and crossing integration tests. All inputs are labelled synthetic.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_claim::guards::RenderSink;
use fdcare_claim::lift::epistemic::KuKind;
use fdcare_claim::{
    AbsenceClass, Additivity, AoaStatus, Bound, Claim, ClaimConfidentiality, CodeClass,
    EpistemicStatus, ExtBy, IntervalKind, KnowledgeState, LeafClaimInput, LeafEvidenceSource,
    MeasurandFamily, Producer, ProvenanceNode, QtySpec, RefClassId, RefClassRegistry,
    Representation, SensitivityTier, Support, SupportUnit, TemporalSupport, UuTerm, Validity,
};
use fdcare_core::ids::{
    ClaimId, Digest32, MeasurandId, ScenarioId, SiteId, SourceId, SubjectId, VintageRef,
    WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AssetbaseOdbl, AttributeRef, CatalogSource, CoreSiteRecord,
    OdblGeom, OsmFeatureKind, SiteKindTag as SiteKind,
};
use fdcare_core::rights::{
    AccessState, ExportForm, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass,
    SourceRights,
};
use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_world::atlas::{Atlas, AttributeValue, ClaimResolver, OperatingStatus};

fn instant(seconds: i64) -> DcInstant {
    DcInstant::from_secs(seconds).unwrap()
}

fn world() -> WorldRef {
    WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("atlas-synthetic-test").unwrap(),
    )
}

fn producer() -> Digest32 {
    Digest32::blake3(b"synthetic-atlas-writer")
}

fn source(vintage: &VintageRef) -> CatalogSource {
    let root = Digest32::blake3(b"synthetic-atlas-source");
    CatalogSource {
        source: SourceId::mint("synthetic-atlas-catalog").unwrap(),
        vintage: vintage.clone(),
        manifest: Digest32::blake3(b"synthetic-atlas-manifest"),
        rights: SourceRights::public_core(root, Digest32::blake3(b"synthetic-atlas-terms")),
        access: AccessState::OperatorControlled,
        lineage: LineageNode {
            inputs: vec![(root, InputRole::ValueSource)],
            transform: Digest32::blake3(b"synthetic-atlas-catalog-transform"),
            odbl: OdblClass::NotDerived,
        },
    }
}

fn claim_input(site: SiteId, vintage: &VintageRef, attribute: &str) -> LeafClaimInput {
    let at = instant(1_700_000_000);
    let mut site_bytes = Vec::new();
    site.encode_canonical(&mut site_bytes);
    LeafClaimInput {
        world: world(),
        subject: SubjectId::Manifest(Digest32::blake3(&site_bytes)),
        measurand: MeasurandId::mint(attribute).unwrap(),
        family: MeasurandFamily::World,
        qty: QtySpec::new("capacity", "count", "synthetic-register", vintage.as_str()),
        support: Support::new(SupportUnit::Site(site), TemporalSupport::Instant, None),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr: Representation::Interval {
            lo: Bound::Finite(40.0),
            hi: Bound::Finite(40.0),
            kind: IntervalKind::Enclosure,
        },
        epistemic: EpistemicStatus::KnownKnown,
        source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
        absence: None,
        uu: None,
        validity: Validity::new(
            at,
            instant(1_700_086_400),
            AoaStatus::Inside,
            "synthetic-atlas",
        ),
        provenance: ProvenanceNode::leaf("synthetic.atlas.fixture", vec![], vec![]),
        confidentiality: ClaimConfidentiality::new(
            source(vintage).rights,
            BTreeSet::new(),
            SensitivityTier::Public,
            BTreeSet::new(),
        ),
        producer: Producer::Public {
            source: source(vintage).source,
            vintage: vintage.clone(),
        },
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(at, at).unwrap(),
            collected: Some(at),
            available: at,
            recorded: RecordRef::new("CELL-ATLAS", 1, at, None).unwrap(),
            vintage: Some(vintage.clone()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    }
}

struct Fixture {
    vintage: VintageRef,
    core: AssetbaseCore,
    claims: BTreeMap<ClaimId, Claim>,
    catalog: AssetbaseCatalog,
}

impl Fixture {
    fn new(vintage: &str, count: u64) -> Self {
        let vintage = VintageRef::mint(vintage).unwrap();
        let source = source(&vintage);
        let mut claims = BTreeMap::new();
        let mut sites = Vec::new();
        for index in 0..count {
            let id = SiteId::mint(index + 1);
            let mut location = claim_input(id, &vintage, "location");
            location.repr = Representation::Category(CodeClass::new(
                "synthetic-location",
                format!("site-{index}"),
            ));
            let location = Claim::derive_leaf(location).unwrap();
            let loc = location.id();
            claims.insert(loc, location);
            let mut input = claim_input(id, &vintage, "capacity");
            match index % 3 {
                1 => {
                    input.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
                    input.source_kind = LeafEvidenceSource::DeclaredAssumption;
                    // These unsupported bounds MUST never escape the state-only rendering.
                    input.repr = Representation::Interval {
                        lo: Bound::Finite(3_000.0),
                        hi: Bound::Finite(9_000.0),
                        kind: IntervalKind::Manski,
                    };
                }
                2 => {
                    input.source_kind = LeafEvidenceSource::UncalibratedModel;
                    input.repr = Representation::Interval {
                        lo: Bound::Finite(35.0),
                        hi: Bound::Finite(45.0),
                        kind: IntervalKind::Credible { level_bps: 9_000 },
                    };
                }
                _ => {}
            }
            let capacity = Claim::derive_leaf(input).unwrap();
            let capacity_id = capacity.id();
            claims.insert(capacity_id, capacity);
            sites.push(CoreSiteRecord {
                id,
                kind: SiteKind::FuneralEstablishment,
                source_vintage: vintage.clone(),
                source: source.source.clone(),
                loc,
                operator: None,
                attrs: BTreeMap::from([(
                    "capacity".into(),
                    AttributeRef {
                        claim: capacity_id,
                        source: source.source.clone(),
                    },
                )]),
            });
        }
        let catalog = AssetbaseCatalog::new(vec![source]).unwrap();
        Self {
            vintage,
            core: AssetbaseCore::build_vintage(sites, &catalog, producer()).unwrap(),
            claims,
            catalog,
        }
    }

    fn import(&self, atlas: &mut Atlas) {
        assert_eq!(
            atlas
                .import_core(
                    self.vintage.clone(),
                    &self.core.manifest_bytes(),
                    self.core.digest(),
                    self.core.content(),
                    &self.catalog,
                    &self.claims
                )
                .unwrap(),
            self.vintage
        );
    }

    fn replace_claim(&mut self, site: SiteId, attribute: &str, claim: Claim) {
        let mut sites = self.core.sites().to_vec();
        let record = sites.iter_mut().find(|record| record.id == site).unwrap();
        record.attrs.get_mut(attribute).unwrap().claim = claim.id();
        self.claims.insert(claim.id(), claim);
        self.core = AssetbaseCore::build(sites, &self.catalog, producer()).unwrap();
    }
}

#[test]
fn ten_thousand_real_renders_never_expose_unknown_values_or_estimated_points() {
    let fixture = Fixture::new("synthetic-v1", 1_000);
    let mut atlas = Atlas::new(world()).unwrap();
    fixture.import(&mut atlas);
    let mut seed = 0x9e3779b97f4a7c15_u64;
    for _ in 0..10_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let index = seed % 1_000;
        let site = SiteId::mint(index + 1);
        let view = atlas
            .render_attribute(
                &fixture.vintage,
                site,
                "capacity",
                instant(1_700_000_000),
                RenderSink::AgentEnvelope,
            )
            .unwrap();
        assert_eq!(view.access, source(&fixture.vintage).access);
        assert_eq!(view.source_vintage, fixture.vintage);
        match index % 3 {
            0 => {
                assert_eq!(view.state, KnowledgeState::Known);
                assert_eq!(view.value, AttributeValue::Point(40.0));
                assert_eq!(
                    atlas
                        .known_number(
                            &fixture.vintage,
                            site,
                            "capacity",
                            instant(1_700_000_000),
                            RenderSink::StaffConsole
                        )
                        .unwrap(),
                    40.0
                );
            }
            1 => assert_eq!(view.value, AttributeValue::State(KnowledgeState::Unknown)),
            _ => assert!(matches!(view.value, AttributeValue::Interval { .. })),
        }
        if !index.is_multiple_of(3) {
            assert_eq!(
                atlas
                    .known_number(
                        &fixture.vintage,
                        site,
                        "capacity",
                        instant(1_700_000_000),
                        RenderSink::AgentEnvelope
                    )
                    .unwrap_err()
                    .code(),
                700
            );
        }
    }
    let reads = BTreeSet::from([
        (SiteId::mint(1), "capacity".into()),
        (SiteId::mint(2), "capacity".into()),
    ]);
    let gaps = atlas
        .gaps(&fixture.vintage, instant(1_700_000_000), &reads)
        .unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].jurisdiction, None);
    assert_eq!(gaps[0].counts.total(), 1_000);
    assert_eq!(gaps[0].counts.known, 334);
    assert_eq!(gaps[0].counts.unknown, 333);
    assert_eq!(gaps[0].counts.estimated, 333);
    assert_eq!(gaps[0].by_access[&AccessState::OperatorControlled], 666);
    assert_eq!(gaps[0].decision_linked, 1);
    assert_eq!(
        gaps,
        atlas
            .gaps(&fixture.vintage, instant(1_700_000_000), &reads)
            .unwrap()
    );
}

#[test]
fn snapshots_are_append_only_atomic_and_historical_vintages_remain_readable() {
    let fixture = Fixture::new("synthetic-v1", 3);
    let mut atlas = Atlas::new(world()).unwrap();
    fixture.import(&mut atlas);
    fixture.import(&mut atlas);
    assert_eq!(atlas.vintages().len(), 1);
    let next = Fixture::new("synthetic-v2", 5);
    next.import(&mut atlas);
    assert_eq!(atlas.sites(&fixture.vintage).unwrap().len(), 3);
    assert_eq!(atlas.sites(&next.vintage).unwrap().len(), 5);
    let rewrite = Fixture::new("synthetic-v1", 6);
    assert_eq!(
        atlas
            .import_core(
                rewrite.vintage.clone(),
                &rewrite.core.manifest_bytes(),
                rewrite.core.digest(),
                rewrite.core.content(),
                &rewrite.catalog,
                &rewrite.claims
            )
            .unwrap_err()
            .code(),
        701
    );
    assert_eq!(
        atlas.core_digest(&fixture.vintage).unwrap(),
        fixture.core.digest()
    );
    let mut bytes = fixture.core.content().to_vec();
    bytes.push(b'!');
    assert_eq!(
        atlas
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                &bytes,
                &fixture.catalog,
                &fixture.claims
            )
            .unwrap_err()
            .code(),
        235
    );
    assert_eq!(atlas.vintages().len(), 2);
}

#[test]
fn catalog_claim_identity_world_support_vintage_and_rights_are_checked() {
    let fixture = Fixture::new("synthetic-v1", 3);
    let mut atlas = Atlas::new(world()).unwrap();
    let mut sources: Vec<_> = fixture.catalog.sources().values().cloned().collect();
    sources[0].access = AccessState::BulkDownload;
    let catalog = AssetbaseCatalog::new(sources).unwrap();
    assert_eq!(
        atlas
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &catalog,
                &fixture.claims
            )
            .unwrap_err()
            .code(),
        235
    );
    let mut missing = fixture.claims.clone();
    missing.remove(&fixture.core.sites()[0].loc);
    assert_eq!(
        atlas
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &missing
            )
            .unwrap_err()
            .code(),
        235
    );
    assert!(atlas.vintages().is_empty());

    for (mutation, expected) in [
        ("world", 308),
        ("support", 102),
        ("vintage", 102),
        ("rights", 265),
        ("confidential", 253),
        ("measurand", 102),
        ("producer", 265),
        ("geometry-provenance", 253),
    ] {
        let mut fixture = Fixture::new("synthetic-v1", 1);
        let mut input = claim_input(SiteId::mint(1), &fixture.vintage, "capacity");
        match mutation {
            "world" => {
                input.world = WorldRef::new(
                    WorldKind::Sim,
                    WorldInstance::mint("different-world").unwrap(),
                )
            }
            "support" => input.support.unit = SupportUnit::Site(SiteId::mint(999)),
            "vintage" => input.time.vintage = Some(VintageRef::mint("different-vintage").unwrap()),
            "rights" => {
                input.confidentiality.rights.lineage = Digest32::blake3(b"different-lineage")
            }
            "confidential" => input.confidentiality.sensitivity = SensitivityTier::Internal,
            "measurand" => input.measurand = MeasurandId::mint("acreage").unwrap(),
            "producer" => {
                input.producer = Producer::Public {
                    source: SourceId::mint("different-source").unwrap(),
                    vintage: fixture.vintage.clone(),
                }
            }
            "geometry-provenance" => input.provenance.transform = "geometry:osm".into(),
            _ => unreachable!(),
        }
        fixture.replace_claim(
            SiteId::mint(1),
            "capacity",
            Claim::derive_leaf(input).unwrap(),
        );
        assert_eq!(
            atlas
                .import_core(
                    fixture.vintage.clone(),
                    &fixture.core.manifest_bytes(),
                    fixture.core.digest(),
                    fixture.core.content(),
                    &fixture.catalog,
                    &fixture.claims
                )
                .unwrap_err()
                .code(),
            expected,
            "{mutation}"
        );
        assert!(atlas.vintages().is_empty());
    }

    struct WrongResolver(Claim);
    impl ClaimResolver for WrongResolver {
        fn resolve(&self, _: ClaimId) -> Option<&Claim> {
            Some(&self.0)
        }
    }
    let wrong = WrongResolver(fixture.claims[&fixture.core.sites()[1].loc].clone());
    assert_eq!(
        atlas
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &wrong
            )
            .unwrap_err()
            .code(),
        238
    );
}

#[test]
fn assumptions_and_numeric_operating_status_cannot_be_laundered_as_observations() {
    for source_kind in [
        LeafEvidenceSource::DeclaredAssumption,
        LeafEvidenceSource::UncalibratedModel,
    ] {
        let mut fixture = Fixture::new("synthetic-v1", 1);
        let mut input = claim_input(SiteId::mint(1), &fixture.vintage, "capacity");
        input.source_kind = source_kind;
        let claim = Claim::derive_leaf(input).unwrap();
        assert_eq!(claim.state(), KnowledgeState::Known);
        fixture.replace_claim(SiteId::mint(1), "capacity", claim);
        let mut atlas = Atlas::new(world()).unwrap();
        assert_eq!(
            atlas
                .import_core(
                    fixture.vintage.clone(),
                    &fixture.core.manifest_bytes(),
                    fixture.core.digest(),
                    fixture.core.content(),
                    &fixture.catalog,
                    &fixture.claims
                )
                .unwrap_err()
                .code(),
            262
        );
    }
    let mut fixture = Fixture::new("synthetic-v1", 1);
    let claim = Claim::derive_leaf(claim_input(
        SiteId::mint(1),
        &fixture.vintage,
        "operating-status",
    ))
    .unwrap();
    let mut sites = fixture.core.sites().to_vec();
    let mut reference = sites[0].attrs["capacity"].clone();
    reference.claim = claim.id();
    sites[0].attrs.insert("operating-status".into(), reference);
    fixture.claims.insert(claim.id(), claim);
    fixture.core = AssetbaseCore::build(sites, &fixture.catalog, producer()).unwrap();
    assert_eq!(
        Atlas::new(world())
            .unwrap()
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &fixture.claims
            )
            .unwrap_err()
            .code(),
        262
    );
}

#[test]
fn remaining_space_is_a_number_only_for_a_site_classed_by_evidence() {
    const MODEL: &str = r#"
schema_version = 1
[[refclass]]
id = "REFCLASS-SYNTHETIC-DENSITY"
domain = "cemetery-inventory"
population = "lawn"
n = 1
period = "synthetic-v1"
inclusion_rule = "single simulated cemetery"
similarity_justification = "one lawn archetype"
status = "unverified"
epsilon_bps = 500
ref_mean_multiplier_bps = 10000
ref_std_multiplier_bps = 0
source_document = "atlas_skeleton.rs"
source_e_ids = "S-1"
"#;
    struct Evidence<'a> {
        claims: &'a BTreeMap<ClaimId, Claim>,
        inventory: Option<ClaimId>,
        model: Option<&'a RefClassRegistry>,
    }
    impl ClaimResolver for Evidence<'_> {
        fn resolve(&self, id: ClaimId) -> Option<&Claim> {
            self.claims.get(&id)
        }

        fn inventory_registry(&self, id: ClaimId) -> Option<&RefClassRegistry> {
            self.model.filter(|_| Some(id) == self.inventory)
        }
    }
    #[derive(Clone, Copy)]
    enum Value {
        Known,
        Unknown,
        NotObservable,
        Estimated,
        Classed,
        Category(&'static str),
    }
    use Value::*;
    let vintage = VintageRef::mint("synthetic-v1").unwrap();
    let site = SiteId::mint(1);
    let claim = |attribute: &str, value: Value| {
        let mut input = claim_input(site, &vintage, attribute);
        let bounds = |kind| Representation::Interval {
            lo: Bound::Finite(3_000.0),
            hi: Bound::Finite(9_000.0),
            kind,
        };
        let credible = || bounds(IntervalKind::Credible { level_bps: 9_000 });
        match value {
            Known => {}
            Unknown => {
                input.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
                input.repr = bounds(IntervalKind::Manski);
            }
            NotObservable => {
                input.absence = Some(AbsenceClass::A0NotLooked);
                input.repr = bounds(IntervalKind::Manski);
            }
            Estimated => input.repr = credible(),
            Classed => {
                input.repr = credible();
                input.uu = Some(UuTerm::ReferenceClass {
                    refclass: RefClassId::parse("REFCLASS-SYNTHETIC-DENSITY").unwrap(),
                    epsilon_bps: 500,
                });
            }
            Category(scheme) => {
                input.repr = Representation::Category(CodeClass::new(scheme, "lawn"))
            }
        }
        Claim::derive_leaf(input).unwrap()
    };
    let import_with = |attributes: &[(&str, Value)], model: Option<&RefClassRegistry>| {
        let mut fixture = Fixture::new("synthetic-v1", 1);
        let mut sites = fixture.core.sites().to_vec();
        for (attribute, value) in attributes {
            let claim = claim(attribute, *value);
            let mut reference = sites[0].attrs["capacity"].clone();
            reference.claim = claim.id();
            sites[0].attrs.insert((*attribute).into(), reference);
            fixture.claims.insert(claim.id(), claim);
        }
        let inventory = sites[0].attrs.get("inventory").map(|r| r.claim);
        fixture.core = AssetbaseCore::build(sites, &fixture.catalog, producer()).unwrap();
        let mut atlas = Atlas::new(world()).unwrap();
        atlas
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &Evidence {
                    claims: &fixture.claims,
                    inventory,
                    model,
                },
            )
            .map(|_| atlas)
            .map_err(|refusal| (refusal.code(), refusal.exit_code()))
    };
    let registry = RefClassRegistry::parse(MODEL).unwrap();
    let import = |attributes: &[(&str, Value)]| import_with(attributes, Some(&registry));
    let archetype = ("archetype", Category("archetype"));
    let rendered = |atlas: &Atlas, attribute: &str| {
        let at = instant(1_700_000_000);
        let sink = RenderSink::AgentEnvelope;
        let value = atlas
            .render_attribute(&vintage, site, attribute, at, sink)
            .unwrap()
            .value;
        let scalar = atlas.known_number(&vintage, site, attribute, at, sink);
        assert_eq!(scalar.unwrap_err().code(), 700, "{attribute}");
        value
    };

    // The state of what nobody has seen is kept, with or without an archetype.
    for attributes in [
        &[("inventory", Unknown)][..],
        &[("inventory", NotObservable)][..],
        &[archetype, ("inventory", Unknown)][..],
    ] {
        let atlas = import(attributes).unwrap();
        assert!(matches!(
            rendered(&atlas, "inventory"),
            AttributeValue::State(KnowledgeState::Unknown | KnowledgeState::NotObservable)
        ));
    }
    let atlas = import(&[archetype, ("inventory", Classed)]).unwrap();
    assert!(matches!(
        rendered(&atlas, "inventory"),
        AttributeValue::Interval { .. }
    ));
    let classified = [archetype, ("inventory", Classed)];
    assert_eq!(import_with(&classified, None).err(), Some((706, 3)));
    for (from, to) in [
        ("REFCLASS-SYNTHETIC-DENSITY", "REFCLASS-UNRELATED"),
        ("cemetery-inventory", "construction"),
        ("lawn", "woodland"),
        ("epsilon_bps = 500", "epsilon_bps = 501"),
    ] {
        let other = RefClassRegistry::parse(&MODEL.replace(from, to)).unwrap();
        assert_eq!(
            import_with(&classified, Some(&other)).err(),
            Some((706, 3)),
            "{to}"
        );
    }

    for (attributes, code) in [
        (&[("inventory", Known)][..], 262),
        (&[archetype, ("inventory", Known)][..], 262),
        (&[("inventory", Classed)][..], 706),
        (&[("archetype", Unknown), ("inventory", Classed)][..], 706),
        (
            &[
                ("archetype", Category("denomination")),
                ("inventory", Classed),
            ][..],
            706,
        ),
        (&[archetype, ("inventory", Estimated)][..], 706),
    ] {
        assert_eq!(import(attributes).err(), Some((code, 3)));
    }
    for attribute in ["columbarium-capacity", "mausoleum-capacity"] {
        let atlas = import(&[(attribute, NotObservable)]).unwrap();
        assert_eq!(
            rendered(&atlas, attribute),
            AttributeValue::State(KnowledgeState::NotObservable)
        );
        for value in [Known, Unknown, Estimated, Classed] {
            assert_eq!(
                import(&[archetype, (attribute, value)]).err(),
                Some((262, 3))
            );
        }
    }
}

#[test]
fn scenario_overlays_never_change_observed_values_and_cannot_change_units() {
    let mut fixture = Fixture::new("synthetic-v1", 3);
    let mut atlas = Atlas::new(world()).unwrap();
    fixture.import(&mut atlas);
    let id = SiteId::mint(2);
    let factual_id = fixture.core.sites()[1].attrs["capacity"].claim;
    let overlay = ScenarioId::mint("synthetic-capacity-scenario").unwrap();
    let mut input = claim_input(id, &fixture.vintage, "capacity");
    input.family = MeasurandFamily::Scenario {
        overlay: overlay.clone(),
        of: Some(factual_id),
    };
    input.source_kind = LeafEvidenceSource::DeclaredAssumption;
    let scenario = Claim::derive_leaf(input.clone()).unwrap();
    atlas
        .add_scenario(
            overlay.clone(),
            fixture.vintage.clone(),
            id,
            "capacity".into(),
            scenario.clone(),
        )
        .unwrap();
    let pair = atlas
        .render_scenario(
            &overlay,
            &fixture.vintage,
            id,
            "capacity",
            instant(1_700_000_000),
            RenderSink::AgentEnvelope,
        )
        .unwrap();
    assert_eq!(
        pair.factual.value,
        AttributeValue::State(KnowledgeState::Unknown)
    );
    assert!(matches!(
        pair.scenario.value,
        AttributeValue::Interval { .. }
    ));
    assert_eq!(
        atlas
            .known_number(
                &fixture.vintage,
                id,
                "capacity",
                instant(1_700_000_000),
                RenderSink::OwnerReport
            )
            .unwrap_err()
            .code(),
        700
    );
    input.qty.unit = "acre".into();
    assert_eq!(
        atlas
            .add_scenario(
                overlay,
                fixture.vintage.clone(),
                id,
                "capacity".into(),
                Claim::derive_leaf(input).unwrap()
            )
            .unwrap_err()
            .code(),
        207
    );
    fixture.replace_claim(id, "capacity", scenario);
    assert_eq!(
        Atlas::new(world())
            .unwrap()
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &fixture.claims
            )
            .unwrap_err()
            .code(),
        262
    );
}

#[test]
fn stale_claims_default_status_consumer_barrier_and_real_world_stay_guarded() {
    let fixture = Fixture::new("synthetic-v1", 1);
    let mut atlas = Atlas::new(world()).unwrap();
    fixture.import(&mut atlas);
    let id = SiteId::mint(1);
    assert_eq!(OperatingStatus::default(), OperatingStatus::Unknown);
    assert_eq!(
        atlas
            .operating_status(&fixture.vintage, id, instant(1_700_000_000))
            .unwrap(),
        OperatingStatus::Unknown
    );
    assert_eq!(
        atlas
            .render_attribute(
                &fixture.vintage,
                id,
                "capacity",
                instant(1_700_100_000),
                RenderSink::AgentEnvelope
            )
            .unwrap()
            .value,
        AttributeValue::State(KnowledgeState::Stale)
    );
    assert_eq!(
        atlas
            .gaps(&fixture.vintage, instant(1_700_100_000), &BTreeSet::new())
            .unwrap()[0]
            .counts
            .stale,
        1
    );
    assert_eq!(
        atlas
            .render_attribute(
                &fixture.vintage,
                id,
                "capacity",
                instant(1_700_000_000),
                RenderSink::ConsumerFacing
            )
            .unwrap_err()
            .code(),
        469
    );
    let real = WorldRef::new(WorldKind::Real, WorldInstance::mint("real-atlas").unwrap());
    assert_eq!(Atlas::new(real).err().unwrap().code(), 325);
}

#[test]
fn odbl_join_preserves_core_bytes_and_refuses_a_different_core_vintage() {
    let fixture = Fixture::new("synthetic-v1", 3);
    let mut atlas = Atlas::new(world()).unwrap();
    fixture.import(&mut atlas);
    let root = Digest32::blake3(b"synthetic-odbl-root");
    let source = CatalogSource {
        source: SourceId::mint("synthetic-odbl").unwrap(),
        vintage: fixture.vintage.clone(),
        manifest: Digest32::blake3(b"synthetic-odbl-manifest"),
        access: AccessState::BulkDownload,
        rights: SourceRights::odbl_t1_sa(
            root,
            Digest32::blake3(b"synthetic-odbl-terms"),
            Digest32::blake3(b"synthetic-odbl-attribution"),
        ),
        lineage: LineageNode {
            inputs: vec![(root, InputRole::ValueSource)],
            transform: producer(),
            odbl: OdblClass::DerivativeDatabase,
        },
    };
    let geometry = OdblGeom {
        source: source.source.clone(),
        source_vintage: fixture.vintage.clone(),
        feature: OsmFeatureKind::Node,
        osm_id: 42,
        latitude_e7: 300_000_000,
        longitude_e7: -970_000_000,
    };
    let catalog = AssetbaseCatalog::new(vec![source]).unwrap();
    let odbl = AssetbaseOdbl::build(
        &fixture.core,
        vec![(SiteId::mint(1), geometry.clone())],
        &catalog,
        producer(),
    )
    .unwrap();
    let joined = atlas
        .import_odbl(
            &fixture.vintage,
            &odbl.manifest_bytes(),
            odbl.digest(),
            odbl.content(),
            &catalog,
        )
        .unwrap();
    let (actual, lane) = atlas
        .odbl_geometry(&fixture.vintage, joined, SiteId::mint(1))
        .unwrap()
        .unwrap();
    assert_eq!(actual, &geometry);
    assert_eq!(lane, LicenceLane::OdblT1Sa);
    assert_eq!(
        atlas.core_digest(&fixture.vintage).unwrap(),
        fixture.core.digest()
    );
    let other = Fixture::new("synthetic-v2", 3);
    let wrong = AssetbaseOdbl::build(
        &other.core,
        vec![(SiteId::mint(1), geometry)],
        &catalog,
        producer(),
    )
    .unwrap();
    assert_eq!(
        atlas
            .import_odbl(
                &fixture.vintage,
                &wrong.manifest_bytes(),
                wrong.digest(),
                wrong.content(),
                &catalog
            )
            .unwrap_err()
            .code(),
        235
    );
}

#[test]
fn source_vintages_are_independent_and_jurisdiction_requires_current_evidence() {
    let mut fixture = Fixture::new("synthetic-v1", 1);
    let source_vintage = VintageRef::mint("synthetic-secondary-v2").unwrap();
    let snapshot_vintage = VintageRef::mint("synthetic-snapshot-v3").unwrap();
    let mut secondary = source(&source_vintage);
    secondary.source = SourceId::mint("synthetic-secondary-source").unwrap();
    secondary.access = AccessState::PublicOnRequest;
    let mut input = claim_input(SiteId::mint(1), &source_vintage, "capacity");
    input.producer = Producer::Public {
        source: secondary.source.clone(),
        vintage: source_vintage.clone(),
    };
    let capacity = Claim::derive_leaf(input).unwrap();
    let mut jurisdiction = claim_input(SiteId::mint(1), &fixture.vintage, "jurisdiction");
    jurisdiction.repr = Representation::Category(CodeClass::new("jurisdiction", "US-TX"));
    jurisdiction.validity = Validity::new(
        instant(1_700_000_000),
        instant(1_700_000_100),
        AoaStatus::Inside,
        "jurisdiction-source",
    );
    let jurisdiction = Claim::derive_leaf(jurisdiction).unwrap();
    let mut sites = fixture.core.sites().to_vec();
    sites[0].attrs.insert(
        "capacity".into(),
        AttributeRef {
            claim: capacity.id(),
            source: secondary.source.clone(),
        },
    );
    let primary_source = sites[0].source.clone();
    sites[0].attrs.insert(
        "jurisdiction".into(),
        AttributeRef {
            claim: jurisdiction.id(),
            source: primary_source,
        },
    );
    let mut sources: Vec<_> = fixture.catalog.sources().values().cloned().collect();
    sources.push(secondary.clone());
    fixture.catalog = AssetbaseCatalog::new(sources).unwrap();
    fixture.core = AssetbaseCore::build(sites, &fixture.catalog, producer()).unwrap();
    fixture.claims.insert(capacity.id(), capacity);
    fixture.claims.insert(jurisdiction.id(), jurisdiction);
    let mut atlas = Atlas::new(world()).unwrap();
    assert_eq!(
        atlas
            .import_core(
                snapshot_vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &fixture.claims
            )
            .unwrap(),
        snapshot_vintage
    );
    let view = atlas
        .render_attribute(
            &snapshot_vintage,
            SiteId::mint(1),
            "capacity",
            instant(1_700_000_000),
            RenderSink::StaffConsole,
        )
        .unwrap();
    assert_eq!(view.source_vintage, source_vintage);
    assert_eq!(view.source_id, secondary.source);
    assert_eq!(view.access, AccessState::PublicOnRequest);
    let gaps = atlas
        .gaps(&snapshot_vintage, instant(1_700_000_000), &BTreeSet::new())
        .unwrap();
    assert_eq!(gaps.len(), 2);
    assert!(
        gaps.iter()
            .all(|cell| cell.jurisdiction.as_deref() == Some("US-TX"))
    );
    let expired = atlas
        .gaps(&snapshot_vintage, instant(1_700_000_101), &BTreeSet::new())
        .unwrap();
    assert!(expired.iter().all(|cell| cell.jurisdiction.is_none()));
    assert_eq!(
        expired
            .iter()
            .find(|cell| cell.attribute == "capacity")
            .unwrap()
            .counts
            .known,
        1
    );
    assert_eq!(
        expired
            .iter()
            .find(|cell| cell.attribute == "jurisdiction")
            .unwrap()
            .counts
            .stale,
        1
    );
}

#[test]
fn authenticated_catalogs_do_not_override_public_source_admission() {
    for (mutation, expected) in [
        ("licensed", 265),
        ("restricted", 265),
        ("raw-export", 265),
        ("redistribution", 265),
        ("agreement", 265),
        ("terms-pin", 260),
        ("manifest-pin", 235),
    ] {
        let fixture = Fixture::new("synthetic-v1", 1);
        let mut source = source(&fixture.vintage);
        match mutation {
            "licensed" => source.access = AccessState::Licensed,
            "restricted" => source.access = AccessState::RestrictedPartner,
            "raw-export" => {
                source.rights.export.remove(&ExportForm::Raw);
            }
            "redistribution" => {
                source
                    .rights
                    .obligations
                    .insert(LicenceObligation::NoRedistribution);
            }
            "agreement" => {
                source
                    .rights
                    .obligations
                    .insert(LicenceObligation::AgreementTerms {
                        agreement: Digest32::blake3(b"restricted-agreement"),
                    });
            }
            "terms-pin" => {
                source.rights.terms =
                    fdcare_core::rights::TermsStatus::Confirmed(Digest32::from_bytes([0; 32]))
            }
            "manifest-pin" => source.manifest = Digest32::from_bytes([0; 32]),
            _ => unreachable!(),
        }
        let catalog = AssetbaseCatalog::new(vec![source]).unwrap();
        let core =
            AssetbaseCore::build(fixture.core.sites().to_vec(), &catalog, producer()).unwrap();
        let mut atlas = Atlas::new(world()).unwrap();
        assert_eq!(
            atlas
                .import_core(
                    fixture.vintage,
                    &core.manifest_bytes(),
                    core.digest(),
                    core.content(),
                    &catalog,
                    &fixture.claims
                )
                .unwrap_err()
                .code(),
            expected,
            "{mutation}"
        );
        assert!(atlas.vintages().is_empty());
    }
}

#[test]
fn site_claim_keeps_exact_snapshot_support_and_provenance() {
    let fixture = Fixture::new("synthetic-v1", 3);
    let later = Fixture::new("synthetic-v2", 3);
    let mut atlas = Atlas::new(world()).unwrap();
    fixture.import(&mut atlas);
    later.import(&mut atlas);
    let site = &fixture.core.sites()[0];
    for id in [site.loc, site.attrs["capacity"].claim] {
        let claim = atlas.site_claim(&fixture.vintage, site.id, id).unwrap();
        assert_eq!(claim.canonical_body_bytes(), fixture.claims[&id].canonical_body_bytes());
        assert_eq!(claim.support().unit, SupportUnit::Site(site.id));
    }
    let unknown = &fixture.core.sites()[1];
    assert_eq!(atlas.site_claim(&fixture.vintage, unknown.id, unknown.attrs["capacity"].claim).unwrap().state(), KnowledgeState::Unknown);
    assert_eq!(atlas.site_claim(&fixture.vintage, unknown.id, site.loc).unwrap_err().code(), 248);
    assert_eq!(atlas.site_claim(&later.vintage, site.id, site.loc).unwrap_err().code(), 248);
    assert_eq!(atlas.site_claim(&fixture.vintage, SiteId::mint(999), site.loc).unwrap_err().code(), 248);
    assert_eq!(atlas.site_claim(&VintageRef::mint("unavailable-vintage").unwrap(), site.id, site.loc).unwrap_err().code(), 235);
}

/// One site past the bound of one artifact. The vintage arrives in two parts, and what is asked of it
/// is answered over all of it, on both sides of the seam.
#[test]
fn a_vintage_in_parts_is_one_atlas() {
    let count = 100_001;
    let fixture = Fixture::new("synthetic-national-v1", count);
    assert_eq!(fixture.core.parts().len(), 2);
    let mut atlas = Atlas::new(world()).unwrap();

    // Neither the list alone nor the list under another catalog is an atlas.
    assert_eq!(
        atlas
            .import_core(
                fixture.vintage.clone(),
                &fixture.core.manifest_bytes(),
                fixture.core.digest(),
                fixture.core.content(),
                &fixture.catalog,
                &fixture.claims,
            )
            .unwrap_err()
            .code(),
        251
    );
    let other = AssetbaseCatalog::new(vec![source(&VintageRef::mint("other-v1").unwrap())]).unwrap();
    assert_eq!(
        atlas
            .import_opened(
                fixture.vintage.clone(),
                fixture.core.clone(),
                &other,
                &fixture.claims,
            )
            .unwrap_err()
            .code(),
        235
    );
    // One reference the ledger cannot resolve, in the second part, keeps out all of it.
    let mut missing = fixture.claims.clone();
    missing.remove(&fixture.core.sites()[100_000].loc);
    assert_eq!(
        atlas
            .import_opened(
                fixture.vintage.clone(),
                fixture.core.clone(),
                &fixture.catalog,
                &missing,
            )
            .unwrap_err()
            .code(),
        235
    );
    assert!(atlas.vintages().is_empty());

    atlas
        .import_opened(
            fixture.vintage.clone(),
            fixture.core.clone(),
            &fixture.catalog,
            &fixture.claims,
        )
        .unwrap();
    let sites = atlas.sites(&fixture.vintage).unwrap();
    assert_eq!(sites.len() as u64, count);
    assert!(sites.is_sorted_by(|a, b| a.id < b.id));
    let at = instant(1_700_000_000);
    let capacity = |site: u64| {
        atlas
            .render_attribute(
                &fixture.vintage,
                SiteId::mint(site),
                "capacity",
                at,
                RenderSink::AgentEnvelope,
            )
            .unwrap()
            .value
    };
    // Sites 99,998 to 100,001 are unknown, estimated, known, unknown.
    let unknown = AttributeValue::State(KnowledgeState::Unknown);
    assert_eq!(capacity(99_998), unknown);
    assert!(matches!(capacity(99_999), AttributeValue::Interval { .. }));
    assert_eq!(capacity(100_000), AttributeValue::Point(40.0));
    assert_eq!(capacity(100_001), unknown);

    let census = atlas
        .gaps_census(&fixture.vintage, at, &BTreeSet::new())
        .unwrap();
    assert_eq!(census.core_digest(), fixture.core.digest());
    let [cell] = census.rows() else {
        panic!("one cell: {:?}", census.rows())
    };
    assert_eq!(
        (cell.counts.known, cell.counts.unknown, cell.counts.estimated),
        (33_334, 33_334, 33_333)
    );
    let bytes = census.canonical_bytes();
    assert_eq!(fdcare_world::atlas::GapsCensus::decode(&bytes).unwrap(), census);
}

/// One generated attribute claim: a known point, a category, an unknown or an estimate carrying
/// numbers, a not-observable reading with numbers, a point that expires a minute after capture,
/// or a known interval wider than a point.
fn generated_claim(site: SiteId, vintage: &VintageRef, attribute: &str, kind: u64, n: f64) -> Claim {
    let mut input = claim_input(site, vintage, attribute);
    let interval = |lo, hi, kind| Representation::Interval {
        lo: Bound::Finite(lo),
        hi: Bound::Finite(hi),
        kind,
    };
    match kind {
        0 => input.repr = interval(n, n, IntervalKind::Enclosure),
        1 => {
            input.repr = Representation::Category(CodeClass::new(
                "synthetic-grade",
                format!("grade-{}", n as u64 % 9),
            ));
        }
        2 => {
            input.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
            input.source_kind = LeafEvidenceSource::DeclaredAssumption;
            input.repr = interval(n, n + 6_000.0, IntervalKind::Manski);
        }
        3 => {
            input.source_kind = LeafEvidenceSource::UncalibratedModel;
            input.repr = interval(n, n + 10.0, IntervalKind::Credible { level_bps: 9_000 });
        }
        4 => {
            input.absence = Some(AbsenceClass::A0NotLooked);
            input.repr = interval(n, n + 6_000.0, IntervalKind::Manski);
        }
        5 => {
            input.repr = interval(n, n, IntervalKind::Enclosure);
            input.validity = Validity::new(
                instant(1_700_000_000),
                instant(1_700_000_060),
                AoaStatus::Inside,
                "synthetic-atlas",
            );
        }
        _ => input.repr = interval(n, n + 1.0, IntervalKind::Enclosure),
    }
    Claim::derive_leaf(input).unwrap()
}

/// `proptest:atlas-render` (BD-043). For seeded random skeletons and random render requests, a
/// rendered number is always backed by a known claim, an estimate shows only its interval, every
/// other state shows no number at all, a scalar read answers only a known point, the access state
/// is the catalog's, and scenario overlays change no factual render. The 10,000-render gate is
/// this property at one fixed seed.
#[test]
fn proptest_atlas_render_numbers_only_ever_come_from_known_claims() {
    const SKELETONS: u64 = 48;
    const REQUESTS: usize = 300;
    const ATTRIBUTES: [&str; 4] = ["capacity", "acreage", "chapel-seats", "undeclared"];
    let sinks = [
        RenderSink::StaffConsole,
        RenderSink::OwnerReport,
        RenderSink::AgentEnvelope,
        RenderSink::ConsumerFacing,
    ];
    // Inside every validity; past the one-minute ones; past all of them.
    let instants = [1_700_000_030, 1_700_003_600, 1_700_200_000].map(instant);
    let mut rng = 0x0043_a71a_5eed_0001_u64;
    let mut next = |n: u64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng % n
    };
    let mut states = BTreeMap::new();
    let (mut numeric, mut points, mut scalars, mut overlays) = (0, 0, 0, 0);
    let mut refusals = BTreeSet::new();
    for skeleton in 0..SKELETONS {
        let vintage = VintageRef::mint(&format!("synthetic-prop-{skeleton}")).unwrap();
        let source = source(&vintage);
        let count = 1 + next(24);
        let mut claims = BTreeMap::new();
        let mut sites = Vec::new();
        for index in 0..count {
            let id = SiteId::mint(index + 1);
            let mut location = claim_input(id, &vintage, "location");
            location.repr = Representation::Category(CodeClass::new(
                "synthetic-location",
                format!("site-{index}"),
            ));
            let location = Claim::derive_leaf(location).unwrap();
            let loc = location.id();
            claims.insert(loc, location);
            let mut attrs = BTreeMap::new();
            for attribute in &ATTRIBUTES[..3] {
                if next(3) == 0 {
                    continue;
                }
                let claim = generated_claim(id, &vintage, attribute, next(7), (1 + next(5_000)) as f64);
                attrs.insert(
                    (*attribute).to_owned(),
                    AttributeRef {
                        claim: claim.id(),
                        source: source.source.clone(),
                    },
                );
                claims.insert(claim.id(), claim);
            }
            sites.push(CoreSiteRecord {
                id,
                kind: SiteKind::FuneralEstablishment,
                source_vintage: vintage.clone(),
                source: source.source.clone(),
                loc,
                operator: None,
                attrs,
            });
        }
        let catalog = AssetbaseCatalog::new(vec![source.clone()]).unwrap();
        let core = AssetbaseCore::build_vintage(sites, &catalog, producer()).unwrap();
        let mut atlas = Atlas::new(world()).unwrap();
        atlas
            .import_core(
                vintage.clone(),
                &core.manifest_bytes(),
                core.digest(),
                core.content(),
                &catalog,
                &claims,
            )
            .unwrap();
        let requests: Vec<_> = (0..REQUESTS)
            .map(|_| {
                (
                    SiteId::mint(1 + next(count + 2)),
                    ATTRIBUTES[next(4) as usize],
                    sinks[next(4) as usize],
                    instants[next(3) as usize],
                )
            })
            .collect();
        let render_all = |atlas: &Atlas| -> Vec<_> {
            requests
                .iter()
                .map(|(site, attribute, sink, at)| {
                    (
                        atlas
                            .render_attribute(&vintage, *site, attribute, *at, *sink)
                            .map_err(|e| e.code()),
                        atlas
                            .known_number(&vintage, *site, attribute, *at, *sink)
                            .map_err(|e| e.code()),
                    )
                })
                .collect()
        };
        let factual = render_all(&atlas);
        for ((site, attribute, sink, at), (view, scalar)) in requests.iter().zip(&factual) {
            let record = core.sites().iter().find(|record| record.id == *site);
            let declared = record.and_then(|record| record.attrs.get(*attribute));
            let refused = if *sink == RenderSink::ConsumerFacing {
                Some(469)
            } else if record.is_none() {
                Some(248)
            } else if declared.is_none() {
                Some(700)
            } else {
                None
            };
            if let Some(code) = refused {
                assert_eq!(view.as_ref().unwrap_err(), &code);
                assert_eq!(scalar.as_ref().unwrap_err(), &code);
                refusals.insert(code);
                continue;
            }
            let claim = &claims[&declared.unwrap().claim];
            let state = match claim.state() {
                KnowledgeState::Known | KnowledgeState::Estimated if !claim.validity().contains(*at) => {
                    KnowledgeState::Stale
                }
                state => state,
            };
            let view = view.as_ref().unwrap();
            *states.entry(format!("{state:?}")).or_insert(0_u64) += 1;
            assert_eq!(view.state, state);
            assert_eq!(view.claim, claim.id());
            assert_eq!(view.access, source.access);
            let bounds = match claim.repr() {
                Representation::Interval {
                    lo: Bound::Finite(lo),
                    hi: Bound::Finite(hi),
                    ..
                } => Some((*lo, *hi)),
                _ => None,
            };
            match &view.value {
                AttributeValue::Point(value) => {
                    assert_eq!(state, KnowledgeState::Known, "a point from a {state:?} claim");
                    assert_eq!(bounds, Some((*value, *value)));
                    numeric += 1;
                    points += 1;
                }
                AttributeValue::Interval { lo, hi, .. } => {
                    assert!(
                        matches!(state, KnowledgeState::Known | KnowledgeState::Estimated),
                        "an interval from a {state:?} claim"
                    );
                    let (Bound::Finite(lo), Bound::Finite(hi)) = (lo, hi) else {
                        panic!("generated bounds are finite");
                    };
                    assert_eq!(bounds, Some((*lo, *hi)));
                    assert!(lo < hi, "a known point renders as a point");
                    numeric += 1;
                }
                AttributeValue::Category(code) => {
                    assert_eq!(state, KnowledgeState::Known);
                    assert!(matches!(claim.repr(), Representation::Category(own) if own == code));
                }
                AttributeValue::Exact(_) => panic!("no projected claim was generated"),
                AttributeValue::State(shown) => assert_eq!(*shown, state),
            }
            if !matches!(state, KnowledgeState::Known | KnowledgeState::Estimated) {
                assert_eq!(view.value, AttributeValue::State(state));
            }
            match (state, bounds) {
                (KnowledgeState::Known, Some((lo, hi))) if lo == hi => {
                    assert_eq!(scalar, &Ok(lo));
                    scalars += 1;
                }
                _ => assert_eq!(scalar, &Err(700)),
            }
        }

        // INV-ATLAS-11: planted scenario values are live in their overlay and absent from every
        // factual render, which stays exactly what it was before the overlays existed.
        let overlay = ScenarioId::mint(&format!("synthetic-prop-overlay-{skeleton}")).unwrap();
        let mut planted = 0;
        for site in core.sites() {
            for (attribute, reference) in &site.attrs {
                if next(4) != 0 {
                    continue;
                }
                let value = 777_000.0 + planted as f64;
                let mut input = claim_input(site.id, &vintage, attribute);
                input.family = MeasurandFamily::Scenario {
                    overlay: overlay.clone(),
                    of: Some(reference.claim),
                };
                input.source_kind = LeafEvidenceSource::DeclaredAssumption;
                input.repr = Representation::Interval {
                    lo: Bound::Finite(value),
                    hi: Bound::Finite(value),
                    kind: IntervalKind::Enclosure,
                };
                atlas
                    .add_scenario(
                        overlay.clone(),
                        vintage.clone(),
                        site.id,
                        attribute.clone(),
                        Claim::derive_leaf(input).unwrap(),
                    )
                    .unwrap();
                let pair = atlas
                    .render_scenario(
                        &overlay,
                        &vintage,
                        site.id,
                        attribute,
                        instants[0],
                        RenderSink::AgentEnvelope,
                    )
                    .unwrap();
                assert!(
                    matches!(pair.scenario.value, AttributeValue::Interval { lo: Bound::Finite(lo), .. } if lo == value),
                    "the overlay shows its planted value: {:?}",
                    pair.scenario.value
                );
                assert_eq!(
                    atlas
                        .render_attribute(&vintage, site.id, attribute, instants[0], RenderSink::AgentEnvelope)
                        .ok(),
                    Some(pair.factual.clone())
                );
                planted += 1;
            }
        }
        let after = render_all(&atlas);
        // Generated factual values stay below 11,011, so equality also rules out every planted one.
        assert_eq!(after, factual, "skeleton {skeleton}: an overlay changed a factual render");
        overlays += planted;
    }
    // Coverage, so that none of the checks above held vacuously.
    for state in ["Known", "Estimated", "Unknown", "NotObservable", "Stale"] {
        assert!(states.get(state).copied().unwrap_or(0) > 0, "no {state} render in {states:?}");
    }
    assert!(numeric > 0 && points > 0 && scalars > 0 && overlays > 0);
    assert_eq!(refusals, BTreeSet::from([248, 469, 700]));
}

/// Every main crate that reaches an `fdcare-ingest*` package through the lockfile's edges.
fn ingest_reach(lock: &str) -> Vec<String> {
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for block in lock.split("[[package]]").skip(1) {
        let Some(name) = block
            .lines()
            .find_map(|line| line.strip_prefix("name = \""))
            .and_then(|rest| rest.strip_suffix('"'))
        else {
            continue;
        };
        let dependencies = block
            .split_once("dependencies = [")
            .map(|(_, rest)| rest.split_once(']').map_or(rest, |(list, _)| list))
            .unwrap_or("");
        edges.insert(
            name.to_owned(),
            dependencies
                .split(',')
                .filter_map(|entry| entry.trim().trim_matches('"').split(' ').next())
                .filter(|entry| !entry.is_empty())
                .map(str::to_owned)
                .collect(),
        );
    }
    let main = [
        "fdcare-core",
        "fdcare-claim",
        "fdcare-ledger",
        "fdcare-runtime",
        "fdcare-law",
        "fdcare-world",
        "fdcare-gym",
        "fdcare-sealer",
        "fdcare-cli",
    ];
    assert!(main.iter().all(|name| edges.contains_key(*name)), "the lockfile lists every main crate");
    main.iter()
        .filter(|start| {
            let mut seen = BTreeSet::new();
            let mut stack = vec![(**start).to_owned()];
            while let Some(name) = stack.pop() {
                if name.starts_with("fdcare-ingest") {
                    return true;
                }
                if seen.insert(name.clone()) {
                    stack.extend(edges.get(&name).into_iter().flatten().cloned());
                }
            }
            false
        })
        .map(|name| (*name).to_owned())
        .collect()
}

/// `unit:fdcare-world::atlas`: main does not link fdcare-ingest. The workspace lockfile names every
/// package a main crate can link; no main crate reaches an ingest crate through it. The planted
/// control gives fdcare-world that edge, and every main crate built on it must then be caught.
#[test]
fn main_does_not_link_the_ingest_closure() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let lock = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    assert!(!lock.contains("name = \"fdcare-ingest"));
    assert_eq!(ingest_reach(&lock), Vec::<String>::new());
    let world = "name = \"fdcare-world\"\n";
    let at = lock.find(world).unwrap();
    let list = at + lock[at..].find("dependencies = [\n").unwrap() + "dependencies = [\n".len();
    let mut planted = lock.clone();
    planted.insert_str(list, " \"fdcare-ingest\",\n");
    planted.push_str("\n[[package]]\nname = \"fdcare-ingest\"\nversion = \"0.1.0\"\n");
    let reach = ingest_reach(&planted);
    assert!(reach.contains(&"fdcare-world".to_owned()), "{reach:?}");
    assert!(reach.contains(&"fdcare-cli".to_owned()), "{reach:?}");
    assert!(!reach.contains(&"fdcare-core".to_owned()), "{reach:?}");
}
