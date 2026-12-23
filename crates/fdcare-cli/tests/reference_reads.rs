//! BD-058: `refclass list`, `units cards`, `units dialect show`, `calendar show`, `clock explain`
//! and `verify <bundle>` through the built binary, bound to a Sim world.
//!
//! Each read covers registered data: the pinned constants, sources, MMWR oracle, tzdata and US-TX
//! editions. `verify` checks the frozen `FMT-EVIDBUNDLE-1` "typical" golden vector, laid out under
//! a fresh `<root>/evidence/` with every listed file's bytes (each vector digest is the BLAKE3 of
//! its path), and refuses 235 once one listed byte changes. Envelopes are frozen as goldens.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_cli::envelope::{Envelope, JsonObject, JsonValue, VerifyOptions};
use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const EPOCH: &str = "8640000";
const GOLDENS: [&str; 6] = [
    "refclass_list",
    "units_cards",
    "units_dialect_show",
    "calendar_show",
    "clock_explain",
    "verify",
];

fn sandbox() -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!(
            "reference-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    fs::create_dir_all(&dir).unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(
            WorldSelector::parse("sim:W-reads").unwrap(),
            Digest32::blake3(b"bundle"),
        )
        .unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    dir.canonicalize().unwrap()
}

/// The frozen `FMT-EVIDBUNDLE-1` "typical" vector at `<root>/evidence/typical.toml`, with every
/// listed file written so it hashes to its recorded digest.
fn lay_out_typical_bundle(root: &Path) {
    let golden = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../goldens/formats/FMT-EVIDBUNDLE-1.golden.toml"),
    )
    .unwrap();
    let doc = parse_toml(&golden).unwrap();
    let vector = doc
        .get("vector")
        .and_then(TomlValue::as_array)
        .unwrap()
        .iter()
        .filter_map(TomlValue::as_table)
        .find(|v| v.get("name").and_then(TomlValue::as_str) == Some("typical"))
        .unwrap();
    let hex = vector.get("hex").and_then(TomlValue::as_str).unwrap();
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect();
    fs::create_dir_all(root.join("evidence")).unwrap();
    fs::write(root.join("evidence/typical.toml"), &bytes).unwrap();
    let bundle = parse_toml(std::str::from_utf8(&bytes).unwrap()).unwrap();
    for file in bundle
        .get("file")
        .and_then(TomlValue::as_array)
        .unwrap()
        .iter()
        .filter_map(TomlValue::as_table)
    {
        let path = file.get("path").and_then(TomlValue::as_str).unwrap();
        let recorded = file.get("blake3").and_then(TomlValue::as_str).unwrap();
        assert_eq!(Digest32::blake3(path.as_bytes()).to_hex(), recorded);
        let target = root.join(path);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, path.as_bytes()).unwrap();
    }
}

fn call(dir: &Path, cwd: &Path, args: &[&str], exit: i32) -> (Vec<u8>, Envelope) {
    let out = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .current_dir(cwd)
        .args(args)
        .arg("--json")
        .env("FDCARE_WORLD", "sim:W-reads")
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_TRACE_LOG", dir.join("reference-reads.jsonl"))
        .env("SOURCE_DATE_EPOCH", EPOCH)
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

fn obj(value: &JsonValue) -> &JsonObject {
    value.as_object().expect("object")
}

fn arr<'a>(o: &'a JsonObject, key: &str) -> &'a [JsonValue] {
    o.get(key)
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("{key} is not an array"))
}

/// `(code, fix verb, fix argv)` of a refusal envelope.
fn refusal(envelope: &Envelope) -> (u16, String, Vec<String>) {
    let r = envelope.refusal().expect("refusal");
    let fix = r.fix_cmd.as_ref().expect("concrete fix command");
    (r.code.as_u16(), fix.verb.clone(), fix.argv.clone())
}

fn assert_goldens(produced: &[(&str, Vec<u8>)]) {
    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs/reference-reads-goldens");
    fs::create_dir_all(&out).unwrap();
    for (name, actual) in produced {
        fs::write(out.join(format!("{name}.golden.json")), actual).unwrap();
    }
    for (name, actual) in produced {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/goldens/envelopes")
            .join(format!("{name}.golden.json"));
        let expected = fs::read(&path).unwrap_or_default();
        assert!(
            actual == &expected,
            "{name} differs from the frozen golden {}; produced bytes are in {}",
            path.display(),
            out.display()
        );
    }
}

#[test]
fn local_lab_files_cannot_register_classes_or_admit_show() {
    let dir = sandbox();
    let (pinned, env) = call(&dir, &dir, &["refclass", "list"], 0);
    assert_eq!(env.data().get("registry"), Some(&JsonValue::Null));
    assert!(arr(env.data(), "classes").is_empty());
    assert_eq!(text(env.data(), "open_due"), "M1");
    assert_eq!(
        text(env.data(), "open_default"),
        "No ε form; FlipMargin only"
    );

    let lab = include_bytes!("../../fdcare-runtime/lab/atlas_inventory.toml");
    let path = dir.join("registries/refclass.toml");
    fs::create_dir(dir.join("registries")).unwrap();
    fs::write(&path, lab).unwrap();
    let (after, _) = call(&dir, &dir, &["refclass", "list"], 0);
    assert_eq!(after, pinned);
    let (_, blocked) = call(
        &dir,
        &dir,
        &["refclass", "show", "REFCLASS-SYNTHETIC-DENSITY"],
        8,
    );
    assert_eq!(blocked.refusal().unwrap().code.as_u16(), 524);
    assert_eq!(fs::read(path).unwrap().as_slice(), lab);
}

#[test]
fn reference_reads_show_registered_data_and_refuse_with_the_nearest_match() {
    let dir = sandbox();
    let mut produced = Vec::new();

    // refclass list: no reference class is registered at M0, so no ε form is admissible.
    let (bytes, env) = call(&dir, &dir, &["refclass", "list"], 0);
    assert_eq!(text(env.data(), "count"), "0");
    assert_eq!(env.data().get("epsilon_admissible"), Some(&JsonValue::Bool(false)));
    assert_eq!(text(env.data(), "open"), "OPEN-CLAIM-2");
    produced.push((GOLDENS[0], bytes));

    // units cards: the four definitional constants, each admitted with its source digest.
    let (bytes, env) = call(&dir, &dir, &["units", "cards"], 0);
    let cards = arr(env.data(), "cards");
    assert_eq!(cards.len(), 4);
    assert!(cards.iter().all(|c| obj(c).get("admitted_for_conversion") == Some(&JsonValue::Bool(true))));
    assert_eq!(text(obj(&cards[0]), "id"), "CONST-FT-TO-M");
    assert_eq!(text(obj(&cards[0]), "factor"), "381/1250");
    produced.push((GOLDENS[1], bytes));
    let (_, near) = call(&dir, &dir, &["units", "cards", "--card", "CONST-FT-TO-MM"], 2);
    assert_eq!(
        refusal(&near),
        (346, "units cards".to_owned(), vec!["--card".to_owned(), "CONST-FT-TO-M".to_owned()])
    );
    let (_, flag) = call(&dir, &dir, &["units", "cards", "--crd", "CONST-FT-TO-M"], 2);
    assert_eq!(refusal(&flag).0, 346);

    // units dialect show: the WONDER provisional source's two lanes and no dialect rows.
    let (bytes, env) = call(&dir, &dir, &["units", "dialect", "show", "1.02"], 0);
    let lanes = arr(env.data(), "lanes");
    assert_eq!(lanes.len(), 2);
    assert_eq!(text(obj(&lanes[0]), "lane"), "wonder-provisional-residence");
    assert_eq!(text(obj(&lanes[0]), "max_age_days"), "45");
    assert!(arr(env.data(), "dialect_rows").is_empty());
    produced.push((GOLDENS[2], bytes));
    let (_, near) = call(&dir, &dir, &["units", "dialect", "show", "1.02x"], 2);
    assert_eq!(refusal(&near).2, vec!["1.02".to_owned()]);

    // calendar show: the pinned MMWR oracle (2000..=2030), a source, and a site's 1970 changes.
    let (bytes, env) = call(&dir, &dir, &["calendar", "show", "--mmwr"], 0);
    let years = arr(env.data(), "years");
    assert_eq!(years.len(), 31);
    let y2025 = years.iter().map(obj).find(|y| text(y, "year") == "2025").unwrap();
    assert_eq!(text(y2025, "week1_start"), "2024-12-29");
    assert_eq!(text(y2025, "weeks"), "53");
    produced.push((GOLDENS[3], bytes));
    let (_, env) = call(&dir, &dir, &["calendar", "show", "--source", "tx-statute-hs-716"], 0);
    assert_eq!(text(env.data(), "watch_cadence_days"), "7");
    let (_, env) = call(&dir, &dir, &["calendar", "show", "--site", "America/Chicago"], 0);
    let changes = arr(env.data(), "transitions");
    assert_eq!(changes.len(), 2);
    assert_eq!(text(obj(&changes[0]), "kind"), "gap");
    assert_eq!(text(obj(&changes[0]), "wall_before"), "1970-04-26T02:00:00-06:00");
    assert_eq!(text(obj(&changes[1]), "kind"), "fold");
    let (_, near) = call(&dir, &dir, &["calendar", "show", "--site", "America/Chicgo"], 2);
    assert_eq!(refusal(&near).2, vec!["--site".to_owned(), "America/Chicago".to_owned()]);
    let (_, flag) = call(&dir, &dir, &["calendar", "show", "--mmrw"], 2);
    assert_eq!(refusal(&flag).2.last().map(String::as_str), Some("--mmwr"));

    // clock explain: the 48 h wait binds at the elapsed reading across the spring gap, the 24 h
    // holding limit at the wall-clock reading (23 elapsed hours).
    let waiting = ["clock", "explain", "US-TX-WAITING-2026-SYNTH", "--from", "2026-03-07T22:00"];
    let (bytes, env) = call(&dir, &dir, &waiting, 0);
    let binding = obj(env.data().get("binding").unwrap());
    assert_eq!(text(binding, "reading"), "Elapsed");
    assert_eq!(text(binding, "local"), "2026-03-09T23:00:00-05:00 CDT");
    assert_eq!(text(env.data(), "world_admission"), "Admitted(Synthetic)");
    produced.push((GOLDENS[4], bytes));
    let holding = ["clock", "explain", "US-TX-HOLDING-2026-ASSUMED", "--from", "2026-03-07T22:00"];
    let (_, env) = call(&dir, &dir, &holding, 0);
    let binding = obj(env.data().get("binding").unwrap());
    assert_eq!(text(binding, "reading"), "WallClock");
    assert_eq!(text(binding, "local"), "2026-03-08T22:00:00-05:00 CDT");
    assert_eq!(text(obj(env.data().get("readings").unwrap()), "wall_clock_hours"), "23");
    let gap = ["clock", "explain", "US-TX-HOLDING-2026-ASSUMED", "--from", "2026-03-08T02:30"];
    let (_, env) = call(&dir, &dir, &gap, 3);
    assert_eq!(
        refusal(&env),
        (109, "calendar show".to_owned(), vec!["--site".to_owned(), "America/Chicago".to_owned()])
    );
    let unknown = ["clock", "explain", "US-TX-WAITING-2026", "--from", "2026-03-07T22:00"];
    let (_, env) = call(&dir, &dir, &unknown, 2);
    assert_eq!(refusal(&env).2[0], "US-TX-WAITING-2026-SYNTH");

    // verify: the typical vector verifies offline; one changed listed byte refuses 235.
    let root = dir.join("bundle");
    lay_out_typical_bundle(&root);
    let (bytes, env) = call(&dir, &root, &["verify", "evidence/typical.toml"], 0);
    assert_eq!(env.data().get("verified"), Some(&JsonValue::Bool(true)));
    assert_eq!(text(env.data(), "files_verified"), "6");
    assert_eq!(text(env.data(), "scripts_verified"), "2");
    assert!(arr(env.data(), "certificates").is_empty());
    assert!(arr(env.data(), "witness_tokens").is_empty());
    produced.push((GOLDENS[5], bytes));
    let (_, env) = call(&dir, &root, &["verify", "evidence/typicl.toml"], 2);
    assert_eq!(refusal(&env).2, vec!["evidence/typical.toml".to_owned()]);
    fs::write(root.join("registries/formats.toml"), b"registries/formats.tomL").unwrap();
    let (_, env) = call(&dir, &root, &["verify", "evidence/typical.toml"], 8);
    assert_eq!(refusal(&env), (235, "why".to_owned(), vec!["235".to_owned()]));
    assert_eq!(text(env.data(), "path"), "registries/formats.toml");

    assert_goldens(&produced);
}
