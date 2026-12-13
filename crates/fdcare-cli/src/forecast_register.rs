//! Register an operator-admitted Sim slot. Every mutating decision is repeated under the
//! forecast cell writer lease. Only the local UTC clock supplies a registration time.
mod input;

use fdcare_claim::envelope::format_dc_instant_rfc3339;
use fdcare_core::ids::WorldKind;
use fdcare_core::time::{DcInstant, TimestampRoundingRole};
use fdcare_ledger::forecast::{
    CommittedForecast, Eligibility, ForecastDistribution, ForecastPurpose, ForecastRecord,
    ForecastRegistry, PrincipalKind, evaluate_eligibility,
};
use fdcare_ledger::ledger::{
    Anchor, CellId, LedgerReader, LedgerRecord, LedgerRefusal, LedgerWriter, NoopTraceSink,
    RecordTime, Store,
};
use fdcare_runtime::filesystem::FilesystemStore;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    ParsedArgs, VerbRow,
    forecast_read::{filter_scope, handle},
    format_trace,
    store_read::{ReadError, read_store, write_store},
};

fn ledger_error(e: LedgerRefusal) -> ReadError {
    ReadError(
        e.code(),
        "could not verify or persist the forecast ledger receipt".into(),
    )
}

fn registration_time() -> Result<DcInstant, ReadError> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ReadError(248, "cannot read the registration clock".into()))?
        .as_nanos();
    let nanos =
        i128::try_from(nanos).map_err(|_| ReadError(248, "registration clock overflow".into()))?;
    DcInstant::from_nanos_fail_closed(nanos, TimestampRoundingRole::RegistrationOrWitness)
        .map_err(|_| ReadError(248, "registration clock is out of range".into()))
}

fn same_prediction_domain(a: &ForecastDistribution, b: &ForecastDistribution) -> bool {
    match (a, b) {
        (
            ForecastDistribution::Categorical { probs_ppm: x },
            ForecastDistribution::Categorical { probs_ppm: y },
        ) => x.len() == y.len(),
        (
            ForecastDistribution::Quantiles { pairs: x },
            ForecastDistribution::Quantiles { pairs: y },
        ) => x.iter().map(|p| p.0).eq(y.iter().map(|p| p.0)),
        (
            ForecastDistribution::Interval { level_bps: x, .. },
            ForecastDistribution::Interval { level_bps: y, .. },
        ) => x == y,
        (ForecastDistribution::Normal { .. }, ForecastDistribution::Normal { .. }) => true,
        _ => false,
    }
}

// A baseline from another release, estimand, schedule or scoring domain cannot discharge this slot.
fn matching_baseline(
    prior: &CommittedForecast,
    record: &ForecastRecord,
    name: &str,
    source_bound: bool,
) -> bool {
    let b = &prior.record;
    matches!(&b.purpose, ForecastPurpose::Baseline { baseline_name } if baseline_name == name)
        && b.author.kind == PrincipalKind::Baseline
        && b.question == record.question
        && b.slot == record.slot
        && b.lane == record.lane
        && b.measurand == record.measurand
        && b.segment.estimand == record.segment.estimand
        && b.segment.region == record.segment.region
        && b.segment.horizon_days == record.segment.horizon_days
        && b.registration_rule == record.registration_rule
        && b.cutoff_rule == record.cutoff_rule
        && b.outcome_rule == record.outcome_rule
        && b.scoring_rule == record.scoring_rule
        && b.test_regime == record.test_regime
        && (!source_bound || b.config_digest == record.config_digest)
        && same_prediction_domain(&b.distribution, &record.distribution)
        && prior.recorded_upper < b.cutoff_rule.lower_bound()
        && prior
            .witness
            .as_ref()
            .is_none_or(|w| w.verified && w.accepted_hi < b.cutoff_rule.lower_bound())
}

// A registration receipt always refers to its original sequence. Build the minimum closed
// cut for that prefix, even if an earlier registration resolved against another cell.
fn receipt_anchor(
    store: &mut FilesystemStore,
    receipt: &CommittedForecast,
) -> Result<Anchor, ReadError> {
    let reader = LedgerReader::new(WorldKind::Sim);
    let mut required = BTreeMap::from([(CellId::Forecast, receipt.reg_seq)]);
    let mut pending = BTreeSet::from([CellId::Forecast]);
    let mut cache = BTreeMap::<CellId, (Vec<LedgerRecord>, usize)>::new();
    let mut heads = BTreeMap::new();
    while let Some(cell) = pending.pop_first() {
        let end = usize::try_from(required[&cell])
            .map_err(|_| ReadError(232, "anchor sequence exceeds addressable prefix".into()))?;
        let (records, next) = match cache.entry(cell) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => e.insert((
                reader
                    .read_committed_records(store, cell, &mut NoopTraceSink)
                    .map_err(ledger_error)?,
                0,
            )),
        };
        let last = records.get(end).ok_or_else(|| {
            ReadError(
                232,
                "missing registration dependency in committed prefix".into(),
            )
        })?;
        let digest = last.digest().map_err(ledger_error)?;
        heads.insert(cell, (last.seq, digest));
        for record in &records[*next..=end] {
            for &(dep, seq) in &record.deps {
                if required.get(&dep).is_none_or(|&old| seq > old) {
                    required.insert(dep, seq);
                    pending.insert(dep);
                }
            }
        }
        *next = end + 1;
    }
    if heads.get(&CellId::Forecast) != Some(&(receipt.reg_seq, receipt.reg_record_digest)) {
        return Err(ReadError(
            235,
            "registered sequence differs from verified receipt".into(),
        ));
    }
    Ok(Anchor(
        heads
            .into_iter()
            .map(|(cell, (seq, digest))| (cell, seq, digest))
            .collect(),
    ))
}

pub(super) fn register(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage(
            "forecast register accepts named arguments only",
        ));
    }
    let world = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast registration requires a bound world".into()))?
        .world();
    if world.kind() != WorldKind::Sim {
        return Err(ReadError(
            329,
            "forecast registration requires a Sim world".into(),
        ));
    }
    let dry = parsed.passed_flags.iter().any(|f| f == "--dry-run");
    let (mut store, cells) = if dry {
        read_store(env, world)?
    } else {
        write_store(env, world)?
    };
    if !cells.contains(&CellId::Forecast) {
        return Err(ReadError::usage(
            "CELL-FCST has not been provisioned for this partition",
        ));
    }
    let mut record = input::load(store.partition_path(), parsed)?;
    let source_bound = input::validate_source_binding(store.partition_path(), &record)?;
    let mut sink = NoopTraceSink;
    let mut writer = if dry {
        None
    } else {
        let epoch = store
            .active_epoch(WorldKind::Sim, CellId::Forecast)
            .map_err(ledger_error)?
            .unwrap_or(1);
        Some(
            LedgerWriter::open(
                &mut store,
                WorldKind::Sim,
                CellId::Forecast,
                epoch,
                &mut sink,
            )
            .map_err(ledger_error)?,
        )
    };
    let mut registry =
        ForecastRegistry::open(&mut store, WorldKind::Sim, &mut sink).map_err(|e| {
            ReadError(
                e.code(),
                "could not reconstruct authenticated forecast registrations".into(),
            )
        })?;
    // The clock is not submission data. Match every committed view after restoring
    // its original time, so retrying an older view remains read-only after newer ones.
    let previous = registry
        .registrations_for_slot(&record.question, &record.slot, &record.author)
        .find(|prior| {
            let mut candidate = record.clone();
            candidate.registered_at = prior.record.registered_at;
            candidate == prior.record
        })
        .cloned();
    let original = registry
        .get_by_slot(&record.question, &record.slot, &record.author)
        .cloned();
    let secondary = record.purpose == ForecastPurpose::ProspectiveSecondaryView;
    if let Some(old) = &previous {
        record = old.record.clone();
    } else {
        if secondary
            && original
                .as_ref()
                .is_none_or(|r| r.record.purpose != ForecastPurpose::ProspectivePrimary)
        {
            return Err(ReadError(
                230,
                "an operator-admitted secondary view requires this author's existing primary in the same question and slot".into(),
            ));
        }
        record.registered_at = registration_time()?;
        registry.validate_slot_successor(&record).map_err(|error| {
            ReadError(error.code(), "the slot's original forecast and scoring context are frozen; use an admitted non-primary view".into())
        })?;
        let history = registry.ledger_records();
        if history.iter().any(|prior| {
            prior.record.question == record.question
                && prior.record.lane == record.lane
                && prior.record.test_regime != record.test_regime
        }) {
            return Err(ReadError(
                227,
                "the question and lane already use a different test regime".into(),
            ));
        }
        if matches!(record.purpose, ForecastPurpose::ProspectivePrimary) {
            for name in &record.required_baselines {
                if !history
                    .iter()
                    .any(|prior| matching_baseline(prior, &record, name, source_bound))
                {
                    return Err(ReadError(
                        222,
                        "a required baseline is missing for the same slot and scoring context"
                            .into(),
                    ));
                }
            }
        }
        if !secondary && record.registered_at >= record.cutoff_rule.lower_bound() {
            return Err(ReadError(
                221,
                "the registration clock is at or beyond the slot cutoff".into(),
            ));
        }
    }
    let registered_at = record.registered_at;
    let commit = match (previous, writer.as_mut()) {
        (Some(old), _) => Some(old),
        (None, Some(w)) => {
            let time = RecordTime::new(registered_at.as_micros(), "sim-operator-utc", 0)
                .map_err(ledger_error)?;
            Some(
                registry
                    .register_prospective(&mut store, w, record.clone(), None, time, &mut sink)
                    .map_err(|e| {
                        ReadError(e.code(), "could not register the admitted forecast".into())
                    })?,
            )
        }
        (None, None) => None,
    };
    let tenant = store.identity().tenant().as_str();
    let scope = filter_scope(&parsed.world_id, tenant);
    let question = handle(&scope, "question", record.question.as_str());
    let slot = handle(&scope, "slot", record.slot.as_str());
    let mut data = JsonObject::new();
    data.insert("question", JsonValue::Str(question));
    data.insert("slot", JsonValue::Str(slot.clone()));
    data.insert("lane", JsonValue::Str(record.lane.as_str().into()));
    data.insert(
        "author",
        JsonValue::Str(handle(&scope, "author", &record.author.canonical_label())),
    );
    data.insert("dry_run", JsonValue::Bool(dry));
    data.insert("registered", JsonValue::Bool(commit.is_some()));
    if secondary {
        data.insert("purpose", JsonValue::Str("prospective_secondary_view".into()));
        if let Some(original) = &original {
            data.insert(
                "frozen_forecast_id",
                JsonValue::Str(original.forecast_id.as_str().into()),
            );
        }
    }
    data.insert(
        "cutoff_us",
        JsonValue::Str(record.cutoff_rule.lower_bound().as_micros().to_string()),
    );
    data.insert(
        "horizon_days",
        JsonValue::Str(record.segment.horizon_days.to_string()),
    );
    let mut text = format!("Validated forecast slot {slot}");
    let mut heads = Vec::new();
    if let Some(receipt) = &commit {
        let anchor = receipt_anchor(&mut store, receipt)?;
        let at = anchor.to_anchor_ref().map_err(ledger_error)?;
        let eligible = evaluate_eligibility(
            record.world,
            &record.purpose,
            record.cutoff_rule,
            registered_at,
            receipt.recorded_upper,
            // The receipt cut ends at registration. A later optional Sim witness belongs
            // to a later assessment and cannot change the original response on retry.
            None,
        );
        data.insert(
            "forecast_id",
            JsonValue::Str(receipt.forecast_id.as_str().into()),
        );
        data.insert(
            "record_digest",
            JsonValue::Str(receipt.content_digest.to_hex()),
        );
        data.insert("anchor_ref", JsonValue::Str(at.to_string()));
        data.insert(
            "registered_at_us",
            JsonValue::Str(registered_at.as_micros().to_string()),
        );
        data.insert(
            "eligible_at_registration",
            JsonValue::Bool(matches!(eligible, Eligibility::Eligible)),
        );
        data.insert("witness_required", JsonValue::Bool(false));
        heads = anchor
            .0
            .into_iter()
            .map(|(cell, seq, digest)| AnchorHead {
                cell: cell.canonical_id().into(),
                seq,
                digest: digest.to_hex(),
            })
            .collect();
        text = format!(
            "Registered {}{} for slot {slot}",
            if secondary { "descriptive view " } else { "" },
            receipt.forecast_id.as_str()
        );
    }
    if let Some(w) = writer {
        w.close(&mut store).map_err(ledger_error)?;
    }
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: world.kind(),
            instance: world.instance().as_str().into(),
            tenant: Some(store.identity().tenant().as_str().into()),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(format_dc_instant_rfc3339(registered_at)),
            freshness: if dry && commit.is_none() {
                AnchorFreshness::Unknown
            } else {
                AnchorFreshness::Current
            },
        })
        .data_extension("registration", JsonValue::Object(data));
    // Baseline receipts are inputs to primary registration. Preserve their
    // existing wire contract and offer the follow-up on the primary prediction.
    if !dry
        && record.purpose == ForecastPurpose::ProspectivePrimary
        && let Some(receipt) = &commit
    {
        builder = builder.add_next_action(super::forecast_score::score_action(
            &receipt.forecast_id,
            &parsed.world_id,
        ));
    }
    let envelope = builder.seal(DeterminismClass::Exact).build().map_err(|e| {
        ReadError(
            e.code(),
            "could not seal the forecast registration receipt".into(),
        )
    })?;
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            format!("{text}\n")
        },
        stderr: String::new(),
        trace_event: format_trace(
            &row.name,
            0,
            None,
            None,
            &parsed.world_id,
            regs.catalog.refusals_digest(),
        ),
    })
}
