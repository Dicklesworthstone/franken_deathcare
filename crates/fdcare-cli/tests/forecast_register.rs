//! A Sim operator provisions two immutable slots and runs the actual binary repeatedly.
#[path = "forecast_register/secondary_views.rs"]
mod secondary_views;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_claim::envelope::{Envelope, JsonObject, VerifyOptions, parse_dc_instant_rfc3339};
use fdcare_core::ids::{Digest32, MeasurandId, Sha256, TenantId, WorldKind};
use fdcare_core::rights::vintage::ADAPTER_ID;
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::forecast::{
    CutoffRule, ForecastDistribution, ForecastPurpose, ForecastRecord, ForecastRegistry, Principal,
    PrincipalKind, SlotId, WitnessReceiptId, WitnessTimeBound,
};
use fdcare_ledger::ledger::{
    AppendRequest, CellId, CellMacKey, LedgerReader, LedgerWriter, NoopTraceSink, RecordKind,
    RecordTime,
};
use fdcare_ledger::source_resolver::{SourceOutcomeDomain, SourceResolverBinding};
use fdcare_ledger::tape::Section10Lane;
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

fn fixture_baseline() -> ForecastRecord {
    // Use the project's canonical, encoder-produced baseline wire fixture as operator input.
    let input = include_str!("../../../goldens/formats/FMT-FCST-1.golden.toml");
    let hex = input
        .lines()
        .find_map(|line| line.strip_prefix("hex = \""))
        .unwrap()
        .trim_end_matches('"');
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect::<Vec<_>>();
    ForecastRecord::decode_canonical(&bytes).unwrap()
}

fn admit(partition: &Path, record: &ForecastRecord) -> String {
    let template = record.to_canonical_bytes().unwrap();
    let digest = Digest32::blake3(&template).to_hex();
    fs::write(
        partition
            .join("forecast-templates")
            .join(format!("{digest}.fdfc")),
        template,
    )
    .unwrap();
    digest
}

fn call(dir: &Path, plan: &str, question: &str, extra: &[&str], exit: i32) -> Envelope {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .args([
            "forecast",
            "register",
            "--template",
            plan,
            "--question",
            question,
            "--dist",
        ])
        .arg(dir.join("dist.json"))
        .args(["--rule", "strict", "--baseline", "seasonal-naive", "--json"])
        .args(extra)
        .env("FDCARE_WORLD", "sim:W-registration")
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("store"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", "test-tenant")
        .env("SOURCE_DATE_EPOCH", "0")
        .env("FDCARE_TRACE_LOG", dir.join("forecast-register.jsonl"))
        .output()
        .unwrap();
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{extra:?}: {raw} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let envelope = Envelope::decode_and_verify(
        raw.trim_end(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap();
    assert_eq!(raw, format!("{}\n", envelope.to_canonical_json()));
    if exit == 0 {
        let registration = info(&envelope);
        if let Some(time) = registration.get("registered_at_us") {
            let at = parse_dc_instant_rfc3339(
                envelope.anchor().as_of.as_deref().unwrap(),
                "registration",
            )
            .unwrap();
            assert_eq!(
                at.as_micros(),
                time.as_str().unwrap().parse::<i64>().unwrap()
            );
        }
        if extra.contains(&"--dry-run") || registration.get("frozen_forecast_id").is_some() {
            assert!(envelope.next_actions().is_empty());
        }
    }
    envelope
}

fn info(e: &Envelope) -> &JsonObject {
    e.data().get("registration").unwrap().as_object().unwrap()
}

#[test]
fn operator_slot_registers_once_across_processes_with_frozen_cutoffs_and_baselines() {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs")
        .join(format!("forecast-register-{}-{micros}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let selector = WorldSelector::parse("sim:W-registration").unwrap();
    let world = WorldDescriptor::new(selector.clone(), Digest32::blake3(b"sim")).unwrap();
    fs::write(
        dir.join("catalog.toml"),
        WorldCatalog::new(vec![world]).unwrap().to_toml(),
    )
    .unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!("forecast = \"{}\"\n", "27".repeat(32)),
    )
    .unwrap();
    let identity = StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint("test-tenant").unwrap(),
    );
    let keys = BTreeMap::from([(CellId::Forecast, CellMacKey::from_bytes([0x27; 32]))]);
    let mut store =
        FilesystemStore::create(&dir.join("store"), identity.clone(), keys.clone()).unwrap();
    let partition = store.partition_path().to_owned();
    fs::create_dir(partition.join("forecast-templates")).unwrap();

    let mut baseline = fixture_baseline();
    let q = baseline.question.as_str().to_owned();
    // A simulated historic baseline remains exactly retryable after its cutoff.
    baseline.slot = SlotId::parse("old-slot").unwrap();
    baseline.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_secs(2_000).unwrap());
    baseline.registered_at = DcInstant::from_secs(1_000).unwrap();
    let old = admit(&partition, &baseline);
    let mut historical = ForecastRegistry::new(WorldKind::Sim);
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let original = historical
        .register(
            &mut store,
            &mut writer,
            baseline.clone(),
            None,
            RecordTime::new(baseline.registered_at.as_micros(), "original-sim", 0).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[500000,500000]}"#).unwrap();
    let retry = call(&dir, &old, &q, &[], 0);
    assert_eq!(
        format!("{}\n", retry.to_canonical_json()).as_bytes(),
        include_bytes!("goldens/envelopes/forecast_register.golden.json").as_slice()
    );
    fs::write(
        dir.join("forecast_register.golden.json"),
        format!("{}\n", retry.to_canonical_json()),
    )
    .unwrap();
    assert_eq!(
        info(&retry).get("forecast_id").unwrap().as_str(),
        Some(original.forecast_id.as_str())
    );

    baseline.slot = SlotId::parse("expired-new-slot").unwrap();
    assert_eq!(
        call(&dir, &admit(&partition, &baseline), &q, &[], 3)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        221
    );
    baseline.slot = SlotId::parse("new-slot").unwrap();
    baseline.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_micros(
        i64::try_from(micros).unwrap() + 86_400_000_000,
    ));
    let base = admit(&partition, &baseline);
    let mut primary = baseline.clone();
    primary.purpose = ForecastPurpose::ProspectivePrimary;
    primary.author = Principal::new(PrincipalKind::Agent, "simulation-forecaster").unwrap();
    primary.segment.author = primary.author.clone();
    primary.required_baselines = vec!["seasonal-naive".into()];
    // Generic model configurations may differ; only source-bound comparisons share a policy.
    primary.config_digest = Digest32::blake3(b"independent-model-configuration");
    let candidate = admit(&partition, &primary);
    assert_eq!(
        call(&dir, &candidate, &q, &[], 3)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        222
    );
    let dry = call(&dir, &base, &q, &["--dry-run"], 0);
    assert_eq!(info(&dry).get("registered").unwrap().as_bool(), Some(false));
    assert_eq!(
        call(&dir, &candidate, &q, &[], 3)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        222
    );
    call(&dir, &base, &q, &[], 0);
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[600000,400000]}"#).unwrap();
    let committed = call(&dir, &candidate, &q, &[], 0);
    let id = info(&committed)
        .get("forecast_id")
        .unwrap()
        .as_str()
        .unwrap();
    let action = &committed
        .next_actions()
        .first()
        .expect("primary score action")
        .command;
    assert_eq!(action.program, "fdcare");
    assert_eq!(action.verb, "forecast score");
    assert_eq!(action.argv, [id, "--world", "sim:W-registration", "--json"]);
    call(&dir, &candidate, &q, &["--dry-run"], 0);
    assert_eq!(
        info(&committed)
            .get("eligible_at_registration")
            .unwrap()
            .as_bool(),
        Some(true)
    );
    let rendered = committed.to_canonical_json();
    for private in [&q[..], primary.slot.as_str(), primary.author.id.as_str()] {
        assert!(!rendered.contains(private));
    }
    for field in ["author", "question", "slot"] {
        assert!(
            info(&committed)
                .get(field)
                .unwrap()
                .as_str()
                .unwrap()
                .starts_with("digest:")
        );
    }
    assert_ne!(
        info(&committed).get("registered_at_us").unwrap().as_str(),
        Some("0")
    );
    assert_eq!(
        call(&dir, &candidate, &q, &[], 0).to_canonical_json(),
        committed.to_canonical_json()
    );
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[700000,300000]}"#).unwrap();
    assert_eq!(
        call(&dir, &candidate, &q, &[], 6)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        230
    );
    fs::write(
        dir.join("dist.json"),
        r#"{"probs_ppm":[700000,300000],"registered_at":0}"#,
    )
    .unwrap();
    assert_eq!(
        call(&dir, &candidate, &q, &[], 2)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        346
    );
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[500000,500000]}"#).unwrap();
    // A witness committed after registration is outside the original receipt cut.
    // The late witness changes present evidence, while the historical retry stays byte-exact.
    let mut store =
        FilesystemStore::open_read_write(&dir.join("store"), identity.clone(), keys.clone())
            .unwrap();
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let after_cutoff = DcInstant::from_secs(2_001).unwrap();
    let witness = WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse("sim-late-witness").unwrap(),
        accepted_lo: after_cutoff,
        accepted_hi: after_cutoff,
        detached_token_digest: Digest32::blake3(b"sim-fixture-token"),
        verified: true,
    };
    let witness_recorded = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros();
    writer
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Witness,
                recorded: RecordTime::new(
                    i64::try_from(witness_recorded).unwrap(),
                    "sim-witness",
                    0,
                )
                .unwrap(),
                body_bytes: witness
                    .encode_committed_bytes(&original.forecast_id)
                    .unwrap(),
                deps: vec![(CellId::Forecast, original.reg_seq)],
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    assert_eq!(
        call(&dir, &old, &q, &[], 0).to_canonical_json(),
        retry.to_canonical_json()
    );
    let mut ro = FilesystemStore::open_read_only(&dir.join("store"), identity, keys).unwrap();
    let reopened = ForecastRegistry::open(&mut ro, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(reopened.ledger_records().len(), 3);
    let saved = reopened
        .get_by_slot(&primary.question, &primary.slot, &primary.author)
        .unwrap();
    assert_eq!(
        saved.record.distribution,
        ForecastDistribution::categorical_ppm(vec![600000, 400000]).unwrap()
    );
}

#[test]
fn source_bound_registration_requires_the_same_baseline_policy_without_writes() {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs")
        .join(format!(
            "forecast-source-binding-{}-{micros}",
            std::process::id()
        ));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let selector = WorldSelector::parse("sim:W-registration").unwrap();
    fs::write(
        dir.join("catalog.toml"),
        WorldCatalog::new(vec![
            WorldDescriptor::new(selector.clone(), Digest32::blake3(b"sim")).unwrap(),
        ])
        .unwrap()
        .to_toml(),
    )
    .unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!("forecast = \"{}\"\n", "27".repeat(32)),
    )
    .unwrap();
    let identity = StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint("test-tenant").unwrap(),
    );
    let keys = BTreeMap::from([(CellId::Forecast, CellMacKey::from_bytes([0x27; 32]))]);
    let store =
        FilesystemStore::create(&dir.join("store"), identity.clone(), keys.clone()).unwrap();
    let partition = store.partition_path().to_owned();
    drop(store);
    fs::create_dir(partition.join("forecast-templates")).unwrap();
    fs::create_dir(partition.join("forecast-resolvers")).unwrap();
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[500000,500000]}"#).unwrap();

    let mut baseline = fixture_baseline();
    let lane = Section10Lane::CpiSegd02;
    baseline.lane = lane.lane_id();
    baseline.segment.lane = lane.lane_id();
    baseline.measurand = MeasurandId::mint("cpi.index").unwrap();
    baseline.segment.estimand = "cpi.index".into();
    baseline.segment.region = "US".into();
    baseline.segment.horizon_days = 30;
    baseline.outcome_rule = lane.default_outcome_rule();
    baseline.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_micros(
        i64::try_from(micros).unwrap() + 86_400_000_000,
    ));
    let question = baseline.question.as_str().to_owned();
    call(&dir, &admit(&partition, &baseline), &question, &[], 0);

    let binding = SourceResolverBinding {
        source_id: "2.04".into(),
        lane: lane.slug().into(),
        data_vintage: "synthetic-month".into(),
        population_vintage: None,
        adapter: ADAPTER_ID.into(),
        terms_sha256: Sha256::digest(b"synthetic aggregate test terms"),
        question: question.clone(),
        slot: baseline.slot.as_str().into(),
        measurand: "cpi.index".into(),
        region: "US".into(),
        horizon_days: 30,
        outcome: SourceOutcomeDomain::Categorical {
            cutpoints_microunits: vec![300_000_000],
        },
    };
    let binding_digest = binding.digest().unwrap();
    fs::write(
        partition
            .join("forecast-resolvers")
            .join(format!("{binding_digest}.json")),
        binding.to_canonical_bytes().unwrap(),
    )
    .unwrap();
    let mut primary = baseline.clone();
    primary.purpose = ForecastPurpose::ProspectivePrimary;
    primary.author = Principal::new(PrincipalKind::Agent, "source-forecaster").unwrap();
    primary.segment.author = primary.author.clone();
    primary.required_baselines = vec!["seasonal-naive".into()];
    primary.config_digest = binding_digest;
    let candidate = admit(&partition, &primary);
    let anchor = || {
        let mut store =
            FilesystemStore::open_read_only(&dir.join("store"), identity.clone(), keys.clone())
                .unwrap();
        LedgerReader::new(WorldKind::Sim)
            .snapshot_closed_anchor(&mut store, &[CellId::Forecast], &mut NoopTraceSink)
            .unwrap()
    };
    let before = anchor();
    for extra in [&["--dry-run"][..], &[][..]] {
        let refusal = call(&dir, &candidate, &question, extra, 3);
        assert_eq!(refusal.refusal().unwrap().code.as_u16(), 222);
        assert_eq!(
            anchor(),
            before,
            "refused source registration changed the ledger"
        );
    }

    // A genuinely matching independently registered baseline makes the slot usable.
    baseline.author = Principal::new(PrincipalKind::Baseline, "source-seasonal").unwrap();
    baseline.segment.author = baseline.author.clone();
    baseline.config_digest = binding_digest;
    call(&dir, &admit(&partition, &baseline), &question, &[], 0);
    let accepted = call(&dir, &candidate, &question, &[], 0);
    assert_eq!(
        info(&accepted).get("registered").unwrap().as_bool(),
        Some(true)
    );
}
