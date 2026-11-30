//! Physical/domain quantities (`Qty`), exact decimal quantities (`ExactQty`),
//! definitional constants, validity-boxed conversion cards, temperature bound
//! interval evaluation, and runtime basis/support/additivity guards (plan §8).
//!
//! # Layer law (S0)
//!
//! `fdcare-core` is std-only, has zero Cargo dependencies, forbids `unsafe`, and
//! compiles on both `nightly-2026-08-31` (`FD-RUST-00`) and stable `1.100`.
//!
//! # Invariants enforced here
//!
//! - **INV-UNIT-1:** No public kernel function takes a bare `f64` for a physical,
//!   temporal, or monetary quantity.
//! - **INV-UNIT-2:** No conversion without a registered definitional constant
//!   (`ADR-UNIT-02`) or a `ConversionCard` inside its validity box (`104`).
//! - **INV-UNIT-3:** Count-, death-, and money-weighted means are invariant
//!   under arbitrary split and merge (`NL-17`).
//! - **Refuse, never convert:** Every mismatch returns a typed [`UnitRefusal`]
//!   carrying its `FDCARE-REF-100..=107` code, exit code `3`, guard name, and
//!   actionable fix text.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Add, Sub};

use crate::money::{
    FaUnitRef, MoneyBasis, Rounding, RoundingAudit, RoundingRule, round_rational_i128,
};

/// Maximum decimal scale accepted by [`ExactQty`] so `10_i128.pow(scale)` always
/// leaves wide headroom for exact integer arithmetic.
pub const MAX_DECIMAL_SCALE: u8 = 18;

// ============================================================================
// Local Refusal Type (codes 100–107, exit 3; migrated to `refusal` by BD-028)
// ============================================================================

/// Domain-law refusal produced by `G-UNIT` (`100`–`104`) and `G-MONEY` (`105`–`107`).
///
/// Every variant maps to exit code `3` (§S10, §8.6) and carries an actionable
/// fix command or field diagnostic. Migrated into `fdcare-core::refusal` when
/// BD-028 lands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UnitRefusal {
    /// `FDCARE-REF-100`: Unit, basis, vintage, support, or zone undeclared.
    UnregisteredUnit {
        source: String,
        column: String,
        missing_field: &'static str,
    },
    /// `FDCARE-REF-101`: Bases, vintages, comparable bases, GPL versions, or editions mixed.
    BasisMismatch {
        field: &'static str,
        left: String,
        right: String,
    },
    /// `FDCARE-REF-102`: Incompatible spatial, entity, or temporal supports.
    SupportMismatch {
        left: String,
        right: String,
        detail: String,
    },
    /// `FDCARE-REF-103`: Intensive, quantile, category, ratio, or probability summed or averaged unweighted.
    NonAdditiveAggregate {
        kind: String,
        mix_rule_hint: &'static str,
    },
    /// `FDCARE-REF-104`: Typed-in factor, unregistered conversion, or card outside its validity box.
    UnregisteredConversion {
        from_unit: String,
        to_unit: String,
        reason: String,
    },
    /// `FDCARE-REF-105`: Two currencies combined without a matching `FxClaim`.
    CurrencyWithoutFx {
        left_currency: String,
        right_currency: String,
    },
    /// `FDCARE-REF-106`: Price level, tax, carrying basis, `as_of`, or rate-vs-flow basis differs.
    MoneyBasisMismatch {
        field: &'static str,
        left_basis: String,
        right_basis: String,
    },
    /// `FDCARE-REF-107`: Float reaches money/ledger/contract output without a registered `Rounding`
    /// rule/site, or non-finite scalar / invalid law id / checked `i128` overflow.
    UndeclaredRounding { site: String, reason: String },
}

impl UnitRefusal {
    /// Numeric `FDCARE-REF-nnn` refusal code (`100..=107`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::UnregisteredUnit { .. } => 100,
            Self::BasisMismatch { .. } => 101,
            Self::SupportMismatch { .. } => 102,
            Self::NonAdditiveAggregate { .. } => 103,
            Self::UnregisteredConversion { .. } => 104,
            Self::CurrencyWithoutFx { .. } => 105,
            Self::MoneyBasisMismatch { .. } => 106,
            Self::UndeclaredRounding { .. } => 107,
        }
    }

    /// Canonical refusal name from plan §8.6.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::UnregisteredUnit { .. } => "UnregisteredUnit",
            Self::BasisMismatch { .. } => "BasisMismatch",
            Self::SupportMismatch { .. } => "SupportMismatch",
            Self::NonAdditiveAggregate { .. } => "NonAdditiveAggregate",
            Self::UnregisteredConversion { .. } => "UnregisteredConversion",
            Self::CurrencyWithoutFx { .. } => "CurrencyWithoutFx",
            Self::MoneyBasisMismatch { .. } => "MoneyBasisMismatch",
            Self::UndeclaredRounding { .. } => "UndeclaredRounding",
        }
    }

    /// Exit code per plan §S10 and §8.6 (always `3` — domain-law refusal).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }

    /// Guard family responsible for this refusal (`G-UNIT` or `G-MONEY`).
    #[must_use]
    pub const fn guard(&self) -> &'static str {
        match self {
            Self::UnregisteredUnit { .. }
            | Self::BasisMismatch { .. }
            | Self::SupportMismatch { .. }
            | Self::NonAdditiveAggregate { .. }
            | Self::UnregisteredConversion { .. } => "G-UNIT",
            Self::CurrencyWithoutFx { .. }
            | Self::MoneyBasisMismatch { .. }
            | Self::UndeclaredRounding { .. } => "G-MONEY",
        }
    }

    /// Actionable fix hint matching plan §8.6.
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::UnregisteredUnit { source, .. } => {
                format!("fdcare units dialect show {source}")
            }
            Self::BasisMismatch { field, left, right } => {
                format!("align field '{field}' ({left} vs {right}); inspect via fdcare units cards")
            }
            Self::SupportMismatch { left, right, .. } => {
                format!("fdcare support check {left} {right}")
            }
            Self::NonAdditiveAggregate { mix_rule_hint, .. } => {
                format!("apply mix rule: {mix_rule_hint}")
            }
            Self::UnregisteredConversion { .. } => "fdcare units cards".to_string(),
            Self::CurrencyWithoutFx {
                left_currency,
                right_currency,
            } => format!("attach an FxClaim for {left_currency}->{right_currency}"),
            Self::MoneyBasisMismatch {
                field,
                left_basis,
                right_basis,
            } => format!("align money basis '{field}': left={left_basis} vs right={right_basis}"),
            Self::UndeclaredRounding { site, .. } => {
                format!("declare Rounding (FA law id 1-9) at site '{site}'")
            }
        }
    }

    /// Convert this unit/money refusal into an authoritative registry-backed
    /// [`crate::refusal::Refusal`] (BD-028 migration).
    #[must_use]
    pub fn to_refusal(&self, catalog: &crate::refusal::RefusalCatalog) -> crate::refusal::Refusal {
        use crate::refusal::{Locator, RaiseContext, RefusalBasis, RefusalCode};

        let code = RefusalCode::new(self.code()).expect("UnitRefusal codes 100..=107 are valid");
        let locator = match self {
            Self::UnregisteredUnit {
                source,
                column,
                missing_field,
            } => Locator::field("unit_source", format!("{source}:{column}"), *missing_field),
            Self::BasisMismatch { field, .. } => Locator::field("quantity", "basis", *field),
            Self::SupportMismatch { left, right, .. } => {
                Locator::resource("support", format!("{left} vs {right}"))
            }
            Self::NonAdditiveAggregate { kind, .. } => Locator::resource("quantity_kind", kind),
            Self::UnregisteredConversion {
                from_unit, to_unit, ..
            } => Locator::resource("conversion", format!("{from_unit}->{to_unit}")),
            Self::CurrencyWithoutFx {
                left_currency,
                right_currency,
            } => Locator::resource("currency_pair", format!("{left_currency}/{right_currency}")),
            Self::MoneyBasisMismatch { field, .. } => Locator::field("money", "basis", *field),
            Self::UndeclaredRounding { site, .. } => Locator::resource("rounding_site", site),
        };
        let ctx = RaiseContext::new(
            self.to_string(),
            locator,
            RefusalBasis::EpistemicRule {
                rule: format!("{}:{}", self.guard(), self.name()),
            },
        )
        .with_detail_hint(self.fix());
        catalog
            .raise(code, ctx)
            .expect("UnitRefusal codes 100..=107 are active in RefusalCatalog")
    }

    /// Convert this refusal using [`crate::refusal::RefusalCatalog::embedded_m0`].
    #[must_use]
    pub fn into_refusal(self) -> crate::refusal::Refusal {
        self.to_refusal(crate::refusal::RefusalCatalog::embedded_m0())
    }
}

impl From<UnitRefusal> for crate::refusal::Refusal {
    fn from(value: UnitRefusal) -> Self {
        value.into_refusal()
    }
}

impl fmt::Display for UnitRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} [{} exit={}]: ",
            self.code(),
            self.name(),
            self.guard(),
            self.exit_code()
        )?;
        match self {
            Self::UnregisteredUnit {
                source,
                column,
                missing_field,
            } => write!(
                f,
                "source '{source}' column '{column}' missing '{missing_field}' (fix: {})",
                self.fix()
            ),
            Self::BasisMismatch { field, left, right } => write!(
                f,
                "field '{field}' mismatch: left={left}, right={right} (fix: {})",
                self.fix()
            ),
            Self::SupportMismatch {
                left,
                right,
                detail,
            } => write!(
                f,
                "incompatible supports {left} vs {right}: {detail} (fix: {})",
                self.fix()
            ),
            Self::NonAdditiveAggregate {
                kind,
                mix_rule_hint,
            } => write!(
                f,
                "non-additive kind {kind} cannot be summed or averaged unweighted ({mix_rule_hint})"
            ),
            Self::UnregisteredConversion {
                from_unit,
                to_unit,
                reason,
            } => write!(
                f,
                "conversion {from_unit} -> {to_unit} refused: {reason} (fix: {})",
                self.fix()
            ),
            Self::CurrencyWithoutFx {
                left_currency,
                right_currency,
            } => write!(
                f,
                "currencies {left_currency} and {right_currency} cannot combine without FxClaim (fix: {})",
                self.fix()
            ),
            Self::MoneyBasisMismatch {
                field,
                left_basis,
                right_basis,
            } => write!(
                f,
                "money basis field '{field}' differs: left={left_basis} vs right={right_basis}"
            ),
            Self::UndeclaredRounding { site, reason } => {
                write!(f, "rounding site '{site}': {reason} (fix: {})", self.fix())
            }
        }
    }
}

impl Error for UnitRefusal {}

// ============================================================================
// Validation Helpers
// ============================================================================

pub(crate) fn validate_descriptor_token(
    raw: &str,
    field: &'static str,
    source: &str,
) -> Result<String, UnitRefusal> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() != raw.len()
        || trimmed.len() > 128
        || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F)
    {
        return Err(UnitRefusal::UnregisteredUnit {
            source: source.to_string(),
            column: field.to_string(),
            missing_field: field,
        });
    }
    Ok(trimmed.to_string())
}

pub(crate) fn pow10_i128(scale: u8) -> Result<i128, UnitRefusal> {
    if scale > MAX_DECIMAL_SCALE {
        return Err(UnitRefusal::UndeclaredRounding {
            site: "scale".to_string(),
            reason: format!("scale {scale} exceeds MAX_DECIMAL_SCALE ({MAX_DECIMAL_SCALE})"),
        });
    }
    let mut acc: i128 = 1;
    for _ in 0..scale {
        acc = acc
            .checked_mul(10)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "pow10".to_string(),
                reason: "i128 overflow computing 10^scale".to_string(),
            })?;
    }
    Ok(acc)
}

// ============================================================================
// Compile-Time Phantom Dimensions, Bases, and `Qty<D, B, R>` (§8.4)
// ============================================================================

/// Marker trait for a physical or domain dimension.
pub trait Dim {
    const NAME: &'static str;
}

/// Marker trait for dimensions whose values are extensive (additive on matching
/// basis and support). Intensive dimensions (`TemperatureDim`, `RatioDim`,
/// `ProbabilityDim`, `ShareDim`) intentionally do NOT implement `AdditiveDim`.
pub trait AdditiveDim: Dim {}

/// Marker trait for a compile-time basis or scale.
pub trait Basis {
    const NAME: &'static str;
}

/// Scalar representation allowed inside [`Qty`].
pub trait Repr: Copy + PartialEq {}
impl Repr for f64 {}
impl Repr for i128 {}
impl Repr for i64 {}
impl Repr for u64 {}

macro_rules! define_dim {
    ($name:ident, $label:expr, additive) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub struct $name;
        impl Dim for $name {
            const NAME: &'static str = $label;
        }
        impl AdditiveDim for $name {}
    };
    ($name:ident, $label:expr, intensive) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub struct $name;
        impl Dim for $name {
            const NAME: &'static str = $label;
        }
    };
}

macro_rules! define_basis {
    ($name:ident, $label:expr) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub struct $name;
        impl Basis for $name {
            const NAME: &'static str = $label;
        }
    };
}

// Dimensions
define_dim!(DeathsDim, "Deaths", additive);
define_dim!(CasesDim, "Cases", additive);
define_dim!(MoneyDim, "Money", additive);
define_dim!(CountDim, "Count", additive);
define_dim!(DurationDim, "Duration", additive);
define_dim!(AreaDim, "Area", additive);
define_dim!(LengthDim, "Length", additive);
define_dim!(MassDim, "Mass", additive);
define_dim!(TemperatureDim, "Temperature", intensive);
define_dim!(DriveTimeDim, "DriveTime", intensive);
define_dim!(RatioDim, "Ratio", intensive);
define_dim!(ProbabilityDim, "Probability", intensive);
define_dim!(ShareDim, "Share", intensive);

// Death bases and compile-time vintage markers
define_basis!(ResidenceBasis, "Deaths::Residence");
define_basis!(OccurrenceBasis, "Deaths::Occurrence");

/// Compile-time composite basis tagging an underlying basis with a release vintage year.
///
/// Prevents summing across vintages at compile time (`ADR-UNIT-01`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct VintageBasis<B: Basis, const YEAR: u16>(PhantomData<B>);

impl<B: Basis, const YEAR: u16> Basis for VintageBasis<B, YEAR> {
    const NAME: &'static str = B::NAME;
}

// Case channel bases
define_basis!(AtNeedChannelBasis, "Cases::AtNeed");
define_basis!(MaturedPreneedChannelBasis, "Cases::MaturedPreneed");
define_basis!(DirectBrandChannelBasis, "Cases::DirectBrand");

// Money basis phantom markers
define_basis!(GplListBasis, "Money::GplList");
define_basis!(ContractPriceBasis, "Money::ContractPrice");
define_basis!(CollectedBasis, "Money::Collected");
define_basis!(WholesaleBasis, "Money::Wholesale");
define_basis!(StatutoryBasis, "Money::Statutory");
define_basis!(TrustCarryingCostBasis, "Money::TrustCarrying::Cost");
define_basis!(
    TrustCarryingFairValueBasis,
    "Money::TrustCarrying::FairValue"
);
define_basis!(CostAtFulfilmentBasis, "Money::CostAtFulfilment");

// Area, routing, temperature, length, mass, clock bases
define_basis!(LegalAreaBasis, "Area::Legal");
define_basis!(GisAreaBasis, "Area::Gis");
define_basis!(OdblLaneBasis, "DriveTime::O");
define_basis!(TigerLaneBasis, "DriveTime::T");
define_basis!(FahrenheitBasis, "Temperature::Fahrenheit");
define_basis!(CelsiusBasis, "Temperature::Celsius");
define_basis!(KelvinBasis, "Temperature::Kelvin");
define_basis!(FootBasis, "Length::ft");
define_basis!(MeterBasis, "Length::m");
define_basis!(PoundBasis, "Mass::lb");
define_basis!(KilogramBasis, "Mass::kg");
define_basis!(ElapsedClockBasis, "Duration::Elapsed");
define_basis!(WallClockBasis, "Duration::WallClock");

/// Typed quantity carrying compile-time phantom dimension `D` and basis `B` (§8.4).
///
/// Addition and subtraction are defined **only** when both `D` and `B` are identical
/// and `D: AdditiveDim`.
///
/// # Compile-fail proofs (`GATE-UNIT-01`, `ADR-UNIT-01`)
///
/// Mixing `Deaths{Residence}` and `Deaths{Occurrence}` fails to compile:
///
/// ```compile_fail
/// use fdcare_core::units::{DeathsDim, OccurrenceBasis, Qty, ResidenceBasis};
///
/// let res: Qty<DeathsDim, ResidenceBasis, i128> = Qty::from_int(100);
/// let occ: Qty<DeathsDim, OccurrenceBasis, i128> = Qty::from_int(105);
/// let _mixed = res + occ;
/// ```
///
/// Summing across compile-time vintages fails to compile:
///
/// ```compile_fail
/// use fdcare_core::units::{DeathsDim, Qty, ResidenceBasis, VintageBasis};
///
/// let v2024: Qty<DeathsDim, VintageBasis<ResidenceBasis, 2024>, i128> = Qty::from_int(50);
/// let v2025: Qty<DeathsDim, VintageBasis<ResidenceBasis, 2025>, i128> = Qty::from_int(52);
/// let _mixed = v2024 + v2025;
/// ```
///
/// Summing `GplList` money and `Collected` money fails to compile:
///
/// ```compile_fail
/// use fdcare_core::units::{CollectedBasis, GplListBasis, MoneyDim, Qty};
///
/// let list_p: Qty<MoneyDim, GplListBasis, i128> = Qty::from_int(850_000);
/// let coll_p: Qty<MoneyDim, CollectedBasis, i128> = Qty::from_int(720_000);
/// let _mixed = list_p + coll_p;
/// ```
///
/// Summing `LegalArea` and `GisArea` fails to compile:
///
/// ```compile_fail
/// use fdcare_core::units::{AreaDim, GisAreaBasis, LegalAreaBasis, Qty};
///
/// let legal: Qty<AreaDim, LegalAreaBasis, i128> = Qty::from_int(10_000);
/// let gis: Qty<AreaDim, GisAreaBasis, i128> = Qty::from_int(10_040);
/// let _mixed = legal + gis;
/// ```
///
/// Summing intensive `Temperature` values fails to compile:
///
/// ```compile_fail
/// use fdcare_core::units::{CelsiusBasis, Qty, TemperatureDim};
///
/// let t1: Qty<TemperatureDim, CelsiusBasis, f64> = Qty::try_new_f64(4.0).unwrap();
/// let t2: Qty<TemperatureDim, CelsiusBasis, f64> = Qty::try_new_f64(4.0).unwrap();
/// let _bad = t1 + t2;
/// ```
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Qty<D: Dim, B: Basis, R: Repr = f64> {
    v: R,
    _p: PhantomData<(D, B)>,
}

impl<D: Dim, B: Basis, R: Repr + fmt::Debug> fmt::Debug for Qty<D, B, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Qty<{}, {}>({:?})", D::NAME, B::NAME, self.v)
    }
}

impl<D: Dim, B: Basis, R: Repr> Qty<D, B, R> {
    /// Read the underlying typed value.
    #[must_use]
    pub const fn raw(self) -> R {
        self.v
    }
}

impl<D: Dim, B: Basis> Qty<D, B, f64> {
    /// Construct a finite floating-point `Qty`, rejecting `NaN` and `±inf` (`FMT-SCALAR-1`)
    /// and canonicalizing `-0.0` to `+0.0`.
    pub fn try_new_f64(v: f64) -> Result<Self, UnitRefusal> {
        if !v.is_finite() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: format!("Qty::try_new_f64<{},{}>", D::NAME, B::NAME),
                reason: "non-finite f64 rejected (FMT-SCALAR-1)".to_string(),
            });
        }
        let canon = if v == 0.0 { 0.0 } else { v };
        Ok(Self {
            v: canon,
            _p: PhantomData,
        })
    }
}

impl<D: Dim, B: Basis> Qty<D, B, i128> {
    /// Construct an exact integer-backed `Qty`.
    #[must_use]
    pub const fn from_int(v: i128) -> Self {
        Self { v, _p: PhantomData }
    }
}

impl<D: AdditiveDim, B: Basis> Qty<D, B, i128> {
    /// Checked addition of matching extensive integer quantities (overflow refuses, never wraps).
    pub fn checked_add(self, rhs: Self) -> Result<Self, UnitRefusal> {
        self.v
            .checked_add(rhs.v)
            .map(Self::from_int)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: format!("Qty::checked_add<{},{}>", D::NAME, B::NAME),
                reason: "i128 addition overflow".to_string(),
            })
    }

    /// Checked subtraction of matching extensive integer quantities (overflow refuses, never wraps).
    pub fn checked_sub(self, rhs: Self) -> Result<Self, UnitRefusal> {
        self.v
            .checked_sub(rhs.v)
            .map(Self::from_int)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: format!("Qty::checked_sub<{},{}>", D::NAME, B::NAME),
                reason: "i128 subtraction overflow".to_string(),
            })
    }
}

impl<D: AdditiveDim, B: Basis> Add for Qty<D, B, i128> {
    type Output = Result<Self, UnitRefusal>;

    fn add(self, rhs: Self) -> Self::Output {
        self.checked_add(rhs)
    }
}

impl<D: AdditiveDim, B: Basis> Sub for Qty<D, B, i128> {
    type Output = Result<Self, UnitRefusal>;

    fn sub(self, rhs: Self) -> Self::Output {
        self.checked_sub(rhs)
    }
}

impl<D: AdditiveDim, B: Basis> Add for Qty<D, B, f64> {
    type Output = Result<Self, UnitRefusal>;

    fn add(self, rhs: Self) -> Self::Output {
        Self::try_new_f64(self.v + rhs.v)
    }
}

impl<D: AdditiveDim, B: Basis> Sub for Qty<D, B, f64> {
    type Output = Result<Self, UnitRefusal>;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::try_new_f64(self.v - rhs.v)
    }
}

// ============================================================================
// Exact Rational Arithmetic (BitwisePortable, zero-float legal/constant math)
// ============================================================================

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Exact reduced signed rational `num / den` (`den > 0`, `gcd(|num|, den) == 1`)
/// backed by checked `i128` arithmetic.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ExactRational {
    num: i128,
    den: i128,
}

impl ExactRational {
    /// Construct a reduced exact rational, refusing `den == 0` or `i128::MIN` negation overflow.
    pub fn new(num: i128, den: i128) -> Result<Self, UnitRefusal> {
        if den == 0 {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactRational::new".to_string(),
                reason: "division by zero denominator".to_string(),
            });
        }
        let (n, d) = if den < 0 {
            let neg_n = num
                .checked_neg()
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactRational::new".to_string(),
                    reason: "i128 numerator negation overflow".to_string(),
                })?;
            let neg_d = den
                .checked_neg()
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactRational::new".to_string(),
                    reason: "i128 denominator negation overflow".to_string(),
                })?;
            (neg_n, neg_d)
        } else {
            (num, den)
        };
        if n == 0 {
            return Ok(Self { num: 0, den: 1 });
        }
        let g = gcd_u128(n.unsigned_abs(), d.unsigned_abs());
        let g_i128 = i128::try_from(g).map_err(|_| UnitRefusal::UndeclaredRounding {
            site: "ExactRational::new".to_string(),
            reason: "gcd conversion overflow".to_string(),
        })?;
        Ok(Self {
            num: n / g_i128,
            den: d / g_i128,
        })
    }

    /// Construct from an exact integer.
    #[must_use]
    pub const fn from_int(n: i128) -> Self {
        Self { num: n, den: 1 }
    }

    /// Numerator of the reduced rational.
    #[must_use]
    pub const fn num(self) -> i128 {
        self.num
    }

    /// Strictly positive denominator of the reduced rational.
    #[must_use]
    pub const fn den(self) -> i128 {
        self.den
    }

    /// Checked rational addition.
    pub fn checked_add(self, rhs: Self) -> Result<Self, UnitRefusal> {
        let g = gcd_u128(self.den.unsigned_abs(), rhs.den.unsigned_abs());
        let g_i128 = i128::try_from(g).map_err(|_| UnitRefusal::UndeclaredRounding {
            site: "ExactRational::checked_add".to_string(),
            reason: "gcd overflow".to_string(),
        })?;
        let left_mul = rhs.den / g_i128;
        let right_mul = self.den / g_i128;
        let a = self
            .num
            .checked_mul(left_mul)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "ExactRational::checked_add".to_string(),
                reason: "i128 overflow in numerator".to_string(),
            })?;
        let b = rhs
            .num
            .checked_mul(right_mul)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "ExactRational::checked_add".to_string(),
                reason: "i128 overflow in numerator".to_string(),
            })?;
        let num = a
            .checked_add(b)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "ExactRational::checked_add".to_string(),
                reason: "i128 overflow summing numerators".to_string(),
            })?;
        let den =
            self.den
                .checked_mul(left_mul)
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactRational::checked_add".to_string(),
                    reason: "i128 overflow in denominator".to_string(),
                })?;
        Self::new(num, den)
    }

    /// Checked rational subtraction.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, UnitRefusal> {
        let neg_rhs = Self {
            num: rhs
                .num
                .checked_neg()
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactRational::checked_sub".to_string(),
                    reason: "i128 negation overflow".to_string(),
                })?,
            den: rhs.den,
        };
        self.checked_add(neg_rhs)
    }

    /// Checked rational multiplication with cross-cancellation to avoid unnecessary overflow.
    pub fn checked_mul(self, rhs: Self) -> Result<Self, UnitRefusal> {
        if self.num == 0 || rhs.num == 0 {
            return Ok(Self::from_int(0));
        }
        let g1 = gcd_u128(self.num.unsigned_abs(), rhs.den.unsigned_abs()) as i128;
        let g2 = gcd_u128(rhs.num.unsigned_abs(), self.den.unsigned_abs()) as i128;
        let num = (self.num / g1).checked_mul(rhs.num / g2).ok_or_else(|| {
            UnitRefusal::UndeclaredRounding {
                site: "ExactRational::checked_mul".to_string(),
                reason: "i128 multiplication overflow in numerator".to_string(),
            }
        })?;
        let den = (self.den / g2).checked_mul(rhs.den / g1).ok_or_else(|| {
            UnitRefusal::UndeclaredRounding {
                site: "ExactRational::checked_mul".to_string(),
                reason: "i128 multiplication overflow in denominator".to_string(),
            }
        })?;
        Self::new(num, den)
    }

    /// Checked rational division.
    pub fn checked_div(self, rhs: Self) -> Result<Self, UnitRefusal> {
        if rhs.num == 0 {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactRational::checked_div".to_string(),
                reason: "division by zero rational".to_string(),
            });
        }
        let inv = Self::new(rhs.den, rhs.num)?;
        self.checked_mul(inv)
    }

    /// Exact total comparison using overflow-safe 256-bit cross-multiplication.
    #[must_use]
    pub fn exact_cmp(self, rhs: Self) -> Ordering {
        if self.num == rhs.num && self.den == rhs.den {
            return Ordering::Equal;
        }
        match (self.num.cmp(&0), rhs.num.cmp(&0)) {
            (Ordering::Less, Ordering::Equal | Ordering::Greater) => return Ordering::Less,
            (Ordering::Equal | Ordering::Greater, Ordering::Less) => return Ordering::Greater,
            (Ordering::Equal, Ordering::Greater) => return Ordering::Less,
            (Ordering::Greater, Ordering::Equal) => return Ordering::Greater,
            (Ordering::Equal, Ordering::Equal) => return Ordering::Equal,
            _ => {}
        }
        let lhs_prod = mul_u128_wide(self.num.unsigned_abs(), rhs.den.unsigned_abs());
        let rhs_prod = mul_u128_wide(rhs.num.unsigned_abs(), self.den.unsigned_abs());
        let mag_ord = lhs_prod.cmp(&rhs_prod);
        if self.num < 0 {
            mag_ord.reverse()
        } else {
            mag_ord
        }
    }

    /// Round this exact rational to an [`ExactQty`] at `rounding.scale` using the declared FA law.
    pub fn round_to_exact_qty(
        self,
        unit: UnitRef,
        rounding: &Rounding,
    ) -> Result<(ExactQty, RoundingAudit), UnitRefusal> {
        let factor = pow10_i128(rounding.scale)?;
        let scaled = self.checked_mul(Self::from_int(factor))?;
        let mantissa = round_rational_i128(scaled.num, scaled.den, rounding.rule)?;
        let qty = ExactQty::new(mantissa, rounding.scale, unit)?;
        let audit = RoundingAudit::new(
            rounding.clone(),
            format!("{}/{}", self.num, self.den),
            qty.to_decimal_string(),
        );
        Ok((qty, audit))
    }
}

impl Ord for ExactRational {
    fn cmp(&self, other: &Self) -> Ordering {
        self.exact_cmp(*other)
    }
}

impl PartialOrd for ExactRational {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ExactRational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

/// Exact 128×128 -> 256-bit unsigned product `(hi, lo)` so `ExactRational::cmp` never overflows.
fn mul_u128_wide(a: u128, b: u128) -> (u128, u128) {
    let a_lo = a & 0xFFFF_FFFF_FFFF_FFFF;
    let a_hi = a >> 64;
    let b_lo = b & 0xFFFF_FFFF_FFFF_FFFF;
    let b_hi = b >> 64;

    let ll = a_lo * b_lo;
    let lh = a_lo * b_hi;
    let hl = a_hi * b_lo;
    let hh = a_hi * b_hi;

    let mid1 = (ll >> 64) + (lh & 0xFFFF_FFFF_FFFF_FFFF) + (hl & 0xFFFF_FFFF_FFFF_FFFF);
    let lo = (ll & 0xFFFF_FFFF_FFFF_FFFF) | (mid1 << 64);
    let hi = hh + (lh >> 64) + (hl >> 64) + (mid1 >> 64);
    (hi, lo)
}

// ============================================================================
// Exact Decimal `ExactQty` & `UnitRef` (§8.4)
// ============================================================================

/// Canonical unit reference (code + version) carried by [`ExactQty`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct UnitRef {
    code: String,
    version: u16,
}

impl UnitRef {
    /// Construct a validated unit reference.
    pub fn new(code: &str, version: u16) -> Result<Self, UnitRefusal> {
        let clean = validate_descriptor_token(code, "unit", "UnitRef")?;
        Ok(Self {
            code: clean,
            version,
        })
    }

    /// Canonical unit code (e.g. `"USD"`, `"degF"`, `"degC"`, `"ft"`, `"m"`, `"lb"`, `"kg"`).
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }

    /// Unit definition version.
    #[must_use]
    pub const fn version(&self) -> u16 {
        self.version
    }

    /// Convenience constructors for definitional physical units (`version = 0`).
    #[must_use]
    pub fn feet() -> Self {
        Self {
            code: "ft".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn meters() -> Self {
        Self {
            code: "m".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn pounds() -> Self {
        Self {
            code: "lb".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn kilograms() -> Self {
        Self {
            code: "kg".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn deg_f() -> Self {
        Self {
            code: "degF".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn deg_c() -> Self {
        Self {
            code: "degC".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn kelvin() -> Self {
        Self {
            code: "K".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn count() -> Self {
        Self {
            code: "count".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn ratio() -> Self {
        Self {
            code: "ratio".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn hours() -> Self {
        Self {
            code: "h".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn minutes() -> Self {
        Self {
            code: "min".to_string(),
            version: 0,
        }
    }

    #[must_use]
    pub fn sq_ft() -> Self {
        Self {
            code: "sqft".to_string(),
            version: 0,
        }
    }
}

impl fmt::Display for UnitRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@v{}", self.code, self.version)
    }
}

/// Exact base-10 fixed-scale quantity (`mantissa * 10^-scale`) for ledger,
/// money, contract outputs, and statutory bounds (§8.4).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ExactQty {
    mantissa: i128,
    scale: u8,
    unit: UnitRef,
}

impl ExactQty {
    /// Construct an `ExactQty` with validated scale `<= MAX_DECIMAL_SCALE`.
    pub fn new(mantissa: i128, scale: u8, unit: UnitRef) -> Result<Self, UnitRefusal> {
        let _ = pow10_i128(scale)?;
        Ok(Self {
            mantissa,
            scale,
            unit,
        })
    }

    /// Parse exact decimal text (e.g. `"-1234.56"`, `"0.3048"`, `"40"`) directly
    /// into `ExactQty`, **never** passing through `f64` (§8.4).
    pub fn parse_decimal(text: &str, unit: UnitRef) -> Result<Self, UnitRefusal> {
        let s = text.trim();
        if s.is_empty() || s.len() != text.len() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("empty or padded decimal string: {text:?}"),
            });
        }
        let (neg, body) = if let Some(rest) = s.strip_prefix('-') {
            (true, rest)
        } else if let Some(rest) = s.strip_prefix('+') {
            (false, rest)
        } else {
            (false, s)
        };
        if body.is_empty() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("sign without digits: {text:?}"),
            });
        }
        let mut parts = body.split('.');
        let int_part = parts.next().unwrap_or("");
        let frac_part = parts.next();
        if parts.next().is_some() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("multiple decimal points in {text:?}"),
            });
        }
        if int_part.is_empty() && frac_part.is_none_or(str::is_empty) {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("no digits in {text:?}"),
            });
        }
        let frac = frac_part.unwrap_or("");
        if frac_part.is_some() && frac.is_empty() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("trailing decimal point without fractional digits in {text:?}"),
            });
        }
        if !int_part.bytes().all(|b| b.is_ascii_digit())
            || !frac.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("non-digit or exponent character in exact decimal {text:?}"),
            });
        }
        let scale = u8::try_from(frac.len()).map_err(|_| UnitRefusal::UndeclaredRounding {
            site: "ExactQty::parse_decimal".to_string(),
            reason: format!("fractional scale exceeds u8 in {text:?}"),
        })?;
        let _ = pow10_i128(scale)?;

        let mut mag: u128 = 0;
        for b in int_part.bytes().chain(frac.bytes()) {
            let d = u128::from(b - b'0');
            mag = mag
                .checked_mul(10)
                .and_then(|v| v.checked_add(d))
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactQty::parse_decimal".to_string(),
                    reason: format!("mantissa overflow parsing {text:?}"),
                })?;
        }
        let mantissa = if neg {
            if mag == 0 {
                0
            } else if mag == (i128::MAX as u128) + 1 {
                i128::MIN
            } else {
                let pos = i128::try_from(mag).map_err(|_| UnitRefusal::UndeclaredRounding {
                    site: "ExactQty::parse_decimal".to_string(),
                    reason: format!("negative i128 overflow parsing {text:?}"),
                })?;
                -pos
            }
        } else {
            i128::try_from(mag).map_err(|_| UnitRefusal::UndeclaredRounding {
                site: "ExactQty::parse_decimal".to_string(),
                reason: format!("positive i128 overflow parsing {text:?}"),
            })?
        };
        Ok(Self {
            mantissa,
            scale,
            unit,
        })
    }

    /// Always refuses with `FDCARE-REF-107 UndeclaredRounding` (§8.4, §8.6):
    /// an `f64` may never enter `ExactQty` without an explicit [`Rounding`].
    pub fn from_f64_without_rounding(_value: f64, unit: UnitRef) -> Result<Self, UnitRefusal> {
        Err(UnitRefusal::UndeclaredRounding {
            site: format!("ExactQty::from_f64({})", unit.code()),
            reason: "f64 cannot enter ExactQty without a registered Rounding rule and site"
                .to_string(),
        })
    }

    /// Convert a finite `f64` to `ExactQty` through one explicitly logged [`Rounding`]
    /// using exact IEEE-754 dyadic-rational decomposition (zero float double-rounding).
    pub fn from_f64_with_rounding(
        value: f64,
        unit: UnitRef,
        rounding: &Rounding,
    ) -> Result<(Self, RoundingAudit), UnitRefusal> {
        if !value.is_finite() {
            return Err(UnitRefusal::UndeclaredRounding {
                site: rounding.site.as_str().to_string(),
                reason: "non-finite f64 rejected at rounding boundary (FMT-SCALAR-1)".to_string(),
            });
        }
        let mantissa = round_f64_to_scaled_i128(value, rounding.scale, rounding.rule)?;
        let qty = Self::new(mantissa, rounding.scale, unit)?;
        let audit = RoundingAudit::new(
            rounding.clone(),
            format!("f64_bits:0x{:016x}", value.to_bits()),
            qty.to_decimal_string(),
        );
        Ok((qty, audit))
    }

    /// Exact `i128` mantissa.
    #[must_use]
    pub const fn mantissa(&self) -> i128 {
        self.mantissa
    }

    /// Decimal scale (`0..=18`).
    #[must_use]
    pub const fn scale(&self) -> u8 {
        self.scale
    }

    /// Unit reference.
    #[must_use]
    pub fn unit(&self) -> &UnitRef {
        &self.unit
    }

    /// Convert to an exact reduced [`ExactRational`].
    pub fn to_rational(&self) -> Result<ExactRational, UnitRefusal> {
        let den = pow10_i128(self.scale)?;
        ExactRational::new(self.mantissa, den)
    }

    /// Losslessly increase scale to `target_scale >= self.scale`.
    pub fn rescale_up(&self, target_scale: u8) -> Result<Self, UnitRefusal> {
        if target_scale < self.scale {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactQty::rescale_up".to_string(),
                reason: format!(
                    "reducing scale from {} to {target_scale} requires a declared Rounding",
                    self.scale
                ),
            });
        }
        if target_scale == self.scale {
            return Ok(self.clone());
        }
        let factor = pow10_i128(target_scale - self.scale)?;
        let mantissa =
            self.mantissa
                .checked_mul(factor)
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactQty::rescale_up".to_string(),
                    reason: "i128 overflow scaling mantissa".to_string(),
                })?;
        Self::new(mantissa, target_scale, self.unit.clone())
    }

    /// Rescale (up or down) under an explicitly declared [`Rounding`] rule and site.
    pub fn rescale_with_rounding(
        &self,
        rounding: &Rounding,
    ) -> Result<(Self, RoundingAudit), UnitRefusal> {
        if rounding.scale >= self.scale {
            let up = self.rescale_up(rounding.scale)?;
            let audit = RoundingAudit::new(
                rounding.clone(),
                self.to_decimal_string(),
                up.to_decimal_string(),
            );
            return Ok((up, audit));
        }
        let divisor = pow10_i128(self.scale - rounding.scale)?;
        let rounded = round_rational_i128(self.mantissa, divisor, rounding.rule)?;
        let qty = Self::new(rounded, rounding.scale, self.unit.clone())?;
        let audit = RoundingAudit::new(
            rounding.clone(),
            self.to_decimal_string(),
            qty.to_decimal_string(),
        );
        Ok((qty, audit))
    }

    /// Checked addition requiring identical [`UnitRef`]; refuses `101` on unit mismatch
    /// and refuses `107` on `i128` overflow.
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        if self.unit != rhs.unit {
            return Err(UnitRefusal::BasisMismatch {
                field: "unit",
                left: self.unit.to_string(),
                right: rhs.unit.to_string(),
            });
        }
        let target_scale = self.scale.max(rhs.scale);
        let a = self.rescale_up(target_scale)?;
        let b = rhs.rescale_up(target_scale)?;
        let sum =
            a.mantissa
                .checked_add(b.mantissa)
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactQty::checked_add".to_string(),
                    reason: "i128 addition overflow".to_string(),
                })?;
        Self::new(sum, target_scale, self.unit.clone())
    }

    /// Checked subtraction requiring identical [`UnitRef`].
    pub fn checked_sub(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        if self.unit != rhs.unit {
            return Err(UnitRefusal::BasisMismatch {
                field: "unit",
                left: self.unit.to_string(),
                right: rhs.unit.to_string(),
            });
        }
        let target_scale = self.scale.max(rhs.scale);
        let a = self.rescale_up(target_scale)?;
        let b = rhs.rescale_up(target_scale)?;
        let diff =
            a.mantissa
                .checked_sub(b.mantissa)
                .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                    site: "ExactQty::checked_sub".to_string(),
                    reason: "i128 subtraction overflow".to_string(),
                })?;
        Self::new(diff, target_scale, self.unit.clone())
    }

    /// Exact comparison requiring identical [`UnitRef`].
    pub fn exact_cmp(&self, rhs: &Self) -> Result<Ordering, UnitRefusal> {
        if self.unit != rhs.unit {
            return Err(UnitRefusal::BasisMismatch {
                field: "unit",
                left: self.unit.to_string(),
                right: rhs.unit.to_string(),
            });
        }
        let l = self.to_rational()?;
        let r = rhs.to_rational()?;
        Ok(l.exact_cmp(r))
    }

    /// Render as an exact canonical decimal string (`FMT-SCALAR-1`, never float).
    #[must_use]
    pub fn to_decimal_string(&self) -> String {
        let neg = self.mantissa < 0;
        let mag = self.mantissa.unsigned_abs();
        let digits = mag.to_string();
        let scale = usize::from(self.scale);
        let body = if scale == 0 {
            digits
        } else if digits.len() <= scale {
            let zeros = "0".repeat(scale - digits.len());
            format!("0.{zeros}{digits}")
        } else {
            let split = digits.len() - scale;
            format!("{}.{}", &digits[..split], &digits[split..])
        };
        if neg { format!("-{body}") } else { body }
    }
}

impl fmt::Display for ExactQty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.to_decimal_string(), self.unit)
    }
}

/// Exact IEEE-754 `f64` -> scaled `i128` rounding without float double-rounding.
///
/// Decomposes `value` into its exact dyadic rational `±m * 2^e` (`m: u64`, `e: i32`),
/// scales by `10^scale`, and rounds using exact big-unsigned integer arithmetic so
/// every FA law id `1..=9` is exact across all finite `f64` values within `i128` range.
pub(crate) fn round_f64_to_scaled_i128(
    value: f64,
    scale: u8,
    rule: RoundingRule,
) -> Result<i128, UnitRefusal> {
    if !value.is_finite() {
        return Err(UnitRefusal::UndeclaredRounding {
            site: "round_f64_to_scaled_i128".to_string(),
            reason: "non-finite f64 rejected".to_string(),
        });
    }
    let _ = pow10_i128(scale)?;
    if value == 0.0 {
        return Ok(0);
    }
    let bits = value.to_bits();
    let neg = (bits >> 63) != 0;
    let exp_bits = ((bits >> 52) & 0x7FF) as i32;
    let frac_bits = bits & 0x000F_FFFF_FFFF_FFFF;

    let (sig, exp2): (u64, i32) = if exp_bits == 0 {
        // Subnormal: value = (-1)^neg * frac_bits * 2^(-1074)
        (frac_bits, -1074)
    } else {
        // Normal: value = (-1)^neg * (2^52 + frac_bits) * 2^(exp_bits - 1075)
        ((1_u64 << 52) | frac_bits, exp_bits - 1075)
    };

    // Guard clearly out-of-range huge exponents before shifting.
    if exp2 > 140 {
        return Err(UnitRefusal::UndeclaredRounding {
            site: "round_f64_to_scaled_i128".to_string(),
            reason: "f64 magnitude exceeds i128 range".to_string(),
        });
    }

    // Represent exact magnitude `sig * 10^scale * 2^exp2` as:
    //   if exp2 >= 0: integer = sig * 10^scale * 2^exp2, rem = 0
    //   if exp2 < 0:  num = sig * 10^scale, den = 2^(-exp2)
    let p10 = pow10_i128(scale)? as u128;
    let base_num =
        u128::from(sig)
            .checked_mul(p10)
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "round_f64_to_scaled_i128".to_string(),
                reason: "u128 overflow scaling f64 significand".to_string(),
            })?;

    if exp2 >= 0 {
        let shift = exp2 as u32;
        let mag = if shift == 0 {
            base_num
        } else {
            if shift >= 128 || (base_num >> (128 - shift)) != 0 {
                return Err(UnitRefusal::UndeclaredRounding {
                    site: "round_f64_to_scaled_i128".to_string(),
                    reason: "f64 magnitude overflows i128 after scaling".to_string(),
                });
            }
            base_num << shift
        };
        return signed_u128_to_i128(mag, neg);
    }

    // exp2 < 0: divide `base_num` by `2^k` where k = (-exp2) as u32.
    let k = (-exp2) as u32;
    let (q_mag, half_cmp, has_rem): (u128, Ordering, bool) = if k >= 128 {
        // 0 < base_num < 2^128 <= 2^k, so quotient is 0.
        // Compare 2 * base_num against 2^k (i.e. base_num against 2^(k-1)).
        let cmp = if k == 128 {
            base_num.cmp(&(1_u128 << 127))
        } else {
            Ordering::Less
        };
        (0, cmp, true)
    } else {
        let q = base_num >> k;
        let rem_mask = (1_u128 << k) - 1;
        let rem = base_num & rem_mask;
        if rem == 0 {
            (q, Ordering::Less, false)
        } else {
            let half = 1_u128 << (k - 1);
            (q, rem.cmp(&half), true)
        }
    };

    if !has_rem {
        return signed_u128_to_i128(q_mag, neg);
    }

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
                site: "round_f64_to_scaled_i128".to_string(),
                reason: "u128 overflow rounding f64".to_string(),
            })?
    } else {
        q_mag
    };
    signed_u128_to_i128(final_mag, neg)
}

pub(crate) fn signed_u128_to_i128(mag: u128, neg: bool) -> Result<i128, UnitRefusal> {
    if neg {
        if mag == 0 {
            Ok(0)
        } else if mag == (i128::MAX as u128) + 1 {
            Ok(i128::MIN)
        } else {
            let pos = i128::try_from(mag).map_err(|_| UnitRefusal::UndeclaredRounding {
                site: "signed_u128_to_i128".to_string(),
                reason: "negative i128 overflow".to_string(),
            })?;
            Ok(-pos)
        }
    } else {
        i128::try_from(mag).map_err(|_| UnitRefusal::UndeclaredRounding {
            site: "signed_u128_to_i128".to_string(),
            reason: "positive i128 overflow".to_string(),
        })
    }
}

// ============================================================================
// Definitional Constants (ADR-UNIT-02, OPEN-UNIT-1; BD-030) & Conversion Cards
// ============================================================================

#[path = "constants.rs"]
pub mod constants;

/// Registered conversion card with an explicit affine law `y = factor * x + offset`
/// and a closed validity box `[min_input, max_input]` (`INV-UNIT-2`, `104`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ConversionCard {
    pub card_id: String,
    pub from_unit: UnitRef,
    pub to_unit: UnitRef,
    pub factor: ExactRational,
    pub offset: ExactRational,
    pub valid_min: ExactRational,
    pub valid_max: ExactRational,
}

impl ConversionCard {
    /// Construct a validated conversion card (rejects inverted validity box).
    pub fn new(
        card_id: &str,
        from_unit: UnitRef,
        to_unit: UnitRef,
        factor: ExactRational,
        offset: ExactRational,
        valid_min: ExactRational,
        valid_max: ExactRational,
    ) -> Result<Self, UnitRefusal> {
        let id = validate_descriptor_token(card_id, "card_id", "ConversionCard")?;
        if valid_min > valid_max {
            return Err(UnitRefusal::UnregisteredConversion {
                from_unit: from_unit.to_string(),
                to_unit: to_unit.to_string(),
                reason: format!("invalid validity box [{valid_min}, {valid_max}]"),
            });
        }
        Ok(Self {
            card_id: id,
            from_unit,
            to_unit,
            factor,
            offset,
            valid_min,
            valid_max,
        })
    }

    /// Apply this registered conversion card, refusing `104` if the input unit does
    /// not match or the value lies outside `[valid_min, valid_max]`.
    pub fn apply(
        &self,
        qty: &ExactQty,
        rounding: &Rounding,
    ) -> Result<(ExactQty, RoundingAudit), UnitRefusal> {
        if qty.unit() != &self.from_unit {
            return Err(UnitRefusal::UnregisteredConversion {
                from_unit: qty.unit().to_string(),
                to_unit: self.to_unit.to_string(),
                reason: format!(
                    "card '{}' expects source unit {}, got {}",
                    self.card_id,
                    self.from_unit,
                    qty.unit()
                ),
            });
        }
        let x = qty.to_rational()?;
        if !(self.valid_min..=self.valid_max).contains(&x) {
            return Err(UnitRefusal::UnregisteredConversion {
                from_unit: self.from_unit.to_string(),
                to_unit: self.to_unit.to_string(),
                reason: format!(
                    "value {x} outside card '{}' validity box [{}, {}]",
                    self.card_id, self.valid_min, self.valid_max
                ),
            });
        }
        let y = x.checked_mul(self.factor)?.checked_add(self.offset)?;
        y.round_to_exact_qty(self.to_unit.clone(), rounding)
    }
}

/// Always refuses `FDCARE-REF-104 UnregisteredConversion` (`INV-UNIT-2`):
/// ad-hoc typed-in conversion factors are never permitted.
pub fn convert_with_ad_hoc_factor(
    qty: &ExactQty,
    target_unit: &UnitRef,
    _ad_hoc_factor: ExactRational,
) -> Result<ExactQty, UnitRefusal> {
    Err(UnitRefusal::UnregisteredConversion {
        from_unit: qty.unit().to_string(),
        to_unit: target_unit.to_string(),
        reason: "ad-hoc typed-in conversion factor forbidden by INV-UNIT-2".to_string(),
    })
}

// ============================================================================
// Exact Intervals, Outward Rounding, and Temperature Bound Straddling (NL-16)
// ============================================================================

/// Exact rational interval, either closed `[lo, hi]` or half-open `[lo, hi)`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExactInterval {
    lo: ExactRational,
    hi: ExactRational,
    hi_inclusive: bool,
}

impl ExactInterval {
    /// Construct a closed interval `[lo, hi]`.
    pub fn closed(lo: ExactRational, hi: ExactRational) -> Result<Self, UnitRefusal> {
        if lo > hi {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactInterval::closed".to_string(),
                reason: format!("inverted interval [{lo}, {hi}]"),
            });
        }
        Ok(Self {
            lo,
            hi,
            hi_inclusive: true,
        })
    }

    /// Construct a half-open interval `[lo, hi)`.
    pub fn half_open(lo: ExactRational, hi: ExactRational) -> Result<Self, UnitRefusal> {
        if lo >= hi {
            return Err(UnitRefusal::UndeclaredRounding {
                site: "ExactInterval::half_open".to_string(),
                reason: format!("empty or inverted half-open interval [{lo}, {hi})"),
            });
        }
        Ok(Self {
            lo,
            hi,
            hi_inclusive: false,
        })
    }

    #[must_use]
    pub const fn lo(self) -> ExactRational {
        self.lo
    }

    #[must_use]
    pub const fn hi(self) -> ExactRational {
        self.hi
    }

    #[must_use]
    pub const fn hi_inclusive(self) -> bool {
        self.hi_inclusive
    }

    /// Round an interval **outward** to `scale` decimal places (§8.4):
    /// `lo` rounds with FA law 7 (`Floor`), `hi` rounds with FA law 6 (`Ceiling`).
    pub fn round_outward(
        self,
        scale: u8,
        unit: UnitRef,
        site: &str,
    ) -> Result<(ExactQty, ExactQty), UnitRefusal> {
        let lo_r = Rounding::new(RoundingRule::Floor, scale, site)?;
        let hi_r = Rounding::new(RoundingRule::Ceiling, scale, site)?;
        let (lo_q, _) = self.lo.round_to_exact_qty(unit.clone(), &lo_r)?;
        let (hi_q, _) = self.hi.round_to_exact_qty(unit, &hi_r)?;
        Ok((lo_q, hi_q))
    }
}

/// Reason a bound comparison cannot resolve deterministically (`NL-16`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoundIndeterminate {
    /// Interval straddles the legal bound (contains both compliant and non-compliant points).
    BoundStraddled {
        bound: ExactRational,
        interval_lo: ExactRational,
        interval_hi: ExactRational,
    },
    /// Required measurement evidence is missing.
    MissingEvidence,
}

/// Tri-state statutory bound evaluation (`NL-16`, `GATE-UNIT-01`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoundEval {
    Satisfied,
    Violated,
    Indeterminate(BoundIndeterminate),
}

/// Temperature reading carrying its scale and resolution/calibration interval (§8.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TemperatureReading {
    pub scale: TempScale,
    pub interval: ExactInterval,
}

impl TemperatureReading {
    /// Construct the exact half-open interval `[d − 0.05, d + 0.05) °C` for a
    /// display value rounded to one decimal place (passed as integer tenths of °C,
    /// e.g. `44` for `"4.4 °C"` -> `[4.35, 4.45) °C` = `[39.83, 40.01) °F`).
    pub fn from_displayed_celsius_tenths(tenths_c: i128) -> Result<Self, UnitRefusal> {
        let lo_num = tenths_c
            .checked_mul(10)
            .and_then(|v| v.checked_sub(5))
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "TemperatureReading::from_displayed_celsius_tenths".to_string(),
                reason: "i128 overflow computing lower endpoint".to_string(),
            })?;
        let hi_num = tenths_c
            .checked_mul(10)
            .and_then(|v| v.checked_add(5))
            .ok_or_else(|| UnitRefusal::UndeclaredRounding {
                site: "TemperatureReading::from_displayed_celsius_tenths".to_string(),
                reason: "i128 overflow computing upper endpoint".to_string(),
            })?;
        let lo = ExactRational::new(lo_num, 100)?;
        let hi = ExactRational::new(hi_num, 100)?;
        Ok(Self {
            scale: TempScale::Celsius,
            interval: ExactInterval::half_open(lo, hi)?,
        })
    }

    /// Convert this temperature reading's exact interval to `target_scale` without rounding.
    pub fn to_exact_scale(self, target_scale: TempScale) -> Result<Self, UnitRefusal> {
        if self.scale == target_scale {
            return Ok(self);
        }
        let convert_pt = |x: ExactRational| -> Result<ExactRational, UnitRefusal> {
            let c = match self.scale {
                TempScale::Celsius => x,
                TempScale::Fahrenheit => constants::fahrenheit_to_celsius_exact(x)?,
                TempScale::Kelvin => constants::kelvin_to_celsius_exact(x)?,
            };
            match target_scale {
                TempScale::Celsius => Ok(c),
                TempScale::Fahrenheit => constants::celsius_to_fahrenheit_exact(c),
                TempScale::Kelvin => constants::celsius_to_kelvin_exact(c),
            }
        };
        let lo = convert_pt(self.interval.lo())?;
        let hi = convert_pt(self.interval.hi())?;
        let interval = if self.interval.hi_inclusive() {
            ExactInterval::closed(lo, hi)?
        } else {
            ExactInterval::half_open(lo, hi)?
        };
        Ok(Self {
            scale: target_scale,
            interval,
        })
    }

    /// Evaluate whether every point in the reading satisfies `T <= bound` in `bound_scale`
    /// (`ADR-UNIT-02`, `NL-16`).
    ///
    /// - If every point in the interval is `<= bound` -> [`BoundEval::Satisfied`].
    /// - If every point in the interval is `> bound` -> [`BoundEval::Violated`].
    /// - If the interval contains points both `<= bound` and `> bound` ->
    ///   [`BoundEval::Indeterminate(BoundIndeterminate::BoundStraddled)`].
    pub fn evaluate_max_bound(
        self,
        bound: ExactRational,
        bound_scale: TempScale,
    ) -> Result<BoundEval, UnitRefusal> {
        let in_scale = self.to_exact_scale(bound_scale)?;
        let lo = in_scale.interval.lo();
        let hi = in_scale.interval.hi();

        // For [lo, hi): every point x has lo <= x < hi.
        //   All points <= bound  iff  hi <= bound.
        //   All points > bound   iff  lo > bound.
        // For [lo, hi]: every point x has lo <= x <= hi.
        //   All points <= bound  iff  hi <= bound.
        //   All points > bound   iff  lo > bound.
        if hi <= bound {
            Ok(BoundEval::Satisfied)
        } else if lo > bound {
            Ok(BoundEval::Violated)
        } else {
            Ok(BoundEval::Indeterminate(
                BoundIndeterminate::BoundStraddled {
                    bound,
                    interval_lo: lo,
                    interval_hi: hi,
                },
            ))
        }
    }
}

// ============================================================================
// Runtime QuantityKind, SupportDescriptor, DialectRow, and Guards (§8.4, §8.6)
// ============================================================================

/// Basis of a mortality count (`B2 INV-DC-BASIS`, `NL-17`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DeathBasis {
    Residence,
    Occurrence,
}

/// Case volume channel (§8.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Channel {
    AtNeed,
    MaturedPreneed,
    DirectBrand,
}

/// Temperature scale (§8.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TempScale {
    Fahrenheit,
    Celsius,
    Kelvin,
}

/// Routing distance/time lane (§8.4, `ADJ-12`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum RoutingLane {
    /// ODbL lane (`O`).
    Odbl,
    /// TIGER public-domain lane (`T`).
    Tiger,
}

/// Legal vs GIS area basis (§8.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AreaBasis {
    Legal { instrument: String },
    Gis { layer: String },
}

/// Counted entity kind for `QuantityKind::Count` (§8.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CountOf {
    Spaces { kind: String },
    Slots,
    Retorts,
    Vehicles,
    Sites,
    Cases,
    Custom(String),
}

/// Duration clock kind (§8.4).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ClockKind {
    OutOfRefrigeration,
    Refrigerated,
    DryIce,
    Waiting,
    Dwell,
    ContractAge,
}

/// Runtime data vintage descriptor (e.g. `"wonder-2026-11"`, `"statcan-2026-09"`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DataVintage(String);

impl DataVintage {
    pub fn new(raw: &str) -> Result<Self, UnitRefusal> {
        Ok(Self(validate_descriptor_token(
            raw,
            "data_vintage",
            "DataVintage",
        )?))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DataVintage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Runtime population denominator vintage descriptor (`E320`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PopVintage(String);

impl PopVintage {
    pub fn new(raw: &str) -> Result<Self, UnitRefusal> {
        Ok(Self(validate_descriptor_token(
            raw,
            "pop_vintage",
            "PopVintage",
        )?))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for PopVintage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Runtime comparable-store base descriptor (prevents splicing SCI's 347,894 and 350,607; `E206`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ComparableBase(String);

impl ComparableBase {
    pub fn new(raw: &str) -> Result<Self, UnitRefusal> {
        Ok(Self(validate_descriptor_token(
            raw,
            "comparable_base",
            "ComparableBase",
        )?))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ComparableBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Runtime routing snapshot vintage descriptor.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct RouteVintage(String);

impl RouteVintage {
    pub fn new(raw: &str) -> Result<Self, UnitRefusal> {
        Ok(Self(validate_descriptor_token(
            raw,
            "route_vintage",
            "RouteVintage",
        )?))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RouteVintage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Full runtime quantity kind descriptor (§8.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum QuantityKind {
    Deaths {
        basis: DeathBasis,
        vintage: DataVintage,
        pop: Option<PopVintage>,
    },
    Cases {
        channel: Channel,
        comparable: Option<ComparableBase>,
    },
    Ratio {
        num: Box<QuantityKind>,
        den: Box<QuantityKind>,
    },
    Money {
        basis: MoneyBasis,
        unit: FaUnitRef,
    },
    Count {
        of: CountOf,
    },
    Duration {
        clock: ClockKind,
    },
    Temperature {
        scale: TempScale,
    },
    Area {
        basis: AreaBasis,
    },
    DriveTime {
        lane: RoutingLane,
        vintage: RouteVintage,
    },
    Probability {
        event: String,
    },
    Share {
        def: String,
    },
    Requirement {
        edition: String,
        topic: String,
    },
    Category {
        scheme: String,
    },
    Quantile {
        p_bps: u16,
        of: Box<QuantityKind>,
    },
}

impl QuantityKind {
    /// Returns `true` iff this quantity kind is extensive (additive on matching basis/support).
    #[must_use]
    pub fn is_additive(&self) -> bool {
        matches!(
            self,
            Self::Deaths { .. }
                | Self::Cases { .. }
                | Self::Money { .. }
                | Self::Count { .. }
                | Self::Duration { .. }
                | Self::Area { .. }
        )
    }

    /// Short variant label for diagnostics.
    #[must_use]
    pub const fn variant_name(&self) -> &'static str {
        match self {
            Self::Deaths { .. } => "Deaths",
            Self::Cases { .. } => "Cases",
            Self::Ratio { .. } => "Ratio",
            Self::Money { .. } => "Money",
            Self::Count { .. } => "Count",
            Self::Duration { .. } => "Duration",
            Self::Temperature { .. } => "Temperature",
            Self::Area { .. } => "Area",
            Self::DriveTime { .. } => "DriveTime",
            Self::Probability { .. } => "Probability",
            Self::Share { .. } => "Share",
            Self::Requirement { .. } => "Requirement",
            Self::Category { .. } => "Category",
            Self::Quantile { .. } => "Quantile",
        }
    }

    /// Check canonical equality of two runtime `QuantityKind` descriptors at a kernel boundary,
    /// returning the exact refusal code (`101`, `105`, or `106`) naming the disagreeing field.
    pub fn check_combinable(&self, other: &Self) -> Result<(), UnitRefusal> {
        match (self, other) {
            (
                Self::Deaths {
                    basis: b1,
                    vintage: v1,
                    pop: p1,
                },
                Self::Deaths {
                    basis: b2,
                    vintage: v2,
                    pop: p2,
                },
            ) => {
                if b1 != b2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "deaths.basis",
                        left: format!("{b1:?}"),
                        right: format!("{b2:?}"),
                    });
                }
                if v1 != v2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "deaths.vintage",
                        left: v1.to_string(),
                        right: v2.to_string(),
                    });
                }
                if p1 != p2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "deaths.pop_vintage",
                        left: format!("{p1:?}"),
                        right: format!("{p2:?}"),
                    });
                }
                Ok(())
            }
            (
                Self::Cases {
                    channel: c1,
                    comparable: b1,
                },
                Self::Cases {
                    channel: c2,
                    comparable: b2,
                },
            ) => {
                if c1 != c2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "cases.channel",
                        left: format!("{c1:?}"),
                        right: format!("{c2:?}"),
                    });
                }
                if b1 != b2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "cases.comparable_base",
                        left: format!("{b1:?}"),
                        right: format!("{b2:?}"),
                    });
                }
                Ok(())
            }
            (
                Self::Money {
                    basis: b1,
                    unit: u1,
                },
                Self::Money {
                    basis: b2,
                    unit: u2,
                },
            ) => {
                if u1 != u2 {
                    return Err(UnitRefusal::CurrencyWithoutFx {
                        left_currency: u1.to_string(),
                        right_currency: u2.to_string(),
                    });
                }
                b1.check_compatible(b2)
            }
            (Self::Count { of: o1 }, Self::Count { of: o2 }) => {
                if o1 != o2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "count.of",
                        left: format!("{o1:?}"),
                        right: format!("{o2:?}"),
                    });
                }
                Ok(())
            }
            (Self::Duration { clock: c1 }, Self::Duration { clock: c2 }) => {
                if c1 != c2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "duration.clock",
                        left: format!("{c1:?}"),
                        right: format!("{c2:?}"),
                    });
                }
                Ok(())
            }
            (Self::Area { basis: b1 }, Self::Area { basis: b2 }) => {
                if b1 != b2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "area.basis",
                        left: format!("{b1:?}"),
                        right: format!("{b2:?}"),
                    });
                }
                Ok(())
            }
            (Self::Temperature { scale: s1 }, Self::Temperature { scale: s2 }) => {
                if s1 != s2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "temperature.scale",
                        left: format!("{s1:?}"),
                        right: format!("{s2:?}"),
                    });
                }
                Ok(())
            }
            (
                Self::DriveTime {
                    lane: l1,
                    vintage: v1,
                },
                Self::DriveTime {
                    lane: l2,
                    vintage: v2,
                },
            ) => {
                if l1 != l2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "drive_time.lane",
                        left: format!("{l1:?}"),
                        right: format!("{l2:?}"),
                    });
                }
                if v1 != v2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "drive_time.vintage",
                        left: v1.to_string(),
                        right: v2.to_string(),
                    });
                }
                Ok(())
            }
            (Self::Ratio { num: n1, den: d1 }, Self::Ratio { num: n2, den: d2 }) => {
                n1.check_combinable(n2)?;
                d1.check_combinable(d2)
            }
            (Self::Probability { event: e1 }, Self::Probability { event: e2 }) => {
                if e1 != e2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "probability.event",
                        left: e1.clone(),
                        right: e2.clone(),
                    });
                }
                Ok(())
            }
            (Self::Share { def: d1 }, Self::Share { def: d2 }) => {
                if d1 != d2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "share.def",
                        left: d1.clone(),
                        right: d2.clone(),
                    });
                }
                Ok(())
            }
            (
                Self::Requirement {
                    edition: e1,
                    topic: t1,
                },
                Self::Requirement {
                    edition: e2,
                    topic: t2,
                },
            ) => {
                if e1 != e2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "requirement.edition",
                        left: e1.clone(),
                        right: e2.clone(),
                    });
                }
                if t1 != t2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "requirement.topic",
                        left: t1.clone(),
                        right: t2.clone(),
                    });
                }
                Ok(())
            }
            (Self::Category { scheme: s1 }, Self::Category { scheme: s2 }) => {
                if s1 != s2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "category.scheme",
                        left: s1.clone(),
                        right: s2.clone(),
                    });
                }
                Ok(())
            }
            (Self::Quantile { p_bps: p1, of: o1 }, Self::Quantile { p_bps: p2, of: o2 }) => {
                if p1 != p2 {
                    return Err(UnitRefusal::BasisMismatch {
                        field: "quantile.p_bps",
                        left: p1.to_string(),
                        right: p2.to_string(),
                    });
                }
                o1.check_combinable(o2)
            }
            _ => Err(UnitRefusal::BasisMismatch {
                field: "quantity_kind",
                left: self.variant_name().to_string(),
                right: other.variant_name().to_string(),
            }),
        }
    }
}

/// Spatial grain of a claim support (§9.1, §8.6 `102`).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SpatialSupport {
    Site(String),
    County(String),
    State(String),
    Province(String),
    National(String),
    Catchment(String),
}

impl fmt::Display for SpatialSupport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Site(s) => write!(f, "site:{s}"),
            Self::County(s) => write!(f, "county:{s}"),
            Self::State(s) => write!(f, "state:{s}"),
            Self::Province(s) => write!(f, "province:{s}"),
            Self::National(s) => write!(f, "national:{s}"),
            Self::Catchment(s) => write!(f, "catchment:{s}"),
        }
    }
}

/// Entity grain of a claim support (§9.1).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EntitySupport {
    Decedent(String),
    Case(String),
    Facility(String),
    Cluster(String),
    Company(String),
    Contract(String),
}

impl fmt::Display for EntitySupport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decedent(s) => write!(f, "decedent:{s}"),
            Self::Case(s) => write!(f, "case:{s}"),
            Self::Facility(s) => write!(f, "facility:{s}"),
            Self::Cluster(s) => write!(f, "cluster:{s}"),
            Self::Company(s) => write!(f, "company:{s}"),
            Self::Contract(s) => write!(f, "contract:{s}"),
        }
    }
}

/// Temporal grain of a claim support (§8.5, §8.6 `102`: weeks never sum to months;
/// contract life never allocates to calendar periods without a registered rule).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TemporalSupport {
    Instant,
    MmwrWeek {
        year: i16,
        week: u8,
    },
    SourceWeek {
        source: String,
        label: String,
    },
    CalendarMonth {
        year: i16,
        month: u8,
    },
    CalendarYear(i16),
    ContractLife {
        contract_id: String,
        allocation_rule: Option<String>,
    },
}

impl fmt::Display for TemporalSupport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Instant => write!(f, "instant"),
            Self::MmwrWeek { year, week } => write!(f, "mmwr:{year}-W{week:02}"),
            Self::SourceWeek { source, label } => write!(f, "source_week:{source}:{label}"),
            Self::CalendarMonth { year, month } => write!(f, "month:{year}-{month:02}"),
            Self::CalendarYear(y) => write!(f, "year:{y}"),
            Self::ContractLife {
                contract_id,
                allocation_rule,
            } => match allocation_rule {
                Some(r) => write!(f, "contract_life:{contract_id}@{r}"),
                None => write!(f, "contract_life:{contract_id}@unallocated"),
            },
        }
    }
}

/// Composite spatial × entity × temporal support descriptor.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SupportDescriptor {
    pub spatial: SpatialSupport,
    pub entity: EntitySupport,
    pub temporal: TemporalSupport,
}

impl SupportDescriptor {
    /// Check whether two supports can combine directly without a registered crosswalk
    /// or allocation rule (`FDCARE-REF-102 SupportMismatch`).
    pub fn check_compatible(&self, other: &Self) -> Result<(), UnitRefusal> {
        if self.spatial != other.spatial {
            return Err(UnitRefusal::SupportMismatch {
                left: self.spatial.to_string(),
                right: other.spatial.to_string(),
                detail: "spatial support mismatch requires registered crosswalk".to_string(),
            });
        }
        if self.entity != other.entity {
            return Err(UnitRefusal::SupportMismatch {
                left: self.entity.to_string(),
                right: other.entity.to_string(),
                detail: "entity support mismatch".to_string(),
            });
        }
        if self.temporal != other.temporal {
            let detail = match (&self.temporal, &other.temporal) {
                (TemporalSupport::MmwrWeek { .. }, TemporalSupport::CalendarMonth { .. })
                | (TemporalSupport::CalendarMonth { .. }, TemporalSupport::MmwrWeek { .. }) => {
                    "MMWR weeks never sum into calendar months"
                }
                (TemporalSupport::MmwrWeek { .. }, TemporalSupport::SourceWeek { .. })
                | (TemporalSupport::SourceWeek { .. }, TemporalSupport::MmwrWeek { .. }) => {
                    "source weeks and MMWR weeks are incompatible temporal supports"
                }
                (
                    TemporalSupport::ContractLife {
                        allocation_rule: None,
                        ..
                    },
                    TemporalSupport::CalendarMonth { .. } | TemporalSupport::CalendarYear(_),
                )
                | (
                    TemporalSupport::CalendarMonth { .. } | TemporalSupport::CalendarYear(_),
                    TemporalSupport::ContractLife {
                        allocation_rule: None,
                        ..
                    },
                ) => {
                    "contract life requires a registered allocation rule to map to calendar periods"
                }
                _ => "temporal support mismatch",
            };
            return Err(UnitRefusal::SupportMismatch {
                left: self.temporal.to_string(),
                right: other.temporal.to_string(),
                detail: detail.to_string(),
            });
        }
        Ok(())
    }
}

impl fmt::Display for SupportDescriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{},{})", self.spatial, self.entity, self.temporal)
    }
}

/// Import dialect row declaring every mandatory provenance dimension for an
/// untyped input column (§8.4: missing any field leaves the column `UNREGISTERED`, `100`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DialectRow {
    pub source: String,
    pub column: String,
    pub unit: Option<UnitRef>,
    pub kind: Option<QuantityKind>,
    pub support: Option<SupportDescriptor>,
    pub zone: Option<String>,
}

/// Registration status of a column imported through a [`DialectRow`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ColumnRegistration {
    Registered(Box<TaggedQty>),
    Unregistered {
        source: String,
        column: String,
        raw_decimal: String,
        missing_field: &'static str,
    },
}

impl DialectRow {
    /// Parse an untyped decimal string from an external column through this dialect row.
    ///
    /// If unit, kind, support, or zone is missing, returns `ColumnRegistration::Unregistered`
    /// (viewable, never combinable — attempting to use it refuses `100`).
    pub fn ingest_decimal(&self, raw_decimal: &str) -> Result<ColumnRegistration, UnitRefusal> {
        let Some(unit) = self.unit.clone() else {
            return Ok(ColumnRegistration::Unregistered {
                source: self.source.clone(),
                column: self.column.clone(),
                raw_decimal: raw_decimal.to_string(),
                missing_field: "unit",
            });
        };
        let Some(kind) = self.kind.clone() else {
            return Ok(ColumnRegistration::Unregistered {
                source: self.source.clone(),
                column: self.column.clone(),
                raw_decimal: raw_decimal.to_string(),
                missing_field: "basis",
            });
        };
        let Some(support) = self.support.clone() else {
            return Ok(ColumnRegistration::Unregistered {
                source: self.source.clone(),
                column: self.column.clone(),
                raw_decimal: raw_decimal.to_string(),
                missing_field: "support",
            });
        };
        if self
            .zone
            .as_deref()
            .map(str::trim)
            .is_none_or(str::is_empty)
        {
            return Ok(ColumnRegistration::Unregistered {
                source: self.source.clone(),
                column: self.column.clone(),
                raw_decimal: raw_decimal.to_string(),
                missing_field: "zone",
            });
        }
        let value = ExactQty::parse_decimal(raw_decimal, unit)?;
        Ok(ColumnRegistration::Registered(Box::new(TaggedQty {
            value,
            kind,
            support,
        })))
    }
}

impl ColumnRegistration {
    /// Extract the combinable [`TaggedQty`], refusing `100 UnregisteredUnit` if unregistered.
    pub fn require_registered(self) -> Result<TaggedQty, UnitRefusal> {
        match self {
            Self::Registered(q) => Ok(*q),
            Self::Unregistered {
                source,
                column,
                missing_field,
                ..
            } => Err(UnitRefusal::UnregisteredUnit {
                source,
                column,
                missing_field,
            }),
        }
    }
}

/// Runtime-checked quantity carrying value, `QuantityKind` (basis/vintage/edition/GPL),
/// and `SupportDescriptor` at every public kernel boundary (§8.4, §8.6).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TaggedQty {
    pub value: ExactQty,
    pub kind: QuantityKind,
    pub support: SupportDescriptor,
}

impl TaggedQty {
    /// Add two tagged quantities, enforcing `G-UNIT` (`101`, `102`, `103`) and `G-MONEY` (`105`, `106`).
    pub fn checked_add(&self, rhs: &Self) -> Result<Self, UnitRefusal> {
        if !self.kind.is_additive() {
            return Err(UnitRefusal::NonAdditiveAggregate {
                kind: self.kind.variant_name().to_string(),
                mix_rule_hint: "use weighted aggregation with matching denominator basis (NL-17)",
            });
        }
        if !rhs.kind.is_additive() {
            return Err(UnitRefusal::NonAdditiveAggregate {
                kind: rhs.kind.variant_name().to_string(),
                mix_rule_hint: "use weighted aggregation with matching denominator basis (NL-17)",
            });
        }
        self.kind.check_combinable(&rhs.kind)?;
        self.support.check_compatible(&rhs.support)?;
        let value = self.value.checked_add(&rhs.value)?;
        Ok(Self {
            value,
            kind: self.kind.clone(),
            support: self.support.clone(),
        })
    }

    /// Attempt an unweighted arithmetic mean — always refuses `103 NonAdditiveAggregate`
    /// for ratios, probabilities, shares, quantiles, categories, temperatures, and drive times.
    pub fn unweighted_mean(items: &[Self]) -> Result<ExactRational, UnitRefusal> {
        let first = items
            .first()
            .ok_or_else(|| UnitRefusal::NonAdditiveAggregate {
                kind: "Empty".to_string(),
                mix_rule_hint: "cannot compute mean of empty slice",
            })?;
        if !first.kind.is_additive() {
            return Err(UnitRefusal::NonAdditiveAggregate {
                kind: first.kind.variant_name().to_string(),
                mix_rule_hint: "weighted mean by matching denominator basis required (NL-17)",
            });
        }
        let mut total = ExactRational::from_int(0);
        for item in items {
            first.kind.check_combinable(&item.kind)?;
            first.support.check_compatible(&item.support)?;
            total = total.checked_add(item.value.to_rational()?)?;
        }
        let n = i128::try_from(items.len()).map_err(|_| UnitRefusal::UndeclaredRounding {
            site: "TaggedQty::unweighted_mean".to_string(),
            reason: "slice length overflow".to_string(),
        })?;
        total.checked_div(ExactRational::from_int(n))
    }
}

/// Exact denominator-weighted mean of ratios (`NL-17`, `INV-UNIT-3`).
///
/// Every `(ratio, weight)` pair must have `ratio.kind == Ratio { num, den }` where
/// `weight.kind` matches `den` on basis, vintage, currency, and money basis, and
/// every ratio shares the same `(num, den)`. Returns `(weighted_mean, total_weight)`
/// in exact rational arithmetic, which is mathematically invariant under any
/// split/merge partition (`INV-UNIT-3`).
pub fn weighted_mean_ratio(
    pairs: &[(TaggedQty, TaggedQty)],
) -> Result<(ExactRational, ExactRational), UnitRefusal> {
    let (first_ratio, first_weight) =
        pairs
            .first()
            .ok_or_else(|| UnitRefusal::NonAdditiveAggregate {
                kind: "EmptyRatioSet".to_string(),
                mix_rule_hint: "at least one (ratio, weight) pair required",
            })?;
    let (expected_num, expected_den) = match &first_ratio.kind {
        QuantityKind::Ratio { num, den } => (num.as_ref(), den.as_ref()),
        other => {
            return Err(UnitRefusal::NonAdditiveAggregate {
                kind: other.variant_name().to_string(),
                mix_rule_hint: "weighted_mean_ratio requires QuantityKind::Ratio values",
            });
        }
    };
    if !expected_den.is_additive() {
        return Err(UnitRefusal::NonAdditiveAggregate {
            kind: expected_den.variant_name().to_string(),
            mix_rule_hint: "ratio denominator weight must be an additive kind (count, deaths, money)",
        });
    }
    expected_den.check_combinable(&first_weight.kind)?;

    let mut weighted_sum = ExactRational::from_int(0);
    let mut weight_sum = ExactRational::from_int(0);

    for (ratio, weight) in pairs {
        match &ratio.kind {
            QuantityKind::Ratio { num, den } => {
                expected_num.check_combinable(num)?;
                expected_den.check_combinable(den)?;
                den.check_combinable(&weight.kind)?;
            }
            other => {
                return Err(UnitRefusal::NonAdditiveAggregate {
                    kind: other.variant_name().to_string(),
                    mix_rule_hint: "all ratio entries must be QuantityKind::Ratio",
                });
            }
        }
        ratio.support.check_compatible(&weight.support)?;

        let r_val = ratio.value.to_rational()?;
        let w_val = weight.value.to_rational()?;
        if w_val < ExactRational::from_int(0) {
            return Err(UnitRefusal::NonAdditiveAggregate {
                kind: weight.kind.variant_name().to_string(),
                mix_rule_hint: "weights in weighted_mean_ratio must be non-negative",
            });
        }
        weighted_sum = weighted_sum.checked_add(r_val.checked_mul(w_val)?)?;
        weight_sum = weight_sum.checked_add(w_val)?;
    }

    if weight_sum == ExactRational::from_int(0) {
        return Err(UnitRefusal::NonAdditiveAggregate {
            kind: expected_den.variant_name().to_string(),
            mix_rule_hint: "total denominator weight must be strictly positive",
        });
    }
    Ok((weighted_sum.checked_div(weight_sum)?, weight_sum))
}

/// Exact weighted mean over extensive `(value, weight)` pairs (for count-, death-,
/// and money-weighted split/merge invariance, `INV-UNIT-3`).
pub fn weighted_mean_exact(
    pairs: &[(ExactRational, ExactRational)],
) -> Result<(ExactRational, ExactRational), UnitRefusal> {
    if pairs.is_empty() {
        return Err(UnitRefusal::NonAdditiveAggregate {
            kind: "EmptyWeightedSet".to_string(),
            mix_rule_hint: "at least one (value, weight) pair required",
        });
    }
    let mut weighted_sum = ExactRational::from_int(0);
    let mut weight_sum = ExactRational::from_int(0);
    for &(v, w) in pairs {
        if w < ExactRational::from_int(0) {
            return Err(UnitRefusal::NonAdditiveAggregate {
                kind: "NegativeWeight".to_string(),
                mix_rule_hint: "weights must be non-negative",
            });
        }
        weighted_sum = weighted_sum.checked_add(v.checked_mul(w)?)?;
        weight_sum = weight_sum.checked_add(w)?;
    }
    if weight_sum == ExactRational::from_int(0) {
        return Err(UnitRefusal::NonAdditiveAggregate {
            kind: "ZeroWeight".to_string(),
            mix_rule_hint: "total weight must be strictly positive",
        });
    }
    Ok((weighted_sum.checked_div(weight_sum)?, weight_sum))
}

// ============================================================================
// Unit Tests (`unit:fdcare-core::units`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::{AsOfInstant, GuaranteeKind, MoneyOf, PriceLevel, TaxBasis};

    #[test]
    fn definitional_constants_exact_and_round_trip_within_one_ulp() {
        let r6 = Rounding::new(RoundingRule::HalfEven, 6, "test.roundtrip").unwrap();

        // 40 F == 40/9 C exact; 48 F == 80/9 C exact (§8.4)
        let f40 = ExactRational::from_int(40);
        assert_eq!(
            constants::fahrenheit_to_celsius_exact(f40).unwrap(),
            ExactRational::new(40, 9).unwrap()
        );
        let f48 = ExactRational::from_int(48);
        assert_eq!(
            constants::fahrenheit_to_celsius_exact(f48).unwrap(),
            ExactRational::new(80, 9).unwrap()
        );

        // ft -> m -> ft round-trip within 1 unit of declared scale 6
        let ft_orig = ExactQty::parse_decimal("12.500000", UnitRef::feet()).unwrap();
        let (meters, _) =
            constants::convert_definitional(&ft_orig, &UnitRef::meters(), &r6).unwrap();
        let (ft_back, _) = constants::convert_definitional(&meters, &UnitRef::feet(), &r6).unwrap();
        assert!((ft_back.mantissa() - ft_orig.mantissa()).abs() <= 1);

        // lb -> kg -> lb round-trip within 1 unit of declared scale 6
        let lb_orig = ExactQty::parse_decimal("185.250000", UnitRef::pounds()).unwrap();
        let (kg, _) =
            constants::convert_definitional(&lb_orig, &UnitRef::kilograms(), &r6).unwrap();
        let (lb_back, _) = constants::convert_definitional(&kg, &UnitRef::pounds(), &r6).unwrap();
        assert!((lb_back.mantissa() - lb_orig.mantissa()).abs() <= 1);

        // degF -> degC -> K -> degF round-trip within 1 unit of declared scale 6
        let f_orig = ExactQty::parse_decimal("40.000000", UnitRef::deg_f()).unwrap();
        let (c_val, _) = constants::convert_definitional(&f_orig, &UnitRef::deg_c(), &r6).unwrap();
        let (k_val, _) = constants::convert_definitional(&c_val, &UnitRef::kelvin(), &r6).unwrap();
        let (f_back, _) = constants::convert_definitional(&k_val, &UnitRef::deg_f(), &r6).unwrap();
        assert!((f_back.mantissa() - f_orig.mantissa()).abs() <= 1);
    }

    #[test]
    fn temperature_4_4_c_straddles_40_f_bound() {
        // "4.4 C" rounded to 1dp is [4.35, 4.45) C == [39.83, 40.01) F, which straddles 40 F (§8.4, GATE-UNIT-01)
        let reading = TemperatureReading::from_displayed_celsius_tenths(44).unwrap();
        let in_f = reading.to_exact_scale(TempScale::Fahrenheit).unwrap();
        assert_eq!(in_f.interval.lo(), ExactRational::new(3983, 100).unwrap());
        assert_eq!(in_f.interval.hi(), ExactRational::new(4001, 100).unwrap());

        let eval = reading
            .evaluate_max_bound(ExactRational::from_int(40), TempScale::Fahrenheit)
            .unwrap();
        assert_eq!(
            eval,
            BoundEval::Indeterminate(BoundIndeterminate::BoundStraddled {
                bound: ExactRational::from_int(40),
                interval_lo: ExactRational::new(3983, 100).unwrap(),
                interval_hi: ExactRational::new(4001, 100).unwrap(),
            })
        );

        // "4.3 C" -> [4.25, 4.35) C = [39.65, 39.83) F -> strictly <= 40 F -> Satisfied
        let cold = TemperatureReading::from_displayed_celsius_tenths(43).unwrap();
        assert_eq!(
            cold.evaluate_max_bound(ExactRational::from_int(40), TempScale::Fahrenheit)
                .unwrap(),
            BoundEval::Satisfied
        );

        // "4.5 C" -> [4.45, 4.55) C = [40.01, 40.19) F -> strictly > 40 F -> Violated
        let warm = TemperatureReading::from_displayed_celsius_tenths(45).unwrap();
        assert_eq!(
            warm.evaluate_max_bound(ExactRational::from_int(40), TempScale::Fahrenheit)
                .unwrap(),
            BoundEval::Violated
        );
    }

    #[test]
    fn intervals_always_round_outward() {
        // 40/9 = 4.44444... ; [40/9, 40/9] rounded outward to 2dp must be [4.44, 4.45]
        let x = ExactRational::new(40, 9).unwrap();
        let iv = ExactInterval::closed(x, x).unwrap();
        let (lo, hi) = iv
            .round_outward(2, UnitRef::deg_c(), "test.outward")
            .unwrap();
        assert_eq!(lo.to_decimal_string(), "4.44");
        assert_eq!(hi.to_decimal_string(), "4.45");

        // Negative interval [-40/9, -40/9] rounded outward to 2dp must be [-4.45, -4.44]
        let nx = ExactRational::new(-40, 9).unwrap();
        let niv = ExactInterval::closed(nx, nx).unwrap();
        let (nlo, nhi) = niv
            .round_outward(2, UnitRef::deg_c(), "test.outward_neg")
            .unwrap();
        assert_eq!(nlo.to_decimal_string(), "-4.45");
        assert_eq!(nhi.to_decimal_string(), "-4.44");
    }

    #[test]
    fn exact_qty_decimal_parsing_and_overflow_refusal() {
        let q = ExactQty::parse_decimal("10000.00", UnitRef::count()).unwrap();
        assert_eq!(q.mantissa(), 1_000_000);
        assert_eq!(q.scale(), 2);
        assert_eq!(q.to_decimal_string(), "10000.00");

        let neg = ExactQty::parse_decimal("-0.05", UnitRef::deg_c()).unwrap();
        assert_eq!(neg.mantissa(), -5);
        assert_eq!(neg.to_decimal_string(), "-0.05");

        // Scientific notation and malformed decimals refused
        assert_eq!(
            ExactQty::parse_decimal("1e5", UnitRef::count())
                .unwrap_err()
                .code(),
            107
        );
        assert_eq!(
            ExactQty::parse_decimal("12.", UnitRef::count())
                .unwrap_err()
                .code(),
            107
        );

        // Checked i128 overflow refuses (never wraps)
        let max_q = ExactQty::new(i128::MAX, 0, UnitRef::count()).unwrap();
        let one_q = ExactQty::new(1, 0, UnitRef::count()).unwrap();
        assert_eq!(max_q.checked_add(&one_q).unwrap_err().code(), 107);

        let min_q = ExactQty::new(i128::MIN, 0, UnitRef::count()).unwrap();
        assert_eq!(min_q.checked_sub(&one_q).unwrap_err().code(), 107);

        // f64 without Rounding refuses 107
        let err = ExactQty::from_f64_without_rounding(4.4, UnitRef::deg_c()).unwrap_err();
        assert_eq!(err.code(), 107);
        assert_eq!(err.exit_code(), 3);
    }

    #[test]
    fn conversion_card_enforces_validity_box_and_ad_hoc_refuses_104() {
        let card = ConversionCard::new(
            "fdcare-cooler-hold-v1",
            UnitRef::hours(),
            UnitRef::minutes(),
            ExactRational::from_int(60),
            ExactRational::from_int(0),
            ExactRational::from_int(0),
            ExactRational::from_int(72),
        )
        .unwrap();
        let r0 = Rounding::new(RoundingRule::HalfEven, 0, "test.card").unwrap();

        let ok_in = ExactQty::parse_decimal("24", UnitRef::hours()).unwrap();
        let (mins, _) = card.apply(&ok_in, &r0).unwrap();
        assert_eq!(mins.to_decimal_string(), "1440");

        let out_hi = ExactQty::parse_decimal("73", UnitRef::hours()).unwrap();
        let err_hi = card.apply(&out_hi, &r0).unwrap_err();
        assert_eq!(err_hi.code(), 104);
        assert_eq!(err_hi.fix(), "fdcare units cards");

        let err_adhoc =
            convert_with_ad_hoc_factor(&ok_in, &UnitRef::minutes(), ExactRational::from_int(60))
                .unwrap_err();
        assert_eq!(err_adhoc.code(), 104);
    }

    #[test]
    fn dialect_row_missing_fields_produces_unregistered_100() {
        let incomplete = DialectRow {
            source: "wonder-tx".to_string(),
            column: "deaths".to_string(),
            unit: Some(UnitRef::count()),
            kind: None,
            support: None,
            zone: None,
        };
        let reg = incomplete.ingest_decimal("42").unwrap();
        let err = reg.require_registered().unwrap_err();
        assert_eq!(err.code(), 100);
        assert_eq!(err.exit_code(), 3);
        assert_eq!(err.fix(), "fdcare units dialect show wonder-tx");
    }

    #[test]
    fn split_merge_metamorphic_property_invariant_inv_unit_3() {
        // Deterministic SplitMix64 generator (zero external crates; 300 random trials across
        // count-, death-, and money-weighted means).
        let mut state: u64 = 0xFDC0_0025_2026_1129;
        let mut next_u64 = || -> u64 {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };

        let support = SupportDescriptor {
            spatial: SpatialSupport::State("US-TX".to_string()),
            entity: EntitySupport::Cluster("FS-1".to_string()),
            temporal: TemporalSupport::CalendarYear(2025),
        };
        let deaths_kind = QuantityKind::Deaths {
            basis: DeathBasis::Residence,
            vintage: DataVintage::new("wonder-2026-02").unwrap(),
            pop: Some(PopVintage::new("census-2025").unwrap()),
        };
        let crem_kind = QuantityKind::Count {
            of: CountOf::Custom("cremations".to_string()),
        };
        let crem_rate_kind = QuantityKind::Ratio {
            num: Box::new(crem_kind),
            den: Box::new(deaths_kind.clone()),
        };
        let money_kind = QuantityKind::Money {
            basis: MoneyBasis {
                of: MoneyOf::ContractPrice {
                    guarantee: GuaranteeKind::Guaranteed,
                },
                level: PriceLevel::Nominal,
                tax: TaxBasis::PreTax,
                as_of: AsOfInstant::from_micros(1_767_225_600_000_000),
            },
            unit: FaUnitRef::usd(),
        };
        let rev_per_case_kind = QuantityKind::Ratio {
            num: Box::new(money_kind),
            den: Box::new(QuantityKind::Count { of: CountOf::Cases }),
        };

        for _trial in 0..300 {
            let n = 2 + (next_u64() % 10) as usize;
            let split_at = 1 + (next_u64() as usize % (n - 1));

            // 1. Death-weighted cremation rate split/merge
            let mut death_pairs = Vec::with_capacity(n);
            for _ in 0..n {
                let deaths = 10 + (next_u64() % 5_000) as i128;
                let rate_bps = (next_u64() % 10_001) as i128; // 0.0000 .. 1.0000
                let r_qty = TaggedQty {
                    value: ExactQty::new(rate_bps, 4, UnitRef::ratio()).unwrap(),
                    kind: crem_rate_kind.clone(),
                    support: support.clone(),
                };
                let w_qty = TaggedQty {
                    value: ExactQty::new(deaths, 0, UnitRef::count()).unwrap(),
                    kind: deaths_kind.clone(),
                    support: support.clone(),
                };
                death_pairs.push((r_qty, w_qty));
            }
            let (whole_mean, whole_w) = weighted_mean_ratio(&death_pairs).unwrap();
            let (left_mean, left_w) = weighted_mean_ratio(&death_pairs[..split_at]).unwrap();
            let (right_mean, right_w) = weighted_mean_ratio(&death_pairs[split_at..]).unwrap();
            let (merged_mean, merged_w) =
                weighted_mean_exact(&[(left_mean, left_w), (right_mean, right_w)]).unwrap();
            assert_eq!(whole_mean, merged_mean);
            assert_eq!(whole_w, merged_w);

            // 2. Count-weighted average revenue per case split/merge
            let mut count_pairs = Vec::with_capacity(n);
            for _ in 0..n {
                let cases = 1 + (next_u64() % 2_000) as i128;
                let avg_cents = 100_000 + (next_u64() % 1_500_000) as i128;
                let r_qty = TaggedQty {
                    value: ExactQty::new(avg_cents, 2, UnitRef::new("USD", 0).unwrap()).unwrap(),
                    kind: rev_per_case_kind.clone(),
                    support: support.clone(),
                };
                let w_qty = TaggedQty {
                    value: ExactQty::new(cases, 0, UnitRef::count()).unwrap(),
                    kind: QuantityKind::Count { of: CountOf::Cases },
                    support: support.clone(),
                };
                count_pairs.push((r_qty, w_qty));
            }
            let (c_whole, cw_whole) = weighted_mean_ratio(&count_pairs).unwrap();
            let (c_l, cw_l) = weighted_mean_ratio(&count_pairs[..split_at]).unwrap();
            let (c_r, cw_r) = weighted_mean_ratio(&count_pairs[split_at..]).unwrap();
            let (c_merged, cw_merged) = weighted_mean_exact(&[(c_l, cw_l), (c_r, cw_r)]).unwrap();
            assert_eq!(c_whole, c_merged);
            assert_eq!(cw_whole, cw_merged);

            // 3. Money-weighted return/margin split/merge
            let mut money_pairs = Vec::with_capacity(n);
            for _ in 0..n {
                let dollars = 100 + (next_u64() % 100_000) as i128;
                let margin_bps = ((next_u64() % 6_000) as i128) - 1_000;
                money_pairs.push((
                    ExactRational::new(margin_bps, 10_000).unwrap(),
                    ExactRational::from_int(dollars),
                ));
            }
            let (m_whole, mw_whole) = weighted_mean_exact(&money_pairs).unwrap();
            let (m_l, mw_l) = weighted_mean_exact(&money_pairs[..split_at]).unwrap();
            let (m_r, mw_r) = weighted_mean_exact(&money_pairs[split_at..]).unwrap();
            let (m_merged, mw_merged) = weighted_mean_exact(&[(m_l, mw_l), (m_r, mw_r)]).unwrap();
            assert_eq!(m_whole, m_merged);
            assert_eq!(mw_whole, mw_merged);
        }
    }

    #[test]
    fn unit_refusal_migrates_all_eight_codes_onto_core_refusal_catalog() {
        let catalog = crate::refusal::RefusalCatalog::embedded_m0();
        let samples = [
            UnitRefusal::UnregisteredUnit {
                source: "src-a".to_owned(),
                column: "mass".to_owned(),
                missing_field: "unit",
            },
            UnitRefusal::BasisMismatch {
                field: "basis",
                left: "gross".to_owned(),
                right: "net".to_owned(),
            },
            UnitRefusal::SupportMismatch {
                left: "MmwrWeek".to_owned(),
                right: "Month".to_owned(),
                detail: "never".to_owned(),
            },
            UnitRefusal::NonAdditiveAggregate {
                kind: "Ratio".to_owned(),
                mix_rule_hint: "weighted_mean_ratio",
            },
            UnitRefusal::UnregisteredConversion {
                from_unit: "kg".to_owned(),
                to_unit: "gal".to_owned(),
                reason: "no card".to_owned(),
            },
            UnitRefusal::CurrencyWithoutFx {
                left_currency: "USD".to_owned(),
                right_currency: "CAD".to_owned(),
            },
            UnitRefusal::MoneyBasisMismatch {
                field: "tax",
                left_basis: "excl".to_owned(),
                right_basis: "incl".to_owned(),
            },
            UnitRefusal::UndeclaredRounding {
                site: "preneed".to_owned(),
                reason: "missing Rounding".to_owned(),
            },
        ];

        for sample in samples {
            let core_refusal: crate::refusal::Refusal = sample.clone().into();
            assert_eq!(core_refusal.code().as_u16(), sample.code());
            assert_eq!(core_refusal.name(), sample.name());
            assert_eq!(core_refusal.exit().as_u8(), sample.exit_code());
            assert_eq!(core_refusal.family(), "UNITS");
            assert_eq!(core_refusal.recovery().class().kind_name(), "ReviseRequest");
            assert_eq!(sample.to_refusal(catalog), core_refusal);
        }
    }
}
