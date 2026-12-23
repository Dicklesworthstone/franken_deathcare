//! Exercise the retained national mortality table through the packaged browser engine.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::Command;

use fdcare_core::ids::Digest32;

use crate::e2e::{Expect, JsonValue, PathPat, Script, Step, format_json, parse_json};
use crate::workspace::sha256_hex;

const ENGINE: &str = "web/wasm/pkg/engine.wasm";
const ENGINE_SHA256: &str = "2c8afa67e0dcc4fe30e9fda449f278e5b0c3b39fa6d04286ba8a5716647de39e";
const DATA: &str = "web/data/deaths.json";
const DATA_SHA256: &str = "65a4d3c2e50fc1be43e1b38478a93a6f8fd76d175c4d8744aa8bca2152fa2f8c";
const RESULT: &str = "web-vintage-replay.json";
const SOURCES: &[(&str, &[u8])] = &[
    (
        "web/src/verify-vintage.ts",
        include_bytes!("../../web/src/verify-vintage.ts"),
    ),
    (
        "web/src/figures/nowcast.ts",
        include_bytes!("../../web/src/figures/nowcast.ts"),
    ),
    (
        "web/src/figures/lib.ts",
        include_bytes!("../../web/src/figures/lib.ts"),
    ),
    (
        "web/src/client/engine.ts",
        include_bytes!("../../web/src/client/engine.ts"),
    ),
];

fn revision() -> String {
    let hashes: Vec<_> = SOURCES
        .iter()
        .flat_map(|(_, bytes)| Digest32::blake3(bytes).to_hex().into_bytes())
        .collect();
    Digest32::blake3(&hashes).to_hex()
}

pub(crate) fn script() -> Script {
    let mut expect = Expect::ok();
    for (key, value) in [
        ("/role", JsonValue::str("browser-replay")),
        ("/revision", JsonValue::str(revision())),
        ("/input_sha256", JsonValue::str(DATA_SHA256)),
        ("/engine_sha256", JsonValue::str(ENGINE_SHA256)),
        ("/first_week", JsonValue::str("2024-01-06")),
        ("/last_week", JsonValue::str("2026-09-12")),
        ("/last_issue_week", JsonValue::str("2026-09-19")),
        ("/issue_weeks", JsonValue::Int(115)),
        ("/cutoffs", JsonValue::Int(102)),
        ("/matched", JsonValue::Int(60)),
        ("/no_first", JsonValue::Int(24)),
        ("/unsettled", JsonValue::Int(18)),
        ("/older_carry", JsonValue::Int(23)),
        ("/first_ppm", JsonValue::Int(614_558)),
        ("/model_ppm", JsonValue::Int(68_342)),
        ("/carry_ppm", JsonValue::Int(51_751)),
        ("/slider", JsonValue::Int(90)),
        ("/slider_matched", JsonValue::Int(48)),
        ("/positions", JsonValue::Int(2340)),
        ("/no_report", JsonValue::Int(72)),
    ] {
        expect = expect
            .with_json_path(key, value)
            .expect("valid vintage comparison path");
    }
    for path in [DATA, ENGINE, RESULT]
        .into_iter()
        .chain(SOURCES.iter().map(|(path, _)| *path))
    {
        expect = expect.with_evidence(PathPat::Exact(path.into()));
    }
    Script {
        name: "web-vintage-replay".into(),
        description:
            "Recompute the historical first report, model and six-week carry on identical weeks"
                .into(),
        world_id: "sim-web-vintage-001".into(),
        seed: 187,
        steps: vec![Step::new(
            "historical-national-revisions",
            vec!["xtask".into(), "web-vintage-replay".into()],
            expect,
        )],
        golden_log_relpath: None,
        expected_failed_steps: 0,
    }
}

fn intact(root: &Path) -> bool {
    SOURCES.iter().all(|(path, bytes)| {
        fs::read(root.join(path)).is_ok_and(|actual| actual.as_slice() == *bytes)
    }) && [(ENGINE, ENGINE_SHA256), (DATA, DATA_SHA256)]
        .iter()
        .all(|(path, expected)| {
            fs::read(root.join(path)).is_ok_and(|actual| sha256_hex(&actual) == *expected)
        })
}

pub(crate) fn execute_in_sandbox(
    args: &[String],
    public: &Path,
    root: &Path,
) -> (i32, String, String) {
    if !args.is_empty() {
        return (
            2,
            String::new(),
            "web-vintage-replay takes no arguments".into(),
        );
    }
    let fail = |why: &str| (8, String::new(), why.to_owned());
    if !intact(root) {
        return fail(
            "The mortality replay inputs differ from the tested archive or compiled source",
        );
    }
    let run = Command::new("bun")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .current_dir(root.join("web"))
        .args(["--no-install", "--no-env-file", "src/verify-vintage.ts"])
        .output();
    let Ok(out) = run else {
        return fail("The local mortality replay requires Bun");
    };
    if !out.status.success() || !intact(root) {
        return fail(
            "The packaged replay disagreed with the raw weekly counts or the inputs changed",
        );
    }
    let Ok(JsonValue::Object(mut evidence)) =
        parse_json(String::from_utf8_lossy(&out.stdout).trim())
    else {
        return fail("Missing or invalid mortality replay result");
    };
    evidence.insert("revision".into(), JsonValue::str(revision()));
    let json = format_json(&JsonValue::Object(evidence));
    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(public.join(RESULT))
        .and_then(|mut f| f.write_all(json.as_bytes()))
        .is_err()
    {
        return fail("Cannot create fresh mortality replay evidence");
    }
    (0, json, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_comparison_cannot_choose_another_script_or_input() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(intact(root));
        let missing = root.join("target/test-tmp/missing-national-vintage");
        assert_eq!(execute_in_sandbox(&["--data".into()], &missing, root).0, 2);
        assert_eq!(execute_in_sandbox(&[], &missing, &missing).0, 8);
        assert!(!missing.join(RESULT).exists());
    }
}
