//! Immutable registrations and recorded resolutions in one authenticated forecast snapshot.
use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, fdcare_cmd, format_trace,
};
use fdcare_claim::envelope::{DEFAULT_PAGE_LIMIT, ListPage, MAX_PAGE_LIMIT};
use fdcare_ledger::forecast::{
    CommittedForecast, ForecastOutcomeRecord, ForecastPurpose, ForecastRegistry, Principal,
    PrincipalKind,
};
use fdcare_ledger::ledger::{CellId, LedgerReader, NoopTraceSink};
use fdcare_ledger::tape::{LaneId, ResolutionKind, Section10Lane};
use std::fmt::Write as _;

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

pub(super) fn filter_scope(world_id: &str, tenant: &str) -> String {
    format!("{world_id}\0{tenant}")
}

/// Opaque partition-scoped filter values for operator-supplied author IDs and custom lane IDs.
pub(super) fn handle(scope: &str, field: &str, value: &str) -> String {
    let bytes = format!("fdcare.forecast.filter/1\0{scope}\0{field}\0{value}");
    format!("digest:{}", Digest32::blake3(bytes.as_bytes()))
}

pub(super) fn filter(
    raw: Option<&str>,
    field: &str,
    scope: &str,
) -> Result<Option<String>, ReadError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    if let Some(digest) = raw.strip_prefix("digest:") {
        let digest = Digest32::from_hex(digest)
            .map_err(|_| ReadError::usage("expected digest: followed by 64 hexadecimal digits"))?;
        return Ok(Some(format!("digest:{digest}")));
    }
    if field == "author" {
        let (prefix, id) = raw.split_once(':').ok_or_else(|| ReadError::usage(
            "--author requires model:id, agent:id, human:id, baseline:id or the displayed digest handle"
        ))?;
        let kind = match prefix {
            "model" => PrincipalKind::Model,
            "agent" => PrincipalKind::Agent,
            "human" => PrincipalKind::Human,
            "baseline" => PrincipalKind::Baseline,
            _ => return Err(ReadError::usage("unknown --author principal kind")),
        };
        Principal::new(kind, id).map_err(|_| ReadError::usage("invalid --author principal ID"))?;
    } else {
        LaneId::parse(raw).map_err(|_| ReadError::usage("invalid --lane ID"))?;
    }
    Ok(Some(handle(scope, field, raw)))
}

fn describe(
    committed: &CommittedForecast,
    outcome: Option<&ForecastOutcomeRecord>,
    author: &str,
    lane: &str,
    scope: &str,
) -> JsonObject {
    let rec = &committed.record;
    let mut item = JsonObject::new();
    item.insert("forecast_id", string(committed.forecast_id.as_str()));
    item.insert("registration_seq", string(committed.reg_seq));
    item.insert("registration_digest", string(committed.reg_record_digest));
    item.insert("registered_us", string(rec.registered_at.as_micros()));
    item.insert(
        "question",
        string(handle(scope, "question", rec.question.as_str())),
    );
    item.insert("slot", string(handle(scope, "slot", rec.slot.as_str())));
    item.insert("author", string(author));
    item.insert(
        "author_kind",
        string(match rec.author.kind {
            PrincipalKind::Agent => "agent",
            PrincipalKind::Human => "human",
            PrincipalKind::Baseline => "baseline",
            PrincipalKind::Model => "model",
        }),
    );
    item.insert("lane", string(lane));
    item.insert(
        "purpose",
        string(match &rec.purpose {
            ForecastPurpose::Baseline { .. } => "baseline",
            ForecastPurpose::Hindcast { .. } => "hindcast",
            ForecastPurpose::ProspectivePrimary => "prospective_primary",
            ForecastPurpose::ProspectiveSecondaryView => "prospective_secondary_view",
        }),
    );
    item.insert(
        "witness_seq",
        committed.witness_seq.map_or(JsonValue::Null, string),
    );
    item.insert(
        "resolution",
        string(match outcome.map(|out| out.kind) {
            None => "unresolved",
            Some(ResolutionKind::First) => "first",
            Some(ResolutionKind::Restated(_)) => "restated",
            Some(ResolutionKind::Void(_)) => "void",
        }),
    );
    item.insert(
        "resolution_seq",
        outcome.map_or(JsonValue::Null, |out| string(out.fcst_resolution_seq)),
    );
    // Older persisted resolutions can lack the observed category needed to recompute loss.
    item.insert(
        "score_status",
        string(match outcome {
            None => "pending",
            Some(out) if matches!(out.kind, ResolutionKind::Void(_)) => "void",
            Some(out) if matches!(out.kind, ResolutionKind::Restated(_)) => "restated",
            Some(out) if out.proper_loss_ppm.is_some() => "scored",
            Some(_) => "unavailable",
        }),
    );
    item
}

pub(super) fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    read_filtered(row, rest, parsed, regs, env, false)
}

pub(super) fn due(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    read_filtered(row, rest, parsed, regs, env, true)
}

fn read_filtered(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    only_due: bool,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage(
            "forecast ledger and forecast due take no positional arguments",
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
        .map_err(|_| ReadError::usage("--cursor must be a registration sequence"))?;
    let bound = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast ledger requires a bound world".into()))?;
    let (now, as_of) = clock(env)?;
    let (mut store, cells) = read_store(env, bound.world())?;
    if !cells.contains(&CellId::Forecast) {
        return Err(ReadError::usage(
            "CELL-FCST is not provisioned in this partition",
        ));
    }
    let tenant = store.identity().tenant().as_str().to_owned();
    let scope = filter_scope(&parsed.world_id, &tenant);
    let author = filter(parsed.forecast_arg("--author"), "author", &scope)?;
    let lane = filter(parsed.forecast_arg("--lane"), "lane", &scope)?;
    let registry = ForecastRegistry::open(&mut store, bound.world().kind(), &mut NoopTraceSink)
        .map_err(|e| {
            ReadError(
                e.code(),
                "cannot reconstruct authenticated forecast registrations".into(),
            )
        })?;
    // The read-only store holds shared leases on the provisioned cells. A resolution
    // depends on a tape entry, so its response must carry the matching tape head too.
    let snapshot = LedgerReader::new(bound.world().kind())
        .snapshot_closed_anchor(&mut store, &cells, &mut NoopTraceSink)
        .map_err(|e| {
            ReadError(
                e.code(),
                "could not authenticate the forecast dependency closure".into(),
            )
        })?;
    let head = snapshot.hwm(CellId::Forecast);
    if head != registry.head() {
        return Err(ReadError(
            235,
            "forecast projection differs from the verified anchor".into(),
        ));
    }
    if after.is_some_and(|n| n > head.map_or(0, |h| h.0)) {
        return Err(ReadError::usage(
            "--cursor exceeds the authenticated forecast head",
        ));
    }
    let heads = snapshot
        .0
        .into_iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().into(),
            seq,
            digest: digest.to_hex(),
        })
        .collect();
    let mut records = Vec::new();
    let mut text = String::new();
    let mut bytes = 0;
    let mut last = None;
    let mut more = false;
    for committed in registry.registrations_after(after) {
        let rec = &committed.record;
        if only_due
            && (rec.purpose == ForecastPurpose::ProspectiveSecondaryView
                || rec.cutoff_rule.lower_bound() > now
                || registry.outcome(&committed.forecast_id).is_some())
        {
            continue;
        }
        let author_key = handle(&scope, "author", &rec.author.canonical_label());
        if author.as_ref().is_some_and(|filter| filter != &author_key) {
            continue;
        }
        let lane_key = handle(&scope, "lane", rec.lane.as_str());
        if lane.as_ref().is_some_and(|filter| filter != &lane_key) {
            continue;
        }
        if records.len() == limit as usize {
            more = true;
            break;
        }
        let label = Section10Lane::ALL
            .iter()
            .find(|spec| spec.slug() == rec.lane.as_str())
            .map_or(lane_key.as_str(), |spec| spec.slug());
        let mut item = describe(
            committed,
            registry.outcome(&committed.forecast_id),
            &author_key,
            label,
            &scope,
        );
        if only_due {
            item.insert(
                "cutoff_us",
                string(rec.cutoff_rule.lower_bound().as_micros()),
            );
            item.insert(
                "eligible",
                JsonValue::Bool(
                    fdcare_ledger::forecast::evaluate_eligibility(
                        rec.world,
                        &rec.purpose,
                        rec.cutoff_rule,
                        rec.registered_at,
                        committed.recorded_upper,
                        committed.witness.as_ref(),
                    )
                    .is_eligible(),
                ),
            );
        }
        let encoded = JsonValue::Object(item);
        let item_bytes = encoded.to_canonical_json().len() + 1;
        if bytes + item_bytes > 24 * 1024 {
            more = true;
            break;
        }
        bytes += item_bytes;
        if !parsed.json_mode {
            let state = encoded
                .as_object()
                .and_then(|obj| obj.get("resolution"))
                .and_then(JsonValue::as_str)
                .expect("described a registration resolution state");
            let _ = writeln!(
                text,
                "{}  {}  {}  {}  {}",
                committed.reg_seq, committed.forecast_id, label, author_key, state
            );
        }
        records.push(encoded);
        last = Some(committed.reg_seq);
    }
    let next = last.filter(|_| more).map(|n| n.to_string());
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: Some(tenant),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(as_of),
            freshness: AnchorFreshness::Current,
        })
        .seal(DeterminismClass::Exact);
    if let Some(cursor) = &next {
        let mut argv = vec![
            "--world".into(),
            parsed.world_id.clone(),
            "--cursor".into(),
            cursor.clone(),
            "--limit".into(),
            limit.to_string(),
        ];
        for (flag, value) in [("--author", &author), ("--lane", &lane)] {
            if let Some(key) = value {
                argv.extend([flag.to_owned(), key.clone()]);
            }
        }
        let command = fdcare_cmd(&row.name, argv);
        let _ = writeln!(text, "Continue with {}", command.render_display());
        builder = builder.add_next_action(NextAction {
            command,
            why: "continue matching registrations".into(),
            requires: "same ledger partition".into(),
        });
    }
    if records.is_empty() {
        text.push_str("No matching registrations.\n");
    }
    let page = ListPage::new(limit, after.map(|n| n.to_string()), next, more)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let envelope = builder
        .data_extension("registrations", JsonValue::Array(records))
        .list_page(page)
        .build()
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode {
            format!("{}\n", envelope.to_canonical_json())
        } else {
            text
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
