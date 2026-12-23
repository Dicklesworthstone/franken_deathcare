//! The private site must demonstrate its own claims through the packaged modules.
use std::path::Path;

use crate::e2e::{JsonValue, Script, Step};
use crate::web_replay::Replay;

const RESULT: &str = "web-demo-scope.json";

macro_rules! sources {
    ($($file:literal),+ $(,)?) => {
        &[$((concat!("web/src/", $file, ".ts"),
             include_bytes!(concat!("../../web/src/", $file, ".ts")) as &[u8])),+]
    };
}

const REPLAY: Replay = Replay {
    probe: "src/verify-scope.ts",
    result: RESULT,
    sources: sources![
        "verify-scope",
        "scope",
        "check-scope",
        "proximity",
        "check",
        "build",
        "distribution",
        "serve",
        "home",
        "layout",
        "parts",
        "nation",
        "kernel",
        "client/practice",
        "client/wasi",
        "client/worker",
        "client/twin",
        "client/engine",
        "chapters/company",
        "chapters/agents",
        "chapters/twin",
        "chapters/inside",
        "chapters/atlas",
        "chapters/boundary",
        "figures/_practice",
        "figures/lab",
        "figures/shift",
        "figures/audit",
        "figures/terminal",
        "figures/day",
        "figures/_twin",
        "figures/_find",
        "model/twin",
        "model/shift",
    ],
    // The company and CLI are rebuilt as their source advances. Require
    // their actual input digests on every run and the independently known
    // Sim replay output. The archived network and engine have fixed controls.
    assets: &[
        ("company_sha256", "web/wasm/pkg/company.wasm", None),
        ("cli_sha256", "web/wasm/pkg/fdcare.wasm", None),
        (
            "engine_sha256",
            "web/wasm/pkg/engine.wasm",
            Some("2c8afa67e0dcc4fe30e9fda449f278e5b0c3b39fa6d04286ba8a5716647de39e"),
        ),
        (
            "network_sha256",
            "web/data/twin.bin",
            Some("8c6ac5d5ef7f8bc9b475237b82e127be3238cd4bdbe966b5a7ff3b81327184c3"),
        ),
        (
            "metadata_sha256",
            "web/data/twin.json",
            Some("b7469a021648bd30c20d3926c58c357afcdb328e45cffe5c1178c3fffacb113e"),
        ),
        (
            "control_sha256",
            "web/data/twin-check.json",
            Some("59cd4a6d6b3564c1a476bad629269a8d5e15ab6841286d67428efbf458ace25a"),
        ),
        ("study_sha256", "scripts/US_ATLAS.md", None),
    ],
};

pub(crate) fn script() -> Script {
    let mut expect = REPLAY.expect();
    for (key, value) in [
        ("/role", JsonValue::str("owner-local-sim")),
        ("/records", JsonValue::Int(72)),
        (
            "/replay_output",
            JsonValue::str("85cdfb3e9bc86665dcfe95c7650b2e82ae359b75631f6114f1fdaa7aa1e87c19"),
        ),
        (
            "/occupied",
            JsonValue::Array(vec![
                JsonValue::Int(3),
                JsonValue::Int(2),
                JsonValue::Int(3),
            ]),
        ),
        ("/full_refusal", JsonValue::Int(123)),
        ("/repeat_release_refusal", JsonValue::Int(120)),
        ("/reset_verified", JsonValue::Bool(true)),
        ("/independent_views", JsonValue::Bool(true)),
        ("/study_date", JsonValue::str("2025-01-22")),
        ("/freezing_days", JsonValue::Int(3)),
        ("/extra", JsonValue::Int(25)),
        ("/tract_outside", JsonValue::Int(73_364_433)),
        ("/flow", JsonValue::Int(8_134_704)),
        ("/cut", JsonValue::Int(8_134_704)),
        ("/alternate_outside", JsonValue::Int(103_763_372)),
        ("/study_outside", JsonValue::Int(73_381_892)),
        ("/study_flow", JsonValue::Int(8_358_588)),
    ] {
        expect = expect
            .with_json_path(key, value)
            .expect("valid demo assertion path");
    }
    Script {
        name: "web-demo-scope".into(),
        description: "Run a private Sim shift and compare the January 22 proximity networks".into(),
        world_id: "sim-web-scope-001".into(),
        seed: 188,
        steps: vec![Step::new(
            "practice-and-proximity",
            vec!["xtask".into(), "web-demo-scope".into()],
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
    fn scope_requires_the_local_edition_and_refuses_arguments() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(REPLAY.intact(root));
        let missing = root.join("target/test-tmp/missing-web-demo-scope");
        assert_eq!(execute_in_sandbox(&["--site".into()], &missing, root).0, 2);
        assert_eq!(execute_in_sandbox(&[], &missing, &missing).0, 8);
        assert!(!missing.join(RESULT).exists());
    }
}
