//! Security-boundary sealer library (`fdcare-sealer`), implementing `FMT-SEALER-1`
//! framing, canonical hand-written wire codecs, `G-SEAL` peer-uid separation (`618`),
//! and the synchronous dual-socket server (plan §26.3–§26.4, §26.15–§26.16, §30.5).
//!
//! Layer `B`: std-only, depends only on S0 (`fdcare-core`); nothing in the workspace
//! depends on `fdcare-sealer`. Only [`peer_cred`] contains the single audited OS FFI
//! call (`SO_PEERCRED` on Linux / `getpeereid` on macOS); every other module forbids
//! `unsafe`.

#![deny(unsafe_code)]

pub mod crc32c;
pub mod decedent_gen;
pub mod frame;
pub mod peer_cred;
pub mod protocol;
pub mod socket;
