//! FrankenDeathcare operator & agent CLI library surface (`fdcare-cli`, layer `U`, plan §28).
//!
//! Exports `envelope` (`FMT-ENV-1`, BD-054, `GATE-ENV-DC-01`). Downstream WP-23 beads add `verbs`,
//! `robot_docs`, and `triage`.

#![forbid(unsafe_code)]

pub mod envelope;
