use super::*;
use crate::edition::{
    CoverageGap, NonEmpty, NullLawTraceSink, RowCitationInput, RuleAspect, VecLawTraceSink,
    decode_fmt_edition_1, encode_fmt_edition_1,
};

fn at_day(day: i64) -> DcInstant {
    DcInstant::from_micros(day * 86_400_000_000)
}

fn snapshot(id: &str, day: i64, bytes: &[u8]) -> LawSourceSnapshot {
    LawSourceSnapshot::new(
        id.into(),
        at_day(day),
        Digest32::blake3(bytes),
        bytes.to_vec(),
    )
    .unwrap()
}

fn fixture() -> (Edition, Vec<LawSourceRow>, Vec<LawSourceSnapshot>) {
    let mut edition = decode_fmt_edition_1(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../registries/editions/US-TX/holding/tx-holding-2026-assumed.toml"
    )))
    .unwrap();
    let mut rows = Vec::new();
    let mut snapshots = Vec::new();
    let citations = edition
        .sources
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, mut citation)| {
            let source_id = format!("law-source-{index}");
            let bytes = format!("synthetic statute text {index}").into_bytes();
            citation.source_hash = Digest32::blake3(&bytes);
            snapshots.push(snapshot(&source_id, 0, &bytes));
            rows.push(LawSourceRow {
                source_id,
                source_url: citation.source_url.clone(),
                topic: edition.topic.clone(),
                cadence_days: 30,
            });
            citation
        })
        .collect();
    edition.sources = NonEmpty::new(citations).unwrap();
    assert_eq!(rows.len(), 3);
    (edition, rows, snapshots)
}

fn report(watch: &LawSourceWatch, day: i64) -> LawSourceReport {
    watch.report(at_day(day), &mut NullLawTraceSink).unwrap()
}

#[test]
fn edition_source_resolves_to_snapshot_row() {
    let (edition, mut rows, snapshots) = fixture();
    rows.pop();
    let error = LawSourceWatch::new(vec![edition.clone()], rows, snapshots).unwrap_err();
    assert_eq!(error.code(), 110);
    let (edition, mut rows, snapshots) = fixture();
    rows[0].topic = LawTopic::parse("unrelated-topic").unwrap();
    assert_eq!(
        LawSourceWatch::new(vec![edition.clone()], rows, snapshots)
            .unwrap_err()
            .code(),
        110
    );

    let row = RowCitationInput {
        row_id: "missing-source".into(),
        citation: None,
        source_url: None,
        source_hash: None,
        source_read: false,
    };
    let declared = edition.aspects.values().next().unwrap();
    assert_eq!(
        edition.resolve_row_aspect(&row, declared, &mut NullLawTraceSink),
        RuleAspect::Indeterminate {
            reason: CoverageGap::SourceUnread,
        }
    );
}

#[test]
fn changed_digest_listed() {
    let (edition, rows, mut snapshots) = fixture();
    let pinned = snapshots[1].digest();
    snapshots.push(snapshot("law-source-1", 1, b"changed statute text"));
    let watch = LawSourceWatch::new(vec![edition], rows, snapshots).unwrap();
    let report = report(&watch, 2);
    let changes: Vec<_> = report.changes().collect();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].source_id, "law-source-1");
    assert_eq!(changes[0].pinned_digest, pinned);
    assert_eq!(
        changes[0].latest_digest,
        Some(Digest32::blake3(b"changed statute text"))
    );
    assert!(changes[0].original_available);
    assert!(!changes[0].overdue);
    assert!(report.is_degraded());
}

#[test]
fn unchanged_digest_not_listed() {
    let (edition, rows, snapshots) = fixture();
    let watch = LawSourceWatch::new(vec![edition], rows, snapshots).unwrap();
    let report = report(&watch, 1);
    assert_eq!(report.checks.len(), 3);
    assert_eq!(report.changes().count(), 0);
    assert!(!report.is_degraded());
    for check in report.checks {
        assert_eq!(check.latest_digest, Some(check.pinned_digest));
        assert!(check.original_available);
        assert!(check.diagnostics.is_empty());
    }
}

#[test]
fn restored_digest_clears_listing() {
    let (edition, rows, mut snapshots) = fixture();
    let original = snapshots[1].content().to_vec();
    let original_digest = snapshots[1].digest();
    let changed_digest = Digest32::blake3(b"changed source");
    snapshots.push(snapshot("law-source-1", 1, b"changed source"));
    snapshots.push(snapshot("law-source-1", 2, &original));
    let watch = LawSourceWatch::new(vec![edition], rows, snapshots).unwrap();
    assert_eq!(report(&watch, 1).changes().count(), 1);
    assert_eq!(report(&watch, 2).changes().count(), 0);
    assert_eq!(
        watch.snapshot_bytes("law-source-1", original_digest),
        Some(original.as_slice())
    );
    assert_eq!(
        watch.snapshot_bytes("law-source-1", changed_digest),
        Some(b"changed source".as_slice())
    );
    assert!(
        watch
            .snapshot_bytes("law-source-0", changed_digest)
            .is_none()
    );
}

#[test]
fn superseded_edition_old_digest_still_replayable() {
    let (mut edition, rows, mut snapshots) = fixture();
    let old_bytes = snapshots[0].content().to_vec();
    let old_digest = snapshots[0].digest();
    edition.status = EditionStatus::Superseded {
        by: EditionId::mint("law-successor").unwrap(),
    };
    snapshots.push(snapshot("law-source-0", 1, b"successor source"));
    let watch = LawSourceWatch::new(vec![edition.clone()], rows, snapshots).unwrap();
    assert!(report(&watch, 2).checks.is_empty());
    assert_eq!(watch.editions(), &[edition]);
    assert_eq!(
        watch.snapshot_bytes("law-source-0", old_digest),
        Some(old_bytes.as_slice())
    );
}

#[test]
fn m0_has_no_auto_review() {
    let (edition, rows, mut snapshots) = fixture();
    let before = encode_fmt_edition_1(&edition).unwrap();
    snapshots.push(snapshot("law-source-0", 1, b"changed source"));
    let watch = LawSourceWatch::new(vec![edition], rows, snapshots).unwrap();
    let mut trace = VecLawTraceSink::new();
    let first = watch.report(at_day(2), &mut trace).unwrap();
    assert_eq!(first.changes().count(), 1);
    assert_eq!(before, encode_fmt_edition_1(&watch.editions()[0]).unwrap());
    assert_eq!(first, report(&watch, 2));
    assert_eq!(trace.events.len(), 3);
    assert!(
        trace
            .events
            .iter()
            .all(|event| { event.event == "law_source_check" && event.refusal_code.is_none() })
    );
    assert!(trace.events.iter().any(|event| event.exit_code == Some(4)));
    assert!(
        first
            .checks
            .iter()
            .all(|check| check.verification == "Assumed")
    );
}

#[test]
fn archived_originals_are_replay_evidence_not_new_observations() {
    let (edition, rows, snapshots) = fixture();
    let archives = snapshots
        .into_iter()
        .map(|item| {
            LawSourceSnapshot::archived(
                item.source_id().into(),
                item.fetched(),
                item.digest(),
                item.content().to_vec(),
            )
            .unwrap()
        })
        .collect();
    let watch = LawSourceWatch::new(vec![edition], rows, archives).unwrap();
    let report = report(&watch, 1);
    assert!(report.is_degraded());
    assert_eq!(report.changes().count(), 0);
    for check in report.checks {
        assert!(check.original_available);
        assert!(check.latest_digest.is_none());
        assert!(check.latest_fetched.is_none());
        assert_eq!(check.diagnostics, vec![LawSourceDiagnostic::Missing]);
    }
}

#[test]
fn missing_original_does_not_hide_detected_changes() {
    let (edition, rows, _) = fixture();
    let watch = LawSourceWatch::new(
        vec![edition],
        rows,
        vec![snapshot("law-source-1", 1, b"only the new source remains")],
    )
    .unwrap();
    let report = report(&watch, 2);
    let changed = report.changes().next().unwrap();
    assert!(!changed.original_available);
    assert_eq!(
        changed.diagnostics,
        vec![LawSourceDiagnostic::OriginalUnavailable]
    );
    let missing = &report.checks[0];
    assert!(!missing.changed);
    assert_eq!(
        missing.diagnostics,
        vec![
            LawSourceDiagnostic::OriginalUnavailable,
            LawSourceDiagnostic::Missing,
        ]
    );
}

#[test]
fn future_captures_and_archives_do_not_leak_into_historical_reports() {
    let (edition, rows, snapshots) = fixture();
    let future = snapshots
        .into_iter()
        .flat_map(|item| {
            [
                LawSourceSnapshot::new(
                    item.source_id().into(),
                    at_day(10),
                    item.digest(),
                    item.content().to_vec(),
                )
                .unwrap(),
                LawSourceSnapshot::archived(
                    item.source_id().into(),
                    at_day(10),
                    item.digest(),
                    item.content().to_vec(),
                )
                .unwrap(),
            ]
        })
        .collect();
    let watch = LawSourceWatch::new(vec![edition], rows, future).unwrap();
    assert!(
        report(&watch, 9)
            .checks
            .iter()
            .all(|check| { check.latest_digest.is_none() && !check.original_available })
    );
    assert!(!report(&watch, 10).is_degraded());
}

#[test]
fn cadence_is_per_topic_and_due_at_the_declared_boundary() {
    let (edition, mut rows, snapshots) = fixture();
    for row in &mut rows {
        row.cadence_days = 1;
    }
    let mut other = edition.clone();
    other.id = EditionId::mint("another-topic-edition").unwrap();
    other.topic = LawTopic::parse("another-topic").unwrap();
    let other_rows: Vec<_> = rows
        .iter()
        .map(|row| LawSourceRow {
            topic: other.topic.clone(),
            cadence_days: 14,
            ..row.clone()
        })
        .collect();
    rows.extend(other_rows);
    let expected_bytes: usize = snapshots.iter().map(|item| item.content().len()).sum();
    let watch = LawSourceWatch::new(vec![edition, other], rows, snapshots).unwrap();
    assert!(
        !watch
            .report(
                DcInstant::from_micros(86_400_000_000 - 1),
                &mut NullLawTraceSink
            )
            .unwrap()
            .is_degraded()
    );
    let report = report(&watch, 1);
    assert_eq!(report.checks.len(), 6);
    for check in &report.checks {
        assert_eq!(check.overdue, check.cadence_days == 1);
        assert_eq!(
            check.diagnostics.contains(&LawSourceDiagnostic::Overdue),
            check.cadence_days == 1
        );
    }
    assert_eq!(watch.unique_content_bytes(), expected_bytes);
}

#[test]
fn input_order_and_duplicate_sections_do_not_change_the_report() {
    let (mut edition, rows, snapshots) = fixture();
    let baseline =
        LawSourceWatch::new(vec![edition.clone()], rows.clone(), snapshots.clone()).unwrap();
    let mut citations: Vec<_> = edition.sources.iter().cloned().collect();
    let mut repeat = citations[0].clone();
    repeat.section = "a second section in the same chapter".into();
    citations.push(repeat);
    edition.sources = NonEmpty::new(citations).unwrap();
    let mut reversed_rows = rows;
    reversed_rows.reverse();
    let mut reversed_snapshots = snapshots;
    reversed_snapshots.reverse();
    reversed_snapshots.push(reversed_snapshots[0].clone());
    let shuffled = LawSourceWatch::new(vec![edition], reversed_rows, reversed_snapshots).unwrap();
    assert_eq!(report(&baseline, 1), report(&shuffled, 1));
    assert_eq!(
        baseline.unique_content_bytes(),
        shuffled.unique_content_bytes()
    );
}

#[test]
fn tampered_bytes_and_ambiguous_capture_instants_refuse() {
    let error = LawSourceSnapshot::new(
        "source".into(),
        at_day(0),
        Digest32::blake3(b"expected"),
        b"secret changed bytes".to_vec(),
    )
    .unwrap_err();
    assert_eq!(error.code(), 235);
    assert_eq!(error.exit_code(), 8);
    assert!(!error.to_string().contains("secret"));
    let (edition, rows, mut snapshots) = fixture();
    snapshots.push(snapshot("law-source-0", 0, b"different same-time bytes"));
    assert_eq!(
        LawSourceWatch::new(vec![edition], rows, snapshots)
            .unwrap_err()
            .code(),
        235
    );
}

#[test]
fn invalid_rows_unregistered_captures_and_conflicting_pins_refuse() {
    let (edition, rows, snapshots) = fixture();
    for bad_url in [
        "https://user:password@example.test/law",
        "https://example.test/law#section",
        "https://example.test/law\nnext",
        "file:///private/source",
    ] {
        let mut bad_rows = rows.clone();
        bad_rows[0].source_url = bad_url.into();
        assert_eq!(
            LawSourceWatch::new(vec![edition.clone()], bad_rows, snapshots.clone())
                .unwrap_err()
                .code(),
            251
        );
    }
    let mut bad_rows = rows.clone();
    bad_rows[0].cadence_days = 0;
    assert_eq!(
        LawSourceWatch::new(vec![edition.clone()], bad_rows, snapshots.clone())
            .unwrap_err()
            .code(),
        251
    );
    let mut bad_snapshots = snapshots.clone();
    bad_snapshots.push(snapshot("unregistered", 1, b"source"));
    assert_eq!(
        LawSourceWatch::new(vec![edition.clone()], rows.clone(), bad_snapshots)
            .unwrap_err()
            .code(),
        250
    );
    let mut conflicting = edition;
    let mut citations: Vec<_> = conflicting.sources.iter().cloned().collect();
    let mut changed = citations[0].clone();
    changed.source_hash = Digest32::blake3(b"conflicting source");
    citations.push(changed);
    conflicting.sources = NonEmpty::new(citations).unwrap();
    assert_eq!(
        LawSourceWatch::new(vec![conflicting], rows, snapshots)
            .unwrap_err()
            .code(),
        110
    );
}

#[test]
fn capture_and_catalog_budgets_are_enforced() {
    assert_eq!(
        LawSourceSnapshot::new(
            "source".into(),
            at_day(0),
            Digest32::blake3(b"x"),
            vec![b'x'; MAX_LAW_SOURCE_BYTES + 1],
        )
        .unwrap_err()
        .code(),
        251
    );
    let (edition, rows, snapshots) = fixture();
    assert_eq!(
        LawSourceWatch::new(
            vec![edition],
            vec![rows[0].clone(); MAX_LAW_SOURCE_ROWS + 1],
            snapshots,
        )
        .unwrap_err()
        .code(),
        251
    );
}

#[test]
fn shared_source_bytes_are_deduplicated_and_keep_provenance() {
    let (edition, rows, mut snapshots) = fixture();
    let bytes = snapshots[0].content().to_vec();
    let digest = snapshots[0].digest();
    let expected_bytes: usize = snapshots.iter().map(|item| item.content().len()).sum();
    snapshots.push(snapshot("law-source-1", 1, &bytes));
    snapshots.push(
        LawSourceSnapshot::archived("law-source-0".into(), at_day(0), digest, bytes.clone())
            .unwrap(),
    );
    let watch = LawSourceWatch::new(vec![edition], rows, snapshots).unwrap();
    assert_eq!(watch.unique_content_bytes(), expected_bytes);
    assert_eq!(
        watch.snapshot_bytes("law-source-0", digest),
        Some(bytes.as_slice())
    );
    assert_eq!(
        watch.snapshot_bytes("law-source-1", digest),
        Some(bytes.as_slice())
    );
    assert_eq!(watch.snapshot_bytes("law-source-2", digest), None);
    assert_eq!(report(&watch, 2).changes().count(), 1);
}
