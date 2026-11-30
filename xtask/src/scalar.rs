//! `xtask check-scalar` — deterministic driver for `e2e:scalar-goldens` and `GATE-SCALAR-01`
//! (`FMT-SCALAR-1`, `ADR-LEDGER-09`, `OPEN-DET-2`, `BD-220`).
//!
//! Runs the real `fdcare-ledger::scalar` cross-decoder golden corpus, `nan_bound_never_reaches_met`,
//! bounded-allocation Philox fuzzing, real two-ISA (`aarch64-darwin` + `x86_64-linux`) golden
//! equality verification, and single-ISA `OPEN-DET-2` (`DeterministicPerIsa`) selection checks.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_ledger::ledger::VecTraceSink;
use fdcare_ledger::scalar::{
    BoundCheckOutcome, CanonicalF64, CrossIsaStatus, FMT_SCALAR_MAGIC, FMT_SCALAR_VERSION,
    FixtureOutcome, MAX_SCALAR_ALLOC_BYTES, ScalarIsaSnapshot, ScalarRefusal, ScalarRule,
    ScalarValue, SignedZeroPolicy, SupportBounds, current_host_isa, evaluate_gate_scalar_01,
    evaluate_interval_bound, evaluate_upper_bound, execute_golden_scalar_corpus,
    parse_i128_decimal_str, parse_kernels_toml_host_isas, run_scalar_decoder_fuzz,
};

/// Execute `xtask check-scalar [--case <name>] [--json]`, returning `(exit_code, stdout, stderr)`.
#[must_use]
pub fn execute_check_scalar_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let mut json_mode = false;
    let mut case_name: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--case" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "FDCARE-REF-346: --case requires a scenario name\n".to_owned(),
                    );
                };
                case_name = Some(val.clone());
                i += 2;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!(
                        "FDCARE-REF-346: unknown check-scalar flag '{other}' [fix: use `xtask check-scalar [--case <name>] [--json]`]\n"
                    ),
                );
            }
        }
    }

    match case_name.as_deref().unwrap_or("all") {
        "all" => run_full_scalar_gate(repo_root, json_mode),
        "one-isa-config" => run_one_isa_config_check(repo_root, json_mode),
        neg => run_scalar_negative_case(repo_root, neg, json_mode),
    }
}

fn load_two_isa_goldens(
    repo_root: &Path,
) -> Result<(ScalarIsaSnapshot, ScalarIsaSnapshot), String> {
    let goldens_dir = repo_root.join("crates/fdcare-ledger/tests/goldens");
    let arm_path = goldens_dir.join("scalar_aarch64_darwin.toml");
    let x86_path = goldens_dir.join("scalar_x86_64_linux.toml");
    let arm_src = std::fs::read_to_string(&arm_path)
        .map_err(|e| format!("failed reading {}: {e}", arm_path.display()))?;
    let x86_src = std::fs::read_to_string(&x86_path)
        .map_err(|e| format!("failed reading {}: {e}", x86_path.display()))?;
    let arm = ScalarIsaSnapshot::from_golden_toml(&arm_src)?;
    let x86 = ScalarIsaSnapshot::from_golden_toml(&x86_src)?;
    Ok((arm, x86))
}

fn check_nan_bound_safety() -> bool {
    let nan_obs = evaluate_upper_bound(f64::NAN, 40.0, "cooler.temp").is_err();
    let snan_lim =
        evaluate_upper_bound(38.0, f64::from_bits(0x7ff0_0000_0000_0001), "cooler.limit").is_err();
    let nan_iv = evaluate_interval_bound(
        f64::from_bits(0xfff8_0000_0000_0000),
        Some(34.0),
        Some(40.0),
        "cooler.band",
    )
    .is_err();
    let finite_met = evaluate_upper_bound(38.0, 40.0, "cooler.temp") == Ok(BoundCheckOutcome::Met);
    nan_obs && snan_lim && nan_iv && finite_met
}

fn run_full_scalar_gate(repo_root: &Path, json_mode: bool) -> (i32, String, String) {
    let mut sink = VecTraceSink::new();
    let live = match execute_golden_scalar_corpus(&mut sink) {
        Ok(s) => s,
        Err(e) => {
            return (
                3,
                String::new(),
                format!("live scalar corpus failed: {e}\n"),
            );
        }
    };
    let (snap_arm, snap_x86) = match load_two_isa_goldens(repo_root) {
        Ok(pair) => pair,
        Err(e) => return (5, String::new(), format!("{e}\n")),
    };

    let host_isa = current_host_isa();
    let live_matches_own = match host_isa.as_str() {
        "aarch64-darwin" => live == snap_arm,
        "x86_64-linux" => live == snap_x86,
        _ => live.suite_digest == snap_arm.suite_digest,
    };
    let nan_bound_safe = check_nan_bound_safety();
    let fuzz = run_scalar_decoder_fuzz(2_000, MAX_SCALAR_ALLOC_BYTES, &mut sink);

    let mut map = BTreeMap::new();
    map.insert(snap_arm.host_isa.clone(), snap_arm.clone());
    map.insert(snap_x86.host_isa.clone(), snap_x86.clone());

    let kernels_toml = match std::fs::read_to_string(repo_root.join("registries/kernels.toml")) {
        Ok(s) => s,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("failed reading kernels.toml: {e}\n"),
            );
        }
    };
    let live_listed = match parse_kernels_toml_host_isas(&kernels_toml) {
        Ok(v) => v,
        Err(e) => return (5, String::new(), format!("{e}\n")),
    };

    let rep_one = evaluate_gate_scalar_01(
        &["aarch64-darwin".to_owned()],
        &map,
        &fuzz,
        nan_bound_safe,
        &mut sink,
    );
    let rep_two = evaluate_gate_scalar_01(
        &["aarch64-darwin".to_owned(), "x86_64-linux".to_owned()],
        &map,
        &fuzz,
        nan_bound_safe,
        &mut sink,
    );

    let ok = live_matches_own
        && nan_bound_safe
        && fuzz.passed()
        && rep_one.passed
        && rep_one.selected_class == DeterminismClass::DeterministicPerIsa
        && rep_two.passed
        && rep_two.selected_class == DeterminismClass::BitwisePortable
        && snap_arm.suite_digest == snap_x86.suite_digest;

    if !ok {
        return (
            8,
            String::new(),
            format!(
                "GATE-SCALAR-01 check failed: live_matches_own={live_matches_own} nan_bound_safe={nan_bound_safe} fuzz_ok={} one_isa_ok={} two_isa_ok={} failures={:?}\n",
                fuzz.passed(),
                rep_one.passed,
                rep_two.passed,
                rep_two.blocking_failures
            ),
        );
    }

    if json_mode {
        let out = format!(
            "{{\"ok\":true,\"host_isa\":\"{}\",\"live_kernels_isas_count\":{},\"fixture_count\":{},\"suite_digest\":\"{}\",\"live_matches_own_golden\":{},\"two_isa_equal\":true,\"one_isa_selected\":\"DeterministicPerIsa\",\"two_isa_selected\":\"BitwisePortable\",\"nan_bound_safe\":{},\"fuzz_cases\":{},\"fuzz_cap_breaches\":{},\"fuzz_peak_alloc_bytes\":{},\"trace_events\":{}}}\n",
            host_isa,
            live_listed.len(),
            live.fixtures.len(),
            live.suite_digest.to_hex(),
            live_matches_own,
            nan_bound_safe,
            fuzz.cases,
            fuzz.allocation_cap_breaches,
            fuzz.peak_planned_bytes_observed,
            sink.events.len()
        );
        (0, out, String::new())
    } else {
        let out = format!(
            "ok: check-scalar (host_isa={host_isa}, fixtures={}, two_isa_equal=true, one_isa=DeterministicPerIsa, two_isa=BitwisePortable, fuzz_cases={}, digest={})\n",
            live.fixtures.len(),
            fuzz.cases,
            live.suite_digest.to_hex()
        );
        (0, out, String::new())
    }
}

fn run_one_isa_config_check(repo_root: &Path, json_mode: bool) -> (i32, String, String) {
    let mut sink = VecTraceSink::new();
    let (snap_arm, _) = match load_two_isa_goldens(repo_root) {
        Ok(pair) => pair,
        Err(e) => return (5, String::new(), format!("{e}\n")),
    };
    let fuzz = run_scalar_decoder_fuzz(256, MAX_SCALAR_ALLOC_BYTES, &mut sink);
    let mut map = BTreeMap::new();
    map.insert(snap_arm.host_isa.clone(), snap_arm.clone());

    let rep_pass =
        evaluate_gate_scalar_01(&["aarch64-darwin".to_owned()], &map, &fuzz, true, &mut sink);
    let rep_block_nan = evaluate_gate_scalar_01(
        &["aarch64-darwin".to_owned()],
        &map,
        &fuzz,
        false,
        &mut sink,
    );
    let absent_recorded = matches!(
        rep_pass.cross_isa_status,
        CrossIsaStatus::SingleIsaAbsent { .. }
    );
    let ok = rep_pass.passed
        && absent_recorded
        && rep_pass.selected_class == DeterminismClass::DeterministicPerIsa
        && !rep_block_nan.passed;

    if !ok {
        return (
            8,
            String::new(),
            "OPEN-DET-2 single-ISA selection or blocking clause failed\n".to_owned(),
        );
    }

    if json_mode {
        let out = format!(
            "{{\"ok\":true,\"case\":\"one-isa-config\",\"listed_isas\":1,\"cross_isa_absent_recorded\":true,\"selected_class\":\"DeterministicPerIsa\",\"other_clauses_still_block\":true,\"suite_digest\":\"{}\"}}\n",
            snap_arm.suite_digest.to_hex()
        );
        (0, out, String::new())
    } else {
        (
            0,
            "ok: one-isa-config (selected=DeterministicPerIsa, other_clauses_block=true)\n"
                .to_owned(),
            String::new(),
        )
    }
}

fn emit_scalar_refusal(case: &str, err: &ScalarRefusal, json_mode: bool) -> (i32, String, String) {
    let cat = RefusalCatalog::embedded_m0();
    match err.to_refusal(cat) {
        Ok(r) => {
            let ref_id = format!("FDCARE-REF-{:03}", r.code().as_u16());
            let exit = r.exit().as_u8();
            if json_mode {
                let out = format!(
                    "{{\"ok\":false,\"case\":\"{}\",\"refusal_code\":\"{}\",\"refusal_name\":\"{}\",\"rule\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\",\"detail\":\"{}\"}}\n",
                    json_escape(case),
                    ref_id,
                    json_escape(r.name()),
                    err.rule.slug(),
                    exit,
                    json_escape(&err.fix()),
                    json_escape(&err.to_string())
                );
                (i32::from(exit), out, String::new())
            } else {
                let msg = format!(
                    "{ref_id} ({}, exit {exit}): {} [fix: {}]\n",
                    r.name(),
                    err,
                    err.fix()
                );
                (i32::from(exit), String::new(), msg)
            }
        }
        Err(e) => (
            8,
            String::new(),
            format!("RefusalCatalog raise error: {e}\n"),
        ),
    }
}

fn run_scalar_negative_case(
    repo_root: &Path,
    case: &str,
    json_mode: bool,
) -> (i32, String, String) {
    let canon = SignedZeroPolicy::CanonicalizeToPlusZero;
    match case {
        "nan-bound" => match evaluate_upper_bound(f64::NAN, 40.0, "cooler.temp_f") {
            Err(e) => emit_scalar_refusal(case, &e, json_mode),
            Ok(outcome) => (
                8,
                String::new(),
                format!("nan-bound unexpectedly reached {outcome:?}\n"),
            ),
        },
        "infinity" => match ScalarValue::decode_text_bounded(
            "f64:+inf",
            canon,
            MAX_SCALAR_ALLOC_BYTES,
            "scalar.inf",
        ) {
            Err(e) => emit_scalar_refusal(case, &e, json_mode),
            Ok(_) => (
                8,
                String::new(),
                "infinity unexpectedly accepted\n".to_owned(),
            ),
        },
        "neg-zero-strict" => match CanonicalF64::from_f64(
            -0.0,
            SignedZeroPolicy::RejectNegativeZero,
            "scalar.signed_zero",
        ) {
            Err(e) => emit_scalar_refusal(case, &e, json_mode),
            Ok(_) => (
                8,
                String::new(),
                "neg-zero-strict unexpectedly accepted\n".to_owned(),
            ),
        },
        "unordered-quantiles" => match ScalarValue::decode_text_bounded(
            "quantiles:5000=0.0,1000=1.0",
            canon,
            MAX_SCALAR_ALLOC_BYTES,
            "scalar.quantiles",
        ) {
            Err(e) => emit_scalar_refusal(case, &e, json_mode),
            Ok(_) => (
                8,
                String::new(),
                "unordered-quantiles unexpectedly accepted\n".to_owned(),
            ),
        },
        "improper-probs" => match ScalarValue::decode_text_bounded(
            "categorical:0.51,0.50",
            canon,
            MAX_SCALAR_ALLOC_BYTES,
            "scalar.probs",
        ) {
            Err(e) => emit_scalar_refusal(case, &e, json_mode),
            Ok(_) => (
                8,
                String::new(),
                "improper-probs unexpectedly accepted\n".to_owned(),
            ),
        },
        "i128-overflow" => {
            match parse_i128_decimal_str("170141183460469231731687303715884105728", "scalar.i128") {
                Err(e) => emit_scalar_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "i128-overflow unexpectedly accepted\n".to_owned(),
                ),
            }
        }
        "support-violation" => {
            let v = CanonicalF64::from_f64(-1.0, canon, "scalar.count").expect("finite");
            match SupportBounds::non_negative("decedent_count").check(v, "scalar.count") {
                Err(e) => emit_scalar_refusal(case, &e, json_mode),
                Ok(()) => (
                    8,
                    String::new(),
                    "support-violation unexpectedly accepted\n".to_owned(),
                ),
            }
        }
        "alloc-bomb" => {
            let mut bomb = Vec::from(FMT_SCALAR_MAGIC);
            bomb.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
            bomb.push(4);
            bomb.extend_from_slice(&u32::MAX.to_le_bytes());
            match ScalarValue::decode_binary_bounded(&bomb, canon, 1024, "scalar.bomb") {
                Err(e) => emit_scalar_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "alloc-bomb unexpectedly accepted\n".to_owned(),
                ),
            }
        }
        "cross-isa-divergence" => {
            let mut sink = VecTraceSink::new();
            let (snap_arm, mut snap_x86) = match load_two_isa_goldens(repo_root) {
                Ok(pair) => pair,
                Err(e) => return (5, String::new(), format!("{e}\n")),
            };
            snap_x86.fixtures[0].outcome = FixtureOutcome::Refused {
                code: 248,
                exit_code: 3,
                rule: ScalarRule::Support,
            };
            snap_x86.suite_digest = ScalarIsaSnapshot::compute_suite_digest(&snap_x86.fixtures);
            let mut map = BTreeMap::new();
            map.insert(snap_arm.host_isa.clone(), snap_arm);
            map.insert(snap_x86.host_isa.clone(), snap_x86);
            let fuzz = run_scalar_decoder_fuzz(64, MAX_SCALAR_ALLOC_BYTES, &mut sink);
            let rep = evaluate_gate_scalar_01(
                &["aarch64-darwin".to_owned(), "x86_64-linux".to_owned()],
                &map,
                &fuzz,
                true,
                &mut sink,
            );
            if !rep.passed && matches!(rep.cross_isa_status, CrossIsaStatus::Diverged { .. }) {
                let err = ScalarRefusal::new(
                    "cross_isa",
                    ScalarRule::WireFormat,
                    rep.blocking_failures.join("; "),
                );
                emit_scalar_refusal(case, &err, json_mode)
            } else {
                (
                    8,
                    String::new(),
                    "cross-isa-divergence failed to trigger divergence\n".to_owned(),
                )
            }
        }
        unknown => (
            2,
            String::new(),
            format!(
                "FDCARE-REF-346: unknown check-scalar case '{unknown}' [fix: use all, one-isa-config, nan-bound, infinity, neg-zero-strict, unordered-quantiles, improper-probs, i128-overflow, support-violation, alloc-bomb, cross-isa-divergence]\n"
            ),
        ),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}
