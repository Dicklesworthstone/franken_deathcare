//! Synthetic aggregate captures exercise the shared S0 codec end to end.
//! These generated inputs are unit-test data, never evidence of a live pull.

use fdcare_core::count::CountCell;
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
use fdcare_core::rights::{AccessState, FreshnessState, LicenceObligation};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_core::units::{DeathBasis, ExactRational};
use fdcare_world::demand::chain_ladder::{
    AdditionsProjection, FactorEstimate, ProjectionUnavailable, fit_additions_baseline,
};
use fdcare_world::demand::{
    DemandArchive, DemandCellKey, DemandCount, DemandSeries, DemandSeriesRequest, DemandSource,
    ExpectedVintage, MissingReason, RevisionCause, RevisionChange,
};

const RESIDENCE: DemandSource = DemandSource::WonderProvisionalResidence;
const OCCURRENCE: DemandSource = DemandSource::WonderProvisionalOccurrence;

struct Capture {
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
}

impl Capture {
    fn new(source: DemandSource, vintage: &str, release: i64, rows: &[(&str, &str)]) -> Self {
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (region, value) in rows {
            text.push_str(&format!(
                "q-deaths,2026-10,{},{region},30,{value}\n",
                source.measurand()
            ));
        }
        let content = text.into_bytes();
        let terms = b"Synthetic confirmed WONDER terms for offline unit tests".to_vec();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let policy = source_policy("1.02", source.lane()).unwrap();
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2,
            content_len: Some(content.len() as u64),
            source_id: "1.02".into(),
            resolver_lane: source.lane().into(),
            adapter: ADAPTER_ID.into(),
            endpoint_url: "https://wonder.cdc.gov/mcd-icd10-provisional.html".into(),
            fetched: DcInstant::from_secs(release + 1).unwrap(),
            release_available_lo: DcInstant::from_secs(release).unwrap(),
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).unwrap(),
            data_vintage: vintage.into(),
            pop_vintage: Some("PEP-2025".into()),
            content_digest,
            terms_digest,
            content_sha256: Sha256::digest(&content),
            terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest),
            lane: policy.licence_lane,
            edition: Some("source-edition-a".into()),
            access: AccessState::OperatorControlled,
            acquisition: None,
            pii_stripped_attestation: None,
            freshness: FreshnessState::Current,
            max_age_seconds: policy.max_age_seconds,
        };
        Self {
            manifest,
            content,
            terms,
        }
    }

    fn periods(vintage: &str, release: i64, rows: &[(&str, &str)]) -> Self {
        let mut capture = Self::new(RESIDENCE, vintage, release, &[("US-TX", "0,observed")]);
        let mut text = format!("{OBSERVATION_HEADER}\n");
        for (period, value) in rows {
            text.push_str(&format!(
                "q-deaths,{period},{},US-TX,30,{value}\n",
                RESIDENCE.measurand()
            ));
        }
        capture.content = text.into_bytes();
        capture.refresh();
        capture
    }

    fn refresh(&mut self) {
        self.manifest.content_len = match self.manifest.wire_version {
            ManifestVersion::V1 => None,
            ManifestVersion::V2 => Some(self.content.len() as u64),
        };
        self.manifest.content_digest = Digest32::blake3(&self.content);
        self.manifest.terms_digest = Digest32::blake3(&self.terms);
        self.manifest.content_sha256 = Sha256::digest(&self.content);
        self.manifest.terms_sha256 = Sha256::digest(&self.terms);
        let policy = source_policy(&self.manifest.source_id, &self.manifest.resolver_lane).unwrap();
        self.manifest.rights =
            policy.rights(self.manifest.content_digest, self.manifest.terms_digest);
        self.manifest.lane = policy.licence_lane;
        self.manifest.max_age_seconds = policy.max_age_seconds;
    }

    fn bytes(&self) -> Vec<u8> {
        self.manifest.to_canonical_bytes().unwrap()
    }

    fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.bytes())
    }

    fn import(&self, archive: &mut DemandArchive) -> Digest32 {
        archive
            .import_aggregate(self.digest(), &self.bytes(), &self.content, &self.terms)
            .unwrap()
    }
}

fn key(source: DemandSource, region: &str) -> DemandCellKey {
    DemandCellKey {
        question: "q-deaths".into(),
        slot: "2026-10".into(),
        measurand: source.measurand().into(),
        region: region.into(),
        horizon_days: 30,
    }
}

fn series(source: DemandSource, region: &str) -> DemandSeries {
    DemandSeries {
        source,
        population_vintage: "PEP-2025".into(),
        key: key(source, region),
    }
}

fn expected(schedule: &[(&str, u16)]) -> Vec<ExpectedVintage> {
    schedule
        .iter()
        .map(|(vintage, lag)| ExpectedVintage {
            data_vintage: (*vintage).into(),
            report_lag: *lag,
        })
        .collect()
}

#[test]
fn real_shared_codec_preserves_basis_exposure_edition_rights_and_all_count_states() {
    let mut capture = Capture::new(
        RESIDENCE,
        "v1",
        100,
        &[
            ("A", "0,observed"),
            ("B", "12000000,observed"),
            ("C", ",suppressed"),
            ("D", ",withdrawn"),
            ("E", ",source-gone"),
        ],
    );
    capture.manifest.acquisition = Some("test-acquisition".into());
    capture.manifest.pii_stripped_attestation = Some(Digest32::blake3(b"test attestation"));
    let mut archive = DemandArchive::new();
    let id = capture.import(&mut archive);
    let snapshot = archive.snapshot(id).unwrap();
    assert_eq!(snapshot.digest(), capture.digest());
    assert_eq!(snapshot.source(), RESIDENCE);
    assert_eq!(snapshot.source().basis(), DeathBasis::Residence);
    assert_eq!(snapshot.manifest(), &capture.manifest);
    assert_eq!(
        snapshot.manifest().content_len,
        Some(capture.content.len() as u64)
    );
    assert_eq!(snapshot.manifest().pop_vintage.as_deref(), Some("PEP-2025"));
    assert_eq!(
        snapshot.manifest().edition.as_deref(),
        Some("source-edition-a")
    );
    assert_eq!(
        snapshot.manifest().acquisition.as_deref(),
        Some("test-acquisition")
    );
    for (region, count) in [
        ("A", DemandCount::Count(CountCell::Observed(0))),
        ("B", DemandCount::Count(CountCell::Observed(12))),
        ("C", DemandCount::Count(CountCell::wonder_suppressed())),
        ("D", DemandCount::Withdrawn),
        ("E", DemandCount::SourceGone),
    ] {
        assert_eq!(snapshot.cells().get(&key(RESIDENCE, region)), Some(&count));
    }
    let requested = series(RESIDENCE, "B");
    let timeline = archive
        .timeline(&requested, &expected(&[("v1", 0)]))
        .unwrap();
    assert_eq!(timeline.series(), &requested);
    assert_eq!(
        timeline.entries()[0].fetched,
        Some(capture.manifest.fetched)
    );
    assert_eq!(timeline.entries()[0].edition, capture.manifest.edition);
    assert!(
        timeline
            .rights()
            .unwrap()
            .obligations
            .iter()
            .any(|obligation| {
                matches!(obligation, LicenceObligation::Suppression { rule } if rule == "NCHS-9")
            })
    );
}

#[test]
fn capture_order_and_reimport_are_deterministic_without_rewriting_original_identities() {
    let captures = [
        Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]),
        Capture::new(RESIDENCE, "v2", 200, &[("A", "11000000,observed")]),
        Capture::new(RESIDENCE, "v3", 300, &[("A", "14000000,observed")]),
    ];
    let mut forward = DemandArchive::new();
    let mut reverse = DemandArchive::new();
    for capture in &captures {
        capture.import(&mut forward);
    }
    for capture in captures.iter().rev() {
        capture.import(&mut reverse);
    }
    assert_eq!(forward.manifest_index(), reverse.manifest_index());
    assert_eq!(forward.replay_digest(), reverse.replay_digest());
    let before = forward.replay_digest();
    for _ in 0..3 {
        for capture in &captures {
            assert_eq!(capture.import(&mut forward), capture.digest());
        }
    }
    assert_eq!(forward.manifest_index().len(), 3);
    assert_eq!(forward.replay_digest(), before);
    let schedule = expected(&[("v1", 0), ("v2", 1), ("v3", 2)]);
    assert_eq!(
        forward
            .timeline(&series(RESIDENCE, "A"), &schedule)
            .unwrap()
            .digest(),
        reverse
            .timeline(&series(RESIDENCE, "A"), &schedule)
            .unwrap()
            .digest()
    );
}

#[test]
fn legacy_aggregate_manifest_replays_without_silent_v2_migration() {
    let mut capture = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
    capture.manifest.wire_version = ManifestVersion::V1;
    capture.refresh();
    let original = capture.bytes();
    let mut archive = DemandArchive::new();
    let id = capture.import(&mut archive);
    let manifest = archive.snapshot(id).unwrap().manifest();
    assert_eq!(manifest.wire_version, ManifestVersion::V1);
    assert_eq!(manifest.content_len, None);
    assert_eq!(manifest.to_canonical_bytes().unwrap(), original);
    assert_eq!(id, Digest32::blake3(&original));
}

#[test]
fn tampered_manifest_content_and_terms_fail_atomically_with_static_diagnostics() {
    let first = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
    let next = Capture::new(RESIDENCE, "v2", 200, &[("A", "13000000,observed")]);
    let mut archive = DemandArchive::new();
    let first_id = first.import(&mut archive);
    let before = archive.replay_digest();
    let bytes = next.bytes();
    let mismatch = archive
        .import_aggregate(
            Digest32::blake3(b"wrong pin"),
            &bytes,
            &next.content,
            &next.terms,
        )
        .unwrap_err();
    assert_eq!((mismatch.code(), mismatch.exit_code()), (235, 8));
    for (content, terms) in [
        (
            b"private-source-value-not-for-errors".as_slice(),
            next.terms.as_slice(),
        ),
        (
            next.content.as_slice(),
            b"private-terms-not-for-errors".as_slice(),
        ),
    ] {
        let error = archive
            .import_aggregate(next.digest(), &bytes, content, terms)
            .unwrap_err();
        assert_eq!(error.code(), 251);
        assert!(!error.to_string().contains("private-"));
        assert_eq!(archive.replay_digest(), before);
    }
    let mut malformed = bytes;
    malformed[0] = b'[';
    let error = archive
        .import_aggregate(
            Digest32::blake3(&malformed),
            &malformed,
            &next.content,
            &next.terms,
        )
        .unwrap_err();
    assert_eq!(error.code(), 251);
    assert_eq!(archive.manifest_index(), vec![first_id]);
    assert_eq!(archive.replay_digest(), before);
}

#[test]
fn changing_a_retained_vintage_or_reusing_a_release_clock_is_refused() {
    let initial = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
    let mut archive = DemandArchive::new();
    let id = initial.import(&mut archive);
    let before = archive.replay_digest();
    for changed in [
        Capture::new(RESIDENCE, "v1", 200, &[("A", "13000000,observed")]),
        Capture::new(
            RESIDENCE,
            "different-vintage",
            100,
            &[("A", "13000000,observed")],
        ),
    ] {
        let error = archive
            .import_aggregate(
                changed.digest(),
                &changed.bytes(),
                &changed.content,
                &changed.terms,
            )
            .unwrap_err();
        assert_eq!(error.code(), 251);
        assert_eq!(archive.replay_digest(), before);
    }
    assert_eq!(
        archive
            .snapshot(id)
            .unwrap()
            .cells()
            .get(&key(RESIDENCE, "A")),
        Some(&DemandCount::Count(CountCell::Observed(12)))
    );
}

#[test]
fn every_exact_one_to_nine_count_fraction_and_negative_is_rejected() {
    let mut values: Vec<i64> = (1..=9).map(|count| count * 1_000_000).collect();
    values.extend([-1, 12_500_000]);
    let mut archive = DemandArchive::new();
    let empty = archive.replay_digest();
    for value in values {
        let value = format!("{value},observed");
        let capture = Capture::new(RESIDENCE, "v1", 100, &[("A", value.as_str())]);
        let error = archive
            .import_aggregate(
                capture.digest(),
                &capture.bytes(),
                &capture.content,
                &capture.terms,
            )
            .unwrap_err();
        assert_eq!((error.code(), error.exit_code()), (255, 7));
        assert!(archive.manifest_index().is_empty());
        assert_eq!(archive.replay_digest(), empty);
    }
}

#[test]
fn unsupported_sources_rate_measurands_and_forged_basis_do_not_become_counts() {
    let mut archive = DemandArchive::new();
    for measurand in [OCCURRENCE.measurand(), "mortality.rate"] {
        let mut capture = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
        capture.content = std::str::from_utf8(&capture.content)
            .unwrap()
            .replace(RESIDENCE.measurand(), measurand)
            .into_bytes();
        capture.refresh();
        let error = archive
            .import_aggregate(
                capture.digest(),
                &capture.bytes(),
                &capture.content,
                &capture.terms,
            )
            .unwrap_err();
        assert_eq!(error.code(), 101);
    }
    let mut cpi = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
    cpi.manifest.source_id = "2.04".into();
    cpi.manifest.resolver_lane = "cpi-segd02".into();
    cpi.manifest.endpoint_url = "https://api.bls.gov/publicAPI/v2/timeseries/data/".into();
    cpi.refresh();
    let error = archive
        .import_aggregate(cpi.digest(), &cpi.bytes(), &cpi.content, &cpi.terms)
        .unwrap_err();
    assert_eq!(error.code(), 250);
    assert!(archive.manifest_index().is_empty());
}

#[test]
fn duplicate_source_cells_fail_before_any_snapshot_is_admitted() {
    let capture = Capture::new(
        RESIDENCE,
        "v1",
        100,
        &[("A", "12000000,observed"), ("A", "13000000,observed")],
    );
    let mut archive = DemandArchive::new();
    let error = archive
        .import_aggregate(
            capture.digest(),
            &capture.bytes(),
            &capture.content,
            &capture.terms,
        )
        .unwrap_err();
    assert_eq!(error.code(), 251);
    assert!(archive.manifest_index().is_empty());
}

#[test]
fn changed_terms_remain_quarantined_even_for_the_other_basis() {
    let first = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
    let mut changed = Capture::new(OCCURRENCE, "v2", 200, &[("A", "14000000,observed")]);
    changed.terms = b"Different synthetic source terms need readmission".to_vec();
    changed.refresh();
    let mut archive = DemandArchive::new();
    first.import(&mut archive);
    let before = archive.replay_digest();
    let error = archive
        .import_aggregate(
            changed.digest(),
            &changed.bytes(),
            &changed.content,
            &changed.terms,
        )
        .unwrap_err();
    assert_eq!(error.code(), 260);
    assert_eq!(archive.replay_digest(), before);
    assert_eq!(archive.manifest_index().len(), 1);
}

#[test]
fn sparse_vintages_and_absent_cells_keep_their_exact_lag_positions() {
    let mut archive = DemandArchive::new();
    Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]).import(&mut archive);
    Capture::new(RESIDENCE, "v3", 300, &[("A", "16000000,observed")]).import(&mut archive);
    Capture::new(RESIDENCE, "v4", 400, &[("B", "20000000,observed")]).import(&mut archive);
    let requested = series(RESIDENCE, "A");
    let timeline = archive
        .timeline(
            &requested,
            &expected(&[("v1", 0), ("v2", 1), ("v3", 2), ("v4", 4)]),
        )
        .unwrap();
    assert_eq!(
        timeline.entries()[1].missing,
        Some(MissingReason::VintageAbsent)
    );
    assert_eq!(timeline.entries()[1].manifest, None);
    assert_eq!(
        timeline.entries()[3].missing,
        Some(MissingReason::CellAbsent)
    );
    assert!(timeline.entries()[3].manifest.is_some());
    let row = timeline.chain_ladder_row();
    assert_eq!(
        row.counts,
        vec![
            Some(CountCell::Observed(12)),
            None,
            Some(CountCell::Observed(16)),
            None,
            None
        ]
    );
    let model = fit_additions_baseline(&[row]).unwrap();
    assert_eq!(model.lag_count, 5);
    assert!(
        model
            .factors
            .iter()
            .all(|factor| factor.estimate == FactorEstimate::InsufficientData)
    );
    let smaller = archive
        .timeline(&requested, &expected(&[("v1", 0), ("v3", 2)]))
        .unwrap();
    assert_ne!(timeline.digest(), smaller.digest());
    assert_eq!(
        timeline.chain_ladder_row().cell,
        smaller.chain_ladder_row().cell
    );
}

#[test]
fn schedules_reject_duplicates_out_of_range_and_reverse_release_order() {
    let mut archive = DemandArchive::new();
    Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]).import(&mut archive);
    Capture::new(RESIDENCE, "v2", 200, &[("A", "16000000,observed")]).import(&mut archive);
    let requested = series(RESIDENCE, "A");
    for schedule in [
        expected(&[("v1", 0), ("v2", 0)]),
        expected(&[("v1", 0), ("v1", 1)]),
        expected(&[("v2", 0), ("v1", 1)]),
        expected(&[("v1", 512)]),
    ] {
        assert_eq!(
            archive.timeline(&requested, &schedule).unwrap_err().code(),
            251
        );
    }
    assert_eq!(archive.timeline(&requested, &[]).unwrap_err().code(), 725);
    let missing = archive
        .timeline(&requested, &expected(&[("never-captured", 0)]))
        .unwrap();
    assert_eq!(missing.rights(), None);
    assert_eq!(missing.chain_ladder_row().counts, vec![None]);
}

#[test]
fn population_and_basis_never_mix_while_historical_editions_remain_readable() {
    let first = Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]);
    let mut next = Capture::new(RESIDENCE, "v2", 200, &[("A", "16000000,observed")]);
    next.manifest.pop_vintage = Some("PEP-2026".into());
    next.manifest.edition = Some("source-edition-b".into());
    let mut archive = DemandArchive::new();
    let old = first.import(&mut archive);
    let new = next.import(&mut archive);
    assert_eq!(archive.revisions(old, new).unwrap_err().code(), 726);
    assert_eq!(
        archive
            .timeline(&series(RESIDENCE, "A"), &expected(&[("v1", 0), ("v2", 1)]))
            .unwrap_err()
            .code(),
        726
    );
    assert_eq!(
        archive.snapshot(old).unwrap().manifest().edition,
        first.manifest.edition
    );
    assert_eq!(
        archive.snapshot(new).unwrap().manifest().edition,
        next.manifest.edition
    );
    let other =
        Capture::new(OCCURRENCE, "o1", 300, &[("A", "20000000,observed")]).import(&mut archive);
    assert_eq!(
        archive.snapshot(other).unwrap().source().basis(),
        DeathBasis::Occurrence
    );
    assert_eq!(archive.revisions(old, other).unwrap_err().code(), 101);
}

#[test]
fn signed_revision_twelve_to_eleven_is_one_removal_not_negative_incidence() {
    let mut archive = DemandArchive::new();
    let first =
        Capture::new(RESIDENCE, "v1", 100, &[("A", "12000000,observed")]).import(&mut archive);
    let second =
        Capture::new(RESIDENCE, "v2", 200, &[("A", "11000000,observed")]).import(&mut archive);
    let revisions = archive.revisions(first, second).unwrap();
    assert_eq!(revisions.len(), 1);
    assert_eq!(revisions[0].cell, key(RESIDENCE, "A"));
    assert_eq!((revisions[0].from, revisions[0].to), (first, second));
    assert_eq!(
        revisions[0].change,
        RevisionChange::DerivedNet {
            added: 0,
            removed: 1,
            cause: RevisionCause::Unattributed
        }
    );
    let row = archive
        .timeline(&series(RESIDENCE, "A"), &expected(&[("v1", 0), ("v2", 1)]))
        .unwrap()
        .chain_ladder_row();
    let model = fit_additions_baseline(&[row]).unwrap();
    assert_eq!(model.factors[0].removals, 1);
    assert_eq!(
        model.factors[0].estimate,
        FactorEstimate::Estimated(ExactRational::from_int(1))
    );
    assert_eq!(archive.revisions(second, first).unwrap_err().code(), 251);
    let third =
        Capture::new(RESIDENCE, "v3", 300, &[("A", "14000000,observed")]).import(&mut archive);
    assert_eq!(archive.revisions(first, third).unwrap_err().code(), 251);
    assert_eq!(
        archive.revisions(second, third).unwrap()[0].change,
        RevisionChange::DerivedNet {
            added: 3,
            removed: 0,
            cause: RevisionCause::Unattributed
        }
    );
}

#[test]
fn zero_withdrawal_disappearance_and_new_publication_are_distinct() {
    let mut archive = DemandArchive::new();
    let first = Capture::new(
        RESIDENCE,
        "v1",
        100,
        &[
            ("A", "12000000,observed"),
            ("B", "10000000,observed"),
            ("C", ",source-gone"),
        ],
    )
    .import(&mut archive);
    let second = Capture::new(
        RESIDENCE,
        "v2",
        200,
        &[
            ("A", "0,observed"),
            ("B", ",withdrawn"),
            ("C", "30000000,observed"),
            ("D", ",source-gone"),
        ],
    )
    .import(&mut archive);
    let changes: Vec<_> = archive
        .revisions(first, second)
        .unwrap()
        .into_iter()
        .map(|step| (step.cell.region, step.change))
        .collect();
    assert_eq!(
        changes,
        vec![
            (
                "A".into(),
                RevisionChange::DerivedNet {
                    added: 0,
                    removed: 12,
                    cause: RevisionCause::Unattributed
                }
            ),
            ("B".into(), RevisionChange::NoLongerPublished),
            ("C".into(), RevisionChange::NewlyPublished),
            ("D".into(), RevisionChange::Unavailable),
        ]
    );
    let timeline = archive
        .timeline(&series(RESIDENCE, "B"), &expected(&[("v1", 0), ("v2", 1)]))
        .unwrap();
    assert_eq!(timeline.entries()[1].count, Some(DemandCount::Withdrawn));
    assert_eq!(timeline.entries()[1].missing, None);
    assert_eq!(timeline.chain_ladder_row().counts, vec![None, None]);
}

#[test]
fn protection_survives_vintages_outside_the_selected_schedule_and_changes_the_digest() {
    let mut archive = DemandArchive::new();
    let second =
        Capture::new(RESIDENCE, "v2", 200, &[("A", "12000000,observed")]).import(&mut archive);
    let third =
        Capture::new(RESIDENCE, "v3", 300, &[("A", "11000000,observed")]).import(&mut archive);
    let requested = series(RESIDENCE, "A");
    let selected = expected(&[("v2", 0), ("v3", 1)]);
    let before = archive.timeline(&requested, &selected).unwrap().digest();
    let protected =
        Capture::new(RESIDENCE, "v1", 100, &[("A", ",suppressed")]).import(&mut archive);
    let timeline = archive.timeline(&requested, &selected).unwrap();
    assert_ne!(before, timeline.digest());
    assert_eq!(timeline.protected_inputs(), &[protected]);
    assert_eq!(timeline.chain_ladder_row().counts, vec![None, None]);
    assert_eq!(
        archive.revisions(second, third).unwrap()[0].change,
        RevisionChange::Protected
    );
    let full = archive
        .timeline(&requested, &expected(&[("v1", 0), ("v2", 1), ("v3", 2)]))
        .unwrap();
    assert_eq!(
        full.chain_ladder_row().counts,
        vec![Some(CountCell::wonder_suppressed()), None, None]
    );
    assert!(
        full.rights()
            .unwrap()
            .obligations
            .iter()
            .any(|obligation| matches!(obligation, LicenceObligation::Suppression { .. }))
    );
}

#[test]
fn permuting_rows_changes_raw_capture_identity_but_not_interpreted_cell_order() {
    let a = Capture::new(
        RESIDENCE,
        "v1",
        100,
        &[("A", "10000000,observed"), ("B", "12000000,observed")],
    );
    let b = Capture::new(
        RESIDENCE,
        "v1",
        100,
        &[("B", "12000000,observed"), ("A", "10000000,observed")],
    );
    let mut left = DemandArchive::new();
    let mut right = DemandArchive::new();
    let a_id = a.import(&mut left);
    let b_id = b.import(&mut right);
    assert_ne!(a_id, b_id);
    assert_ne!(left.replay_digest(), right.replay_digest());
    assert_eq!(
        left.snapshot(a_id).unwrap().cells(),
        right.snapshot(b_id).unwrap().cells()
    );
}

#[test]
fn source_backed_fit_reaches_exact_toy_factors_with_preserved_rights_and_replay_identity() {
    let mut archive = DemandArchive::new();
    for capture in [
        Capture::periods(
            "v1",
            100,
            &[
                ("cohort-a", "60000000,observed"),
                ("cohort-b", "70000000,observed"),
                ("cohort-c", "65000000,observed"),
            ],
        ),
        Capture::periods(
            "v2",
            200,
            &[
                ("cohort-a", "90000000,observed"),
                ("cohort-b", "100000000,observed"),
            ],
        ),
        Capture::periods("v3", 300, &[("cohort-a", "100000000,observed")]),
    ] {
        capture.import(&mut archive);
    }
    let schedule = expected(&[("v1", 0), ("v2", 1), ("v3", 2)]);
    let mut requests: Vec<_> = ["cohort-a", "cohort-b", "cohort-c"]
        .into_iter()
        .map(|cohort| {
            let mut requested = series(RESIDENCE, "US-TX");
            requested.key.slot = cohort.into();
            DemandSeriesRequest {
                series: requested,
                vintages: schedule.clone(),
            }
        })
        .collect();
    let fit = archive.fit_chain_ladder(&requests).unwrap();
    assert_eq!(fit.inputs().len(), 3);
    assert_eq!(
        fit.model().factors[0].estimate,
        FactorEstimate::Estimated(ExactRational::new(19, 13).unwrap())
    );
    assert_eq!(
        fit.model().factors[1].estimate,
        FactorEstimate::Estimated(ExactRational::new(10, 9).unwrap())
    );
    assert!(
        fit.rights()
            .unwrap()
            .obligations
            .iter()
            .any(|obligation| matches!(obligation, LicenceObligation::Suppression { .. }))
    );
    let mut c = series(RESIDENCE, "US-TX");
    c.key.slot = "cohort-c".into();
    assert_eq!(
        fit.model()
            .rows
            .iter()
            .find(|row| row.cell == c.digest().to_hex())
            .unwrap()
            .projection,
        AdditionsProjection::Estimated {
            observed_at_lag: 0,
            observed: 65,
            ultimate: ExactRational::new(950, 9).unwrap(),
            additional: ExactRational::new(365, 9).unwrap(),
        }
    );
    requests.reverse();
    let reversed = archive.fit_chain_ladder(&requests).unwrap();
    assert_eq!(fit.digest(), reversed.digest());
    assert_eq!(fit.model(), reversed.model());
}

#[test]
fn source_backed_fit_refuses_cross_basis_exposure_support_and_duplicate_rows() {
    let mut archive = DemandArchive::new();
    Capture::new(RESIDENCE, "v1", 100, &[("A", "60000000,observed")]).import(&mut archive);
    Capture::new(OCCURRENCE, "v1", 100, &[("A", "70000000,observed")]).import(&mut archive);
    let request = DemandSeriesRequest {
        series: series(RESIDENCE, "A"),
        vintages: expected(&[("v1", 0)]),
    };
    let other = DemandSeriesRequest {
        series: series(OCCURRENCE, "A"),
        vintages: request.vintages.clone(),
    };
    assert_eq!(
        archive
            .fit_chain_ladder(&[request.clone(), other])
            .err()
            .unwrap()
            .code(),
        101
    );
    let mut wrong_exposure = request.clone();
    wrong_exposure.series.population_vintage = "PEP-2026".into();
    assert_eq!(
        archive
            .fit_chain_ladder(&[request.clone(), wrong_exposure])
            .err()
            .unwrap()
            .code(),
        726
    );
    let mut wrong_horizon = request.clone();
    wrong_horizon.series.key.horizon_days = 7;
    assert_eq!(
        archive
            .fit_chain_ladder(&[request.clone(), wrong_horizon])
            .err()
            .unwrap()
            .code(),
        101
    );
    let mut parent_total = request.clone();
    parent_total.series.key.region = "US".into();
    assert_eq!(
        archive
            .fit_chain_ladder(&[request.clone(), parent_total])
            .err()
            .unwrap()
            .code(),
        101
    );
    assert!(
        archive
            .fit_chain_ladder(&[request.clone(), request])
            .is_err()
    );
    assert!(archive.fit_chain_ladder(&[]).is_err());
}

#[test]
fn explicit_terminal_withdrawal_or_source_loss_cannot_revive_an_older_count() {
    for (status, source_count) in [
        (",withdrawn", DemandCount::Withdrawn),
        (",source-gone", DemandCount::SourceGone),
    ] {
        let mut archive = DemandArchive::new();
        Capture::new(RESIDENCE, "v1", 100, &[("A", "70000000,observed")]).import(&mut archive);
        Capture::new(RESIDENCE, "v2", 200, &[("A", status)]).import(&mut archive);
        let request = DemandSeriesRequest {
            series: series(RESIDENCE, "A"),
            vintages: expected(&[("v1", 0), ("v2", 1), ("missed-v3", 2)]),
        };
        let fit = archive.fit_chain_ladder(&[request]).unwrap();
        assert_eq!(fit.inputs()[0].entries()[1].count, Some(source_count));
        assert_eq!(
            fit.inputs()[0].chain_ladder_row().counts,
            vec![None, None, None]
        );
        assert!(
            fit.model()
                .factors
                .iter()
                .all(|factor| factor.observed_pairs == 0)
        );
        assert_eq!(
            fit.model().rows[0].projection,
            AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell)
        );
        Capture::new(RESIDENCE, "v3", 300, &[("A", "75000000,observed")]).import(&mut archive);
        let recovered = archive
            .timeline(
                &series(RESIDENCE, "A"),
                &expected(&[("v1", 0), ("v2", 1), ("v3", 2)]),
            )
            .unwrap()
            .chain_ladder_row();
        assert_eq!(
            recovered.counts,
            vec![
                Some(CountCell::Observed(70)),
                None,
                Some(CountCell::Observed(75))
            ]
        );
        assert!(
            fit_additions_baseline(&[recovered])
                .unwrap()
                .factors
                .iter()
                .all(|factor| factor.observed_pairs == 0)
        );
    }
}

#[test]
fn model_rectangle_is_bounded_before_cloning_source_metadata() {
    let archive = DemandArchive::new();
    let request = DemandSeriesRequest {
        series: series(RESIDENCE, "A"),
        vintages: expected(&[("missing", 511)]),
    };
    let error = archive.fit_chain_ladder(&vec![request; 129]).err().unwrap();
    assert_eq!(error.code(), 251);
    assert!(error.to_string().contains("cell budget"));
    assert!(archive.manifest_index().is_empty());
}

mod revision_baseline {
    use super::*;
    use fdcare_world::demand::ImportedRevisionBaseline;
    use fdcare_world::demand::revision::{
        RevisionProjection, RevisionProjectionStep, RevisionRateEstimate,
    };

    fn request(cohort: &str, slots: &[(&str, u16)]) -> DemandSeriesRequest {
        let mut series = series(RESIDENCE, "US-TX");
        series.key.slot = cohort.into();
        DemandSeriesRequest { series, vintages: expected(slots) }
    }

    fn captures() -> [Capture; 2] {
        [
            Capture::periods("v1", 100, &[
                ("corrections", "12000000,observed"),
                ("additions", "18000000,observed"),
                ("target", "60000000,observed"),
            ]),
            Capture::periods("v2", 200, &[
                ("corrections", "11000000,observed"),
                ("additions", "28000000,observed"),
            ]),
        ]
    }

    fn requests() -> Vec<DemandSeriesRequest> {
        vec![
            request("corrections", &[("v1", 0), ("v2", 1)]),
            request("additions", &[("v1", 0), ("v2", 1)]),
            request("target", &[("v1", 0)]),
        ]
    }

    fn projection<'a>(report: &'a ImportedRevisionBaseline, request: &DemandSeriesRequest)
        -> &'a RevisionProjection
    {
        &report.model().rows.iter().find(|row| row.cell == request.series.digest().to_hex())
            .unwrap().projection
    }

    #[test]
    fn authenticated_net_revisions_fit_both_components_and_preserve_original_evidence() {
        let captures = captures();
        let requests = requests();
        let mut archive = DemandArchive::new();
        for capture in &captures { capture.import(&mut archive); }
        let original = archive.replay_digest();
        let report = archive.fit_revision_baseline(&requests).unwrap();
        let additions = archive.fit_chain_ladder(&requests).unwrap();
        assert_eq!(report.model().factors[0].estimate, RevisionRateEstimate::Estimated {
            additions: ExactRational::new(1, 3).unwrap(),
            removals: ExactRational::new(1, 30).unwrap(),
        });
        // Both components apply to the same prior count, not to each other.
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
        assert_ne!(report.digest(), additions.digest());
        assert_ne!(report.digest(), report.model().digest());
        assert_eq!(archive.replay_digest(), original);

        let mut reverse = DemandArchive::new();
        for capture in captures.iter().rev() { capture.import(&mut reverse); }
        let mut reordered = requests;
        reordered.reverse();
        let replay = reverse.fit_revision_baseline(&reordered).unwrap();
        assert_eq!(report.model(), replay.model());
        assert_eq!(report.rights(), replay.rights());
        assert_eq!(report.digest(), replay.digest());
    }

    #[test]
    fn revision_identity_binds_source_metadata_even_when_fitted_numbers_are_unchanged() {
        let requests = requests();
        let mut original = DemandArchive::new();
        for capture in captures() { capture.import(&mut original); }
        let before = original.fit_revision_baseline(&requests).unwrap();
        let mut revised = captures();
        revised[0].manifest.acquisition = Some("synthetic-retained-acquisition".into());
        let mut different = DemandArchive::new();
        for capture in revised { capture.import(&mut different); }
        let after = different.fit_revision_baseline(&requests).unwrap();
        assert_eq!(before.model(), after.model());
        assert_eq!(before.model().digest(), after.model().digest());
        assert_ne!(before.digest(), after.digest());
    }

    #[test]
    fn revision_fit_keeps_omitted_protection_and_explicit_withdrawal_out_of_the_model() {
        let requests = requests();
        let mut archive = DemandArchive::new();
        for capture in captures() { capture.import(&mut archive); }
        let unprotected = archive.fit_revision_baseline(&requests).unwrap();
        let protected = Capture::periods("v3", 300, &[("target", ",suppressed")]);
        let pin = protected.import(&mut archive);
        let report = archive.fit_revision_baseline(&requests).unwrap();
        assert_eq!(projection(&report, &requests[2]),
            &RevisionProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
        let input = report.inputs().iter().find(|input| input.series() == &requests[2].series).unwrap();
        assert_eq!(input.protected_inputs(), &[pin]);
        assert_eq!(input.chain_ladder_row().counts, [None]);
        assert!(report.rights().unwrap().dominates(&protected.manifest.rights));
        assert_ne!(unprotected.digest(), report.digest());

        for state in [",withdrawn", ",source-gone"] {
            let mut lost = DemandArchive::new();
            captures()[0].import(&mut lost);
            Capture::periods("v2", 200, &[("target", state)]).import(&mut lost);
            let selected = request("target", &[("v1", 0), ("v2", 1)]);
            let report = lost.fit_revision_baseline(std::slice::from_ref(&selected)).unwrap();
            assert_eq!(projection(&report, &selected),
                &RevisionProjection::Unavailable(ProjectionUnavailable::NoObservedCell));
            assert_eq!(report.inputs()[0].chain_ladder_row().counts, [None, None]);
        }
    }

    #[test]
    fn revision_fit_preserves_sparse_lags_and_the_existing_compatibility_guards() {
        let mut archive = DemandArchive::new();
        for capture in captures() { capture.import(&mut archive); }
        let mut requests = requests();
        for item in requests.iter_mut().take(2) {
            item.vintages = expected(&[("v1", 0), ("absent", 1), ("v2", 2)]);
        }
        let sparse = archive.fit_revision_baseline(&requests).unwrap();
        assert_eq!(projection(&sparse, &requests[2]),
            &RevisionProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 0 }));
        assert!(sparse.model().factors.iter().all(|factor| factor.estimate == RevisionRateEstimate::InsufficientData));
        assert!(sparse.inputs().iter().filter(|input| input.entries().len() == 3)
            .all(|input| input.entries()[1].missing == Some(MissingReason::VintageAbsent)));
        let first = request("corrections", &[("v1", 0), ("v2", 1)]);
        let target = request("target", &[("v1", 0)]);
        for (mutated, code) in [
            ({ let mut r = target.clone(); r.series.population_vintage = "PEP-other".into(); r }, 726),
            ({ let mut r = target.clone(); r.series.key.region = "US-AL".into(); r }, 101),
            ({ let mut r = target; r.series.source = OCCURRENCE; r }, 101),
        ] {
            assert_eq!(archive.fit_revision_baseline(&[first.clone(), mutated]).unwrap_err().code(), code);
        }
        assert_eq!(archive.fit_revision_baseline(&[first.clone(), first]).unwrap_err().code(), 723);
    }
}

#[test]
fn cumulative_snapshot_budget_fails_atomically_instead_of_growing_without_bound() {
    let mut archive = DemandArchive::new();
    for index in 0..1024 {
        let vintage = format!("v-{index}");
        Capture::new(RESIDENCE, &vintage, 100 + index, &[("A", "0,observed")]).import(&mut archive);
    }
    let before = archive.replay_digest();
    let overflow = Capture::new(RESIDENCE, "overflow", 2000, &[("A", "0,observed")]);
    let error = archive
        .import_aggregate(
            overflow.digest(),
            &overflow.bytes(),
            &overflow.content,
            &overflow.terms,
        )
        .unwrap_err();
    assert_eq!(error.code(), 251);
    assert_eq!(archive.manifest_index().len(), 1024);
    assert_eq!(archive.replay_digest(), before);
}
