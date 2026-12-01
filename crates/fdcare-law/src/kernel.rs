//! Pure, `Cx`-free, exact integer-cent Texas preneed deposit, retention, and cancellation
//! refund kernel (`fdcare-law::kernel`, layer `K` rank 1; plan §24.4, §19.1, §19.8, App. D.4,
//! `E249`, `KAT-DC-08`, `KAT-DC-09`, `KAT-DC-34`; `BD-046`).
//!
//! # Guarantees
//! - Determinism class: [`DeterminismClass::Exact`] (integers and exact rationals only; zero
//!   floating-point types or operations anywhere in the module).
//! - Takes `&mut KernelCtl<'_>`, polls [`KernelCtl::step_checkpoint`] at deterministic step boundaries,
//!   reads no ambient clock, performs zero I/O (`INV-CX-2`, `ADR-DET-03`).
//! - Rounding occurs strictly at the edition's registered rounding sites via
//!   [`fdcare_core::money::round_rational_i128`].
//! - Conservation holds identically to the exact minor unit across all inputs and cancellation
//!   modes (`total_deposited + total_retained == total_paid`,
//!   `refund + net_seller_retained == total_paid + purchaser_earnings_share`,
//!   `refund <= total_paid + earnings`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use fdcare_core::ids::{Digest32, EditionId, WorldInstance, WorldKind, WorldRef};
use fdcare_core::kernelctl::{
    DeterminismClass, KernelCtl, KernelCtlRefusal, KernelId, KernelRegistry, NeverCancelProbe,
    PhiloxKey, WorkBudget,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::money::{FaUnitRef, Money, RoundingRule, round_rational_i128};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_core::units::ExactRational;

use crate::edition::{
    AggregationGrain, CivilInterval, CoverageGap, Edition, EditionStatus, ExactParamValue,
    ExactParameter, ExactParameters, InputGrain, Jurisdiction, KatRef, LawRefusal, LawTopic,
    LawTraceEvent, LawTraceSink, NonEmpty, NullLawTraceSink, ParameterStatus, ReservedActRef,
    RuleAspect, SourceCitation, TX_OC_154_CAS_BLAKE3, TX_OC_154_SOURCE_URL,
    VERIFIER_ROUTE_FIX_TEXT, VerificationState, WorldAdmission, build_tx_assumed_holding_edition,
    build_tx_synthetic_signers_edition, build_tx_synthetic_waiting_edition,
    edition_canonical_digest, format_world_id,
};

/// Registered kernel identifier in `registries/kernels.toml` (`DeterminismClass::Exact`).
pub const TX_PRENEED_KERNEL_ID: &str = "kernel-law-preneed-tx";

/// Canonical edition ID for the M0 Synthetic Texas preneed edition (`BD-046`).
pub const TX_SYNTHETIC_EDITION_ID: &str = "US-TX-PRENEED-2026-SYNTH";

/// BLAKE3 digest of `data/law/tx/cas/cf7e28fd56222f5f02e4b3eec9d597ef05476c7680cf14aaaefc8d414e2875bf.bin`
/// archived by BD-005 (`Tex. Fin. Code ch. 154`).
pub const TX_FI_154_CAS_BLAKE3: &str =
    "cf7e28fd56222f5f02e4b3eec9d597ef05476c7680cf14aaaefc8d414e2875bf";

/// Official Texas Legislative Council primary URL for Tex. Fin. Code ch. 154 (BD-005).
pub const TX_FI_154_SOURCE_URL: &str = "https://tcss.legis.texas.gov/resources/FI/htm/FI.154.htm";

/// Domain tag for deterministic KAT output receipts.
const KAT_OUTPUT_DOMAIN: &[u8] = b"FDCARE-LAW-TX-PRENEED-KAT-V1\0";

// Edition parameter names read by `evaluate_tx_preneed`.
pub const PARAM_MAX_RETENTION_RATE: &str = "max_retention_rate";
pub const PARAM_PER_PAYMENT_RETENTION_RATE: &str = "per_payment_retention_rate";
pub const PARAM_DEPOSIT_WITHIN_DAYS: &str = "deposit_within_days";
pub const PARAM_PURCHASER_CANCEL_EARNINGS_SHARE: &str = "purchaser_cancel_earnings_share";
pub const PARAM_FIRST_YEAR_REFUND_FLOOR_RATE: &str = "first_year_refund_floor_rate";
pub const PARAM_SELLER_SOLICITED_EARNINGS_SHARE: &str = "seller_solicited_earnings_share";
pub const PARAM_CANCELLATION_PAYOUT_WITHIN_DAYS: &str = "cancellation_payout_within_days";
pub const PARAM_INSURANCE_FACE_EXCESS_CAP_RATE: &str = "insurance_face_excess_cap_rate";

// Registered rounding site names in the edition.
pub const SITE_RETENTION_CAP: &str = "retention_cap";
pub const SITE_PAYMENT_RETENTION: &str = "payment_retention";
pub const SITE_EARNINGS_SHARE: &str = "earnings_share";
pub const SITE_FIRST_YEAR_FLOOR: &str = "first_year_floor";

// ============================================================================
// Kernel Input & Output Types (ZERO floating point)
// ============================================================================

/// Cancellation branch for Tex. Fin. Code ch. 154 (`KAT-DC-08`, `KAT-DC-09`, `KAT-DC-34`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CancellationKind {
    /// Purchaser-initiated standard cancellation (§154.155(d), `KAT-DC-08`):
    /// `refund = paid + purchaser_share * earnings - retained` (= `deposited + purchaser_share * earnings`).
    PurchaserStandard,
    /// Purchaser-initiated first-year cancellation with current payments (§154.254, `KAT-DC-09`):
    /// `refund = max(floor_rate * paid, deposited + purchaser_earnings_share)`, seller funds shortfall.
    PurchaserFirstYear,
    /// Seller-solicited cancellation (§154.155(e), `KAT-DC-34` reference):
    /// `refund = paid + earnings` (all money paid plus all earnings; seller funds retained principal).
    SellerSolicited,
}

impl CancellationKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PurchaserStandard => "PurchaserStandard",
            Self::PurchaserFirstYear => "PurchaserFirstYear",
            Self::SellerSolicited => "SellerSolicited",
        }
    }
}

/// Exact query input for the Texas preneed retention/deposit/refund kernel.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TxPreneedQuery {
    pub as_of: CivilDate,
    pub contract_price: Money,
    pub payments: Vec<Money>,
    pub earnings: Money,
    pub cancellation: CancellationKind,
}

/// Exact minor-unit breakdown for one payment `p_j` (`Tex. Fin. Code §§154.252–154.253`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PaymentAllocation {
    pub payment_index: usize,
    pub payment: Money,
    pub retained: Money,
    pub deposited: Money,
    pub cumulative_retained: Money,
    pub deposit_within_days: i128,
}

/// Audit record emitted at every registered edition rounding site.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RoundingSiteTrace {
    pub site: &'static str,
    pub rule: RoundingRule,
    pub input_num: i128,
    pub input_den: i128,
    pub output_minor: i128,
}

/// Bit-exact result of evaluating the Texas preneed kernel under a pinned [`Edition`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TxPreneedComputation {
    pub edition_id: EditionId,
    pub edition_digest: Digest32,
    pub verification_label: &'static str,
    pub kernel_id: KernelId,
    pub kernel_closure: Digest32,
    pub as_of: CivilDate,
    pub cancellation: CancellationKind,
    pub contract_price: Money,
    pub total_paid: Money,
    pub retention_cap: Money,
    pub total_retained: Money,
    pub total_deposited: Money,
    pub deposit_within_days: i128,
    pub schedule: Vec<PaymentAllocation>,
    pub earnings: Money,
    pub purchaser_earnings_share: Money,
    pub seller_earnings_share: Money,
    pub first_year_floor: Option<Money>,
    pub refund: Money,
    pub trust_payout: Money,
    pub seller_funded: Money,
    pub net_seller_retained: Money,
    pub rounding_traces: Vec<RoundingSiteTrace>,
    pub output_digest: Digest32,
}

/// Tri-state / admission-aware outcome of querying the TX preneed kernel in a world.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TxPreneedEvaluation {
    /// Admitted and computed exactly under `edition`.
    Computed(Box<TxPreneedComputation>),
    /// Non-numeric `Indeterminate` (e.g., `Synthetic` queried outside `Sim`, or parameter absent).
    Indeterminate {
        edition_id: EditionId,
        edition_digest: Digest32,
        verification_label: &'static str,
        reason: CoverageGap,
        fix: String,
    },
}

// ============================================================================
// Exact TX Preneed Kernel (`DeterminismClass::Exact`, `KernelCtl`-driven)
// ============================================================================

/// Evaluate Texas preneed retention, deposit schedule, and cancellation refund under `edition`
/// in `world`, strictly through `ctl` (`DeterminismClass::Exact`, zero floats, zero clocks).
pub fn evaluate_tx_preneed(
    edition: &Edition,
    world: &WorldRef,
    query: &TxPreneedQuery,
    ctl: &mut KernelCtl<'_>,
    sink: &mut dyn LawTraceSink,
) -> Result<TxPreneedEvaluation, LawRefusal> {
    // 1. Enforce kernel registration & Exact determinism class (`242`, `241`) and poll step 0.
    ctl.kernel.require_class(DeterminismClass::Exact)?;
    let expected_kernel = edition.kernel.as_ref().ok_or_else(|| {
        LawRefusal::Kernel(KernelCtlRefusal::KernelUnregistered {
            kernel_id: "<none>".to_owned(),
            detail: format!(
                "edition '{}' does not declare an executable kernel",
                edition.id.as_str()
            ),
        })
    })?;
    if ctl.kernel.id() != expected_kernel {
        return Err(LawRefusal::Kernel(KernelCtlRefusal::KernelUnregistered {
            kernel_id: ctl.kernel.id().as_str().to_owned(),
            detail: format!(
                "KernelCtl carries '{}' but edition '{}' requires '{}'",
                ctl.kernel.id().as_str(),
                edition.id.as_str(),
                expected_kernel.as_str()
            ),
        }));
    }
    ctl.step_checkpoint(1)?;

    // 2. Enforce effective/verified interval admissibility (`114` exit 6, `117` exit 3).
    edition.check_date_admissible(query.as_of)?;

    // 3. Enforce world admission (`Sim` admits Synthetic/Assumed with label; non-Sim renders
    //    Indeterminate with verifier-route fix text; `Real` refuses `325`).
    let edition_digest = edition_canonical_digest(edition)?;
    let verification_label = match edition.check_world_admission(world, sink)? {
        WorldAdmission::Admitted { verification_label } => verification_label,
        WorldAdmission::Indeterminate { reason, fix } => {
            return Ok(TxPreneedEvaluation::Indeterminate {
                edition_id: edition.id.clone(),
                edition_digest,
                verification_label: edition.verification.label(),
                reason,
                fix,
            });
        }
    };

    // 4. Validate query inputs (non-negative exact minor units, matching currency).
    let unit = query.contract_price.unit().clone();
    if query.contract_price.mantissa() < 0 {
        return Err(LawRefusal::FormatError {
            rule: "kernel.tx_preneed.contract_price",
            detail: format!("contract_price must be >= 0, got {}", query.contract_price),
        });
    }
    if query.earnings.mantissa() < 0 {
        return Err(LawRefusal::FormatError {
            rule: "kernel.tx_preneed.earnings",
            detail: format!("earnings must be >= 0, got {}", query.earnings),
        });
    }
    let _ = query.earnings.checked_add(&Money::zero(unit.clone()))?;
    for (idx, p) in query.payments.iter().enumerate() {
        if p.mantissa() < 0 {
            return Err(LawRefusal::FormatError {
                rule: "kernel.tx_preneed.payment",
                detail: format!("payment[{idx}] must be >= 0, got {p}"),
            });
        }
        let _ = p.checked_add(&Money::zero(unit.clone()))?;
    }

    // 5. Look up all required dated parameters at `query.as_of`:
    //    - Parameter missing -> Indeterminate { EditionUnverified } (BD-046 guard).
    //    - Parameter outside active effective interval -> Err(114 EditionStale, exit 6).
    let max_ret_rate = match lookup_rational_param(edition, PARAM_MAX_RETENTION_RATE, query.as_of)?
    {
        ParamLookup::Found(r) => r,
        ParamLookup::Missing => {
            return Ok(indeterminate_missing_param(
                edition,
                edition_digest,
                world,
                PARAM_MAX_RETENTION_RATE,
                sink,
            ));
        }
    };
    let per_pay_rate =
        match lookup_rational_param(edition, PARAM_PER_PAYMENT_RETENTION_RATE, query.as_of)? {
            ParamLookup::Found(r) => r,
            ParamLookup::Missing => {
                return Ok(indeterminate_missing_param(
                    edition,
                    edition_digest,
                    world,
                    PARAM_PER_PAYMENT_RETENTION_RATE,
                    sink,
                ));
            }
        };
    let deposit_within_days =
        match lookup_int_param(edition, PARAM_DEPOSIT_WITHIN_DAYS, query.as_of)? {
            ParamLookup::Found(n) => n,
            ParamLookup::Missing => {
                return Ok(indeterminate_missing_param(
                    edition,
                    edition_digest,
                    world,
                    PARAM_DEPOSIT_WITHIN_DAYS,
                    sink,
                ));
            }
        };
    let purchaser_share_rate =
        match lookup_rational_param(edition, PARAM_PURCHASER_CANCEL_EARNINGS_SHARE, query.as_of)? {
            ParamLookup::Found(r) => r,
            ParamLookup::Missing => {
                return Ok(indeterminate_missing_param(
                    edition,
                    edition_digest,
                    world,
                    PARAM_PURCHASER_CANCEL_EARNINGS_SHARE,
                    sink,
                ));
            }
        };
    let first_year_floor_rate =
        match lookup_rational_param(edition, PARAM_FIRST_YEAR_REFUND_FLOOR_RATE, query.as_of)? {
            ParamLookup::Found(r) => r,
            ParamLookup::Missing => {
                return Ok(indeterminate_missing_param(
                    edition,
                    edition_digest,
                    world,
                    PARAM_FIRST_YEAR_REFUND_FLOOR_RATE,
                    sink,
                ));
            }
        };
    let seller_solicited_share_rate =
        match lookup_rational_param(edition, PARAM_SELLER_SOLICITED_EARNINGS_SHARE, query.as_of)? {
            ParamLookup::Found(r) => r,
            ParamLookup::Missing => {
                return Ok(indeterminate_missing_param(
                    edition,
                    edition_digest,
                    world,
                    PARAM_SELLER_SOLICITED_EARNINGS_SHARE,
                    sink,
                ));
            }
        };

    // Enforce bounded statutory rates in [0, 1] so conservation cannot be violated by malformed data.
    for (name, rate) in [
        (PARAM_MAX_RETENTION_RATE, max_ret_rate),
        (PARAM_PER_PAYMENT_RETENTION_RATE, per_pay_rate),
        (PARAM_PURCHASER_CANCEL_EARNINGS_SHARE, purchaser_share_rate),
        (PARAM_FIRST_YEAR_REFUND_FLOOR_RATE, first_year_floor_rate),
        (
            PARAM_SELLER_SOLICITED_EARNINGS_SHARE,
            seller_solicited_share_rate,
        ),
    ] {
        if rate.num() < 0 || rate.num() > rate.den() {
            return Err(LawRefusal::FormatError {
                rule: "kernel.tx_preneed.rate_bounds",
                detail: format!("parameter '{name}' rate {} must lie in [0, 1]", rate),
            });
        }
    }

    // Look up registered rounding sites (missing site -> Indeterminate(EditionUnverified)).
    let rule_cap = match edition.rounding_rule_for(SITE_RETENTION_CAP) {
        Ok(r) => r,
        Err(LawRefusal::ParameterNotFound { .. }) => {
            return Ok(indeterminate_missing_param(
                edition,
                edition_digest,
                world,
                SITE_RETENTION_CAP,
                sink,
            ));
        }
        Err(e) => return Err(e),
    };
    let rule_pay = match edition.rounding_rule_for(SITE_PAYMENT_RETENTION) {
        Ok(r) => r,
        Err(LawRefusal::ParameterNotFound { .. }) => {
            return Ok(indeterminate_missing_param(
                edition,
                edition_digest,
                world,
                SITE_PAYMENT_RETENTION,
                sink,
            ));
        }
        Err(e) => return Err(e),
    };
    let rule_earn = match edition.rounding_rule_for(SITE_EARNINGS_SHARE) {
        Ok(r) => r,
        Err(LawRefusal::ParameterNotFound { .. }) => {
            return Ok(indeterminate_missing_param(
                edition,
                edition_digest,
                world,
                SITE_EARNINGS_SHARE,
                sink,
            ));
        }
        Err(e) => return Err(e),
    };
    let rule_floor = match edition.rounding_rule_for(SITE_FIRST_YEAR_FLOOR) {
        Ok(r) => r,
        Err(LawRefusal::ParameterNotFound { .. }) => {
            return Ok(indeterminate_missing_param(
                edition,
                edition_digest,
                world,
                SITE_FIRST_YEAR_FLOOR,
                sink,
            ));
        }
        Err(e) => return Err(e),
    };

    let mut rounding_traces = Vec::new();

    // 6. Compute exact retention cap = round(max_ret_rate * contract_price).
    let retention_cap = apply_rate(
        &query.contract_price,
        max_ret_rate,
        SITE_RETENTION_CAP,
        rule_cap,
        &mut rounding_traces,
    )?;

    // 7. Compute per-payment retention & deposit schedule:
    //    retained_j = min(round(per_pay_rate * p_j), cap - R_{j-1}, p_j)
    //    deposited_j = p_j - retained_j
    let mut cumulative_retained = Money::zero(unit.clone());
    let mut total_deposited = Money::zero(unit.clone());
    let mut total_paid = Money::zero(unit.clone());
    let mut schedule = Vec::with_capacity(query.payments.len());

    for (idx, payment) in query.payments.iter().enumerate() {
        ctl.step_checkpoint(1)?;
        let per_payment_cap = apply_rate(
            payment,
            per_pay_rate,
            SITE_PAYMENT_RETENTION,
            rule_pay,
            &mut rounding_traces,
        )?;
        let remaining_cap = retention_cap.checked_sub(&cumulative_retained)?;
        let retained_minor = per_payment_cap
            .mantissa()
            .min(remaining_cap.mantissa())
            .min(payment.mantissa())
            .max(0);
        let retained = Money::from_minor(unit.clone(), retained_minor);
        let deposited = payment.checked_sub(&retained)?;
        cumulative_retained = cumulative_retained.checked_add(&retained)?;
        total_deposited = total_deposited.checked_add(&deposited)?;
        total_paid = total_paid.checked_add(payment)?;

        schedule.push(PaymentAllocation {
            payment_index: idx,
            payment: payment.clone(),
            retained,
            deposited,
            cumulative_retained: cumulative_retained.clone(),
            deposit_within_days,
        });
    }

    // 8. Compute cancellation refund, trust payout, seller funding, and exact conservation.
    ctl.step_checkpoint(1)?;
    let effective_earn_rate = match query.cancellation {
        CancellationKind::PurchaserStandard | CancellationKind::PurchaserFirstYear => {
            purchaser_share_rate
        }
        CancellationKind::SellerSolicited => seller_solicited_share_rate,
    };
    let purchaser_earnings_share = apply_rate(
        &query.earnings,
        effective_earn_rate,
        SITE_EARNINGS_SHARE,
        rule_earn,
        &mut rounding_traces,
    )?;
    let seller_earnings_share = query.earnings.checked_sub(&purchaser_earnings_share)?;

    let (first_year_floor, refund, trust_payout, seller_funded, net_seller_retained) =
        match query.cancellation {
            CancellationKind::PurchaserStandard => {
                // Refund = paid + purchaser_earnings_share - retained == deposited + purchaser_earnings_share.
                let refund = total_deposited.checked_add(&purchaser_earnings_share)?;
                (
                    None,
                    refund.clone(),
                    refund,
                    Money::zero(unit.clone()),
                    cumulative_retained.clone(),
                )
            }
            CancellationKind::PurchaserFirstYear => {
                // §154.254: max(0.90 * paid, amount in trust); trust pays deposited + purchaser_earnings_share,
                // seller funds any excess up to retained principal.
                let floor = apply_rate(
                    &total_paid,
                    first_year_floor_rate,
                    SITE_FIRST_YEAR_FLOOR,
                    rule_floor,
                    &mut rounding_traces,
                )?;
                let trust_entitlement = total_deposited.checked_add(&purchaser_earnings_share)?;
                let refund = if floor.mantissa() >= trust_entitlement.mantissa() {
                    floor.clone()
                } else {
                    trust_entitlement.clone()
                };
                let trust_payout = if refund.mantissa() <= trust_entitlement.mantissa() {
                    refund.clone()
                } else {
                    trust_entitlement
                };
                let seller_funded = refund.checked_sub(&trust_payout)?;
                let net_seller_retained = cumulative_retained.checked_sub(&seller_funded)?;
                (
                    Some(floor),
                    refund,
                    trust_payout,
                    seller_funded,
                    net_seller_retained,
                )
            }
            CancellationKind::SellerSolicited => {
                // §154.155(e) (KAT-DC-34): purchaser gets all paid + all earnings; trust pays
                // deposited + earnings, seller refunds retained principal.
                let refund = total_paid.checked_add(&purchaser_earnings_share)?;
                let trust_payout = total_deposited.checked_add(&purchaser_earnings_share)?;
                let seller_funded = cumulative_retained.clone();
                let net_seller_retained = Money::zero(unit.clone());
                (
                    None,
                    refund,
                    trust_payout,
                    seller_funded,
                    net_seller_retained,
                )
            }
        };

    // 9. Compute canonical bit-exact KAT output digest over the deterministic numeric result.
    let output_digest = compute_output_digest(
        ctl.kernel.id(),
        query.cancellation,
        &query.contract_price,
        &total_paid,
        &retention_cap,
        &cumulative_retained,
        &total_deposited,
        deposit_within_days,
        &schedule,
        &query.earnings,
        &purchaser_earnings_share,
        &seller_earnings_share,
        first_year_floor.as_ref(),
        &refund,
        &trust_payout,
        &seller_funded,
        &net_seller_retained,
    );

    let comp = TxPreneedComputation {
        edition_id: edition.id.clone(),
        edition_digest,
        verification_label,
        kernel_id: ctl.kernel.id().clone(),
        kernel_closure: ctl.kernel.closure(),
        as_of: query.as_of,
        cancellation: query.cancellation,
        contract_price: query.contract_price.clone(),
        total_paid,
        retention_cap,
        total_retained: cumulative_retained,
        total_deposited,
        deposit_within_days,
        schedule,
        earnings: query.earnings.clone(),
        purchaser_earnings_share,
        seller_earnings_share,
        first_year_floor,
        refund,
        trust_payout,
        seller_funded,
        net_seller_retained,
        rounding_traces,
        output_digest,
    };

    sink.record(LawTraceEvent {
        event: "evaluate_tx_preneed",
        world: format_world_id(world),
        edition_id: edition.id.as_str().to_owned(),
        jurisdiction: edition.jurisdiction.as_str().to_owned(),
        topic: edition.topic.as_str().to_owned(),
        verification: verification_label.to_owned(),
        digest: comp.output_digest,
        outcome: format!(
            "Computed(refund={},deposited={},retained={},seller_funded={})",
            comp.refund.to_decimal_string(),
            comp.total_deposited.to_decimal_string(),
            comp.total_retained.to_decimal_string(),
            comp.seller_funded.to_decimal_string(),
        ),
        refusal_code: None,
        exit_code: None,
        fix: None,
    });

    Ok(TxPreneedEvaluation::Computed(Box::new(comp)))
}

enum ParamLookup<T> {
    Found(T),
    Missing,
}

fn lookup_rational_param(
    edition: &Edition,
    name: &str,
    as_of: CivilDate,
) -> Result<ParamLookup<ExactRational>, LawRefusal> {
    match edition.params.lookup_at(edition.id.as_str(), name, as_of) {
        Ok(p) => {
            let r = p
                .value
                .as_rational()
                .ok_or_else(|| LawRefusal::FormatError {
                    rule: "kernel.tx_preneed.param_type",
                    detail: format!("parameter '{name}' must be rational/integer"),
                })?;
            Ok(ParamLookup::Found(r))
        }
        Err(LawRefusal::ParameterNotFound { .. }) => Ok(ParamLookup::Missing),
        Err(e) => Err(e),
    }
}

fn lookup_int_param(
    edition: &Edition,
    name: &str,
    as_of: CivilDate,
) -> Result<ParamLookup<i128>, LawRefusal> {
    match edition.params.lookup_at(edition.id.as_str(), name, as_of) {
        Ok(p) => {
            let n = p
                .value
                .as_integer()
                .ok_or_else(|| LawRefusal::FormatError {
                    rule: "kernel.tx_preneed.param_type",
                    detail: format!("parameter '{name}' must be integer"),
                })?;
            Ok(ParamLookup::Found(n))
        }
        Err(LawRefusal::ParameterNotFound { .. }) => Ok(ParamLookup::Missing),
        Err(e) => Err(e),
    }
}

fn indeterminate_missing_param(
    edition: &Edition,
    edition_digest: Digest32,
    world: &WorldRef,
    param_name: &str,
    sink: &mut dyn LawTraceSink,
) -> TxPreneedEvaluation {
    let fix = format!(
        "Supply parameter '{param_name}' in a cited edition or verify the edition ({VERIFIER_ROUTE_FIX_TEXT})"
    );
    sink.record(LawTraceEvent {
        event: "evaluate_tx_preneed",
        world: format_world_id(world),
        edition_id: edition.id.as_str().to_owned(),
        jurisdiction: edition.jurisdiction.as_str().to_owned(),
        topic: edition.topic.as_str().to_owned(),
        verification: edition.verification.label().to_owned(),
        digest: edition_digest,
        outcome: format!("Indeterminate(EditionUnverified:missing:{param_name})"),
        refusal_code: None,
        exit_code: None,
        fix: Some(fix.clone()),
    });
    TxPreneedEvaluation::Indeterminate {
        edition_id: edition.id.clone(),
        edition_digest,
        verification_label: edition.verification.label(),
        reason: CoverageGap::EditionUnverified,
        fix,
    }
}

fn apply_rate(
    amount: &Money,
    rate: ExactRational,
    site: &'static str,
    rule: RoundingRule,
    traces: &mut Vec<RoundingSiteTrace>,
) -> Result<Money, LawRefusal> {
    let num = amount
        .mantissa()
        .checked_mul(rate.num())
        .ok_or_else(|| LawRefusal::FormatError {
            rule: "kernel.tx_preneed.overflow",
            detail: format!("i128 overflow applying rate {rate} at site '{site}'"),
        })?;
    let rounded = round_rational_i128(num, rate.den(), rule)?;
    traces.push(RoundingSiteTrace {
        site,
        rule,
        input_num: num,
        input_den: rate.den(),
        output_minor: rounded,
    });
    Ok(Money::from_minor(amount.unit().clone(), rounded))
}

#[allow(clippy::too_many_arguments)]
fn compute_output_digest(
    kernel_id: &KernelId,
    cancellation: CancellationKind,
    contract_price: &Money,
    total_paid: &Money,
    retention_cap: &Money,
    total_retained: &Money,
    total_deposited: &Money,
    deposit_within_days: i128,
    schedule: &[PaymentAllocation],
    earnings: &Money,
    purchaser_earnings_share: &Money,
    seller_earnings_share: &Money,
    first_year_floor: Option<&Money>,
    refund: &Money,
    trust_payout: &Money,
    seller_funded: &Money,
    net_seller_retained: &Money,
) -> Digest32 {
    let mut h = Blake3::new();
    h.update(KAT_OUTPUT_DOMAIN);
    hash_str(&mut h, kernel_id.as_str());
    hash_str(&mut h, cancellation.as_str());
    hash_str(&mut h, &contract_price.unit().code);
    h.update(&contract_price.mantissa().to_le_bytes());
    h.update(&total_paid.mantissa().to_le_bytes());
    h.update(&retention_cap.mantissa().to_le_bytes());
    h.update(&total_retained.mantissa().to_le_bytes());
    h.update(&total_deposited.mantissa().to_le_bytes());
    h.update(&deposit_within_days.to_le_bytes());
    h.update(&(schedule.len() as u64).to_le_bytes());
    for row in schedule {
        h.update(&row.payment.mantissa().to_le_bytes());
        h.update(&row.retained.mantissa().to_le_bytes());
        h.update(&row.deposited.mantissa().to_le_bytes());
        h.update(&row.cumulative_retained.mantissa().to_le_bytes());
    }
    h.update(&earnings.mantissa().to_le_bytes());
    h.update(&purchaser_earnings_share.mantissa().to_le_bytes());
    h.update(&seller_earnings_share.mantissa().to_le_bytes());
    match first_year_floor {
        Some(f) => {
            h.update(&[1]);
            h.update(&f.mantissa().to_le_bytes());
        }
        None => h.update(&[0]),
    }
    h.update(&refund.mantissa().to_le_bytes());
    h.update(&trust_payout.mantissa().to_le_bytes());
    h.update(&seller_funded.mantissa().to_le_bytes());
    h.update(&net_seller_retained.mantissa().to_le_bytes());
    Digest32::from_bytes(h.finalize().0)
}

fn hash_str(h: &mut Blake3, s: &str) {
    h.update(&(s.len() as u64).to_le_bytes());
    h.update(s.as_bytes());
}

// ============================================================================
// Programmatic TX Synthetic Edition Builder & KAT Verifier (No Hand-Written Bytes)
// ============================================================================

/// Build the canonical M0 `US-TX` Synthetic preneed [`Edition`] by running the real
/// [`evaluate_tx_preneed`] kernel through `ctl` to derive the exact `KAT-DC-08`, `KAT-DC-09`,
/// and `KAT-DC-34` receipt digests (never hand-written bytes; `BD-046`, `ODR-06`).
pub fn build_tx_synthetic_preneed_edition(ctl: &mut KernelCtl<'_>) -> Result<Edition, LawRefusal> {
    let eff_from = CivilDate::new(2026, 1, 1).map_err(|e| LawRefusal::FormatError {
        rule: "tx_synth.date",
        detail: e.to_string(),
    })?;
    let verified_to = CivilDate::new(2026, 12, 31).map_err(|e| LawRefusal::FormatError {
        rule: "tx_synth.date",
        detail: e.to_string(),
    })?;
    let fetched = CivilDate::new(2026, 11, 30).map_err(|e| LawRefusal::FormatError {
        rule: "tx_synth.date",
        detail: e.to_string(),
    })?;
    let effective = CivilInterval::open_from(eff_from);

    let mut params = ExactParameters::new();
    let add_rat = |params: &mut ExactParameters,
                   name: &str,
                   num: i128,
                   den: i128,
                   provision: &str|
     -> Result<(), LawRefusal> {
        params.insert(ExactParameter {
            name: name.to_owned(),
            value: ExactParamValue::Rational(ExactRational::new(num, den)?),
            unit: "ratio".to_owned(),
            provision: provision.to_owned(),
            effective,
            source_url: TX_FI_154_SOURCE_URL.to_owned(),
            retrieved: fetched,
            status: ParameterStatus::Active,
        })
    };
    add_rat(
        &mut params,
        PARAM_MAX_RETENTION_RATE,
        1,
        10,
        "Tex. Fin. Code §154.252 (10% of total contract price)",
    )?;
    add_rat(
        &mut params,
        PARAM_PER_PAYMENT_RETENTION_RATE,
        1,
        2,
        "Tex. Fin. Code §154.252 (up to 1/2 of each payment collected)",
    )?;
    params.insert(ExactParameter {
        name: PARAM_DEPOSIT_WITHIN_DAYS.to_owned(),
        value: ExactParamValue::Integer(30),
        unit: "days".to_owned(),
        provision: "Tex. Fin. Code §154.253(a) (deposit remainder within 30 days of collection)"
            .to_owned(),
        effective,
        source_url: TX_FI_154_SOURCE_URL.to_owned(),
        retrieved: fetched,
        status: ParameterStatus::Active,
    })?;
    add_rat(
        &mut params,
        PARAM_PURCHASER_CANCEL_EARNINGS_SHARE,
        1,
        2,
        "Tex. Fin. Code §154.155(d) (purchaser cancellation receives 1/2 of earnings)",
    )?;
    add_rat(
        &mut params,
        PARAM_FIRST_YEAR_REFUND_FLOOR_RATE,
        9,
        10,
        "Tex. Fin. Code §154.254(1) (first-year current-payment cancellation floor 90% of paid)",
    )?;
    add_rat(
        &mut params,
        PARAM_SELLER_SOLICITED_EARNINGS_SHARE,
        1,
        1,
        "Tex. Fin. Code §154.155(e) (seller-solicited cancellation refunds all paid + all earnings)",
    )?;
    params.insert(ExactParameter {
        name: PARAM_CANCELLATION_PAYOUT_WITHIN_DAYS.to_owned(),
        value: ExactParamValue::Integer(30),
        unit: "days".to_owned(),
        provision: "Tex. Fin. Code §154.155(b) (withdraw and pay trust-funded cancellation refund within 30 days of notice)".to_owned(),
        effective,
        source_url: TX_FI_154_SOURCE_URL.to_owned(),
        retrieved: fetched,
        status: ParameterStatus::Active,
    })?;
    add_rat(
        &mut params,
        PARAM_INSURANCE_FACE_EXCESS_CAP_RATE,
        1,
        20,
        "Tex. Fin. Code §154.2021(b) (aggregate initial policy face value <= 5% above contract price unless conspicuous disclosure + written consent)",
    )?;

    let mut rounding_sites = BTreeMap::new();
    rounding_sites.insert(SITE_RETENTION_CAP.to_owned(), RoundingRule::HalfEven);
    rounding_sites.insert(SITE_PAYMENT_RETENTION.to_owned(), RoundingRule::HalfEven);
    rounding_sites.insert(SITE_EARNINGS_SHARE.to_owned(), RoundingRule::HalfEven);
    rounding_sites.insert(SITE_FIRST_YEAR_FLOOR.to_owned(), RoundingRule::HalfEven);

    let kernel_id = KernelId::parse(TX_PRENEED_KERNEL_ID)?;
    let mut aspects = BTreeMap::new();
    aspects.insert(
        "preneed_retention_deposit_cancellation".to_owned(),
        RuleAspect::Computable {
            kernel: kernel_id.clone(),
            inputs: InputGrain::Contract,
        },
    );
    aspects.insert(
        "preneed_trust_withdrawal".to_owned(),
        RuleAspect::Reserved {
            reference: ReservedActRef::parse("TrustWithdrawal")?,
        },
    );
    aspects.insert(
        "preneed_refund_approval".to_owned(),
        RuleAspect::Reserved {
            reference: ReservedActRef::parse("RefundApproved")?,
        },
    );
    aspects.insert(
        "preneed_policy_face_disclosure".to_owned(),
        RuleAspect::Reserved {
            reference: ReservedActRef::parse("PublishConsumerDoc")?,
        },
    );
    aspects.insert(
        "tac_7_ch25_implementing_rules".to_owned(),
        RuleAspect::Indeterminate {
            reason: CoverageGap::SourceUnread,
        },
    );

    let source_hash =
        Digest32::from_hex(TX_FI_154_CAS_BLAKE3).map_err(|e| LawRefusal::FormatError {
            rule: "tx_synth.source_hash",
            detail: e.to_string(),
        })?;
    let oc_154_hash =
        Digest32::from_hex(TX_OC_154_CAS_BLAKE3).map_err(|e| LawRefusal::FormatError {
            rule: "tx_synth.source_hash",
            detail: e.to_string(),
        })?;
    let sources = NonEmpty::new(vec![
        SourceCitation {
            citation: "Tex. Fin. Code ch. 154".to_owned(),
            section: "Secs. 154.002, 154.1511, 154.153, 154.155(a)-(f), 154.156-154.157, 154.2021(a)-(b), 154.205, 154.251-154.254, 154.262-154.263".to_owned(),
            anchor: "E249".to_owned(),
            source_url: TX_FI_154_SOURCE_URL.to_owned(),
            source_hash,
            fetched,
        },
        SourceCitation {
            citation: "Tex. Occ. Code ch. 154".to_owned(),
            section: "Ch. 154 (Medical Practice Act disambiguation; not prepaid funeral contracts)".to_owned(),
            anchor: "OPEN-PN-8".to_owned(),
            source_url: TX_OC_154_SOURCE_URL.to_owned(),
            source_hash: oc_154_hash,
            fetched,
        },
    ])
    .expect("non-empty TX preneed sources");

    let mut edition = Edition {
        id: EditionId::mint(TX_SYNTHETIC_EDITION_ID).map_err(|e| LawRefusal::FormatError {
            rule: "tx_synth.id",
            detail: e.to_string(),
        })?,
        jurisdiction: Jurisdiction::parse("US-TX").map_err(|e| LawRefusal::FormatError {
            rule: "tx_synth.jur",
            detail: e.to_string(),
        })?,
        topic: LawTopic::parse("preneed")?,
        effective,
        verified_to,
        sources,
        verification: VerificationState::Synthetic,
        status: EditionStatus::InForce,
        supersedes: None,
        kernel: Some(kernel_id),
        aggregation: AggregationGrain::PerContract,
        rounding_sites,
        aspects,
        params,
        kats: Vec::new(),
        clock: None,
        threshold: None,
    };

    // Derive exact KAT receipts by executing the real kernel on canonical Sim inputs.
    let sim = WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("W-SIM-TX-KAT").map_err(|e| LawRefusal::FormatError {
            rule: "tx_synth.world",
            detail: e.to_string(),
        })?,
    );
    let mut null_sink = NullLawTraceSink;
    let kat_date = CivilDate::new(2026, 6, 15).map_err(|e| LawRefusal::FormatError {
        rule: "tx_synth.date",
        detail: e.to_string(),
    })?;

    let kat08 = run_computed_kat(
        &edition,
        &sim,
        &kat_dc_08_query(kat_date),
        ctl,
        &mut null_sink,
    )?;
    let kat09 = run_computed_kat(
        &edition,
        &sim,
        &kat_dc_09_query(kat_date),
        ctl,
        &mut null_sink,
    )?;
    let kat34 = run_computed_kat(
        &edition,
        &sim,
        &kat_dc_34_query(kat_date),
        ctl,
        &mut null_sink,
    )?;

    edition.kats = vec![
        KatRef {
            kat_id: "KAT-DC-08".to_owned(),
            description:
                "TX $10,000 lump sum: retain $1,000, deposit $9,000; year-3 cancel with $600 earnings refunds $9,300"
                    .to_owned(),
            expected_digest: kat08.output_digest,
            expected_minor_units: kat08.refund.mantissa(),
            currency: "USD".to_owned(),
        },
        KatRef {
            kat_id: "KAT-DC-09".to_owned(),
            description:
                "TX $10,000 contract installments $1,000/$500/$500 retain $500/$250/$250; first-year cancel floor max(0.90*2,000, 1,000) = $1,800"
                    .to_owned(),
            expected_digest: kat09.output_digest,
            expected_minor_units: kat09.refund.mantissa(),
            currency: "USD".to_owned(),
        },
        KatRef {
            kat_id: "KAT-DC-34".to_owned(),
            description:
                "TX $10,000 lump sum seller-solicited cancel with $600 earnings refunds $10,600 (reference receipt)"
                    .to_owned(),
            expected_digest: kat34.output_digest,
            expected_minor_units: kat34.refund.mantissa(),
            currency: "USD".to_owned(),
        },
    ];

    Ok(edition)
}

/// Convenience builder that looks up [`TX_PRENEED_KERNEL_ID`] in `registry` (refusing `242`
/// if unregistered), creates a deterministic `KernelCtl`, and builds the TX Synthetic edition.
pub fn build_tx_synthetic_preneed_edition_from_registry(
    registry: &KernelRegistry,
) -> Result<Edition, LawRefusal> {
    let registered = registry.lookup(TX_PRENEED_KERNEL_ID)?;
    let probe = NeverCancelProbe;
    let mut ctl = KernelCtl::new(
        registered,
        PhiloxKey::from_sealer_bytes([0x46; 32]),
        DcInstant::from_micros(0),
        WorkBudget::new(1_000),
        &probe,
    );
    build_tx_synthetic_preneed_edition(&mut ctl)
}

/// Build all four canonical M0 `US-TX` editions covering every BD-005 statute topic
/// (`preneed`, `holding`, `waiting`, `signers`), each labelled `Synthetic` or `Assumed`
/// (never `Verified`; `BD-063`, `ODR-06`, `OPEN-LAW-1`, `OPEN-PN-8`).
pub fn build_all_tx_m0_editions(ctl: &mut KernelCtl<'_>) -> Result<Vec<Edition>, LawRefusal> {
    Ok(vec![
        build_tx_synthetic_preneed_edition(ctl)?,
        build_tx_assumed_holding_edition()?,
        build_tx_synthetic_waiting_edition()?,
        build_tx_synthetic_signers_edition()?,
    ])
}

/// Verify every embedded [`KatRef`] on a Texas preneed [`Edition`] by executing the real kernel
/// and asserting exact minor-unit and canonical BLAKE3 digest equality (`INV-LAW-2`).
pub fn verify_tx_preneed_kats(
    edition: &Edition,
    as_of: CivilDate,
    ctl: &mut KernelCtl<'_>,
    sink: &mut dyn LawTraceSink,
) -> Result<Vec<(String, TxPreneedComputation)>, LawRefusal> {
    let sim = WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("W-SIM-TX-KAT").map_err(|e| LawRefusal::FormatError {
            rule: "tx_kat.world",
            detail: e.to_string(),
        })?,
    );
    let mut verified = Vec::with_capacity(edition.kats.len());
    for kat in &edition.kats {
        let query = match kat.kat_id.as_str() {
            "KAT-DC-08" => kat_dc_08_query(as_of),
            "KAT-DC-09" => kat_dc_09_query(as_of),
            "KAT-DC-34" => kat_dc_34_query(as_of),
            other => {
                return Err(LawRefusal::FormatError {
                    rule: "tx_kat.unknown_id",
                    detail: format!("unknown TX preneed KAT id '{other}'"),
                });
            }
        };
        let comp = run_computed_kat(edition, &sim, &query, ctl, sink)?;
        if comp.refund.mantissa() != kat.expected_minor_units
            || comp.output_digest != kat.expected_digest
        {
            return Err(LawRefusal::FormatError {
                rule: "tx_kat.mismatch",
                detail: format!(
                    "KAT '{}' mismatch: got minor={} digest={}, expected minor={} digest={}",
                    kat.kat_id,
                    comp.refund.mantissa(),
                    comp.output_digest.to_hex(),
                    kat.expected_minor_units,
                    kat.expected_digest.to_hex(),
                ),
            });
        }
        verified.push((kat.kat_id.clone(), comp));
    }
    Ok(verified)
}

/// Canonical `KAT-DC-08` query (`$10,000` lump sum, `$600` earnings, year-3 purchaser cancel).
#[must_use]
pub fn kat_dc_08_query(as_of: CivilDate) -> TxPreneedQuery {
    TxPreneedQuery {
        as_of,
        contract_price: usd_cents(1_000_000),
        payments: vec![usd_cents(1_000_000)],
        earnings: usd_cents(60_000),
        cancellation: CancellationKind::PurchaserStandard,
    }
}

/// Canonical `KAT-DC-09` query (`$10,000` contract, installments `$1,000 / $500 / $500`, first-year cancel).
#[must_use]
pub fn kat_dc_09_query(as_of: CivilDate) -> TxPreneedQuery {
    TxPreneedQuery {
        as_of,
        contract_price: usd_cents(1_000_000),
        payments: vec![usd_cents(100_000), usd_cents(50_000), usd_cents(50_000)],
        earnings: usd_cents(0),
        cancellation: CancellationKind::PurchaserFirstYear,
    }
}

/// Canonical `KAT-DC-34` reference query (`$10,000` lump sum, `$600` earnings, seller-solicited cancel).
#[must_use]
pub fn kat_dc_34_query(as_of: CivilDate) -> TxPreneedQuery {
    TxPreneedQuery {
        as_of,
        contract_price: usd_cents(1_000_000),
        payments: vec![usd_cents(1_000_000)],
        earnings: usd_cents(60_000),
        cancellation: CancellationKind::SellerSolicited,
    }
}

fn usd_cents(cents: i128) -> Money {
    Money::from_minor(FaUnitRef::usd(), cents)
}

fn run_computed_kat(
    edition: &Edition,
    sim: &WorldRef,
    query: &TxPreneedQuery,
    ctl: &mut KernelCtl<'_>,
    sink: &mut dyn LawTraceSink,
) -> Result<TxPreneedComputation, LawRefusal> {
    match evaluate_tx_preneed(edition, sim, query, ctl, sink)? {
        TxPreneedEvaluation::Computed(comp) => Ok(*comp),
        TxPreneedEvaluation::Indeterminate { reason, fix, .. } => Err(LawRefusal::FormatError {
            rule: "tx_kat.unexpected_indeterminate",
            detail: format!("KAT unexpectedly resolved Indeterminate({reason:?}): {fix}"),
        }),
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-law::kernel`, `proptest:preneed-conservation`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edition::{VecLawTraceSink, decode_fmt_edition_1, encode_fmt_edition_1};
    use fdcare_core::lift::philox::philox4x32_10;
    use fdcare_core::registry::Milestone;
    use std::path::Path;

    fn d(y: i16, m: u8, day: u8) -> CivilDate {
        CivilDate::new(y, m, day).expect("valid date")
    }

    fn load_live_kernel_registry() -> KernelRegistry {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let kernels = std::fs::read_to_string(root.join("registries/kernels.toml"))
            .expect("read registries/kernels.toml");
        let lifts = std::fs::read_to_string(root.join("registries/lifts.toml"))
            .expect("read registries/lifts.toml");
        KernelRegistry::from_toml(&kernels, &lifts, Milestone::M0)
            .expect("parse live M0 kernel registry")
    }

    fn make_ctl<'a>(
        reg: &KernelRegistry,
        kernel_id: &str,
        budget: u64,
        probe: &'a NeverCancelProbe,
    ) -> Result<KernelCtl<'a>, LawRefusal> {
        let registered = reg.lookup(kernel_id)?;
        Ok(KernelCtl::new(
            registered,
            PhiloxKey::from_sealer_bytes([0x46; 32]),
            DcInstant::from_micros(0),
            WorkBudget::new(budget),
            probe,
        ))
    }

    fn sim_world() -> WorldRef {
        WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-SIM-TX-01").unwrap())
    }

    fn shadow_world() -> WorldRef {
        WorldRef::new(
            WorldKind::Shadow,
            WorldInstance::mint("W-SHD-TX-01").unwrap(),
        )
    }

    #[test]
    fn kat_dc_08_kat_dc_09_and_kat_dc_34_exact_to_the_cent() {
        let reg = load_live_kernel_registry();
        let probe = NeverCancelProbe;
        let mut ctl = make_ctl(&reg, TX_PRENEED_KERNEL_ID, 10_000, &probe).unwrap();
        let edition = build_tx_synthetic_preneed_edition(&mut ctl).unwrap();
        let as_of = d(2026, 6, 15);
        let mut sink = VecLawTraceSink::new();

        // KAT-DC-08: $10,000 lump sum -> retain $1,000, deposit $9,000; year-3 cancel with $600
        // earnings -> refund $9,300 exact (`930_000` cents).
        let res08 = match evaluate_tx_preneed(
            &edition,
            &sim_world(),
            &kat_dc_08_query(as_of),
            &mut ctl,
            &mut sink,
        )
        .unwrap()
        {
            TxPreneedEvaluation::Computed(c) => c,
            other => panic!("expected Computed for KAT-DC-08, got {other:?}"),
        };
        assert_eq!(res08.verification_label, "Synthetic");
        assert_eq!(res08.total_paid, usd_cents(1_000_000));
        assert_eq!(res08.total_retained, usd_cents(100_000));
        assert_eq!(res08.total_deposited, usd_cents(900_000));
        assert_eq!(res08.purchaser_earnings_share, usd_cents(30_000));
        assert_eq!(res08.seller_earnings_share, usd_cents(30_000));
        assert_eq!(res08.refund, usd_cents(930_000));
        assert_eq!(res08.refund.to_decimal_string(), "9300.00");
        assert_eq!(res08.trust_payout, usd_cents(930_000));
        assert_eq!(res08.seller_funded, usd_cents(0));
        assert_eq!(res08.deposit_within_days, 30);

        // KAT-DC-09: installments $1,000 / $500 / $500 retain $500 / $250 / $250 (cap reached at $1,000);
        // deposited $1,000; first-year cancel floor max(0.90 * $2,000, $1,000) = $1,800 exact (`180_000` cents),
        // $800 funded by seller.
        let res09 = match evaluate_tx_preneed(
            &edition,
            &sim_world(),
            &kat_dc_09_query(as_of),
            &mut ctl,
            &mut sink,
        )
        .unwrap()
        {
            TxPreneedEvaluation::Computed(c) => c,
            other => panic!("expected Computed for KAT-DC-09, got {other:?}"),
        };
        assert_eq!(res09.schedule.len(), 3);
        assert_eq!(res09.schedule[0].retained, usd_cents(50_000));
        assert_eq!(res09.schedule[1].retained, usd_cents(25_000));
        assert_eq!(res09.schedule[2].retained, usd_cents(25_000));
        assert_eq!(res09.schedule[0].deposited, usd_cents(50_000));
        assert_eq!(res09.schedule[1].deposited, usd_cents(25_000));
        assert_eq!(res09.schedule[2].deposited, usd_cents(25_000));
        assert_eq!(res09.total_retained, usd_cents(100_000));
        assert_eq!(res09.total_deposited, usd_cents(100_000));
        assert_eq!(res09.first_year_floor, Some(usd_cents(180_000)));
        assert_eq!(res09.refund, usd_cents(180_000));
        assert_eq!(res09.refund.to_decimal_string(), "1800.00");
        assert_eq!(res09.trust_payout, usd_cents(100_000));
        assert_eq!(res09.seller_funded, usd_cents(80_000));
        assert_eq!(res09.net_seller_retained, usd_cents(20_000));

        // KAT-DC-34 reference: seller-solicited cancel of $10,000 + $600 earnings = $10,600 exact.
        let res34 = match evaluate_tx_preneed(
            &edition,
            &sim_world(),
            &kat_dc_34_query(as_of),
            &mut ctl,
            &mut sink,
        )
        .unwrap()
        {
            TxPreneedEvaluation::Computed(c) => c,
            other => panic!("expected Computed for KAT-DC-34, got {other:?}"),
        };
        assert_eq!(res34.refund, usd_cents(1_060_000));
        assert_eq!(res34.refund.to_decimal_string(), "10600.00");
        assert_eq!(res34.trust_payout, usd_cents(960_000));
        assert_eq!(res34.seller_funded, usd_cents(100_000));
        assert_eq!(res34.net_seller_retained, usd_cents(0));

        // Round-trip encoded TX Synthetic edition verifies every embedded KAT bit-identically.
        let encoded = encode_fmt_edition_1(&edition).unwrap();
        let decoded = decode_fmt_edition_1(&encoded).unwrap();
        assert_eq!(encode_fmt_edition_1(&decoded).unwrap(), encoded);
        let verified = verify_tx_preneed_kats(&decoded, as_of, &mut ctl, &mut sink).unwrap();
        assert_eq!(verified.len(), 3);
    }

    #[test]
    fn year_3_refund_earnings_grid_and_exact_conservation() {
        let reg = load_live_kernel_registry();
        let probe = NeverCancelProbe;
        let mut ctl = make_ctl(&reg, TX_PRENEED_KERNEL_ID, 10_000, &probe).unwrap();
        let edition = build_tx_synthetic_preneed_edition(&mut ctl).unwrap();
        let as_of = d(2026, 6, 15);
        let mut sink = NullLawTraceSink;

        // Grid including odd cents (banker's rounding HalfEven at site "earnings_share"):
        // 0, 1, 2, 3, 5, 100, 333, 60_000, 123_457, 999_999 cents.
        for earnings_cents in [0_i128, 1, 2, 3, 5, 100, 333, 60_000, 123_457, 999_999] {
            let query = TxPreneedQuery {
                as_of,
                contract_price: usd_cents(1_000_000),
                payments: vec![usd_cents(1_000_000)],
                earnings: usd_cents(earnings_cents),
                cancellation: CancellationKind::PurchaserStandard,
            };
            let comp =
                match evaluate_tx_preneed(&edition, &sim_world(), &query, &mut ctl, &mut sink)
                    .unwrap()
                {
                    TxPreneedEvaluation::Computed(c) => c,
                    other => panic!("expected Computed, got {other:?}"),
                };
            // Exact conservation: refund + net_seller_retained == paid + purchaser_earnings_share.
            let lhs = comp.refund.checked_add(&comp.net_seller_retained).unwrap();
            let rhs = comp
                .total_paid
                .checked_add(&comp.purchaser_earnings_share)
                .unwrap();
            assert_eq!(lhs, rhs, "conservation failed at earnings={earnings_cents}");
            // Total conservation including seller earnings share.
            let total_out = lhs.checked_add(&comp.seller_earnings_share).unwrap();
            let total_in = comp.total_paid.checked_add(&comp.earnings).unwrap();
            assert_eq!(total_out, total_in);
            // HalfEven check for odd cents: 1/2 -> 0, 3/2 -> 2, 5/2 -> 2.
            match earnings_cents {
                1 => assert_eq!(comp.purchaser_earnings_share.mantissa(), 0),
                3 | 5 => assert_eq!(comp.purchaser_earnings_share.mantissa(), 2),
                _ => {}
            }
        }
    }

    #[test]
    fn guards_missing_param_shadow_indeterminate_unregistered_kernel_242_and_stale_114() {
        let reg = load_live_kernel_registry();
        let probe = NeverCancelProbe;
        let mut ctl = make_ctl(&reg, TX_PRENEED_KERNEL_ID, 10_000, &probe).unwrap();
        let edition = build_tx_synthetic_preneed_edition(&mut ctl).unwrap();
        let as_of = d(2026, 6, 15);
        let mut sink = VecLawTraceSink::new();

        // 1. Shadow query on Synthetic edition renders Indeterminate with verifier-route fix text.
        let shadow_eval = evaluate_tx_preneed(
            &edition,
            &shadow_world(),
            &kat_dc_08_query(as_of),
            &mut ctl,
            &mut sink,
        )
        .unwrap();
        match shadow_eval {
            TxPreneedEvaluation::Indeterminate {
                verification_label,
                reason,
                fix,
                ..
            } => {
                assert_eq!(verification_label, "Synthetic");
                assert!(matches!(reason, CoverageGap::WorldNotAdmitted { .. }));
                assert!(fix.contains(VERIFIER_ROUTE_FIX_TEXT));
            }
            TxPreneedEvaluation::Computed(c) => {
                panic!("Shadow must never compute Synthetic edition, got {c:?}")
            }
        }

        // 2. Missing parameter -> Indeterminate(EditionUnverified).
        let mut missing_param_ed = edition.clone();
        missing_param_ed.params = ExactParameters::new();
        let miss_eval = evaluate_tx_preneed(
            &missing_param_ed,
            &sim_world(),
            &kat_dc_08_query(as_of),
            &mut ctl,
            &mut sink,
        )
        .unwrap();
        assert!(matches!(
            miss_eval,
            TxPreneedEvaluation::Indeterminate {
                reason: CoverageGap::EditionUnverified,
                ..
            }
        ));

        // 3. Date outside verified interval refuses 114 (exit 6).
        let stale_err = evaluate_tx_preneed(
            &edition,
            &sim_world(),
            &kat_dc_08_query(d(2027, 1, 15)),
            &mut ctl,
            &mut sink,
        )
        .expect_err("date past verified_to must refuse 114");
        assert_eq!(stale_err.code(), 114);
        assert_eq!(stale_err.exit_code(), 6);

        // 4. Unregistered kernel refuses 242; wrong determinism class refuses 241.
        let unreg_err = reg
            .lookup("kernel-law-nonexistent")
            .expect_err("unregistered kernel must refuse 242");
        assert_eq!(unreg_err.refusal_code(), Some(242));
        assert_eq!(unreg_err.exit_code(), Some(3));

        let mut det_ctl = make_ctl(&reg, "kernel-det-l02", 100, &probe).unwrap();
        let det_err = evaluate_tx_preneed(
            &edition,
            &sim_world(),
            &kat_dc_08_query(as_of),
            &mut det_ctl,
            &mut sink,
        )
        .expect_err("DeterministicPerIsa kernel cannot run Exact law kernel");
        assert_eq!(det_err.code(), 241);
    }

    #[test]
    fn proptest_preneed_conservation() {
        // Deterministic Philox4x32 sweep (2,000 randomized scenarios across prices, rates,
        // multi-installment schedules, earnings, and all 3 cancellation modes).
        let reg = load_live_kernel_registry();
        let probe = NeverCancelProbe;
        let mut ctl = make_ctl(&reg, TX_PRENEED_KERNEL_ID, 500_000, &probe).unwrap();
        let base_ed = build_tx_synthetic_preneed_edition(&mut ctl).unwrap();
        let as_of = d(2026, 6, 15);
        let eff = CivilInterval::open_from(d(2026, 1, 1));
        let fetched = d(2026, 11, 30);
        let sim = sim_world();
        let mut sink = NullLawTraceSink;

        let key = [0xBD46_C045_u32, 0xE249_0008_u32];
        for trial in 0..2_000_u32 {
            let w0 = philox4x32_10([trial, 0, 1, 0], key);
            let w1 = philox4x32_10([trial, 1, 1, 0], key);
            let w2 = philox4x32_10([trial, 2, 1, 0], key);

            let price_cents = i128::from(w0[0] % 10_000_001); // $0.00 .. $100,000.00
            let max_ret_pct = i128::from(w0[1] % 101); // 0% .. 100%
            let per_pay_pct = i128::from(w0[2] % 101); // 0% .. 100%
            let floor_pct = i128::from(w0[3] % 101); // 0% .. 100%
            let earn_share_pct = i128::from(w1[0] % 101); // 0% .. 100%
            let earnings_cents = i128::from(w1[1] % 2_500_001); // $0.00 .. $25,000.00
            let n_payments = (w1[2] % 10 + 1) as usize;
            let cancel = match w1[3] % 3 {
                0 => CancellationKind::PurchaserStandard,
                1 => CancellationKind::PurchaserFirstYear,
                _ => CancellationKind::SellerSolicited,
            };

            let mut payments = Vec::with_capacity(n_payments);
            for j in 0..n_payments {
                let mix = w2[j % 4].wrapping_add((j as u32).wrapping_mul(0x9E37_79B9));
                let pay_cents = i128::from(mix % 2_000_001);
                payments.push(usd_cents(pay_cents));
            }

            let mut params = ExactParameters::new();
            for (name, num, den) in [
                (PARAM_MAX_RETENTION_RATE, max_ret_pct, 100),
                (PARAM_PER_PAYMENT_RETENTION_RATE, per_pay_pct, 100),
                (PARAM_PURCHASER_CANCEL_EARNINGS_SHARE, earn_share_pct, 100),
                (PARAM_FIRST_YEAR_REFUND_FLOOR_RATE, floor_pct, 100),
                (PARAM_SELLER_SOLICITED_EARNINGS_SHARE, 1, 1),
            ] {
                params
                    .insert(ExactParameter {
                        name: name.to_owned(),
                        value: ExactParamValue::Rational(ExactRational::new(num, den).unwrap()),
                        unit: "ratio".to_owned(),
                        provision: "proptest-tx-154".to_owned(),
                        effective: eff,
                        source_url: TX_FI_154_SOURCE_URL.to_owned(),
                        retrieved: fetched,
                        status: ParameterStatus::Active,
                    })
                    .unwrap();
            }
            params
                .insert(ExactParameter {
                    name: PARAM_DEPOSIT_WITHIN_DAYS.to_owned(),
                    value: ExactParamValue::Integer(30),
                    unit: "days".to_owned(),
                    provision: "proptest-tx-154".to_owned(),
                    effective: eff,
                    source_url: TX_FI_154_SOURCE_URL.to_owned(),
                    retrieved: fetched,
                    status: ParameterStatus::Active,
                })
                .unwrap();

            let mut ed = base_ed.clone();
            ed.params = params;

            let query = TxPreneedQuery {
                as_of,
                contract_price: usd_cents(price_cents),
                payments,
                earnings: usd_cents(earnings_cents),
                cancellation: cancel,
            };
            let comp = match evaluate_tx_preneed(&ed, &sim, &query, &mut ctl, &mut sink).unwrap() {
                TxPreneedEvaluation::Computed(c) => c,
                other => panic!("trial {trial}: expected Computed, got {other:?}"),
            };

            // 1. deposited + retained == paid.
            assert_eq!(
                comp.total_deposited
                    .checked_add(&comp.total_retained)
                    .unwrap(),
                comp.total_paid,
                "trial {trial}: deposited + retained != paid"
            );
            // 2. refund never exceeds paid + earnings and is non-negative.
            let paid_plus_earnings = comp.total_paid.checked_add(&comp.earnings).unwrap();
            assert!(
                comp.refund.mantissa() >= 0
                    && comp.refund.mantissa() <= paid_plus_earnings.mantissa(),
                "trial {trial}: refund {} outside [0, {}]",
                comp.refund,
                paid_plus_earnings
            );
            // 3. trust_payout + seller_funded == refund.
            assert_eq!(
                comp.trust_payout.checked_add(&comp.seller_funded).unwrap(),
                comp.refund,
                "trial {trial}: trust_payout + seller_funded != refund"
            );
            // 4. refund + net_seller_retained == paid + purchaser_earnings_share.
            assert_eq!(
                comp.refund.checked_add(&comp.net_seller_retained).unwrap(),
                comp.total_paid
                    .checked_add(&comp.purchaser_earnings_share)
                    .unwrap(),
                "trial {trial}: refund + net_seller_retained != paid + purchaser_earnings_share"
            );
            // 5. Full money conservation: refund + net_seller_retained + seller_earnings_share == paid + earnings.
            assert_eq!(
                comp.refund
                    .checked_add(&comp.net_seller_retained)
                    .unwrap()
                    .checked_add(&comp.seller_earnings_share)
                    .unwrap(),
                paid_plus_earnings,
                "trial {trial}: total conservation violated"
            );
            // 6. Retention never exceeds cap or total_paid.
            assert!(comp.total_retained.mantissa() <= comp.retention_cap.mantissa());
            assert!(comp.total_retained.mantissa() <= comp.total_paid.mantissa());
        }
    }

    #[test]
    fn lint_no_float_no_clock_no_cx_in_fdcare_law_sources() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for file in ["lib.rs", "edition.rs", "kernel.rs"] {
            let text = std::fs::read_to_string(src_dir.join(file)).expect("read law source");
            // Exclude unit test blocks so this test's own token literals don't trip itself.
            let prod = text.split("#[cfg(test)]").next().unwrap_or(&text);
            let non_comment: String = prod
                .lines()
                .filter(|l| !l.trim().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            for forbidden in [
                "f32",
                "f64",
                "SystemTime",
                "Instant::now",
                "asupersync",
                "fdcare_runtime",
            ] {
                assert!(
                    !non_comment.contains(forbidden),
                    "forbidden token '{forbidden}' found in crates/fdcare-law/src/{file}"
                );
            }
        }
    }
}
