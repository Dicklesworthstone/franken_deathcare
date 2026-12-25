//! The private site must demonstrate its own claims through the packaged modules.
use std::path::Path;

use crate::e2e::{JsonPtr, JsonValue, Script, Step};
use crate::web_replay::{ENGINE, Replay};
use crate::workspace::sha256_hex;

const RESULT: &str = "web-demo-scope.json";
pub(crate) const COMPANY: &str = "web/wasm/pkg/company.wasm";
pub(crate) const CLI: &str = "web/wasm/pkg/fdcare.wasm";
pub(crate) const NETWORK_SHA256: &str =
    "8c6ac5d5ef7f8bc9b475237b82e127be3238cd4bdbe966b5a7ff3b81327184c3";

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
        "site-data",
        "site-package",
        "data",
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
        "client/clock",
        "client/twin",
        "client/engine",
        "chapters/company",
        "chapters/money",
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
        "figures/wait",
        "figures/lib",
        "figures/county",
        "figures/_counties",
        "figures/_twin",
        "figures/_find",
        "model/twin",
        "model/shift",
    ],
    // The company and CLI are rebuilt as their source advances. Require
    // their actual input digests on every run and the independently known
    // Sim replay output. The archived network and engine have fixed controls.
    assets: &[
        ("company_sha256", COMPANY, None),
        ("cli_sha256", CLI, None),
        ENGINE,
        (
            "census_sha256",
            "web/data/counties.json",
            Some("b3a8c51ecb3edad2b5f3c8c7227c12fea66aff05a0b201e709cd144759955db7"),
        ),
        (
            "deaths_sha256",
            "web/data/deaths.json",
            Some("65a4d3c2e50fc1be43e1b38478a93a6f8fd76d175c4d8744aa8bca2152fa2f8c"),
        ),
        ("network_sha256", "web/data/twin.bin", Some(NETWORK_SHA256)),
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

// Two historical cuts predate the canonical opening evidence. Retain the
// exact original writers and then those with partition-bound decisions
// and a separate opening (including cce5f2b). New builds must reproduce the
// account-bound credit. A reader digest alone cannot identify a writer.
fn practice_output(company_sha256: &str) -> &'static str {
    match company_sha256 {
        "5ffe582b4f783f3920d121aa8f5048ecb5fb1b0612855e8728712ace6f27c771"
        | "adf1988a6ac4d83adf57aa5ca00fc3f64e17d4f50124bf0f8b112acf4940c6dc" => {
            "85cdfb3e9bc86665dcfe95c7650b2e82ae359b75631f6114f1fdaa7aa1e87c19"
        }
        "90b8e6e7ac2983d3ec68b23341847d1b9b04f0c7ee76bf8552af9d4ed9a54360"
        | "a1847202b15660609bee4f36ec99a752d967c8f97ba3819df70292a28505c4f7"
        | "79be15bea9e070d94dae59fa328374cbeca15fb1edc4bc2c754dbb241b370f89" => {
            "f3a5ff005e7d97b9bf35830deb73a36db26376eb27b087ee28c1552986f4795e"
        }
        _ => "e128c8cedf1e65419d1b28fac9b8035462b18b25b4dbdaa9444f14f377185750",
    }
}

/// Snapshot the inputs before the probe. Never select the expected replay
/// from the output it reports. Missing inputs must still produce a failed log.
pub(crate) fn practice_checks(root: &Path) -> [(JsonPtr, JsonValue); 3] {
    let hash = |path: &str| std::fs::read(root.join(path)).ok().map(|b| sha256_hex(&b));
    let company = hash(COMPANY);
    let cli = hash(CLI);
    [
        ("/company_sha256", company.as_deref()),
        ("/cli_sha256", cli.as_deref()),
        ("/replay_output", company.as_deref().map(practice_output)),
    ]
    .map(|(path, value)| {
        (
            JsonPtr::new(path).expect("valid practice assertion path"),
            value.map_or(JsonValue::Null, JsonValue::str),
        )
    })
}

pub(crate) fn script() -> Script {
    let mut expect = REPLAY.expect();
    for (key, value) in [
        ("/role", JsonValue::str("owner-local-sim")),
        ("/records", JsonValue::Int(72)),
        ("/county_count", JsonValue::Int(3144)),
        ("/kalawao_bays", JsonValue::Int(0)),
        ("/mcpherson_bays", JsonValue::Int(1)),
        ("/bristol_bays", JsonValue::Int(4)),
        ("/rankin_pooled", JsonValue::Int(16)),
        (
            "/wall_minutes",
            JsonValue::Array(vec![
                JsonValue::Int(2820),
                JsonValue::Int(2880),
                JsonValue::Int(2940),
                JsonValue::Int(2850),
            ]),
        ),
        (
            "/refused_starts",
            JsonValue::Array(vec![
                JsonValue::str("NonexistentGap"),
                JsonValue::str("AmbiguousFoldWithoutOffset"),
            ]),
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
        description: "Check a Sim shift, clock changes, cooler sizes and January 22 networks"
            .into(),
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
    fn practice_replay_is_bound_to_the_writer_before_the_probe_runs() {
        let historical = "85cdfb3e9bc86665dcfe95c7650b2e82ae359b75631f6114f1fdaa7aa1e87c19";
        let separated = "f3a5ff005e7d97b9bf35830deb73a36db26376eb27b087ee28c1552986f4795e";
        let current = "e128c8cedf1e65419d1b28fac9b8035462b18b25b4dbdaa9444f14f377185750";
        for sha in [
            "5ffe582b4f783f3920d121aa8f5048ecb5fb1b0612855e8728712ace6f27c771",
            "adf1988a6ac4d83adf57aa5ca00fc3f64e17d4f50124bf0f8b112acf4940c6dc",
        ] {
            assert_eq!(practice_output(sha), historical);
            let changed = format!("0{}", &sha[1..]);
            assert_ne!(practice_output(&changed), historical);
        }
        for sha in [
            "90b8e6e7ac2983d3ec68b23341847d1b9b04f0c7ee76bf8552af9d4ed9a54360",
            "a1847202b15660609bee4f36ec99a752d967c8f97ba3819df70292a28505c4f7",
            "79be15bea9e070d94dae59fa328374cbeca15fb1edc4bc2c754dbb241b370f89",
        ] {
            assert_eq!(practice_output(sha), separated);
            assert_eq!(practice_output(&format!("0{}", &sha[1..])), current);
        }
        for sha in [
            "3d9aafa27f17dd87a36aea9f4a93100a5f744bcf2e16fbe7cd4a36a17f62890f",
            "4c4026a548ed785af91f64d00b1e8f9c8625a76ed68cddb047fb36386e86eeef",
        ] {
            assert_eq!(practice_output(sha), current);
        }
        assert_ne!(historical, separated);
        assert_ne!(separated, current);
        assert_ne!(historical, current);
    }

    #[test]
    fn scope_requires_the_local_edition_and_refuses_arguments() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(REPLAY.intact(root));
        let missing = root.join("target/test-tmp/missing-web-demo-scope");
        assert!(
            practice_checks(&missing)
                .iter()
                .all(|(_, v)| *v == JsonValue::Null)
        );
        assert_eq!(execute_in_sandbox(&["--site".into()], &missing, root).0, 2);
        assert_eq!(execute_in_sandbox(&[], &missing, &missing).0, 8);
        assert!(!missing.join(RESULT).exists());
    }
}
