//! Provenance: frankensim crates/fs-eproc/src/lib.rs @ 09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23;
//!   blob 05a630024cd72edc8518f0e1ae3fbf572be6dbff; lines 842; stack_row FD-FSIM-LIFT; lift_id L-04;
//!   licence MIT-with-OpenAI-Anthropic-Rider (carried unmodified in repository LICENSE);
//!   Changes: un-gated `pub mod hardening;` (origin line 27); rewrote `use fs_math::det;` to `use crate::lift::det;` (origin line 32); omitted `#[cfg(test)] mod tests` (origin lines 506..842) calling `fs_obs`/`fs_rand`;
//!   Left out: `fs_obs`-dependent unit tests (origin lines 506..842) and dev-dependencies `fs-obs`, `fs-surrogate`, `fs-rand` (plan §30.7, X2 §3.7).
//!
//! fs-eproc — anytime-valid inference (plan §9.6, Bet 5): betting
//! e-processes, mixture confidence sequences, e-value arithmetic, and e-BH.
//!
//! # Why this exists
//! Classical tests are valid only at a FIXED sample size; an optimizer that
//! peeks and stops when it likes destroys their guarantees. An e-process is
//! valid at EVERY stopping time simultaneously (Ville's inequality:
//! P(∃t: E_t ≥ 1/α) ≤ α under the null), so ASCENT may monitor continuously
//! and kill candidates the moment evidence crosses threshold — the
//! statistical heart of e-racing and anytime-valid UQ stopping.
//!
//! # Validity is structural
//! The betting construction multiplies wealth by (1 + λ_t·(x_t − m)) with a
//! PREDICTABLE λ_t in the admissible range — under H₀ (mean m), wealth is a
//! nonnegative supermartingale REGARDLESS of the betting strategy. Strategy
//! choice affects POWER only. Our plug-in strategy follows the
//! Waudby-Smith–Ramdas lineage (empirical mean/variance, clipped).
//!
//! # Determinism
//! e-trajectories use fs-math strict functions only — combined with fs-rand
//! logical-identity streams, every tournament is bit-replayable from its
//! seed (Bet 8's reproducible-racing requirement).

/// Likelihood-mixture inference for binary compliance outcomes.
pub mod bernoulli;

// #[cfg(feature = "conformal-hardening")] // L-04: always compiled in fdcare-core S0.
pub mod hardening;

use core::fmt;

use crate::lift::det;

/// Crate version, re-exported for provenance stamping.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn assert_valid_alpha(alpha: f64) {
    assert!(
        alpha.is_finite() && alpha > 0.0 && alpha < 1.0,
        "alpha must be finite and lie strictly inside (0,1); got {alpha}"
    );
}

fn assert_log_e_values(log_e: &[f64]) {
    assert!(
        log_e.iter().all(|value| !value.is_nan()),
        "log e-values must not contain NaN"
    );
}

// ---------------------------------------------------------------------------
// Betting e-process for bounded outcomes.
// ---------------------------------------------------------------------------

/// One-sided betting e-process testing H₀: mean(X) ≤ `null_mean` against
/// "mean is LARGER", for outcomes in [0, 1]. (Race two candidates by feeding
/// their declared-span-normalized difference with null mean 1/2 — see
/// [`PairwiseRace`].)
#[derive(Debug, Clone)]
pub struct BettingEProcess {
    null_mean: f64,
    /// log of the wealth (e-value) — log-space avoids overflow at huge e.
    log_wealth: f64,
    /// Running count and moments for the predictable plug-in bet.
    n: u64,
    sum: f64,
    sum_sq: f64,
    /// Fraction of the maximal admissible bet to use (default 0.5 — the
    /// "half-Kelly"-style hedge that trades a little power for robustness).
    aggressiveness: f64,
}

impl BettingEProcess {
    /// Create a fresh process for H₀: mean ≤ `null_mean`, outcomes ∈ [0,1].
    ///
    /// # Panics
    /// If `null_mean` is not strictly inside (0, 1).
    #[must_use]
    pub fn new(null_mean: f64) -> Self {
        assert!(
            null_mean.is_finite() && null_mean > 0.0 && null_mean < 1.0,
            "null mean must lie strictly inside (0,1); got {null_mean}"
        );
        BettingEProcess {
            null_mean,
            log_wealth: 0.0,
            n: 0,
            sum: 0.0,
            sum_sq: 0.0,
            aggressiveness: 0.5,
        }
    }

    /// The predictable bet for the NEXT observation (computed from data seen
    /// so far only — predictability is what makes validity structural).
    fn next_lambda(&self) -> f64 {
        // Plug-in: bet proportional to (μ̂ − m)/σ̂², clipped inside the
        // admissible range scaled by `aggressiveness`. Regularized moments
        // (add a pseudo-observation at the null) keep early bets tame.
        let n = self.n as f64;
        let mu = (self.sum + self.null_mean) / (n + 1.0);
        let var = ((self.sum_sq + self.null_mean * self.null_mean) / (n + 1.0) - mu * mu).max(1e-4);
        let raw = (mu - self.null_mean) / var;
        let cap = self.aggressiveness / self.null_mean.max(1.0 - self.null_mean);
        raw.clamp(0.0, cap) // one-sided: never bet on "smaller"
    }

    /// Observe one outcome; returns the updated log e-value.
    ///
    /// # Panics
    /// If `x` is outside [0, 1] (the boundedness the guarantee rests on —
    /// feeding unbounded data here would VOID validity, so it is refused).
    pub fn observe(&mut self, x: f64) -> f64 {
        assert!(
            (0.0..=1.0).contains(&x),
            "outcome {x} outside [0,1] voids the guarantee"
        );
        let lambda = self.next_lambda();
        // Wealth *= 1 + λ(x − m); log-space via strict ln (argument is
        // ≥ 1 − aggressiveness > 0 by the λ cap, so ln is safe).
        self.log_wealth += det::ln(lambda.mul_add(x - self.null_mean, 1.0));
        self.n += 1;
        self.sum += x;
        self.sum_sq += x * x;
        self.log_wealth
    }

    /// Current e-value (wealth). May be +∞-adjacent for huge evidence; use
    /// [`Self::log_e_value`] in thresholds.
    #[must_use]
    pub fn e_value(&self) -> f64 {
        det::exp(self.log_wealth)
    }

    /// Current log e-value.
    #[must_use]
    pub fn log_e_value(&self) -> f64 {
        self.log_wealth
    }

    /// Has evidence crossed `1/alpha` (the Ville threshold for level α)?
    #[must_use]
    pub fn rejects_at(&self, alpha: f64) -> bool {
        assert_valid_alpha(alpha);
        self.log_wealth >= -det::ln(alpha)
    }

    /// Observations consumed.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.n
    }

    /// True before any observation.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

// ---------------------------------------------------------------------------
// Pairwise racing (the e-racing primitive).
// ---------------------------------------------------------------------------

/// Race candidate A against candidate B on paired noisy scores where LOWER
/// is better (losses). A declared support `s` maps the raw difference to
/// `d = ((b - a) / s + 1) / 2` in `[0, 1]`, feeding a betting e-process
/// with null mean 1/2: evidence accumulates that A beats B. Out-of-support
/// observations are refused because clipping would change the estimand.
#[derive(Debug, Clone)]
pub struct PairwiseRace {
    proc: BettingEProcess,
    loss_span: LossSpan,
}

/// Finite positive support bound for an absolute paired-loss difference.
/// Construction is checked so a race cannot carry a malformed scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LossSpan(f64);

impl Eq for LossSpan {}

impl LossSpan {
    /// Unit span for already-normalized losses.
    pub const ONE: Self = Self(1.0);

    /// Validate a raw span.
    ///
    /// # Errors
    /// [`PairwiseInputError::InvalidLossSpan`] unless `span` is finite
    /// and strictly positive.
    pub fn new(span: f64) -> Result<Self, PairwiseInputError> {
        if !span.is_finite() || span <= 0.0 {
            return Err(PairwiseInputError::InvalidLossSpan {
                span_bits: span.to_bits(),
            });
        }
        Ok(Self(span))
    }

    /// The checked raw span.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }
}

/// A paired-loss observation that cannot support the claimed e-process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairwiseInputError {
    /// The declared maximum absolute paired-loss difference is invalid.
    InvalidLossSpan {
        /// IEEE-754 bits of the rejected span.
        span_bits: u64,
    },
    /// At least one loss is non-finite.
    NonFiniteLoss {
        /// IEEE-754 bits of candidate A's loss.
        loss_a_bits: u64,
        /// IEEE-754 bits of candidate B's loss.
        loss_b_bits: u64,
    },
    /// Subtracting two finite losses overflowed.
    NonFiniteDifference {
        /// IEEE-754 bits of candidate A's loss.
        loss_a_bits: u64,
        /// IEEE-754 bits of candidate B's loss.
        loss_b_bits: u64,
    },
    /// The observed paired difference exceeds its declared support.
    DifferenceOutOfRange {
        /// IEEE-754 bits of `loss_b - loss_a`.
        difference_bits: u64,
        /// IEEE-754 bits of the checked declared span.
        span_bits: u64,
    },
}

impl fmt::Display for PairwiseInputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            PairwiseInputError::InvalidLossSpan { span_bits } => write!(
                f,
                "pairwise loss span must be finite and positive; got {}",
                f64::from_bits(span_bits)
            ),
            PairwiseInputError::NonFiniteLoss {
                loss_a_bits,
                loss_b_bits,
            } => write!(
                f,
                "pairwise losses must be finite; got ({}, {})",
                f64::from_bits(loss_a_bits),
                f64::from_bits(loss_b_bits)
            ),
            PairwiseInputError::NonFiniteDifference {
                loss_a_bits,
                loss_b_bits,
            } => write!(
                f,
                "finite pairwise losses overflowed during subtraction: ({}, {})",
                f64::from_bits(loss_a_bits),
                f64::from_bits(loss_b_bits)
            ),
            PairwiseInputError::DifferenceOutOfRange {
                difference_bits,
                span_bits,
            } => write!(
                f,
                "paired-loss difference {} exceeds declared span {}",
                f64::from_bits(difference_bits),
                f64::from_bits(span_bits)
            ),
        }
    }
}

impl std::error::Error for PairwiseInputError {}

impl PairwiseRace {
    /// Fresh race with a fixed, checked paired-loss support.
    #[must_use]
    pub fn new(loss_span: LossSpan) -> Self {
        PairwiseRace {
            proc: BettingEProcess::new(0.5),
            loss_span,
        }
    }

    /// Observe one paired `(loss_a, loss_b)` evaluation. The declared
    /// span maps the raw difference linearly to `[0, 1]`; values outside
    /// that support are refused rather than clipped into a different
    /// estimand.
    ///
    /// # Errors
    /// Non-finite losses, subtraction overflow, or a paired difference
    /// outside the declared span. On error, wealth is unchanged.
    pub fn observe(&mut self, loss_a: f64, loss_b: f64) -> Result<(), PairwiseInputError> {
        if !loss_a.is_finite() || !loss_b.is_finite() {
            return Err(PairwiseInputError::NonFiniteLoss {
                loss_a_bits: loss_a.to_bits(),
                loss_b_bits: loss_b.to_bits(),
            });
        }
        let difference = loss_b - loss_a;
        if !difference.is_finite() {
            return Err(PairwiseInputError::NonFiniteDifference {
                loss_a_bits: loss_a.to_bits(),
                loss_b_bits: loss_b.to_bits(),
            });
        }
        if difference.abs() > self.loss_span.get() {
            return Err(PairwiseInputError::DifferenceOutOfRange {
                difference_bits: difference.to_bits(),
                span_bits: self.loss_span.get().to_bits(),
            });
        }
        let d = f64::midpoint(difference / self.loss_span.get(), 1.0);
        let _ = self.proc.observe(d);
        Ok(())
    }

    /// Declared maximum absolute paired-loss difference.
    #[must_use]
    pub fn loss_span(&self) -> LossSpan {
        self.loss_span
    }

    /// Does the race declare "A beats B" at level α?
    #[must_use]
    pub fn a_beats_b(&self, alpha: f64) -> bool {
        self.proc.rejects_at(alpha)
    }

    /// Current log e-value of "A beats B".
    #[must_use]
    pub fn log_e_value(&self) -> f64 {
        self.proc.log_e_value()
    }
}

// ---------------------------------------------------------------------------
// Gaussian (sub-Gaussian) mixture confidence sequence.
// ---------------------------------------------------------------------------

/// Robbins' normal-mixture confidence sequence for the mean of sub-Gaussian
/// observations with parameter `sigma`: time-uniform coverage
/// P(∀t: μ ∈ CS_t) ≥ 1 − α. The closed-form radius is
/// √( (tσ² + ρ)/t² · ( ln((tσ² + ρ)/ρ) + 2 ln(1/α) ) ).
#[derive(Debug, Clone)]
pub struct GaussianMixtureCs {
    sigma: f64,
    rho: f64,
    alpha: f64,
    n: u64,
    sum: f64,
}

impl GaussianMixtureCs {
    /// New CS at level `alpha` for sub-Gaussian-`sigma` data; `rho > 0` tunes
    /// WHERE the boundary is tightest (≈ the sample size you care about ×σ²).
    ///
    /// # Panics
    /// On non-positive `sigma`/`rho` or `alpha` outside (0,1).
    #[must_use]
    pub fn new(sigma: f64, rho: f64, alpha: f64) -> Self {
        assert!(
            sigma.is_finite() && sigma > 0.0 && rho.is_finite() && rho > 0.0,
            "sigma/rho must be finite and positive"
        );
        assert_valid_alpha(alpha);
        GaussianMixtureCs {
            sigma,
            rho,
            alpha,
            n: 0,
            sum: 0.0,
        }
    }

    /// Observe a value.
    pub fn observe(&mut self, x: f64) {
        assert!(
            x.is_finite(),
            "confidence-sequence observation must be finite"
        );
        let next_n = self.n.checked_add(1).expect("observation count overflow");
        let next_sum = self.sum + x;
        assert!(
            next_sum.is_finite(),
            "confidence-sequence running sum overflowed"
        );
        self.n = next_n;
        self.sum = next_sum;
    }

    /// Current interval (center, radius); `None` before any data.
    #[must_use]
    pub fn interval(&self) -> Option<(f64, f64)> {
        if self.n == 0 {
            return None;
        }
        let t = self.n as f64;
        let v = t * self.sigma * self.sigma + self.rho;
        let radius = det::sqrt(v * (det::ln(v / self.rho) + 2.0 * det::ln(1.0 / self.alpha))) / t;
        Some((self.sum / t, radius))
    }

    /// The two-sided e-value for H₀: mean = `m` (the mixture martingale
    /// itself — usable in e-value arithmetic).
    #[must_use]
    pub fn e_value_for(&self, m: f64) -> f64 {
        assert!(m.is_finite(), "null mean must be finite");
        if self.n == 0 {
            return 1.0;
        }
        let t = self.n as f64;
        let s = self.sum - m * t;
        let v = t * self.sigma * self.sigma + self.rho;
        det::sqrt(self.rho / v) * det::exp(s * s / (2.0 * v))
    }

    /// Observations consumed.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.n
    }

    /// True before any observation.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

// ---------------------------------------------------------------------------
// e-value arithmetic and e-BH.
// ---------------------------------------------------------------------------

/// Combine INDEPENDENT e-values by product (evidence multiplies).
#[must_use]
pub fn combine_product(log_e: &[f64]) -> f64 {
    assert_log_e_values(log_e);
    assert!(
        !(log_e.contains(&f64::INFINITY) && log_e.contains(&f64::NEG_INFINITY)),
        "a product containing both zero and infinite e-values is indeterminate"
    );
    log_e.iter().sum()
}

/// Combine ARBITRARILY DEPENDENT e-values by averaging (always valid —
/// the mixture is an e-value whatever the dependence). Input/output in
/// log space; computed with a max-shift for stability.
#[must_use]
pub fn combine_average(log_e: &[f64]) -> f64 {
    if log_e.is_empty() {
        return 0.0;
    }
    assert_log_e_values(log_e);
    if log_e.contains(&f64::INFINITY) {
        return f64::INFINITY;
    }
    if log_e.iter().all(|value| *value == f64::NEG_INFINITY) {
        return f64::NEG_INFINITY;
    }
    let m = log_e.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let sum_exp: f64 = log_e.iter().map(|&l| det::exp(l - m)).sum();
    m + det::ln(sum_exp / log_e.len() as f64)
}

/// An e-value's implied p-value bound: p ≤ 1/e (Markov).
#[must_use]
pub fn e_to_p(log_e: f64) -> f64 {
    assert!(!log_e.is_nan(), "log e-value must not be NaN");
    det::exp(-log_e).min(1.0)
}

/// e-BH (Wang–Ramdas): given m log-e-values, control FDR at level α by
/// rejecting the k̂ hypotheses with largest e-values, where
/// k̂ = max{k : e_(k) ≥ m/(α·k)} (e_(k) the k-th LARGEST). Valid under
/// ARBITRARY dependence between the e-values. Returns rejected indices.
#[must_use]
pub fn e_benjamini_hochberg(log_e: &[f64], alpha: f64) -> Vec<usize> {
    assert_valid_alpha(alpha);
    assert_log_e_values(log_e);
    let m = log_e.len();
    if m == 0 {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..m).collect();
    // Deterministic tie-breaking: by (descending e, ascending index).
    order.sort_by(|&a, &b| log_e[b].total_cmp(&log_e[a]).then(a.cmp(&b)));
    let mut k_hat = 0;
    for (rank0, &idx) in order.iter().enumerate() {
        let k = rank0 + 1;
        let threshold = det::ln(m as f64 / (alpha * k as f64));
        if log_e[idx] >= threshold {
            k_hat = k;
        }
    }
    order.truncate(k_hat);
    order.sort_unstable();
    order
}
