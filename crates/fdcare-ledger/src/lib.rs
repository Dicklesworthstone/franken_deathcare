//! Append-only register ledger, content-addressed store (CAS), provenance, witnesses, replay,
//! forecast registry, and vintage tape (plan §10, §12, §30.4–§30.5).
//!
//! Layer `S1`: depends only on S0 (`fdcare-core`) and K (`fdcare-claim`); all I/O flows strictly
//! through a `Store` trait implemented in layer E (`fdcare-runtime`). `#![forbid(unsafe_code)]`.
//!
//! Populated in M0 by:
//! - `BD-012`: `cas` (minimal object-presence/digest/PII guard) and `ledger` (`LedgerWriter`,
//!   hash chain, CRC-32C framing, authenticated `CommittedHead`, sans-I/O `Store`, recovery,
//!   quarantine, dependency-closed anchors).
//! - `BD-031`, `BD-033`, `BD-034`, `BD-042`: full 4 MiB fanout-16 Merkle CAS, segment rotation,
//!   replay, forecast registry, and vintage tape.

#![forbid(unsafe_code)]

pub mod cas;
pub mod ledger;
