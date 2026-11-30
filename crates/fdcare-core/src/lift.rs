//! Audited file lifts L-01..L-04 from `FD-FSIM-LIFT` (plan §30.7; `INV-SCOPE-3`).
//!
//! Lifted files under `lift/` are extracted strictly via `git show <40-char-rev>:<path>`
//! from their pinned origin repository, carry an E028 provenance header, and are never
//! edited in place (`FDCARE-REF-527 LiftDrift`). The authoritative `FMT-LIFT-1` registry
//! rows live in `registries/lifts.toml` (App. H.16).
//!
//! Landed under `FD-FSIM-LIFT` (`frankensim @ 09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23`):
//! - **L-01** (`fdcare-core::lift::hash`, BD-012): `crates/fs-blake3/src/lib.rs` (806 lines;
//!   `identity.rs` excluded).
//! - **L-02** (`fdcare-core::lift::det`, BD-022): `crates/fs-math/src/{det,det/extended,dd,eft,payne}.rs`
//!   (1,702 lines; BitwisePortable transcendentals — no platform libm).
//! - **L-03** (`fdcare-core::lift::philox`, BD-022): `crates/fs-rand/src/philox.rs` (171 lines;
//!   counter-based Philox4x32-10 RNG).
//! - **L-04** (`fdcare-core::lift::eproc`, BD-022): `crates/fs-eproc/src/{lib,bernoulli,hardening}.rs`
//!   (1,399 lines; anytime-valid e-processes, mixture CS, e-BH, conformal hardening; leaves out
//!   `fs_obs`-dependent tests and `fs-obs`/`fs-surrogate` dev-dependencies per X2 §3.7).

// Never auto-format lifted modules in place (`INV-SCOPE-3`, `FDCARE-REF-527 LiftDrift`).
#[rustfmt::skip]
pub mod dd;
#[rustfmt::skip]
pub mod det;
#[rustfmt::skip]
pub mod eft;
#[rustfmt::skip]
pub mod eproc;
#[rustfmt::skip]
pub mod hash;
#[rustfmt::skip]
pub mod payne;
#[rustfmt::skip]
pub mod philox;

pub use crate::ids::{Digest32, Sha256};

/// Structured metadata matching one `[[lift]]` row in `registries/lifts.toml` (`FMT-LIFT-1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LiftEntryMeta {
    pub id: &'static str,
    pub origin: &'static str,
    pub rev: &'static str,
    pub stack_row: &'static str,
    pub paths: &'static [&'static str],
    pub blob_ids: &'static [&'static str],
    pub lines: usize,
    pub target: &'static str,
    pub closure_fact: &'static str,
    pub golden: &'static str,
    pub excluded_paths: &'static [&'static str],
}

/// Pinned `FD-FSIM-LIFT` commit in `frankensim` (P-9 full 40-character SHA-1).
pub const FD_FSIM_LIFT_REV: &str = "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23";

/// Metadata for lift `L-01` (`FD-FSIM-LIFT`, plan §30.7; reconciled with `registries/lifts.toml`).
pub const L01_META: LiftEntryMeta = LiftEntryMeta {
    id: "L-01",
    origin: "frankensim",
    rev: FD_FSIM_LIFT_REV,
    stack_row: "FD-FSIM-LIFT",
    paths: &["crates/fs-blake3/src/lib.rs"],
    blob_ids: &["5cf0614a86d6ec7cf17a43b0e345ef74a6575a50"],
    lines: 806,
    target: "fdcare-core::lift::hash",
    closure_fact: "no deps",
    golden: "golden:l-01-blake3",
    excluded_paths: &["crates/fs-blake3/src/identity.rs"],
};

/// Metadata for lift `L-02` (`FD-FSIM-LIFT`, plan §30.7, BD-022; reconciled with `registries/lifts.toml`).
pub const L02_META: LiftEntryMeta = LiftEntryMeta {
    id: "L-02",
    origin: "frankensim",
    rev: FD_FSIM_LIFT_REV,
    stack_row: "FD-FSIM-LIFT",
    paths: &[
        "crates/fs-math/src/det.rs",
        "crates/fs-math/src/det/extended.rs",
        "crates/fs-math/src/dd.rs",
        "crates/fs-math/src/eft.rs",
        "crates/fs-math/src/payne.rs",
    ],
    blob_ids: &[
        "ce83aeb66d3402b14f0c6ec810b4ff37b5621609",
        "dff073dc98fb5df9205cc4e3b44363c5ba560e65",
        "641afff00e01a304311c39b9fc26379c61f39b04",
        "0f537e784003ecbb73c8f0b33f610f34434ea27f",
        "4773254f5c49dcdb4f2a2d2aaf120b647664e3f5",
    ],
    lines: 1702,
    target: "fdcare-core::lift::det",
    closure_fact: "payne, eft",
    golden: "golden:l-02-det-10k",
    excluded_paths: &[],
};

/// Metadata for lift `L-03` (`FD-FSIM-LIFT`, plan §30.7, BD-022; reconciled with `registries/lifts.toml`).
pub const L03_META: LiftEntryMeta = LiftEntryMeta {
    id: "L-03",
    origin: "frankensim",
    rev: FD_FSIM_LIFT_REV,
    stack_row: "FD-FSIM-LIFT",
    paths: &["crates/fs-rand/src/philox.rs"],
    blob_ids: &["bff6d92486d892cf35346bdbeb8404bcc4dfb853"],
    lines: 171,
    target: "fdcare-core::lift::philox",
    closure_fact: "self-contained",
    golden: "golden:l-03-philox-10k-x16",
    excluded_paths: &[],
};

/// Metadata for lift `L-04` (`FD-FSIM-LIFT`, plan §30.7, BD-022; reconciled with `registries/lifts.toml`).
pub const L04_META: LiftEntryMeta = LiftEntryMeta {
    id: "L-04",
    origin: "frankensim",
    rev: FD_FSIM_LIFT_REV,
    stack_row: "FD-FSIM-LIFT",
    paths: &[
        "crates/fs-eproc/src/lib.rs",
        "crates/fs-eproc/src/bernoulli.rs",
        "crates/fs-eproc/src/hardening.rs",
    ],
    blob_ids: &[
        "05a630024cd72edc8518f0e1ae3fbf572be6dbff",
        "8d30fec41cbd572f3dcd17802b7cfc8ab660494b",
        "fc50a17d49d8c539261206ecf4694c2e1816855c",
    ],
    lines: 1399,
    target: "fdcare-core::lift::eproc",
    closure_fact: "L-02 (lib.rs:32)",
    golden: "golden:l-04-eproc-paths",
    excluded_paths: &[
        "crates/fs-eproc/src/lib.rs#cfg(test)[fs_obs]",
        "crates/fs-eproc/Cargo.toml#dev-dependencies[fs-obs,fs-surrogate]",
    ],
};

/// All M0 `FD-FSIM-LIFT` rows landed in `fdcare-core::lift` (`L-01..L-04`).
pub const M0_FD_FSIM_LIFTS: &[&LiftEntryMeta] = &[&L01_META, &L02_META, &L03_META, &L04_META];

/// Verbatim lifted source text of `crates/fdcare-core/src/lift/hash.rs` for mechanical
/// provenance inspection by `golden:l-01-blake3` and `GATE-LIFT-01`.
pub const L01_SOURCE_TEXT: &str = include_str!("lift/hash.rs");

/// Verbatim lifted source texts for `L-02` (`det`, `det/extended`, `dd`, `eft`, `payne`).
pub const L02_SOURCE_TEXTS: &[(&str, &str)] = &[
    ("crates/fs-math/src/det.rs", include_str!("lift/det.rs")),
    (
        "crates/fs-math/src/det/extended.rs",
        include_str!("lift/det/extended.rs"),
    ),
    ("crates/fs-math/src/dd.rs", include_str!("lift/dd.rs")),
    ("crates/fs-math/src/eft.rs", include_str!("lift/eft.rs")),
    ("crates/fs-math/src/payne.rs", include_str!("lift/payne.rs")),
];

/// Verbatim lifted source text for `L-03` (`philox`).
pub const L03_SOURCE_TEXT: &str = include_str!("lift/philox.rs");

/// Verbatim lifted source texts for `L-04` (`eproc`, `bernoulli`, `hardening`).
pub const L04_SOURCE_TEXTS: &[(&str, &str)] = &[
    ("crates/fs-eproc/src/lib.rs", include_str!("lift/eproc.rs")),
    (
        "crates/fs-eproc/src/bernoulli.rs",
        include_str!("lift/eproc/bernoulli.rs"),
    ),
    (
        "crates/fs-eproc/src/hardening.rs",
        include_str!("lift/eproc/hardening.rs"),
    ),
];

/// Shared deterministic golden-vector evaluators for `GATE-LIFT-01` (`L-01..L-04`).
///
/// Both `crates/fdcare-core/tests/lifts_l02_l04_golden.rs` and `xtask check-lifts` evaluate
/// these functions directly against the origin-generated golden files stored under
/// `origin_archive/goldens/`.
pub mod golden_vectors {
    use super::{dd::Dd, det, eproc, hash, philox};

    /// Canonical IEEE-754 bit encoding that preserves `+0.0` vs `-0.0`, every subnormal bit,
    /// every finite mantissa/exponent bit, `+inf` vs `-inf`, and canonicalizes NaN payload
    /// sign/bits across `aarch64` and `x86_64`.
    #[must_use]
    pub fn canonical_f64_bits(v: f64) -> u64 {
        if v.is_nan() {
            0x7ff8_0000_0000_0000
        } else {
            v.to_bits()
        }
    }

    fn push_f64(h: &mut hash::Blake3, v: f64) {
        h.update(&canonical_f64_bits(v).to_le_bytes());
    }

    fn push_bool(h: &mut hash::Blake3, b: bool) {
        h.update(&[u8::from(b)]);
    }

    fn push_u64(h: &mut hash::Blake3, v: u64) {
        h.update(&v.to_le_bytes());
    }

    /// Official BLAKE3 + `derive_key` test vector lengths for `L-01`.
    pub const L01_VECTOR_LENS: &[usize] = &[0, 1, 64, 1023, 1024, 1025, 2048, 4097];

    /// Official BLAKE3 `derive_key` context string for `L-01`.
    pub const L01_DERIVE_CTX: &str = "BLAKE3 2019-12-27 16:29:52 test vectors context";

    /// Evaluate all `L-01` official BLAKE3 + `derive_key` vectors -> `(len, hash_hex, derive_hex)`.
    #[must_use]
    pub fn evaluate_l01_vectors() -> Vec<(usize, String, String)> {
        L01_VECTOR_LENS
            .iter()
            .map(|&len| {
                let input: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
                let h = hash::hash_bytes(&input).to_hex();
                let dk = hash::hash_domain(L01_DERIVE_CTX, &input).to_hex();
                (len, h, dk)
            })
            .collect()
    }

    /// Deterministic 10,000-argument sweep for `L-02` (`det`) covering subnormals, `±0.0`,
    /// `±inf`, quiet `NaN`, `±π/4`, `±π/2`, `±π`, Cody-Waite / Payne-Hanek `±2^20` boundaries,
    /// huge Payne-Hanek arguments, and Philox-stratified scales across the IEEE-754 domain.
    #[must_use]
    pub fn build_det_10k_args() -> Vec<f64> {
        let mut args = Vec::with_capacity(10_000);
        let specials: &[f64] = &[
            0.0,
            -0.0,
            f64::from_bits(1),
            f64::from_bits(0x8000_0000_0000_0001),
            f64::from_bits(0x0000_0000_ffff_ffff),
            f64::from_bits(0x000f_ffff_ffff_ffff),
            f64::from_bits(0x800f_ffff_ffff_ffff),
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            1e-300,
            -1e-300,
            1e-154,
            -1e-154,
            1e-16,
            -1e-16,
            1e-8,
            -1e-8,
            1e-4,
            -1e-4,
            0.125,
            -0.125,
            0.25,
            -0.25,
            0.5,
            -0.5,
            core::f64::consts::FRAC_1_SQRT_2,
            -core::f64::consts::FRAC_1_SQRT_2,
            core::f64::consts::LN_2,
            -core::f64::consts::LN_2,
            core::f64::consts::FRAC_PI_4,
            -core::f64::consts::FRAC_PI_4,
            1.0,
            -1.0,
            core::f64::consts::SQRT_2,
            -core::f64::consts::SQRT_2,
            core::f64::consts::FRAC_PI_2,
            -core::f64::consts::FRAC_PI_2,
            2.0,
            -2.0,
            core::f64::consts::E,
            -core::f64::consts::E,
            core::f64::consts::PI,
            -core::f64::consts::PI,
            10.0,
            -10.0,
            20.0,
            -20.0,
            50.0,
            -50.0,
            709.0,
            -709.0,
            709.782712893384,
            -745.0,
            1000.0,
            -1000.0,
            1_048_575.75,
            -1_048_575.75,
            1_048_576.0,
            -1_048_576.0,
            1_048_576.25,
            -1_048_576.25,
            1e9,
            -1e9,
            1e15,
            -1e15,
            1e20,
            -1e20,
            1e100,
            -1e100,
            1e300,
            -1e300,
            f64::MAX,
            -f64::MAX,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::from_bits(0x7ff8_0000_0000_0000),
            f64::from_bits(0xfff8_0000_0000_0000),
        ];
        args.extend_from_slice(specials);

        let key = [0x4644_4330, 0x4C30_3230];
        let mut ctr_idx = 0u32;
        while args.len() < 10_000 {
            let blk = philox::philox4x32_10([ctr_idx, 0, 0, 0], key);
            let u_raw = (u64::from(blk[1]) << 32) | u64::from(blk[0]);
            let u = (u_raw >> 11) as f64 * (1.0 / ((1u64 << 53) as f64));
            let signed = 2.0 * u - 1.0;
            let bucket = ctr_idx % 10;
            let x = match bucket {
                0 => signed * 1e-12,
                1 => signed * 0.999_999,
                2 => signed * 4.0,
                3 => signed * 25.0,
                4 => signed * 700.0,
                5 => u * 1e6 + 1e-12,
                6 => signed * 1_048_576.0,
                7 => signed * 1e12,
                8 => f64::from_bits(1 + (u_raw & 0x000f_ffff_ffff_ffff)),
                _ => {
                    let sign = u64::from(blk[2] & 1);
                    let exp = 1 + (u64::from(blk[2] >> 1) % 2046);
                    let mant = u_raw & 0x000f_ffff_ffff_ffff;
                    f64::from_bits((sign << 63) | (exp << 52) | mant)
                }
            };
            args.push(x);
            ctr_idx += 1;
        }
        args
    }

    /// Output of `evaluate_l02_det_10k`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DetGoldenEval {
        pub arg_count: usize,
        pub args_digest: String,
        pub functions: Vec<(&'static str, String)>,
        pub global_digest: String,
    }

    /// Evaluate all 19 `L-02` `det` functions across all 10,000 arguments.
    #[must_use]
    pub fn evaluate_l02_det_10k() -> DetGoldenEval {
        let args = build_det_10k_args();
        let mut args_hasher = hash::Blake3::new();
        for &x in &args {
            push_f64(&mut args_hasher, x);
        }
        let args_digest = args_hasher.finalize().to_hex();

        let mut functions: Vec<(&'static str, String)> = Vec::with_capacity(19);
        macro_rules! hash_unary {
            ($name:literal, $f:expr) => {{
                let mut h = hash::Blake3::new();
                for &x in &args {
                    push_f64(&mut h, $f(x));
                }
                functions.push(($name, h.finalize().to_hex()));
            }};
        }

        hash_unary!("exp", det::exp);
        hash_unary!("expm1", det::expm1);
        hash_unary!("ln", det::ln);
        hash_unary!("sin", det::sin);
        hash_unary!("cos", det::cos);
        hash_unary!("tanh", det::tanh);
        hash_unary!("sqrt", det::sqrt);
        hash_unary!("tan", det::tan);
        hash_unary!("atan", det::atan);
        hash_unary!("asin", det::asin);
        hash_unary!("acos", det::acos);
        hash_unary!("erf", det::erf);
        hash_unary!("erfc", det::erfc);

        {
            let mut h = hash::Blake3::new();
            for &x in &args {
                let (s, c) = det::sin_cos(x);
                push_f64(&mut h, s);
                push_f64(&mut h, c);
            }
            functions.push(("sin_cos", h.finalize().to_hex()));
        }
        {
            let mut h = hash::Blake3::new();
            for &x in &args {
                let (s, c) = det::sin_cos_dd(Dd::from_f64(x));
                push_f64(&mut h, s.hi);
                push_f64(&mut h, s.lo);
                push_f64(&mut h, c.hi);
                push_f64(&mut h, c.lo);
            }
            functions.push(("sin_cos_dd", h.finalize().to_hex()));
        }
        {
            let mut h_hyp = hash::Blake3::new();
            let mut h_at2 = hash::Blake3::new();
            let mut h_pow = hash::Blake3::new();
            let mut h_powi = hash::Blake3::new();
            for i in 0..args.len() {
                let x = args[i];
                let y = args[(i * 7 + 13) % args.len()];
                push_f64(&mut h_hyp, det::hypot(x, y));
                push_f64(&mut h_at2, det::atan2(x, y));
                push_f64(&mut h_pow, det::pow(x, y));
                let n = ((i as i32) % 41) - 20;
                push_f64(&mut h_powi, det::powi(x, n));
            }
            functions.push(("hypot", h_hyp.finalize().to_hex()));
            functions.push(("atan2", h_at2.finalize().to_hex()));
            functions.push(("pow", h_pow.finalize().to_hex()));
            functions.push(("powi", h_powi.finalize().to_hex()));
        }

        let mut global = hash::Blake3::new();
        global.update(b"fdcare:golden:l02-det-10k:v1\0");
        global.update(args_digest.as_bytes());
        for (name, hex) in &functions {
            global.update(name.as_bytes());
            global.update(b"=");
            global.update(hex.as_bytes());
            global.update(b"\n");
        }
        let global_digest = global.finalize().to_hex();

        DetGoldenEval {
            arg_count: args.len(),
            args_digest,
            functions,
            global_digest,
        }
    }

    /// 16 fixed keys for `L-03` (`10^4 draws x 16 keys`).
    pub const L03_PHILOX_KEYS: &[[u32; 2]; 16] = &[
        [0x0000_0000, 0x0000_0000],
        [0xffff_ffff, 0xffff_ffff],
        [0xa409_3822, 0x299f_31d0],
        [0x1319_8a2e, 0x0370_7344],
        [0x243f_6a88, 0x85a3_08d3],
        [0x4644_4300, 0x0000_0001],
        [0xdead_beef, 0xcafe_babe],
        [0x0123_4567, 0x89ab_cdef],
        [0x9e37_79b9, 0xbb67_ae85],
        [0xd251_1f53, 0xcd9e_8d57],
        [0x0000_0001, 0x0000_0000],
        [0x0000_0000, 0x0000_0001],
        [0x8000_0000, 0x8000_0000],
        [0x7fff_ffff, 0x7fff_ffff],
        [0x5555_5555, 0xaaaa_aaaa],
        [0x3141_5926, 0x5358_9793],
    ];

    /// Output of `evaluate_l03_philox_10k_x16`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PhiloxGoldenEval {
        pub draws_per_key: usize,
        pub per_key_digests: Vec<(usize, [u32; 2], String)>,
        pub global_digest: String,
    }

    /// Evaluate 10,000 Philox4x32-10 draws across all 16 keys (160,000 blocks).
    #[must_use]
    pub fn evaluate_l03_philox_10k_x16() -> PhiloxGoldenEval {
        let mut global = hash::Blake3::new();
        global.update(b"fdcare:golden:l03-philox-10k-x16:v1\0");
        let mut per_key_digests = Vec::with_capacity(L03_PHILOX_KEYS.len());

        for (key_idx, &key) in L03_PHILOX_KEYS.iter().enumerate() {
            let mut kh = hash::Blake3::new();
            for draw in 0u32..10_000 {
                let ctr = [draw, key_idx as u32, draw.wrapping_mul(0x9E37_79B9), 0];
                let out = philox::philox4x32_10(ctr, key);
                for w in out {
                    kh.update(&w.to_le_bytes());
                }
            }
            let hex = kh.finalize().to_hex();
            global.update(hex.as_bytes());
            per_key_digests.push((key_idx, key, hex));
        }

        PhiloxGoldenEval {
            draws_per_key: 10_000,
            per_key_digests,
            global_digest: global.finalize().to_hex(),
        }
    }

    /// Output of `evaluate_l04_eproc_paths`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EprocGoldenEval {
        pub paths: Vec<(&'static str, String)>,
        pub global_digest: String,
    }

    /// Evaluate all 7 `L-04` deterministic e-process / mixture-CS / e-BH / hardening paths.
    #[must_use]
    pub fn evaluate_l04_eproc_paths() -> EprocGoldenEval {
        let mut paths: Vec<(&'static str, String)> = Vec::with_capacity(7);
        let key = [0x4644_4330, 0x4C30_3430];

        // 1. BettingEProcess null path (200 obs)
        {
            let mut ep = eproc::BettingEProcess::new(0.5);
            let mut h = hash::Blake3::new();
            for t in 0u32..200 {
                let blk = philox::philox4x32_10([t, 1, 0, 0], key);
                let u = f64::from(blk[0]) / f64::from(u32::MAX);
                let x = (u * 0.90).clamp(0.0, 1.0);
                let log_e = ep.observe(x);
                push_f64(&mut h, log_e);
                push_f64(&mut h, ep.e_value());
                push_bool(&mut h, ep.rejects_at(0.05));
            }
            push_u64(&mut h, ep.len());
            paths.push(("betting_null_200", h.finalize().to_hex()));
        }

        // 2. BettingEProcess alternative path (200 obs)
        {
            let mut ep = eproc::BettingEProcess::new(0.5);
            let mut h = hash::Blake3::new();
            for t in 0u32..200 {
                let blk = philox::philox4x32_10([t, 2, 0, 0], key);
                let u = f64::from(blk[0]) / f64::from(u32::MAX);
                let x = (0.50 + u * 0.50).clamp(0.0, 1.0);
                let log_e = ep.observe(x);
                push_f64(&mut h, log_e);
                push_f64(&mut h, ep.e_value());
                push_bool(&mut h, ep.rejects_at(0.05));
            }
            push_u64(&mut h, ep.len());
            paths.push(("betting_alt_200", h.finalize().to_hex()));
        }

        // 3. PairwiseRace path (150 obs)
        {
            let span = eproc::LossSpan::new(10.0).expect("valid span");
            let mut race = eproc::PairwiseRace::new(span);
            let mut h = hash::Blake3::new();
            for t in 0u32..150 {
                let blk = philox::philox4x32_10([t, 3, 0, 0], key);
                let la = f64::from(blk[0]) / f64::from(u32::MAX) * 4.0;
                let lb = 2.0 + f64::from(blk[1]) / f64::from(u32::MAX) * 5.0;
                race.observe(la, lb).expect("within span");
                push_f64(&mut h, race.log_e_value());
                push_bool(&mut h, race.a_beats_b(0.05));
            }
            paths.push(("pairwise_race_150", h.finalize().to_hex()));
        }

        // 4. GaussianMixtureCs path (200 obs)
        {
            let mut cs = eproc::GaussianMixtureCs::new(1.5, 1.0, 0.05);
            let mut h = hash::Blake3::new();
            for t in 0u32..200 {
                let blk = philox::philox4x32_10([t, 4, 0, 0], key);
                let u = f64::from(blk[0]) / f64::from(u32::MAX);
                let x = 0.75 + (u - 0.5) * 2.0;
                cs.observe(x);
                if let Some((lo, hi)) = cs.interval() {
                    push_f64(&mut h, lo);
                    push_f64(&mut h, hi);
                }
                push_f64(&mut h, cs.e_value_for(0.0));
            }
            push_u64(&mut h, cs.len());
            paths.push(("gaussian_mixture_cs_200", h.finalize().to_hex()));
        }

        // 5. Combiners + e-BH
        {
            let log_es = [
                -0.5, 0.0, 0.4, 1.2, 2.5, 3.1, 4.0, 5.2, -1.0, 0.1, 2.9, 3.8, 6.0, 0.2, 1.8, 4.5,
            ];
            let mut h = hash::Blake3::new();
            push_f64(&mut h, eproc::combine_product(&log_es));
            push_f64(&mut h, eproc::combine_average(&log_es));
            for &le in &log_es {
                push_f64(&mut h, eproc::e_to_p(le));
            }
            for alpha in [0.05, 0.10, 0.20] {
                let rej = eproc::e_benjamini_hochberg(&log_es, alpha);
                push_u64(&mut h, rej.len() as u64);
                for idx in rej {
                    push_u64(&mut h, idx as u64);
                }
            }
            paths.push(("combiners_and_ebh", h.finalize().to_hex()));
        }

        // 6. BernoulliMixtureCs path (200 obs)
        {
            let mut bcs = eproc::bernoulli::BernoulliMixtureCs::new(0.05).expect("valid alpha");
            let mut h = hash::Blake3::new();
            for t in 0u32..200 {
                let blk = philox::philox4x32_10([t, 6, 0, 0], key);
                let success = (blk[0] % 10) < 7;
                bcs.observe(success).expect("within cap");
                push_f64(&mut h, bcs.log_e_value(0.5).expect("valid prob"));
                if let Some(iv) = bcs.interval().expect("interval") {
                    push_f64(&mut h, iv.lo);
                    push_f64(&mut h, iv.hi);
                    push_f64(&mut h, iv.mean);
                    push_u64(&mut h, iv.n);
                }
            }
            paths.push(("bernoulli_mixture_cs_200", h.finalize().to_hex()));
        }

        // 7. Hardening (MondrianConformal, DriftMonitor, CoverageClaim, fcr_flag, ExchangeabilityCard)
        {
            let mut h = hash::Blake3::new();
            let mut mc = eproc::hardening::MondrianConformal::new(5);
            for i in 0..4 {
                mc.add("small", 0.1 * (f64::from(i) + 1.0));
            }
            for i in 0..20 {
                mc.add("calibrated", 0.05 * (f64::from(i) + 1.0));
            }
            for bname in ["small", "calibrated", "missing"] {
                match mc.band(bname, 0.1) {
                    eproc::hardening::BucketBand::Calibrated { half_width, n } => {
                        push_u64(&mut h, 1);
                        push_f64(&mut h, half_width);
                        push_u64(&mut h, n as u64);
                    }
                    eproc::hardening::BucketBand::Refused { have, need } => {
                        push_u64(&mut h, 0);
                        push_u64(&mut h, have as u64);
                        push_u64(&mut h, need as u64);
                    }
                }
            }
            if let eproc::hardening::BucketBand::Calibrated { half_width, n } =
                mc.marginal_band(0.1)
            {
                push_f64(&mut h, half_width);
                push_u64(&mut h, n as u64);
            }

            let train: Vec<f64> = (0..100).map(|i| f64::from(i) / 100.0).collect();
            let mut dm = eproc::hardening::DriftMonitor::new(train, 0.05);
            for t in 0u32..120 {
                let blk = philox::philox4x32_10([t, 7, 0, 0], key);
                let u = f64::from(blk[0]) / f64::from(u32::MAX);
                let x = 0.65 + u * 0.5;
                let v = dm.observe(x);
                push_bool(&mut h, v.drifted);
                push_u64(&mut h, v.samples_at_detection);
                push_f64(&mut h, v.validity_scale);
            }
            push_f64(&mut h, dm.log_e_value());

            let mut c0 = eproc::hardening::CoverageClaim::new("claim-0", 0.1);
            let mut c1 = eproc::hardening::CoverageClaim::new("claim-1", 0.1);
            for t in 0..80 {
                c0.observe(t % 10 != 0);
                c1.observe(t % 2 == 0);
            }
            push_f64(&mut h, c0.log_e_value());
            push_f64(&mut h, c1.log_e_value());
            push_f64(&mut h, c1.miss_rate());
            let flagged = eproc::hardening::fcr_flag(&[c0, c1], 0.05);
            push_u64(&mut h, flagged.len() as u64);
            for f in flagged {
                push_u64(&mut h, f as u64);
            }
            push_f64(&mut h, eproc::hardening::admission_alpha(0.05, 10));

            let card = eproc::hardening::ExchangeabilityCard {
                bucketing: "regime-v1".to_owned(),
                drift_alpha: 0.05,
                fcr_budget: 0.05,
                refresh_policy: "recalibrate-on-drift".to_owned(),
            };
            h.update(card.to_json().as_bytes());
            paths.push(("hardening_mondrian_drift_fcr", h.finalize().to_hex()));
        }

        let mut global = hash::Blake3::new();
        global.update(b"fdcare:golden:l04-eproc-paths:v1\0");
        for (name, hex) in &paths {
            global.update(name.as_bytes());
            global.update(b"=");
            global.update(hex.as_bytes());
            global.update(b"\n");
        }
        let global_digest = global.finalize().to_hex();

        EprocGoldenEval {
            paths,
            global_digest,
        }
    }
}
