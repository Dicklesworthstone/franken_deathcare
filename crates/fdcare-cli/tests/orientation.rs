//! BD-056: `triage` (and bare `fdcare`), `next`, `capabilities` and `doctor` through the built
//! binary. Unbound runs are frozen as envelope goldens; bound runs against a sealed store show the
//! four verbs are read-only (the ledger head is byte-identical before and after each call, logged
//! to `target/test-logs/orientation-m0-readonly.jsonl`) and that due forecasts rank in tier 5.
use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
};

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_cli::verbs::{PINNED_RESERVED_ACTS_TOML, VerbRegistry, extract_reserved_act_ids};
use fdcare_core::ids::{Digest32, MeasurandId, ModelFamilyId, TenantId, WorldKind};
use fdcare_core::registry::{canonical_digest, load_meta, parse_toml};
use fdcare_core::time::DcInstant;
use fdcare_ledger::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution,
    ForecastPurpose, ForecastRecord, ForecastRegistry, GuaranteeScope, LambdaRange, LossTransform,
    NullContract, NullDirection, Principal, PrincipalKind, Ratio, RegistrationRule, ScoringRule,
    SegmentKey, SlotId, TestRegime, UpdateBlock,
};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordTime};
use fdcare_ledger::tape::{QuestionId, Section10Lane};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const TRIAGE_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/triage.golden.json");
const NEXT_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/next.golden.json");
const TIERS: [&str; 5] = [
    "custody",
    "statutory_money_clocks",
    "records",
    "packets",
    "other",
];

fn sandbox(label: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "orientation-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Run the binary with exactly `env` (no inherited environment) and verify the envelope.
fn run(env: &[(&str, &Path)], epoch: &str, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    cmd.env_clear().env("SOURCE_DATE_EPOCH", epoch);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.args(args).output().unwrap();
    let stdout = std::str::from_utf8(&out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "args {args:?}: {stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let env = Envelope::decode_and_verify(
        stdout.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("args {args:?}: {e}\n{stdout}"));
    (out.stdout, env)
}

fn obj<'a>(value: Option<&'a JsonValue>, what: &str) -> &'a JsonObject {
    value
        .and_then(JsonValue::as_object)
        .unwrap_or_else(|| panic!("{what} is not an object"))
}

fn arr<'a>(value: Option<&'a JsonValue>, what: &str) -> &'a [JsonValue] {
    value
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("{what} is not an array"))
}

fn text<'a>(o: &'a JsonObject, key: &str) -> &'a str {
    o.get(key)
        .and_then(JsonValue::as_str)
        .unwrap_or_else(|| panic!("{key} is not a string"))
}

/// Write every produced envelope under `target/test-logs/orientation-goldens/` so a changed golden
/// can be reviewed, then compare each with its frozen bytes.
fn assert_goldens(produced: &[(&str, &[u8], &[u8])]) {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/orientation-goldens");
    fs::create_dir_all(&dir).unwrap();
    for (name, actual, _) in produced {
        fs::write(dir.join(name), actual).unwrap();
    }
    for (name, actual, expected) in produced {
        assert!(
            actual == expected,
            "{name} differs from the frozen golden; produced bytes are in {}",
            dir.join(name).display()
        );
    }
}

/// Export candidates from the same real CLI and verification path as the frozen-byte test.
/// This opt-in helper never rewrites the checked-in golden files.
#[test]
#[ignore = "opt-in native export of real orientation envelope candidates"]
fn export_orientation_envelope_candidates() {
    assert_eq!(
        std::env::var("FDCARE_ORIENTATION_EXPORT_GOLDENS").as_deref(),
        Ok("1"),
        "set FDCARE_ORIENTATION_EXPORT_GOLDENS=1 for explicit candidate export"
    );
    let dir = sandbox("golden-export");
    let log = dir.join("trace.jsonl");
    let env = [("FDCARE_TRACE_LOG", log.as_path())];
    let epoch = "1795996800";
    let (triage_bytes, _) = run(&env, epoch, &["triage", "--json"], 4);
    let (next_bytes, _) = run(&env, epoch, &["next", "--json"], 4);
    let candidates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs/orientation-goldens");
    fs::create_dir_all(&candidates).unwrap();
    for (name, bytes) in [
        ("triage.golden.json", triage_bytes.as_slice()),
        ("next.golden.json", next_bytes.as_slice()),
    ] {
        fs::write(candidates.join(name), bytes).unwrap();
        println!("ORIENTATION_GOLDEN_BEGIN {name}");
        println!("{}", std::str::from_utf8(bytes).unwrap().trim_end());
        println!("ORIENTATION_GOLDEN_END {name}");
    }
}

#[test]
fn unbound_orientation_reports_truthfully_and_matches_the_goldens() {
    let dir = sandbox("unbound");
    let log = dir.join("trace.jsonl");
    let env = [("FDCARE_TRACE_LOG", log.as_path())];
    let epoch = "1795996800";

    // triage: five tiers in order, every source empty with a reason, health never "healthy" for
    // an absent sealer or independently unverified law pack; degraded exit 4.
    let (bytes, triage) = run(&env, epoch, &["triage", "--json"], 4);
    let (next_bytes, next) = run(&env, epoch, &["next", "--json"], 4);
    assert_goldens(&[
        ("triage.golden.json", &bytes, TRIAGE_GOLDEN),
        ("next.golden.json", &next_bytes, NEXT_GOLDEN),
    ]);
    let (bare, _) = run(&env, epoch, &["--json"], 4);
    assert_eq!(bare, bytes, "bare `fdcare` runs triage");
    let context = obj(triage.data().get("context"), "context");
    assert_eq!(text(context, "world"), "unbound");
    assert_eq!(context.get("data_hash"), Some(&JsonValue::Null));
    assert_eq!(text(context, "milestone"), "M0");
    let health = obj(triage.data().get("health"), "health");
    let mut keys = health.keys();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "authd",
            "fa_bridge",
            "law_pack",
            "mirrors",
            "sealer",
            "separation"
        ]
    );
    for (component, state) in [
        ("sealer", "absent"),
        ("law_pack", "unverified_editions"),
        ("authd", "not_admitted"),
        ("fa_bridge", "not_admitted"),
        ("mirrors", "unobservable"),
    ] {
        let c = obj(health.get(component), component);
        assert_eq!(text(c, "state"), state, "{component}");
        assert_ne!(text(c, "status"), "healthy", "{component}");
    }
    let tiers = arr(triage.data().get("next_actions"), "tiers");
    assert_eq!(
        tiers
            .iter()
            .map(|t| text(t.as_object().unwrap(), "name"))
            .collect::<Vec<_>>(),
        TIERS
    );
    for tier in tiers {
        let tier = tier.as_object().unwrap();
        assert_eq!(text(tier, "items_count"), "0");
        for source in arr(tier.get("sources"), "sources") {
            let source = source.as_object().unwrap();
            assert_eq!(text(source, "state"), "unavailable");
            assert!(!text(source, "reason").is_empty());
        }
    }
    let actions: Vec<_> = triage
        .next_actions()
        .iter()
        .map(|a| a.command.verb.as_str())
        .collect();
    assert!(
        actions.starts_with(&["world list", "world open"]),
        "{actions:?}"
    );
    assert!(
        triage
            .warnings()
            .iter()
            .any(|w| w.code == "TRIAGE_SOURCE_UNAVAILABLE")
    );

    // next: read-only typed templates; the first move binds a world; nothing reserved.
    let data = obj(next.data().get("next"), "next");
    let moves = arr(data.get("moves"), "moves");
    assert_eq!(text(moves[0].as_object().unwrap(), "verb"), "world list");
    assert_eq!(text(data, "reserved_acts_proposed"), "0");
    let reserved = extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML).unwrap();
    let verbs = VerbRegistry::embedded_m0();
    for action in next.next_actions() {
        assert_eq!(action.command.program, "fdcare");
        let row = verbs.by_name(&action.command.verb).unwrap();
        assert!(verbs.active_by_id(&row.id).is_some());
        assert!(
            matches!(row.kind.as_str(), "read" | "explain"),
            "{}",
            row.name
        );
        assert!(!action.command.argv.iter().any(|a| reserved.contains(a)));
    }
    let (_, two) = run(&env, epoch, &["next", "--count", "2", "--json"], 4);
    assert_eq!(
        arr(obj(two.data().get("next"), "next").get("moves"), "moves").len(),
        2
    );

    // doctor: all twelve components, degraded exit 4, fallbacks listed, a recommended action.
    let (_, doctor) = run(&env, epoch, &["doctor", "--json"], 4);
    let d = obj(doctor.data().get("doctor"), "doctor");
    let components = arr(d.get("components"), "components");
    assert_eq!(
        components
            .iter()
            .map(|c| text(c.as_object().unwrap(), "component"))
            .collect::<Vec<_>>(),
        [
            "sealer",
            "separation",
            "authd",
            "fa_bridge",
            "mcp_sidecar",
            "mirrors",
            "pins",
            "registries",
            "law_pack",
            "edrs",
            "clock_anchor",
            "substrate"
        ]
    );
    for c in components {
        let c = c.as_object().unwrap();
        assert!(matches!(
            text(c, "status"),
            "healthy" | "degraded" | "unhealthy"
        ));
    }
    assert_eq!(text(d, "overall"), "unhealthy");
    assert!(!arr(d.get("fallbacks_active"), "fallbacks").is_empty());
    assert!(
        d.get("recommended_action")
            .is_some_and(|v| v != &JsonValue::Null)
    );
    // One component of the report (`law_pack` is BD-047's own diagnostic, tested in doctor_law.rs).
    let (_, one) = run(
        &env,
        epoch,
        &["doctor", "--component", "mirrors", "--json"],
        4,
    );
    let mirrors = obj(
        obj(one.data().get("doctor"), "doctor").get("component"),
        "component",
    );
    assert_eq!(text(mirrors, "component"), "mirrors");
    assert_eq!(text(mirrors, "status"), "degraded");
    assert_eq!(text(mirrors, "state"), "unobservable");
    let (_, bogus) = run(
        &env,
        epoch,
        &["doctor", "--component", "sealr", "--json"],
        2,
    );
    let refusal = bogus.refusal().unwrap();
    assert_eq!(refusal.code.as_u16(), 346);
    assert_eq!(
        refusal.fix_cmd.as_ref().unwrap().argv,
        ["--component", "sealer"]
    );

    // capabilities: only admitted rows, no mandate, all twelve claim flags false.
    let (_, caps) = run(&env, epoch, &["capabilities", "--json"], 0);
    let c = obj(caps.data().get("capabilities"), "capabilities");
    assert_eq!(c.get("mandate"), Some(&JsonValue::Null));
    assert_eq!(text(c, "allowlist_row"), "allow-M0");
    let flags = obj(c.get("flags"), "flags");
    assert_eq!(flags.len(), 12);
    assert!(
        flags
            .entries()
            .iter()
            .all(|(_, v)| v == &JsonValue::Bool(false))
    );
    let listed: Vec<_> = arr(c.get("verbs"), "verbs")
        .iter()
        .map(|v| text(v.as_object().unwrap(), "name"))
        .collect();
    for name in ["triage", "next", "capabilities", "doctor"] {
        assert!(listed.contains(&name), "{name} is admitted");
    }
    for name in &listed {
        let row = verbs.by_name(name).unwrap();
        assert_eq!(row.milestone.as_str(), "M0", "{name}");
    }
    assert!(!listed.contains(&"gym status"));

    // Usage, binding and allowlist refusals.
    let (_, focus) = run(&env, epoch, &["triage", "--focus", "custdy", "--json"], 2);
    assert_eq!(focus.refusal().unwrap().code.as_u16(), 346);
    assert_eq!(
        focus.refusal().unwrap().fix_cmd.as_ref().unwrap().argv,
        ["--focus", "custody"]
    );
    let (_, count) = run(&env, epoch, &["next", "--count", "51", "--json"], 2);
    assert_eq!(count.refusal().unwrap().code.as_u16(), 346);
    let (_, unbound) = run(&env, epoch, &["tape", "status", "--json"], 2);
    let refusal = unbound.refusal().unwrap();
    assert_eq!(refusal.code.as_u16(), 345);
    assert_eq!(refusal.fix_cmd.as_ref().unwrap().verb, "world list");
    let (_, above) = run(&env, epoch, &["gym", "status", "--json"], 8);
    assert_eq!(above.refusal().unwrap().code.as_u16(), 524);

    // Structured trace lines for every call, with the ranking decision.
    let trace = fs::read_to_string(&log).unwrap();
    assert!(
        trace
            .lines()
            .any(|l| l.contains("\"event\":\"triage_rank\""))
    );
    assert!(
        trace
            .lines()
            .any(|l| l.contains("\"event\":\"next_screen\""))
    );
    assert!(
        trace
            .lines()
            .any(|l| l.contains("\"event\":\"doctor_probe\""))
    );
}

fn forecast(slot: &str, cutoff: i64) -> ForecastRecord {
    let lane = Section10Lane::WonderProvisionalResidence;
    let author = Principal::new(PrincipalKind::Baseline, "orientation-baseline").unwrap();
    let instant = |s: i64| DcInstant::from_secs(s).unwrap();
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
        cutoff_rule: CutoffRule::StrictValidStart(instant(cutoff)),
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

#[test]
fn orientation_verbs_are_read_only_and_rank_due_forecasts() {
    let dir = sandbox("bound");
    let selector = WorldSelector::parse("sim:W-orient").unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"orientation-bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!("forecast = \"{}\"\n", "42".repeat(32)),
    )
    .unwrap();
    let mut store = FilesystemStore::create(
        &dir.join("ledger"),
        StoreIdentity::new(
            selector.world().clone(),
            TenantId::mint("orient-ops").unwrap(),
        ),
        BTreeMap::from([(CellId::Forecast, CellMacKey::from_bytes([0x42; 32]))]),
    )
    .unwrap();
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let time = RecordTime::new(
        DcInstant::from_secs(100).unwrap().as_micros(),
        "sim-clock",
        0,
    )
    .unwrap();
    // Two due (cutoff 200 and 250, now 301) and one not yet due (cutoff 900).
    let mut ids = BTreeMap::new();
    for (slot, cutoff) in [
        ("slot-late", 250),
        ("slot-early", 200),
        ("slot-future", 900),
    ] {
        let committed = registry
            .register(
                &mut store,
                &mut writer,
                forecast(slot, cutoff),
                None,
                time.clone(),
                &mut NoopTraceSink,
            )
            .unwrap();
        ids.insert(slot, committed.forecast_id.as_str().to_owned());
    }
    writer.close(&mut store).unwrap();
    drop(store);

    let catalog_path = dir.join("catalog.toml");
    let root = dir.join("ledger");
    let keys = dir.join("keys.toml");
    let log = dir.join("trace.jsonl");
    let tenant = Path::new("orient-ops");
    let world = Path::new("sim:W-orient");
    let env = [
        ("FDCARE_WORLD_CATALOG", catalog_path.as_path()),
        ("FDCARE_WORLD", world),
        ("FDCARE_STORE_ROOT", root.as_path()),
        ("FDCARE_STORE_KEYS", keys.as_path()),
        ("FDCARE_TENANT", tenant),
        ("FDCARE_TRACE_LOG", log.as_path()),
    ];
    let epoch = "301";
    let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs/orientation-m0-readonly.jsonl");
    fs::create_dir_all(evidence.parent().unwrap()).unwrap();
    let mut evidence_log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&evidence)
        .unwrap();

    let mut runs = Vec::new();
    for (args, exit) in [
        (vec!["triage", "--json"], 4),
        (vec!["--json"], 4),
        (vec!["triage", "--focus", "gym", "--json"], 4),
        (
            vec!["triage", "--focus", "custody", "--actionable", "--json"],
            4,
        ),
        (vec!["next", "--json"], 4),
        (vec!["doctor", "--json"], 4),
        (vec!["doctor", "--component", "mirrors", "--json"], 4),
        (vec!["capabilities", "--json"], 0),
    ] {
        let (before, _) = run(&env, epoch, &["ledger", "head", "--json"], 0);
        let (_, envelope) = run(&env, epoch, &args, exit);
        let (after, _) = run(&env, epoch, &["ledger", "head", "--json"], 0);
        let digest = |b: &[u8]| Digest32::blake3(b).to_hex();
        writeln!(
            evidence_log,
            "{{\"event\":\"orientation_readonly\",\"world_id\":\"sim:W-orient\",\"args\":\"{}\",\"exit\":{exit},\"ledger_head_before\":\"{}\",\"ledger_head_after\":\"{}\",\"identical\":{}}}",
            args.join(" "),
            digest(&before),
            digest(&after),
            before == after
        )
        .unwrap();
        assert_eq!(
            before,
            after,
            "{args:?} changed the ledger head (log: {})",
            evidence.display()
        );
        runs.push((args, envelope));
    }

    // Tier 5 carries the two due forecasts, the earlier cutoff first (more overdue).
    let triage = &runs[0].1;
    let context = obj(triage.data().get("context"), "context");
    assert_eq!(text(context, "world"), "sim:W-orient");
    assert_eq!(
        text(context, "data_hash"),
        Digest32::blake3(b"orientation-bundle").to_hex()
    );
    let tiers = arr(triage.data().get("next_actions"), "tiers");
    let other = tiers[4].as_object().unwrap();
    let items = arr(other.get("items"), "items");
    assert_eq!(
        items
            .iter()
            .map(|i| text(i.as_object().unwrap(), "id"))
            .collect::<Vec<_>>(),
        [ids["slot-early"].as_str(), ids["slot-late"].as_str()]
    );
    let first = items[0].as_object().unwrap();
    assert_eq!(text(first, "time_left_s"), "-101");
    assert_eq!(
        text(first, "command"),
        format!("fdcare forecast score {}", ids["slot-early"])
    );
    let due = arr(other.get("sources"), "sources")
        .iter()
        .map(|s| s.as_object().unwrap())
        .find(|s| text(s, "id") == "due_forecasts")
        .unwrap();
    assert_eq!(text(due, "state"), "live");
    assert!(
        tiers[..4]
            .iter()
            .all(|t| text(t.as_object().unwrap(), "items_count") == "0")
    );
    assert_eq!(triage.next_actions()[0].command.verb, "forecast score");

    // --focus gym keeps all five tiers and only the gym source; --focus custody drops it.
    let gym = arr(runs[2].1.data().get("next_actions"), "tiers");
    assert_eq!(gym.len(), 5);
    assert_eq!(text(gym[4].as_object().unwrap(), "items_count"), "2");
    let custody = arr(runs[3].1.data().get("next_actions"), "tiers");
    assert_eq!(text(custody[4].as_object().unwrap(), "items_count"), "0");
    let omitted = arr(runs[3].1.data().get("omitted_sources"), "omitted");
    assert!(
        omitted
            .iter()
            .any(|o| text(o.as_object().unwrap(), "id") == "due_forecasts")
    );
    assert!(
        omitted
            .iter()
            .any(|o| text(o.as_object().unwrap(), "id") == "packets_ready")
    );

    // next proposes the due forecast reads first.
    let next = obj(runs[4].1.data().get("next"), "next");
    let moves = arr(next.get("moves"), "moves");
    assert_eq!(
        text(moves[0].as_object().unwrap(), "command"),
        format!("fdcare forecast score {}", ids["slot-early"])
    );
    assert_eq!(text(next, "reserved_acts_proposed"), "0");

    let evidence = fs::read_to_string(&evidence).unwrap();
    assert!(
        evidence
            .lines()
            .filter(|l| l.contains("\"world_id\":\"sim:W-orient\""))
            .count()
            >= 8
    );
}

/// The reviewed registries with `from` replaced by `to` in `file`, sealed again with its own digest.
fn registries_with(root: &Path, file: &str, from: &str, to: &str) -> PathBuf {
    let dir = root.join("registries");
    fs::create_dir_all(&dir).unwrap();
    let reviewed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../registries");
    for entry in fs::read_dir(reviewed).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|kind| kind == "toml") {
            fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
        }
    }
    let path = dir.join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches(from).count(), 1, "{from}");
    let text = text.replace(from, to);
    let doc = parse_toml(&text).unwrap();
    let held = load_meta(&doc).unwrap().digest_raw.unwrap();
    let sealed = canonical_digest(&doc).to_hex();
    assert_ne!(held, sealed);
    fs::write(&path, text.replacen(&held, &sealed, 1)).unwrap();
    dir
}

/// The reviewed registries with one alias more on `case show`.
fn registries_with_alias(root: &Path, alias: &str) -> PathBuf {
    registries_with(
        root,
        "verbs.toml",
        "name = \"case show\"\naliases = []\n",
        &format!("name = \"case show\"\naliases = [\"{alias}\"]\n"),
    )
}

/// A registry that the loader refuses is not in use, and `doctor` has to say so. The one beside it
/// differs by an alias that names nothing reserved.
#[test]
fn a_refused_registry_directory_is_not_reported_as_in_use() {
    let epoch = "1700000000";
    let doctor = ["doctor", "--component", "registries", "--json"];
    let component = |envelope: &Envelope| {
        obj(
            obj(envelope.data().get("doctor"), "doctor").get("component"),
            "component",
        )
        .clone()
    };

    let root = sandbox("registry-alias");
    let dir = registries_with_alias(&root, "case look");
    let env = [("FDCARE_REGISTRIES_DIR", dir.as_path())];
    let (_, looked) = run(&env, epoch, &["case", "look", "C-1-1", "--json"], 2);
    assert_eq!(looked.refusal().unwrap().code.as_u16(), 345);
    let (_, healthy) = run(&env, epoch, &doctor, 0);
    assert_eq!(text(&component(&healthy), "state"), "verified");

    let root = sandbox("registry-reserved-alias");
    let dir = registries_with_alias(&root, "disposition released");
    let env = [("FDCARE_REGISTRIES_DIR", dir.as_path())];
    let (_, unknown) = run(
        &env,
        epoch,
        &["disposition", "released", "C-1-1", "--json"],
        2,
    );
    assert_eq!(unknown.refusal().unwrap().code.as_u16(), 346);
    let (_, unhealthy) = run(&env, epoch, &doctor, 4);
    let report = component(&unhealthy);
    assert_eq!(text(&report, "status"), "unhealthy");
    assert_eq!(text(&report, "state"), "refused");
    let detail = text(&report, "detail");
    assert!(
        detail.contains("verbs.toml (FDCARE-REF-340")
            && detail.contains("disposition released")
            && detail.contains("DispositionReleased"),
        "{detail}"
    );

    // An intact refusals.toml that its loader refuses: the first row cites an undeclared family.
    let root = sandbox("registry-unknown-family");
    let dir = registries_with(
        &root,
        "refusals.toml",
        "code = 100\nname = \"UnregisteredUnit\"\nfamily = \"UNITS\"\n",
        "code = 100\nname = \"UnregisteredUnit\"\nfamily = \"NO-SUCH-FAMILY\"\n",
    );
    let env = [("FDCARE_REGISTRIES_DIR", dir.as_path())];
    let (_, unhealthy) = run(&env, epoch, &doctor, 4);
    let report = component(&unhealthy);
    assert_eq!(text(&report, "state"), "refused");
    let detail = text(&report, "detail");
    assert!(
        detail
            .contains("refusals.toml (code 100 cites undeclared refusal family 'NO-SUCH-FAMILY')")
            && !detail.contains("verbs.toml"),
        "{detail}"
    );
}
