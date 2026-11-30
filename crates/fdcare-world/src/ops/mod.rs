//! Operations known-answer kernels for `GATE-OPS-01` (plan §16, BD-051):
//!
//! - [`queues`]: Erlang-B (`KA-DC-1`, `KA-DC-30`, B4 FS-1 cooler), Erlang-A (`M/M/n+M`
//!   pooled contact comparator), and `M_t/G/∞` sinusoidal occupancy tail (`KA-DC-27`).
//! - [`retort`]: Two-retort hot-loading optimal makespan scheduler (`KA-DC-28`, §16.8 `E283`).
//! - [`trade`]: Exact `i128` minor-unit trade routing (`KA-DC-31` and its `Infeasible` witness,
//!   `FDCARE-REF-153`) and Florida preneed trust deposit arithmetic (`$4,350` vs `$4,160`,
//!   `$190`/contract, `$38,000` on 200 contracts).
//!
//! Pure, Cx-free, `#![forbid(unsafe_code)]`, zero I/O, deterministic.

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;

use fdcare_core::units::UnitRefusal;

pub mod queues;
pub mod retort;
pub mod trade;

/// `FDCARE-REF-152`: `CapabilityMismatch` (family `OPS`, exit `3`, §16.11).
pub const REFUSAL_CAPABILITY_MISMATCH: u16 = 152;

/// `FDCARE-REF-153`: `InfeasibleItinerary` (family `OPS`, exit `3`, §16.11).
pub const REFUSAL_INFEASIBLE_ITINERARY: u16 = 153;

/// Exit code for sub-family `OPS` (`150..=159`, §16.11).
pub const EXIT_OPS_DOMAIN: u8 = 3;

/// Canonical fix command for `FDCARE-REF-152` (`registries/refusals.toml`, §16.11).
pub const FIX_CAPABILITY_MISMATCH: &str = "fdcare ops capacity show --class C";

/// Canonical fix command for `FDCARE-REF-153` (`registries/refusals.toml`, §16.11).
pub const FIX_INFEASIBLE_ITINERARY: &str = "fdcare ops card <cand> --witness";

/// Typed operations refusal carrying its §16.11 code, exit code `3`, and fix text.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpsRefusal {
    pub code: u16,
    pub exit_code: u8,
    pub name: &'static str,
    pub fix: &'static str,
    pub detail: String,
}

impl OpsRefusal {
    /// Construct `FDCARE-REF-152 CapabilityMismatch` (exit `3`).
    #[must_use]
    pub fn capability_mismatch(detail: impl Into<String>) -> Self {
        Self {
            code: REFUSAL_CAPABILITY_MISMATCH,
            exit_code: EXIT_OPS_DOMAIN,
            name: "CapabilityMismatch",
            fix: FIX_CAPABILITY_MISMATCH,
            detail: detail.into(),
        }
    }

    /// Construct `FDCARE-REF-153 InfeasibleItinerary` (exit `3`).
    #[must_use]
    pub fn infeasible_itinerary(detail: impl Into<String>) -> Self {
        Self {
            code: REFUSAL_INFEASIBLE_ITINERARY,
            exit_code: EXIT_OPS_DOMAIN,
            name: "InfeasibleItinerary",
            fix: FIX_INFEASIBLE_ITINERARY,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for OpsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} (exit {}): {}; fix: {}",
            self.code, self.name, self.exit_code, self.detail, self.fix
        )
    }
}

impl Error for OpsRefusal {}

/// Unified error returned by `fdcare-world::ops` kernels (unit/money refusal, ops refusal,
/// or validated domain input rejection).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OpsError {
    /// Operations domain refusal (`150..=159`, exit `3`).
    Refusal(OpsRefusal),
    /// Upstream S0 units/money refusal (`100..=107`, exit `3`).
    Unit(UnitRefusal),
    /// Invalid kernel parameter (non-finite, negative load, zero denominator, etc.).
    InvalidInput {
        field: &'static str,
        reason: String,
    },
}

impl OpsError {
    /// Construct an invalid-input error.
    #[must_use]
    pub fn invalid_input(field: &'static str, reason: impl Into<String>) -> Self {
        Self::InvalidInput {
            field,
            reason: reason.into(),
        }
    }

    /// Construct a `CapabilityMismatch` (`152`) error for retort capability failures.
    #[must_use]
    pub fn infeasible_retort(detail: impl Into<String>) -> Self {
        Self::Refusal(OpsRefusal::capability_mismatch(detail))
    }

    /// Numeric `FDCARE-REF-nnn` code when this error maps to a registered refusal (`100..=107`,
    /// `152`, `153`), or `153` for invalid operational parameters.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::Refusal(r) => r.code,
            Self::Unit(u) => u.code(),
            Self::InvalidInput { .. } => REFUSAL_INFEASIBLE_ITINERARY,
        }
    }
}

impl From<UnitRefusal> for OpsError {
    fn from(value: UnitRefusal) -> Self {
        Self::Unit(value)
    }
}

impl From<OpsRefusal> for OpsError {
    fn from(value: OpsRefusal) -> Self {
        Self::Refusal(value)
    }
}

impl fmt::Display for OpsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refusal(r) => fmt::Display::fmt(r, f),
            Self::Unit(u) => fmt::Display::fmt(u, f),
            Self::InvalidInput { field, reason } => {
                write!(f, "invalid ops input '{field}': {reason}")
            }
        }
    }
}

impl Error for OpsError {}
