//! Golden verification suite for lifts `L-02`, `L-03`, and `L-04` (`plan §30.7`, `BD-022`, `GATE-LIFT-01`).
//!
//! Verifies:
//! 1. `L-02` (`fdcare_core::lift::det`): bit-exact parity against origin-generated 10^4-argument
//!    goldens (`origin_archive/goldens/l02_det_10k.toml`), explicitly covering subnormals, `±0.0`,
//!    `±inf`, quiet `NaN`, and Payne-Hanek large-argument trig reduction.
//! 2. `L-03` (`fdcare_core::lift::philox`): bit-exact parity against origin-generated
//!    `10^4 draws x 16 keys` goldens (`origin_archive/goldens/l03_philox_10k_x16.toml`), Random123
//!    KAT vectors, and `philox4x32_10_batch::<8>` scalar parity across all 16 keys.
//! 3. `L-04` (`fdcare_core::lift::eproc`): bit-exact parity against origin-generated e-paths
//!    (`origin_archive/goldens/l04_eproc_paths.toml`) across betting e-process, pairwise race,
//!    Gaussian mixture CS, combiners/e-BH, Bernoulli mixture CS, and conformal hardening.
//! 4. Provenance headers, `registries/lifts.toml` reconciliation, and `fs_obs` / `fs_surrogate`
//!    exclusion from `L-04` (`X2 §3.7`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::lift::golden_vectors::{
    L03_PHILOX_KEYS, build_det_10k_args, evaluate_l02_det_10k, evaluate_l03_philox_10k_x16,
    evaluate_l04_eproc_paths,
};
use fdcare_core::lift::{
    FD_FSIM_LIFT_REV, L02_META, L02_SOURCE_TEXTS, L03_META, L03_SOURCE_TEXT, L04_META,
    L04_SOURCE_TEXTS, M0_FD_FSIM_LIFTS, det, philox,
};
use fdcare_core::registry::{Milestone, TomlValue, load_lifts, parse_toml};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("fdcare-core lives under crates/fdcare-core")
        .to_path_buf()
}

#[test]
fn golden_l02_det_10k_args_including_subnormals_signed_zero_nan_inf_bit_exact() {
    let args = build_det_10k_args();
    assert_eq!(args.len(), 10_000);

    // Explicit edge-case coverage checks in the 10^4 sweep.
    assert!(args.iter().any(|x| x.to_bits() == 0x0000_0000_0000_0000)); // +0.0
    assert!(args.iter().any(|x| x.to_bits() == 0x8000_0000_0000_0000)); // -0.0
    assert!(
        args.iter()
            .any(|x| x.is_subnormal() && x.is_sign_positive())
    );
    assert!(
        args.iter()
            .any(|x| x.is_subnormal() && x.is_sign_negative())
    );
    assert!(args.iter().any(|x| x.is_infinite() && x.is_sign_positive()));
    assert!(args.iter().any(|x| x.is_infinite() && x.is_sign_negative()));
    assert!(args.iter().any(|x| x.is_nan()));
    assert!(args.iter().any(|x| x.abs() > 1_048_576.0 && x.is_finite()));

    // Verify specific IEEE-754 edge semantics directly.
    assert_eq!(det::exp(0.0).to_bits(), 1.0_f64.to_bits());
    assert_eq!(det::exp(-0.0).to_bits(), 1.0_f64.to_bits());
    assert_eq!(det::exp(f64::INFINITY), f64::INFINITY);
    assert_eq!(det::exp(f64::NEG_INFINITY), 0.0);
    assert!(det::exp(f64::NAN).is_nan());
    assert_eq!(det::sin(0.0).to_bits(), 0.0_f64.to_bits());
    assert_eq!(det::sin(-0.0).to_bits(), 0.0_f64.to_bits()); // exact origin fs-math behavior
    assert!(det::sin(f64::INFINITY).is_nan());
    assert!(det::ln(-1.0).is_nan());
    assert_eq!(det::ln(0.0), f64::NEG_INFINITY);

    // Bit-exact comparison against origin-generated golden file.
    let golden_path = repo_root().join("origin_archive/goldens/l02_det_10k.toml");
    let raw = fs::read_to_string(&golden_path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", golden_path.display()));
    let doc = parse_toml(&raw).expect("parse l02_det_10k.toml");

    let eval = evaluate_l02_det_10k();
    assert_eq!(
        doc.get_path(&["meta", "arg_count"])
            .and_then(TomlValue::as_usize),
        Some(eval.arg_count)
    );
    assert_eq!(
        doc.get_path(&["meta", "args_digest"])
            .and_then(TomlValue::as_str),
        Some(eval.args_digest.as_str())
    );
    assert_eq!(
        doc.get_path(&["meta", "global_digest"])
            .and_then(TomlValue::as_str),
        Some(eval.global_digest.as_str())
    );

    let fns = doc
        .get("function")
        .and_then(TomlValue::as_array)
        .expect("[[function]] rows");
    assert_eq!(fns.len(), eval.functions.len());
    for (row, (name, got_hex)) in fns.iter().zip(eval.functions.iter()) {
        let tbl = row.as_table().expect("function table");
        assert_eq!(tbl.get("name").and_then(TomlValue::as_str), Some(*name));
        assert_eq!(
            tbl.get("blake3").and_then(TomlValue::as_str),
            Some(got_hex.as_str()),
            "L-02 bit-exact mismatch for det::{name}"
        );
    }
}

#[test]
fn golden_l03_philox_10k_draws_x_16_keys_and_batch_parity_bit_exact() {
    // 1. Random123 KAT vectors
    assert_eq!(
        philox::philox4x32_10([0, 0, 0, 0], [0, 0]),
        [0x6627_e8d5, 0xe169_c58d, 0xbc57_ac4c, 0x9b00_dbd8]
    );
    assert_eq!(
        philox::philox4x32_10([0xffff_ffff; 4], [0xffff_ffff; 2]),
        [0x408f_276d, 0x41c8_3b0e, 0xa20b_c7c6, 0x6d54_51fd]
    );
    assert_eq!(
        philox::philox4x32_10(
            [0x243f_6a88, 0x85a3_08d3, 0x1319_8a2e, 0x0370_7344],
            [0xa409_3822, 0x299f_31d0]
        ),
        [0xd16c_fe09, 0x94fd_cceb, 0x5001_e420, 0x2412_6ea1]
    );

    // 2. Batch-8 scalar parity across all 16 keys
    for (key_idx, &key) in L03_PHILOX_KEYS.iter().enumerate() {
        let ctrs: [[u32; 4]; 8] = core::array::from_fn(|lane| {
            let draw = lane as u32;
            [draw, key_idx as u32, draw.wrapping_mul(0x9E37_79B9), 0]
        });
        let batched = philox::philox4x32_10_batch::<8>(&ctrs, key);
        for (lane, ctr) in ctrs.iter().enumerate() {
            assert_eq!(
                batched[lane],
                philox::philox4x32_10(*ctr, key),
                "batch parity mismatch key={key_idx} lane={lane}"
            );
        }
    }

    // 3. Bit-exact 10^4 draws x 16 keys against origin-generated golden file
    let golden_path = repo_root().join("origin_archive/goldens/l03_philox_10k_x16.toml");
    let raw = fs::read_to_string(&golden_path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", golden_path.display()));
    let doc = parse_toml(&raw).expect("parse l03_philox_10k_x16.toml");

    let eval = evaluate_l03_philox_10k_x16();
    assert_eq!(eval.draws_per_key, 10_000);
    assert_eq!(eval.per_key_digests.len(), 16);
    assert_eq!(
        doc.get_path(&["meta", "global_digest"])
            .and_then(TomlValue::as_str),
        Some(eval.global_digest.as_str())
    );

    let key_rows = doc
        .get("key")
        .and_then(TomlValue::as_array)
        .expect("[[key]] rows");
    assert_eq!(key_rows.len(), 16);
    for (row, (idx, _, got_hex)) in key_rows.iter().zip(eval.per_key_digests.iter()) {
        let tbl = row.as_table().expect("key table");
        assert_eq!(tbl.get("index").and_then(TomlValue::as_usize), Some(*idx));
        assert_eq!(
            tbl.get("blake3").and_then(TomlValue::as_str),
            Some(got_hex.as_str()),
            "L-03 Philox bit-exact mismatch for key index {idx}"
        );
    }
}

#[test]
fn golden_l04_eproc_paths_bit_exact_and_fs_obs_excluded() {
    // 1. Bit-exact e-paths against origin-generated golden file
    let golden_path = repo_root().join("origin_archive/goldens/l04_eproc_paths.toml");
    let raw = fs::read_to_string(&golden_path)
        .unwrap_or_else(|e| panic!("missing {}: {e}", golden_path.display()));
    let doc = parse_toml(&raw).expect("parse l04_eproc_paths.toml");

    let eval = evaluate_l04_eproc_paths();
    assert_eq!(
        doc.get_path(&["meta", "global_digest"])
            .and_then(TomlValue::as_str),
        Some(eval.global_digest.as_str())
    );
    let path_rows = doc
        .get("path")
        .and_then(TomlValue::as_array)
        .expect("[[path]] rows");
    assert_eq!(path_rows.len(), eval.paths.len());
    for (row, (name, got_hex)) in path_rows.iter().zip(eval.paths.iter()) {
        let tbl = row.as_table().expect("path table");
        assert_eq!(tbl.get("name").and_then(TomlValue::as_str), Some(*name));
        assert_eq!(
            tbl.get("blake3").and_then(TomlValue::as_str),
            Some(got_hex.as_str()),
            "L-04 eproc bit-exact mismatch for path '{name}'"
        );
    }

    // 2. Verify L-04 excludes `fs_obs` tests and `fs_surrogate` / `fs_obs` dev-deps (X2 §3.7).
    for (origin_path, text) in L04_SOURCE_TEXTS {
        // Strip E028 provenance header (first 6 `//!` lines) before checking code body.
        let body: String = text.lines().skip(6).collect::<Vec<_>>().join("\n");
        assert!(
            !body.contains("fs_obs::"),
            "L-04 file '{origin_path}' must exclude fs_obs-dependent tests"
        );
        assert!(
            !body.contains("fs_surrogate"),
            "L-04 file '{origin_path}' must exclude fs_surrogate"
        );
        assert!(
            !body.contains("fs_rand::"),
            "L-04 file '{origin_path}' must exclude fs_rand test dependency"
        );
    }
    let core_toml = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
        .expect("read fdcare-core/Cargo.toml");
    assert!(!core_toml.contains("fs-obs"));
    assert!(!core_toml.contains("fs-surrogate"));
}

#[test]
fn lifts_l02_to_l04_provenance_headers_and_registry_rows_match() {
    let root = repo_root();
    let lifts_raw =
        fs::read_to_string(root.join("registries/lifts.toml")).expect("read registries/lifts.toml");
    let doc = parse_toml(&lifts_raw).expect("parse registries/lifts.toml");
    let (lifts, _) = load_lifts(&doc, Milestone::M0).expect("load M0 lifts");

    for meta in M0_FD_FSIM_LIFTS {
        let row = lifts
            .iter()
            .find(|r| r.id == meta.id)
            .unwrap_or_else(|| panic!("registries/lifts.toml missing row {}", meta.id));
        assert_eq!(row.origin, meta.origin);
        assert_eq!(row.rev, FD_FSIM_LIFT_REV);
        assert_eq!(row.rev.len(), 40);
        assert_eq!(row.lines, meta.lines);
        assert_eq!(row.target, meta.target);
        assert_eq!(row.golden, meta.golden);
        let expected_paths: Vec<String> = meta.paths.iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(row.paths, expected_paths);
    }

    // Check E028 provenance headers on every L-02, L-03, L-04 lifted file.
    for ((origin_path, text), expected_blob) in
        L02_SOURCE_TEXTS.iter().zip(L02_META.blob_ids.iter())
    {
        let header: String = text.lines().take(6).collect::<Vec<_>>().join("\n");
        assert!(header.contains(&format!("Provenance: frankensim {origin_path}")));
        assert!(header.contains(FD_FSIM_LIFT_REV));
        assert!(header.contains(expected_blob));
        assert!(header.contains("FD-FSIM-LIFT") && header.contains("L-02"));
        assert!(header.contains("MIT-with-OpenAI-Anthropic-Rider"));
    }

    {
        let header: String = L03_SOURCE_TEXT
            .lines()
            .take(6)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(header.contains("Provenance: frankensim crates/fs-rand/src/philox.rs"));
        assert!(header.contains(FD_FSIM_LIFT_REV));
        assert!(header.contains(L03_META.blob_ids[0]));
        assert!(header.contains("FD-FSIM-LIFT") && header.contains("L-03"));
        assert!(header.contains("MIT-with-OpenAI-Anthropic-Rider"));
    }

    for ((origin_path, text), expected_blob) in
        L04_SOURCE_TEXTS.iter().zip(L04_META.blob_ids.iter())
    {
        let header: String = text.lines().take(6).collect::<Vec<_>>().join("\n");
        assert!(header.contains(&format!("Provenance: frankensim {origin_path}")));
        assert!(header.contains(FD_FSIM_LIFT_REV));
        assert!(header.contains(expected_blob));
        assert!(header.contains("FD-FSIM-LIFT") && header.contains("L-04"));
        assert!(header.contains("MIT-with-OpenAI-Anthropic-Rider"));
    }
}
