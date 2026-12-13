//! Exact mortality revisions from authenticated, retained operator aggregate captures.
//!
//! Every capture on the selected lane is reopened at one closed ledger anchor. Because
//! this aggregate profile has no overlap/margin model, any protected count in that
//! history withholds the entire numeric comparison, including otherwise observed rows.
//! A missing observation is never zero. No lag, age, source reliability rule, publisher
//! witness, or nowcast is inferred from the aggregate profile.

use std::fmt::Write as _;

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{
    EnvelopeClaim, EnvelopeClaimProvenance, ListPage, format_dc_instant_rfc3339,
};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_core::count::CountCell;
use fdcare_core::ids::WorldKind;
use fdcare_core::rights::vintage::source_policy;
use fdcare_core::time::{DcInstant, Duration};
use fdcare_ledger::ledger::{CellId, LedgerReader, VecTraceSink};
use fdcare_ledger::source_resolver::VerifiedSourceCapture;
use fdcare_ledger::tape::{LaneState, Section10Lane, StalenessMonitor, TapeEntryId, TapeRegistry};
use fdcare_world::demand::{
    DemandArchive, DemandCellKey, DemandCount, DemandSeries, DemandSnapshot, RevisionChange,
    RevisionStep,
};

use super::data_status::CaptureHistory;
use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, fdcare_cmd, format_trace,
};

pub(super) const MAX_HISTORY_CAPTURES: usize = 64;
const MAX_HISTORY_ROWS: usize = 250_000;
const PAGE_BYTES: usize = 16 * 1024;
const POLICY: &[u8] = b"fdcare:demand-revisions-release:v2\0deaths-only;complete-lane-history;source-wide-terms;whole-view-protection;no-point-imputation";

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

pub(super) fn handle(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str,
) -> CliResult {
    let mut sink = VecTraceSink::new();
    let mut result = match read(row, rest, parsed, regs, env, &mut sink) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("registered demand read refusal"),
                RaiseContext::new(detail, Locator::resource("demand", "revisions"),
                    RefusalBasis::EpistemicRule { rule: "ADR-DEMAND-04-05".into() }),
            ).expect("demand read refusal is active at M0");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id),
                as_of, &refusal, Some(if code == 346 {
                    fdcare_cmd("demand revisions", vec!["--help".into()])
                } else { fdcare_cmd("why", vec![code.to_string()]) }), parsed.json_mode, None)
        }
    };
    for event in &sink.events {
        result.trace_event.push('\n');
        result.trace_event.push_str(&event.to_jsonl());
    }
    result
}

fn entry_id(raw: &str) -> Result<TapeEntryId, ReadError> {
    let invalid = || ReadError::usage("--from and --to require exact tape:<digest> IDs from tape show");
    let hex = raw.strip_prefix("tape:").ok_or_else(invalid)?;
    let digest = Digest32::from_hex(hex).map_err(|_| invalid())?;
    if digest.to_hex() != hex || digest.as_bytes() == &[0; 32] { return Err(invalid()); }
    Ok(TapeEntryId::from_digest(digest))
}

struct Cursor { pin: Digest32, at: DcInstant, offset: usize }

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    let invalid = || ReadError::usage("invalid demand revision cursor; restart the comparison");
    if raw.len() > 128 { return Err(invalid()); }
    let fields: Vec<_> = raw.split(':').collect();
    let ["drev1", pin, seconds, offset] = fields.as_slice() else { return Err(invalid()); };
    let pin = Digest32::from_hex(pin).map_err(|_| invalid())?;
    let seconds = seconds.parse::<i64>().map_err(|_| invalid())?;
    let offset = offset.parse::<usize>().map_err(|_| invalid())?;
    if pin.to_hex() != fields[1] || seconds.to_string() != fields[2]
        || offset.to_string() != fields[3] { return Err(invalid()); }
    Ok(Cursor { pin, at: DcInstant::from_secs(seconds).map_err(|_| invalid())?, offset })
}

fn field(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}

#[allow(clippy::too_many_arguments)]
fn query_pin(
    anchor: Digest32, history: Digest32, world_data: Digest32, from: TapeEntryId, to: TapeEntryId,
    at: DcInstant, world: &str, tenant: &str,
) -> Digest32 {
    let mut bytes = b"fdcare:demand-revisions-query:v1\0".to_vec();
    for digest in [anchor, history, world_data, from.as_digest(), to.as_digest(), Digest32::blake3(POLICY)] {
        bytes.extend_from_slice(digest.as_bytes());
    }
    bytes.extend_from_slice(&at.as_micros().to_le_bytes());
    field(&mut bytes, world);
    field(&mut bytes, tenant);
    Digest32::blake3(&bytes)
}

fn selector_json(key: &DemandCellKey) -> JsonValue {
    let mut value = JsonObject::new();
    value.insert("question", string(&key.question));
    value.insert("slot", string(&key.slot));
    value.insert("measurand", string(&key.measurand));
    value.insert("region", string(&key.region));
    value.insert("horizon_days", string(key.horizon_days));
    JsonValue::Object(value)
}

fn state(value: Option<&DemandCount>) -> &'static str {
    match value {
        Some(DemandCount::Count(CountCell::Observed(_))) => "Observed",
        Some(DemandCount::Count(CountCell::Suppressed { .. })) => "Suppressed",
        Some(DemandCount::Count(CountCell::MissingShutdown)) => "MissingShutdown",
        Some(DemandCount::Withdrawn) => "Withdrawn",
        Some(DemandCount::SourceGone) => "SourceGone",
        None => "Missing",
    }
}

fn capture_json(capture: &VerifiedSourceCapture) -> JsonValue {
    let mut value = JsonObject::new();
    value.insert("entry_id", string(capture.entry.entry_id));
    value.insert("sequence", string(capture.entry.seq));
    value.insert("record_digest", string(capture.entry.record_digest));
    value.insert("manifest_digest", string(capture.entry.entry.manifest_digest));
    value.insert("content_digest", string(capture.manifest.content_digest));
    value.insert("terms_digest", string(capture.manifest.terms_digest));
    value.insert("vintage", string(&capture.manifest.data_vintage));
    value.insert("population_vintage", capture.manifest.pop_vintage.as_ref().map_or(JsonValue::Null, string));
    value.insert("edition", capture.manifest.edition.as_ref().map_or(JsonValue::Null, string));
    value.insert("captured_us", string(capture.manifest.fetched.as_micros()));
    value.insert("release_available_lo_us", string(capture.manifest.release_available_lo.as_micros()));
    JsonValue::Object(value)
}

#[allow(clippy::too_many_arguments)]
fn render(
    comparison: &RevisionStep, from: &VerifiedSourceCapture, to: &VerifiedSourceCapture,
    snapshots: (&DemandSnapshot, &DemandSnapshot), history: Digest32, pin: Digest32,
    protected: bool, synthetic: bool,
) -> Result<(JsonValue, Vec<EnvelopeClaim>, String), ReadError> {
    let selector = DemandSeries { source: snapshots.0.source(),
        population_vintage: from.manifest.pop_vintage.clone()
            .ok_or_else(|| ReadError(252, "mortality population vintage is missing".into()))?,
        key: comparison.cell.clone() }.digest();
    let before = snapshots.0.cells().get(&comparison.cell);
    let after = snapshots.1.cells().get(&comparison.cell);
    let mut value = JsonObject::new();
    value.insert("selector_id", string(selector));
    value.insert("selector", selector_json(&comparison.cell));
    value.insert("before_state", string(state(before)));
    value.insert("after_state", string(state(after)));
    let mut claims = Vec::new();
    let mut references = JsonObject::new();
    let change = if protected && matches!(comparison.change, RevisionChange::DerivedNet { .. }) {
        RevisionChange::Protected
    } else { comparison.change };
    let detail = match change {
        RevisionChange::DerivedNet { added, removed, .. } => {
            let (Some(DemandCount::Count(CountCell::Observed(before))),
                Some(DemandCount::Count(CountCell::Observed(after)))) = (before, after) else {
                return Err(ReadError(251, "numeric revisions require two authenticated observations".into()));
            };
            value.insert("change", string("DerivedNet"));
            value.insert("cause", string("Unattributed"));
            for (name, number, capture) in [
                ("before", *before, from), ("after", *after, to),
                ("added", added, to), ("removed", removed, to),
            ] {
                // Exact i64 microunits imply counts below 2^53; preserve this boundary explicitly.
                if number > (1_u64 << 53) {
                    return Err(ReadError(723, "revision count exceeds the exact envelope interval range".into()));
                }
                let id = format!("demand-{pin}-{selector}-{name}");
                let evidence = vec![from.entry.record_digest.to_hex(), to.entry.record_digest.to_hex(),
                    from.entry.entry.manifest_digest.to_hex(), to.entry.entry.manifest_digest.to_hex(),
                    from.manifest.content_digest.to_hex(), to.manifest.content_digest.to_hex(),
                    from.manifest.terms_digest.to_hex(), to.manifest.terms_digest.to_hex(), history.to_hex()];
                let edition = if matches!(name, "before" | "after") { capture.manifest.edition.clone() } else { None };
                let lanes = vec![capture.manifest.resolver_lane.clone(), capture.manifest.lane.as_str().to_owned()];
                let provenance = if synthetic {
                    EnvelopeClaimProvenance::synthetic(evidence, edition, lanes)
                } else { EnvelopeClaimProvenance::observed(evidence, edition, lanes) };
                let claim = EnvelopeClaim::new_interval(
                    &id, "count:deaths", format!("declared-source-selector:{selector}"),
                    format_dc_instant_rfc3339(capture.manifest.fetched),
                    EvidenceClass::Derived, Color::Amber, KnowledgeState::Known, FamilyKind::World,
                    CalibrationFlag::Uncalibrated, None, None, Some(number as f64), Some(number as f64),
                    "Enclosure", provenance,
                ).map_err(|e| ReadError(e.code(), "cannot represent a revision as a typed count claim".into()))?;
                references.insert(name, string(id));
                claims.push(claim);
            }
            format!("reported {before} -> {after}; net added={added}; net removed={removed}; cause=Unattributed")
        }
        RevisionChange::Protected => {
            value.insert("change", string("Protected"));
            value.insert("reason", string("numeric revisions withheld for the entire lane history because it contains protected counts"));
            "Protected; all numeric revisions withheld by complete-history policy".to_owned()
        }
        RevisionChange::Unavailable | RevisionChange::NewlyPublished | RevisionChange::NoLongerPublished => {
            let label = match change {
                RevisionChange::NewlyPublished => "NewlyPublished",
                RevisionChange::NoLongerPublished => "NoLongerPublished",
                _ => "Unavailable",
            };
            value.insert("change", string(label));
            value.insert("reason", string("both captures must contain an observed count for the same complete selector"));
            format!("{label}; missing or withdrawn observations are not zero")
        }
    };
    value.insert("claim_refs", JsonValue::Object(references));
    Ok((JsonValue::Object(value), claims, format!("{selector}  {detail}\n")))
}

fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, sink: &mut VecTraceSink,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() { return Err(ReadError::usage("demand revisions takes --from and --to tape IDs, without positional arguments")); }
    if parsed.forecast_arg("--lane").is_some() || ["--geo", "--since"].iter()
        .any(|flag| parsed.read_options.contains_key(*flag)) {
        return Err(ReadError::usage("tape capture comparisons cannot combine --from/--to with archive filters --lane/--geo/--since"));
    }
    let required = |flag| parsed.read_options.get(flag).map(String::as_str)
        .ok_or_else(|| ReadError::usage("demand revisions requires --from and --to tape IDs from tape show"));
    let from_id = entry_id(required("--from")?)?;
    let to_id = entry_id(required("--to")?)?;
    let limit = parsed.limit.as_deref().map(str::parse::<u32>).transpose()
        .map_err(|_| ReadError::usage("--limit must be an integer in 1..=1000"))?.unwrap_or(20);
    if !(1..=1000).contains(&limit) { return Err(ReadError::usage("--limit must be in 1..=1000")); }
    let continuation = parsed.cursor.as_deref().map(cursor).transpose()?;
    let bound = parsed.bound_world.as_ref().ok_or_else(|| ReadError(345, "demand revisions requires a bound world".into()))?;
    let (mut store, cells) = read_store(env, bound.world())?;
    if !cells.contains(&CellId::Tape) { return Err(ReadError(235, "CELL-TAPE is not provisioned".into())); }
    let (anchor, available_us) = LedgerReader::new(bound.world().kind())
        .snapshot_closed_anchor_with_availability(&mut store, &cells, sink)
        .map_err(|e| ReadError(e.code(), "cannot authenticate the complete demand read anchor".into()))?;
    let (now, _) = clock(env)?;
    let at = continuation.as_ref().map_or(now, |c| c.at);
    if at > now { return Err(ReadError::usage("the continuation cursor lies after the current read clock")); }
    if available_us.is_some_and(|upper| upper > i128::from(at.as_micros())) {
        return Err(ReadError(234, "committed evidence lies after the comparison clock".into()));
    }
    let tape = TapeRegistry::open_at_anchor(&mut store, bound.world().kind(), &anchor, sink)
        .map_err(|e| ReadError(e.code(), "cannot authenticate mortality capture history".into()))?;
    let left = tape.get_entry(from_id).ok_or_else(|| ReadError(250, "--from capture is absent from the authenticated tape".into()))?;
    let right = tape.get_entry(to_id).ok_or_else(|| ReadError(250, "--to capture is absent from the authenticated tape".into()))?;
    if left.entry.lane != right.entry.lane || left.entry.source != right.entry.source {
        return Err(ReadError(101, "revision captures must have the same source and residence/occurrence lane".into()));
    }
    if left.seq >= right.seq || left.entry.captured >= right.entry.captured {
        return Err(ReadError(234, "--from must precede --to in both authenticated sequence and capture time".into()));
    }
    let lane = Section10Lane::from_slug(left.entry.lane.as_str()).ok_or_else(|| ReadError(250, "unsupported mortality lane".into()))?;
    if !matches!(lane, Section10Lane::WonderProvisionalResidence | Section10Lane::WonderProvisionalOccurrence) {
        return Err(ReadError(250, "revision reads require provisional WONDER mortality aggregate captures".into()));
    }
    let ids: Vec<_> = tape.entries_after(&left.entry.lane, None)
        .take(MAX_HISTORY_CAPTURES + 1).map(|entry| entry.entry_id).collect();
    if ids.len() > MAX_HISTORY_CAPTURES {
        return Err(ReadError(235, "mortality history exceeds the bounded capture budget".into()));
    }
    let mut evidence = CaptureHistory::default();
    let mut row_count = 0usize;
    let mut protected = false;
    let mut history_bytes = b"fdcare:demand-authenticated-history:v1\0".to_vec();
    let mut from = None;
    let mut to = None;
    let mut archive = DemandArchive::new();
    for id in &ids {
        let capture = evidence.capture(&store, &tape, *id)?;
        row_count = row_count.checked_add(capture.observations.len())
            .filter(|n| *n <= MAX_HISTORY_ROWS)
            .ok_or_else(|| ReadError(235, "mortality history exceeds the bounded observation budget".into()))?;
        if capture.manifest.fetched > at || capture.manifest.release_available_lo > at {
            return Err(ReadError(234, "authenticated capture history lies after the comparison clock".into()));
        }
        let imported = archive.import_aggregate(capture.entry.entry.manifest_digest,
            &capture.manifest_bytes, &capture.content, &capture.terms)
            .map_err(|e| ReadError(e.code(), e.to_string()))?;
        let snapshot = archive.snapshot(imported)
            .ok_or_else(|| ReadError(251, "verified mortality snapshot is missing from the archive".into()))?;
        protected |= snapshot.cells().values().any(|count| matches!(count,
            DemandCount::Count(CountCell::Suppressed { .. })));
        history_bytes.extend_from_slice(id.as_digest().as_bytes());
        history_bytes.extend_from_slice(capture.entry.entry.manifest_digest.as_bytes());
        history_bytes.extend_from_slice(capture.manifest.content_digest.as_bytes());
        history_bytes.extend_from_slice(capture.manifest.terms_digest.as_bytes());
        if *id == from_id { from = Some(capture); }
        else if *id == to_id { to = Some(capture); }
    }
    let from = from.ok_or_else(|| ReadError(250, "the from capture is absent from the verified history".into()))?;
    let to = to.ok_or_else(|| ReadError(250, "the to capture is absent from the verified history".into()))?;
    let lane_bytes = evidence.verified_bytes();
    // Terms belong to source 1.02. Counts, suppression and adjacency belong
    // to one basis. Authenticate the other basis without importing its cells.
    for other in Section10Lane::ALL {
        if other == lane || other.source_slug() != lane.source_slug() { continue; }
        for record in tape.entries_after(&other.lane_id(), None) {
            let capture = evidence.capture(&store, &tape, record.entry_id)?;
            if capture.manifest.fetched > at || capture.manifest.release_available_lo > at {
                return Err(ReadError(234, "source terms evidence lies after the comparison clock".into()));
            }
        }
    }
    if evidence.terms_changed(&from.manifest.source_id) {
        return Err(ReadError(260, "changed source terms across retained WONDER captures require readmission".into()));
    }
    let comparisons = archive.revisions(from.entry.entry.manifest_digest, to.entry.entry.manifest_digest)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let from_snapshot = archive.snapshot(from.entry.entry.manifest_digest)
        .ok_or_else(|| ReadError(251, "from snapshot is absent from the verified archive".into()))?;
    let to_snapshot = archive.snapshot(to.entry.entry.manifest_digest)
        .ok_or_else(|| ReadError(251, "to snapshot is absent from the verified archive".into()))?;
    let history = Digest32::blake3(&history_bytes);
    let anchor_ref = anchor.to_anchor_ref().map_err(|e| ReadError(e.code(), "invalid closed demand anchor".into()))?;
    let world_data = *bound.descriptor().data_hash();
    let pin = query_pin(anchor_ref.as_digest(), history, world_data, from_id, to_id, at,
        &parsed.world_id, store.identity().tenant().as_str());
    let offset = continuation.as_ref().map_or(0, |c| c.offset);
    if continuation.as_ref().is_some_and(|c| c.pin != pin) || offset > comparisons.len() {
        return Err(ReadError::usage("demand revision cursor inputs changed; restart the comparison"));
    }
    let policy = source_policy(&to.manifest.source_id, &to.manifest.resolver_lane)
        .map_err(|e| ReadError(e.code(), e.to_string()))?;
    let monitor = StalenessMonitor::new(Duration::from_secs(
        to.manifest.max_age_seconds.min(policy.max_age_seconds) as i64)
        .map_err(|_| ReadError(248, "invalid mortality freshness bound".into()))?)
        .map_err(|e| ReadError(e.code(), "invalid mortality freshness monitor".into()))?;
    // Availability is a lower bound, not an invented exact publisher release date.
    // Recapturing an old release cannot refresh its conservative age in this read.
    let freshness = monitor.evaluate_for_lane(&to.entry.entry.lane,
        to.manifest.release_available_lo, &to.entry.entry.lane_state, at);
    let degraded = protected || freshness.is_stale()
        || comparisons.iter().any(|row| !matches!(row.change, RevisionChange::DerivedNet { .. }));
    let exit = if degraded { 4 } else { 0 };
    let mut rows = Vec::new();
    let mut claims = Vec::new();
    let mut page_bytes = 0usize;
    let mut text = format!("Mortality revisions: {from_id} -> {to_id}\nSource {} / {}; complete lane history: {} captures\n",
        from.manifest.source_id, from.manifest.resolver_lane, ids.len());
    if protected { text.push_str("All numeric revisions are withheld because this lane history contains protected counts.\n"); }
    if freshness.is_stale() { text.push_str("Stale: the selected release is not treated as current.\n"); }
    for comparison in comparisons.iter().skip(offset).take(limit as usize) {
        let (value, new_claims, line) = render(comparison, &from, &to,
            (from_snapshot, to_snapshot), history, pin, protected,
            bound.world().kind() == WorldKind::Sim)?;
        let size = value.to_canonical_json().len() + new_claims.iter()
            .map(|claim| claim.to_json_value().to_canonical_json().len() + 1).sum::<usize>() + 1;
        if page_bytes + size > PAGE_BYTES {
            if rows.is_empty() { return Err(ReadError(248, "one revision row exceeds the envelope page budget".into())); }
            break;
        }
        page_bytes += size;
        rows.push(value);
        claims.extend(new_claims);
        text.push_str(&line);
    }
    let next_offset = offset + rows.len();
    let more = next_offset < comparisons.len();
    let next = more.then(|| format!("drev1:{pin}:{}:{next_offset}", at.as_micros() / 1_000_000));
    let mut data = JsonObject::new();
    data.insert("source_mode", string("authenticated_tape"));
    data.insert("source", string(&from.manifest.source_id));
    data.insert("lane", string(&from.manifest.resolver_lane));
    data.insert("licence_lane", string(from.manifest.lane.as_str()));
    data.insert("capture_profile", string("OperatorProvidedAggregate"));
    data.insert("publisher_witness", string("NotAssessed"));
    data.insert("from", capture_json(&from));
    data.insert("to", capture_json(&to));
    data.insert("history_digest", string(history));
    data.insert("archive_digest", string(archive.replay_digest()));
    data.insert("world_data_digest", string(world_data));
    data.insert("anchor_ref", string(anchor_ref));
    data.insert("release_policy_digest", string(Digest32::blake3(POLICY)));
    data.insert("history_captures", string(ids.len()));
    data.insert("history_rows", string(row_count));
    data.insert("verified_bytes", string(lane_bytes));
    data.insert("terms_history_captures", string(evidence.count()));
    data.insert("source_verified_bytes", string(evidence.verified_bytes()));
    data.insert("numeric_revisions_withheld", JsonValue::Bool(protected));
    data.insert("source_reliability", string("UnavailableInAggregateProfile"));
    data.insert("reporting_lag", string("UnavailableInAggregateProfile"));
    data.insert("scope", string("Derived minimal nonnegative decomposition of net changes between adjacent archived releases; physical causes remain unattributed. Whole-history suppression withholds every numeric row because this profile has no overlap or margin model."));
    data.insert("freshness", string(if freshness.is_stale() { "Stale" } else { "WithinAvailabilityBound" }));
    if let LaneState::Stale { since } = freshness { data.insert("stale_since_us", string(since.as_micros())); }
    data.insert("total_rows", string(comparisons.len()));
    data.insert("returned_rows", string(rows.len()));
    data.insert("rows", JsonValue::Array(rows));
    let mut reliability = JsonObject::new();
    reliability.insert("state", string("Unavailable"));
    reliability.insert("source_rule", string("UnavailableInAggregateProfile"));
    reliability.insert("program_rule", string("NotAssessedWithoutSourceRateMetadata"));
    reliability.insert("reason", string("aggregate counts do not carry source rate, age, or reliability-rule metadata"));
    let mut world_support = JsonObject::new();
    world_support.insert("state", string("Unavailable"));
    world_support.insert("world", string(&parsed.world_id));
    world_support.insert("world_data_digest", string(world_data));
    world_support.insert("reason", string("the bound world catalog does not attest ordinary or stressed support"));
    let mut builder = EnvelopeBuilder::new(&row.name,
        if degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok }, exit)
        .world(EnvelopeWorld { kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(), tenant: Some(store.identity().tenant().as_str().to_owned()) })
        .anchor(EnvelopeAnchor { heads: anchor.0.iter().map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(), seq: *seq, digest: digest.to_hex(),
        }).collect(), as_of: Some(format_dc_instant_rfc3339(at)), freshness: AnchorFreshness::Current })
        .data_extension("demand", JsonValue::Object(data))
        .data_extension("reliability", JsonValue::Object(reliability))
        .data_extension("world_support", JsonValue::Object(world_support))
        .list_page(ListPage::new(limit, parsed.cursor.clone(), next.clone(), more)
            .map_err(|e| ReadError(e.code(), "invalid demand revision page".into()))?)
        .seal(DeterminismClass::Exact);
    for claim in claims { builder = builder.add_claim(claim); }
    if let Some(next) = next {
        let argv = vec!["--world".into(), parsed.world_id.clone(), "--from".into(), from_id.to_string(),
            "--to".into(), to_id.to_string(), "--limit".into(), limit.to_string(), "--cursor".into(), next, "--json".into()];
        let command = fdcare_cmd("demand revisions", argv);
        let _ = writeln!(text, "Continue with {}", command.render_display());
        builder = builder.add_next_action(NextAction { command, why: "read the remaining complete revision rows".into(),
            requires: "same world, tenant, capture pair and authenticated ledger snapshot".into() });
    }
    let envelope = builder.build().map_err(|e| ReadError(e.code(), "cannot encode the bounded demand revision result".into()))?;
    Ok(CliResult { exit_code: exit,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(), trace_event: format!("{}\n{{\"event\":\"demand_revisions_read\",\"history\":\"{history}\",\"from\":\"{from_id}\",\"to\":\"{to_id}\",\"numeric_withheld\":{protected}}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest())) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_capture_and_cursor_tokens_reject_ambiguity() {
        let digest = Digest32::blake3(b"demand-cursor");
        assert!(entry_id(&format!("tape:{digest}")).is_ok());
        assert!(entry_id(&digest.to_hex()).is_err());
        assert!(entry_id(&format!("tape:{}", digest.to_hex().to_uppercase())).is_err());
        assert!(cursor(&format!("drev1:{digest}:1700000000:0")).is_ok());
        for suffix in ["1700000000:00", "+1700000000:0", "1700000000:-1", "1700000000:0:extra"] {
            assert!(cursor(&format!("drev1:{digest}:{suffix}")).is_err());
        }
    }

    #[test]
    fn continuation_identity_binds_anchor_pair_history_time_and_partition() {
        let a = Digest32::blake3(b"a");
        let b = Digest32::blake3(b"b");
        let from = TapeEntryId::from_digest(a);
        let to = TapeEntryId::from_digest(b);
        let at = DcInstant::from_secs(1_700_000_000).unwrap();
        let pin = query_pin(a, b, a, from, to, at, "sim:W-demand", "T-demand");
        assert_ne!(pin, query_pin(b, b, a, from, to, at, "sim:W-demand", "T-demand"));
        assert_ne!(pin, query_pin(a, a, a, from, to, at, "sim:W-demand", "T-demand"));
        assert_ne!(pin, query_pin(a, b, b, from, to, at, "sim:W-demand", "T-demand"));
        assert_ne!(pin, query_pin(a, b, a, to, from, at, "sim:W-demand", "T-demand"));
        assert_ne!(pin, query_pin(a, b, a, from, to, at, "sim:W-other", "T-demand"));
        assert_ne!(pin, query_pin(a, b, a, from, to, at, "sim:W-demand", "T-other"));
        assert_ne!(pin, query_pin(a, b, a, from, to, DcInstant::from_secs(1_700_000_001).unwrap(), "sim:W-demand", "T-demand"));
    }
}
