//! Public-data ingest closure (`fdcare-ingest`) (plan §29.4, §30.6, §32; `BD-009`).
//!
//! Isolated Cargo workspace under `closures/ingest/` (excluded from the root workspace so Cargo
//! never unifies its dependency graph with main's). Links only S0 `fdcare-core` among main-closure
//! crates (`INV-SUB-1`), plus `FD-FSQL-00` (`fsqlite =0.5.1`, read-only) and `tracing`. Operator aggregate
//! capture (`snapshot::aggregate`) adds no rider dependency.
//!
//! Never names `asupersync` or `fsqlite::Cx` in FDC source (`INV-CX-4`).

#![forbid(unsafe_code)]

pub mod assetbase_cli;
pub mod assetbase_core;
pub mod assetbase_odbl;
pub mod edgar;
pub mod lanes;
pub mod law_source;
pub mod mortality_capture;
pub mod producer;
pub mod snapshot;
pub mod statcan;
pub mod statcan_capture;
pub mod wonder;

/// `GATE-TAPE-01 (f)` planted snapshot faults, ingest stage (`BD-037`; `check-fault tape`).
pub mod faults;

/// Compatibility alias for native snapshot APIs and the re-exported shared S0 vintage codec.
pub use snapshot as vintage;

/// Alias matching `registries/formats.toml` `decoder_module = "fdcare_ingest::crossing"` (FMT-CROSS-1, BD-009).
pub use snapshot as crossing;

/// The `FMT-ISSUER-MIRROR-1` codec, shared with the main closure through S0 only (BD-040).
pub use fdcare_core::rights::issuer_mirror;

/// The operator aggregate manifest codec, shared with the main closure through S0 only.
pub mod aggregate_vintage {
    pub use fdcare_core::rights::vintage::*;
}
