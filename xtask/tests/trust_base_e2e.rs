//! `check-trust-base` and `check-profile` on the real closures (ADR-SUB-12, `FMT-TRUSTBASE-1`).

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::e2e::{JsonValue, RunOptions, find_script, parse_test_log, replay_named, run_named};
use xtask::trust_base::{TRUST_BASE_REGISTRY, decode};

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives under the repository root")
}

#[test]
fn the_recorded_inventory_is_what_the_closures_contain() {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["check-trust-base", "--print"])
        .current_dir(repo_root())
        .output()
        .expect("run xtask");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let found = String::from_utf8(out.stdout).expect("UTF-8");
    let closures = decode(&found).expect("what the command prints is a valid registry");
    // Known from the manifests and lock files, not from the scanner: both closures link the
    // runtime, whose sources use unsafe code, clocks and threads, and libc's build script.
    for c in &closures {
        let has =
            |rows: Vec<&String>, name: &str| rows.iter().any(|p| p.split(' ').next() == Some(name));
        assert!(
            has(c.capsules.keys().collect(), "asupersync"),
            "{}",
            c.closure
        );
        assert!(has(c.capsules.keys().collect(), "libc"), "{}", c.closure);
        assert!(
            has(c.build_scripts.keys().collect(), "libc"),
            "{}",
            c.closure
        );
        assert!(has(c.platform.keys().collect(), "libc"), "{}", c.closure);
        assert!(
            has(c.clocks.iter().collect(), "asupersync"),
            "{}",
            c.closure
        );
        assert!(
            has(c.entropy.iter().collect(), "getrandom"),
            "{}",
            c.closure
        );
        assert!(
            has(c.threads.iter().collect(), "asupersync"),
            "{}",
            c.closure
        );
        // The pure crates contain none of these, whatever they link.
        assert!(
            !has(c.capsules.keys().collect(), "fdcare-core"),
            "{}",
            c.closure
        );
        let main = c.closure == "main";
        assert_eq!(has(c.capsules.keys().collect(), "fdcare-sealer"), main);
        assert_eq!(has(c.capsules.keys().collect(), "fsqlite-vfs"), !main);
    }

    let recorded =
        std::fs::read_to_string(repo_root().join(TRUST_BASE_REGISTRY)).unwrap_or_default();
    if recorded != found {
        println!("===== {TRUST_BASE_REGISTRY} =====\n{found}===== end =====");
        panic!("{TRUST_BASE_REGISTRY} is not what the closures contain; the inventory is above");
    }
}

#[test]
fn both_checks_run_through_the_harness_and_replay() {
    let opts = RunOptions {
        xtask_bin: Some(PathBuf::from(env!("CARGO_BIN_EXE_xtask"))),
        ..RunOptions::standard()
    };
    let name = "trust-base-profile";
    let script = find_script(name).expect("registered");
    let first = run_named(repo_root(), name, &opts).expect("run");
    assert_eq!(
        first.summary.failed, 0,
        "{}: {:?}",
        first.log_path, first.summary.failed_assertions
    );
    assert_eq!(first.summary.passed, script.steps.len());

    // Each check's record names the build that ran it and the inputs it read. The two runs of one command read the
    // same inputs, and the two commands read different ones. The usage error prints no verdict and records neither.
    let raw = std::fs::read_to_string(&first.full_log_path).expect("trust-base-profile log");
    let (steps, _) = parse_test_log(&raw).expect("FMT-E2E-LOG-1 log");
    let mut inputs = std::collections::BTreeMap::new();
    for step in &steps {
        let provenance = step.assertions.iter().find(|a| {
            a.expect
                .as_object()
                .is_some_and(|o| o.contains_key("compiled_xtask_and_inputs"))
        });
        if step.step == "neg-usage" {
            assert!(provenance.is_none(), "{}", step.step);
            continue;
        }
        let recorded = provenance.unwrap_or_else(|| panic!("{} records no build", step.step));
        assert!(recorded.ok, "{}: {:?}", step.step, recorded.observed);
        let observed = recorded.observed.as_object().expect("observed object");
        let hex = |key: &str| {
            let value = observed
                .get(key)
                .and_then(JsonValue::as_str)
                .unwrap_or_default()
                .to_owned();
            assert!(
                value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
                "{}: {key} = {value:?}",
                step.step
            );
            value
        };
        hex("binary_blake3");
        inputs.insert(step.step.clone(), hex("inputs_digest"));
    }
    assert_eq!(inputs.len(), 4, "{inputs:?}");
    assert_eq!(inputs["trust-base"], inputs["trust-base-planted"]);
    assert_eq!(inputs["profile"], inputs["profile-planted"]);
    assert_ne!(inputs["trust-base"], inputs["profile"]);

    let replay = replay_named(repo_root(), name, &opts).expect("replay");
    assert!(replay.matched, "{}", first.log_path);
    assert_eq!(first.summary.log_digest, replay.replayed_digest);
}
