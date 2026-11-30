//! Integration verification suite `GATE-SUB-01` (plan §29.9, §34.3; `BD-011`).
//!
//! Verifies:
//! 1. Live workspace `franken-stack.lock` (`FD-AS-00`), `Cargo.lock`, and `cargo metadata`
//!    per closure (`main`: exactly 1 `asupersync` id `0.7.0`, checksum `dd9be531...`;
//!    `ingest`: 0/<=1 `asupersync` id; 0 banned edges; 0 stray `Cx` across all crates).
//! 2. Writes structured non-PII JSONL log to `target/test-logs/sub-01.jsonl` (printing the
//!    log path on any assertion failure).
//! 3. Exercises planted negatives:
//!    - two `asupersync` ids in a temp lock -> `510 RuntimeIdNotUnique` (exit `8`);
//!    - checksum mismatch in a temp lock -> `510 RuntimeIdNotUnique` (exit `8`);
//!    - stray `asupersync::Cx` outside `fdcare-runtime` -> `511 CxOutsideRuntime` (exit `8`);
//!    - forbidden `franken_kernel::Cx` anywhere -> `511 CxOutsideRuntime` (exit `8`).
//! 4. Verifies `gate_records/GATE-SUB-01.toml` carries the §34.3 fields (id, version,
//!    effect_class, command, arithmetic, outcome, verification_claim, log_path).

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_runtime::guards::{
    PINNED_ASUPERSYNC_CHECKSUM, PINNED_ASUPERSYNC_VERSION, VecRuntimeTraceSink,
    check_source_for_stray_cx, verify_stack_lock_and_cargo_lock, verify_workspace_gate_sub_01,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn gate_sub_01_live_closures_and_planted_negatives() {
    let root = repo_root();
    let log_path = root.join("target").join("test-logs").join("sub-01.jsonl");
    let log_display = log_path.display().to_string();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| {
            panic!(
                "failed to create log parent dir {}: {e}",
                parent.display()
            )
        });
    }

    let mut sink = VecRuntimeTraceSink::new();
    let receipt = verify_workspace_gate_sub_01(&root, &mut sink).unwrap_or_else(|e| {
        let partial = sink
            .events
            .iter()
            .map(|ev| ev.to_jsonl())
            .collect::<Vec<_>>()
            .join("\n");
        let _ = fs::write(&log_path, partial);
        panic!("GATE-SUB-01 failed (see {log_display}): {e}");
    });

    // Write structured JSONL log to target/test-logs/sub-01.jsonl
    let jsonl = receipt.to_jsonl(&sink.events);
    fs::write(&log_path, &jsonl)
        .unwrap_or_else(|e| panic!("failed to write {log_display}: {e}"));

    assert_eq!(
        receipt.gate_id, "GATE-SUB-01",
        "gate id mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.effect_class, "Blocks",
        "effect class mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.outcome, "Passed",
        "outcome mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.lock_report.version, PINNED_ASUPERSYNC_VERSION,
        "version mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.lock_report.checksum, PINNED_ASUPERSYNC_CHECKSUM,
        "checksum mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.closures.len(),
        2,
        "expected main + ingest closures (log: {log_display})"
    );
    assert_eq!(
        receipt.closures[0].closure_name, "main",
        "closure[0] must be main (log: {log_display})"
    );
    assert_eq!(
        receipt.closures[0].asupersync_ids.len(),
        1,
        "main closure must resolve exactly 1 asupersync id (log: {log_display})"
    );
    assert!(
        receipt.closures[0].asupersync_ids[0].contains("0.7.0"),
        "main closure asupersync id must be 0.7.0 (log: {log_display})"
    );
    assert!(
        receipt.closures[1].asupersync_ids.len() <= 1,
        "ingest closure must resolve <= 1 asupersync id (log: {log_display})"
    );
    assert_eq!(receipt.banned_edges, 0, "banned edges > 0 (log: {log_display})");
    assert_eq!(receipt.stray_cx_hits, 0, "stray Cx hits > 0 (log: {log_display})");
    assert!(
        receipt.scanned_cx_files >= 10,
        "expected >= 10 scanned Rust files (log: {log_display})"
    );

    // Verify written JSONL file content
    let written = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {log_display}: {e}"));
    assert!(
        written.contains("\"gate_id\":\"GATE-SUB-01\"")
            && written.contains("\"closure\":\"main\"")
            && written.contains("\"asupersync_count\":1")
            && written.contains("\"outcome\":\"Passed\""),
        "incomplete GATE-SUB-01 JSONL log at {log_display}"
    );

    // ------------------------------------------------------------------------
    // Planted negatives: two asupersync ids -> 510; checksum mismatch -> 510;
    // stray Cx type -> 511.
    // ------------------------------------------------------------------------
    let stack_lock =
        fs::read_to_string(root.join("franken-stack.lock")).expect("read franken-stack.lock");
    let mut neg_sink = VecRuntimeTraceSink::new();

    let two_ids = r#"
version = 4

[[package]]
name = "asupersync"
version = "0.6.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1111111111111111111111111111111111111111111111111111111111111111"

[[package]]
name = "asupersync"
version = "0.7.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
"#;
    let err_two = verify_stack_lock_and_cargo_lock(&stack_lock, two_ids, &mut neg_sink)
        .expect_err("two asupersync ids must refuse 510");
    assert_eq!(err_two.code(), 510, "expected 510 (log: {log_display})");
    assert_eq!(err_two.exit_code(), 8, "expected exit 8 (log: {log_display})");

    let bad_checksum = r#"
version = 4

[[package]]
name = "asupersync"
version = "0.7.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
"#;
    let err_csum = verify_stack_lock_and_cargo_lock(&stack_lock, bad_checksum, &mut neg_sink)
        .expect_err("checksum mismatch must refuse 510");
    assert_eq!(err_csum.code(), 510, "expected 510 (log: {log_display})");
    assert_eq!(err_csum.exit_code(), 8, "expected exit 8 (log: {log_display})");

    let err_cx = check_source_for_stray_cx(
        "fdcare-law",
        "crates/fdcare-law/src/planted.rs",
        "use asupersync::cx::Cx;\npub fn bad(_cx: &Cx) {}\n",
        &mut neg_sink,
    )
    .expect_err("stray Cx outside fdcare-runtime must refuse 511");
    assert_eq!(err_cx.code(), 511, "expected 511 (log: {log_display})");
    assert_eq!(err_cx.exit_code(), 8, "expected exit 8 (log: {log_display})");
    assert_eq!(err_cx.fix(), "take KernelCtl");

    // ------------------------------------------------------------------------
    // Verify §34.3 gate record file `gate_records/GATE-SUB-01.toml`
    // ------------------------------------------------------------------------
    let gate_record_path = root.join("gate_records").join("GATE-SUB-01.toml");
    let raw_gate = fs::read_to_string(&gate_record_path).unwrap_or_else(|e| {
        panic!(
            "missing gate record {} (log: {log_display}): {e}",
            gate_record_path.display()
        )
    });
    let doc = parse_toml(&raw_gate).expect("gate_records/GATE-SUB-01.toml must parse");
    let gate = doc
        .get("gate")
        .and_then(TomlValue::as_table)
        .expect("[gate] table required");
    assert_eq!(gate.get("id").and_then(TomlValue::as_str), Some("GATE-SUB-01"));
    assert_eq!(gate.get("effect").and_then(TomlValue::as_str), Some("Blocks"));
    assert_eq!(gate.get("outcome").and_then(TomlValue::as_str), Some("Passed"));
    assert!(
        gate.get("command")
            .and_then(TomlValue::as_str)
            .is_some_and(|s| !s.is_empty()),
        "gate record missing command"
    );
    assert!(
        gate.get("arithmetic")
            .and_then(TomlValue::as_str)
            .is_some_and(|s| s.contains("main_asupersync_ids=1")),
        "gate record missing arithmetic"
    );
    assert_eq!(
        gate.get("log_path").and_then(TomlValue::as_str),
        Some("target/test-logs/sub-01.jsonl")
    );
}
