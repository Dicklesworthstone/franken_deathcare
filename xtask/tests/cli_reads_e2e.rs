//! `e2e:m0-ask-list` and `e2e:m0-firewall-cli` through the shared harness with the `fdcare` binary
//! built from this tree. Each timing-zeroed log must replay byte for byte, and the steps that compare
//! `fdcare` with the registries record the build of `xtask` that ran them and their inputs.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{JsonValue, RunOptions, find_script, parse_test_log, replay_named, run_named};

fn passes_and_replays(name: &str, recorded: [&str; 2]) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let steps = find_script(name).expect("registered").steps.len();
    // The compiled xtask, whose digest the log records (see verb_behavior_e2e.rs).
    let opts = RunOptions {
        xtask_bin: Some(PathBuf::from(env!("CARGO_BIN_EXE_xtask"))),
        ..RunOptions::default()
    };
    let first = run_named(&root, name, &opts).unwrap_or_else(|e| panic!("e2e:{name} failed: {e}"));
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps),
        "e2e:{name} (log: {}): {:?}",
        first.log_path,
        first.summary.failed_assertions
    );
    let raw = std::fs::read_to_string(&first.full_log_path).expect("log");
    let (logged, _) = parse_test_log(&raw).expect("FMT-E2E-LOG-1 log");
    let field = |observed: &JsonValue, key: &str| {
        let value = observed
            .as_object()
            .and_then(|o| o.get(key))
            .and_then(JsonValue::as_str)
            .unwrap_or_default()
            .to_owned();
        assert!(
            value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
            "{key} = {value:?}"
        );
        value
    };
    // Both steps ran the same fdcare over the same registries, under the same xtask.
    let digests: Vec<(String, String)> = recorded
        .iter()
        .map(|step| {
            let record = logged
                .iter()
                .find(|record| record.step == *step)
                .unwrap_or_else(|| panic!("{step} is in the log"));
            let provenance = record
                .assertions
                .iter()
                .find(|a| {
                    a.expect
                        .as_object()
                        .is_some_and(|o| o.contains_key("compiled_xtask_and_inputs"))
                })
                .unwrap_or_else(|| panic!("{step} records its build and inputs"));
            assert!(provenance.ok, "{step}: {:?}", provenance.observed);
            (
                field(&provenance.observed, "binary_blake3"),
                field(&provenance.observed, "inputs_digest"),
            )
        })
        .collect();
    assert_eq!(digests[0], digests[1], "{recorded:?}");
    let replay = replay_named(&root, name, &opts)
        .unwrap_or_else(|e| panic!("e2e:{name} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{name} replay differs (log: {})",
        first.log_path
    );
}

#[test]
fn ask_list_passes_and_replays_byte_identically() {
    passes_and_replays("m0-ask-list", ["ask-frankensim", "ask-accounting"]);
}

#[test]
fn firewall_cli_passes_and_replays_byte_identically() {
    passes_and_replays("m0-firewall-cli", ["firewall-full", "firewall-arms"]);
}
