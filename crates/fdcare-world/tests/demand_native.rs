//! Synthetic native TSVs replay the unchanged wonder-snapshot capture profile.
//! No fixture is represented as a live capture, witness or eligible forecast.

use fdcare_core::count::CountCell;
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_wonder::{SourceCount, SourceRate, WonderMetadata, parse_export};
use fdcare_core::rights::source_manifest::{
    CaptureStatus, ManifestVersion, SourceManifest, wire::parse_civil_date_iso,
};
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass,
    SourceEditionId, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_core::units::ExactRational;
use fdcare_world::demand::chain_ladder::{
    AdditionsProjection, FactorEstimate, ProjectionUnavailable,
};
use fdcare_world::demand::{
    DemandSource, MissingReason, NativeCellKey, NativeExpectedVintage, NativeSeriesRequest,
    NativeWonderArchive, NativeWonderInput, RevisionCause, RevisionChange,
};

const REGISTRY: &str = r#"[[source]]
id = "1.02"
name = "CDC WONDER Provisional Mortality"
publisher = "CDC NCHS"
tier = "T1"
disposition = "Admitted"
access = "web query"
verification = "V"
status = "active"
milestone = "M0"
"#;
const HEADER: &str = "County\tCounty Code\tMonth\tMonth Code\tDeaths\tPopulation\tCrude Rate\n";
const QUERY: &str =
    "---\nQuery Parameters:\nGroup By: County; Month\nAge: All Ages\nSex: All\nCause: All Causes\n";

#[derive(Clone)]
struct Capture {
    manifest: SourceManifest,
    data: Vec<u8>,
    metadata: Vec<u8>,
    counties: Vec<u8>,
    terms: Vec<u8>,
    registry: Vec<u8>,
}

impl Capture {
    fn new(vintage: &str, rows: &[(&str, &str, &str)]) -> Self {
        let counties = b"01001\n01003\n01005\n".to_vec();
        let terms = b"Synthetic native WONDER unit-test terms, not a live capture".to_vec();
        let mut data = HEADER.to_owned();
        for (county, month, count) in rows {
            let rate = if *count == "Suppressed" {
                "Suppressed"
            } else {
                "Unreliable"
            };
            data.push_str(&format!(
                "Synthetic County\t{county}\t{month}\t{month}\t{count}\t100000\t{rate}\n"
            ));
        }
        data.push_str(QUERY);
        let metadata = format!(
            "basis = \"residence\"\nedition = \"synthetic-native-2026-02\"\ndata_vintage = \"{vintage}\"\npop_vintage = \"PEP-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            Sha256::digest(&terms), Sha256::digest(&counties),
        ).into_bytes();
        let fetched = DcInstant::from_secs(date(vintage).to_unix_days() * 86_400 + 43_200).unwrap();
        let content = data.into_bytes();
        let mut capture = Self {
            manifest: SourceManifest {
                wire_version: ManifestVersion::V2,
                resolver: None,
                source_id: "1.02".into(),
                tape_lane: "wonder-provisional-residence".into(),
                domain: "us-native-mortality-observation".into(),
                lane: LicenceLane::WonderSuppressed,
                pull_date_utc: date(vintage),
                fetched,
                data_vintage: vintage.into(),
                pop_vintage: Some("PEP-2025".into()),
                cas_blake3: Digest32::blake3(&content),
                content_sha256: Sha256::digest(&content),
                terms_sha256: Sha256::digest(&terms),
                rights: SourceRights::wonder_suppressed(
                    Digest32::blake3(b"pending"),
                    Digest32::blake3(&terms),
                    "NCHS-9",
                ),
                edition: Some(SourceEditionId::new("1.02", "synthetic-native-2026-02").unwrap()),
                access: AccessState::OperatorControlled,
                acquisition: None,
                pii_stripped_attestation: None,
                freshness: FreshnessState::Current,
                capture_status: CaptureStatus::OperatorProvided {
                    byte_len: content.len() as u64,
                },
            },
            data: content,
            metadata,
            counties,
            terms,
            registry: REGISTRY.as_bytes().to_vec(),
        };
        capture.rebind();
        capture
    }

    /// Construct exactly the existing native producer's five-input lineage and
    /// manifest fields; replays below use the public reader and authenticated bytes.
    fn rebind(&mut self) {
        let old = WonderMetadata::from_toml(&self.metadata).unwrap();
        let basis = match old.basis {
            fdcare_core::rights::native_wonder::WonderBasis::Residence => "residence",
            fdcare_core::rights::native_wonder::WonderBasis::Occurrence => "occurrence",
        };
        self.metadata = format!(
            "basis = \"{basis}\"\nedition = \"{}\"\ndata_vintage = \"{}\"\npop_vintage = \"{}\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            old.edition, old.data_vintage, old.population_vintage,
            Sha256::digest(&self.terms), Sha256::digest(&self.counties),
        ).into_bytes();
        let metadata = WonderMetadata::from_toml(&self.metadata).unwrap();
        let digests = [
            &self.data,
            &self.metadata,
            &self.counties,
            &self.terms,
            &self.registry,
        ]
        .map(|bytes| Digest32::blake3(bytes));
        let lineage = LineageNode {
            inputs: digests
                .into_iter()
                .zip([
                    InputRole::ValueSource,
                    InputRole::Selection,
                    InputRole::Selection,
                    InputRole::Selection,
                    InputRole::Selection,
                ])
                .collect(),
            transform: Digest32::blake3(b"fdcare:wonder-native-capture:v1\0"),
            odbl: OdblClass::NotDerived,
        }
        .digest();
        let mut declaration = b"fdcare:mortality:operator-pii-declaration:v1\0".to_vec();
        declaration.extend_from_slice(lineage.as_bytes());
        self.manifest.tape_lane = metadata.basis.lane().into();
        self.manifest.data_vintage = metadata.data_vintage.to_string();
        self.manifest.pop_vintage = Some(metadata.population_vintage);
        self.manifest.cas_blake3 = digests[0];
        self.manifest.content_sha256 = Sha256::digest(&self.data);
        self.manifest.terms_sha256 = metadata.terms_sha256;
        self.manifest.rights = SourceRights::wonder_suppressed(lineage, digests[3], "NCHS-9");
        self.manifest.edition = Some(SourceEditionId::new("1.02", metadata.edition).unwrap());
        self.manifest.pii_stripped_attestation = Some(Digest32::blake3(&declaration));
        self.manifest.capture_status = CaptureStatus::OperatorProvided {
            byte_len: self.data.len() as u64,
        };
    }

    fn replace_metadata(&mut self, from: &str, to: &str) {
        self.metadata = std::str::from_utf8(&self.metadata)
            .unwrap()
            .replace(from, to)
            .into_bytes();
        self.rebind();
    }

    fn bytes(&self) -> Vec<u8> {
        format!("{}\n", self.manifest.to_canonical_json()).into_bytes()
    }

    fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.bytes())
    }

    fn input<'a>(&'a self, manifest: &'a [u8]) -> NativeWonderInput<'a> {
        NativeWonderInput {
            manifest,
            data: &self.data,
            metadata: &self.metadata,
            counties: &self.counties,
            terms: &self.terms,
            source_registry: &self.registry,
        }
    }

    fn import(&self, archive: &mut NativeWonderArchive) -> Digest32 {
        archive
            .import(self.digest(), self.input(&self.bytes()))
            .unwrap()
    }
}

fn date(value: &str) -> CivilDate {
    parse_civil_date_iso(value, None).unwrap()
}

fn key(county: &str, month: &str) -> NativeCellKey {
    NativeCellKey {
        county_fips: county.into(),
        month: month.into(),
    }
}

fn schedule(values: &[(&str, u16)]) -> Vec<NativeExpectedVintage> {
    values
        .iter()
        .map(|(vintage, lag)| NativeExpectedVintage {
            data_vintage: date(vintage),
            report_lag: *lag,
        })
        .collect()
}

fn archive() -> NativeWonderArchive {
    NativeWonderArchive::new(REGISTRY.as_bytes()).unwrap()
}

#[test]
fn native_capture_profile_replays_exact_source_metadata_rows_and_lineage() {
    let capture = Capture::new(
        "2026-11-01",
        &[
            ("01001", "2026-01", "0"),
            ("01003", "2026-01", "12"),
            ("01005", "2026-01", "Suppressed"),
        ],
    );
    let parsed = parse_export(
        &capture.data,
        WonderMetadata::from_toml(&capture.metadata).unwrap(),
        &capture.counties,
        &capture.terms,
    )
    .unwrap();
    let mut archive = archive();
    let id = capture.import(&mut archive);
    let snapshot = archive.snapshot(id).unwrap();
    assert_eq!(snapshot.manifest(), &capture.manifest);
    assert_eq!(snapshot.digest(), capture.manifest.canonical_digest());
    assert_eq!(snapshot.normalized_digest(), parsed.normalized_digest());
    assert_eq!(snapshot.rows(), parsed.rows());
    assert_eq!(
        snapshot.rows()[0].deaths,
        SourceCount::Count(CountCell::Observed(0))
    );
    assert_eq!(
        snapshot.rows()[1].deaths,
        SourceCount::Count(CountCell::Observed(12))
    );
    assert_eq!(snapshot.rows()[1].crude_rate, SourceRate::Unreliable);
    assert_eq!(
        snapshot.rows()[2].deaths,
        SourceCount::Count(CountCell::wonder_suppressed())
    );
    let series = snapshot.series(key("01003", "2026-01")).unwrap();
    assert_eq!(series.source, DemandSource::WonderProvisionalResidence);
    assert_eq!(series.population_vintage, "PEP-2025");
    assert_eq!(series.edition, "synthetic-native-2026-02");
    assert_eq!(series.query_support, parsed.query_support_digest().unwrap());
    assert_eq!(
        series.county_catalog_sha256,
        Sha256::digest(&capture.counties)
    );
    let timeline = archive
        .timeline(&series, &schedule(&[("2026-11-01", 0)]))
        .unwrap();
    assert_eq!(
        timeline.entries()[0].fetched,
        Some(capture.manifest.fetched)
    );
    assert_eq!(timeline.entries()[0].manifest, Some(id));
    assert!(
        timeline
            .rights()
            .unwrap()
            .obligations
            .iter()
            .any(|o| matches!(o, LicenceObligation::Suppression { rule } if rule == "NCHS-9"))
    );
}

#[test]
fn changing_any_original_input_or_manifest_field_is_atomic_and_cannot_forge_capture_status() {
    let capture = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]);
    let bytes = capture.bytes();
    let mut archive = archive();
    let before = archive.replay_digest();
    let error = archive
        .import(Digest32::blake3(b"wrong pin"), capture.input(&bytes))
        .unwrap_err();
    assert_eq!((error.code(), error.exit_code()), (235, 8));
    for index in 0..5 {
        let mut changed = capture.clone();
        match index {
            0 => changed.data.extend_from_slice(b"private-data"),
            1 => changed.metadata.extend_from_slice(b"private-metadata"),
            2 => changed.counties.extend_from_slice(b"01007\n"),
            3 => changed.terms.extend_from_slice(b"changed"),
            4 => changed
                .registry
                .extend_from_slice(b"\n# changed interpretation input\n"),
            _ => unreachable!(),
        }
        let error = archive
            .import(capture.digest(), changed.input(&bytes))
            .unwrap_err();
        assert!(!error.to_string().contains("private-"));
        assert_eq!(archive.replay_digest(), before);
        assert!(archive.manifest_index().is_empty());
    }
    for field in 0..7 {
        let mut forged = capture.clone();
        match field {
            0 => {
                forged.manifest.capture_status = CaptureStatus::Captured {
                    url: "https://wonder.cdc.gov/".into(),
                    http_status: 200,
                    byte_len: forged.data.len() as u64,
                }
            }
            1 => {
                forged.manifest.acquisition =
                    Some(fdcare_core::rights::AcquisitionId::parse("invented").unwrap())
            }
            2 => forged.manifest.pii_stripped_attestation = None,
            3 => {
                forged.manifest.rights = SourceRights::public_core(
                    forged.manifest.rights.lineage,
                    Digest32::blake3(&forged.terms),
                )
            }
            4 => forged.manifest.domain = "us-mortality".into(),
            5 => forged.manifest.content_sha256 = Sha256::digest(b"wrong"),
            6 => {
                forged.manifest.capture_status = CaptureStatus::OperatorProvided {
                    byte_len: forged.data.len() as u64 + 1,
                }
            }
            _ => unreachable!(),
        }
        assert!(
            archive
                .import(forged.digest(), forged.input(&forged.bytes()))
                .is_err()
        );
        assert_eq!(archive.replay_digest(), before);
    }
}

#[test]
fn native_archive_replays_independent_of_import_order_and_same_identity_is_idempotent() {
    let captures = [
        Capture::new("2026-11-01", &[("01001", "2026-01", "12")]),
        Capture::new("2026-11-02", &[("01001", "2026-01", "11")]),
        Capture::new("2026-11-03", &[("01001", "2026-01", "14")]),
    ];
    let mut first = archive();
    let mut reverse = archive();
    for capture in &captures {
        capture.import(&mut first);
    }
    for capture in captures.iter().rev() {
        capture.import(&mut reverse);
    }
    assert_eq!(first.manifest_index(), reverse.manifest_index());
    assert_eq!(first.replay_digest(), reverse.replay_digest());
    let before = first.replay_digest();
    for capture in &captures {
        capture.import(&mut first);
    }
    assert_eq!(first.replay_digest(), before);
    let series = first
        .snapshot(captures[0].digest())
        .unwrap()
        .series(key("01001", "2026-01"))
        .unwrap();
    let expected = schedule(&[("2026-11-01", 0), ("2026-11-02", 1), ("2026-11-03", 2)]);
    assert_eq!(
        first.timeline(&series, &expected).unwrap().digest(),
        reverse.timeline(&series, &expected).unwrap().digest()
    );
    let changed = Capture::new("2026-11-01", &[("01001", "2026-01", "20")]);
    assert_eq!(
        first
            .import(changed.digest(), changed.input(&changed.bytes()))
            .unwrap_err()
            .code(),
        251
    );
    assert_eq!(first.replay_digest(), before);
}

#[test]
fn native_row_permutation_preserves_normalization_but_retains_distinct_raw_capture_identity() {
    let first = Capture::new(
        "2026-11-01",
        &[("01001", "2026-01", "12"), ("01003", "2026-01", "20")],
    );
    let second = Capture::new(
        "2026-11-01",
        &[("01003", "2026-01", "20"), ("01001", "2026-01", "12")],
    );
    let mut left = archive();
    let mut right = archive();
    let a = first.import(&mut left);
    let b = second.import(&mut right);
    assert_ne!(a, b);
    assert_eq!(
        left.snapshot(a).unwrap().normalized_digest(),
        right.snapshot(b).unwrap().normalized_digest()
    );
    assert_eq!(
        left.snapshot(a).unwrap().rows(),
        right.snapshot(b).unwrap().rows()
    );
}

#[test]
fn exact_native_toy_triangle_retains_source_support_and_matches_additions_baseline() {
    let captures = [
        Capture::new(
            "2026-11-01",
            &[
                ("01001", "2026-01", "60"),
                ("01001", "2026-02", "70"),
                ("01001", "2026-03", "65"),
            ],
        ),
        Capture::new(
            "2026-11-02",
            &[("01001", "2026-01", "90"), ("01001", "2026-02", "100")],
        ),
        Capture::new("2026-11-03", &[("01001", "2026-01", "100")]),
    ];
    let mut archive = archive();
    for capture in &captures {
        capture.import(&mut archive);
    }
    let snapshot = archive.snapshot(captures[0].digest()).unwrap();
    // Literal synthetic lag alignment; no registration age is inferred from
    // the fixture's month labels or its capture instants.
    let expected = schedule(&[("2026-11-01", 0), ("2026-11-02", 1), ("2026-11-03", 2)]);
    let mut requests: Vec<_> = ["2026-01", "2026-02", "2026-03"]
        .into_iter()
        .map(|month| NativeSeriesRequest {
            series: snapshot.series(key("01001", month)).unwrap(),
            vintages: expected.clone(),
        })
        .collect();
    let fit = archive.fit_chain_ladder(&requests).unwrap();
    assert_eq!(
        fit.model().factors[0].estimate,
        FactorEstimate::Estimated(ExactRational::new(19, 13).unwrap())
    );
    assert_eq!(
        fit.model().factors[1].estimate,
        FactorEstimate::Estimated(ExactRational::new(10, 9).unwrap())
    );
    let youngest = requests[2].series.digest().to_hex();
    assert_eq!(
        fit.model()
            .rows
            .iter()
            .find(|row| row.cell == youngest)
            .unwrap()
            .projection,
        AdditionsProjection::Estimated {
            observed_at_lag: 0,
            observed: 65,
            ultimate: ExactRational::new(950, 9).unwrap(),
            additional: ExactRational::new(365, 9).unwrap(),
        }
    );
    assert_eq!(fit.inputs().len(), 3);
    assert!(
        fit.rights()
            .unwrap()
            .obligations
            .iter()
            .any(|o| matches!(o, LicenceObligation::Suppression { .. }))
    );
    requests.reverse();
    let reversed = archive.fit_chain_ladder(&requests).unwrap();
    assert_eq!(reversed.digest(), fit.digest());
    assert_eq!(reversed.model(), fit.model());
}

#[test]
fn absent_capture_and_absent_row_keep_lags_and_do_not_invent_source_shutdowns() {
    let first = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]);
    let third = Capture::new("2026-11-03", &[("01001", "2026-01", "16")]);
    let fourth = Capture::new("2026-11-04", &[("01003", "2026-01", "20")]);
    let mut archive = archive();
    let id = first.import(&mut archive);
    third.import(&mut archive);
    fourth.import(&mut archive);
    let series = archive
        .snapshot(id)
        .unwrap()
        .series(key("01001", "2026-01"))
        .unwrap();
    let expected = schedule(&[
        ("2026-11-01", 0),
        ("2026-11-02", 1),
        ("2026-11-03", 2),
        ("2026-11-04", 4),
    ]);
    let timeline = archive.timeline(&series, &expected).unwrap();
    assert_eq!(
        timeline.entries()[1].missing,
        Some(MissingReason::VintageAbsent)
    );
    assert_eq!(
        timeline.entries()[3].missing,
        Some(MissingReason::CellAbsent)
    );
    assert_eq!(
        timeline.chain_ladder_row().counts,
        vec![
            Some(CountCell::Observed(12)),
            None,
            Some(CountCell::Observed(16)),
            None,
            None,
        ]
    );
    let fit = archive
        .fit_chain_ladder(&[NativeSeriesRequest {
            series,
            vintages: expected,
        }])
        .unwrap();
    assert!(
        fit.model()
            .factors
            .iter()
            .all(|factor| factor.observed_pairs == 0)
    );
}

#[test]
fn explicit_source_missingness_blocks_old_counts_and_later_recovery_never_bridges_a_gap() {
    for missing in ["Missing", "Not Applicable"] {
        let mut archive = archive();
        let first = Capture::new("2026-11-01", &[("01001", "2026-01", "70")]);
        let id = first.import(&mut archive);
        Capture::new("2026-11-02", &[("01001", "2026-01", missing)]).import(&mut archive);
        let series = archive
            .snapshot(id)
            .unwrap()
            .series(key("01001", "2026-01"))
            .unwrap();
        let expected = schedule(&[("2026-11-01", 0), ("2026-11-02", 1), ("2026-11-03", 2)]);
        let fit = archive
            .fit_chain_ladder(&[NativeSeriesRequest {
                series: series.clone(),
                vintages: expected.clone(),
            }])
            .unwrap();
        assert_eq!(
            fit.inputs()[0].chain_ladder_row().counts,
            vec![None, None, None]
        );
        assert_eq!(
            fit.model().rows[0].projection,
            AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell)
        );
        Capture::new("2026-11-03", &[("01001", "2026-01", "75")]).import(&mut archive);
        let recovered = archive
            .fit_chain_ladder(&[NativeSeriesRequest {
                series,
                vintages: expected,
            }])
            .unwrap();
        assert_eq!(
            recovered.inputs()[0].chain_ladder_row().counts,
            vec![
                Some(CountCell::Observed(70)),
                None,
                Some(CountCell::Observed(75))
            ]
        );
        assert!(
            recovered
                .model()
                .factors
                .iter()
                .all(|factor| factor.observed_pairs == 0)
        );
    }
}

#[test]
fn native_revisions_split_twelve_to_eleven_and_refuse_skipped_vintages() {
    let mut archive = archive();
    let a = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]).import(&mut archive);
    let b = Capture::new("2026-11-02", &[("01001", "2026-01", "11")]).import(&mut archive);
    let revisions = archive.revisions(a, b).unwrap();
    assert_eq!(revisions.len(), 1);
    assert_eq!((revisions[0].from, revisions[0].to), (a, b));
    assert_eq!(revisions[0].cell, key("01001", "2026-01"));
    assert_eq!(
        revisions[0].change,
        RevisionChange::DerivedNet {
            added: 0,
            removed: 1,
            cause: RevisionCause::Unattributed,
        }
    );
    let c = Capture::new("2026-11-03", &[("01001", "2026-01", "14")]).import(&mut archive);
    assert_eq!(archive.revisions(a, c).unwrap_err().code(), 251);
    assert_eq!(archive.revisions(b, a).unwrap_err().code(), 251);
    assert_eq!(
        archive.revisions(b, c).unwrap()[0].change,
        RevisionChange::DerivedNet {
            added: 3,
            removed: 0,
            cause: RevisionCause::Unattributed
        }
    );
}

#[test]
fn suppressed_history_outside_selection_changes_identity_and_withholds_all_exact_derivatives() {
    for known_query in [true, false] {
        let mut archive = archive();
        let b = Capture::new("2026-11-02", &[("01001", "2026-01", "12")]).import(&mut archive);
        let c = Capture::new("2026-11-03", &[("01001", "2026-01", "11")]).import(&mut archive);
        let series = archive
            .snapshot(b)
            .unwrap()
            .series(key("01001", "2026-01"))
            .unwrap();
        let selected = schedule(&[("2026-11-02", 0), ("2026-11-03", 1)]);
        let before = archive.timeline(&series, &selected).unwrap().digest();
        let mut protected = Capture::new("2026-11-01", &[("01001", "2026-01", "Suppressed")]);
        if !known_query {
            protected.data = std::str::from_utf8(&protected.data)
                .unwrap()
                .replace(QUERY, "")
                .into_bytes();
            protected.rebind();
        }
        let p = protected.import(&mut archive);
        let timeline = archive.timeline(&series, &selected).unwrap();
        assert_ne!(timeline.digest(), before);
        assert_eq!(timeline.protected_inputs(), &[p]);
        assert_eq!(timeline.chain_ladder_row().counts, vec![None, None]);
        assert_eq!(
            archive.revisions(b, c).unwrap()[0].change,
            RevisionChange::Protected
        );
        if !known_query {
            assert_eq!(
                archive
                    .snapshot(p)
                    .unwrap()
                    .series(key("01001", "2026-01"))
                    .unwrap_err()
                    .code(),
                725
            );
        }
    }
}

#[test]
fn different_query_totals_keep_own_support_and_cannot_be_pooled_or_differenced() {
    let mut child = Capture::new("2026-11-01", &[("01001", "2026-01", "Suppressed")]);
    child.data = std::str::from_utf8(&child.data)
        .unwrap()
        .replace("Age: All Ages", "Age: Under 1")
        .into_bytes();
    child.rebind();
    let total = Capture::new("2026-11-02", &[("01001", "2026-01", "30")]);
    let mut archive = archive();
    let child_id = child.import(&mut archive);
    let total_id = total.import(&mut archive);
    let own = archive
        .snapshot(total_id)
        .unwrap()
        .series(key("01001", "2026-01"))
        .unwrap();
    let view = archive
        .timeline(&own, &schedule(&[("2026-11-02", 0)]))
        .unwrap();
    assert!(view.protected_inputs().is_empty());
    assert_eq!(
        view.chain_ladder_row().counts,
        vec![Some(CountCell::Observed(30))]
    );
    assert_eq!(
        archive.revisions(child_id, total_id).unwrap_err().code(),
        251
    );
    assert_eq!(
        archive
            .timeline(&own, &schedule(&[("2026-11-01", 0), ("2026-11-02", 1)]))
            .unwrap_err()
            .code(),
        251
    );
}

#[test]
fn source_editions_exposure_geography_and_basis_stay_separate() {
    let first = Capture::new(
        "2026-11-01",
        &[("01001", "2026-01", "12"), ("01003", "2026-01", "20")],
    );
    for (field, expected_code) in [
        ("basis", 101),
        ("edition", 271),
        ("population", 726),
        ("counties", 251),
        ("query", 251),
    ] {
        let mut changed = Capture::new("2026-11-02", &[("01001", "2026-01", "15")]);
        match field {
            "basis" => changed.replace_metadata("basis = \"residence\"", "basis = \"occurrence\""),
            "edition" => {
                changed.replace_metadata("synthetic-native-2026-02", "synthetic-next-edition")
            }
            "population" => changed.replace_metadata("PEP-2025", "PEP-2026"),
            "counties" => {
                changed.counties.extend_from_slice(b"01007\n");
                changed.rebind();
            }
            "query" => {
                changed.data = std::str::from_utf8(&changed.data)
                    .unwrap()
                    .replace("All Causes", "Selected Causes")
                    .into_bytes();
                changed.rebind();
            }
            _ => unreachable!(),
        }
        let mut archive = archive();
        let a = first.import(&mut archive);
        let b = changed.import(&mut archive);
        assert_eq!(
            archive.revisions(a, b).unwrap_err().code(),
            expected_code,
            "{field}"
        );
    }
    let mut archive = archive();
    let id = first.import(&mut archive);
    let snapshot = archive.snapshot(id).unwrap();
    let requests: Vec<_> = ["01001", "01003"]
        .into_iter()
        .map(|county| NativeSeriesRequest {
            series: snapshot.series(key(county, "2026-01")).unwrap(),
            vintages: schedule(&[("2026-11-01", 0)]),
        })
        .collect();
    assert_eq!(archive.fit_chain_ladder(&requests).unwrap_err().code(), 101);
    let duplicate = vec![requests[0].clone(), requests[0].clone()];
    assert_eq!(
        archive.fit_chain_ladder(&duplicate).unwrap_err().code(),
        251
    );
}

#[test]
fn invalid_schedules_and_rectangle_limits_fail_before_model_construction() {
    let capture = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]);
    let mut archive = archive();
    let id = capture.import(&mut archive);
    let series = archive
        .snapshot(id)
        .unwrap()
        .series(key("01001", "2026-01"))
        .unwrap();
    for invalid in [
        schedule(&[("2026-11-01", 0), ("2026-11-01", 1)]),
        schedule(&[("2026-11-02", 0), ("2026-11-01", 1)]),
        schedule(&[("2026-11-01", 1), ("2026-11-02", 1)]),
        schedule(&[("2026-11-01", 512)]),
    ] {
        assert_eq!(archive.timeline(&series, &invalid).unwrap_err().code(), 251);
    }
    assert_eq!(archive.timeline(&series, &[]).unwrap_err().code(), 725);
    let request = NativeSeriesRequest {
        series,
        vintages: schedule(&[("2026-11-01", 511)]),
    };
    let error = archive.fit_chain_ladder(&vec![request; 129]).unwrap_err();
    assert_eq!(error.code(), 251);
    assert!(error.to_string().contains("cell budget"));
}

#[test]
fn changed_terms_catalog_admission_and_future_source_dates_are_refused() {
    let capture = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]);
    let mut archive = archive();
    capture.import(&mut archive);
    let before = archive.replay_digest();
    let mut changed = Capture::new("2026-11-02", &[("01001", "2026-01", "15")]);
    changed.terms.extend_from_slice(b" changed");
    changed.rebind();
    assert_eq!(
        archive
            .import(changed.digest(), changed.input(&changed.bytes()))
            .unwrap_err()
            .code(),
        260
    );
    assert_eq!(archive.replay_digest(), before);
    let catalog = REGISTRY.replace("CDC NCHS", "Different publisher");
    let mut changed_admission = NativeWonderArchive::new(catalog.as_bytes()).unwrap();
    assert_eq!(
        changed_admission
            .import(capture.digest(), capture.input(&capture.bytes()))
            .unwrap_err()
            .code(),
        250
    );
    assert_eq!(
        NativeWonderArchive::new(
            REGISTRY
                .replace("tier = \"T1\"", "tier = \"T3\"")
                .as_bytes()
        )
        .err()
        .unwrap()
        .code(),
        257
    );
    let mut future = Capture::new("2026-11-02", &[("01001", "2026-01", "15")]);
    future.manifest.fetched = capture.manifest.fetched;
    future.manifest.pull_date_utc = capture.manifest.pull_date_utc;
    assert_eq!(
        archive
            .import(future.digest(), future.input(&future.bytes()))
            .unwrap_err()
            .code(),
        221
    );
    assert_eq!(archive.replay_digest(), before);
}

#[test]
fn core_count_and_personal_data_guards_remain_active_at_native_boundary() {
    let mut archive = archive();
    for count in 1..=9 {
        let text = count.to_string();
        let capture = Capture::new("2026-11-01", &[("01001", "2026-01", &text)]);
        assert_eq!(
            archive
                .import(capture.digest(), capture.input(&capture.bytes()))
                .unwrap_err()
                .code(),
            255
        );
    }
    let mut private = Capture::new("2026-11-01", &[("01001", "2026-01", "12")]);
    private.data.extend_from_slice(b"person@example.test\n");
    private.rebind();
    let error = archive
        .import(private.digest(), private.input(&private.bytes()))
        .unwrap_err();
    assert_eq!(error.code(), 258);
    assert!(!error.to_string().contains("person@"));
    assert!(archive.manifest_index().is_empty());
}

#[test]
fn native_snapshot_budget_is_cumulative_and_overflow_leaves_history_unchanged() {
    let mut archive = archive();
    let start = date("2026-11-01").to_unix_days();
    for offset in 0..1024 {
        let vintage = CivilDate::from_unix_days(start + offset)
            .unwrap()
            .to_string();
        Capture::new(&vintage, &[("01001", "2026-01", "0")]).import(&mut archive);
    }
    let before = archive.replay_digest();
    let overflow = Capture::new("2030-01-01", &[("01001", "2026-01", "0")]);
    assert_eq!(
        archive
            .import(overflow.digest(), overflow.input(&overflow.bytes()))
            .unwrap_err()
            .code(),
        251
    );
    assert_eq!(archive.manifest_index().len(), 1024);
    assert_eq!(archive.replay_digest(), before);
}

mod revision_baseline {
    use super::*;
    use fdcare_world::demand::NativeImportedRevisionBaseline;
    use fdcare_world::demand::revision::{
        RevisionProjection, RevisionProjectionStep, RevisionRateEstimate,
    };

    fn captures() -> [Capture; 2] {
        [
            Capture::new("2026-11-01", &[
                ("01001", "2026-01", "12"), ("01001", "2026-02", "18"),
                ("01001", "2026-03", "60"),
            ]),
            Capture::new("2026-11-02", &[
                ("01001", "2026-01", "11"), ("01001", "2026-02", "28"),
            ]),
        ]
    }

    fn requests(store: &NativeWonderArchive, first: Digest32) -> Vec<NativeSeriesRequest> {
        ["2026-01", "2026-02", "2026-03"].into_iter().enumerate().map(|(index, month)| {
            NativeSeriesRequest {
                series: store.snapshot(first).unwrap().series(key("01001", month)).unwrap(),
                vintages: if index < 2 {
                    schedule(&[("2026-11-01", 0), ("2026-11-02", 1)])
                } else { schedule(&[("2026-11-01", 0)]) },
            }
        }).collect()
    }

    fn projection<'a>(report: &'a NativeImportedRevisionBaseline, request: &NativeSeriesRequest)
        -> &'a RevisionProjection
    {
        &report.model().rows.iter().find(|row| row.cell == request.series.digest().to_hex())
            .unwrap().projection
    }

    #[test]
    fn native_original_bytes_fit_separate_net_components_with_query_and_rights_provenance() {
        let captures = captures();
        let mut store = archive();
        let first = captures[0].import(&mut store);
        captures[1].import(&mut store);
        let requests = requests(&store, first);
        let original = store.replay_digest();
        let report = store.fit_revision_baseline(&requests).unwrap();
        let additions = store.fit_chain_ladder(&requests).unwrap();
        assert_eq!(report.model().factors[0].estimate, RevisionRateEstimate::Estimated {
            additions: ExactRational::new(1, 3).unwrap(),
            removals: ExactRational::new(1, 30).unwrap(),
        });
        assert_eq!(projection(&report, &requests[2]), &RevisionProjection::Estimated {
            observed_at_lag: 0, observed: 60,
            ultimate: ExactRational::from_int(78), net_change: ExactRational::from_int(18),
            steps: vec![RevisionProjectionStep {
                lag: 0, starting: ExactRational::from_int(60),
                added: ExactRational::from_int(20), removed: ExactRational::from_int(2),
                projected: ExactRational::from_int(78),
            }],
        });
        assert_eq!(report.inputs(), additions.inputs());
        assert_eq!(report.rights(), additions.rights());
        assert!(report.inputs().iter().all(|input| input.series().query_support == requests[0].series.query_support));
        assert_ne!(report.digest(), additions.digest());
        assert_eq!(store.replay_digest(), original);

        let mut reverse = archive();
        for capture in captures.iter().rev() { capture.import(&mut reverse); }
        let mut reordered = requests;
        reordered.reverse();
        let replay = reverse.fit_revision_baseline(&reordered).unwrap();
        assert_eq!(report.model(), replay.model());
        assert_eq!(report.rights(), replay.rights());
        assert_eq!(report.digest(), replay.digest());

        let admission = format!("{REGISTRY}\n# Independently pinned current admission\n");
        let mut readmitted = NativeWonderArchive::new(admission.as_bytes()).unwrap();
        for capture in &captures { capture.import(&mut readmitted); }
        let changed = readmitted.fit_revision_baseline(&reordered).unwrap();
        assert_eq!(report.model(), changed.model());
        assert_ne!(report.digest(), changed.digest());
    }

    #[test]
    fn native_revision_fit_preserves_omitted_protection_and_latest_source_missingness() {
        let mut store = archive();
        let captures = captures();
        let first = captures[0].import(&mut store);
        captures[1].import(&mut store);
        let requests = requests(&store, first);
        let before = store.fit_revision_baseline(&requests).unwrap();
        let protected = Capture::new("2026-11-03", &[("01001", "2026-03", "Suppressed")]);
        let pin = protected.import(&mut store);
        let report = store.fit_revision_baseline(&requests).unwrap();
        assert_eq!(projection(&report, &requests[2]),
            &RevisionProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
        let input = report.inputs().iter().find(|input| input.series() == &requests[2].series).unwrap();
        assert_eq!(input.protected_inputs(), &[pin]);
        assert_eq!(input.chain_ladder_row().counts, [None]);
        assert_ne!(before.digest(), report.digest());
        assert!(report.rights().unwrap().dominates(&protected.manifest.rights));

        for state in ["Missing", "Not Applicable"] {
            let mut missing = archive();
            captures[0].import(&mut missing);
            Capture::new("2026-11-02", &[("01001", "2026-03", state)]).import(&mut missing);
            let mut target = requests[2].clone();
            target.vintages = schedule(&[("2026-11-01", 0), ("2026-11-02", 1)]);
            let report = missing.fit_revision_baseline(std::slice::from_ref(&target)).unwrap();
            assert_eq!(projection(&report, &target),
                &RevisionProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
            assert_eq!(report.inputs()[0].chain_ladder_row().counts, [None, None]);
        }
    }

    #[test]
    fn native_revision_fit_keeps_edition_exposure_support_and_lag_guards() {
        let mut store = archive();
        let captures = captures();
        let first = captures[0].import(&mut store);
        captures[1].import(&mut store);
        let requests = requests(&store, first);
        for (changed, code) in [
            ({ let mut r = requests[2].clone(); r.series.population_vintage = "PEP-other".into(); r }, 726),
            ({ let mut r = requests[2].clone(); r.series.edition = "other-edition".into(); r }, 271),
            ({ let mut r = requests[2].clone(); r.series.cell.county_fips = "01003".into(); r }, 101),
            ({ let mut r = requests[2].clone(); r.series.query_support = Digest32::blake3(b"other-query"); r }, 101),
            ({ let mut r = requests[2].clone(); r.series.source = DemandSource::WonderProvisionalOccurrence; r }, 101),
        ] {
            assert_eq!(store.fit_revision_baseline(&[requests[0].clone(), changed]).unwrap_err().code(), code);
        }
        assert_eq!(store.fit_revision_baseline(&[requests[0].clone(), requests[0].clone()]).unwrap_err().code(), 251);

        let mut sparse = requests.clone();
        for selected in sparse.iter_mut().take(2) {
            selected.vintages = schedule(&[("2026-11-01", 0), ("2026-11-02", 2)]);
        }
        let report = store.fit_revision_baseline(&sparse).unwrap();
        assert_eq!(projection(&report, &sparse[2]),
            &RevisionProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 0 }));
        assert!(report.model().factors.iter().all(|factor| factor.estimate == RevisionRateEstimate::InsufficientData));
        let mut reversed = requests[0].clone();
        reversed.vintages = schedule(&[("2026-11-02", 0), ("2026-11-01", 1)]);
        assert!(store.fit_revision_baseline(&[reversed]).is_err());
    }
}
