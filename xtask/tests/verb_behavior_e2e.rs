//! `e2e:m0-verb-behavior` through the shared harness: every command scenario runs with one `fdcare`
//! built from this tree, each active verb needs a checked, unrefused answer that follows its input,
//! and the timing-zeroed log must replay byte for byte.

#![forbid(unsafe_code)]

use std::path::PathBuf;

use xtask::e2e::{
    CAS_BLAKE3_PREFIX, JsonValue, RunOptions, find_script, parse_json, parse_test_log,
    replay_named, run_named, verify_cas_object,
};

#[test]
fn verb_behavior_passes_and_replays_byte_identically() {
    const NAME: &str = "m0-verb-behavior";
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives directly under workspace root")
        .to_path_buf();
    let steps = find_script(NAME).expect("registered").steps.len();
    // The compiled xtask, as `xtask m0-verb-behavior` runs on its own. Without it the harness looks for xtask
    // beside this test's deps directory; under a separate `build.build-dir` the test is not in one, so every
    // `xtask` step, nested `check-envelopes` included, ran in this process: run that way, the five scenarios
    // with a `check-envelopes` step failed, and all of them passed in the direct run.
    let opts = RunOptions {
        xtask_bin: Some(PathBuf::from(env!("CARGO_BIN_EXE_xtask"))),
        ..RunOptions::default()
    };
    let first = run_named(&root, NAME, &opts).unwrap_or_else(|e| panic!("e2e:{NAME} failed: {e}"));
    // The report is larger than the log inlines, so it is in the log's CAS evidence.
    let reports: Vec<JsonValue> = first
        .steps
        .iter()
        .flat_map(|step| &step.evidence_paths)
        .filter(|path| path.starts_with(CAS_BLAKE3_PREFIX))
        .filter_map(|path| verify_cas_object(&opts.resolved_log_dir(&root), path).ok())
        .filter_map(|bytes| parse_json(String::from_utf8_lossy(&bytes).lines().next()?).ok())
        .collect();
    // Show what each failed scenario missed.
    let missed: Vec<String> = reports
        .iter()
        .filter_map(|report| Some(report.as_object()?.get("failures")?.to_canonical_json()))
        .collect();
    assert_eq!(
        (first.summary.failed, first.summary.passed),
        (0, steps),
        "e2e:{NAME} (log: {}): {:?}\nmissed: {missed:?}\n{}",
        first.log_path,
        first.summary.failed_assertions,
        first.failure_message.as_deref().unwrap_or_default()
    );
    // The log names the build of xtask that ran and the inputs the run measured: the ones its report printed.
    let raw = std::fs::read_to_string(&first.full_log_path).expect("m0-verb-behavior log");
    let (logged, _) = parse_test_log(&raw).expect("FMT-E2E-LOG-1 log");
    let provenance = logged[0]
        .assertions
        .iter()
        .find(|a| {
            a.expect
                .as_object()
                .is_some_and(|o| o.contains_key("compiled_xtask_and_inputs"))
        })
        .expect("the step records its build and inputs");
    assert!(provenance.ok, "{:?}", provenance.observed);
    let hex = |object: &JsonValue, key: &str| {
        let value = object
            .as_object()
            .and_then(|o| o.get(key))
            .and_then(JsonValue::as_str)
            .unwrap_or_default()
            .to_owned();
        assert!(
            value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
            "{key} = {value:?}"
        );
        value
    };
    let [report] = reports.as_slice() else {
        panic!(
            "expected one report in the log's evidence, found {}",
            reports.len()
        );
    };
    hex(&provenance.observed, "binary_blake3");
    hex(report, "fdcare_blake3");
    assert_eq!(
        hex(&provenance.observed, "inputs_digest"),
        hex(report, "inputs_digest")
    );
    // Every read left fdcare's data as it found it, and forecast-register's two retries
    // (hist-retry-2 and the second live registration) answered as before over the data they found.
    let field = |key: &str| report.as_object().and_then(|o| o.get(key)).cloned();
    let number = |key: &str| field(key).and_then(|n| n.as_i128()).unwrap_or_default();
    assert!(number("read_runs") > 0, "{}", report.to_canonical_json());
    // Every `fdcare` command README.md and the CLI contract quote uses a registered spelling.
    for key in [
        "reads_that_wrote",
        "reads_unmeasured",
        "retries_that_differed",
        "doc_commands_unregistered",
    ] {
        assert_eq!(field(key), Some(JsonValue::Array(Vec::new())), "{key}");
    }
    assert!(
        number("prepare_retries") >= 2,
        "prepare_retries = {}",
        number("prepare_retries")
    );
    assert!(number("doc_commands") > 0, "doc_commands = 0");
    // The largest page, a continuation, a limit over the budget and a cursor carried elsewhere (a
    // changed filter among them) all ran: m0-linked-reads takes each of its saved reads through them.
    assert_eq!(field("paging_missing"), Some(JsonValue::Array(Vec::new())));
    let paging = field("paging").expect("the report counts the paging controls");
    for control in [
        "largest_page",
        "continuation",
        "over_budget",
        "refused_continuation",
    ] {
        let verbs = paging
            .as_object()
            .and_then(|o| o.get(control))
            .and_then(JsonValue::as_object)
            .and_then(|o| o.get("verbs"))
            .and_then(JsonValue::as_array)
            .map(<[JsonValue]>::to_vec)
            .unwrap_or_default();
        for verb in ["data status", "demand vintage list"] {
            assert!(
                verbs.contains(&JsonValue::str(verb)),
                "{control} has no `{verb}`: {}",
                paging.to_canonical_json()
            );
        }
    }
    let replay = replay_named(&root, NAME, &opts)
        .unwrap_or_else(|e| panic!("e2e:{NAME} replay failed: {e}"));
    assert!(
        replay.matched,
        "e2e:{NAME} replay differs (log: {})",
        first.log_path
    );
}
