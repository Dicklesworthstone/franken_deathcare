//! Operator reads of the seven §10.4 vintage lanes. The store is opened read-only and
//! authenticates the full configured world/tenant partition before exposing a capture.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::store_read::{ReadError, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, fdcare_cmd, format_trace,
};
use fdcare_claim::envelope::{DEFAULT_PAGE_LIMIT, ListPage, MAX_PAGE_LIMIT};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, LedgerReader, NoopTraceSink};
use fdcare_ledger::tape::{
    CommittedTapeEntry, LaneState, Section10Lane, StalenessMonitor, TapeEntryId, TapeRegistry,
};

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

fn describe_capture(record: &CommittedTapeEntry) -> JsonValue {
    let e = &record.entry;
    let mut item = JsonObject::new();
    item.insert("seq", string(record.seq));
    item.insert("entry_id", string(record.entry_id));
    item.insert("lane", string(e.lane.as_str()));
    item.insert("source", string(e.source.as_str()));
    item.insert("vintage", string(e.vintage.as_str()));
    item.insert(
        "population_vintage",
        e.population_vintage
            .as_ref()
            .map_or(JsonValue::Null, |v| string(v.as_str())),
    );
    item.insert("snapshot", string(e.snapshot.as_str()));
    item.insert("captured_us", string(e.captured.as_micros()));
    item.insert(
        "release_available_lo_us",
        string(e.release_available_lo.as_micros()),
    );
    item.insert(
        "endpoint_digest",
        string(Digest32::blake3(e.endpoint_url.as_bytes())),
    );
    item.insert("content_digest", string(e.content_digest));
    item.insert("terms_digest", string(e.terms_digest));
    item.insert("manifest_digest", string(e.manifest_digest));
    item.insert("recorded_state", string(e.lane_state.label()));
    JsonValue::Object(item)
}

/// Check the entire authenticated capture history before a source or page can
/// hide an invalid row. Rights inspection reopens *all* captures of a source,
/// including a sibling WONDER lane, so mixed histories cannot offer that link.
fn inspect_history(
    tape: &TapeRegistry,
    selected: &[Section10Lane],
    after: Option<u64>,
    now: DcInstant,
) -> Result<BTreeSet<&'static str>, ReadError> {
    let mut documented = BTreeSet::new();
    let mut incomplete = BTreeSet::new();
    let mut found = after.is_none();
    for id in tape.lanes() {
        let lane = Section10Lane::from_slug(id.as_str());
        for record in tape.entries_after(&id, None) {
            let entry = &record.entry;
            if entry.captured > now || entry.release_available_lo > now {
                return Err(ReadError(
                    248,
                    "observation time precedes a tape capture or release".into(),
                ));
            }
            let source = entry.source.as_str();
            if !tape.has_source_documents(record.entry_id)
                && selected.iter().any(|spec| spec.source_slug() == source)
            {
                incomplete.insert(source);
            }
            if let Some(lane) = lane {
                if source != lane.source_slug() {
                    return Err(ReadError(
                        248,
                        "tape capture disagrees with the registered lane source".into(),
                    ));
                }
                if selected.contains(&lane) {
                    found |= after == Some(record.seq);
                    documented.insert(lane.source_slug());
                }
            }
        }
    }
    if !found {
        return Err(ReadError::usage(
            "--cursor must name a capture in the selected tape history",
        ));
    }
    documented.retain(|source| !incomplete.contains(*source));
    Ok(documented)
}

fn rights_action(id: TapeEntryId, world: &str) -> NextAction {
    NextAction {
        command: fdcare_cmd(
            "data rights show",
            vec![
                "--artifact".into(),
                id.to_string(),
                "--world".into(),
                world.into(),
                "--json".into(),
            ],
        ),
        why: "verify the retained documents and rights of this displayed capture".into(),
        requires: "same world and provisioned tenant ledger".into(),
    }
}

/// A score can reference legacy metadata. Only offer the additional read if
/// the same source history would support the link from tape show.
pub(super) fn score_rights_action(
    tape: &TapeRegistry,
    id: TapeEntryId,
    now: DcInstant,
    world: &str,
) -> Option<NextAction> {
    let entry = &tape.get_entry(id)?.entry;
    let lane = Section10Lane::from_slug(entry.lane.as_str())?;
    if !tape.has_source_documents(id) {
        return None;
    }
    let documented = inspect_history(tape, &[lane], None, now).ok()?;
    documented
        .contains(lane.source_slug())
        .then(|| rights_action(id, world))
}

pub(super) fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage(
            "unexpected tape argument; use --source <source> to filter",
        ));
    }
    let show = row.name == "tape show";
    for flag in ["--source", "--limit", "--cursor"] {
        if parsed
            .passed_flags
            .iter()
            .filter(|s| s.as_str() == flag)
            .count()
            > 1
        {
            return Err(ReadError::usage("supply each tape value flag only once"));
        }
    }
    let selected: Vec<_> = Section10Lane::ALL
        .into_iter()
        .filter(|lane| {
            parsed
                .source
                .as_deref()
                .is_none_or(|id| id == lane.source_slug())
        })
        .collect();
    if selected.is_empty() {
        return Err(ReadError::usage(
            "unknown tape source; tape status lists the registered source IDs",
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
        .map(str::parse::<u64>)
        .transpose()
        .map_err(|_| {
            ReadError::usage("invalid --cursor; expected the previous page's final sequence")
        })?;
    let bound = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "a tape read requires a bound world".into()))?;
    let (mut store, cells) = read_store(env, bound.world())?;
    if !cells.contains(&CellId::Tape) {
        return Err(ReadError::usage(
            "CELL-TAPE is not provisioned in this partition",
        ));
    }
    let world = bound.world().kind();
    let (anchor, available_us) = LedgerReader::new(world)
        .snapshot_closed_anchor_with_availability(&mut store, &cells, &mut NoopTraceSink)
        .map_err(|e| {
            ReadError(
                e.code(),
                "cannot authenticate the tape dependency closure".into(),
            )
        })?;
    // An empty projection is valid only after all cross-cell references pass.
    let tape = if anchor.hwm(CellId::Tape).is_some() {
        TapeRegistry::open_at_anchor(&mut store, world, &anchor, &mut NoopTraceSink).map_err(
            |e| {
                ReadError(
                    e.code(),
                    "cannot reconstruct the authenticated tape history".into(),
                )
            },
        )?
    } else {
        TapeRegistry::new(world)
    };
    let (now, as_of) = precise_clock(env)?;
    if available_us.is_some_and(|upper| upper > i128::from(now.as_micros())) {
        return Err(ReadError(
            248,
            "observation time precedes committed tape snapshot evidence".into(),
        ));
    }
    let documented = inspect_history(&tape, &selected, after, now)?;
    let mut text = String::new();
    let mut states = Vec::with_capacity(selected.len());
    let mut records = Vec::<&CommittedTapeEntry>::new();
    let mut stale = false;
    for lane in selected {
        let id = lane.lane_id();
        let monitor = StalenessMonitor {
            max_age: lane.default_max_age(),
        };
        let view = tape.tape_status(&id, now, monitor, &mut NoopTraceSink);
        if view
            .source
            .as_ref()
            .is_some_and(|s| s.as_str() != lane.source_slug())
        {
            return Err(ReadError(
                248,
                format!(
                    "latest tape capture disagrees with the registered source of {}",
                    lane.slug()
                ),
            ));
        }
        let mut state = JsonObject::new();
        state.insert("lane", string(lane.slug()));
        state.insert("registered_source", string(lane.source_slug()));
        state.insert(
            "source",
            view.source
                .as_ref()
                .map_or(JsonValue::Null, |s| string(s.as_str())),
        );
        state.insert("state", string(view.state.label()));
        state.insert("capture_count", string(view.entry_count));
        state.insert(
            "latest_entry",
            view.latest_entry.map_or(JsonValue::Null, string),
        );
        state.insert(
            "latest_captured_us",
            view.latest_captured
                .map_or(JsonValue::Null, |t| string(t.as_micros())),
        );
        match &view.state {
            LaneState::Stale { since } => {
                state.insert("stale_since_us", string(since.as_micros()));
            }
            LaneState::Moved { to } => {
                state.insert("moved_to_digest", string(Digest32::blake3(to.as_bytes())));
            }
            LaneState::Live => {}
        }
        stale |= view.state.is_stale();
        text.push_str(&format!(
            "{} [{}]  {}  ({} captures)\n",
            lane.slug(),
            lane.source_slug(),
            view.state.label(),
            view.entry_count
        ));
        states.push(JsonValue::Object(state));
        if show {
            // inspect_history already checked every entry's source, including
            // those before this cursor or beyond the current page.
            records.extend(tape.entries_after(&id, after).take(limit as usize + 1));
        }
    }
    let status = if stale {
        EnvelopeStatus::Degraded
    } else {
        EnvelopeStatus::Ok
    };
    let exit = if stale { 4 } else { 0 };
    let heads = anchor
        .0
        .into_iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().into(),
            seq,
            digest: digest.to_hex(),
        })
        .collect();
    let mut builder = EnvelopeBuilder::new(row.name.as_str(), status, exit)
        .world(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: Some(store.identity().tenant().as_str().to_owned()),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(as_of),
            freshness: AnchorFreshness::Current,
        })
        .data_extension("lanes", JsonValue::Array(states))
        .seal(DeterminismClass::Exact);
    let action = |verb: &str, mut argv: Vec<String>, why: &str| {
        argv.extend(["--world".into(), parsed.world_id.clone(), "--json".into()]);
        NextAction {
            command: fdcare_cmd(verb, argv),
            why: why.into(),
            requires: "same world and provisioned tenant ledger".into(),
        }
    };
    if show {
        // A sequence cursor is stable when more entries append between page requests.
        records.sort_unstable_by_key(|r| r.seq);
        let mut captures = Vec::new();
        let mut size = 0;
        let mut last_sequence = after;
        let mut rights_entry = None;
        for record in records.iter().take(limit as usize) {
            let item = describe_capture(record);
            size += item.to_canonical_json().len() + 1;
            // Reserve room in FMT-ENV-1 for the largest seven lane summaries and envelope.
            if size > 20_000 && !captures.is_empty() {
                break;
            }
            captures.push(item);
            last_sequence = Some(record.seq);
            if documented.contains(record.entry.source.as_str()) {
                rights_entry.get_or_insert(record.entry_id);
            }
            text.push_str(&format!(
                "  {}  {}  {}  {}  captured_us={}  content={}\n",
                record.seq,
                record.entry.lane.as_str(),
                record.entry.vintage.as_str(),
                record.entry.snapshot.as_str(),
                record.entry.captured.as_micros(),
                record.entry.content_digest
            ));
        }
        let more = records.len() > captures.len();
        let next = last_sequence.filter(|_| more).map(|n| n.to_string());
        if let Some(cursor) = &next {
            let mut args = vec![
                "--cursor".into(),
                cursor.clone(),
                "--limit".into(),
                limit.to_string(),
            ];
            if let Some(source) = &parsed.source {
                args.extend(["--source".into(), source.clone()]);
            }
            let continuation = action(
                "tape show",
                args,
                "continue reading captures in ledger order",
            );
            text.push_str(&format!(
                "Continue with {}\n",
                continuation.command.render_display()
            ));
            if !documented.is_empty() {
                builder = builder.add_next_action(continuation);
            }
        }
        if let Some(id) = rights_entry {
            let rights = rights_action(id, &parsed.world_id);
            text.push_str(&format!(
                "Inspect rights with {}\n",
                rights.command.render_display()
            ));
            builder = builder.add_next_action(rights);
        }
        let page = ListPage::new(limit, parsed.cursor.clone(), next, more)
            .map_err(|e| ReadError(e.code(), e.to_string()))?;
        builder = builder
            .data_extension("captures", JsonValue::Array(captures))
            .list_page(page);
    } else {
        // At most one action per registered source, even when the selected
        // source spans multiple lanes.
        for source in documented {
            let history = action(
                "tape show",
                vec!["--source".into(), source.into()],
                "inspect retained captures for this source in ledger order",
            );
            let _ = writeln!(
                text,
                "Inspect history with {}",
                history.command.render_display()
            );
            builder = builder.add_next_action(history);
        }
    }
    let envelope = builder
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
