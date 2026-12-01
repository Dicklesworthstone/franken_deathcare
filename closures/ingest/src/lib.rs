//! Public-data ingest closure (`fdcare-ingest`) (plan §29.4, §30.6, §32).
//!
//! Isolated Cargo workspace under `closures/ingest/` (excluded from the root workspace so Cargo
//! never unifies its dependency graph with main's). Links only S0 `fdcare-core` via in-repo path.
//! Operator aggregate snapshot capture is implemented without adding a rider dependency.

#![forbid(unsafe_code)]

pub mod snapshot;

/// Portable decoder shared with the main closure through S0 only.
pub mod vintage {
    pub use fdcare_core::rights::vintage::*;
}
