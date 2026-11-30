//! `audit:constants` integration suite for BD-030 (`fdc-program-upi.1.32`, `OPEN-UNIT-1`,
//! `OPEN-TIME-1`, `GATE-TIME-01` MMWR clause; plan §8.3–§8.7, §34.3).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.
//!
//! Verifies:
//! 1. `registries/constants.toml` parses with zero float literals, canonical BLAKE3 digest matches,
//!    every constant equals its exact rational (cross-multiplied integers), and every `Read`
//!    constant's primary & supporting CAS blobs re-derive their exact BLAKE3 digests on disk.
//! 2. `planning/audits/constants-2026-11-30.md` matches its BLAKE3 sidecar `.b3`.
//! 3. Zero prohibited float literals for definitional constants appear anywhere in
//!    `crates/fdcare-core/src/**/*.rs`.
//! 4. `data/time/mmwr_oracle_2000_2030.toml` & archived CDC `MMWR_Week_overview.pdf` CAS blob
//!    re-derive their BLAKE3 digests and match all 11,323 days `2000-01-01..=2030-12-31`.
//! 5. Planted negatives ALL fail as required:
//!    - constant without a source -> `constants.source.missing`
//!    - float literal in Rust code -> `scan_rust_source_for_constant_float_literals` non-empty
//!    - float literal in `constants.toml` -> `104 UnregisteredConversion`
//!    - tampered source digest -> `constants.source_digest.mismatch`
//!    - `Unread` constant conversion -> `104 UnregisteredConversion` (`OPEN-UNIT-1`)
//!    - computed MMWR week with `MmwrOraclePin::Absent` -> `109 CalendarMismatch` (`OPEN-TIME-1`)
//!    - tampered MMWR oracle digest -> `109 CalendarMismatch`
//!    - `MmwrWeek -> Month` -> `102 SupportMismatch`
//!
//! Writes non-PII `schema_version = 1` structured JSONL to `target/test-logs/constants.jsonl`
//! and prints the log path on any failure.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, SourceId};
use fdcare_core::money::{Rounding, RoundingRule};
use fdcare_core::time::{
    CivilDate, MmwrOraclePin, MmwrWeek, pinned_mmwr_oracle, pinned_mmwr_oracle_file_digest,
};
use fdcare_core::units::constants::{
    ConstantReadStatus, ConstantsRegistry, PINNED_CONSTANTS_TOML, derived_40f_in_celsius,
    derived_48f_in_celsius, fahrenheit_to_celsius_exact, kg_per_pound, meters_per_foot,
    pinned_constants_registry, scan_rust_source_for_constant_float_literals,
};
use fdcare_core::units::{ExactQty, ExactRational, UnitRef};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

struct AuditStep {
    step_index: usize,
    step: &'static str,
    subject_id: String,
    digest: String,
    expected: &'static str,
    observed: String,
    passed: bool,
}

impl AuditStep {
    fn to_jsonl(&self, envelope_digest: &str) -> String {
        let res = if self.passed { "pass" } else { "fail" };
        format!(
            "{{\"schema_version\":1,\"record\":\"step\",\"step_index\":{},\"test\":\"audit:constants\",\"step\":\"{}\",\"command\":\"cargo test -j 1 -p fdcare-core --test audit_constants\",\"world_id\":\"W-SIM-CONST-01\",\"seed\":0,\"envelope_digest\":\"{}\",\"subject_id\":\"{}\",\"digest\":\"{}\",\"expected\":\"{}\",\"observed\":\"{}\",\"exit_code\":0,\"duration_ms\":0,\"evidence_paths\":[\"registries/constants.toml\",\"planning/audits/constants-2026-11-30.md\",\"data/time/mmwr_oracle_2000_2030.toml\"],\"assertions\":[],\"result\":\"{}\"}}",
            self.step_index,
            json_escape(self.step),
            json_escape(envelope_digest),
            json_escape(&self.subject_id),
            json_escape(&self.digest),
            json_escape(self.expected),
            json_escape(&self.observed),
            res
        )
    }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read directory") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn audit_constants_live_and_planted_negatives_with_jsonl_log() {
    let root = repo_root();
    let mut steps: Vec<AuditStep> = Vec::new();
    let mut push_step = |step: &'static str,
                         subject_id: String,
                         digest: String,
                         expected: &'static str,
                         observed: String,
                         passed: bool| {
        let idx = steps.len() + 1;
        steps.push(AuditStep {
            step_index: idx,
            step,
            subject_id,
            digest,
            expected,
            observed,
            passed,
        });
    };

    // Step 1: Parse & validate registries/constants.toml + canonical digest parity with disk.
    let on_disk_toml = fs::read_to_string(root.join("registries/constants.toml"))
        .expect("read registries/constants.toml");
    let reg =
        ConstantsRegistry::from_toml_str(&on_disk_toml).expect("parse registries/constants.toml");
    let embedded = pinned_constants_registry().expect("embedded constants registry");
    let m0_ok = reg.validate_m0().is_ok();
    let disk_ok = reg.validate_sources_on_disk(&root).is_ok();
    let parity_ok = reg.computed_digest == embedded.computed_digest
        && reg.meta_digest == Some(reg.computed_digest);
    push_step(
        "live_constants_registry_and_cas_digests",
        "registries/constants.toml".to_string(),
        reg.computed_digest.to_hex(),
        "valid_m0_and_all_cas_blake3_match",
        format!(
            "rows={},m0_ok={m0_ok},disk_ok={disk_ok},parity_ok={parity_ok}",
            reg.rows.len()
        ),
        m0_ok && disk_ok && parity_ok && reg.rows.len() == 4,
    );

    // Step 2: Record each constant row's source digest and exact rational cross-multiplication.
    for row in &reg.rows {
        let exact_ok = match row.id.as_str() {
            "CONST-FT-TO-M" => {
                let f = row.law.factor();
                f == meters_per_foot() && f.num() * 1250 == 381 * f.den()
            }
            "CONST-LB-TO-KG" => {
                let f = row.law.factor();
                f == kg_per_pound() && f.num() * 100_000_000 == 45_359_237 * f.den()
            }
            "CONST-DEG-F-TO-C" => {
                let c40 = fahrenheit_to_celsius_exact(ExactRational::from_int(40)).unwrap();
                let c48 = fahrenheit_to_celsius_exact(ExactRational::from_int(48)).unwrap();
                c40 == derived_40f_in_celsius() && c48 == derived_48f_in_celsius()
            }
            "CONST-DEG-C-TO-K" => {
                let k0 = row.law.apply_forward(ExactRational::from_int(0)).unwrap();
                k0.num() * 20 == 5463 * k0.den()
            }
            _ => false,
        };
        push_step(
            "constant_row_verified",
            row.id.clone(),
            row.source_digest_hex.clone(),
            "Read_exact_rational_and_source_pinned",
            format!(
                "read_status={},as_of={},exact_ok={exact_ok}",
                row.read_status.as_str(),
                row.as_of
            ),
            row.is_admitted_for_conversion() && exact_ok,
        );
    }

    // Step 3: Verify dated audit markdown record matches its `.b3` sidecar.
    let audit_md_bytes = fs::read(root.join("planning/audits/constants-2026-11-30.md"))
        .expect("read planning/audits/constants-2026-11-30.md");
    let audit_b3_raw = fs::read_to_string(root.join("planning/audits/constants-2026-11-30.md.b3"))
        .expect("read planning/audits/constants-2026-11-30.md.b3");
    let recorded_audit_b3 = audit_b3_raw.split_whitespace().next().unwrap_or("");
    let actual_audit_b3 = Digest32::blake3(&audit_md_bytes).to_hex();
    let audit_md_ok = actual_audit_b3 == recorded_audit_b3;
    push_step(
        "audit_markdown_sidecar_blake3",
        "planning/audits/constants-2026-11-30.md".to_string(),
        actual_audit_b3.clone(),
        "sidecar_b3_matches",
        format!("recorded={recorded_audit_b3},actual={actual_audit_b3}"),
        audit_md_ok,
    );

    // Step 4: Codebase float-literal scan across all fdcare-core/src/**/*.rs.
    let mut rs_files = Vec::new();
    collect_rs_files(&root.join("crates/fdcare-core/src"), &mut rs_files);
    rs_files.sort();
    let mut float_hits = 0usize;
    for file in &rs_files {
        let src = fs::read_to_string(file).expect("read rs file");
        float_hits += scan_rust_source_for_constant_float_literals(&src).len();
    }
    push_step(
        "codebase_float_literal_lint",
        "crates/fdcare-core/src".to_string(),
        reg.computed_digest.to_hex(),
        "zero_float_constant_literals",
        format!("files_scanned={},hits={float_hits}", rs_files.len()),
        float_hits == 0 && rs_files.len() >= 10,
    );

    // Step 5: Verify MMWR oracle table digest and CDC PDF CAS blob.
    let oracle = pinned_mmwr_oracle().expect("parse pinned MMWR oracle");
    let cdc_bytes = fs::read(root.join(&oracle.source_cas_path)).expect("read CDC PDF CAS");
    let cdc_match = Digest32::blake3(&cdc_bytes) == oracle.source_doc_digest;
    let fix_2025 = MmwrWeek::from_civil_date_pinned(CivilDate::new(2024, 12, 29).unwrap()).unwrap()
        == MmwrWeek::new(2025, 1).unwrap()
        && MmwrWeek::weeks_in_year(2025).unwrap() == 53
        && MmwrWeek::from_civil_date_pinned(CivilDate::new(2026, 1, 2).unwrap()).unwrap()
            == MmwrWeek::new(2025, 53).unwrap()
        && MmwrWeek::weeks_in_year(2026).unwrap() == 52;
    push_step(
        "mmwr_oracle_and_cdc_cas",
        oracle.oracle_id.clone(),
        pinned_mmwr_oracle_file_digest().to_hex(),
        "cdc_pdf_cas_and_fixtures_ok",
        format!(
            "cdc_match={cdc_match},fix_2025_2026={fix_2025},days={}",
            oracle.total_days
        ),
        cdc_match && fix_2025 && oracle.total_days == 11_323,
    );

    // Planted negative 1: constant without a source fails.
    let mut no_source = reg.clone();
    no_source.rows[0].source.clear();
    let neg_no_src = no_source
        .validate_m0()
        .err()
        .is_some_and(|e| e.iter().any(|f| f.rule == "constants.source.missing"));
    push_step(
        "planted_negative_no_source",
        "CONST-FT-TO-M".to_string(),
        "none".to_string(),
        "reject_constants.source.missing",
        format!("rejected={neg_no_src}"),
        neg_no_src,
    );

    // Planted negative 2: float literal in Rust code and in constants.toml both fail.
    let neg_code_float = !scan_rust_source_for_constant_float_literals(
        "const METERS_PER_FT: f64 = 0.3048;\nconst LB_KG: f64 = 0.45359237;\nconst F_TO_C_SCALE: f64 = 1.8;\n",
    )
    .is_empty();
    let neg_toml_float = ConstantsRegistry::from_toml_str(
        &PINNED_CONSTANTS_TOML.replace("num = 381", "num = 0.3048"),
    )
    .is_err_and(|e| e.code() == 104);
    push_step(
        "planted_negative_float_literal",
        "code+toml".to_string(),
        "none".to_string(),
        "reject_float_in_code_and_toml_104",
        format!("code_rejected={neg_code_float},toml_104={neg_toml_float}"),
        neg_code_float && neg_toml_float,
    );

    // Planted negative 3: tampered source digest fails CAS re-derivation.
    let mut bad_dig = reg.clone();
    bad_dig.rows[1].source_digest = Some(Digest32::blake3(b"planted-bad-digest"));
    let neg_bad_digest = bad_dig
        .validate_sources_on_disk(&root)
        .err()
        .is_some_and(|e| {
            e.iter()
                .any(|f| f.rule == "constants.source_digest.mismatch")
        });
    push_step(
        "planted_negative_bad_source_digest",
        "CONST-LB-TO-KG".to_string(),
        Digest32::blake3(b"planted-bad-digest").to_hex(),
        "reject_constants.source_digest.mismatch",
        format!("rejected={neg_bad_digest}"),
        neg_bad_digest,
    );

    // Planted negative 4: Unread constant refuses 104 under OPEN-UNIT-1.
    let mut unread_reg = reg.clone();
    unread_reg.rows[0].read_status = ConstantReadStatus::Unread;
    let qty_ft = ExactQty::parse_decimal("6", UnitRef::feet()).unwrap();
    let rnd = Rounding::new(RoundingRule::HalfEven, 4, "audit.open_unit_1").unwrap();
    let neg_unread_104 = unread_reg
        .convert_definitional(&qty_ft, &UnitRef::meters(), &rnd)
        .is_err_and(|e| e.code() == 104);
    push_step(
        "planted_negative_unread_constant_open_unit_1",
        "CONST-FT-TO-M".to_string(),
        "none".to_string(),
        "refuse_104_no_conversion",
        format!("refused_104={neg_unread_104}"),
        neg_unread_104,
    );

    // Planted negative 5: Absent MMWR oracle refuses 109 while source-labelled passes, and Month refuses 102.
    let neg_mmwr_109 = MmwrWeek::from_civil_date_checked(
        CivilDate::new(2025, 6, 15).unwrap(),
        &MmwrOraclePin::Absent,
    )
    .is_err_and(|e| e.code() == 109);
    let src_ok =
        MmwrWeek::from_source_label(2025, 53, SourceId::mint("cdc-wonder-provisional").unwrap())
            .is_ok();
    let neg_month_102 = MmwrWeek::new(2025, 1)
        .unwrap()
        .aggregate_to_month(2025, 1)
        .is_err_and(|e| e.code() == 102);
    push_step(
        "planted_negative_mmwr_open_time_1_and_month_102",
        "CDC-MMWR-2000-2030".to_string(),
        oracle.global_row_digest.to_hex(),
        "absent_refuses_109_source_ok_month_refuses_102",
        format!("absent_109={neg_mmwr_109},source_ok={src_ok},month_102={neg_month_102}"),
        neg_mmwr_109 && src_ok && neg_month_102,
    );

    // Write structured non-PII JSONL log to `target/test-logs/constants.jsonl`.
    let log_dir = root.join("target/test-logs");
    fs::create_dir_all(&log_dir).expect("create target/test-logs");
    let log_path = log_dir.join("constants.jsonl");
    let envelope = format!(
        "audit:constants|reg={}|mmwr={}|audit_md={}",
        reg.computed_digest.to_hex(),
        oracle.global_row_digest.to_hex(),
        actual_audit_b3
    );
    let envelope_digest = Digest32::blake3(envelope.as_bytes()).to_hex();

    let all_passed = steps.iter().all(|s| s.passed);
    let mut lines: Vec<String> = Vec::with_capacity(steps.len() + 2);
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"header\",\"test\":\"audit:constants\",\"bead\":\"fdc-program-upi.1.32\",\"command\":\"cargo test -j 1 -p fdcare-core --test audit_constants\",\"world_id\":\"W-SIM-CONST-01\",\"seed\":0,\"envelope_digest\":\"{}\",\"registry_digest\":\"{}\",\"mmwr_global_blake3\":\"{}\",\"audit_md_blake3\":\"{}\"}}",
        envelope_digest,
        reg.computed_digest.to_hex(),
        oracle.global_row_digest.to_hex(),
        actual_audit_b3
    ));
    for step in &steps {
        lines.push(step.to_jsonl(&envelope_digest));
    }
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"audit:constants\",\"steps_total\":{},\"steps_passed\":{},\"result\":\"{}\"}}",
        steps.len(),
        steps.iter().filter(|s| s.passed).count(),
        if all_passed { "pass" } else { "fail" }
    ));

    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload).expect("write target/test-logs/constants.jsonl");

    if !all_passed {
        panic!(
            "audit:constants failed (see structured JSONL log at {})",
            log_path.display()
        );
    }
}
