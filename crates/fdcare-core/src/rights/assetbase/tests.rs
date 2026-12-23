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

/// The node is computed again from the rows and the catalog, so no other can stand in for it.
#[test]
fn a_recorded_lineage_node_has_to_be_the_artifacts_own() {
    let catalog = catalog();
    let core = |id| AssetbaseCore::build(vec![site(id)], &catalog, producer()).unwrap();
    let (one, two) = (core(1), core(2));
    let rows = vec![(SiteId::mint(1), geometry())];
    let layer = AssetbaseOdbl::build(&one, rows, &catalog, producer()).unwrap();
    let source = |id: &str| {
        let source = SourceId::mint(id).unwrap();
        (
            catalog.source(&source).unwrap().manifest,
            InputRole::ValueSource,
        )
    };
    let own = |content: &[u8]| (Digest32::blake3(content), InputRole::Rendering);
    for (provenance, contract, mut inputs, lane, class) in [
        (
            one.provenance(),
            one.contract(),
            vec![source("source-core"), own(one.content())],
            LicenceLane::CoreT0T1,
            OdblClass::NotDerived,
        ),
        (
            layer.provenance(),
            layer.contract(),
            vec![
                source("source-geometry"),
                own(layer.content()),
                (one.digest(), InputRole::KeyOnlyJoin),
            ],
            LicenceLane::OdblT1Sa,
            OdblClass::DerivativeDatabase,
        ),
    ] {
        inputs.sort();
        let node = provenance.lineage();
        assert_eq!(node.inputs, inputs);
        assert_eq!(node.digest(), contract.lineage);
        assert_eq!((provenance.lane(), node.odbl), (lane, class));
        assert_eq!(provenance.label().has_share_alike(), class != OdblClass::NotDerived);
        assert_eq!(provenance.check_recorded(Some(node)).unwrap(), class);
        let refused = |node: Option<&LineageNode>| {
            provenance.check_recorded(node).unwrap_err().code_u16()
        };
        assert_eq!(refused(None), 266);
        assert_eq!(refused(Some(two.provenance().lineage())), 266);
        assert_eq!(
            refused(Some(&LineageNode {
                odbl: OdblClass::CollectiveComponent,
                ..node.clone()
            })),
            266
        );
        assert_eq!(
            refused(Some(&LineageNode {
                transform: Digest32::blake3(b"another transform"),
                ..node.clone()
            })),
            266
        );
    }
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

/// What [`AssetbaseCore::open_with`] fetches from: every artifact of a vintage by its digest.
fn stored(core: &AssetbaseCore) -> BTreeMap<Digest32, (Vec<u8>, Vec<u8>)> {
    let mut files: BTreeMap<_, _> = core
        .parts()
        .iter()
        .map(|part| {
            (
                part.digest(),
                (part.manifest_bytes(), part.content().to_vec()),
            )
        })
        .collect();
    files.insert(
        core.digest(),
        (core.manifest_bytes(), core.content().to_vec()),
    );
    files
}

fn reopen(
    files: &BTreeMap<Digest32, (Vec<u8>, Vec<u8>)>,
    digest: Digest32,
) -> Result<AssetbaseCore, AssetbaseError> {
    AssetbaseCore::open_with(digest, &catalog(), |digest| {
        files
            .get(&digest)
            .cloned()
            .ok_or(AssetbaseError::new(250, "not stored"))
    })
}

fn part(ids: &[u64]) -> AssetbaseCore {
    let sites = ids.iter().map(|id| site(*id)).collect();
    AssetbaseCore::build(sites, &catalog(), producer()).unwrap()
}

fn joined(parts: Vec<AssetbaseCore>) -> Result<AssetbaseCore, u16> {
    AssetbaseCore::join(parts, &catalog()).map_err(AssetbaseError::code)
}

#[test]
fn a_vintage_past_one_artifact_is_split_in_site_order_and_opens_whole() {
    let catalog = catalog();
    let ids = [6, 2, 7, 1, 4, 3, 5];
    let sites: Vec<_> = ids.map(site).into();
    let whole = AssetbaseCore::build(sites.clone(), &catalog, producer()).unwrap();
    let split = |sites_most, bytes_most| {
        AssetbaseCore::split(sites.clone(), &catalog, producer(), sites_most, bytes_most).unwrap()
    };
    // Rows that fit one artifact stay the artifact they always were.
    assert_eq!(split(7, whole.content().len()), whole);
    assert_eq!(
        AssetbaseCore::build_vintage(sites.clone(), &catalog, producer()).unwrap(),
        whole
    );

    let by_count = split(3, MAX_CONTENT_BYTES);
    let by_bytes = split(MAX_SITES, whole.content().len() - 1);
    for (list, held) in [(&by_count, vec![3, 3, 1]), (&by_bytes, vec![6, 1])] {
        assert_eq!(list.sites(), whole.sites());
        assert_eq!(list.contract().manifests, whole.contract().manifests);
        let rows: Vec<usize> = String::from_utf8(list.content().to_vec())
            .unwrap()
            .lines()
            .skip(1)
            .map(|line| line.split_once(',').unwrap().1.parse().unwrap())
            .collect();
        assert_eq!(rows, held);
        let files = stored(list);
        assert_eq!(files.len(), held.len() + 1);
        assert_eq!(&reopen(&files, list.digest()).unwrap(), list);
        // Each part is an ordinary artifact, and a list is not one.
        for part in list.parts() {
            assert!(reopen(&files, part.digest()).unwrap().parts().is_empty());
        }
        let (manifest, content) = &files[&list.digest()];
        assert_eq!(
            AssetbaseCore::open(manifest, list.digest(), content, &catalog)
                .unwrap_err()
                .code(),
            251
        );
    }

    // An OpenStreetMap layer joins the vintage, whichever part holds its site.
    let point = vec![(SiteId::mint(7), geometry())];
    let layer = AssetbaseOdbl::build(&by_count, point, &catalog, producer()).unwrap();
    assert_eq!(layer.core_digest(), by_count.digest());
}

#[test]
fn parts_that_do_not_make_one_vintage_never_join() {
    assert!(joined(vec![part(&[1, 2]), part(&[3])]).is_ok());
    assert_eq!(joined(vec![]), Err(251));
    assert_eq!(joined(vec![part(&[1])]), Err(251));
    assert_eq!(joined((1..=17).map(|id| part(&[id])).collect()), Err(251));
    assert_eq!(joined(vec![part(&[3]), part(&[1, 2])]), Err(251), "order");
    assert_eq!(joined(vec![part(&[1, 3]), part(&[2])]), Err(251), "overlap");
    assert_eq!(joined(vec![part(&[1, 2]), part(&[2, 3])]), Err(701));
    let list = joined(vec![part(&[1]), part(&[2])]).unwrap();
    assert_eq!(joined(vec![list, part(&[3])]), Err(251), "a list in a list");

    let other_build = AssetbaseCore::build(
        vec![site(2)],
        &catalog(),
        Digest32::blake3(b"another build"),
    );
    assert_eq!(joined(vec![part(&[1]), other_build.unwrap()]), Err(514));

    // The same source at a later vintage: each part is sound, the two together are not one atlas.
    let mut later = source("source-core", false);
    later.vintage = VintageRef::mint("synthetic-v2").unwrap();
    let later = AssetbaseCatalog::new(vec![later, source("source-geometry", true)]).unwrap();
    let mut moved = site(2);
    moved.source_vintage = VintageRef::mint("synthetic-v2").unwrap();
    let moved = AssetbaseCore::build(vec![moved], &later, producer()).unwrap();
    assert_eq!(joined(vec![part(&[1]), moved]), Err(252));
}

#[test]
fn a_list_exposes_nothing_unless_every_part_is_the_one_it_names() {
    let list = joined(vec![part(&[1, 2]), part(&[3])]).unwrap();
    let mut sound = stored(&list);
    let point = vec![(SiteId::mint(3), geometry())];
    let layer = AssetbaseOdbl::build(&list, point, &catalog(), producer()).unwrap();
    let osm = (layer.manifest_bytes(), layer.content().to_vec());
    sound.insert(layer.digest(), osm);
    let [first, second] = [0, 1].map(|at| list.parts()[at].digest());
    let refused = |files: &BTreeMap<_, _>, digest| reopen(files, digest).unwrap_err().code();

    let mut files = sound.clone();
    files.remove(&second);
    assert_eq!(refused(&files, list.digest()), 250, "a part is missing");

    let mut files = sound.clone();
    files.get_mut(&second).unwrap().1[60] ^= 1;
    assert_eq!(refused(&files, list.digest()), 235, "a part has changed");

    let mut files = sound.clone();
    files.insert(second, sound[&first].clone());
    assert_eq!(refused(&files, list.digest()), 235, "a part is another one");

    // Lists that fit their manifests, so that only what they say is wrong.
    let text = String::from_utf8(list.content().to_vec()).unwrap();
    let manifest = String::from_utf8(list.manifest_bytes()).unwrap();
    let hex = |text: &str| Digest32::blake3(text.as_bytes()).to_hex();
    let row = |digest: Digest32, sites: &str| format!("{},{sites}\n", digest.to_hex());
    let (one, two) = (row(first, "2"), row(second, "1"));
    assert_eq!(text, format!("{PARTS_HEADER}\n{one}{two}"));
    let uppercase = format!("{},2\n", first.to_hex().to_ascii_uppercase());
    for (rows, why) in [
        (format!("{two}{one}"), "out of order"),
        (one.clone(), "one part"),
        (format!("{one}{one}"), "a part twice"),
        (format!("{one}{}", row(second, "2")), "a false count"),
        (format!("{one}{}", row(second, "01")), "a second spelling"),
        (format!("{one}{}", row(second, "0")), "an empty part"),
        (format!("{one}{}", row(second, "1,1")), "a third column"),
        (format!("{uppercase}{two}"), "uppercase hex"),
        (format!("{one}{two}\n"), "a blank line"),
        (format!("{one}{}", row(layer.digest(), "1")), "another lane"),
    ] {
        let content = format!("{PARTS_HEADER}\n{rows}");
        let sealed = manifest.replace(&hex(&text), &hex(&content));
        assert_ne!(sealed, manifest);
        let mut files = sound.clone();
        let digest = Digest32::blake3(sealed.as_bytes());
        files.insert(digest, (sealed.into_bytes(), content.into_bytes()));
        assert_eq!(refused(&files, digest), 251, "{why}");
    }

    // The right parts under a manifest that says something else about them.
    let (ours, other) = (producer().to_hex(), hex("another build"));
    let contract = manifest.rfind('"').unwrap();
    let mut flipped = manifest.clone();
    let zero = flipped[..contract].ends_with('0');
    flipped.replace_range(contract - 1..contract, if zero { "1" } else { "0" });
    for (forged, why) in [
        (manifest.replace(&ours, &other), "another producer"),
        (
            manifest.replace("\"row_count\":2", "\"row_count\":3"),
            "three parts",
        ),
        (flipped, "another contract"),
    ] {
        assert_ne!(forged, manifest, "{why}");
        let mut files = sound.clone();
        let digest = Digest32::blake3(forged.as_bytes());
        files.insert(digest, (forged.into_bytes(), text.clone().into_bytes()));
        assert_eq!(refused(&files, digest), 251, "{why}");
    }
}

#[test]
fn one_site_past_the_bound_makes_a_second_part() {
    let last = MAX_SITES as u64 + 1;
    let sites: Vec<_> = (1..=last).map(site).collect();
    assert_eq!(
        AssetbaseCore::build(sites.clone(), &catalog(), producer())
            .unwrap_err()
            .code(),
        251
    );
    let list = AssetbaseCore::build_vintage(sites, &catalog(), producer()).unwrap();
    assert_eq!(list.parts().len(), 2);
    let opened = reopen(&stored(&list), list.digest()).unwrap();
    assert_eq!(opened.sites().len(), MAX_SITES + 1);
    assert_eq!(opened.sites()[MAX_SITES], site(last));
}
