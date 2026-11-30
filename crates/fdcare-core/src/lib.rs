//! S0 spine crate for FrankenDeathcare (plan §8–§9, §12.4, §30.4–§30.5).
//!
//! Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, and checkable on both
//! `nightly-2026-08-31` (FD-RUST-00) and stable `1.100`.
//!
//! Created as a shell by BD-002; individual modules are populated by their owning M0 beads.

#![forbid(unsafe_code)]

pub mod acts;
pub mod count;
pub mod ids;
pub mod kernelctl;
pub mod lift;
pub mod money;
pub mod refusal;
pub mod registry;
pub mod rights;
pub mod time;
pub mod units;

// Private crate-root aliases so verbatim L-02 (`fs-math`) lifted files resolve `crate::{dd,eft,payne}`
// with zero in-body edits (`INV-SCOPE-3`, `GATE-LIFT-01`).
use crate::lift::{dd, eft, payne};
