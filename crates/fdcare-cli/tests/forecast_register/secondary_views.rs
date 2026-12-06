//! The existing registration command appends admitted secondary views across processes.
use super::*;

fn query(dir: &Path, verb: &str, expected_exit: i32) -> Envelope {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .args(["forecast", verb, "--json"])
        .env("FDCARE_WORLD", "sim:W-registration")
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("store"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", "test-tenant")
        .env("FDCARE_TRACE_LOG", dir.join("forecast-views.jsonl"))
        .output().unwrap();
    let raw = std::str::from_utf8(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(expected_exit), "{raw}");
    Envelope::decode_and_verify(raw.trim_end(), &VerifyOptions {
        require_certificate: true,
        ..VerifyOptions::default()
    }).unwrap()
}

#[test]
fn operator_admitted_views_append_after_cutoff_without_replacing_or_rescoring_the_primary() {
    let micros = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs")
        .join(format!("forecast-views-{}-{micros}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let selector = WorldSelector::parse("sim:W-registration").unwrap();
    fs::write(dir.join("catalog.toml"), WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"sim-views")).unwrap(),
    ]).unwrap().to_toml()).unwrap();
    fs::write(dir.join("keys.toml"), format!("forecast = \"{}\"\n", "27".repeat(32))).unwrap();
    let identity = StoreIdentity::new(
        selector.world().clone(), TenantId::mint("test-tenant").unwrap(),
    );
    let keys = BTreeMap::from([(CellId::Forecast, CellMacKey::from_bytes([0x27; 32]))]);
    let mut store = FilesystemStore::create(
        &dir.join("store"), identity.clone(), keys.clone(),
    ).unwrap();
    let partition = store.partition_path().to_owned();
    fs::create_dir(partition.join("forecast-templates")).unwrap();
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let mut writer = LedgerWriter::open(
        &mut store, WorldKind::Sim, CellId::Forecast, 1, &mut NoopTraceSink,
    ).unwrap();
    let mut baseline = fixture_baseline();
    baseline.registered_at = DcInstant::from_secs(1_000).unwrap();
    baseline.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_secs(2_000).unwrap());
    registry.register(
        &mut store, &mut writer, baseline.clone(), None,
        RecordTime::new(1_000_000_000, "sim", 0).unwrap(), &mut NoopTraceSink,
    ).unwrap();
    let mut primary = baseline;
    primary.author = Principal::new(PrincipalKind::Agent, "agent-views").unwrap();
    primary.segment.author = primary.author.clone();
    primary.purpose = ForecastPurpose::ProspectivePrimary;
    primary.required_baselines = vec!["seasonal-naive".into()];
    primary.registered_at = DcInstant::from_secs(1_001).unwrap();
    primary.distribution = ForecastDistribution::categorical_ppm(vec![600_000, 400_000]).unwrap();
    let original = registry.register(
        &mut store, &mut writer, primary.clone(), None,
        RecordTime::new(1_001_000_000, "sim", 0).unwrap(), &mut NoopTraceSink,
    ).unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    let primary_template = admit(&partition, &primary);
    let question = primary.question.as_str();
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[600000,400000]}"#).unwrap();
    let original_receipt = call(&dir, &primary_template, question, &[], 0);

    let mut view = primary.clone();
    view.purpose = ForecastPurpose::ProspectiveSecondaryView;
    let secondary_template = admit(&partition, &view);
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[700000,300000]}"#).unwrap();
    let dry = call(&dir, &secondary_template, question, &["--dry-run"], 0);
    assert_eq!(info(&dry).get("registered").unwrap().as_bool(), Some(false));
    let mut ro = FilesystemStore::open_read_only(
        &dir.join("store"), identity.clone(), keys.clone(),
    ).unwrap();
    let reopened = ForecastRegistry::open(&mut ro, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(reopened.ledger_records().len(), 2, "preview must not append");
    drop(ro);
    let first = call(&dir, &secondary_template, question, &[], 0);
    assert_eq!(info(&first).get("frozen_forecast_id").unwrap().as_str(),
        Some(original.forecast_id.as_str()));
    assert_eq!(info(&first).get("eligible_at_registration").unwrap().as_bool(), Some(false));
    assert_eq!(info(&first).get("purpose").unwrap().as_str(), Some("prospective_secondary_view"));
    assert!(info(&first).get("registered_at_us").unwrap().as_str().unwrap()
        .parse::<i64>().unwrap() > primary.cutoff_rule.lower_bound().as_micros());
    assert_eq!(call(&dir, &secondary_template, question, &[], 0).to_canonical_json(),
        first.to_canonical_json());
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[800000,200000]}"#).unwrap();
    let second = call(&dir, &secondary_template, question, &[], 0);
    assert_ne!(info(&first).get("forecast_id"), info(&second).get("forecast_id"));
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[700000,300000]}"#).unwrap();
    assert_eq!(call(&dir, &secondary_template, question, &[], 0).to_canonical_json(),
        first.to_canonical_json(), "an older view retains its receipt after a later view");
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[600000,400000]}"#).unwrap();
    assert_eq!(call(&dir, &primary_template, question, &[], 0).to_canonical_json(),
        original_receipt.to_canonical_json());

    let due = query(&dir, "due", 0);
    let due_rows = due.data().get("registrations").unwrap().as_array().unwrap();
    assert_eq!(due_rows.len(), 2, "secondary views never become unresolved due work");
    assert!(due_rows.iter().all(|row| row.as_object().unwrap()
        .get("purpose").unwrap().as_str() != Some("prospective_secondary_view")));
    let lanes = query(&dir, "lanes", 4);
    let lane_rows = lanes.data().get("lanes").unwrap().as_array().unwrap();
    assert_eq!(lane_rows.len(), 1);
    let lane = lane_rows[0].as_object().unwrap();
    assert_eq!(lane.get("registration_count").unwrap().as_str(), Some("4"));
    assert_eq!(lane.get("due_count").unwrap().as_str(), Some("2"));

    let mut ro = FilesystemStore::open_read_only(
        &dir.join("store"), identity.clone(), keys.clone(),
    ).unwrap();
    let reopened = ForecastRegistry::open(&mut ro, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    let head = reopened.head();
    assert_eq!(reopened.ledger_records().len(), 4);
    assert_eq!(reopened.get_by_slot(&primary.question, &primary.slot, &primary.author),
        Some(&original));
    assert_eq!(reopened.registrations_for_slot(
        &primary.question, &primary.slot, &primary.author,
    ).count(), 3);
    drop(ro);

    // Neither a primary amendment nor a secondary policy may redefine the frozen slot.
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[900000,100000]}"#).unwrap();
    assert_eq!(call(&dir, &primary_template, question, &[], 6)
        .refusal().unwrap().code.as_u16(), 230);
    let mut invalid_views = Vec::new();
    let mut invalid = view.clone();
    invalid.config_digest = Digest32::blake3(b"substituted-source-policy");
    invalid_views.push(invalid);
    let mut invalid = view.clone();
    invalid.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_secs(3_000).unwrap());
    invalid_views.push(invalid);
    let mut invalid = view.clone();
    invalid.author = Principal::new(PrincipalKind::Agent, "another-agent").unwrap();
    invalid.segment.author = invalid.author.clone();
    invalid_views.push(invalid);
    let mut invalid = view;
    invalid.slot = SlotId::parse("another-slot").unwrap();
    invalid_views.push(invalid);
    for invalid in invalid_views {
        let template = admit(&partition, &invalid);
        for flags in [&[][..], &["--dry-run"][..]] {
            assert_eq!(call(&dir, &template, question, flags, 6)
                .refusal().unwrap().code.as_u16(), 230);
        }
    }
    fs::write(dir.join("dist.json"), r#"{"probs_ppm":[500000,300000,200000]}"#).unwrap();
    assert_eq!(call(&dir, &secondary_template, question, &[], 6)
        .refusal().unwrap().code.as_u16(), 230);
    let mut ro = FilesystemStore::open_read_only(&dir.join("store"), identity, keys).unwrap();
    let unchanged = ForecastRegistry::open(&mut ro, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(unchanged.head(), head, "negative cases must not append");
    assert_eq!(unchanged.get_by_slot(&primary.question, &primary.slot, &primary.author),
        Some(&original));
}
