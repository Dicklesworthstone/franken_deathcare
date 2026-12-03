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
//! - `BD-031`: full 4 MiB fanout-16 Merkle CAS (`FMT-CAS-1`, `DocRef` derived lanes, pinning/GC),
//!   segment rotation, epoch handovers & stale-fence refusal, register-before-resolve (`220`/`221`/`230`),
//!   cross-cell `CELL-OPJ` commit sequencer (`FMT-OPJ-1`), `HighWaterWitness` recovery quarantine (`233`),
//!   and deterministic `replay` (`236`/`243`).
//! - `BD-032`, `BD-033`, `BD-034`, `BD-042`, `BD-220`: witness receipts, forecast registry,
//!   vintage tape, frozen format goldens, and `FMT-SCALAR-1` cross-ISA scalar goldens.
//! - `BD-037`: `tape_faults`, the forecast-ledger stage of the `GATE-TAPE-01 (f)` planted faults.

#![forbid(unsafe_code)]

pub mod cas;
pub mod cert;
pub mod claims;
pub mod forecast;
pub mod formats;
pub mod ledger;
pub mod registers;
pub mod replay;
pub mod scalar;
pub mod score;
pub mod source_resolver;
pub mod tape;
pub mod tape_faults;
pub mod witness;
