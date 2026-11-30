//! Integration & `e2e:as-sec` verification suite for `GATE-AS-SEC-01`
//! (R5 `INT-AS-SEC-001` (a)–(f); plan §29.9, §34.3, §35.2, §39.2; `BD-023`).
//!
//! Verifies at pinned `asupersync =0.7.0`:
//! - `(a)` `Cx<cap::None>` cannot reach gated APIs through `open_child_region`
//!   (`compile_fail` doctest in `fdcare_runtime::sec` + live positive/negative runtime controls).
//! - `(b)` Macaroon zero-signature regression (`MacaroonKeyRing` + `MacaroonToken`).
//! - `(c)` Legacy third-party caveats refused at mint and verification with `FDCARE-REF-519`
//!   (`LegacyCaveatRefused`, exit `7`, `INV-CX-7`); first-party & protected profile pass.
//! - `(d)` Plaintext ATP refused off loopback (+ ATP SDK auth fail-closed & shared-cache refusal).
//! - `(e)` Kernel (`ComputeRegion`) and scoring (`ScoringCaps`) regions receive
//!   `IoCapabilityDenied` `[ASUP-E009]` on `File::open` and `TcpStream::connect`; `IO`-capable
//!   region succeeds.
//! - `(f)` Child-region service inheritance asserted **ABSENT** at `asupersync =0.7.0`
//!   (`INV-CX-5`, `UA-AS-1`; fails loudly if inheritance appears on a future bump).
//!
//! Writes structured non-PII JSONL verdicts to `target/test-logs/as-sec.jsonl` and prints
//! the log path on any failure. Also validates `gate_records/GATE-AS-SEC-01.toml`.

use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};

use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_runtime::guards::{PINNED_ASUPERSYNC_VERSION, VecRuntimeTraceSink};
use fdcare_runtime::sec::{
    AtpDirection, AtpTransportSecurity, EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN, SecAssertionId,
    check_atp_transport_policy, run_gate_as_sec_01_suite,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn gate_as_sec_01_e2e_all_six_assertions_and_gate_record() {
    let root = repo_root();
    let log_path = root.join("target").join("test-logs").join("as-sec.jsonl");
    let log_display = log_path.display().to_string();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| {
            panic!("failed to create log dir {}: {e}", parent.display())
        });
    }

    let probe_file = root.join("crates").join("fdcare-runtime").join("Cargo.toml");
    let mut sink = VecRuntimeTraceSink::new();
    let receipt = run_gate_as_sec_01_suite(Some(&probe_file), &mut sink).unwrap_or_else(|e| {
        let partial = sink
            .events
            .iter()
            .map(|ev| ev.to_jsonl())
            .collect::<Vec<_>>()
            .join("\n");
        let _ = fs::write(&log_path, partial);
        panic!("GATE-AS-SEC-01 execution failed (see {log_display}): {e}");
    });

    let jsonl = receipt.to_jsonl(&sink.events);
    fs::write(&log_path, &jsonl)
        .unwrap_or_else(|e| panic!("failed to write {log_display}: {e}"));

    assert_eq!(
        receipt.gate_id, "GATE-AS-SEC-01",
        "gate id mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.asupersync_pin, PINNED_ASUPERSYNC_VERSION,
        "asupersync pin mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.expected_child_service_inheritance,
        EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN,
        "child service inheritance expectation mismatch (log: {log_display})"
    );
    assert!(
        !receipt.expected_child_service_inheritance,
        "at 0.7.0 child service inheritance must be asserted absent (log: {log_display})"
    );
    assert_eq!(
        receipt.effect_class, "Blocks",
        "effect class mismatch (log: {log_display})"
    );
    assert_eq!(
        receipt.outcome, "Passed",
        "GATE-AS-SEC-01 failed (log: {log_display}): {}",
        receipt.arithmetic
    );
    assert_eq!(
        receipt.verdicts.len(),
        6,
        "must record all 6 R5 INT-AS-SEC-001 (a)-(f) verdicts (log: {log_display})"
    );

    for (expected_id, verdict) in SecAssertionId::ALL.iter().zip(receipt.verdicts.iter()) {
        assert_eq!(
            verdict.assertion, *expected_id,
            "verdict ordering mismatch (log: {log_display})"
        );
        assert!(
            verdict.positive_control_ok,
            "{} positive control failed (log: {log_display}): {}",
            verdict.assertion.as_str(),
            verdict.detail
        );
        assert!(
            verdict.negative_control_ok,
            "{} negative control failed (log: {log_display}): {}",
            verdict.assertion.as_str(),
            verdict.detail
        );
        assert!(
            verdict.passed,
            "{} did not pass (log: {log_display}): {}",
            verdict.assertion.as_str(),
            verdict.detail
        );
        assert!(
            !verdict.region_ids.is_empty(),
            "{} missing region/context ids (log: {log_display})",
            verdict.assertion.as_str()
        );
        assert_eq!(
            verdict.digest.to_hex().len(),
            64,
            "{} missing 64-hex BLAKE3 digest (log: {log_display})",
            verdict.assertion.as_str()
        );
    }

    // Assertion (c) must record catalogue refusal 519.
    assert_eq!(
        receipt.verdicts[2].refusal_code,
        Some(519),
        "INT-AS-SEC-001(c) must cite FDCARE-REF-519 (log: {log_display})"
    );

    // Verify written JSONL log contains every assertion id and the closing receipt.
    let written = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read {log_display}: {e}"));
    for id in SecAssertionId::ALL {
        assert!(
            written.contains(id.as_str()),
            "JSONL log at {log_display} missing {}",
            id.as_str()
        );
    }
    assert!(
        written.contains("\"gate_id\":\"GATE-AS-SEC-01\"")
            && written.contains("\"outcome\":\"Passed\"")
            && written.contains("\"expected_child_service_inheritance\":false"),
        "incomplete GATE-AS-SEC-01 JSONL log at {log_display}"
    );

    // Extra integration planted-negative verification for non-loopback plaintext ATP.
    let mut neg_sink = VecRuntimeTraceSink::new();
    let remote = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 42)), 9443);
    assert!(
        check_atp_transport_policy(
            AtpDirection::Send,
            remote,
            AtpTransportSecurity::PlaintextTcp,
            &mut neg_sink
        )
        .is_err(),
        "plaintext ATP send off loopback must be refused (log: {log_display})"
    );
    assert!(
        check_atp_transport_policy(
            AtpDirection::Serve,
            remote,
            AtpTransportSecurity::PlaintextTcp,
            &mut neg_sink
        )
        .is_err(),
        "plaintext ATP serve off loopback must be refused (log: {log_display})"
    );

    // Verify §34.3 gate record file `gate_records/GATE-AS-SEC-01.toml`.
    let gate_record_path = root.join("gate_records").join("GATE-AS-SEC-01.toml");
    let raw_gate = fs::read_to_string(&gate_record_path).unwrap_or_else(|e| {
        panic!(
            "missing gate record {} (log: {log_display}): {e}",
            gate_record_path.display()
        )
    });
    let doc = parse_toml(&raw_gate).unwrap_or_else(|e| {
        panic!("gate_records/GATE-AS-SEC-01.toml failed to parse (log: {log_display}): {e}")
    });
    let gate = doc
        .get("gate")
        .and_then(TomlValue::as_table)
        .expect("[gate] table required in GATE-AS-SEC-01.toml");
    assert_eq!(
        gate.get("id").and_then(TomlValue::as_str),
        Some("GATE-AS-SEC-01"),
        "gate record id mismatch (log: {log_display})"
    );
    assert_eq!(
        gate.get("effect").and_then(TomlValue::as_str),
        Some("Blocks"),
        "gate record effect mismatch (log: {log_display})"
    );
    assert_eq!(
        gate.get("outcome").and_then(TomlValue::as_str),
        Some("Passed"),
        "gate record outcome mismatch (log: {log_display})"
    );
    assert_eq!(
        gate.get("log_path").and_then(TomlValue::as_str),
        Some("target/test-logs/as-sec.jsonl"),
        "gate record log_path mismatch (log: {log_display})"
    );
    let arithmetic = gate
        .get("arithmetic")
        .and_then(TomlValue::as_str)
        .expect("gate record missing arithmetic");
    assert!(
        arithmetic.contains("assertions_passed=6/6") && arithmetic.contains("0.7.0"),
        "gate record arithmetic incomplete: {arithmetic} (log: {log_display})"
    );
    let assertions = gate
        .get("assertions")
        .and_then(TomlValue::as_array)
        .expect("gate record must list the six named R5 assertions");
    assert_eq!(
        assertions.len(),
        6,
        "gate record must name all 6 R5 assertions (log: {log_display})"
    );
    for (idx, expected) in SecAssertionId::ALL.iter().enumerate() {
        let entry = assertions[idx].as_str().unwrap_or("");
        assert!(
            entry.contains(expected.as_str()),
            "gate record assertions[{idx}] must name {} (got '{entry}', log: {log_display})",
            expected.as_str()
        );
    }
}
