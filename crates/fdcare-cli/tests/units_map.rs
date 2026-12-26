//! BD-058: `units map <claim> --card <id> --dry-run` through the built binary.
//!
//! The partition is a provisioned Sim world holding the two cooler-probe readings
//! `fdcare_ledger::claims::seed_cooler_probe_claims` commits: `CELL-SITE` witnesses of a 40.0 degF
//! and a 4.4 degC display and the leaf claims read from them, the enclosures [39.75, 40.25] degF
//! and [4.35, 4.45] degC. Each read re-derives the stored claim through the `FMT-CLAIM-1` decoder
//! and prints the converted interval, rounded outward, with the registered definitional card it
//! used, in either direction of that card. The degF envelope is frozen as a golden, every refusal
//! carries a concrete fix, and the ledger head and every partition byte are identical before and
//! after the reads.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::{Digest32, TenantId};
use fdcare_core::time::DcInstant;
use fdcare_ledger::claims::{ProbeClaim, seed_cooler_probe_claims};
use fdcare_ledger::ledger::{CellId, CellMacKey, NoopTraceSink};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const GOLDEN: &str = "units_map.golden.json";
const TENANT: &str = "operator-units";
const SELECTOR: &str = "sim:W-units";
/// The CLI clock: one day after the readings.
const EPOCH: &str = "8640000";
const READ_SECS: i64 = 8_600_000;

struct World {
    dir: PathBuf,
    probes: Vec<ProbeClaim>,
}

impl World {
    fn id(&self, probe: &str) -> String {
        let claim = self
            .probes
            .iter()
            .find(|p| p.probe == probe)
            .expect("seeded probe");
        claim.id.as_digest().to_hex()
    }
}

fn sandbox() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "units-map-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Provision `sim:W-units` with a site register and a claim cell, and commit the probe readings.
fn provision() -> World {
    let dir = sandbox();
    let selector = WorldSelector::parse(SELECTOR).unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"units bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!(
            "site = \"{}\"\nclaim = \"{}\"\n",
            "61".repeat(32),
            "62".repeat(32)
        ),
    )
    .unwrap();
    let keys = BTreeMap::from([
        (CellId::Site, CellMacKey::from_bytes([0x61; 32])),
        (CellId::Claim, CellMacKey::from_bytes([0x62; 32])),
    ]);
    let tenant = TenantId::mint(TENANT).unwrap();
    let mut store = FilesystemStore::create(
        &dir.join("ledger"),
        StoreIdentity::new(selector.world().clone(), tenant.clone()),
        keys,
    )
    .unwrap();
    let probes = seed_cooler_probe_claims(
        &mut store,
        selector.world(),
        &tenant,
        DcInstant::from_secs(READ_SECS).unwrap(),
        &mut NoopTraceSink,
    )
    .unwrap();
    World { dir, probes }
}

fn command(world: &World, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fdcare"));
    cmd.env_clear()
        .args(args)
        .env("FDCARE_WORLD", SELECTOR)
        .env("FDCARE_WORLD_CATALOG", world.dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", world.dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", world.dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", world.dir.join("units-map.jsonl"))
        .env("SOURCE_DATE_EPOCH", EPOCH);
    cmd
}

/// Run the binary and verify the sealed envelope it prints.
fn call(world: &World, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    let out = command(world, args).arg("--json").output().unwrap();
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

fn refusal(envelope: &Envelope, code: u16) -> (String, Vec<String>) {
    let refusal = envelope.refusal().expect("refusal");
    assert_eq!(refusal.code.as_u16(), code, "{}", refusal.what);
    let fix = refusal.fix_cmd.clone().expect("concrete fix command");
    (fix.verb, fix.argv)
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

/// Write the produced envelope under `target/test-logs/units-map-goldens/` and print it between
/// markers so a changed golden can be reviewed from the test log, then compare it with the frozen
/// bytes.
fn assert_golden(actual: &[u8]) {
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/units-map-goldens");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(GOLDEN), actual).unwrap();
    let frozen = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/goldens/envelopes")
        .join(GOLDEN);
    let expected = fs::read(&frozen).unwrap_or_default();
    if actual != expected.as_slice() {
        println!(
            "UNITS_MAP_GOLDEN_BEGIN {GOLDEN}\n{}UNITS_MAP_GOLDEN_END {GOLDEN}",
            String::from_utf8_lossy(actual)
        );
        panic!(
            "{GOLDEN} differs from {}; the produced bytes are printed above",
            frozen.display()
        );
    }
}

/// `units map <id> --card <card> --dry-run`, returning the bytes, the envelope and its
/// `converted` (unit, lo, hi).
fn map(world: &World, id: &str, card: &str) -> (Vec<u8>, Envelope, [String; 3]) {
    let (bytes, envelope) = call(world, &["units", "map", id, "--card", card, "--dry-run"], 0);
    let converted = obj(envelope.data(), "converted");
    let got = ["unit", "lo", "hi"].map(|key| text(converted, key).to_owned());
    (bytes, envelope, got)
}

#[test]
fn units_map_converts_probe_readings_through_a_registered_card_without_writing() {
    let world = provision();
    let (p1, p2) = (world.id("P-1"), world.id("P-2"));
    let before = partition_bytes(&world.dir.join("ledger"));
    let (_, head) = call(&world, &["ledger", "head"], 0);

    // (39.75 - 32) * 5/9 = 4.30555..., floored; (40.25 - 32) * 5/9 = 4.58333..., ceiled.
    let (bytes, envelope, got) = map(&world, &p1, "CONST-DEG-F-TO-C");
    assert_eq!(got, ["degC", "4.305555", "4.583334"]);
    assert_eq!(envelope.verb(), "units map");
    let data = envelope.data();
    assert_eq!(text(data, "claim"), p1);
    let qty = obj(data, "qty");
    assert_eq!(
        (text(qty, "quantity"), text(qty, "unit")),
        ("temperature", "degF")
    );
    let card = obj(data, "card");
    assert_eq!(text(card, "id"), "CONST-DEG-F-TO-C");
    assert_eq!(
        (text(card, "from_unit"), text(card, "to_unit")),
        ("degF", "degC")
    );
    assert_eq!(text(card, "direction"), "forward");
    let converted = obj(data, "converted");
    assert_eq!(
        (text(converted, "entered_lo"), text(converted, "entered_hi")),
        ("39.750000", "40.250000")
    );
    let rounding = converted
        .get("rounding")
        .and_then(JsonValue::as_array)
        .unwrap();
    let sites: Vec<&str> = rounding
        .iter()
        .map(|r| text(r.as_object().unwrap(), "site"))
        .collect();
    assert_eq!(
        sites,
        [
            "units-map.lo.enter",
            "units-map.lo.convert",
            "units-map.hi.enter",
            "units-map.hi.convert"
        ]
    );
    assert_eq!(data.get("dry_run"), Some(&JsonValue::Bool(true)));
    assert_eq!(data.get("recorded"), Some(&JsonValue::Bool(false)));

    // The same card read backwards: 4.35 and 4.45 are not exact in f64, so they enter just below
    // and just above, and the converted interval straddles 40 degF.
    let (_, inverse, got) = map(&world, &p2, "CONST-DEG-F-TO-C");
    assert_eq!(got, ["degF", "39.829998", "40.010002"]);
    assert_eq!(text(obj(inverse.data(), "card"), "direction"), "inverse");
    let (_, _, got) = map(&world, &p2, "CONST-DEG-C-TO-K");
    assert_eq!(got, ["K", "277.499999", "277.600001"]);

    // A card is one registered law: degF to K would chain two cards, so the degC-to-K card
    // refuses for the degF claim rather than converting through degC silently.
    let refuse = |args: &[&str], exit: i32, code: u16| {
        let (_, envelope) = call(&world, args, exit);
        refusal(&envelope, code)
    };
    let chained = [
        "units",
        "map",
        &p1,
        "--card",
        "CONST-DEG-C-TO-K",
        "--dry-run",
    ];
    assert_eq!(refuse(&chained, 3, 104).0, "units cards");
    // Without --card nothing converts; the fix lists the cards.
    assert_eq!(
        refuse(&["units", "map", &p1, "--dry-run"], 3, 104).0,
        "units cards"
    );
    // A card for another unit refuses 104 rather than converting through it.
    let other = ["units", "map", &p1, "--card", "CONST-FT-TO-M", "--dry-run"];
    assert_eq!(refuse(&other, 3, 104).0, "units cards");
    // An unknown card names the nearest registered one.
    let fixed = [
        "units map".to_owned(),
        format!("{p1} --card CONST-DEG-F-TO-C --dry-run"),
    ];
    let unknown = [
        "units",
        "map",
        &p1,
        "--card",
        "CONST-DEG-F-TO-X",
        "--dry-run",
    ];
    let (verb, argv) = refuse(&unknown, 2, 346);
    assert_eq!([verb, argv.join(" ")], fixed);
    // Without --dry-run it refuses, and the fix is the previewing command.
    let (verb, argv) = refuse(&["units", "map", &p1, "--card", "CONST-DEG-F-TO-C"], 2, 346);
    assert_eq!([verb, argv.join(" ")], fixed);

    let (_, after) = call(&world, &["ledger", "head"], 0);
    assert_eq!(head.data(), after.data(), "the ledger head moved");
    assert!(
        before == partition_bytes(&world.dir.join("ledger")),
        "a read wrote to the partition"
    );
    assert_golden(&bytes);
}
