//! Execution runtime, region tree, budgets, cancellation, `KernelCtl` population, and
//! substrate guards (`G-ONE-RUNTIME`, `G-CX`, `GATE-SUB-01`) (plan §29.5–§29.9, §30.4–§30.5).
//!
//! Layer `E`: the sole crate in the main closure permitted to depend on `asupersync`
//! (`=0.7.0`, `FD-AS-00`, `default-features = false`, `["slim-runtime-profile", "process"]`).
//! `#![forbid(unsafe_code)]`; kernels stay completely `Cx`-free via `fdcare-core::kernelctl`.

#![forbid(unsafe_code)]

pub mod atlas;
pub mod filesystem;
pub mod guards;
pub mod lab;
pub mod lab_a1;
pub mod lab_a2;
pub mod lab_b;
pub mod regions;
pub mod sec;
pub mod wp04_composed;
