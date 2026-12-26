//! Live custody priorities from one authenticated, read-only register projection.
//! Default holding limits are estimates, never determinations of governing law.

use super::{JsonObject, JsonValue, ProbeContext, SourceState, TriageItem, store_read};
use crate::custody_read::{CasePages, tag_recheck_id};
use fdcare_core::refusal::CommandTemplate;
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, NoopTraceSink};
use fdcare_ledger::registers::FIVE_REGISTER_CELLS;
use fdcare_world::registers::{
    CustodyState, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, DiscrepancyKind, RegisterCellKind,
    WorldRegisterProjection,
};
use std::collections::BTreeMap;

type Sources = BTreeMap<&'static str, SourceState>;
const SOURCE_IDS: [&str; 5] = [
    "custody_unknown",
    "identity_discrepancies",
    "clock_breaches",
    "clocks_due_24h",
    "open_interlocks",
];
const HOUR: i64 = 3_600_000_000;

fn unavailable(reason: String) -> (Sources, Option<JsonValue>) {
    (
        SOURCE_IDS
            .into_iter()
            .map(|id| (id, SourceState::Unavailable(reason.clone())))
            .collect(),
        None,
    )
}

pub(super) fn gather(ctx: &ProbeContext<'_>) -> (Sources, Option<JsonValue>) {
    let Some(bound) = ctx.parsed.bound_world.as_ref() else {
        return unavailable(super::NO_WORLD.to_owned());
    };
    if super::store_unset(ctx.env) {
        return unavailable(super::NO_STORE.to_owned());
    }
    if ctx.regs.verbs.active_by_id("verb-case-show").is_none() {
        return (BTreeMap::new(), None);
    }
    let (now, as_of) = match store_read::precise_clock(ctx.env) {
        Ok(clock) => clock,
        Err(store_read::ReadError(code, _)) => {
            return unavailable(format!(
                "custody clocks are unavailable (FDCARE-REF-{code:03})"
            ));
        }
    };
    let (mut store, _) = match store_read::read_store(ctx.env, bound.world()) {
        Ok(store) => store,
        // The store checks the manifest and provisioned keys before it
        // hands us a reader. Never forward storage details or key paths.
        Err(store_read::ReadError(235, _)) => {
            return unavailable(
                "custody read did not authenticate a register view at open (FDCARE-REF-235)"
                    .to_owned(),
            );
        }
        Err(store_read::ReadError(code, _)) => {
            return unavailable(format!(
                "custody registers did not open read-only (FDCARE-REF-{code:03})"
            ));
        }
    };
    let view = match store.register_projection(&mut NoopTraceSink) {
        Ok(view) => view,
        Err(error) => {
            return unavailable(format!(
                "custody register projection did not authenticate (FDCARE-REF-{:03})",
                error.code()
            ));
        }
    };
    let mut evidence = JsonObject::new();
    evidence.insert("as_of", JsonValue::Str(as_of));
    evidence.insert(
        "state_digest",
        JsonValue::Str(view.state.state_digest().to_hex()),
    );
    evidence.insert(
        "state_digest_v2",
        JsonValue::Str(view.state.state_digest_v2().to_hex()),
    );
    if view
        .state
        .units
        .values()
        .any(|unit| unit.holding_breach.is_some())
    {
        evidence.insert(
            "custody_digest_v3",
            JsonValue::Str(
                view.state
                    .cell_state_digest_v3(RegisterCellKind::Custody)
                    .to_hex(),
            ),
        );
    }
    evidence.insert(
        "projection_digest",
        JsonValue::Str(view.output_digest.to_hex()),
    );
    evidence.insert(
        "heads",
        JsonValue::Array(
            // register_projection requires and verifies all six cells.
            // The replay anchor omits empty cells. Keep those visible
            // without claiming a sequence or digest for a nonexistent row.
            std::iter::once(CellId::OperationJournal)
                .chain(FIVE_REGISTER_CELLS)
                .map(|cell| {
                    let mut head = JsonObject::new();
                    head.insert("cell", JsonValue::Str(cell.canonical_id().to_owned()));
                    if let Some((seq, digest)) = view.high_water_mark.hwm(cell) {
                        head.insert("seq", JsonValue::Str(seq.to_string()));
                        head.insert("digest", JsonValue::Str(digest.to_hex()));
                    } else {
                        head.insert("seq", JsonValue::Null);
                        head.insert("digest", JsonValue::Null);
                    }
                    JsonValue::Object(head)
                })
                .collect(),
        ),
    );
    let pages = CasePages::new(
        &ctx.parsed.world_id,
        bound.descriptor().data_hash(),
        store.identity().tenant().as_str(),
        &view,
        now,
    );
    (
        project(&view.state, now, &pages)
            .into_iter()
            .map(|(id, items)| (id, SourceState::Live(items)))
            .collect(),
        Some(JsonValue::Object(evidence)),
    )
}

fn item(
    source: &'static str,
    id: String,
    command: CommandTemplate,
    clock: &'static str,
    time_left_us: Option<i128>,
    why: &str,
) -> TriageItem {
    TriageItem {
        source,
        id,
        clock,
        time_left_us,
        command,
        why: why.to_owned(),
    }
}

fn project(
    projection: &WorldRegisterProjection,
    now: DcInstant,
    pages: &CasePages<'_>,
) -> BTreeMap<&'static str, Vec<TriageItem>> {
    let mut sources: BTreeMap<_, Vec<_>> =
        SOURCE_IDS.into_iter().map(|id| (id, Vec::new())).collect();
    let mut push = |item: TriageItem| {
        sources
            .get_mut(item.source)
            .expect("known custody source")
            .push(item)
    };
    for &(unit, start) in pages.units.values() {
        let command = || pages.command(unit.provider_case, start);
        if let Some(id) = tag_recheck_id(unit) {
            push(item(
                "identity_discrepancies",
                id,
                command(),
                "observed tag conflict",
                None,
                "a tag reading conflicts with the unit (FDCARE-REF-121). Inspect the case and its stage-2 verification evidence",
            ));
        }
        let ambient_since = match &unit.custody {
            CustodyState::CustodyUnknown {
                last_ambient_since,
                ..
            } => {
                push(item(
                    "custody_unknown",
                    format!("U-{}", unit.unit.as_u64()),
                    command(),
                    "no attested custody",
                    None,
                    "custody is unknown; inspect the case, reconciliation holds and holding-clock history",
                ));
                // Loss of custody cannot erase an already running holding estimate.
                *last_ambient_since
            }
            CustodyState::InCustody { ambient_since, .. } => *ambient_since,
            CustodyState::InTransfer {
                countersign_by,
                ambient_since,
                ..
            } => {
                if let Some(clock) = deadline(
                    command,
                    format!("transfer-U-{}", unit.unit.as_u64()),
                    *countersign_by,
                    now,
                    false,
                ) {
                    push(clock);
                }
                *ambient_since
            }
            _ => None,
        };
        if let Some(missed) = unit.holding_breach {
            // A performed recovery can stop the clock without resolving the
            // breach. Count the same exposure only once while it still runs.
            let running = ambient_since == Some(missed.started_at);
            let kind = if running { "holding" } else { "holding-breach" };
            push(item(
                "clock_breaches",
                format!("{kind}-U-{}", unit.unit.as_u64()),
                command(),
                "recorded Sim holding breach",
                running
                    .then(|| i128::from(missed.due_at.as_micros()) - i128::from(now.as_micros())),
                "the provisional Sim holding limit was missed (FDCARE-REF-122) and remains blocking. Inspect the case and its recovery evidence",
            ));
            if running {
                continue;
            }
        }
        if let Some(since) = ambient_since {
            let due = DcInstant::from_micros(
                since
                    .as_micros()
                    .saturating_add(i64::from(DEFAULT_HOLDING_CLOCK_LIMIT_HOURS) * HOUR),
            );
            if let Some(clock) = deadline(
                command,
                format!("holding-U-{}", unit.unit.as_u64()),
                due,
                now,
                true,
            ) {
                push(clock);
            }
        }
    }
    for discrepancy in projection
        .discrepancies
        .values()
        .filter(|d| d.closed_by_act.is_none())
    {
        let Some(&(unit, start)) = pages.units.get(&discrepancy.unit) else {
            continue;
        };
        let (source, why) = match discrepancy.kind {
            DiscrepancyKind::IdentityMismatch => (
                "identity_discrepancies",
                "an identity discrepancy is open; inspect the case and its human reconciliation requirements",
            ),
            DiscrepancyKind::ClockBreach => (
                "clock_breaches",
                "a custody clock breach is recorded and remains open; inspect the case",
            ),
            _ => (
                "open_interlocks",
                "a custody discrepancy is open; inspect the case and its clearing evidence",
            ),
        };
        push(item(
            source,
            format!("D-{}", discrepancy.id.as_u64()),
            pages.command(unit.provider_case, start),
            "recorded discrepancy",
            None,
            why,
        ));
    }
    for (case, objections) in &projection.open_objections {
        for objection in objections {
            push(item(
                "open_interlocks",
                format!("O-{}", objection.as_u64()),
                pages.command(*case, 0),
                "open objection",
                None,
                "a right-to-control objection is open; inspect the case and its human resolution requirements",
            ));
        }
    }
    sources
}

fn deadline(
    command: impl FnOnce() -> CommandTemplate,
    id: String,
    due: DcInstant,
    now: DcInstant,
    estimated: bool,
) -> Option<TriageItem> {
    let remaining = i128::from(due.as_micros()) - i128::from(now.as_micros());
    if remaining > i128::from(24 * HOUR) {
        return None;
    }
    let overdue = remaining < 0;
    Some(item(
        if overdue {
            "clock_breaches"
        } else {
            "clocks_due_24h"
        },
        id,
        command(),
        if estimated {
            "estimated default holding limit"
        } else {
            "custody countersignature deadline"
        },
        Some(remaining),
        match (estimated, overdue) {
            (true, true) => {
                "the default holding-clock estimate is overdue; inspect the governing rule and custody record"
            }
            (true, false) => {
                "the default holding-clock estimate is due within 24 h; inspect the governing rule and custody record"
            }
            (false, true) => {
                "the custody countersignature window has expired; inspect the pending transfer"
            }
            (false, false) => {
                "the custody countersignature is due within 24 h; inspect the pending transfer"
            }
        },
    ))
}
