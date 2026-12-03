//! Canonical scalar wire contract (`FMT-SCALAR-1`, `ADR-LEDGER-09`, `INV-LEDGER-9`, `G-SCALAR`)
//! and cross-ISA `GATE-SCALAR-01` golden/fuzz verifier (plan §12.3–§12.6; `BD-220`, `OPEN-DET-2`).
//!
//! # Layer law (S1)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero direct
//! OS I/O, zero `libc::strtod`/`snprintf` dependence, zero `HashMap` iteration feeding any
//! digest (`BTreeMap`/`BTreeSet` only).
//!
//! # Invariants enforced here (`ADR-LEDGER-09`, `INV-LEDGER-9`, `G-SCALAR`)
//!
//! - **Finite numerics only:** Every persisted or hashed `f64` is finite; `NaN` (any payload,
//!   quiet or signaling, positive or negative) and `±infinity` always refuse `248 NonCanonicalScalar`
//!   (exit `3`). Open interval sides use typed [`CanonicalBound::Unbounded`], never IEEE infinity.
//! - **Signed zero (`-0.0`):** Canonicalized to `+0.0` (`0x0000_0000_0000_0000`) under
//!   [`SignedZeroPolicy::CanonicalizeToPlusZero`], and refused (`248`) under
//!   [`SignedZeroPolicy::RejectNegativeZero`] where sign carries semantic meaning.
//! - **Subnormals preserved:** Zero flush-to-zero (FTZ) and zero denormals-are-zero (DAZ);
//!   all 52 subnormal significand bits round-trip bit-identically across binary and hex-float text.
//! - **Exact binary & text codecs:** Binary bodies encode IEEE 754 binary64 little-endian
//!   (`FMT-SCALAR-1`, magic `b"FDSC"`, v1); text bodies emit round-trip hexadecimal floats
//!   (`0x1.<hex>p±<exp>` / `0x0.<hex>p-1022` / `0x0p+0`) and `i128` values as exact decimal strings.
//! - **Bounded allocation before reading lengths:** Every decoder verifies input size and declared
//!   vector/string lengths against `max_alloc_bytes` and `MAX_SCALAR_VEC_LEN` BEFORE allocating.
//! - **NaN-safe bound evaluation:** Malformed/NaN bounds refuse `248` BEFORE any comparison so a
//!   false NaN branch can NEVER reach `Met`.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::lift::hash::Blake3;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::refusal::{
    Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
};

use crate::ledger::{CellId, LedgerTraceEvent, TraceSink};

/// Canonical magic bytes for `FMT-SCALAR-1` binary payloads (`ADR-LEDGER-09`).
pub const FMT_SCALAR_MAGIC: [u8; 4] = *b"FDSC";
/// Canonical version for `FMT-SCALAR-1` (`N = 1`).
pub const FMT_SCALAR_VERSION: u16 = 1;
/// Previous canonical version `N - 1` accepted by the `FMT-SCALAR-1` reader (ADR-LEDGER-03).
pub const FMT_SCALAR_VERSION_PREV: u16 = 0;

/// Hard default allocation ceiling for bounded scalar decoders (`ADR-LEDGER-09`).
pub const MAX_SCALAR_ALLOC_BYTES: usize = 65_536;
/// Hard ceiling on decoded vector elements (quantiles or categorical probabilities).
pub const MAX_SCALAR_VEC_LEN: usize = 4_096;
/// Hard ceiling on decimal `i128` text token length.
pub const MAX_I128_DEC_STR_LEN: usize = 64;
/// Hard ceiling on hexadecimal/decimal float text token length.
pub const MAX_FLOAT_TEXT_LEN: usize = 128;
/// Probability-sum tolerance matching `fdcare-claim::measurand::PROBABILITY_SUM_TOLERANCE`.
pub const PROBABILITY_SUM_TOLERANCE: f64 = 1e-9;

const SCALAR_DIGEST_DOMAIN: &[u8] = b"FDCARE-FMT-SCALAR-1-DIGEST-V1\0";
const SCALAR_SUITE_DOMAIN: &[u8] = b"FDCARE-GATE-SCALAR-01-SUITE-V1\0";

// ============================================================================
// Refusal 248 (`NonCanonicalScalar`, family `LEDGER`, exit `3`, guard `G-SCALAR`)
// ============================================================================

/// Specific `FMT-SCALAR-1` rule violated on a `FDCARE-REF-248` refusal (plan §12.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ScalarRule {
    NaN,
    Infinity,
    SignedZero,
    Order,
    ImproperDistribution,
    Support,
    I128Format,
    WireFormat,
    AllocationLimit,
}

impl ScalarRule {
    /// Human-readable rule token matching plan §12.5 / `registries/refusals.toml`.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NaN => "NaN",
            Self::Infinity => "infinity",
            Self::SignedZero => "signed zero",
            Self::Order => "order",
            Self::ImproperDistribution => "distribution",
            Self::Support => "support",
            Self::I128Format => "i128 decimal string",
            Self::WireFormat => "FMT-SCALAR-1 wire format",
            Self::AllocationLimit => "allocation bound",
        }
    }

    /// Stable snake-case code for TOML golden snapshots.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::NaN => "nan",
            Self::Infinity => "infinity",
            Self::SignedZero => "signed_zero",
            Self::Order => "order",
            Self::ImproperDistribution => "improper_distribution",
            Self::Support => "support",
            Self::I128Format => "i128_format",
            Self::WireFormat => "wire_format",
            Self::AllocationLimit => "allocation_limit",
        }
    }

    /// Parse from TOML golden snapshot slug.
    pub fn from_slug(slug: &str) -> Result<Self, String> {
        match slug {
            "nan" => Ok(Self::NaN),
            "infinity" => Ok(Self::Infinity),
            "signed_zero" => Ok(Self::SignedZero),
            "order" => Ok(Self::Order),
            "improper_distribution" => Ok(Self::ImproperDistribution),
            "support" => Ok(Self::Support),
            "i128_format" => Ok(Self::I128Format),
            "wire_format" => Ok(Self::WireFormat),
            "allocation_limit" => Ok(Self::AllocationLimit),
            other => Err(format!("unknown ScalarRule slug '{other}'")),
        }
    }
}

/// Typed `FDCARE-REF-248` (`NonCanonicalScalar`, exit `3`) refusal emitted by `G-SCALAR`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScalarRefusal {
    pub field: String,
    pub rule: ScalarRule,
    pub detail: String,
}

impl ScalarRefusal {
    /// Construct a typed `248 NonCanonicalScalar` refusal naming the field and rule.
    #[must_use]
    pub fn new(field: impl Into<String>, rule: ScalarRule, detail: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            rule,
            detail: detail.into(),
        }
    }

    /// Catalogue numeric refusal code (`248`, `NonCanonicalScalar`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        248
    }

    /// Canonical refusal name matching `registries/refusals.toml`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        "NonCanonicalScalar"
    }

    /// CLI exit code matching `registries/refusal_families.toml` (`LEDGER` -> `3`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }

    /// Guard name (`G-SCALAR`).
    #[must_use]
    pub const fn guard(&self) -> &'static str {
        "G-SCALAR"
    }

    /// Actionable fix hint naming the field and `FMT-SCALAR-1` rule (§12.5).
    #[must_use]
    pub fn fix(&self) -> String {
        format!(
            "field `{}` violates FMT-SCALAR-1 rule ({}): supply a canonical finite scalar, ordered quantiles, exact i128 decimal string, or typed Bound::Unbounded",
            self.field,
            self.rule.label()
        )
    }

    /// Convert into an authoritative S0 [`Refusal`] minted from [`RefusalCatalog`].
    pub fn to_refusal(&self, catalog: &RefusalCatalog) -> Result<Refusal, String> {
        let code = RefusalCode::new(self.code())
            .ok_or_else(|| format!("invalid refusal code {}", self.code()))?;
        let locator = Locator::field("scalar", "FMT-SCALAR-1", self.field.clone());
        let basis = RefusalBasis::EpistemicRule {
            rule: format!("FMT-SCALAR-1 ({})", self.rule.label()),
        };
        catalog
            .raise(code, RaiseContext::new(self.to_string(), locator, basis))
            .map_err(|e| e.to_string())
    }
}

impl fmt::Display for ScalarRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-248 NonCanonicalScalar (field={}, rule={}): {}",
            self.field,
            self.rule.label(),
            self.detail
        )
    }
}

impl Error for ScalarRefusal {}

// ============================================================================
// SignedZeroPolicy, SupportBounds, CanonicalF64
// ============================================================================

/// Handling of signed negative zero (`-0.0`) per `ADR-LEDGER-09`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SignedZeroPolicy {
    /// Canonicalize `-0.0` (`0x8000_0000_0000_0000`) to `+0.0` (`0x0000_0000_0000_0000`) where
    /// the quantity's semantics make them equal.
    CanonicalizeToPlusZero,
    /// Reject `-0.0` with `248 NonCanonicalScalar` where the sign carries meaning.
    RejectNegativeZero,
}

/// Registered numeric support interval for a quantity (`ADR-LEDGER-09`, `ScalarRule::Support`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SupportBounds {
    pub lo: Option<f64>,
    pub hi: Option<f64>,
    pub quantity: &'static str,
}

impl SupportBounds {
    /// Unconstrained finite support `(-∞, +∞)`.
    #[must_use]
    pub const fn unconstrained() -> Self {
        Self {
            lo: None,
            hi: None,
            quantity: "unconstrained",
        }
    }

    /// Probability support `[0.0, 1.0]`.
    #[must_use]
    pub const fn probability() -> Self {
        Self {
            lo: Some(0.0),
            hi: Some(1.0),
            quantity: "probability",
        }
    }

    /// Non-negative quantity support `[0.0, +∞)`.
    #[must_use]
    pub const fn non_negative(quantity: &'static str) -> Self {
        Self {
            lo: Some(0.0),
            hi: None,
            quantity,
        }
    }

    /// Physical Celsius temperature support `[-5463/20, +∞)` derived from exact `ADR-UNIT-02`
    /// [`fdcare_core::units::constants::kelvin_offset_c`] (zero hardcoded float literals).
    #[must_use]
    pub const fn celsius_physical() -> Self {
        let k = fdcare_core::units::constants::kelvin_offset_c();
        Self {
            lo: Some(-(k.num() as f64) / (k.den() as f64)),
            hi: None,
            quantity: "temperature_c",
        }
    }

    /// Validate that `v` lies inside this support (refusing `248` on NaN, infinity, malformed
    /// support bounds, or out-of-support value).
    pub fn check(&self, v: CanonicalF64, field: &str) -> Result<(), ScalarRefusal> {
        let val = v.as_f64();
        let lo_c = match self.lo {
            Some(a) => Some(CanonicalF64::from_f64(
                a,
                SignedZeroPolicy::CanonicalizeToPlusZero,
                field,
            )?),
            None => None,
        };
        let hi_c = match self.hi {
            Some(b) => Some(CanonicalF64::from_f64(
                b,
                SignedZeroPolicy::CanonicalizeToPlusZero,
                field,
            )?),
            None => None,
        };
        if let (Some(a), Some(b)) = (lo_c, hi_c)
            && a.as_f64() > b.as_f64()
        {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::Order,
                format!(
                    "support bounds for `{}` reversed: lo={} > hi={}",
                    self.quantity,
                    a.to_canonical_hex(),
                    b.to_canonical_hex()
                ),
            ));
        }
        if let Some(a) = lo_c
            && val < a.as_f64()
        {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::Support,
                format!(
                    "value {} below registered `{}` support lower bound {}",
                    v.to_canonical_hex(),
                    self.quantity,
                    a.to_canonical_hex()
                ),
            ));
        }
        if let Some(b) = hi_c
            && val > b.as_f64()
        {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::Support,
                format!(
                    "value {} above registered `{}` support upper bound {}",
                    v.to_canonical_hex(),
                    self.quantity,
                    b.to_canonical_hex()
                ),
            ));
        }
        Ok(())
    }
}

/// Canonical validated IEEE 754 `binary64` scalar (`FMT-SCALAR-1`, `INV-LEDGER-9`).
///
/// Guarantees:
/// - Never `NaN` (no quiet, signaling, negative, or payload NaN).
/// - Never `+∞` or `-∞`.
/// - Never `-0.0` (`0x8000_0000_0000_0000`): either canonicalized to `+0.0` or refused `248`.
/// - Preserves every IEEE 754 subnormal bit pattern verbatim (no FTZ / DAZ).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CanonicalF64(u64);

impl CanonicalF64 {
    /// Positive zero (`0x0000_0000_0000_0000`).
    pub const ZERO: Self = Self(0);

    /// Validate raw IEEE 754 `binary64` bits under `FMT-SCALAR-1`.
    pub fn from_bits(
        bits: u64,
        policy: SignedZeroPolicy,
        field: &str,
    ) -> Result<Self, ScalarRefusal> {
        let exp = (bits >> 52) & 0x7FF;
        let frac = bits & 0x000F_FFFF_FFFF_FFFF;
        if exp == 0x7FF {
            if frac != 0 {
                return Err(ScalarRefusal::new(
                    field,
                    ScalarRule::NaN,
                    format!("NaN payload 0x{bits:016x} forbidden by FMT-SCALAR-1"),
                ));
            }
            let sign = if (bits >> 63) != 0 { "-" } else { "+" };
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::Infinity,
                format!(
                    "{sign}infinity (0x{bits:016x}) forbidden by FMT-SCALAR-1; use Bound::Unbounded"
                ),
            ));
        }
        if bits == 0x8000_0000_0000_0000 {
            return match policy {
                SignedZeroPolicy::CanonicalizeToPlusZero => Ok(Self(0)),
                SignedZeroPolicy::RejectNegativeZero => Err(ScalarRefusal::new(
                    field,
                    ScalarRule::SignedZero,
                    "signed negative zero (-0.0) rejected where sign carries meaning (FMT-SCALAR-1)",
                )),
            };
        }
        Ok(Self(bits))
    }

    /// Validate an `f64` value under `FMT-SCALAR-1`.
    pub fn from_f64(
        value: f64,
        policy: SignedZeroPolicy,
        field: &str,
    ) -> Result<Self, ScalarRefusal> {
        Self::from_bits(value.to_bits(), policy, field)
    }

    /// Return the exact canonical IEEE 754 `binary64` bit pattern.
    #[must_use]
    pub const fn to_bits(self) -> u64 {
        self.0
    }

    /// Return the underlying finite `f64`.
    #[must_use]
    pub fn as_f64(self) -> f64 {
        f64::from_bits(self.0)
    }

    /// Return `true` iff this value is a non-zero IEEE 754 subnormal (`exp == 0 && frac != 0`).
    #[must_use]
    pub const fn is_subnormal(self) -> bool {
        let exp = (self.0 >> 52) & 0x7FF;
        let frac = self.0 & 0x000F_FFFF_FFFF_FFFF;
        exp == 0 && frac != 0
    }

    /// Little-endian 8-byte binary representation (`ADR-LEDGER-09`).
    #[must_use]
    pub const fn to_le_bytes(self) -> [u8; 8] {
        self.0.to_le_bytes()
    }

    /// Exact lossless round-trip canonical hexadecimal float text (`ADR-LEDGER-09`).
    #[must_use]
    pub fn to_canonical_hex(self) -> String {
        format_canonical_hex_f64(self.0)
    }
}

impl Ord for CanonicalF64 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Finite, non-NaN, no -0.0 => total_cmp is exact mathematical total order!
        self.as_f64().total_cmp(&other.as_f64())
    }
}

impl PartialOrd for CanonicalF64 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

// ============================================================================
// Pure-Rust Exact IEEE 754 Hexadecimal Float Formatter & Parser (ISA-Independent)
// ============================================================================

/// Format canonical finite IEEE 754 `binary64` bits into exact round-trip hexadecimal float text
/// (`ADR-LEDGER-09`):
///
/// - `+0.0` -> `"0x0p+0"`
/// - Subnormals (`exp == 0, frac != 0`) -> `"[-]0x0.<hex>p-1022"` (preserved, no FTZ/DAZ!)
/// - Normals (`1 <= exp <= 2046`) -> `"[-]0x1[.<hex>]p±<exp>"`
#[must_use]
pub fn format_canonical_hex_f64(bits: u64) -> String {
    let neg = (bits >> 63) != 0;
    let exp = ((bits >> 52) & 0x7FF) as i32;
    let frac = bits & 0x000F_FFFF_FFFF_FFFF;

    if exp == 0 && frac == 0 {
        return "0x0p+0".to_string();
    }

    let sign = if neg { "-" } else { "" };
    if exp == 0 {
        let mut hex = format!("{frac:013x}");
        while hex.ends_with('0') && hex.len() > 1 {
            hex.pop();
        }
        return format!("{sign}0x0.{hex}p-1022");
    }

    let unbiased = exp - 1023;
    if frac == 0 {
        format!("{sign}0x1p{unbiased:+}")
    } else {
        let mut hex = format!("{frac:013x}");
        while hex.ends_with('0') {
            hex.pop();
        }
        format!("{sign}0x1.{hex}p{unbiased:+}")
    }
}

/// Parse either a hexadecimal float (`0x...p...`) OR an equivalent decimal float (`1.0`, `1e0`,
/// `5e-324`) into a canonical [`CanonicalF64`], refusing NaN, ±infinity, overflow, malformed
/// syntax, and policy-disallowed `-0.0` with `248 NonCanonicalScalar`.
pub fn parse_text_f64(
    raw: &str,
    policy: SignedZeroPolicy,
    field: &str,
) -> Result<CanonicalF64, ScalarRefusal> {
    if raw.len() > MAX_FLOAT_TEXT_LEN {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::AllocationLimit,
            format!(
                "float text length {} exceeds cap {MAX_FLOAT_TEXT_LEN}",
                raw.len()
            ),
        ));
    }
    let s = raw.trim();
    if s.is_empty() {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            "empty float text token",
        ));
    }
    if s.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            "control character in float text token",
        ));
    }

    // Explicitly classify NaN and Infinity tokens first so refusal rules are exact (`NaN` vs `Infinity`).
    let lower = s.to_ascii_lowercase();
    let unsigned_lower = lower
        .strip_prefix('+')
        .or_else(|| lower.strip_prefix('-'))
        .unwrap_or(&lower);
    if unsigned_lower == "nan"
        || unsigned_lower == "qnan"
        || unsigned_lower == "snan"
        || unsigned_lower.starts_with("nan(")
    {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::NaN,
            format!("text NaN token `{s}` forbidden by FMT-SCALAR-1"),
        ));
    }
    if unsigned_lower == "inf" || unsigned_lower == "infinity" {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::Infinity,
            format!("text infinity token `{s}` forbidden by FMT-SCALAR-1; use Bound::Unbounded"),
        ));
    }

    // Check hexadecimal float prefix (`[+-]?0[xX]`).
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    if let Some(hex_body) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        let bits = parse_hex_float_bits(negative, hex_body, field)?;
        return CanonicalF64::from_bits(bits, policy, field);
    }

    // Equivalent decimal float representation (Rust's pure-Rust exact Eisel-Lemire/Clinger parser).
    if rest.is_empty() || rest.starts_with('+') || rest.starts_with('-') {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            format!("malformed decimal float `{s}`"),
        ));
    }
    let val: f64 = s.parse::<f64>().map_err(|_| {
        ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            format!("malformed float token `{s}`"),
        )
    })?;
    CanonicalF64::from_f64(val, policy, field)
}

/// Pure-Rust exact IEEE 754 binary64 round-to-nearest-ties-to-even hexadecimal float parser.
///
/// Zero `libc::strtod`, preserves every subnormal bit-for-bit, canonicalizes arbitrary equivalent
/// hex-float forms (`0x1.0p0`, `0x8p-3`, `0x1p-1074`, `0x0.0000000000001p-1022`), and rejects
/// overflow above `f64::MAX` as `248 Infinity`.
fn parse_hex_float_bits(negative: bool, hex_body: &str, field: &str) -> Result<u64, ScalarRefusal> {
    let p_idx = hex_body.find(['p', 'P']).ok_or_else(|| {
        ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            "hex float missing `p` exponent",
        )
    })?;
    let mant_str = &hex_body[..p_idx];
    let exp_str = &hex_body[p_idx + 1..];
    if exp_str.is_empty() {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            "hex float missing exponent digits",
        ));
    }
    let (int_part, frac_part) = match mant_str.split_once('.') {
        Some((i, f)) => {
            if f.contains('.') {
                return Err(ScalarRefusal::new(
                    field,
                    ScalarRule::WireFormat,
                    "hex float contains multiple radix points",
                ));
            }
            (i, f)
        }
        None => (mant_str, ""),
    };
    if int_part.is_empty() && frac_part.is_empty() {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            "hex float contains no significand digits",
        ));
    }

    // Validate exponent syntax before classifying zero vs overflow.
    let (exp_neg, exp_digits) = if let Some(r) = exp_str.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = exp_str.strip_prefix('+') {
        (false, r)
    } else {
        (false, exp_str)
    };
    if exp_digits.is_empty() || !exp_digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::WireFormat,
            format!("invalid hex-float binary exponent `{exp_str}`"),
        ));
    }

    // Collect exact significant bits into a 128-bit accumulator (top 64 bits + sticky bit).
    // Value represented = mantissa_bits * 2^(scale_exp).
    let mut mantissa: u128 = 0;
    let mut mantissa_bits: u32 = 0;
    let mut sticky: bool = false;
    let mut extra_low_bits: i64 = 0;

    let mut feed_nibble = |nibble: u8, is_frac: bool| {
        for shift in (0..4).rev() {
            let bit = u128::from((nibble >> shift) & 1);
            if mantissa_bits == 0 {
                if bit != 0 {
                    mantissa = 1;
                    mantissa_bits = 1;
                    if is_frac {
                        extra_low_bits -= 1;
                    }
                } else if is_frac {
                    extra_low_bits -= 1;
                }
            } else if mantissa_bits < 64 {
                mantissa = (mantissa << 1) | bit;
                mantissa_bits += 1;
                if is_frac {
                    extra_low_bits -= 1;
                }
            } else {
                if bit != 0 {
                    sticky = true;
                }
                if !is_frac {
                    extra_low_bits += 1;
                }
            }
        }
    };

    for b in int_part.bytes() {
        let nib = hex_nibble(b).ok_or_else(|| {
            ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                format!("invalid hex digit in `{int_part}`"),
            )
        })?;
        feed_nibble(nib, false);
    }
    for b in frac_part.bytes() {
        let nib = hex_nibble(b).ok_or_else(|| {
            ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                format!("invalid hex digit in `{frac_part}`"),
            )
        })?;
        feed_nibble(nib, true);
    }

    let sign_bit = if negative { 1u64 << 63 } else { 0u64 };
    if mantissa == 0 {
        return Ok(sign_bit);
    }

    // Clamp extreme valid-digit exponents after confirming mantissa != 0 so `0x0p+9999999` is zero
    // while `0x1p+9999999` refuses `Infinity` and `0x1p-9999999` underflows cleanly to signed zero.
    let bin_exp: i64 = match exp_str.parse::<i64>() {
        Ok(v) if (-10_000..=10_000).contains(&v) => v,
        Ok(v) if v > 0 => {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::Infinity,
                format!("hex-float exponent `{exp_str}` overflows binary64"),
            ));
        }
        Ok(_) => return Ok(sign_bit),
        Err(_) if !exp_neg => {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::Infinity,
                format!("hex-float exponent `{exp_str}` overflows binary64"),
            ));
        }
        Err(_) => return Ok(sign_bit),
    };

    // Normalize `mantissa` so its MSB sits at bit 63 (`mantissa_bits == 64` effective width)
    // while tracking the exact exponent of the MSB (`msb_exp`).
    let shift_left = 64 - mantissa_bits;
    mantissa <<= shift_left;
    // Before left-shifting, value was `(mantissa_before) * 2^(bin_exp + extra_low_bits)` where
    // `mantissa_before` had its MSB at bit `mantissa_bits - 1`.
    let msb_exp: i64 = bin_exp + extra_low_bits + i64::from(mantissa_bits - 1);

    // Overflow check before rounding.
    if msb_exp > 1023 {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::Infinity,
            "hex-float magnitude exceeds f64::MAX (overflows to infinity)",
        ));
    }

    if msb_exp >= -1022 {
        // Normal binary64: 53 significant bits (bit 63 down to bit 11).
        let mut mant53 = (mantissa >> 11) as u64;
        let half = 1u128 << 10;
        let rem = mantissa & ((1u128 << 11) - 1);
        let round_up = rem > half || (rem == half && (sticky || (mant53 & 1) != 0));
        let mut exp_biased = (msb_exp + 1023) as u64;
        if round_up {
            mant53 += 1;
            if mant53 == (1u64 << 53) {
                mant53 >>= 1;
                exp_biased += 1;
                if exp_biased >= 0x7FF {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::Infinity,
                        "hex-float rounded up to infinity",
                    ));
                }
            }
        }
        let frac52 = mant53 & 0x000F_FFFF_FFFF_FFFF;
        Ok(sign_bit | (exp_biased << 52) | frac52)
    } else {
        // Subnormal binary64 (`msb_exp <= -1023`): LSB has weight 2^(-1074).
        // Shift right by `rshift = (-1022 - msb_exp) + 11` from the 64-bit normalized `mantissa`.
        let rshift = (-1022 - msb_exp) + 11;
        if rshift > 65 {
            return Ok(sign_bit);
        }
        let rshift_u = rshift as u32;
        let (mut mant, half_bit, lower_sticky) = if rshift_u == 65 {
            // MSB was at bit 63; shifting by 65 means value < 0.5 * 2^(-1074).
            (0u64, false, true)
        } else if rshift_u == 64 {
            let hb = (mantissa >> 63) != 0;
            let ls = (mantissa & ((1u128 << 63) - 1)) != 0 || sticky;
            (0u64, hb, ls)
        } else {
            let m = (mantissa >> rshift_u) as u64;
            let hb = ((mantissa >> (rshift_u - 1)) & 1) != 0;
            let mask = (1u128 << (rshift_u - 1)) - 1;
            let ls = (mantissa & mask) != 0 || sticky;
            (m, hb, ls)
        };
        let round_up = half_bit && (lower_sticky || (mant & 1) != 0);
        if round_up {
            mant += 1;
            if mant == (1u64 << 52) {
                // Rounded up to smallest normal `2^-1022` (`exp_biased = 1, frac = 0`).
                return Ok(sign_bit | (1u64 << 52));
            }
        }
        Ok(sign_bit | (mant & 0x000F_FFFF_FFFF_FFFF))
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// ============================================================================
// Exact i128 Decimal String Parser & Formatter (`ADR-LEDGER-09`)
// ============================================================================

/// Parse an exact signed decimal string into `i128` (`FMT-SCALAR-1`).
///
/// Rejects floats, exponents, hex prefixes, underscores, whitespace inside digits, empty strings,
/// oversized strings, and values outside `[i128::MIN, i128::MAX]` with `248 NonCanonicalScalar`.
/// Equivalent signed/leading-zero decimal forms (`"+0"`, `"-0"`, `"00042"`, `"+42"`) canonicalize
/// cleanly to the exact `i128` value so they share ONE single digest.
pub fn parse_i128_decimal_str(raw: &str, field: &str) -> Result<i128, ScalarRefusal> {
    if raw.len() > MAX_I128_DEC_STR_LEN {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::AllocationLimit,
            format!(
                "i128 decimal string length {} exceeds cap {MAX_I128_DEC_STR_LEN}",
                raw.len()
            ),
        ));
    }
    let s = raw.trim();
    if s.is_empty() {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::I128Format,
            "empty i128 decimal string",
        ));
    }
    let (neg, digits) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::I128Format,
            format!(
                "i128 quantity `{s}` must be an exact base-10 decimal integer string (no float, hex, or exponent)"
            ),
        ));
    }
    let mut acc: i128 = 0;
    for b in digits.bytes() {
        let d = i128::from(b - b'0');
        acc = acc
            .checked_mul(10)
            .and_then(|v| {
                if neg {
                    v.checked_sub(d)
                } else {
                    v.checked_add(d)
                }
            })
            .ok_or_else(|| {
                ScalarRefusal::new(
                    field,
                    ScalarRule::I128Format,
                    format!("i128 decimal string `{s}` overflows signed 128-bit range"),
                )
            })?;
    }
    Ok(acc)
}

/// Format an `i128` into its canonical exact decimal string (`ADR-LEDGER-09`).
#[must_use]
pub fn format_i128_decimal_str(v: i128) -> String {
    v.to_string()
}

// ============================================================================
// CanonicalBound & ScalarValue (`FMT-SCALAR-1` Binary + Text Cross-Decoders)
// ============================================================================

/// Typed interval bound (`FMT-SCALAR-1`): open sides use `Unbounded`, never IEEE `±infinity`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CanonicalBound {
    Finite(CanonicalF64),
    Unbounded,
}

impl CanonicalBound {
    pub fn to_canonical_text(self) -> String {
        match self {
            Self::Unbounded => "unbounded".to_string(),
            Self::Finite(v) => v.to_canonical_hex(),
        }
    }

    pub fn parse_text(
        raw: &str,
        policy: SignedZeroPolicy,
        field: &str,
    ) -> Result<Self, ScalarRefusal> {
        let s = raw.trim();
        if s.eq_ignore_ascii_case("unbounded") {
            return Ok(Self::Unbounded);
        }
        Ok(Self::Finite(parse_text_f64(s, policy, field)?))
    }

    pub fn encode_binary(self, out: &mut Vec<u8>) {
        match self {
            Self::Unbounded => out.push(0),
            Self::Finite(v) => {
                out.push(1);
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
    }

    pub fn decode_binary<'a>(
        input: &'a [u8],
        policy: SignedZeroPolicy,
        field: &str,
    ) -> Result<(Self, &'a [u8]), ScalarRefusal> {
        let (&tag, rest) = input.split_first().ok_or_else(|| {
            ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                "unexpected EOF reading bound tag",
            )
        })?;
        match tag {
            0 => Ok((Self::Unbounded, rest)),
            1 => {
                if rest.len() < 8 {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "unexpected EOF reading finite bound f64",
                    ));
                }
                let bits = u64::from_le_bytes([
                    rest[0], rest[1], rest[2], rest[3], rest[4], rest[5], rest[6], rest[7],
                ]);
                let v = CanonicalF64::from_bits(bits, policy, field)?;
                Ok((Self::Finite(v), &rest[8..]))
            }
            other => Err(ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                format!("unknown CanonicalBound wire tag {other}"),
            )),
        }
    }
}

/// Complete `FMT-SCALAR-1` cross-decoder value family (binary + text).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ScalarValue {
    /// Single canonical IEEE 754 binary64 scalar.
    F64(CanonicalF64),
    /// Exact 128-bit signed registry quantity (decimal string in text, LE bytes in binary).
    I128(i128),
    /// Typed bound (`Finite` or `Unbounded`).
    Bound(CanonicalBound),
    /// Validated ordered interval `[lo, hi]` with optional nominal level in `1..=9999` bps.
    Interval {
        lo: CanonicalBound,
        hi: CanonicalBound,
        level_bps: Option<u16>,
    },
    /// Validated strictly increasing quantile levels (`1..=9999`) with non-decreasing values.
    Quantiles(Vec<(u16, CanonicalF64)>),
    /// Validated categorical probability vector (each in `[0, 1]`, sum within `1.0 ± 1e-9`).
    Categorical(Vec<CanonicalF64>),
}

/// Allocation telemetry recorded by bounded decoders (`GATE-SCALAR-01` allocation-cap assertions).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct AllocationStats {
    pub peak_planned_bytes: usize,
    pub decoded_elements: usize,
}

impl ScalarValue {
    /// Validate structural invariants (ordered quantiles, proper probability sum, ordered interval).
    pub fn validate(&self, field: &str) -> Result<(), ScalarRefusal> {
        match self {
            Self::F64(_) | Self::I128(_) | Self::Bound(_) => Ok(()),
            Self::Interval { lo, hi, level_bps } => {
                if let (CanonicalBound::Finite(a), CanonicalBound::Finite(b)) = (*lo, *hi)
                    && a > b
                {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::Order,
                        format!(
                            "interval lo ({}) > hi ({})",
                            a.to_canonical_hex(),
                            b.to_canonical_hex()
                        ),
                    ));
                }
                if let Some(lvl) = *level_bps
                    && (lvl == 0 || lvl >= 10_000)
                {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::ImproperDistribution,
                        format!("interval level_bps={lvl} outside 1..=9999"),
                    ));
                }
                Ok(())
            }
            Self::Quantiles(pairs) => {
                if pairs.is_empty() {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::ImproperDistribution,
                        "quantiles must be non-empty",
                    ));
                }
                if pairs.len() > MAX_SCALAR_VEC_LEN {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::AllocationLimit,
                        format!(
                            "quantile count {} exceeds cap {MAX_SCALAR_VEC_LEN}",
                            pairs.len()
                        ),
                    ));
                }
                let mut prev_q: Option<u16> = None;
                let mut prev_v: Option<CanonicalF64> = None;
                for &(q, v) in pairs {
                    if q == 0 || q >= 10_000 {
                        return Err(ScalarRefusal::new(
                            field,
                            ScalarRule::ImproperDistribution,
                            format!("quantile level {q} outside 1..=9999"),
                        ));
                    }
                    if let Some(pq) = prev_q
                        && q <= pq
                    {
                        return Err(ScalarRefusal::new(
                            field,
                            ScalarRule::Order,
                            format!("quantile levels must strictly increase: {pq} then {q}"),
                        ));
                    }
                    if let Some(pv) = prev_v
                        && v < pv
                    {
                        return Err(ScalarRefusal::new(
                            field,
                            ScalarRule::Order,
                            format!(
                                "quantile values must be non-decreasing: {} then {}",
                                pv.to_canonical_hex(),
                                v.to_canonical_hex()
                            ),
                        ));
                    }
                    prev_q = Some(q);
                    prev_v = Some(v);
                }
                Ok(())
            }
            Self::Categorical(probs) => {
                if probs.is_empty() {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::ImproperDistribution,
                        "categorical probability vector must be non-empty",
                    ));
                }
                if probs.len() > MAX_SCALAR_VEC_LEN {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::AllocationLimit,
                        format!(
                            "categorical length {} exceeds cap {MAX_SCALAR_VEC_LEN}",
                            probs.len()
                        ),
                    ));
                }
                let mut sum = 0.0_f64;
                for (i, &p) in probs.iter().enumerate() {
                    let pv = p.as_f64();
                    if !(0.0..=1.0).contains(&pv) {
                        return Err(ScalarRefusal::new(
                            field,
                            ScalarRule::ImproperDistribution,
                            format!("probability[{i}]={} outside [0, 1]", p.to_canonical_hex()),
                        ));
                    }
                    sum += pv;
                }
                if (sum - 1.0).abs() > PROBABILITY_SUM_TOLERANCE {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::ImproperDistribution,
                        format!(
                            "probabilities sum to {sum} (outside 1.0 +/- {PROBABILITY_SUM_TOLERANCE})"
                        ),
                    ));
                }
                Ok(())
            }
        }
    }

    /// Encode to canonical `FMT-SCALAR-1` little-endian binary bytes (`b"FDSC" || v1 || ...`).
    pub fn to_canonical_binary(&self) -> Result<Vec<u8>, ScalarRefusal> {
        self.validate("scalar")?;
        let mut out = Vec::with_capacity(32);
        out.extend_from_slice(&FMT_SCALAR_MAGIC);
        out.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
        match self {
            Self::F64(v) => {
                out.push(0);
                out.extend_from_slice(&v.to_le_bytes());
            }
            Self::I128(v) => {
                out.push(1);
                out.extend_from_slice(&v.to_le_bytes());
            }
            Self::Bound(b) => {
                out.push(2);
                b.encode_binary(&mut out);
            }
            Self::Interval { lo, hi, level_bps } => {
                out.push(3);
                lo.encode_binary(&mut out);
                hi.encode_binary(&mut out);
                match level_bps {
                    None => out.push(0),
                    Some(lvl) => {
                        out.push(1);
                        out.extend_from_slice(&lvl.to_le_bytes());
                    }
                }
            }
            Self::Quantiles(pairs) => {
                out.push(4);
                let len = u32::try_from(pairs.len()).unwrap_or(u32::MAX);
                out.extend_from_slice(&len.to_le_bytes());
                for &(q, v) in pairs {
                    out.extend_from_slice(&q.to_le_bytes());
                    out.extend_from_slice(&v.to_le_bytes());
                }
            }
            Self::Categorical(probs) => {
                out.push(5);
                let len = u32::try_from(probs.len()).unwrap_or(u32::MAX);
                out.extend_from_slice(&len.to_le_bytes());
                for &p in probs {
                    out.extend_from_slice(&p.to_le_bytes());
                }
            }
        }
        Ok(out)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_binary_for_compat_test(&self) -> Result<Vec<u8>, ScalarRefusal> {
        let mut bytes = self.to_canonical_binary()?;
        bytes[4..6].copy_from_slice(&FMT_SCALAR_VERSION_PREV.to_le_bytes());
        Ok(bytes)
    }

    /// Encode to canonical `FMT-SCALAR-1` lossless text form (hex-float + exact i128 decimal).
    pub fn to_canonical_text(&self) -> Result<String, ScalarRefusal> {
        self.validate("scalar")?;
        Ok(match self {
            Self::F64(v) => format!("f64:{}", v.to_canonical_hex()),
            Self::I128(v) => format!("i128:{}", format_i128_decimal_str(*v)),
            Self::Bound(b) => format!("bound:{}", b.to_canonical_text()),
            Self::Interval { lo, hi, level_bps } => match level_bps {
                None => format!(
                    "interval:{},{}",
                    lo.to_canonical_text(),
                    hi.to_canonical_text()
                ),
                Some(lvl) => format!(
                    "interval:{},{};level={lvl}",
                    lo.to_canonical_text(),
                    hi.to_canonical_text()
                ),
            },
            Self::Quantiles(pairs) => {
                let parts: Vec<String> = pairs
                    .iter()
                    .map(|&(q, v)| format!("{q}={}", v.to_canonical_hex()))
                    .collect();
                format!("quantiles:{}", parts.join(","))
            }
            Self::Categorical(probs) => {
                let parts: Vec<String> = probs.iter().map(|p| p.to_canonical_hex()).collect();
                format!("categorical:{}", parts.join(","))
            }
        })
    }

    /// Compute the single canonical BLAKE3 digest of this `FMT-SCALAR-1` value.
    pub fn canonical_digest(&self) -> Result<Digest32, ScalarRefusal> {
        let bytes = self.to_canonical_binary()?;
        let mut h = Blake3::new();
        h.update(SCALAR_DIGEST_DOMAIN);
        h.update(&bytes);
        Ok(Digest32::from_bytes(h.finalize().0))
    }

    /// Bounded binary decoder checking allocation limits BEFORE allocating any `Vec` (`ADR-LEDGER-09`).
    pub fn decode_binary_bounded(
        input: &[u8],
        policy: SignedZeroPolicy,
        max_alloc_bytes: usize,
        field: &str,
    ) -> Result<(Self, AllocationStats), ScalarRefusal> {
        let mut stats = AllocationStats::default();
        if input.len() > max_alloc_bytes {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::AllocationLimit,
                format!(
                    "binary payload size {} exceeds allocation bound {max_alloc_bytes}",
                    input.len()
                ),
            ));
        }
        if input.len() < 7 || input[0..4] != FMT_SCALAR_MAGIC {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                "invalid FMT-SCALAR-1 magic (expected FDSC)",
            ));
        }
        let ver = u16::from_le_bytes([input[4], input[5]]);
        if ver != FMT_SCALAR_VERSION && ver != FMT_SCALAR_VERSION_PREV {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                format!(
                    "unsupported FMT-SCALAR-1 version {ver} (supported: {FMT_SCALAR_VERSION_PREV}..={FMT_SCALAR_VERSION})"
                ),
            ));
        }
        let tag = input[6];
        let rest = &input[7..];

        let (val, trailing) = match tag {
            0 => {
                if rest.len() < 8 {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "truncated f64 payload",
                    ));
                }
                let bits = u64::from_le_bytes([
                    rest[0], rest[1], rest[2], rest[3], rest[4], rest[5], rest[6], rest[7],
                ]);
                let v = CanonicalF64::from_bits(bits, policy, field)?;
                stats.decoded_elements = 1;
                (Self::F64(v), &rest[8..])
            }
            1 => {
                if rest.len() < 16 {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "truncated i128 payload",
                    ));
                }
                let mut buf = [0u8; 16];
                buf.copy_from_slice(&rest[..16]);
                stats.decoded_elements = 1;
                (Self::I128(i128::from_le_bytes(buf)), &rest[16..])
            }
            2 => {
                let (b, next) = CanonicalBound::decode_binary(rest, policy, field)?;
                stats.decoded_elements = 1;
                (Self::Bound(b), next)
            }
            3 => {
                let (lo, next) = CanonicalBound::decode_binary(rest, policy, field)?;
                let (hi, next) = CanonicalBound::decode_binary(next, policy, field)?;
                let (&has_lvl, next) = next.split_first().ok_or_else(|| {
                    ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "truncated interval level tag",
                    )
                })?;
                let (level_bps, next) = match has_lvl {
                    0 => (None, next),
                    1 => {
                        if next.len() < 2 {
                            return Err(ScalarRefusal::new(
                                field,
                                ScalarRule::WireFormat,
                                "truncated interval level_bps",
                            ));
                        }
                        (Some(u16::from_le_bytes([next[0], next[1]])), &next[2..])
                    }
                    other => {
                        return Err(ScalarRefusal::new(
                            field,
                            ScalarRule::WireFormat,
                            format!("invalid interval level tag {other}"),
                        ));
                    }
                };
                stats.decoded_elements = 2;
                (Self::Interval { lo, hi, level_bps }, next)
            }
            4 => {
                if rest.len() < 4 {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "truncated quantiles length",
                    ));
                }
                let len_u32 = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
                let len = usize::try_from(len_u32).unwrap_or(usize::MAX);
                let planned = len.saturating_mul(std::mem::size_of::<(u16, CanonicalF64)>());
                // Check allocation cap BEFORE allocating!
                if len > MAX_SCALAR_VEC_LEN || planned > max_alloc_bytes {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::AllocationLimit,
                        format!(
                            "declared quantile count {len} ({planned} bytes) exceeds bound ({max_alloc_bytes} bytes)"
                        ),
                    ));
                }
                let needed_wire = len.saturating_mul(10);
                let mut cursor = &rest[4..];
                if cursor.len() < needed_wire {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        format!(
                            "truncated quantiles body: declared {len} entries ({needed_wire}B), only {}B remain",
                            cursor.len()
                        ),
                    ));
                }
                stats.peak_planned_bytes = planned;
                let mut pairs = Vec::with_capacity(len);
                for _ in 0..len {
                    let q = u16::from_le_bytes([cursor[0], cursor[1]]);
                    let bits = u64::from_le_bytes([
                        cursor[2], cursor[3], cursor[4], cursor[5], cursor[6], cursor[7],
                        cursor[8], cursor[9],
                    ]);
                    let v = CanonicalF64::from_bits(bits, policy, field)?;
                    pairs.push((q, v));
                    cursor = &cursor[10..];
                }
                stats.decoded_elements = len;
                (Self::Quantiles(pairs), cursor)
            }
            5 => {
                if rest.len() < 4 {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "truncated categorical length",
                    ));
                }
                let len_u32 = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]);
                let len = usize::try_from(len_u32).unwrap_or(usize::MAX);
                let planned = len.saturating_mul(std::mem::size_of::<CanonicalF64>());
                if len > MAX_SCALAR_VEC_LEN || planned > max_alloc_bytes {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::AllocationLimit,
                        format!(
                            "declared categorical count {len} ({planned} bytes) exceeds bound ({max_alloc_bytes} bytes)"
                        ),
                    ));
                }
                let needed_wire = len.saturating_mul(8);
                let mut cursor = &rest[4..];
                if cursor.len() < needed_wire {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        format!(
                            "truncated categorical body: declared {len} entries ({needed_wire}B), only {}B remain",
                            cursor.len()
                        ),
                    ));
                }
                stats.peak_planned_bytes = planned;
                let mut probs = Vec::with_capacity(len);
                for _ in 0..len {
                    let bits = u64::from_le_bytes([
                        cursor[0], cursor[1], cursor[2], cursor[3], cursor[4], cursor[5],
                        cursor[6], cursor[7],
                    ]);
                    let p = CanonicalF64::from_bits(bits, policy, field)?;
                    probs.push(p);
                    cursor = &cursor[8..];
                }
                stats.decoded_elements = len;
                (Self::Categorical(probs), cursor)
            }
            other => {
                return Err(ScalarRefusal::new(
                    field,
                    ScalarRule::WireFormat,
                    format!("unknown FMT-SCALAR-1 tag {other}"),
                ));
            }
        };

        if !trailing.is_empty() {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                format!(
                    "{} unexpected trailing byte(s) in FMT-SCALAR-1",
                    trailing.len()
                ),
            ));
        }
        val.validate(field)?;
        Ok((val, stats))
    }

    /// Bounded text decoder checking allocation limits BEFORE allocating any `Vec` (`ADR-LEDGER-09`).
    pub fn decode_text_bounded(
        input: &str,
        policy: SignedZeroPolicy,
        max_alloc_bytes: usize,
        field: &str,
    ) -> Result<(Self, AllocationStats), ScalarRefusal> {
        let mut stats = AllocationStats::default();
        if input.len() > max_alloc_bytes {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::AllocationLimit,
                format!(
                    "text payload size {} exceeds allocation bound {max_alloc_bytes}",
                    input.len()
                ),
            ));
        }
        let s = input.trim();
        let Some((kind, body)) = s.split_once(':') else {
            return Err(ScalarRefusal::new(
                field,
                ScalarRule::WireFormat,
                format!("FMT-SCALAR-1 text payload missing `<kind>:<body>` prefix: `{s}`"),
            ));
        };

        let val = match kind {
            "f64" => {
                stats.decoded_elements = 1;
                Self::F64(parse_text_f64(body, policy, field)?)
            }
            "i128" => {
                stats.decoded_elements = 1;
                Self::I128(parse_i128_decimal_str(body, field)?)
            }
            "bound" => {
                stats.decoded_elements = 1;
                Self::Bound(CanonicalBound::parse_text(body, policy, field)?)
            }
            "interval" => {
                let (bounds_str, level_bps) = match body.split_once(";level=") {
                    Some((b, lvl_str)) => {
                        let lvl = lvl_str.trim().parse::<u16>().map_err(|_| {
                            ScalarRefusal::new(
                                field,
                                ScalarRule::WireFormat,
                                format!("invalid interval level `{lvl_str}`"),
                            )
                        })?;
                        (b, Some(lvl))
                    }
                    None => (body, None),
                };
                let (lo_s, hi_s) = bounds_str.split_once(',').ok_or_else(|| {
                    ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "interval text requires `lo,hi`",
                    )
                })?;
                if hi_s.contains(',') {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::WireFormat,
                        "interval text contains extra comma",
                    ));
                }
                let lo = CanonicalBound::parse_text(lo_s, policy, field)?;
                let hi = CanonicalBound::parse_text(hi_s, policy, field)?;
                stats.decoded_elements = 2;
                Self::Interval { lo, hi, level_bps }
            }
            "quantiles" => {
                if body.trim().is_empty() {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::ImproperDistribution,
                        "empty quantiles list",
                    ));
                }
                let count = body.split(',').count();
                let planned = count.saturating_mul(std::mem::size_of::<(u16, CanonicalF64)>());
                if count > MAX_SCALAR_VEC_LEN || planned > max_alloc_bytes {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::AllocationLimit,
                        format!(
                            "text quantile count {count} ({planned}B) exceeds bound ({max_alloc_bytes}B)"
                        ),
                    ));
                }
                stats.peak_planned_bytes = planned;
                let mut pairs = Vec::with_capacity(count);
                for item in body.split(',') {
                    let (q_s, v_s) = item.split_once('=').ok_or_else(|| {
                        ScalarRefusal::new(
                            field,
                            ScalarRule::WireFormat,
                            format!("quantile item `{item}` missing `=`"),
                        )
                    })?;
                    let q = q_s.trim().parse::<u16>().map_err(|_| {
                        ScalarRefusal::new(
                            field,
                            ScalarRule::WireFormat,
                            format!("invalid quantile level `{q_s}`"),
                        )
                    })?;
                    let v = parse_text_f64(v_s, policy, field)?;
                    pairs.push((q, v));
                }
                stats.decoded_elements = count;
                Self::Quantiles(pairs)
            }
            "categorical" => {
                if body.trim().is_empty() {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::ImproperDistribution,
                        "empty categorical probability list",
                    ));
                }
                let count = body.split(',').count();
                let planned = count.saturating_mul(std::mem::size_of::<CanonicalF64>());
                if count > MAX_SCALAR_VEC_LEN || planned > max_alloc_bytes {
                    return Err(ScalarRefusal::new(
                        field,
                        ScalarRule::AllocationLimit,
                        format!(
                            "text categorical count {count} ({planned}B) exceeds bound ({max_alloc_bytes}B)"
                        ),
                    ));
                }
                stats.peak_planned_bytes = planned;
                let mut probs = Vec::with_capacity(count);
                for item in body.split(',') {
                    probs.push(parse_text_f64(item, policy, field)?);
                }
                stats.decoded_elements = count;
                Self::Categorical(probs)
            }
            other => {
                return Err(ScalarRefusal::new(
                    field,
                    ScalarRule::WireFormat,
                    format!("unknown FMT-SCALAR-1 text kind `{other}`"),
                ));
            }
        };

        val.validate(field)?;
        Ok((val, stats))
    }
}

// ============================================================================
// NaN-Safe Requirement Bound Evaluator (`nan_bound_never_reaches_met`)
// ============================================================================

/// Outcome of a numeric requirement bound evaluation (never reaches `Met` on NaN or infinity!).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoundCheckOutcome {
    Met,
    NotMet,
}

/// Evaluate whether `observed <= max_limit` under `FMT-SCALAR-1` (`ADR-LEDGER-09`).
///
/// Validates BOTH `observed` and `max_limit` through [`CanonicalF64::from_f64`] BEFORE any
/// comparison so a malformed NaN bound (where naive `if observed > max_limit { NotMet } else { Met }`
/// would silently fall into `Met`) ALWAYS refuses `248 NonCanonicalScalar`!
pub fn evaluate_upper_bound(
    observed: f64,
    max_limit: f64,
    field: &str,
) -> Result<BoundCheckOutcome, ScalarRefusal> {
    let obs = CanonicalF64::from_f64(observed, SignedZeroPolicy::CanonicalizeToPlusZero, field)?;
    let lim = CanonicalF64::from_f64(max_limit, SignedZeroPolicy::CanonicalizeToPlusZero, field)?;
    if obs <= lim {
        Ok(BoundCheckOutcome::Met)
    } else {
        Ok(BoundCheckOutcome::NotMet)
    }
}

/// Evaluate whether `observed` lies inside `[lo, hi]` under `FMT-SCALAR-1` (`ADR-LEDGER-09`).
///
/// Any NaN, ±infinity, or reversed `[lo, hi]` refuses `248` and NEVER reaches `Met`.
pub fn evaluate_interval_bound(
    observed: f64,
    lo: Option<f64>,
    hi: Option<f64>,
    field: &str,
) -> Result<BoundCheckOutcome, ScalarRefusal> {
    let obs = CanonicalF64::from_f64(observed, SignedZeroPolicy::CanonicalizeToPlusZero, field)?;
    let lo_c = match lo {
        Some(v) => Some(CanonicalF64::from_f64(
            v,
            SignedZeroPolicy::CanonicalizeToPlusZero,
            field,
        )?),
        None => None,
    };
    let hi_c = match hi {
        Some(v) => Some(CanonicalF64::from_f64(
            v,
            SignedZeroPolicy::CanonicalizeToPlusZero,
            field,
        )?),
        None => None,
    };
    if let (Some(a), Some(b)) = (lo_c, hi_c)
        && a > b
    {
        return Err(ScalarRefusal::new(
            field,
            ScalarRule::Order,
            "malformed bound interval has lo > hi",
        ));
    }
    let ge_lo = lo_c.is_none_or(|a| obs >= a);
    let le_hi = hi_c.is_none_or(|b| obs <= b);
    if ge_lo && le_hi {
        Ok(BoundCheckOutcome::Met)
    } else {
        Ok(BoundCheckOutcome::NotMet)
    }
}

// ============================================================================
// GATE-SCALAR-01 Golden Fixture Corpus, Real ISA Snapshots & Cross-ISA Verifier
// ============================================================================

/// Canonical current host ISA identifier matching `registries/kernels.toml` (`<arch>-<os>`).
#[must_use]
pub fn current_host_isa() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{}-{os}", std::env::consts::ARCH)
}

/// Outcome recorded for one golden fixture on a specific host ISA.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FixtureOutcome {
    Canonical {
        digest: Digest32,
        canonical_text: String,
    },
    Refused {
        code: u16,
        exit_code: u8,
        rule: ScalarRule,
    },
}

/// One executed golden fixture result.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExecutedScalarFixture {
    pub id: String,
    pub category: String,
    pub outcome: FixtureOutcome,
}

/// Complete golden execution snapshot produced by running the `GATE-SCALAR-01` fixture corpus on
/// one real ISA (`aarch64-darwin` or `x86_64-linux`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScalarIsaSnapshot {
    pub host_isa: String,
    pub rust_arch: String,
    pub rust_os: String,
    pub fixtures: Vec<ExecutedScalarFixture>,
    pub suite_digest: Digest32,
}

impl ScalarIsaSnapshot {
    /// Compute deterministic BLAKE3 digest covering every fixture result (excluding host_isa label
    /// so identical fixture results on two distinct ISAs yield identical `suite_digest`!).
    #[must_use]
    pub fn compute_suite_digest(fixtures: &[ExecutedScalarFixture]) -> Digest32 {
        let mut h = Blake3::new();
        h.update(SCALAR_SUITE_DOMAIN);
        h.update(&(fixtures.len() as u64).to_le_bytes());
        for f in fixtures {
            h.update(&(f.id.len() as u32).to_le_bytes());
            h.update(f.id.as_bytes());
            h.update(&(f.category.len() as u32).to_le_bytes());
            h.update(f.category.as_bytes());
            match &f.outcome {
                FixtureOutcome::Canonical {
                    digest,
                    canonical_text,
                } => {
                    h.update(&[0]);
                    h.update(digest.as_bytes());
                    h.update(&(canonical_text.len() as u32).to_le_bytes());
                    h.update(canonical_text.as_bytes());
                }
                FixtureOutcome::Refused {
                    code,
                    exit_code,
                    rule,
                } => {
                    h.update(&[1]);
                    h.update(&code.to_le_bytes());
                    h.update(&[*exit_code]);
                    h.update(&(rule.slug().len() as u32).to_le_bytes());
                    h.update(rule.slug().as_bytes());
                }
            }
        }
        Digest32::from_bytes(h.finalize().0)
    }

    /// Serialize this real-ISA snapshot to deterministic canonical TOML (`scalar_<isa>.toml`).
    #[must_use]
    pub fn to_golden_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("# GATE-SCALAR-01 real-ISA exceptional-scalar golden snapshot (FMT-SCALAR-1, BD-220).\n");
        out.push_str(
            "# Generated by real execution on the named host ISA; never copied across ISAs.\n\n",
        );
        out.push_str("[meta]\n");
        out.push_str("schema = \"fdcare.scalar_golden/1\"\n");
        out.push_str(&format!("host_isa = \"{}\"\n", self.host_isa));
        out.push_str(&format!("rust_arch = \"{}\"\n", self.rust_arch));
        out.push_str(&format!("rust_os = \"{}\"\n", self.rust_os));
        out.push_str(&format!("fixture_count = {}\n", self.fixtures.len()));
        out.push_str(&format!(
            "suite_digest = \"{}\"\n",
            self.suite_digest.to_hex()
        ));

        for f in &self.fixtures {
            out.push_str("\n[[fixture]]\n");
            out.push_str(&format!("id = \"{}\"\n", f.id));
            out.push_str(&format!("category = \"{}\"\n", f.category));
            match &f.outcome {
                FixtureOutcome::Canonical {
                    digest,
                    canonical_text,
                } => {
                    out.push_str("kind = \"canonical\"\n");
                    out.push_str(&format!("digest = \"{}\"\n", digest.to_hex()));
                    out.push_str(&format!("canonical_text = \"{}\"\n", canonical_text));
                }
                FixtureOutcome::Refused {
                    code,
                    exit_code,
                    rule,
                } => {
                    out.push_str("kind = \"refused\"\n");
                    out.push_str(&format!("code = {code}\n"));
                    out.push_str(&format!("exit_code = {exit_code}\n"));
                    out.push_str(&format!("rule = \"{}\"\n", rule.slug()));
                }
            }
        }
        out
    }

    /// Parse a committed `scalar_<isa>.toml` snapshot and verify its internal `suite_digest`.
    pub fn from_golden_toml(toml_src: &str) -> Result<Self, String> {
        let mut host_isa = String::new();
        let mut rust_arch = String::new();
        let mut rust_os = String::new();
        let mut expected_suite_digest = String::new();
        let mut fixtures = Vec::new();

        let mut in_fixture = false;
        let mut cur_id = String::new();
        let mut cur_cat = String::new();
        let mut cur_kind = String::new();
        let mut cur_digest = String::new();
        let mut cur_text = String::new();
        let mut cur_code: Option<u16> = None;
        let mut cur_exit: Option<u8> = None;
        let mut cur_rule = String::new();

        let flush_fixture = |fixtures: &mut Vec<ExecutedScalarFixture>,
                             id: &mut String,
                             cat: &mut String,
                             kind: &mut String,
                             digest: &mut String,
                             text: &mut String,
                             code: &mut Option<u16>,
                             exit: &mut Option<u8>,
                             rule: &mut String|
         -> Result<(), String> {
            if id.is_empty() {
                return Ok(());
            }
            let outcome = match kind.as_str() {
                "canonical" => {
                    let d = Digest32::from_hex(digest)
                        .map_err(|e| format!("fixture `{id}` bad digest: {e}"))?;
                    FixtureOutcome::Canonical {
                        digest: d,
                        canonical_text: std::mem::take(text),
                    }
                }
                "refused" => FixtureOutcome::Refused {
                    code: code.ok_or_else(|| format!("fixture `{id}` missing code"))?,
                    exit_code: exit.ok_or_else(|| format!("fixture `{id}` missing exit_code"))?,
                    rule: ScalarRule::from_slug(rule)?,
                },
                other => return Err(format!("fixture `{id}` unknown kind `{other}`")),
            };
            fixtures.push(ExecutedScalarFixture {
                id: std::mem::take(id),
                category: std::mem::take(cat),
                outcome,
            });
            kind.clear();
            digest.clear();
            *code = None;
            *exit = None;
            rule.clear();
            Ok(())
        };

        for raw_line in toml_src.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line == "[meta]" {
                in_fixture = false;
                continue;
            }
            if line == "[[fixture]]" {
                flush_fixture(
                    &mut fixtures,
                    &mut cur_id,
                    &mut cur_cat,
                    &mut cur_kind,
                    &mut cur_digest,
                    &mut cur_text,
                    &mut cur_code,
                    &mut cur_exit,
                    &mut cur_rule,
                )?;
                in_fixture = true;
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                return Err(format!("malformed TOML line: `{line}`"));
            };
            let k = k.trim();
            let v = v.trim();
            let unquoted = v.strip_prefix('"').and_then(|s| s.strip_suffix('"'));
            if !in_fixture {
                match k {
                    "host_isa" => host_isa = unquoted.unwrap_or("").to_string(),
                    "rust_arch" => rust_arch = unquoted.unwrap_or("").to_string(),
                    "rust_os" => rust_os = unquoted.unwrap_or("").to_string(),
                    "suite_digest" => expected_suite_digest = unquoted.unwrap_or("").to_string(),
                    _ => {}
                }
            } else {
                match k {
                    "id" => cur_id = unquoted.unwrap_or("").to_string(),
                    "category" => cur_cat = unquoted.unwrap_or("").to_string(),
                    "kind" => cur_kind = unquoted.unwrap_or("").to_string(),
                    "digest" => cur_digest = unquoted.unwrap_or("").to_string(),
                    "canonical_text" => cur_text = unquoted.unwrap_or("").to_string(),
                    "code" => {
                        cur_code = Some(
                            v.parse::<u16>()
                                .map_err(|_| format!("invalid code `{v}`"))?,
                        );
                    }
                    "exit_code" => {
                        cur_exit = Some(
                            v.parse::<u8>()
                                .map_err(|_| format!("invalid exit_code `{v}`"))?,
                        );
                    }
                    "rule" => cur_rule = unquoted.unwrap_or("").to_string(),
                    _ => {}
                }
            }
        }
        flush_fixture(
            &mut fixtures,
            &mut cur_id,
            &mut cur_cat,
            &mut cur_kind,
            &mut cur_digest,
            &mut cur_text,
            &mut cur_code,
            &mut cur_exit,
            &mut cur_rule,
        )?;

        if host_isa.is_empty() {
            return Err("missing meta.host_isa in scalar golden TOML".to_string());
        }
        let recomputed = Self::compute_suite_digest(&fixtures);
        let expected = Digest32::from_hex(&expected_suite_digest)
            .map_err(|e| format!("invalid meta.suite_digest: {e}"))?;
        if recomputed != expected {
            return Err(format!(
                "scalar golden `{host_isa}` suite_digest mismatch: file={expected} recomputed={recomputed}"
            ));
        }

        Ok(Self {
            host_isa,
            rust_arch,
            rust_os,
            fixtures,
            suite_digest: recomputed,
        })
    }
}

fn make_raw_binary_f64(bits: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(15);
    out.extend_from_slice(&FMT_SCALAR_MAGIC);
    out.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&bits.to_le_bytes());
    out
}

fn make_raw_binary_i128(v: i128) -> Vec<u8> {
    let mut out = Vec::with_capacity(23);
    out.extend_from_slice(&FMT_SCALAR_MAGIC);
    out.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    out.push(1);
    out.extend_from_slice(&v.to_le_bytes());
    out
}

fn make_raw_binary_quantiles(pairs: &[(u16, u64)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(11 + pairs.len() * 10);
    out.extend_from_slice(&FMT_SCALAR_MAGIC);
    out.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    out.push(4);
    out.extend_from_slice(&(pairs.len() as u32).to_le_bytes());
    for &(q, bits) in pairs {
        out.extend_from_slice(&q.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
    }
    out
}

fn make_raw_binary_categorical(bits_list: &[u64]) -> Vec<u8> {
    let mut out = Vec::with_capacity(11 + bits_list.len() * 8);
    out.extend_from_slice(&FMT_SCALAR_MAGIC);
    out.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    out.push(5);
    out.extend_from_slice(&(bits_list.len() as u32).to_le_bytes());
    for &bits in bits_list {
        out.extend_from_slice(&bits.to_le_bytes());
    }
    out
}

fn make_raw_binary_interval(lo: Option<u64>, hi: Option<u64>, level_bps: Option<u16>) -> Vec<u8> {
    let mut out = Vec::with_capacity(32);
    out.extend_from_slice(&FMT_SCALAR_MAGIC);
    out.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
    out.push(3);
    match lo {
        None => out.push(0),
        Some(bits) => {
            out.push(1);
            out.extend_from_slice(&bits.to_le_bytes());
        }
    }
    match hi {
        None => out.push(0),
        Some(bits) => {
            out.push(1);
            out.extend_from_slice(&bits.to_le_bytes());
        }
    }
    match level_bps {
        None => out.push(0),
        Some(lvl) => {
            out.push(1);
            out.extend_from_slice(&lvl.to_le_bytes());
        }
    }
    out
}

fn push_cross_valid(
    fixtures: &mut Vec<ExecutedScalarFixture>,
    id: &str,
    category: &str,
    bin: Vec<u8>,
    equiv_texts: &[&str],
    policy: SignedZeroPolicy,
) -> Result<Digest32, String> {
    let (val_bin, _) = ScalarValue::decode_binary_bounded(&bin, policy, MAX_SCALAR_ALLOC_BYTES, id)
        .map_err(|e| format!("expected valid binary fixture `{id}`, got {e}"))?;
    let d_bin = val_bin
        .canonical_digest()
        .map_err(|e| format!("digest failed for `{id}`: {e}"))?;
    let canon_text = val_bin
        .to_canonical_text()
        .map_err(|e| format!("canonical text failed for `{id}`: {e}"))?;
    let (val_rt, _) =
        ScalarValue::decode_text_bounded(&canon_text, policy, MAX_SCALAR_ALLOC_BYTES, id)
            .map_err(|e| format!("canonical text round-trip failed for `{id}`: {e}"))?;
    let d_rt = val_rt
        .canonical_digest()
        .map_err(|e| format!("round-trip digest failed for `{id}`: {e}"))?;
    if d_rt != d_bin || val_rt != val_bin {
        return Err(format!(
            "fixture `{id}` canonical text round-trip diverged: bin={d_bin} text={d_rt}"
        ));
    }
    for &txt in equiv_texts {
        let (val_txt, _) =
            ScalarValue::decode_text_bounded(txt, policy, MAX_SCALAR_ALLOC_BYTES, id)
                .map_err(|e| format!("equivalent text `{txt}` failed for fixture `{id}`: {e}"))?;
        let d_txt = val_txt
            .canonical_digest()
            .map_err(|e| format!("text digest failed for `{id}`: {e}"))?;
        if d_txt != d_bin || val_txt != val_bin {
            return Err(format!(
                "fixture `{id}` equivalent text `{txt}` produced digest {d_txt} != binary {d_bin}"
            ));
        }
    }
    fixtures.push(ExecutedScalarFixture {
        id: id.to_string(),
        category: category.to_string(),
        outcome: FixtureOutcome::Canonical {
            digest: d_bin,
            canonical_text: canon_text,
        },
    });
    Ok(d_bin)
}

fn push_cross_refused(
    fixtures: &mut Vec<ExecutedScalarFixture>,
    id: &str,
    category: &str,
    bin: Option<Vec<u8>>,
    texts: &[&str],
    policy: SignedZeroPolicy,
    expected_rule: ScalarRule,
) -> Result<(), String> {
    let mut saw_any = false;
    if let Some(bytes) = bin {
        saw_any = true;
        match ScalarValue::decode_binary_bounded(&bytes, policy, MAX_SCALAR_ALLOC_BYTES, id) {
            Ok((v, _)) => {
                return Err(format!(
                    "refusal fixture `{id}` binary unexpectedly accepted as {v:?}"
                ));
            }
            Err(e) => {
                if e.code() != 248 || e.exit_code() != 3 || e.rule != expected_rule {
                    return Err(format!(
                        "refusal fixture `{id}` binary got code={} exit={} rule={:?}, expected 248/3/{expected_rule:?}",
                        e.code(),
                        e.exit_code(),
                        e.rule
                    ));
                }
            }
        }
    }
    for &txt in texts {
        saw_any = true;
        match ScalarValue::decode_text_bounded(txt, policy, MAX_SCALAR_ALLOC_BYTES, id) {
            Ok((v, _)) => {
                return Err(format!(
                    "refusal fixture `{id}` text `{txt}` unexpectedly accepted as {v:?}"
                ));
            }
            Err(e) => {
                if e.code() != 248 || e.exit_code() != 3 || e.rule != expected_rule {
                    return Err(format!(
                        "refusal fixture `{id}` text `{txt}` got code={} exit={} rule={:?}, expected 248/3/{expected_rule:?}",
                        e.code(),
                        e.exit_code(),
                        e.rule
                    ));
                }
            }
        }
    }
    if !saw_any {
        return Err(format!(
            "refusal fixture `{id}` had neither binary nor text input"
        ));
    }
    fixtures.push(ExecutedScalarFixture {
        id: id.to_string(),
        category: category.to_string(),
        outcome: FixtureOutcome::Refused {
            code: 248,
            exit_code: 3,
            rule: expected_rule,
        },
    });
    Ok(())
}

/// Run the COMPLETE `GATE-SCALAR-01` cross-decoder (binary + text) exceptional-scalar golden
/// corpus on the current host ISA, verifying binary/text parity and equivalence classes.
///
/// Covers:
/// - NaN payloads (quiet, negative quiet, signaling, negative signaling, custom payload, text NaN)
/// - `±infinity` (binary, text, decimal overflow, hex-float overflow)
/// - `-0.0` (canonicalization to `+0.0` digest under `CanonicalizeToPlusZero`, AND `248` rejection
///   under `RejectNegativeZero`)
/// - Subnormals (smallest positive, smallest negative, mid, largest subnormal, smallest normal —
///   preserved with zero FTZ/DAZ!)
/// - Largest finite values (`f64::MAX`, `f64::MIN`)
/// - Unordered, duplicate, non-monotonic, out-of-range, empty, and NaN quantiles
/// - Proper and improper categorical probability distributions (sum `1.01`, negative prob)
/// - Typed open-sided bounds (`Unbounded`) and reversed/NaN intervals + support violations
/// - `i128` extremes (`i128::MIN`, `i128::MAX`, overflow, float/hex syntax) as exact decimal strings
/// - Equivalent representations (`1.0` across 8 forms, `0.1`, `-0.0` vs `+0.0`, `i128` leading zeros/signs)
pub fn execute_golden_scalar_corpus(sink: &mut dyn TraceSink) -> Result<ScalarIsaSnapshot, String> {
    let mut fixtures = Vec::new();
    let canon = SignedZeroPolicy::CanonicalizeToPlusZero;
    let strict_zero = SignedZeroPolicy::RejectNegativeZero;

    // 1. NaN payloads (quiet, negative quiet, signaling, negative signaling, custom payload, text).
    push_cross_refused(
        &mut fixtures,
        "nan_quiet_canonical",
        "nan",
        Some(make_raw_binary_f64(0x7ff8_0000_0000_0000)),
        &["f64:NaN", "f64:nan", "f64:qNaN", "f64:+nan"],
        canon,
        ScalarRule::NaN,
    )?;
    push_cross_refused(
        &mut fixtures,
        "nan_quiet_negative",
        "nan",
        Some(make_raw_binary_f64(0xfff8_0000_0000_0000)),
        &["f64:-NaN", "f64:-nan"],
        canon,
        ScalarRule::NaN,
    )?;
    push_cross_refused(
        &mut fixtures,
        "nan_signaling_pos",
        "nan",
        Some(make_raw_binary_f64(0x7ff0_0000_0000_0001)),
        &["f64:sNaN"],
        canon,
        ScalarRule::NaN,
    )?;
    push_cross_refused(
        &mut fixtures,
        "nan_signaling_neg",
        "nan",
        Some(make_raw_binary_f64(0xfff0_0000_0000_0001)),
        &["f64:-sNaN"],
        canon,
        ScalarRule::NaN,
    )?;
    push_cross_refused(
        &mut fixtures,
        "nan_custom_payload",
        "nan",
        Some(make_raw_binary_f64(0x7ff8_1234_5678_9abc)),
        &["f64:nan(0x1234)"],
        canon,
        ScalarRule::NaN,
    )?;

    // 2. +-Infinity (binary, text, decimal overflow, hex-float overflow).
    push_cross_refused(
        &mut fixtures,
        "inf_positive",
        "infinity",
        Some(make_raw_binary_f64(0x7ff0_0000_0000_0000)),
        &[
            "f64:inf",
            "f64:+inf",
            "f64:Infinity",
            "f64:1e309",
            "f64:0x1p+1024",
        ],
        canon,
        ScalarRule::Infinity,
    )?;
    push_cross_refused(
        &mut fixtures,
        "inf_negative",
        "infinity",
        Some(make_raw_binary_f64(0xfff0_0000_0000_0000)),
        &["f64:-inf", "f64:-Infinity", "f64:-1e309", "f64:-0x1p+1024"],
        canon,
        ScalarRule::Infinity,
    )?;

    // 3. Signed zero (-0.0): canonicalized to +0.0 digest OR refused when sign carries meaning.
    let d_plus_zero = push_cross_valid(
        &mut fixtures,
        "zero_plus_canonical",
        "signed_zero",
        make_raw_binary_f64(0x0000_0000_0000_0000),
        &[
            "f64:0",
            "f64:0.0",
            "f64:+0.0",
            "f64:0x0p+0",
            "f64:0x0.000p-1022",
        ],
        canon,
    )?;
    let d_neg_zero_canon = push_cross_valid(
        &mut fixtures,
        "zero_neg_canonicalized_to_plus_zero",
        "signed_zero",
        make_raw_binary_f64(0x8000_0000_0000_0000),
        &["f64:-0", "f64:-0.0", "f64:-0x0p+0", "f64:-0x0.0p-1022"],
        canon,
    )?;
    if d_plus_zero != d_neg_zero_canon {
        return Err("canonicalized -0.0 digest must equal +0.0 digest".to_string());
    }
    push_cross_refused(
        &mut fixtures,
        "zero_neg_rejected_when_sign_meaningful",
        "signed_zero",
        Some(make_raw_binary_f64(0x8000_0000_0000_0000)),
        &["f64:-0.0", "f64:-0x0p+0"],
        strict_zero,
        ScalarRule::SignedZero,
    )?;

    // 4. Subnormals (preserved, NO FTZ / DAZ!).
    let d_sub_min_pos = push_cross_valid(
        &mut fixtures,
        "subnormal_min_positive",
        "subnormal",
        make_raw_binary_f64(0x0000_0000_0000_0001),
        &["f64:0x0.0000000000001p-1022", "f64:0x1p-1074", "f64:5e-324"],
        canon,
    )?;
    if d_sub_min_pos == d_plus_zero {
        return Err("smallest positive subnormal was flushed to zero (FTZ violation)".to_string());
    }
    push_cross_valid(
        &mut fixtures,
        "subnormal_min_negative",
        "subnormal",
        make_raw_binary_f64(0x8000_0000_0000_0001),
        &[
            "f64:-0x0.0000000000001p-1022",
            "f64:-0x1p-1074",
            "f64:-5e-324",
        ],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "subnormal_mid_positive",
        "subnormal",
        make_raw_binary_f64(0x0004_0000_0000_0000),
        &["f64:0x0.4p-1022", "f64:0x1p-1024"],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "subnormal_max_positive",
        "subnormal",
        make_raw_binary_f64(0x000f_ffff_ffff_ffff),
        &["f64:0x0.fffffffffffffp-1022"],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "normal_min_positive",
        "subnormal",
        make_raw_binary_f64(0x0010_0000_0000_0000),
        &["f64:0x1p-1022", "f64:0x1.0000000000000p-1022"],
        canon,
    )?;

    // 5. Largest finite values (`f64::MAX`, `f64::MIN`).
    push_cross_valid(
        &mut fixtures,
        "finite_max_positive",
        "largest_finite",
        make_raw_binary_f64(f64::MAX.to_bits()),
        &["f64:0x1.fffffffffffffp+1023", "f64:1.7976931348623157e308"],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "finite_min_negative",
        "largest_finite",
        make_raw_binary_f64(f64::MIN.to_bits()),
        &[
            "f64:-0x1.fffffffffffffp+1023",
            "f64:-1.7976931348623157e308",
        ],
        canon,
    )?;

    // 6. Equivalent scalar representations -> ONE digest.
    push_cross_valid(
        &mut fixtures,
        "equiv_one_point_zero",
        "equivalent",
        make_raw_binary_f64(1.0_f64.to_bits()),
        &[
            "f64:1",
            "f64:1.0",
            "f64:+1.000",
            "f64:1e0",
            "f64:0x1p+0",
            "f64:0x1.0000000000000p+0",
            "f64:0x8p-3",
            "f64:0X10P-4",
        ],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "equiv_zero_point_one",
        "equivalent",
        make_raw_binary_f64(0.1_f64.to_bits()),
        &["f64:0.1", "f64:1e-1", "f64:0x1.999999999999ap-4"],
        canon,
    )?;

    // 7. Quantiles (valid ordered vs unordered, duplicate, non-monotonic, out-of-range, NaN).
    push_cross_valid(
        &mut fixtures,
        "quantiles_valid_ordered",
        "quantiles",
        make_raw_binary_quantiles(&[
            (1000, (-1.5_f64).to_bits()),
            (5000, 0.0_f64.to_bits()),
            (9000, 2.5_f64.to_bits()),
        ]),
        &[
            "quantiles:1000=-1.5,5000=-0.0,9000=2.5",
            "quantiles:1000=-0x1.8p+0,5000=0x0p+0,9000=0x1.4p+1",
        ],
        canon,
    )?;
    push_cross_refused(
        &mut fixtures,
        "quantiles_unordered_levels",
        "quantiles",
        Some(make_raw_binary_quantiles(&[
            (5000, 0.0_f64.to_bits()),
            (1000, 1.0_f64.to_bits()),
        ])),
        &["quantiles:5000=0.0,1000=1.0"],
        canon,
        ScalarRule::Order,
    )?;
    push_cross_refused(
        &mut fixtures,
        "quantiles_duplicate_levels",
        "quantiles",
        Some(make_raw_binary_quantiles(&[
            (5000, 0.0_f64.to_bits()),
            (5000, 1.0_f64.to_bits()),
        ])),
        &["quantiles:5000=0.0,5000=1.0"],
        canon,
        ScalarRule::Order,
    )?;
    push_cross_refused(
        &mut fixtures,
        "quantiles_non_monotonic_values",
        "quantiles",
        Some(make_raw_binary_quantiles(&[
            (1000, 5.0_f64.to_bits()),
            (5000, 2.0_f64.to_bits()),
        ])),
        &["quantiles:1000=5.0,5000=2.0"],
        canon,
        ScalarRule::Order,
    )?;
    push_cross_refused(
        &mut fixtures,
        "quantiles_level_out_of_range",
        "quantiles",
        Some(make_raw_binary_quantiles(&[(0, 1.0_f64.to_bits())])),
        &["quantiles:0=1.0", "quantiles:10000=1.0"],
        canon,
        ScalarRule::ImproperDistribution,
    )?;
    push_cross_refused(
        &mut fixtures,
        "quantiles_empty",
        "quantiles",
        Some(make_raw_binary_quantiles(&[])),
        &["quantiles:"],
        canon,
        ScalarRule::ImproperDistribution,
    )?;
    push_cross_refused(
        &mut fixtures,
        "quantiles_nan_value",
        "quantiles",
        Some(make_raw_binary_quantiles(&[(5000, 0x7ff8_0000_0000_0000)])),
        &["quantiles:5000=NaN"],
        canon,
        ScalarRule::NaN,
    )?;

    // 8. Categorical probability distributions (valid vs sum 1.01 vs negative prob).
    push_cross_valid(
        &mut fixtures,
        "categorical_valid",
        "distribution",
        make_raw_binary_categorical(&[0.25_f64.to_bits(), 0.75_f64.to_bits()]),
        &["categorical:0.25,0.75", "categorical:0x1p-2,0x1.8p-1"],
        canon,
    )?;
    push_cross_refused(
        &mut fixtures,
        "categorical_sum_1_01",
        "distribution",
        Some(make_raw_binary_categorical(&[
            0.51_f64.to_bits(),
            0.50_f64.to_bits(),
        ])),
        &["categorical:0.51,0.50"],
        canon,
        ScalarRule::ImproperDistribution,
    )?;
    push_cross_refused(
        &mut fixtures,
        "categorical_negative_prob",
        "distribution",
        Some(make_raw_binary_categorical(&[
            (-0.1_f64).to_bits(),
            1.1_f64.to_bits(),
        ])),
        &["categorical:-0.1,1.1"],
        canon,
        ScalarRule::ImproperDistribution,
    )?;

    // 9. Typed Bounds & Intervals (open-sided `Unbounded` vs reversed vs NaN).
    push_cross_valid(
        &mut fixtures,
        "interval_open_upper",
        "interval",
        make_raw_binary_interval(Some(0.0_f64.to_bits()), None, Some(9500)),
        &[
            "interval:0.0,unbounded;level=9500",
            "interval:-0.0,unbounded;level=9500",
        ],
        canon,
    )?;
    push_cross_refused(
        &mut fixtures,
        "interval_reversed",
        "interval",
        Some(make_raw_binary_interval(
            Some(10.0_f64.to_bits()),
            Some(5.0_f64.to_bits()),
            None,
        )),
        &["interval:10.0,5.0"],
        canon,
        ScalarRule::Order,
    )?;
    push_cross_refused(
        &mut fixtures,
        "interval_nan_bound",
        "interval",
        Some(make_raw_binary_interval(
            Some(0.0_f64.to_bits()),
            Some(0x7ff8_0000_0000_0000),
            None,
        )),
        &["interval:0.0,NaN"],
        canon,
        ScalarRule::NaN,
    )?;

    // 10. i128 extremes as exact decimal strings (MIN, MAX, equivalent zero/sign, overflow, bad syntax).
    push_cross_valid(
        &mut fixtures,
        "i128_max_extreme",
        "i128",
        make_raw_binary_i128(i128::MAX),
        &[
            "i128:170141183460469231731687303715884105727",
            "i128:+170141183460469231731687303715884105727",
            "i128:00170141183460469231731687303715884105727",
        ],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "i128_min_extreme",
        "i128",
        make_raw_binary_i128(i128::MIN),
        &["i128:-170141183460469231731687303715884105728"],
        canon,
    )?;
    push_cross_valid(
        &mut fixtures,
        "i128_zero_equivalent",
        "i128",
        make_raw_binary_i128(0),
        &["i128:0", "i128:+0", "i128:-0", "i128:00000"],
        canon,
    )?;
    push_cross_refused(
        &mut fixtures,
        "i128_overflow_pos",
        "i128",
        None,
        &["i128:170141183460469231731687303715884105728"],
        canon,
        ScalarRule::I128Format,
    )?;
    push_cross_refused(
        &mut fixtures,
        "i128_overflow_neg",
        "i128",
        None,
        &["i128:-170141183460469231731687303715884105729"],
        canon,
        ScalarRule::I128Format,
    )?;
    push_cross_refused(
        &mut fixtures,
        "i128_non_decimal_syntax",
        "i128",
        None,
        &["i128:1e10", "i128:42.0", "i128:0x2a"],
        canon,
        ScalarRule::I128Format,
    )?;

    // 11. Registered support check fixture (`248 Support`).
    let neg_count = CanonicalF64::from_f64(-1.0, canon, "support_neg_count")
        .map_err(|e| format!("unexpected: {e}"))?;
    let sup_err = SupportBounds::non_negative("decedent_count")
        .check(neg_count, "support_neg_count")
        .expect_err("negative count must refuse 248 Support");
    if sup_err.code() != 248 || sup_err.exit_code() != 3 || sup_err.rule != ScalarRule::Support {
        return Err(format!(
            "support fixture returned unexpected refusal: {sup_err}"
        ));
    }
    fixtures.push(ExecutedScalarFixture {
        id: "support_negative_count".to_string(),
        category: "support".to_string(),
        outcome: FixtureOutcome::Refused {
            code: 248,
            exit_code: 3,
            rule: ScalarRule::Support,
        },
    });

    let suite_digest = ScalarIsaSnapshot::compute_suite_digest(&fixtures);
    let host_isa = current_host_isa();

    sink.emit(LedgerTraceEvent {
        event: "scalar_golden_corpus_executed",
        world: WorldKind::Sim,
        cell: CellId::Claim,
        epoch: 0,
        seq: Some(fixtures.len() as u64),
        digest: Some(suite_digest),
        body: None,
        refusal_code: None,
        exit_code: None,
        detail: format!("host_isa={host_isa} fixtures={}", fixtures.len()),
    });

    Ok(ScalarIsaSnapshot {
        host_isa,
        rust_arch: std::env::consts::ARCH.to_string(),
        rust_os: std::env::consts::OS.to_string(),
        fixtures,
        suite_digest,
    })
}

// ============================================================================
// Bounded-Allocation Philox Fuzz Generator (`GATE-SCALAR-01` property clause)
// ============================================================================

/// Summary of a bounded-allocation decoder fuzz sweep (`GATE-SCALAR-01`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScalarFuzzReport {
    pub cases: u64,
    pub binary_accepted: u64,
    pub binary_refused_248: u64,
    pub text_accepted: u64,
    pub text_refused_248: u64,
    pub max_alloc_bytes: usize,
    pub peak_planned_bytes_observed: usize,
    pub allocation_cap_breaches: u64,
    pub roundtrip_mismatches: u64,
    pub unexpected_refusals: u64,
}

impl ScalarFuzzReport {
    /// Return `true` iff every fuzz invariant held cleanly.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.cases > 0
            && self.allocation_cap_breaches == 0
            && self.roundtrip_mismatches == 0
            && self.unexpected_refusals == 0
    }
}

/// Deterministic Philox4x32-10 bounded-allocation fuzz suite exercising both binary and text
/// `FMT-SCALAR-1` decoders, including adversarial `u32::MAX` length bombs, NaN/Inf bit patterns,
/// subnormals, random quantiles/categoricals, and oversized payloads.
pub fn run_scalar_decoder_fuzz(
    cases: u64,
    max_alloc_bytes: usize,
    sink: &mut dyn TraceSink,
) -> ScalarFuzzReport {
    let mut report = ScalarFuzzReport {
        cases,
        binary_accepted: 0,
        binary_refused_248: 0,
        text_accepted: 0,
        text_refused_248: 0,
        max_alloc_bytes,
        peak_planned_bytes_observed: 0,
        allocation_cap_breaches: 0,
        roundtrip_mismatches: 0,
        unexpected_refusals: 0,
    };

    for seed in 0..cases {
        let [w0, w1, w2, w3] =
            philox4x32_10([seed as u32, (seed >> 32) as u32, 0x5CA1, 1], [0x22, 0x01]);
        let policy = if (w0 & 1) == 0 {
            SignedZeroPolicy::CanonicalizeToPlusZero
        } else {
            SignedZeroPolicy::RejectNegativeZero
        };

        // 1. Construct adversarial or structured binary payload.
        let bin_buf: Vec<u8> = match w0 % 8 {
            // Adversarial u32::MAX length bomb (must refuse AllocationLimit BEFORE allocating!).
            0 => {
                let mut b = Vec::from(FMT_SCALAR_MAGIC);
                b.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
                b.push(if (w1 & 1) == 0 { 4 } else { 5 });
                b.extend_from_slice(&u32::MAX.to_le_bytes());
                b
            }
            // Random raw f64 bits (covers NaN payloads, infinities, -0.0, subnormals, normals).
            1 => {
                let bits = (u64::from(w1) << 32) | u64::from(w2);
                make_raw_binary_f64(bits)
            }
            // Targeted subnormal/exceptional exponent bits.
            2 => {
                let exp_choices: [u64; 6] = [0x000, 0x001, 0x3ff, 0x7fe, 0x7ff, 0x400];
                let exp = exp_choices[(w1 as usize) % exp_choices.len()];
                let sign = u64::from(w2 & 1) << 63;
                let frac = (u64::from(w2) << 20 | u64::from(w3)) & 0x000F_FFFF_FFFF_FFFF;
                make_raw_binary_f64(sign | (exp << 52) | frac)
            }
            // Random 2-element quantile pair.
            3 => {
                let q1 = (w1 % 10_500) as u16;
                let q2 = (w2 % 10_500) as u16;
                let v1 = (i64::from(w1 as i16) as f64) / 100.0;
                let v2 = (i64::from(w2 as i16) as f64) / 100.0;
                make_raw_binary_quantiles(&[(q1, v1.to_bits()), (q2, v2.to_bits())])
            }
            // Random i128.
            4 => {
                let v = (i128::from(w1) << 96)
                    | (i128::from(w2) << 64)
                    | (i128::from(w3) << 32)
                    | i128::from(w0);
                make_raw_binary_i128(v)
            }
            // Oversize buffer beyond `max_alloc_bytes` (only on sparse seeds so fuzz stays fast).
            5 if seed % 128 == 0 => vec![0x42u8; max_alloc_bytes + 1],
            // Random categorical 2-tuple.
            6 => {
                let p = f64::from(w1 % 1001) / 1000.0;
                let q = if (w2 & 1) == 0 { 1.0 - p } else { p };
                make_raw_binary_categorical(&[p.to_bits(), q.to_bits()])
            }
            // Arbitrary random byte soup.
            _ => {
                let len = (w1 % 32) as usize;
                let mut b = Vec::with_capacity(len);
                for j in 0..len {
                    let [r, _, _, _] = philox4x32_10([seed as u32, j as u32, 0xBEEF, 0], [1, 2]);
                    b.push((r & 0xFF) as u8);
                }
                b
            }
        };

        match ScalarValue::decode_binary_bounded(&bin_buf, policy, max_alloc_bytes, "fuzz.bin") {
            Ok((val, stats)) => {
                report.binary_accepted += 1;
                report.peak_planned_bytes_observed = report
                    .peak_planned_bytes_observed
                    .max(stats.peak_planned_bytes);
                if stats.peak_planned_bytes > max_alloc_bytes {
                    report.allocation_cap_breaches += 1;
                }
                // Cross-decoder round-trip invariant: binary -> canonical_text -> text decode -> identical digest!
                let ok_rt = val.canonical_digest().ok().and_then(|d1| {
                    let txt = val.to_canonical_text().ok()?;
                    let (v2, _) =
                        ScalarValue::decode_text_bounded(&txt, policy, max_alloc_bytes, "fuzz.rt")
                            .ok()?;
                    let d2 = v2.canonical_digest().ok()?;
                    Some(d1 == d2 && val == v2)
                });
                if ok_rt != Some(true) {
                    report.roundtrip_mismatches += 1;
                }
            }
            Err(e) => {
                if e.code() == 248 && e.exit_code() == 3 && !e.fix().is_empty() {
                    report.binary_refused_248 += 1;
                } else {
                    report.unexpected_refusals += 1;
                }
            }
        }

        // 2. Construct adversarial or structured text payload.
        let txt_payload: String = match w3 % 7 {
            0 => format!("f64:0x1.{:x}p{:+}", w1, (w2 as i32 % 2500) - 1250),
            1 => format!(
                "f64:0x0.{:013x}p-1022",
                u64::from(w1) & 0x000F_FFFF_FFFF_FFFF
            ),
            2 => format!(
                "i128:{}{}",
                if (w1 & 1) == 0 { "-" } else { "" },
                u128::from(w1) * u128::from(w2)
            ),
            3 => "i128:9999999999999999999999999999999999999999999".to_string(),
            4 => format!(
                "quantiles:{}={},{}={}",
                w1 % 10_000,
                w2 as i16,
                w3 % 10_000,
                w0 as i16
            ),
            5 => "f64:NaN".to_string(),
            _ => format!(
                "categorical:{},{}",
                f64::from(w1 % 100) / 100.0,
                f64::from(100 - (w1 % 100)) / 100.0
            ),
        };

        match ScalarValue::decode_text_bounded(&txt_payload, policy, max_alloc_bytes, "fuzz.txt") {
            Ok((val, stats)) => {
                report.text_accepted += 1;
                report.peak_planned_bytes_observed = report
                    .peak_planned_bytes_observed
                    .max(stats.peak_planned_bytes);
                if stats.peak_planned_bytes > max_alloc_bytes {
                    report.allocation_cap_breaches += 1;
                }
                let ok_rt = val.canonical_digest().ok().and_then(|d1| {
                    let bin = val.to_canonical_binary().ok()?;
                    let (v2, _) = ScalarValue::decode_binary_bounded(
                        &bin,
                        policy,
                        max_alloc_bytes,
                        "fuzz.rt",
                    )
                    .ok()?;
                    let d2 = v2.canonical_digest().ok()?;
                    Some(d1 == d2 && val == v2)
                });
                if ok_rt != Some(true) {
                    report.roundtrip_mismatches += 1;
                }
            }
            Err(e) => {
                if e.code() == 248 && e.exit_code() == 3 && !e.fix().is_empty() {
                    report.text_refused_248 += 1;
                } else {
                    report.unexpected_refusals += 1;
                }
            }
        }
    }

    sink.emit(LedgerTraceEvent {
        event: "scalar_decoder_fuzz_completed",
        world: WorldKind::Sim,
        cell: CellId::Claim,
        epoch: 0,
        seq: Some(cases),
        digest: None,
        body: None,
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "cases={cases} bin_ok={} bin_248={} txt_ok={} txt_248={} peak_alloc={} cap={max_alloc_bytes} breaches={}",
            report.binary_accepted,
            report.binary_refused_248,
            report.text_accepted,
            report.text_refused_248,
            report.peak_planned_bytes_observed,
            report.allocation_cap_breaches
        ),
    });

    report
}

// ============================================================================
// GATE-SCALAR-01 Cross-ISA & OPEN-DET-2 Evaluator
// ============================================================================

/// Cross-ISA equality status under `GATE-SCALAR-01` and `OPEN-DET-2`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CrossIsaStatus {
    /// Only one ISA is listed in `kernels.toml`: cross-ISA equality records its absence and
    /// selects `DeterministicPerIsa` (`OPEN-DET-2`); every other clause still blocks!
    SingleIsaAbsent {
        listed_isa: String,
        selected_class: DeterminismClass,
    },
    /// Two or more ISAs are listed and every fixture digest & refusal matches bit-for-bit across
    /// all of them -> `BitwisePortable`!
    VerifiedEqual {
        isas: Vec<String>,
        suite_digest: Digest32,
        selected_class: DeterminismClass,
    },
    /// Cross-ISA mismatch detected between two listed ISAs -> gate FAILS!
    Diverged {
        left_isa: String,
        right_isa: String,
        detail: String,
    },
}

/// Complete `GATE-SCALAR-01` evaluation report covering both 1-ISA (`OPEN-DET-2`) and 2-ISA modes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateScalar01Report {
    pub passed: bool,
    pub selected_class: DeterminismClass,
    pub cross_isa_status: CrossIsaStatus,
    pub blocking_failures: Vec<String>,
    pub suite_digest: Option<Digest32>,
}

/// Evaluate `GATE-SCALAR-01` against a configured list of `isas` (from `registries/kernels.toml`
/// `[host].isas` or a test config), independently-executed per-ISA golden snapshots, the bounded
/// fuzz report, and `nan_bound_never_reaches_met`.
pub fn evaluate_gate_scalar_01(
    listed_isas: &[String],
    snapshots: &BTreeMap<String, ScalarIsaSnapshot>,
    fuzz: &ScalarFuzzReport,
    nan_bound_passed: bool,
    sink: &mut dyn TraceSink,
) -> GateScalar01Report {
    let mut blocking_failures = Vec::new();

    if listed_isas.is_empty() {
        blocking_failures.push("registries/kernels.toml [host].isas cannot be empty".to_string());
    }
    if !nan_bound_passed {
        blocking_failures.push("nan_bound_never_reaches_met clause failed".to_string());
    }
    if !fuzz.passed() {
        blocking_failures.push(format!(
            "bounded-allocation fuzz clause failed: breaches={} roundtrip_mismatches={} unexpected_refusals={}",
            fuzz.allocation_cap_breaches, fuzz.roundtrip_mismatches, fuzz.unexpected_refusals
        ));
    }

    // Verify every listed ISA has a valid snapshot with matching host_isa and verified suite_digest.
    let mut loaded: Vec<&ScalarIsaSnapshot> = Vec::new();
    for isa in listed_isas {
        match snapshots.get(isa) {
            None => blocking_failures.push(format!(
                "missing real golden snapshot for listed ISA `{isa}`"
            )),
            Some(snap) => {
                if snap.host_isa != *isa {
                    blocking_failures.push(format!(
                        "snapshot host_isa `{}` does not match listed ISA `{isa}`",
                        snap.host_isa
                    ));
                }
                let recomputed = ScalarIsaSnapshot::compute_suite_digest(&snap.fixtures);
                if recomputed != snap.suite_digest {
                    blocking_failures.push(format!(
                        "snapshot `{isa}` suite_digest tampered: stored={} recomputed={recomputed}",
                        snap.suite_digest
                    ));
                }
                if snap.fixtures.is_empty() {
                    blocking_failures.push(format!("snapshot `{isa}` has zero fixtures"));
                }
                loaded.push(snap);
            }
        }
    }

    let (cross_isa_status, selected_class, suite_digest) = if listed_isas.len() == 1 {
        let isa = listed_isas[0].clone();
        let digest = loaded.first().map(|s| s.suite_digest);
        (
            CrossIsaStatus::SingleIsaAbsent {
                listed_isa: isa,
                selected_class: DeterminismClass::DeterministicPerIsa,
            },
            DeterminismClass::DeterministicPerIsa,
            digest,
        )
    } else if loaded.len() >= 2 && loaded.len() == listed_isas.len() {
        let first = loaded[0];
        let mut diverged: Option<(String, String, String)> = None;
        for other in &loaded[1..] {
            if other.suite_digest != first.suite_digest {
                // Find the exact first diverging fixture for crisp diagnostics.
                let mut detail = format!(
                    "suite_digest {} != {}",
                    first.suite_digest, other.suite_digest
                );
                for (a, b) in first.fixtures.iter().zip(other.fixtures.iter()) {
                    if a != b {
                        detail = format!(
                            "fixture `{}` diverged: {}={:?} vs {}={:?}",
                            a.id, first.host_isa, a.outcome, other.host_isa, b.outcome
                        );
                        break;
                    }
                }
                diverged = Some((first.host_isa.clone(), other.host_isa.clone(), detail));
                break;
            }
        }
        if let Some((l, r, detail)) = diverged {
            blocking_failures.push(format!("cross-ISA divergence ({l} vs {r}): {detail}"));
            (
                CrossIsaStatus::Diverged {
                    left_isa: l,
                    right_isa: r,
                    detail,
                },
                DeterminismClass::DeterministicPerIsa,
                Some(first.suite_digest),
            )
        } else {
            (
                CrossIsaStatus::VerifiedEqual {
                    isas: listed_isas.to_vec(),
                    suite_digest: first.suite_digest,
                    selected_class: DeterminismClass::BitwisePortable,
                },
                DeterminismClass::BitwisePortable,
                Some(first.suite_digest),
            )
        }
    } else {
        (
            CrossIsaStatus::Diverged {
                left_isa: listed_isas.first().cloned().unwrap_or_default(),
                right_isa: listed_isas.get(1).cloned().unwrap_or_default(),
                detail: "incomplete per-ISA snapshot set".to_string(),
            },
            DeterminismClass::DeterministicPerIsa,
            loaded.first().map(|s| s.suite_digest),
        )
    };

    let passed = blocking_failures.is_empty();
    sink.emit(LedgerTraceEvent {
        event: "gate_scalar_01_evaluated",
        world: WorldKind::Sim,
        cell: CellId::Claim,
        epoch: 0,
        seq: Some(listed_isas.len() as u64),
        digest: suite_digest,
        body: None,
        refusal_code: if passed { None } else { Some(248) },
        exit_code: if passed { Some(0) } else { Some(3) },
        detail: format!(
            "passed={passed} class={selected_class:?} cross_isa={cross_isa_status:?} failures={}",
            blocking_failures.len()
        ),
    });

    GateScalar01Report {
        passed,
        selected_class,
        cross_isa_status,
        blocking_failures,
        suite_digest,
    }
}

/// Extract `[host].isas` from `registries/kernels.toml` text.
pub fn parse_kernels_toml_host_isas(kernels_toml: &str) -> Result<Vec<String>, String> {
    let mut in_host = false;
    for raw_line in kernels_toml.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_host = line == "[host]";
            continue;
        }
        if in_host && let Some(rest) = line.strip_prefix("isas") {
            let Some((_, val)) = rest.split_once('=') else {
                continue;
            };
            let trimmed = val.trim();
            let inner = trimmed
                .strip_prefix('[')
                .and_then(|s| s.strip_suffix(']'))
                .ok_or_else(|| format!("malformed [host].isas array: `{trimmed}`"))?;
            let mut isas = Vec::new();
            for item in inner.split(',') {
                let tok = item.trim();
                if tok.is_empty() {
                    continue;
                }
                let s = tok
                    .strip_prefix('"')
                    .and_then(|x| x.strip_suffix('"'))
                    .ok_or_else(|| format!("non-string entry in [host].isas: `{tok}`"))?;
                isas.push(s.to_string());
            }
            return Ok(isas);
        }
    }
    Err("missing [host].isas in registries/kernels.toml".to_string())
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::scalar`, BD-220)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{NoopTraceSink, VecTraceSink};
    use fdcare_claim::measurand::{Bound as ClaimBound, IntervalKind, Representation};
    use fdcare_core::money::{Rounding, RoundingRule};
    use fdcare_core::units::{ExactQty, UnitRef};

    #[test]
    fn nan_bound_never_reaches_met() {
        // ADR-LEDGER-09: a naive `if observed > limit { NotMet } else { Met }` turns NaN into Met!
        let nan_payloads: [u64; 5] = [
            0x7ff8_0000_0000_0000, // quiet canonical NaN
            0xfff8_0000_0000_0000, // negative quiet NaN
            0x7ff0_0000_0000_0001, // signaling NaN
            0xfff0_0000_0000_0001, // negative signaling NaN
            0x7ff8_dead_beef_cafe, // custom payload NaN
        ];

        let cat = RefusalCatalog::embedded_m0();
        for bits in nan_payloads {
            let nan = f64::from_bits(bits);
            // Sanity check: raw IEEE comparison with NaN is unordered (neither `>` nor `<=` holds).
            assert_eq!(nan.partial_cmp(&40.0), None);

            let err_obs = evaluate_upper_bound(nan, 40.0, "cooler.temp_f")
                .expect_err("NaN observed must NEVER reach Met");
            assert_eq!(err_obs.code(), 248);
            assert_eq!(err_obs.exit_code(), 3);
            assert_eq!(err_obs.rule, ScalarRule::NaN);
            assert!(err_obs.fix().contains("cooler.temp_f"));
            let raised = err_obs.to_refusal(cat).expect("raise 248 in catalog");
            assert_eq!(raised.code().as_u16(), 248);
            assert_eq!(raised.exit().as_u8(), 3);

            let err_lim = evaluate_upper_bound(38.0, nan, "cooler.limit_f")
                .expect_err("NaN limit must NEVER reach Met");
            assert_eq!(err_lim.code(), 248);
            assert_eq!(err_lim.rule, ScalarRule::NaN);

            let err_iv = evaluate_interval_bound(nan, Some(34.0), Some(40.0), "cooler.band")
                .expect_err("NaN interval bound must NEVER reach Met");
            assert_eq!(err_iv.code(), 248);
            assert_eq!(err_iv.rule, ScalarRule::NaN);

            // Cross-check K-layer `fdcare-claim::Representation` and S0 `fdcare-core::units::ExactQty`
            // also refuse NaN bounds cleanly.
            let bad_repr = Representation::Interval {
                lo: ClaimBound::Finite(34.0),
                hi: ClaimBound::Finite(nan),
                kind: IntervalKind::Enclosure,
            };
            assert!(bad_repr.validate_fmt_scalar_1().is_err());
            let unit_c = UnitRef::new("degC", 1).expect("unit");
            let rounding = Rounding::new(RoundingRule::HalfEven, 2, "scalar.nan_check")
                .expect("valid rounding");
            assert!(ExactQty::from_f64_with_rounding(nan, unit_c, &rounding).is_err());
        }

        // Also check ±infinity and reversed interval bounds never reach Met.
        assert_eq!(
            evaluate_upper_bound(f64::INFINITY, 40.0, "cooler.temp_f")
                .expect_err("+inf must refuse 248")
                .rule,
            ScalarRule::Infinity
        );
        assert_eq!(
            evaluate_interval_bound(37.0, Some(45.0), Some(35.0), "cooler.band")
                .expect_err("reversed bound must refuse 248")
                .rule,
            ScalarRule::Order
        );

        // Positive controls: finite in-bound reaches Met, out-of-bound reaches NotMet.
        assert_eq!(
            evaluate_upper_bound(38.0, 40.0, "cooler.temp_f").expect("valid"),
            BoundCheckOutcome::Met
        );
        assert_eq!(
            evaluate_upper_bound(42.0, 40.0, "cooler.temp_f").expect("valid"),
            BoundCheckOutcome::NotMet
        );
    }

    #[test]
    fn golden_corpus_executes_cleanly_and_subnormals_are_preserved_bit_for_bit() {
        let mut sink = VecTraceSink::new();
        let snap = execute_golden_scalar_corpus(&mut sink).expect("golden corpus");
        assert!(snap.fixtures.len() >= 25);
        assert!(!sink.events.is_empty());

        // Verify TOML round-trip preserves every fixture and suite_digest identically.
        let toml = snap.to_golden_toml();
        let parsed = ScalarIsaSnapshot::from_golden_toml(&toml).expect("parse golden toml");
        assert_eq!(parsed, snap);

        // Explicitly verify subnormal bits survive hex-float text round-trip with zero FTZ/DAZ.
        for sub_bits in [
            0x0000_0000_0000_0001_u64,
            0x8000_0000_0000_0001_u64,
            0x0000_0000_0000_0002_u64,
            0x0008_0000_0000_0000_u64,
            0x000f_ffff_ffff_ffff_u64,
            0x800f_ffff_ffff_ffff_u64,
        ] {
            let c = CanonicalF64::from_bits(
                sub_bits,
                SignedZeroPolicy::CanonicalizeToPlusZero,
                "subnormal",
            )
            .expect("valid subnormal");
            assert!(c.is_subnormal());
            let hex = c.to_canonical_hex();
            let parsed =
                parse_text_f64(&hex, SignedZeroPolicy::CanonicalizeToPlusZero, "subnormal")
                    .expect("parse hex subnormal");
            assert_eq!(
                parsed.to_bits(),
                sub_bits,
                "subnormal bits 0x{sub_bits:016x} must round-trip losslessly via `{hex}`"
            );
        }

        // Exact IEEE 754 round-to-nearest-ties-to-even edge cases in pure-Rust hex-float parser:
        let canon = SignedZeroPolicy::CanonicalizeToPlusZero;
        assert_eq!(
            parse_text_f64("0x0p+9999999", canon, "zero_big_exp")
                .expect("zero with huge exp")
                .to_bits(),
            0
        );
        assert_eq!(
            parse_text_f64("0xZZZp+9999999", canon, "bad_hex_big_exp")
                .expect_err("bad hex must report WireFormat, not Infinity")
                .rule,
            ScalarRule::WireFormat
        );
        assert_eq!(
            parse_text_f64("0x1p-1075", canon, "sub_half_even")
                .expect("ties to even zero")
                .to_bits(),
            0
        );
        assert_eq!(
            parse_text_f64("0x1.0000000000001p-1075", canon, "sub_above_half")
                .expect("rounds up to 2^-1074")
                .to_bits(),
            0x0000_0000_0000_0001
        );
        assert_eq!(
            parse_text_f64("0x1.fffffffffffff8p-1023", canon, "sub_to_normal")
                .expect("rounds up from max subnormal to min normal 2^-1022")
                .to_bits(),
            0x0010_0000_0000_0000
        );
    }

    #[test]
    fn bounded_allocation_fuzz_enforces_allocation_cap_and_roundtrip_property() {
        let mut sink = NoopTraceSink;
        let report = run_scalar_decoder_fuzz(2_500, MAX_SCALAR_ALLOC_BYTES, &mut sink);
        assert!(report.passed(), "fuzz failed: {report:?}");
        assert!(report.binary_accepted > 0);
        assert!(report.binary_refused_248 > 0);
        assert!(report.text_accepted > 0);
        assert!(report.text_refused_248 > 0);
        assert!(report.peak_planned_bytes_observed <= MAX_SCALAR_ALLOC_BYTES);

        // Explicit length-bomb test: header declares u32::MAX elements -> refused BEFORE alloc!
        let mut bomb = Vec::from(FMT_SCALAR_MAGIC);
        bomb.extend_from_slice(&FMT_SCALAR_VERSION.to_le_bytes());
        bomb.push(4); // Quantiles
        bomb.extend_from_slice(&u32::MAX.to_le_bytes());
        let err = ScalarValue::decode_binary_bounded(
            &bomb,
            SignedZeroPolicy::CanonicalizeToPlusZero,
            1024,
            "bomb",
        )
        .expect_err("length bomb must refuse 248 AllocationLimit");
        assert_eq!(err.code(), 248);
        assert_eq!(err.exit_code(), 3);
        assert_eq!(err.rule, ScalarRule::AllocationLimit);
    }

    #[test]
    fn open_det_2_single_isa_selects_deterministic_per_isa_while_other_clauses_block() {
        let mut sink = VecTraceSink::new();
        let snap = execute_golden_scalar_corpus(&mut sink).expect("corpus");
        let fuzz = run_scalar_decoder_fuzz(256, MAX_SCALAR_ALLOC_BYTES, &mut sink);

        let mut map = BTreeMap::new();
        map.insert(snap.host_isa.clone(), snap.clone());

        // Config A: 1 ISA listed -> cross-ISA records absence & selects DeterministicPerIsa, passes!
        let rep_one = evaluate_gate_scalar_01(
            std::slice::from_ref(&snap.host_isa),
            &map,
            &fuzz,
            true,
            &mut sink,
        );
        assert!(rep_one.passed);
        assert_eq!(
            rep_one.selected_class,
            DeterminismClass::DeterministicPerIsa
        );
        assert!(matches!(
            rep_one.cross_isa_status,
            CrossIsaStatus::SingleIsaAbsent { .. }
        ));

        // Even with 1 ISA listed, other clauses STILL BLOCK!
        let rep_nan_fail = evaluate_gate_scalar_01(
            std::slice::from_ref(&snap.host_isa),
            &map,
            &fuzz,
            false,
            &mut sink,
        );
        assert!(!rep_nan_fail.passed);

        let mut bad_fuzz = fuzz.clone();
        bad_fuzz.allocation_cap_breaches = 1;
        let rep_fuzz_fail = evaluate_gate_scalar_01(
            std::slice::from_ref(&snap.host_isa),
            &map,
            &bad_fuzz,
            true,
            &mut sink,
        );
        assert!(!rep_fuzz_fail.passed);

        // Config B: 2 ISAs listed with matching snapshots -> VerifiedEqual & BitwisePortable!
        let other_isa = if snap.host_isa == "aarch64-darwin" {
            "x86_64-linux".to_string()
        } else {
            "aarch64-darwin".to_string()
        };
        let mut other_snap = snap.clone();
        other_snap.host_isa = other_isa.clone();
        map.insert(other_isa.clone(), other_snap.clone());
        let rep_two = evaluate_gate_scalar_01(
            &[snap.host_isa.clone(), other_isa.clone()],
            &map,
            &fuzz,
            true,
            &mut sink,
        );
        assert!(rep_two.passed);
        assert_eq!(rep_two.selected_class, DeterminismClass::BitwisePortable);
        assert!(matches!(
            rep_two.cross_isa_status,
            CrossIsaStatus::VerifiedEqual { .. }
        ));

        // Planted cross-ISA divergence (1 fixture altered on second ISA) -> FAILS gate!
        let mut div_snap = other_snap;
        div_snap.fixtures[0].outcome = FixtureOutcome::Refused {
            code: 248,
            exit_code: 3,
            rule: ScalarRule::Infinity,
        };
        div_snap.suite_digest = ScalarIsaSnapshot::compute_suite_digest(&div_snap.fixtures);
        map.insert(other_isa.clone(), div_snap);
        let rep_div =
            evaluate_gate_scalar_01(&[snap.host_isa, other_isa], &map, &fuzz, true, &mut sink);
        assert!(!rep_div.passed);
        assert!(matches!(
            rep_div.cross_isa_status,
            CrossIsaStatus::Diverged { .. }
        ));
    }

    #[test]
    fn celsius_physical_support_derives_exact_kelvin_offset_and_rejects_below_absolute_zero() {
        let sup = SupportBounds::celsius_physical();
        let abs_zero = CanonicalF64::from_f64(
            -5463.0 / 20.0,
            SignedZeroPolicy::CanonicalizeToPlusZero,
            "temp_c",
        )
        .expect("absolute zero is finite");
        assert!(sup.check(abs_zero, "temp_c").is_ok());
        let below = CanonicalF64::from_f64(
            -5464.0 / 20.0,
            SignedZeroPolicy::CanonicalizeToPlusZero,
            "temp_c",
        )
        .expect("below absolute zero is finite");
        let err = sup
            .check(below, "temp_c")
            .expect_err("temperature below -5463/20 C MUST refuse 248");
        assert_eq!(err.code(), 248);
    }
}
