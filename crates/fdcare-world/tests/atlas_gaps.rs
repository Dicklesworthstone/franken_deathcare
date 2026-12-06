//! BD-044: census regeneration through real claims and authenticated crossings.
//! All source records in this file are explicitly synthetic test inputs.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_claim::lift::epistemic::KuKind;
use fdcare_claim::{
    Additivity, AoaStatus, Bound, Claim, ClaimConfidentiality, CodeClass, EpistemicStatus,
    ExtBy, IntervalKind, KnowledgeState, LeafClaimInput, LeafEvidenceSource, MeasurandFamily,
    Producer, ProvenanceNode, QtySpec, Representation, SensitivityTier, Support, SupportUnit,
    TemporalSupport, Validity,
};
use fdcare_core::ids::{
    ClaimId, Digest32, MeasurandId, SiteId, SourceId, SubjectId, VintageRef, WorldInstance,
    WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AttributeRef, CatalogSource, CoreSiteRecord, SiteKindTag,
};
use fdcare_core::rights::{AccessState, InputRole, LineageNode, OdblClass, SourceRights};
use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_world::atlas::{
    Atlas, CountRatio, GapsCensus, GapsFilter, JurisdictionFilter,
};

const EPOCH: i64 = 1_700_000_000;

fn at(offset: i64) -> DcInstant {
    DcInstant::from_secs(EPOCH + offset).unwrap()
}

fn world() -> WorldRef {
    WorldRef::new(WorldKind::Sim, WorldInstance::mint("synthetic-atlas-gaps").unwrap())
}

fn source(index: usize, vintage: &VintageRef) -> CatalogSource {
    let root = Digest32::blake3(format!("synthetic-gaps-source-{index}").as_bytes());
    CatalogSource {
        source: SourceId::mint(&format!("synthetic-gaps-source-{index}")).unwrap(),
        vintage: vintage.clone(),
        manifest: Digest32::blake3(format!("synthetic-gaps-manifest-{index}").as_bytes()),
        access: match index {
            0 => AccessState::BulkDownload,
            1 => AccessState::PublicOnRequest,
            _ => AccessState::OperatorControlled,
        },
        rights: SourceRights::public_core(root, Digest32::blake3(b"synthetic-gaps-terms")),
        lineage: LineageNode {
            inputs: vec![(root, InputRole::ValueSource)],
            transform: Digest32::blake3(b"synthetic-gaps-transform"),
            odbl: OdblClass::NotDerived,
        },
    }
}

fn claim(site: SiteId, source: &CatalogSource, attribute: &str) -> LeafClaimInput {
    LeafClaimInput {
        world: world(),
        subject: SubjectId::Manifest(Digest32::blake3(&site.to_canonical_bytes())),
        measurand: MeasurandId::mint(attribute).unwrap(),
        family: MeasurandFamily::World,
        qty: QtySpec::new(attribute, "count", "synthetic-gaps-register", source.vintage.as_str()),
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
        validity: Validity::new(at(0), at(86_400), AoaStatus::Inside, "synthetic-gaps"),
        provenance: ProvenanceNode::leaf("synthetic.gaps.fixture", vec![], vec![]),
        confidentiality: ClaimConfidentiality::new(
            source.rights.clone(), BTreeSet::new(), SensitivityTier::Public, BTreeSet::new(),
        ),
        producer: Producer::Public { source: source.source.clone(), vintage: source.vintage.clone() },
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(at(0), at(0)).unwrap(),
            collected: Some(at(0)),
            available: at(0),
            recorded: RecordRef::new("CELL-SITE", 1, at(0), None).unwrap(),
            vintage: Some(source.vintage.clone()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    }
}

struct Fixture {
    vintage: VintageRef,
    core: AssetbaseCore,
    catalog: AssetbaseCatalog,
    claims: BTreeMap<ClaimId, Claim>,
    /// Independent expected classification, retained before aggregation.
    expected: Vec<(Option<String>, KnowledgeState, AccessState)>,
}

impl Fixture {
    fn new(vintage: &str, count: usize) -> Self {
        let vintage = VintageRef::mint(vintage).unwrap();
        let sources: Vec<_> = (0..3).map(|index| source(index, &vintage)).collect();
        let catalog = AssetbaseCatalog::new(sources.clone()).unwrap();
        let mut claims = BTreeMap::new();
        let mut sites = Vec::new();
        let mut expected = Vec::new();
        for index in 0..count {
            let site = SiteId::mint(index as u64 + 1);
            let src = &sources[index % 3];
            let mut input = claim(site, src, "location");
            input.repr = Representation::Category(CodeClass::new("synthetic-site", format!("site-{index}")));
            let location = Claim::derive_leaf(input).unwrap();
            let loc = location.id();
            claims.insert(loc, location);
            let mut input = claim(site, src, "capacity");
            let state = match index % 3 {
                0 => KnowledgeState::Known,
                1 => {
                    input.epistemic = EpistemicStatus::KnownUnknown(KuKind::Parametric);
                    input.source_kind = LeafEvidenceSource::DeclaredAssumption;
                    KnowledgeState::Unknown
                }
                _ => {
                    input.source_kind = LeafEvidenceSource::UncalibratedModel;
                    input.repr = Representation::Interval {
                        lo: Bound::Finite(35.0), hi: Bound::Finite(45.0),
                        kind: IntervalKind::Credible { level_bps: 9_000 },
                    };
                    KnowledgeState::Estimated
                }
            };
            let capacity = Claim::derive_leaf(input).unwrap();
            assert_eq!(capacity.state(), state);
            let mut attrs = BTreeMap::from([("capacity".to_string(), AttributeRef {
                claim: capacity.id(), source: src.source.clone(),
            })]);
            claims.insert(capacity.id(), capacity);
            let jurisdiction = match index % 6 {
                0..=2 => Some("US-TX".to_owned()),
                3 | 5 => Some("CA-ON".to_owned()),
                _ => None,
            };
            if let Some(code) = &jurisdiction {
                let mut input = claim(site, src, "jurisdiction");
                input.repr = Representation::Category(CodeClass::new("jurisdiction", code));
                input.validity = Validity::new(at(0), at(100), AoaStatus::Inside, "synthetic-jurisdiction");
                let jurisdiction_claim = Claim::derive_leaf(input).unwrap();
                attrs.insert("jurisdiction".into(), AttributeRef {
                    claim: jurisdiction_claim.id(), source: src.source.clone(),
                });
                claims.insert(jurisdiction_claim.id(), jurisdiction_claim);
            }
            expected.push((jurisdiction, state, src.access.clone()));
            sites.push(CoreSiteRecord {
                id: site, kind: SiteKindTag::FuneralEstablishment, loc, operator: None, attrs,
                source: src.source.clone(), source_vintage: vintage.clone(),
            });
        }
        let core = AssetbaseCore::build(sites, &catalog, Digest32::blake3(b"synthetic-gaps-writer")).unwrap();
        Self { vintage, core, catalog, claims, expected }
    }

    fn import(&self, atlas: &mut Atlas) {
        atlas.import_core(
            self.vintage.clone(), &self.core.manifest_bytes(), self.core.digest(),
            self.core.content(), &self.catalog, &self.claims,
        ).unwrap();
    }

    fn atlas(&self) -> Atlas {
        let mut atlas = Atlas::new(world()).unwrap();
        self.import(&mut atlas);
        atlas
    }
}

fn capacity_filter() -> GapsFilter {
    GapsFilter { attribute: Some("capacity".into()), ..GapsFilter::default() }
}

#[test]
fn generated_census_matches_independent_cell_counts_and_exact_denominators() {
    for count in [1, 2, 6, 17, 63, 1_000] {
        let fixture = Fixture::new("synthetic-v1", count);
        let atlas = fixture.atlas();
        let census = atlas.gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap();
        assert_eq!(census.world(), &world());
        assert_eq!(census.core_digest(), fixture.core.digest());
        assert_eq!(census.catalog_digest(), fixture.catalog.digest());
        assert_eq!(census.vintage(), &fixture.vintage);
        assert_eq!(census.as_of(), at(0));
        let capacities = census.filtered(&capacity_filter()).unwrap();
        assert_eq!(capacities.iter().map(|row| row.counts.total()).sum::<u64>(), count as u64);
        for row in capacities {
            let expected: Vec<_> = fixture.expected.iter()
                .filter(|(jurisdiction, _, _)| jurisdiction == &row.jurisdiction).collect();
            assert_eq!(row.counts.total(), expected.len() as u64);
            for (actual, state) in [
                (row.counts.known, KnowledgeState::Known),
                (row.counts.estimated, KnowledgeState::Estimated),
                (row.counts.unknown, KnowledgeState::Unknown),
            ] {
                assert_eq!(actual, expected.iter().filter(|(_, expected_state, _)| *expected_state == state).count() as u64);
            }
            for (access, total) in &row.by_access {
                assert_eq!(*total, expected.iter().filter(|(_, state, expected_access)|
                    *state != KnowledgeState::Known && expected_access == access).count() as u64);
            }
            assert_eq!(row.by_access.values().sum::<u64>(), row.counts.total() - row.counts.known);
            assert_eq!(row.decision_linked, 0);
        }
        for view in census.ignorance(&capacity_filter()).unwrap() {
            let selected = fixture.expected.iter().filter(|(j, _, _)| j == &view.jurisdiction);
            let denominator = selected.clone().count() as u64;
            let unknown = selected.clone().filter(|(_, s, _)| *s == KnowledgeState::Unknown).count() as u64;
            let non_known = selected.filter(|(_, s, _)| *s != KnowledgeState::Known).count() as u64;
            assert_eq!(view.unknown_fraction, CountRatio { numerator: unknown, denominator });
            assert_eq!(view.non_known_fraction, CountRatio { numerator: non_known, denominator });
        }
    }
}

#[test]
fn canonical_roundtrip_binds_inputs_and_regeneration_is_byte_identical() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let atlas = fixture.atlas();
    let links = BTreeSet::from([(SiteId::mint(2), "capacity".to_string())]);
    let first = atlas.gaps_census(&fixture.vintage, at(0), &links).unwrap();
    let second = atlas.gaps_census(&fixture.vintage, at(0), &links).unwrap();
    assert_eq!(first.canonical_bytes(), second.canonical_bytes());
    assert_eq!(first.digest(), second.digest());
    let bytes = first.canonical_bytes();
    assert_eq!(&bytes[..6], b"FDAG\x01\x00");
    assert_eq!(GapsCensus::decode(&bytes).unwrap(), first);
    assert_eq!(GapsCensus::open(&bytes, first.digest(), &atlas, &fixture.vintage, at(0), &links).unwrap(), first);
    assert_eq!(GapsCensus::open(&bytes, Digest32::blake3(b"wrong"), &atlas, &fixture.vintage, at(0), &links).unwrap_err().code(), 235);
    // Reorder the producer's input sites: canonical crossing and derived census stay identical.
    let mut sites = fixture.core.sites().to_vec();
    sites.reverse();
    let reordered = AssetbaseCore::build(sites, &fixture.catalog, Digest32::blake3(b"synthetic-gaps-writer")).unwrap();
    assert_eq!(reordered.digest(), fixture.core.digest());
}

#[test]
fn filters_are_exact_and_access_selection_keeps_complete_rows() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let census = fixture.atlas().gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap();
    let filter = GapsFilter {
        jurisdiction: Some(JurisdictionFilter::Known("US-TX".into())),
        attribute: Some("capacity".into()), access: Some(AccessState::PublicOnRequest),
    };
    let rows = census.filtered(&filter).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].counts.total(), 3);
    assert_eq!(rows[0].by_access.len(), 2);
    let view = census.ignorance(&filter).unwrap();
    assert_eq!(view[0].unknown_fraction, CountRatio { numerator: 1, denominator: 3 });
    assert_eq!(view[0].non_known_fraction, CountRatio { numerator: 2, denominator: 3 });
    let unknown = census.filtered(&GapsFilter {
        jurisdiction: Some(JurisdictionFilter::Unknown), ..capacity_filter()
    }).unwrap();
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].counts.unknown, 1);
    assert!(census.filtered(&GapsFilter { attribute: Some("Capacity".into()), ..GapsFilter::default() }).unwrap().is_empty());
    assert!(census.filtered(&GapsFilter { jurisdiction: Some(JurisdictionFilter::Known("US".into())), ..GapsFilter::default() }).unwrap().is_empty());
    assert!(census.filtered(&GapsFilter { access: Some(AccessState::NotCollected), ..GapsFilter::default() }).unwrap().is_empty());
    for filter in [
        GapsFilter { attribute: Some(String::new()), ..GapsFilter::default() },
        GapsFilter { jurisdiction: Some(JurisdictionFilter::Known("us-tx".into())), ..GapsFilter::default() },
    ] {
        assert_eq!(census.filtered(&filter).unwrap_err().code(), 248);
    }
}

#[test]
fn decision_reads_are_validated_and_known_links_still_pin_the_query() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let atlas = fixture.atlas();
    let empty = atlas.gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap();
    let known = BTreeSet::from([(SiteId::mint(1), "capacity".into())]);
    let known_census = atlas.gaps_census(&fixture.vintage, at(0), &known).unwrap();
    assert_eq!(empty.rows(), known_census.rows());
    assert_ne!(empty.decision_reads_digest(), known_census.decision_reads_digest());
    assert_ne!(empty.digest(), known_census.digest());
    let mut links = known.clone();
    links.insert((SiteId::mint(2), "capacity".into()));
    links.insert((SiteId::mint(2), "capacity".into()));
    let linked = atlas.gaps_census(&fixture.vintage, at(0), &links).unwrap();
    assert_eq!(linked.rows().iter().map(|row| row.decision_linked).sum::<u64>(), 1);
    for bad in [
        BTreeSet::from([(SiteId::mint(999), "capacity".into())]),
        BTreeSet::from([(SiteId::mint(1), "capcity".into())]),
    ] {
        assert_eq!(atlas.gaps(&fixture.vintage, at(0), &bad).unwrap_err().code(), 248);
        assert_eq!(atlas.gaps_census(&fixture.vintage, at(0), &bad).unwrap_err().code(), 248);
    }
    let bytes = linked.canonical_bytes();
    assert_eq!(GapsCensus::open(&bytes, linked.digest(), &atlas, &fixture.vintage, at(0), &known).unwrap_err().code(), 235);
}

#[test]
fn expiry_and_new_vintages_recompute_without_overwriting_history() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let mut atlas = fixture.atlas();
    let before = atlas.gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap();
    let after_jurisdiction = atlas.gaps_census(&fixture.vintage, at(101), &BTreeSet::new()).unwrap();
    assert!(after_jurisdiction.rows().iter().all(|row| row.jurisdiction.is_none()));
    let all_expired = atlas.gaps_census(&fixture.vintage, at(86_401), &BTreeSet::new()).unwrap();
    let capacity = all_expired.filtered(&capacity_filter()).unwrap();
    assert_eq!(capacity[0].counts.stale, 4);
    assert_eq!(capacity[0].counts.unknown, 2);
    assert_eq!(capacity[0].counts.known, 0);
    assert_ne!(before.digest(), all_expired.digest());
    assert_eq!(GapsCensus::open(&before.canonical_bytes(), before.digest(), &atlas, &fixture.vintage, at(86_401), &BTreeSet::new()).unwrap_err().code(), 235);
    let next = Fixture::new("synthetic-v2", 7);
    next.import(&mut atlas);
    let newer = atlas.gaps_census(&next.vintage, at(0), &BTreeSet::new()).unwrap();
    assert_ne!(before.digest(), newer.digest());
    assert_eq!(atlas.gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap(), before);
    assert_eq!(GapsCensus::open(&before.canonical_bytes(), before.digest(), &atlas, &next.vintage, at(0), &BTreeSet::new()).unwrap_err().code(), 235);
}

/// Test-only offsets follow the documented wire layout, not the production decoder.
struct Layout {
    core: usize,
    catalog: usize,
    vintage_text: usize,
    as_of: usize,
    decisions: usize,
    row_count: usize,
    rows: Vec<RowLayout>,
}

struct RowLayout {
    start: usize,
    counts: usize,
    accesses: Vec<usize>,
    decisions: usize,
    end: usize,
}

fn u32_at(bytes: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize
}

fn layout(bytes: &[u8]) -> Layout {
    let core = 7 + 4 + u32_at(bytes, 7);
    let catalog = core + 32;
    let vintage_text = catalog + 32 + 4;
    let as_of = vintage_text + u32_at(bytes, vintage_text - 4);
    let decisions = as_of + 8;
    let row_count = decisions + 32;
    let mut cursor = row_count + 4;
    let mut rows = Vec::new();
    for _ in 0..u32_at(bytes, row_count) {
        let start = cursor;
        let jurisdiction_tag = bytes[cursor];
        cursor += 1;
        if jurisdiction_tag == 1 {
            cursor += 4 + u32_at(bytes, cursor);
        }
        cursor += 4 + u32_at(bytes, cursor);
        let counts = cursor;
        cursor += 9 * 8;
        let access_count = u32_at(bytes, cursor);
        cursor += 4;
        let mut accesses = Vec::new();
        for _ in 0..access_count {
            // Integration fixtures use the three admitted public access states.
            assert!(bytes[cursor] < 8);
            accesses.push(cursor);
            cursor += 9;
        }
        let decisions = cursor;
        cursor += 8;
        rows.push(RowLayout { start, counts, accesses, decisions, end: cursor });
    }
    assert_eq!(cursor, bytes.len());
    Layout { core, catalog, vintage_text, as_of, decisions, row_count, rows }
}

#[test]
fn rehashed_count_and_context_forgeries_still_fail_regeneration() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let atlas = fixture.atlas();
    let links = BTreeSet::new();
    let census = atlas.gaps_census(&fixture.vintage, at(0), &links).unwrap();
    let original = census.canonical_bytes();
    let offsets = layout(&original);
    let mut changed_count = original.clone();
    let count = offsets.rows[0].counts;
    let known = u64::from_le_bytes(changed_count[count..count + 8].try_into().unwrap());
    changed_count[count..count + 8].copy_from_slice(&(known + 1).to_le_bytes());
    // Adding a known cell preserves the internal non-known/access identity. Only
    // regeneration against the real source cells catches this well-formed lie.
    assert!(GapsCensus::decode(&changed_count).is_ok());
    let mut forgeries = vec![changed_count];
    for offset in [11, offsets.core, offsets.catalog, offsets.vintage_text, offsets.as_of, offsets.decisions] {
        let mut modified = original.clone();
        modified[offset] ^= 1;
        assert!(GapsCensus::decode(&modified).is_ok());
        forgeries.push(modified);
    }
    for bytes in forgeries {
        let forged_digest = Digest32::blake3(&bytes);
        assert_eq!(GapsCensus::open(&bytes, forged_digest, &atlas, &fixture.vintage, at(0), &links).unwrap_err().code(), 235);
    }
}

#[test]
fn strict_decoder_rejects_truncation_trailing_bytes_unbounded_lengths_and_bad_tags() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let census = fixture.atlas().gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap();
    let bytes = census.canonical_bytes();
    let offsets = layout(&bytes);
    for end in 0..bytes.len() {
        assert_eq!(GapsCensus::decode(&bytes[..end]).unwrap_err().code(), 235, "truncation {end}");
    }
    let mut cases = Vec::new();
    let mut trailing = bytes.clone();
    trailing.push(0);
    cases.push(trailing);
    for (offset, value) in [(0, b'X'), (4, 0), (4, 2), (6, 3), (6, 255), (11, 255), (offsets.rows[0].start, 2)] {
        let mut changed = bytes.clone();
        changed[offset] = value;
        cases.push(changed);
    }
    for offset in [7, offsets.row_count] {
        let mut changed = bytes.clone();
        changed[offset..offset + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        cases.push(changed);
    }
    let access = offsets.rows.iter().flat_map(|row| row.accesses.iter()).next().copied().unwrap();
    let mut changed = bytes.clone();
    changed[access] = 9;
    cases.push(changed);
    for invalid in cases {
        assert_eq!(GapsCensus::decode(&invalid).unwrap_err().code(), 235);
    }
}

#[test]
fn decoder_rejects_noncanonical_order_duplicates_and_nonconserving_counts() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let bytes = fixture.atlas().gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap().canonical_bytes();
    let offsets = layout(&bytes);
    let mut cases = Vec::new();
    let a = &offsets.rows[0];
    let b = &offsets.rows[1];
    let mut swapped = bytes[..a.start].to_vec();
    swapped.extend_from_slice(&bytes[b.start..b.end]);
    swapped.extend_from_slice(&bytes[a.start..a.end]);
    swapped.extend_from_slice(&bytes[b.end..]);
    cases.push(swapped);
    let mut duplicate = bytes.clone();
    duplicate[offsets.row_count..offsets.row_count + 4].copy_from_slice(&((offsets.rows.len() + 1) as u32).to_le_bytes());
    duplicate.extend_from_slice(&bytes[a.start..a.end]);
    cases.push(duplicate);
    let row = offsets.rows.iter().find(|row| row.accesses.len() == 2).unwrap();
    let mut reversed_access = bytes.clone();
    reversed_access[row.accesses[0]..row.accesses[0] + 9].copy_from_slice(&bytes[row.accesses[1]..row.accesses[1] + 9]);
    reversed_access[row.accesses[1]..row.accesses[1] + 9].copy_from_slice(&bytes[row.accesses[0]..row.accesses[0] + 9]);
    cases.push(reversed_access);
    let mut duplicated_access = bytes.clone();
    duplicated_access[row.accesses[1]..row.accesses[1] + 9].copy_from_slice(&bytes[row.accesses[0]..row.accesses[0] + 9]);
    cases.push(duplicated_access);
    for offset in [row.counts, row.counts + 2 * 8, row.decisions, row.accesses[0] + 1] {
        let mut changed = bytes.clone();
        changed[offset..offset + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        cases.push(changed);
    }
    let mut lost_access = bytes.clone();
    lost_access[row.accesses[0] + 1..row.accesses[0] + 9].copy_from_slice(&0_u64.to_le_bytes());
    cases.push(lost_access);
    let mut unbalanced = bytes.clone();
    let unknown = row.counts + 2 * 8;
    let previous = u64::from_le_bytes(bytes[unknown..unknown + 8].try_into().unwrap());
    unbalanced[unknown..unknown + 8].copy_from_slice(&(previous + 1).to_le_bytes());
    cases.push(unbalanced);
    let mut too_many_links = bytes.clone();
    too_many_links[row.decisions..row.decisions + 8].copy_from_slice(&3_u64.to_le_bytes());
    cases.push(too_many_links);
    for invalid in cases {
        assert_eq!(GapsCensus::decode(&invalid).unwrap_err().code(), 235);
    }
}

#[test]
fn seeded_wire_mutations_never_panic_or_silently_normalize() {
    let fixture = Fixture::new("synthetic-v1", 6);
    let bytes = fixture.atlas().gaps_census(&fixture.vintage, at(0), &BTreeSet::new()).unwrap().canonical_bytes();
    let mut seed = 0x900d_4d20_31c9_a661_u64;
    for _ in 0..2_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut changed = bytes.clone();
        let offset = seed as usize % changed.len();
        changed[offset] ^= (seed >> 32) as u8 | 1;
        if let Ok(decoded) = GapsCensus::decode(&changed) {
            assert_eq!(decoded.canonical_bytes(), changed);
        }
    }
}
