//! Synthetic native StatCan captures exercise the producer's unchanged
//! four-input lineage through the public archive API. No fixture is a witness.

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_statcan::{
    StatCanBatch, StatCanMetadata, StatCanValue, parse_date,
};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LicenceObligation, LineageNode,
    OdblClass, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::demand::{
    MissingReason, NativeStatCanArchive, NativeStatCanInput, StatCanExpectedVintage,
};

const REGISTRY: &str = r#"[[source]]
id = "1.22"
name = "Statistics Canada Provisional Mortality"
publisher = "Statistics Canada"
tier = "T1"
disposition = "Admitted"
access = "public WDS"
verification = "V"
status = "active"
milestone = "M0"
"#;
const HEADER: &str = "REF_DATE,GEO,DGUID,Age group,Sex,UOM,UOM_ID,SCALAR_FACTOR,SCALAR_ID,VECTOR,COORDINATE,VALUE,STATUS,SYMBOL,TERMINATED,DECIMALS\n";
const WEEK: &str = "2026-05-02";

#[derive(Clone)]
struct Capture {
    manifest: SourceManifest,
    data: Vec<u8>,
    metadata: Vec<u8>,
    terms: Vec<u8>,
    registry: Vec<u8>,
}

impl Capture {
    fn new(release: &str, rows: &[(u32, &str, &str)]) -> Self {
        let metadata = format!(
            r#"[{{"status":"SUCCESS","object":{{"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"2026-05-02","releaseTime":"{release}T12:30:00Z","frequencyCode":2}}}}]"#
        ).into_bytes();
        let mut data = HEADER.to_owned();
        for (vector, value, status) in rows {
            data.push_str(&format!(
                "{WEEK},Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v{vector},1.1.{vector},{value},{status},p,,0\n"
            ));
        }
        let data = data.into_bytes();
        let terms = b"Synthetic Canadian attribution terms; no publisher witness.".to_vec();
        let registry = REGISTRY.as_bytes().to_vec();
        let batch = StatCanBatch::parse(StatCanMetadata::parse(&metadata).unwrap(), &data).unwrap();
        let fetched = DcInstant::from_micros(batch.metadata.release_at.as_micros() + 1_000_000);
        let manifest = fixture_manifest(&batch, [&data, &metadata, &terms, &registry], "synthetic-pop-2025", fetched);
        Self { manifest, data, metadata, terms, registry }
    }

    fn rebind(&mut self) {
        let batch = StatCanBatch::parse(StatCanMetadata::parse(&self.metadata).unwrap(), &self.data).unwrap();
        self.manifest = fixture_manifest(&batch, [&self.data, &self.metadata, &self.terms, &self.registry],
            self.manifest.pop_vintage.as_deref().unwrap(), self.manifest.fetched);
    }

    fn bytes(&self) -> Vec<u8> { format!("{}\n", self.manifest.to_canonical_json()).into_bytes() }

    fn digest(&self) -> Digest32 { Digest32::blake3(&self.bytes()) }

    fn import(&self, archive: &mut NativeStatCanArchive) -> Digest32 {
        archive.import(self.digest(), self.input(&self.bytes())).unwrap()
    }

    fn input<'a>(&'a self, manifest: &'a [u8]) -> NativeStatCanInput<'a> {
        NativeStatCanInput {
            manifest, data: &self.data, metadata: &self.metadata, terms: &self.terms,
            source_registry: &self.registry,
        }
    }
}

/// Independent reproduction of the producer's frozen source manifest formula.
fn fixture_manifest(batch: &StatCanBatch, inputs: [&[u8]; 4], population: &str, fetched: DcInstant) -> SourceManifest {
    let digests = inputs.map(Digest32::blake3);
    let lineage = LineageNode {
        inputs: digests.into_iter().zip([InputRole::ValueSource, InputRole::Selection,
            InputRole::Selection, InputRole::Selection]).collect(),
        transform: Digest32::blake3(b"fdcare:statcan-native-capture:v1\0"),
        odbl: OdblClass::NotDerived,
    }.digest();
    let mut declaration = b"fdcare:statcan:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(lineage.as_bytes());
    let mut rights = SourceRights::public_core(lineage, digests[2]);
    rights.obligations.insert(LicenceObligation::Attribution { text: digests[2] });
    SourceManifest {
        wire_version: ManifestVersion::V2, resolver: None, source_id: "1.22".into(),
        tape_lane: "statcan-13-10-0768".into(), domain: "ca-native-mortality-observation".into(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000)).unwrap(),
        fetched, data_vintage: batch.metadata.vintage_key(), pop_vintage: Some(population.into()),
        cas_blake3: digests[0], content_sha256: Sha256::digest(inputs[0]),
        terms_sha256: Sha256::digest(inputs[2]), rights, edition: None,
        access: AccessState::OperatorControlled, acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)),
        freshness: batch.metadata.capture_freshness(fetched).unwrap(),
        capture_status: CaptureStatus::OperatorProvided { byte_len: inputs[0].len() as u64 },
    }
}

fn archive() -> NativeStatCanArchive { NativeStatCanArchive::new(REGISTRY.as_bytes()).unwrap() }
fn week() -> CivilDate { parse_date(WEEK).unwrap() }
fn slot(manifest: Digest32, report_lag: u16) -> StatCanExpectedVintage { StatCanExpectedVintage { manifest, report_lag } }

#[test]
fn native_replay_authenticates_all_inputs_preserves_support_and_is_order_independent() {
    let first = Capture::new("2026-05-03", &[(1, "12", ""), (2, "0", "")]);
    let second = Capture::new("2026-06-03", &[(1, "11", ""), (2, "0", "")]);
    let mut forward = archive();
    let a = first.import(&mut forward);
    let b = second.import(&mut forward);
    let mut reversed = archive();
    second.import(&mut reversed);
    first.import(&mut reversed);
    assert_eq!(forward.manifest_index(), vec![a, b]);
    assert_eq!(forward.replay_digest(), reversed.replay_digest());
    let pin = forward.replay_digest();
    first.import(&mut forward);
    assert_eq!(forward.replay_digest(), pin, "exact reimport is idempotent");
    let snapshot = forward.snapshot(a).unwrap();
    assert_eq!(snapshot.manifest(), &first.manifest);
    assert_eq!(snapshot.digest(), a);
    assert_eq!(snapshot.batch().source_digest, Digest32::blake3(&first.data));
    assert_eq!(snapshot.batch().metadata.content_digest, Digest32::blake3(&first.metadata));
    assert_eq!(snapshot.normalized_digest(), snapshot.batch().canonical_digest());
    let series = snapshot.series("v1", week()).unwrap();
    assert_eq!(series.geography, "Ontario");
    assert_eq!(series.dguid, "2021A000235");
    assert_eq!(series.age_group, "All ages");
    assert_eq!(series.sex, "Both sexes");
    assert_eq!(series.coordinate, "1.1.1");
    assert_eq!(series.population_vintage, "synthetic-pop-2025");
    assert_eq!(snapshot.series("v99", week()).unwrap_err().code(), 723);
    let timeline = forward.timeline(&series, &[slot(a, 0), slot(b, 1)]).unwrap();
    assert_eq!(timeline.digest(), reversed.timeline(&series, &[slot(a, 0), slot(b, 1)]).unwrap().digest());
    assert_eq!(timeline.entries()[0].value, Some(StatCanValue::Observed(12)));
    assert_eq!(timeline.entries()[1].value, Some(StatCanValue::Observed(11)));
    assert!(timeline.rights().unwrap().obligations.contains(&LicenceObligation::Attribution {
        text: Digest32::blake3(&first.terms),
    }));
}

#[test]
fn exact_revisions_preserve_signed_counts_and_all_source_state_changes() {
    let first = Capture::new("2026-05-03", &[(1, "12", ""), (2, "0", ""), (3, "18", ""), (4, "", "F")]);
    let second = Capture::new("2026-06-03", &[(1, "11", ""), (2, "0", ""), (4, "", ".."), (5, "24", "")]);
    let mut archive = archive();
    let a = first.import(&mut archive);
    let b = second.import(&mut archive);
    let report = archive.revisions(a, b).unwrap();
    assert_eq!(report.comparison.compared_observation_count, 5);
    assert_eq!(report.comparison.unchanged_observation_count, 1);
    assert_eq!(report.comparison.changes.len(), 4);
    let numbers = report.comparison.observed_revisions();
    assert_eq!(numbers.len(), 1);
    assert_eq!((numbers[0].before, numbers[0].after, numbers[0].delta), (12, 11, -1));
    assert_eq!(report.comparison.changes.iter().filter(|change| change.kind() == "published").count(), 1);
    assert_eq!(report.comparison.changes.iter().filter(|change| change.kind() == "disappeared").count(), 1);
    assert!(report.protected_inputs().is_empty());
    assert_eq!((report.from, report.to), (a, b));
    assert_eq!(archive.revisions(b, a).unwrap_err().code(), 725);
    assert_eq!(archive.revisions(a, a).unwrap_err().code(), 725);
    let third = Capture::new("2026-07-03", &[(1, "10", "")]).import(&mut archive);
    assert_eq!(archive.revisions(a, third).unwrap_err().code(), 725);
    assert_eq!(archive.revisions(b, third).unwrap().comparison.observed_revisions()[0].delta, -1);
}

#[test]
fn native_states_and_sparse_lags_never_become_zero_or_an_invented_interval() {
    let first = Capture::new("2026-05-03", &[(1, "20", ""), (2, "0", "")]);
    let second = Capture::new("2026-06-03", &[(1, "", ".."), (2, "0", "0s")]);
    let third = Capture::new("2026-07-03", &[(3, "", "F")]);
    let mut archive = archive();
    let a = first.import(&mut archive);
    let b = second.import(&mut archive);
    let c = third.import(&mut archive);
    let missed = Digest32::blake3(b"an explicitly missed synthetic capture");
    let series = archive.snapshot(a).unwrap().series("v1", week()).unwrap();
    let timeline = archive.timeline(&series, &[slot(a, 0), slot(missed, 2), slot(b, 3), slot(c, 5)]).unwrap();
    let entries = timeline.entries();
    assert_eq!(entries.iter().map(|entry| entry.report_lag).collect::<Vec<_>>(), [0, 2, 3, 5]);
    assert_eq!(entries[0].value, Some(StatCanValue::Observed(20)));
    assert_eq!(entries[1].missing, Some(MissingReason::VintageAbsent));
    assert_eq!(entries[1].value, None);
    assert_eq!(entries[2].value, Some(StatCanValue::MissingPeriod));
    assert_eq!(entries[2].missing, None);
    assert_eq!(entries[3].missing, Some(MissingReason::CellAbsent));
    assert_eq!(entries[3].value, None);
    let zero_series = archive.snapshot(a).unwrap().series("v2", week()).unwrap();
    let zero = archive.timeline(&zero_series, &[slot(a, 0), slot(b, 1)]).unwrap();
    assert_eq!(zero.entries()[0].value, Some(StatCanValue::Observed(0)));
    assert_eq!(zero.entries()[1].value, Some(StatCanValue::RoundedZero));
    assert_eq!(zero.entries()[1].value.unwrap().count_cell(), None);
    assert_eq!(archive.timeline(&series, &[]).unwrap_err().code(), 725);
    assert!(archive.timeline(&series, &[slot(a, 0), slot(b, 0)]).is_err());
    assert!(archive.timeline(&series, &[slot(a, 0), slot(a, 1)]).is_err());
}

#[test]
fn confidential_history_protects_derivatives_even_when_omitted_from_the_schedule_or_pair() {
    let first = Capture::new("2026-05-03", &[(1, "12", ""), (2, "25", "")]);
    let second = Capture::new("2026-06-03", &[(1, "11", ""), (2, "26", "")]);
    let protected = Capture::new("2026-07-03", &[(1, "", "x"), (2, "27", "")]);
    let mut archive = archive();
    let a = first.import(&mut archive);
    let b = second.import(&mut archive);
    let c = protected.import(&mut archive);
    let series = archive.snapshot(a).unwrap().series("v1", week()).unwrap();
    let timeline = archive.timeline(&series, &[slot(a, 0), slot(b, 1)]).unwrap();
    assert_eq!(timeline.protected_inputs(), [c]);
    for entry in timeline.entries() {
        assert_eq!(entry.value, Some(StatCanValue::Suppressed));
        assert_eq!(entry.source_state, Some("observed"), "original state is separate from derived protection");
        assert_eq!(entry.value.unwrap().count_cell(), None, "Canada x is not a WONDER interval");
        assert!(entry.protected);
    }
    let report = archive.revisions(a, b).unwrap();
    assert_eq!(report.protected_inputs(), [c]);
    let revisions = report.comparison.observed_revisions();
    assert_eq!(revisions.len(), 1, "only the independent unprotected series has a numeric revision");
    assert_eq!(revisions[0].vector, "v2");
    let change = report.comparison.changes.iter()
        .find(|change| change.after().unwrap().vector == "v1").unwrap();
    assert_eq!(change.delta(), None);
    assert!(!change.to_json_line().contains("\"before\":12"));
    assert_eq!(archive.snapshot(a).unwrap().batch().observation("v1", week()).unwrap().value,
        StatCanValue::Observed(12), "the original immutable capture is not rewritten");
}

#[test]
fn old_recapture_does_not_advance_release_order_or_freshness_and_conflicts_are_atomic() {
    let first = Capture::new("2026-05-03", &[(1, "12", "")]);
    let second = Capture::new("2026-06-03", &[(1, "13", "")]);
    let mut recapture = first.clone();
    recapture.manifest.fetched = DcInstant::from_micros(second.manifest.fetched.as_micros() + 86_400_000_000);
    recapture.rebind();
    let mut archive = archive();
    let a = first.import(&mut archive);
    let b = second.import(&mut archive);
    let recaptured = recapture.import(&mut archive);
    assert_eq!(archive.manifest_index(), [a, recaptured, b]);
    assert_eq!(archive.snapshot(recaptured).unwrap().batch().metadata, archive.snapshot(a).unwrap().batch().metadata);
    let report = archive.revisions(a, recaptured).unwrap();
    assert!(report.comparison.changes.is_empty());
    assert_eq!(report.comparison.unchanged_observation_count, 1);
    let series = archive.snapshot(a).unwrap().series("v1", week()).unwrap();
    assert_eq!(archive.timeline(&series, &[slot(a, 0), slot(recaptured, 1)]).unwrap_err().code(), 725,
        "recapture is not another reporting lag");
    let mut conflict = first.clone();
    conflict.data = String::from_utf8(conflict.data).unwrap().replace(",12,,", ",15,,").into_bytes();
    conflict.manifest.fetched = DcInstant::from_micros(first.manifest.fetched.as_micros() + 2_000_000);
    conflict.rebind();
    let before = archive.replay_digest();
    assert_eq!(archive.import(conflict.digest(), conflict.input(&conflict.bytes())).unwrap_err().code(), 248);
    assert_eq!(before, archive.replay_digest());
    let old = archive.snapshot(recaptured).unwrap().batch();
    assert_eq!(old.metadata.freshness(parse_date("2026-06-17").unwrap()).unwrap(),
        FreshnessState::Stale { silent_days: 46 });
}

#[test]
fn each_original_input_and_every_manifest_field_are_verified_before_mutation() {
    let capture = Capture::new("2026-05-03", &[(1, "12", "")]);
    let mut archive = archive();
    let baseline = archive.replay_digest();
    for part in 0..5 {
        let mut changed = capture.clone();
        let mut manifest = changed.bytes();
        match part {
            0 => manifest.push(b' '),
            1 => changed.data.push(b' '),
            2 => changed.metadata.push(b' '),
            3 => changed.terms.push(b' '),
            _ => changed.registry.push(b' '),
        }
        assert!(archive.import(capture.digest(), changed.input(&manifest)).is_err(), "unauthenticated input {part} accepted");
        assert_eq!(baseline, archive.replay_digest());
        assert!(archive.manifest_index().is_empty());
    }
    for field in 0..4 {
        let mut changed = capture.clone();
        match field {
            0 => changed.manifest.rights.obligations.clear(),
            1 => changed.manifest.pii_stripped_attestation = None,
            2 => changed.manifest.domain = "invented-domain".into(),
            _ => changed.manifest.access = AccessState::BulkDownload,
        }
        let bytes = changed.bytes();
        assert!(archive.import(Digest32::blake3(&bytes), changed.input(&bytes)).is_err(),
            "a newly hashed but semantically weakened manifest was accepted");
        assert_eq!(baseline, archive.replay_digest());
    }
}

#[test]
fn source_admission_terms_and_population_declarations_cannot_be_silently_rebound() {
    let first = Capture::new("2026-05-03", &[(1, "12", "")]);
    let mut archive = archive();
    let a = first.import(&mut archive);
    let baseline = archive.replay_digest();
    let mut terms = Capture::new("2026-06-03", &[(1, "11", "")]);
    terms.terms = b"Synthetic changed terms without readmission".to_vec();
    terms.rebind();
    assert_eq!(archive.import(terms.digest(), terms.input(&terms.bytes())).unwrap_err().code(), 260);
    assert_eq!(baseline, archive.replay_digest());
    let changed_registry = REGISTRY.replace("public WDS", "different access basis");
    let mut changed_admission = NativeStatCanArchive::new(changed_registry.as_bytes()).unwrap();
    assert_eq!(changed_admission.import(first.digest(), first.input(&first.bytes())).unwrap_err().code(), 250);
    assert!(NativeStatCanArchive::new(REGISTRY.replace("Admitted", "Excluded").as_bytes()).is_err());
    let mut exposure = Capture::new("2026-06-03", &[(1, "11", "")]);
    exposure.manifest.pop_vintage = Some("synthetic-pop-2026".into());
    exposure.rebind();
    let b = exposure.import(&mut archive);
    assert_eq!(archive.revisions(a, b).unwrap_err().code(), 726);
    let series = archive.snapshot(a).unwrap().series("v1", week()).unwrap();
    assert_eq!(archive.timeline(&series, &[slot(a, 0), slot(b, 1)]).unwrap_err().code(), 726);
}

#[test]
fn changed_vector_support_and_future_source_clocks_never_become_comparable() {
    let first = Capture::new("2026-05-03", &[(1, "12", "")]);
    let mut second = Capture::new("2026-06-03", &[(1, "11", "")]);
    second.data = String::from_utf8(second.data).unwrap().replace("Ontario", "Quebec").into_bytes();
    second.rebind();
    let mut archive = archive();
    let a = first.import(&mut archive);
    let b = second.import(&mut archive);
    assert!(archive.revisions(a, b).is_err());
    let series = archive.snapshot(a).unwrap().series("v1", week()).unwrap();
    assert_eq!(archive.timeline(&series, &[slot(a, 0), slot(b, 1)]).unwrap_err().code(), 723);
    let mut future = first.clone();
    future.manifest.fetched = DcInstant::from_micros(future.manifest.fetched.as_micros() - 2_000_000);
    let bytes = future.bytes();
    let before = archive.replay_digest();
    assert!(archive.import(Digest32::blake3(&bytes), future.input(&bytes)).is_err());
    assert_eq!(before, archive.replay_digest());
}
