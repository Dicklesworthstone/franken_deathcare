//! Bit-exact origin golden verification for L-05 (`FD-MINE-00`, `GATE-LIFT-01`, `BD-027`).
//!
//! Compares live recomputation of all 6 components across all 7 L-05 lifted files against
//! `origin_archive/goldens/l05_claim_algebra.toml` (generated directly from unmodified
//! `franken_mining @ 0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`), verifies the P-9 receipt digest
//! of the golden file, and runs full deathcare `RefClassRegistry` / `EpsilonContamination`
//! validation tests (replacing the excluded mining-fixture unit test block in `lift/refclass.rs`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_claim::lift::evaluate_l05_golden_components;
use fdcare_claim::lift::refclass::{
    EpsilonContamination, RefClassId, RefClassRegistry, RefClassStatus,
};
use fdcare_core::ids::Digest32;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crate lives under repo_root/crates/fdcare-claim")
        .to_path_buf()
}

fn parse_golden_file(raw: &str) -> (String, BTreeMap<String, String>) {
    let mut global_digest = String::new();
    let mut components = BTreeMap::new();
    let mut cur_name: Option<String> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("global_digest")
            && let Some(val) = rest
                .split_once('=')
                .map(|(_, v)| v.trim().trim_matches('"'))
        {
            global_digest = val.to_string();
        } else if let Some(rest) = trimmed.strip_prefix("name")
            && let Some(val) = rest
                .split_once('=')
                .map(|(_, v)| v.trim().trim_matches('"'))
        {
            cur_name = Some(val.to_string());
        } else if let Some(rest) = trimmed.strip_prefix("blake3")
            && let Some(val) = rest
                .split_once('=')
                .map(|(_, v)| v.trim().trim_matches('"'))
            && let Some(name) = cur_name.take()
        {
            components.insert(name, val.to_string());
        }
    }
    (global_digest, components)
}

#[test]
fn l05_lift_matches_origin_generated_golden_bit_for_bit() {
    let root = repo_root();
    let golden_path = root.join("origin_archive/goldens/l05_claim_algebra.toml");
    let raw_bytes =
        fs::read(&golden_path).expect("read origin_archive/goldens/l05_claim_algebra.toml");
    let file_b3 = Digest32::blake3(&raw_bytes).to_hex();

    // Cross-check the file BLAKE3 against the P-9 receipt for FD-MINE-00.
    let receipt_raw = fs::read_to_string(root.join("origin_archive/receipts/FD-MINE-00.toml"))
        .expect("read origin_archive/receipts/FD-MINE-00.toml");
    assert!(
        receipt_raw.contains(&format!("blake3 = \"{file_b3}\"")),
        "FD-MINE-00 receipt does not pin golden file BLAKE3 {file_b3}"
    );

    let raw_text = std::str::from_utf8(&raw_bytes).expect("golden TOML UTF-8");
    let (expected_global, expected_components) = parse_golden_file(raw_text);
    assert_eq!(expected_global.len(), 64, "missing global_digest in golden");
    assert_eq!(
        expected_components.len(),
        6,
        "expected 6 component digests covering all 7 L-05 files"
    );

    let (live_global, live_components) = evaluate_l05_golden_components();
    for (name, live_hex) in &live_components {
        let exp_hex = expected_components
            .get(*name)
            .unwrap_or_else(|| panic!("missing component '{name}' in l05_claim_algebra.toml"));
        assert_eq!(
            live_hex, exp_hex,
            "L-05 component '{name}' drifted from unmodified origin franken_mining @ 0647adfd"
        );
    }
    assert_eq!(
        live_global, expected_global,
        "L-05 global_digest drifted from unmodified origin franken_mining @ 0647adfd"
    );
}

#[test]
fn l05_refclass_gb32_blending_and_malformed_registry_refusals() {
    // Replaces the mining-fixture #[cfg(test)] block excluded from lift/refclass.rs with
    // deathcare-native reference-class registries and full GB-32/refusal verification.
    let deathcare_toml = r#"
schema_version = 1
[[refclass]]
id = "REFCLASS-CREMATORY-BUILD"
domain = "capex"
population = "us-ca-crematory-installs"
n = 38
period = "2010-2025"
inclusion_rule = "permitted-retort-installations"
similarity_justification = "same permitting and refractory-overrun regime"
status = "verified"
epsilon_bps = 2500
ref_mean_multiplier_bps = 12800
ref_std_multiplier_bps = 3500
source_document = "deathcare-capex-refclass-2026"
source_e_ids = "E001"

[[refclass]]
id = "REFCLASS-WINTER-SURGE"
domain = "mortality"
population = "regional-mmwr-excess"
n = 15
period = "2010-2025"
inclusion_rule = "cdc-wonder-final-vintages"
similarity_justification = "respiratory peak variance"
status = "unverified"
epsilon_bps = 1500
ref_mean_multiplier_bps = 11000
ref_std_multiplier_bps = 2500
source_document = "deathcare-surge-prelim"
source_e_ids = "E002"
"#;

    let reg = RefClassRegistry::parse(deathcare_toml).expect("valid deathcare refclass registry");
    assert_eq!(reg.len(), 2);

    // Non-zero epsilon without RefClassId MUST refuse (FMINE-REF-205, exit 3).
    let err = EpsilonContamination::try_new(None, 2500).expect_err("eps>0 without RefClass");
    assert_eq!((err.code, err.exit_code), ("FMINE-REF-205", 3));

    // Zero epsilon without RefClassId is identity.
    let zero = EpsilonContamination::try_new(None, 0).expect("eps=0 identity");
    assert_eq!(zero.blend_moments(1000.0, 120.0).unwrap(), (1000.0, 120.0));

    // Out-of-range epsilon > 10000 refuses (no silent clamping).
    assert_eq!(
        EpsilonContamination::try_new(None, 10_001)
            .unwrap_err()
            .code,
        "FMINE-REF-109"
    );

    // Unregistered RefClass refuses with FMINE-REF-201.
    assert_eq!(
        EpsilonContamination::from_registry(&reg, "REFCLASS-UNKNOWN-999", None)
            .unwrap_err()
            .code,
        "FMINE-REF-201"
    );

    // Exact GB-32 blend math: base N(1000, 100^2), eps=0.25, mean_mult=1.28, std_mult=0.35.
    let rc = EpsilonContamination::from_registry(&reg, "REFCLASS-CREMATORY-BUILD", None).unwrap();
    assert_eq!(rc.status(), Some(RefClassStatus::Verified));
    let (mu, sd) = rc.blend_moments(1000.0, 100.0).unwrap();
    assert!((mu - 1070.0).abs() < 1e-12, "mu={mu}");
    assert!((sd - 52_825.0_f64.sqrt()).abs() < 1e-11, "sd={sd}");

    // Non-positive base_mean with eps > 0 refuses (FMINE-REF-109).
    assert_eq!(
        rc.blend_moments(0.0, 100.0).unwrap_err().code,
        "FMINE-REF-109"
    );
    assert_eq!(
        rc.blend_moments(-50.0, 100.0).unwrap_err().code,
        "FMINE-REF-109"
    );

    // Unverified row parses cleanly with Unverified status.
    let unv = EpsilonContamination::from_registry(&reg, "REFCLASS-WINTER-SURGE", None).unwrap();
    assert_eq!(unv.status(), Some(RefClassStatus::Unverified));

    // Malformed IDs, duplicate rows, and unknown TOML fields refuse (FMINE-REF-107).
    assert!(RefClassId::parse("CREMATORY-BUILD").is_err());
    assert!(RefClassId::parse("REFCLASS-").is_err());
    assert!(RefClassId::parse("REFCLASS-lower").is_err());
    assert!(RefClassStatus::parse("draft").is_err());

    let dup = format!(
        "{deathcare_toml}\n[[refclass]]\nid = \"REFCLASS-CREMATORY-BUILD\"\ndomain = \"d\"\npopulation = \"p\"\nn = 5\nperiod = \"2020-2025\"\ninclusion_rule = \"r\"\nsimilarity_justification = \"j\"\nstatus = \"verified\"\nepsilon_bps = 1000\nref_mean_multiplier_bps = 11000\nref_std_multiplier_bps = 2000\nsource_document = \"d\"\nsource_e_ids = \"E001\"\n"
    );
    assert_eq!(
        RefClassRegistry::parse(&dup).unwrap_err().code,
        "FMINE-REF-107"
    );

    let typo = deathcare_toml.replace(
        "source_e_ids = \"E002\"",
        "source_e_ids = \"E002\"\nextra_typo = \"bad\"",
    );
    assert_eq!(
        RefClassRegistry::parse(&typo).unwrap_err().code,
        "FMINE-REF-107"
    );
}
