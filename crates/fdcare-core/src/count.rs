//! Suppression-aware `CountCell` and `FMT-SUPP-CELL-1` canonical binary codec
//! (plan §9.4–§9.5, §32.4, `INV-SUP-2`).
//!
//! # Layer law (S0)
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero Cargo dependencies, stable
//! `1.100` checkable. Shared across the main closure and `closures/ingest` so
//! `fdcare-ingest` writes `FMT-SUPP-CELL-1` and main reads the exact same type.
//!
//! # Hard no-point-imputation invariant
//!
//! No function in this module converts `CountCell::Suppressed` into a single
//! point value (`u64`, `f64`, midpoint, or mean). Any imputation belongs only
//! in an explicit, logged, labelled higher-layer scenario/model, never in S0.
//!
//! ```compile_fail
//! use fdcare_core::count::CountCell;
//! let cell = CountCell::wonder_suppressed();
//! let _n: u64 = cell.into();
//! ```
//!
//! ```compile_fail
//! use fdcare_core::count::CountCell;
//! let cell = CountCell::wonder_suppressed();
//! let _x: f64 = cell.into();
//! ```
//!
//! ```compile_fail
//! use fdcare_core::count::CountCell;
//! let cell = CountCell::wonder_suppressed();
//! let _n = cell.to_point_estimate();
//! ```

use std::fmt;

use crate::ids::Digest32;

/// Canonical magic bytes for `FMT-SUPP-CELL-1`.
pub const FMT_SUPP_CELL_MAGIC: [u8; 4] = *b"FDSC";

/// Current canonical format version for `FMT-SUPP-CELL-1` (ADR-LEDGER-03).
pub const FMT_SUPP_CELL_VERSION: u16 = 1;

/// Previous canonical format version `N - 1` accepted by the `FMT-SUPP-CELL-1` reader (ADR-LEDGER-03).
pub const FMT_SUPP_CELL_VERSION_PREV: u16 = 0;

/// Project lower bound for WONDER sub-national suppressed cells (`INV-SUP-2`).
///
/// The historical `[1, 9]` rule quoted by E321 is intentionally NOT used; the
/// project interval is `[0, 9]`.
pub const WONDER_SUPPRESSED_LO: u64 = 0;

/// Project upper bound for WONDER sub-national suppressed cells (`INV-SUP-2`).
pub const WONDER_SUPPRESSED_HI: u64 = 9;

const TAG_OBSERVED: u8 = 0;
const TAG_SUPPRESSED: u8 = 1;
const TAG_MISSING_SHUTDOWN: u8 = 2;

/// Lane context governing `CountCell` validation at decode and ingest boundaries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CountLane {
    /// General count lane: only requires `lo <= hi` on `Suppressed` intervals
    /// (for example aggregated sums of multiple suppressed cells).
    General,
    /// WONDER sub-national lane (`INV-SUP-2`, refusal `255 WonderSuppressionViolation`):
    /// stores the full interval `[0, 9]` on every raw `Suppressed` cell.
    /// A publisher's narrower stated support belongs in separate metadata.
    Wonder,
}

/// Errors produced by `CountCell` construction, interval arithmetic, and
/// `FMT-SUPP-CELL-1` canonical encoding/decoding.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CountError {
    /// `Suppressed { lo, hi }` had `lo > hi`.
    InvalidBounds { lo: u64, hi: u64 },
    /// WONDER lane violation (any noncanonical interval, or raw `Observed(1..=9)` on
    /// a WONDER release check): `FDCARE-REF-255` (`WonderSuppressionViolation`, exit `7`).
    WonderSuppressionViolation {
        lo: u64,
        hi: u64,
        detail: &'static str,
    },
    /// Checked `u64` addition overflowed (never wraps).
    Overflow,
    /// Canonical `FMT-SUPP-CELL-1` binary decode failure.
    CanonicalDecode { detail: String },
}

impl CountError {
    /// Returns the FDC refusal code associated with this error, if any.
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::WonderSuppressionViolation { .. } => Some(255),
            Self::InvalidBounds { .. } | Self::Overflow | Self::CanonicalDecode { .. } => None,
        }
    }

    /// Returns the CLI exit code associated with the refusal family, if any.
    pub const fn exit_code(&self) -> Option<u8> {
        match self {
            Self::WonderSuppressionViolation { .. } => Some(7),
            Self::InvalidBounds { .. } | Self::Overflow | Self::CanonicalDecode { .. } => None,
        }
    }

    /// Returns the catalogue fix hint (plan §32.7 / App. I).
    pub const fn fix_hint(&self) -> &'static str {
        match self {
            Self::WonderSuppressionViolation { .. } => "Emit `Suppressed { lo: 0, hi: 9 }`",
            Self::InvalidBounds { .. } => "ensure `lo <= hi` for every Suppressed interval",
            Self::Overflow => "use a coarser unit or verify counts do not exceed u64::MAX",
            Self::CanonicalDecode { .. } => "supply valid FMT-SUPP-CELL-1 v1 bytes",
        }
    }
}

impl fmt::Display for CountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBounds { lo, hi } => {
                write!(f, "invalid Suppressed bounds: lo ({lo}) > hi ({hi})")
            }
            Self::WonderSuppressionViolation { lo, hi, detail } => write!(
                f,
                "FDCARE-REF-255 WonderSuppressionViolation [{lo}, {hi}]: {detail}"
            ),
            Self::Overflow => write!(f, "CountCell checked u64 addition overflow"),
            Self::CanonicalDecode { detail } => {
                write!(f, "FMT-SUPP-CELL-1 decode error: {detail}")
            }
        }
    }
}

impl std::error::Error for CountError {}

/// The one suppression-aware count cell shared between `fdcare-ingest` and main
/// (plan §9.4, `FMT-SUPP-CELL-1`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CountCell {
    /// Exact released count (including released zero `Observed(0)`).
    Observed(u64),
    /// Closed integer interval `[lo, hi]` with `lo <= hi`.
    /// For raw WONDER sub-national suppressed cells this is `{ lo: 0, hi: 9 }` (`INV-SUP-2`).
    Suppressed { lo: u64, hi: u64 },
    /// Missing due to statistical-agency shutdown (CPI SEGD02 Oct-2025, E340–E341);
    /// carries no number and poisons sums.
    MissingShutdown,
}

impl CountCell {
    /// Construct an exact observed count cell.
    pub const fn observed(count: u64) -> Self {
        Self::Observed(count)
    }

    /// Construct the canonical WONDER sub-national suppressed interval `[0, 9]`.
    pub const fn wonder_suppressed() -> Self {
        Self::Suppressed {
            lo: WONDER_SUPPRESSED_LO,
            hi: WONDER_SUPPRESSED_HI,
        }
    }

    /// Construct a general suppressed interval, rejecting `lo > hi`.
    pub fn suppressed(lo: u64, hi: u64) -> Result<Self, CountError> {
        if lo > hi {
            return Err(CountError::InvalidBounds { lo, hi });
        }
        Ok(Self::Suppressed { lo, hi })
    }

    /// Construct a suppressed interval validated for `lane`.
    ///
    /// On `CountLane::Wonder`, any deviation from `[0, 9]` refuses with `255`.
    pub fn suppressed_for_lane(lo: u64, hi: u64, lane: CountLane) -> Result<Self, CountError> {
        match lane {
            CountLane::General => Self::suppressed(lo, hi),
            CountLane::Wonder if (lo, hi) == (WONDER_SUPPRESSED_LO, WONDER_SUPPRESSED_HI) => {
                Ok(Self::wonder_suppressed())
            }
            CountLane::Wonder => Err(CountError::WonderSuppressionViolation {
                lo,
                hi,
                detail: "WONDER suppressed cell must retain the full interval [0, 9]",
            }),
        }
    }

    /// Validate invariants of this cell under `lane`.
    pub fn validate_for_lane(&self, lane: CountLane) -> Result<(), CountError> {
        match *self {
            Self::Observed(_) | Self::MissingShutdown => Ok(()),
            Self::Suppressed { lo, hi } => Self::suppressed_for_lane(lo, hi, lane).map(|_| ()),
        }
    }

    /// Validate that a cell obeys the WONDER sub-national release rule:
    /// `Observed(0)` and `Observed(>= 10)` are allowed, `Suppressed { lo, hi }`
    /// must retain `[0, 9]`, and raw `Observed(1..=9)` refuses `255`.
    pub fn validate_wonder_release(&self) -> Result<(), CountError> {
        match *self {
            Self::Observed(n) if (1..=WONDER_SUPPRESSED_HI).contains(&n) => {
                Err(CountError::WonderSuppressionViolation {
                    lo: n,
                    hi: n,
                    detail: "WONDER release cell with count in 1..=9 must be Suppressed { lo: 0, hi: 9 }",
                })
            }
            Self::Observed(_) | Self::MissingShutdown => Ok(()),
            Self::Suppressed { .. } => self.validate_for_lane(CountLane::Wonder),
        }
    }

    /// Returns `Some(n)` strictly for `Observed(n)` and `None` for both
    /// `Suppressed` and `MissingShutdown` (never converts `Suppressed` to a point).
    pub const fn exact_observed(&self) -> Option<u64> {
        match *self {
            Self::Observed(n) => Some(n),
            Self::Suppressed { .. } | Self::MissingShutdown => None,
        }
    }

    /// Checked interval addition (`INV-SUP-2`):
    /// - `MissingShutdown` poisons to `MissingShutdown`.
    /// - `Observed(a) + Observed(b)` yields `Observed(a + b)`.
    /// - `Observed(a) + Suppressed { lo, hi }` yields `Suppressed { lo: a + lo, hi: a + hi }`.
    /// - `Suppressed + Suppressed` adds lower bounds and upper bounds independently.
    /// - Rejects malformed `lo > hi` operands and any `u64` overflow (never wraps).
    pub fn checked_add(self, rhs: Self) -> Result<Self, CountError> {
        self.validate_for_lane(CountLane::General)?;
        rhs.validate_for_lane(CountLane::General)?;
        match (self, rhs) {
            (Self::MissingShutdown, _) | (_, Self::MissingShutdown) => Ok(Self::MissingShutdown),
            (Self::Observed(a), Self::Observed(b)) => match a.checked_add(b) {
                Some(sum) => Ok(Self::Observed(sum)),
                None => Err(CountError::Overflow),
            },
            (Self::Observed(a), Self::Suppressed { lo, hi })
            | (Self::Suppressed { lo, hi }, Self::Observed(a)) => {
                match (a.checked_add(lo), a.checked_add(hi)) {
                    (Some(new_lo), Some(new_hi)) => Ok(Self::Suppressed {
                        lo: new_lo,
                        hi: new_hi,
                    }),
                    _ => Err(CountError::Overflow),
                }
            }
            (Self::Suppressed { lo: a_lo, hi: a_hi }, Self::Suppressed { lo: b_lo, hi: b_hi }) => {
                match (a_lo.checked_add(b_lo), a_hi.checked_add(b_hi)) {
                    (Some(new_lo), Some(new_hi)) => Ok(Self::Suppressed {
                        lo: new_lo,
                        hi: new_hi,
                    }),
                    _ => Err(CountError::Overflow),
                }
            }
        }
    }

    /// Checked interval sum over an iterator of `CountCell` values.
    /// Empty iterator sums to `Observed(0)`.
    pub fn checked_sum<I: IntoIterator<Item = Self>>(iter: I) -> Result<Self, CountError> {
        let mut acc = Self::Observed(0);
        for cell in iter {
            acc = acc.checked_add(cell)?;
        }
        Ok(acc)
    }

    /// Append canonical `FMT-SUPP-CELL-1` little-endian binary bytes to `out`.
    pub fn encode_canonical(&self, out: &mut Vec<u8>) -> Result<(), CountError> {
        self.validate_for_lane(CountLane::General)?;
        out.extend_from_slice(&FMT_SUPP_CELL_MAGIC);
        out.extend_from_slice(&FMT_SUPP_CELL_VERSION.to_le_bytes());
        match *self {
            Self::Observed(n) => {
                out.push(TAG_OBSERVED);
                out.extend_from_slice(&n.to_le_bytes());
            }
            Self::Suppressed { lo, hi } => {
                out.push(TAG_SUPPRESSED);
                out.extend_from_slice(&lo.to_le_bytes());
                out.extend_from_slice(&hi.to_le_bytes());
            }
            Self::MissingShutdown => {
                out.push(TAG_MISSING_SHUTDOWN);
            }
        }
        Ok(())
    }

    /// Encode to a standalone canonical `FMT-SUPP-CELL-1` byte vector.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, CountError> {
        let mut out = Vec::with_capacity(23);
        self.encode_canonical(&mut out)?;
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_bytes_for_compat_test(&self) -> Result<Vec<u8>, CountError> {
        let mut bytes = self.to_canonical_bytes()?;
        bytes[4..6].copy_from_slice(&FMT_SUPP_CELL_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Compute the BLAKE3 digest of this cell's canonical `FMT-SUPP-CELL-1` bytes.
    pub fn canonical_digest(&self) -> Result<Digest32, CountError> {
        let bytes = self.to_canonical_bytes()?;
        Ok(Digest32::blake3(&bytes))
    }

    /// Decode one `CountCell` from canonical `FMT-SUPP-CELL-1` bytes under `lane`,
    /// returning the decoded cell and unconsumed trailing slice.
    pub fn decode_canonical_for_lane(
        input: &[u8],
        lane: CountLane,
    ) -> Result<(Self, &[u8]), CountError> {
        if input.len() < 7 {
            return Err(CountError::CanonicalDecode {
                detail: format!(
                    "truncated header: need at least 7 bytes, got {}",
                    input.len()
                ),
            });
        }
        if input[..4] != FMT_SUPP_CELL_MAGIC {
            return Err(CountError::CanonicalDecode {
                detail: "bad FMT-SUPP-CELL-1 magic bytes".to_string(),
            });
        }
        let version = u16::from_le_bytes([input[4], input[5]]);
        if version != FMT_SUPP_CELL_VERSION && version != FMT_SUPP_CELL_VERSION_PREV {
            return Err(CountError::CanonicalDecode {
                detail: format!(
                    "unsupported FMT-SUPP-CELL-1 version {version} (supported: {FMT_SUPP_CELL_VERSION_PREV}..={FMT_SUPP_CELL_VERSION})"
                ),
            });
        }
        let tag = input[6];
        let body = &input[7..];
        let (cell, rest) = match tag {
            TAG_OBSERVED => {
                if body.len() < 8 {
                    return Err(CountError::CanonicalDecode {
                        detail: "truncated Observed u64 payload".to_string(),
                    });
                }
                let n = u64::from_le_bytes([
                    body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7],
                ]);
                (Self::Observed(n), &body[8..])
            }
            TAG_SUPPRESSED => {
                if body.len() < 16 {
                    return Err(CountError::CanonicalDecode {
                        detail: "truncated Suppressed (lo, hi) payload".to_string(),
                    });
                }
                let lo = u64::from_le_bytes([
                    body[0], body[1], body[2], body[3], body[4], body[5], body[6], body[7],
                ]);
                let hi = u64::from_le_bytes([
                    body[8], body[9], body[10], body[11], body[12], body[13], body[14], body[15],
                ]);
                let cell = Self::suppressed_for_lane(lo, hi, lane)?;
                (cell, &body[16..])
            }
            TAG_MISSING_SHUTDOWN => (Self::MissingShutdown, body),
            other => {
                return Err(CountError::CanonicalDecode {
                    detail: format!("unknown CountCell tag {other}"),
                });
            }
        };
        Ok((cell, rest))
    }

    /// Decode one `CountCell` under `CountLane::General`.
    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), CountError> {
        Self::decode_canonical_for_lane(input, CountLane::General)
    }

    /// Decode an entire canonical `FMT-SUPP-CELL-1` buffer under `lane`,
    /// rejecting any trailing bytes.
    pub fn from_canonical_bytes_for_lane(
        input: &[u8],
        lane: CountLane,
    ) -> Result<Self, CountError> {
        let (cell, rest) = Self::decode_canonical_for_lane(input, lane)?;
        if !rest.is_empty() {
            return Err(CountError::CanonicalDecode {
                detail: format!("{} unexpected trailing byte(s)", rest.len()),
            });
        }
        Ok(cell)
    }

    /// Decode an entire canonical `FMT-SUPP-CELL-1` buffer under `CountLane::General`.
    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, CountError> {
        Self::from_canonical_bytes_for_lane(input, CountLane::General)
    }
}

impl fmt::Display for CountCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Observed(n) => write!(f, "{n}"),
            Self::Suppressed { lo, hi } => write!(f, "Suppressed[{lo}..={hi}]"),
            Self::MissingShutdown => f.write_str("MissingShutdown"),
        }
    }
}

// ============================================================================
// Unit tests (`unit:fdcare-core::count` and `golden:count-cell`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_suppressed_bytes(lo: u64, hi: u64) -> Vec<u8> {
        let mut out = Vec::with_capacity(23);
        out.extend_from_slice(&FMT_SUPP_CELL_MAGIC);
        out.extend_from_slice(&FMT_SUPP_CELL_VERSION.to_le_bytes());
        out.push(TAG_SUPPRESSED);
        out.extend_from_slice(&lo.to_le_bytes());
        out.extend_from_slice(&hi.to_le_bytes());
        out
    }

    #[test]
    fn golden_count_cell_canonical_bytes_and_digests() {
        let obs0 = CountCell::observed(0);
        let obs0_bytes = obs0.to_canonical_bytes().expect("encode obs0");
        assert_eq!(
            obs0_bytes,
            [
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x00, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
        assert_eq!(
            obs0.canonical_digest().expect("digest").to_hex(),
            "03171d01d4318d4e02c23e62248d1e9701fda285ccd8bf1501825b9885e09613"
        );
        assert_eq!(
            CountCell::from_canonical_bytes_for_lane(&obs0_bytes, CountLane::Wonder)
                .expect("decode obs0 wonder"),
            obs0
        );

        let obs_max = CountCell::observed(u64::MAX);
        let obs_max_bytes = obs_max.to_canonical_bytes().expect("encode obs_max");
        assert_eq!(
            obs_max_bytes,
            [
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                0xff
            ]
        );
        assert_eq!(
            obs_max.canonical_digest().expect("digest").to_hex(),
            "458f23003891b156f156fb0240782f6a7c082a328d2643dedc7059c9c42f548d"
        );
        assert_eq!(
            CountCell::from_canonical_bytes(&obs_max_bytes).expect("decode obs_max"),
            obs_max
        );

        let supp09 = CountCell::wonder_suppressed();
        assert_eq!(supp09, CountCell::Suppressed { lo: 0, hi: 9 });
        let supp09_bytes = supp09.to_canonical_bytes().expect("encode supp09");
        assert_eq!(
            supp09_bytes,
            [
                0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0, 0,
                0, 0
            ]
        );
        assert_eq!(
            supp09.canonical_digest().expect("digest").to_hex(),
            "6085275ab6770973ee1929ba2d9200e17e074e57be566d2a215a1feb39e7a95d"
        );
        assert_eq!(
            CountCell::from_canonical_bytes_for_lane(&supp09_bytes, CountLane::Wonder)
                .expect("decode supp09 wonder"),
            supp09
        );

        let missing = CountCell::MissingShutdown;
        let missing_bytes = missing.to_canonical_bytes().expect("encode missing");
        assert_eq!(missing_bytes, [0x46, 0x44, 0x53, 0x43, 0x01, 0x00, 0x02]);
        assert_eq!(
            missing.canonical_digest().expect("digest").to_hex(),
            "950741bf7f129d779c5f492f00d87a5e320ff9951e23debdfc5a799f630d1d4a"
        );
        assert_eq!(
            CountCell::from_canonical_bytes_for_lane(&missing_bytes, CountLane::Wonder)
                .expect("decode missing wonder"),
            missing
        );
    }

    #[test]
    fn interval_arithmetic_and_shutdown_poisoning() {
        let five = CountCell::observed(5);
        let supp = CountCell::wonder_suppressed();
        let miss = CountCell::MissingShutdown;

        // Observed(5) + Suppressed{0, 9} = Suppressed{5, 14}
        assert_eq!(
            five.checked_add(supp).expect("5 + supp"),
            CountCell::Suppressed { lo: 5, hi: 14 }
        );
        assert_eq!(
            supp.checked_add(five).expect("supp + 5"),
            CountCell::Suppressed { lo: 5, hi: 14 }
        );

        // Two Suppressed{0, 9} = Suppressed{0, 18}
        assert_eq!(
            supp.checked_add(supp).expect("supp + supp"),
            CountCell::Suppressed { lo: 0, hi: 18 }
        );

        // MissingShutdown poisons everything
        assert_eq!(five.checked_add(miss).expect("5 + miss"), miss);
        assert_eq!(miss.checked_add(five).expect("miss + 5"), miss);
        assert_eq!(supp.checked_add(miss).expect("supp + miss"), miss);
        assert_eq!(miss.checked_add(supp).expect("miss + supp"), miss);
        assert_eq!(miss.checked_add(miss).expect("miss + miss"), miss);

        // Checked sum over slice
        let total = CountCell::checked_sum([five, supp, CountCell::observed(10), supp])
            .expect("checked_sum");
        assert_eq!(total, CountCell::Suppressed { lo: 15, hi: 33 });

        let poisoned =
            CountCell::checked_sum([five, supp, miss, CountCell::observed(10)]).expect("poisoned");
        assert_eq!(poisoned, miss);

        // Overflow refuses (never wraps)
        assert_eq!(
            CountCell::observed(u64::MAX).checked_add(CountCell::observed(1)),
            Err(CountError::Overflow)
        );
        assert_eq!(
            CountCell::observed(u64::MAX - 5).checked_add(supp),
            Err(CountError::Overflow)
        );
        assert_eq!(
            CountCell::Suppressed {
                lo: 0,
                hi: u64::MAX
            }
            .checked_add(supp),
            Err(CountError::Overflow)
        );
    }

    #[test]
    fn wonder_requires_full_support_across_construction_release_and_both_wire_versions() {
        let endpoints = || (0..=10).chain([u64::MAX]);
        for lo in endpoints() {
            for hi in endpoints() {
                let cell = CountCell::Suppressed { lo, hi };
                let check = |result: Result<(), CountError>| {
                    if (lo, hi) == (0, 9) {
                        result.expect("canonical WONDER interval");
                    } else {
                        let err = result.expect_err("noncanonical WONDER interval");
                        assert_eq!(err.refusal_code(), Some(255), "{cell}");
                        assert_eq!(err.exit_code(), Some(7));
                        assert!(err.fix_hint().contains("Suppressed { lo: 0, hi: 9 }"));
                    }
                };
                check(
                    CountCell::suppressed_for_lane(lo, hi, CountLane::Wonder)
                        .map(|got| assert_eq!(got, cell)),
                );
                check(cell.validate_for_lane(CountLane::Wonder));
                check(cell.validate_wonder_release());
                for version in [FMT_SUPP_CELL_VERSION_PREV, FMT_SUPP_CELL_VERSION] {
                    let mut bytes = raw_suppressed_bytes(lo, hi);
                    bytes[4..6].copy_from_slice(&version.to_le_bytes());
                    let general = CountCell::from_canonical_bytes(&bytes);
                    if lo <= hi {
                        assert_eq!(general, Ok(cell));
                    } else {
                        assert_eq!(general, Err(CountError::InvalidBounds { lo, hi }));
                    }
                    check(
                        CountCell::from_canonical_bytes_for_lane(&bytes, CountLane::Wonder)
                            .map(|got| assert_eq!(got, cell)),
                    );
                    bytes.push(42);
                    check(
                        CountCell::decode_canonical_for_lane(&bytes, CountLane::Wonder)
                            .map(|(got, tail)| assert_eq!((got, tail), (cell, &[42][..]))),
                    );
                    assert!(
                        CountCell::from_canonical_bytes_for_lane(&bytes, CountLane::Wonder)
                            .is_err()
                    );
                }
            }
        }
        assert!(
            CountCell::observed(u64::MAX)
                .validate_wonder_release()
                .is_ok()
        );
    }

    #[test]
    fn wonder_lane_decode_refuses_lo_gt_hi_and_hi_gt_9() {
        // {10, 0} refuses on both General and Wonder lanes.
        let inverted = raw_suppressed_bytes(10, 0);
        let err_gen = CountCell::from_canonical_bytes(&inverted).expect_err("10 > 0 general");
        assert!(matches!(
            err_gen,
            CountError::InvalidBounds { lo: 10, hi: 0 }
        ));
        let err_wonder = CountCell::from_canonical_bytes_for_lane(&inverted, CountLane::Wonder)
            .expect_err("10 > 0 wonder");
        assert_eq!(err_wonder.refusal_code(), Some(255));
        assert_eq!(err_wonder.exit_code(), Some(7));

        // {0, 10} passes on General (e.g. summed intervals) but refuses 255 on Wonder lane.
        let hi10 = raw_suppressed_bytes(0, 10);
        assert_eq!(
            CountCell::from_canonical_bytes(&hi10).expect("general allows aggregated [0,10]"),
            CountCell::Suppressed { lo: 0, hi: 10 }
        );
        let err_hi10 = CountCell::from_canonical_bytes_for_lane(&hi10, CountLane::Wonder)
            .expect_err("hi > 9 wonder");
        assert_eq!(err_hi10.refusal_code(), Some(255));
        assert_eq!(err_hi10.exit_code(), Some(7));
        assert!(err_hi10.fix_hint().contains("Suppressed { lo: 0, hi: 9 }"));

        // Release check: Observed(0) and Observed(10) allowed, Observed(1..=9) refuses 255.
        assert!(CountCell::observed(0).validate_wonder_release().is_ok());
        assert!(CountCell::observed(10).validate_wonder_release().is_ok());
        assert!(
            CountCell::wonder_suppressed()
                .validate_wonder_release()
                .is_ok()
        );
        for raw in 1..=9 {
            let err = CountCell::observed(raw)
                .validate_wonder_release()
                .expect_err("1..=9 forbidden on wonder release");
            assert_eq!(err.refusal_code(), Some(255));
            assert_eq!(err.exit_code(), Some(7));
        }

        // Exact observed returns None for Suppressed and MissingShutdown.
        assert_eq!(CountCell::observed(0).exact_observed(), Some(0));
        assert_eq!(CountCell::wonder_suppressed().exact_observed(), None);
        assert_eq!(CountCell::MissingShutdown.exact_observed(), None);
    }

    #[test]
    fn decoder_rejects_malformed_headers_tags_truncation_and_trailing_bytes() {
        // Bad magic
        let mut bad_magic = CountCell::MissingShutdown.to_canonical_bytes().expect("ok");
        bad_magic[0] = b'X';
        assert!(CountCell::from_canonical_bytes(&bad_magic).is_err());

        // Unsupported version (N+1 = 2)
        let mut bad_ver = CountCell::MissingShutdown.to_canonical_bytes().expect("ok");
        bad_ver[4] = 2;
        assert!(CountCell::from_canonical_bytes(&bad_ver).is_err());

        // Unknown tag
        let mut bad_tag = CountCell::MissingShutdown.to_canonical_bytes().expect("ok");
        bad_tag[6] = 99;
        assert!(CountCell::from_canonical_bytes(&bad_tag).is_err());

        // Truncated observed / suppressed payloads
        let obs = CountCell::observed(42).to_canonical_bytes().expect("ok");
        assert!(CountCell::from_canonical_bytes(&obs[..10]).is_err());
        let supp = CountCell::wonder_suppressed()
            .to_canonical_bytes()
            .expect("ok");
        assert!(CountCell::from_canonical_bytes(&supp[..16]).is_err());

        // Trailing bytes rejected
        let mut trailing = CountCell::MissingShutdown.to_canonical_bytes().expect("ok");
        trailing.push(0x00);
        assert!(CountCell::from_canonical_bytes(&trailing).is_err());

        // Malformed direct literal fails encode and checked_add
        let bad_cell = CountCell::Suppressed { lo: 8, hi: 2 };
        assert!(bad_cell.to_canonical_bytes().is_err());
        assert!(bad_cell.checked_add(CountCell::observed(1)).is_err());
    }
}
