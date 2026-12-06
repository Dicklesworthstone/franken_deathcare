//! Read-only due work and lane coverage from authenticated forecast and tape heads.
//! Counts describe ledger coverage only. They are never pooled scores or calibration.
use std::collections::BTreeMap;
use std::fmt::Write as _;

use fdcare_claim::envelope::{DEFAULT_PAGE_LIMIT, ListPage, MAX_PAGE_LIMIT};
use fdcare_ledger::forecast::{ForecastPurpose, ForecastRegistry};
use fdcare_ledger::ledger::{CellId, LedgerReader, NoopTraceSink};
use fdcare_ledger::tape::{LaneId, Section10Lane, StalenessMonitor, TapeRegistry};

use super::forecast_read::{filter_scope, handle};
use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, fdcare_cmd, format_trace,
};

struct LaneCounts {
    lane: LaneId,
    registrations: usize,
    unresolved: usize,
    due: usize,
}

pub(super) fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if row.id == "verb-forecast-due" {
        return super::forecast_read::due(row, rest, parsed, regs, env);
    }
    if !rest.is_empty() {
        return Err(ReadError::usage(
            "forecast lanes takes no positional arguments",
        ));
    }
    let limit = parsed
        .limit
        .as_deref()
        .map(str::parse::<u32>)
        .transpose()
        .map_err(|_| ReadError::usage("--limit must be an integer"))?
        .unwrap_or(DEFAULT_PAGE_LIMIT);
    if !(1..=MAX_PAGE_LIMIT).contains(&limit) {
        return Err(ReadError::usage("--limit must be in 1..=1000"));
    }
    let after = parsed
        .cursor
        .as_deref()
        .map(|value| {
            let digest = value
                .strip_prefix("digest:")
                .and_then(|hex| Digest32::from_hex(hex).ok())
                .ok_or_else(|| {
                    ReadError::usage("--cursor requires the preceding page's opaque lane handle")
                })?;
            Ok::<_, ReadError>(format!("digest:{digest}"))
        })
        .transpose()?;
    let world = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast lanes requires a bound world".into()))?
        .world();
    let (now, as_of) = clock(env)?;
    let (mut store, cells) = read_store(env, world)?;
    if !cells.contains(&CellId::Forecast) {
        return Err(ReadError::usage(
            "CELL-FCST is not provisioned in this partition",
        ));
    }
    let tenant = store.identity().tenant().as_str().to_owned();
    let scope = filter_scope(&parsed.world_id, &tenant);
    let registry =
        ForecastRegistry::open(&mut store, world.kind(), &mut NoopTraceSink).map_err(|e| {
            ReadError(
                e.code(),
                "cannot reconstruct authenticated forecast registrations".into(),
            )
        })?;
    let tape = if cells.contains(&CellId::Tape) {
        Some(
            TapeRegistry::open(&mut store, world.kind(), &mut NoopTraceSink).map_err(|e| {
                ReadError(
                    e.code(),
                    "cannot reconstruct authenticated source captures".into(),
                )
            })?,
        )
    } else {
        None
    };
    let anchor = LedgerReader::new(world.kind())
        .snapshot_closed_anchor(&mut store, &cells, &mut NoopTraceSink)
        .map_err(|e| {
            ReadError(
                e.code(),
                "could not authenticate the forecast dependency closure".into(),
            )
        })?;
    if anchor.hwm(CellId::Forecast) != registry.head()
        || tape
            .as_ref()
            .is_some_and(|tape| anchor.hwm(CellId::Tape) != tape.head())
    {
        return Err(ReadError(
            235,
            "forecast or tape projection differs from the verified anchor".into(),
        ));
    }
    let mut counts = BTreeMap::<String, LaneCounts>::new();
    for forecast in registry.registrations_after(None) {
        let record = &forecast.record;
        let entry = counts
            .entry(handle(&scope, "lane", record.lane.as_str()))
            .or_insert_with(|| LaneCounts {
                lane: record.lane.clone(),
                registrations: 0,
                unresolved: 0,
                due: 0,
            });
        entry.registrations += 1;
        if registry.outcome(&forecast.forecast_id).is_none() {
            entry.unresolved += 1;
            entry.due += usize::from(
                record.purpose != ForecastPurpose::ProspectiveSecondaryView
                    && record.cutoff_rule.lower_bound() <= now,
            );
        }
    }
    let mut items = Vec::new();
    let mut text = String::new();
    let mut last = None;
    let mut more = false;
    let mut bytes = 0;
    let mut degraded = false;
    for (key, counts) in counts {
        if after.as_ref().is_some_and(|after| key <= *after) {
            continue;
        }
        if items.len() == limit as usize {
            more = true;
            break;
        }
        let spec = Section10Lane::from_slug(counts.lane.as_str());
        let label = spec.map_or(key.as_str(), |spec| spec.slug());
        let mut item = JsonObject::new();
        for (name, value) in [
            ("lane", label.to_owned()),
            ("lane_handle", key.clone()),
            ("registration_count", counts.registrations.to_string()),
            ("unresolved_count", counts.unresolved.to_string()),
            ("due_count", counts.due.to_string()),
        ] {
            item.insert(name, JsonValue::Str(value));
        }
        let (state, capture_count, latest) = match (spec, &tape) {
            (Some(spec), Some(tape)) => {
                let status = tape.tape_status(
                    &counts.lane,
                    now,
                    StalenessMonitor {
                        max_age: spec.default_max_age(),
                    },
                    &mut NoopTraceSink,
                );
                if status
                    .source
                    .as_ref()
                    .is_some_and(|source| source.as_str() != spec.source_slug())
                {
                    return Err(ReadError(
                        248,
                        "a tape capture disagrees with the registered lane source".into(),
                    ));
                }
                (
                    if status.latest_entry.is_none() {
                        "Missing"
                    } else {
                        status.state.label()
                    },
                    Some(status.entry_count),
                    status.latest_entry,
                )
            }
            (None, _) => ("Unregistered", None, None),
            (_, None) => ("Unavailable", None, None),
        };
        item.insert("source_state", JsonValue::Str(state.into()));
        item.insert(
            "registered_source",
            spec.map_or(JsonValue::Null, |spec| {
                JsonValue::Str(spec.source_slug().into())
            }),
        );
        item.insert(
            "capture_count",
            capture_count.map_or(JsonValue::Null, |n| JsonValue::Str(n.to_string())),
        );
        item.insert(
            "latest_entry",
            latest.map_or(JsonValue::Null, |id| JsonValue::Str(id.to_string())),
        );
        let encoded = JsonValue::Object(item);
        let item_bytes = encoded.to_canonical_json().len() + 1;
        if bytes + item_bytes > 24 * 1024 {
            more = true;
            break;
        }
        bytes += item_bytes;
        degraded |= !matches!(state, "Live" | "Moved");
        let _ = writeln!(
            text,
            "{label}  {state}  {} registered, {} unresolved, {} due",
            counts.registrations, counts.unresolved, counts.due
        );
        items.push(encoded);
        last = Some(key);
    }
    let next = last.filter(|_| more);
    let exit = if degraded { 4 } else { 0 };
    let mut builder = EnvelopeBuilder::new(
        &row.name,
        if degraded {
            EnvelopeStatus::Degraded
        } else {
            EnvelopeStatus::Ok
        },
        exit,
    )
    .world(EnvelopeWorld {
        kind: world.kind(),
        instance: world.instance().as_str().into(),
        tenant: Some(tenant),
    })
    .anchor(EnvelopeAnchor {
        heads: anchor
            .0
            .into_iter()
            .map(|(cell, seq, digest)| AnchorHead {
                cell: cell.canonical_id().into(),
                seq,
                digest: digest.to_hex(),
            })
            .collect(),
        as_of: Some(as_of),
        freshness: AnchorFreshness::Current,
    })
    .data_extension("lanes", JsonValue::Array(items))
    .list_page(
        ListPage::new(limit, after, next.clone(), more)
            .map_err(|e| ReadError(e.code(), e.to_string()))?,
    )
    .seal(DeterminismClass::Exact);
    if let Some(cursor) = next {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd(
                &row.name,
                vec![
                    "--world".into(),
                    parsed.world_id.clone(),
                    "--cursor".into(),
                    cursor,
                    "--limit".into(),
                    limit.to_string(),
                ],
            ),
            why: "continue the authenticated lane coverage listing".into(),
            requires: "same world and tenant partition".into(),
        });
    }
    let envelope = builder
        .build()
        .map_err(|e| ReadError(e.code(), "could not seal lane coverage".into()))?;
    if text.is_empty() {
        text.push_str("No registered forecast lanes.\n");
    }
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
