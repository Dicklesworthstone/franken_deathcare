//! Discovery and recorded mortality counts from committed aggregate Tape captures.
//!
//! The full retained Tape is authenticated before display filters or historical
//! cuts. Source releases, capture clocks and committed-evidence availability stay
//! distinct. Whole-lane suppression survives history, geography and page filters.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{Envelope, EnvelopeClaim, EnvelopeClaimProvenance, ListPage, format_dc_instant_rfc3339};
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_core::count::CountCell;
use fdcare_core::ids::WorldKind;
use fdcare_core::rights::FreshnessState;
use fdcare_core::rights::vintage::{source_policy, valid_identifier};
use fdcare_core::time::{DcInstant, Duration};
use fdcare_ledger::ledger::{CellId, LedgerReader, VecTraceSink};
use fdcare_ledger::tape::{CommittedTapeEntry, LaneState, Section10Lane, StalenessMonitor, TapeEntryId, TapeRegistry};
use fdcare_runtime::filesystem::FilesystemStore;
use fdcare_world::demand::{DemandArchive, DemandCellKey, DemandCount, DemandSeries, DemandSnapshot, DemandSource};

use super::data_status::CaptureHistory;
use super::demand_tape_read::MAX_HISTORY_CAPTURES as MAX_REVISION_CAPTURES;
use super::store_read::{ReadError, RetainedCursor as Cursor, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, escape_json, fdcare_cmd, format_trace,
};

const MAX_HISTORY_ROWS: usize = 250_000;
const POLICY: &[u8] = b"fdcare:demand-tape-inspect:v1\0complete-tape;whole-lane-protection;dependency-closed-committed-availability-cut;original-release-age\0";
const SOURCES: [DemandSource; 2] = [DemandSource::WonderProvisionalResidence, DemandSource::WonderProvisionalOccurrence];

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (key, field) in fields { value.insert(key, field); }
    JsonValue::Object(value)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View { Lanes, Vintages, Counts }

fn basis(source: DemandSource) -> &'static str {
    match source { DemandSource::WonderProvisionalResidence => "Residence", DemandSource::WonderProvisionalOccurrence => "Occurrence" }
}

struct Query<'a> { view: View, source: Option<DemandSource>, geo: Option<&'a str>, cut: Option<DcInstant>, limit: u32 }

fn query<'a>(row: &VerbRow, rest: &[String], parsed: &'a ParsedArgs) -> Result<Query<'a>, ReadError> {
    if !rest.is_empty() { return Err(ReadError::usage("demand inspection takes no positional arguments")); }
    for flag in ["--source", "--geo", "--basis", "--as-of", "--limit", "--cursor"] {
        if parsed.passed_flags.iter().filter(|value| value.as_str() == flag).count() > 1 {
            return Err(ReadError::usage("demand inspection value flags may only be supplied once"));
        }
    }
    let view = match row.id.as_str() {
        "verb-demand-lanes" => View::Lanes,
        "verb-demand-vintage-list" => View::Vintages,
        "verb-demand-show" => View::Counts,
        _ => return Err(ReadError::usage("unknown demand inspection verb")),
    };
    let mut source = match parsed.source.as_deref() {
        None | Some("1.02") => None,
        Some("wonder-provisional-residence") => Some(SOURCES[0]),
        Some("wonder-provisional-occurrence") => Some(SOURCES[1]),
        _ => return Err(ReadError::usage("Tape demand --source requires 1.02 or an exact provisional WONDER lane")),
    };
    let geo = parsed.read_options.get("--geo").map(String::as_str);
    if geo.is_some_and(|geo| !valid_identifier(geo)) { return Err(ReadError::usage("--geo requires an exact bounded source geography identifier")); }
    if view == View::Counts {
        if geo.is_none() { return Err(ReadError::usage("demand show requires --geo and --basis")); }
        let requested = match parsed.read_options.get("--basis").map(String::as_str) {
            Some("Residence" | "residence") => SOURCES[0],
            Some("Occurrence" | "occurrence") => SOURCES[1],
            _ => return Err(ReadError::usage("--basis requires Residence or Occurrence; bases are never combined")),
        };
        if source.is_some_and(|source| source != requested) { return Err(ReadError(101, "source lane and requested count basis disagree".into())); }
        source = Some(requested);
    }
    let cut = parsed.law_arg("--as-of").map(|raw| {
        let invalid = || ReadError::usage("--as-of requires canonical UTC Unix seconds");
        let seconds = raw.parse::<i64>().map_err(|_| invalid())?;
        if seconds.to_string() != raw { return Err(invalid()); }
        DcInstant::from_secs(seconds).map_err(|_| invalid())
    }).transpose()?;
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>().ok()
        .filter(|value| (1..=1000).contains(value)).ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    Ok(Query { view, source, geo, cut, limit })
}

const CURSOR_FAMILY: &str = "tapeinspect1";
fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    Cursor::parse(CURSOR_FAMILY, raw)
}

// Only a link from discovery starts at row zero. The closed anchor commits
// to every input, so status need not build a second mortality archive. The
// destination still authenticates and imports the whole history. Later pages
// also bind the resulting archive digest in query_pin.
fn vintage_pin(anchor: &str, data: Digest32, world: &str, tenant: &str, lane: &str) -> Digest32 {
    let mut bytes = POLICY.to_vec();
    bytes.extend_from_slice(b"vintage-list-start\0");
    for value in [anchor, world, tenant, lane] {
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
        bytes.extend_from_slice(value.as_bytes());
    }
    bytes.extend_from_slice(data.as_bytes());
    Digest32::blake3(&bytes)
}

pub(super) fn vintage_action(anchor: &str, data: Digest32, world: &str, partition: &EnvelopeWorld,
    at: DcInstant, lane: &str) -> Option<NextAction>
{
    let source = SOURCES.into_iter().find(|source| source.lane() == lane)?;
    let pin = vintage_pin(anchor, data, world, partition.tenant.as_deref()?, lane);
    Some(NextAction {
        command: fdcare_cmd("demand vintage list", vec!["--source".into(), lane.into(),
            "--world".into(), world.into(), "--json".into(),
            "--cursor".into(), Cursor::encode(CURSOR_FAMILY, pin, at, 0)]),
        why: format!("inspect retained {} releases at this observation time", basis(source)),
        requires: "same world, tenant and Tape anchor with FDCARE_DEMAND_CONFIG unset".into(),
    })
}

#[allow(clippy::too_many_arguments)]
fn query_pin(anchor: Digest32, archive: Digest32, world_data: Digest32, world: &str,
    tenant: &str, verb: &str, observed: DcInstant, parsed: &ParsedArgs) -> Digest32
{
    let mut bytes = POLICY.to_vec();
    for digest in [anchor, archive, world_data] { bytes.extend_from_slice(digest.as_bytes()); }
    bytes.extend_from_slice(&observed.as_micros().to_le_bytes());
    for value in [Some(world), Some(tenant), Some(verb), parsed.source.as_deref(),
        parsed.read_options.get("--geo").map(String::as_str),
        parsed.read_options.get("--basis").map(String::as_str), parsed.law_arg("--as-of")]
    {
        match value {
            None => bytes.push(0),
            Some(value) => { bytes.push(1); bytes.extend_from_slice(&(value.len() as u64).to_le_bytes()); bytes.extend_from_slice(value.as_bytes()); }
        }
    }
    Digest32::blake3(&bytes)
}

struct Capture { entry: CommittedTapeEntry, committed_hi: i128 }
struct RecordClock { upper: i128, dependencies: Vec<(CellId, u64)> }

fn committed_upper(records: &BTreeMap<(CellId, u64), RecordClock>, tape_sequence: u64) -> Result<i128, ReadError> {
    let mut pending = vec![(CellId::Tape, tape_sequence)];
    let mut visited = BTreeSet::new();
    let mut upper = i128::MIN;
    while let Some(key) = pending.pop() {
        if !visited.insert(key) { continue; }
        let record = records.get(&key)
            .ok_or_else(|| ReadError(235, "retained capture dependency has no authenticated record clock".into()))?;
        upper = upper.max(record.upper);
        pending.extend(record.dependencies.iter().copied());
    }
    Ok(upper)
}

struct History {
    archive: DemandArchive, captures: BTreeMap<Digest32, Capture>, protected: BTreeSet<DemandSource>,
    evidence: CaptureHistory,
}

fn history(store: &FilesystemStore, tape: &TapeRegistry, record_clocks: &BTreeMap<(CellId, u64), RecordClock>, observed: DcInstant)
    -> Result<History, ReadError>
{
    let mut result = History { archive: DemandArchive::new(), captures: BTreeMap::new(),
        protected: BTreeSet::new(), evidence: CaptureHistory::default() };
    let mut rows = 0usize;
    for lane in tape.lanes() {
        let section = Section10Lane::from_slug(lane.as_str())
            .ok_or_else(|| ReadError(250, "retained Tape contains a lane outside the admitted aggregate profile".into()))?;
        for record in tape.entries_after(&lane, None) {
            let capture = result.evidence.capture(store, tape, record.entry_id)?;
            if capture.entry.entry.source.as_str() != section.source_slug() {
                return Err(ReadError(248, "retained capture disagrees with its registered source lane".into()));
            }
            if capture.manifest.fetched > observed || capture.manifest.release_available_lo > observed {
                return Err(ReadError(108, "observation time precedes a retained capture or source release".into()));
            }
            if !matches!(section, Section10Lane::WonderProvisionalResidence | Section10Lane::WonderProvisionalOccurrence) { continue; }
            rows = rows.checked_add(capture.observations.len()).filter(|n| *n <= MAX_HISTORY_ROWS)
                .ok_or_else(|| ReadError(235, "mortality history exceeds the bounded observation budget".into()))?;
            let digest = result.archive.import_aggregate(capture.entry.entry.manifest_digest,
                &capture.manifest_bytes, &capture.content, &capture.terms)
                .map_err(|error| ReadError(error.code(), error.to_string()))?;
            let snapshot = result.archive.snapshot(digest)
                .ok_or_else(|| ReadError(235, "authenticated mortality capture is absent from its index".into()))?;
            if snapshot.cells().values().any(|count| matches!(count, DemandCount::Count(CountCell::Suppressed { .. }))) {
                result.protected.insert(snapshot.source());
            }
            let committed_hi = committed_upper(record_clocks, capture.entry.seq)?;
            result.captures.insert(digest, Capture { entry: capture.entry, committed_hi });
        }
    }
    Ok(result)
}

#[derive(Clone, Copy)]
struct Snapshot<'a> { source: &'a DemandSnapshot, capture: &'a Capture }
impl Snapshot<'_> {
    fn available(self, cut: DcInstant) -> bool {
        let m = self.source.manifest();
        m.fetched <= cut && m.release_available_lo <= cut && self.capture.committed_hi <= i128::from(cut.as_micros())
    }

    fn freshness(self, cut: DcInstant) -> Result<&'static str, ReadError> {
        let m = self.source.manifest();
        let policy = source_policy(&m.source_id, &m.resolver_lane).map_err(|error| ReadError(error.code(), error.to_string()))?;
        let seconds = i64::try_from(m.max_age_seconds.min(policy.max_age_seconds))
            .map_err(|_| ReadError(248, "mortality freshness bound is invalid".into()))?;
        let monitor = StalenessMonitor::new(Duration::from_secs(seconds)
            .map_err(|_| ReadError(248, "mortality freshness bound is invalid".into()))?)
            .map_err(|error| ReadError(error.code(), "mortality freshness monitor is invalid".into()))?;
        let age = monitor.evaluate_for_lane(&self.capture.entry.entry.lane, m.release_available_lo, &LaneState::Live, cut);
        Ok(if age.is_stale() || m.freshness.is_stale() { "Stale" }
            else if m.freshness == FreshnessState::MonthlyBatchPending { "MonthlyBatchPending" }
            else if self.capture.entry.entry.lane_state.is_stale() { "Stale" }
            else { "Unknown" })
    }

    fn metadata(self, cut: DcInstant) -> Result<JsonValue, ReadError> {
        let m = self.source.manifest();
        let mut rights = Vec::new(); m.rights.encode_canonical(&mut rights);
        Ok(object([
            ("source", string(&m.source_id)), ("lane", string(self.source.source().lane())),
            ("basis", string(basis(self.source.source()))), ("manifest", string(self.source.digest())),
            ("entry_id", string(self.capture.entry.entry_id)), ("sequence", string(self.capture.entry.seq)),
            ("record_digest", string(self.capture.entry.record_digest)), ("vintage", string(&m.data_vintage)),
            ("edition", m.edition.as_ref().map_or(JsonValue::Null, string)),
            ("population_vintage", m.pop_vintage.as_ref().map_or(JsonValue::Null, string)),
            ("fetched_micros", string(m.fetched.as_micros())),
            ("release_available_lower_micros", string(m.release_available_lo.as_micros())),
            ("committed_available_upper_micros", string(self.capture.committed_hi)),
            ("content_digest", string(m.content_digest)), ("terms_digest", string(m.terms_digest)),
            ("rights_digest", string(Digest32::blake3(&rights))), ("licence_lane", string(m.lane.as_str())),
            ("freshness_at_capture", string(m.freshness.as_str())), ("freshness_at_read", string(self.freshness(cut)?)),
        ]))
    }
}

enum Row<'a> {
    Lane { source: DemandSource, retained: usize, latest: Option<Snapshot<'a>> },
    Vintage(Snapshot<'a>),
    Count { snapshot: Snapshot<'a>, key: &'a DemandCellKey, count: &'a DemandCount },
}

fn count_state(value: &DemandCount) -> (&'static str, Option<u64>) {
    match value {
        DemandCount::Count(CountCell::Observed(count)) => ("Observed", Some(*count)),
        DemandCount::Count(CountCell::Suppressed { .. }) => ("Suppressed", None),
        DemandCount::Count(CountCell::MissingShutdown) => ("MissingShutdown", None),
        DemandCount::Withdrawn => ("Withdrawn", None), DemandCount::SourceGone => ("SourceGone", None),
    }
}

// Discovery is ordered by source and release before paging. Never skip an
// incompatible release to manufacture adjacency. Explicit comparisons recheck
// the entire retained lane, including any protected rows outside the pair.
fn revision_predecessors(ordered: &[Snapshot<'_>]) -> BTreeMap<TapeEntryId, TapeEntryId> {
    let mut pairs = BTreeMap::new();
    for lane in ordered.chunk_by(|a, b| a.source.source() == b.source.source()) {
        if lane.len() > MAX_REVISION_CAPTURES { continue; }
        for (prior, current) in lane.iter().zip(lane.iter().skip(1)) {
            let from = &prior.capture.entry;
            let to = &current.capture.entry;
            if from.seq < to.seq && from.entry.captured < to.entry.captured
                && from.entry.release_available_lo < to.entry.release_available_lo
                && from.entry.population_vintage == to.entry.population_vintage
            {
                pairs.insert(to.entry_id, from.entry_id);
            }
        }
    }
    pairs
}

struct Item {
    row: JsonValue, claims: Vec<EnvelopeClaim>, text: String,
    discovery: Option<(TapeEntryId, DemandSource)>,
}
struct Frame<'a> {
    row: &'a VerbRow, parsed: &'a ParsedArgs, query: &'a Query<'a>, history: &'a History,
    world: EnvelopeWorld, anchor: EnvelopeAnchor, anchor_ref: String, world_data: Digest32,
    pin: Digest32, observed: DcInstant, cut: DcInstant, as_of: String,
    total: usize, selected: Option<Snapshot<'a>>, selection_state: &'static str, degraded: bool,
    predecessors: BTreeMap<TapeEntryId, TapeEntryId>,
}

fn render(row: &Row<'_>, frame: &Frame<'_>) -> Result<Item, ReadError> {
    match row {
        Row::Lane { source, retained, latest } => {
            let state = latest.map(|snapshot| snapshot.freshness(frame.cut)).transpose()?.unwrap_or("Missing");
            Ok(Item { discovery: latest.map(|s| (s.capture.entry.entry_id, *source)), row: object([
                ("source", string("1.02")), ("lane", string(source.lane())), ("basis", string(basis(*source))),
                ("state", string(state)), ("retained_vintages", string(retained)),
                ("latest", latest.map(|snapshot| snapshot.metadata(frame.cut)).transpose()?.unwrap_or(JsonValue::Null)),
                ("cube_end", JsonValue::Null), ("next_expected", JsonValue::Null),
                ("numeric_counts_withheld", JsonValue::Bool(frame.history.protected.contains(source))),
                ("freshness_basis", string("original release age at the selected cut; no live endpoint or inferred release schedule")),
            ]), claims: Vec::new(), text: format!("{}: {state}; {retained} retained captures\n", source.lane()) })
        }
        Row::Vintage(snapshot) => Ok(Item { discovery: Some((snapshot.capture.entry.entry_id, snapshot.source.source())), row: object([
            ("capture", snapshot.metadata(frame.cut)?),
            ("numeric_counts_withheld", JsonValue::Bool(frame.history.protected.contains(&snapshot.source.source()))),
        ]), claims: Vec::new(), text: format!("{} {} {}\n", snapshot.source.source().lane(), snapshot.source.manifest().data_vintage, snapshot.capture.entry.entry_id) }),
        Row::Count { snapshot, key, count } => {
            let m = snapshot.source.manifest();
            let population = m.pop_vintage.as_ref().ok_or_else(|| ReadError(726, "mortality capture lacks population vintage".into()))?;
            let selector = DemandSeries { source: snapshot.source.source(), population_vintage: population.clone(), key: (**key).clone() }.digest();
            let (mut state, mut number) = count_state(count);
            if frame.history.protected.contains(&snapshot.source.source()) && number.is_some() { state = "Protected"; number = None; }
            let mut claims = Vec::new();
            if let Some(number) = number {
                if (1..=9).contains(&number) { return Err(ReadError(255, "protected source count cannot be emitted".into())); }
                if number > (1_u64 << 53) { return Err(ReadError(723, "recorded count exceeds the exact envelope representation".into())); }
                let mut identity = POLICY.to_vec();
                for digest in [frame.pin, snapshot.source.digest(), selector] { identity.extend_from_slice(digest.as_bytes()); }
                let mut provenance = EnvelopeClaimProvenance::observed(vec![
                    format!("anchor:{}", frame.anchor_ref), format!("archive:{}", frame.history.archive.replay_digest()),
                    format!("world-data:{}", frame.world_data), format!("tape-record:{}", snapshot.capture.entry.record_digest),
                    format!("manifest:{}", snapshot.source.digest()), format!("content:{}", m.content_digest), format!("terms:{}", m.terms_digest),
                ], m.edition.clone(), vec![snapshot.source.source().lane().to_owned(), m.lane.as_str().to_owned()]);
                provenance.synthetic = frame.world.kind == WorldKind::Sim;
                claims.push(EnvelopeClaim::new_interval(format!("demand-count-{}", Digest32::blake3(&identity)), "count:deaths",
                    format!("recorded-source-selector:{selector}"), &frame.as_of,
                    EvidenceClass::Assertion { source: AssertionSource::Extraction }, Color::Red,
                    KnowledgeState::Known, FamilyKind::World, CalibrationFlag::Uncalibrated, None, None,
                    Some(number as f64), Some(number as f64), "Enclosure", provenance)
                    .map_err(|error| ReadError(error.code(), "cannot represent retained mortality count".into()))?);
            }
            Ok(Item { discovery: None, row: object([
                ("selector_digest", string(selector)), ("support", object([
                    ("question", string(&key.question)), ("slot", string(&key.slot)), ("measurand", string(&key.measurand)),
                    ("region", string(&key.region)), ("horizon_days", string(key.horizon_days)),
                    ("population_vintage", string(population)), ("edition", m.edition.as_ref().map_or(JsonValue::Null, string)),
                ])), ("manifest", string(snapshot.source.digest())), ("entry_id", string(snapshot.capture.entry.entry_id)),
                ("vintage", string(&m.data_vintage)), ("lane", string(snapshot.source.source().lane())),
                ("basis", string(basis(snapshot.source.source()))), ("state", string(state)),
                ("claim_ref", claims.first().map_or(JsonValue::Null, |claim| string(&claim.id))),
            ]), claims, text: format!("{} {} selector {selector}: {state}{}\n", snapshot.source.source().lane(), m.data_vintage,
                number.map_or_else(String::new, |number| format!("; recorded deaths={number}"))) })
        }
    }
}

fn finish(frame: &Frame<'_>, items: &[Item], offset: usize) -> Result<Envelope, ReadError> {
    let end = offset + items.len();
    let more = end < frame.total;
    let next = more.then(|| Cursor::encode(CURSOR_FAMILY, frame.pin, frame.observed, end));
    let mut builder = EnvelopeBuilder::new(&frame.row.name,
        if frame.degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok }, if frame.degraded { 4 } else { 0 })
        .world(frame.world.clone()).anchor(frame.anchor.clone())
        .data_extension("demand", object([
            ("source_mode", string("authenticated_tape")), ("profile", string("aggregate")),
            ("archive_digest", string(frame.history.archive.replay_digest())), ("anchor_ref", string(&frame.anchor_ref)),
            ("world_data_digest", string(frame.world_data)), ("release_policy_digest", string(Digest32::blake3(POLICY))),
            ("authenticated_captures", string(frame.history.evidence.count())), ("mortality_captures", string(frame.history.captures.len())),
            ("verified_original_bytes", string(frame.history.evidence.verified_bytes())), ("as_of", string(&frame.as_of)),
            ("observed_at", string(format_dc_instant_rfc3339(frame.observed))),
            ("historical", JsonValue::Bool(frame.cut < frame.observed)),
            ("query", object([
                ("source", frame.parsed.source.as_ref().map_or(JsonValue::Null, string)),
                ("geo", frame.query.geo.map_or(JsonValue::Null, string)),
                ("basis", if frame.query.view == View::Counts { frame.query.source.map_or(JsonValue::Null, |source| string(basis(source))) } else { JsonValue::Null }),
            ])),
            ("selected_capture", frame.selected.map(|snapshot| snapshot.metadata(frame.cut)).transpose()?.unwrap_or(JsonValue::Null)),
            ("selection_state", string(frame.selection_state)), ("matching_rows", string(frame.total)), ("returned_rows", string(items.len())),
            ("rows", JsonValue::Array(items.iter().map(|item| item.row.clone()).collect())),
            ("protection_basis", string("all retained provisional WONDER captures contribute to whole-lane protection before source, geography, historical cut and page filters")),
            ("availability_basis", string("original release, capture and every authenticated record upper clock in the capture dependency closure must precede the selected cut")),
            ("scope", string("committed aggregate provisional WONDER residence/occurrence captures only; every retained aggregate Tape input is authenticated; separately configured archives are not selected")),
            ("count_basis", string("extraction of authenticated retained source bytes; no publisher attestation, measured-world validation, inferred rate or nowcast")),
            ("use", string("internal inspection only; no publication authority or inferred release schedules")),
        ]))
        .data_extension("reliability", object([("state", string("Unavailable")),
            ("reason", string("aggregate count captures do not establish source-edition rate reliability"))]))
        .list_page(ListPage::new(frame.query.limit, frame.parsed.cursor.clone(), next.clone(), more)
            .map_err(|error| ReadError(error.code(), error.to_string()))?);
    for item in items { for claim in &item.claims { builder = builder.add_claim(claim.clone()); } }
    if let Some(next) = next {
        let mut argv = vec!["--world".into(), frame.parsed.world_id.clone(), "--json".into()];
        for (flag, value) in [("--source", frame.parsed.source.as_deref()), ("--geo", frame.query.geo),
            ("--basis", frame.parsed.read_options.get("--basis").map(String::as_str)), ("--as-of", frame.parsed.law_arg("--as-of"))]
        { if let Some(value) = value { argv.extend([flag.to_owned(), value.to_owned()]); } }
        argv.extend(["--limit".into(), frame.query.limit.to_string(), "--cursor".into(), next]);
        builder = builder.add_next_action(NextAction { command: fdcare_cmd(&frame.row.name, argv),
            why: "read the next complete rows from the same authenticated Tape and historical cut".into(),
            requires: "unchanged world, tenant, complete anchor and filters; FDCARE_DEMAND_CONFIG remains unset".into() });
    }
    if frame.query.cut.is_none() && frame.query.geo.is_none() {
        let mut visible = items.iter().rev().filter_map(|item| item.discovery.map(|(id, _)| id));
        let pair = visible.clone().find_map(|to| frame.predecessors.get(&to).map(|from| (*from, to)));
        if let Some((from, to)) = pair {
            builder = builder.add_next_action(NextAction {
                command: fdcare_cmd("demand revisions", vec!["--from".into(), from.to_string(),
                    "--to".into(), to.to_string(), "--world".into(), frame.parsed.world_id.clone(), "--json".into()]),
                why: "compare adjacent retained releases on the same basis and population vintage".into(),
                requires: "same world and tenant, with source terms and whole-lane protection checked again".into(),
            });
        }
        if let Some(id) = pair.map(|(_, to)| to).or_else(|| visible.next()) {
            builder = builder.add_next_action(NextAction {
                command: fdcare_cmd("data rights show", vec!["--artifact".into(), id.to_string(),
                    "--world".into(), frame.parsed.world_id.clone(), "--json".into()]),
                why: "inspect the retained rights and source terms for this capture".into(),
                requires: "the same provisioned world, tenant and retained capture".into(),
            });
        }
        if frame.query.view == View::Lanes {
            for (_, source) in items.iter().filter_map(|item| item.discovery) {
                if let Some(action) = vintage_action(&frame.anchor_ref, frame.world_data,
                    &frame.parsed.world_id, &frame.world, frame.observed, source.lane())
                {
                    builder = builder.add_next_action(action);
                }
            }
        }
    }
    builder.seal(DeterminismClass::Exact).build().map_err(|error| ReadError(error.code(), error.to_string()))
}

pub(super) fn handle(row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str) -> CliResult
{
    let mut trace = VecTraceSink::new();
    let mut result = match read(row, rest, parsed, regs, env, &mut trace) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(RefusalCode::new(code).expect("registered Tape demand refusal"),
                RaiseContext::new(detail, Locator::resource("demand", &row.name),
                    RefusalBasis::EpistemicRule { rule: "INV-DEMAND-1-2-4;INV-TAPE-1;INV-TIME-2".into() }))
                .expect("Tape demand refusal is active at M0");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id), as_of, &refusal,
                Some(if code == 346 { fdcare_cmd(&row.name, vec!["--help".into()]) }
                    else { fdcare_cmd("why", vec![code.to_string()]) }), parsed.json_mode, None)
        }
    };
    for event in &trace.events { result.trace_event.push('\n'); result.trace_event.push_str(&event.to_jsonl()); }
    result
}

fn read(row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, trace: &mut VecTraceSink) -> Result<CliResult, ReadError>
{
    let query = query(row, rest, parsed)?;
    let continuation = parsed.cursor.as_deref().map(cursor).transpose()?;
    let bound = parsed.bound_world.as_ref().ok_or_else(|| ReadError(345, "demand inspection requires a bound world".into()))?;
    if bound.world().kind() == WorldKind::Real { return Err(ReadError(325, "Real demand reads remain closed".into())); }
    let (mut store, cells) = read_store(env, bound.world())?;
    if !cells.contains(&CellId::Tape) { return Err(ReadError(235, "CELL-TAPE is not provisioned".into())); }
    let reader = LedgerReader::new(bound.world().kind());
    let anchor = reader.snapshot_closed_anchor(&mut store, &cells, trace)
        .map_err(|error| ReadError(error.code(), "cannot authenticate the complete demand anchor".into()))?;
    let (now, _) = precise_clock(env)?;
    let observed = continuation.as_ref().map_or(now, |cursor| cursor.at);
    let cut = query.cut.unwrap_or(observed);
    if observed > now || cut > observed { return Err(ReadError::usage("demand observation and --as-of must not be in the future")); }
    let mut record_clocks = BTreeMap::new();
    for (cell, _, _) in &anchor.0 {
        for record in reader.read_at_anchor(&mut store, *cell, &anchor, trace)
            .map_err(|error| ReadError(error.code(), "cannot verify demand evidence availability".into()))?
        {
            let upper = record.recorded.upper_bound_us();
            if upper > i128::from(observed.as_micros()) { return Err(ReadError(108, "observation time precedes committed demand evidence".into())); }
            record_clocks.insert((*cell, record.seq), RecordClock { upper, dependencies: record.deps });
        }
    }
    let tape = if anchor.hwm(CellId::Tape).is_some() {
        TapeRegistry::open_at_anchor(&mut store, bound.world().kind(), &anchor, trace)
            .map_err(|error| ReadError(error.code(), "cannot authenticate retained demand Tape".into()))?
    } else { TapeRegistry::new(bound.world().kind()) };
    let history = history(&store, &tape, &record_clocks, observed)?;
    let anchor_ref = anchor.to_anchor_ref().map_err(|error| ReadError(error.code(), "cannot bind the demand anchor".into()))?;
    let tenant = store.identity().tenant().as_str().to_owned();
    let world_data = *bound.descriptor().data_hash();
    let pin = query_pin(anchor_ref.as_digest(), history.archive.replay_digest(), world_data, &parsed.world_id,
        &tenant, &row.id, observed, parsed);
    if let Some(cursor) = &continuation {
        let matches = if cursor.offset == 0 {
            query.view == View::Vintages && query.source.is_some_and(|source| {
                parsed.source.as_deref() == Some(source.lane())
                    && cursor.matches(vintage_pin(&anchor_ref.to_string(), world_data,
                        &parsed.world_id, &tenant, source.lane()))
            })
        } else { cursor.matches(pin) };
        if !matches { return Err(ReadError::usage("invalid demand cursor for this query and snapshot, restart without --cursor")); }
    }
    let mut selected = Vec::new();
    for (digest, capture) in &history.captures {
        let source = history.archive.snapshot(*digest).ok_or_else(|| ReadError(235, "authenticated mortality index is incomplete".into()))?;
        let snapshot = Snapshot { source, capture };
        if snapshot.available(cut) && query.source.is_none_or(|source| snapshot.source.source() == source) { selected.push(snapshot); }
    }
    selected.sort_by_key(|snapshot| (snapshot.source.source(), snapshot.source.manifest().release_available_lo, snapshot.source.digest()));
    let mut rows = Vec::new();
    let mut selected_capture = None;
    match query.view {
        View::Lanes => for source in SOURCES.into_iter().filter(|source| query.source.is_none_or(|wanted| *source == wanted)) {
            let retained = selected.iter().filter(|snapshot| snapshot.source.source() == source).count();
            let latest = selected.iter().rev().find(|snapshot| snapshot.source.source() == source).copied();
            rows.push(Row::Lane { source, retained, latest });
        },
        View::Vintages => rows.extend(selected.iter().copied().map(Row::Vintage)),
        View::Counts => if let Some(snapshot) = selected.last().copied() {
            selected_capture = Some(snapshot);
            for (key, count) in snapshot.source.cells().iter().filter(|(key, _)| Some(key.region.as_str()) == query.geo) {
                rows.push(Row::Count { snapshot, key, count });
            }
        },
    }
    let mut degraded = selected.is_empty() || rows.is_empty();
    for row in &rows {
        let snapshot = match row {
            Row::Lane { latest, .. } => *latest,
            Row::Vintage(snapshot) => Some(*snapshot),
            Row::Count { snapshot, count, .. } => {
                degraded |= count_state(count).1.is_none(); Some(*snapshot)
            }
        };
        if let Some(snapshot) = snapshot {
            degraded |= snapshot.freshness(cut)? != "Unknown" || history.protected.contains(&snapshot.source.source());
        } else { degraded = true; }
    }
    let offset = continuation.as_ref().map_or(0, |cursor| cursor.offset);
    if offset > rows.len() { return Err(ReadError::usage("demand cursor exceeds the selected result list")); }
    let frame = Frame {
        row, parsed, query: &query, history: &history,
        predecessors: if query.cut.is_none() && query.geo.is_none() {
            revision_predecessors(&selected)
        } else { BTreeMap::new() },
        world: EnvelopeWorld { kind: bound.world().kind(), instance: bound.world().instance().as_str().to_owned(), tenant: Some(tenant) },
        anchor: EnvelopeAnchor { heads: anchor.0.iter().map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(), seq: *seq, digest: digest.to_hex(),
        }).collect(), as_of: Some(format_dc_instant_rfc3339(observed)), freshness: AnchorFreshness::Current },
        anchor_ref: anchor_ref.to_string(), world_data, pin, observed, cut,
        as_of: format_dc_instant_rfc3339(cut), total: rows.len(), selected: selected_capture,
        selection_state: if selected.is_empty() { "Missing" } else if query.view == View::Counts && rows.is_empty() { "Absent" } else { "Retained" }, degraded,
    };
    let mut items = Vec::new();
    for row in rows.iter().skip(offset).take(query.limit as usize) {
        items.push(render(row, &frame)?);
        match finish(&frame, &items, offset) {
            Ok(_) => {}
            Err(ReadError(526, detail)) if detail.contains("envelope still exceeds") => {
                items.pop();
                if items.is_empty() { return Err(ReadError(526, "one complete demand row exceeds the envelope byte bound".into())); }
                break;
            }
            Err(error) => return Err(error),
        }
    }
    let envelope = finish(&frame, &items, offset)?;
    let mut text = format!("{}: {} matching rows; showing {offset}..{}; as of {}\n", row.name, rows.len(), offset + items.len(), frame.as_of);
    for item in &items { text.push_str(&item.text); }
    if let Some(next) = envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_ref()) {
        let _ = writeln!(text, "next cursor: {next}");
    }
    for action in envelope.next_actions() {
        if matches!(action.command.verb.as_str(), "demand revisions" | "data rights show")
            || (frame.query.view == View::Lanes && action.command.verb == "demand vintage list")
        {
            let _ = writeln!(text, "{}", action.command.render_display());
        }
    }
    text.push_str("Read of authenticated retained Tape captures. Missing values are not zero; protected lanes disclose no counts.\n");
    Ok(CliResult { exit_code: envelope.exit(), stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(), trace_event: format!("{}\n{{\"event\":\"demand_tape_inspection_read\",\"anchor\":\"{}\",\"rows\":\"{}\",\"world\":\"{}\"}}",
            format_trace(&row.name, envelope.exit(), None, None, &parsed.world_id, regs.catalog.refusals_digest()),
            frame.anchor_ref, items.len(), escape_json(&parsed.world_id)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::parse_raw_args;

    #[test]
    fn vintage_start_binds_the_visible_basis_partition_clock_and_first_row() {
        let at = DcInstant::from_micros(1_000_123);
        let data = Digest32::blake3(b"world");
        let mut partition = EnvelopeWorld {
            kind: WorldKind::Sim, instance: "W-tape".into(), tenant: Some("reader".into()),
        };
        let action = |partition: &EnvelopeWorld, lane: &str| {
            vintage_action("anchor", data, "sim:W-tape", partition, at, lane)
        };
        for lane in ["1.02", "cdc-wonder-1.02", "wonder-final-annual", "statcan-13-10-0768", "cpi-segd02"] {
            assert!(action(&partition, lane).is_none());
        }
        for source in SOURCES {
            let lane = source.lane();
            let cmd = action(&partition, lane).unwrap().command;
            assert_eq!(cmd.verb, "demand vintage list");
            let raw = cmd.argv.last().unwrap();
            let start = cursor(raw).unwrap();
            let pin = vintage_pin("anchor", data, "sim:W-tape", "reader", lane);
            assert_eq!((start.at, start.offset), (at, 0));
            assert!(start.matches(pin));
            for other in [
                vintage_pin("other", data, "sim:W-tape", "reader", lane),
                vintage_pin("anchor", Digest32::blake3(b"other"), "sim:W-tape", "reader", lane),
                vintage_pin("anchor", data, "sim:W-other", "reader", lane),
                vintage_pin("anchor", data, "sim:W-tape", "other", lane),
            ] { assert!(!start.matches(other)); }
            assert!(!cursor(&raw.replace(":1000123us:", ":1000124us:")).unwrap().matches(pin));
            assert!(!cursor(&format!("{}:1", raw.strip_suffix(":0").unwrap())).unwrap().matches(pin));
        }
        partition.tenant = None;
        assert!(action(&partition, SOURCES[0].lane()).is_none());
    }

    #[test]
    fn continuation_binds_complete_read_identity_and_rejects_ambiguous_tokens() {
        let a = Digest32::blake3(b"anchor"); let b = Digest32::blake3(b"archive");
        let at = DcInstant::from_secs(1000).unwrap();
        let args = parse_raw_args(&[]);
        let pin = query_pin(a, b, a, "sim:W-tape", "tenant", "verb-demand-lanes", at, &args);
        for (anchor, archive, world, id, tenant, verb, time) in [
            (b, b, a, "sim:W-tape", "tenant", "verb-demand-lanes", at),
            (a, a, a, "sim:W-tape", "tenant", "verb-demand-lanes", at),
            (a, b, b, "sim:W-tape", "tenant", "verb-demand-lanes", at),
            (a, b, a, "sim:other", "tenant", "verb-demand-lanes", at),
            (a, b, a, "sim:W-tape", "other", "verb-demand-lanes", at),
            (a, b, a, "sim:W-tape", "tenant", "verb-demand-show", at),
            (a, b, a, "sim:W-tape", "tenant", "verb-demand-lanes", DcInstant::from_secs(1001).unwrap()),
        ] { assert_ne!(pin, query_pin(anchor, archive, world, id, tenant, verb, time, &args)); }
        for flag in ["--source", "--geo", "--basis", "--as-of"] {
            let args = parse_raw_args(&[flag.to_owned(), "different".to_owned()]);
            assert_ne!(pin, query_pin(a, b, a, "sim:W-tape", "tenant", "verb-demand-lanes", at, &args));
        }
        assert_eq!(cursor(&format!("tapeinspect1:{pin}:1000:2")).unwrap().offset, 2);
        for raw in [format!("tapeinspect1:{pin}:01000:2"), format!("tapeinspect1:{pin}:1000:02"), format!("tapeinspect1:{pin}:+1000:2"), format!("tapeinspect1:{pin}:1000:2:extra")] { assert!(cursor(&raw).is_err()); }
    }
}
