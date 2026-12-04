//! Real-binary integration tests for `xtask check-closure --verify-receipt` (`FMT-CLOSURE-1`,
//! `BD-225`, plan §29.5, App. H.24, `ADR-SUB-08`).
//!
//! Exercises the compiled `xtask` binary against live `registries/airlocks.toml`:
//! - Valid `FMT-CLOSURE-1` receipt matching `airlock-fdcare-ingest` passes with `--check-airlock`
//!   and `--expected-output` (exit `0`).
//! - Output mismatch and dirty rebuild (`clean_dir = false`) refuse `FDCARE-REF-529` (exit `8`,
//!   fix `"archive the gap"`).
//! - Short P-9 git commit refuses `FDCARE-REF-513` (exit `6`).
//! - Airlock closure/sibling drift refuses `FDCARE-REF-514` (exit `8`); unknown row refuses `524`.
//! - `N−1` (`FMT-CLOSURE-0`) is refused without `--allow-n-minus-1` and accepted with it.
//! - Unknown/conflicting flags exit `2`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};
use xtask::stack::{ClosureReceipt, RebuildAttestation, RetrievalReceipt, SiblingTreeDigest};

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
}

fn run_xtask(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("spawn xtask binary");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cli_check_closure_verify_receipt_end_to_end() {
    let root = repo_root();
    let scratch = TempDir(
        std::env::temp_dir().join(format!("fdcare-closure-receipt-e2e-{}", std::process::id())),
    );
    let _ = fs::remove_dir_all(&scratch.0);
    fs::create_dir_all(&scratch.0).expect("mkdir scratch");

    let airlocks_raw =
        fs::read_to_string(root.join("registries/airlocks.toml")).expect("read airlocks.toml");
    let doc = parse_toml(&airlocks_raw).expect("parse airlocks.toml");
    let row = doc
        .root
        .get("airlock")
        .and_then(TomlValue::as_array)
        .and_then(|a| a.first())
        .and_then(TomlValue::as_table)
        .expect("first [[airlock]] row");
    let closure_hex = row.get("closure").and_then(TomlValue::as_str).expect("closure");
    let binary_hex = row.get("binary").and_then(TomlValue::as_str).expect("binary");
    let sib = row
        .get("sibling_trees")
        .and_then(TomlValue::as_array)
        .and_then(|a| a.first())
        .and_then(TomlValue::as_table)
        .expect("first sibling");
    let sib_path = sib.get("path").and_then(TomlValue::as_str).expect("sib path");
    let sib_digest = sib.get("digest").and_then(TomlValue::as_str).expect("sib digest");

    let binary = Digest32::from_hex(binary_hex).expect("binary digest");
    let receipt = ClosureReceipt {
        row: "airlock-fdcare-ingest".to_owned(),
        source_tree: Digest32::from_hex(closure_hex).expect("closure digest"),
        dependency_closure: Digest32::blake3(b"fdcare:e2e:deps"),
        command_env: Digest32::blake3(b"fdcare:e2e:env"),
        output: binary,
        sibling_trees: vec![SiblingTreeDigest {
            name: sib_path.to_owned(),
            blake3: Digest32::from_hex(sib_digest).expect("sib digest32"),
        }],
        retrieval: RetrievalReceipt {
            origin: "https://github.com/Dicklesworthstone/franken_deathcare.git".to_owned(),
            commit: "78bc8a7ab24cda174cba41a85d4386e962851d6d".to_owned(),
            retrieved_by: "e2e-closure-verifier".to_owned(),
            retrieved_at: "2026-12-04T08:00:00Z".to_owned(),
            remote_fetchable: true,
            archive_blake3: Digest32::blake3(b"fdcare:e2e:archive"),
        },
        rebuilt_on: RebuildAttestation {
            host: "vmi1152480".to_owned(),
            os_arch: "x86_64-unknown-linux-gnu".to_owned(),
            rebuilt_at: "2026-12-04T08:05:00Z".to_owned(),
            clean_dir: true,
            output_blake3: binary,
        },
    };

    let valid_path = scratch.0.join("airlock.closure.toml");
    fs::write(&valid_path, receipt.to_canonical_toml()).expect("write valid receipt");
    let valid_s = valid_path.to_string_lossy().into_owned();

    // 1. Clean V1 receipt matching live registries/airlocks.toml exits 0.
    let (code, stdout, stderr) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &valid_s,
        "--expected-output",
        binary_hex,
        "--check-airlock",
        "--json",
    ]);
    assert_eq!(code, 0, "stdout={stdout} stderr={stderr}");
    assert!(stdout.contains("\"ok\":true"), "{stdout}");
    assert!(stdout.contains("\"row\":\"airlock-fdcare-ingest\""), "{stdout}");
    assert!(stdout.contains("\"airlock_row_verified\":true"), "{stdout}");
    assert!(stdout.contains("\"expected_output_verified\":true"), "{stdout}");

    // 2. Dirty rebuild refuses FDCARE-REF-529 (exit 8, fix "archive the gap").
    let dirty_path = scratch.0.join("dirty.closure.toml");
    fs::write(
        &dirty_path,
        receipt.to_canonical_toml().replace("clean_dir = true", "clean_dir = false"),
    )
    .expect("write dirty");
    let (c_dirty, out_dirty, err_dirty) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &dirty_path.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(c_dirty, 8);
    assert!(out_dirty.contains("FDCARE-REF-529"), "{out_dirty}");
    assert!(err_dirty.contains("archive the gap"), "{err_dirty}");

    // 3. Unknown airlock row refuses FDCARE-REF-524 (exit 8).
    let mut unknown_row = receipt.clone();
    unknown_row.row = "airlock-unadmitted-bin".to_owned();
    let unk_path = scratch.0.join("unknown_row.closure.toml");
    fs::write(&unk_path, unknown_row.to_canonical_toml()).expect("write unknown row");
    let (c_524, out_524, _) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &unk_path.to_string_lossy(),
        "--check-airlock",
        "--json",
    ]);
    assert_eq!(c_524, 8);
    assert!(out_524.contains("FDCARE-REF-524"), "{out_524}");

    // 4. Short P-9 commit refuses FDCARE-REF-513 (exit 6).
    let short_path = scratch.0.join("short_commit.closure.toml");
    fs::write(
        &short_path,
        receipt
            .to_canonical_toml()
            .replace("78bc8a7ab24cda174cba41a85d4386e962851d6d", "78bc8a7"),
    )
    .expect("write short commit");
    let (c_513, out_513, _) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &short_path.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(c_513, 6);
    assert!(out_513.contains("FDCARE-REF-513"), "{out_513}");

    // 5. Airlock closure & binary drift refuse FDCARE-REF-514 (exit 8, fix "rebuild at the pin").
    let mut drifted_closure = receipt.clone();
    drifted_closure.source_tree = Digest32::blake3(b"fdcare:e2e:drifted-closure");
    let drift_path = scratch.0.join("drifted_closure.closure.toml");
    fs::write(&drift_path, drifted_closure.to_canonical_toml()).expect("write drifted closure");
    let (c_514, out_514, err_514) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &drift_path.to_string_lossy(),
        "--check-airlock",
        "--json",
    ]);
    assert_eq!(c_514, 8);
    assert!(out_514.contains("FDCARE-REF-514"), "{out_514}");
    assert!(err_514.contains("rebuild at the pin"), "{err_514}");

    let mut drifted_bin = receipt.clone();
    let other_bin = Digest32::blake3(b"fdcare:e2e:drifted-binary");
    drifted_bin.output = other_bin;
    drifted_bin.rebuilt_on.output_blake3 = other_bin;
    let drift_bin_path = scratch.0.join("drifted_bin.closure.toml");
    fs::write(&drift_bin_path, drifted_bin.to_canonical_toml()).expect("write drifted bin");
    let (c_514b, out_514b, err_514b) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &drift_bin_path.to_string_lossy(),
        "--check-airlock",
        "--json",
    ]);
    assert_eq!(c_514b, 8);
    assert!(out_514b.contains("FDCARE-REF-514"), "{out_514b}");
    assert!(err_514b.contains("rebuild at the pin"), "{err_514b}");

    // 6. N-1 (FMT-CLOSURE-0) refused without --allow-n-minus-1, accepted with it.
    let v0_path = scratch.0.join("v0.closure.toml");
    fs::write(&v0_path, receipt.to_v0_toml_for_compat_test()).expect("write v0 receipt");
    let (c_v0_deny, out_v0_deny, _) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &v0_path.to_string_lossy(),
        "--json",
    ]);
    assert_eq!(c_v0_deny, 8);
    assert!(out_v0_deny.contains("FDCARE-REF-526"), "{out_v0_deny}");
    let (c_v0_ok, out_v0_ok, err_v0_ok) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &v0_path.to_string_lossy(),
        "--allow-n-minus-1",
        "--check-airlock",
        "--json",
    ]);
    assert_eq!(c_v0_ok, 0, "stdout={out_v0_ok} stderr={err_v0_ok}");
    assert!(out_v0_ok.contains("\"wire_version\":\"v0\""), "{out_v0_ok}");
    assert!(out_v0_ok.contains("\"airlock_row_verified\":true"), "{out_v0_ok}");

    // 7. Conflicting flag combination exits 2.
    let (c_conf, _, err_conf) = run_xtask(&[
        "check-closure",
        "--verify-receipt",
        &valid_s,
        "--write-record",
    ]);
    assert_eq!(c_conf, 2);
    assert!(err_conf.contains("cannot be combined"), "{err_conf}");
}
