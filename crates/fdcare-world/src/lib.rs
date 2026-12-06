//! Domain registers, event kernel, projections, operations, pricing/utterance kernel, and M2-split boundary modules
//! (plan §13–§23, §30.4–§30.5).
//!
//! Layer `K` (rank 2): depends only on `fdcare-core`, `fdcare-claim`, and `fdcare-law`.
//! Cx-free, `#![forbid(unsafe_code)]`.
//! Created as a shell by BD-002; populated by WP-09..WP-16 beads.

#![forbid(unsafe_code)]

pub mod authz;
pub mod atlas;
pub mod binding;
pub mod custody;
pub mod demand;
pub mod ops;
pub mod registers;
