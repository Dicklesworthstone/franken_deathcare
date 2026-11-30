//! Registered scoring domain, unclipped proper event/count scorers, clipping counterexample
//! witness, Appendix D.16 byte-identical renderer, and suppression/selection wording guards
//! (plan §10.6–§10.8, App. D.16; `BD-219`, `GATE-SCORE-01`).
//!
//! # Layer Law (`S1`) & Arithmetic Discipline
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), `std`-only, zero `serde`, zero `asupersync`,
//! **zero floating-point arithmetic** (`Exact` / `BitwisePortable` integer, `i128` fixed-point,
//! and `ExactRational` arithmetic exclusively).
//!
//! # Hard Program Rules Enforced Here
//!
//! - **Registered domain before resolution (`GATE-SCORE-01`, `FDCARE-REF-228`):**
//!   `ScoringRule::Log { min_mass }` restricts the admissible simplex at registration time
//!   BEFORE resolution. Any admissible outcome mass `< min_mass` (for binary forecasts, either
//!   `p` or `1 - p`; for multi-outcome forecasts, any admissible outcome) refuses `228`
//!   (`ScoreOutsideLossSpan`, exit `3`) before resolution.
//! - **No clip after resolution:** Once a registered forecast resolves against an observed
//!   outcome `o`, its score is strictly `-ln q(o)` on the registered mass `q(o)` of the observed
//!   outcome (never the event probability when `o != event`, and never clamped, clipped, or
//!   saturated after resolution). [`ResolvedScore`] has private fields and exposes zero `clamp`,
//!   `clip`, or `saturate` methods; [`verify_unclipped_post_resolution`] refuses any post-resolution
//!   alteration with `228`.
//! - **Selection & suppression honesty (`ADR-FCST-10`, `FDCARE-REF-229`):** Whenever any cohort
//!   slot is void/suppressed, worst-case all-county bounds and the mandatory
//!   `"on eligible public cells"` qualification persist — even when every author shares the exact
//!   same void mask.
//!
//! # Positive Control & Sealed `ResolvedScore` Compile-Fail Doctests
//!
//! Positive control (valid registration + unclipped resolution + unchanged pass-through):
//! ```
//! use fdcare_core::ids::ForecastId;
//! use fdcare_ledger::forecast::Ratio;
//! use fdcare_ledger::score::{
//!     AdmissibleDomain, NoopScoreTraceSink, RegisteredEventForecast, score_registered_event,
//!     verify_unclipped_post_resolution,
//! };
//!
//! let domain = AdmissibleDomain::event_log(2, Ratio::new(1, 100).unwrap()).unwrap();
//! let mut sink = NoopScoreTraceSink;
//! let reg = RegisteredEventForecast::register(
//!     ForecastId::mint("fcst-0001").unwrap(),
//!     vec![250_000, 750_000],
//!     domain,
//!     &mut sink,
//! ).unwrap();
//! let resolved = score_registered_event(&reg, 1, &mut sink).unwrap();
//! assert_eq!(resolved.registered_mass_ppm(), 750_000);
//! let receipt = verify_unclipped_post_resolution(
//!     &reg,
//!     &resolved,
//!     resolved.raw_score_nanos(),
//!     &mut sink,
//! ).unwrap();
//! assert_eq!(receipt.score_nanos, resolved.raw_score_nanos());
//! ```
//!
//! `ResolvedScore` fields are sealed and cannot be mutated or forged (`E0451`):
//! ```compile_fail,E0451
//! use fdcare_ledger::score::ResolvedScore;
//! fn forge_resolved(template: ResolvedScore) -> ResolvedScore {
//!     ResolvedScore { raw_score_nanos: 0, ..template }
//! }
//! ```
//!
//! `ResolvedScore` exposes no `.clamp(...)` method (`E0599`):
//! ```compile_fail,E0599
//! use fdcare_ledger::score::ResolvedScore;
//! fn post_clip(r: ResolvedScore) -> i128 {
//!     r.clamp(0, 1_000_000_000)
//! }
//! ```
//!
//! `RegisteredEventForecast` cannot be constructed via struct literal bypassing `min_mass` (`E0451`):
//! ```compile_fail,E0451
//! use fdcare_ledger::score::RegisteredEventForecast;
//! fn bypass_domain(template: RegisteredEventForecast) -> RegisteredEventForecast {
//!     RegisteredEventForecast { probs_ppm: vec![0, 1_000_000], ..template }
//! }
//! ```

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use fdcare_core::ids::{Digest32, ForecastId};
use fdcare_core::refusal::{
    Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
};
use fdcare_core::units::ExactRational;

use crate::forecast::{LossSpan, PPM_SCALE, Ratio, validate_skill_claim_wording};

// ============================================================================
// Exact Fixed-Point Constants (Zero Floats Anywhere)
// ============================================================================

/// Nanonat fixed-point scale (`10^9` = 9 decimal digits of precision).
pub const NANO_SCALE: i128 = 1_000_000_000;

/// Femtonat internal working scale (`10^15` = 15 decimal digits; max error < 3e-14).
const FEMTO_SCALE: i128 = 1_000_000_000_000_000;

/// `round(ln(2) * 10^15)` = `693_147_180_559_945` (`ln(2) = 0.693147180559945309...`).
const LN2_FEMTO: i128 = 693_147_180_559_945;

/// Canonical BLAKE3 domain tag for registered event forecasts (`GATE-SCORE-01`).
const REGISTERED_FORECAST_DOMAIN: &[u8] = b"fdcare.score.registered-event/v1\0";

/// Canonical BLAKE3 domain tag for resolved unclipped scores (`GATE-SCORE-01`).
const RESOLVED_SCORE_DOMAIN: &[u8] = b"fdcare.score.resolved/v1\0";

// ============================================================================
// Structured Non-PII Trace Sink (`INV-P10`)
// ============================================================================

/// Non-PII structured decision trace emitted by `fdcare-ledger::score`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScoreTraceEvent {
    pub event: &'static str,
    pub subject: String,
    pub digest: Digest32,
    pub refusal_code: Option<u16>,
    pub detail: String,
}

impl ScoreTraceEvent {
    /// Render one deterministic single-line JSONL record (zero personal data).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"subject\":\"");
        push_json_escaped(&mut out, &self.subject);
        out.push_str("\",\"digest\":\"");
        out.push_str(&self.digest.to_hex());
        out.push_str("\",\"refusal_code\":");
        match self.refusal_code {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Sink for scoring decisions (zero I/O in S1 kernel).
pub trait ScoreTraceSink {
    fn emit(&mut self, event: ScoreTraceEvent);
}

/// No-op score trace sink.
#[derive(Default)]
pub struct NoopScoreTraceSink;

impl ScoreTraceSink for NoopScoreTraceSink {
    fn emit(&mut self, _event: ScoreTraceEvent) {}
}

/// In-memory collecting score trace sink for tests and JSONL emission.
#[derive(Default, Clone, Debug)]
pub struct VecScoreTraceSink {
    pub events: Vec<ScoreTraceEvent>,
}

impl VecScoreTraceSink {
    #[must_use]
    pub const fn new() -> Self {
        Self { events: Vec::new() }
    }

    #[must_use]
    pub fn to_jsonl(&self) -> String {
        self.events
            .iter()
            .map(ScoreTraceEvent::to_jsonl)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl ScoreTraceSink for VecScoreTraceSink {
    fn emit(&mut self, event: ScoreTraceEvent) {
        self.events.push(event);
    }
}

fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
}

// ============================================================================
// Typed Scoring Refusals (`228`, `229`, `248`, exit `3`)
// ============================================================================

/// Typed refusal emitted by `fdcare-ledger::score`, matching `registries/refusals.toml` verbatim.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ScoreRefusal {
    /// `FDCARE-REF-228` (`ScoreOutsideLossSpan`, family `FCST`, exit `3`, §10.7).
    ScoreOutsideLossSpan { field: String, detail: String },
    /// `FDCARE-REF-229` (`SkillClaimWording`, family `FCST`, exit `3`, §10.7).
    SkillClaimWording { detail: String },
    /// `FDCARE-REF-248` (`NonCanonicalScalar`, family `FCST`/`LEDGER`, exit `3`).
    NonCanonicalScalar { field: String, detail: String },
}

impl ScoreRefusal {
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::ScoreOutsideLossSpan { .. } => 228,
            Self::SkillClaimWording { .. } => 229,
            Self::NonCanonicalScalar { .. } => 248,
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }

    /// Resolve the canonical catalog [`Refusal`] backed by `RefusalCatalog::embedded_m0()`.
    #[must_use]
    pub fn to_catalog_refusal(&self) -> Option<Refusal> {
        let code = RefusalCode::new(self.code())?;
        let ctx = RaiseContext::new(
            self.to_string(),
            Locator::resource("scoring_domain", "fdcare-ledger::score"),
            RefusalBasis::EpistemicRule {
                rule: "BD-219-scoring-domain".to_owned(),
            },
        );
        RefusalCatalog::embedded_m0().raise(code, ctx).ok()
    }
}

impl fmt::Display for ScoreRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{} (exit {}): ", self.code(), self.exit_code())?;
        match self {
            Self::ScoreOutsideLossSpan { field, detail } => {
                write!(f, "ScoreOutsideLossSpan ({field}): {detail}")
            }
            Self::SkillClaimWording { detail } => {
                write!(f, "SkillClaimWording: {detail}")
            }
            Self::NonCanonicalScalar { field, detail } => {
                write!(f, "NonCanonicalScalar ({field}): {detail}")
            }
        }
    }
}

impl Error for ScoreRefusal {}

// ============================================================================
// Pure `i128` Fixed-Point Arithmetic Helpers (Zero Floats!)
// ============================================================================

/// Round `num / den` (`den > 0`) to nearest integer, half away from zero, in pure `i128`.
#[must_use]
pub fn div_round_nearest_i128(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    let half = den / 2;
    if num >= 0 {
        (num + half) / den
    } else {
        (num - half) / den
    }
}

/// Compute `-ln(num / den) = ln(den / num)` scaled by `10^15` (femtonats) using pure `i128`
/// range reduction to `[2/3, 4/3)` and odd-power atanh series (`|t| <= 1/5`, 13 terms, error
/// `< 3e-14`, zero floating point).
///
/// Refuses `228 ScoreOutsideLossSpan` if `num == 0`, `den == 0`, or `num > den`.
pub fn neg_ln_femto(num: u128, den: u128) -> Result<i128, ScoreRefusal> {
    if den == 0 || num == 0 || num > den {
        return Err(ScoreRefusal::ScoreOutsideLossSpan {
            field: "probability".to_owned(),
            detail: format!("log score requires 0 < num <= den, got {num}/{den}"),
        });
    }
    if num == den {
        return Ok(0);
    }

    // Range-reduce r = a / b = den / num by powers of 2 until 2/3 <= a / b < 4/3.
    let a = den;
    let mut b = num;
    let mut k: i128 = 0;
    while 3_u128.checked_mul(a).is_some_and(|lhs| {
        4_u128
            .checked_mul(b)
            .is_some_and(|rhs| lhs >= rhs)
    }) {
        b = b.checked_shl(1).ok_or_else(|| ScoreRefusal::ScoreOutsideLossSpan {
            field: "probability".to_owned(),
            detail: format!("probability {num}/{den} underflowed range reduction"),
        })?;
        k += 1;
    }

    let a_i = i128::try_from(a).map_err(|_| ScoreRefusal::NonCanonicalScalar {
        field: "probability.den".to_owned(),
        detail: "denominator exceeds i128".to_owned(),
    })?;
    let b_i = i128::try_from(b).map_err(|_| ScoreRefusal::NonCanonicalScalar {
        field: "probability.num".to_owned(),
        detail: "numerator exceeds i128".to_owned(),
    })?;

    // t = (a - b) / (a + b), |t| <= 1/5.
    let diff = a_i - b_i;
    let sum = a_i + b_i;
    let t_num = diff.checked_mul(FEMTO_SCALE).ok_or_else(|| {
        ScoreRefusal::NonCanonicalScalar {
            field: "probability".to_owned(),
            detail: "overflow scaling atanh numerator".to_owned(),
        }
    })?;
    let t = div_round_nearest_i128(t_num, sum);
    let t2 = div_round_nearest_i128(t * t, FEMTO_SCALE);

    let mut term = t;
    let mut acc = t;
    let mut m: i128 = 3;
    while m <= 25 {
        term = div_round_nearest_i128(term * t2, FEMTO_SCALE);
        acc += div_round_nearest_i128(term, m);
        m += 2;
    }

    Ok(k * LN2_FEMTO + 2 * acc)
}

/// Compute `-ln(num / den)` rounded to nanonats (`scale = 10^9`, 9 decimal places) in pure `i128`.
pub fn neg_ln_nanos(num: u128, den: u128) -> Result<i128, ScoreRefusal> {
    let femto = neg_ln_femto(num, den)?;
    Ok(div_round_nearest_i128(femto, 1_000_000))
}

/// Format an exact nanonat integer (`scale = 10^9`) as a fixed 9-decimal string (e.g. `0.000460517`).
#[must_use]
pub fn format_fixed_9(nanos: i128) -> String {
    let sign = if nanos < 0 { "-" } else { "" };
    let mag = nanos.unsigned_abs();
    let scale = NANO_SCALE.unsigned_abs();
    let whole = mag / scale;
    let frac = mag % scale;
    format!("{sign}{whole}.{frac:09}")
}

/// Format an [`ExactRational`] rounded to `decimals` decimal digits (half away from zero) using
/// pure `i128` arithmetic (zero floats).
pub fn format_rational_fixed(value: ExactRational, decimals: u32) -> Result<String, ScoreRefusal> {
    let mut pow10: i128 = 1;
    for _ in 0..decimals {
        pow10 = pow10.checked_mul(10).ok_or_else(|| ScoreRefusal::NonCanonicalScalar {
            field: "format_rational_fixed".to_owned(),
            detail: "decimal scale overflow".to_owned(),
        })?;
    }
    let scaled_num = value.num().checked_mul(pow10).ok_or_else(|| {
        ScoreRefusal::NonCanonicalScalar {
            field: "format_rational_fixed".to_owned(),
            detail: "rational numerator overflow".to_owned(),
        }
    })?;
    let rounded = div_round_nearest_i128(scaled_num, value.den());
    if decimals == 0 {
        return Ok(rounded.to_string());
    }
    let sign = if rounded < 0 { "-" } else { "" };
    let mag = rounded.unsigned_abs();
    let p_u = pow10.unsigned_abs();
    let whole = mag / p_u;
    let frac = mag % p_u;
    let width = usize::try_from(decimals).unwrap_or(0);
    Ok(format!("{sign}{whole}.{frac:0width$}"))
}

// ============================================================================
// Registered Admissible Scoring Domain (`GATE-SCORE-01`, `228`)
// ============================================================================

/// Pre-registered admissible scoring domain for discrete event forecasts (§10.6, `GATE-SCORE-01`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AdmissibleDomain {
    /// Proper log score over `outcome_count >= 2` outcomes where EVERY admissible outcome mass
    /// MUST satisfy `q_i >= min_mass` at registration (`228` before resolution; zero clipping).
    EventLog {
        outcome_count: usize,
        min_mass: Ratio,
    },
    /// Bounded proper Brier score over `outcome_count >= 2` outcomes (admits full simplex `[0, 1]`).
    EventBrier { outcome_count: usize },
}

impl AdmissibleDomain {
    /// Validate and construct an admissible log-score domain.
    ///
    /// Refuses `228 ScoreOutsideLossSpan` if `outcome_count < 2`, `min_mass` is outside `(0, 1)`,
    /// or `outcome_count * min_mass > 1` (which would leave an empty admissible simplex).
    pub fn event_log(outcome_count: usize, min_mass: Ratio) -> Result<Self, ScoreRefusal> {
        if outcome_count < 2 {
            return Err(ScoreRefusal::ScoreOutsideLossSpan {
                field: "domain.outcome_count".to_owned(),
                detail: format!("event domain requires >= 2 outcomes, got {outcome_count}"),
            });
        }
        Ratio::new(min_mass.num, min_mass.den).map_err(|e| ScoreRefusal::ScoreOutsideLossSpan {
            field: "domain.min_mass".to_owned(),
            detail: e.to_string(),
        })?;
        let min_sum = u128::from(min_mass.num)
            .checked_mul(outcome_count as u128)
            .ok_or_else(|| ScoreRefusal::ScoreOutsideLossSpan {
                field: "domain.min_mass".to_owned(),
                detail: "min_mass * outcome_count overflow".to_owned(),
            })?;
        if min_sum > u128::from(min_mass.den) {
            return Err(ScoreRefusal::ScoreOutsideLossSpan {
                field: "domain.min_mass".to_owned(),
                detail: format!(
                    "infeasible simplex: {outcome_count} outcomes * min_mass {}/{} > 1",
                    min_mass.num, min_mass.den
                ),
            });
        }
        Ok(Self::EventLog {
            outcome_count,
            min_mass,
        })
    }

    /// Validate and construct an admissible Brier-score domain (`outcome_count >= 2`).
    pub fn event_brier(outcome_count: usize) -> Result<Self, ScoreRefusal> {
        if outcome_count < 2 {
            return Err(ScoreRefusal::ScoreOutsideLossSpan {
                field: "domain.outcome_count".to_owned(),
                detail: format!("event domain requires >= 2 outcomes, got {outcome_count}"),
            });
        }
        Ok(Self::EventBrier { outcome_count })
    }

    #[must_use]
    pub const fn outcome_count(self) -> usize {
        match self {
            Self::EventLog { outcome_count, .. } | Self::EventBrier { outcome_count } => {
                outcome_count
            }
        }
    }

    fn encode_into(self, buf: &mut Vec<u8>) {
        match self {
            Self::EventLog {
                outcome_count,
                min_mass,
            } => {
                buf.push(1);
                buf.extend_from_slice(&(outcome_count as u64).to_le_bytes());
                buf.extend_from_slice(&min_mass.num.to_le_bytes());
                buf.extend_from_slice(&min_mass.den.to_le_bytes());
            }
            Self::EventBrier { outcome_count } => {
                buf.push(2);
                buf.extend_from_slice(&(outcome_count as u64).to_le_bytes());
            }
        }
    }
}

/// Sealed, registered discrete event forecast admitted strictly inside its [`AdmissibleDomain`].
///
/// Private fields prevent bypassing `min_mass` validation at registration (`compile_fail` `E0451`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisteredEventForecast {
    forecast_id: ForecastId,
    probs_ppm: Vec<u32>,
    domain: AdmissibleDomain,
    registration_digest: Digest32,
}

impl RegisteredEventForecast {
    /// Register a binary forecast `[p_event_ppm, 1_000_000 - p_event_ppm]` under `domain`,
    /// enforcing `min_mass` on **BOTH** `p` and `1 - p` BEFORE resolution (`228`).
    pub fn register_binary(
        forecast_id: ForecastId,
        p_event_ppm: u32,
        domain: AdmissibleDomain,
        sink: &mut dyn ScoreTraceSink,
    ) -> Result<Self, ScoreRefusal> {
        if domain.outcome_count() != 2 {
            return Err(ScoreRefusal::ScoreOutsideLossSpan {
                field: "domain.outcome_count".to_owned(),
                detail: format!(
                    "binary registration requires outcome_count == 2, got {}",
                    domain.outcome_count()
                ),
            });
        }
        if p_event_ppm > PPM_SCALE {
            return Err(ScoreRefusal::NonCanonicalScalar {
                field: "p_event_ppm".to_owned(),
                detail: format!("p_event_ppm={p_event_ppm} exceeds 1_000_000"),
            });
        }
        Self::register(
            forecast_id,
            vec![p_event_ppm, PPM_SCALE - p_event_ppm],
            domain,
            sink,
        )
    }

    /// Register a `k`-outcome categorical forecast (`probs_ppm` summing strictly to `1_000_000`)
    /// under `domain`.
    ///
    /// For `AdmissibleDomain::EventLog { min_mass, .. }`, EVERY admissible outcome `idx` MUST
    /// satisfy `probs_ppm[idx] / 1_000_000 >= min_mass` (exact cross-multiplication). Any violation
    /// refuses **`FDCARE-REF-228`** BEFORE resolution; no scorer clips after resolution.
    pub fn register(
        forecast_id: ForecastId,
        probs_ppm: Vec<u32>,
        domain: AdmissibleDomain,
        sink: &mut dyn ScoreTraceSink,
    ) -> Result<Self, ScoreRefusal> {
        let expected_k = domain.outcome_count();
        if probs_ppm.len() != expected_k {
            return Err(ScoreRefusal::NonCanonicalScalar {
                field: "probs_ppm".to_owned(),
                detail: format!(
                    "expected {expected_k} admissible outcomes, got {}",
                    probs_ppm.len()
                ),
            });
        }
        let mut sum: u64 = 0;
        for &p in &probs_ppm {
            sum += u64::from(p);
        }
        if sum != u64::from(PPM_SCALE) {
            return Err(ScoreRefusal::NonCanonicalScalar {
                field: "probs_ppm".to_owned(),
                detail: format!("probabilities sum to {sum}ppm, expected 1_000_000"),
            });
        }

        if let AdmissibleDomain::EventLog { min_mass, .. } = domain {
            for (idx, &p_ppm) in probs_ppm.iter().enumerate() {
                if !min_mass.allows_prob_ppm(p_ppm) {
                    let err = ScoreRefusal::ScoreOutsideLossSpan {
                        field: format!("probs_ppm[{idx}]"),
                        detail: format!(
                            "admissible outcome[{idx}] mass {p_ppm}ppm < registered min_mass {}/{} (refused before resolution; post-resolution clipping forbidden)",
                            min_mass.num, min_mass.den
                        ),
                    };
                    sink.emit(ScoreTraceEvent {
                        event: "score_registration_refused_228",
                        subject: forecast_id.to_string(),
                        digest: compute_registration_digest(&forecast_id, domain, &probs_ppm),
                        refusal_code: Some(228),
                        detail: err.to_string(),
                    });
                    return Err(err);
                }
            }
        }

        let registration_digest = compute_registration_digest(&forecast_id, domain, &probs_ppm);
        sink.emit(ScoreTraceEvent {
            event: "score_forecast_registered",
            subject: forecast_id.to_string(),
            digest: registration_digest,
            refusal_code: None,
            detail: format!("outcomes={} domain={domain:?}", probs_ppm.len()),
        });
        Ok(Self {
            forecast_id,
            probs_ppm,
            domain,
            registration_digest,
        })
    }

    #[must_use]
    pub fn forecast_id(&self) -> &ForecastId {
        &self.forecast_id
    }

    #[must_use]
    pub fn probs_ppm(&self) -> &[u32] {
        &self.probs_ppm
    }

    #[must_use]
    pub const fn domain(&self) -> AdmissibleDomain {
        self.domain
    }

    #[must_use]
    pub const fn registration_digest(&self) -> Digest32 {
        self.registration_digest
    }
}

fn compute_registration_digest(
    forecast_id: &ForecastId,
    domain: AdmissibleDomain,
    probs_ppm: &[u32],
) -> Digest32 {
    let id_bytes = forecast_id.as_str().as_bytes();
    let mut buf = Vec::with_capacity(96 + id_bytes.len() + probs_ppm.len() * 4);
    buf.extend_from_slice(REGISTERED_FORECAST_DOMAIN);
    let id_len = u32::try_from(id_bytes.len()).unwrap_or(u32::MAX);
    buf.extend_from_slice(&id_len.to_le_bytes());
    buf.extend_from_slice(id_bytes);
    domain.encode_into(&mut buf);
    buf.extend_from_slice(&(probs_ppm.len() as u64).to_le_bytes());
    for &p in probs_ppm {
        buf.extend_from_slice(&p.to_le_bytes());
    }
    Digest32::blake3(&buf)
}

// ============================================================================
// Sealed Unclipped Resolved Score & Post-Resolution Immutability Guard
// ============================================================================

/// Kind of event score recorded on [`ResolvedScore`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventScoreKind {
    /// Proper unclipped log loss `-ln q(o)` in nanonats (`10^9`).
    LogLossNanos,
    /// Binary Brier score `(p - o)^2` in nanonats (`10^9`).
    BinaryBrierNanos,
    /// Multi-outcome Brier score `Σ_i (q_i - 1{i == o})^2` in nanonats (`10^9`).
    MultiOutcomeBrierNanos,
}

/// Sealed resolved score emitted strictly by [`score_registered_event`] (or
/// [`score_registered_binary_brier`]).
///
/// **No clip after resolution (`GATE-SCORE-01`):** all fields are private, and NO `clamp`,
/// `clip`, `min`, `max`, `saturate`, or mutating setter exists on this type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolvedScore {
    forecast_id: ForecastId,
    observed_outcome: usize,
    focal_event_index: usize,
    focal_event_prob_ppm: u32,
    registered_mass_ppm: u32,
    raw_score_nanos: i128,
    kind: EventScoreKind,
    resolution_digest: Digest32,
}

impl ResolvedScore {
    #[must_use]
    pub fn forecast_id(&self) -> &ForecastId {
        &self.forecast_id
    }

    #[must_use]
    pub const fn observed_outcome(&self) -> usize {
        self.observed_outcome
    }

    /// Focal event index (`0` for standard binary forecasts `[P(event), 1 - P(event)]`).
    #[must_use]
    pub const fn focal_event_index(&self) -> usize {
        self.focal_event_index
    }

    /// Probability assigned to the focal event (`P(event)`), kept explicitly distinct from
    /// [`Self::registered_mass_ppm`] (`P(observed outcome)`).
    #[must_use]
    pub const fn focal_event_prob_ppm(&self) -> u32 {
        self.focal_event_prob_ppm
    }

    /// Registered probability mass of the **observed outcome** `q(o)` actually scored.
    #[must_use]
    pub const fn registered_mass_ppm(&self) -> u32 {
        self.registered_mass_ppm
    }

    /// Exact unclipped score in nanonats (`10^9`).
    #[must_use]
    pub const fn raw_score_nanos(&self) -> i128 {
        self.raw_score_nanos
    }

    #[must_use]
    pub const fn kind(&self) -> EventScoreKind {
        self.kind
    }

    #[must_use]
    pub const fn resolution_digest(&self) -> Digest32 {
        self.resolution_digest
    }
}

fn compute_resolution_digest(
    registration_digest: Digest32,
    observed_outcome: usize,
    registered_mass_ppm: u32,
    raw_score_nanos: i128,
    kind: EventScoreKind,
) -> Digest32 {
    let mut buf = Vec::with_capacity(96);
    buf.extend_from_slice(RESOLVED_SCORE_DOMAIN);
    buf.extend_from_slice(registration_digest.as_bytes());
    buf.extend_from_slice(&(observed_outcome as u64).to_le_bytes());
    buf.extend_from_slice(&registered_mass_ppm.to_le_bytes());
    buf.extend_from_slice(&raw_score_nanos.to_le_bytes());
    buf.push(match kind {
        EventScoreKind::LogLossNanos => 1,
        EventScoreKind::BinaryBrierNanos => 2,
        EventScoreKind::MultiOutcomeBrierNanos => 3,
    });
    Digest32::blake3(&buf)
}

/// Score a registered discrete forecast against `observed_outcome` with **ZERO** post-resolution
/// clipping (`GATE-SCORE-01`, §10.6).
///
/// Explicitly scores `q(observed_outcome)` (NOT `q(0)` when `observed_outcome != 0`), separating
/// `P(event)` from `P(observed outcome)`.
/// - Under `AdmissibleDomain::EventLog`: computes exact pure-`i128` `-ln(q(o))` in nanonats.
/// - Under `AdmissibleDomain::EventBrier`:
///   - Binary (`k == 2`): computes exact `(p - o)^2` (Appendix D.16).
///   - Multi-outcome (`k >= 3`): computes exact `Σ_i (q_i - 1{i == o})^2`.
pub fn score_registered_event(
    registered: &RegisteredEventForecast,
    observed_outcome: usize,
    sink: &mut dyn ScoreTraceSink,
) -> Result<ResolvedScore, ScoreRefusal> {
    if observed_outcome >= registered.probs_ppm.len() {
        return Err(ScoreRefusal::ScoreOutsideLossSpan {
            field: "observed_outcome".to_owned(),
            detail: format!(
                "observed_outcome {observed_outcome} out of range for {} admissible outcomes",
                registered.probs_ppm.len()
            ),
        });
    }

    let focal_event_index = 0usize;
    let focal_event_prob_ppm = registered.probs_ppm[focal_event_index];
    let observed_mass_ppm = registered.probs_ppm[observed_outcome];

    let (raw_score_nanos, kind) = match registered.domain {
        AdmissibleDomain::EventLog { min_mass, .. } => {
            // Re-verify registered domain without EVER clipping!
            if !min_mass.allows_prob_ppm(observed_mass_ppm) {
                return Err(ScoreRefusal::ScoreOutsideLossSpan {
                    field: "observed_mass_ppm".to_owned(),
                    detail: format!(
                        "observed outcome mass {observed_mass_ppm}ppm < min_mass {}/{}; clipping forbidden",
                        min_mass.num, min_mass.den
                    ),
                });
            }
            let loss_nanos = neg_ln_nanos(u128::from(observed_mass_ppm), u128::from(PPM_SCALE))?;
            (loss_nanos, EventScoreKind::LogLossNanos)
        }
        AdmissibleDomain::EventBrier { outcome_count } => {
            if outcome_count == 2 {
                // Binary Brier (p - o)^2 where p = P(event = outcome 0), o = 1{observed == 0}.
                let p = i128::from(focal_event_prob_ppm);
                let o = if observed_outcome == 0 {
                    i128::from(PPM_SCALE)
                } else {
                    0
                };
                let diff = p - o;
                // (diff / 10^6)^2 * 10^9 = diff^2 / 10^3
                let sq_nanos = div_round_nearest_i128(diff * diff, 1_000);
                (sq_nanos, EventScoreKind::BinaryBrierNanos)
            } else {
                // Multi-outcome Brier: sum_i (q_i - 1{i == o})^2 in exact integer arithmetic.
                let mut sum_sq_ppm2: i128 = 0;
                for (i, &q_ppm) in registered.probs_ppm.iter().enumerate() {
                    let q = i128::from(q_ppm);
                    let y = if i == observed_outcome {
                        i128::from(PPM_SCALE)
                    } else {
                        0
                    };
                    let d = q - y;
                    sum_sq_ppm2 += d * d;
                }
                let sq_nanos = div_round_nearest_i128(sum_sq_ppm2, 1_000);
                (sq_nanos, EventScoreKind::MultiOutcomeBrierNanos)
            }
        }
    };

    let resolution_digest = compute_resolution_digest(
        registered.registration_digest,
        observed_outcome,
        observed_mass_ppm,
        raw_score_nanos,
        kind,
    );
    sink.emit(ScoreTraceEvent {
        event: "score_resolved_unclipped",
        subject: registered.forecast_id.to_string(),
        digest: resolution_digest,
        refusal_code: None,
        detail: format!(
            "observed={observed_outcome} p_event_ppm={focal_event_prob_ppm} p_observed_ppm={observed_mass_ppm} score_nanos={raw_score_nanos}"
        ),
    });

    Ok(ResolvedScore {
        forecast_id: registered.forecast_id.clone(),
        observed_outcome,
        focal_event_index,
        focal_event_prob_ppm,
        registered_mass_ppm: observed_mass_ppm,
        raw_score_nanos,
        kind,
        resolution_digest,
    })
}

/// Verified receipt proving a resolved score passed through downstream reporting UNCHANGED
/// (zero post-resolution clipping, clamping, or saturation).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnclippedScoreReceipt {
    pub forecast_id: ForecastId,
    pub observed_outcome: usize,
    pub score_nanos: i128,
    pub digest: Digest32,
}

/// Audit a reported post-resolution score against `(registered, resolved)`.
///
/// Recomputes the exact unclipped score from `(registered, resolved.observed_outcome)` and refuses
/// **`FDCARE-REF-228`** (`ScoreOutsideLossSpan`, exit `3`) if:
/// - `resolved` does not match `registered` or has a mismatched `resolution_digest`, OR
/// - `reported_score_nanos != recomputed_raw_score_nanos` (catching any downstream clip, clamp,
///   floor, ceiling, or saturation applied after resolution!).
pub fn verify_unclipped_post_resolution(
    registered: &RegisteredEventForecast,
    resolved: &ResolvedScore,
    reported_score_nanos: i128,
    sink: &mut dyn ScoreTraceSink,
) -> Result<UnclippedScoreReceipt, ScoreRefusal> {
    if resolved.forecast_id != registered.forecast_id {
        return Err(ScoreRefusal::ScoreOutsideLossSpan {
            field: "forecast_id".to_owned(),
            detail: format!(
                "resolved forecast {} does not match registered forecast {}",
                resolved.forecast_id, registered.forecast_id
            ),
        });
    }
    let mut silent = NoopScoreTraceSink;
    let recomputed = score_registered_event(registered, resolved.observed_outcome, &mut silent)?;
    if resolved.resolution_digest != recomputed.resolution_digest
        || resolved.raw_score_nanos != recomputed.raw_score_nanos
    {
        let err = ScoreRefusal::ScoreOutsideLossSpan {
            field: "resolved.resolution_digest".to_owned(),
            detail: "resolved score digest disagrees with unclipped recomputation".to_owned(),
        };
        sink.emit(ScoreTraceEvent {
            event: "score_post_resolution_tamper_refused_228",
            subject: registered.forecast_id.to_string(),
            digest: resolved.resolution_digest,
            refusal_code: Some(228),
            detail: err.to_string(),
        });
        return Err(err);
    }

    if reported_score_nanos != recomputed.raw_score_nanos {
        let err = ScoreRefusal::ScoreOutsideLossSpan {
            field: "reported_score_nanos".to_owned(),
            detail: format!(
                "post-resolution clip/clamp/modification forbidden: reported={reported_score_nanos} != unclipped_resolved={}",
                recomputed.raw_score_nanos
            ),
        };
        sink.emit(ScoreTraceEvent {
            event: "score_post_resolution_clip_refused_228",
            subject: registered.forecast_id.to_string(),
            digest: resolved.resolution_digest,
            refusal_code: Some(228),
            detail: err.to_string(),
        });
        return Err(err);
    }

    Ok(UnclippedScoreReceipt {
        forecast_id: registered.forecast_id.clone(),
        observed_outcome: resolved.observed_outcome,
        score_nanos: recomputed.raw_score_nanos,
        digest: recomputed.resolution_digest,
    })
}

/// Explicitly refuse any attempt to apply a post-resolution probability clip on an unrestricted
/// forecast (`GATE-SCORE-01`, `FDCARE-REF-228`).
pub fn refuse_post_resolution_clipped_log_score(
    forecast_id: ForecastId,
    raw_mass_ppm: u32,
    floor: Ratio,
    sink: &mut dyn ScoreTraceSink,
) -> Result<(), ScoreRefusal> {
    let err = ScoreRefusal::ScoreOutsideLossSpan {
        field: "post_resolution_clip".to_owned(),
        detail: format!(
            "post-resolution clipping -ln max({raw_mass_ppm}ppm, {}/{}) is improper and forbidden; register an admissible domain before resolution",
            floor.num, floor.den
        ),
    };
    sink.emit(ScoreTraceEvent {
        event: "score_clipped_scorer_refused_228",
        subject: forecast_id.to_string(),
        digest: Digest32::blake3(err.to_string().as_bytes()),
        refusal_code: Some(228),
        detail: err.to_string(),
    });
    Err(err)
}

// ============================================================================
// Clipping Counterexample Witness (`0.000460517` vs `0.000560512`, §10.6, §10.8)
// ============================================================================

/// Diagnostic witness demonstrating WHY a clipped `-ln max(p, p_min)` log score on unrestricted
/// forecasts is strictly improper (§10.6, §10.8, App. D.16, `GATE-SCORE-01`).
///
/// Computed strictly in pure `i128` fixed-point arithmetic (zero floats) for true `p = 0.0001`
/// and floor `p_min = 0.01`:
/// - reporting `q = 0` gives expected loss **`0.000460517`** (`460_517` nanonats),
/// - reporting truth `q = 0.0001` gives expected loss **`0.000560512`** (`560_512` nanonats),
///
/// proving reporting `q = 0` strictly beats the true probability under a post-clipped scorer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClippingCounterexampleWitness {
    pub true_p_num: u128,
    pub true_p_den: u128,
    pub floor_num: u128,
    pub floor_den: u128,
    pub lie_q0_expected_loss_nanos: i128,
    pub truth_expected_loss_nanos: i128,
    pub lie_q0_formatted: String,
    pub truth_formatted: String,
    pub lie_strictly_beats_truth: bool,
    pub unrestricted_q0_refused_228: bool,
    pub unrestricted_truth_refused_228: bool,
}

/// Evaluate the canonical `GATE-SCORE-01` clipping counterexample (`true p = 0.0001`, `floor = 0.01`)
/// and simultaneously prove that the real scorer refuses BOTH `q = 0` and `q = 0.0001` at
/// registration with `228`.
pub fn evaluate_clipping_counterexample_witness(
    sink: &mut dyn ScoreTraceSink,
) -> Result<ClippingCounterexampleWitness, ScoreRefusal> {
    let true_p_num: u128 = 1;
    let true_p_den: u128 = 10_000;
    let floor_num: u128 = 1;
    let floor_den: u128 = 100;

    // Under hypothetical improper clipped rule L_clip(q, o) = -ln(eff_q(o)) with floor 0.01:
    // - For q = 0: eff_q(1) = 0.01, eff_q(0) = 1.0
    //   E[L_clip(0)] = p * (-ln(0.01)) + (1 - p) * (-ln(1))
    let loss_at_floor_femto = neg_ln_femto(floor_num, floor_den)?;
    let loss_at_one_femto = neg_ln_femto(1, 1)?;
    let loss_at_one_minus_p_femto = neg_ln_femto(true_p_den - true_p_num, true_p_den)?;

    let p_i = i128::try_from(true_p_num).unwrap_or(0);
    let q_comp_i = i128::try_from(true_p_den - true_p_num).unwrap_or(0);
    let den_i = i128::try_from(true_p_den).unwrap_or(1);

    let lie_femto = div_round_nearest_i128(
        p_i * loss_at_floor_femto + q_comp_i * loss_at_one_femto,
        den_i,
    );
    let truth_femto = div_round_nearest_i128(
        p_i * loss_at_floor_femto + q_comp_i * loss_at_one_minus_p_femto,
        den_i,
    );

    let lie_q0_expected_loss_nanos = div_round_nearest_i128(lie_femto, 1_000_000);
    let truth_expected_loss_nanos = div_round_nearest_i128(truth_femto, 1_000_000);
    let lie_q0_formatted = format_fixed_9(lie_q0_expected_loss_nanos);
    let truth_formatted = format_fixed_9(truth_expected_loss_nanos);

    // Prove the REAL scorer refuses BOTH unrestricted forecasts at registration (228):
    let domain = AdmissibleDomain::event_log(
        2,
        Ratio::new(1, 100).map_err(|e| ScoreRefusal::ScoreOutsideLossSpan {
            field: "min_mass".to_owned(),
            detail: e.to_string(),
        })?,
    )?;
    let id_q0 = ForecastId::mint("clip-counterexample-q0").map_err(|e| {
        ScoreRefusal::NonCanonicalScalar {
            field: "forecast_id".to_owned(),
            detail: e.to_string(),
        }
    })?;
    let id_truth = ForecastId::mint("clip-counterexample-truth").map_err(|e| {
        ScoreRefusal::NonCanonicalScalar {
            field: "forecast_id".to_owned(),
            detail: e.to_string(),
        }
    })?;
    let unrestricted_q0_refused_228 = matches!(
        RegisteredEventForecast::register_binary(id_q0, 0, domain, sink),
        Err(ScoreRefusal::ScoreOutsideLossSpan { .. })
    );
    let unrestricted_truth_refused_228 = matches!(
        RegisteredEventForecast::register_binary(id_truth, 100, domain, sink),
        Err(ScoreRefusal::ScoreOutsideLossSpan { .. })
    );

    let witness = ClippingCounterexampleWitness {
        true_p_num,
        true_p_den,
        floor_num,
        floor_den,
        lie_q0_expected_loss_nanos,
        truth_expected_loss_nanos,
        lie_q0_formatted,
        truth_formatted,
        lie_strictly_beats_truth: lie_q0_expected_loss_nanos < truth_expected_loss_nanos,
        unrestricted_q0_refused_228,
        unrestricted_truth_refused_228,
    };

    sink.emit(ScoreTraceEvent {
        event: "clipping_counterexample_verified",
        subject: "GATE-SCORE-01:clipping_counterexample".to_owned(),
        digest: Digest32::blake3(
            format!(
                "clip:lie={}:truth={}:ref228={},{}",
                witness.lie_q0_formatted,
                witness.truth_formatted,
                witness.unrestricted_q0_refused_228,
                witness.unrestricted_truth_refused_228
            )
            .as_bytes(),
        ),
        refusal_code: None,
        detail: format!(
            "q=0 -> {} vs truth -> {} (improper={})",
            witness.lie_q0_formatted, witness.truth_formatted, witness.lie_strictly_beats_truth
        ),
    });

    Ok(witness)
}

// ============================================================================
// Exact Count & Interval Scorers (CRPS, IS_alpha, WIS, PIT, KA-DC-50 — App. D.16)
// ============================================================================

/// Exact rational Interval Score `IS_α(l, u; y)` (App. D.16):
/// `IS_α(l, u; y) = (u - l) + (2 / α)(l - y) · 1{y < l} + (2 / α)(y - u) · 1{y > u}`.
pub fn score_interval_exact(
    lo: ExactRational,
    hi: ExactRational,
    alpha: ExactRational,
    y: ExactRational,
) -> Result<ExactRational, ScoreRefusal> {
    if lo.exact_cmp(hi).is_gt() {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "interval".to_owned(),
            detail: "interval requires lo <= hi".to_owned(),
        });
    }
    let zero = ExactRational::from_int(0);
    let one = ExactRational::from_int(1);
    if !alpha.exact_cmp(zero).is_gt() || !alpha.exact_cmp(one).is_lt() {
        return Err(ScoreRefusal::ScoreOutsideLossSpan {
            field: "alpha".to_owned(),
            detail: "interval alpha must satisfy 0 < alpha < 1".to_owned(),
        });
    }
    let width = hi.checked_sub(lo).map_err(map_unit_err)?;
    let two_over_alpha = ExactRational::from_int(2)
        .checked_div(alpha)
        .map_err(map_unit_err)?;
    let below_pen = if y.exact_cmp(lo).is_lt() {
        let gap = lo.checked_sub(y).map_err(map_unit_err)?;
        two_over_alpha.checked_mul(gap).map_err(map_unit_err)?
    } else {
        zero
    };
    let above_pen = if y.exact_cmp(hi).is_gt() {
        let gap = y.checked_sub(hi).map_err(map_unit_err)?;
        two_over_alpha.checked_mul(gap).map_err(map_unit_err)?
    } else {
        zero
    };
    width
        .checked_add(below_pen)
        .map_err(map_unit_err)?
        .checked_add(above_pen)
        .map_err(map_unit_err)
}

/// One central `(1 - α)` prediction interval `(lo, hi, α)` for WIS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CentralInterval {
    pub lo: ExactRational,
    pub hi: ExactRational,
    pub alpha: ExactRational,
}

/// Exact rational Weighted Interval Score (Bracher et al. via E382; App. D.16):
/// `WIS = [½|y - m| + Σ_k (α_k / 2) · IS_{α_k}(l_k, u_k; y)] / (K + ½)`.
pub fn score_wis_exact(
    median: ExactRational,
    intervals: &[CentralInterval],
    y: ExactRational,
) -> Result<ExactRational, ScoreRefusal> {
    let half = ExactRational::new(1, 2).map_err(map_unit_err)?;
    let abs_med_err = abs_rational(y.checked_sub(median).map_err(map_unit_err)?)?;
    let mut num = half.checked_mul(abs_med_err).map_err(map_unit_err)?;
    for iv in intervals {
        let is_k = score_interval_exact(iv.lo, iv.hi, iv.alpha, y)?;
        let weight = iv.alpha.checked_mul(half).map_err(map_unit_err)?;
        let term = weight.checked_mul(is_k).map_err(map_unit_err)?;
        num = num.checked_add(term).map_err(map_unit_err)?;
    }
    let k_plus_half = ExactRational::from_int(intervals.len() as i128)
        .checked_add(half)
        .map_err(map_unit_err)?;
    num.checked_div(k_plus_half).map_err(map_unit_err)
}

/// Exact rational empirical CRPS (App. D.16):
/// `CRPS(F, y) = E|X - y| - ½ E|X - X'|`; for a point forecast (`samples.len() == 1`), equals `|x - y|`.
pub fn score_crps_empirical_exact(
    samples: &[ExactRational],
    y: ExactRational,
    span: Option<LossSpan>,
) -> Result<ExactRational, ScoreRefusal> {
    if samples.is_empty() {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "samples".to_owned(),
            detail: "CRPS requires at least one sample".to_owned(),
        });
    }
    let m = ExactRational::from_int(samples.len() as i128);
    let mut sum_y = ExactRational::from_int(0);
    for &x in samples {
        let d = abs_rational(x.checked_sub(y).map_err(map_unit_err)?)?;
        sum_y = sum_y.checked_add(d).map_err(map_unit_err)?;
    }
    let e_xy = sum_y.checked_div(m).map_err(map_unit_err)?;

    let mut sum_pair = ExactRational::from_int(0);
    for &xi in samples {
        for &xj in samples {
            let d = abs_rational(xi.checked_sub(xj).map_err(map_unit_err)?)?;
            sum_pair = sum_pair.checked_add(d).map_err(map_unit_err)?;
        }
    }
    let two_m2 = ExactRational::from_int(2)
        .checked_mul(m)
        .map_err(map_unit_err)?
        .checked_mul(m)
        .map_err(map_unit_err)?;
    let half_e_xx = sum_pair.checked_div(two_m2).map_err(map_unit_err)?;
    let crps = e_xy.checked_sub(half_e_xx).map_err(map_unit_err)?;

    if let Some(loss_span) = span {
        let crps_ppm = div_round_nearest_i128(crps.num() * i128::from(PPM_SCALE), crps.den());
        let crps_i64 = i64::try_from(crps_ppm).map_err(|_| ScoreRefusal::ScoreOutsideLossSpan {
            field: "crps".to_owned(),
            detail: "CRPS exceeds i64 loss span".to_owned(),
        })?;
        if !loss_span.contains_ppm(crps_i64) {
            return Err(ScoreRefusal::ScoreOutsideLossSpan {
                field: "crps".to_owned(),
                detail: format!(
                    "CRPS {crps_i64}ppm outside registered LossSpan [{}, {}]",
                    loss_span.lo_ppm, loss_span.hi_ppm
                ),
            });
        }
    }
    Ok(crps)
}

/// Exact rational randomized PIT for count forecasts (App. D.16):
/// `u = F(y - 1) + V · [F(y) - F(y - 1)]`, `V ∈ [0, 1]`.
pub fn compute_randomized_pit_exact(
    cdf_prev: ExactRational,
    cdf_curr: ExactRational,
    v: ExactRational,
) -> Result<ExactRational, ScoreRefusal> {
    let zero = ExactRational::from_int(0);
    let one = ExactRational::from_int(1);
    if cdf_prev.exact_cmp(zero).is_lt()
        || cdf_curr.exact_cmp(one).is_gt()
        || cdf_prev.exact_cmp(cdf_curr).is_gt()
    {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "pit.cdf".to_owned(),
            detail: "CDF values must satisfy 0 <= F(y-1) <= F(y) <= 1".to_owned(),
        });
    }
    if v.exact_cmp(zero).is_lt() || v.exact_cmp(one).is_gt() {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "pit.v".to_owned(),
            detail: "randomizer V must lie in [0, 1]".to_owned(),
        });
    }
    let jump = cdf_curr.checked_sub(cdf_prev).map_err(map_unit_err)?;
    let offset = v.checked_mul(jump).map_err(map_unit_err)?;
    cdf_prev.checked_add(offset).map_err(map_unit_err)
}

/// Exact integer `KA-DC-50` decision-value evaluation (App. D.16, §14.8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DecisionValueKaDc50 {
    pub se_f1: i128,
    pub se_f2: i128,
    pub f2_lower_pct: i128,
    pub f1_deploys_rack: bool,
    pub f2_deploys_rack: bool,
    pub quiet_se_1: i128,
    pub quiet_se_2: i128,
    pub quiet_lower_pct: i128,
}

/// Compute `KA-DC-50` decision value in exact integer arithmetic (zero floats).
pub fn evaluate_decision_value_ka_dc_50(
    truth: &[i128],
    f1: &[i128],
    f2: &[i128],
    rack_threshold: i128,
    quiet_se_1: i128,
    quiet_se_2: i128,
) -> Result<DecisionValueKaDc50, ScoreRefusal> {
    if truth.len() != f1.len() || truth.len() != f2.len() || truth.is_empty() {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "ka_dc_50".to_owned(),
            detail: "truth, f1, and f2 must be non-empty equal-length slices".to_owned(),
        });
    }
    let mut se_f1: i128 = 0;
    let mut se_f2: i128 = 0;
    let mut f1_deploys_rack = false;
    let mut f2_deploys_rack = false;
    for i in 0..truth.len() {
        let d1 = f1[i] - truth[i];
        let d2 = f2[i] - truth[i];
        se_f1 += d1 * d1;
        se_f2 += d2 * d2;
        if f1[i] >= rack_threshold {
            f1_deploys_rack = true;
        }
        if f2[i] >= rack_threshold {
            f2_deploys_rack = true;
        }
    }
    if se_f1 <= 0 || quiet_se_1 <= 0 {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "ka_dc_50".to_owned(),
            detail: "baseline squared errors must be strictly positive".to_owned(),
        });
    }
    let f2_lower_pct = div_round_nearest_i128((se_f1 - se_f2) * 100, se_f1);
    let quiet_lower_pct = div_round_nearest_i128((quiet_se_1 - quiet_se_2) * 100, quiet_se_1);
    Ok(DecisionValueKaDc50 {
        se_f1,
        se_f2,
        f2_lower_pct,
        f1_deploys_rack,
        f2_deploys_rack,
        quiet_se_1,
        quiet_se_2,
        quiet_lower_pct,
    })
}

fn abs_rational(r: ExactRational) -> Result<ExactRational, ScoreRefusal> {
    if r.num() < 0 {
        ExactRational::new(-r.num(), r.den()).map_err(map_unit_err)
    } else {
        Ok(r)
    }
}

fn map_unit_err(e: fdcare_core::units::UnitRefusal) -> ScoreRefusal {
    ScoreRefusal::NonCanonicalScalar {
        field: "exact_rational".to_owned(),
        detail: e.to_string(),
    }
}

// ============================================================================
// Byte-Identical Appendix D.16 Renderer (`GATE-SCORE-01`)
// ============================================================================

/// Regenerate Appendix D.16 (`planning/plan_parts/PA_appendices_ABCDG.md`, lines 1148–1172)
/// **byte-identical** directly from §10.6's pure integer/fixed-point/rational scorers
/// (`GATE-SCORE-01`).
///
/// Every derived figure in the rendered Markdown (`0.000460517`, `0.000560512`, `3`, `10`, `2`,
/// `23`, `1`, `4`, `0.1`, `1.5`, `2.867`, `15`, `13`, `13%`, `63`, `7`, `89%`) is computed live
/// by the scorers in this module rather than hardcoded.
pub fn render_appendix_d16_markdown(sink: &mut dyn ScoreTraceSink) -> Result<String, ScoreRefusal> {
    let clip = evaluate_clipping_counterexample_witness(sink)?;

    // Worked example: 80% interval [3, 6], median 4, outcome 8, alpha = 0.2 = 1/5.
    let lo = ExactRational::from_int(3);
    let hi = ExactRational::from_int(6);
    let med = ExactRational::from_int(4);
    let y = ExactRational::from_int(8);
    let alpha = ExactRational::new(1, 5).map_err(map_unit_err)?;
    let width = hi.checked_sub(lo).map_err(map_unit_err)?;
    let two_over_alpha = ExactRational::from_int(2)
        .checked_div(alpha)
        .map_err(map_unit_err)?;
    let overshoot = y.checked_sub(hi).map_err(map_unit_err)?;
    let is_02 = score_interval_exact(lo, hi, alpha, y)?;
    let iv = CentralInterval { lo, hi, alpha };
    let wis = score_wis_exact(med, &[iv], y)?;
    let abs_med = abs_rational(y.checked_sub(med).map_err(map_unit_err)?)?;
    let half = ExactRational::new(1, 2).map_err(map_unit_err)?;
    let half_alpha = alpha.checked_mul(half).map_err(map_unit_err)?;
    let k_plus_half = ExactRational::from_int(1)
        .checked_add(half)
        .map_err(map_unit_err)?;

    let width_s = format_rational_fixed(width, 0)?;
    let pen_mult_s = format_rational_fixed(two_over_alpha, 0)?;
    let overshoot_s = format_rational_fixed(overshoot, 0)?;
    let is_02_s = format_rational_fixed(is_02, 0)?;
    let abs_med_s = format_rational_fixed(abs_med, 0)?;
    let half_alpha_s = format_rational_fixed(half_alpha, 1)?;
    let k_plus_half_s = format_rational_fixed(k_plus_half, 1)?;
    let wis_s = format_rational_fixed(wis, 3)?;

    // KA-DC-50 decision value fixture:
    let truth = [26_i128, 27, 28, 33, 27, 26, 25];
    let f1 = [27_i128, 26, 29, 30, 28, 25, 26];
    let f2 = [28_i128, 26, 29, 32, 29, 25, 26];
    let dv = evaluate_decision_value_ka_dc_50(&truth, &f1, &f2, 32, 63, 7)?;

    let rendered = format!(
        concat!(
            "### D.16 Forecast scores: CRPS, WIS, PIT, event scores and decision value (§10.6, §14.8)\n",
            "\n",
            "- **CRPS (standard).** CRPS(F, y) = ∫ (F(x) − 1{{x ≥ y}})² dx = E|X − y| − ½E|X − X′|, in units of y; a point\n",
            "  forecast x scores |x − y|. **Interval score (standard).** IS_α(l, u; y) = (u − l) + (2/α)(l − y)·1{{y < l}} +\n",
            "  (2/α)(y − u)·1{{y > u}}.\n",
            "- **WIS (standard; Bracher et al. via E382).** WIS = [½|y − m| + Σₖ (αₖ/2)·IS_αₖ]/(K + ½), m the median; WIS\n",
            "  approximates CRPS (E382).\n",
            "- **PIT (standard).** u = F(y), randomized for counts as u = F(y − 1) + V·[F(y) − F(y − 1)], V ~ U(0, 1);\n",
            "  calibration means u ~ U(0, 1), checked with 50 / 80 / 95% coverage. Calibration is reported as five separate\n",
            "  fields (marginal coverage, conditional coverage on registered cells, sharpness, skill against a baseline and\n",
            "  decision value; ADR-FCST-09; R3-M09), never one flag.\n",
            "- **Event scores (§10.6; R3-M08).** Brier (p − o)², and the log score −ln q(o): the mass the forecast gave the\n",
            "  realized outcome, exactly as registered and never clipped after resolution. Registration restricts the\n",
            "  admissible domain: a forecast with mass below `min_mass` on any admissible outcome refuses 228 (a binary\n",
            "  forecast bounds both p and 1 − p). Properness is relative to that domain, so bounded event comparisons use Brier.\n",
            "- **No clipped score (DERIVATION; recomputed).** −ln max(p, p_min) on unrestricted forecasts is improper: at true\n",
            "  p = 0.0001 and floor 0.01, reporting q = 0 has expected loss {lie} against the truth's {truth_loss}, so no\n",
            "  scorer implements it.\n",
            "- **Worked example (ASSUMED).** 80% interval [3, 6], median 4, outcome 8: IS₀.₂ = {w} + {pm} × {ov} = {is02}; WIS with K = 1\n",
            "  = (½ × {am} + {ha} × {is02})/{kph} = {wis} deaths. DECIDE-DEMAND-01 scores WIS skill vs BL-D0 with HAC SE.\n",
            "- **Decision value (KA-DC-50; §14.8; R3-R03; recomputed).** Truth occupancy (26, 27, 28, 33, 27, 26, 25) against\n",
            "  32 bays, with a surge rack deployed when the forecast reaches 32: F1 (27, 26, 29, 30, 28, 25, 26) has squared\n",
            "  error {se1} and misses the night-4 overflow; F2 (28, 26, 29, 32, 29, 25, 26) has {se2}, {f2_pct}% lower, and deploys the\n",
            "  rack. In a quiet week, squared errors of {q1} and {q2} ({q_pct}% lower) change no decision. Accuracy is diagnostic; value\n",
            "  is read from the decision experiment (ADR-DEMAND-11).\n"
        ),
        lie = clip.lie_q0_formatted,
        truth_loss = clip.truth_formatted,
        w = width_s,
        pm = pen_mult_s,
        ov = overshoot_s,
        is02 = is_02_s,
        am = abs_med_s,
        ha = half_alpha_s,
        kph = k_plus_half_s,
        wis = wis_s,
        se1 = dv.se_f1,
        se2 = dv.se_f2,
        f2_pct = dv.f2_lower_pct,
        q1 = dv.quiet_se_1,
        q2 = dv.quiet_se_2,
        q_pct = dv.quiet_lower_pct,
    );

    sink.emit(ScoreTraceEvent {
        event: "appendix_d16_regenerated",
        subject: "Appendix D.16".to_owned(),
        digest: Digest32::blake3(rendered.as_bytes()),
        refusal_code: None,
        detail: format!("bytes={} wis={wis_s} se1={} se2={}", rendered.len(), dv.se_f1, dv.se_f2),
    });

    Ok(rendered)
}

// ============================================================================
// Selection / Suppression Fixture & Shared-Void-Mask Bounds (`ADR-FCST-10`, `229`)
// ============================================================================

/// Public resolution status of one county-month cell under a suppression threshold (e.g. WONDER `< 10`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellPublicStatus {
    /// Observed publicly (`count >= suppression_threshold`).
    ObservedPublic { count: u64 },
    /// Suppressed / void in the public release (`count < suppression_threshold`).
    VoidSuppressed,
}

/// One cell-slot evaluation record inside a selection/suppression cohort (`ADR-FCST-10`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SelectionSlotRecord {
    pub slot_id: String,
    pub public_status: CellPublicStatus,
    pub used_fallback: bool,
    pub author_submitted: bool,
    /// Loss delta on this slot if public: `baseline_loss_nanos - author_loss_nanos` (positive = author wins).
    pub public_skill_delta_nanos: Option<i128>,
}

/// Exact integer denominator & Manski worst-case all-county selection audit for one author.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SelectionAuditReport {
    pub author: String,
    pub assigned_slots: usize,
    pub fallback_slots: usize,
    pub void_slots: usize,
    pub scored_slots: usize,
    pub author_submitted_slots: usize,
    pub void_slot_ids: BTreeSet<String>,
    /// Mean skill gain (`baseline_loss - author_loss`) over scored public cells (nanonats).
    pub public_cells_mean_delta_nanos: i128,
    /// Exact worst-case lower bound on mean all-county skill gain (placing all void slots at `-loss_bound`).
    pub all_cells_delta_lower_nanos: i128,
    /// Exact worst-case upper bound on mean all-county skill gain (placing all void slots at `+loss_bound`).
    pub all_cells_delta_upper_nanos: i128,
    /// `false` whenever `void_slots > 0`: never earns an all-county statement!
    pub all_county_statement_permitted: bool,
    /// Required honesty-loop qualification (`Some("on eligible public cells")` whenever `void_slots > 0`).
    pub required_qualification: Option<&'static str>,
}

/// Audit an author's cohort under public-cell suppression, computing exact denominators and
/// worst-case Manski all-county bounds in pure `i128` arithmetic (`GATE-SCORE-01`, `ADR-FCST-10`).
pub fn audit_selection_cohort(
    author: impl Into<String>,
    slots: &[SelectionSlotRecord],
    max_abs_delta_bound_nanos: i128,
    sink: &mut dyn ScoreTraceSink,
) -> Result<SelectionAuditReport, ScoreRefusal> {
    if slots.is_empty() {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "slots".to_owned(),
            detail: "selection cohort must contain at least one slot".to_owned(),
        });
    }
    if max_abs_delta_bound_nanos <= 0 {
        return Err(ScoreRefusal::ScoreOutsideLossSpan {
            field: "max_abs_delta_bound_nanos".to_owned(),
            detail: "registered bounded loss span must be strictly positive".to_owned(),
        });
    }

    let author_name = author.into();
    let assigned_slots = slots.len();
    let mut fallback_slots = 0usize;
    let mut void_slots = 0usize;
    let mut scored_slots = 0usize;
    let mut author_submitted_slots = 0usize;
    let mut void_slot_ids = BTreeSet::new();
    let mut public_delta_sum: i128 = 0;

    for slot in slots {
        if slot.used_fallback {
            fallback_slots += 1;
        }
        if slot.author_submitted {
            author_submitted_slots += 1;
        }
        match slot.public_status {
            CellPublicStatus::VoidSuppressed => {
                void_slots += 1;
                void_slot_ids.insert(slot.slot_id.clone());
            }
            CellPublicStatus::ObservedPublic { .. } => {
                let delta = slot.public_skill_delta_nanos.ok_or_else(|| {
                    ScoreRefusal::NonCanonicalScalar {
                        field: format!("slot.{}.public_skill_delta_nanos", slot.slot_id),
                        detail: "observed public slot missing skill delta".to_owned(),
                    }
                })?;
                if delta.abs() > max_abs_delta_bound_nanos {
                    return Err(ScoreRefusal::ScoreOutsideLossSpan {
                        field: format!("slot.{}.public_skill_delta_nanos", slot.slot_id),
                        detail: format!(
                            "slot delta {delta} exceeds registered bound ±{max_abs_delta_bound_nanos}"
                        ),
                    });
                }
                scored_slots += 1;
                public_delta_sum += delta;
            }
        }
    }

    if scored_slots == 0 {
        return Err(ScoreRefusal::ScoreOutsideLossSpan {
            field: "scored_slots".to_owned(),
            detail: "cohort has zero scored public cells".to_owned(),
        });
    }

    let public_cells_mean_delta_nanos =
        div_round_nearest_i128(public_delta_sum, scored_slots as i128);
    let void_mass = (void_slots as i128) * max_abs_delta_bound_nanos;
    let all_cells_delta_lower_nanos =
        div_round_nearest_i128(public_delta_sum - void_mass, assigned_slots as i128);
    let all_cells_delta_upper_nanos =
        div_round_nearest_i128(public_delta_sum + void_mass, assigned_slots as i128);

    let all_county_statement_permitted = void_slots == 0;
    let required_qualification = if void_slots > 0 {
        Some("on eligible public cells")
    } else {
        None
    };

    let report = SelectionAuditReport {
        author: author_name.clone(),
        assigned_slots,
        fallback_slots,
        void_slots,
        scored_slots,
        author_submitted_slots,
        void_slot_ids,
        public_cells_mean_delta_nanos,
        all_cells_delta_lower_nanos,
        all_cells_delta_upper_nanos,
        all_county_statement_permitted,
        required_qualification,
    };

    sink.emit(ScoreTraceEvent {
        event: "selection_cohort_audited",
        subject: author_name,
        digest: Digest32::blake3(
            format!(
                "sel:assigned={assigned_slots}:void={void_slots}:scored={scored_slots}:pub={public_cells_mean_delta_nanos}:lo={all_cells_delta_lower_nanos}:hi={all_cells_delta_upper_nanos}"
            )
            .as_bytes(),
        ),
        refusal_code: None,
        detail: format!(
            "void={void_slots}/{assigned_slots} public_delta={public_cells_mean_delta_nanos} bounds=[{all_cells_delta_lower_nanos}, {all_cells_delta_upper_nanos}] all_county_ok={all_county_statement_permitted}"
        ),
    });

    Ok(report)
}

/// Validate a skill claim statement against a [`SelectionAuditReport`] (`FDCARE-REF-229`, exit `3`).
///
/// Enforces:
/// - `forecast::validate_skill_claim_wording` (honesty-loop wording + `"on eligible public cells"`
///   whenever `void_slots > 0`), AND
/// - explicit refusal of all-county phrasing (`"all-county"`, `"all counties"`, `"every county"`,
///   `"unconditional across counties"`) whenever `void_slots > 0`!
pub fn validate_selection_skill_statement(
    report: &SelectionAuditReport,
    claim_text: &str,
    precision_met: bool,
    has_eligible_prospective: bool,
    sink: &mut dyn ScoreTraceSink,
) -> Result<(), ScoreRefusal> {
    if let Err(e) = validate_skill_claim_wording(
        claim_text,
        report.void_slots,
        precision_met,
        has_eligible_prospective,
    ) {
        let err = ScoreRefusal::SkillClaimWording {
            detail: e.to_string(),
        };
        sink.emit(ScoreTraceEvent {
            event: "selection_wording_refused_229",
            subject: report.author.clone(),
            digest: Digest32::blake3(claim_text.as_bytes()),
            refusal_code: Some(229),
            detail: err.to_string(),
        });
        return Err(err);
    }

    if report.void_slots > 0 {
        let lower = claim_text.to_ascii_lowercase();
        for forbidden in [
            "all-county",
            "all counties",
            "every county",
            "unconditional across counties",
        ] {
            if lower.contains(forbidden) {
                let err = ScoreRefusal::SkillClaimWording {
                    detail: format!(
                        "{} void/suppressed slot(s) exist; all-county claim `{forbidden}` is forbidden (ADR-FCST-10)",
                        report.void_slots
                    ),
                };
                sink.emit(ScoreTraceEvent {
                    event: "selection_all_county_refused_229",
                    subject: report.author.clone(),
                    digest: Digest32::blake3(claim_text.as_bytes()),
                    refusal_code: Some(229),
                    detail: err.to_string(),
                });
                return Err(err);
            }
        }
    }

    sink.emit(ScoreTraceEvent {
        event: "selection_wording_accepted",
        subject: report.author.clone(),
        digest: Digest32::blake3(claim_text.as_bytes()),
        refusal_code: None,
        detail: format!("void_slots={} qualified=true", report.void_slots),
    });
    Ok(())
}

/// Shared-void-mask multi-author comparison audit (`GATE-SCORE-01`).
///
/// Proves that when EVERY author shares the EXACT same void mask (`void_slots > 0`), selection
/// bias does NOT cancel: every author retains non-degenerate all-county bounds and the mandatory
/// `"on eligible public cells"` wording qualification!
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SharedVoidMaskAudit {
    pub shared_void_mask_identical: bool,
    pub shared_void_count: usize,
    pub all_authors_require_conditional_wording: bool,
    pub all_authors_preserve_nontrivial_bounds: bool,
    pub reports: Vec<SelectionAuditReport>,
}

/// Audit a multi-author comparison sharing one common void mask (`GATE-SCORE-01`).
pub fn evaluate_shared_void_mask_cohort(
    author_cohorts: &[(&str, &[SelectionSlotRecord])],
    max_abs_delta_bound_nanos: i128,
    sink: &mut dyn ScoreTraceSink,
) -> Result<SharedVoidMaskAudit, ScoreRefusal> {
    if author_cohorts.len() < 2 {
        return Err(ScoreRefusal::NonCanonicalScalar {
            field: "author_cohorts".to_owned(),
            detail: "shared void mask audit requires at least 2 authors".to_owned(),
        });
    }
    let mut reports = Vec::with_capacity(author_cohorts.len());
    for &(name, slots) in author_cohorts {
        reports.push(audit_selection_cohort(
            name,
            slots,
            max_abs_delta_bound_nanos,
            sink,
        )?);
    }
    let first_mask = &reports[0].void_slot_ids;
    let shared_void_mask_identical = reports.iter().all(|r| &r.void_slot_ids == first_mask);
    let shared_void_count = first_mask.len();
    let all_authors_require_conditional_wording = reports.iter().all(|r| {
        !r.all_county_statement_permitted
            && r.required_qualification == Some("on eligible public cells")
    });
    let all_authors_preserve_nontrivial_bounds = reports
        .iter()
        .all(|r| r.all_cells_delta_lower_nanos < r.all_cells_delta_upper_nanos);

    Ok(SharedVoidMaskAudit {
        shared_void_mask_identical,
        shared_void_count,
        all_authors_require_conditional_wording,
        all_authors_preserve_nontrivial_bounds,
        reports,
    })
}

// ============================================================================
// Unit Tests (`unit:fdcare-ledger::score`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::lift::philox::philox4x32_10;

    fn fid(name: &str) -> ForecastId {
        ForecastId::mint(name).expect("valid forecast id slug")
    }

    #[test]
    fn registration_below_min_mass_refuses_228_before_resolution() {
        let mut sink = VecScoreTraceSink::new();
        let min_mass = Ratio::new(1, 100).expect("1/100");
        let bin_domain = AdmissibleDomain::event_log(2, min_mass).expect("binary log domain");

        // 1. Binary p < min_mass (p = 0.0001 = 100ppm < 10_000ppm): refused 228 BEFORE resolution.
        let err_low_p = RegisteredEventForecast::register_binary(
            fid("fcst-101"),
            100,
            bin_domain,
            &mut sink,
        )
        .expect_err("p < min_mass must refuse 228");
        assert_eq!(err_low_p.code(), 228);
        assert_eq!(err_low_p.exit_code(), 3);
        let cat = err_low_p.to_catalog_refusal().expect("catalog refusal 228");
        assert_eq!(cat.code().as_u16(), 228);
        assert_eq!(cat.exit().as_u8(), 3);
        assert!(
            cat.fix_hint()
                .contains("declare a covering span, or an admissible domain, before resolution")
        );

        // 2. Binary 1 - p < min_mass (p = 0.9999 -> 1 - p = 100ppm < 10_000ppm): refused 228!
        let err_low_comp = RegisteredEventForecast::register_binary(
            fid("fcst-102"),
            999_900,
            bin_domain,
            &mut sink,
        )
        .expect_err("1 - p < min_mass must refuse 228");
        assert_eq!(err_low_comp.code(), 228);
        assert_eq!(err_low_comp.exit_code(), 3);

        // 3. Binary exact boundary (p = 0.01 = 10_000ppm, 1 - p = 0.99 = 990_000ppm): admitted!
        let ok_edge = RegisteredEventForecast::register_binary(
            fid("fcst-103"),
            10_000,
            bin_domain,
            &mut sink,
        )
        .expect("exact min_mass boundary admitted");
        assert_eq!(ok_edge.probs_ppm(), &[10_000, 990_000]);

        // 4. Multi-outcome (k = 4, min_mass = 5/100 = 50_000ppm): ANY admissible outcome < min_mass refuses 228!
        let multi_domain =
            AdmissibleDomain::event_log(4, Ratio::new(5, 100).expect("5/100")).expect("4-way");
        let err_multi = RegisteredEventForecast::register(
            fid("fcst-104"),
            vec![400_000, 300_000, 260_000, 40_000],
            multi_domain,
            &mut sink,
        )
        .expect_err("4th outcome 40_000ppm < 50_000ppm must refuse 228");
        assert_eq!(err_multi.code(), 228);
        assert_eq!(err_multi.exit_code(), 3);
    }

    #[test]
    fn binary_and_multi_outcome_kats_separate_event_prob_from_observed_outcome_prob() {
        let mut sink = VecScoreTraceSink::new();
        let bin_log =
            AdmissibleDomain::event_log(2, Ratio::new(1, 100).expect("1/100")).expect("bin log");
        let bin_brier = AdmissibleDomain::event_brier(2).expect("bin brier");

        // Binary forecast: P(event=0) = 0.25, P(absent=1) = 0.75.
        let reg_log = RegisteredEventForecast::register_binary(
            fid("fcst-201"),
            250_000,
            bin_log,
            &mut sink,
        )
        .expect("reg log");

        let res_event = score_registered_event(&reg_log, 0, &mut sink).expect("score o=0");
        assert_eq!(res_event.focal_event_prob_ppm(), 250_000);
        assert_eq!(res_event.registered_mass_ppm(), 250_000);
        assert_eq!(format_fixed_9(res_event.raw_score_nanos()), "1.386294361");

        // When event does NOT occur (observed = 1), scorer MUST score P(observed)=0.75, NOT P(event)=0.25!
        let res_absent = score_registered_event(&reg_log, 1, &mut sink).expect("score o=1");
        assert_eq!(res_absent.focal_event_prob_ppm(), 250_000);
        assert_eq!(res_absent.registered_mass_ppm(), 750_000);
        assert_ne!(res_absent.raw_score_nanos(), res_event.raw_score_nanos());
        assert_eq!(format_fixed_9(res_absent.raw_score_nanos()), "0.287682072");

        // Binary Brier: (p - o)^2 -> (0.25 - 1)^2 = 0.5625 when o=0; (0.25 - 0)^2 = 0.0625 when o=1.
        let reg_brier = RegisteredEventForecast::register_binary(
            fid("fcst-202"),
            250_000,
            bin_brier,
            &mut sink,
        )
        .expect("reg brier");
        assert_eq!(
            score_registered_event(&reg_brier, 0, &mut sink)
                .expect("brier 0")
                .raw_score_nanos(),
            562_500_000
        );
        assert_eq!(
            score_registered_event(&reg_brier, 1, &mut sink)
                .expect("brier 1")
                .raw_score_nanos(),
            62_500_000
        );

        // Multi-outcome (k = 4): [0.10, 0.20, 0.55, 0.15], observed outcome = 2 (mass 0.55 != focal 0.10).
        let multi_log =
            AdmissibleDomain::event_log(4, Ratio::new(5, 100).expect("5/100")).expect("4-way log");
        let reg_m = RegisteredEventForecast::register(
            fid("fcst-203"),
            vec![100_000, 200_000, 550_000, 150_000],
            multi_log,
            &mut sink,
        )
        .expect("reg multi");
        let res_m = score_registered_event(&reg_m, 2, &mut sink).expect("score multi o=2");
        assert_eq!(res_m.focal_event_prob_ppm(), 100_000);
        assert_eq!(res_m.registered_mass_ppm(), 550_000);
        assert_eq!(format_fixed_9(res_m.raw_score_nanos()), "0.597837001");

        // Multi-outcome Brier: (0.10)^2 + (0.20)^2 + (0.55 - 1)^2 + (0.15)^2 = 0.01 + 0.04 + 0.2025 + 0.0225 = 0.2750.
        let multi_brier = AdmissibleDomain::event_brier(4).expect("4-way brier");
        let reg_mb = RegisteredEventForecast::register(
            fid("fcst-204"),
            vec![100_000, 200_000, 550_000, 150_000],
            multi_brier,
            &mut sink,
        )
        .expect("reg multi brier");
        assert_eq!(
            score_registered_event(&reg_mb, 2, &mut sink)
                .expect("multi brier o=2")
                .raw_score_nanos(),
            275_000_000
        );
    }

    #[test]
    fn clipping_counterexample_fixture_exact_values_and_refusal() {
        let mut sink = VecScoreTraceSink::new();
        let w = evaluate_clipping_counterexample_witness(&mut sink).expect("witness");
        assert_eq!(w.lie_q0_expected_loss_nanos, 460_517);
        assert_eq!(w.truth_expected_loss_nanos, 560_512);
        assert_eq!(w.lie_q0_formatted, "0.000460517");
        assert_eq!(w.truth_formatted, "0.000560512");
        assert!(w.lie_strictly_beats_truth);
        assert!(w.unrestricted_q0_refused_228);
        assert!(w.unrestricted_truth_refused_228);
    }

    #[test]
    fn post_resolution_clip_is_refused_and_philox_proptest_preserves_resolved_values_unchanged() {
        let mut sink = VecScoreTraceSink::new();
        let floors = [
            Ratio::new(1, 1000).expect("1/1000"),
            Ratio::new(1, 200).expect("1/200"),
            Ratio::new(1, 100).expect("1/100"),
            Ratio::new(1, 20).expect("1/20"),
        ];
        let mut admitted = 0usize;
        let mut refused_228 = 0usize;

        for trial in 0_u32..2_000 {
            let r = philox4x32_10([trial, 0, 0x219, 0x5C0E], [0xFDC0_0219, 0xA1B2_C3D4]);
            let k = 2 + (r[0] as usize % 5); // k in 2..=6
            let floor = floors[(r[1] as usize) % floors.len()];
            let domain = AdmissibleDomain::event_log(k, floor).expect("valid domain");

            // Half trials draw guaranteed in-domain simplex weights; half draw unrestricted weights
            // that frequently violate min_mass (including 0-mass and tiny-tail forecasts).
            let mut probs_ppm = vec![0_u32; k];
            if trial % 2 == 0 {
                let min_ppm = ((floor.num * u64::from(PPM_SCALE)).div_ceil(floor.den)) as u32;
                let slack = PPM_SCALE - min_ppm * (k as u32);
                let mut rem = slack;
                for (i, slot) in probs_ppm.iter_mut().enumerate() {
                    let add = if i + 1 == k {
                        rem
                    } else {
                        let w = philox4x32_10([trial, i as u32 + 1, 7, 11], [0x1111, 0x2222])[0];
                        let take = if rem == 0 { 0 } else { w % (rem + 1) };
                        rem -= take;
                        take
                    };
                    *slot = min_ppm + add;
                }
            } else {
                let mut rem = PPM_SCALE;
                for (i, slot) in probs_ppm.iter_mut().enumerate() {
                    let take = if i + 1 == k {
                        rem
                    } else {
                        let w = philox4x32_10([trial, i as u32 + 1, 13, 17], [0x3333, 0x4444])[0];
                        let v = if rem == 0 { 0 } else { w % (rem + 1) };
                        rem -= v;
                        v
                    };
                    *slot = take;
                }
            }

            let any_below = probs_ppm.iter().any(|&p| !floor.allows_prob_ppm(p));
            let reg_res = RegisteredEventForecast::register(
                fid(&format!("prop-{trial:04}")),
                probs_ppm.clone(),
                domain,
                &mut sink,
            );

            if any_below {
                let err = reg_res.expect_err("out-of-domain forecast MUST refuse 228");
                assert_eq!(err.code(), 228);
                refused_228 += 1;
            } else {
                let reg = reg_res.expect("in-domain forecast MUST register");
                let observed = (r[2] as usize) % k;
                let resolved = score_registered_event(&reg, observed, &mut sink).expect("resolve");
                let expected_unclipped =
                    neg_ln_nanos(u128::from(probs_ppm[observed]), u128::from(PPM_SCALE))
                        .expect("exact unclipped -ln");
                assert_eq!(resolved.raw_score_nanos(), expected_unclipped);

                // Unchanged value passes through verify_unclipped_post_resolution identically:
                let receipt = verify_unclipped_post_resolution(
                    &reg,
                    &resolved,
                    resolved.raw_score_nanos(),
                    &mut sink,
                )
                .expect("unchanged resolved score passes");
                assert_eq!(receipt.score_nanos, expected_unclipped);

                // Any post-resolution clip/clamp/saturation (cap at 1.0 nat, floor at 0, or ±1 nanonat) MUST refuse 228!
                let clipped_down = resolved.raw_score_nanos() - 1;
                let clipped_up = resolved.raw_score_nanos() + 1;
                let err_dn = verify_unclipped_post_resolution(&reg, &resolved, clipped_down, &mut sink)
                    .expect_err("post-resolution clip down MUST refuse 228");
                let err_up = verify_unclipped_post_resolution(&reg, &resolved, clipped_up, &mut sink)
                    .expect_err("post-resolution clamp up MUST refuse 228");
                assert_eq!(err_dn.code(), 228);
                assert_eq!(err_up.code(), 228);
                admitted += 1;
            }
        }

        assert!(admitted >= 1_000, "expected >= 1000 in-domain trials, got {admitted}");
        assert!(refused_228 > 0, "expected out-of-domain trials refused 228");

        // Also verify 500 Philox4x32-10 Brier trials (binary + multi-outcome, including 0-mass
        // endpoints): every resolved Brier score passes through unchanged and refuses ±1 clipping (228).
        for trial in 0_u32..500 {
            let r = philox4x32_10([trial, 1, 0x219, 0xB81E], [0xFDC0_B81E, 0x5678_9ABC]);
            let k = 2 + (r[0] as usize % 5);
            let domain = AdmissibleDomain::event_brier(k).expect("brier domain");
            let mut probs_ppm = vec![0_u32; k];
            let mut rem = PPM_SCALE;
            for (i, slot) in probs_ppm.iter_mut().enumerate() {
                let take = if i + 1 == k {
                    rem
                } else {
                    let w = philox4x32_10([trial, i as u32 + 10, 19, 23], [0x5555, 0x6666])[0];
                    let v = if rem == 0 { 0 } else { w % (rem + 1) };
                    rem -= v;
                    v
                };
                *slot = take;
            }
            let reg = RegisteredEventForecast::register(
                fid(&format!("prop-brier-{trial:04}")),
                probs_ppm,
                domain,
                &mut sink,
            )
            .expect("brier admits full simplex");
            let observed = (r[1] as usize) % k;
            let resolved = score_registered_event(&reg, observed, &mut sink).expect("brier resolve");
            let receipt = verify_unclipped_post_resolution(
                &reg,
                &resolved,
                resolved.raw_score_nanos(),
                &mut sink,
            )
            .expect("unchanged Brier score passes");
            assert_eq!(receipt.score_nanos, resolved.raw_score_nanos());
            assert_eq!(
                verify_unclipped_post_resolution(
                    &reg,
                    &resolved,
                    resolved.raw_score_nanos() + 1,
                    &mut sink,
                )
                .expect_err("post-resolution Brier modification must refuse 228")
                .code(),
                228
            );
        }
    }

    #[test]
    fn selection_fixture_enforces_eligible_public_cells_and_persists_under_shared_void_mask() {
        let mut sink = VecScoreTraceSink::new();
        let bound = 1_000_000_000_i128; // ±1.000000000 nat/unit registered loss span

        // 10 county-month slots: 6 public cells above suppression threshold (>= 10 deaths) where
        // Author A wins (+200M nanos each); 4 suppressed cells (< 10 deaths) that are VoidSuppressed.
        let make_cohort = |pub_gain: i128| -> Vec<SelectionSlotRecord> {
            let mut v = Vec::new();
            for i in 1..=6 {
                v.push(SelectionSlotRecord {
                    slot_id: format!("county-pub-{i}"),
                    public_status: CellPublicStatus::ObservedPublic { count: 15 + i },
                    used_fallback: false,
                    author_submitted: true,
                    public_skill_delta_nanos: Some(pub_gain),
                });
            }
            for i in 1..=4 {
                v.push(SelectionSlotRecord {
                    slot_id: format!("county-sup-{i}"),
                    public_status: CellPublicStatus::VoidSuppressed,
                    used_fallback: false,
                    author_submitted: true,
                    public_skill_delta_nanos: None,
                });
            }
            v
        };

        let author_a_slots = make_cohort(200_000_000);
        let author_b_slots = make_cohort(50_000_000);
        let report_a = audit_selection_cohort("author-A", &author_a_slots, bound, &mut sink)
            .expect("audit A");
        assert_eq!(report_a.assigned_slots, 10);
        assert_eq!(report_a.void_slots, 4);
        assert_eq!(report_a.scored_slots, 6);
        assert_eq!(report_a.public_cells_mean_delta_nanos, 200_000_000);
        // Worst-case all-county bounds: (6*0.2 - 4*1.0)/10 = -0.28, (6*0.2 + 4*1.0)/10 = +0.52.
        assert_eq!(report_a.all_cells_delta_lower_nanos, -280_000_000);
        assert_eq!(report_a.all_cells_delta_upper_nanos, 520_000_000);
        assert!(!report_a.all_county_statement_permitted);
        assert_eq!(report_a.required_qualification, Some("on eligible public cells"));

        // Qualified wording passes:
        assert!(
            validate_selection_skill_statement(
                &report_a,
                "registered forecasts of county mortality in lane WONDER beat baseline BL-D0 by 0.200 with e-value 24.5 over 12 release epochs on eligible public cells",
                true,
                true,
                &mut sink,
            )
            .is_ok()
        );

        // Unqualified statement refuses 229:
        let err_unqual = validate_selection_skill_statement(
            &report_a,
            "registered forecasts of county mortality in lane WONDER beat baseline BL-D0 by 0.200 with e-value 24.5 over 12 release epochs",
            true,
            true,
            &mut sink,
        )
        .expect_err("omitting 'on eligible public cells' must refuse 229");
        assert_eq!(err_unqual.code(), 229);
        assert_eq!(err_unqual.exit_code(), 3);

        // All-county claim refuses 229 even if it also mentions public cells:
        let err_all_county = validate_selection_skill_statement(
            &report_a,
            "registered forecasts beat baseline all-county across all counties on eligible public cells",
            true,
            true,
            &mut sink,
        )
        .expect_err("all-county claim with void slots must refuse 229");
        assert_eq!(err_all_county.code(), 229);

        // Shared void mask across multiple authors: bounds & conditional wording MUST persist!
        let shared = evaluate_shared_void_mask_cohort(
            &[("author-A", &author_a_slots), ("author-B", &author_b_slots)],
            bound,
            &mut sink,
        )
        .expect("shared void mask audit");
        assert!(shared.shared_void_mask_identical);
        assert_eq!(shared.shared_void_count, 4);
        assert!(shared.all_authors_require_conditional_wording);
        assert!(shared.all_authors_preserve_nontrivial_bounds);
    }
}
