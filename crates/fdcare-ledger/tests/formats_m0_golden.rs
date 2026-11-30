//! Frozen M0 binary format golden verification (`golden:formats-m0`, `ADR-LEDGER-03`, `BD-034`).
//!
//! Strictly verifies all 12 frozen M0 binary format goldens under `goldens/formats/*.golden.toml`
//! against the **real** encoders and decoders in `fdcare-ledger`, `fdcare-claim`, `fdcare-core`,
//! and `FMT-SEALER-1`:
//! - Never auto-regenerates goldens silently (a drift fails the test loudly naming the format).
//! - Runs all 12 bounded zero-panic binary decoder fuzz targets (`fuzz:fmt-*-1`, 500 iterations each).
//! - Verifies all mandatory `BD-034` `FMT-SCALAR-1` fixtures (NaN, ±inf, -0, unordered quantiles,
//!   1.01 probability sum, subnormal bit-exact preservation, i128 decimal strings, oversized length
//!   bomb -> 248, lossless hex-float text round-trip).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_ledger::formats::{
    FROZEN_M0_BINARY_FORMATS, VecFormatTraceSink, build_all_frozen_binary_bundles,
    run_all_binary_fuzzers, verify_bd034_scalar_fixtures, verify_pinned_golden_toml,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

#[test]
fn golden_formats_m0_all_12_binary_formats_match_real_encoders_and_decoders() {
    let bundles = build_all_frozen_binary_bundles().expect("build all 12 frozen binary bundles");
    assert_eq!(bundles.len(), FROZEN_M0_BINARY_FORMATS.len());

    let root = repo_root();
    let dir = root.join("goldens").join("formats");
    let mut sink = VecFormatTraceSink::new();

    for bundle in &bundles {
        let path = dir.join(format!("{}.golden.toml", bundle.format_id));
        let raw = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "missing frozen golden for {} at {}: {e}",
                bundle.format_id,
                path.display()
            )
        });
        verify_pinned_golden_toml(&raw, bundle, &mut sink).unwrap_or_else(|err| {
            panic!(
                "frozen format {} failed verification against {}: {err}",
                bundle.format_id,
                path.display()
            )
        });
    }
    assert_eq!(sink.events.len(), 12);
}

#[test]
fn bd034_fmt_scalar_1_required_fixtures_pass() {
    verify_bd034_scalar_fixtures().expect("BD-034 FMT-SCALAR-1 fixtures must pass");
}

#[test]
fn all_12_binary_decoder_fuzz_targets_run_bounded_zero_panic() {
    let mut sink = VecFormatTraceSink::new();
    let reports = run_all_binary_fuzzers(500, 0xBD34_2026, &mut sink)
        .expect("all 12 binary fuzzers must succeed without panicking");
    assert_eq!(reports.len(), 12);
    for (rep, &(expected_id, expected_target)) in
        reports.iter().zip(FROZEN_M0_BINARY_FORMATS.iter())
    {
        assert_eq!(rep.format_id, expected_id);
        assert_eq!(rep.fuzz_target, expected_target);
        assert_eq!(rep.iterations, 500);
        assert!(
            rep.decoded_ok >= 1,
            "{} fuzzer must decode >= 1 valid seed",
            rep.format_id
        );
        assert!(
            rep.refused >= 150,
            "{} fuzzer must refuse malformed adversarial inputs",
            rep.format_id
        );
    }
}
