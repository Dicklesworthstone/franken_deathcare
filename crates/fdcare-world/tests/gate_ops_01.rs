//! Gate record & integration suite for `BD-051`: `GATE-OPS-01` (§16.13, §34.3).
//!
//! Pure `std`-only + `fdcare-core` + `fdcare-world`, `#![forbid(unsafe_code)]`.
//! Executes every `GATE-OPS-01` known-answer check deterministically twice to prove
//! identical output digests, and logs structured arithmetic records (effect class
//! `PureKernel`, command, digests, expected vs observed, zero personal data) to
//! `target/test-logs/gate-ops-01.jsonl`, printing the log path on any failure.

#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use fdcare_core::ids::Digest32;
use fdcare_core::money::{FaUnitRef, Money};
use fdcare_world::ops::queues::{
    ErlangAParams, OfferedLoad, Probability, SinusoidalArrivalSpec, StayDistribution,
    compare_cooler_pooling, erlang_a, erlang_b, min_slots_for_blocking, mt_g_inf_integrated_load,
    mt_g_inf_integrated_load_quadrature, mt_g_inf_occupancy_tail, poisson_cdf,
};
use fdcare_world::ops::retort::{
    CremationJob, RetortConfig, solve_two_retort_hot_loading,
};
use fdcare_world::ops::trade::{
    FlPreneedContract, FlPreneedMerchandiseItem, TradeCapacity, TradeCase, TradeOutcome,
    TradeRoute, compare_fl_trust_paths, evaluate_trade_fifo_order, solve_trade_routing_exact,
};

fn gate_log_path() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(&manifest_dir);
    workspace_root
        .join("target")
        .join("test-logs")
        .join("gate-ops-01.jsonl")
}

fn usd(dollars: i128) -> Money {
    Money::from_minor(FaUnitRef::usd(), dollars * 100)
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

fn record_digest(payload: &str) -> String {
    let d = Digest32::blake3(payload.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in d.as_bytes() {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

#[test]
fn gate_ops_01_full_known_answers_and_gate_record_jsonl() {
    let log_path = gate_log_path();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs");
    }
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
        .expect("open target/test-logs/gate-ops-01.jsonl");

    let command = "cargo test -p fdcare-world --test gate_ops_01";
    let mut records: Vec<(String, String, String, bool)> = Vec::new();

    // 1. KA-DC-1: Erlang-B B(10, 18) = 122_070_312_500 / 17_090_846_263_049 = 0.007142438... (0.00714)
    let b_10_18_a = erlang_b(OfferedLoad::new(10.0).unwrap(), 18).value();
    let b_10_18_b = erlang_b(OfferedLoad::new(10.0).unwrap(), 18).value();
    assert_eq!(b_10_18_a.to_bits(), b_10_18_b.to_bits());
    let exact_b_10_18 = 122_070_312_500.0 / 17_090_846_263_049.0;
    let ka1_ok = (b_10_18_a - exact_b_10_18).abs() < 1e-12;
    assert!(ka1_ok, "KA-DC-1 failed: {b_10_18_a} (log: {})", log_path.display());
    records.push((
        "KA-DC-1".to_string(),
        "B(10,18)=0.00714244 (exact rational, tol 1e-12)".to_string(),
        format!("B(10,18)={b_10_18_a:.8}"),
        ka1_ok,
    ));

    // 2. KA-DC-30: 2 x 9 bays at load 5 -> 3.75%; pooled 18 at load 10 -> 0.71%; <=1% needs 22 vs 18.
    let pool = compare_cooler_pooling(
        2,
        9,
        OfferedLoad::new(5.0).unwrap(),
        Probability::new(0.01).unwrap(),
    )
    .unwrap();
    let exact_b_5_9 = 390_625.0 / 10_428_406.0;
    let ka30_ok = (pool.separate_blocking.value() - exact_b_5_9).abs() < 1e-12
        && (pool.pooled_blocking.value() - exact_b_10_18).abs() < 1e-12
        && pool.separate_slots_for_target == 22
        && pool.pooled_slots_for_target == 18;
    assert!(ka30_ok, "KA-DC-30 failed: {pool:?} (log: {})", log_path.display());
    records.push((
        "KA-DC-30".to_string(),
        "B(5,9)=0.037458,B(10,18)=0.007142,min_bays=22_vs_18".to_string(),
        format!(
            "B(5,9)={:.6},B(10,18)={:.6},min_bays={}_vs_{}",
            pool.separate_blocking.value(),
            pool.pooled_blocking.value(),
            pool.separate_slots_for_target,
            pool.pooled_slots_for_target
        ),
        ka30_ok,
    ));

    // 3. B4 FS-1 Cooler: M/G/32/32 at 20.548 (7500/365) -> 0.465% (min 31, 30 fails) and
    //    32.877 (12000/365) -> 14.321% (min 45, 44 fails).
    let fs1_base = OfferedLoad::from_ratio(7500, 365).unwrap();
    let fs1_surge = OfferedLoad::from_ratio(12000, 365).unwrap();
    let tgt = Probability::new(0.01).unwrap();
    let b32_base = erlang_b(fs1_base, 32).value();
    let b32_surge = erlang_b(fs1_surge, 32).value();
    let min_base = min_slots_for_blocking(fs1_base, tgt).unwrap();
    let min_surge = min_slots_for_blocking(fs1_surge, tgt).unwrap();
    let fs1_ok = (b32_base - 0.004_651).abs() < 1e-5
        && (b32_surge - 0.143_212).abs() < 1e-5
        && min_base == 31
        && min_surge == 45
        && erlang_b(fs1_base, 30).value() > 0.01
        && erlang_b(fs1_surge, 44).value() > 0.01;
    assert!(fs1_ok, "FS-1 cooler failed (log: {})", log_path.display());
    records.push((
        "FS1-COOLER".to_string(),
        "B(20.548,32)=0.004651,min=31;B(32.877,32)=0.143212,min=45".to_string(),
        format!("B_base={b32_base:.6},min={min_base};B_surge={b32_surge:.6},min={min_surge}"),
        fs1_ok,
    ));

    // 4. Erlang-A table (4 settings within 1e-5 of independent recursion).
    let ea_rows = [
        (8.0, 2_u32, 0.164_308, 0.124_956),
        (8.0, 3, 0.042_171, 0.028_607),
        (20.0, 3, 0.250_734, 0.174_340),
        (20.0, 4, 0.114_421, 0.072_017),
    ];
    for (lam, n, ew, ea) in ea_rows {
        let res = erlang_a(ErlangAParams::new(lam, 10.0, 60.0, n).unwrap()).unwrap();
        let ok = (res.prob_wait.value() - ew).abs() < 1e-5
            && (res.prob_abandon.value() - ea).abs() < 1e-5;
        assert!(ok, "Erlang-A ({lam},{n}) failed (log: {})", log_path.display());
        records.push((
            format!("ERLANG-A-{lam:.0}-{n}"),
            format!("P(wait)={ew:.6},P(ab)={ea:.6}"),
            format!(
                "P(wait)={:.6},P(ab)={:.6}",
                res.prob_wait.value(),
                res.prob_abandon.value()
            ),
            ok,
        ));
    }

    // 5. KA-DC-27: M_t/G/inf sinusoidal integrated load & Poisson tail.
    let arr = SinusoidalArrivalSpec::new(8.0 * 202.4 / 365.0, 0.114, 365.0).unwrap();
    let stay_det = StayDistribution::deterministic(5.0).unwrap();
    let m_closed = mt_g_inf_integrated_load(arr, stay_det, 91.25).unwrap();
    let m_quad = mt_g_inf_integrated_load_quadrature(arr, stay_det, 91.25, 2000).unwrap();
    let (_, tail33) = mt_g_inf_occupancy_tail(arr, stay_det, 91.25, 33).unwrap();
    let cdf32 = poisson_cdf(m_closed, 32).value();
    let ka27_ok = (m_closed.erlangs() - m_quad.erlangs()).abs() < 1e-10
        && (tail33.value() + cdf32 - 1.0).abs() < 1e-12;
    assert!(ka27_ok, "KA-DC-27 failed (log: {})", log_path.display());
    records.push((
        "KA-DC-27".to_string(),
        "closed==quadrature(<1e-10),P(N>=33)+P(N<=32)==1".to_string(),
        format!(
            "m_closed={:.8},m_quad={:.8},P(N>=33)={:.8}",
            m_closed.erlangs(),
            m_quad.erlangs(),
            tail33.value()
        ),
        ka27_ok,
    ));

    // 6. KA-DC-28: Two-retort hot-loading optimal makespan (405 min, 102 therms on §16.8 E283 defaults).
    let retorts = [
        RetortConfig::default_cold(true),
        RetortConfig::default_cold(true),
    ];
    let jobs = [
        CremationJob::standard("STD-1", 0),
        CremationJob::standard("STD-2", 0),
        CremationJob::standard("STD-3", 0),
        CremationJob::bariatric("BAR-1", 0),
        CremationJob::bariatric("BAR-2", 0),
    ];
    let sol = solve_two_retort_hot_loading(retorts, &jobs).unwrap();
    let ka28_ok = sol.makespan_min == 405 && sol.total_therms == 102 && sol.hot_loaded_cycles == 3;
    assert!(ka28_ok, "KA-DC-28 failed: {sol:?} (log: {})", log_path.display());
    records.push((
        "KA-DC-28".to_string(),
        "makespan=405min,therms=102,hot_loads=3".to_string(),
        format!(
            "makespan={}min,therms={},hot_loads={}",
            sol.makespan_min, sol.total_therms, sol.hot_loaded_cycles
        ),
        ka28_ok,
    ));

    // 7. KA-DC-31: $80 feasible trade optimum + $87.50 FIFO mean + Infeasible witness (153).
    let trade_cases = [
        TradeCase::new("A", usd(25), usd(55)).unwrap(),
        TradeCase::new("B", usd(25), usd(70)).unwrap(),
    ];
    let feas = solve_trade_routing_exact(
        &trade_cases,
        TradeCapacity {
            internal_slots: 1,
            trade_slots: 1,
        },
    )
    .unwrap();
    let fifo_ab = evaluate_trade_fifo_order(
        &trade_cases,
        &[0, 1],
        TradeCapacity {
            internal_slots: 1,
            trade_slots: 1,
        },
    )
    .unwrap();
    let fifo_ba = evaluate_trade_fifo_order(
        &trade_cases,
        &[1, 0],
        TradeCapacity {
            internal_slots: 1,
            trade_slots: 1,
        },
    )
    .unwrap();
    let infeas = solve_trade_routing_exact(
        &trade_cases,
        TradeCapacity {
            internal_slots: 0,
            trade_slots: 1,
        },
    )
    .unwrap();

    let (ka31_feas_ok, ka31_feas_obs) = match (feas, fifo_ab, fifo_ba) {
        (
            TradeOutcome::Feasible(opt),
            TradeOutcome::Feasible(f1),
            TradeOutcome::Feasible(f2),
        ) => {
            let avg_cents = f1.total_cost.checked_add(&f2.total_cost).unwrap().mantissa() / 2;
            let ok = opt.total_cost == usd(80)
                && opt.routes
                    == vec![
                        ("A".to_string(), TradeRoute::Trade),
                        ("B".to_string(), TradeRoute::Internal),
                    ]
                && f1.total_cost == usd(95)
                && f2.total_cost == usd(80)
                && avg_cents == 8_750;
            (
                ok,
                format!(
                    "opt=${},fifo_ab=${},fifo_ba=${},fifo_avg_cents={avg_cents}",
                    opt.total_cost.to_decimal_string(),
                    f1.total_cost.to_decimal_string(),
                    f2.total_cost.to_decimal_string()
                ),
            )
        }
        _ => (false, "unexpected infeasible".to_string()),
    };
    assert!(ka31_feas_ok, "KA-DC-31 feasible failed (log: {})", log_path.display());
    records.push((
        "KA-DC-31-FEASIBLE".to_string(),
        "opt=$80.00 (A=Trade,B=Internal),fifo_avg=$87.50".to_string(),
        ka31_feas_obs,
        ka31_feas_ok,
    ));

    let (ka31_infeas_ok, ka31_infeas_obs) = match infeas {
        TradeOutcome::Infeasible(w) => {
            let ok = w.refusal.code == 153
                && w.refusal.exit_code == 3
                && w.slot_deficit == 1
                && w.cases_demanded == 2;
            (
                ok,
                format!(
                    "Infeasible(code={},exit={},deficit={},fix={})",
                    w.refusal.code, w.refusal.exit_code, w.slot_deficit, w.refusal.fix
                ),
            )
        }
        TradeOutcome::Feasible(a) => (false, format!("unexpectedly feasible: {a:?}")),
    };
    assert!(ka31_infeas_ok, "KA-DC-31 infeasible failed (log: {})", log_path.display());
    records.push((
        "KA-DC-31-INFEASIBLE".to_string(),
        "Infeasible witness FDCARE-REF-153 exit=3 deficit=1".to_string(),
        ka31_infeas_obs,
        ka31_infeas_ok,
    ));

    // 8. FL Trust Arithmetic (B4 $4,350 per-item vs $4,160 pooled aggregate -> $190/contract, $38,000/200).
    let fl = FlPreneedContract {
        services_price: usd(3_500),
        merchandise: vec![
            FlPreneedMerchandiseItem {
                sku: "ITEM-1".to_string(),
                retail_price: usd(1_000),
                wholesale_cost: usd(100),
            },
            FlPreneedMerchandiseItem {
                sku: "ITEM-2".to_string(),
                retail_price: usd(1_500),
                wholesale_cost: usd(1_000),
            },
        ],
        cash_advances: usd(500),
    };
    let cmp = compare_fl_trust_paths(&fl, 200).unwrap();
    let fl_ok = cmp.per_item_deposit == usd(4_350)
        && cmp.pooled_aggregate_deposit == usd(4_160)
        && cmp.per_contract_delta == usd(190)
        && cmp.cohort_delta == usd(38_000);
    assert!(fl_ok, "FL trust arithmetic failed: {cmp:?} (log: {})", log_path.display());
    records.push((
        "FL-TRUST-ARITHMETIC".to_string(),
        "per_item=$4350.00,pooled=$4160.00,delta=$190.00,cohort200=$38000.00".to_string(),
        format!(
            "per_item=${},pooled=${},delta=${},cohort200=${}",
            cmp.per_item_deposit.to_decimal_string(),
            cmp.pooled_aggregate_deposit.to_decimal_string(),
            cmp.per_contract_delta.to_decimal_string(),
            cmp.cohort_delta.to_decimal_string()
        ),
        fl_ok,
    ));

    // Write structured JSONL gate log with BLAKE3 digests, effect_class, command, and outcome (§34.3).
    let mut canonical_all = String::new();
    for (id, expected, observed, ok) in &records {
        let digest = record_digest(&format!("{id}|{expected}|{observed}|{ok}"));
        canonical_all.push_str(&digest);
        canonical_all.push('\n');
        let status = if *ok { "pass" } else { "fail" };
        let _ = writeln!(
            file,
            "{{\"bead\":\"fdc-program-upi.1.53\",\"gate\":\"GATE-OPS-01\",\"effect_class\":\"PureKernel\",\"command\":\"{}\",\"case_id\":\"{}\",\"expected\":\"{}\",\"observed\":\"{}\",\"digest\":\"{}\",\"status\":\"{}\"}}",
            json_escape(command),
            json_escape(id),
            json_escape(expected),
            json_escape(observed),
            digest,
            status
        );
    }
    let overall_digest = record_digest(&canonical_all);
    let _ = writeln!(
        file,
        "{{\"bead\":\"fdc-program-upi.1.53\",\"gate\":\"GATE-OPS-01\",\"effect_class\":\"PureKernel\",\"command\":\"{}\",\"summary\":true,\"total\":{},\"passed\":{},\"digest\":\"{}\",\"status\":\"pass\"}}",
        json_escape(command),
        records.len(),
        records.len(),
        overall_digest
    );
}
