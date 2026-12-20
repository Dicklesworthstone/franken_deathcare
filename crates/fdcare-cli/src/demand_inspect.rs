//! M0 discovery and count inspection over the same authenticated mortality
//! archives used by revisions. Every configured capture contributes to disclosure
//! protection before source, geography, historical-cut or pagination filters.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{EnvelopeClaim, EnvelopeClaimProvenance, ListPage, format_dc_instant_rfc3339};
use fdcare_claim::lift::epistemic::{AssertionSource, EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::count::CountCell;
use fdcare_core::ids::{TenantId, WorldKind};
use fdcare_core::rights::native_wonder::{SourceCount, WonderBasis};
use fdcare_core::rights::vintage::valid_identifier;
use fdcare_core::time::DcInstant;
use fdcare_world::demand::{
    DemandArchive, DemandCount, DemandSeries, DemandSnapshot, DemandSource,
    NativeCellKey, NativeWonderSnapshot,
};

use super::demand_native_source::{LoadedNativeArchive, NativeCaptureInputs};
use super::demand_source::DemandReadProfile;
use super::store_read::{ReadError, RetainedCursor as Cursor, precise_clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject,
    JsonValue, Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis,
    RefusalCode, VerbRow, build_refusal_cli_result, escape_json, format_trace,
};

const PAGE_BYTES: usize = 16 * 1024;
const CURSOR_FAMILY: &str = "inspect1";
const SOURCES: [DemandSource; 2] = [
    DemandSource::WonderProvisionalResidence,
    DemandSource::WonderProvisionalOccurrence,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum View { Lanes, Vintages, Counts }

struct Filter<'a> {
    source: Option<DemandSource>,
    geo: Option<&'a str>,
    cut: Option<DcInstant>,
}

fn basis(source: DemandSource) -> &'static str {
    match source {
        DemandSource::WonderProvisionalResidence => "Residence",
        DemandSource::WonderProvisionalOccurrence => "Occurrence",
    }
}

fn source(raw: &str) -> Result<Option<DemandSource>, ReadError> {
    match raw {
        "1.02" => Ok(None),
        "wonder-provisional-residence" => Ok(Some(SOURCES[0])),
        "wonder-provisional-occurrence" => Ok(Some(SOURCES[1])),
        _ => Err(ReadError::usage("--source requires 1.02 or an exact provisional WONDER residence/occurrence lane")),
    }
}

fn instant(raw: &str) -> Result<DcInstant, ReadError> {
    let invalid = || ReadError::usage("--as-of requires canonical UTC Unix seconds");
    let seconds = raw.parse::<i64>().map_err(|_| invalid())?;
    if seconds.to_string() != raw { return Err(invalid()); }
    DcInstant::from_secs(seconds).map_err(|_| invalid())
}

fn filter(parsed: &ParsedArgs, view: View) -> Result<Filter<'_>, ReadError> {
    let mut source = parsed.source.as_deref().map(source).transpose()?.flatten();
    let geo = parsed.read_options.get("--geo").map(String::as_str);
    if geo.is_some_and(|value| !valid_identifier(value)) {
        return Err(ReadError::usage("--geo requires an exact bounded source geography identifier"));
    }
    if view == View::Counts {
        if geo.is_none() { return Err(ReadError::usage("demand show requires --geo and --basis")); }
        let requested = match parsed.read_options.get("--basis").map(String::as_str) {
            Some("Residence" | "residence") => SOURCES[0],
            Some("Occurrence" | "occurrence") => SOURCES[1],
            _ => return Err(ReadError::usage("--basis requires Residence or Occurrence; bases are never combined")),
        };
        if source.is_some_and(|source| source != requested) {
            return Err(ReadError(101, "source lane and requested count basis disagree".into()));
        }
        source = Some(requested);
    }
    let cut = parsed.law_arg("--as-of").map(instant).transpose()?;
    Ok(Filter { source, geo, cut })
}

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    Cursor::parse(CURSOR_FAMILY, raw)
}

fn query_pin(
    archive: Digest32, world_data: Digest32, world: &str, tenant: Option<&str>,
    verb: &str, observed: DcInstant, parsed: &ParsedArgs,
) -> Digest32 {
    let mut bytes = b"fdcare:demand-inspect:v1\0whole-retained-lane-protection;recorded-counts\0".to_vec();
    bytes.extend_from_slice(archive.as_bytes());
    bytes.extend_from_slice(world_data.as_bytes());
    bytes.extend_from_slice(&observed.as_micros().to_le_bytes());
    for value in [Some(world), tenant, Some(verb), parsed.source.as_deref(),
        parsed.read_options.get("--geo").map(String::as_str),
        parsed.read_options.get("--basis").map(String::as_str), parsed.law_arg("--as-of")]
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

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (key, field) in fields { value.insert(key, field); }
    JsonValue::Object(value)
}

enum Archive { Aggregate(DemandArchive), Native(Box<LoadedNativeArchive>) }

#[derive(Clone, Copy)]
enum Snapshot<'a> {
    Aggregate(&'a DemandSnapshot),
    Native(&'a NativeWonderSnapshot, &'a NativeCaptureInputs),
}

impl Archive {
    fn digest(&self) -> Digest32 {
        match self {
            Self::Aggregate(archive) => archive.replay_digest(),
            Self::Native(loaded) => loaded.archive.replay_digest(),
        }
    }

    fn snapshots(&self) -> Result<Vec<Snapshot<'_>>, ReadError> {
        let absent = || ReadError(235, "authenticated demand archive index is incomplete".into());
        match self {
            Self::Aggregate(archive) => archive.manifest_index().into_iter().map(|pin| {
                archive.snapshot(pin).map(Snapshot::Aggregate).ok_or_else(absent)
            }).collect(),
            Self::Native(loaded) => loaded.archive.manifest_index().into_iter().map(|pin| {
                Ok(Snapshot::Native(loaded.archive.snapshot(pin).ok_or_else(absent)?,
                    loaded.captures.get(&pin).ok_or_else(absent)?))
            }).collect(),
        }
    }

    fn profile(&self) -> &'static str {
        match self { Self::Aggregate(_) => "aggregate", Self::Native(_) => "native_wonder" }
    }
}

impl Snapshot<'_> {
    fn source(self) -> DemandSource {
        match self {
            Self::Aggregate(snapshot) => snapshot.source(),
            Self::Native(snapshot, _) => match snapshot.metadata().basis {
                WonderBasis::Residence => SOURCES[0], WonderBasis::Occurrence => SOURCES[1],
            },
        }
    }

    fn digest(self) -> Digest32 {
        match self { Self::Aggregate(s) => s.digest(), Self::Native(s, _) => s.digest() }
    }

    fn fetched(self) -> DcInstant {
        match self { Self::Aggregate(s) => s.manifest().fetched, Self::Native(s, _) => s.manifest().fetched }
    }

    fn available(self, cut: DcInstant) -> bool {
        self.fetched() <= cut && match self {
            Self::Aggregate(s) => s.manifest().release_available_lo <= cut,
            Self::Native(_, _) => true,
        }
    }

    fn order(self) -> (DemandSource, i64, Digest32) {
        // Aggregate vintage strings are opaque. Native vintages are typed civil
        // dates; neither profile orders by file names or recapture time.
        let order = match self {
            Self::Aggregate(s) => s.manifest().release_available_lo.as_micros(),
            Self::Native(s, _) => s.metadata().data_vintage.to_unix_days(),
        };
        (self.source(), order, self.digest())
    }

    fn protected(self) -> bool {
        match self {
            Self::Aggregate(s) => s.cells().values().any(|value|
                matches!(value, DemandCount::Count(CountCell::Suppressed { .. }))),
            Self::Native(s, _) => s.rows().iter().any(|row|
                matches!(row.deaths, SourceCount::Count(CountCell::Suppressed { .. }) | SourceCount::Withheld)),
        }
    }

    fn stale(self, at: DcInstant) -> bool {
        match self {
            Self::Aggregate(s) => s.manifest().freshness.is_stale()
                || i128::from(at.as_micros()) - i128::from(s.manifest().release_available_lo.as_micros())
                    > i128::from(s.manifest().max_age_seconds) * 1_000_000,
            Self::Native(s, _) => s.manifest().freshness.is_stale(),
        }
    }

    fn vintage(self) -> String {
        match self {
            Self::Aggregate(s) => s.manifest().data_vintage.clone(),
            Self::Native(s, _) => s.metadata().data_vintage.to_string(),
        }
    }

    fn metadata(self, at: DcInstant) -> JsonValue {
        let (edition, population, release, content, terms, rights, freshness) = match self {
            Self::Aggregate(s) => {
                let m = s.manifest();
                (m.edition.clone(), m.pop_vintage.clone(), Some(m.release_available_lo),
                    m.content_digest, m.terms_digest, &m.rights, m.freshness)
            }
            Self::Native(s, inputs) => {
                let m = s.manifest();
                (Some(s.metadata().edition.clone()), Some(s.metadata().population_vintage.clone()),
                    None, m.cas_blake3, inputs.inputs[3], &m.rights, m.freshness)
            }
        };
        let mut encoded = Vec::new();
        rights.encode_canonical(&mut encoded);
        let native = match self {
            Self::Aggregate(_) => JsonValue::Null,
            Self::Native(s, inputs) => object([
                ("normalized_digest", string(s.normalized_digest())),
                ("lineage_digest", string(inputs.lineage)),
                ("county_catalog_sha256", string(s.metadata().county_catalog_sha256)),
                ("inputs", JsonValue::Array(["NativeTsv", "InterpretationSidecar", "CountyCatalog", "Terms", "CapturedSourceRegistry"]
                    .into_iter().zip(inputs.inputs).map(|(role, digest)|
                        object([("role", string(role)), ("digest", string(digest))])).collect())),
            ]),
        };
        object([
            ("source", string("1.02")), ("lane", string(self.source().lane())),
            ("basis", string(basis(self.source()))), ("manifest", string(self.digest())),
            ("vintage", string(self.vintage())),
            ("edition", edition.map_or(JsonValue::Null, string)),
            ("population_vintage", population.map_or(JsonValue::Null, string)),
            ("fetched_micros", string(self.fetched().as_micros())),
            ("release_available_lower_micros", release.map_or(JsonValue::Null, |t| string(t.as_micros()))),
            ("content_digest", string(content)), ("terms_digest", string(terms)),
            ("rights_digest", string(Digest32::blake3(&encoded))),
            ("freshness_at_capture", string(freshness.as_str())),
            ("freshness_at_read", string(if self.stale(at) { "Stale" } else { "Unknown" })),
            ("native", native),
        ])
    }

    fn evidence(self, archive: Digest32) -> (Vec<String>, Option<String>, Vec<String>) {
        let mut refs = vec![format!("archive:{archive}"), format!("manifest:{}", self.digest())];
        let (edition, licence_lane) = match self {
            Self::Aggregate(s) => {
                let m = s.manifest();
                refs.extend([format!("content:{}", m.content_digest), format!("terms:{}", m.terms_digest)]);
                (m.edition.clone(), m.lane.as_str())
            }
            Self::Native(s, inputs) => {
                refs.push(format!("lineage:{}", inputs.lineage));
                refs.extend(inputs.inputs.iter().map(|digest| format!("source-input:{digest}")));
                (Some(s.metadata().edition.clone()), s.manifest().lane.as_str())
            }
        };
        (refs, edition, vec![self.source().lane().to_owned(), licence_lane.to_owned()])
    }
}

struct Page {
    rows: Vec<JsonValue>, claims: Vec<EnvelopeClaim>, text: String,
    matching: usize, bytes: usize, full: bool, degraded: bool, offset: usize, limit: usize,
}

impl Page {
    fn new(offset: usize, limit: usize) -> Self {
        Self { rows: Vec::new(), claims: Vec::new(), text: String::new(), matching: 0,
            bytes: 0, full: false, degraded: false, offset, limit }
    }

    fn push(&mut self, row: JsonValue, claims: Vec<EnvelopeClaim>, line: String) -> Result<(), ReadError>
    {
        let index = self.matching;
        self.matching += 1;
        if index < self.offset || self.full { return Ok(()); }
        let bytes = row.to_canonical_json().len() + 1 + claims.iter()
            .map(|claim| claim.to_json_value().to_canonical_json().len() + 1).sum::<usize>();
        if bytes > PAGE_BYTES { return Err(ReadError(526, "one demand row exceeds the bounded envelope page size".into())); }
        if self.rows.len() == self.limit || self.bytes + bytes > PAGE_BYTES {
            self.full = true;
            return Ok(());
        }
        self.bytes += bytes;
        self.rows.push(row);
        self.claims.extend(claims);
        self.text.push_str(&line);
        Ok(())
    }
}

struct Render<'a> { archive: Digest32, query: Digest32, as_of: &'a str, synthetic: bool }

fn count_claim(snapshot: Snapshot<'_>, selector: Digest32, count: u64, render: &Render<'_>)
    -> Result<EnvelopeClaim, ReadError>
{
    if (1..=9).contains(&count) {
        return Err(ReadError(255, "protected count cannot be rendered as an exact value".into()));
    }
    if count > (1_u64 << 53) {
        return Err(ReadError(723, "recorded count exceeds the exact envelope representation".into()));
    }
    let mut id = b"fdcare:retained-demand-count:v1\0".to_vec();
    for digest in [render.query, snapshot.digest(), selector] { id.extend_from_slice(digest.as_bytes()); }
    let (evidence, edition, lanes) = snapshot.evidence(render.archive);
    let mut provenance = EnvelopeClaimProvenance::observed(evidence, edition, lanes);
    provenance.synthetic = render.synthetic;
    // Authentication establishes the retained bytes, not publisher attestation,
    // QA/QC or measured physical truth. Do not promote an imported assertion.
    EnvelopeClaim::new_interval(
        format!("demand-count-{}", Digest32::blake3(&id)), "count:deaths",
        format!("recorded-source-selector:{selector}"), render.as_of,
        EvidenceClass::Assertion { source: AssertionSource::Extraction }, Color::Red,
        KnowledgeState::Known, FamilyKind::World, CalibrationFlag::Uncalibrated,
        None, None, Some(count as f64), Some(count as f64), "Enclosure", provenance,
    ).map_err(|error| ReadError(error.code(), "cannot represent recorded demand as a typed claim".into()))
}

fn count_state(count: CountCell) -> (&'static str, Option<u64>) {
    match count {
        CountCell::Observed(value) => ("Observed", Some(value)),
        CountCell::Suppressed { .. } => ("Suppressed", None),
        CountCell::MissingShutdown => ("MissingShutdown", None),
    }
}

struct RecordedCell { selector: Digest32, support: JsonValue, state: &'static str, count: Option<u64> }

fn append_count(
    page: &mut Page, snapshot: Snapshot<'_>, cell: RecordedCell,
    protected: bool, render: &Render<'_>,
) -> Result<(), ReadError> {
    let RecordedCell { selector, support, state, count } = cell;
    let (state, count) = if protected && count.is_some() { ("Protected", None) } else { (state, count) };
    page.degraded |= count.is_none();
    let claims = count.map(|number| count_claim(snapshot, selector, number, render)).transpose()?
        .into_iter().collect::<Vec<_>>();
    let claim_ref = claims.first().map_or(JsonValue::Null, |claim| string(&claim.id));
    let line = format!("{} {} selector {selector}: {state}{}\n", snapshot.source().lane(), snapshot.vintage(),
        count.map_or_else(String::new, |count| format!("; recorded deaths={count}")));
    page.push(object([
        ("selector_digest", string(selector)), ("support", support),
        ("manifest", string(snapshot.digest())), ("vintage", string(snapshot.vintage())),
        ("lane", string(snapshot.source().lane())), ("basis", string(basis(snapshot.source()))),
        ("state", string(state)), ("claim_ref", claim_ref),
    ]), claims, line)
}

fn counts(
    page: &mut Page, snapshot: Snapshot<'_>, geo: &str, protected: bool,
    render: &Render<'_>,
) -> Result<(), ReadError> {
    match snapshot {
        Snapshot::Aggregate(s) => {
            let population = s.manifest().pop_vintage.as_ref()
                .ok_or_else(|| ReadError(726, "demand snapshot lacks its population vintage".into()))?;
            for (key, value) in s.cells().iter().filter(|(key, _)| key.region == geo) {
                let series = DemandSeries { source: s.source(), population_vintage: population.clone(), key: key.clone() };
                let (state, count) = match value {
                    DemandCount::Count(count) => count_state(*count),
                    DemandCount::Withdrawn => ("Withdrawn", None),
                    DemandCount::SourceGone => ("SourceGone", None),
                };
                let support = object([
                    ("question", string(&key.question)), ("slot", string(&key.slot)),
                    ("measurand", string(&key.measurand)), ("region", string(&key.region)),
                    ("horizon_days", string(key.horizon_days)), ("population_vintage", string(population)),
                    ("edition", s.manifest().edition.as_ref().map_or(JsonValue::Null, string)),
                ]);
                append_count(page, snapshot, RecordedCell { selector: series.digest(), support, state, count }, protected, render)?;
            }
        }
        Snapshot::Native(s, _) => {
            if geo.len() != 5 || !geo.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(ReadError::usage("native --geo requires an exact five-digit county FIPS code"));
            }
            for row in s.rows().iter().filter(|row| row.county_fips == geo) {
                let series = s.series(NativeCellKey { county_fips: row.county_fips.clone(), month: row.month.clone() })
                    .map_err(|error| ReadError(error.code(), error.to_string()))?;
                let (state, count) = match row.deaths {
                    SourceCount::Count(count) => count_state(count),
                    SourceCount::Missing => ("Missing", None),
                    SourceCount::NotApplicable => ("NotApplicable", None),
                    SourceCount::Withheld => ("Withheld", None),
                };
                let support = object([
                    ("county_fips", string(&row.county_fips)), ("month", string(&row.month)),
                    ("query_support_digest", string(series.query_support)),
                    ("county_catalog_sha256", string(series.county_catalog_sha256)),
                    ("population_vintage", string(&series.population_vintage)),
                    ("edition", string(&series.edition)),
                ]);
                append_count(page, snapshot, RecordedCell { selector: series.digest(), support, state, count }, protected, render)?;
            }
        }
    }
    Ok(())
}

// These three selectors are stored separately from the maps that reject
// duplicates during parsing. Check them before choosing any storage path.
fn repeated_selector(parsed: &ParsedArgs) -> Option<&'static str> {
    ["--source", "--limit", "--cursor"]
        .into_iter()
        .find(|flag| {
            parsed
                .passed_flags
                .iter()
                .filter(|v| v.as_str() == *flag)
                .count()
                > 1
        })
}

pub(super) fn handle(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str,
) -> CliResult {
    if let Some(flag) = repeated_selector(parsed) {
        return super::refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            &format!("supply {flag} only once"),
            Some(fdcare_cmd(&row.name, vec!["--help".into()])),
            "supply each demand selector once",
            parsed.json_mode,
        );
    }
    if row.id == "verb-demand-revisions" {
        return super::demand_read::handle(row, rest, parsed, regs, env, as_of);
    }
    if env.get("FDCARE_DEMAND_CONFIG").is_none() {
        return super::demand_tape_inspect::handle(row, rest, parsed, regs, env, as_of);
    }
    match read(row, rest, parsed, regs, env) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("registered demand inspection refusal"),
                RaiseContext::new(detail, Locator::resource("demand", &row.name),
                    RefusalBasis::EpistemicRule { rule: "INV-DEMAND-1-2-4".into() }),
            ).expect("demand inspection refusal active at M0");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id), as_of,
                &refusal, Some(if code == 346 { fdcare_cmd(&row.name, vec!["--help".into()]) }
                    else { fdcare_cmd("why", vec![code.to_string()]) }), parsed.json_mode, None)
        }
    }
}

fn read(row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv) -> Result<CliResult, ReadError>
{
    if !rest.is_empty() { return Err(ReadError::usage("demand inspection takes no positional arguments")); }
    let config = super::demand_source::select(env, &parsed.world_id)?;
    if config.profile() == DemandReadProfile::NativeStatCan {
        return super::demand_statcan_read::read(row, rest, parsed, regs, env, config);
    }
    let view = match row.id.as_str() {
        "verb-demand-lanes" => View::Lanes,
        "verb-demand-vintage-list" => View::Vintages,
        "verb-demand-show" => View::Counts,
        _ => return Err(ReadError::usage("unknown demand inspection verb")),
    };
    let filter = filter(parsed, view)?;
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>().ok()
        .filter(|value| (1..=1000).contains(value))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let continuation = parsed.cursor.as_deref().map(cursor).transpose()?;
    let (now, _) = precise_clock(env)?;
    let observed = continuation.as_ref().map_or(now, |cursor| cursor.at);
    let cut = filter.cut.unwrap_or(observed);
    if observed > now || cut > observed {
        return Err(ReadError::usage("demand observation and --as-of must not be in the future"));
    }
    let as_of = format_dc_instant_rfc3339(cut);
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "demand inspection requires a bound world".into()))?;
    let tenant = env.get("FDCARE_TENANT").map(TenantId::mint).transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?
        .map(|tenant| tenant.as_str().to_owned());
    let world_data = *bound.descriptor().data_hash();
    // Authenticate the complete history at observation time, not at the display
    // cutoff. Later retained protection may hide an old value but never supply one.
    let archive = if config.profile() == DemandReadProfile::NativeWonder {
        Archive::Native(Box::new(super::demand_native_source::load(config, observed)?))
    } else {
        Archive::Aggregate(super::demand_source::load(config, observed)?)
    };
    if matches!(&archive, Archive::Native(_)) && filter.geo.is_some_and(|geo|
        geo.len() != 5 || !geo.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(ReadError::usage("native --geo requires an exact five-digit county FIPS code"));
    }
    let digest = archive.digest();
    let pin = query_pin(digest, world_data, &parsed.world_id, tenant.as_deref(), &row.id, observed, parsed);
    if continuation.as_ref().is_some_and(|cursor| !cursor.matches(pin)) {
        return Err(ReadError::usage("demand cursor belongs to a different verb, query, world, tenant or archive"));
    }
    let offset = continuation.as_ref().map_or(0, |cursor| cursor.offset);
    let all = archive.snapshots()?;
    let protected: BTreeSet<_> = all.iter().filter(|snapshot| snapshot.protected()).map(|snapshot| snapshot.source()).collect();
    let mut selected: Vec<_> = all.iter().copied().filter(|snapshot|
        snapshot.available(cut) && filter.source.is_none_or(|source| snapshot.source() == source)).collect();
    selected.sort_by_key(|snapshot| snapshot.order());
    let render = Render { archive: digest, query: pin, as_of: &as_of, synthetic: bound.world().kind() == WorldKind::Sim };
    let mut page = Page::new(offset, limit as usize);
    // An empty vintage selection has no row on which to discover staleness.
    // Its Missing state must still reach callers that only inspect the exit.
    page.degraded = selected.is_empty();
    let mut selected_capture = JsonValue::Null;
    match view {
        View::Vintages => for snapshot in &selected {
            page.degraded |= snapshot.stale(cut);
            page.push(object([
                ("capture", snapshot.metadata(cut)),
                ("numeric_counts_withheld", JsonValue::Bool(protected.contains(&snapshot.source()))),
            ]), Vec::new(), format!("{} {} manifest {}\n", snapshot.source().lane(), snapshot.vintage(), snapshot.digest()))?;
        },
        View::Lanes => for source in SOURCES.into_iter().filter(|source| filter.source.is_none_or(|wanted| *source == wanted)) {
            let retained: Vec<_> = selected.iter().filter(|snapshot| snapshot.source() == source).collect();
            let latest = retained.last().copied();
            let stale = latest.is_some_and(|snapshot| snapshot.stale(cut));
            page.degraded |= stale || latest.is_none();
            let cube_end = match latest {
                Some(Snapshot::Native(snapshot, _)) => snapshot.rows().iter().map(|row| &row.month).max().map_or(JsonValue::Null, string),
                _ => JsonValue::Null,
            };
            let state = if latest.is_none() { "Missing" } else if stale { "Stale" } else { "Unknown" };
            page.push(object([
                ("source", string("1.02")), ("lane", string(source.lane())), ("basis", string(basis(source))),
                ("state", string(state)), ("retained_vintages", string(retained.len())),
                ("latest", latest.map_or(JsonValue::Null, |snapshot| snapshot.metadata(cut))),
                ("cube_end", cube_end), ("next_expected", JsonValue::Null),
                ("numeric_counts_withheld", JsonValue::Bool(protected.contains(&source))),
                ("freshness_basis", string("retained release bounds only; no live endpoint or inferred release schedule")),
            ]), Vec::new(), format!("{}: {state}; {} retained vintages\n", source.lane(), retained.len()))?;
        },
        View::Counts => {
            if let Some(snapshot) = selected.last().copied() {
                selected_capture = snapshot.metadata(cut);
                page.degraded |= snapshot.stale(cut);
                counts(&mut page, snapshot, filter.geo.expect("show filter requires geography"),
                    protected.contains(&snapshot.source()), &render)?;
            }
            // Absence in the selected latest capture is explicit; never search
            // backward to revive a prior number, and never manufacture zero.
            page.degraded |= page.matching == 0;
        }
    }
    if offset > page.matching { return Err(ReadError::usage("demand cursor exceeds the selected result list")); }
    let returned = page.rows.len();
    let rights_capture = if view == View::Vintages && returned > 0 {
        selected.get(offset).and_then(|snapshot| match snapshot {
            Snapshot::Native(snapshot, _) => Some(snapshot.digest()),
            Snapshot::Aggregate(_) => None,
        })
    } else { None };
    let end = offset + returned;
    let more = end < page.matching;
    let next = more.then(|| Cursor::encode(CURSOR_FAMILY, pin, observed, end));
    let pagination = ListPage::new(limit, parsed.cursor.clone(), next.clone(), more)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let exit = if page.degraded { 4 } else { 0 };
    let mut builder = EnvelopeBuilder::new(&row.name, if page.degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok }, exit)
        .world(EnvelopeWorld { kind: bound.world().kind(), instance: bound.world().instance().as_str().to_owned(), tenant })
        .anchor(EnvelopeAnchor::empty(AnchorFreshness::Unknown, Some(&as_of)))
        .data_extension("demand", object([
            ("source_mode", string("pinned_archive")), ("profile", string(archive.profile())),
            ("archive_digest", string(digest)), ("world_data_digest", string(world_data)),
            ("as_of", string(&as_of)), ("observed_at", string(format_dc_instant_rfc3339(observed))),
            ("historical", JsonValue::Bool(cut < observed)),
            ("query", object([
                ("source", parsed.source.as_ref().map_or(JsonValue::Null, string)),
                ("geo", filter.geo.map_or(JsonValue::Null, string)),
                ("basis", if view == View::Counts { filter.source.map_or(JsonValue::Null, |source| string(basis(source))) } else { JsonValue::Null }),
            ])),
            ("selected_capture", selected_capture),
            ("selection_state", string(if selected.is_empty() { "Missing" } else if view == View::Counts && page.matching == 0 { "Absent" } else { "Retained" })),
            ("matching_rows", string(page.matching)), ("returned_rows", string(returned)),
            ("rows", JsonValue::Array(page.rows)),
            ("protection_basis", string("every configured capture contributes to whole-lane protection before source, geography, historical cut and page filters")),
            ("count_basis", string("extracted values recorded in authenticated retained source bytes; no publisher attestation, measured-world validation or nowcast")),
            ("use", string("internal inspection only; no publication authority, inferred rates, missing values or release schedules")),
        ]))
        .data_extension("reliability", object([("state", string("Unavailable")),
            ("reason", string("no rate is computed; no complete source-edition reliability assessment is established by these archive profiles"))]))
        .list_page(pagination);
    for claim in page.claims { builder = builder.add_claim(claim); }
    if let Some(next) = &next {
        let mut argv = vec!["--world".into(), parsed.world_id.clone(), "--json".into()];
        for (flag, value) in [("--source", parsed.source.as_deref()), ("--geo", filter.geo),
            ("--basis", parsed.read_options.get("--basis").map(String::as_str)), ("--as-of", parsed.law_arg("--as-of"))]
        {
            if let Some(value) = value { argv.extend([flag.into(), value.into()]); }
        }
        argv.extend(["--limit".into(), limit.to_string(), "--cursor".into(), next.clone()]);
        builder = builder.add_next_action(NextAction { command: fdcare_cmd(&row.name, argv),
            why: "read the next complete rows from the same authenticated archive and cutoff".into(),
            requires: "unchanged archive, world, tenant and filters".into() });
    }
    if let Some(pin) = rights_capture {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("data rights show", vec!["--artifact".into(), format!("native:{pin}"),
                "--world".into(), parsed.world_id.clone(), "--json".into()]),
            why: "inspect the first displayed native capture's authenticated rights and complete input lineage".into(),
            requires: "unchanged native archive configuration, world and tenant".into(),
        });
    }
    let envelope = builder.seal(DeterminismClass::Exact).build()
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut text = format!("{}: {} matching rows; showing {offset}..{end}; as of {as_of}\n{}", row.name, page.matching, page.text);
    if let Some(next) = next { let _ = writeln!(text, "next cursor: {next}"); }
    text.push_str("Read of retained source bytes. Missing values are not zero; protected lanes disclose no counts.\n");
    Ok(CliResult { exit_code: exit,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text }, stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"demand_inspection_read\",\"archive\":\"{digest}\",\"rows\":\"{returned}\",\"world\":\"{}\"}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest()), escape_json(&parsed.world_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::parse_raw_args;

    fn args(values: &[&str]) -> ParsedArgs {
        parse_raw_args(&values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn repeated_demand_selectors_cannot_overwrite_earlier_values() {
        for flag in ["--source", "--cursor", "--limit"] {
            let attached = format!("{flag}=first");
            assert_eq!(
                repeated_selector(&args(&[&attached, flag, "last"])),
                Some(flag)
            );
            assert_eq!(
                repeated_selector(&args(&[flag, "first", &attached])),
                Some(flag)
            );
            assert_eq!(repeated_selector(&args(&[flag, "only"])), None);
        }
        assert_eq!(
            repeated_selector(&args(&["--limit=2", "--", "--limit=1"])),
            None
        );
    }

    #[test]
    fn inspection_requires_exact_source_basis_and_historical_time() {
        let parsed = args(&["--geo", "US-TX", "--basis", "Residence", "--as-of", "100"]);
        let query = filter(&parsed, View::Counts).unwrap();
        assert_eq!(query.source, Some(SOURCES[0]));
        assert_eq!(query.cut, Some(DcInstant::from_secs(100).unwrap()));
        assert!(filter(&args(&["--basis", "Residence"]), View::Counts).is_err());
        assert!(filter(&args(&["--geo", "US-TX", "--basis", "all"]), View::Counts).is_err());
        assert_eq!(filter(&args(&["--geo", "US-TX", "--basis", "Residence", "--source", "wonder-provisional-occurrence"]), View::Counts).err().unwrap().0, 101);
        for raw in ["100.0", "0100", "+100", "now", "2026-01-01"] { assert!(instant(raw).is_err()); }
    }

    #[test]
    fn inspection_cursor_pins_verb_cut_world_tenant_and_all_filters() {
        let digest = Digest32::blake3(b"archive");
        let at = DcInstant::from_secs(1000).unwrap();
        let pin = query_pin(digest, digest, "sim:A", None, "verb-demand-show", at, &args(&[]));
        for flag in ["--source", "--geo", "--basis", "--as-of"] {
            assert_ne!(pin, query_pin(digest, digest, "sim:A", None, "verb-demand-show", at, &args(&[flag, "different"])));
        }
        assert_ne!(pin, query_pin(digest, digest, "sim:B", None, "verb-demand-show", at, &args(&[])));
        assert_ne!(pin, query_pin(digest, digest, "sim:A", Some("tenant"), "verb-demand-show", at, &args(&[])));
        assert_ne!(pin, query_pin(digest, digest, "sim:A", None, "verb-demand-lanes", at, &args(&[])));
        assert_ne!(pin, query_pin(digest, Digest32::blake3(b"changed-world"), "sim:A", None, "verb-demand-show", at, &args(&[])));
        let valid = format!("inspect1:{pin}:1000:2");
        assert_eq!(cursor(&valid).unwrap().offset, 2);
        assert!(!cursor(&valid).unwrap().matches(pin));
        let page = cursor(&Cursor::encode(CURSOR_FAMILY, pin, at, 2)).unwrap();
        assert!(page.matches(pin));
        assert_eq!(page.offset, 2);
        for invalid in [valid.replace(":1000:", ":01000:"), format!("{valid}:extra"), valid.replace(":2", ":02")] {
            assert!(cursor(&invalid).is_err());
        }
    }
}
