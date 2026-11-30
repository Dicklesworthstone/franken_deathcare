//! Execution runtime, region tree, budgets, cancellation, `KernelCtl` population, and `Store` I/O
//! implementation (plan §29.6, §30.4–§30.5).
//!
//! Layer `E`: the sole crate in the main closure permitted to depend on `asupersync` (added at BD-011).
//! Created as a shell by BD-002 with zero rider dependencies.

#![forbid(unsafe_code)]
