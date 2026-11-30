//! Audited file lifts L-01..L-04 from `FD-FSIM-LIFT` (plan §30.7; `INV-SCOPE-3`).
//!
//! Lifted files under `lift/` are extracted strictly via `git show <40-char-rev>:<path>`
//! from their pinned origin repository, carry an E028 provenance header, and are never
//! edited in place (`FDCARE-REF-527 LiftDrift`).
//!
//! Currently landed:
//! - **L-01** (`fdcare-core::lift::hash`): `frankensim` `crates/fs-blake3/src/lib.rs`
//!   at `09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23` (806 lines; `identity.rs` excluded).
//!
//! L-02 (`det`), L-03 (`philox`), and L-04 (`eproc`) land in `BD-022`.

pub mod hash;

pub use crate::ids::{Digest32, Sha256};

/// Structured metadata matching one `[[lift]]` row in `registries/lifts.toml` (`FMT-LIFT-1`, App. H.16).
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

/// Metadata for lift `L-01` (`FD-FSIM-LIFT`, plan §30.7).
pub const L01_META: LiftEntryMeta = LiftEntryMeta {
    id: "L-01",
    origin: "frankensim",
    rev: "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23",
    stack_row: "FD-FSIM-LIFT",
    paths: &["crates/fs-blake3/src/lib.rs"],
    blob_ids: &["5cf0614a86d6ec7cf17a43b0e345ef74a6575a50"],
    lines: 806,
    target: "fdcare-core::lift::hash",
    closure_fact: "no deps",
    golden: "golden:l-01-blake3",
    excluded_paths: &["crates/fs-blake3/src/identity.rs"],
};

/// Staged `FMT-LIFT-1` (App. H.16) TOML row for `L-01`, ready for `registries/lifts.toml`
/// (`BD-007` owns creating `registries/lifts.toml`; `BD-022` registers `GATE-LIFT-01`).
pub const L01_LIFT_ROW_TOML: &str = r#"[[lift]]
id = "L-01"
origin = "frankensim"
rev = "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23"
stack_row = "FD-FSIM-LIFT"
paths = ["crates/fs-blake3/src/lib.rs"]
blob_ids = ["5cf0614a86d6ec7cf17a43b0e345ef74a6575a50"]
lines = 806
target = "fdcare-core::lift::hash"
closure_fact = "no deps"
golden = "golden:l-01-blake3"
excluded = ["crates/fs-blake3/src/identity.rs"]
"#;

/// Verbatim lifted source text of `crates/fdcare-core/src/lift/hash.rs` for mechanical
/// provenance inspection by `golden:l-01-blake3` and `GATE-LIFT-01`.
pub const L01_SOURCE_TEXT: &str = include_str!("lift/hash.rs");
