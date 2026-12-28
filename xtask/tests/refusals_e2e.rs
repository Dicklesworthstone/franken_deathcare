//! Real-binary end-to-end tests for `BD-028` (`fdc-program-upi.1.30`, `GATE-REG-01`):
//!
//! - `xtask check-refusals --json` passes both ways across `registries/refusals.toml`,
//!   `robot-docs`, Appendix I (`PA_appendices_HIJ.md`), plan tables (`refusal_catalog.py`),
//!   and the workspace `Refusal` / constant / exit-family scanner with `0` mismatches.
//! - All 10 planted negatives (`row-with-exit`, `bare-none-hint`, `terminal-rule-change`,
//!   `unknown-effect-non-reconcile`, `tombstone-redefined`, `broken-stage-pair`,
//!   `appendix-i-drift`, `unregistered-code`, `wrong-exit-enum`, `wrong-exit-struct`) fail
//!   closed with `FDCARE-REF-526` (exit `8`).
//! - `xtask e2e why` runs `fdcare why <code> --json` over 30 codes spanning all exit families
//!   (`2..=9`), `refusal explain`, tombstone `181`, unknown `999` (`FDCARE-REF-346`), Real lane
//!   (`FDCARE-REF-325`), `robot-docs refusals|exit-codes`, and planted checks, writing
//!   `target/test-logs/why.jsonl`, and `xtask e2e --replay why` reproduces byte-identical
//!   timing-zeroed output.
//! - `gate_records/GATE-REG-01.toml` exists with complete arithmetic and passes
//!   `close_reason_lint`.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::registry::{Milestone, load_refusal_families, load_refusals, parse_toml};
use xtask::e2e::{
    CAS_BLAKE3_PREFIX, CAS_INLINE_THRESHOLD_BYTES, StepRecord, StepResult, parse_json,
    parse_test_log, registered_script_names, store_cas_object, verify_cas_object,
    zero_timing_fields,
};
use xtask::refusals::{
    PLANTED_CASES, WHY_GOLDEN_30_CODES, fdcare_command, resolve_or_build_fdcare_bin,
};
use xtask::workspace::close_reason_lint;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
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
        let path = base.join(format!(
            "fdcare-refusals-e2e-{tag}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir(&path).expect("create exclusive temp dir");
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

fn run_xtask(args: &[&str], fdcare_bin: Option<&Path>) -> (i32, String, String) {
    let mut cmd = Command::new(xtask_bin());
    cmd.current_dir(repo_root()).args(args);
    if let Some(bin) = fdcare_bin {
        cmd.env("FDCARE_BIN", bin);
    }
    let out = cmd.output().expect("spawn xtask binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn real_xtask_check_refusals_passes_and_all_ten_planted_negatives_fail() {
    let (code, stdout, stderr) = run_xtask(&["check-refusals", "--json"], None);
    assert_eq!(
        code, 0,
        "xtask check-refusals failed: stdout={stdout} stderr={stderr}"
    );
    let doc = parse_json(&stdout).expect("parse check-refusals json");
    let obj = doc.as_object().expect("json object");
    assert_eq!(obj.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        obj.get("gate").and_then(|v| v.as_str()),
        Some("GATE-REG-01")
    );
    assert_eq!(obj.get("active_codes").and_then(|v| v.as_i128()), Some(360));
    assert_eq!(
        obj.get("tombstoned_codes").and_then(|v| v.as_i128()),
        Some(4)
    );
    assert_eq!(obj.get("families").and_then(|v| v.as_i128()), Some(71));
    assert_eq!(obj.get("mismatches").and_then(|v| v.as_i128()), Some(0));

    for &case in PLANTED_CASES {
        let (p_code, p_out, p_err) =
            run_xtask(&["check-refusals", "--planted", case, "--json"], None);
        assert_eq!(
            p_code, 8,
            "planted case '{case}' must fail with exit 8; got {p_code} stdout={p_out} stderr={p_err}"
        );
        let p_doc = parse_json(&p_out).expect("parse planted json");
        let p_obj = p_doc.as_object().expect("planted json object");
        assert_eq!(p_obj.get("ok").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(
            p_obj.get("refusal_code").and_then(|v| v.as_str()),
            Some("FDCARE-REF-526")
        );
        assert_eq!(p_obj.get("planted").and_then(|v| v.as_str()), Some(case));
    }
}

fn assert_replay_requires_saved_docs(
    source: &Path,
    log: &str,
    steps: &[StepRecord],
    binary: &Path,
) {
    use std::io::Write;

    let reference = steps
        .iter()
        .find(|step| step.step == "robot-docs-exit-codes")
        .and_then(|step| {
            step.evidence_paths
                .iter()
                .find(|p| p.starts_with(CAS_BLAKE3_PREFIX))
        })
        .expect("the actual exit-code document spills to CAS");
    let mut changed = verify_cas_object(source, reference).expect("read saved document");
    assert!(changed.len() > CAS_INLINE_THRESHOLD_BYTES);
    changed[0] ^= 1;
    let hex = reference.strip_prefix(CAS_BLAKE3_PREFIX).expect("digest");
    for damage in [false, true] {
        let tmp = TempDir::new("why-incomplete");
        let path = tmp.path().join("why.jsonl");
        fs::File::create_new(&path)
            .and_then(|mut f| f.write_all(log.as_bytes()))
            .expect("copy log");
        for other in steps.iter().flat_map(|step| &step.evidence_paths) {
            if other.starts_with(CAS_BLAKE3_PREFIX) && other != reference {
                let bytes = verify_cas_object(source, other).expect("other payload");
                let (copy, _) = store_cas_object(tmp.path(), &bytes).expect("copy payload");
                assert_eq!(&copy, other);
            }
        }
        let file = tmp.path().join("cas/blake3").join(&hex[..2]).join(hex);
        if damage {
            fs::create_dir_all(file.parent().expect("shard")).expect("create shard");
            fs::File::create_new(&file)
                .and_then(|mut f| f.write_all(&changed))
                .expect("plant changed bytes in isolated copy");
        }
        let (code, out, err) = run_xtask(
            &[
                "e2e",
                "--replay",
                "why",
                "--log-dir",
                &tmp.path().to_string_lossy(),
            ],
            Some(binary),
        );
        assert_eq!(code, 8, "{out} {err}");
        assert!(
            err.contains("cannot verify CAS evidence for robot-docs-exit-codes"),
            "{err}"
        );
        assert_eq!(fs::read_to_string(path).expect("original log"), log);
        if damage {
            assert!(err.contains("digest mismatch"), "{err}");
            assert_eq!(fs::read(file).expect("unchanged damage"), changed);
        } else {
            assert!(!file.exists(), "a missing original must stay missing");
        }
    }
}

#[test]
fn real_e2e_why_30_code_golden_and_deterministic_replay_and_gate_record() {
    let root = repo_root();
    assert!(
        registered_script_names().iter().any(|n| n == "why"),
        "e2e:why must be registered"
    );

    let fdcare_bin = resolve_or_build_fdcare_bin(&root).expect("build fdcare binary");

    // 1. Independently verify live `fdcare why <code> --json` for all 30 golden codes against
    //    on-disk `registries/refusals.toml` and `registries/refusal_families.toml`.
    let ref_doc = parse_toml(
        &fs::read_to_string(root.join("registries/refusals.toml")).expect("read refusals"),
    )
    .expect("parse refusals");
    let fam_doc = parse_toml(
        &fs::read_to_string(root.join("registries/refusal_families.toml")).expect("read families"),
    )
    .expect("parse families");
    let fam_exits: BTreeMap<String, u8> = load_refusal_families(&fam_doc, Milestone::M0)
        .expect("load families")
        .into_iter()
        .map(|f| (f.id, f.exit))
        .collect();
    let active_rows: BTreeMap<u16, _> = load_refusals(&ref_doc, Milestone::M0)
        .expect("load refusals")
        .into_iter()
        .map(|r| (r.code, r))
        .collect();

    for code in WHY_GOLDEN_30_CODES {
        let out = fdcare_command(&fdcare_bin)
            .args(["why", &code.to_string(), "--json"])
            .output()
            .expect("run fdcare why");
        assert!(
            out.status.success(),
            "fdcare why {code} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed =
            parse_json(String::from_utf8_lossy(&out.stdout).trim()).expect("parse why json");
        let env_obj = parsed.as_object().expect("FMT-ENV-1 envelope object");
        assert_eq!(env_obj.get("v").and_then(|v| v.as_str()), Some("1.0"));
        assert_eq!(env_obj.get("verb").and_then(|v| v.as_str()), Some("why"));
        assert_eq!(env_obj.get("status").and_then(|v| v.as_str()), Some("ok"));
        assert_eq!(env_obj.get("exit").and_then(|v| v.as_i128()), Some(0));
        let flags_obj = env_obj
            .get("flags")
            .and_then(|v| v.as_object())
            .expect("12 §S12 flags");
        assert_eq!(flags_obj.len(), 12);
        assert!(flags_obj.values().all(|v| v.as_bool() == Some(false)));
        let obj = env_obj
            .get("data")
            .and_then(|v| v.as_object())
            .and_then(|d| d.get("why"))
            .and_then(|v| v.as_object())
            .expect("data.why object");
        let row = active_rows
            .get(&code)
            .expect("code in on-disk refusals.toml");
        let expected_exit = fam_exits[&row.family];
        assert_eq!(
            obj.get("id").and_then(|v| v.as_str()),
            Some(row.id.as_str())
        );
        assert_eq!(
            obj.get("name").and_then(|v| v.as_str()),
            Some(row.name.as_str())
        );
        assert_eq!(
            obj.get("family").and_then(|v| v.as_str()),
            Some(row.family.as_str())
        );
        assert_eq!(
            obj.get("exit").and_then(|v| v.as_str()),
            Some(expected_exit.to_string().as_str())
        );
        assert_eq!(
            obj.get("fix_hint").and_then(|v| v.as_str()),
            Some(row.fix_hint.as_str())
        );
    }

    // 2. Run `xtask e2e why` into both an isolated temp dir (for replay check) and the real
    //    `target/test-logs/why.jsonl` path so the canonical log is produced and verified.
    let tmp = TempDir::new("why-replay");
    let log_dir_str = tmp.path().display().to_string();
    let (e2e_code, e2e_out, e2e_err) = run_xtask(
        &["e2e", "why", "--log-dir", &log_dir_str],
        Some(&fdcare_bin),
    );
    let log_file = tmp.path().join("why.jsonl");
    assert_eq!(
        e2e_code,
        0,
        "xtask e2e why failed (log: {}): stdout={e2e_out} stderr={e2e_err}",
        log_file.display()
    );
    let raw_log_1 = fs::read_to_string(&log_file).expect("read why.jsonl");
    let (steps_1, summary_1) = parse_test_log(&raw_log_1).expect("parse why.jsonl");
    assert_eq!(summary_1.failed, 0);
    assert_eq!(steps_1.len(), 40);
    assert!(steps_1.iter().all(|s| s.result == StepResult::Pass));
    assert_replay_requires_saved_docs(tmp.path(), &raw_log_1, &steps_1, &fdcare_bin);

    // Replay parity: timing-zeroed logs must be byte-identical.
    let (rep_code, rep_out, rep_err) = run_xtask(
        &["e2e", "--replay", "why", "--log-dir", &log_dir_str],
        Some(&fdcare_bin),
    );
    assert_eq!(
        rep_code,
        0,
        "xtask e2e --replay why failed (log: {}): stdout={rep_out} stderr={rep_err}",
        log_file.display()
    );
    let raw_log_2 = fs::read_to_string(&log_file).expect("read replayed why.jsonl");
    assert_eq!(
        zero_timing_fields(&raw_log_1).expect("zero log 1"),
        zero_timing_fields(&raw_log_2).expect("zero log 2"),
        "e2e:why replay diverged (log: {})",
        log_file.display()
    );

    // Also run into canonical `target/test-logs/why.jsonl`.
    let (canon_code, canon_out, canon_err) = run_xtask(&["e2e", "why"], Some(&fdcare_bin));
    let canon_log = root.join("target/test-logs/why.jsonl");
    assert_eq!(
        canon_code,
        0,
        "canonical xtask e2e why failed (log: {}): stdout={canon_out} stderr={canon_err}",
        canon_log.display()
    );
    assert!(canon_log.is_file(), "target/test-logs/why.jsonl must exist");

    // 3. Verify `gate_records/GATE-REG-01.toml` and `close_reason_lint`.
    let gate_path = root.join("gate_records/GATE-REG-01.toml");
    let gate_raw = fs::read_to_string(&gate_path).expect("read gate_records/GATE-REG-01.toml");
    let gate_doc = parse_toml(&gate_raw).expect("parse GATE-REG-01.toml");
    let gate_tbl = gate_doc
        .get("gate")
        .and_then(|v| v.as_table())
        .expect("[gate] table");
    assert_eq!(
        gate_tbl.get("id").and_then(|v| v.as_str()),
        Some("GATE-REG-01")
    );
    assert_eq!(
        gate_tbl.get("effect").and_then(|v| v.as_str()),
        Some("Blocks")
    );
    assert_eq!(
        gate_tbl.get("outcome").and_then(|v| v.as_str()),
        Some("Passed")
    );
    assert_eq!(
        gate_tbl.get("log_path").and_then(|v| v.as_str()),
        Some("target/test-logs/why.jsonl")
    );
    close_reason_lint(
        "GATE-REG-01 passed both ways (0 mismatches across 360 active codes, 4 tombstones, 71 families); record: gate_records/GATE-REG-01.toml; log: target/test-logs/why.jsonl",
    )
    .expect("close_reason_lint must accept GATE-REG-01 record and why.jsonl log");
}
