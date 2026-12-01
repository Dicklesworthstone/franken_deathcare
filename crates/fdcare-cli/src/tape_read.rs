//! Operator reads of the seven §10.4 vintage lanes. The store is opened read-only and
//! authenticates the full configured world/tenant partition before exposing a capture.

use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_claim::envelope::{DEFAULT_PAGE_LIMIT, ListPage, MAX_PAGE_LIMIT};
use fdcare_core::ids::{TenantId, WorldRef};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, CellMacKey, NoopTraceSink};
use fdcare_ledger::tape::{
    CommittedTapeEntry, LaneState, Section10Lane, StalenessMonitor, TapeRegistry,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};

use super::{
    AnchorFreshness, AnchorHead, BTreeMap, CliEnv, CliRegistries, CliResult, DeterminismClass,
    Digest32, EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject,
    JsonValue, Locator, ParsedArgs, Path, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, format_trace, format_unix_utc, fs, parse_toml,
};

struct ReadError(u16, String);

impl ReadError {
    fn usage(message: &str) -> Self {
        Self(346, message.to_string())
    }
}

fn read_store(env: &CliEnv, world: &WorldRef) -> Result<FilesystemStore, ReadError> {
    let required = |name| {
        env.get(name)
            .ok_or_else(|| ReadError(346, format!("set {name} to read a provisioned tape")))
    };
    let tenant = TenantId::mint(required("FDCARE_TENANT")?)
        .map_err(|_| ReadError::usage("invalid FDCARE_TENANT identifier"))?;
    let root = Path::new(required("FDCARE_STORE_ROOT")?);
    let key_file = Path::new(required("FDCARE_STORE_KEYS")?);
    if !key_file.is_absolute() || !root.is_absolute() {
        return Err(ReadError::usage(
            "FDCARE_STORE_ROOT and FDCARE_STORE_KEYS must be absolute paths",
        ));
    }

    // The manifest authenticates the exact set of provisioned cells. Keep raw key
    // bytes and parser diagnostics out of CLI output, including usage refusals.
    let mut config = String::new();
    let unavailable = || ReadError(235, "cannot read the operator cell-key file".to_owned());
    let meta = fs::metadata(key_file).map_err(|_| unavailable())?;
    if !meta.is_file() || meta.len() > 4096 {
        return Err(ReadError::usage(
            "FDCARE_STORE_KEYS must be a regular cell-key file of at most 4096 bytes",
        ));
    }
    fs::File::open(key_file)
        .map_err(|_| unavailable())?
        .take(4097)
        .read_to_string(&mut config)
        .map_err(|_| unavailable())?;
    if config.len() > 4096 {
        return Err(ReadError::usage("cell-key file exceeds 4096 bytes"));
    }
    let invalid = || {
        ReadError::usage(
            "cell-key file requires one unique cell = \"64 hex digits\" entry per provisioned cell, including tape",
        )
    };
    let doc = parse_toml(&config).map_err(|_| invalid())?;
    let mut keys = BTreeMap::new();
    for (name, value) in doc.root {
        let cell = CellId::parse(&name).map_err(|_| invalid())?;
        let key = Digest32::from_hex(value.as_str().ok_or_else(invalid)?).map_err(|_| invalid())?;
        if key.as_bytes() == &[0; 32]
            || keys
                .insert(cell, CellMacKey::from_bytes(key.into_bytes()))
                .is_some()
        {
            return Err(invalid());
        }
    }
    if !keys.contains_key(&CellId::Tape) {
        return Err(invalid());
    }
    FilesystemStore::open_read_only(root, StoreIdentity::new(world.clone(), tenant), keys)
        .map_err(|e| ReadError(e.code(), e.to_string()))
}

fn clock(env: &CliEnv) -> Result<(DcInstant, String), ReadError> {
    let seconds = if let Some(epoch) = env.get("SOURCE_DATE_EPOCH") {
        epoch
            .parse()
            .map_err(|_| ReadError::usage("invalid SOURCE_DATE_EPOCH"))?
    } else {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|t| i64::try_from(t.as_secs()).ok())
            .ok_or_else(|| ReadError(248, "system UTC clock unavailable".to_owned()))?
    };
    let now = DcInstant::from_secs(seconds)
        .map_err(|_| ReadError::usage("clock is outside supported range"))?;
    Ok((now, format_unix_utc(seconds)))
}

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

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    match read(row, rest, parsed, regs, env) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs
                .catalog
                .raise(
                    RefusalCode::new(code).expect("valid tape read refusal"),
                    RaiseContext::new(
                        detail,
                        Locator::resource("cell", "CELL-TAPE"),
                        RefusalBasis::EpistemicRule {
                            rule: "INV-TAPE-1".into(),
                        },
                    ),
                )
                .expect("registered tape read refusal");
            build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                None,
                parsed.json_mode,
                None,
            )
        }
    }
}

fn read(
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
    let (now, as_of) = clock(env)?;
    let mut store = read_store(env, bound.world())?;
    let tape = TapeRegistry::open(&mut store, bound.world().kind(), &mut NoopTraceSink)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let head = tape.head();
    if after.is_some_and(|n| head.is_none_or(|h| n > h.0)) {
        return Err(ReadError::usage(
            "--cursor exceeds the authenticated tape head",
        ));
    }
    let mut text = String::new();
    let mut states = Vec::with_capacity(selected.len());
    let mut records = Vec::new();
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
            for record in tape.entries_after(&id, after).take(limit as usize + 1) {
                if record.entry.source.as_str() != lane.source_slug() {
                    return Err(ReadError(
                        248,
                        format!(
                            "tape capture {} disagrees with the registered source of {}",
                            record.seq,
                            lane.slug()
                        ),
                    ));
                }
                records.push(record);
            }
        }
    }
    let status = if stale {
        EnvelopeStatus::Degraded
    } else {
        EnvelopeStatus::Ok
    };
    let exit = if stale { 4 } else { 0 };
    let heads = head
        .into_iter()
        .map(|(seq, digest)| AnchorHead {
            cell: "CELL-TAPE".into(),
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
    if show {
        // A sequence cursor is stable when more entries append between page requests.
        records.sort_unstable_by_key(|r| r.seq);
        let mut captures = Vec::new();
        let mut size = 0;
        let mut last_sequence = after;
        for record in records.iter().take(limit as usize) {
            let item = describe_capture(record);
            size += item.to_canonical_json().len() + 1;
            // Reserve room in FMT-ENV-1 for the largest seven lane summaries and envelope.
            if size > 20_000 && !captures.is_empty() {
                break;
            }
            captures.push(item);
            last_sequence = Some(record.seq);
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
            text.push_str(&format!("Continue with --cursor {cursor}\n"));
        }
        let page = ListPage::new(limit, parsed.cursor.clone(), next, more)
            .map_err(|e| ReadError(e.code(), e.to_string()))?;
        builder = builder
            .data_extension("captures", JsonValue::Array(captures))
            .list_page(page);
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
