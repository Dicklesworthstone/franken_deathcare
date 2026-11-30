//! Exact `i128` minor-unit money, FA rounding laws (`1..=9`), `MoneyBasis`,
//! `PositiveMoney`, `TaggedMoney`, `RateClaim`, and `FxClaim` (plan §8.4, §8.6, §8.7).
//!
//! # Layer law (S0)
//!
//! `fdcare-core` is std-only, has zero Cargo dependencies, forbids `unsafe`, and
//! compiles on both `nightly-2026-08-31` (`FD-RUST-00`) and stable `1.100`.
//!
//! # Invariants enforced here
//!
//! - **INV-MONEY-1:** Money is `i128` minor units (`Money`), never floating point.
//!   An `f64` may enter money only through one explicitly logged [`Rounding`]
//!   carrying a registered `franken_accounting` law id (`1..=9`) and site id;
//!   otherwise it refuses with `FDCARE-REF-107` (`UndeclaredRounding`, exit 3).
//!   Rates (`RateClaim`) carry price level, tax basis, compounding, day count,
//!   `as_of`, and source and must match the flow basis (`106`).
//! - **INV-UNIT-2 / Refuse, never convert:** Cross-currency operations without a
//!   matching [`FxClaim`] refuse with `FDCARE-REF-105` (`CurrencyWithoutFx`, exit 3).
//!   Cross-basis operations refuse with `FDCARE-REF-101` (`BasisMismatch`) or
//!   `FDCARE-REF-106` (`MoneyBasisMismatch`, exit 3). `i128` overflow always refuses
//!   with `FDCARE-REF-107` and never wraps.
//!
//! # Compile-fail discipline
//!
//! Bare `f64` values cannot construct [`Money`] or [`PositiveMoney`]:
//!
//! ```compile_fail
//! use fdcare_core::money::{FaUnitRef, Money};
//! let _bad = Money::from_minor(FaUnitRef::usd(), 12.34_f64);
//! ```
//!
//! ```compile_fail
//! use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
//! let _bad = PositiveMoney::new(100.0_f64);
//! ```

use std::cmp::Ordering;
use std::fmt;

use crate::units::{
    ExactQty, ExactRational, MAX_DECIMAL_SCALE, UnitRef, UnitRefusal, pow10_i128,
    round_f64_to_scaled_i128, signed_u128_to_i128,
};

// ============================================================================
// FA Rounding Laws (pinned franken_accounting@a9b50b3e: registries/rounding_laws.toml)
// ============================================================================

/// Exact rounding law identifiers matching `franken_accounting/registries/rounding_laws.toml`
/// at pinned commit `a9b50b3e8103141204a0dae0b9a08e32b66553ce` (law IDs `1..=9`).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum RoundingRule {
    /// FA law id `1`: Round half toward positive infinity (`+2.5 -> +3`, `-2.5 -> -2`).
    HalfUp = 1,
    /// FA law id `2`: Round half toward negative infinity (`+2.5 -> +2`, `-2.5 -> -3`).
    HalfDown = 2,
    /// FA law id `3`: Banker's rounding; ties to even neighbour, sign-symmetric
    /// (`+2.5 -> +2`, `+3.5 -> +4`, `-2.5 -> -2`, `-3.5 -> -4`).
    HalfEven = 3,
    /// FA law id `4`: Ties away from zero (`+2.5 -> +3`, `-2.5 -> -3`).
    HalfAwayFromZero = 4,
    /// FA law id `5`: Ties toward zero (`+2.5 -> +2`, `-2.5 -> -2`).
    HalfTowardZero = 5,
    /// FA law id `6`: Toward positive infinity (`+2.1 -> +3`, `-2.1 -> -2`, `-2.9 -> -2`).
    Ceiling = 6,
    /// FA law id `7`: Toward negative infinity (`+2.1 -> +2`, `+2.9 -> +2`, `-2.1 -> -3`).
    Floor = 7,
    /// FA law id `8`: Truncate toward zero (`+2.9 -> +2`, `-2.9 -> -2`).
    TowardZero = 8,
    /// FA law id `9`: Round away from zero (`+2.1 -> +3`, `-2.1 -> -3`).
    AwayFromZero = 9,
}

impl RoundingRule {
    /// All nine `franken_accounting` rounding laws in canonical law-id order (`1..=9`).
    pub const ALL: [Self; 9] = [
        Self::HalfUp,
        Self::HalfDown,
        Self::HalfEven,
        Self::HalfAwayFromZero,
        Self::HalfTowardZero,
        Self::Ceiling,
        Self::Floor,
        Self::TowardZero,
        Self::AwayFromZero,
    ];

    /// Numeric `franken_accounting` law id (`1..=9`).
    #[must_use]
    pub const fn fa_law_id(self) -> u8 {
        self as u8
    }

    /// Resolve a `franken_accounting` law id (`1..=9`); refuses `107` outside `1..=9`.
    pub fn from_fa_law_id(id: u8) -> Result<Self, UnitRefusal> {
        match id {
            1 => Ok(Self::HalfUp),
            2 => Ok(Self::HalfDown),
            3 => Ok(Self::HalfEven),
            4 => Ok(Self::HalfAwayFromZero),
            5 => Ok(Self::HalfTowardZero),
            6 => Ok(Self::Ceiling),
            7 => Ok(Self::Floor),
            8 => Ok(Self::TowardZero),
            9 => Ok(Self::AwayFromZero),
            _ => Err(UnitRefusal::UndeclaredRounding {
                site: "RoundingRule::from_fa_law_id".to_string(),
                reason: format!("unknown FA rounding law id {id}; expected 1..=9"),
            }),
        }
    }

    /// Canonical name from `franken_accounting/registries/rounding_laws.toml`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::HalfUp => "HalfUp",
            Self::HalfDown => "HalfDown",
            Self::HalfEven => "HalfEven",
            Self::HalfAwayFromZero => "HalfAwayFromZero",
            Self::HalfTowardZero => "HalfTowardZero",
            Self::Ceiling => "Ceiling",
            Self::Floor => "Floor",
            Self::TowardZero => "TowardZero",
            Self::AwayFromZero => "AwayFromZero",
        }
    }
}

impl fmt::Display for RoundingRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}(fa_id={})", self.name(), self.fa_law_id())
    }
}

/// Registered rounding site identifier naming where a rounding event occurred.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RoundingSiteId(String);

impl RoundingSiteId {
    /// Construct a validated non-empty rounding site identifier.
    pub fn new(site: &str) -> Result<Self, UnitRefusal> {
        let trimmed = site.trim();
        if trimmed.is_empty() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "<empty>".to_string(),
                reason: "rounding site id must be non-empty".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the site identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RoundingSiteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Explicit rounding declaration required at every float-to-exact, rescale-down,
/// FX-conversion, or rate-application boundary (§8.4, `INV-MONEY-1`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Rounding {
    pub rule: RoundingRule,
    pub scale: u8,
    pub site: RoundingSiteId,
}

impl Rounding {
    /// Validate and construct a rounding declaration (`scale <= MAX_DECIMAL_SCALE`,
    /// non-empty site id).
    pub fn new(rule: RoundingRule, scale: u8, site: &str) -> Result<Self, UnitRefusal> {
        if scale > MAX_DECIMAL_SCALE {
            return Err(UnitRefusal::UndeclaredRounding {
                site: site.to_string(),
                reason: format!(
                    "rounding scale {scale} exceeds MAX_DECIMAL_SCALE ({MAX_DECIMAL_SCALE})"
                ),
            });
        }
        let site = RoundingSiteId::new(site)?;
        Ok(Self { rule, scale, site })
    }

    /// Construct a rounding declaration from a numeric FA law id (`1..=9`).
    pub fn from_fa_law_id(law_id: u8, scale: u8, site: &str) -> Result<Self, UnitRefusal> {
        let rule = RoundingRule::from_fa_law_id(law_id)?;
        Self::new(rule, scale, site)
    }
}

impl fmt::Display for Rounding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@scale={}@site={}", self.rule, self.scale, self.site)
    }
}

/// Structured audit record emitted whenever a value crosses a [`Rounding`] boundary.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RoundingAudit {
    pub rounding: Rounding,
    pub input_repr: String,
    pub output_repr: String,
}

impl RoundingAudit {
    /// Construct a rounding audit record.
    #[must_use]
    pub fn new(rounding: Rounding, input_repr: String, output_repr: String) -> Self {
        Self {
            rounding,
            input_repr,
            output_repr,
        }
    }
}

impl fmt::Display for RoundingAudit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "round[{}]: {} -> {}",
            self.rounding, self.input_repr, self.output_repr
        )
    }
}

/// Exact overflow-safe rounding of rational `num / den` (`den > 0`) to `i128`
/// under any of the nine `franken_accounting` rounding laws (`1..=9`).
///
/// Refuses `FDCARE-REF-107` when `den <= 0` or the rounded integer overflows `i128`.
pub fn round_rational_i128(num: i128, den: i128, rule: RoundingRule) -> Result<i128, UnitRefusal> {
    if den <= 0 {
        return Err(UnitRefusal::UndeclaredRounding {
            site: "round_rational_i128".to_string(),
            reason: format!("denominator must be positive, got {den}"),
        });
    }
    if num == 0 {
        return Ok(0);
    }

    let neg = num < 0;
    let num_mag = num.unsigned_abs();
    let den_mag = den.unsigned_abs();

    let q_mag = num_mag / den_mag;
    let rem = num_mag % den_mag;

    if rem == 0 {
        return signed_u128_to_i128(q_mag, neg);
    }

    // Overflow-free comparison of `2 * rem` against `den_mag`:
    // since `0 < rem < den_mag`, `den_mag - rem` is strictly positive and
    // `rem.cmp(&(den_mag - rem))` is algebraically identical to `(2 * rem).cmp(&den_mag)`.
    let half_cmp = rem.cmp(&(den_mag - rem));

    let round_away = match rule {
        RoundingRule::HalfUp => match half_cmp {
            Ordering::Greater => true,
            Ordering::Equal => !neg,
            Ordering::Less => false,
        },
        RoundingRule::HalfDown => match half_cmp {
            Ordering::Greater => true,
            Ordering::Equal => neg,
            Ordering::Less => false,
        },
        RoundingRule::HalfEven => match half_cmp {
            Ordering::Greater => true,
            Ordering::Equal => (q_mag & 1) == 1,
            Ordering::Less => false,
        },
        RoundingRule::HalfAwayFromZero => half_cmp != Ordering::Less,
        RoundingRule::HalfTowardZero => half_cmp == Ordering::Greater,
        RoundingRule::Ceiling => !neg,
        RoundingRule::Floor => neg,
        RoundingRule::TowardZero => false,
        RoundingRule::AwayFromZero => true,
    };

    let final_mag = if round_away {
        q_mag
            .checked_add(1)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "round_rational_i128".to_string(),
                reason: "u128 overflow incrementing rounded quotient".to_string(),
            })?
    } else {
        q_mag
    };

    signed_u128_to_i128(final_mag, neg)
}

// ============================================================================
// FA Currency Unit Reference (franken_accounting@a9b50b3e: registries/units.toml)
// ============================================================================

/// Currency unit reference mirroring `franken_accounting/registries/units.toml`.
///
/// Includes `id`, `version`, ISO-4217 code/number, minor-unit `scale`, and
/// default `RoundingRule`. Two `FaUnitRef` values with differing currency or
/// version are distinct and refuse combination with `FDCARE-REF-105`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FaUnitRef {
    pub id: u32,
    pub version: u16,
    pub code: String,
    pub scale: u8,
    pub iso4217: u16,
    pub rounding_default: RoundingRule,
}

impl FaUnitRef {
    /// Construct a validated currency unit reference.
    pub fn new(
        id: u32,
        version: u16,
        code: &str,
        scale: u8,
        iso4217: u16,
        rounding_default: RoundingRule,
    ) -> Result<Self, UnitRefusal> {
        let trimmed = code.trim();
        if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err(UnitRefusal::UnregisteredUnit {
                source: "money".to_string(),
                column: code.to_string(),
                missing_field: "currency_code",
            });
        }
        if scale > MAX_DECIMAL_SCALE {
            return Err(UnitRefusal::UndeclaredRounding {
                site: format!("FaUnitRef::new({trimmed})"),
                reason: format!("currency scale {scale} exceeds MAX_DECIMAL_SCALE"),
            });
        }
        Ok(Self {
            id,
            version,
            code: trimmed.to_string(),
            scale,
            iso4217,
            rounding_default,
        })
    }

    /// `USD` (`id=0, version=0, scale=2, iso4217=840, rounding_default=HalfEven`).
    #[must_use]
    pub fn usd() -> Self {
        Self {
            id: 0,
            version: 0,
            code: "USD".to_string(),
            scale: 2,
            iso4217: 840,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `EUR` (`id=1, version=0, scale=2, iso4217=978, rounding_default=HalfEven`).
    #[must_use]
    pub fn eur() -> Self {
        Self {
            id: 1,
            version: 0,
            code: "EUR".to_string(),
            scale: 2,
            iso4217: 978,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `GBP` (`id=2, version=0, scale=2, iso4217=826, rounding_default=HalfEven`).
    #[must_use]
    pub fn gbp() -> Self {
        Self {
            id: 2,
            version: 0,
            code: "GBP".to_string(),
            scale: 2,
            iso4217: 826,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `JPY` (`id=3, version=0, scale=0, iso4217=392, rounding_default=HalfEven`).
    #[must_use]
    pub fn jpy() -> Self {
        Self {
            id: 3,
            version: 0,
            code: "JPY".to_string(),
            scale: 0,
            iso4217: 392,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `CHF` (`id=4, version=0, scale=2, iso4217=756, rounding_default=HalfEven`).
    #[must_use]
    pub fn chf() -> Self {
        Self {
            id: 4,
            version: 0,
            code: "CHF".to_string(),
            scale: 2,
            iso4217: 756,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `CAD` (`id=5, version=0, scale=2, iso4217=124, rounding_default=HalfEven`).
    #[must_use]
    pub fn cad() -> Self {
        Self {
            id: 5,
            version: 0,
            code: "CAD".to_string(),
            scale: 2,
            iso4217: 124,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `AUD` (`id=6, version=0, scale=2, iso4217=36, rounding_default=HalfEven`).
    #[must_use]
    pub fn aud() -> Self {
        Self {
            id: 6,
            version: 0,
            code: "AUD".to_string(),
            scale: 2,
            iso4217: 36,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// `KWD` (`id=7, version=0, scale=3, iso4217=414, rounding_default=HalfEven`).
    #[must_use]
    pub fn kwd() -> Self {
        Self {
            id: 7,
            version: 0,
            code: "KWD".to_string(),
            scale: 3,
            iso4217: 414,
            rounding_default: RoundingRule::HalfEven,
        }
    }

    /// Return a copy of this unit reference at an explicit schema `version`.
    #[must_use]
    pub fn with_version(&self, version: u16) -> Self {
        let mut copy = self.clone();
        copy.version = version;
        copy
    }

    /// Convert to a [`UnitRef`] for [`ExactQty`] interoperation.
    pub fn to_unit_ref(&self) -> Result<UnitRef, UnitRefusal> {
        UnitRef::new(&self.code, self.version)
    }
}

impl fmt::Display for FaUnitRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@v{}", self.code, self.version)
    }
}

// ============================================================================
// Standalone S0 Time / Source Bridges (coupled to BD-026 / BD-009 only by value)
// ============================================================================

/// Exact integer-microsecond instant since Unix epoch (`i64`, matching §8.5 `DcInstant`).
///
/// Kept independent of `crate::time` so BD-025 has zero dependency on BD-026;
/// BD-026 may add lossless `From`/`Into` conversions with `time::DcInstant`.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AsOfInstant(i64);

impl AsOfInstant {
    /// Construct from exact signed microseconds since Unix epoch.
    #[must_use]
    pub const fn from_micros(us: i64) -> Self {
        Self(us)
    }

    /// Return exact signed microseconds since Unix epoch.
    #[must_use]
    pub const fn as_micros(self) -> i64 {
        self.0
    }

    /// Checked addition of signed microseconds; refuses `107` on `i64` overflow.
    pub fn checked_add_micros(self, delta_us: i64) -> Result<Self, UnitRefusal> {
        self.0
            .checked_add(delta_us)
            .map(Self)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "AsOfInstant::checked_add_micros".to_string(),
                reason: "i64 overflow adding microseconds".to_string(),
            })
    }

    /// Checked subtraction returning signed microsecond difference; refuses `107` on overflow.
    pub fn checked_sub_micros(self, other: Self) -> Result<i64, UnitRefusal> {
        self.0
            .checked_sub(other.0)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "AsOfInstant::checked_sub_micros".to_string(),
                reason: "i64 overflow subtracting microseconds".to_string(),
            })
    }
}

impl fmt::Display for AsOfInstant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "us:{}", self.0)
    }
}

/// Validated non-empty source document reference for [`FxClaim`] and [`RateClaim`].
///
/// Kept independent of `crate::rights` so BD-025 has zero dependency on BD-009.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SourceDocRef(String);

impl SourceDocRef {
    /// Construct a validated non-empty source document reference.
    pub fn new(doc_ref: &str) -> Result<Self, UnitRefusal> {
        let trimmed = doc_ref.trim();
        if trimmed.is_empty() {
            return Err(UnitRefusal::UnregisteredUnit {
                source: "money".to_string(),
                column: "source_doc_ref".to_string(),
                missing_field: "src",
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the source document reference string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SourceDocRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// ============================================================================
// Money Basis Algebra (§8.4, §8.6 codes 101 & 106)
// ============================================================================

/// Preneed contract price guarantee class (§8.4).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum GuaranteeKind {
    Guaranteed,
    NonGuaranteed,
    Mixed,
}

impl fmt::Display for GuaranteeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Guaranteed => f.write_str("Guaranteed"),
            Self::NonGuaranteed => f.write_str("NonGuaranteed"),
            Self::Mixed => f.write_str("Mixed"),
        }
    }
}

/// Trust asset carrying valuation basis (§8.4, §8.6 code `106`).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TrustCarryingKind {
    Cost,
    FairValue,
}

impl fmt::Display for TrustCarryingKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cost => f.write_str("Cost"),
            Self::FairValue => f.write_str("FairValue"),
        }
    }
}

/// Economic role / measurement basis of a monetary amount (§8.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MoneyOf {
    /// FTC General Price List quoted price at a specific GPL version (`101` on version mismatch).
    GplList { gpl_version: String },
    /// Contract face price tagged by guarantee class (`101` on mismatch).
    ContractPrice { guarantee: GuaranteeKind },
    /// Cash actually collected.
    Collected,
    /// Wholesale / vendor invoice price.
    Wholesale,
    /// Statutory fee, cap, or bond threshold from a specific law edition (`101` on edition mismatch).
    Statutory { edition: String },
    /// Preneed or endowment-care trust carrying value (`106` on Cost vs FairValue mismatch).
    TrustCarrying(TrustCarryingKind),
    /// Cost incurred at fulfilment / at-need delivery.
    CostAtFulfilment,
}

impl fmt::Display for MoneyOf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GplList { gpl_version } => write!(f, "GplList({gpl_version})"),
            Self::ContractPrice { guarantee } => write!(f, "ContractPrice({guarantee})"),
            Self::Collected => f.write_str("Collected"),
            Self::Wholesale => f.write_str("Wholesale"),
            Self::Statutory { edition } => write!(f, "Statutory({edition})"),
            Self::TrustCarrying(kind) => write!(f, "TrustCarrying({kind})"),
            Self::CostAtFulfilment => f.write_str("CostAtFulfilment"),
        }
    }
}

/// Price-level basis (nominal vs deflated real dollars; §8.4, §8.6 `106`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PriceLevel {
    Nominal,
    Real { base: AsOfInstant, deflator: String },
}

impl fmt::Display for PriceLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nominal => f.write_str("Nominal"),
            Self::Real { base, deflator } => write!(f, "Real(base={base},deflator={deflator})"),
        }
    }
}

/// Tax basis of a cash flow or discount rate (§8.4, §8.6 `106`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TaxBasis {
    PreTax,
    AfterTax { regime: String },
}

impl fmt::Display for TaxBasis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreTax => f.write_str("PreTax"),
            Self::AfterTax { regime } => write!(f, "AfterTax({regime})"),
        }
    }
}

/// Full economic basis of a monetary amount (§8.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MoneyBasis {
    pub of: MoneyOf,
    pub level: PriceLevel,
    pub tax: TaxBasis,
    pub as_of: AsOfInstant,
}

impl MoneyBasis {
    /// Construct a [`MoneyBasis`].
    #[must_use]
    pub fn new(of: MoneyOf, level: PriceLevel, tax: TaxBasis, as_of: AsOfInstant) -> Self {
        Self {
            of,
            level,
            tax,
            as_of,
        }
    }

    /// Check whether two `MoneyBasis` tags can be combined without coercion (§8.6).
    ///
    /// - `TrustCarrying(Cost)` vs `TrustCarrying(FairValue)` refuses **`106 MoneyBasisMismatch`**.
    /// - All other `MoneyOf` mismatches (`GplList` vs `Collected`, differing `gpl_version`,
    ///   differing `Statutory` `edition`, differing `ContractPrice` guarantee, etc.) refuse
    ///   **`101 BasisMismatch`**.
    /// - Any mismatch in `level` (`Nominal` vs `Real`, base, deflator), `tax` (`PreTax` vs
    ///   `AfterTax`, regime), or `as_of` refuses **`106 MoneyBasisMismatch`**.
    pub fn check_compatible(&self, other: &Self) -> Result<(), UnitRefusal> {
        match (&self.of, &other.of) {
            (MoneyOf::TrustCarrying(c1), MoneyOf::TrustCarrying(c2)) => {
                if c1 != c2 {
                    return Err(UnitRefusal::MoneyBasisMismatch {
                        field: "money.trust_carrying",
                        left_basis: c1.to_string(),
                        right_basis: c2.to_string(),
                    });
                }
            }
            (MoneyOf::GplList { gpl_version: v1 }, MoneyOf::GplList { gpl_version: v2 }) => {
                if v1 != v2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "money.gpl_version",
                        left: v1.clone(),
                        right: v2.clone(),
                    });
                }
            }
            (MoneyOf::Statutory { edition: e1 }, MoneyOf::Statutory { edition: e2 }) => {
                if e1 != e2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "money.statutory_edition",
                        left: e1.clone(),
                        right: e2.clone(),
                    });
                }
            }
            (
                MoneyOf::ContractPrice { guarantee: g1 },
                MoneyOf::ContractPrice { guarantee: g2 },
            ) => {
                if g1 != g2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "money.contract_guarantee",
                        left: g1.to_string(),
                        right: g2.to_string(),
                    });
                }
            }
            (a, b) if a == b => {}
            (a, b) => {
                return Err(UnitRefusal::BasisMismatch {
                    field: "money.of",
                    left: a.to_string(),
                    right: b.to_string(),
                });
            }
        }

        check_price_level_compatible(&self.level, &other.level)?;
        check_tax_basis_compatible(&self.tax, &other.tax)?;

        if self.as_of != other.as_of {
            return Err(UnitRefusal::MoneyBasisMismatch {
                field: "money.as_of",
                left_basis: self.as_of.to_string(),
                right_basis: other.as_of.to_string(),
            });
        }

        Ok(())
    }
}

fn check_price_level_compatible(left: &PriceLevel, right: &PriceLevel) -> Result<(), UnitRefusal> {
    match (left, right) {
        (PriceLevel::Nominal, PriceLevel::Nominal) => Ok(()),
        (
            PriceLevel::Real {
                base: b1,
                deflator: d1,
            },
            PriceLevel::Real {
                base: b2,
                deflator: d2,
            },
        ) => {
            if b1 != b2 {
                return Err(UnitRefusal::MoneyBasisMismatch {
                    field: "money.real_base",
                    left_basis: b1.to_string(),
                    right_basis: b2.to_string(),
                });
            }
            if d1 != d2 {
                return Err(UnitRefusal::MoneyBasisMismatch {
                    field: "money.real_deflator",
                    left_basis: d1.clone(),
                    right_basis: d2.clone(),
                });
            }
            Ok(())
        }
        _ => Err(UnitRefusal::MoneyBasisMismatch {
            field: "money.price_level",
            left_basis: left.to_string(),
            right_basis: right.to_string(),
        }),
    }
}

fn check_tax_basis_compatible(left: &TaxBasis, right: &TaxBasis) -> Result<(), UnitRefusal> {
    match (left, right) {
        (TaxBasis::PreTax, TaxBasis::PreTax) => Ok(()),
        (TaxBasis::AfterTax { regime: r1 }, TaxBasis::AfterTax { regime: r2 }) => {
            if r1 != r2 {
                return Err(UnitRefusal::MoneyBasisMismatch {
                    field: "money.tax_regime",
                    left_basis: r1.clone(),
                    right_basis: r2.clone(),
                });
            }
            Ok(())
        }
        _ => Err(UnitRefusal::MoneyBasisMismatch {
            field: "money.tax_basis",
            left_basis: left.to_string(),
            right_basis: right.to_string(),
        }),
    }
}

impl fmt::Display for MoneyBasis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "of={},level={},tax={},as_of={}",
            self.of, self.level, self.tax, self.as_of
        )
    }
}

// ============================================================================
// Money (`i128` minor units) and PositiveMoney (§8.4, INV-MONEY-1)
// ============================================================================

/// Exact monetary value stored in `i128` minor units of a pinned [`FaUnitRef`].
///
/// Floating point is never stored, implicitly accepted, or silently rounded
/// (`INV-MONEY-1`). Arithmetic is checked and refuses currency mismatches (`105`)
/// and `i128` overflows (`107`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Money {
    unit: FaUnitRef,
    mantissa: i128,
}

impl Money {
    /// Construct from exact `i128` minor units (e.g., cents for `USD`, yen for `JPY`).
    #[must_use]
    pub fn from_minor(unit: FaUnitRef, mantissa: i128) -> Self {
        Self { unit, mantissa }
    }

    /// Construct zero in `unit`.
    #[must_use]
    pub fn zero(unit: FaUnitRef) -> Self {
        Self { unit, mantissa: 0 }
    }

    /// Parse an exact base-10 decimal string (e.g., `"1234.50"`, `"-42"`, `"0.005"`)
    /// directly into minor units without touching `f64`.
    ///
    /// Refuses `FDCARE-REF-107` if the string has more fractional digits than
    /// `unit.scale` (use [`Self::parse_decimal_rounded`] to round explicitly),
    /// is malformed, or overflows `i128`.
    pub fn parse_decimal(text: &str, unit: FaUnitRef) -> Result<Self, UnitRefusal> {
        let unit_ref = unit.to_unit_ref()?;
        let qty = ExactQty::parse_decimal(text, unit_ref)?;
        if qty.scale() > unit.scale {
            return Err(UnitRefusal::UndeclaredRounding {
                site: format!("Money::parse_decimal({})", unit.code),
                reason: format!(
                    "input scale {} exceeds currency {} minor scale {}; declare Rounding",
                    qty.scale(),
                    unit.code,
                    unit.scale
                ),
            });
        }
        let aligned = qty.rescale_up(unit.scale)?;
        Ok(Self {
            unit,
            mantissa: aligned.mantissa(),
        })
    }

    /// Parse a decimal string into `unit` using one explicitly declared [`Rounding`].
    ///
    /// Refuses `107` if `rounding.scale != unit.scale`, the string is malformed,
    /// or the rounded value overflows `i128`.
    pub fn parse_decimal_rounded(
        text: &str,
        unit: FaUnitRef,
        rounding: &Rounding,
    ) -> Result<(Self, RoundingAudit), UnitRefusal> {
        check_rounding_scale_matches_currency(rounding, &unit)?;
        let unit_ref = unit.to_unit_ref()?;
        let qty = ExactQty::parse_decimal(text, unit_ref)?;
        let (rounded, audit) = qty.rescale_with_rounding(rounding)?;
        Ok((
            Self {
                unit,
                mantissa: rounded.mantissa(),
            },
            audit,
        ))
    }

    /// Always refuses with `FDCARE-REF-107 UndeclaredRounding` (§8.4, §8.6, `INV-MONEY-1`):
    /// an `f64` may never enter [`Money`] without a declared [`Rounding`] rule and site.
    pub fn from_f64_without_rounding(_value: f64, unit: &FaUnitRef) -> Result<Self, UnitRefusal> {
        Err(UnitRefusal::UndeclaredRounding {
            site: format!("Money::from_f64({})", unit.code),
            reason: "f64 cannot enter Money without a registered Rounding rule and site"
                .to_string(),
        })
    }

    /// Convert a finite `f64` major-unit scalar into [`Money`] through one explicitly
    /// declared [`Rounding`] using exact IEEE-754 dyadic-rational decomposition.
    ///
    /// Refuses `107` if `rounding.scale != unit.scale`, if `value` is NaN/infinite,
    /// or if the scaled result overflows `i128`.
    pub fn from_f64_with_rounding(
        value: f64,
        unit: FaUnitRef,
        rounding: &Rounding,
    ) -> Result<(Self, RoundingAudit), UnitRefusal> {
        check_rounding_scale_matches_currency(rounding, &unit)?;
        if !value.is_finite() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: rounding.site.as_str().to_string(),
                reason: "non-finite f64 rejected at Money rounding boundary (FMT-SCALAR-1)"
                    .to_string(),
            });
        }
        let mantissa = round_f64_to_scaled_i128(value, unit.scale, rounding.rule)?;
        let money = Self { unit, mantissa };
        let audit = RoundingAudit::new(
            rounding.clone(),
            format!("f64_bits:0x{:016x}", value.to_bits()),
            money.to_decimal_string(),
        );
        Ok((money, audit))
    }

    /// Borrow the pinned currency unit reference.
    #[must_use]
    pub fn unit(&self) -> &FaUnitRef {
        &self.unit
    }

    /// Exact minor-unit `i128` mantissa.
    #[must_use]
    pub const fn mantissa(&self) -> i128 {
        self.mantissa
    }

    /// True iff minor units are strictly positive (`> 0`).
    #[must_use]
    pub const fn is_positive(&self) -> bool {
        self.mantissa > 0
    }

    /// True iff minor units are zero.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.mantissa == 0
    }

    /// True iff minor units are strictly negative (`< 0`).
    #[must_use]
    pub const fn is_negative(&self) -> bool {
        self.mantissa < 0
    }

    /// Checked addition requiring identical currency and version (`105` on mismatch,
    /// `107` on `i128` overflow; never wraps or converts).
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        check_same_currency(&self.unit, &rhs.unit)?;
        let mantissa = self.mantissa.checked_add(rhs.mantissa).ok_or_else(|| {
            UnitRefusal::UndeclaredRounding {
                site: format!("Money::checked_add({})", self.unit.code),
                reason: "i128 overflow adding Money minor units".to_string(),
            }
        })?;
        Ok(Self {
            unit: self.unit.clone(),
            mantissa,
        })
    }

    /// Checked subtraction requiring identical currency and version (`105` on mismatch,
    /// `107` on `i128` overflow).
    pub fn checked_sub(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        check_same_currency(&self.unit, &rhs.unit)?;
        let mantissa = self.mantissa.checked_sub(rhs.mantissa).ok_or_else(|| {
            UnitRefusal::UndeclaredRounding {
                site: format!("Money::checked_sub({})", self.unit.code),
                reason: "i128 overflow subtracting Money minor units".to_string(),
            }
        })?;
        Ok(Self {
            unit: self.unit.clone(),
            mantissa,
        })
    }

    /// Checked negation (`107` on `i128::MIN`).
    pub fn checked_neg(&self) -> Result<Self, UnitRefusal> {
        let mantissa =
            self.mantissa
                .checked_neg()
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: format!("Money::checked_neg({})", self.unit.code),
                    reason: "i128 overflow negating i128::MIN".to_string(),
                })?;
        Ok(Self {
            unit: self.unit.clone(),
            mantissa,
        })
    }

    /// Checked exact integer multiplication (`107` on `i128` overflow).
    pub fn checked_mul_int(&self, factor: i128) -> Result<Self, UnitRefusal> {
        let mantissa =
            self.mantissa
                .checked_mul(factor)
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: format!("Money::checked_mul_int({})", self.unit.code),
                    reason: "i128 overflow multiplying Money by integer".to_string(),
                })?;
        Ok(Self {
            unit: self.unit.clone(),
            mantissa,
        })
    }

    /// Scale a monetary amount by an exact rational factor under a declared [`Rounding`].
    ///
    /// Refuses `107` if `rounding.scale != self.unit.scale` or on overflow.
    pub fn scale_by_rational(
        &self,
        factor: ExactRational,
        rounding: &Rounding,
    ) -> Result<(Self, RoundingAudit), UnitRefusal> {
        check_rounding_scale_matches_currency(rounding, &self.unit)?;
        let exact_minor = ExactRational::from_int(self.mantissa).checked_mul(factor)?;
        let rounded_minor =
            round_rational_i128(exact_minor.num(), exact_minor.den(), rounding.rule)?;
        let result = Self {
            unit: self.unit.clone(),
            mantissa: rounded_minor,
        };
        let audit = RoundingAudit::new(
            rounding.clone(),
            format!("{} * {}", self.to_decimal_string(), factor),
            result.to_decimal_string(),
        );
        Ok((result, audit))
    }

    /// Convert to [`ExactQty`] preserving exact minor units and currency scale.
    pub fn to_exact_qty(&self) -> Result<ExactQty, UnitRefusal> {
        ExactQty::new(self.mantissa, self.unit.scale, self.unit.to_unit_ref()?)
    }

    /// Exact major-unit decimal string without floating-point formatting.
    #[must_use]
    pub fn to_decimal_string(&self) -> String {
        format_scaled_i128(self.mantissa, self.unit.scale)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.to_decimal_string(), self.unit)
    }
}

/// Strictly positive (`> 0`) monetary amount (§8.4).
///
/// Rejects zero and negative values at construction: [`Self::new`] returns `None`
/// for `mantissa <= 0`, and [`Self::try_new`] returns `FDCARE-REF-106`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PositiveMoney(Money);

impl PositiveMoney {
    /// Construct a [`PositiveMoney`] if `money.mantissa() > 0`; returns `None` for `<= 0`.
    #[must_use]
    pub fn new(money: Money) -> Option<Self> {
        if money.mantissa > 0 {
            Some(Self(money))
        } else {
            None
        }
    }

    /// Checked constructor returning `FDCARE-REF-106` when `money.mantissa() <= 0`.
    pub fn try_new(money: Money) -> Result<Self, UnitRefusal> {
        if money.mantissa > 0 {
            Ok(Self(money))
        } else {
            Err(UnitRefusal::MoneyBasisMismatch {
                field: "positive_money",
                left_basis: format!("{} {}", money.to_decimal_string(), money.unit),
                right_basis: "strictly positive (> 0)".to_string(),
            })
        }
    }

    /// Borrow the underlying [`Money`].
    #[must_use]
    pub fn as_money(&self) -> &Money {
        &self.0
    }

    /// Consume and return the underlying [`Money`].
    #[must_use]
    pub fn into_money(self) -> Money {
        self.0
    }

    /// Borrow the pinned currency unit reference.
    #[must_use]
    pub fn unit(&self) -> &FaUnitRef {
        self.0.unit()
    }

    /// Exact strictly positive `i128` minor-unit mantissa.
    #[must_use]
    pub const fn mantissa(&self) -> i128 {
        self.0.mantissa
    }

    /// Checked sum of two strictly positive amounts in the same currency (`105` / `107`).
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        let sum = self.0.checked_add(&rhs.0)?;
        Self::try_new(sum)
    }
}

impl fmt::Display for PositiveMoney {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

// ============================================================================
// FX Claims, TaggedMoney, and RateClaims (§8.4, INV-MONEY-1)
// ============================================================================

/// Provenance class of an FX exchange-rate observation (§8.4).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FxKind {
    Spot,
    NoonFixing,
    PeriodAverage,
    StatutoryPublished,
}

impl fmt::Display for FxKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spot => f.write_str("Spot"),
            Self::NoonFixing => f.write_str("NoonFixing"),
            Self::PeriodAverage => f.write_str("PeriodAverage"),
            Self::StatutoryPublished => f.write_str("StatutoryPublished"),
        }
    }
}

/// Registered foreign-exchange conversion claim (§8.4).
///
/// `pair = (from_currency, to_currency)` and `rate` expresses major units of
/// `to_currency` per 1 major unit of `from_currency`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FxClaim {
    pub pair: (FaUnitRef, FaUnitRef),
    pub rate: ExactQty,
    pub date: AsOfInstant,
    pub kind: FxKind,
    pub src: SourceDocRef,
}

impl FxClaim {
    /// Validate and construct an [`FxClaim`].
    ///
    /// Refuses `105` if `pair.0 == pair.1` or `rate <= 0`.
    pub fn new(
        from: FaUnitRef,
        to: FaUnitRef,
        rate: ExactQty,
        date: AsOfInstant,
        kind: FxKind,
        src: SourceDocRef,
    ) -> Result<Self, UnitRefusal> {
        if from == to {
            return Err(UnitRefusal::CurrencyWithoutFx {
                left_currency: from.to_string(),
                right_currency: to.to_string(),
            });
        }
        if rate.mantissa() <= 0 {
            return Err(UnitRefusal::CurrencyWithoutFx {
                left_currency: format!(
                    "{from} (non-positive fx rate {})",
                    rate.to_decimal_string()
                ),
                right_currency: to.to_string(),
            });
        }
        Ok(Self {
            pair: (from, to),
            rate,
            date,
            kind,
            src,
        })
    }
}

/// Monetary value paired with its full [`MoneyBasis`] (§8.4).
///
/// Enforces currency matching (`105`), economic basis matching (`101` / `106`),
/// and checked `i128` arithmetic (`107`) on every operation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TaggedMoney {
    pub money: Money,
    pub basis: MoneyBasis,
}

impl TaggedMoney {
    /// Pair a [`Money`] amount with its [`MoneyBasis`].
    #[must_use]
    pub fn new(money: Money, basis: MoneyBasis) -> Self {
        Self { money, basis }
    }

    /// Checked addition enforcing matching currency (`105`), matching basis (`101` / `106`),
    /// and non-overflowing `i128` addition (`107`).
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        check_same_currency(&self.money.unit, &rhs.money.unit)?;
        self.basis.check_compatible(&rhs.basis)?;
        let money = self.money.checked_add(&rhs.money)?;
        Ok(Self {
            money,
            basis: self.basis.clone(),
        })
    }

    /// Checked subtraction enforcing matching currency (`105`), matching basis (`101` / `106`),
    /// and non-overflowing `i128` subtraction (`107`).
    pub fn checked_sub(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        check_same_currency(&self.money.unit, &rhs.money.unit)?;
        self.basis.check_compatible(&rhs.basis)?;
        let money = self.money.checked_sub(&rhs.money)?;
        Ok(Self {
            money,
            basis: self.basis.clone(),
        })
    }

    /// Convert currency explicitly via a matching [`FxClaim`] and declared [`Rounding`].
    ///
    /// - Refuses `105` if `fx.pair.0 != self.money.unit` or `fx.rate <= 0`.
    /// - Refuses `106` if `fx.date != self.basis.as_of`.
    /// - Refuses `107` if `rounding.scale != fx.pair.1.scale` or on overflow.
    pub fn convert_currency(
        &self,
        fx: &FxClaim,
        rounding: &Rounding,
    ) -> Result<(Self, RoundingAudit), UnitRefusal> {
        if fx.pair.0 != self.money.unit {
            return Err(UnitRefusal::CurrencyWithoutFx {
                left_currency: self.money.unit.to_string(),
                right_currency: fx.pair.0.to_string(),
            });
        }
        if fx.rate.mantissa() <= 0 {
            return Err(UnitRefusal::CurrencyWithoutFx {
                left_currency: format!(
                    "{} (non-positive fx rate {})",
                    fx.pair.0,
                    fx.rate.to_decimal_string()
                ),
                right_currency: fx.pair.1.to_string(),
            });
        }
        if fx.date != self.basis.as_of {
            return Err(UnitRefusal::MoneyBasisMismatch {
                field: "fx.date_vs_as_of",
                left_basis: self.basis.as_of.to_string(),
                right_basis: fx.date.to_string(),
            });
        }
        check_rounding_scale_matches_currency(rounding, &fx.pair.1)?;

        // Exact rational value in destination minor units:
        // (self.mantissa / 10^src_scale) * (fx.rate.mantissa / 10^fx_scale) * 10^dst_scale
        let src_major =
            ExactRational::new(self.money.mantissa, pow10_i128(self.money.unit.scale)?)?;
        let fx_ratio = fx.rate.to_rational()?;
        let dst_major = src_major.checked_mul(fx_ratio)?;
        let dst_minor_exact =
            dst_major.checked_mul(ExactRational::from_int(pow10_i128(fx.pair.1.scale)?))?;
        let dst_minor =
            round_rational_i128(dst_minor_exact.num(), dst_minor_exact.den(), rounding.rule)?;

        let converted_money = Money::from_minor(fx.pair.1.clone(), dst_minor);
        let audit = RoundingAudit::new(
            rounding.clone(),
            format!(
                "{} @ {} ({}, {})",
                self.money,
                fx.rate.to_decimal_string(),
                fx.kind,
                fx.src
            ),
            converted_money.to_decimal_string(),
        );
        Ok((
            Self {
                money: converted_money,
                basis: self.basis.clone(),
            },
            audit,
        ))
    }
}

/// Interest / discount rate compounding convention (§8.4).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Compounding {
    Simple,
    Annual,
    SemiAnnual,
    Monthly,
    Daily,
    Continuous,
}

/// Day-count convention for interest/yield calculations (§8.4).
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DayCount {
    Act365Fixed,
    Act360,
    Thirty360Us,
    ActActIsda,
}

/// Provenance of a [`RateClaim`] (§8.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RateSource {
    Registered { source_id: String, series: String },
    Statutory { edition: String, section: String },
    Contractual { contract_ref: String },
}

/// Interest, yield, or discount rate claim carrying its full economic basis (§8.4, `INV-MONEY-1`).
///
/// The `rate` is stored as an exact decimal fraction (e.g., `0.0525` for 5.25% p.a.),
/// never as an untagged `f64`. Applying a `RateClaim` to a [`TaggedMoney`] flow
/// enforces matching `level`, `tax`, and `as_of` (`106` on mismatch).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RateClaim {
    pub rate: ExactQty,
    pub level: PriceLevel,
    pub tax: TaxBasis,
    pub compounding: Compounding,
    pub day_count: DayCount,
    pub as_of: AsOfInstant,
    pub source: RateSource,
}

impl RateClaim {
    /// Construct a [`RateClaim`].
    #[must_use]
    pub fn new(
        rate: ExactQty,
        level: PriceLevel,
        tax: TaxBasis,
        compounding: Compounding,
        day_count: DayCount,
        as_of: AsOfInstant,
        source: RateSource,
    ) -> Self {
        Self {
            rate,
            level,
            tax,
            compounding,
            day_count,
            as_of,
            source,
        }
    }

    /// Check `INV-MONEY-1` compatibility between this rate and a cash-flow [`MoneyBasis`].
    ///
    /// Any mismatch in `level` (nominal vs real / base / deflator), `tax` (pre-tax vs
    /// after-tax / regime), or `as_of` refuses with `FDCARE-REF-106`.
    pub fn check_compatible_with_flow(&self, flow: &MoneyBasis) -> Result<(), UnitRefusal> {
        check_price_level_compatible(&self.level, &flow.level)?;
        check_tax_basis_compatible(&self.tax, &flow.tax)?;
        if self.as_of != flow.as_of {
            return Err(UnitRefusal::MoneyBasisMismatch {
                field: "rate_vs_flow.as_of",
                left_basis: self.as_of.to_string(),
                right_basis: flow.as_of.to_string(),
            });
        }
        Ok(())
    }

    /// Apply this rate to a [`TaggedMoney`] flow over a non-negative exact rational
    /// `period_fraction` (simple single-period accrual `principal * rate * period_fraction`)
    /// under a declared [`Rounding`].
    ///
    /// Refuses `106` on basis mismatch (`level`, `tax`, `as_of`) or negative `period_fraction`,
    /// and refuses `107` if `rounding.scale != flow.money.unit.scale` or on overflow.
    pub fn apply_to_flow(
        &self,
        flow: &TaggedMoney,
        period_fraction: ExactRational,
        rounding: &Rounding,
    ) -> Result<(TaggedMoney, RoundingAudit), UnitRefusal> {
        self.check_compatible_with_flow(&flow.basis)?;
        if period_fraction.num() < 0 {
            return Err(UnitRefusal::MoneyBasisMismatch {
                field: "rate.period_fraction",
                left_basis: period_fraction.to_string(),
                right_basis: "non-negative period fraction (>= 0)".to_string(),
            });
        }
        check_rounding_scale_matches_currency(rounding, &flow.money.unit)?;

        let rate_rat = self.rate.to_rational()?;
        let factor = rate_rat.checked_mul(period_fraction)?;
        let (accrued_money, audit) = flow.money.scale_by_rational(factor, rounding)?;
        Ok((
            TaggedMoney {
                money: accrued_money,
                basis: flow.basis.clone(),
            },
            audit,
        ))
    }
}

// ============================================================================
// Internal Helpers
// ============================================================================

fn check_same_currency(left: &FaUnitRef, right: &FaUnitRef) -> Result<(), UnitRefusal> {
    if left != right {
        return Err(UnitRefusal::CurrencyWithoutFx {
            left_currency: left.to_string(),
            right_currency: right.to_string(),
        });
    }
    Ok(())
}

fn check_rounding_scale_matches_currency(
    rounding: &Rounding,
    unit: &FaUnitRef,
) -> Result<(), UnitRefusal> {
    if rounding.scale != unit.scale {
        return Err(UnitRefusal::UndeclaredRounding {
            site: rounding.site.as_str().to_string(),
            reason: format!(
                "rounding scale {} does not match currency {} minor scale {}",
                rounding.scale, unit.code, unit.scale
            ),
        });
    }
    Ok(())
}

fn format_scaled_i128(mantissa: i128, scale: u8) -> String {
    let neg = mantissa < 0;
    let abs = mantissa.unsigned_abs();
    let sign = if neg { "-" } else { "" };
    if scale == 0 {
        return format!("{sign}{abs}");
    }
    let scale_usize = usize::from(scale);
    let digits = abs.to_string();
    if digits.len() <= scale_usize {
        let zeros = "0".repeat(scale_usize - digits.len());
        format!("{sign}0.{zeros}{digits}")
    } else {
        let split = digits.len() - scale_usize;
        format!("{sign}{}.{}", &digits[..split], &digits[split..])
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-core::money`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(sec: i64) -> AsOfInstant {
        AsOfInstant::from_micros(sec * 1_000_000)
    }

    fn nominal_pretax_basis(of: MoneyOf, sec: i64) -> MoneyBasis {
        MoneyBasis::new(of, PriceLevel::Nominal, TaxBasis::PreTax, ts(sec))
    }

    #[test]
    fn fa_rounding_law_ids_roundtrip_and_reject_invalid() {
        for (idx, rule) in RoundingRule::ALL.iter().enumerate() {
            let expected_id = (idx + 1) as u8;
            assert_eq!(rule.fa_law_id(), expected_id);
            assert_eq!(RoundingRule::from_fa_law_id(expected_id).unwrap(), *rule);
        }
        for bad in [0_u8, 10, 11, 128, 255] {
            let err = RoundingRule::from_fa_law_id(bad).unwrap_err();
            assert_eq!(err.code(), 107);
            assert_eq!(err.exit_code(), 3);
            assert!(!err.fix().is_empty());
        }
    }

    #[test]
    fn all_nine_fa_rounding_laws_exact_both_signs_halfways_and_non_halfways() {
        // Table of exact expectations for inputs:
        //   +0.5, -0.5, +1.5, -1.5, +2.5, -2.5, +3.5, -3.5, +2.1, -2.1, +2.9, -2.9
        // Denominator = 10; numerators = [5, -5, 15, -15, 25, -25, 35, -35, 21, -21, 29, -29].
        let nums: [i128; 12] = [5, -5, 15, -15, 25, -25, 35, -35, 21, -21, 29, -29];
        let cases: [(u8, RoundingRule, [i128; 12]); 9] = [
            // 1: HalfUp (ties toward +inf)
            (
                1,
                RoundingRule::HalfUp,
                [1, 0, 2, -1, 3, -2, 4, -3, 2, -2, 3, -3],
            ),
            // 2: HalfDown (ties toward -inf)
            (
                2,
                RoundingRule::HalfDown,
                [0, -1, 1, -2, 2, -3, 3, -4, 2, -2, 3, -3],
            ),
            // 3: HalfEven (ties to even neighbour, sign-symmetric)
            (
                3,
                RoundingRule::HalfEven,
                [0, 0, 2, -2, 2, -2, 4, -4, 2, -2, 3, -3],
            ),
            // 4: HalfAwayFromZero (ties away from 0)
            (
                4,
                RoundingRule::HalfAwayFromZero,
                [1, -1, 2, -2, 3, -3, 4, -4, 2, -2, 3, -3],
            ),
            // 5: HalfTowardZero (ties toward 0)
            (
                5,
                RoundingRule::HalfTowardZero,
                [0, 0, 1, -1, 2, -2, 3, -3, 2, -2, 3, -3],
            ),
            // 6: Ceiling (toward +inf)
            (
                6,
                RoundingRule::Ceiling,
                [1, 0, 2, -1, 3, -2, 4, -3, 3, -2, 3, -2],
            ),
            // 7: Floor (toward -inf)
            (
                7,
                RoundingRule::Floor,
                [0, -1, 1, -2, 2, -3, 3, -4, 2, -3, 2, -3],
            ),
            // 8: TowardZero (truncate)
            (
                8,
                RoundingRule::TowardZero,
                [0, 0, 1, -1, 2, -2, 3, -3, 2, -2, 2, -2],
            ),
            // 9: AwayFromZero (away from 0)
            (
                9,
                RoundingRule::AwayFromZero,
                [1, -1, 2, -2, 3, -3, 4, -4, 3, -3, 3, -3],
            ),
        ];

        for (law_id, rule, expected) in cases {
            assert_eq!(RoundingRule::from_fa_law_id(law_id).unwrap(), rule);
            for (i, &n) in nums.iter().enumerate() {
                // Direct rational rounding at denominator 10.
                let got = round_rational_i128(n, 10, rule).unwrap();
                assert_eq!(
                    got, expected[i],
                    "law {law_id} ({rule}) on {n}/10: got {got}, expected {}",
                    expected[i]
                );

                // Verify across scales 0..=4 via ExactQty decimal rescaling:
                // value = (n / 10) * 10^(-scale), rescaled to `scale` yields exact `expected[i]` minor units.
                for scale in 0_u8..=4 {
                    let qty_scale = scale + 1;
                    let qty = ExactQty::new(n, qty_scale, UnitRef::new("USD", 0).unwrap()).unwrap();
                    let r = Rounding::from_fa_law_id(law_id, scale, "test.fa_laws").unwrap();
                    let (rescaled, audit) = qty.rescale_with_rounding(&r).unwrap();
                    assert_eq!(
                        rescaled.mantissa(),
                        expected[i],
                        "law {law_id} ({rule}) rescale scale={scale} n={n}: got {}, expected {}",
                        rescaled.mantissa(),
                        expected[i]
                    );
                    assert_eq!(audit.rounding.rule, rule);
                    assert_eq!(audit.rounding.scale, scale);
                }
            }
        }
    }

    #[test]
    fn f64_dyadic_rounding_exact_on_all_nine_laws_and_exp2_zero() {
        let halfways: [(f64, i128, i128, i128, i128, i128); 4] = [
            // (value, HalfUp, HalfDown, HalfEven, HalfAwayFromZero, HalfTowardZero)
            (2.5_f64, 3, 2, 2, 3, 2),
            (-2.5_f64, -2, -3, -2, -3, -2),
            (3.5_f64, 4, 3, 4, 4, 3),
            (-3.5_f64, -3, -4, -4, -4, -3),
        ];
        let jpy = FaUnitRef::jpy(); // scale 0
        for (val, hu, hd, he, hafz, htz) in halfways {
            for (rule, exp) in [
                (RoundingRule::HalfUp, hu),
                (RoundingRule::HalfDown, hd),
                (RoundingRule::HalfEven, he),
                (RoundingRule::HalfAwayFromZero, hafz),
                (RoundingRule::HalfTowardZero, htz),
            ] {
                let r = Rounding::new(rule, 0, "test.f64_halfway").unwrap();
                let (m, audit) = Money::from_f64_with_rounding(val, jpy.clone(), &r).unwrap();
                assert_eq!(m.mantissa(), exp, "f64={val} rule={rule}");
                assert!(audit.input_repr.starts_with("f64_bits:0x"));
            }
        }

        // Edge case: f64 with exp2 == 0 (`2^52 = 4503599627370496.0`) must not shift-overflow.
        let r_jpy = Rounding::new(RoundingRule::HalfEven, 0, "test.exp2_zero").unwrap();
        let (m, _) =
            Money::from_f64_with_rounding(4_503_599_627_370_496.0_f64, jpy, &r_jpy).unwrap();
        assert_eq!(m.mantissa(), 4_503_599_627_370_496);
    }

    #[test]
    fn round_rational_handles_huge_denominators_and_i128_extremes_without_overflow() {
        // Den > i128::MAX / 2 must still compare half accurately without 2*rem overflow.
        let den = i128::MAX - 1; // even positive denominator
        let half = den / 2;
        assert_eq!(
            round_rational_i128(half, den, RoundingRule::HalfUp).unwrap(),
            1
        );
        assert_eq!(
            round_rational_i128(-half, den, RoundingRule::HalfUp).unwrap(),
            0
        );
        assert_eq!(
            round_rational_i128(-half, den, RoundingRule::HalfDown).unwrap(),
            -1
        );
        assert_eq!(
            round_rational_i128(half, den, RoundingRule::HalfEven).unwrap(),
            0
        );

        // Exact i128::MIN / 1 succeeds.
        assert_eq!(
            round_rational_i128(i128::MIN, 1, RoundingRule::HalfEven).unwrap(),
            i128::MIN
        );
        // Zero / negative denominator refuses 107.
        assert_eq!(
            round_rational_i128(1, 0, RoundingRule::HalfEven)
                .unwrap_err()
                .code(),
            107
        );
        assert_eq!(
            round_rational_i128(1, -2, RoundingRule::HalfEven)
                .unwrap_err()
                .code(),
            107
        );
    }

    #[test]
    fn money_parse_decimal_and_f64_guards() {
        let usd = FaUnitRef::usd();
        let m1 = Money::parse_decimal("1234.50", usd.clone()).unwrap();
        assert_eq!(m1.mantissa(), 123_450);
        assert_eq!(m1.to_decimal_string(), "1234.50");

        let m2 = Money::parse_decimal("-42", usd.clone()).unwrap();
        assert_eq!(m2.mantissa(), -4_200);
        assert_eq!(m2.to_decimal_string(), "-42.00");

        let m3 = Money::parse_decimal("0.5", usd.clone()).unwrap();
        assert_eq!(m3.mantissa(), 50);

        // Excess fractional precision without Rounding refuses 107.
        let err = Money::parse_decimal("12.345", usd.clone()).unwrap_err();
        assert_eq!(err.code(), 107);
        assert_eq!(err.exit_code(), 3);

        // Explicit Rounding resolves 12.345 -> 12.34 (HalfEven) and 12.35 (HalfUp).
        let r_even = Rounding::new(RoundingRule::HalfEven, 2, "test.usd_parse").unwrap();
        let (me, _) = Money::parse_decimal_rounded("12.345", usd.clone(), &r_even).unwrap();
        assert_eq!(me.mantissa(), 1234);

        let r_up = Rounding::new(RoundingRule::HalfUp, 2, "test.usd_parse").unwrap();
        let (mu, _) = Money::parse_decimal_rounded("12.345", usd.clone(), &r_up).unwrap();
        assert_eq!(mu.mantissa(), 1235);

        // f64 without Rounding always refuses 107.
        assert_eq!(
            Money::from_f64_without_rounding(10.0, &usd)
                .unwrap_err()
                .code(),
            107
        );

        // NaN / Inf refuse 107 even with Rounding.
        assert_eq!(
            Money::from_f64_with_rounding(f64::NAN, usd.clone(), &r_even)
                .unwrap_err()
                .code(),
            107
        );
        assert_eq!(
            Money::from_f64_with_rounding(f64::INFINITY, usd.clone(), &r_even)
                .unwrap_err()
                .code(),
            107
        );

        // Rounding scale != currency scale refuses 107.
        let r_wrong_scale =
            Rounding::new(RoundingRule::HalfEven, 3, "test.scale_mismatch").unwrap();
        assert_eq!(
            Money::from_f64_with_rounding(10.0, usd, &r_wrong_scale)
                .unwrap_err()
                .code(),
            107
        );
    }

    #[test]
    fn positive_money_rejects_non_positive_and_checked_overflow_refuses() {
        let usd = FaUnitRef::usd();
        assert!(PositiveMoney::new(Money::from_minor(usd.clone(), 0)).is_none());
        assert!(PositiveMoney::new(Money::from_minor(usd.clone(), -1)).is_none());
        assert!(PositiveMoney::new(Money::from_minor(usd.clone(), i128::MIN)).is_none());

        assert_eq!(
            PositiveMoney::try_new(Money::from_minor(usd.clone(), 0))
                .unwrap_err()
                .code(),
            106
        );
        assert_eq!(
            PositiveMoney::try_new(Money::from_minor(usd.clone(), -100))
                .unwrap_err()
                .code(),
            106
        );

        let one = PositiveMoney::new(Money::from_minor(usd.clone(), 1)).unwrap();
        let max = PositiveMoney::new(Money::from_minor(usd.clone(), i128::MAX)).unwrap();
        assert_eq!(one.mantissa(), 1);
        assert_eq!(max.checked_add(&one).unwrap_err().code(), 107);

        let m_max = Money::from_minor(usd.clone(), i128::MAX);
        let m_min = Money::from_minor(usd.clone(), i128::MIN);
        let m_one = Money::from_minor(usd, 1);
        assert_eq!(m_max.checked_add(&m_one).unwrap_err().code(), 107);
        assert_eq!(m_min.checked_sub(&m_one).unwrap_err().code(), 107);
        assert_eq!(m_min.checked_neg().unwrap_err().code(), 107);
        assert_eq!(m_max.checked_mul_int(2).unwrap_err().code(), 107);
    }

    #[test]
    fn currency_and_basis_refusals() {
        let usd = FaUnitRef::usd();
        let cad = FaUnitRef::cad();
        let usd_v1 = usd.with_version(1);

        let a = Money::from_minor(usd.clone(), 10_000);
        let b = Money::from_minor(cad.clone(), 10_000);
        let c = Money::from_minor(usd_v1, 10_000);

        assert_eq!(a.checked_add(&b).unwrap_err().code(), 105);
        assert_eq!(a.checked_sub(&b).unwrap_err().code(), 105);
        assert_eq!(a.checked_add(&c).unwrap_err().code(), 105);

        let gpl_v1 = TaggedMoney::new(
            a.clone(),
            nominal_pretax_basis(
                MoneyOf::GplList {
                    gpl_version: "2026-01".to_string(),
                },
                1_767_225_600,
            ),
        );
        let gpl_v2 = TaggedMoney::new(
            a.clone(),
            nominal_pretax_basis(
                MoneyOf::GplList {
                    gpl_version: "2026-06".to_string(),
                },
                1_767_225_600,
            ),
        );
        let collected = TaggedMoney::new(
            a.clone(),
            nominal_pretax_basis(MoneyOf::Collected, 1_767_225_600),
        );
        let trust_cost = TaggedMoney::new(
            a.clone(),
            nominal_pretax_basis(
                MoneyOf::TrustCarrying(TrustCarryingKind::Cost),
                1_767_225_600,
            ),
        );
        let trust_fv = TaggedMoney::new(
            a.clone(),
            nominal_pretax_basis(
                MoneyOf::TrustCarrying(TrustCarryingKind::FairValue),
                1_767_225_600,
            ),
        );
        let real_collected = TaggedMoney::new(
            a.clone(),
            MoneyBasis::new(
                MoneyOf::Collected,
                PriceLevel::Real {
                    base: ts(1_735_689_600),
                    deflator: "CPI-U".to_string(),
                },
                TaxBasis::PreTax,
                ts(1_767_225_600),
            ),
        );
        let after_tax_collected = TaggedMoney::new(
            a,
            MoneyBasis::new(
                MoneyOf::Collected,
                PriceLevel::Nominal,
                TaxBasis::AfterTax {
                    regime: "US-FED-CORP-2026".to_string(),
                },
                ts(1_767_225_600),
            ),
        );

        assert_eq!(gpl_v1.checked_add(&gpl_v2).unwrap_err().code(), 101);
        assert_eq!(gpl_v1.checked_add(&collected).unwrap_err().code(), 101);
        assert_eq!(trust_cost.checked_add(&trust_fv).unwrap_err().code(), 106);
        assert_eq!(
            collected.checked_add(&real_collected).unwrap_err().code(),
            106
        );
        assert_eq!(
            collected
                .checked_add(&after_tax_collected)
                .unwrap_err()
                .code(),
            106
        );
    }

    #[test]
    fn fx_conversion_and_rate_claim_application() {
        let usd = FaUnitRef::usd();
        let cad = FaUnitRef::cad();
        let jpy = FaUnitRef::jpy();
        let as_of = ts(1_767_225_600);

        let src = TaggedMoney::new(
            Money::parse_decimal("100.00", usd.clone()).unwrap(),
            nominal_pretax_basis(MoneyOf::Collected, 1_767_225_600),
        );

        let fx_rate =
            ExactQty::parse_decimal("1.3525", UnitRef::new("CAD/USD", 0).unwrap()).unwrap();
        let fx = FxClaim::new(
            usd.clone(),
            cad.clone(),
            fx_rate,
            as_of,
            FxKind::NoonFixing,
            SourceDocRef::new("BOC-FX-2026-01-01").unwrap(),
        )
        .unwrap();

        let r_cad = Rounding::new(RoundingRule::HalfEven, 2, "test.fx_usd_cad").unwrap();
        let (converted, audit) = src.convert_currency(&fx, &r_cad).unwrap();
        assert_eq!(converted.money.unit(), &cad);
        assert_eq!(converted.money.mantissa(), 13_525);
        assert_eq!(converted.money.to_decimal_string(), "135.25");
        assert_eq!(audit.output_repr, "135.25");

        // Cross-scale FX conversion CAD (scale 2) -> JPY (scale 0) with halfway rounding.
        let fx_jpy = FxClaim::new(
            cad.clone(),
            jpy.clone(),
            ExactQty::parse_decimal("110.5", UnitRef::new("JPY/CAD", 0).unwrap()).unwrap(),
            as_of,
            FxKind::Spot,
            SourceDocRef::new("FX-CAD-JPY").unwrap(),
        )
        .unwrap();
        let cad_one = TaggedMoney::new(
            Money::parse_decimal("1.00", cad).unwrap(),
            nominal_pretax_basis(MoneyOf::Collected, 1_767_225_600),
        );
        let r_jpy_even = Rounding::new(RoundingRule::HalfEven, 0, "test.fx_cad_jpy").unwrap();
        let (yen, _) = cad_one.convert_currency(&fx_jpy, &r_jpy_even).unwrap();
        assert_eq!(yen.money.mantissa(), 110); // 110.5 -> 110 (HalfEven)

        // FX date mismatch refuses 106.
        let fx_wrong_date = FxClaim::new(
            usd.clone(),
            FaUnitRef::cad(),
            ExactQty::parse_decimal("1.35", UnitRef::new("CAD/USD", 0).unwrap()).unwrap(),
            ts(1_767_312_000),
            FxKind::NoonFixing,
            SourceDocRef::new("BOC-FX-2026-01-02").unwrap(),
        )
        .unwrap();
        assert_eq!(
            src.convert_currency(&fx_wrong_date, &r_cad)
                .unwrap_err()
                .code(),
            106
        );

        // RateClaim matching basis succeeds.
        let rate = RateClaim::new(
            ExactQty::parse_decimal("0.05", UnitRef::new("1/yr", 0).unwrap()).unwrap(),
            PriceLevel::Nominal,
            TaxBasis::PreTax,
            Compounding::Simple,
            DayCount::Act365Fixed,
            as_of,
            RateSource::Registered {
                source_id: "FRED".to_string(),
                series: "DGS5".to_string(),
            },
        );
        let r_usd = Rounding::new(RoundingRule::HalfEven, 2, "test.rate_apply").unwrap();
        let (interest, _) = rate
            .apply_to_flow(&src, ExactRational::new(1, 2).unwrap(), &r_usd)
            .unwrap();
        assert_eq!(interest.money.to_decimal_string(), "2.50"); // 100.00 * 0.05 * 0.5

        // RateClaim with Real price level applied to Nominal flow refuses 106.
        let real_rate = RateClaim::new(
            ExactQty::parse_decimal("0.02", UnitRef::new("1/yr", 0).unwrap()).unwrap(),
            PriceLevel::Real {
                base: ts(1_735_689_600),
                deflator: "CPI-U".to_string(),
            },
            TaxBasis::PreTax,
            Compounding::Simple,
            DayCount::Act365Fixed,
            as_of,
            RateSource::Registered {
                source_id: "FRED".to_string(),
                series: "DFII5".to_string(),
            },
        );
        assert_eq!(
            real_rate
                .apply_to_flow(&src, ExactRational::new(1, 1).unwrap(), &r_usd)
                .unwrap_err()
                .code(),
            106
        );
    }
}
