//! Reopen a sealed world/tenant store in a new fdcare process on every read.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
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
    QuestionId, ResolutionKind, Section10Lane, StalenessMonitor, TapeRegistry, VoidReason,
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
        .args((!args.contains(&"--json")).then_some("--json"))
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

fn action_args<'a>(envelope: &'a Envelope, verb: &str) -> Vec<&'a str> {
    let cmd = envelope
        .next_actions()
        .iter()
        .map(|action| &action.command)
        .find(|cmd| cmd.verb == verb)
        .expect("expected a typed read action");
    assert_eq!(cmd.program, "fdcare");
    let mut args: Vec<_> = cmd.verb.split_whitespace().collect();
    args.extend(cmd.argv.iter().map(String::as_str));
    assert!(args.contains(&"--json"));
    assert!(
        args.windows(2)
            .any(|pair| pair == ["--world", "sim:W-forecast"])
    );
    args
}

fn next_cursor(envelope: &Envelope) -> &str {
    let page = envelope.page().unwrap().list.as_ref().unwrap();
    assert!(page.truncated);
    page.next_cursor.as_deref().unwrap()
}

fn assert_bad_page(dir: &Path, args: &[&str], epoch: &str) {
    let result = invoke_at(dir, args, 2, None, epoch);
    assert_eq!(result.refusal().unwrap().code.as_u16(), 346);
    assert!(result.data().get("registrations").is_none());
    assert!(result.data().get("lanes").is_none());
}

fn assert_unavailable(dir: &Path, args: &[&str], epoch: &str) {
    let result = invoke_at(dir, args, 3, None, epoch);
    assert_eq!(result.refusal().unwrap().code.as_u16(), 248);
    assert!(result.claims().is_empty());
    for key in ["registrations", "lanes", "forecast_id", "score_status"] {
        assert!(result.data().get(key).is_none(), "premature {key}");
    }
}

fn forecast_tier(envelope: &Envelope) -> (&JsonObject, &JsonObject) {
    let tiers = envelope
        .data()
        .get("next_actions")
        .unwrap()
        .as_array()
        .unwrap();
    let tier = tiers.last().unwrap().as_object().unwrap();
    let source = tier
        .get("sources")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter_map(JsonValue::as_object)
        .find(|s| s.get("id").and_then(JsonValue::as_str) == Some("due_forecasts"))
        .expect("due forecasts must be accounted for even when unavailable");
    (tier, source)
}

#[test]
fn orientation_ranks_subsecond_cutoffs_and_follows_the_original_queue() {
    let (dir, mut store) = fixture();
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let mut ranked = Vec::new();
    // Reverse registration order and exceed the 16-item orientation cap.
    // All 17 overdue slots display -1 second. The last slot becomes due
    // while a user follows the queue link.
    for index in (0..18).rev() {
        let mut rec = record(
            "private-operator-identifier",
            &format!("review-{index}"),
            Section10Lane::StatCan13100768,
        );
        let cutoff = if index == 17 {
            instant(202)
        } else {
            DcInstant::from_micros(instant(200).as_micros() + index + 1)
        };
        rec.cutoff_rule = CutoffRule::StrictValidStart(cutoff);
        let committed = registry
            .register(
                &mut store,
                &mut writer,
                rec,
                None,
                RecordTime::new(instant(100).as_micros(), "sim-clock", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap();
        if index != 17 {
            ranked.push(committed.forecast_id.as_str().to_owned());
        }
    }
    writer.close(&mut store).unwrap();
    drop(store);
    ranked.reverse();
    let head = invoke(&dir, &["ledger", "head"], 0);
    let gym = ["triage", "--focus", "gym"];
    let empty = invoke_at(&dir, &gym, 4, None, "200");
    let (_, source) = forecast_tier(&empty);
    assert_eq!(
        source.get("state").and_then(JsonValue::as_str),
        Some("live")
    );
    assert_eq!(
        source.get("items_count").and_then(JsonValue::as_str),
        Some("0")
    );
    assert!(
        rows(&invoke_at(
            &dir,
            &action_args(&empty, "forecast due"),
            0,
            None,
            "202"
        ))
        .is_empty()
    );

    for args in [&gym[..], &["triage"][..], &[][..]] {
        let triage = invoke_at(&dir, args, 4, None, "201");
        let (tier, source) = forecast_tier(&triage);
        assert_eq!(
            source.get("items_count").and_then(JsonValue::as_str),
            Some("17")
        );
        assert_eq!(
            source.get("backing_verb").and_then(JsonValue::as_str),
            Some("forecast due")
        );
        let items = tier.get("items").unwrap().as_array().unwrap();
        let omitted: usize = source
            .get("items_omitted")
            .unwrap()
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!(omitted > 0 && !items.is_empty());
        assert_eq!(items.len() + omitted, ranked.len());
        for (row, id) in items.iter().zip(&ranked) {
            let row = row.as_object().unwrap();
            assert_eq!(row.get("id").and_then(JsonValue::as_str), Some(id.as_str()));
            assert_eq!(
                row.get("time_left_s").and_then(JsonValue::as_str),
                Some("-1")
            );
        }
        let action = action_args(&triage, "forecast due");
        assert_bad_page(&dir, &action, "200");
        let queue = invoke_at(&dir, &action, 0, None, "202");
        let context = triage.data().get("context").unwrap().as_object().unwrap();
        assert_eq!(
            context.get("forecast_as_of").and_then(JsonValue::as_str),
            queue.anchor().as_of.as_deref()
        );
        let direct = invoke_at(&dir, &["forecast", "due"], 0, None, "201");
        assert_eq!(queue.anchor(), direct.anchor());
        assert_eq!(rows(&queue), rows(&direct));
        assert_eq!(rows(&queue).len(), ranked.len());
    }
    let next = invoke_at(&dir, &["next"], 4, None, "201");
    for (action, id) in next.next_actions().iter().zip(&ranked) {
        assert_eq!(action.command.verb, "forecast score");
        assert_eq!(action.command.argv.first(), Some(id));
    }
    assert_eq!(next.next_actions().len(), 5);
    let custody = invoke_at(&dir, &["triage", "--focus", "custody"], 4, None, "201");
    assert!(
        !custody
            .next_actions()
            .iter()
            .any(|a| a.command.verb.starts_with("forecast "))
    );
    assert!(!custody.to_canonical_json().contains("forecast_as_of"));
    assert_eq!(
        rows(&invoke_at(&dir, &["forecast", "due"], 0, None, "202")).len(),
        18
    );
    assert_eq!(
        invoke(&dir, &["ledger", "head"], 0).to_canonical_json(),
        head.to_canonical_json()
    );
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
    let next_args = action_args(&page, "forecast ledger");
    assert!(
        next_args
            .windows(2)
            .any(|arg| arg[0] == "--author" && arg[1].starts_with("digest:"))
    );
    let next = invoke(&dir, &next_args, 0);
    let token = next_cursor(&page);
    assert_eq!(
        next.page()
            .unwrap()
            .list
            .as_ref()
            .unwrap()
            .cursor
            .as_deref(),
        Some(token)
    );
    // The original filter spelling and the emitted handles identify the same query.
    let by_name = invoke_at(
        &dir,
        &[
            "forecast",
            "ledger",
            "--author",
            "baseline:private-operator-identifier",
            "--lane",
            lane.slug(),
            "--cursor",
            token,
            "--limit",
            "1",
        ],
        0,
        None,
        "302",
    );
    assert_eq!(by_name.to_canonical_json(), next.to_canonical_json());
    for (principal, filter_lane) in [
        ("baseline:other-baseline", lane.slug()),
        (
            "baseline:private-operator-identifier",
            Section10Lane::CpiSegd02.slug(),
        ),
    ] {
        assert_bad_page(
            &dir,
            &[
                "forecast",
                "ledger",
                "--author",
                principal,
                "--lane",
                filter_lane,
                "--cursor",
                token,
            ],
            "301",
        );
    }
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
    assert!(
        scored.next_actions().is_empty(),
        "metadata-only capture must not offer a source rights read"
    );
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
    assert!(pending.next_actions().is_empty());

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
    assert_eq!(first_lane.next_actions()[0].command.verb, "forecast lanes");
    let next_args = action_args(&first_lane, "forecast lanes");
    let second_lane = invoke(&dir, &next_args, 0);
    let delayed = invoke_at(&dir, &next_args, 0, None, "1900000000");
    assert_eq!(delayed.to_canonical_json(), second_lane.to_canonical_json());
    let first_items = first_lane.data().get("lanes").unwrap().as_array().unwrap();
    let second_items = second_lane.data().get("lanes").unwrap().as_array().unwrap();
    assert_eq!(first_items.len(), 1);
    assert_eq!(second_items.len(), 1);
    assert_ne!(first_items[0], second_items[0]);
    for (summary, item) in [
        (&first_lane, &first_items[0]),
        (&second_lane, &second_items[0]),
    ] {
        let item = item.as_object().unwrap();
        let key = item.get("lane_handle").unwrap().as_str().unwrap();
        assert_bad_page(&dir, &["forecast", "lanes", "--cursor", key], "301");
        for verb in ["forecast due", "forecast ledger"] {
            let args = action_args(summary, verb);
            assert!(args.windows(2).any(|arg| arg == ["--lane", key]));
            let detail = invoke_at(&dir, &args, 0, None, "302");
            assert_eq!(detail.anchor(), summary.anchor());
            assert_eq!(rows(&detail).len(), 1);
            assert_eq!(
                rows(&detail)[0].as_object().unwrap().get("lane"),
                item.get("lane")
            );
        }
    }
    assert!(!second_lane.page().unwrap().list.as_ref().unwrap().truncated);
    assert_eq!(
        invoke(&dir, &["forecast", "lanes", "--limit", "0"], 2)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        346
    );

    let gym = ["triage", "--focus", "gym"];
    let triage = invoke(&dir, &gym, 4);
    let (tier, source) = forecast_tier(&triage);
    assert_eq!(
        source.get("items_count").and_then(JsonValue::as_str),
        Some("2")
    );
    let listed = tier.get("items").unwrap().as_array().unwrap();
    for (index, registration) in committed.iter().enumerate() {
        let id = registration.forecast_id.as_str();
        assert_eq!(
            listed.iter().any(|row| row
                .as_object()
                .unwrap()
                .get("id")
                .and_then(JsonValue::as_str)
                == Some(id)),
            index != 0,
            "only unresolved slots belong in the queue"
        );
    }
    fs::write(partition.join("identity"), b"damaged").unwrap();
    assert_eq!(
        invoke(&dir, &["forecast", "ledger"], 8)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        235
    );
    let unavailable = invoke(&dir, &gym, 4);
    let (_, source) = forecast_tier(&unavailable);
    assert_eq!(
        source.get("state").and_then(JsonValue::as_str),
        Some("unavailable")
    );
    let reason = source.get("reason").unwrap().as_str().unwrap();
    assert!(reason.contains("FDCARE-REF-235"));
    assert!(!reason.contains(dir.to_str().unwrap()));
    for blocked in [&unavailable, &invoke(&dir, &["next"], 4)] {
        let json = blocked.to_canonical_json();
        assert!(
            committed
                .iter()
                .all(|r| !json.contains(r.forecast_id.as_str()))
        );
        assert!(!json.contains("forecast_as_of"));
        assert!(
            !blocked
                .next_actions()
                .iter()
                .any(|a| a.command.verb.starts_with("forecast "))
        );
    }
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
    let next_args = action_args(&due, "forecast due");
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
    // A fresh query sees the newly due slot. A continuation never mixes cuts,
    // including when the caller requests a larger second page.
    let delayed = invoke_at(&dir, &next_args, 0, None, "302");
    assert_eq!(delayed.to_canonical_json(), next.to_canonical_json());
    let token = next_cursor(&due);
    let larger = invoke_at(
        &dir,
        &["forecast", "due", "--cursor", token, "--limit", "50"],
        0,
        None,
        "302",
    );
    assert_eq!(rows(&larger), rows(&next));
    assert_eq!(larger.anchor(), due.anchor());
    let fresh = invoke_at(&dir, &["forecast", "due"], 0, None, "302");
    assert_eq!(rows(&fresh).len(), 3);
    assert_bad_page(&dir, &next_args, "300");
    assert_bad_page(&dir, &["forecast", "ledger", "--cursor", token], "301");
    assert_bad_page(&dir, &["forecast", "lanes", "--cursor", token], "301");
    assert_bad_page(
        &dir,
        &["forecast", "due", "--cursor", token, "--cursor", token],
        "301",
    );
    assert_bad_page(
        &dir,
        &["forecast", "due", "--limit", "1", "--limit", "2"],
        "301",
    );
    for bad in [
        "1".to_owned(),
        "x".repeat(129),
        token.replacen("fc1:", "fc2:", 1),
        token.replacen(":301000000:", ":0301000000:", 1),
        token.replacen(":301000000:", ":300999999:", 1),
        token.replacen(":301000000:", ":9223372036854775808:", 1),
        format!("{token}:extra"),
    ] {
        assert_ne!(bad, token);
        assert_bad_page(&dir, &["forecast", "due", "--cursor", &bad], "301");
    }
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
    let scoped = invoke_at(
        &dir,
        &action_args(&coverage, "forecast due"),
        0,
        None,
        "302",
    );
    assert_eq!(scoped.anchor(), coverage.anchor());
    assert_eq!(rows(&scoped).len(), 2);
    let history = invoke_at(
        &dir,
        &action_args(&coverage, "forecast ledger"),
        0,
        None,
        "302",
    );
    assert_eq!(rows(&history).len(), 3);
    assert_eq!(history.anchor(), coverage.anchor());
    let early = invoke_at(&dir, &["forecast", "lanes"], 4, None, "150");
    assert_eq!(early.next_actions().len(), 1);
    assert_eq!(early.next_actions()[0].command.verb, "forecast ledger");
}

#[test]
fn forecast_cursors_reject_position_edits_world_rebinding_and_tape_only_appends() {
    let (dir, mut store) = fixture();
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
    for (slot, lane) in [
        ("first", Section10Lane::WonderProvisionalResidence),
        ("second", Section10Lane::CpiSegd02),
    ] {
        registry
            .register(
                &mut store,
                &mut writer,
                record("private-operator-identifier", slot, lane),
                None,
                time.clone(),
                &mut NoopTraceSink,
            )
            .unwrap();
    }
    writer.close(&mut store).unwrap();
    let lanes = invoke(&dir, &["forecast", "lanes", "--limit", "1"], 4);
    let due = invoke(&dir, &["forecast", "due", "--limit", "1"], 0);
    let ledger = invoke(&dir, &["forecast", "ledger", "--limit", "1"], 0);
    let triage = invoke(&dir, &["triage", "--focus", "gym"], 4);
    let actions = [
        action_args(&lanes, "forecast lanes"),
        action_args(&lanes, "forecast due"),
        action_args(&lanes, "forecast ledger"),
        action_args(&due, "forecast due"),
        action_args(&ledger, "forecast ledger"),
        action_args(&triage, "forecast due"),
    ];
    let token = next_cursor(&lanes);
    let edited = token.replacen(":301000000:1:", ":301000000:0:", 1);
    assert_ne!(edited, token);
    assert_bad_page(&dir, &["forecast", "lanes", "--cursor", &edited], "301");
    let catalog = |bundle: &[u8]| {
        let world = WorldSelector::parse("sim:W-forecast").unwrap();
        let descriptor = WorldDescriptor::new(world, Digest32::blake3(bundle)).unwrap();
        let catalog = WorldCatalog::new(vec![descriptor]).unwrap();
        fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    };
    catalog(b"different-bundle");
    let rebound = invoke(&dir, &["forecast", "lanes", "--limit", "1"], 4);
    assert_eq!(rebound.anchor(), lanes.anchor());
    assert_ne!(next_cursor(&rebound), token);
    for args in &actions {
        assert_bad_page(&dir, args, "301");
    }
    catalog(b"public-release-bundle");
    let following = invoke(&dir, &actions[0], 4);
    assert_eq!(following.anchor(), lanes.anchor());
    assert!(!following.page().unwrap().list.as_ref().unwrap().truncated);
    // Move only CELL-TAPE. Checking the forecast sequence alone would accept
    // every stale continuation and link, including the old missing-source state.
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    populate_section_10_4_week_1_tape(
        &mut TapeRegistry::new(WorldKind::Sim),
        &mut store,
        &mut writer,
        instant(300),
        instant(300),
        &mut NoopTraceSink,
    )
    .unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    let live = invoke(&dir, &["forecast", "lanes"], 0);
    assert_eq!(lanes.anchor().heads.len(), 1);
    assert_eq!(live.anchor().heads.len(), 2);
    assert!(live.anchor().heads.contains(&lanes.anchor().heads[0]));
    // The tape moved independently. Even a due query limited to one item
    // cannot attribute the new anchor to a time before those captures.
    let ids: Vec<_> = rows(&invoke(&dir, &["forecast", "due"], 0))
        .iter()
        .map(|r| {
            r.as_object()
                .unwrap()
                .get("forecast_id")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(ids.len(), 2);
    for args in [
        &["triage"][..],
        &["triage", "--focus", "gym"][..],
        &[][..],
        &["next"][..],
    ] {
        let early = invoke_at(&dir, args, 4, None, "299");
        let encoded = early.to_canonical_json();
        assert!(ids.iter().all(|id| !encoded.contains(id.as_str())));
        assert!(!encoded.contains("forecast_as_of"));
        assert!(
            !early
                .next_actions()
                .iter()
                .any(|a| a.command.verb.starts_with("forecast "))
        );
        if args != ["next"] {
            let (tier, source) = forecast_tier(&early);
            assert_eq!(
                source.get("state").and_then(JsonValue::as_str),
                Some("unavailable")
            );
            assert!(
                source
                    .get("reason")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .contains("FDCARE-REF-248")
            );
            assert!(tier.get("items").unwrap().as_array().unwrap().is_empty());
        }
        let exact = invoke_at(&dir, args, 4, None, "300");
        assert!(
            ids.iter()
                .all(|id| exact.to_canonical_json().contains(id.as_str()))
        );
        if args != ["next"] {
            let queue = invoke(&dir, &action_args(&exact, "forecast due"), 0);
            assert_eq!(queue.anchor().heads, live.anchor().heads);
            assert_eq!(
                queue.anchor().as_of.as_deref(),
                Some("1970-01-01T00:05:00Z")
            );
            assert_eq!(rows(&queue).len(), 2);
        }
    }
    for verb in ["ledger", "due", "lanes"] {
        let args = ["forecast", verb, "--limit", "1"];
        assert_unavailable(&dir, &args, "299");
        let at_capture = invoke_at(&dir, &args, 0, None, "300");
        assert_eq!(at_capture.anchor().heads, live.anchor().heads);
    }
    for args in &actions {
        assert_bad_page(&dir, args, "301");
    }
}

#[test]
fn forecast_reads_respect_uncertainty_and_withhold_early_pending_void_and_restated_status() {
    let (dir, mut store) = fixture();
    let lane = Section10Lane::WonderProvisionalResidence;
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut register = |slot: &str, uncertainty| {
        registry
            .register(
                &mut store,
                &mut writer,
                record("private-operator-identifier", slot, lane),
                None,
                RecordTime::new(instant(100).as_micros(), "sim-clock", uncertainty).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap()
            .forecast_id
    };
    let original = register("original", 1_000_000);
    let void = register("suppressed", 0);
    let revision = register("revision", 0);
    writer.close(&mut store).unwrap();

    // The earliest registration has the largest upper bound. Looking at just
    // the head or only the displayed rows would miss its uncertainty.
    let gym = ["triage", "--focus", "gym"];
    let early = invoke_at(&dir, &gym, 4, None, "100");
    let (_, blocked) = forecast_tier(&early);
    assert_eq!(
        blocked.get("state").and_then(JsonValue::as_str),
        Some("unavailable")
    );
    assert!(
        !early
            .next_actions()
            .iter()
            .any(|a| a.command.verb == "forecast due")
    );
    let exact = invoke_at(&dir, &gym, 4, None, "101");
    let (_, empty) = forecast_tier(&exact);
    assert_eq!(empty.get("state").and_then(JsonValue::as_str), Some("live"));
    assert!(rows(&invoke(&dir, &action_args(&exact, "forecast due"), 0)).is_empty());
    for (verb, exit) in [("ledger", 0), ("due", 0), ("lanes", 4)] {
        let args = ["forecast", verb];
        assert_unavailable(&dir, &args, "100");
        let admitted = invoke_at(&dir, &args, exit, None, "101");
        assert_eq!(
            admitted.anchor().as_of.as_deref(),
            Some("1970-01-01T00:01:41Z")
        );
    }
    let pending = ["forecast", "score", original.as_str()];
    assert_unavailable(&dir, &pending, "100");
    let at_upper = invoke_at(&dir, &pending, 4, None, "101");
    assert_eq!(
        at_upper.data().get("score_status").unwrap().as_str(),
        Some("pending")
    );
    // Scoring depends on the selected slot. Another registration's uncertainty
    // cannot move this independent slot's availability.
    let other = invoke_at(&dir, &["forecast", "score", void.as_str()], 4, None, "100");
    assert_eq!(
        other.data().get("score_status").unwrap().as_str(),
        Some("pending")
    );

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
    let captures = populate_section_10_4_week_1_tape(
        &mut tape,
        &mut store,
        &mut tape_writer,
        instant(300),
        instant(300),
        &mut NoopTraceSink,
    )
    .unwrap();
    let capture = captures
        .iter()
        .find(|c| c.entry.lane == lane.lane_id())
        .unwrap();
    for (id, kind, category) in [
        (&original, ResolutionKind::First, Some(0)),
        (&void, ResolutionKind::Void(VoidReason::Suppressed), None),
        (&revision, ResolutionKind::Restated(1), Some(1)),
    ] {
        registry
            .resolve_from_tape(
                &mut store,
                &mut writer,
                &mut tape_writer,
                &mut tape,
                id,
                &capture.entry.vintage,
                capture.entry_id,
                ClaimId::from_digest(Digest32::blake3(id.as_str().as_bytes())),
                category,
                kind,
                instant(301),
                StalenessMonitor {
                    max_age: lane.default_max_age(),
                },
                RecordTime::new(instant(301).as_micros(), "sim-clock", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap();
    }
    tape_writer.close(&mut store).unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    for (id, status) in [(&void, "void"), (&revision, "restated")] {
        let args = ["forecast", "score", id.as_str()];
        assert_unavailable(&dir, &args, "300");
        let ready = invoke_at(&dir, &args, 4, None, "301");
        assert_eq!(
            ready.data().get("score_status").unwrap().as_str(),
            Some(status)
        );
        assert!(ready.claims().is_empty());
        assert!(ready.next_actions().is_empty());
    }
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
