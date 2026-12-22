//! The data-open audit, run with the compiled checker it otherwise reports as missing.
//!
//! Without `--xtask` the audit leaves `data3_runtime_unverified` open: nothing has shown that source
//! 4.14 refuses on its own terms (260) apart from the closed distribution list (259).

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;

use xtask::e2e::{JsonValue, parse_json};

fn texts<'a>(entry: &'a JsonValue, key: &str) -> Vec<&'a str> {
    let list = entry.as_object().and_then(|entry| entry.get(key));
    list.and_then(JsonValue::as_array)
        .unwrap_or_else(|| panic!("no list {key}"))
        .iter()
        .filter_map(JsonValue::as_str)
        .collect()
}

#[test]
fn the_compiled_checker_closes_the_last_open_finding() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let log = root.join("target/test-logs/data-open-m0-xtask.jsonl");
    let out = Command::new("python3")
        .arg("-I")
        .arg(root.join("scripts/audit_data_open_m0.py"))
        .arg("--xtask")
        .arg(env!("CARGO_BIN_EXE_xtask"))
        .arg("--log")
        .arg(&log)
        .output()
        .expect("python3 is on PATH");
    let said = String::from_utf8_lossy(&out.stderr);
    let entries: Vec<JsonValue> = fs::read_to_string(&log)
        .unwrap_or_else(|e| panic!("{e}: {said}"))
        .lines()
        .map(|line| parse_json(line).expect("a log line is JSON"))
        .collect();
    let live = &entries[0];
    let summary = entries.last().expect("a summary");
    let count = |key: &str| {
        let value = summary.as_object().and_then(|entry| entry.get(key));
        value.and_then(JsonValue::as_i128).expect("a count")
    };
    assert_eq!(texts(summary, "open_findings"), Vec::<&str>::new());
    assert_eq!(count("planted_passed"), count("planted_total"), "{said}");
    assert!(count("planted_total") > 0);

    // The build fleet does not send the task list to its workers. There the audit cannot look up
    // the tasks that the record names, and that may be the only thing it misses.
    let failures = texts(live, "failures");
    if root.join(".beads/issues.jsonl").is_file() {
        assert_eq!(failures, Vec::<&str>::new(), "{said}");
        assert!(out.status.success(), "{said}");
    } else {
        assert!(failures.iter().all(|f| *f == "unknown_consumer"), "{said}");
    }
    println!(
        "{} tasks not looked up; {}",
        failures.len(),
        summary.to_canonical_json()
    );
}
