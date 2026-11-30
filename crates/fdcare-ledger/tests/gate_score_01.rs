//! Integration & gate verification suite `GATE-SCORE-01`
//! (plan §10.6–§10.8, §34.3, App. D.16; `BD-219`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies, zero floats.
//!
//! Verifies:
//! 1. `clipping_counterexample` fixture (`true p = 0.0001`, `floor = 0.01`): reporting `q = 0`
//!    scores `0.000460517` against truth's `0.000560512` (proving post-resolution clipping on
//!    unrestricted forecasts is improper), while the real scorer refuses BOTH `q = 0` and
//!    `q = 0.0001` before resolution with `FDCARE-REF-228` (`ScoreOutsideLossSpan`, exit `3`,
//!    fix `"declare a covering span, or an admissible domain, before resolution"`).
//! 2. Binary and multi-outcome KATs separating `P(event)` from `P(observed outcome)`, plus exact
//!    rational CRPS, IS_0.2 = 23, WIS = 2.867, randomized PIT, and KA-DC-50 decision value.
//! 3. No clip after resolution: post-resolution clamping/clipping/saturation is refused with
//!    `228` (exit `3`), and valid resolved values pass through `verify_unclipped_post_resolution`
//!    unchanged.
//! 4. Appendix D.16 (`planning/plan_parts/PA_appendices_ABCDG.md`) regenerates **byte-identical**
//!    directly from §10.6's pure integer/fixed-point/rational scorers.
//! 5. Selection fixture (`ADR-FCST-10`, `229 SkillClaimWording`): a synthetic author winning only
//!    above the suppression threshold earns only `"on eligible public cells"` wording, never an
//!    all-county statement, and both worst-case all-county bounds and conditional wording persist
//!    when every author shares one identical void mask.
//! 6. Source lint: production code in `crates/fdcare-ledger/src/score.rs` uses zero `f32`/`f64`,
//!    zero `.clamp(`, zero `.saturating_`, zero `asupersync`, and zero `unsafe`.
//! 7. Writes non-PII JSONL audit trace to `target/test-logs/score-01.jsonl` (printing log path on
//!    failure) and validates `gate_records/GATE-SCORE-01.toml`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, ForecastId};
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::units::ExactRational;
use fdcare_ledger::forecast::{LossSpan, Ratio};
use fdcare_ledger::score::{
    AdmissibleDomain, CellPublicStatus, CentralInterval, SelectionSlotRecord, VecScoreTraceSink,
    audit_selection_cohort, compute_randomized_pit_exact,
    evaluate_clipping_counterexample_witness, evaluate_decision_value_ka_dc_50,
    evaluate_shared_void_mask_cohort, format_fixed_9, format_rational_fixed,
    refuse_post_resolution_clipped_log_score, render_appendix_d16_markdown,
    score_crps_empirical_exact, score_interval_exact, score_registered_event, score_wis_exact,
    validate_selection_skill_statement, verify_unclipped_post_resolution,
    RegisteredEventForecast,
};

fn fid(name: &str) -> ForecastId {
    ForecastId::mint(name).expect("valid forecast id slug")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

fn extract_appendix_d16_from_plan(plan_md: &str) -> String {
    let start_marker = "### D.16 Forecast scores:";
    let end_marker = "\n### D.17 ";
    let start = plan_md
        .find(start_marker)
        .expect("Appendix D.16 heading must exist in PA_appendices_ABCDG.md");
    let rest = &plan_md[start..];
    let end = rest
        .find(end_marker)
        .expect("Appendix D.17 heading must follow D.16 in PA_appendices_ABCDG.md");
    rest[..end].to_owned()
}

#[test]
fn gate_score_01_e2e_domain_counterexample_d16_and_selection() {
    let root = repo_root();
    let log_dir = root.join("target").join("test-logs");
    fs::create_dir_all(&log_dir).expect("create target/test-logs");
    let log_path = log_dir.join("score-01.jsonl");
    let log_display = log_path.display().to_string();

    let mut sink = VecScoreTraceSink::new();

    // 1. Clipping counterexample fixture (`0.000460517` vs `0.000560512`, both unrestricted refused 228).
    let clip = evaluate_clipping_counterexample_witness(&mut sink)
        .unwrap_or_else(|e| panic!("clipping_counterexample failed ({log_display}): {e}"));
    assert_eq!(clip.lie_q0_expected_loss_nanos, 460_517, "log: {log_display}");
    assert_eq!(clip.truth_expected_loss_nanos, 560_512, "log: {log_display}");
    assert_eq!(clip.lie_q0_formatted, "0.000460517", "log: {log_display}");
    assert_eq!(clip.truth_formatted, "0.000560512", "log: {log_display}");
    assert!(clip.lie_strictly_beats_truth, "q=0 must beat truth under improper clip (log: {log_display})");
    assert!(clip.unrestricted_q0_refused_228, "real scorer must refuse q=0 with 228 (log: {log_display})");
    assert!(clip.unrestricted_truth_refused_228, "real scorer must refuse p=0.0001<0.01 with 228 (log: {log_display})");

    // 2. Binary & multi-outcome registration refusal (228) + catalog exit code & fix text check.
    let floor_01 = Ratio::new(1, 100).expect("1/100");
    let bin_log = AdmissibleDomain::event_log(2, floor_01).expect("bin log");
    let err_p = RegisteredEventForecast::register_binary(fid("gate-bin-low-p"), 9_999, bin_log, &mut sink)
        .expect_err("p=9999ppm < 10000ppm must refuse 228");
    assert_eq!(err_p.code(), 228, "log: {log_display}");
    assert_eq!(err_p.exit_code(), 3, "log: {log_display}");
    let cat_228 = err_p.to_catalog_refusal().expect("catalog 228");
    assert_eq!(cat_228.code().as_u16(), 228);
    assert_eq!(cat_228.exit().as_u8(), 3);
    assert_eq!(
        cat_228.fix_hint(),
        "declare a covering span, or an admissible domain, before resolution"
    );

    let err_1mp =
        RegisteredEventForecast::register_binary(fid("gate-bin-low-1mp"), 990_001, bin_log, &mut sink)
            .expect_err("1-p=9999ppm < 10000ppm must refuse 228");
    assert_eq!(err_1mp.code(), 228, "log: {log_display}");

    let tri_log = AdmissibleDomain::event_log(3, Ratio::new(1, 20).expect("5%")).expect("3-way");
    let err_multi = RegisteredEventForecast::register(
        fid("gate-tri-low-o2"),
        vec![500_000, 460_000, 40_000],
        tri_log,
        &mut sink,
    )
    .expect_err("outcome[2]=40_000ppm < 50_000ppm must refuse 228");
    assert_eq!(err_multi.code(), 228, "log: {log_display}");

    // 3. Binary & multi-outcome KATs separating P(event) from P(observed outcome),
    //    plus post-resolution clip/clamp/saturate refusal (228) and unchanged pass-through.
    let reg_bin = RegisteredEventForecast::register_binary(
        fid("gate-bin-edge"),
        10_000, // p = 0.01 (at boundary), 1 - p = 0.99
        bin_log,
        &mut sink,
    )
    .expect("boundary binary forecast admitted");
    let res_rare = score_registered_event(&reg_bin, 0, &mut sink).expect("rare event realized");
    assert_eq!(res_rare.focal_event_prob_ppm(), 10_000);
    assert_eq!(res_rare.registered_mass_ppm(), 10_000);
    assert_eq!(format_fixed_9(res_rare.raw_score_nanos()), "4.605170186");

    let res_common = score_registered_event(&reg_bin, 1, &mut sink).expect("non-event realized");
    assert_eq!(res_common.focal_event_prob_ppm(), 10_000);
    assert_eq!(res_common.registered_mass_ppm(), 990_000);
    assert_eq!(format_fixed_9(res_common.raw_score_nanos()), "0.010050336");

    // Unchanged pass-through succeeds:
    let receipt = verify_unclipped_post_resolution(
        &reg_bin,
        &res_rare,
        res_rare.raw_score_nanos(),
        &mut sink,
    )
    .expect("unchanged resolved score must pass");
    assert_eq!(receipt.score_nanos, 4_605_170_186);

    // Post-resolution clip (e.g., saturating loss at 3.000000000 nats, or flooring at 0) MUST refuse 228!
    let err_cap = verify_unclipped_post_resolution(&reg_bin, &res_rare, 3_000_000_000, &mut sink)
        .expect_err("post-resolution ceiling clamp must refuse 228");
    assert_eq!(err_cap.code(), 228, "log: {log_display}");
    let err_floor = verify_unclipped_post_resolution(&reg_bin, &res_rare, 0, &mut sink)
        .expect_err("post-resolution floor clamp must refuse 228");
    assert_eq!(err_floor.code(), 228, "log: {log_display}");
    let err_clipped_api =
        refuse_post_resolution_clipped_log_score(fid("gate-clip-api"), 100, floor_01, &mut sink)
            .expect_err("explicit clipped log score helper must refuse 228");
    assert_eq!(err_clipped_api.code(), 228, "log: {log_display}");

    // Multi-outcome KAT separating P(event_0 = 0.15) from P(observed_2 = 0.60):
    let reg_tri = RegisteredEventForecast::register(
        fid("gate-tri-kat"),
        vec![150_000, 250_000, 600_000],
        tri_log,
        &mut sink,
    )
    .expect("3-way admitted");
    let res_tri = score_registered_event(&reg_tri, 2, &mut sink).expect("score outcome 2");
    assert_eq!(res_tri.focal_event_prob_ppm(), 150_000);
    assert_eq!(res_tri.registered_mass_ppm(), 600_000);
    assert_eq!(format_fixed_9(res_tri.raw_score_nanos()), "0.510825624");

    // 4. Exact rational CRPS, Interval Score, WIS, randomized PIT, and KA-DC-50 KATs:
    let is_02 = score_interval_exact(
        ExactRational::from_int(3),
        ExactRational::from_int(6),
        ExactRational::new(1, 5).expect("0.2"),
        ExactRational::from_int(8),
    )
    .expect("IS_0.2");
    assert_eq!(is_02, ExactRational::from_int(23));

    let wis = score_wis_exact(
        ExactRational::from_int(4),
        &[CentralInterval {
            lo: ExactRational::from_int(3),
            hi: ExactRational::from_int(6),
            alpha: ExactRational::new(1, 5).expect("0.2"),
        }],
        ExactRational::from_int(8),
    )
    .expect("WIS");
    assert_eq!(wis, ExactRational::new(43, 15).expect("43/15"));
    assert_eq!(format_rational_fixed(wis, 3).expect("wis 3dp"), "2.867");

    let point_crps = score_crps_empirical_exact(
        &[ExactRational::from_int(4)],
        ExactRational::from_int(8),
        Some(LossSpan::new(0, 10_000_000).expect("span")),
    )
    .expect("point CRPS = |x-y|");
    assert_eq!(point_crps, ExactRational::from_int(4));
    let crps_oob = score_crps_empirical_exact(
        &[ExactRational::from_int(4)],
        ExactRational::from_int(8),
        Some(LossSpan::new(0, 2_000_000).expect("tight span")),
    )
    .expect_err("CRPS 4.0 outside [0, 2.0] span must refuse 228");
    assert_eq!(crps_oob.code(), 228);

    let pit = compute_randomized_pit_exact(
        ExactRational::new(1, 4).expect("0.25"),
        ExactRational::new(3, 4).expect("0.75"),
        ExactRational::new(1, 2).expect("0.5"),
    )
    .expect("randomized PIT");
    assert_eq!(pit, ExactRational::new(1, 2).expect("0.5"));

    let dv = evaluate_decision_value_ka_dc_50(
        &[26, 27, 28, 33, 27, 26, 25],
        &[27, 26, 29, 30, 28, 25, 26],
        &[28, 26, 29, 32, 29, 25, 26],
        32,
        63,
        7,
    )
    .expect("KA-DC-50");
    assert_eq!(dv.se_f1, 15);
    assert_eq!(dv.se_f2, 13);
    assert_eq!(dv.f2_lower_pct, 13);
    assert!(!dv.f1_deploys_rack);
    assert!(dv.f2_deploys_rack);
    assert_eq!(dv.quiet_lower_pct, 89);

    // 5. Appendix D.16 regenerates BYTE-IDENTICAL from §10.6's scorer!
    let plan_d_raw = fs::read_to_string(root.join("planning/plan_parts/PA_appendices_ABCDG.md"))
        .expect("read PA_appendices_ABCDG.md");
    let expected_d16 = extract_appendix_d16_from_plan(&plan_d_raw);
    let rendered_d16 = render_appendix_d16_markdown(&mut sink).expect("render D.16");
    let expected_digest = Digest32::blake3(expected_d16.as_bytes()).to_hex();
    let rendered_digest = Digest32::blake3(rendered_d16.as_bytes()).to_hex();
    assert_eq!(
        rendered_d16, expected_d16,
        "Appendix D.16 must regenerate byte-identical from §10.6 scorer (log: {log_display})"
    );
    assert_eq!(rendered_digest, expected_digest, "D.16 BLAKE3 digests must match");

    // 6. Selection fixture: author winning only above suppression threshold + shared void mask persistence!
    let bound = 1_000_000_000_i128; // ±1.000000000 registered loss bound
    let build_slots = |pub_delta: i128| -> Vec<SelectionSlotRecord> {
        let mut s = Vec::new();
        for c in 1..=6 {
            s.push(SelectionSlotRecord {
                slot_id: format!("US-TX-PUB-{c:02}"),
                public_status: CellPublicStatus::ObservedPublic { count: 12 + c },
                used_fallback: false,
                author_submitted: true,
                public_skill_delta_nanos: Some(pub_delta),
            });
        }
        for c in 1..=4 {
            s.push(SelectionSlotRecord {
                slot_id: format!("US-TX-SUP-{c:02}"),
                public_status: CellPublicStatus::VoidSuppressed,
                used_fallback: false,
                author_submitted: true,
                public_skill_delta_nanos: None,
            });
        }
        s
    };

    let author_win_pub = build_slots(250_000_000); // +0.250 on public cells >= 10 deaths
    let author_alt = build_slots(100_000_000); // +0.100 on exact same public cells & void mask
    let audit_win = audit_selection_cohort("author-pub-only-winner", &author_win_pub, bound, &mut sink)
        .expect("audit selection");
    assert_eq!(audit_win.assigned_slots, 10);
    assert_eq!(audit_win.void_slots, 4);
    assert_eq!(audit_win.scored_slots, 6);
    assert_eq!(audit_win.public_cells_mean_delta_nanos, 250_000_000);
    // All-county Manski bounds: (6*0.25 - 4*1.0)/10 = -0.250, (6*0.25 + 4*1.0)/10 = +0.550.
    // Even though author-pub-only-winner beats baseline by +0.250 on all 6 eligible public cells
    // (>= 10 deaths), suppose on the 4 suppressed (< 10 deaths) cells it actually loses by -0.750
    // each: true all-county mean = (6*250M - 4*750M)/10 = -150M < 0 (strictly inside [-250M, +550M])!
    let true_hidden_all_county_mean = (6 * 250_000_000_i128 + 4 * (-750_000_000_i128)) / 10;
    assert_eq!(true_hidden_all_county_mean, -150_000_000);
    assert!(true_hidden_all_county_mean < 0);
    assert_eq!(audit_win.all_cells_delta_lower_nanos, -250_000_000);
    assert_eq!(audit_win.all_cells_delta_upper_nanos, 550_000_000);
    assert!(
        true_hidden_all_county_mean >= audit_win.all_cells_delta_lower_nanos
            && true_hidden_all_county_mean <= audit_win.all_cells_delta_upper_nanos
    );
    assert!(!audit_win.all_county_statement_permitted);
    assert_eq!(audit_win.required_qualification, Some("on eligible public cells"));

    // Qualified wording succeeds:
    validate_selection_skill_statement(
        &audit_win,
        "registered forecasts of monthly county deaths in lane WONDER beat baseline BL-D0 by 0.250 with e-value 31.2 over 12 release epochs on eligible public cells",
        true,
        true,
        &mut sink,
    )
    .expect("qualified wording must pass");

    // Unqualified or all-county wording refuses 229 (exit 3, catalog fix hint checked):
    let err_229_unqual = validate_selection_skill_statement(
        &audit_win,
        "registered forecasts of monthly county deaths in lane WONDER beat baseline BL-D0 by 0.250 with e-value 31.2 over 12 release epochs",
        true,
        true,
        &mut sink,
    )
    .expect_err("unqualified wording with void slots must refuse 229");
    assert_eq!(err_229_unqual.code(), 229);
    assert_eq!(err_229_unqual.exit_code(), 3);
    let cat_229 = err_229_unqual.to_catalog_refusal().expect("catalog 229");
    assert_eq!(cat_229.code().as_u16(), 229);
    assert_eq!(cat_229.exit().as_u8(), 3);
    assert_eq!(cat_229.fix_hint(), "use the honesty-loop wording");

    let err_229_all_county = validate_selection_skill_statement(
        &audit_win,
        "registered forecasts beat baseline across all counties on eligible public cells",
        true,
        true,
        &mut sink,
    )
    .expect_err("all-county claim must refuse 229");
    assert_eq!(err_229_all_county.code(), 229);

    // Shared void mask persistence: even when ALL authors share one identical void mask,
    // both worst-case bounds and conditional wording persist for every author!
    let shared = evaluate_shared_void_mask_cohort(
        &[
            ("author-pub-only-winner", &author_win_pub),
            ("author-alt", &author_alt),
        ],
        bound,
        &mut sink,
    )
    .expect("shared void mask audit");
    assert!(shared.shared_void_mask_identical);
    assert_eq!(shared.shared_void_count, 4);
    assert!(shared.all_authors_require_conditional_wording);
    assert!(shared.all_authors_preserve_nontrivial_bounds);
    for r in &shared.reports {
        assert!(!r.all_county_statement_permitted);
        assert!(r.all_cells_delta_lower_nanos < 0 && r.all_cells_delta_upper_nanos > 0);
        let err = validate_selection_skill_statement(
            r,
            "registered forecasts beat baseline over 12 release epochs",
            true,
            true,
            &mut sink,
        )
        .expect_err("shared void mask still requires 'on eligible public cells' (229)");
        assert_eq!(err.code(), 229);
    }

    // 7. Write non-PII structured JSONL trace to target/test-logs/score-01.jsonl.
    let mut lines: Vec<String> = sink.events.iter().map(|e| e.to_jsonl()).collect();
    lines.push(format!(
        "{{\"event\":\"gate_score_01_summary\",\"subject\":\"GATE-SCORE-01\",\"digest\":\"{rendered_digest}\",\"refusal_code\":null,\"detail\":\"lie=0.000460517 truth=0.000560512 d16_bytes={} d16_match=true shared_void_mask=4 result=pass\"}}",
        rendered_d16.len(),
    ));
    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload)
        .unwrap_or_else(|e| panic!("failed writing {log_display}: {e}"));
    assert!(log_path.is_file(), "JSONL log must exist at {log_display}");
}

#[test]
fn score_source_lint_no_post_resolution_clip_or_float_arithmetic_and_gate_record() {
    let root = repo_root();

    // 1. Source lint over production code (before `#[cfg(test)]`) of crates/fdcare-ledger/src/score.rs:
    let src = fs::read_to_string(root.join("crates/fdcare-ledger/src/score.rs"))
        .expect("read crates/fdcare-ledger/src/score.rs");
    let prod_only = src
        .split("#[cfg(test)]")
        .next()
        .expect("production section before #[cfg(test)]");
    let code_lines: String = prod_only
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");

    // Strip double-quoted string literals so doc/error text does not trigger code-token checks.
    let mut stripped = String::with_capacity(code_lines.len());
    let mut in_str = false;
    let mut escaped = false;
    for ch in code_lines.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
            stripped.push(' ');
        } else {
            stripped.push(ch);
        }
    }

    assert!(!stripped.contains("f64"), "score.rs production code must use zero f64 (integer/fixed-point only)");
    assert!(!stripped.contains("f32"), "score.rs production code must use zero f32 (integer/fixed-point only)");
    assert!(!stripped.contains(".clamp("), "score.rs production code must NEVER call .clamp(");
    assert!(!stripped.contains(".saturating_"), "score.rs production code must NEVER saturate scores");
    assert!(!stripped.contains("asupersync"), "Layer S1 crate must remain Cx-free");
    assert!(!stripped.contains("unsafe "), "score.rs must remain safe Rust");

    // 2. Validate gate_records/GATE-SCORE-01.toml §34.3 fields.
    let gate_raw = fs::read_to_string(root.join("gate_records/GATE-SCORE-01.toml"))
        .expect("read gate_records/GATE-SCORE-01.toml");
    let gate_doc = parse_toml(&gate_raw).expect("parse gate_records/GATE-SCORE-01.toml");
    assert_eq!(
        gate_doc.get_path(&["gate", "id"]).and_then(TomlValue::as_str),
        Some("GATE-SCORE-01")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "version"]).and_then(TomlValue::as_i128),
        Some(1)
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "milestone"]).and_then(TomlValue::as_str),
        Some("M0")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "owner"]).and_then(TomlValue::as_str),
        Some("§10.8")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "bead"]).and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.66")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "effect"]).and_then(TomlValue::as_str),
        Some("Blocks")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "outcome"]).and_then(TomlValue::as_str),
        Some("Passed")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "log_path"]).and_then(TomlValue::as_str),
        Some("target/test-logs/score-01.jsonl")
    );
    let arithmetic = gate_doc
        .get_path(&["gate", "arithmetic"])
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    assert!(arithmetic.contains("0.000460517"));
    assert!(arithmetic.contains("0.000560512"));
    assert!(arithmetic.contains("228"));
    assert!(arithmetic.contains("2.867"));
}
