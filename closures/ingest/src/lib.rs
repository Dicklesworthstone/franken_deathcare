//! Public-data ingest closure (`fdcare-ingest`) (plan §29.4, §30.6, §32).
//!
//! Isolated Cargo workspace under `closures/ingest/` (excluded from the root workspace so Cargo
//! never unifies its dependency graph with main's). Links only S0 `fdcare-core` via in-repo path.
//! Created as an empty shell by BD-002 with zero rider crates; BD-009 adds `snapshot` and `FD-FSQL-00`.

#![forbid(unsafe_code)]
