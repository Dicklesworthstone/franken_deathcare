//! Integration tests for `GATE-SCALAR-01` (`FMT-SCALAR-1`, `ADR-LEDGER-09`, `INV-LEDGER-9`,
//! `OPEN-DET-2`, `BD-220`): cross-decoder (binary + text) exceptional-scalar goldens on two real
//! ISAs (`aarch64-darwin` and `x86_64-linux`), `nan_bound_never_reaches_met`, bounded-allocation
//! fuzzing, and both 1-ISA (`DeterministicPerIsa`) and 2-ISA (`BitwisePortable`) gate configs.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_ledger::ledger::VecTraceSink;
use fdcare_ledger::scalar::{
    BoundCheckOutcome, CanonicalF64, CrossIsaStatus, FMT_SCALAR_MAGIC, FMT_SCALAR_VERSION,
    FixtureOutcome, MAX_SCALAR_ALLOC_BYTES, ScalarIsaSnapshot, ScalarRule, ScalarValue,
    SignedZeroPolicy, SupportBounds, current_host_isa, evaluate_gate_scalar_01,
    evaluate_interval_bound, evaluate_upper_bound, execute_golden_scalar_corpus,
    parse_i128_decimal_str, parse_kernels_toml_host_isas, run_scalar_decoder_fuzz,
};

fn repo_root() -> PathBuf {
    if let Some(root) = std::env::var_os("FDCARE_REPO_ROOT") {
        return PathBuf::from(root);
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/fdcare-ledger sits two levels under repo root")
        .to_path_buf()
}

fn golden_path_for_isa(isa: &str) -> PathBuf {
    let fname = format!("scalar_{}.toml", isa.replace('-', "_"));
    repo_root()
        .join("crates/fdcare-ledger/tests/goldens")
        .join(fname)
}

#[test]
fn gate_scalar_01_live_host_matches_own_isa_golden() {
    let mut sink = VecTraceSink::new();
    let live = execute_golden_scalar_corpus(&mut sink).expect("execute live scalar corpus");

    // Helper mode used exclusively during real-ISA capture on `mminiold` (aarch64-darwin)
    // and `vmi1153651` (x86_64-linux) so each ISA emits its own genuine golden file.
    if std::env::var("FDCARE_PRINT_SCALAR_GOLDEN").as_deref() == Ok("1") {
        println!("<<<SCALAR_GOLDEN_BEGIN>>>");
        print!("{}", live.to_golden_toml());
        println!("<<<SCALAR_GOLDEN_END>>>");
        return;
    }

    let host_isa = current_host_isa();
    let path = golden_path_for_isa(&host_isa);
    let committed_src = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing real golden snapshot for current host ISA `{host_isa}` at {}: {e}",
            path.display()
        )
    });
    let committed =
        ScalarIsaSnapshot::from_golden_toml(&committed_src).expect("parse committed ISA golden");

    assert_eq!(
        committed.host_isa, host_isa,
        "golden file host_isa must match current execution ISA"
    );
    assert_eq!(
        live.suite_digest,
        committed.suite_digest,
        "live {host_isa} suite_digest disagreed with committed golden {}",
        path.display()
    );
    assert_eq!(
        live.fixtures,
        committed.fixtures,
        "live {host_isa} fixture outcomes disagreed with committed golden {}",
        path.display()
    );
}

#[test]
fn gate_scalar_01_two_isa_equality_and_open_det_2_single_isa_configs() {
    let mut sink = VecTraceSink::new();

    // 1. Load BOTH real independently executed ISA golden snapshots.
    let arm_path = golden_path_for_isa("aarch64-darwin");
    let x86_path = golden_path_for_isa("x86_64-linux");

    let arm_src = std::fs::read_to_string(&arm_path).unwrap_or_else(|e| {
        panic!(
            "missing real aarch64-darwin golden at {}: {e}",
            arm_path.display()
        )
    });
    let x86_src = std::fs::read_to_string(&x86_path).unwrap_or_else(|e| {
        panic!(
            "missing real x86_64-linux golden at {}: {e}",
            x86_path.display()
        )
    });

    let snap_arm = ScalarIsaSnapshot::from_golden_toml(&arm_src).expect("parse arm64 golden");
    let snap_x86 = ScalarIsaSnapshot::from_golden_toml(&x86_src).expect("parse x86_64 golden");

    // Verify authentic distinct execution architectures.
    assert_eq!(snap_arm.host_isa, "aarch64-darwin");
    assert_eq!(snap_arm.rust_arch, "aarch64");
    assert_eq!(snap_arm.rust_os, "macos");
    assert_eq!(snap_x86.host_isa, "x86_64-linux");
    assert_eq!(snap_x86.rust_arch, "x86_64");
    assert_eq!(snap_x86.rust_os, "linux");

    // Verify live host matches its own committed snapshot right now as well.
    let live = execute_golden_scalar_corpus(&mut sink).expect("live corpus");
    if live.host_isa == "aarch64-darwin" {
        assert_eq!(live.suite_digest, snap_arm.suite_digest);
    } else if live.host_isa == "x86_64-linux" {
        assert_eq!(live.suite_digest, snap_x86.suite_digest);
    }

    // 2. Run bounded-allocation Philox fuzz generator (3,000 cases, allocation cap asserted).
    let fuzz = run_scalar_decoder_fuzz(3_000, MAX_SCALAR_ALLOC_BYTES, &mut sink);
    assert!(fuzz.passed(), "bounded fuzz failed: {fuzz:?}");
    assert!(fuzz.peak_planned_bytes_observed <= MAX_SCALAR_ALLOC_BYTES);

    // 3. Verify `nan_bound_never_reaches_met` live.
    let nan_bound_ok = evaluate_upper_bound(f64::NAN, 40.0, "cooler.temp").is_err()
        && evaluate_upper_bound(38.0, f64::from_bits(0x7ff0_0000_0000_0001), "cooler.lim").is_err()
        && evaluate_interval_bound(
            f64::from_bits(0xfff8_0000_0000_0000),
            Some(34.0),
            Some(40.0),
            "cooler.iv",
        )
        .is_err()
        && evaluate_upper_bound(38.0, 40.0, "cooler.temp") == Ok(BoundCheckOutcome::Met);
    assert!(nan_bound_ok);

    let mut snapshots = BTreeMap::new();
    snapshots.insert(snap_arm.host_isa.clone(), snap_arm.clone());
    snapshots.insert(snap_x86.host_isa.clone(), snap_x86.clone());

    // 4. Config A: Live `registries/kernels.toml` (1 ISA listed -> OPEN-DET-2 selects DeterministicPerIsa,
    //    while every non-cross-ISA clause still blocks!).
    let kernels_toml = std::fs::read_to_string(repo_root().join("registries/kernels.toml"))
        .expect("read registries/kernels.toml");
    let live_listed_isas = parse_kernels_toml_host_isas(&kernels_toml).expect("parse [host].isas");
    assert!(!live_listed_isas.is_empty());

    let one_isa_list = vec!["aarch64-darwin".to_string()];
    let report_one =
        evaluate_gate_scalar_01(&one_isa_list, &snapshots, &fuzz, nan_bound_ok, &mut sink);
    assert!(
        report_one.passed,
        "1-ISA config must pass when all blocking clauses pass: {:?}",
        report_one.blocking_failures
    );
    assert_eq!(
        report_one.selected_class,
        DeterminismClass::DeterministicPerIsa
    );
    assert!(matches!(
        report_one.cross_isa_status,
        CrossIsaStatus::SingleIsaAbsent { .. }
    ));

    // Confirm blocking clauses STILL block under 1-ISA config!
    let report_one_nan_fail =
        evaluate_gate_scalar_01(&one_isa_list, &snapshots, &fuzz, false, &mut sink);
    assert!(!report_one_nan_fail.passed);

    let mut bad_fuzz = fuzz.clone();
    bad_fuzz.roundtrip_mismatches = 1;
    let report_one_fuzz_fail =
        evaluate_gate_scalar_01(&one_isa_list, &snapshots, &bad_fuzz, true, &mut sink);
    assert!(!report_one_fuzz_fail.passed);

    // 5. Config B: 2 ISAs listed (`aarch64-darwin` + `x86_64-linux`) -> bit-identical cross-ISA
    //    equality verified across BOTH real ISA executions, selecting `BitwisePortable`!
    let two_isa_list = vec!["aarch64-darwin".to_string(), "x86_64-linux".to_string()];
    let report_two =
        evaluate_gate_scalar_01(&two_isa_list, &snapshots, &fuzz, nan_bound_ok, &mut sink);
    assert!(
        report_two.passed,
        "2-ISA real golden cross-check failed: {:?}",
        report_two.blocking_failures
    );
    assert_eq!(report_two.selected_class, DeterminismClass::BitwisePortable);
    assert_eq!(snap_arm.suite_digest, snap_x86.suite_digest);
    assert_eq!(snap_arm.fixtures, snap_x86.fixtures);
    assert!(matches!(
        report_two.cross_isa_status,
        CrossIsaStatus::VerifiedEqual { .. }
    ));

    // Planted cross-ISA divergence fails the 2-ISA gate!
    let mut poisoned = snapshots.clone();
    let x86_mut = poisoned.get_mut("x86_64-linux").expect("x86");
    x86_mut.fixtures[0].outcome = FixtureOutcome::Refused {
        code: 248,
        exit_code: 3,
        rule: ScalarRule::Support,
    };
    x86_mut.suite_digest = ScalarIsaSnapshot::compute_suite_digest(&x86_mut.fixtures);
    let report_div =
        evaluate_gate_scalar_01(&two_isa_list, &poisoned, &fuzz, nan_bound_ok, &mut sink);
    assert!(!report_div.passed);
    assert!(matches!(
        report_div.cross_isa_status,
        CrossIsaStatus::Diverged { .. }
    ));

    // Verify structured non-PII JSONL trace events emitted cleanly.
    assert!(!sink.events.is_empty());
    for ev in &sink.events {
        let line = ev.to_jsonl();
        assert!(line.starts_with('{') && line.ends_with('}'));
    }
}

#[test]
fn gate_scalar_01_refusal_248_exit_and_fix_text_for_every_rule() {
    let cat = RefusalCatalog::embedded_m0();

    let e_nan = CanonicalF64::from_bits(
        0x7ff8_0000_0000_0001,
        SignedZeroPolicy::CanonicalizeToPlusZero,
        "f.nan",
    )
    .expect_err("NaN");
    let e_inf = CanonicalF64::from_f64(
        f64::INFINITY,
        SignedZeroPolicy::CanonicalizeToPlusZero,
        "f.inf",
    )
    .expect_err("Inf");
    let e_neg0 = CanonicalF64::from_f64(-0.0, SignedZeroPolicy::RejectNegativeZero, "f.neg_zero")
        .expect_err("-0");
    let e_order = ScalarValue::decode_text_bounded(
        "quantiles:5000=1.0,1000=2.0",
        SignedZeroPolicy::CanonicalizeToPlusZero,
        MAX_SCALAR_ALLOC_BYTES,
        "f.order",
    )
    .expect_err("order");
    let e_dist = ScalarValue::decode_text_bounded(
        "categorical:0.6,0.6",
        SignedZeroPolicy::CanonicalizeToPlusZero,
        MAX_SCALAR_ALLOC_BYTES,
        "f.dist",
    )
    .expect_err("dist");
    let neg_v = CanonicalF64::from_f64(-300.0, SignedZeroPolicy::CanonicalizeToPlusZero, "f.temp")
        .expect("finite");
    let e_sup = SupportBounds::celsius_physical()
        .check(neg_v, "f.temp")
        .expect_err("support");
    let e_i128 = parse_i128_decimal_str("1e12", "f.i128").expect_err("i128");
    let e_wire = ScalarValue::decode_binary_bounded(
        b"BAD!",
        SignedZeroPolicy::CanonicalizeToPlusZero,
        MAX_SCALAR_ALLOC_BYTES,
        "f.wire",
    )
    .expect_err("wire");
    let mut bomb = Vec::from(FMT_SCALAR_MAGIC);
    bomb.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    bomb.push(5);
    bomb.extend_from_slice(&u32::MAX.to_le_bytes());
    let e_alloc = ScalarValue::decode_binary_bounded(
        &bomb,
        SignedZeroPolicy::CanonicalizeToPlusZero,
        512,
        "f.alloc",
    )
    .expect_err("alloc");

    let cases = [
        (e_nan, ScalarRule::NaN, "f.nan"),
        (e_inf, ScalarRule::Infinity, "f.inf"),
        (e_neg0, ScalarRule::SignedZero, "f.neg_zero"),
        (e_order, ScalarRule::Order, "f.order"),
        (e_dist, ScalarRule::ImproperDistribution, "f.dist"),
        (e_sup, ScalarRule::Support, "f.temp"),
        (e_i128, ScalarRule::I128Format, "f.i128"),
        (e_wire, ScalarRule::WireFormat, "f.wire"),
        (e_alloc, ScalarRule::AllocationLimit, "f.alloc"),
    ];

    for (err, expected_rule, expected_field) in cases {
        assert_eq!(err.code(), 248);
        assert_eq!(err.exit_code(), 3);
        assert_eq!(err.rule, expected_rule);
        let fix = err.fix();
        assert!(fix.contains(expected_field));
        assert!(fix.contains(expected_rule.label()));
        let raised = err.to_refusal(cat).expect("raise 248 in RefusalCatalog");
        assert_eq!(raised.code().as_u16(), 248);
        assert_eq!(raised.exit().as_u8(), 3);
        assert_eq!(raised.family(), "LEDGER");
        assert!(!raised.fix_hint().trim().is_empty());
    }
}
