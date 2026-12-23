//! Exercise the retained national mortality table through the packaged browser engine.
use std::path::Path;

use crate::e2e::{JsonValue, Script, Step};
use crate::web_replay::Replay;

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

const REPLAY: Replay = Replay {
    probe: "src/verify-vintage.ts",
    result: RESULT,
    sources: SOURCES,
    assets: &[
        ("engine_sha256", ENGINE, Some(ENGINE_SHA256)),
        ("input_sha256", DATA, Some(DATA_SHA256)),
    ],
};

pub(crate) fn script() -> Script {
    let mut expect = REPLAY.expect();
    for (key, value) in [
        ("/role", JsonValue::str("browser-replay")),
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

pub(crate) fn execute_in_sandbox(
    args: &[String],
    public: &Path,
    root: &Path,
) -> (i32, String, String) {
    REPLAY.run(args, public, root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_comparison_cannot_choose_another_script_or_input() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(REPLAY.intact(root));
        let missing = root.join("target/test-tmp/missing-national-vintage");
        assert_eq!(execute_in_sandbox(&["--data".into()], &missing, root).0, 2);
        assert_eq!(execute_in_sandbox(&[], &missing, &missing).0, 8);
        assert!(!missing.join(RESULT).exists());
    }
}
