//! Exact queueing, cooler pooling, Erlang-A contact comparator, and `M_t/G/∞`
//! occupancy tail kernels for `GATE-OPS-01` (plan §16.5, §16.7, §16.13, App. D.6–D.7).
//!
//! Pure, Cx-free, `#![forbid(unsafe_code)]`, zero external dependencies.
//! All physical/queue inputs are carried in validated domain types (`INV-UNIT-1`).

#![forbid(unsafe_code)]

use std::f64::consts::PI;

use crate::ops::OpsError;

/// Validated non-negative finite offered traffic load in erlangs (`a = λ · E[S] >= 0`).
#[derive(Copy, Clone, PartialEq, PartialOrd, Debug)]
pub struct OfferedLoad(f64);

impl OfferedLoad {
    /// Construct a validated offered load (`>= 0`, finite).
    pub fn new(erlangs: f64) -> Result<Self, OpsError> {
        if !erlangs.is_finite() || erlangs < 0.0 {
            return Err(OpsError::invalid_input(
                "offered_load",
                format!("offered load must be finite and >= 0, got {erlangs}"),
            ));
        }
        Ok(Self(if erlangs == 0.0 { 0.0 } else { erlangs }))
    }

    /// Construct from exact rational `numerator / denominator` (e.g., `7500 / 365` for FS-1).
    pub fn from_ratio(numerator: u64, denominator: u64) -> Result<Self, OpsError> {
        if denominator == 0 {
            return Err(OpsError::invalid_input(
                "offered_load.denominator",
                "denominator must be positive",
            ));
        }
        Self::new((numerator as f64) / (denominator as f64))
    }

    /// Scalar offered load in erlangs.
    #[must_use]
    pub const fn erlangs(self) -> f64 {
        self.0
    }
}

/// Validated probability value strictly in `[0.0, 1.0]`.
#[derive(Copy, Clone, PartialEq, PartialOrd, Debug)]
pub struct Probability(f64);

impl Probability {
    /// Construct a validated probability in `[0.0, 1.0]`.
    pub fn new(value: f64) -> Result<Self, OpsError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(OpsError::invalid_input(
                "probability",
                format!("probability must be finite in [0, 1], got {value}"),
            ));
        }
        Ok(Self(if value == 0.0 { 0.0 } else { value }))
    }

    /// Probability in `[0.0, 1.0]`.
    #[must_use]
    pub const fn value(self) -> f64 {
        self.0
    }

    /// Percentage value (`value * 100.0`).
    #[must_use]
    pub fn percent(self) -> f64 {
        self.0 * 100.0
    }
}

/// Exact Erlang-B (`M/G/c/c`) blocking probability via the standard numerically stable
/// recursion (App. D.6, `E387`, `KA-DC-1`, `KA-DC-30`):
///
/// - `B(a, 0) = 1` for `a > 0`; `B(0, c) = 0` for all `c >= 1` (zero load blocks 0).
/// - `B(a, k) = a · B(a, k - 1) / (k + a · B(a, k - 1))` for `k = 1..=c`.
///
/// Insensitive to the length-of-stay distribution given mean `E[S]`. Uses only IEEE-754
/// basic operations (`+`, `*`, `/`) so it is bitwise portable across x86_64 and aarch64.
#[must_use]
pub fn erlang_b(load: OfferedLoad, slots: u32) -> Probability {
    let a = load.erlangs();
    if a == 0.0 {
        return Probability(0.0);
    }
    let mut b = 1.0_f64;
    for k in 1..=slots {
        let ab = a * b;
        b = ab / (f64::from(k) + ab);
    }
    Probability(b.clamp(0.0, 1.0))
}

/// Smallest integer bay count `c >= 1` (or `0` when `load == 0`) achieving
/// `erlang_b(load, c) <= max_blocking` (`GATE-OPS-01`, App. D.6).
pub fn min_slots_for_blocking(
    load: OfferedLoad,
    max_blocking: Probability,
) -> Result<u32, OpsError> {
    if max_blocking.value() <= 0.0 {
        return Err(OpsError::invalid_input(
            "max_blocking",
            "target blocking probability must be > 0 for finite slot sizing",
        ));
    }
    if load.erlangs() == 0.0 {
        return Ok(0);
    }
    let a = load.erlangs();
    let target = max_blocking.value();
    let mut b = 1.0_f64;
    // Iterate up to a generous deterministic cap preventing infinite loops on absurd loads.
    for slots in 1..=100_000_u32 {
        let ab = a * b;
        b = ab / (f64::from(slots) + ab);
        if b <= target {
            return Ok(slots);
        }
    }
    Err(OpsError::invalid_input(
        "offered_load",
        format!("offered load {a} requires > 100,000 slots at target {target}"),
    ))
}

/// Summary of pooling `site_count` identical coolers of `slots_per_site` bays each
/// carrying `load_per_site` erlangs into one shared cooler (`KA-DC-30`, §16.7, `IW-07`).
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct CoolerPoolingSummary {
    pub site_count: u32,
    pub slots_per_site: u32,
    pub separate_blocking: Probability,
    pub pooled_slots: u32,
    pub pooled_blocking: Probability,
    pub separate_slots_for_target: u32,
    pub pooled_slots_for_target: u32,
    pub bays_saved_at_target: u32,
}

/// Compare separate vs pooled Erlang-B cooler blocking and sizing at `target_blocking` (`KA-DC-30`).
pub fn compare_cooler_pooling(
    site_count: u32,
    slots_per_site: u32,
    load_per_site: OfferedLoad,
    target_blocking: Probability,
) -> Result<CoolerPoolingSummary, OpsError> {
    if site_count == 0 {
        return Err(OpsError::invalid_input(
            "site_count",
            "site_count must be >= 1",
        ));
    }
    let pooled_slots = slots_per_site
        .checked_mul(site_count)
        .ok_or_else(|| OpsError::invalid_input("pooled_slots", "slot count overflow"))?;
    let pooled_load = OfferedLoad::new(load_per_site.erlangs() * f64::from(site_count))?;

    let separate_blocking = erlang_b(load_per_site, slots_per_site);
    let pooled_blocking = erlang_b(pooled_load, pooled_slots);

    let per_site_min = min_slots_for_blocking(load_per_site, target_blocking)?;
    let separate_slots_for_target = per_site_min
        .checked_mul(site_count)
        .ok_or_else(|| OpsError::invalid_input("separate_slots_for_target", "slot overflow"))?;
    let pooled_slots_for_target = min_slots_for_blocking(pooled_load, target_blocking)?;
    let bays_saved_at_target = separate_slots_for_target.saturating_sub(pooled_slots_for_target);

    Ok(CoolerPoolingSummary {
        site_count,
        slots_per_site,
        separate_blocking,
        pooled_slots,
        pooled_blocking,
        separate_slots_for_target,
        pooled_slots_for_target,
        bays_saved_at_target,
    })
}

/// Parameters for an Erlang-A (`M/M/n+M`) pooled contact centre (§16.5, App. D.7, `E388`).
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct ErlangAParams {
    pub arrival_rate_per_hour: f64,
    pub service_rate_per_hour: f64,
    pub abandonment_rate_per_hour: f64,
    pub servers: u32,
}

impl ErlangAParams {
    /// Validate Erlang-A parameters (`arrival >= 0`, `service > 0`, `abandonment > 0`, `servers >= 1`).
    pub fn new(
        arrival_rate_per_hour: f64,
        service_rate_per_hour: f64,
        abandonment_rate_per_hour: f64,
        servers: u32,
    ) -> Result<Self, OpsError> {
        if !arrival_rate_per_hour.is_finite() || arrival_rate_per_hour < 0.0 {
            return Err(OpsError::invalid_input(
                "arrival_rate_per_hour",
                format!("must be finite >= 0, got {arrival_rate_per_hour}"),
            ));
        }
        if !service_rate_per_hour.is_finite() || service_rate_per_hour <= 0.0 {
            return Err(OpsError::invalid_input(
                "service_rate_per_hour",
                format!("must be finite > 0, got {service_rate_per_hour}"),
            ));
        }
        if !abandonment_rate_per_hour.is_finite() || abandonment_rate_per_hour <= 0.0 {
            return Err(OpsError::invalid_input(
                "abandonment_rate_per_hour",
                format!("must be finite > 0, got {abandonment_rate_per_hour}"),
            ));
        }
        if servers == 0 {
            return Err(OpsError::invalid_input(
                "servers",
                "Erlang-A server count must be >= 1",
            ));
        }
        Ok(Self {
            arrival_rate_per_hour,
            service_rate_per_hour,
            abandonment_rate_per_hour,
            servers,
        })
    }
}

/// Steady-state Erlang-A (`M/M/n+M`) waiting and abandonment probabilities (App. D.7).
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct ErlangAResult {
    pub prob_wait: Probability,
    pub prob_abandon: Probability,
    pub expected_queue_length: f64,
}

/// Compute steady-state `P(wait)` and `P(abandon)` for an `M/M/n+M` (Erlang-A) birth-death
/// chain (Garnett-Mandelbaum-Reiman 2002; §16.5, App. D.7, `E388`):
///
/// - `π_k ∝ Π_{j=1..=k} λ / (min(j, n)·μ + max(0, j − n)·θ)`
/// - `P(wait) = Σ_{k >= n} π_k`
/// - `P(abandon) = θ · E[(N − n)⁺] / λ`
///
/// Normalizes incrementally to avoid overflow for large offered loads and terminates once
/// tail weights contribute `< 1e-18` (with at least `n + 200` states evaluated).
pub fn erlang_a(params: ErlangAParams) -> Result<ErlangAResult, OpsError> {
    let params = ErlangAParams::new(
        params.arrival_rate_per_hour,
        params.service_rate_per_hour,
        params.abandonment_rate_per_hour,
        params.servers,
    )?;
    if params.arrival_rate_per_hour == 0.0 {
        return Ok(ErlangAResult {
            prob_wait: Probability(0.0),
            prob_abandon: Probability(0.0),
            expected_queue_length: 0.0,
        });
    }

    let lam = params.arrival_rate_per_hour;
    let mu = params.service_rate_per_hour;
    let theta = params.abandonment_rate_per_hour;
    let n = params.servers;

    let mut weight = 1.0_f64;
    let mut total = 1.0_f64;
    let mut wait_weight = 0.0_f64;
    let mut queue_weight = 0.0_f64;

    let min_steps = n.saturating_add(200);
    let max_steps = n.saturating_add(50_000);
    let mut converged = false;

    for k in 1..=max_steps {
        let in_service = f64::from(k.min(n));
        let in_queue = f64::from(k.saturating_sub(n));
        let departure_rate = in_service * mu + in_queue * theta;
        let ratio = lam / departure_rate;
        if !ratio.is_finite() {
            return Err(OpsError::invalid_input(
                "erlang_a",
                "birth-death transition ratio overflowed f64",
            ));
        }

        // Rescale before multiplication/addition whenever weights approach f64 overflow.
        let max_mag = weight.max(total).max(queue_weight);
        if max_mag > 1e150 || (ratio > 1.0 && weight > 1e250 / ratio) {
            let scale = 1.0 / max_mag;
            if !scale.is_finite() || scale == 0.0 {
                return Err(OpsError::invalid_input(
                    "erlang_a",
                    "birth-death normalization scale underflowed f64",
                ));
            }
            weight *= scale;
            total *= scale;
            wait_weight *= scale;
            queue_weight *= scale;
        }
        weight *= ratio;
        if !weight.is_finite() {
            return Err(OpsError::invalid_input(
                "erlang_a",
                "birth-death state weight overflowed f64",
            ));
        }

        total += weight;
        if k >= n {
            wait_weight += weight;
            queue_weight += in_queue * weight;
        }
        if !total.is_finite() || !wait_weight.is_finite() || !queue_weight.is_finite() {
            return Err(OpsError::invalid_input(
                "erlang_a",
                "birth-death accumulator overflowed f64",
            ));
        }
        if k >= min_steps && ratio < 1.0 && weight < 1e-18 * total {
            converged = true;
            break;
        }
    }

    if !converged {
        return Err(OpsError::invalid_input(
            "erlang_a",
            format!(
                "birth-death tail did not converge within {max_steps} states (equilibrium queue exceeds truncation horizon)"
            ),
        ));
    }

    let prob_wait = Probability::new((wait_weight / total).clamp(0.0, 1.0))?;
    let expected_queue_length = queue_weight / total;
    let prob_abandon = Probability::new(((theta * expected_queue_length) / lam).clamp(0.0, 1.0))?;

    Ok(ErlangAResult {
        prob_wait,
        prob_abandon,
        expected_queue_length,
    })
}

/// Sinusoidal nonhomogeneous Poisson arrival process `λ(t) = λ_0 · (1 + α · sin(2π·t / T))`
/// for `M_t / G / ∞` occupancy analysis (`KA-DC-27`, §16.7, App. D.6, `R8:450`).
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct SinusoidalArrivalSpec {
    /// Baseline mean arrival rate `λ_0` (cases per day, `>= 0`).
    pub mean_rate_per_day: f64,
    /// Relative seasonal amplitude `α ∈ [0, 1]` so `λ(t) >= 0` everywhere.
    pub amplitude: f64,
    /// Period `T` in days (`> 0`, e.g. `365.0` for annual seasonality or `7.0` for weekly).
    pub period_days: f64,
}

impl SinusoidalArrivalSpec {
    /// Validate sinusoidal arrival parameters.
    pub fn new(mean_rate_per_day: f64, amplitude: f64, period_days: f64) -> Result<Self, OpsError> {
        if !mean_rate_per_day.is_finite() || mean_rate_per_day < 0.0 {
            return Err(OpsError::invalid_input(
                "mean_rate_per_day",
                format!("must be finite >= 0, got {mean_rate_per_day}"),
            ));
        }
        if !amplitude.is_finite() || !(0.0..=1.0).contains(&amplitude) {
            return Err(OpsError::invalid_input(
                "amplitude",
                format!("relative amplitude must be in [0, 1], got {amplitude}"),
            ));
        }
        if !period_days.is_finite() || period_days <= 0.0 {
            return Err(OpsError::invalid_input(
                "period_days",
                format!("period must be finite > 0, got {period_days}"),
            ));
        }
        Ok(Self {
            mean_rate_per_day,
            amplitude,
            period_days,
        })
    }

    /// Angular frequency `ω = 2π / T` (radians per day).
    #[must_use]
    pub fn omega(self) -> f64 {
        2.0 * PI / self.period_days
    }

    /// Instantaneous arrival intensity `λ(t)` at time `t` (days).
    #[must_use]
    pub fn rate_at(self, time_days: f64) -> f64 {
        self.mean_rate_per_day * (1.0 + self.amplitude * (self.omega() * time_days).sin())
    }
}

/// Length-of-stay distribution `G` for the `M_t / G / ∞` occupancy kernel (`KA-DC-27`).
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum StayDistribution {
    /// Deterministic hold time `S = d` days (`P(S > u) = 1_{u < d}`).
    DeterministicDays(f64),
    /// Exponential hold time `S ~ Exp(1 / mean_days)` (`P(S > u) = exp(-u / mean_days)`).
    ExponentialMeanDays(f64),
}

impl StayDistribution {
    /// Construct a validated deterministic hold duration (`> 0`).
    pub fn deterministic(days: f64) -> Result<Self, OpsError> {
        if !days.is_finite() || days <= 0.0 {
            return Err(OpsError::invalid_input(
                "deterministic_days",
                format!("stay duration must be finite > 0, got {days}"),
            ));
        }
        Ok(Self::DeterministicDays(days))
    }

    /// Construct a validated exponential stay distribution with `mean_days > 0`.
    pub fn exponential(mean_days: f64) -> Result<Self, OpsError> {
        if !mean_days.is_finite() || mean_days <= 0.0 {
            return Err(OpsError::invalid_input(
                "exponential_mean_days",
                format!("mean stay must be finite > 0, got {mean_days}"),
            ));
        }
        Ok(Self::ExponentialMeanDays(mean_days))
    }

    /// Survival function `P(S > u)` for `u >= 0`.
    #[must_use]
    pub fn survival(self, u_days: f64) -> f64 {
        if u_days < 0.0 {
            return 1.0;
        }
        match self {
            Self::DeterministicDays(d) => {
                if u_days < d {
                    1.0
                } else {
                    0.0
                }
            }
            Self::ExponentialMeanDays(mean) => (-u_days / mean).exp(),
        }
    }
}

/// Closed-form integrated `M_t / G / ∞` load `m(t) = ∫_0^∞ λ(t - u) · P(S > u) du`
/// under a sinusoidal arrival rate (`KA-DC-27`, App. D.6, Eick-Massey-Whitt 1993).
pub fn mt_g_inf_integrated_load(
    arrivals: SinusoidalArrivalSpec,
    stay: StayDistribution,
    time_days: f64,
) -> Result<OfferedLoad, OpsError> {
    let arrivals = SinusoidalArrivalSpec::new(
        arrivals.mean_rate_per_day,
        arrivals.amplitude,
        arrivals.period_days,
    )?;
    let stay = match stay {
        StayDistribution::DeterministicDays(d) => StayDistribution::deterministic(d)?,
        StayDistribution::ExponentialMeanDays(mean) => StayDistribution::exponential(mean)?,
    };
    if !time_days.is_finite() {
        return Err(OpsError::invalid_input(
            "time_days",
            "evaluation time must be finite",
        ));
    }
    let lam0 = arrivals.mean_rate_per_day;
    let alpha = arrivals.amplitude;
    let w = arrivals.omega();
    let m = match stay {
        StayDistribution::DeterministicDays(d) => {
            // ∫_0^d λ_0 (1 + α sin(ω(t - u))) du
            // = λ_0 d + (λ_0 α / ω) [cos(ω(t - d)) - cos(ω t)]
            lam0 * d + (lam0 * alpha / w) * ((w * (time_days - d)).cos() - (w * time_days).cos())
        }
        StayDistribution::ExponentialMeanDays(mean) => {
            // Rewrite using dimensionless `r = ω · mean` to avoid `(1/mean)²` overflow for
            // short hold times (`mean < 1e-154`):
            //   ∫_0^∞ λ_0 (1 + α sin(ω(t - u))) e^{-u / mean} du
            //   = λ_0 · mean · [1 + (α / (1 + r²)) · (sin(ω t) - r cos(ω t))]
            let r = w * mean;
            let wt = w * time_days;
            let osc = if r.is_finite() {
                let r2 = r * r;
                if r2.is_finite() {
                    (alpha / (1.0 + r2)) * (wt.sin() - r * wt.cos())
                } else {
                    0.0
                }
            } else {
                0.0
            };
            lam0 * mean * (1.0 + osc)
        }
    };
    OfferedLoad::new(m.max(0.0))
}

/// Independent composite Simpson quadrature of `∫ λ(t - u) · P(S > u) du` used to cross-check
/// the closed-form [`mt_g_inf_integrated_load`] solution in `GATE-OPS-01`.
pub fn mt_g_inf_integrated_load_quadrature(
    arrivals: SinusoidalArrivalSpec,
    stay: StayDistribution,
    time_days: f64,
    even_subintervals: usize,
) -> Result<OfferedLoad, OpsError> {
    if !time_days.is_finite() {
        return Err(OpsError::invalid_input(
            "time_days",
            "evaluation time must be finite",
        ));
    }
    if even_subintervals < 2 || !even_subintervals.is_multiple_of(2) {
        return Err(OpsError::invalid_input(
            "even_subintervals",
            "Simpson quadrature requires an even subinterval count >= 2",
        ));
    }
    let upper = match stay {
        StayDistribution::DeterministicDays(d) => d,
        // exp(-40) ≈ 4.2e-18: truncation error is below IEEE-754 double precision.
        StayDistribution::ExponentialMeanDays(mean) => 40.0 * mean,
    };
    let h = upper / (even_subintervals as f64);
    let eval = |u: f64| -> f64 {
        let surv = match stay {
            // Treat right endpoint u = d as limit from inside [0, d) for continuous integrand.
            StayDistribution::DeterministicDays(_) => 1.0,
            StayDistribution::ExponentialMeanDays(mean) => (-u / mean).exp(),
        };
        arrivals.rate_at(time_days - u) * surv
    };

    let mut sum = eval(0.0) + eval(upper);
    for i in 1..even_subintervals {
        let u = (i as f64) * h;
        let coeff = if i % 2 == 1 { 4.0 } else { 2.0 };
        sum += coeff * eval(u);
    }
    let integral = (h / 3.0) * sum;
    OfferedLoad::new(integral.max(0.0))
}

/// Exact Poisson deviance `D(k, mu) = k * ln(k / mu) + mu - k` for `k > 0, mu > 0`.
/// Uses Loader's cancellation-free `v = (k - mu) / (k + mu)` series when `k` is near `mu`
/// so `k * ln(mu) - ln(k!)` never suffers catastrophic cancellation for large `mu`.
fn poisson_deviance(k: f64, mu: f64) -> f64 {
    let diff = k - mu;
    let sum = k + mu;
    if diff.abs() <= 0.1 * sum {
        let v = diff / sum;
        let v2 = v * v;
        let mut term = 2.0 * k * v * v2;
        let mut series = term / 3.0;
        let mut denom = 5.0;
        for _ in 0..12 {
            term *= v2;
            let add = term / denom;
            series += add;
            if add.abs() <= 1e-17 * (diff * v).abs().max(series.abs()) {
                break;
            }
            denom += 2.0;
        }
        diff * v + series
    } else {
        k * (k / mu).ln() + (mu - k)
    }
}

/// Stirling remainder `ln(k!) - (k * ln(k) - k + 0.5 * ln(2 * pi * k))` for `k > 256`
/// (truncation error `< 1 / (1188 * k^9) < 2e-25`, well below IEEE-754 `f64` ULP).
fn stirling_remainder_f64(k: f64) -> f64 {
    let inv = 1.0 / k;
    let inv2 = inv * inv;
    inv * (1.0 / 12.0 + inv2 * (-1.0 / 360.0 + inv2 * (1.0 / 1260.0 - inv2 / 1680.0)))
}

fn poisson_pmf_f64(mu: f64, k: f64) -> f64 {
    if mu == 0.0 {
        return if k == 0.0 { 1.0 } else { 0.0 };
    }
    if k == 0.0 {
        return (-mu).exp().clamp(0.0, 1.0);
    }
    if mu <= 500.0 && k <= 256.0 {
        let mut term = (-mu).exp();
        for j in 1..=(k as u32) {
            term *= mu / f64::from(j);
            if term == 0.0 && f64::from(j) > mu {
                return 0.0;
            }
        }
        return term.clamp(0.0, 1.0);
    }
    let log_p = if k <= 256.0 {
        let mut ln_fact = 0.0_f64;
        for j in 2..=(k as u32) {
            ln_fact += f64::from(j).ln();
        }
        -mu + k * mu.ln() - ln_fact
    } else {
        -(poisson_deviance(k, mu) + stirling_remainder_f64(k)) - 0.5 * (2.0 * PI * k).ln()
    };
    if log_p.is_nan() {
        0.0
    } else {
        log_p.exp().clamp(0.0, 1.0)
    }
}

/// Direct downward summation of `P(N <= k)` when `k <= mu` (monotonically decreasing terms).
fn poisson_lower_tail_direct(mu: f64, k: u32) -> f64 {
    let mut term = poisson_pmf_f64(mu, f64::from(k));
    if term == 0.0 {
        return 0.0;
    }
    let mut sum = term;
    let mut j = k;
    while j > 0 {
        term *= f64::from(j) / mu;
        sum += term;
        j -= 1;
        if term == 0.0 || term <= 1e-18 * sum {
            break;
        }
    }
    sum.clamp(0.0, 1.0)
}

/// Direct upward summation of `P(N >= threshold)` when `threshold >= mu` (monotonically decreasing terms).
fn poisson_upper_tail_direct(mu: f64, threshold: f64) -> f64 {
    let mut term = poisson_pmf_f64(mu, threshold);
    if term == 0.0 {
        return 0.0;
    }
    let mut tail = term;
    let mut j = threshold;
    while term > 1e-18 * tail {
        j += 1.0;
        term *= mu / j;
        tail += term;
        if term == 0.0 {
            break;
        }
    }
    tail.clamp(0.0, 1.0)
}

/// Exact Poisson point mass `P(N = k)` for `N ~ Poisson(mean)`.
#[must_use]
pub fn poisson_pmf(mean: OfferedLoad, k: u32) -> Probability {
    Probability(poisson_pmf_f64(mean.erlangs(), f64::from(k)))
}

/// Exact Poisson cumulative distribution `P(N <= k)` for `N ~ Poisson(mean)`.
#[must_use]
pub fn poisson_cdf(mean: OfferedLoad, k: u32) -> Probability {
    let mu = mean.erlangs();
    if mu == 0.0 {
        return Probability(1.0);
    }
    if f64::from(k) <= mu {
        Probability(poisson_lower_tail_direct(mu, k))
    } else {
        Probability((1.0 - poisson_upper_tail_direct(mu, f64::from(k) + 1.0)).clamp(0.0, 1.0))
    }
}

/// Exact Poisson upper tail `P(N >= threshold)` for `N ~ Poisson(mean)` (`KA-DC-27`, App. D.6).
#[must_use]
pub fn poisson_upper_tail(mean: OfferedLoad, threshold: u32) -> Probability {
    if threshold == 0 {
        return Probability(1.0);
    }
    let mu = mean.erlangs();
    if mu == 0.0 {
        return Probability(0.0);
    }
    if f64::from(threshold) >= mu {
        Probability(poisson_upper_tail_direct(mu, f64::from(threshold)))
    } else {
        Probability((1.0 - poisson_lower_tail_direct(mu, threshold - 1)).clamp(0.0, 1.0))
    }
}

/// Exact `M_t / G / ∞` occupancy tail `P(N(t) >= threshold)` under sinusoidal `λ(t)` (`KA-DC-27`).
pub fn mt_g_inf_occupancy_tail(
    arrivals: SinusoidalArrivalSpec,
    stay: StayDistribution,
    time_days: f64,
    threshold: u32,
) -> Result<(OfferedLoad, Probability), OpsError> {
    let integrated_load = mt_g_inf_integrated_load(arrivals, stay, time_days)?;
    let tail = poisson_upper_tail(integrated_load, threshold);
    Ok((integrated_load, tail))
}

// ============================================================================
// Unit Tests (`GATE-OPS-01`: KA-DC-1, KA-DC-27, KA-DC-30, Erlang-A, FS-1, props)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ka_dc_1() {
        // App. D.6 & §26.12: B(10, 18) = 122_070_312_500 / 17_090_846_263_049 = 0.007142438158...
        // (rounded 0.00714 / 0.0071; E387).
        let load10 = OfferedLoad::new(10.0).unwrap();
        let b_10_18 = erlang_b(load10, 18).value();
        let exact_b_10_18 = 122_070_312_500.0 / 17_090_846_263_049.0;
        assert!(
            (b_10_18 - exact_b_10_18).abs() < 1e-12,
            "B(10, 18)={b_10_18} exact={exact_b_10_18}"
        );
        assert!((b_10_18 - 0.0071).abs() < 5e-5);

        // Truncated Poisson identity (App. D.6 line 1019): B(a, c) = P(N = c) / P(N <= c).
        let p_eq_18 = poisson_pmf(load10, 18).value();
        let p_le_18 = poisson_cdf(load10, 18).value();
        assert!((b_10_18 - p_eq_18 / p_le_18).abs() < 1e-12);

        // Untruncated Poisson(10) tail P(N >= 19) = 0.00719... (0.0072 in App. D.6).
        let tail_19 = poisson_upper_tail(load10, 19).value();
        assert!((tail_19 - 0.007_186_5).abs() < 1e-5, "P(N>=19)={tail_19}");

        // App. D.6 sizing: min bays for B <= 1% at loads 10 / 12 / 18 -> 18 / 20 / 28.
        let tgt = Probability::new(0.01).unwrap();
        assert_eq!(
            min_slots_for_blocking(OfferedLoad::new(10.0).unwrap(), tgt).unwrap(),
            18
        );
        assert_eq!(
            min_slots_for_blocking(OfferedLoad::new(12.0).unwrap(), tgt).unwrap(),
            20
        );
        assert_eq!(
            min_slots_for_blocking(OfferedLoad::new(18.0).unwrap(), tgt).unwrap(),
            28
        );

        // App. D.6: 18 bays at loads 12 / 15 / 20 block 2.65% / 8.62% / 22.13%.
        assert!((erlang_b(OfferedLoad::new(12.0).unwrap(), 18).percent() - 2.65).abs() < 0.01);
        assert!((erlang_b(OfferedLoad::new(15.0).unwrap(), 18).percent() - 8.62).abs() < 0.01);
        assert!((erlang_b(OfferedLoad::new(20.0).unwrap(), 18).percent() - 22.13).abs() < 0.01);

        // §16.7 wedge sizing: 8 homes * 202.4 / 365 cases/day at holds 2 / 3 / 4 / 5 d -> 16 / 22 / 27 / 33 bays.
        let lam_wedge = 8.0 * 202.4 / 365.0;
        for (hold_d, expected_min_slots, expected_b12_pct) in [
            (2.0, 16_u32, 7.9),
            (3.0, 22, 24.9),
            (4.0, 27, 39.4),
            (5.0, 33, 49.9),
        ] {
            let load = OfferedLoad::new(lam_wedge * hold_d).unwrap();
            assert_eq!(
                min_slots_for_blocking(load, tgt).unwrap(),
                expected_min_slots
            );
            assert!((erlang_b(load, 12).percent() - expected_b12_pct).abs() < 0.1);
        }
    }

    #[test]
    fn ka_dc_30() {
        // §16.7 & App. D.6 (IW-07): 2 x 9 bays at load 5 block 3.75%; pooled 18 at load 10 block 0.71%;
        // holding <= 1% separately needs 11 bays each (B(5, 11) = 0.83%), 22 bays vs 18 pooled.
        //
        // Independent exact rational derivation from B(a, c) = (a^c / c!) / sum_{k=0..=c} (a^k / k!):
        // - B(5, 9)   = 390_625 / 10_428_406              = 0.037457785974... (rounds to 3.75%)
        // - B(10, 18) = 122_070_312_500 / 17_090_846_263_049 = 0.007142438158... (rounds to 0.71%)
        // - B(5, 11)  = 1_953_125 / 235_674_932           = 0.008287368467... (rounds to 0.83%)
        let summary = compare_cooler_pooling(
            2,
            9,
            OfferedLoad::new(5.0).unwrap(),
            Probability::new(0.01).unwrap(),
        )
        .unwrap();
        let exact_b_5_9 = 390_625.0 / 10_428_406.0;
        let exact_b_10_18 = 122_070_312_500.0 / 17_090_846_263_049.0;
        let exact_b_5_11 = 1_953_125.0 / 235_674_932.0;

        assert!(
            (summary.separate_blocking.value() - exact_b_5_9).abs() < 1e-12,
            "B(5, 9)={} exact={exact_b_5_9}",
            summary.separate_blocking.value()
        );
        assert!(
            (summary.pooled_blocking.value() - exact_b_10_18).abs() < 1e-12,
            "B(10, 18)={} exact={exact_b_10_18}",
            summary.pooled_blocking.value()
        );
        assert_eq!(summary.separate_slots_for_target, 22);
        assert_eq!(summary.pooled_slots_for_target, 18);
        assert_eq!(summary.bays_saved_at_target, 4);

        let b_5_11 = erlang_b(OfferedLoad::new(5.0).unwrap(), 11).value();
        let b_5_10 = erlang_b(OfferedLoad::new(5.0).unwrap(), 10).value();
        assert!(
            (b_5_11 - exact_b_5_11).abs() < 1e-12,
            "B(5, 11)={b_5_11} exact={exact_b_5_11}"
        );
        assert!(b_5_11 <= 0.01);
        assert!(b_5_10 > 0.01);
    }

    #[test]
    fn erlang_b_fs1_cooler() {
        // GATE-OPS-01 / B4 (`b4_fs1_probe.py:29-33`):
        // M/G/32/32 blocks 0.465% at load 20.548 (7500/365) and 14.321% at 32.877 (12000/365);
        // minimal slots for <= 1% are 31 and 45 (30 and 44 fail the 1% bound).
        let load_base = OfferedLoad::from_ratio(2500 * 3, 365).unwrap(); // 20.547945...
        let load_surge = OfferedLoad::from_ratio(2500 * 12 * 4, 365 * 10).unwrap(); // 32.876712...
        let tgt = Probability::new(0.01).unwrap();

        let b32_base = erlang_b(load_base, 32).value();
        let b32_surge = erlang_b(load_surge, 32).value();
        assert!((b32_base - 0.004_651).abs() < 1e-5, "b32_base={b32_base}");
        assert!(
            (b32_surge - 0.143_212).abs() < 1e-5,
            "b32_surge={b32_surge}"
        );

        // Exact rounded load literals also match within 1e-5.
        let b32_base_lit = erlang_b(OfferedLoad::new(20.548).unwrap(), 32).value();
        let b32_surge_lit = erlang_b(OfferedLoad::new(32.877).unwrap(), 32).value();
        assert!((b32_base_lit - 0.004_651).abs() < 1e-5);
        assert!((b32_surge_lit - 0.143_212).abs() < 1e-5);

        assert_eq!(min_slots_for_blocking(load_base, tgt).unwrap(), 31);
        assert_eq!(min_slots_for_blocking(load_surge, tgt).unwrap(), 45);
        // Explicitly assert 30 and 44 fail the <= 1% bound.
        assert!(erlang_b(load_base, 30).value() > 0.01);
        assert!(erlang_b(load_base, 31).value() <= 0.01);
        assert!(erlang_b(load_surge, 44).value() > 0.01);
        assert!(erlang_b(load_surge, 45).value() <= 0.01);
    }

    #[test]
    fn erlang_a_table_within_1e_5() {
        // §16.5, App. D.7, `b4_fs1_probe.py:26-28`: 6-min handle (mu=10/h), 1-min patience (theta=60/h).
        let rows: [(f64, u32, f64, f64); 4] = [
            (8.0, 2, 0.164_308, 0.124_956),
            (8.0, 3, 0.042_171, 0.028_607),
            (20.0, 3, 0.250_734, 0.174_340),
            (20.0, 4, 0.114_421, 0.072_017),
        ];
        for (lam, staff, exp_wait, exp_ab) in rows {
            let res = erlang_a(ErlangAParams::new(lam, 10.0, 60.0, staff).unwrap()).unwrap();
            assert!(
                (res.prob_wait.value() - exp_wait).abs() < 1e-5,
                "lam={lam} n={staff}: wait={} expected={exp_wait}",
                res.prob_wait.value()
            );
            assert!(
                (res.prob_abandon.value() - exp_ab).abs() < 1e-5,
                "lam={lam} n={staff}: abandon={} expected={exp_ab}",
                res.prob_abandon.value()
            );
        }
    }

    #[test]
    fn ka_dc_27() {
        // M_t/G/∞ under sinusoidal λ(t) = λ_0 (1 + α sin(2π t / T)):
        // N(t) ~ Poisson(m(t)) with m(t) = ∫_0^∞ λ(t - u) P(S > u) du (App. D.6, R8:450).
        // 1. Stationary limit (α = 0) at λ_0 = 2.0/day, E[S] = 5.0 days -> m(t) = 10.0,
        //    reproducing App. D.6's Poisson(10) tail P(N >= 19) = 0.0071865... (0.0072).
        let stat_arr = SinusoidalArrivalSpec::new(2.0, 0.0, 365.0).unwrap();
        let (m_stat, tail_stat) = mt_g_inf_occupancy_tail(
            stat_arr,
            StayDistribution::deterministic(5.0).unwrap(),
            100.0,
            19,
        )
        .unwrap();
        assert!((m_stat.erlangs() - 10.0).abs() < 1e-12);
        assert!((tail_stat.value() - 0.007_186_5).abs() < 1e-5);

        // 2. Nonstationary sinusoidal λ(t) using §16.7–§16.8 parameters
        //    (wedge λ_0 = 8 * 202.4 / 365 cases/day, seasonal α = 0.114, T = 365 d, E[S] = 5 d).
        //
        //    Independent analytical derivation (Eick-Massey-Whitt 1993):
        //    - Deterministic S = d:
        //        m(t) = ∫_0^d λ_0 (1 + α sin(ω(t - u))) du
        //             = λ_0 d + (λ_0 α / ω) [cos(ω(t - d)) - cos(ω t)]
        //        peaks at t = T/4 + d/2 = 93.75 d.
        //    - Exponential S ~ Exp(μ), μ = 1 / mean:
        //        m(t) = ∫_0^∞ λ_0 (1 + α (sin(ω t) cos(ω u) - cos(ω t) sin(ω u))) e^{-μ u} du
        //             = (λ_0 / μ) [1 + (α μ / (μ² + ω²)) (μ sin(ω t) - ω cos(ω t))]
        //        peaks at t = T/4 + atan(ω / μ) / ω ≈ 96.24 d.
        //
        //    Composite Simpson quadrature error bound on [0, 40 * mean] = [0, 200]:
        //    error ≈ ((h / mean)^4 / 180) * λ_0 * mean. With N = 20_000 (h = 0.01 d),
        //    (h / mean)^4 = (0.002)^4 = 1.6e-11, yielding quadrature error ≈ 1.8e-12 < 1e-10
        //    (whereas N = 2_000 gave h = 0.1 d and discretization error ≈ 2.2e-8).
        let seasonal = SinusoidalArrivalSpec::new(8.0 * 202.4 / 365.0, 0.114, 365.0).unwrap();
        for stay in [
            StayDistribution::deterministic(5.0).unwrap(),
            StayDistribution::exponential(5.0).unwrap(),
        ] {
            for t in [0.0_f64, 45.0, 91.25, 182.5, 273.75] {
                let closed = mt_g_inf_integrated_load(seasonal, stay, t).unwrap();
                let numeric =
                    mt_g_inf_integrated_load_quadrature(seasonal, stay, t, 20_000).unwrap();
                assert!(
                    (closed.erlangs() - numeric.erlangs()).abs() < 1e-10,
                    "stay={stay:?} t={t}: closed={} numeric={}",
                    closed.erlangs(),
                    numeric.erlangs()
                );

                // Verify Poisson upper tail identity P(N >= 33) + P(N <= 32) == 1.
                let (_, tail33) = mt_g_inf_occupancy_tail(seasonal, stay, t, 33).unwrap();
                let cdf32 = poisson_cdf(closed, 32).value();
                assert!((tail33.value() + cdf32 - 1.0).abs() < 1e-12);
            }
        }

        // Verify Eick-Massey-Whitt phase lag: occupancy peaks AFTER arrival peak (t = T/4 = 91.25 d).
        let t_peak_arr = 365.0 / 4.0;
        let det_at_arr_peak = mt_g_inf_integrated_load(
            seasonal,
            StayDistribution::deterministic(5.0).unwrap(),
            t_peak_arr,
        )
        .unwrap()
        .erlangs();
        let det_at_occ_peak = mt_g_inf_integrated_load(
            seasonal,
            StayDistribution::deterministic(5.0).unwrap(),
            t_peak_arr + 2.5,
        )
        .unwrap()
        .erlangs();
        assert!(det_at_occ_peak > det_at_arr_peak);

        let w = seasonal.omega();
        let mu = 1.0 / 5.0;
        let exp_lag = (w / mu).atan() / w;
        let exp_at_arr_peak = mt_g_inf_integrated_load(
            seasonal,
            StayDistribution::exponential(5.0).unwrap(),
            t_peak_arr,
        )
        .unwrap()
        .erlangs();
        let exp_at_occ_peak = mt_g_inf_integrated_load(
            seasonal,
            StayDistribution::exponential(5.0).unwrap(),
            t_peak_arr + exp_lag,
        )
        .unwrap()
        .erlangs();
        assert!(exp_at_occ_peak > exp_at_arr_peak);
    }

    #[test]
    fn property_blocking_monotone_non_increasing_and_zero_load_blocks_zero() {
        // Zero load blocks exactly 0 for every bay count.
        let zero = OfferedLoad::new(0.0).unwrap();
        for slots in 0..=64_u32 {
            assert_eq!(erlang_b(zero, slots).value(), 0.0);
        }

        // Deterministic SplitMix64 sweep of 200 offered loads in (0.01, 100.0):
        // blocking probability is strictly monotone non-increasing in slots c = 0..=80.
        let mut state: u64 = 0xBD51_0001_E12A_46B0;
        let mut next_u64 = || -> u64 {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };

        for _ in 0..200 {
            let load_val = 0.01 + ((next_u64() % 100_000) as f64) / 1000.0;
            let load = OfferedLoad::new(load_val).unwrap();
            let mut prev = erlang_b(load, 0).value();
            assert_eq!(prev, 1.0);
            for slots in 1..=80_u32 {
                let curr = erlang_b(load, slots).value();
                assert!(
                    curr <= prev + f64::EPSILON,
                    "monotonicity violated at load={load_val}, slots={slots}: prev={prev} curr={curr}"
                );
                assert!((0.0..=1.0).contains(&curr));
                prev = curr;
            }
        }
    }

    #[test]
    fn poisson_tails_large_mean_and_extreme_k_do_not_underflow_or_stall() {
        // Previously, poisson_upper_tail(1000.0, 1) underflowed pmf(1000, 1) to 0.0 and
        // returned 0.0 instead of 1.0 - e^{-1000} == 1.0.
        let load_1000 = OfferedLoad::new(1_000.0).unwrap();
        assert_eq!(poisson_upper_tail(load_1000, 1).value(), 1.0);
        assert_eq!(poisson_upper_tail(load_1000, 50).value(), 1.0);

        // Near the mode mu = 1000 and mu = 1_000_000, P(N <= mu-1) + P(N >= mu) == 1.0 within 1e-12,
        // and P(N >= 1000 | mu = 1000) ≈ 0.504205...
        let cdf_999 = poisson_cdf(load_1000, 999).value();
        let tail_1000 = poisson_upper_tail(load_1000, 1_000).value();
        assert!(
            (cdf_999 + tail_1000 - 1.0).abs() < 1e-12,
            "cdf_999={cdf_999} tail_1000={tail_1000}"
        );
        assert!(
            (tail_1000 - 0.504_205).abs() < 1e-4,
            "tail_1000={tail_1000}"
        );

        let load_1m = OfferedLoad::new(1_000_000.0).unwrap();
        let cdf_1m = poisson_cdf(load_1m, 999_999).value();
        let tail_1m = poisson_upper_tail(load_1m, 1_000_000).value();
        assert!(
            (cdf_1m + tail_1m - 1.0).abs() < 1e-12,
            "cdf_1m={cdf_1m} tail_1m={tail_1m}"
        );

        // Extreme k = u32::MAX returns instantaneously and accurately without looping 2^32 times.
        let load_10 = OfferedLoad::new(10.0).unwrap();
        assert_eq!(poisson_pmf(load_10, u32::MAX).value(), 0.0);
        assert_eq!(poisson_cdf(load_10, u32::MAX).value(), 1.0);
        assert_eq!(poisson_upper_tail(load_10, u32::MAX).value(), 0.0);

        // Huge mean > u32::MAX: P(N <= u32::MAX) == 0.0 and P(N >= u32::MAX) == 1.0.
        let load_huge = OfferedLoad::new(1e12).unwrap();
        assert_eq!(poisson_cdf(load_huge, u32::MAX).value(), 0.0);
        assert_eq!(poisson_upper_tail(load_huge, u32::MAX).value(), 1.0);
    }

    #[test]
    fn erlang_a_refuses_non_convergent_overloaded_chain_instead_of_truncating() {
        // Equilibrium queue = (1000 - 50*10) / 0.005 = 100_000 > max_steps (50_050).
        // Previously silently truncated while weights were still growing and returned wrong Ok(...).
        let overloaded = ErlangAParams::new(1_000.0, 10.0, 0.005, 50).unwrap();
        assert!(erlang_a(overloaded).is_err());

        // Struct literal with invalid zero servers is also rejected.
        let invalid = ErlangAParams {
            arrival_rate_per_hour: 10.0,
            service_rate_per_hour: 5.0,
            abandonment_rate_per_hour: 1.0,
            servers: 0,
        };
        assert!(erlang_a(invalid).is_err());
    }

    #[test]
    fn mt_g_inf_exponential_stay_avoids_mu_squared_overflow_for_tiny_mean() {
        // At t = T/4 = 91.25 d, sin(w*t) = 1.0, cos(w*t) = 0.0, so as mean -> 0+:
        // m(t) -> lam0 * mean * (1 + alpha) = 10 * 1e-200 * 1.5 = 1.5e-199.
        // Previously mu = 1e200 caused mu*mu = inf and dropped the sinusoidal term (returning 1.0e-199).
        let arrivals = SinusoidalArrivalSpec::new(10.0, 0.5, 365.0).unwrap();
        let tiny_stay = StayDistribution::exponential(1e-200).unwrap();
        let load = mt_g_inf_integrated_load(arrivals, tiny_stay, 91.25).unwrap();
        let expected = 1.5e-199;
        assert!(
            ((load.erlangs() - expected) / expected).abs() < 1e-12,
            "got={} expected={expected}",
            load.erlangs()
        );
    }
}
