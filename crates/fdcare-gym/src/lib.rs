//! Agent gym: world specs, policy artifacts, baseline slate, scoring S and terminal marks, detectors,
//! known answers, planted exploits, lanes, and non-authoritative receipts (plan §26, §30.4–§30.5).
//!
//! Layer `K/E` (K rank 3): depends on `fdcare-core`, `fdcare-claim`, `fdcare-law`, and `fdcare-world`.
//! Scoring kernels stay Cx-free (`#![forbid(unsafe_code)]`) and never import `fdcare-sealer` or `fdcare-acct::simfold`.
//! Created as a shell by BD-002; populated by WP-19 M0+ beads.

#![forbid(unsafe_code)]
