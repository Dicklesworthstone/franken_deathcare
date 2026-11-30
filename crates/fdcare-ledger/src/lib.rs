//! Append-only register ledger, content-addressed store (CAS), provenance, witnesses, replay,
//! forecast registry, and vintage tape (plan §10, §12, §30.4–§30.5).
//!
//! Layer `S1`: depends only on S0 (`fdcare-core`) and K (`fdcare-claim`); all I/O flows strictly
//! through a `Store` trait implemented in layer E (`fdcare-runtime`). `#![forbid(unsafe_code)]`.
//! Created as a shell by BD-002; populated by BD-012 and WP-06/WP-08 beads.

#![forbid(unsafe_code)]
