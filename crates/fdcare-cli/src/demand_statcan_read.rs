//! Source-native Canadian mortality reads over authenticated retained captures.
//! Weekly cells retain their exact publisher support. No Residence/Occurrence
//! interpretation, population denominator, rate or calibrated forecast is inferred.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fdcare_claim::claim::Color;
use fdcare_claim::envelope::{Envelope, EnvelopeClaim, EnvelopeClaimProvenance, EnvelopeClaimRepr, EnvelopeError, ListPage, format_dc_instant_rfc3339};
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::rights::native_statcan::{StatCanChange, StatCanObservation, StatCanValue};
use fdcare_core::rights::FreshnessState;
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::demand::{NativeStatCanRevisionReport, NativeStatCanSnapshot};

use super::demand_statcan_source::{LoadedStatCanArchive, StatCanCaptureInputs};
use super::store_read::{ReadError, RetainedCursor as Cursor, precise_clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, EnvelopeAnchor,
    EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, escape_json, format_trace,
};

const LANE: &str = "statcan-13-10-0768";
const CURSOR_FAMILY: &str = "statcan1";
const POLICY: &[u8] = b"fdcare:statcan-demand-read:v1\0native-support;whole-history-protection;cube-end-age;explicit-unchanged-comparisons\0";

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }
fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut out = JsonObject::new();
    for (key, value) in fields { out.insert(key, value); }
    JsonValue::Object(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View { Lanes, Vintages, Counts, Revisions }

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    Cursor::parse(CURSOR_FAMILY, raw)
}

fn instant(raw: &str) -> Result<DcInstant, ReadError> {
    let invalid = || ReadError::usage("--as-of requires canonical UTC Unix seconds");
    let seconds = raw.parse::<i64>().map_err(|_| invalid())?;
    if seconds.to_string() != raw { return Err(invalid()); }
    DcInstant::from_secs(seconds).map_err(|_| invalid())
}

struct Query<'a> {
    view: View, geo: Option<&'a str>, cut: Option<DcInstant>, since: Option<&'a str>,
    limit: u32, cursor: Option<Cursor>,
}

fn query<'a>(row: &VerbRow, rest: &[String], parsed: &'a ParsedArgs) -> Result<Query<'a>, ReadError> {
    if !rest.is_empty() { return Err(ReadError::usage("native StatCan reads take no positional arguments")); }
    let view = match row.id.as_str() {
        "verb-demand-lanes" => View::Lanes,
        "verb-demand-vintage-list" => View::Vintages,
        "verb-demand-show" => View::Counts,
        "verb-demand-revisions" => View::Revisions,
        _ => return Err(ReadError::usage("unsupported native StatCan read")),
    };
    for flag in ["--source", "--geo", "--basis", "--as-of", "--lane", "--since", "--limit", "--cursor"] {
        if parsed.passed_flags.iter().filter(|value| value.as_str() == flag).count() > 1 {
            return Err(ReadError::usage("native StatCan value flags may only be supplied once"));
        }
    }
    if parsed.source.as_deref().is_some_and(|value| !matches!(value, "1.22" | "statcan-13-10-0768"))
        || parsed.forecast_arg("--lane").is_some_and(|value| value != LANE)
    {
        return Err(ReadError::usage("this archive requires source 1.22 or lane statcan-13-10-0768"));
    }
    if parsed.read_options.contains_key("--basis") {
        return Err(ReadError(101, "native StatCan captures do not declare Residence or Occurrence; inspect their original support without --basis".into()));
    }
    let geo = parsed.read_options.get("--geo").map(String::as_str);
    if geo.is_some_and(|value| value.is_empty() || value.len() > 256 || value.chars().any(char::is_control)) {
        return Err(ReadError::usage("--geo requires an exact bounded source GEO or DGUID"));
    }
    if view == View::Counts && geo.is_none() {
        return Err(ReadError::usage("native StatCan demand show requires an exact --geo GEO or DGUID"));
    }
    let since = parsed.read_options.get("--since").map(String::as_str);
    if since.is_some_and(|value| value.is_empty() || value.len() > 256 || value.chars().any(char::is_control)) {
        return Err(ReadError::usage("--since requires an exact retained native StatCan vintage"));
    }
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>().ok()
        .filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    Ok(Query { view, geo, cut: parsed.law_arg("--as-of").map(instant).transpose()?,
        since, limit, cursor: parsed.cursor.as_deref().map(cursor).transpose()? })
}

fn pin(archive: Digest32, world_data: Digest32, parsed: &ParsedArgs, tenant: Option<&str>, at: DcInstant, verb: &str) -> Digest32 {
    let mut bytes = POLICY.to_vec();
    bytes.extend_from_slice(archive.as_bytes());
    bytes.extend_from_slice(world_data.as_bytes());
    bytes.extend_from_slice(&at.as_micros().to_le_bytes());
    for value in [Some(parsed.world_id.as_str()), tenant, Some(verb), parsed.source.as_deref(),
        parsed.read_options.get("--geo").map(String::as_str),
        parsed.read_options.get("--basis").map(String::as_str), parsed.law_arg("--as-of"),
        parsed.forecast_arg("--lane"), parsed.read_options.get("--since").map(String::as_str)]
    {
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

fn protected(value: StatCanValue) -> bool {
    matches!(value, StatCanValue::Suppressed | StatCanValue::Observed(1..=9))
}

fn selected(row: &StatCanObservation, geo: Option<&str>) -> bool {
    geo.is_none_or(|geo| row.geography == geo || row.dguid == geo)
}

fn freshness(snapshot: &NativeStatCanSnapshot, at: DcInstant) -> Result<FreshnessState, ReadError> {
    let day = CivilDate::from_unix_days(at.as_micros().div_euclid(86_400_000_000))
        .map_err(|_| ReadError::usage("native StatCan observation date is out of range"))?;
    snapshot.batch().metadata.freshness(day)
        .map_err(|error| ReadError(error.code_num, "native StatCan cube clock is invalid".into()))
}

fn metadata(snapshot: &NativeStatCanSnapshot, inputs: &StatCanCaptureInputs, at: DcInstant) -> Result<JsonValue, ReadError> {
    let manifest = snapshot.manifest();
    let batch = snapshot.batch();
    let mut rights = Vec::new();
    manifest.rights.encode_canonical(&mut rights);
    Ok(object([
        ("manifest", string(snapshot.digest())), ("source_id", string("1.22")), ("lane", string(LANE)),
        ("data_vintage", string(&manifest.data_vintage)),
        ("population_vintage", manifest.pop_vintage.as_ref().map_or(JsonValue::Null, string)),
        ("population_scope", string("retained declaration; no population observations or rate denominator")),
        ("cube_start", string(batch.metadata.cube_start)), ("cube_end", string(batch.metadata.cube_end)),
        ("release_at_micros", string(batch.metadata.release_at.as_micros())),
        ("fetched_micros", string(manifest.fetched.as_micros())),
        ("freshness_state", string(freshness(snapshot, at)?.as_str())),
        ("freshness_at_capture", string(manifest.freshness.as_str())),
        ("normalized_digest", string(batch.canonical_digest())),
        ("lineage", string(inputs.lineage)),
        ("original_inputs", JsonValue::Array(inputs.inputs.into_iter().map(string).collect())),
        ("rights_digest", string(Digest32::blake3(&rights))),
        ("stored_lane", string(manifest.lane.as_str())),
        ("basis", JsonValue::Null),
        ("basis_status", string("UnavailableFromNativeSource")),
    ]))
}

enum SourceRow<'a> {
    Lane(&'a NativeStatCanSnapshot, usize),
    Vintage(&'a NativeStatCanSnapshot),
    Count(&'a NativeStatCanSnapshot, &'a StatCanObservation),
    Revision(&'a NativeStatCanSnapshot, &'a NativeStatCanSnapshot, &'a StatCanChange),
    Unchanged {
        before: &'a NativeStatCanSnapshot,
        after: &'a NativeStatCanSnapshot,
        comparison: Digest32,
        compared: usize,
        geo: Option<&'a str>,
    },
}

/// These are source-cell comparison counts, never mortality counts. A union
/// includes disappeared and published cells without treating either as zero.
#[derive(Clone, Copy, Default)]
struct ComparisonCounts {
    compared: usize,
    unchanged: usize,
    changed: usize,
}

fn comparison_counts(before: &NativeStatCanSnapshot, after: &NativeStatCanSnapshot,
    report: &NativeStatCanRevisionReport, geo: Option<&str>) -> Result<ComparisonCounts, ReadError>
{
    if geo.is_none() {
        return Ok(ComparisonCounts {
            compared: report.comparison.compared_observation_count,
            unchanged: report.comparison.unchanged_observation_count,
            changed: report.comparison.changes.len(),
        });
    }
    let keys: BTreeSet<_> = before.batch().observations().values()
        .chain(after.batch().observations().values())
        .filter(|row| selected(row, geo))
        .map(|row| (row.vector.as_str(), row.reference_date)).collect();
    let changed = report.comparison.changes.iter()
        .filter(|change| change.after().or_else(|| change.before()).is_some_and(|row| selected(row, geo)))
        .count();
    let unchanged = keys.len().checked_sub(changed)
        .ok_or_else(|| ReadError(251, "native StatCan comparison support is inconsistent".into()))?;
    Ok(ComparisonCounts { compared: keys.len(), unchanged, changed })
}

struct ComparisonTotals {
    pairs: usize,
    matching_pairs: usize,
    counts: ComparisonCounts,
    digest: Digest32,
}

impl ComparisonTotals {
    fn to_json(&self) -> JsonValue {
        object([
            ("state", string(if self.pairs == 0 { "MissingHistory" }
                else if self.matching_pairs == 0 { "NoMatchingSupport" } else { "Completed" })),
            ("pairs", string(self.pairs)), ("matching_pairs", string(self.matching_pairs)),
            ("compared_observations", string(self.counts.compared)),
            ("unchanged_observations", string(self.counts.unchanged)),
            ("changed_observations", string(self.counts.changed)),
            ("digest", string(self.digest)),
            ("scope", string("selected native vector/reference-week cells counted once per adjacent comparison; no mortality totals")),
        ])
    }
}

struct Render<'a> {
    loaded: &'a LoadedStatCanArchive, pin: Digest32, world_data: Digest32,
    at: DcInstant, as_of: &'a str, synthetic: bool, protected: bool,
}

struct Item { row: JsonValue, claims: Vec<EnvelopeClaim>, captures: Vec<Digest32>, text: String }

fn support(row: &StatCanObservation) -> JsonValue {
    object([
        ("reference_week", string(row.reference_date)), ("geography", string(&row.geography)),
        ("dguid", string(&row.dguid)), ("age_group", string(&row.age_group)), ("sex", string(&row.sex)),
        ("vector", string(&row.vector)), ("coordinate", string(&row.coordinate)), ("basis", JsonValue::Null),
    ])
}

fn claim(render: &Render<'_>, snapshots: &[&NativeStatCanSnapshot], key: &str,
    row: &StatCanObservation, number: Option<u64>, derived: bool) -> Result<EnvelopeClaim, ReadError>
{
    if number.is_some_and(|number| number > (1_u64 << 53)) {
        return Err(ReadError(723, "native StatCan count exceeds the exact envelope representation".into()));
    }
    let mut identity = POLICY.to_vec();
    identity.extend_from_slice(render.pin.as_bytes());
    let mut refs = vec![format!("archive:{}", render.loaded.archive.replay_digest()),
        format!("world-data:{}", render.world_data), format!("source-admission:{}", render.loaded.admission_registry)];
    let selector = support(row).to_canonical_json();
    identity.extend_from_slice(selector.as_bytes());
    identity.extend_from_slice(key.as_bytes());
    for snapshot in snapshots {
        identity.extend_from_slice(snapshot.digest().as_bytes());
        let inputs = render.loaded.captures.get(&snapshot.digest())
            .ok_or_else(|| ReadError(235, "authenticated native StatCan capture index is incomplete".into()))?;
        refs.extend([format!("manifest:{}", snapshot.digest()), format!("lineage:{}", inputs.lineage),
            format!("csv:{}", inputs.inputs[0]), format!("metadata:{}", inputs.inputs[1]),
            format!("terms:{}", inputs.inputs[2]), format!("source-registry:{}", inputs.inputs[3])]);
    }
    let mut provenance = EnvelopeClaimProvenance::observed(refs, None, vec![LANE.into(), "L-CORE".into()]);
    provenance.synthetic = render.synthetic;
    Ok(EnvelopeClaim {
        id: format!("statcan-{}", Digest32::blake3(&identity)),
        unit: "count".into(), support: format!("native-source-cell:{selector}"),
        as_of: render.as_of.to_owned(),
        evidence_class: if derived { EvidenceClass::Derived } else { EvidenceClass::Assertion { source: AssertionSource::Extraction } },
        color: Color::Red, state: if number.is_some() { KnowledgeState::Known } else { KnowledgeState::Unknown },
        family: FamilyKind::World, calibration: "Uncalibrated".into(), uu: None, absence: None,
        repr: number.map_or_else(|| EnvelopeClaimRepr::StateOnly { state: "unknown".into() },
            |number| EnvelopeClaimRepr::Interval {
                lo: Some(number as f64), hi: Some(number as f64), kind: "exact-recorded-count".into(),
            }),
        provenance,
    })
}

fn render(row: &SourceRow<'_>, context: &Render<'_>) -> Result<Item, ReadError> {
    match row {
        SourceRow::Lane(snapshot, captures) => Ok(Item {
            row: object([("source_id", string("1.22")), ("lane", string(LANE)), ("basis", JsonValue::Null),
                ("basis_status", string("UnavailableFromNativeSource")), ("retained_captures", string(captures)),
                ("latest_manifest", string(snapshot.digest())),
                ("freshness_state", string(freshness(snapshot, context.at)?.as_str())),
                ("numeric_protection", JsonValue::Bool(context.protected)),
                ("reference_frequency", string("Weekly")), ("release_frequency", string("MonthlyBatch"))]),
            claims: vec![], captures: vec![snapshot.digest()],
            text: format!("{LANE}: {captures} retained captures; latest {}", snapshot.digest()),
        }),
        SourceRow::Vintage(snapshot) => {
            let inputs = context.loaded.captures.get(&snapshot.digest())
                .ok_or_else(|| ReadError(235, "authenticated native StatCan capture index is incomplete".into()))?;
            Ok(Item { row: metadata(snapshot, inputs, context.at)?, claims: vec![], captures: vec![snapshot.digest()],
                text: format!("{}: manifest {}; cube end {}", snapshot.manifest().data_vintage,
                    snapshot.digest(), snapshot.batch().metadata.cube_end) })
        }
        SourceRow::Count(snapshot, source) => {
            let count = if context.protected { None } else {
                match source.value { StatCanValue::Observed(count) => Some(count), _ => None }
            };
            let claim = claim(context, &[snapshot], "recorded", source, count, false)?;
            let text = format!("{} {} {}: {} (claim={})", source.geography, source.reference_date, source.vector,
                count.map_or_else(|| format!("source_state={}; view_state={}", source.value.status(),
                    if context.protected { "Protected" } else { source.value.status() }),
                    |count| format!("recorded count={count}")), claim.id);
            Ok(Item {
                row: object([("support", support(source)), ("source_state", string(source.value.status())),
                    ("view_state", string(if context.protected { "Protected" } else { source.value.status() })),
                    ("quality", string(&source.quality)), ("symbol", string(&source.symbol)),
                    ("terminated", JsonValue::Bool(source.terminated)),
                    ("manifest", string(snapshot.digest())), ("claim_ref", string(&claim.id))]),
                claims: vec![claim], captures: vec![snapshot.digest()], text,
            })
        }
        SourceRow::Revision(before, after, change) => {
            let source = change.after().or_else(|| change.before())
                .ok_or_else(|| ReadError(251, "native StatCan revision has no retained endpoint".into()))?;
            // Derived protection may replace comparison values. Source-state
            // labels still describe the immutable original endpoints.
            let original_before = before.batch().observation(&source.vector, source.reference_date);
            let original_after = after.batch().observation(&source.vector, source.reference_date);
            let mut claims = Vec::new();
            let mut claim_refs = JsonObject::new();
            let numeric = if context.protected { None } else {
                match (change.before().map(|row| row.value), change.after().map(|row| row.value)) {
                    (Some(StatCanValue::Observed(old)), Some(StatCanValue::Observed(new))) => Some((old, new)),
                    _ => None,
                }
            };
            if let Some((old, new)) = numeric {
                for (name, value) in [("added", new.saturating_sub(old)), ("removed", old.saturating_sub(new))] {
                    let claim = claim(context, &[before, after], name, source, Some(value), true)?;
                    claim_refs.insert(name, string(&claim.id));
                    claims.push(claim);
                }
            }
            Ok(Item {
                row: object([("support", support(source)), ("from", string(before.digest())),
                    ("to", string(after.digest())), ("change", string(change.kind())),
                    ("view_state", string(if context.protected { "Protected" } else if numeric.is_some() { "DerivedNet" } else { "UnavailableNet" })),
                    ("before_state", original_before.map_or(JsonValue::Null, |row| string(row.value.status()))),
                    ("after_state", original_after.map_or(JsonValue::Null, |row| string(row.value.status()))),
                    ("before_quality", original_before.map_or(JsonValue::Null, |row| string(&row.quality))),
                    ("after_quality", original_after.map_or(JsonValue::Null, |row| string(&row.quality))),
                    ("before_symbol", original_before.map_or(JsonValue::Null, |row| string(&row.symbol))),
                    ("after_symbol", original_after.map_or(JsonValue::Null, |row| string(&row.symbol))),
                    ("claim_refs", JsonValue::Object(claim_refs)), ("cause", string("Unattributed"))]),
                claims, captures: vec![before.digest(), after.digest()],
                text: format!("{} {} {}: {}", source.geography, source.reference_date, source.vector,
                    numeric.map_or_else(|| format!("{}; {}", change.kind(), if context.protected { "Protected" } else { "UnavailableNet" }),
                        |(old, new)| format!("added={}; removed={}", new.saturating_sub(old), old.saturating_sub(new)))),
            })
        }
        SourceRow::Unchanged { before, after, comparison, compared, geo } => Ok(Item {
            row: object([
                ("from", string(before.digest())), ("to", string(after.digest())),
                ("change", string("Unchanged")),
                ("view_state", string(if context.protected { "Protected" } else { "Unchanged" })),
                ("comparison_digest", string(comparison)),
                ("geography_filter", geo.map_or(JsonValue::Null, string)),
                ("compared_observations", string(compared)),
                ("unchanged_observations", string(compared)),
                ("changed_observations", string(0)),
                ("scope", string("native source-cell comparisons; no mortality total or numeric revision is inferred")),
            ]),
            claims: vec![], captures: vec![before.digest(), after.digest()],
            text: format!("{} -> {}: {compared} native observations compared; unchanged; {}",
                before.digest(), after.digest(), if context.protected { "Protected" } else { "no changed source cells" }),
        }),
    }
}

struct Frame<'a> {
    row: &'a VerbRow, parsed: &'a ParsedArgs, query: &'a Query<'a>, render: &'a Render<'a>,
    world: EnvelopeWorld, total: usize, degraded: bool, stale: bool,
    latest: Option<Digest32>, cut: DcInstant,
    comparisons: Option<ComparisonTotals>,
}

fn finish(frame: &Frame<'_>, items: &[Item], offset: usize) -> Result<Envelope, ReadError> {
    let end = offset + items.len();
    let next = (end < frame.total).then(|| Cursor::encode(CURSOR_FAMILY, frame.render.pin, frame.render.at, end));
    let ids: BTreeSet<_> = items.iter().flat_map(|item| item.captures.iter().copied()).collect();
    let mut manifests = Vec::new();
    for id in ids {
        let snapshot = frame.render.loaded.archive.snapshot(id)
            .ok_or_else(|| ReadError(235, "native StatCan snapshot index is incomplete".into()))?;
        let inputs = frame.render.loaded.captures.get(&id)
            .ok_or_else(|| ReadError(235, "native StatCan capture index is incomplete".into()))?;
        manifests.push(metadata(snapshot, inputs, frame.render.at)?);
    }
    let mut builder = EnvelopeBuilder::new(&frame.row.name,
        if frame.degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok },
        if frame.degraded { 4 } else { 0 })
        .world(frame.world.clone())
        .anchor(EnvelopeAnchor::empty(if frame.stale { AnchorFreshness::Stale } else { AnchorFreshness::Unknown },
            Some(frame.render.as_of)))
        .list_page(ListPage::new(frame.query.limit, frame.parsed.cursor.clone(), next.clone(), end < frame.total)
            .map_err(|error| ReadError(error.code(), error.to_string()))?)
        .data_extension("demand", object([
            ("source_mode", string("pinned_archive")), ("profile", string("native_statcan")),
            ("archive_digest", string(frame.render.loaded.archive.replay_digest())),
            ("query_digest", string(frame.render.pin)), ("world_data_digest", string(frame.render.world_data)),
            ("source_admission_digest", string(frame.render.loaded.admission_registry)),
            ("verified_original_bytes", string(frame.render.loaded.verified_bytes)),
            ("observed_at", string(frame.render.as_of)),
            ("cutoff", string(format_dc_instant_rfc3339(frame.cut))),
            ("latest_manifest", frame.latest.map_or(JsonValue::Null, string)),
            ("matching_rows", string(frame.total)), ("returned_rows", string(items.len())),
            ("comparisons", frame.comparisons.as_ref().map_or(JsonValue::Null, ComparisonTotals::to_json)),
            ("numeric_protection", JsonValue::Bool(frame.render.protected)),
            ("protection_basis", string("any confidential source cell or program-protected observed count of 1..9 in the complete retained lane; no overlap graph is established")),
            ("freshness_state", string(if frame.stale { "Stale" } else if frame.latest.is_none() { "Missing" } else { "Unknown" })),
            ("rows", JsonValue::Array(items.iter().map(|item| item.row.clone()).collect())),
            ("source_manifests", JsonValue::Array(manifests)),
            ("basis", JsonValue::Null), ("basis_status", string("UnavailableFromNativeSource")),
            ("scope", string("Retained source-native weekly cells only, with exact GEO/DGUID, age, sex, vector and coordinate. Cube-end age is distinct from capture time. No population denominator, Residence/Occurrence conversion, rate, live completeness, calibrated nowcast or publication authority is established.")),
        ]))
        .data_extension("reliability", object([
            ("state", string("Unavailable")),
            ("reason", string("native StatCan inputs preserve source states but establish no population denominator, rate or complete source-edition reliability assessment")),
        ]));
    for item in items { for claim in &item.claims { builder = builder.add_claim(claim.clone()); } }
    if let Some(next) = next {
        let mut argv = vec!["--world".to_owned(), frame.parsed.world_id.clone(), "--json".to_owned()];
        for (flag, value) in [("--source", frame.parsed.source.as_deref()), ("--geo", frame.query.geo),
            ("--lane", frame.parsed.forecast_arg("--lane")), ("--since", frame.query.since),
            ("--as-of", frame.parsed.law_arg("--as-of"))]
        {
            if let Some(value) = value { argv.extend([flag.to_owned(), value.to_owned()]); }
        }
        argv.extend(["--limit".into(), frame.query.limit.to_string(), "--cursor".into(), next]);
        builder = builder.add_next_action(NextAction { command: fdcare_cmd(&frame.row.name, argv),
            why: "read the next complete source rows at the same retained archive and observation time".into(),
            requires: "unchanged configured archive, world, tenant and query".into() });
    }
    if frame.query.view == View::Vintages
        && let Some(pin) = items.first().and_then(|item| item.captures.first())
    {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("data rights show", vec!["--artifact".into(), format!("native:{pin}"),
                "--world".into(), frame.parsed.world_id.clone(), "--json".into()]),
            why: "inspect the first displayed native capture's authenticated rights and complete input lineage".into(),
            requires: "unchanged native archive configuration, world and tenant".into(),
        });
    }
    builder.seal(DeterminismClass::Exact).build()
        .map_err(|error: EnvelopeError| ReadError(error.code(), error.to_string()))
}

pub(super) fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries, env: &CliEnv,
    config: super::demand_source::Configuration,
) -> Result<CliResult, ReadError> {
    let query = query(row, rest, parsed)?;
    let bound = parsed.bound_world.as_ref().ok_or_else(|| ReadError(345, "native StatCan reads require a bound world".into()))?;
    if bound.world().kind() == WorldKind::Real { return Err(ReadError(325, "Real reads are closed".into())); }
    let tenant = env.get("FDCARE_TENANT").map(TenantId::mint).transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?
        .map(|tenant| tenant.as_str().to_owned());
    let (now, _) = precise_clock(env)?;
    let at = query.cursor.as_ref().map_or(now, |cursor| cursor.at);
    let cut = query.cut.unwrap_or(at);
    if at > now || cut > at { return Err(ReadError::usage("observation time and --as-of cannot be in the future")); }
    let loaded = super::demand_statcan_source::load(config, at)?;
    let world_data = *bound.descriptor().data_hash();
    let pin = pin(loaded.archive.replay_digest(), world_data, parsed, tenant.as_deref(), at, &row.id);
    if query.cursor.as_ref().is_some_and(|cursor| !cursor.matches(pin)) {
        return Err(ReadError::usage("native StatCan cursor belongs to a different verb, archive, world, tenant, filter or time"));
    }
    let all = loaded.archive.manifest_index().into_iter().map(|digest| loaded.archive.snapshot(digest)
        .ok_or_else(|| ReadError(235, "native StatCan snapshot index is incomplete".into())))
        .collect::<Result<Vec<_>, _>>()?;
    let protected = all.iter().any(|snapshot| snapshot.batch().observations().values().any(|row| protected(row.value)));
    let mut eligible = all.iter().copied().filter(|snapshot| snapshot.manifest().fetched <= cut
        && snapshot.batch().metadata.release_at <= cut).collect::<Vec<_>>();
    eligible.sort_by_key(|snapshot| (snapshot.batch().metadata.release_at, snapshot.manifest().fetched, snapshot.digest()));
    let latest = eligible.last().copied();
    let since = query.since.map(|wanted| eligible.iter().position(|snapshot| snapshot.manifest().data_vintage == wanted)
        .ok_or_else(|| ReadError::usage("--since does not identify a retained native StatCan vintage"))).transpose()?.unwrap_or(0);
    let as_of = format_dc_instant_rfc3339(at);
    let render_context = Render { loaded: &loaded, pin, world_data, at, as_of: &as_of,
        synthetic: bound.world().kind() == WorldKind::Sim, protected };
    let mut rows = Vec::new();
    let mut reports = Vec::new();
    let mut comparison_stale = false;
    let mut comparison_totals = None;
    if query.view == View::Revisions {
        let mut totals = ComparisonTotals {
            pairs: 0, matching_pairs: 0, counts: ComparisonCounts::default(),
            digest: Digest32::from_bytes([0; 32]),
        };
        let mut comparison_identity = b"fdcare:statcan-selected-comparisons:v1\0".to_vec();
        // Source comparison identity does not change merely because its age
        // changes. Observation time remains bound by the separate query pin.
        match query.geo {
            Some(geo) => {
                comparison_identity.push(1);
                comparison_identity.extend_from_slice(&(geo.len() as u64).to_le_bytes());
                comparison_identity.extend_from_slice(geo.as_bytes());
            }
            None => comparison_identity.push(0),
        }
        for pair in eligible.windows(2).skip(since) {
            let report = loaded.archive.revisions(pair[0].digest(), pair[1].digest())
                .map_err(|error| ReadError(error.code(), error.to_string()))?;
            // Freshness belongs to the authenticated comparison, including
            // unchanged releases and captures with no matching display rows.
            let before_stale = freshness(pair[0], at)?.is_stale();
            let after_stale = freshness(pair[1], at)?.is_stale();
            comparison_stale |= before_stale || after_stale;
            let counts = comparison_counts(pair[0], pair[1], &report, query.geo)?;
            totals.pairs += 1;
            totals.matching_pairs += usize::from(counts.compared != 0);
            totals.counts.compared += counts.compared;
            totals.counts.unchanged += counts.unchanged;
            totals.counts.changed += counts.changed;
            comparison_identity.extend_from_slice(report.digest().as_bytes());
            for count in [counts.compared, counts.unchanged, counts.changed] {
                comparison_identity.extend_from_slice(&(count as u64).to_le_bytes());
            }
            reports.push((pair[0], pair[1], report, counts));
        }
        totals.digest = Digest32::blake3(&comparison_identity);
        comparison_totals = Some(totals);
    }
    match query.view {
        View::Lanes => { if let Some(snapshot) = latest { rows.push(SourceRow::Lane(snapshot, all.len())); } }
        View::Vintages => rows.extend(eligible.iter().map(|snapshot| SourceRow::Vintage(snapshot))),
        View::Counts => {
            if let Some(snapshot) = latest {
                rows.extend(snapshot.batch().observations().values().filter(|row| selected(row, query.geo))
                    .map(|row| SourceRow::Count(snapshot, row)));
            }
        }
        View::Revisions => {
            for (before, after, report, counts) in &reports {
                if counts.compared != 0 && counts.changed == 0 {
                    // A complete unchanged comparison is a paginated row, so
                    // its two original manifests remain bounded and reviewable.
                    rows.push(SourceRow::Unchanged { before, after, comparison: report.digest(),
                        compared: counts.compared, geo: query.geo });
                } else {
                    rows.extend(report.comparison.changes.iter()
                        .filter(|change| change.after().or_else(|| change.before()).is_some_and(|row| selected(row, query.geo)))
                        .map(|change| SourceRow::Revision(before, after, change)));
                }
            }
        }
    }
    let stale = rows.iter().try_fold(comparison_stale, |stale, row| {
        let row_stale = match row {
            SourceRow::Lane(snapshot, _) | SourceRow::Vintage(snapshot) | SourceRow::Count(snapshot, _) => freshness(snapshot, at)?.is_stale(),
            SourceRow::Revision(before, after, _) => freshness(before, at)?.is_stale() || freshness(after, at)?.is_stale(),
            SourceRow::Unchanged { before, after, .. } => freshness(before, at)?.is_stale() || freshness(after, at)?.is_stale(),
        };
        Ok::<_, ReadError>(stale || row_stale)
    })?;
    let unavailable = rows.iter().any(|row| match row {
        SourceRow::Count(_, row) => !matches!(row.value, StatCanValue::Observed(_)),
        _ => false,
    });
    let offset = query.cursor.as_ref().map_or(0, |cursor| cursor.offset);
    if offset > rows.len() { return Err(ReadError::usage("native StatCan cursor exceeds the result list")); }
    let frame = Frame { row, parsed, query: &query, render: &render_context,
        world: EnvelopeWorld { kind: bound.world().kind(), instance: bound.world().instance().as_str().to_owned(), tenant },
        total: rows.len(), degraded: stale || protected || unavailable || rows.is_empty(), stale,
        latest: latest.map(NativeStatCanSnapshot::digest), cut, comparisons: comparison_totals };
    let mut items = Vec::new();
    for row in rows.iter().skip(offset).take(query.limit as usize) {
        items.push(render(row, &render_context)?);
        if let Err(error) = finish(&frame, &items, offset) {
            if error.0 == 526 && error.1.contains("envelope still exceeds") {
                items.pop();
                if items.is_empty() { return Err(ReadError(526, "one complete native StatCan row exceeds the envelope byte limit".into())); }
                break;
            }
            return Err(error);
        }
    }
    let envelope = finish(&frame, &items, offset)?;
    let exit = envelope.exit();
    let mut text = format!("{}: native StatCan; {} matching rows; showing {}..{}\n", row.name, rows.len(), offset, offset + items.len());
    for item in &items {
        let _ = writeln!(text, "{}\n{}", item.text, item.row.to_canonical_json());
    }
    if let Some(next) = envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_ref()) {
        let _ = writeln!(text, "next cursor: {next}");
    }
    text.push_str("Counts and changes use retained source support; basis and population denominators are unavailable.\n");
    Ok(CliResult {
        exit_code: exit, stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"native_statcan_demand_read\",\"archive\":\"{}\",\"rows\":\"{}\",\"world\":\"{}\"}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest()),
            loaded.archive.replay_digest(), items.len(), escape_json(&parsed.world_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_cursor_is_canonical_and_protected_counts_are_not_source_intervals() {
        let pin = Digest32::blake3(b"native-statcan-query");
        assert_eq!(cursor(&format!("statcan1:{pin}:1000:4")).unwrap().offset, 4);
        assert!(!cursor(&format!("statcan1:{pin}:1000:4")).unwrap().matches(pin));
        let at = DcInstant::from_micros(1_000_000_123);
        let page = cursor(&Cursor::encode(CURSOR_FAMILY, pin, at, 4)).unwrap();
        assert_eq!(page.at, at);
        assert!(page.matches(pin));
        for raw in [format!("statcan1:{pin}:01000:4"), format!("statcan1:{pin}:1000:04"),
            format!("statcan1:{pin}:1000:4:extra")] { assert!(cursor(&raw).is_err()); }
        assert!(protected(StatCanValue::Suppressed));
        assert!(protected(StatCanValue::Observed(1)));
        assert!(protected(StatCanValue::Observed(9)));
        assert!(!protected(StatCanValue::Observed(0)));
        assert!(!protected(StatCanValue::Observed(10)));
        assert!(!protected(StatCanValue::RoundedZero));
    }
}
