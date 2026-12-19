//! Reproduce a candidate and replay the stored crossing before requesting readmission.
//! The candidate fingerprint may differ from the registry. This cannot grant admission.

use super::{
    AirlockFailure, CONTROL_GATE_CROSSING, CallSpec, INGEST_BIN, RunOutcome,
    build_admitted_binary_into, check_bins_have_rows, control_call, current_build_env,
    file_digest_hex, json_escape, parse_airlock_rows, run_airlocked, scratch_dir,
    verify_control_producer,
};
use crate::e2e::log::{JsonValue, parse_json};
use fdcare_core::ids::Digest32;
use std::path::Path;

fn mismatch(detail: &str) -> AirlockFailure {
    AirlockFailure::digest_mismatch("control-replay", detail)
}

fn response(run: &RunOutcome, exit: i32) -> Result<JsonValue, AirlockFailure> {
    if run.exit_code != Some(exit) || run.lines != 1 {
        return Err(mismatch("unexpected native verify exit or line count"));
    }
    let text = std::str::from_utf8(&run.stdout).map_err(|_| mismatch("invalid verify output"))?;
    parse_json(text.trim()).map_err(|_| mismatch("malformed verify response"))
}

fn check_replay(report: &JsonValue, digest: &str) -> Result<(), AirlockFailure> {
    let values = report
        .as_object()
        .ok_or_else(|| mismatch("missing verify object"))?;
    if values.get("ok") != Some(&JsonValue::Bool(true))
        || values.get("command").and_then(JsonValue::as_str) != Some("verify")
        || values.get("crossing_digest").and_then(JsonValue::as_str) != Some(digest)
        || values.get("total_rows") != Some(&JsonValue::Int(4))
        || values.get("verified_blobs") != Some(&JsonValue::Int(4))
        || values.get("missing_lanes") != Some(&JsonValue::Int(0))
    {
        return Err(mismatch(
            "verify must bind the exact crossing and all four stored blobs",
        ));
    }
    Ok(())
}

pub(super) fn measure_and_replay(root: &Path) -> Result<String, AirlockFailure> {
    let rows = parse_airlock_rows(root)?;
    check_bins_have_rows(root, &rows)?;
    let mut candidates = rows.iter().filter(|r| r.bin == INGEST_BIN);
    let row = candidates
        .next()
        .ok_or_else(|| mismatch("missing ingest budget"))?;
    if candidates.next().is_some() {
        return Err(mismatch("ambiguous ingest budget"));
    }
    let source = || {
        crate::stack::compute_ingest_closure_digest(root)
            .map(|d| d.to_hex())
            .map_err(|_| mismatch("unable to fingerprint the candidate"))
    };
    let producer = source()?;
    let environment = current_build_env(root);
    if environment.hostname.is_empty()
        || environment.hostname == "unknown"
        || !environment
            .name
            .starts_with("x86_64-unknown-linux-gnu rustc-")
    {
        return Err(AirlockFailure::unavailable(
            "expected the owner Linux build environment",
        ));
    }
    let scratch = scratch_dir("owner-control");
    let first = build_admitted_binary_into(root, &scratch.join("primary"))?;
    let second = build_admitted_binary_into(root, &scratch.join("alternate"))?;
    let binary = file_digest_hex(&first)?;
    let alternate = file_digest_hex(&second)?;
    if binary != alternate || source()? != producer {
        return Err(mismatch(
            "source changed or independent targets produced different executables",
        ));
    }
    let mut control = control_call(root, &scratch);
    control.expect_binary = Some(binary.clone());
    let captured = run_airlocked(&first, &control, &row.budget)?;
    if captured.exit_code != Some(0) || captured.lines != 1 {
        return Err(mismatch("control capture did not complete"));
    }
    verify_control_producer(&scratch, &captured.stdout, &producer)?;
    let manifest = scratch.join(CONTROL_GATE_CROSSING);
    let store = manifest
        .parent()
        .ok_or_else(|| mismatch("missing control store"))?;
    let crossing = file_digest_hex(&manifest)?;
    let replay = |expected: &str| {
        let spec = CallSpec {
            args: vec![
                "verify".into(),
                "--manifest".into(),
                manifest.display().to_string(),
                "--store".into(),
                store.display().to_string(),
                "--sources".into(),
                root.join("registries/sources.toml").display().to_string(),
                "--expected-producer".into(),
                expected.to_owned(),
            ],
            cwd: Some(root),
            hold_stdin: false,
            stdin_fill_bytes: 0,
            expect_binary: Some(alternate.clone()),
        };
        run_airlocked(&second, &spec, &row.budget)
    };
    let verified = replay(&producer)?;
    check_replay(&response(&verified, 0)?, &crossing)?;
    // Keep the crossing and executable fixed. Change only the expected producer.
    let wrong = Digest32::blake3(b"fdcare:owner-control:wrong-producer").to_hex();
    let negative = response(&replay(&wrong)?, 8)?;
    let refused = negative
        .as_object()
        .ok_or_else(|| mismatch("missing producer refusal"))?;
    if refused.get("ok") != Some(&JsonValue::Bool(false))
        || refused.get("refusal_code").and_then(JsonValue::as_str) != Some("FDCARE-REF-514")
        || refused.get("exit_code") != Some(&JsonValue::Int(8))
        || source()? != producer
        || file_digest_hex(&manifest)? != crossing
    {
        return Err(mismatch(
            "wrong producer did not isolate refusal 514 on unchanged inputs",
        ));
    }
    Ok(format!(
        concat!(
            "{{\"verification_scope\":\"build-measurement\",\"artifact_admission\":false,",
            "\"binary_pin_verified\":false,\"closure_receipt_verified\":false,",
            "\"independent_receipts_verified\":false,\"producer_kind\":\"source-fingerprint\",",
            "\"closure\":\"{}\",\"binary\":\"{}\",\"binary_alt_target\":\"{}\",",
            "\"build_env\":\"{}\",\"build_host\":\"{}\",\"crossing\":\"{}\",",
            "\"verification_digest\":\"{}\",\"replayed\":true,\"wrong_producer_exit\":8,",
            "\"wrong_producer_refusal\":\"FDCARE-REF-514\"}}"
        ),
        producer,
        binary,
        alternate,
        json_escape(&environment.name),
        json_escape(&environment.hostname),
        crossing,
        Digest32::blake3(&verified.stdout).to_hex(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_binds_the_stored_crossing_every_blob_and_the_command() {
        let report = r#"{"ok":true,"command":"verify","crossing_digest":"abc","total_rows":4,"verified_blobs":4,"missing_lanes":0}"#;
        let parsed = parse_json(report).unwrap();
        check_replay(&parsed, "abc").unwrap();
        assert!(check_replay(&parsed, "other").is_err());
        for (from, to) in [
            ("true", "false"),
            ("verify", "read"),
            ("rows\":4", "rows\":5"),
            ("blobs\":4", "blobs\":3"),
            ("lanes\":0", "lanes\":1"),
        ] {
            let changed = parse_json(&report.replace(from, to)).unwrap();
            assert_eq!(
                check_replay(&changed, "abc").unwrap_err().code,
                "FDCARE-REF-514"
            );
        }
    }
}
