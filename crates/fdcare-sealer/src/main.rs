//! Security-boundary sealer binary (`fdcare-sealer`), running under its own OS user (plan §26.4, §30.4–§30.5).
//!
//! Layer `B`: std-only, depends only on S0 (`fdcare-core`); nothing depends on it.
//! Created as an empty shell by BD-002; BD-010 implements `FMT-SEALER-1` frames and OS peer-uid verification.

#![forbid(unsafe_code)]

fn main() {}
