//! Immutable registrations and recorded resolutions in one authenticated forecast snapshot.
use super::store_read::{ReadError, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, fdcare_cmd, format_trace,
};
use fdcare_claim::envelope::{
    DEFAULT_PAGE_LIMIT, ListPage, MAX_PAGE_LIMIT, format_dc_instant_rfc3339,
};
use fdcare_core::time::DcInstant;
use fdcare_ledger::forecast::{
    CommittedForecast, ForecastOutcomeRecord, ForecastPurpose, ForecastRegistry, Principal,
    PrincipalKind,
};
use fdcare_ledger::ledger::{Anchor, CellId, LedgerReader, NoopTraceSink};
use fdcare_ledger::tape::{LaneId, ResolutionKind, Section10Lane};
use fdcare_runtime::filesystem::FilesystemStore;
use std::fmt::Write as _;

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

pub(super) fn filter_scope(world_id: &str, tenant: &str) -> String {
    format!("{world_id}\0{tenant}")
}

#[derive(Clone, Copy)]
pub(super) struct Query<'a> {
    pub(super) verb: &'a str,
    // Only canonical handles, never operator input.
    pub(super) author: Option<&'a str>,
    pub(super) lane: Option<&'a str>,
}

/// Position zero opens a lane drill-down at the summary's cut. Otherwise the
/// position is the last registration sequence or the number of sorted lanes read.
pub(super) struct ForecastPage {
    pub(super) at: DcInstant,
    pub(super) position: u64,
    basis: Digest32,
}

impl ForecastPage {
    pub(super) fn open(
        parsed: &ParsedArgs,
        env: &CliEnv,
        anchor: &Anchor,
        available_us: Option<i128>,
        scope: &str,
        has_tape: bool,
        query: Query<'_>,
    ) -> Result<Self, ReadError> {
        let bound = parsed
            .bound_world
            .as_ref()
            .ok_or_else(|| ReadError(345, "forecast reads require a bound world".into()))?;
        let reference = anchor
            .to_anchor_ref()
            .map_err(|e| ReadError(e.code(), "cannot bind the forecast anchor".into()))?;
        // An empty provisioned Tape and an absent Tape have the same HWM but
        // different coverage states. Include provisioning in the read identity.
        let identity = format!(
            "fdcare.forecast.page/1\0{scope}\0{}\0{}\0{has_tape}",
            bound.descriptor().data_hash(),
            reference.as_digest(),
        );
        let (now, _) = precise_clock(env)?;
        let mut page = Self {
            at: now,
            position: 0,
            basis: Digest32::blake3(identity.as_bytes()),
        };
        if let Some(raw) = parsed.cursor.as_deref() {
            let invalid = || {
                ReadError::usage(
                    "invalid or stale forecast cursor, restart the original read without --cursor",
                )
            };
            if raw.len() > 128 {
                return Err(invalid());
            }
            let fields: Vec<_> = raw.split(':').collect();
            let ["fc1", micros, position, _] = fields.as_slice() else {
                return Err(invalid());
            };
            page.at = DcInstant::from_micros(micros.parse().map_err(|_| invalid())?);
            page.position = position.parse().map_err(|_| invalid())?;
            if page.at > now || raw != page.cursor(query, page.position) {
                return Err(invalid());
            }
        }
        if available_us.is_some_and(|upper| upper > i128::from(page.at.as_micros())) {
            return Err(ReadError(
                248,
                "observation time precedes committed forecast snapshot evidence".into(),
            ));
        }
        Ok(page)
    }

    pub(super) fn as_of(&self) -> String {
        format_dc_instant_rfc3339(self.at)
    }

    pub(super) fn cursor(&self, query: Query<'_>, position: u64) -> String {
        // A consistency check only. Every read still authenticates its store.
        let prefix = format!("fc1:{}:{position}", self.at.as_micros());
        let material = format!(
            "{}\0{prefix}\0{}\0{}\0{}",
            self.basis,
            query.verb,
            query.author.unwrap_or_default(),
            query.lane.unwrap_or_default(),
        );
        format!("{prefix}:{}", Digest32::blake3(material.as_bytes()))
    }
}

impl Query<'_> {
    pub(super) fn action(self, world: &str, cursor: String, limit: u32, why: &str) -> NextAction {
        let mut argv = vec![
            "--world".into(),
            world.to_owned(),
            "--cursor".into(),
            cursor,
            "--limit".into(),
            limit.to_string(),
            "--json".into(),
        ];
        for (flag, value) in [("--author", self.author), ("--lane", self.lane)] {
            if let Some(key) = value {
                argv.extend([flag.to_owned(), key.to_owned()]);
            }
        }
        NextAction {
            command: fdcare_cmd(self.verb, argv),
            why: why.into(),
            requires: "same world data, tenant and ledger snapshot".into(),
        }
    }
}

pub(super) fn page_limit(parsed: &ParsedArgs) -> Result<u32, ReadError> {
    for flag in ["--limit", "--cursor"] {
        if parsed
            .passed_flags
            .iter()
            .filter(|s| s.as_str() == flag)
            .count()
            > 1
        {
            return Err(ReadError::usage("supply each forecast page flag only once"));
        }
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
    Ok(limit)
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

/// Both the orientation queue and the paged reader must see the same
/// authenticated dependency closure before exposing even a count or an ID.
fn authenticated_page(
    parsed: &ParsedArgs,
    env: &CliEnv,
    store: &mut FilesystemStore,
    cells: &[CellId],
    scope: &str,
    query: Query<'_>,
) -> Result<(ForecastRegistry, Anchor, ForecastPage), ReadError> {
    let world = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast reads require a bound world".into()))?
        .world();
    let registry =
        ForecastRegistry::open(store, world.kind(), &mut NoopTraceSink).map_err(|e| {
            ReadError(
                e.code(),
                "cannot reconstruct authenticated forecast registrations".into(),
            )
        })?;
    let (anchor, available_us) = LedgerReader::new(world.kind())
        .snapshot_closed_anchor_with_availability(store, cells, &mut NoopTraceSink)
        .map_err(|e| {
            ReadError(
                e.code(),
                "could not authenticate the forecast dependency closure".into(),
            )
        })?;
    if anchor.hwm(CellId::Forecast) != registry.head() {
        return Err(ReadError(
            235,
            "forecast projection differs from the verified anchor".into(),
        ));
    }
    let page = ForecastPage::open(
        parsed,
        env,
        &anchor,
        available_us,
        scope,
        cells.contains(&CellId::Tape),
        query,
    )?;
    Ok((registry, anchor, page))
}

/// Open the complete, unfiltered queue. A position-zero link reproduces the
/// selection even if another cutoff passes before the user follows it.
pub(super) fn orientation_queue(
    parsed: &ParsedArgs,
    env: &CliEnv,
) -> Result<(ForecastRegistry, ForecastPage, NextAction), ReadError> {
    let world = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast reads require a bound world".into()))?
        .world();
    let (mut store, cells) = read_store(env, world)?;
    if !cells.contains(&CellId::Forecast) {
        return Err(ReadError::usage(
            "CELL-FCST is not provisioned in this partition",
        ));
    }
    let scope = filter_scope(&parsed.world_id, store.identity().tenant().as_str());
    let query = Query {
        verb: "forecast due",
        author: None,
        lane: None,
    };
    let (registry, _, page) = authenticated_page(parsed, env, &mut store, &cells, &scope, query)?;
    let action = query.action(
        &parsed.world_id,
        page.cursor(query, 0),
        DEFAULT_PAGE_LIMIT,
        "read the complete due queue at the triage observation time",
    );
    Ok((registry, page, action))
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
    let limit = page_limit(parsed)?;
    let bound = parsed
        .bound_world
        .as_ref()
        .ok_or_else(|| ReadError(345, "forecast ledger requires a bound world".into()))?;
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
    let query = Query {
        verb: &row.name,
        author: author.as_deref(),
        lane: lane.as_deref(),
    };
    let (registry, snapshot, page) =
        authenticated_page(parsed, env, &mut store, &cells, &scope, query)?;
    let head = snapshot.hwm(CellId::Forecast);
    if page.position > head.map_or(0, |h| h.0) {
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
    let after = (page.position != 0).then_some(page.position);
    for committed in registry.registrations_after(after) {
        let rec = &committed.record;
        if only_due
            && (rec.purpose == ForecastPurpose::ProspectiveSecondaryView
                || rec.cutoff_rule.lower_bound() > page.at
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
    let next = last.filter(|_| more).map(|n| page.cursor(query, n));
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: Some(tenant),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(page.as_of()),
            freshness: AnchorFreshness::Current,
        })
        .seal(DeterminismClass::Exact);
    if let Some(cursor) = &next {
        let action = query.action(
            &parsed.world_id,
            cursor.clone(),
            limit,
            "continue matching registrations",
        );
        let _ = writeln!(text, "Continue with {}", action.command.render_display());
        builder = builder.add_next_action(action);
    }
    if records.is_empty() {
        text.push_str("No matching registrations.\n");
    }
    let page = ListPage::new(limit, parsed.cursor.clone(), next, more)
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
