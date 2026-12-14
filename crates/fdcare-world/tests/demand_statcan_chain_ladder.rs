//! Native Canadian source bytes drive the exact model through the public API.
//! These synthetic captures are test inputs, never live evidence or witnesses.

use fdcare_core::count::CountCell;
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::native_statcan::{
    StatCanBatch, StatCanMetadata, StatCanValue, parse_date,
};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{
    AccessState, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_core::units::ExactRational;
use fdcare_world::demand::chain_ladder::{
    AdditionsProjection, FactorEstimate, ProjectionUnavailable,
};
use fdcare_world::demand::{
    MissingReason, NativeStatCanArchive, NativeStatCanImportedChainLadder, NativeStatCanInput,
    NativeStatCanSeriesRequest, StatCanExpectedVintage,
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
const W1: &str = "2026-05-02";
const W2: &str = "2026-05-09";
const W3: &str = "2026-05-16";

#[derive(Clone)]
struct Capture {
    manifest: SourceManifest,
    data: Vec<u8>,
    metadata: Vec<u8>,
    terms: Vec<u8>,
    registry: Vec<u8>,
}

impl Capture {
    fn new(release: &str, rows: &[(&str, &str, &str)]) -> Self {
        let end = rows.iter().map(|row| row.0).max().unwrap();
        let metadata = format!(
            r#"[{{"status":"SUCCESS","object":{{"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"{end}","releaseTime":"{release}T12:30:00Z","frequencyCode":2}}}}]"#
        ).into_bytes();
        let mut data = HEADER.to_owned();
        for (week, value, status) in rows {
            data.push_str(&format!(
                "{week},Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v1,1.1.1,{value},{status},p,,0\n"
            ));
        }
        let data = data.into_bytes();
        let terms = b"Synthetic Canadian model-test attribution terms; no publisher witness.".to_vec();
        let registry = REGISTRY.as_bytes().to_vec();
        let batch = StatCanBatch::parse(StatCanMetadata::parse(&metadata).unwrap(), &data).unwrap();
        let fetched = DcInstant::from_micros(batch.metadata.release_at.as_micros() + 1_000_000);
        let manifest = fixture_manifest(&batch, [&data, &metadata, &terms, &registry],
            "synthetic-pop-2025", fetched);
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
        let manifest = self.bytes();
        archive.import(self.digest(), NativeStatCanInput {
            manifest: &manifest, data: &self.data, metadata: &self.metadata,
            terms: &self.terms, source_registry: &self.registry,
        }).unwrap()
    }
}

/// Reproduce the frozen four-input producer formula independently of the reader.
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

fn request(archive: &NativeStatCanArchive, source: Digest32, week: &str,
    vintages: &[(Digest32, u16)]) -> NativeStatCanSeriesRequest
{
    NativeStatCanSeriesRequest {
        series: archive.snapshot(source).unwrap().series("v1", parse_date(week).unwrap()).unwrap(),
        vintages: vintages.iter().map(|&(manifest, report_lag)|
            StatCanExpectedVintage { manifest, report_lag }).collect(),
    }
}

fn projection(report: &NativeStatCanImportedChainLadder, request: &NativeStatCanSeriesRequest) -> AdditionsProjection {
    report.model().rows.iter().find(|row| row.cell == request.series.digest().to_hex()).unwrap().projection
}

fn exact(numerator: i128, denominator: i128) -> ExactRational {
    ExactRational::new(numerator, denominator).unwrap()
}

#[test]
fn authenticated_weekly_triangle_recovers_exact_factors_estimates_rights_and_replay_identity() {
    let first = Capture::new("2026-05-03", &[(W1, "60", "")]);
    let second = Capture::new("2026-05-10", &[(W1, "90", ""), (W2, "70", "")]);
    let third = Capture::new("2026-05-17", &[(W1, "100", ""), (W2, "100", ""), (W3, "65", "")]);
    let mut store = archive();
    let a = first.import(&mut store);
    let b = second.import(&mut store);
    let c = third.import(&mut store);
    let requests = vec![request(&store, a, W1, &[(a, 0), (b, 1), (c, 2)]),
        request(&store, b, W2, &[(b, 0), (c, 1)]), request(&store, c, W3, &[(c, 0)])];
    let before = store.replay_digest();
    let report = store.fit_chain_ladder(&requests).unwrap();
    assert_eq!(report.model().lag_count, 3);
    assert_eq!(report.model().factors[0].estimate, FactorEstimate::Estimated(exact(19, 13)));
    assert_eq!(report.model().factors[1].estimate, FactorEstimate::Estimated(exact(10, 9)));
    for (index, lag, observed, ultimate, additional) in [
        (0, 2, 100, exact(100, 1), exact(0, 1)),
        (1, 1, 100, exact(1000, 9), exact(100, 9)),
        (2, 0, 65, exact(950, 9), exact(365, 9)),
    ] {
        assert_eq!(projection(&report, &requests[index]), AdditionsProjection::Estimated {
            observed_at_lag: lag, observed, ultimate, additional,
        });
    }
    assert_eq!(report.inputs().len(), 3);
    let input = report.inputs().iter().find(|input| input.series() == &requests[0].series).unwrap();
    assert_eq!(input.entries().iter().map(|entry| entry.report_lag).collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(input.entries()[0].release_at,
        Some(DcInstant::from_micros(first.manifest.fetched.as_micros() - 1_000_000)));
    assert_eq!(input.entries()[0].fetched, Some(first.manifest.fetched));
    assert_eq!(input.entries()[0].data_vintage.as_deref(), Some(first.manifest.data_vintage.as_str()));
    assert_eq!(input.entries()[0].cube_end, Some(parse_date(W1).unwrap()));
    assert!(report.rights().unwrap().obligations.contains(&LicenceObligation::Attribution {
        text: Digest32::blake3(&first.terms),
    }));
    assert_eq!(store.replay_digest(), before, "fitting does not mutate source history");
    let mut reversed = archive();
    third.import(&mut reversed);
    second.import(&mut reversed);
    first.import(&mut reversed);
    let mut reversed_requests = requests.clone();
    reversed_requests.reverse();
    let replay = reversed.fit_chain_ladder(&reversed_requests).unwrap();
    assert_eq!(report.model(), replay.model());
    assert_eq!(report.rights(), replay.rights());
    assert_eq!(report.digest(), replay.digest());
}

#[test]
fn sparse_capture_slots_and_absent_rows_stay_missing_without_becoming_zero() {
    let mut store = archive();
    let a = Capture::new("2026-05-03", &[(W1, "60", "")]).import(&mut store);
    let b = Capture::new("2026-05-10", &[(W1, "100", "")]).import(&mut store);
    let c = Capture::new("2026-05-17", &[(W2, "80", "")]).import(&mut store);
    let missing = Digest32::blake3(b"explicitly absent Canadian capture");
    let selected = request(&store, a, W1, &[(a, 0), (missing, 1), (b, 3), (c, 4)]);
    let report = store.fit_chain_ladder(std::slice::from_ref(&selected)).unwrap();
    let timeline = &report.inputs()[0];
    assert_eq!(timeline.chain_ladder_row().counts,
        [Some(CountCell::Observed(60)), None, None, Some(CountCell::Observed(100)), None]);
    assert_eq!(timeline.entries()[1].missing, Some(MissingReason::VintageAbsent));
    assert_eq!(timeline.entries()[3].missing, Some(MissingReason::CellAbsent));
    assert!(report.model().factors.iter().all(|factor| factor.estimate == FactorEstimate::InsufficientData));
    assert_eq!(projection(&report, &selected),
        AdditionsProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 3 }));
    let absent = request(&store, a, W1, &[(missing, 0)]);
    let missing_report = store.fit_chain_ladder(std::slice::from_ref(&absent)).unwrap();
    assert_eq!(projection(&missing_report, &absent),
        AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
    assert!(missing_report.rights().is_none());
}

#[test]
fn downward_revisions_stay_removals_and_true_observed_zero_remains_exact() {
    let mut store = archive();
    let a = Capture::new("2026-05-10", &[(W1, "12", ""), (W2, "0", "")]).import(&mut store);
    let b = Capture::new("2026-05-17", &[(W1, "11", ""), (W2, "0", "")]).import(&mut store);
    let requests = [request(&store, a, W1, &[(a, 0), (b, 1)]), request(&store, a, W2, &[(a, 0), (b, 1)])];
    let report = store.fit_chain_ladder(&requests).unwrap();
    let factor = &report.model().factors[0];
    assert_eq!((factor.observed_pairs, factor.starting_count, factor.additions, factor.removals), (2, 12, 0, 1));
    assert_eq!(factor.estimate, FactorEstimate::Estimated(exact(1, 1)));
    assert_eq!(projection(&report, &requests[1]), AdditionsProjection::Estimated {
        observed_at_lag: 1, observed: 0, ultimate: exact(0, 1), additional: exact(0, 1),
    });
}

#[test]
fn zero_starting_counts_leave_factors_and_incomplete_cohorts_unavailable() {
    let mut store = archive();
    let a = Capture::new("2026-05-10", &[(W1, "0", ""), (W2, "0", "")]).import(&mut store);
    let b = Capture::new("2026-05-17", &[(W1, "20", "")]).import(&mut store);
    let requests = [request(&store, a, W1, &[(a, 0), (b, 1)]), request(&store, a, W2, &[(a, 0)])];
    let report = store.fit_chain_ladder(&requests).unwrap();
    assert_eq!(report.model().factors[0].estimate, FactorEstimate::ZeroDenominator);
    assert_eq!(report.model().factors[0].additions, 20);
    assert_eq!(projection(&report, &requests[1]),
        AdditionsProjection::Unavailable(ProjectionUnavailable::ZeroDenominator { lag: 0 }));
}

#[test]
fn latest_explicit_native_missing_quality_and_confidential_states_block_older_counts() {
    for (value, status, source_value) in [
        ("", ".", StatCanValue::NotAvailable), ("", "..", StatCanValue::MissingPeriod),
        ("", "...", StatCanValue::NotApplicable), ("", "x", StatCanValue::Suppressed),
        ("", "F", StatCanValue::TooUnreliable), ("0", "0s", StatCanValue::RoundedZero),
    ] {
        let mut store = archive();
        let a = Capture::new("2026-05-03", &[(W1, "20", "")]).import(&mut store);
        let b = Capture::new("2026-05-10", &[(W1, value, status)]).import(&mut store);
        let selected = request(&store, a, W1, &[(a, 0), (b, 1)]);
        let report = store.fit_chain_ladder(std::slice::from_ref(&selected)).unwrap();
        assert_eq!(report.inputs()[0].chain_ladder_row().counts, [None, None], "state {status}");
        assert_eq!(report.inputs()[0].entries()[1].value, Some(source_value));
        assert_eq!(report.inputs()[0].entries()[1].source_state, Some(source_value.status()));
        assert_eq!(projection(&report, &selected),
            AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
        assert_eq!(store.snapshot(a).unwrap().batch().observation("v1", parse_date(W1).unwrap()).unwrap().value,
            StatCanValue::Observed(20));
    }
}

#[test]
fn quality_and_revision_symbols_survive_while_a_latest_terminated_series_blocks_fitting() {
    let first = Capture::new("2026-05-03", &[(W1, "60", "E")]);
    let mut latest = Capture::new("2026-05-10", &[(W1, "90", "D")]);
    latest.data = String::from_utf8(latest.data).unwrap().replace(",p,,0\n", ",r,,0\n").into_bytes();
    latest.rebind();
    let mut store = archive();
    let a = first.import(&mut store);
    let b = latest.import(&mut store);
    let selected = request(&store, a, W1, &[(a, 0), (b, 1)]);
    let report = store.fit_chain_ladder(std::slice::from_ref(&selected)).unwrap();
    assert_eq!(report.model().factors[0].estimate, FactorEstimate::Estimated(exact(3, 2)));
    assert_eq!(report.inputs()[0].entries()[0].quality.as_deref(), Some("E"));
    assert_eq!(report.inputs()[0].entries()[1].quality.as_deref(), Some("D"));
    assert_eq!(report.inputs()[0].entries()[1].symbol.as_deref(), Some("r"));
    latest.data = String::from_utf8(latest.data).unwrap().replace(",r,,0\n", ",r,t,0\n").into_bytes();
    latest.rebind();
    let mut terminated = archive();
    first.import(&mut terminated);
    let terminal = latest.import(&mut terminated);
    let selected = request(&terminated, a, W1, &[(a, 0), (terminal, 1)]);
    let blocked = terminated.fit_chain_ladder(std::slice::from_ref(&selected)).unwrap();
    assert_eq!(blocked.inputs()[0].entries()[1].terminated, Some(true));
    assert_eq!(blocked.inputs()[0].entries()[1].value, Some(StatCanValue::Observed(90)));
    assert_eq!(blocked.inputs()[0].chain_ladder_row().counts, [None, None]);
    assert_eq!(projection(&blocked, &selected),
        AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
}

#[test]
fn omitted_confidential_and_program_small_count_history_protects_only_its_cohort() {
    for (value, status) in [("", "x"), ("1", ""), ("9", "")] {
        let mut store = archive();
        let a = Capture::new("2026-05-10", &[(W1, "12", ""), (W2, "20", "")]).import(&mut store);
        let b = Capture::new("2026-05-17", &[(W1, "11", ""), (W2, "30", "")]).import(&mut store);
        let selected = [request(&store, a, W1, &[(a, 0), (b, 1)]), request(&store, a, W2, &[(a, 0), (b, 1)])];
        let before = store.fit_chain_ladder(&selected).unwrap();
        let c = Capture::new("2026-05-24", &[(W1, value, status), (W2, "40", "")]).import(&mut store);
        let protected = store.fit_chain_ladder(&selected).unwrap();
        assert_ne!(before.digest(), protected.digest());
        assert_ne!(before.rights().unwrap().lineage, protected.rights().unwrap().lineage,
            "the omitted protection capture remains part of derived rights lineage");
        let timeline = protected.inputs().iter().find(|input| input.series() == &selected[0].series).unwrap();
        assert_eq!(timeline.protected_inputs(), [c]);
        assert_eq!(timeline.chain_ladder_row().counts, [None, None]);
        assert!(timeline.entries().iter().all(|entry|
            entry.protected && entry.source_state == Some("observed") && entry.value == Some(StatCanValue::Suppressed)));
        assert_eq!(projection(&protected, &selected[0]),
            AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
        assert_eq!(protected.model().factors[0].observed_pairs, 1);
        assert_eq!(protected.model().factors[0].estimate, FactorEstimate::Estimated(exact(3, 2)));
        assert_eq!(store.snapshot(a).unwrap().batch().observation("v1", parse_date(W1).unwrap()).unwrap().value,
            StatCanValue::Observed(12), "original source bytes remain readable");
        let revisions = store.revisions(a, b).unwrap().comparison.observed_revisions();
        assert_eq!(revisions.len(), 1);
        assert_eq!(revisions[0].reference_date, parse_date(W2).unwrap());
        assert_eq!((revisions[0].before, revisions[0].after, revisions[0].delta), (20, 30, 10));
    }
}

#[test]
fn cohorts_cannot_mix_native_support_population_declarations_or_duplicate_weeks() {
    let mut store = archive();
    let a = Capture::new("2026-05-10", &[(W1, "60", ""), (W2, "70", "")]).import(&mut store);
    let first = request(&store, a, W1, &[(a, 0)]);
    let second = request(&store, a, W2, &[(a, 0)]);
    for field in 0..6 {
        let mut changed = second.clone();
        match field {
            0 => changed.series.vector = "v2".into(),
            1 => changed.series.geography = "Quebec".into(),
            2 => changed.series.dguid = "2021A000224".into(),
            3 => changed.series.age_group = "65 years and over".into(),
            4 => changed.series.sex = "Females".into(),
            _ => changed.series.coordinate = "2.1.1".into(),
        }
        assert_eq!(store.fit_chain_ladder(&[first.clone(), changed]).unwrap_err().code(), 723);
    }
    let mut changed = second;
    changed.series.population_vintage = "different-declaration".into();
    assert_eq!(store.fit_chain_ladder(&[first.clone(), changed]).unwrap_err().code(), 726);
    assert_eq!(store.fit_chain_ladder(&[first.clone(), first.clone()]).unwrap_err().code(), 723);
    let mut changed_capture = Capture::new("2026-05-17", &[(W1, "90", "")]);
    changed_capture.data = String::from_utf8(changed_capture.data).unwrap().replace("Ontario", "Quebec").into_bytes();
    changed_capture.rebind();
    let b = changed_capture.import(&mut store);
    let changed_support = request(&store, a, W1, &[(a, 0), (b, 1)]);
    assert_eq!(store.fit_chain_ladder(&[changed_support]).unwrap_err().code(), 723);
}

#[test]
fn explicit_schedules_reject_reordered_or_recaptured_releases_and_bound_sparse_grids() {
    let first = Capture::new("2026-05-03", &[(W1, "60", "")]);
    let second = Capture::new("2026-05-10", &[(W1, "90", "")]);
    let mut recapture = first.clone();
    recapture.manifest.fetched = DcInstant::from_micros(second.manifest.fetched.as_micros() + 1_000_000);
    recapture.rebind();
    let mut store = archive();
    let a = first.import(&mut store);
    let b = second.import(&mut store);
    let old = recapture.import(&mut store);
    assert_eq!(store.fit_chain_ladder(&[]).unwrap_err().code(), 725);
    for (schedule, refusal) in [
        (vec![], 725), (vec![(a, 1024)], 251), (vec![(a, 0), (a, 1)], 251),
        (vec![(a, 1), (b, 0)], 251), (vec![(b, 0), (a, 1)], 725),
        (vec![(a, 0), (old, 1)], 725), (vec![(b, 0), (old, 1)], 725),
    ] {
        let selected = request(&store, a, W1, &schedule);
        assert_eq!(store.fit_chain_ladder(&[selected]).unwrap_err().code(), refusal);
    }
    let selected = request(&store, a, W1, &[(a, 0)]);
    assert_eq!(store.fit_chain_ladder(&vec![selected; 1025]).unwrap_err().code(), 725);
    let sparse = request(&store, a, W1, &[(a, 1023)]);
    assert_eq!(store.fit_chain_ladder(&vec![sparse; 65]).unwrap_err().code(), 251,
        "65 sparse rows still require a rectangle larger than 65,536 cells");
}

#[test]
fn model_identity_binds_admission_and_source_quality_even_when_exact_counts_match() {
    let first = Capture::new("2026-05-03", &[(W1, "60", "")]);
    let second = Capture::new("2026-05-10", &[(W1, "90", "")]);
    let mut store = archive();
    let a = first.import(&mut store);
    let b = second.import(&mut store);
    let selected = request(&store, a, W1, &[(a, 0), (b, 1)]);
    let report = store.fit_chain_ladder(std::slice::from_ref(&selected)).unwrap();
    let registry = format!("{REGISTRY}\n# Independently pinned current admission\n");
    let mut readmitted = NativeStatCanArchive::new(registry.as_bytes()).unwrap();
    first.import(&mut readmitted);
    second.import(&mut readmitted);
    let changed_admission = readmitted.fit_chain_ladder(std::slice::from_ref(&selected)).unwrap();
    assert_eq!(report.model(), changed_admission.model());
    assert_ne!(report.digest(), changed_admission.digest());
    let mut changed = second.clone();
    changed.data = String::from_utf8(changed.data).unwrap().replace(",90,,p,", ",90,D,r,").into_bytes();
    changed.rebind();
    let mut quality = archive();
    first.import(&mut quality);
    let c = changed.import(&mut quality);
    let changed_report = quality.fit_chain_ladder(&[request(&quality, a, W1, &[(a, 0), (c, 1)])]).unwrap();
    assert_eq!(report.model(), changed_report.model());
    assert_ne!(report.digest(), changed_report.digest());
}

#[test]
fn omitted_protection_inputs_count_toward_the_model_metadata_budget() {
    let first_week = parse_date("2026-01-03").unwrap();
    let weeks: Vec<_> = (0..256).map(|offset|
        CivilDate::from_unix_days(first_week.to_unix_days() + offset * 7).unwrap().to_string()).collect();
    let observed: Vec<_> = weeks.iter().map(|week| (week.as_str(), "60", "")).collect();
    let hidden: Vec<_> = weeks.iter().map(|week| (week.as_str(), "", "x")).collect();
    let release = parse_date("2031-01-01").unwrap();
    let mut store = archive();
    let first = Capture::new(&release.to_string(), &observed).import(&mut store);
    let requests: Vec<_> = weeks.iter().map(|week| request(&store, first, week, &[(first, 0)])).collect();
    for day in 1..=256 {
        let at = CivilDate::from_unix_days(release.to_unix_days() + day).unwrap();
        Capture::new(&at.to_string(), &hidden).import(&mut store);
    }
    let before = store.replay_digest();
    assert_eq!(store.fit_chain_ladder(&requests).unwrap_err().code(), 251,
        "256 selected slots plus 65,536 omitted protection identities exceed the metadata budget");
    assert_eq!(store.replay_digest(), before);
}

#[test]
fn extreme_authenticated_development_refuses_arithmetic_overflow_without_mutating_history() {
    let maximum = u64::MAX.to_string();
    let mut store = archive();
    let a = Capture::new("2026-05-03", &[(W1, "10", "")]).import(&mut store);
    let b = Capture::new("2026-05-10", &[(W1, &maximum, ""), (W2, "10", "")]).import(&mut store);
    let c = Capture::new("2026-05-17", &[(W2, &maximum, ""), (W3, &maximum, "")]).import(&mut store);
    let requests = [request(&store, a, W1, &[(a, 0), (b, 1)]),
        request(&store, b, W2, &[(b, 1), (c, 2)]), request(&store, c, W3, &[(c, 0)])];
    let before = store.replay_digest();
    assert_eq!(store.fit_chain_ladder(&requests).unwrap_err().code(), 107);
    assert_eq!(store.replay_digest(), before);
}


mod revision_baseline {
    use super::*;
    use fdcare_world::demand::NativeStatCanImportedRevisionBaseline;
    use fdcare_world::demand::revision::{RevisionProjection, RevisionProjectionStep, RevisionRateEstimate};

    fn fixture() -> (NativeStatCanArchive, Vec<NativeStatCanSeriesRequest>, [Capture; 2]) {
        let captures = [
            Capture::new("2026-05-17", &[(W1, "12", ""), (W2, "18", ""), (W3, "60", "")]),
            Capture::new("2026-05-24", &[(W1, "11", ""), (W2, "28", ""), (W3, "60", "")]),
        ];
        let mut store = archive();
        let first = captures[0].import(&mut store);
        let second = captures[1].import(&mut store);
        let requests = vec![
            request(&store, first, W1, &[(first, 0), (second, 1)]),
            request(&store, first, W2, &[(first, 0), (second, 1)]),
            request(&store, first, W3, &[(first, 0)]),
        ];
        (store, requests, captures)
    }

    fn projection<'a>(report: &'a NativeStatCanImportedRevisionBaseline, request: &NativeStatCanSeriesRequest)
        -> &'a RevisionProjection
    {
        &report.model().rows.iter().find(|row| row.cell == request.series.digest().to_hex()).unwrap().projection
    }

    #[test]
    fn native_canadian_revisions_fit_separate_components_and_bind_source_provenance() {
        let (store, requests, captures) = fixture();
        let original = store.replay_digest();
        let report = store.fit_revision_baseline(&requests).unwrap();
        let additions = store.fit_chain_ladder(&requests).unwrap();
        assert_eq!(report.model().factors[0].estimate, RevisionRateEstimate::Estimated {
            additions: exact(1, 3), removals: exact(1, 30),
        });
        assert_eq!(projection(&report, &requests[2]), &RevisionProjection::Estimated {
            observed_at_lag: 0, observed: 60, ultimate: exact(78, 1), net_change: exact(18, 1),
            steps: vec![RevisionProjectionStep {
                lag: 0, starting: exact(60, 1), added: exact(20, 1), removed: exact(2, 1), projected: exact(78, 1),
            }],
        });
        assert_eq!(report.inputs().iter().map(|input| input.digest()).collect::<Vec<_>>(),
            additions.inputs().iter().map(|input| input.digest()).collect::<Vec<_>>());
        assert_eq!(report.rights(), additions.rights());
        assert_ne!(report.digest(), additions.digest());
        assert_eq!(store.replay_digest(), original);
        let mut reordered = requests;
        reordered.reverse();
        for changed_admission in [false, true] {
            let registry = if changed_admission {
                format!("{REGISTRY}\n# Independently pinned current admission\n")
            } else { REGISTRY.to_owned() };
            let mut replay = NativeStatCanArchive::new(registry.as_bytes()).unwrap();
            for capture in captures.iter().rev() { capture.import(&mut replay); }
            let replay = replay.fit_revision_baseline(&reordered).unwrap();
            assert_eq!(report.model(), replay.model());
            assert_eq!(report.rights(), replay.rights());
            assert_eq!(report.digest() == replay.digest(), !changed_admission);
        }
    }

    #[test]
    fn canadian_revision_fit_preserves_confidential_history_and_latest_source_quality() {
        for (value, status, omitted) in [
            ("", "x", true), ("8", "", true), ("", ".", false), ("", "F", false), ("0", "0s", false),
        ] {
            let (mut store, mut requests, _) = fixture();
            let before = store.fit_revision_baseline(&requests).unwrap();
            let hidden = Capture::new("2026-05-31", &[(W3, value, status)]);
            let pin = hidden.import(&mut store);
            if !omitted { requests[2].vintages.push(StatCanExpectedVintage { manifest: pin, report_lag: 1 }); }
            let report = store.fit_revision_baseline(&requests).unwrap();
            assert_eq!(projection(&report, &requests[2]),
                &RevisionProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
            let input = report.inputs().iter().find(|input| input.series() == &requests[2].series).unwrap();
            assert!(input.chain_ladder_row().counts.iter().all(Option::is_none));
            if omitted { assert_eq!(input.protected_inputs(), &[pin]); }
            assert!(report.rights().unwrap().dominates(&hidden.manifest.rights));
            assert_ne!(before.digest(), report.digest());
        }
    }

    #[test]
    fn canadian_revision_fit_preserves_support_exposure_release_sparse_lag_and_budget_checks() {
        let (mut store, requests, captures) = fixture();
        for (changed, code) in [
            ({ let mut r = requests[2].clone(); r.series.population_vintage = "other-population".into(); r }, 726),
            ({ let mut r = requests[2].clone(); r.series.vector = "v2".into(); r }, 723),
            ({ let mut r = requests[2].clone(); r.series.geography = "Quebec".into(); r }, 723),
            ({ let mut r = requests[2].clone(); r.series.age_group = "65 years and over".into(); r }, 723),
        ] {
            assert_eq!(store.fit_revision_baseline(&[requests[0].clone(), changed]).unwrap_err().code(), code);
        }
        assert_eq!(store.fit_revision_baseline(&[requests[0].clone(), requests[0].clone()]).unwrap_err().code(), 723);
        let first = captures[0].digest();
        let second = captures[1].digest();
        let reversed = request(&store, first, W1, &[(second, 0), (first, 1)]);
        assert_eq!(store.fit_revision_baseline(&[reversed]).unwrap_err().code(), 725);
        let mut recapture = captures[0].clone();
        recapture.manifest.fetched = DcInstant::from_micros(captures[1].manifest.fetched.as_micros() + 1_000_000);
        recapture.rebind();
        let old = recapture.import(&mut store);
        let selected = request(&store, first, W1, &[(first, 0), (old, 1)]);
        assert_eq!(store.fit_revision_baseline(&[selected]).unwrap_err().code(), 725);
        let sparse = request(&store, first, W1, &[(first, 1023)]);
        assert_eq!(store.fit_revision_baseline(&vec![sparse; 65]).unwrap_err().code(), 251);
        let mut sparse = requests;
        for selected in sparse.iter_mut().take(2) { selected.vintages[1].report_lag = 2; }
        let report = store.fit_revision_baseline(&sparse).unwrap();
        assert_eq!(projection(&report, &sparse[2]),
            &RevisionProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 0 }));
        assert!(report.model().factors.iter().all(|factor| factor.estimate == RevisionRateEstimate::InsufficientData));
    }

    #[test]
    fn revision_projection_survives_when_the_separate_additions_only_product_overflows() {
        let mut store = archive();
        let start = parse_date("2026-06-01").unwrap().to_unix_days();
        let mut schedule = Vec::new();
        for lag in 0..=128_u16 {
            let release = CivilDate::from_unix_days(start + i64::from(lag)).unwrap().to_string();
            let (first, second) = if lag % 2 == 0 { ("0", "10") } else { ("10", "0") };
            let pin = Capture::new(&release, &[(W1, first, ""), (W2, second, ""), (W3, "60", "")]).import(&mut store);
            schedule.push((pin, lag));
        }
        let first = schedule[0].0;
        let requests = vec![request(&store, first, W1, &schedule), request(&store, first, W2, &schedule),
            request(&store, first, W3, &[(first, 0)])];
        let original = store.replay_digest();
        assert_eq!(store.fit_chain_ladder(&requests).unwrap_err().code(), 107);
        let report = store.fit_revision_baseline(&requests).unwrap();
        assert!(report.model().factors.iter().all(|factor|
            factor.estimate == RevisionRateEstimate::Estimated { additions: exact(1, 1), removals: exact(1, 1) }));
        let RevisionProjection::Estimated { ultimate, net_change, steps, .. } = projection(&report, &requests[2])
            else { panic!("bounded revision model must remain available"); };
        assert_eq!(*ultimate, exact(60, 1));
        assert_eq!(*net_change, exact(0, 1));
        assert_eq!(steps.len(), 128);
        assert!(steps.iter().all(|step| step.starting == exact(60, 1)
            && step.added == exact(60, 1) && step.removed == exact(60, 1) && step.projected == exact(60, 1)));
        assert_eq!(store.replay_digest(), original);
    }
}
