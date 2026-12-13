//! Per-registration proper losses derived from authenticated, first-capture resolutions.
use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{EnvelopeClaim, EnvelopeClaimProvenance};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_core::ids::ForecastId;
use fdcare_core::time::DcInstant;
use fdcare_ledger::forecast::{
    CommittedForecast, DescriptiveReason, Eligibility, ForecastOutcomeRecord, ForecastScoringView,
    evaluate_eligibility,
};
use fdcare_ledger::ledger::{CellId, LedgerReader, NoopTraceSink};
use fdcare_ledger::tape::{ResolutionKind, Section10Lane, StalenessMonitor};

use super::forecast_read::{filter, filter_scope, handle};
use super::store_read::{ReadError, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonValue, NextAction,
    ParsedArgs, VerbRow, WorldKind, fdcare_cmd, format_trace,
};

pub(super) fn score_action(id: &ForecastId, world: &str) -> NextAction {
    NextAction {
        command: fdcare_cmd(
            "forecast score",
            vec![
                id.as_str().into(),
                "--world".into(),
                world.into(),
                "--json".into(),
            ],
        ),
        why: "check the registered forecast status and read its proper loss when available".into(),
        requires: "same world and tenant partition".into(),
    }
}

/// A missing loss on a historical, non-void resolution cannot be interpreted as zero.
fn scored_claim(
    view: &ForecastScoringView,
    forecast: &CommittedForecast,
    outcome: &ForecastOutcomeRecord,
    now: DcInstant,
    as_of: &str,
) -> Result<(EnvelopeClaim, i64), ReadError> {
    let record = &forecast.record;
    match evaluate_eligibility(
        record.world,
        &record.purpose,
        record.cutoff_rule,
        record.registered_at,
        forecast.recorded_upper,
        forecast.witness.as_ref(),
    ) {
        Eligibility::Eligible => {}
        Eligibility::Descriptive(
            DescriptiveReason::AfterCutoff | DescriptiveReason::OverlappingTimeBounds,
        ) => {
            return Err(ReadError(
                221,
                "registration did not precede the cutoff".into(),
            ));
        }
        Eligibility::Descriptive(DescriptiveReason::HindcastOnly { .. }) => {
            return Err(ReadError(
                224,
                "hindcast cannot be scored as prospective".into(),
            ));
        }
        Eligibility::Descriptive(_) => {
            return Err(ReadError(
                225,
                "registration lacks the required prospective evidence".into(),
            ));
        }
    }
    let loss = outcome.proper_loss_ppm.ok_or_else(|| {
        ReadError(
            228,
            "historical resolution has no reproducible proper-loss input".into(),
        )
    })?;
    let lane = Section10Lane::ALL
        .into_iter()
        .find(|lane| lane.lane_id() == record.lane)
        .ok_or_else(|| {
            ReadError(
                234,
                "no freshness policy is registered for this resolver lane".into(),
            )
        })?;
    let tape = view.tape();
    let capture = tape
        .get_entry(outcome.tape_entry_id)
        .ok_or_else(|| ReadError(232, "resolution refers to an unavailable capture".into()))?;
    tape.verify_first_capture_for_resolution(
        &record.lane,
        &capture.entry.vintage,
        &record.outcome_rule,
        capture.entry_id,
        now,
        StalenessMonitor {
            max_age: lane.default_max_age(),
        },
        &mut NoopTraceSink,
    )
    .map_err(|e| {
        ReadError(
            e.code(),
            "valid, fresh first-capture evidence is required".into(),
        )
    })?;

    // These strings are IDs or digests of verified records. The caller supplies no observations.
    let evidence = vec![
        forecast.reg_record_digest.to_hex(),
        capture.record_digest.to_hex(),
        outcome.outcome_claim.as_digest().to_hex(),
        outcome.tape_entry_id.to_string(),
    ];
    let lanes = vec![lane.slug().to_owned()];
    let provenance = if record.world == WorldKind::Sim {
        EnvelopeClaimProvenance::synthetic(evidence, None, lanes)
    } else {
        EnvelopeClaimProvenance::observed(evidence, None, lanes)
    };
    // FMT-ENV-1 intervals use binary64. Publish exact integers only when representable.
    if loss.unsigned_abs() > (1_u64 << 53) {
        return Err(ReadError(
            228,
            "scaled loss exceeds the exact numeric claim range".into(),
        ));
    }
    let claim = EnvelopeClaim::new_interval(
        format!("proper-loss-{}", forecast.content_digest),
        "proper-loss:ppm",
        forecast.forecast_id.as_str(),
        as_of,
        EvidenceClass::Derived,
        Color::Green,
        KnowledgeState::Known,
        FamilyKind::World,
        CalibrationFlag::Uncalibrated,
        None,
        None,
        Some(loss as f64),
        Some(loss as f64),
        "Enclosure",
        provenance,
    )
    .map_err(|e| ReadError(e.code(), e.to_string()))?;
    Ok((claim, loss))
}

pub(super) fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    let [id] = rest else {
        return Err(ReadError::usage(
            "forecast score requires one registered forecast ID",
        ));
    };
    let id = ForecastId::mint(id.as_str()).map_err(|_| ReadError::usage("invalid forecast ID"))?;
    let bound = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast score requires a bound world".into()))?;
    let world = bound.world();
    let (mut store, cells) = read_store(env, world)?;
    if !cells.contains(&CellId::Forecast) {
        return Err(ReadError::usage(
            "CELL-FCST is not provisioned in this partition",
        ));
    }
    let tenant = store.identity().tenant().as_str().to_owned();
    let scope = filter_scope(&parsed.world_id, &tenant);
    let author = filter(parsed.forecast_arg("--author"), "author", &scope)?;
    let lane = filter(parsed.forecast_arg("--lane"), "lane", &scope)?;
    // Pin both projections to the dependency-closed cut named by this response.
    // The store holds its read snapshot while the view authenticates that history.
    let (snapshot, available_us) = LedgerReader::new(world.kind())
        .snapshot_closed_anchor_with_availability(&mut store, &cells, &mut NoopTraceSink)
        .map_err(|e| {
            ReadError(
                e.code(),
                "forecast snapshot is not dependency-closed".into(),
            )
        })?;
    if snapshot.hwm(CellId::Forecast).is_none() {
        return Err(ReadError(
            220,
            "forecast ID is not registered in this partition".into(),
        ));
    }
    let view = ForecastScoringView::open_at_anchor(
        &mut store,
        world.kind(),
        &snapshot,
        &mut NoopTraceSink,
    )
    .map_err(|e| ReadError(e.code(), "cannot authenticate forecast scoring cut".into()))?;
    let (now, as_of) = precise_clock(env)?;
    let registry = view.forecasts();
    let forecast = registry.get(&id).ok_or_else(|| {
        ReadError(
            220,
            "forecast ID is not registered in this partition".into(),
        )
    })?;
    let author_id = handle(&scope, "author", &forecast.record.author.canonical_label());
    let lane_id = handle(&scope, "lane", forecast.record.lane.as_str());
    if author.as_ref().is_some_and(|a| a != &author_id)
        || lane.as_ref().is_some_and(|l| l != &lane_id)
    {
        return Err(ReadError(
            226,
            "forecast lies outside the requested author or lane".into(),
        ));
    }
    // Even a pending or void status reveals facts about the selected slot.
    // Check the exact registration, witness and source dependency chain before
    // returning any status, including degraded responses without a loss.
    view.validate_evaluation_time(&id, now).map_err(|e| {
        ReadError(
            e.code(),
            "evaluation time precedes the scoring evidence".into(),
        )
    })?;
    let heads = view
        .anchor()
        .0
        .iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(),
            seq: *seq,
            digest: digest.to_hex(),
        })
        .collect();

    let outcome = registry.outcome(&id);
    let (state, scored) = match outcome {
        None => ("pending", None),
        Some(o) => match o.kind {
            ResolutionKind::First => (
                "scored",
                Some(scored_claim(&view, forecast, o, now, &as_of)?),
            ),
            ResolutionKind::Void(_) => ("void", None),
            ResolutionKind::Restated(_) => ("restated", None),
        },
    };
    let (status, exit) = if scored.is_some() {
        (EnvelopeStatus::Ok, 0)
    } else {
        (EnvelopeStatus::Degraded, 4)
    };
    let mut builder = EnvelopeBuilder::new(row.name.as_str(), status, exit)
        .world(EnvelopeWorld {
            kind: world.kind(),
            instance: world.instance().as_str().to_owned(),
            tenant: Some(tenant),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(as_of),
            freshness: AnchorFreshness::Current,
        })
        .data_extension("forecast_id", JsonValue::Str(id.as_str().to_owned()))
        .data_extension("author", JsonValue::Str(author_id))
        .data_extension("lane", JsonValue::Str(lane_id))
        .data_extension("score_status", JsonValue::Str(state.to_owned()));
    let text = if let Some((claim, loss)) = scored {
        builder = builder.add_claim(claim);
        let mut text = format!("{}  proper loss {loss} ppm\n", id.as_str());
        // Rights inspection authenticates the entire partition at its read
        // clock. A later unrelated record need not invalidate this score.
        if available_us.is_none_or(|upper| upper <= i128::from(now.as_micros()))
            && let Some(o) = outcome
            && let Some(action) = super::tape_read::score_rights_action(
                view.tape(),
                o.tape_entry_id,
                now,
                &parsed.world_id,
            )
        {
            text.push_str("Inspect rights with ");
            text.push_str(&action.command.render_display());
            text.push('\n');
            builder = builder.add_next_action(action);
        }
        text
    } else {
        format!("{}  {state}\n", id.as_str())
    };
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    Ok(CliResult {
        exit_code: exit,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            text
        },
        stderr: String::new(),
        trace_event: format_trace(
            &row.name,
            exit,
            None,
            None,
            &parsed.world_id,
            regs.catalog.refusals_digest(),
        ),
    })
}
