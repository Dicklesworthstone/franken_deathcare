//! Integration, golden, and deterministic property tests for `BD-305`:
//! `fdcare-core::{ids, count}` (`unit:fdcare-core::ids`, `golden:count-cell`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.

#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use fdcare_core::count::{
    CountCell, CountError, CountLane, FMT_SUPP_CELL_MAGIC, FMT_SUPP_CELL_VERSION,
    WONDER_SUPPRESSED_HI, WONDER_SUPPRESSED_LO,
};
use fdcare_core::ids::{
    encode_canonical_anchor_bytes, validate_decedent_key_bridge, validate_key_space_join,
    AnchorEntry, AnchorRef, AssignmentRecordRef, BenefitClaimId, BgId, BindTarget, CalibRecordId,
    CaseId, CatchmentDefId, CbsaId, CdUid, ClaimId, ClusterId, CmaId, CohortKey, ContractId,
    Country, CustodyLegId, DaId, DecisionCardId, Digest32, DiscrepancyId, DrawId, EditionId,
    EntityId, EstimatorRef, FamilyDigest, Fips, ForecastId, IdError, InterlockId, IssuerId,
    KeySpace, MarketDefId, MeasurandId, MixRuleId, ModelFamilyId, ModuleRef, ObjectionId,
    OccurrenceId, OperatorId, OriginId, PeriodId, PhaseBinding, PolicyRef, PriceListDigest,
    ProjectionPolicyId, ProtectedLabel, ProtocolId, ProvCode, PublishedDocId, RealizationSpaceId,
    RegisterRef, RemainsUnitId, ResourceId, RightId, RoleId, RuleRef, ScenarioId, SectionId,
    SensorId, SessionId, Sha256, SiteCalendarId, SiteId, SourceId, SpaceId, StateCode,
    SubjectCardinality, SubjectId, SubjectKind, SubjectMembers, SubjectScope, SubjectSpec,
    SubjectViolationKind, TagDigest, TenantDecedentKey, TenantId, TenantPartyKey, ToolRef,
    TransferId, TransferReceipt, TransferReceiptError, TrialDesignId, TrustId, UnitHandoff,
    VintageRef, VintageSplitId, WorldDecedentKey, WorldInstance, WorldKind, WorldRef,
};

fn log_path() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(&manifest_dir);
    workspace_root
        .join("target")
        .join("test-logs")
        .join("bd305-ids-count.jsonl")
}

fn append_test_log(test_name: &str, status: &str, digest_hex: &str, detail: &str) -> PathBuf {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(
            file,
            "{{\"bead\":\"fdc-program-upi.1.28\",\"test\":\"{test_name}\",\"status\":\"{status}\",\"digest\":\"{digest_hex}\",\"detail\":\"{detail}\"}}"
        );
    }
    path
}

/// Minimal deterministic SplitMix64 PRNG for std-only property testing (zero external deps).
struct SplitMix64(u64);

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn shuffle<T>(&mut self, slice: &mut [T]) {
        let n = slice.len();
        if n <= 1 {
            return;
        }
        for i in (1..n).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            slice.swap(i, j);
        }
    }
}

#[test]
fn golden_anchor_ref_and_count_cell_vectors() {
    let lp = log_path();

    // 1. AnchorRef golden matching b3sum over canonical FMT-ANCHOR-1 bytes.
    let mut d1 = [0u8; 32];
    let mut d2 = [0u8; 32];
    for i in 0..32 {
        d1[i] = i as u8;
        d2[i] = (i + 32) as u8;
    }
    let entries = vec![
        AnchorEntry::new("CELL-CUSTODY", 42, Digest32::from_bytes(d1)).expect("entry 1"),
        AnchorEntry::new("CELL-CLAIM", 118, Digest32::from_bytes(d2)).expect("entry 2"),
    ];
    let anchor_bytes = encode_canonical_anchor_bytes(&entries).expect("encode anchor");
    let anchor_ref = AnchorRef::from_anchor_entries(&entries).expect("anchor ref");
    let anchor_hex = anchor_ref.as_digest().to_hex();
    assert_eq!(
        anchor_ref,
        AnchorRef::from_canonical_anchor_bytes(&anchor_bytes),
        "AnchorRef mismatch (log: {})",
        lp.display()
    );
    assert_eq!(
        anchor_hex,
        "1f41cf2968f62eef47295bda6f62f6f7b7bb72fffb60c34810409e6e4b60b3ea",
        "AnchorRef golden digest drift (log: {})",
        lp.display()
    );
    append_test_log("golden_anchor_ref", "pass", &anchor_hex, "len=120");

    // 2. golden:count-cell canonical bytes and digests matching b3sum.
    assert_eq!(WONDER_SUPPRESSED_LO, 0);
    assert_eq!(WONDER_SUPPRESSED_HI, 9);
    assert_eq!(FMT_SUPP_CELL_MAGIC, *b"FDSC");
    assert_eq!(FMT_SUPP_CELL_VERSION, 1);

    let cases: &[(&str, CountCell, &[u8], &str)] = &[
        (
            "Observed(0)",
            CountCell::observed(0),
            &[
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            "03171d01d4318d4e02c23e62248d1e9701fda285ccd8bf1501825b9885e09613",
        ),
        (
            "Observed(u64::MAX)",
            CountCell::observed(u64::MAX),
            &[
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff, 0xff,
            ],
            "458f23003891b156f156fb0240782f6a7c082a328d2643dedc7059c9c42f548d",
        ),
        (
            "Suppressed{0,9}",
            CountCell::wonder_suppressed(),
            &[
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0,
                0, 0, 0,
            ],
            "6085275ab6770973ee1929ba2d9200e17e074e57be566d2a215a1feb39e7a95d",
        ),
        (
            "MissingShutdown",
            CountCell::MissingShutdown,
            &[0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x02],
            "950741bf7f129d779c5f492f00d87a5e320ff9951e23debdfc5a799f630d1d4a",
        ),
    ];

    for &(label, cell, expected_bytes, expected_b3) in cases {
        let encoded = cell.to_canonical_bytes().expect("encode");
        let digest_hex = cell.canonical_digest().expect("digest").to_hex();
        assert_eq!(
            encoded.as_slice(),
            expected_bytes,
            "golden bytes mismatch for {label} (log: {})",
            lp.display()
        );
        assert_eq!(
            digest_hex,
            expected_b3,
            "golden digest mismatch for {label} (log: {})",
            lp.display()
        );
        let decoded = CountCell::from_canonical_bytes_for_lane(&encoded, CountLane::Wonder)
            .expect("decode wonder");
        assert_eq!(decoded, cell);
        append_test_log("golden_count_cell", "pass", &digest_hex, label);
    }
}

#[test]
fn round_trip_every_section_7_4_and_9_4_identifier() {
    let d = Digest32::blake3(b"bd305-all-ids");
    let sha = Sha256::from_bytes(*d.as_bytes());
    assert_eq!(Sha256::from_hex(&sha.to_hex()).expect("sha hex"), sha);
    assert_eq!(Digest32::from_hex(&d.to_hex()).expect("b3 hex"), d);

    macro_rules! check_slug {
        ($ty:ty, $val:expr) => {{
            let id = <$ty>::mint($val).expect(stringify!($ty));
            assert_eq!(id.as_str(), $val);
            let bytes = id.to_canonical_bytes();
            let rt = <$ty>::from_canonical_bytes(&bytes).expect(stringify!($ty));
            assert_eq!(rt, id);
            assert!(<$ty>::mint("").is_err(), "{} accepted empty", stringify!($ty));
        }};
    }

    macro_rules! check_u64 {
        ($ty:ty, $val:expr) => {{
            let id = <$ty>::mint($val);
            assert_eq!(id.as_u64(), $val);
            let bytes = id.to_canonical_bytes();
            let rt = <$ty>::from_canonical_bytes(&bytes).expect(stringify!($ty));
            assert_eq!(rt, id);
        }};
    }

    macro_rules! check_digest {
        ($ty:ty) => {{
            let id = <$ty>::from_digest(d);
            assert_eq!(id.as_digest(), d);
            let bytes = id.to_canonical_bytes();
            let rt = <$ty>::from_canonical_bytes(&bytes).expect(stringify!($ty));
            assert_eq!(rt, id);
        }};
    }

    // Complete §7.4 list
    check_digest!(ClaimId);
    check_digest!(AnchorRef);
    check_slug!(MeasurandId, "deaths.all_cause");
    check_slug!(ScenarioId, "SCEN-RETORT-01");
    check_slug!(TrialDesignId, "TRIAL-REC-01");
    check_slug!(AssignmentRecordRef, "ASSIGN-0001");
    check_slug!(EditionId, "US-TX-2026-SYNTH");
    check_slug!(RuleRef, "TX-FIN-154.253");
    check_slug!(ForecastId, "FCST-2026-W48");
    check_slug!(PolicyRef, "POL-CORE-01");
    check_slug!(ModelFamilyId, "MOD-CHAIN-LADDER");
    check_slug!(VintageRef, "VINT-2026-11-29");
    check_slug!(SourceId, "CDC-WONDER-PROV");
    check_slug!(SessionId, "SESS-001");
    check_slug!(RoleId, "LICENSED-DIRECTOR");
    check_slug!(CalibRecordId, "CALIB-001");
    check_slug!(EstimatorRef, "EST-ITT-01");
    check_slug!(ModuleRef, "fdcare-law::kernel");
    check_slug!(ProjectionPolicyId, "PROJ-BASE-01");
    check_slug!(ProtocolId, "PROTO-ELICIT-01");
    check_slug!(RealizationSpaceId, "SPACE-SIM-64");
    check_slug!(RegisterRef, "CELL-CUSTODY");
    check_slug!(SensorId, "COOLER-01");
    check_slug!(ToolRef, "EXTRACT-EX991-V1");
    check_slug!(VintageSplitId, "SPLIT-2024Q4");
    check_slug!(WorldInstance, "W-0001");
    check_slug!(TenantId, "T-TX-001");
    check_slug!(EntityId, "CORP-001");

    // WorldRef round-trip
    for kind in [WorldKind::Sim, WorldKind::Replay, WorldKind::Shadow, WorldKind::Real] {
        let wr = WorldRef::new(kind, WorldInstance::mint("W-TEST").expect("wi"));
        assert_eq!(
            WorldRef::from_canonical_bytes(&wr.to_canonical_bytes()).expect("wr"),
            wr
        );
    }

    // Complete §9.4 numeric/digest/slug IDs
    check_u64!(SiteId, 1001);
    check_u64!(OriginId, 2002);
    check_u64!(SectionId, 3);
    check_u64!(RemainsUnitId, 4004);
    check_u64!(CaseId, 5005);
    check_u64!(ContractId, 6006);
    check_u64!(TrustId, 7007);
    check_u64!(RightId, 8008);
    check_u64!(ObjectionId, 9009);
    check_u64!(DiscrepancyId, 1010);
    check_u64!(InterlockId, 1111);
    check_u64!(TransferId, 1212);
    check_u64!(OccurrenceId, 1313);
    check_u64!(CustodyLegId, 1414);
    check_u64!(OperatorId, 1515);
    check_u64!(ResourceId, 1616);
    check_u64!(ClusterId, 1717);
    check_u64!(DecisionCardId, 1818);
    check_u64!(BenefitClaimId, 1919);
    check_u64!(DrawId, 2020);

    check_digest!(TagDigest);
    check_digest!(FamilyDigest);
    check_digest!(PriceListDigest);
    check_digest!(CatchmentDefId);
    check_digest!(MarketDefId);
    check_digest!(PublishedDocId);

    check_slug!(BgId, "482011000001");
    check_slug!(DaId, "35200001");
    check_slug!(Fips, "48201");
    check_slug!(CdUid, "3520");
    check_slug!(CbsaId, "26420");
    check_slug!(CmaId, "535");
    check_slug!(StateCode, "US-TX");
    check_slug!(ProvCode, "CA-ON");
    check_slug!(SiteCalendarId, "CAL-TX-HOUSTON");
    check_slug!(IssuerId, "CIK-0000089089");
    check_slug!(PeriodId, "FY2025");
    check_slug!(CohortKey, "COHORT-2025-Q1");
    check_slug!(MixRuleId, "MIX-CREM-RATE");

    for c in [Country::Us, Country::Ca] {
        let mut buf = Vec::new();
        c.encode_canonical(&mut buf);
        let (rt, rest) = Country::decode_canonical(&buf).expect("country");
        assert_eq!(rt, c);
        assert!(rest.is_empty());
    }

    let space = SpaceId::new(SiteId::mint(1001), SectionId::mint(3), 77);
    assert_eq!(
        SpaceId::from_canonical_bytes(&space.to_canonical_bytes()).expect("space"),
        space
    );

    // Distinct domain separation between decedent, party, and sealer world keys even with same salt+nonce.
    let salt = [0xAAu8; 32];
    let nonce = [0xBBu8; 32];
    let tdk = TenantDecedentKey::derive_from_salt_and_nonce(&salt, &nonce);
    let tpk = TenantPartyKey::derive_from_salt_and_nonce(&salt, &nonce);
    let wdk = WorldDecedentKey::sealer_derive(&salt, &nonce);
    assert_ne!(tdk.as_digest(), tpk.as_digest());
    assert_ne!(tdk.as_digest(), wdk.sealer_digest());
    assert_ne!(tpk.as_digest(), wdk.sealer_digest());
    assert!(tdk.requires_protected_label());
    assert!(tpk.requires_protected_label());

    append_test_log("round_trip_all_ids", "pass", &d.to_hex(), "all_s7_4_s9_4_ok");
}

#[test]
fn property_set_subject_digests_permutation_invariant() {
    let mut rng = SplitMix64::new(0xBD30_5001);
    let base_units: Vec<RemainsUnitId> = (1..=12).map(RemainsUnitId::mint).collect();
    let expected = SubjectId::units_from_members(&base_units).expect("base units");
    let expected_batch = SubjectId::batch_from_members(&base_units).expect("base batch");
    assert_ne!(expected.set_digest(), expected_batch.set_digest());

    for _ in 0..500 {
        let mut perm = base_units.clone();
        rng.shuffle(&mut perm);
        let got_units = SubjectId::units_from_members(&perm).expect("perm units");
        let got_batch = SubjectId::batch_from_members(&perm).expect("perm batch");
        assert_eq!(got_units, expected);
        assert_eq!(got_batch, expected_batch);
    }

    let binding = PhaseBinding {
        authorization: BindTarget::SubjectAndMembers,
        performance: BindTarget::SubjectMembersAndPacket,
        observation: BindTarget::SubjectAndMembers,
    };
    let transfer_via = TransferId::mint(77);
    let spec = SubjectSpec {
        kind: SubjectKind::Units,
        cardinality: SubjectCardinality::ExactSet { max: 12 },
        scope: SubjectScope::TenantPair { via: transfer_via },
        binding,
    };
    let mut reversed = base_units;
    reversed.reverse();
    assert!(spec
        .validate(
            &expected,
            Some(&SubjectMembers::Units(reversed)),
            &SubjectScope::TenantPair { via: transfer_via },
        )
        .is_ok());

    // Wrong TransferId in TenantPair scope refuses 341.
    let err = spec
        .validate(
            &expected,
            Some(&SubjectMembers::Units((1..=12).map(RemainsUnitId::mint).collect())),
            &SubjectScope::TenantPair {
                via: TransferId::mint(78),
            },
        )
        .expect_err("wrong transfer scope");
    assert_eq!(err.refusal_code(), Some(341));
    assert!(matches!(
        err,
        IdError::SubjectSpecViolation {
            kind: SubjectViolationKind::ScopeMismatch,
            ..
        }
    ));

    append_test_log(
        "property_set_subject_permutations",
        "pass",
        &expected.set_digest().expect("digest").to_hex(),
        "trials=500",
    );
}

#[test]
fn property_count_cell_interval_arithmetic_and_codec_bijection() {
    let mut rng = SplitMix64::new(0xBD30_5002);

    for _ in 0..500 {
        let n = (rng.next_u64() as usize % 8) + 1;
        let mut cells = Vec::with_capacity(n);
        for _ in 0..n {
            let pick = rng.next_u64() % 10;
            let cell = match pick {
                0..=5 => CountCell::observed(rng.next_u64() % 10_000),
                6..=8 => CountCell::wonder_suppressed(),
                _ => CountCell::MissingShutdown,
            };
            // Exact canonical round-trip per cell
            let bytes = cell.to_canonical_bytes().expect("encode");
            let decoded = CountCell::from_canonical_bytes_for_lane(&bytes, CountLane::Wonder)
                .expect("decode wonder");
            assert_eq!(decoded, cell);
            cells.push(cell);
        }

        let sum_fwd = CountCell::checked_sum(cells.iter().copied()).expect("sum fwd");
        let mut rev = cells.clone();
        rev.reverse();
        let sum_rev = CountCell::checked_sum(rev.iter().copied()).expect("sum rev");
        assert_eq!(sum_fwd, sum_rev, "CountCell addition must be commutative/associative");

        if cells.contains(&CountCell::MissingShutdown) {
            assert_eq!(sum_fwd, CountCell::MissingShutdown);
        } else if cells
            .iter()
            .any(|c| matches!(c, CountCell::Suppressed { .. }))
        {
            match sum_fwd {
                CountCell::Suppressed { lo, hi } => assert!(lo <= hi),
                other => panic!("expected Suppressed interval sum, got {other:?}"),
            }
        } else {
            assert!(matches!(sum_fwd, CountCell::Observed(_)));
        }

        // Sum also round-trips under General lane.
        let sum_bytes = sum_fwd.to_canonical_bytes().expect("encode sum");
        assert_eq!(
            CountCell::from_canonical_bytes(&sum_bytes).expect("decode sum"),
            sum_fwd
        );
    }

    // Explicit regression: multi-unit TransferReceipt duplicate leg rejection & 246 key-space check.
    let h1 = UnitHandoff::new(
        RemainsUnitId::mint(1),
        RemainsUnitId::mint(101),
        TagDigest::from_digest(Digest32::blake3(b"out-1")),
        TagDigest::from_digest(Digest32::blake3(b"in-1")),
        CustodyLegId::mint(10),
        CustodyLegId::mint(11),
    )
    .expect("h1");
    let h2_dup_leg = UnitHandoff::new(
        RemainsUnitId::mint(2),
        RemainsUnitId::mint(102),
        TagDigest::from_digest(Digest32::blake3(b"out-2")),
        TagDigest::from_digest(Digest32::blake3(b"in-2")),
        CustodyLegId::mint(11), // collides with h1.receive!
        CustodyLegId::mint(12),
    )
    .expect("h2");
    let k1 = TenantDecedentKey::derive_from_salt_and_nonce(&[1u8; 32], &[1u8; 32]);
    let k2 = TenantDecedentKey::derive_from_salt_and_nonce(&[2u8; 32], &[2u8; 32]);
    let dup_leg_err = TransferReceipt::new(
        TransferId::mint(9),
        OccurrenceId::mint(9),
        OperatorId::mint(1),
        OperatorId::mint(2),
        k1,
        k2,
        vec![h1, h2_dup_leg],
    )
    .expect_err("duplicate leg across handoffs");
    assert!(matches!(
        dup_leg_err,
        IdError::TransferReceiptInvalid {
            reason: TransferReceiptError::DuplicateCustodyLeg { .. }
        }
    ));

    let t1 = TenantId::mint("T-1").expect("t1");
    let t2 = TenantId::mint("T-2").expect("t2");
    assert_eq!(
        validate_decedent_key_bridge(&t1, k1, &t2, k2, None)
            .expect_err("missing bridge")
            .refusal_code(),
        Some(246)
    );
    assert_eq!(
        validate_key_space_join(&KeySpace::AtlasOpaque, &KeySpace::RegisterId, None)
            .expect_err("atlas vs register")
            .refusal_code(),
        Some(246)
    );

    // WONDER invalid bounds check returns refusal 255 exit 7.
    let err = CountCell::suppressed_for_lane(0, 10, CountLane::Wonder).expect_err("hi=10");
    assert_eq!(err.refusal_code(), Some(255));
    assert_eq!(err.exit_code(), Some(7));
    assert!(matches!(err, CountError::WonderSuppressionViolation { .. }));

    append_test_log(
        "property_count_cell_and_guards",
        "pass",
        &CountCell::wonder_suppressed()
            .canonical_digest()
            .expect("d")
            .to_hex(),
        "trials=500",
    );
}
