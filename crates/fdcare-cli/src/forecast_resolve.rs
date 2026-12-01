//! Derive one Sim outcome from the operator's protected first-capture store.
//! Agents select only a previously registered forecast ID. They cannot select a
//! source file, a later revision, an outcome category, eligibility, or a clock.
mod source;

use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{ForecastId, WorldKind};
use fdcare_core::time::{DcInstant, TimestampRoundingRole};
use fdcare_ledger::forecast::ForecastRegistry;
use fdcare_ledger::ledger::{
    CellId, LedgerReader, LedgerRefusal, LedgerWriter, NoopTraceSink, RecordTime, Store,
};
use fdcare_ledger::source_resolver::{SourceSnapshot, resolve_source_snapshot};
use fdcare_ledger::tape::ResolutionKind;

use super::store_read::{ReadError, write_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, fdcare_cmd, format_trace, format_unix_utc,
};

fn ledger_error(error: LedgerRefusal) -> ReadError {
    ReadError(
        error.code(),
        "could not authenticate or commit the source resolution".into(),
    )
}

fn resolution_clock() -> Result<DcInstant, ReadError> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ReadError(248, "resolution clock is unavailable".into()))?
        .as_nanos();
    let nanos = i128::try_from(nanos)
        .map_err(|_| ReadError(248, "resolution clock is out of range".into()))?;
    DcInstant::from_nanos_fail_closed(nanos, TimestampRoundingRole::RegistrationOrWitness)
        .map_err(|_| ReadError(248, "resolution clock is out of range".into()))
}

pub(super) fn resolve(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    let [id] = rest else {
        return Err(ReadError::usage(
            "forecast resolve requires one registered forecast ID",
        ));
    };
    let id = ForecastId::mint(id).map_err(|_| ReadError::usage("invalid forecast ID"))?;
    let world = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "source resolution requires a bound world".into()))?
        .world();
    if world.kind() != WorldKind::Sim {
        return Err(ReadError(
            329,
            "source resolution requires a Sim world".into(),
        ));
    }
    source::require_isolated_process()?;
    let (mut store, cells) = write_store(env, world)?;
    if !cells.contains(&CellId::Forecast) || !cells.contains(&CellId::Tape) {
        return Err(ReadError::usage(
            "source resolution requires provisioned forecast and tape cells",
        ));
    }
    let mut sink = NoopTraceSink;
    let mut writers = std::collections::BTreeMap::new();
    let mut order = [CellId::Forecast, CellId::Tape];
    order.sort_unstable();
    for cell in order {
        let epoch = store
            .active_epoch(WorldKind::Sim, cell)
            .map_err(ledger_error)?
            .unwrap_or(1);
        let writer = LedgerWriter::open(&mut store, WorldKind::Sim, cell, epoch, &mut sink)
            .map_err(ledger_error)?;
        writers.insert(cell, writer);
    }
    let mut forecast_writer = writers
        .remove(&CellId::Forecast)
        .expect("forecast writer opened");
    let mut tape_writer = writers.remove(&CellId::Tape).expect("tape writer opened");
    let registry = ForecastRegistry::open(&mut store, WorldKind::Sim, &mut sink).map_err(|e| {
        ReadError(
            e.code(),
            "cannot reconstruct authenticated forecasts".into(),
        )
    })?;
    let forecast = registry.get(&id).ok_or_else(|| {
        ReadError(
            220,
            "forecast ID is not registered in this partition".into(),
        )
    })?;
    let captured = source::read(store.partition_path(), forecast.record.config_digest, env)?;
    captured
        .binding
        .validate_forecast(&forecast.record)
        .map_err(|e| {
            ReadError(
                e.code(),
                "the operator binding disagrees with the registered forecast".into(),
            )
        })?;
    let now = resolution_clock()?;
    let recorded =
        RecordTime::new(now.as_micros(), "sim-source-resolver-utc", 0).map_err(ledger_error)?;
    let outcome = resolve_source_snapshot(
        &mut store,
        &mut forecast_writer,
        &mut tape_writer,
        &id,
        &captured.binding,
        SourceSnapshot {
            manifest: &captured.manifest,
            content: &captured.content,
            terms: &captured.terms,
        },
        now,
        recorded,
        &mut sink,
    )
    .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let snapshot = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(&mut store, &cells, &mut sink)
        .map_err(ledger_error)?;
    let anchor_ref = snapshot.to_anchor_ref().map_err(ledger_error)?;
    forecast_writer.close(&mut store).map_err(ledger_error)?;
    tape_writer.close(&mut store).map_err(ledger_error)?;
    let kind = match outcome.kind {
        ResolutionKind::First => "first",
        ResolutionKind::Restated(_) => "restated",
        ResolutionKind::Void(_) => "void",
    };
    let mut data = JsonObject::new();
    for (key, value) in [
        ("forecast_id", id.as_str().to_owned()),
        ("kind", kind.to_owned()),
        (
            "forecast_resolution_seq",
            outcome.fcst_resolution_seq.to_string(),
        ),
        (
            "tape_resolution_seq",
            outcome.tape_resolution_seq.to_string(),
        ),
        ("tape_entry_id", outcome.tape_entry_id.to_string()),
        ("outcome_claim", outcome.outcome_claim.as_digest().to_hex()),
        ("source_manifest_digest", captured.manifest_digest.to_hex()),
        ("anchor_ref", anchor_ref.to_string()),
    ] {
        data.insert(key, JsonValue::Str(value));
    }
    let envelope = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: world.kind(),
            instance: world.instance().as_str().into(),
            tenant: Some(store.identity().tenant().as_str().into()),
        })
        .anchor(EnvelopeAnchor {
            heads: snapshot
                .0
                .into_iter()
                .map(|(cell, seq, digest)| AnchorHead {
                    cell: cell.canonical_id().into(),
                    seq,
                    digest: digest.to_hex(),
                })
                .collect(),
            as_of: Some(format_unix_utc(now.to_secs_and_subsec_micros().0)),
            freshness: AnchorFreshness::Current,
        })
        .data_extension("resolution", JsonValue::Object(data))
        .add_next_action(NextAction {
            command: fdcare_cmd(
                "forecast score",
                vec![
                    id.as_str().into(),
                    "--world".into(),
                    parsed.world_id.clone(),
                ],
            ),
            why: "read the proper loss derived from the immutable source outcome".into(),
            requires: "same world and tenant partition".into(),
        })
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| {
            ReadError(
                e.code(),
                "could not seal the source resolution receipt".into(),
            )
        })?;
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            format!(
                "Resolved {} from first capture {} ({kind}).\n",
                id.as_str(),
                captured.manifest_digest
            )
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
