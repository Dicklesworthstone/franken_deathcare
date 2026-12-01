//! FrankenDeathcare operator & agent CLI library surface (`fdcare-cli`, layer `U`, plan §28).
//!
//! Exports:
//! - `envelope` (`FMT-ENV-1`, `BD-054`, `GATE-ENV-DC-01`)
//! - `verbs` (`FMT-VERBS-1`, `BD-055`, `GATE-PARITY-DC-01`)
//! - `robot_docs` (all 12 §28.5 topics generated from registries, `BD-055`)
//! - `scope` (`scope status`, `crate contract`, `stack show`, `BD-060`, `GATE-SCOPE-01`)
//!
//! The orientation verbs `triage` (and bare `fdcare`), `next` and the twelve-component `doctor`
//! (BD-056) are binary modules: they read the loaded registries, the bound world and the store.

#![forbid(unsafe_code)]

pub mod envelope;
pub mod robot_docs;
pub mod scope;
pub mod verbs;
