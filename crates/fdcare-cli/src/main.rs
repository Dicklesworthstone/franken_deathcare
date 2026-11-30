//! Agent and operator CLI front door (`fdcare`) (plan §28, §30.4–§30.5).
//!
//! Layer `U`: depends only on layers below (`fdcare-core`, `fdcare-runtime`); no authority path,
//! no verbs registered yet in BD-002 (`#![forbid(unsafe_code)]`).
//! Created as an empty binary shell by BD-002; populated by BD-055 and WP-21 beads.

#![forbid(unsafe_code)]

fn main() {}
