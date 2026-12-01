//! FrankenDeathcare operator & agent CLI library surface (`fdcare-cli`, layer `U`, plan §28).
//!
//! Exports:
//! - `envelope` (`FMT-ENV-1`, `BD-054`, `GATE-ENV-DC-01`)
//! - `verbs` (`FMT-VERBS-1`, `BD-055`, `GATE-PARITY-DC-01`)
//! - `robot_docs` (all 12 §28.5 topics generated from registries, `BD-055`)
//! - `scope` (`scope status`, `crate contract`, `stack show`, `BD-060`, `GATE-SCOPE-01`)
//!
//! Downstream WP-23 beads add `triage` (BD-056).

#![forbid(unsafe_code)]

pub mod envelope;
pub mod robot_docs;
pub mod scope;
pub mod verbs;
