//! BD-307: `case show`, `ops snapshot` and `ops capacity show` through the built binary.
//!
//! The partition is a provisioned Sim world whose case and custody register cells hold the §15.2
//! `S0` schedule (`build_s0_s1_s2_schedules`, the clean schedule `GATE-CUSTODY-00` checks),
//! committed event by event through the real `RegisterLedgerEngine`, up to the move that fills the
//! four-bay cooler at site 10. Every number a read shows is checked against a projection this test
//! folds from the same events. Envelopes are frozen as goldens, and the ledger head and every
//! partition byte are identical before and after the reads.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_cli::envelope::{Envelope, HoldKind, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_ledger::ledger::{CellId, CellMacKey, NoopTraceSink, OperationId, RecordTime};
use fdcare_ledger::registers::{FiveRegisterReplayKernel, RegisterLedgerEngine};
use fdcare_ledger::replay::replay_at_anchor;
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::registers::{
    CaseEvent, CustodyEvent, NoopRegisterTraceSink, RegisterCellKind, RegisterPayload,
    WorldRegisterProjection, build_s0_s1_s2_schedules,
};

const CASE_SHOW_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/case_show.golden.json");
const OPS_SNAPSHOT_GOLDEN: &[u8] = include_bytes!("goldens/envelopes/ops_snapshot.golden.json");
const OPS_CAPACITY_SHOW_GOLDEN: &[u8] =
    include_bytes!("goldens/envelopes/ops_capacity_show.golden.json");
const WORLD: &str = "sim:W-custody";
#[path = "custody_reads/board.rs"]
mod board;
#[path = "custody_reads/triage.rs"]
mod triage;
const TENANT: &str = "operator-custody";
const EPOCH: &str = "8640000";
const KEYS: [(CellId, &str, u8); 6] = [
    (CellId::OperationJournal, "opj", 0x61),
    (CellId::Custody, "custody", 0x62),
    (CellId::Case, "case", 0x63),
    (CellId::Space, "space", 0x64),
    (CellId::Contract, "contract", 0x65),
    (CellId::Trust, "trust", 0x66),
];

struct World {
    dir: PathBuf,
    /// The same events folded in memory, independently of the ledger replay the CLI runs.
    expected: WorldRegisterProjection,
}

fn sandbox() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "custody-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// The `S0` events through its first `MoveStorage`: site 10's cooler is then full (4 of 4).
fn s0_prefix() -> Vec<RegisterPayload> {
    let [s0, _, _] = build_s0_s1_s2_schedules();
    let mut out = Vec::new();
    for event in s0.all_events() {
        let last = matches!(event, RegisterPayload::Custody(CustodyEvent::MoveStorage { .. }));
        out.push(event);
        if last {
            return out;
        }
    }
    panic!("S0 has no MoveStorage event");
}

fn event_micros(event: &RegisterPayload) -> i64 {
    match event {
        RegisterPayload::Case(CaseEvent::OpenEpisode { opened_at, .. }) => opened_at.as_micros(),
        RegisterPayload::Custody(
            CustodyEvent::RegisterCoolerCapacity { at, .. }
            | CustodyEvent::IntakeUnit { at, .. }
            | CustodyEvent::RecordObservation { at, .. }
            | CustodyEvent::RecordStage2Identity { at, .. }
            | CustodyEvent::MoveStorage { at, .. }
            | CustodyEvent::RecordGiveLeg { at, .. }
            | CustodyEvent::RecordReceiveLeg { at, .. }
            | CustodyEvent::MarkTransferExpired { at, .. }
            | CustodyEvent::OpenDiscrepancy { at, .. }
            | CustodyEvent::CloseDiscrepancy { at, .. }
            | CustodyEvent::OpenObjection { at, .. },
        ) => at.as_micros(),
        other => panic!("unexpected S0 prefix event {other:?}"),
    }
}

/// Provision `sim:W-custody` with the `S0` prefix committed through the register ledger engine.
fn provision() -> World {
    provision_events(&s0_prefix())
}

fn cell_keys() -> BTreeMap<CellId, CellMacKey> {
    KEYS.iter()
        .map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32])))
        .collect()
}

fn provision_events(events: &[RegisterPayload]) -> World {
    let dir = sandbox();
    let selector = WorldSelector::parse(WORLD).unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    let key_file: String = KEYS
        .iter()
        .map(|&(_, name, byte)| format!("{name} = \"{}\"\n", format!("{byte:02x}").repeat(32)))
        .collect();
    fs::write(dir.join("keys.toml"), key_file).unwrap();
    let tenant = TenantId::mint(TENANT).unwrap();
    let mut store = FilesystemStore::create(
        &dir.join("ledger"),
        StoreIdentity::new(selector.world().clone(), tenant.clone()),
        cell_keys(),
    )
    .unwrap();
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    let mut expected = WorldRegisterProjection::new();
    for (step, event) in events.iter().enumerate() {
        engine
            .commit_event(
                &mut store,
                OperationId::from_seed_and_step(307, step as u64),
                event,
                RecordTime::new(event_micros(event), "s0_fixture_clock", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap();
        expected
            .apply_payload(event, &mut NoopRegisterTraceSink)
            .unwrap();
    }
    drop(store);
    World { dir, expected }
}

/// Run the binary with an explicit environment and verify the sealed envelope it prints.
fn call(world: &World, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    call_at(world, EPOCH, args, exit)
}

fn read_command(world: &World, epoch: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    command
        .env_clear()
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", world.dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", world.dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", world.dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", world.dir.join("custody-reads.jsonl"))
        .env("SOURCE_DATE_EPOCH", epoch);
    command
}

fn call_at(world: &World, epoch: &str, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    let out = read_command(world, epoch)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    let stdout = std::str::from_utf8(&out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{args:?}: {stdout}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let envelope = Envelope::decode_and_verify(
        stdout.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("{args:?}: {e}\n{stdout}"));
    (out.stdout, envelope)
}

fn text<'a>(o: &'a JsonObject, key: &str) -> &'a str {
    o.get(key)
        .and_then(JsonValue::as_str)
        .unwrap_or_else(|| panic!("{key} is not a string"))
}

fn obj<'a>(o: &'a JsonObject, key: &str) -> &'a JsonObject {
    o.get(key)
        .and_then(JsonValue::as_object)
        .unwrap_or_else(|| panic!("{key} is not an object"))
}

fn arr<'a>(o: &'a JsonObject, key: &str) -> &'a [JsonValue] {
    o.get(key)
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("{key} is not an array"))
}

fn item(value: &JsonValue) -> &JsonObject {
    value.as_object().expect("object")
}

/// The refusal's code, its concrete fix and the `nearest` match it names.
fn refusal(envelope: &Envelope, code: u16) -> (String, Vec<String>, Option<String>) {
    let refusal = envelope.refusal().expect("refusal");
    assert_eq!(refusal.code.as_u16(), code);
    let fix = refusal.fix_cmd.clone().expect("concrete fix command");
    let nearest = envelope
        .data()
        .get("nearest")
        .and_then(JsonValue::as_str)
        .map(str::to_owned);
    (fix.verb, fix.argv, nearest)
}

/// Every partition file and its bytes, so a read that wrote anything is caught.
fn partition_bytes(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// Write every produced envelope under `target/test-logs/custody-reads-goldens/` so a changed
/// golden can be reviewed, then compare each with its frozen bytes.
fn assert_goldens(produced: &[(&str, &[u8], &[u8])]) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs/custody-reads-goldens");
    fs::create_dir_all(&dir).unwrap();
    for (name, actual, _) in produced {
        fs::write(dir.join(name), actual).unwrap();
    }
    for (name, actual, expected) in produced {
        assert!(
            actual == expected,
            "{name} differs from the frozen golden; produced bytes are in {}:\n{}",
            dir.join(name).display(),
            String::from_utf8_lossy(actual)
        );
    }
}

#[test]
fn holding_breach_survives_refrigeration_without_a_spurious_running_deadline() {
    use fdcare_core::ids::DiscrepancyId;
    use fdcare_core::time::DcInstant;
    use fdcare_world::custody::MICROS_PER_HOUR;
    use fdcare_world::registers::DiscrepancyKind;

    for late in [false, true] {
        let mut events = s0_prefix();
        let Some(RegisterPayload::Custody(CustodyEvent::MoveStorage {
            unit,
            to_location,
            at,
            ..
        })) = events.pop()
        else {
            panic!("S0 requires a cooler move");
        };
        let due = at.as_micros() + 6 * MICROS_PER_HOUR;
        let discrepancy_id = DiscrepancyId::mint(14);
        events.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            unit,
            discrepancy_id,
            kind: DiscrepancyKind::RestoreGap,
            at,
        }));
        events.push(RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
            unit,
            discrepancy_id,
            restored_holder: None,
            restored_location: Some(to_location),
            act_ref: Digest32::blake3(b"synthetic-recovery"),
            at: DcInstant::from_micros(due + i64::from(late)),
        }));
        let world = provision_events(&events);
        let before = partition_bytes(&world.dir.join("ledger"));
        let (_, case) = call_at(&world, "1700300000", &["case", "show", "C-1-3"], 0);
        let (_, ops) = call_at(&world, "1700300000", &["ops", "snapshot"], 0);
        let unit = item(&arr(obj(case.data(), "custody"), "units")[0]);
        assert_eq!(text(unit, "environment"), "Refrigerated");
        assert_eq!(unit.get("holding_clock"), Some(&JsonValue::Null));
        let clocks = obj(obj(ops.data(), "snapshot"), "clocks");
        assert_eq!(text(clocks, "running"), "0");
        for envelope in [&case, &ops] {
            assert!(envelope.deadlines().is_empty());
            assert_eq!(
                envelope
                    .holds()
                    .iter()
                    .filter(|h| h.predicate == "clock_breach" && h.id == "HOLDING-U-103")
                    .count(),
                usize::from(late)
            );
        }
        assert_eq!(case.holds().len(), usize::from(late));
        assert_eq!(ops.holds().len(), 1 + usize::from(late));
        if late {
            let breach = obj(unit, "holding_breach");
            assert_eq!(text(breach, "basis"), "provisional_sim_ambient");
            assert_eq!(text(breach, "refusal"), "FDCARE-REF-122");
            assert_eq!(breach.get("blocking"), Some(&JsonValue::Bool(true)));
            assert_ne!(text(breach, "due"), text(breach, "observed_at"));
            assert_eq!(text(clocks, "unresolved_holding_breaches"), "1");
            assert_eq!(
                text(clocks, "custody_digest_v3"),
                world
                    .expected
                    .cell_state_digest_v3(RegisterCellKind::Custody)
                    .to_hex()
            );
        } else {
            assert!(unit.get("holding_breach").is_none());
            assert!(clocks.get("unresolved_holding_breaches").is_none());
        }
        triage::assert_recovery_priorities(&world, "1700300000", late);
        assert_eq!(partition_bytes(&world.dir.join("ledger")), before);
    }
}

/// Reopen the partition independently of the CLI. The public read runs the unified kernel
/// alone. The writer's diagnostic replay includes five additional kernels in its digest.
fn assert_snapshot_replay(world: &World, snapshot: &Envelope) {
    let selector = WorldSelector::parse(WORLD).unwrap();
    let tenant = TenantId::mint(TENANT).unwrap();
    let mut store = FilesystemStore::open_read_only(
        &world.dir.join("ledger"),
        StoreIdentity::new(selector.world().clone(), tenant.clone()),
        cell_keys(),
    )
    .unwrap();
    let engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    let anchor = engine
        .snapshot_anchor(&mut store, &mut NoopTraceSink)
        .unwrap();
    let mut kernel = FiveRegisterReplayKernel::for_world(WorldKind::Sim);
    let replay = replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &engine.reader(),
        &mut [&mut kernel],
        &mut NoopTraceSink,
    )
    .unwrap();
    assert_eq!(
        kernel.rebuild_projection().unwrap().state_digest(),
        world.expected.state_digest()
    );
    let snap = obj(snapshot.data(), "snapshot");
    assert_eq!(
        text(snap, "anchor_ref"),
        anchor.to_anchor_ref().unwrap().to_string()
    );
    assert_eq!(
        text(snap, "projection_digest"),
        replay.combined_digest.to_hex()
    );
}

#[test]
fn custody_reads_show_the_s0_registers_and_refuse_without_writing() {
    let world = provision();
    let expected = &world.expected;
    let (head_before, head) = call(&world, &["ledger", "head"], 0);
    let partition_before = partition_bytes(&world.dir.join("ledger"));

    // ops snapshot: version is the CELL-OPJ head; digests match the independent fold.
    let (snapshot_bytes, snapshot) = call(&world, &["ops", "snapshot"], 0);
    assert_eq!(snapshot.anchor().heads, head.anchor().heads);
    assert_snapshot_replay(&world, &snapshot);
    let snap = obj(snapshot.data(), "snapshot");
    let opj = head
        .anchor()
        .heads
        .iter()
        .find(|h| h.cell == "CELL-OPJ")
        .expect("CELL-OPJ head");
    assert_eq!(text(snap, "version"), opj.seq.to_string());
    assert_eq!(text(snap, "version_cell"), "CELL-OPJ");
    assert_eq!(text(snap, "state_digest"), expected.state_digest().to_hex());
    let registers = obj(snap, "registers");
    for (name, cell) in [
        ("custody", RegisterCellKind::Custody),
        ("case", RegisterCellKind::Case),
        ("space", RegisterCellKind::Space),
        ("contract", RegisterCellKind::Contract),
        ("trust", RegisterCellKind::Trust),
    ] {
        assert_eq!(text(registers, name), expected.cell_state_digest(cell).to_hex());
    }
    let counts = obj(snap, "counts");
    assert_eq!(text(counts, "cases"), "4");
    assert_eq!(text(counts, "units"), "4");
    assert_eq!(text(counts, "refrigerated"), "4");
    assert_eq!(text(counts, "ambient"), "0");
    assert_eq!(text(obj(counts, "units_by_state"), "InCustody"), "4");
    assert_eq!(text(obj(snap, "clocks"), "running"), "0");
    let reservations = obj(snap, "reservations");
    assert_eq!(reservations.get("provisioned"), Some(&JsonValue::Bool(false)));
    assert_eq!(snap.get("arrivals"), Some(&JsonValue::Null));
    let sites = arr(snap, "sites");
    assert_eq!(sites.len(), 1);
    assert_eq!(text(item(&sites[0]), "site"), "S-10");
    assert_eq!(item(&sites[0]).get("at_capacity"), Some(&JsonValue::Bool(true)));
    let cases: Vec<&str> = arr(snap, "cases")
        .iter()
        .map(|c| text(item(c), "case"))
        .collect();
    assert_eq!(cases, ["C-1-1", "C-1-2", "C-1-3", "C-1-4"]);
    assert_eq!(snapshot.holds().len(), 1);
    assert_eq!(snapshot.holds()[0].id, "G-HOLD:S-10");
    assert_eq!(snapshot.holds()[0].kind, HoldKind::Interlock);
    let next = &snapshot.next_actions()[0].command;
    assert_eq!(
        (next.verb.as_str(), next.argv.as_slice()),
        ("ops capacity show", ["--site".to_owned(), "S-10".to_owned()].as_slice())
    );

    // ops capacity show --site S-10: the cooler is full, so G-HOLD refuses the next admission (123).
    let (capacity_bytes, capacity) = call(&world, &["ops", "capacity", "show", "--site", "S-10"], 0);
    let cap = obj(capacity.data(), "capacity");
    let site = item(&arr(cap, "sites")[0]);
    assert_eq!(text(site, "rated_bays"), "4");
    assert_eq!(
        text(site, "refrigerated_occupancy"),
        expected
            .refrigerated_occupancy(fdcare_core::ids::SiteId::mint(10))
            .to_string()
    );
    assert_eq!(text(site, "free_bays"), "0");
    assert_eq!(text(site, "ambient_held"), "0");
    assert_eq!(text(site, "g_hold"), "refuses-next");
    assert_eq!(text(site, "next_refrigerated_admission_refusal"), "FDCARE-REF-123");
    assert_eq!(text(cap, "full_sites"), "1");
    assert_eq!(capacity.holds()[0].id, "G-HOLD:S-10");
    assert_eq!(capacity.next_actions()[0].command.verb, "ops snapshot");

    // 152's fix form (`--class C`, no site) runs as written; so does the bare read.
    let (_, by_class) = call(&world, &["ops", "capacity", "show", "--class", "cooler-bay"], 0);
    assert_eq!(text(obj(by_class.data(), "capacity"), "class_filter"), "cooler-bay");
    let (_, all) = call(&world, &["ops", "capacity", "show"], 0);
    assert_eq!(arr(obj(all.data(), "capacity"), "sites").len(), 1);

    // case show: C-1-3 was taken in ambient and moved into refrigerated bay 4 at fixture hour 36.
    let (case_bytes, case) = call(&world, &["case", "show", "C-1-3"], 0);
    let episode = obj(case.data(), "case");
    assert_eq!(text(episode, "case"), "C-1-3");
    assert_eq!(text(episode, "site"), "S-10");
    assert_eq!(text(episode, "status"), "Open");
    assert_eq!(text(episode, "units"), "1");
    let units = arr(obj(case.data(), "custody"), "units");
    let unit = item(&units[0]);
    assert_eq!(text(unit, "unit"), "U-103");
    assert_eq!(text(unit, "state"), "InCustody");
    assert_eq!(text(unit, "bay"), "B-4");
    assert_eq!(text(unit, "environment"), "Refrigerated");
    assert_eq!(unit.get("holding_clock"), Some(&JsonValue::Null));
    assert!(unit.get("tag").is_none() && unit.get("decedent").is_none());
    assert!(case.holds().is_empty() && case.deadlines().is_empty());
    assert_eq!(case.next_actions()[0].command.argv, ["--site", "S-10"]);
    let (_, first) = call(&world, &["case", "show", "c-1-1"], 0);
    assert_eq!(text(item(&arr(obj(first.data(), "custody"), "units")[0]), "bay"), "B-1");

    // Unknown case, site and class ids and unknown flags: 346 naming the nearest, runnable fix.
    let (_, no_case) = call(&world, &["case", "show", "C-1-9"], 2);
    assert_eq!(
        refusal(&no_case, 346),
        (
            "case show".to_owned(),
            vec!["C-1-1".to_owned()],
            Some("C-1-1".to_owned())
        )
    );
    let (_, no_site) = call(&world, &["ops", "capacity", "show", "--site", "S-11"], 2);
    assert_eq!(
        refusal(&no_site, 346),
        (
            "ops capacity show".to_owned(),
            vec!["--site".to_owned(), "S-10".to_owned()],
            Some("S-10".to_owned())
        )
    );
    let (_, no_class) = call(
        &world,
        &["ops", "capacity", "show", "--site", "S-10", "--class", "bariatric"],
        2,
    );
    assert_eq!(
        refusal(&no_class, 346),
        (
            "ops capacity show".to_owned(),
            vec![
                "--site".to_owned(),
                "S-10".to_owned(),
                "--class".to_owned(),
                "cooler-bay".to_owned()
            ],
            Some("cooler-bay".to_owned())
        )
    );
    // Unknown flag fixes (fdc-n7lk): value-taking flags carry their value so `fix_cmd` runs!
    for bad_args in [
        vec!["ops", "snapshot", "--wrld", WORLD],
        vec!["ops", "snapshot", "--wrld=sim:W-custody"],
        vec!["ops", "snapshot", "--wrld"],
        vec!["ops", "capacity", "show", "--site", "S-10", "--clas", "cooler-bay"],
    ] {
        let (_, flag_env) = call(&world, &bad_args, 2);
        let (fix_verb, fix_argv, _) = refusal(&flag_env, 346);
        let mut replay_args: Vec<String> = fix_verb
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        replay_args.extend(fix_argv.iter().cloned());
        let replay_refs: Vec<&str> = replay_args.iter().map(String::as_str).collect();
        if bad_args[0] == "ops" && bad_args[1] == "snapshot" {
            assert_eq!(fix_verb, "ops snapshot");
            assert_eq!(fix_argv, vec!["--world".to_owned(), WORLD.to_owned()]);
        } else {
            assert_eq!(fix_verb, "ops capacity show");
            assert_eq!(
                fix_argv,
                vec![
                    "--site".to_owned(),
                    "S-10".to_owned(),
                    "--class".to_owned(),
                    "cooler-bay".to_owned()
                ]
            );
        }
        // Executing the returned fix_cmd MUST succeed (exit 0, never 346 again).
        let _ = call(&world, &replay_refs, 0);
    }

    // Fresh-eyes edge cases for fdc-n7lk:
    // 1. `--wrld=` (empty attached value) before positional `C-1-3` never steals `C-1-3`.
    // 2. `--wrld` before positional `C-1-3` never steals `C-1-3` as `--world C-1-3`.
    // 3. A second unknown flag `--bogus` falls back to `<verb> --help` instead of returning a broken fix_cmd.
    for edge in [
        vec!["case", "show", "--wrld=", "C-1-3"],
        vec!["case", "show", "--wrld", "C-1-3"],
    ] {
        let (_, env) = call(&world, &edge, 2);
        let (fix_verb, fix_argv, _) = refusal(&env, 346);
        assert_eq!(fix_verb, "case show");
        assert_eq!(
            fix_argv,
            vec!["--world".to_owned(), WORLD.to_owned(), "C-1-3".to_owned()],
            "positional C-1-3 must not be stolen as --world value for {edge:?}"
        );
        let mut replay = vec!["case".to_owned(), "show".to_owned()];
        replay.extend(fix_argv);
        let refs: Vec<&str> = replay.iter().map(String::as_str).collect();
        let _ = call(&world, &refs, 0);
    }
    let (_, multi_env) = call(&world, &["ops", "snapshot", "--wrld", WORLD, "--bogus"], 2);
    let (multi_verb, multi_argv, _) = refusal(&multi_env, 346);
    assert_eq!(multi_verb, "ops snapshot");
    assert_eq!(multi_argv, vec!["--help".to_owned()]);

    // Pass-2 fresh-eyes edge cases for fdc-n7lk:
    // 4. Colon-containing non-world positional (`cas:blake3:...`) must NOT be mistaken for `--world`.
    // 5. Explicit `--wrld=real:prod` (even with Sim `FDCARE_WORLD` in env) must fall back to `--help`.
    // 6. Valid sibling `--world real:prod` + mistyped `--jso` must fall back to `--help` (never suggest Real).
    // 7. Value-taking suggestion (`--clas` -> `--class`) with no value must fall back to `--help`.
    let (_, colon_env) = call(&world, &["case", "show", "--wrld", "cas:blake3:deadbeef"], 2);
    let (colon_verb, colon_argv, _) = refusal(&colon_env, 346);
    assert_eq!(colon_verb, "case show");
    assert_eq!(
        colon_argv,
        vec![
            "--world".to_owned(),
            WORLD.to_owned(),
            "cas:blake3:deadbeef".to_owned()
        ]
    );
    for fallback_args in [
        vec!["ops", "snapshot", "--wrld=real:prod"],
        vec!["ops", "snapshot", "--wrld=REAL:prod"],
        vec!["ops", "snapshot", "--wrld", "real:prod"],
        vec!["ops", "snapshot", "--world", "real:prod", "--jso"],
        vec!["ops", "capacity", "show", "--site", "S-10", "--clas"],
    ] {
        let (_, fb_env) = call(&world, &fallback_args, 2);
        let (fb_verb, fb_argv, _) = refusal(&fb_env, 346);
        assert_eq!(
            fb_argv,
            vec!["--help".to_owned()],
            "expected safe --help fallback for {fallback_args:?}, got verb={fb_verb} argv={fb_argv:?}"
        );
        let mut help_cmd: Vec<&str> = fb_verb.split_whitespace().collect();
        help_cmd.push("--help");
        let help_out = Command::new(env!("CARGO_BIN_EXE_fdcare"))
            .env_clear()
            .env("SOURCE_DATE_EPOCH", EPOCH)
            .args(&help_cmd)
            .output()
            .unwrap();
        assert_eq!(help_out.status.code(), Some(0));
    }

    // Without FDCARE_WORLD or an inline value, `--wrld` falls back to runnable `--help` (exit 0).
    let no_val_out = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .args(["ops", "snapshot", "--wrld", "--json"])
        .output()
        .unwrap();
    assert_eq!(no_val_out.status.code(), Some(2));
    let no_val_env = Envelope::decode_and_verify(
        std::str::from_utf8(&no_val_out.stdout).unwrap().trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap();
    let (nv_verb, nv_argv, _) = refusal(&no_val_env, 346);
    assert_eq!(nv_verb, "ops snapshot");
    assert_eq!(nv_argv, vec!["--help".to_owned()]);
    let nv_run = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .args(["ops", "snapshot", "--help"])
        .output()
        .unwrap();
    assert_eq!(nv_run.status.code(), Some(0));

    let (_, missing) = call(&world, &["case", "show"], 2);
    assert_eq!(refusal(&missing, 346).0, "ops snapshot");

    // Nothing above wrote: same head envelope, same partition bytes.
    let (head_after, _) = call(&world, &["ledger", "head"], 0);
    assert_eq!(head_before, head_after);
    assert!(partition_bytes(&world.dir.join("ledger")) == partition_before);

    let trace = fs::read_to_string(world.dir.join("custody-reads.jsonl")).unwrap();
    assert!(trace.contains("\"event\":\"custody_read_decision\",\"verb\":\"case show\",\"decision\":\"shown\""));
    assert!(trace.contains("\"verb\":\"ops snapshot\",\"decision\":\"shown\""));
    assert!(trace.contains("\"decision\":\"refused\",\"code\":\"FDCARE-REF-346\""));
    assert!(!trace.contains(TENANT));
    for line in trace.lines().filter(|l| l.contains("custody_read_decision")) {
        assert!(!line.contains("C-1-") && !line.contains("U-10"), "{line}");
    }

    assert_goldens(&[
        ("case_show.golden.json", &case_bytes, CASE_SHOW_GOLDEN),
        ("ops_snapshot.golden.json", &snapshot_bytes, OPS_SNAPSHOT_GOLDEN),
        ("ops_capacity_show.golden.json", &capacity_bytes, OPS_CAPACITY_SHOW_GOLDEN),
    ]);
}
