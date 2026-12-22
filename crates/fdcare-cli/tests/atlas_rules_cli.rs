//! `fdcare atlas rules list` through the compiled binary, against its committed envelope.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_cli::envelope::{Envelope, JsonValue, VerifyOptions};
use fdcare_core::ids::Digest32;
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

const WORLD: &str = "sim:W-atlas-rules";
const GOLDEN: &str = "tests/goldens/envelopes/atlas_rules_list.golden.json";

fn root() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp/atlas-rules-cli")
        .join(std::process::id().to_string());
    fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let world = WorldDescriptor::new(
        WorldSelector::parse(WORLD).unwrap(),
        Digest32::blake3(WORLD.as_bytes()),
    )
    .unwrap();
    let catalog = WorldCatalog::new(vec![world]).unwrap();
    fs::write(root.join("catalog.toml"), catalog.to_toml()).unwrap();
    root
}

fn call(root: &Path, args: &[&str], exit: i32) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .current_dir(root)
        .args(args)
        .env("FDCARE_WORLD_CATALOG", root.join("catalog.toml"))
        .env("SOURCE_DATE_EPOCH", "1795996800")
        .output()
        .unwrap();
    let raw = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{args:?}\n{raw}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    raw
}

fn verified(raw: &str) -> Envelope {
    Envelope::decode_and_verify(
        raw.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap_or_else(|error| panic!("{error}\n{raw}"))
}

fn list<'a>(value: &'a JsonValue, key: &str) -> &'a [JsonValue] {
    value
        .as_object()
        .and_then(|object| object.get(key))
        .and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn text<'a>(value: &'a JsonValue, key: &str) -> &'a str {
    value
        .as_object()
        .and_then(|object| object.get(key))
        .and_then(JsonValue::as_str)
        .unwrap_or_else(|| panic!("missing {key}"))
}

#[test]
fn the_filter_list_needs_no_atlas_and_names_what_is_undecided() {
    let root = root();
    let raw = call(
        &root,
        &["atlas", "rules", "list", "--json", "--world", WORLD],
        0,
    );
    assert!(raw.len() <= 32_768);
    let envelope = verified(&raw);
    let data = envelope.data().get("atlas_rules").unwrap();
    let ids: Vec<_> = list(data, "rules")
        .iter()
        .map(|rule| text(rule, "id"))
        .collect();
    assert_eq!(ids, ["site-kind", "jurisdiction", "attribute", "access"]);
    let undecided = list(data, "undecided");
    assert_eq!(undecided.len(), 1);
    assert_eq!(text(&undecided[0], "id"), "major-cemetery");
    assert_eq!(text(&undecided[0], "open_item"), "OPEN-ATLAS-1");

    // Each suggested command keeps the world and names an active command.
    assert_eq!(envelope.next_actions().len(), 2);
    for action in envelope.next_actions() {
        let mut args: Vec<&str> = action.command.verb.split(' ').collect();
        args.extend(action.command.argv.iter().map(String::as_str));
        assert!(args.ends_with(&["--world", WORLD, "--json"]), "{args:?}");
        // No atlas is configured here, so the read itself must name the missing setting.
        let refused = verified(&call(&root, &args, 2));
        let refusal = refused.refusal().unwrap();
        assert_eq!(refusal.code.as_u16(), 346);
        assert!(refusal.what.contains("FDCARE_ATLAS_ROOT"), "{}", refusal.what);
    }

    let plain = call(&root, &["atlas", "rules", "list", "--world", WORLD], 0);
    for rule in list(data, "rules") {
        assert!(plain.contains(text(rule, "matches")));
        for value in list(rule, "values") {
            assert!(plain.contains(&format!(
                "{}: {}",
                text(value, "value"),
                text(value, "meaning")
            )));
        }
    }

    // Read at run time, so that a missing or outdated file prints the real output for review.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(GOLDEN);
    let golden = fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(raw, golden, "{} is not the output", path.display());
}
