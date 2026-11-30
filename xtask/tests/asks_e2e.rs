//! Real-binary integration tests for `BD-024` (`fdc-program-upi.1.25`):
//! `registries/upstream_asks.toml` (`FMT-ASK-1`), `xtask asks`, `e2e:asks`,
//! `target/test-logs/asks.jsonl`, deterministic replay parity, and planted defects.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use xtask::asks::PLANTED_DEFECT_KINDS;
use xtask::e2e::{
    StepResult, parse_json, parse_test_log, registered_script_names, zero_timing_fields,
};
use xtask::workspace::close_reason_lint;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .expect("xtask lives directly under repo root")
        .to_path_buf()
}

fn xtask_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_xtask"))
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let base = std::env::var_os("BUILD_SSD")
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = base.join(format!("fdcare-asks-e2e-{tag}-{}-{seq}", std::process::id()));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(xtask_bin())
        .current_dir(repo_root())
        .args(args)
        .output()
        .expect("spawn xtask binary");
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    (code, stdout, stderr)
}

#[test]
fn real_xtask_asks_check_and_needed_by_m2_filter_are_exact() {
    let (code, stdout, stderr) = run_xtask(&["asks", "check", "--json"]);
    assert_eq!(code, 0, "xtask asks check failed: stdout={stdout} stderr={stderr}");
    let doc = parse_json(&stdout).expect("parse asks check json");
    let obj = doc.as_object().expect("asks check json object");
    assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(obj.get("format").and_then(|v| v.as_str()), Some("FMT-ASK-1"));
    assert_eq!(obj.get("total_asks").and_then(|v| v.as_i128()), Some(62));
    assert_eq!(obj.get("active_asks").and_then(|v| v.as_i128()), Some(62));
    assert_eq!(
        obj.get("verified_citations").and_then(|v| v.as_i128()),
        Some(62)
    );
    assert!(
        matches!(
            obj.get("bead_catalog_source").and_then(|v| v.as_str()),
            Some("beads_jsonl" | "plan_p7_lead")
        ),
        "asks check json must explicitly label bead_catalog_source: {stdout}"
    );
    assert!(
        obj.get("bead_catalog_count")
            .and_then(|v| v.as_i128())
            .is_some_and(|n| n >= 324),
        "asks check json must report loaded bead_catalog_count >= 324: {stdout}"
    );

    let (code_m2, stdout_m2, stderr_m2) = run_xtask(&["asks", "--needed-by", "M2", "--json"]);
    assert_eq!(
        code_m2, 0,
        "xtask asks --needed-by M2 failed: stdout={stdout_m2} stderr={stderr_m2}"
    );
    let doc_m2 = parse_json(&stdout_m2).expect("parse asks --needed-by M2 json");
    let obj_m2 = doc_m2.as_object().expect("asks --needed-by M2 json object");
    assert_eq!(obj_m2.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        obj_m2.get("total_matched").and_then(|v| v.as_i128()),
        Some(6)
    );
    let ids: Vec<&str> = obj_m2
        .get("ids")
        .and_then(|v| v.as_array())
        .expect("ids array")
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    assert_eq!(
        ids,
        vec![
            "UA-FSIM-01",
            "UA-FSIM-02",
            "UA-FSIM-03",
            "UA-FSIM-19",
            "UA-FSQL-1",
            "UA-SUITE-1",
        ]
    );
}

#[test]
fn real_xtask_asks_planted_defects_all_fail_with_row_and_rule() {
    let expected: &[(&str, &str, &str)] = &[
        ("missing-fallback", "ask.fallback.empty", "UA-FSIM-91"),
        ("bad-milestone", "ask.needed.invalid", "UA-FSIM-92"),
        ("duplicate-id", "ask.id.duplicate", "UA-AS-1"),
        ("unexpanded-multi-id", "ask.id.unexpanded", "UA-FSIM-94/95"),
        ("missing-citation", "ask.citation.missing", "UA-FSIM-93"),
        ("bad-citation-line", "ask.citation.line_out_of_range", "UA-FSIM-96"),
        ("unknown-repo", "ask.repo.unknown", "UA-SPEC-97"),
        ("missing-m0-bead", "ask.needed_m0_m1.missing_bead", "UA-SUITE-98"),
        ("sibling-edit", "ask.sibling_edit.forbidden", "UA-FSIM-99"),
        ("dangling-ref", "ask.ref.dangling", "UA-FSIM-999"),
        ("tombstone-reused", "ask.id.tombstone_reused", "UA-FSIM-90"),
        (
            "missing-beads-catalog",
            "ask.beads_catalog.unavailable",
            "<beads>",
        ),
    ];
    assert_eq!(expected.len(), PLANTED_DEFECT_KINDS.len());

    for &(kind, expected_rule, expected_row) in expected {
        let (code, stdout, stderr) = run_xtask(&["asks", "--planted", kind, "--json"]);
        assert_eq!(
            code, 8,
            "planted '{kind}' must exit 8; stdout={stdout} stderr={stderr}"
        );
        let doc = parse_json(&stdout).expect("parse planted json");
        let obj = doc.as_object().expect("planted json object");
        assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(
            obj.get("refusal_code").and_then(|v| v.as_str()),
            Some("FDCARE-REF-526")
        );
        assert_eq!(obj.get("rule").and_then(|v| v.as_str()), Some(expected_rule));
        assert_eq!(
            obj.get("row_id").and_then(|v| v.as_str()),
            Some(expected_row)
        );
        assert!(
            obj.get("refusal_fix")
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.is_empty()),
            "planted '{kind}' must include non-empty refusal_fix: {stdout}"
        );
    }
}

#[test]
fn real_xtask_e2e_asks_writes_asks_jsonl_and_replays_byte_identically() {
    assert!(
        registered_script_names().iter().any(|n| n == "asks"),
        "asks script must be registered in xtask e2e"
    );

    let (code, stdout, stderr) = run_xtask(&["e2e", "asks"]);
    assert_eq!(
        code, 0,
        "xtask e2e asks must pass; stdout={stdout} stderr={stderr}"
    );

    let log_path = repo_root().join("target/test-logs/asks.jsonl");
    assert!(
        log_path.is_file(),
        "expected e2e:asks log at {}",
        log_path.display()
    );
    let raw = fs::read_to_string(&log_path).expect("read target/test-logs/asks.jsonl");
    let (steps, summary) = parse_test_log(&raw).expect("parse asks.jsonl");
    assert_eq!(summary.test, "e2e:asks");
    assert_eq!(summary.failed, 0, "log={}", log_path.display());
    assert_eq!(summary.steps, 11, "2 positive + 9 planted steps");
    assert_eq!(summary.passed, 11);
    assert!(steps.iter().all(|s| s.result == StepResult::Pass));

    close_reason_lint("passed: target/test-logs/asks.jsonl")
        .expect("close reason citing target/test-logs/asks.jsonl must pass lint");

    // Verify deterministic byte-identical timing-zeroed replay across isolated log dirs.
    let dir_a = TempDir::new("replay-a");
    let dir_b = TempDir::new("replay-b");
    let dir_a_str = dir_a.path().to_string_lossy().into_owned();
    let dir_b_str = dir_b.path().to_string_lossy().into_owned();

    let (c1, o1, e1) = run_xtask(&["e2e", "asks", "--log-dir", &dir_a_str]);
    assert_eq!(c1, 0, "run 1 failed: {o1} {e1}");
    let (c2, o2, e2) = run_xtask(&["e2e", "asks", "--log-dir", &dir_b_str]);
    assert_eq!(c2, 0, "run 2 failed: {o2} {e2}");

    let raw1 = fs::read_to_string(dir_a.path().join("asks.jsonl")).expect("read log 1");
    let raw2 = fs::read_to_string(dir_b.path().join("asks.jsonl")).expect("read log 2");
    assert_eq!(
        zero_timing_fields(&raw1).expect("zero timing 1"),
        zero_timing_fields(&raw2).expect("zero timing 2"),
        "two runs of e2e:asks must produce byte-identical timing-zeroed JSONL logs"
    );

    let (rc, rout, rerr) = run_xtask(&["e2e", "--replay", "asks", "--log-dir", &dir_a_str]);
    assert_eq!(
        rc, 0,
        "xtask e2e --replay asks must exit 0; stdout={rout} stderr={rerr}"
    );
    assert!(
        rout.contains("ok: replay e2e:asks"),
        "expected ok: replay e2e:asks, got {rout}"
    );
}
