//! `FMT-ATLAS-2` golden vectors (BD-044, plan §13.4).
//!
//! Every valid vector is a census that `Atlas::gaps_census` computed from claims imported through
//! an authenticated synthetic core artifact. Every malformed vector is one of those with one
//! defect. The format has no older version, so version 0 must be refused.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_claim::claim::{
    Claim, ClaimConfidentiality, LeafClaimInput, LeafEvidenceSource, Producer, ProvenanceNode,
    SensitivityTier, Validity,
};
use fdcare_claim::lift::epistemic::{AoaStatus, EpistemicStatus, KuKind};
use fdcare_claim::measurand::{Bound, CodeClass, IntervalKind, MeasurandFamily, Representation};
use fdcare_claim::support::{Additivity, ExtBy, QtySpec, Support, SupportUnit, TemporalSupport};
use fdcare_core::ids::{
    ClaimId, Digest32, MAX_ID_STR_LEN, MeasurandId, SiteId, SourceId, SubjectId, VintageRef,
    WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AttributeRef, CatalogSource, CoreSiteRecord, SiteKindTag,
};
use fdcare_core::rights::{AccessState, InputRole, LineageNode, OdblClass, SourceRights};
use fdcare_core::time::{DcInstant, Interval, RecordRef, TemporalStamp};
use fdcare_world::atlas::{Atlas, FMT_ATLAS_2_MAGIC, FMT_ATLAS_2_VERSION, GapsCell, GapsCensus};

use super::{FormatGoldenVector, FormatVectorKind, FrozenFormatBundle, verify_bundle_live};

/// Synthetic observation time, in seconds.
const EPOCH: i64 = 1_700_000_000;
const VINTAGE: &str = "synthetic-2026q1";

#[derive(Clone, Copy)]
enum State {
    Known,
    Estimated,
    Unknown,
}

/// One site: its evidenced jurisdiction, its source's access state, and its numeric attributes.
struct Site<'a> {
    jurisdiction: Option<&'a str>,
    access: AccessState,
    attributes: Vec<(&'a str, State)>,
}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn at(offset: i64) -> Result<DcInstant, String> {
    DcInstant::from_secs(EPOCH + offset).map_err(err)
}

fn source(access: &AccessState) -> Result<CatalogSource, String> {
    let digest = |part: &str| {
        Digest32::blake3(
            format!("fdcare:formats:fmt-atlas-2:{part}:{}", access.as_str()).as_bytes(),
        )
    };
    Ok(CatalogSource {
        source: SourceId::mint(&format!("synthetic-{}", access.as_str())).map_err(err)?,
        vintage: VintageRef::mint(VINTAGE).map_err(err)?,
        manifest: digest("manifest"),
        access: access.clone(),
        rights: SourceRights::public_core(digest("source"), digest("terms")),
        lineage: LineageNode {
            inputs: vec![(digest("source"), InputRole::ValueSource)],
            transform: digest("transform"),
            odbl: OdblClass::NotDerived,
        },
    })
}

fn claim(
    world: &WorldRef,
    site: SiteId,
    source: &CatalogSource,
    measurand: &str,
    repr: Representation,
    state: State,
) -> Result<Claim, String> {
    let (epistemic, source_kind) = match state {
        State::Known => (
            EpistemicStatus::KnownKnown,
            LeafEvidenceSource::AuthenticatedRegisterLog,
        ),
        State::Estimated => (
            EpistemicStatus::KnownKnown,
            LeafEvidenceSource::UncalibratedModel,
        ),
        State::Unknown => (
            EpistemicStatus::KnownUnknown(KuKind::Parametric),
            LeafEvidenceSource::DeclaredAssumption,
        ),
    };
    Claim::derive_leaf(LeafClaimInput {
        world: world.clone(),
        subject: SubjectId::Manifest(Digest32::blake3(&site.to_canonical_bytes())),
        measurand: MeasurandId::mint(measurand).map_err(err)?,
        family: MeasurandFamily::World,
        qty: QtySpec::new(
            measurand,
            "count",
            "synthetic-register",
            source.vintage.as_str(),
        ),
        support: Support::new(SupportUnit::Site(site), TemporalSupport::Instant, None),
        additivity: Additivity::Extensive { by: ExtBy::Count },
        repr,
        epistemic,
        source_kind,
        absence: None,
        uu: None,
        validity: Validity::new(at(0)?, at(86_400)?, AoaStatus::Inside, "synthetic"),
        provenance: ProvenanceNode::leaf("synthetic.formats.fixture", vec![], vec![]),
        confidentiality: ClaimConfidentiality::new(
            source.rights.clone(),
            BTreeSet::new(),
            SensitivityTier::Public,
            BTreeSet::new(),
        ),
        producer: Producer::Public {
            source: source.source.clone(),
            vintage: source.vintage.clone(),
        },
        forecast: None,
        time: TemporalStamp {
            valid: Interval::new(at(0)?, at(0)?).map_err(err)?,
            collected: Some(at(0)?),
            available: at(0)?,
            recorded: RecordRef::new("CELL-SITE", 1, at(0)?, None).map_err(err)?,
            vintage: Some(source.vintage.clone()),
        },
        determinism: DeterminismClass::Exact,
        supersedes: None,
    })
    .map_err(err)
}

/// Import `sites` into a fresh atlas and take its census at `as_of`.
fn census(
    world: &WorldRef,
    sites: &[Site<'_>],
    as_of: DcInstant,
    reads: &[(u64, &str)],
) -> Result<GapsCensus, String> {
    let mut sources = BTreeMap::new();
    for site in sites {
        sources.insert(site.access.clone(), source(&site.access)?);
    }
    let catalog = AssetbaseCatalog::new(sources.values().cloned().collect()).map_err(err)?;
    let mut claims: BTreeMap<ClaimId, Claim> = BTreeMap::new();
    let mut records = Vec::new();
    for (number, site) in (1u64..).zip(sites) {
        let id = SiteId::mint(number);
        let source = &sources[&site.access];
        let mut file = |measurand: &str, repr: Representation, state: State| {
            let claim = claim(world, id, source, measurand, repr, state)?;
            let id = claim.id();
            claims.insert(id, claim);
            Ok::<ClaimId, String>(id)
        };
        let category = |scheme: &str, code: &str| {
            Representation::Category(CodeClass::new(scheme.to_owned(), code.to_owned()))
        };
        let loc = file(
            "location",
            category("synthetic-site", &format!("site-{number}")),
            State::Known,
        )?;
        let mut attrs = BTreeMap::new();
        let mut declare = |name: &str, claim: ClaimId| {
            attrs.insert(
                name.to_owned(),
                AttributeRef {
                    claim,
                    source: source.source.clone(),
                },
            );
        };
        if let Some(code) = site.jurisdiction {
            declare(
                "jurisdiction",
                file("jurisdiction", category("jurisdiction", code), State::Known)?,
            );
        }
        for (name, state) in &site.attributes {
            let (lo, hi, kind) = match state {
                State::Estimated => (35.0, 45.0, IntervalKind::Credible { level_bps: 9_000 }),
                State::Known | State::Unknown => (40.0, 40.0, IntervalKind::Enclosure),
            };
            let repr = Representation::Interval {
                lo: Bound::Finite(lo),
                hi: Bound::Finite(hi),
                kind,
            };
            declare(name, file(name, repr, *state)?);
        }
        records.push(CoreSiteRecord {
            id,
            kind: SiteKindTag::FuneralEstablishment,
            loc,
            operator: None,
            attrs,
            source: source.source.clone(),
            source_vintage: source.vintage.clone(),
        });
    }
    let producer = Digest32::blake3(b"fdcare:formats:fmt-atlas-2:producer");
    let core = AssetbaseCore::build(records, &catalog, producer).map_err(err)?;
    let vintage = VintageRef::mint(VINTAGE).map_err(err)?;
    let mut atlas = Atlas::new(world.clone()).map_err(err)?;
    atlas
        .import_core(
            vintage.clone(),
            &core.manifest_bytes(),
            core.digest(),
            core.content(),
            &catalog,
            &claims,
        )
        .map_err(err)?;
    let reads = reads
        .iter()
        .map(|(id, name)| (SiteId::mint(*id), (*name).to_owned()))
        .collect();
    atlas.gaps_census(&vintage, as_of, &reads).map_err(err)
}

fn world(kind: WorldKind, instance: &str) -> Result<WorldRef, String> {
    Ok(WorldRef::new(
        kind,
        WorldInstance::mint(instance).map_err(err)?,
    ))
}

/// Byte offset of the `u32` row count.
fn rows_at(census: &GapsCensus) -> usize {
    let world = census.world().instance().as_str().len();
    4 + 2 + 1 + 4 + world + 32 + 32 + 4 + census.vintage().as_str().len() + 8 + 32
}

/// Offsets inside one row, relative to its first byte: state counts, access count, row end.
/// Every access state in these fixtures is one tag byte and a `u64` count.
fn row_layout(row: &GapsCell) -> (usize, usize, usize) {
    let counts =
        1 + row.jurisdiction.as_ref().map_or(0, |code| 4 + code.len()) + 4 + row.attribute.len();
    let access = counts + 9 * 8;
    (counts, access, access + 4 + 9 * row.by_access.len() + 8)
}

fn with_u64(bytes: &[u8], offset: usize, value: u64) -> Vec<u8> {
    let mut out = bytes.to_vec();
    out[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    out
}

/// Build the `FMT-ATLAS-2` golden bundle from censuses of synthetic atlases.
pub fn build_fmt_atlas_2_bundle() -> Result<FrozenFormatBundle, String> {
    use AccessState::{
        BulkDownload, NotCollected, OperatorControlled, PublicIndividualDocument, PublicOnRequest,
        UnknownAvailability,
    };
    let sim = world(WorldKind::Sim, "synthetic-atlas")?;
    let site = |jurisdiction, access, attributes| Site {
        jurisdiction,
        access,
        attributes,
    };

    let minimal = census(&sim, &[site(None, BulkDownload, vec![])], at(0)?, &[])?;
    let typical = census(
        &sim,
        &[
            site(
                Some("US-TX"),
                BulkDownload,
                vec![("capacity", State::Known), ("acres", State::Unknown)],
            ),
            site(
                Some("US-TX"),
                PublicOnRequest,
                vec![("capacity", State::Unknown)],
            ),
            site(
                Some("US-TX"),
                OperatorControlled,
                vec![("capacity", State::Estimated)],
            ),
            site(
                Some("CA-ON"),
                PublicOnRequest,
                vec![("capacity", State::Unknown)],
            ),
            site(None, OperatorControlled, vec![("capacity", State::Unknown)]),
        ],
        at(3_600)?,
        &[(2, "capacity"), (1, "capacity"), (5, "capacity")],
    )?;
    let long_attribute = "a".repeat(128);
    let long_jurisdiction = "J".repeat(64);
    let widest: Vec<Site<'_>> = [
        BulkDownload,
        PublicIndividualDocument,
        PublicOnRequest,
        OperatorControlled,
        NotCollected,
        UnknownAvailability,
    ]
    .into_iter()
    .map(|access| {
        site(
            Some(&long_jurisdiction),
            access,
            vec![(long_attribute.as_str(), State::Unknown)],
        )
    })
    .collect();
    let boundary = census(
        &world(WorldKind::Shadow, &"w".repeat(MAX_ID_STR_LEN))?,
        &widest,
        at(0)?,
        &[(6, long_attribute.as_str())],
    )?;
    // Every claim has expired, so the jurisdiction is no longer evidenced and nothing is known.
    let expired = census(
        &world(WorldKind::Replay, "r")?,
        &[site(
            Some("US-TX"),
            BulkDownload,
            vec![("capacity", State::Known)],
        )],
        DcInstant::from_micros(i64::MAX),
        &[(1, "capacity")],
    )?;

    let good = typical.canonical_bytes();
    let count_at = rows_at(&typical);
    let mut starts = vec![count_at + 4];
    for row in typical.rows() {
        starts.push(starts[starts.len() - 1] + row_layout(row).2);
    }
    if starts.last() != Some(&good.len()) {
        return Err("FMT-ATLAS-2 golden layout does not match the encoder".to_owned());
    }
    let mixed = typical
        .rows()
        .iter()
        .position(|row| row.by_access.len() == 2 && row.decision_linked == 1)
        .ok_or("the typical census has no row with two access states")?;
    let (counts, access, end) = row_layout(&typical.rows()[mixed]);
    let start = starts[mixed];
    let edited = |offset: usize, value: u8| {
        let mut out = good.clone();
        out[offset] = value;
        out
    };

    let mut trailing = good.clone();
    trailing.push(0);
    let mut length_bomb = good.clone();
    length_bomb[count_at..count_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut zero_core = good.clone();
    let core_at = 4 + 2 + 1 + 4 + typical.world().instance().as_str().len();
    zero_core[core_at..core_at + 32].fill(0);
    let mut unsorted_rows = good[..starts[0]].to_vec();
    unsorted_rows.extend_from_slice(&good[starts[1]..starts[2]]);
    unsorted_rows.extend_from_slice(&good[starts[0]..starts[1]]);
    unsorted_rows.extend_from_slice(&good[starts[2]..]);
    let mut unsorted_access = good.clone();
    let first = start + access + 4;
    unsorted_access[first..first + 18].rotate_left(9);
    let unknown = typical.rows()[mixed].counts.unknown;
    let linked = typical.rows()[mixed].counts.total() + 1;

    let vectors = vec![
        FormatGoldenVector::valid(
            "minimal",
            FormatVectorKind::Minimal,
            minimal.canonical_bytes(),
            "one site that declares no attribute: zero rows",
        ),
        FormatGoldenVector::valid(
            "typical",
            FormatVectorKind::Typical,
            good.clone(),
            "five sites, two jurisdictions and one without evidence, three access states, three decision reads",
        ),
        FormatGoldenVector::valid(
            "boundary",
            FormatVectorKind::Boundary,
            boundary.canonical_bytes(),
            "Shadow world, 256-byte world id, 64-byte jurisdiction, 128-byte attribute, all six public access states in one row",
        ),
        FormatGoldenVector::valid(
            "boundary_expired",
            FormatVectorKind::Boundary,
            expired.canonical_bytes(),
            "Replay world read at i64::MAX microseconds: the known value is stale and the jurisdiction unevidenced",
        ),
        FormatGoldenVector::malformed("malformed_bad_magic", edited(0, b'X'), "bad magic"),
        FormatGoldenVector::malformed(
            "malformed_version_0",
            edited(4, 0),
            "there is no version 0 to read",
        ),
        FormatGoldenVector::malformed(
            "malformed_unknown_version",
            edited(4, 2),
            "unknown version N+1",
        ),
        FormatGoldenVector::malformed(
            "malformed_real_world",
            edited(6, 3),
            "a census never names the closed Real lane",
        ),
        FormatGoldenVector::malformed(
            "malformed_truncated",
            good[..good.len() - 1].to_vec(),
            "one byte short",
        ),
        FormatGoldenVector::malformed("malformed_trailing_byte", trailing, "trailing byte"),
        FormatGoldenVector::malformed(
            "malformed_count_bomb",
            length_bomb,
            "u32::MAX rows refused before allocation",
        ),
        FormatGoldenVector::malformed(
            "malformed_zero_core_digest",
            zero_core,
            "no core artifact named",
        ),
        FormatGoldenVector::malformed(
            "malformed_reordered_rows",
            unsorted_rows,
            "rows out of (jurisdiction, attribute) order",
        ),
        FormatGoldenVector::malformed(
            "malformed_reordered_access",
            unsorted_access,
            "access states out of order",
        ),
        FormatGoldenVector::malformed(
            "malformed_access_tag",
            edited(first, 9),
            "unknown AccessState tag 9",
        ),
        FormatGoldenVector::malformed(
            "malformed_nonconserving_counts",
            with_u64(&good, start + counts + 16, unknown + 1),
            "one more unknown cell than the access counts hold",
        ),
        FormatGoldenVector::malformed(
            "malformed_excess_decision_links",
            with_u64(&good, start + end - 8, linked),
            "more decision-linked cells than cells",
        ),
    ];
    let bundle = FrozenFormatBundle::new(
        "FMT-ATLAS-2",
        "§13.4",
        "BD-044",
        FMT_ATLAS_2_VERSION,
        None,
        "binary",
        "fdcare-world",
        "fdcare_world::atlas",
        Some("fuzz:fmt-atlas-2"),
        "GapsCensus(magic=FDAG,version:u16le,world:(kind:u8 0..=2,instance:text),core:32,catalog:32,vintage:text,as_of_us:i64le,decision_reads:32,rows:u32le,row*=(jurisdiction:u8 0|1+text<=64,attribute:text<=128,states:u64le*9=known|estimated|unknown|conflicted|stale|not_observable|redacted|indeterminate|not_applicable,access:u32le*(AccessState,count:u64le) asc,decision_linked:u64le) asc by jurisdiction,attribute;sum(access)=total-known;text=u32le length+utf8;no trailing bytes)",
        vectors,
    );
    verify_bundle_live(&bundle)?;
    Ok(bundle)
}

/// Magic bytes that seed `fuzz:fmt-atlas-2`.
pub(super) const MAGIC: [u8; 4] = *FMT_ATLAS_2_MAGIC;

/// The production structural decoder.
pub(super) fn decode(bytes: &[u8]) -> Result<(), String> {
    GapsCensus::decode(bytes).map(|_| ()).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_typical_golden_counts_what_its_five_sites_hold() {
        let bundle = build_fmt_atlas_2_bundle().expect("bundle");
        let typical = bundle
            .vectors
            .iter()
            .find(|v| v.name == "typical")
            .expect("typical");
        let census = GapsCensus::decode(&typical.bytes).expect("decode");
        let rows: Vec<_> = census
            .rows()
            .iter()
            .map(|row| {
                (
                    row.jurisdiction.as_deref(),
                    row.attribute.as_str(),
                    [row.counts.known, row.counts.estimated, row.counts.unknown],
                    row.decision_linked,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (None, "capacity", [0, 0, 1], 1),
                (Some("CA-ON"), "capacity", [0, 0, 1], 0),
                (Some("CA-ON"), "jurisdiction", [1, 0, 0], 0),
                (Some("US-TX"), "acres", [0, 0, 1], 0),
                (Some("US-TX"), "capacity", [1, 1, 1], 1),
                (Some("US-TX"), "jurisdiction", [3, 0, 0], 0),
            ]
        );
        let expired = bundle
            .vectors
            .iter()
            .find(|v| v.name == "boundary_expired")
            .expect("expired");
        let census = GapsCensus::decode(&expired.bytes).expect("decode");
        assert!(census.rows().iter().all(|row| {
            row.jurisdiction.is_none() && row.counts.known == 0 && row.counts.stale == 1
        }));
    }
}
