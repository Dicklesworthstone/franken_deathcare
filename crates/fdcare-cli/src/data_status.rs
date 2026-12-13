//! Authenticated source-health discovery over the seven retained §10.4 lanes.
//!
//! The complete provisioned tape is checked before display filters or paging.
//! Only original capture metadata and rights leave this read: observations, raw
//! terms and endpoint URLs remain private. Freshness uses the original release
//! clock, and a missing retained capture is never presented as a stale source.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{
    Envelope, EnvelopeClaim, EnvelopeClaimProvenance, EnvelopeClaimRepr, EnvelopeError,
    ListPage, calibration_tag, format_dc_instant_rfc3339, parse_json_bounded,
};
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::ids::WorldKind;
use fdcare_core::rights::firewall::{LaneLabel, Sensitivity, guard_265_lane_disagreement};
use fdcare_core::rights::source_manifest::{ManifestVersion, wire::encode_source_rights_json};
use fdcare_core::rights::vintage::{
    MAX_CONTENT_BYTES, MAX_MANIFEST_BYTES, MAX_TERMS_BYTES, SourceManifest, source_policy,
    valid_identifier,
};
use fdcare_core::rights::{FreshnessState, LicenceLane, Shape};
use fdcare_core::time::{DcInstant, Duration};
use fdcare_ledger::ledger::{CellId, LedgerReader, VecTraceSink};
use fdcare_ledger::source_resolver::{VerifiedSourceCapture, read_source_capture};
use fdcare_ledger::tape::{
    CommittedTapeEntry, LaneState, Section10Lane, StalenessMonitor, TapeEntryId, TapeRegistry,
};
use fdcare_runtime::filesystem::FilesystemStore;

use super::store_read::{ReadError, RetainedCursor as Cursor, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, escape_json, format_trace,
};

const MAX_CAPTURE_BYTES: usize = MAX_MANIFEST_BYTES + MAX_CONTENT_BYTES + MAX_TERMS_BYTES;
const MAX_HISTORY_BYTES: usize = 128 * 1024 * 1024;
const MAX_CAPTURES: usize = 1024;
const CURSOR_FAMILY: &str = "sources1";
const POLICY: &[u8] = b"fdcare:data-status:v2\0whole-retained-tape;original-release-age;terms-conflict-artifact;metadata-only\0";

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut result = JsonObject::new();
    for (key, value) in fields { result.insert(key, value); }
    JsonValue::Object(result)
}

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    Cursor::parse(CURSOR_FAMILY, raw)
}

struct Query<'a> {
    source: Option<&'a str>, domain: Option<&'a str>, limit: u32, cursor: Option<Cursor>,
}

fn query<'a>(rest: &[String], parsed: &'a ParsedArgs) -> Result<Query<'a>, ReadError> {
    if !rest.is_empty() { return Err(ReadError::usage("data status takes no positional arguments")); }
    for flag in ["--source", "--domain", "--limit", "--cursor"] {
        if parsed.passed_flags.iter().filter(|value| value.as_str() == flag).count() > 1 {
            return Err(ReadError::usage("data status value flags may only be supplied once"));
        }
    }
    let source = parsed.source.as_deref();
    if source.is_some_and(|source| !Section10Lane::ALL.into_iter().any(|lane| lane.source_slug() == source)) {
        return Err(ReadError::usage("--source requires an exact registered source slug shown by data status"));
    }
    let domain = parsed.read_options.get("--domain").map(String::as_str);
    if domain.is_some_and(|domain| !valid_identifier(domain)) {
        return Err(ReadError::usage("--domain requires an exact captured domain or Unknown"));
    }
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>().ok()
        .filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    Ok(Query { source, domain, limit, cursor: parsed.cursor.as_deref().map(cursor).transpose()? })
}

#[allow(clippy::too_many_arguments)]
fn query_pin(
    anchor: Digest32, world_data: Digest32, world: &str, tenant: &str,
    at: DcInstant, source: Option<&str>, domain: Option<&str>,
) -> Digest32 {
    let mut bytes = POLICY.to_vec();
    bytes.extend_from_slice(anchor.as_bytes());
    bytes.extend_from_slice(world_data.as_bytes());
    bytes.extend_from_slice(&at.as_micros().to_le_bytes());
    for value in [Some(world), Some(tenant), source, domain] {
        match value {
            None => bytes.push(0),
            Some(value) => {
                bytes.push(1);
                bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
                bytes.extend_from_slice(value.as_bytes());
            }
        }
    }
    Digest32::blake3(&bytes)
}

struct CaptureMetadata {
    entry: CommittedTapeEntry,
    manifest: SourceManifest,
    /// V1 never recorded this field; absence must not become an inferred domain.
    domain: Option<String>,
}

#[derive(Default)]
struct LaneHistory {
    captures: usize,
    latest_by_source: BTreeMap<String, (u64, TapeEntryId)>,
    latest: Option<CaptureMetadata>,
}

#[derive(Default)]
struct History {
    lanes: BTreeMap<Section10Lane, LaneHistory>,
    evidence: CaptureHistory,
}

/// Shared document budget and source identity across retained reads. Lane
/// summaries and mortality observations stay local to their respective views.
#[derive(Default)]
pub(super) struct CaptureHistory {
    terms_by_source: BTreeMap<String, BTreeSet<Digest32>>,
    captures: usize,
    bytes: usize,
}

impl CaptureHistory {
    pub(super) fn count(&self) -> usize { self.captures }
    pub(super) fn verified_bytes(&self) -> usize { self.bytes }

    pub(super) fn capture(&mut self, store: &FilesystemStore, tape: &TapeRegistry, id: TapeEntryId)
        -> Result<VerifiedSourceCapture, ReadError>
    {
        if self.captures >= MAX_CAPTURES {
            return Err(ReadError(235, "retained source history exceeds the bounded capture budget".into()));
        }
        let exhausted = || ReadError(235, "retained source history exceeds the bounded byte budget".into());
        let remaining = MAX_HISTORY_BYTES.checked_sub(self.bytes).ok_or_else(exhausted)?;
        let capture = read_source_capture(store, tape, id, remaining.min(MAX_CAPTURE_BYTES))
            .map_err(|error| ReadError(error.code(), error.to_string()))?;
        self.bytes = self.bytes.checked_add(capture.verified_bytes)
            .filter(|bytes| *bytes <= MAX_HISTORY_BYTES).ok_or_else(exhausted)?;
        self.captures += 1;
        self.terms_by_source.entry(capture.manifest.source_id.clone()).or_default()
            .insert(capture.manifest.terms_digest);
        Ok(capture)
    }

    pub(super) fn terms_changed(&self, source_id: &str) -> bool {
        self.terms_by_source.get(source_id).is_some_and(|terms| terms.len() > 1)
    }
}

/// The authenticated Tape slug selects candidate captures. Only a verified
/// manifest identifies the original source. One source may span multiple
/// lanes (WONDER), and different issuers may share a single Tape slug.
pub(super) fn rights_history(
    store: &FilesystemStore, tape: &TapeRegistry, id: TapeEntryId, at: DcInstant,
) -> Result<(VerifiedSourceCapture, bool), ReadError> {
    let mut history = CaptureHistory::default();
    let selected = history.capture(store, tape, id)?;
    if selected.manifest.fetched > at || selected.manifest.release_available_lo > at {
        return Err(ReadError(234, "selected capture is later than the rights read clock".into()));
    }
    for lane in tape.lanes() {
        for record in tape.entries_after(&lane, None) {
            if record.entry_id == id || record.entry.source != selected.entry.entry.source {
                continue;
            }
            let other = history.capture(store, tape, record.entry_id)?;
            if other.manifest.fetched > at || other.manifest.release_available_lo > at {
                return Err(ReadError(234, "retained source history exceeds the rights read clock".into()));
            }
        }
    }
    let changed = history.terms_changed(&selected.manifest.source_id);
    Ok((selected, changed))
}

fn history(store: &FilesystemStore, tape: &TapeRegistry, at: DcInstant) -> Result<History, ReadError> {
    let mut result = History::default();
    for lane in tape.lanes() {
        let section = Section10Lane::from_slug(lane.as_str())
            .ok_or_else(|| ReadError(250, "retained tape contains a lane outside this admitted source-status profile".into()))?;
        for record in tape.entries_after(&lane, None) {
            let capture = result.evidence.capture(store, tape, record.entry_id)?;
            if capture.entry.entry.source.as_str() != section.source_slug() {
                return Err(ReadError(248, "retained capture disagrees with the registered source lane".into()));
            }
            if capture.manifest.fetched > at || capture.manifest.release_available_lo > at {
                return Err(ReadError(108, "observation time precedes an authenticated source capture or release".into()));
            }
            let domain = if capture.manifest.wire_version == ManifestVersion::V2 {
                // The shared codec verified this current-schema view against the original bytes.
                Some(capture.manifest.to_capture_manifest()
                    .map_err(|error| ReadError(error.code(), "authenticated source domain is unavailable".into()))?.domain)
            } else { None };
            let summary = result.lanes.entry(section).or_default();
            summary.captures += 1;
            summary.latest_by_source.insert(capture.manifest.source_id.clone(),
                (capture.entry.seq, capture.entry.entry_id));
            summary.latest = Some(CaptureMetadata { entry: capture.entry, manifest: capture.manifest, domain });
            // All original documents and observations are dropped here. Only metadata is retained.
        }
    }
    Ok(result)
}

fn rights(capture: &CaptureMetadata) -> Result<JsonValue, ReadError> {
    let manifest = &capture.manifest;
    let label = LaneLabel::new(manifest.rights.clone(), Sensitivity::Public);
    let shape = if manifest.lane == LicenceLane::WonderSuppressed { Shape::CountTable } else { Shape::Matrix };
    let placement = guard_265_lane_disagreement(manifest.lane, &label, shape)
        .map_err(|error| ReadError(error.code_u16(), "source placement disagrees with its authenticated rights".into()))?;
    let mut encoded = Vec::new();
    manifest.rights.encode_canonical(&mut encoded);
    let mut json = String::new();
    encode_source_rights_json(&manifest.rights, &mut json);
    let components = parse_json_bounded(&json, MAX_MANIFEST_BYTES)
        .map_err(|error| ReadError(error.code(), "cannot represent authenticated source rights".into()))?;
    Ok(object([
        ("artifact", string(capture.entry.entry_id)),
        ("components", components),
        ("rights_digest", string(Digest32::blake3(&encoded))),
        ("stored_lane", string(manifest.lane.as_str())),
        ("derived_storage", string(placement.as_str())),
        ("lane_class", placement.lane_class().map_or(JsonValue::Null, |class| string(class.as_str()))),
        ("odbl_class", JsonValue::Null),
        ("lineage_scope", string("authenticated original source capture; no derived database or release bundle")),
        ("release_authority", JsonValue::Bool(false)),
    ]))
}

fn manifest(capture: &CaptureMetadata) -> JsonValue {
    let m = &capture.manifest;
    object([
        ("artifact", string(capture.entry.entry_id)),
        ("wire_version", string(match m.wire_version { ManifestVersion::V1 => "V1", ManifestVersion::V2 => "V2" })),
        ("record_digest", string(capture.entry.record_digest)),
        ("sequence", string(capture.entry.seq)),
        ("source_id", string(&m.source_id)),
        ("registered_source", string(capture.entry.entry.source.as_str())),
        ("resolver_lane", string(&m.resolver_lane)),
        ("domain", capture.domain.as_ref().map_or(JsonValue::Null, string)),
        ("adapter", string(&m.adapter)),
        ("snapshot", string(capture.entry.entry.snapshot.as_str())),
        ("manifest_digest", string(capture.entry.entry.manifest_digest)),
        ("content_digest", string(m.content_digest)),
        ("terms_digest", string(m.terms_digest)),
        ("content_sha256", string(m.content_sha256)),
        ("terms_sha256", string(m.terms_sha256)),
        ("endpoint_digest", string(Digest32::blake3(m.endpoint_url.as_bytes()))),
        ("data_vintage", string(&m.data_vintage)),
        ("population_vintage", m.pop_vintage.as_ref().map_or(JsonValue::Null, string)),
        ("edition", m.edition.as_ref().map_or(JsonValue::Null, string)),
        ("pull_date_utc", string(m.pull_date_utc)),
        ("captured_us", string(m.fetched.as_micros())),
        ("release_available_lo_us", string(m.release_available_lo.as_micros())),
        ("access", string(m.access.as_str())),
        ("freshness_at_capture", string(m.freshness.as_str())),
    ])
}

struct Item {
    lane: Section10Lane,
    row: JsonValue,
    claim: EnvelopeClaim,
    manifest: Option<JsonValue>,
    rights: Option<JsonValue>,
    entry: Option<TapeEntryId>,
    freshness: &'static str,
    degraded: bool,
    conflict: Option<TapeEntryId>,
    text: String,
}

struct Render<'a> {
    pin: Digest32, anchor_ref: &'a str, world_data: Digest32,
    world: WorldKind, at: DcInstant, as_of: &'a str,
}

fn item(lane: Section10Lane, history: Option<&LaneHistory>, all: &History, render: &Render<'_>)
    -> Result<Item, ReadError>
{
    let latest = history.and_then(|history| history.latest.as_ref());
    // A newer capture from another issuer on a shared lane cannot explain
    // this conflict. Pick the latest affected capture on the displayed lane.
    let conflict = history.and_then(|lane| lane.latest_by_source.iter()
        .filter_map(|(source, entry)| all.evidence.terms_changed(source).then_some(*entry))
        .max_by_key(|(seq, _)| *seq)).map(|(_, id)| id);
    let terms_changed = conflict.is_some();
    let mut refs = vec![format!("anchor:{}", render.anchor_ref), format!("world-data:{}", render.world_data)];
    let mut lanes = vec![lane.slug().to_owned()];
    let mut edition = None;
    let mut max_age = JsonValue::Null;
    let mut age = JsonValue::Null;
    let mut stale_since = JsonValue::Null;
    let mut age_state = "Unknown";
    let freshness = if let Some(capture) = latest {
        let m = &capture.manifest;
        let policy = source_policy(&m.source_id, &m.resolver_lane)
            .map_err(|error| ReadError(error.code(), "source freshness policy is unavailable".into()))?;
        let seconds = i64::try_from(m.max_age_seconds.min(policy.max_age_seconds))
            .map_err(|_| ReadError(248, "source freshness bound is invalid".into()))?;
        let monitor = StalenessMonitor::new(Duration::from_secs(seconds)
            .map_err(|_| ReadError(248, "source freshness bound is invalid".into()))?)
            .map_err(|error| ReadError(error.code(), "source freshness monitor is invalid".into()))?;
        let id = lane.lane_id();
        let state = monitor.evaluate_for_lane(&id, m.release_available_lo, &capture.entry.entry.lane_state, render.at);
        let elapsed = monitor.evaluate_for_lane(&id, m.release_available_lo, &LaneState::Live, render.at);
        age_state = if elapsed.is_stale() { "Stale" } else { "WithinAvailabilityBound" };
        max_age = string(seconds);
        age = string(i128::from(render.at.as_micros()) - i128::from(m.release_available_lo.as_micros()));
        if let LaneState::Stale { since } = &state { stale_since = string(since.as_micros()); }
        refs.extend([
            format!("tape-record:{}", capture.entry.record_digest),
            format!("manifest:{}", capture.entry.entry.manifest_digest),
            format!("content:{}", m.content_digest), format!("terms:{}", m.terms_digest),
        ]);
        edition = m.edition.clone();
        lanes.push(m.lane.as_str().to_owned());
        if elapsed.is_stale() || m.freshness.is_stale() { "Stale" }
        else if m.freshness == FreshnessState::MonthlyBatchPending { "MonthlyBatchPending" }
        else if state.is_stale() { "Stale" }
        else { "Current" }
    } else { "Missing" };
    let state = if terms_changed { KnowledgeState::Conflicted } else {
        match freshness {
            "Current" => KnowledgeState::Known,
            "Stale" | "MonthlyBatchPending" => KnowledgeState::Stale,
            _ => KnowledgeState::Unknown,
        }
    };
    let mut identity = b"fdcare:retained-source-status:v1\0".to_vec();
    identity.extend_from_slice(render.pin.as_bytes());
    identity.extend_from_slice(lane.slug().as_bytes());
    let mut provenance = EnvelopeClaimProvenance::observed(refs, edition, lanes);
    provenance.synthetic = render.world == WorldKind::Sim;
    let claim = EnvelopeClaim {
        id: format!("source-status-{}", Digest32::blake3(&identity)),
        unit: "state".to_owned(),
        support: format!("retained-source-health:{};anchor:{}", lane.slug(), render.anchor_ref),
        as_of: render.as_of.to_owned(),
        evidence_class: EvidenceClass::Assertion { source: AssertionSource::Extraction },
        color: Color::Red, state, family: FamilyKind::World,
        calibration: calibration_tag(&CalibrationFlag::Uncalibrated).to_owned(), uu: None, absence: None,
        repr: if state == KnowledgeState::Known {
            EnvelopeClaimRepr::Category { code_class: "retained-source-health".into(), value: freshness.into() }
        } else {
            EnvelopeClaimRepr::StateOnly { state: match state {
                KnowledgeState::Stale => "stale", KnowledgeState::Conflicted => "conflicted", _ => "unknown",
            }.to_owned() }
        },
        provenance,
    };
    let row = object([
        ("lane", string(lane.slug())),
        ("registered_source", string(lane.source_slug())),
        ("domain", latest.and_then(|capture| capture.domain.as_ref()).map_or(JsonValue::Null, string)),
        ("retained_captures", string(history.map_or(0, |history| history.captures))),
        ("retained_source_ids", JsonValue::Array(history.into_iter().flat_map(|history| history.latest_by_source.keys()).map(string).collect())),
        ("availability", string(if latest.is_some() { "Retained" } else { "MissingAtAnchor" })),
        ("freshness_state", string(freshness)),
        ("release_age_state", string(age_state)),
        ("original_release_age_us", age),
        ("max_age_seconds", max_age),
        ("stale_since_us", stale_since),
        ("recorded_state", latest.map_or(JsonValue::Null, |capture| string(capture.entry.entry.lane_state.label()))),
        ("latest_artifact", latest.map_or(JsonValue::Null, |capture| string(capture.entry.entry_id))),
        ("terms_conflict_artifact", conflict.map_or(JsonValue::Null, string)),
        ("terms_history", string(if latest.is_none() { "Unknown" } else if terms_changed { "ChangedForSource" } else { "UnchangedInRetainedHistory" })),
        ("claim_ref", string(&claim.id)),
    ]);
    Ok(Item {
        lane, row, claim,
        manifest: latest.map(manifest), rights: latest.map(rights).transpose()?,
        entry: latest.map(|capture| capture.entry.entry_id), freshness,
        degraded: freshness != "Current" || terms_changed, conflict,
        text: format!("{}  {}  source={}  capture={}{}\n", lane.slug(), freshness,
            lane.source_slug(), latest.map_or_else(|| "MissingAtAnchor".into(), |capture| capture.entry.entry_id.to_string()),
            if terms_changed { "  terms changed within retained source history" } else { "" }),
    })
}

struct Frame<'a> {
    row: &'a VerbRow, parsed: &'a ParsedArgs, query: &'a Query<'a>,
    tape_demand: bool,
    world: EnvelopeWorld, anchor: EnvelopeAnchor, anchor_ref: String, world_data: Digest32,
    pin: Digest32, at: DcInstant, total: usize, captures: usize, verified_bytes: usize,
    degraded: bool, freshness: &'static str,
}

fn finish(frame: &Frame<'_>, items: &[Item], offset: usize) -> Result<Envelope, EnvelopeError> {
    let end = offset + items.len();
    let more = end < frame.total;
    let next = more.then(|| Cursor::encode(CURSOR_FAMILY, frame.pin, frame.at, end));
    let mut builder = EnvelopeBuilder::new(&frame.row.name,
        if frame.degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok },
        if frame.degraded { 4 } else { 0 })
        .world(frame.world.clone()).anchor(frame.anchor.clone())
        .list_page(ListPage::new(frame.query.limit, frame.parsed.cursor.clone(), next.clone(), more)?)
        .data_extension("sources", object([
            ("profile", string("AuthenticatedAggregateTape")),
            ("anchor_ref", string(&frame.anchor_ref)),
            ("world_data_digest", string(frame.world_data)),
            ("lane_isolation_digest", string(frame.pin)),
            ("lane_isolation_basis", string("read query binding and authenticated registered source-to-lane checks at this anchor; no lane_sink_matrix gate certificate")),
            ("observed_at", string(format_dc_instant_rfc3339(frame.at))),
            ("registered_lane_count", string(Section10Lane::ALL.len())),
            ("authenticated_captures", string(frame.captures)),
            ("verified_original_bytes", string(frame.verified_bytes)),
            ("matching_lanes", string(frame.total)),
            ("returned_lanes", string(items.len())),
            ("freshness_state", string(frame.freshness)),
            ("source_filter", frame.query.source.map_or(JsonValue::Null, string)),
            ("domain_filter", frame.query.domain.map_or(JsonValue::Null, string)),
            ("lanes", JsonValue::Array(items.iter().map(|item| item.row.clone()).collect())),
            ("source_manifests", JsonValue::Array(items.iter().filter_map(|item| item.manifest.clone()).collect())),
            ("rights", JsonValue::Array(items.iter().filter_map(|item| item.rights.clone()).collect())),
            ("freshness_basis", string("original release availability with the stricter source/manifest age bound; explicit pending and stale markers remain")),
            ("knowledge_coverage", string("every retained capture in this provisioned tape is authenticated; seven Section10Lane lanes only; latest means latest committed lane capture, not every publisher or release")),
            ("scope", string("This read covers committed aggregate Tape captures, separately from FDCARE_DEMAND_CONFIG archives. Missing means no retained capture at this anchor. Current means within the original-release age bound. Neither establishes live publisher completeness, measured truth, terms readmission or publication authority.")),
        ]));
    for item in items { builder = builder.add_claim(item.claim.clone()); }
    if let Some(next) = next {
        let mut argv = vec!["--world".to_owned(), frame.parsed.world_id.clone(), "--json".to_owned()];
        for (flag, value) in [("--source", frame.query.source), ("--domain", frame.query.domain)] {
            if let Some(value) = value { argv.extend([flag.to_owned(), value.to_owned()]); }
        }
        argv.extend(["--limit".into(), frame.query.limit.to_string(), "--cursor".into(), next]);
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("data status", argv),
            why: "inspect the next complete source rows and their evidence at the same observation time".into(),
            requires: "unchanged world, tenant, ledger anchor and filters".into(),
        });
    }
    let conflict = items.iter().find_map(|item| item.conflict);
    if let Some(entry) = conflict.or_else(|| items.iter().find_map(|item| item.entry)) {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("data rights show", vec!["--artifact".into(), entry.to_string(), "--world".into(), frame.parsed.world_id.clone(), "--json".into()]),
            why: if conflict.is_some() {
                "inspect a capture from the source whose retained terms changed".into()
            } else {
                "inspect the complete authenticated rights label and retained source dependencies".into()
            },
            requires: "the same provisioned world and source capture".into(),
        });
    } else if !items.is_empty() {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("ledger head", vec!["--cell".into(), "CELL-TAPE".into(), "--world".into(), frame.parsed.world_id.clone(), "--json".into()]),
            why: "inspect the authenticated Tape head, including a provisioned empty tape".into(),
            requires: "the same provisioned world and ledger".into(),
        });
    }
    if conflict.is_some() {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("why", vec!["260".into()]),
            why: "source terms changed within retained history; this read does not establish readmission".into(),
            requires: "independent source-terms review before new downstream use".into(),
        });
    }
    // The vintage view has no domain filter. Never expand a scoped request
    // or send a Tape selector to an operator-configured archive.
    if frame.tape_demand && frame.query.domain.is_none() {
        for item in items.iter().filter(|item| item.entry.is_some() && item.conflict.is_none()) {
            if let Some(action) = super::demand_tape_inspect::vintage_action(&frame.anchor_ref,
                frame.world_data, &frame.parsed.world_id, &frame.world, frame.at, item.lane.slug())
            {
                builder = builder.add_next_action(action);
            }
        }
    }
    builder.seal(DeterminismClass::Exact).build()
}

pub(super) fn handle(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str,
) -> CliResult {
    let mut trace = VecTraceSink::new();
    let mut result = match read(row, rest, parsed, regs, env, &mut trace) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("registered data status refusal"),
                RaiseContext::new(detail, Locator::resource("data", "status"),
                    RefusalBasis::EpistemicRule { rule: "INV-TAPE-1;INV-TIME-2;ADR-DATA-06;INV-DATA-9".into() }),
            ).expect("data status refusal is active at M0");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id), as_of,
                &refusal, Some(if code == 346 { fdcare_cmd("data status", vec!["--help".into()]) }
                    else { fdcare_cmd("why", vec![code.to_string()]) }), parsed.json_mode, None)
        }
    };
    for event in &trace.events { result.trace_event.push('\n'); result.trace_event.push_str(&event.to_jsonl()); }
    result
}

fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, trace: &mut VecTraceSink,
) -> Result<CliResult, ReadError> {
    let query = query(rest, parsed)?;
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "data status requires a bound world".into()))?;
    if bound.world().kind() == WorldKind::Real {
        return Err(ReadError(325, "Real source status reads are closed".into()));
    }
    let (mut store, cells) = read_store(env, bound.world())?;
    if !cells.contains(&CellId::Tape) { return Err(ReadError(235, "CELL-TAPE is not provisioned".into())); }
    let (anchor, available_us) = LedgerReader::new(bound.world().kind())
        .snapshot_closed_anchor_with_availability(&mut store, &cells, trace)
        .map_err(|error| ReadError(error.code(), "cannot authenticate the complete source status anchor".into()))?;
    let (now, _) = precise_clock(env)?;
    let at = query.cursor.as_ref().map_or(now, |cursor| cursor.at);
    if at > now { return Err(ReadError::usage("data status cursor observation time is in the future")); }
    if available_us.is_some_and(|upper| upper > i128::from(at.as_micros())) {
        return Err(ReadError(108, "observation time precedes committed source evidence".into()));
    }
    let tape = if anchor.hwm(CellId::Tape).is_some() {
        TapeRegistry::open_at_anchor(&mut store, bound.world().kind(), &anchor, trace)
            .map_err(|error| ReadError(error.code(), "cannot authenticate the retained source history".into()))?
    } else {
        // A successfully authenticated cut with no head for the provisioned tape
        // is empty. A failed open is never translated into missing data.
        TapeRegistry::new(bound.world().kind())
    };
    let history = history(&store, &tape, at)?;
    let anchor_ref = anchor.to_anchor_ref()
        .map_err(|error| ReadError(error.code(), "cannot bind the source status anchor".into()))?;
    let tenant = store.identity().tenant().as_str().to_owned();
    let world_data = *bound.descriptor().data_hash();
    let pin = query_pin(anchor_ref.as_digest(), world_data, &parsed.world_id, &tenant, at, query.source, query.domain);
    if query.cursor.as_ref().is_some_and(|cursor| !cursor.matches(pin)) {
        return Err(ReadError::usage("invalid data status cursor for this query and snapshot, restart without --cursor"));
    }
    let anchor_ref = anchor_ref.to_string();
    let as_of = format_dc_instant_rfc3339(at);
    let render = Render { pin, anchor_ref: &anchor_ref, world_data, world: bound.world().kind(), at, as_of: &as_of };
    let mut items = Vec::new();
    for lane in Section10Lane::ALL {
        if query.source.is_some_and(|source| source != lane.source_slug()) { continue; }
        let retained = history.lanes.get(&lane);
        let domain = retained.and_then(|lane| lane.latest.as_ref()).and_then(|capture| capture.domain.as_deref());
        if query.domain.is_some_and(|wanted| if wanted == "Unknown" { domain.is_some() } else { domain != Some(wanted) }) {
            continue;
        }
        items.push(item(lane, retained, &history, &render)?);
    }
    let total = items.len();
    let offset = query.cursor.as_ref().map_or(0, |cursor| cursor.offset);
    if offset > total { return Err(ReadError::usage("data status continuation exceeds the result list")); }
    let freshness = items.first().map_or("NoMatches", |first|
        if items.iter().all(|item| item.freshness == first.freshness) { first.freshness } else { "Mixed" });
    let frame = Frame {
        row, parsed, query: &query,
        tape_demand: env.get("FDCARE_DEMAND_CONFIG").is_none(),
        world: EnvelopeWorld { kind: bound.world().kind(), instance: bound.world().instance().as_str().to_owned(), tenant: Some(tenant) },
        anchor: EnvelopeAnchor {
            heads: anchor.0.iter().map(|(cell, seq, digest)| AnchorHead { cell: cell.canonical_id().to_owned(), seq: *seq, digest: digest.to_hex() }).collect(),
            as_of: Some(as_of), freshness: AnchorFreshness::Current,
        },
        anchor_ref, world_data, pin, at, total, captures: history.evidence.count(), verified_bytes: history.evidence.verified_bytes(),
        degraded: items.is_empty() || items.iter().any(|item| item.degraded), freshness,
    };
    let mut end = offset;
    for candidate in offset..total.min(offset.saturating_add(query.limit as usize)) {
        match finish(&frame, &items[offset..=candidate], offset) {
            Ok(_) => end = candidate + 1,
            Err(error) if error.code() == 526 && error.detail().starts_with("envelope still exceeds") => {
                if end == offset { return Err(ReadError(526, "one complete source row exceeds the envelope byte bound".into())); }
                break;
            }
            Err(error) => return Err(ReadError(error.code(), error.to_string())),
        }
    }
    let envelope = finish(&frame, &items[offset..end], offset)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let exit = envelope.exit();
    let mut text = format!("data status: {total} matching registered lanes; showing {offset}..{end}; observation {}\n", format_dc_instant_rfc3339(at));
    for item in &items[offset..end] { text.push_str(&item.text); }
    if let Some(next) = envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_ref()) {
        let _ = writeln!(text, "next cursor: {next}");
    }
    for action in envelope.next_actions() {
        if action.command.verb == "demand vintage list" {
            let _ = writeln!(text, "{}", action.command.render_display());
        }
    }
    text.push_str("Only the retained tape and its original source documents were checked. Missing, stale and pending states remain distinct; no source observations or publication authority are emitted.\n");
    Ok(CliResult {
        exit_code: exit, stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text }, stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"data_status_read\",\"anchor\":\"{}\",\"rows\":\"{}\",\"world\":\"{}\"}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest()), frame.anchor_ref, end - offset, escape_json(&parsed.world_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_terms_are_distinct_per_original_source() {
        let mut history = CaptureHistory::default();
        let first = Digest32::blake3(b"first");
        let second = Digest32::blake3(b"second");
        assert!(!history.terms_changed("7.02"));
        history.terms_by_source.entry("7.02".into()).or_default().extend([first, first]);
        history.terms_by_source.entry("7.03".into()).or_default().insert(second);
        assert!(!history.terms_changed("7.02"));
        history.terms_by_source.entry("7.02".into()).or_default().insert(second);
        assert!(history.terms_changed("7.02"));
        assert!(!history.terms_changed("7.03"));
    }

    #[test]
    fn status_cursor_is_canonical_and_pins_every_read_identity() {
        let anchor = Digest32::blake3(b"source-anchor");
        let world = Digest32::blake3(b"world-data");
        let at = DcInstant::from_secs(1000).unwrap();
        let pin = query_pin(anchor, world, "sim:W-data", "tenant", at, None, None);
        let parsed = cursor(&format!("sources1:{pin}:1000:2")).unwrap();
        assert_eq!(parsed.pin, pin);
        assert_eq!(parsed.offset, 2);
        for (new_anchor, new_world, id, tenant, time, source, domain) in [
            (world, world, "sim:W-data", "tenant", at, None, None),
            (anchor, anchor, "sim:W-data", "tenant", at, None, None),
            (anchor, world, "sim:other", "tenant", at, None, None),
            (anchor, world, "sim:W-data", "other", at, None, None),
            (anchor, world, "sim:W-data", "tenant", DcInstant::from_secs(1001).unwrap(), None, None),
            (anchor, world, "sim:W-data", "tenant", at, Some("bls-cpi-segd02"), None),
            (anchor, world, "sim:W-data", "tenant", at, None, Some("prices-labour")),
        ] {
            assert_ne!(pin, query_pin(new_anchor, new_world, id, tenant, time, source, domain));
        }
        for raw in [format!("sources1:{pin}:01000:2"), format!("sources1:{pin}:1000:02"),
            format!("sources1:{pin}:+1000:2"), format!("sources1:{pin}:1000:2:extra")]
        {
            assert!(cursor(&raw).is_err());
        }
    }
}
