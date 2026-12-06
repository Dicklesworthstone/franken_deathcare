//! Reopen a sealed world/tenant store in a new fdcare process on every read.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use fdcare_cli::envelope::{Envelope, JsonValue, VerifyOptions};
use fdcare_core::ids::{ClaimId, Digest32, MeasurandId, ModelFamilyId, TenantId, WorldKind};
use fdcare_core::time::DcInstant;
use fdcare_ledger::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution,
    ForecastPurpose, ForecastRecord, ForecastRegistry, GuaranteeScope, LambdaRange, LossTransform,
    NullContract, NullDirection, Principal, PrincipalKind, Ratio, RegistrationRule, ScoringRule,
    SegmentKey, SlotId, TestRegime, UpdateBlock,
};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordTime};
use fdcare_ledger::tape::{
    QuestionId, ResolutionKind, Section10Lane, StalenessMonitor, TapeRegistry,
    populate_section_10_4_week_1_tape,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

fn instant(seconds: i64) -> DcInstant {
    DcInstant::from_secs(seconds).unwrap()
}

fn record(author_id: &str, slot: &str, lane: Section10Lane) -> ForecastRecord {
    let author = Principal::new(PrincipalKind::Baseline, author_id).unwrap();
    ForecastRecord {
        question: QuestionId::parse("q-release").unwrap(),
        slot: SlotId::parse(slot).unwrap(),
        author: author.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("baseline-seasonal").unwrap(),
            estimand: "county-monthly-deaths".to_string(),
            lane: lane.lane_id(),
            region: "US-TX-48201".to_string(),
            horizon_days: 30,
            author,
        },
        measurand: MeasurandId::mint("deaths.provisional.residence").unwrap(),
        world: WorldKind::Sim,
        purpose: ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_string(),
        },
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(instant(200)),
        outcome_rule: lane.default_outcome_rule(),
        scoring_rule: ScoringRule::Log {
            min_mass: Ratio::new(1, 100).unwrap(),
        },
        null_contract: NullContract {
            filtration: FiltrationSpec::conditional("F_{t-1}: prior releases & vintage tape")
                .unwrap(),
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("county-month", 1).unwrap(),
            loss_transform: LossTransform::bounded("log-diff-scaled").unwrap(),
            lambda: LambdaRange::new(0, 500_000).unwrap(),
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).unwrap(),
        },
        required_baselines: vec![],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::categorical_ppm(vec![500_000, 500_000]).unwrap(),
        registered_at: instant(100),
        code_digest: Digest32::blake3(b"code-v1"),
        config_digest: Digest32::blake3(b"cfg-v1"),
    }
}

fn fixture() -> (PathBuf, FilesystemStore) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs")
        .join(format!(
            "forecast-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let selector = WorldSelector::parse("sim:W-forecast").unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"public-release-bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!(
            "forecast = \"{}\"\ntape = \"{}\"\n",
            "42".repeat(32),
            "37".repeat(32)
        ),
    )
    .unwrap();
    let identity = StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint("test-ops").unwrap(),
    );
    let store = FilesystemStore::create(
        &dir.join("ledger"),
        identity,
        BTreeMap::from([
            (CellId::Forecast, CellMacKey::from_bytes([0x42; 32])),
            (CellId::Tape, CellMacKey::from_bytes([0x37; 32])),
        ]),
    )
    .unwrap();
    (dir, store)
}

fn invoke(dir: &Path, args: &[&str], exit: i32) -> Envelope {
    invoke_with_golden(dir, args, exit, None)
}

fn invoke_with_golden(dir: &Path, args: &[&str], exit: i32, golden: Option<&[u8]>) -> Envelope {
    invoke_at(dir, args, exit, golden, "301")
}

fn invoke_at(dir: &Path, args: &[&str], exit: i32, golden: Option<&[u8]>, epoch: &str) -> Envelope {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_WORLD", "sim:W-forecast")
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", "test-ops")
        .env("SOURCE_DATE_EPOCH", epoch)
        .env("FDCARE_TRACE_LOG", dir.join("forecast-reads.jsonl"))
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!stdout.contains("private-operator-identifier"));
    if let Some(expected) = golden {
        assert_eq!(
            output.stdout.as_slice(),
            expected,
            "frozen forecast response differs"
        );
    }
    Envelope::decode_and_verify(
        stdout.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap()
}

fn rows(envelope: &Envelope) -> &[JsonValue] {
    envelope
        .data()
        .get("registrations")
        .unwrap()
        .as_array()
        .unwrap()
}

#[test]
fn ledger_reads_registration_order_filters_outcomes_and_authenticates_the_partition() {
    let (dir, mut store) = fixture();
    let empty = invoke(&dir, &["forecast", "ledger"], 0);
    assert!(rows(&empty).is_empty() && empty.anchor().heads.is_empty());
    assert_eq!(
        invoke(&dir, &["forecast", "score", "fcst-absent"], 3)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        220,
    );
    let empty_lanes = invoke_with_golden(
        &dir,
        &["forecast", "lanes"],
        0,
        Some(include_bytes!(
            "goldens/envelopes/forecast_lanes.golden.json"
        )),
    );
    assert!(
        empty_lanes
            .data()
            .get("lanes")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    let lane = Section10Lane::WonderProvisionalResidence;
    let author = "private-operator-identifier";
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let time = RecordTime::new(instant(100).as_micros(), "sim-clock", 0).unwrap();
    let mut committed = Vec::new();
    for rec in [
        record(author, "slot-b", lane),
        record(author, "slot-a", lane),
        record("other-baseline", "slot-c", Section10Lane::CpiSegd02),
    ] {
        committed.push(
            registry
                .register(
                    &mut store,
                    &mut writer,
                    rec,
                    None,
                    time.clone(),
                    &mut NoopTraceSink,
                )
                .unwrap(),
        );
    }
    writer.close(&mut store).unwrap();
    let pending_without_tape = invoke(
        &dir,
        &["forecast", "score", committed[0].forecast_id.as_str()],
        4,
    );
    assert_eq!(
        pending_without_tape
            .data()
            .get("score_status")
            .unwrap()
            .as_str(),
        Some("pending")
    );
    assert!(pending_without_tape.claims().is_empty());
    assert_eq!(pending_without_tape.anchor().heads.len(), 1);
    assert_eq!(pending_without_tape.anchor().heads[0].cell, "CELL-FCST");
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut tape_writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let snapshots = populate_section_10_4_week_1_tape(
        &mut tape,
        &mut store,
        &mut tape_writer,
        instant(300),
        instant(300),
        &mut NoopTraceSink,
    )
    .unwrap();
    let snap = snapshots
        .iter()
        .find(|c| c.entry.lane == lane.lane_id())
        .unwrap();
    let outcome = registry
        .resolve_from_tape(
            &mut store,
            &mut writer,
            &mut tape_writer,
            &mut tape,
            &committed[0].forecast_id,
            &snap.entry.vintage,
            snap.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"release")),
            Some(0),
            ResolutionKind::First,
            instant(301),
            StalenessMonitor {
                max_age: lane.default_max_age(),
            },
            RecordTime::new(instant(301).as_micros(), "sim-clock", 0).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    tape_writer.close(&mut store).unwrap();
    writer.close(&mut store).unwrap();
    let partition = store.partition_path().to_owned();
    drop(store);

    let page = invoke(
        &dir,
        &[
            "forecast",
            "ledger",
            "--limit",
            "1",
            "--author",
            "baseline:private-operator-identifier",
            "--lane",
            lane.slug(),
        ],
        0,
    );
    assert_eq!(page.world().unwrap().tenant.as_deref(), Some("test-ops"));
    assert_eq!(page.anchor().heads.len(), 2);
    let heads = &page.anchor().heads;
    assert_eq!(
        heads.iter().find(|h| h.cell == "CELL-FCST").unwrap().seq,
        outcome.fcst_resolution_seq
    );
    assert_eq!(
        heads.iter().find(|h| h.cell == "CELL-TAPE").unwrap().seq,
        outcome.tape_resolution_seq
    );
    assert_eq!(rows(&page).len(), 1);
    let first = rows(&page)[0].as_object().unwrap();
    assert_eq!(
        first.get("forecast_id").unwrap().as_str(),
        Some(committed[0].forecast_id.as_str())
    );
    assert_eq!(first.get("resolution").unwrap().as_str(), Some("first"));
    assert_eq!(first.get("score_status").unwrap().as_str(), Some("scored"));
    let action = &page.next_actions()[0].command;
    let mut next_args = vec!["forecast", "ledger"];
    next_args.extend(action.argv.iter().map(String::as_str));
    let next = invoke(&dir, &next_args, 0);
    assert_eq!(rows(&next).len(), 1);
    let second = rows(&next)[0].as_object().unwrap();
    assert_eq!(
        second.get("forecast_id").unwrap().as_str(),
        Some(committed[1].forecast_id.as_str())
    );
    assert_eq!(
        second.get("resolution").unwrap().as_str(),
        Some("unresolved")
    );
    assert_eq!(first.get("question"), second.get("question"));
    assert_ne!(first.get("slot"), second.get("slot"));
    assert!(
        next.page()
            .unwrap()
            .list
            .as_ref()
            .unwrap()
            .next_cursor
            .is_none()
    );
    let other = invoke(
        &dir,
        &[
            "forecast",
            "ledger",
            "--lane",
            Section10Lane::CpiSegd02.slug(),
        ],
        0,
    );
    assert_eq!(rows(&other).len(), 1);
    for args in [
        vec!["--author", "ambiguous"],
        vec!["--cursor", "9999"],
        vec!["--limit", "0"],
    ] {
        let mut cmd = vec!["forecast", "ledger"];
        cmd.extend(args);
        assert_eq!(invoke(&dir, &cmd, 2).refusal().unwrap().code.as_u16(), 346);
    }
    let all = invoke_with_golden(
        &dir,
        &["forecast", "ledger"],
        0,
        Some(include_bytes!(
            "goldens/envelopes/forecast_ledger.golden.json"
        )),
    );
    assert_eq!(rows(&all).len(), 3);

    let scored = invoke_with_golden(
        &dir,
        &[
            "forecast",
            "score",
            committed[0].forecast_id.as_str(),
            "--author",
            "baseline:private-operator-identifier",
            "--lane",
            lane.slug(),
        ],
        0,
        Some(include_bytes!(
            "goldens/envelopes/forecast_score.golden.json"
        )),
    );
    assert_eq!(
        scored.data().get("score_status").unwrap().as_str(),
        Some("scored")
    );
    assert_eq!(
        scored.data().get("forecast_id").unwrap().as_str(),
        Some(committed[0].forecast_id.as_str())
    );
    assert_eq!(scored.claims().len(), 1);
    assert_eq!(
        invoke_at(
            &dir,
            &["forecast", "score", committed[0].forecast_id.as_str()],
            3,
            None,
            "300",
        )
        .refusal()
        .unwrap()
        .code
        .as_u16(),
        248,
        "the exact outcome boundary succeeds, but earlier evaluation cannot use that outcome"
    );
    let claim = &scored.claims()[0];
    let fdcare_cli::envelope::EnvelopeClaimRepr::Interval { lo, hi, .. } = &claim.repr else {
        panic!("expected a numerical proper loss claim");
    };
    let expected_loss = outcome.proper_loss_ppm.map(|ppm| ppm as f64);
    assert!(expected_loss.is_some());
    assert_eq!((*lo, *hi), (expected_loss, expected_loss));
    assert!(claim.provenance.synthetic);
    let evidence = &claim.provenance.evidence_refs;
    assert!(evidence.contains(&committed[0].reg_record_digest.to_hex()));
    assert!(evidence.contains(&snap.record_digest.to_hex()));
    assert!(evidence.contains(&snap.entry_id.to_string()));

    let pending = invoke(
        &dir,
        &["forecast", "score", committed[1].forecast_id.as_str()],
        4,
    );
    assert_eq!(
        pending.data().get("score_status").unwrap().as_str(),
        Some("pending")
    );

    // Due work excludes the resolved slot while retaining author and lane scope.
    let due = invoke_with_golden(
        &dir,
        &[
            "forecast",
            "due",
            "--author",
            "baseline:private-operator-identifier",
            "--lane",
            lane.slug(),
        ],
        0,
        Some(include_bytes!("goldens/envelopes/forecast_due.golden.json")),
    );
    assert_eq!(rows(&due).len(), 1);
    let due_row = rows(&due)[0].as_object().unwrap();
    assert_eq!(
        due_row.get("forecast_id").unwrap().as_str(),
        Some(committed[1].forecast_id.as_str())
    );
    assert_eq!(
        due_row.get("cutoff_us").unwrap().as_str(),
        Some("200000000")
    );
    assert_eq!(due.anchor().heads, all.anchor().heads);

    // Lane coverage describes registrations, pending work, and authenticated captures;
    // it does not pool proper losses across either lane or author.
    let lanes = invoke(&dir, &["forecast", "lanes"], 0);
    let coverage = lanes.data().get("lanes").unwrap().as_array().unwrap();
    assert_eq!(coverage.len(), 2);
    let residence = coverage
        .iter()
        .map(|value| value.as_object().unwrap())
        .find(|item| item.get("lane").unwrap().as_str() == Some(lane.slug()))
        .unwrap();
    assert_eq!(
        residence.get("registration_count").unwrap().as_str(),
        Some("2")
    );
    assert_eq!(
        residence.get("unresolved_count").unwrap().as_str(),
        Some("1")
    );
    assert_eq!(residence.get("due_count").unwrap().as_str(), Some("1"));
    assert_eq!(
        residence.get("source_state").unwrap().as_str(),
        Some("Live")
    );
    assert_eq!(residence.get("capture_count").unwrap().as_str(), Some("1"));
    assert_eq!(lanes.anchor().heads, all.anchor().heads);
    let first_lane = invoke(&dir, &["forecast", "lanes", "--limit", "1"], 0);
    let mut next_args = vec!["forecast", "lanes"];
    next_args.extend(
        first_lane.next_actions()[0]
            .command
            .argv
            .iter()
            .map(String::as_str),
    );
    let second_lane = invoke(&dir, &next_args, 0);
    let first_items = first_lane.data().get("lanes").unwrap().as_array().unwrap();
    let second_items = second_lane.data().get("lanes").unwrap().as_array().unwrap();
    assert_eq!(first_items.len(), 1);
    assert_eq!(second_items.len(), 1);
    assert_ne!(first_items[0], second_items[0]);
    assert!(!second_lane.page().unwrap().list.as_ref().unwrap().truncated);
    assert_eq!(
        invoke(&dir, &["forecast", "lanes", "--limit", "0"], 2)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        346
    );

    fs::write(partition.join("identity"), b"damaged").unwrap();
    assert_eq!(
        invoke(&dir, &["forecast", "ledger"], 8)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        235
    );
}

#[test]
fn due_respects_exact_cutoff_and_future_slots_while_missing_tapes_degrade_coverage() {
    let (dir, mut store) = fixture();
    let lane = Section10Lane::StatCan13100768;
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let time = RecordTime::new(instant(100).as_micros(), "sim-clock", 0).unwrap();
    let mut due_ids = Vec::new();
    for (slot, cutoff) in [("due-first", 200), ("due-boundary", 301), ("future", 302)] {
        let mut rec = record("private-operator-identifier", slot, lane);
        rec.cutoff_rule = CutoffRule::StrictValidStart(instant(cutoff));
        let registration = registry
            .register(
                &mut store,
                &mut writer,
                rec,
                None,
                time.clone(),
                &mut NoopTraceSink,
            )
            .unwrap();
        if cutoff <= 301 {
            due_ids.push(registration.forecast_id);
        }
    }
    writer.close(&mut store).unwrap();
    drop(store);
    let due = invoke(&dir, &["forecast", "due", "--limit", "1"], 0);
    assert_eq!(rows(&due).len(), 1);
    assert_eq!(
        rows(&due)[0]
            .as_object()
            .unwrap()
            .get("forecast_id")
            .unwrap()
            .as_str(),
        Some(due_ids[0].as_str())
    );
    let mut next_args = vec!["forecast", "due"];
    next_args.extend(
        due.next_actions()[0]
            .command
            .argv
            .iter()
            .map(String::as_str),
    );
    let next = invoke(&dir, &next_args, 0);
    assert_eq!(rows(&next).len(), 1);
    assert_eq!(
        rows(&next)[0]
            .as_object()
            .unwrap()
            .get("forecast_id")
            .unwrap()
            .as_str(),
        Some(due_ids[1].as_str())
    );
    assert!(!next.page().unwrap().list.as_ref().unwrap().truncated);
    assert_eq!(due.anchor().heads, next.anchor().heads);
    let coverage = invoke(&dir, &["forecast", "lanes"], 4);
    let item = coverage.data().get("lanes").unwrap().as_array().unwrap()[0]
        .as_object()
        .unwrap();
    assert_eq!(item.get("registration_count").unwrap().as_str(), Some("3"));
    assert_eq!(item.get("unresolved_count").unwrap().as_str(), Some("3"));
    assert_eq!(item.get("due_count").unwrap().as_str(), Some("2"));
    assert_eq!(item.get("source_state").unwrap().as_str(), Some("Missing"));
    assert_eq!(item.get("capture_count").unwrap().as_str(), Some("0"));
    assert_eq!(coverage.anchor().heads, due.anchor().heads);
}

#[test]
fn resolve_rejects_caller_owned_evidence_and_outcome_flags_without_appending() {
    let (dir, mut store) = fixture();
    let lane = Section10Lane::WonderProvisionalResidence;
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let registration = ForecastRegistry::new(WorldKind::Sim)
        .register(
            &mut store,
            &mut writer,
            record("private-operator-identifier", "protected-source", lane),
            None,
            RecordTime::new(instant(100).as_micros(), "sim-clock", 0).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(&mut store).unwrap();
    let partition = store.partition_path().to_owned();
    // Merely naming a capture directory cannot confer producer authority.
    fs::write(
        partition.join("source-resolver.toml"),
        format!("ingest_root = {:?}\n", dir),
    )
    .unwrap();
    drop(store);
    let before = invoke(&dir, &["forecast", "ledger"], 0);
    for _ in 0..2 {
        let denied = invoke_with_golden(
            &dir,
            &["forecast", "resolve", registration.forecast_id.as_str()],
            7,
            Some(include_bytes!(
                "goldens/envelopes/forecast_resolve.golden.json"
            )),
        );
        assert_eq!(denied.refusal().unwrap().code.as_u16(), 318);
    }
    for forbidden in ["--outcome", "--data", "--eligibility"] {
        let denied = invoke(
            &dir,
            &[
                "forecast",
                "resolve",
                registration.forecast_id.as_str(),
                forbidden,
                "0",
            ],
            2,
        );
        assert_eq!(denied.refusal().unwrap().code.as_u16(), 346);
    }
    let after = invoke(&dir, &["forecast", "ledger"], 0);
    assert_eq!(before.anchor().heads, after.anchor().heads);
    assert_eq!(
        rows(&after)[0]
            .as_object()
            .unwrap()
            .get("resolution")
            .unwrap()
            .as_str(),
        Some("unresolved")
    );
}
