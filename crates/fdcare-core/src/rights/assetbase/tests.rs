use super::*;

fn source(id: &str, odbl: bool) -> CatalogSource {
    let lineage = LineageNode {
        inputs: vec![(Digest32::blake3(id.as_bytes()), InputRole::ValueSource)],
        transform: Digest32::blake3(b"synthetic-assetbase-test-source"),
        odbl: if odbl {
            OdblClass::DerivativeDatabase
        } else {
            OdblClass::NotDerived
        },
    };
    let terms = Digest32::blake3(b"synthetic-terms");
    CatalogSource {
        source: SourceId::mint(id).unwrap(),
        vintage: VintageRef::mint("synthetic-v1").unwrap(),
        manifest: Digest32::blake3(format!("manifest:{id}").as_bytes()),
        access: AccessState::OperatorControlled,
        rights: if odbl {
            SourceRights::odbl_t1_sa(
                lineage.digest(),
                terms,
                Digest32::blake3(b"synthetic-attribution"),
            )
        } else {
            SourceRights::public_core(lineage.digest(), terms)
        },
        lineage,
    }
}

#[test]
fn public_catalog_rejects_thc_even_if_the_submitted_rights_are_rehashed() {
    let mut thc = source("4.14", false);
    assert_eq!(AssetbaseCatalog::new(vec![thc.clone()]).unwrap_err().code(), 260);
    thc.rights = thc.rights.for_source("4.14");
    assert_eq!(AssetbaseCatalog::new(vec![thc]).unwrap_err().code(), 260);
    assert!(AssetbaseCatalog::new(vec![source("4.16", false)]).is_ok());
}

fn catalog() -> AssetbaseCatalog {
    AssetbaseCatalog::new(vec![
        source("source-core", false),
        source("source-geometry", true),
    ])
    .unwrap()
}

fn site(id: u64) -> CoreSiteRecord {
    let source = SourceId::mint("source-core").unwrap();
    CoreSiteRecord {
        id: SiteId::mint(id),
        kind: SiteKindTag::Cemetery,
        loc: ClaimId::from_digest(Digest32::blake3(format!("location-{id}").as_bytes())),
        operator: None,
        attrs: BTreeMap::from([(
            "capacity".to_owned(),
            AttributeRef {
                claim: ClaimId::from_digest(Digest32::blake3(format!("capacity-{id}").as_bytes())),
                source: source.clone(),
            },
        )]),
        source,
        source_vintage: VintageRef::mint("synthetic-v1").unwrap(),
    }
}

fn producer() -> Digest32 {
    Digest32::blake3(b"synthetic-assetbase-producer")
}

fn geometry() -> OdblGeom {
    OdblGeom {
        source: SourceId::mint("source-geometry").unwrap(),
        source_vintage: VintageRef::mint("synthetic-v1").unwrap(),
        feature: OsmFeatureKind::Way,
        osm_id: 123,
        latitude_e7: 453_000_000,
        longitude_e7: -750_000_000,
    }
}

#[test]
fn core_round_trip_uses_real_csv_and_is_independent_of_input_order() {
    let catalog = catalog();
    let mut combination = site(2);
    combination.kind = SiteKindTag::Combination(BTreeSet::from([
        SiteKindTag::FuneralEstablishment,
        SiteKindTag::Crematory,
    ]));
    combination.operator = Some(ClaimId::from_digest(Digest32::blake3(b"operator-claim")));
    let first =
        AssetbaseCore::build(vec![combination.clone(), site(1)], &catalog, producer()).unwrap();
    let second = AssetbaseCore::build(vec![site(1), combination], &catalog, producer()).unwrap();
    assert_eq!(first, second);
    let reopened = AssetbaseCore::open(
        &first.manifest_bytes(),
        first.digest(),
        first.content(),
        &catalog,
    )
    .unwrap();
    assert_eq!(reopened, first);
    assert_eq!(first.sites()[0].id, SiteId::mint(1));
    assert_eq!(
        first.contract().manifests,
        vec![
            catalog
                .source(&SourceId::mint("source-core").unwrap())
                .unwrap()
                .manifest
        ]
    );
    assert_eq!(first.contract().status, VerificationStatus::SourceInspected);
    assert!(first.content().starts_with(CORE_HEADER.as_bytes()));
    assert!(!String::from_utf8_lossy(first.content()).contains("osm_id"));
}

#[test]
fn manifest_content_and_catalog_substitution_all_refuse_235() {
    let catalog = catalog();
    let artifact = AssetbaseCore::build(vec![site(1)], &catalog, producer()).unwrap();
    let mut content = artifact.content().to_vec();
    content[0] = b'R';
    assert_eq!(
        AssetbaseCore::open(
            &artifact.manifest_bytes(),
            artifact.digest(),
            &content,
            &catalog
        )
        .unwrap_err()
        .code(),
        235
    );
    assert_eq!(
        AssetbaseCore::open(
            &artifact.manifest_bytes(),
            Digest32::blake3(b"wrong"),
            artifact.content(),
            &catalog
        )
        .unwrap_err()
        .code(),
        235
    );
    let mut changed = source("source-core", false);
    changed.access = AccessState::PublicOnRequest;
    let altered = AssetbaseCatalog::new(vec![changed, source("source-geometry", true)]).unwrap();
    assert_eq!(
        AssetbaseCore::open(
            &artifact.manifest_bytes(),
            artifact.digest(),
            artifact.content(),
            &altered
        )
        .unwrap_err()
        .code(),
        235
    );
    let error = digest_mismatch();
    assert_eq!(error.refusal_code(), 235);
    assert_eq!(error.exit_code(), 8);
}

#[test]
fn unknown_versions_duplicate_manifest_keys_and_noncanonical_rows_are_refused() {
    let catalog = catalog();
    let artifact = AssetbaseCore::build(vec![site(1)], &catalog, producer()).unwrap();
    let raw = String::from_utf8(artifact.manifest_bytes()).unwrap();
    for altered in [
        raw.replace("\"version\":1", "\"version\":0"),
        raw.replace("\"version\":1", "\"version\":2"),
        raw.replace("\"version\":1", "\"version\":1,\"version\":1"),
        raw.replace("\"row_count\":1", "\"row_count\":2"),
    ] {
        assert_eq!(
            AssetbaseCore::open(
                altered.as_bytes(),
                Digest32::blake3(altered.as_bytes()),
                artifact.content(),
                &catalog
            )
            .unwrap_err()
            .code(),
            251
        );
    }
    let content = String::from_utf8(artifact.content().to_vec())
        .unwrap()
        .replace("SiteId:1", "SiteId:01");
    assert!(codec::decode_core(content.as_bytes(), &catalog).is_err());
}

#[test]
fn core_lint_and_structural_provenance_block_osm_leaks() {
    for value in [
        "osm_id",
        "OSM:ID",
        "osm-id",
        "node/123",
        "way/98",
        "relation/7",
    ] {
        assert_eq!(
            lint_core_artifact(value.as_bytes()).unwrap_err().code(),
            254
        );
    }
    for value in ["geometry_source=OpenStreetMap", "ODbL", "osrm"] {
        assert_eq!(
            lint_core_artifact(value.as_bytes()).unwrap_err().code(),
            253
        );
    }
    let catalog = catalog();
    let mut contaminated = site(1);
    contaminated
        .attrs
        .insert("osm_id".to_owned(), contaminated.attrs["capacity"].clone());
    assert_eq!(
        AssetbaseCore::build(vec![contaminated], &catalog, producer())
            .unwrap_err()
            .code(),
        254
    );
    let mut contaminated = site(1);
    contaminated.attrs.get_mut("capacity").unwrap().source =
        SourceId::mint("source-geometry").unwrap();
    assert_eq!(
        AssetbaseCore::build(vec![contaminated], &catalog, producer())
            .unwrap_err()
            .code(),
        253
    );
    let mut bad_source = source("source-core", false);
    bad_source.lineage.odbl = OdblClass::DerivativeDatabase;
    bad_source.rights.lineage = bad_source.lineage.digest();
    let tainted = AssetbaseCatalog::new(vec![bad_source]).unwrap();
    assert_eq!(
        AssetbaseCore::build(vec![site(1)], &tainted, producer())
            .unwrap_err()
            .code(),
        253
    );
}

#[test]
fn opaque_key_substitution_does_not_remove_upstream_odbl_lineage() {
    let odbl = source("source-geometry", true);
    let mut core = source("source-core", false);
    core.lineage.inputs = vec![(odbl.manifest, InputRole::Selection)];
    core.rights.lineage = core.lineage.digest();
    let catalog = AssetbaseCatalog::new(vec![core, odbl]).unwrap();
    assert_eq!(
        AssetbaseCore::build(vec![site(1)], &catalog, producer())
            .unwrap_err()
            .code(),
        253
    );
}

#[test]
fn catalog_binds_source_origin_access_and_rights_without_defaulting() {
    let original = source("source-core", false);
    let first = AssetbaseCatalog::new(vec![original.clone()]).unwrap();
    assert_eq!(
        first.source(&original.source).unwrap().access,
        AccessState::OperatorControlled
    );
    let mut changed = original.clone();
    changed.rights.lineage = Digest32::blake3(b"unrelated-origin");
    assert_eq!(
        AssetbaseCatalog::new(vec![changed]).unwrap_err().code(),
        235
    );
    let mut changed = original.clone();
    changed.rights.terms = TermsStatus::Unconfirmed;
    assert_eq!(
        AssetbaseCatalog::new(vec![changed]).unwrap_err().code(),
        260
    );
    let mut changed = original.clone();
    changed.access = AccessState::Forbidden {
        policy: crate::ids::PolicyRef::mint("policy-test").unwrap(),
    };
    assert_eq!(
        AssetbaseCatalog::new(vec![changed]).unwrap_err().code(),
        257
    );
    assert_eq!(
        first
            .source(&SourceId::mint("absent").unwrap())
            .unwrap_err()
            .code(),
        250
    );
    assert!(AssetbaseCatalog::new(vec![original.clone(), original]).is_err());
}

#[test]
fn opaque_ids_are_stable_across_vintages_and_collision_free_for_100000_sites() {
    let source = source("source-core", false);
    let source_id = source.source.clone();
    let catalog = AssetbaseCatalog::new(vec![source.clone()]).unwrap();
    let mut later = source;
    later.vintage = VintageRef::mint("synthetic-v2").unwrap();
    let later = AssetbaseCatalog::new(vec![later]).unwrap();
    let mut ids = BTreeSet::new();
    for n in 0..100_000 {
        let key = format!("registration-{n}");
        let id = mint_site_id(&catalog, &source_id, &key).unwrap();
        assert!(ids.insert(id));
        if n < 16 {
            assert_eq!(id, mint_site_id(&later, &source_id, &key).unwrap());
        }
    }
    assert_ne!(
        mint_site_id(&catalog, &source_id, "same-key")
            .unwrap()
            .as_u64(),
        mint_origin_id(&catalog, &source_id, "same-key")
            .unwrap()
            .as_u64()
    );
    assert_eq!(
        mint_site_id(&catalog, &source_id, "osm_id")
            .unwrap_err()
            .code(),
        254
    );
}

#[test]
fn duplicate_sites_or_attributes_and_invalid_combination_cannot_merge_silently() {
    let catalog = catalog();
    assert_eq!(
        AssetbaseCore::build(vec![site(1), site(1)], &catalog, producer())
            .unwrap_err()
            .code(),
        701
    );
    let mut row = site(1);
    row.kind = SiteKindTag::Combination(BTreeSet::from([SiteKindTag::Cemetery]));
    assert!(AssetbaseCore::build(vec![row], &catalog, producer()).is_err());
    let artifact = AssetbaseCore::build(vec![site(1)], &catalog, producer()).unwrap();
    let mut duplicate = String::from_utf8(artifact.content().to_vec()).unwrap();
    let row = duplicate.lines().last().unwrap().to_owned();
    duplicate.push_str(&row);
    duplicate.push('\n');
    assert!(codec::decode_core(duplicate.as_bytes(), &catalog).is_err());
}

#[test]
fn odbl_round_trip_keeps_geometry_separate_and_pins_exact_core() {
    let catalog = catalog();
    let core = AssetbaseCore::build(vec![site(1)], &catalog, producer()).unwrap();
    let original = core.content().to_vec();
    let odbl = AssetbaseOdbl::build(
        &core,
        vec![(SiteId::mint(1), geometry())],
        &catalog,
        producer(),
    )
    .unwrap();
    assert_eq!(odbl.core_digest(), core.digest());
    assert_eq!(
        AssetbaseOdbl::open(
            &odbl.manifest_bytes(),
            odbl.digest(),
            odbl.content(),
            &catalog,
            &core
        )
        .unwrap(),
        odbl
    );
    assert!(String::from_utf8_lossy(odbl.content()).contains("\"osm_id\":123"));
    assert_eq!(core.content(), original);
    assert_eq!(odbl.by_site()[0].1.latitude_e7, 453_000_000);
    let other = AssetbaseCore::build(vec![site(1), site(2)], &catalog, producer()).unwrap();
    assert_eq!(
        AssetbaseOdbl::open(
            &odbl.manifest_bytes(),
            odbl.digest(),
            odbl.content(),
            &catalog,
            &other
        )
        .unwrap_err()
        .code(),
        235
    );
}

#[test]
fn odbl_rejects_absent_site_coordinate_overflow_and_unattributed_rights() {
    let catalog = catalog();
    let core = AssetbaseCore::build(vec![site(1)], &catalog, producer()).unwrap();
    assert_eq!(
        AssetbaseOdbl::build(
            &core,
            vec![(SiteId::mint(999), geometry())],
            &catalog,
            producer()
        )
        .unwrap_err()
        .code(),
        254
    );
    let mut bad = geometry();
    bad.latitude_e7 = 900_000_001;
    assert!(
        AssetbaseOdbl::build(&core, vec![(SiteId::mint(1), bad)], &catalog, producer()).is_err()
    );
    let mut unlabelled = source("source-geometry", true);
    unlabelled
        .rights
        .obligations
        .retain(|right| !matches!(right, LicenceObligation::Attribution { .. }));
    let missing = AssetbaseCatalog::new(vec![unlabelled]).unwrap();
    assert_eq!(
        AssetbaseOdbl::build(
            &core,
            vec![(SiteId::mint(1), geometry())],
            &missing,
            producer()
        )
        .unwrap_err()
        .code(),
        265
    );
    let external = String::from_utf8(
        AssetbaseOdbl::build(
            &core,
            vec![(SiteId::mint(1), geometry())],
            &catalog,
            producer(),
        )
        .unwrap()
        .content()
        .to_vec(),
    )
    .unwrap()
    .replace("SiteId:1", "osm:1");
    assert_eq!(
        codec::decode_odbl(external.as_bytes()).unwrap_err().code(),
        254
    );
}

#[test]
fn parsers_reject_truncation_and_bounded_adversarial_input_without_panicking() {
    let catalog = catalog();
    let core = AssetbaseCore::build(vec![site(1)], &catalog, producer()).unwrap();
    for end in 0..core.content().len() {
        let result = codec::decode_core(&core.content()[..end], &catalog);
        if result.is_ok() {
            // A complete site-only prefix is a valid *different* artifact; its manifest
            // never agrees with the original full crossing.
            assert!(
                AssetbaseCore::open(
                    &core.manifest_bytes(),
                    core.digest(),
                    &core.content()[..end],
                    &catalog
                )
                .is_err()
            );
        }
    }
    let mut seed = 0x5eed_f00d_u64;
    for n in 0..2_000 {
        let mut bytes = Vec::with_capacity(n % 1024 + 1);
        for _ in 0..(n % 1024 + 1) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            bytes.push(seed as u8);
        }
        assert!(codec::decode_core(&bytes, &catalog).is_err());
        assert!(codec::decode_odbl(&bytes).is_err());
    }
    let mut too_many = site(1);
    for n in 0..MAX_ATTRIBUTES {
        too_many
            .attrs
            .insert(format!("attr-{n}"), too_many.attrs["capacity"].clone());
    }
    assert!(AssetbaseCore::build(vec![too_many], &catalog, producer()).is_err());
}
