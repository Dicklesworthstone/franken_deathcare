//! Preneed money and legal clocks, by the project's law and time kernels.

use fdcare_claim::envelope::{JsonObject, JsonValue};
use fdcare_core::ids::{EditionId, WorldInstance, WorldKind, WorldRef};
use fdcare_core::kernelctl::{KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey, WorkBudget};
use fdcare_core::money::{FaUnitRef, Money};
use fdcare_core::registry::Milestone;
use fdcare_core::time::{
    CivilDate, CivilDateTime, CivilTime, ClockEvidence, DcInstant, Duration, LegalClock, Reading,
    ZoneRef,
};
use fdcare_law::{
    CancellationKind, NullLawTraceSink, TX_HOLDING_EDITION_ID, TX_PRENEED_KERNEL_ID,
    TX_WAITING_EDITION_ID, TxPreneedEvaluation, TxPreneedQuery,
    build_tx_synthetic_preneed_edition_from_registry, evaluate_tx_preneed,
};
use fdcare_world::ops::trade::{
    FlPreneedContract, FlPreneedMerchandiseItem, compare_fl_trust_paths,
};

use crate::json::{Answer, Fault, array, fault, flag, int, list, object, rows, string, text, whole};

fn usd(cents: i64) -> Money {
    Money::from_minor(FaUnitRef::usd(), i128::from(cents))
}

fn cents(money: &Money) -> JsonValue {
    int(money.mantissa())
}

/// What a contract owes its trust by the statute's item-by-item floors, against the common shortcut
/// of adding the items up first.
pub fn florida(ask: &JsonObject) -> Result<Answer, Fault> {
    let mut merchandise = Vec::new();
    for (n, row) in rows(ask, "items")?.into_iter().enumerate() {
        merchandise.push(FlPreneedMerchandiseItem {
            sku: format!("item-{n}"),
            retail_price: usd(whole(row, "retail")?),
            wholesale_cost: usd(whole(row, "cost")?),
        });
    }
    let contract = FlPreneedContract {
        services_price: usd(whole(ask, "services")?),
        merchandise,
        cash_advances: usd(whole(ask, "advances")?),
    };
    let contracts: i64 = whole(ask, "contracts")?;
    let both = compare_fl_trust_paths(&contract, i128::from(contracts)).map_err(fault)?;
    Ok(object([
        ("perItem", cents(&both.per_item_deposit)),
        ("pooled", cents(&both.pooled_aggregate_deposit)),
        ("short", cents(&both.per_contract_delta)),
        ("cohort", cents(&both.cohort_delta)),
    ]))
}

pub fn texas(ask: &JsonObject) -> Result<Answer, Fault> {
    let registry = KernelRegistry::from_toml(
        include_str!("../../../../registries/kernels.toml"),
        include_str!("../../../../registries/lifts.toml"),
        Milestone::M0,
    )
    .map_err(fault)?;
    let edition = build_tx_synthetic_preneed_edition_from_registry(&registry).map_err(fault)?;
    let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("website").map_err(fault)?);
    let payments = list(ask, "payments")?
        .iter()
        .map(|p| p.as_i64().map(usd).ok_or_else(|| Fault("payments are whole cents".to_owned())))
        .collect::<Result<Vec<_>, _>>()?;
    let query = TxPreneedQuery {
        as_of: CivilDate::new(2026, 12, 1).map_err(fault)?,
        contract_price: usd(whole(ask, "price")?),
        payments,
        earnings: usd(whole(ask, "earnings")?),
        cancellation: match text(ask, "cancel")? {
            "standard" => CancellationKind::PurchaserStandard,
            "first-year" => CancellationKind::PurchaserFirstYear,
            "seller" => CancellationKind::SellerSolicited,
            other => return Err(Fault(format!("unknown cancellation '{other}'"))),
        },
    };
    let mut ctl = KernelCtl::new(
        registry.lookup(TX_PRENEED_KERNEL_ID).map_err(fault)?,
        PhiloxKey::from_sealer_bytes([0; 32]),
        DcInstant::from_secs(1_796_169_600).map_err(fault)?,
        WorkBudget::new(10_000),
        &NeverCancelProbe,
    );
    match evaluate_tx_preneed(&edition, &world, &query, &mut ctl, &mut NullLawTraceSink)
        .map_err(fault)?
    {
        TxPreneedEvaluation::Computed(c) => Ok(object([
            ("paid", cents(&c.total_paid)),
            ("retained", cents(&c.total_retained)),
            ("deposited", cents(&c.total_deposited)),
            ("refund", cents(&c.refund)),
            ("fromTrust", cents(&c.trust_payout)),
            ("fromSeller", cents(&c.seller_funded)),
            ("digest", string(c.output_digest.to_hex())),
            (
                "schedule",
                array(c.schedule.iter().map(|p| {
                    object([
                        ("paid", cents(&p.payment)),
                        ("retained", cents(&p.retained)),
                        ("deposited", cents(&p.deposited)),
                    ])
                })),
            ),
        ])),
        TxPreneedEvaluation::Indeterminate { reason, .. } => Err(Fault(format!("{reason:?}"))),
    }
}

fn local(at: DcInstant, zone: &ZoneRef) -> Result<JsonValue, Fault> {
    let (civil, offset) = CivilDateTime::from_instant(at, zone.clone()).map_err(fault)?;
    Ok(string(format!("{}T{}{offset}", civil.date(), civil.time())))
}

/// A 48-hour wait or a 24-hour limit from a local start time, read both ways the words can be read:
/// hours that pass, and hours on the clock.
pub fn clock(ask: &JsonObject) -> Result<Answer, Fault> {
    let zone = ZoneRef::new("America/Chicago").map_err(fault)?;
    let date = CivilDate::new(whole(ask, "year")?, whole(ask, "month")?, whole(ask, "day")?)
        .map_err(fault)?;
    let time = CivilTime::new(whole(ask, "hour")?, whole(ask, "minute")?, 0).map_err(fault)?;
    let start = CivilDateTime::new(date, time, zone.clone()).to_instant().map_err(fault)?;
    let clock = if flag(ask, "limit") {
        LegalClock::tx_holding_limit_24h_unread_default(
            EditionId::mint(TX_HOLDING_EDITION_ID).map_err(fault)?,
            Duration::ZERO,
        )
    } else {
        LegalClock::tx_cremation_wait_48h(EditionId::mint(TX_WAITING_EDITION_ID).map_err(fault)?)
    }
    .map_err(fault)?;
    let due = clock
        .compute_deadlines(&ClockEvidence::point(start, start))
        .map_err(fault)?;
    let shown = |at: Option<DcInstant>| at.map_or(Ok(JsonValue::Null), |at| local(at, &zone));
    let minutes = |at: DcInstant| int((at.as_micros() - start.as_micros()) / 60_000_000);
    Ok(object([
        ("start", local(start, &zone)?),
        ("elapsed", shown(due.elapsed)?),
        ("onTheClock", shown(due.wall_clock)?),
        ("binding", local(due.binding, &zone)?),
        ("bindingMinutes", minutes(due.binding)),
        ("byClock", JsonValue::Bool(due.binding_reading == Reading::WallClock)),
        ("elapsedMinutes", due.elapsed.map_or(JsonValue::Null, minutes)),
        ("clockMinutes", due.wall_clock.map_or(JsonValue::Null, minutes)),
    ]))
}
