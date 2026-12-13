//! Read-only revisions from original native WONDER county/month captures.
//!
//! Native support is never substituted for an aggregate selector. Every retained
//! interpretation input is authenticated before filters, and any protected input
//! withholds numeric revisions for its entire source lane. A captured TSV is not
//! a publisher witness, a ledger anchor, a rate assessment or a release grant.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{EnvelopeClaim, EnvelopeClaimProvenance, ListPage};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_core::count::CountCell;
use fdcare_core::ids::{TenantId, WorldKind};
use fdcare_core::rights::native_wonder::{SourceCount, WonderBasis};
use fdcare_core::rights::source_manifest::wire::parse_civil_date_iso;
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_world::demand::{
    DemandSource, NativeCellKey, NativeRevisionStep, NativeWonderSnapshot, RevisionChange,
};

use super::demand_native_source::{LoadedNativeArchive, NativeCaptureInputs};
use super::store_read::{ReadError, clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    NextAction, ParsedArgs, VerbRow, escape_json, fdcare_cmd, format_trace, format_unix_utc,
};

const PAGE_BYTES: usize = 16 * 1024;
const CURSOR_BYTES: usize = 128;
const QUERY_POLICY: &[u8] = b"fdcare:native-demand-query:v1\0original-inputs;whole-lane-protection;typed-net-counts;no-inferred-release-clock";

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut value = JsonObject::new();
    for (key, field) in fields { value.insert(key, field); }
    JsonValue::Object(value)
}

fn source(snapshot: &NativeWonderSnapshot) -> DemandSource {
    match snapshot.metadata().basis {
        WonderBasis::Residence => DemandSource::WonderProvisionalResidence,
        WonderBasis::Occurrence => DemandSource::WonderProvisionalOccurrence,
    }
}

struct Filter<'a> {
    lane: Option<DemandSource>,
    county: Option<&'a str>,
    since: Option<CivilDate>,
}

fn filter(parsed: &ParsedArgs) -> Result<Filter<'_>, ReadError> {
    let lane = parsed.forecast_arg("--lane").map(|value| match value {
        "wonder-provisional-residence" => Ok(DemandSource::WonderProvisionalResidence),
        "wonder-provisional-occurrence" => Ok(DemandSource::WonderProvisionalOccurrence),
        _ => Err(ReadError::usage("native --lane requires provisional WONDER residence or occurrence")),
    }).transpose()?;
    let county = parsed.read_options.get("--geo").map(String::as_str);
    if county.is_some_and(|value| value.len() != 5 || !value.bytes().all(|b| b.is_ascii_digit())) {
        return Err(ReadError::usage("native --geo requires an exact five-digit county FIPS code"));
    }
    let since = parsed.read_options.get("--since").map(|value| {
        let date = parse_civil_date_iso(value, None)
            .map_err(|_| ReadError::usage("native --since requires a canonical YYYY-MM-DD source vintage"))?;
        if date.to_string() != *value {
            return Err(ReadError::usage("native --since requires a canonical YYYY-MM-DD source vintage"));
        }
        Ok(date)
    }).transpose()?;
    if since.is_some() && lane.is_none() {
        return Err(ReadError::usage("native --since requires --lane to identify one source vintage"));
    }
    Ok(Filter { lane, county, since })
}

struct Cursor { pin: Digest32, at: DcInstant, offset: usize }

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    let invalid = || ReadError::usage("invalid native demand continuation; restart the native archive read");
    if raw.len() > CURSOR_BYTES { return Err(invalid()); }
    let fields: Vec<_> = raw.split(':').collect();
    let ["native1", pin, seconds, offset] = fields.as_slice() else { return Err(invalid()); };
    let pin = Digest32::from_hex(pin).map_err(|_| invalid())?;
    let seconds = seconds.parse::<i64>().map_err(|_| invalid())?;
    let offset = offset.parse::<usize>().map_err(|_| invalid())?;
    if pin.to_hex() != fields[1] || seconds.to_string() != fields[2] || offset.to_string() != fields[3] {
        return Err(invalid());
    }
    Ok(Cursor { pin, at: DcInstant::from_secs(seconds).map_err(|_| invalid())?, offset })
}

fn query_pin(
    archive: Digest32, world_data: Digest32, world: &str, tenant: Option<&str>,
    at: DcInstant, parsed: &ParsedArgs,
) -> Digest32 {
    let mut bytes = QUERY_POLICY.to_vec();
    bytes.extend_from_slice(archive.as_bytes());
    bytes.extend_from_slice(world_data.as_bytes());
    bytes.extend_from_slice(&at.as_micros().to_le_bytes());
    for value in [Some(world), tenant, parsed.forecast_arg("--lane"),
        parsed.read_options.get("--geo").map(String::as_str),
        parsed.read_options.get("--since").map(String::as_str)] {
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

fn retained_inputs<'a>(
    loaded: &'a LoadedNativeArchive, snapshot: &NativeWonderSnapshot,
) -> Result<&'a NativeCaptureInputs, ReadError> {
    loaded.captures.get(&snapshot.digest())
        .ok_or_else(|| ReadError(235, "native snapshot lacks its authenticated input references".into()))
}

fn manifest_json(snapshot: &NativeWonderSnapshot, inputs: &NativeCaptureInputs) -> JsonValue {
    let manifest = snapshot.manifest();
    let metadata = snapshot.metadata();
    let mut rights = Vec::new();
    manifest.rights.encode_canonical(&mut rights);
    let roles = ["NativeTsv", "InterpretationSidecar", "CountyCatalog", "Terms", "CapturedSourceRegistry"];
    object([
        ("manifest", string(snapshot.digest())),
        ("vintage", string(metadata.data_vintage)),
        ("edition", string(&metadata.edition)),
        ("population_vintage", string(&metadata.population_vintage)),
        ("fetched_micros", string(manifest.fetched.as_micros())),
        ("freshness_at_capture", string(manifest.freshness.as_str())),
        ("release_time", JsonValue::Null),
        ("capture_status", string("OperatorProvided")),
        ("normalized_digest", string(snapshot.normalized_digest())),
        ("lineage_digest", string(inputs.lineage)),
        ("rights_digest", string(Digest32::blake3(&rights))),
        ("input_digests", JsonValue::Array(roles.into_iter().zip(inputs.inputs)
            .map(|(role, digest)| object([("role", string(role)), ("digest", string(digest))]))
            .collect())),
    ])
}

fn row_index(snapshot: &NativeWonderSnapshot, cell: &NativeCellKey) -> Option<usize> {
    snapshot.rows().binary_search_by(|row|
        (row.county_fips.as_str(), row.month.as_str()).cmp(&(cell.county_fips.as_str(), cell.month.as_str()))
    ).ok()
}

fn count_state(snapshot: &NativeWonderSnapshot, cell: &NativeCellKey) -> &'static str {
    match row_index(snapshot, cell).map(|index| snapshot.rows()[index].deaths) {
        Some(SourceCount::Count(CountCell::Observed(_))) => "Observed",
        Some(SourceCount::Count(CountCell::Suppressed { .. })) => "Suppressed",
        Some(SourceCount::Count(CountCell::MissingShutdown)) => "MissingShutdown",
        Some(SourceCount::Withheld) => "Withheld",
        Some(SourceCount::Missing) => "Missing",
        Some(SourceCount::NotApplicable) => "NotApplicable",
        None => "Absent",
    }
}

fn change_json(change: RevisionChange, refs: JsonObject) -> JsonValue {
    match change {
        RevisionChange::DerivedNet { .. } => object([
            ("state", string("DerivedNet")), ("claim_refs", JsonValue::Object(refs)),
            ("cause", string("Unattributed")), ("evidence_class", string("Derived")),
        ]),
        RevisionChange::Protected => object([("state", string("Protected"))]),
        RevisionChange::NewlyPublished => object([("state", string("NewlyPublished"))]),
        RevisionChange::NoLongerPublished => object([("state", string("NoLongerPublished"))]),
        RevisionChange::Unavailable => object([("state", string("Unavailable"))]),
    }
}

fn render_step(
    step: &NativeRevisionStep, earlier: &NativeWonderSnapshot, later: &NativeWonderSnapshot,
    loaded: &LoadedNativeArchive, query: Digest32, as_of: &str, synthetic: bool,
) -> Result<(JsonValue, Vec<EnvelopeClaim>, String), ReadError> {
    let present = if row_index(earlier, &step.cell).is_some() { earlier } else { later };
    let series = present.series(step.cell.clone())
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let selector = series.digest();
    let old_inputs = retained_inputs(loaded, earlier)?;
    let new_inputs = retained_inputs(loaded, later)?;
    let mut refs = JsonObject::new();
    let mut claims = Vec::new();
    if let RevisionChange::DerivedNet { added, removed, .. } = step.change {
        let mut evidence = vec![format!("archive:{}", loaded.archive.replay_digest()),
            format!("admission-registry:{}", loaded.admission_registry),
            format!("manifest:{}", step.from), format!("manifest:{}", step.to),
            format!("lineage:{}", old_inputs.lineage), format!("lineage:{}", new_inputs.lineage)];
        for inputs in [old_inputs, new_inputs] {
            for digest in inputs.inputs { evidence.push(format!("source-input:{digest}")); }
        }
        for (name, number) in [("added", added), ("removed", removed)] {
            if number > (1_u64 << 53) {
                return Err(ReadError(723, "native revision exceeds the exact envelope count range".into()));
            }
            let mut identity = b"fdcare:native-demand-net-claim:v1\0".to_vec();
            for digest in [query, selector, step.from, step.to] { identity.extend_from_slice(digest.as_bytes()); }
            identity.extend_from_slice(name.as_bytes());
            let id = format!("native-demand-{}", Digest32::blake3(&identity));
            let mut provenance = EnvelopeClaimProvenance::observed(evidence.clone(), Some(series.edition.clone()),
                vec![series.source.lane().to_owned(), earlier.manifest().lane.as_str().to_owned()]);
            provenance.synthetic = synthetic;
            let claim = EnvelopeClaim::new_interval(
                &id, "count:deaths", format!("native-source-selector:{selector}"), as_of,
                EvidenceClass::Derived, Color::Amber, KnowledgeState::Known, FamilyKind::World,
                CalibrationFlag::Uncalibrated, None, None, Some(number as f64), Some(number as f64),
                "Enclosure", provenance,
            ).map_err(|error| ReadError(error.code(), "cannot represent a native revision as a typed count claim".into()))?;
            refs.insert(name, string(id));
            claims.push(claim);
        }
    }
    let detail = match step.change {
        RevisionChange::DerivedNet { added, removed, .. } => format!("Derived net added={added}, removed={removed}; cause Unattributed"),
        RevisionChange::Protected => "Protected; no values or deltas".to_owned(),
        RevisionChange::NewlyPublished => "NewlyPublished; no inferred prior zero".to_owned(),
        RevisionChange::NoLongerPublished => "NoLongerPublished; no inferred later zero".to_owned(),
        RevisionChange::Unavailable => "Unavailable; source missingness is retained".to_owned(),
    };
    let text = format!("{} {} {}: {} -> {}: {detail}\n", series.source.lane(), step.cell.county_fips,
        step.cell.month, earlier.metadata().data_vintage, later.metadata().data_vintage);
    Ok((object([
        ("selector_digest", string(selector)),
        ("lane", string(series.source.lane())),
        ("basis", string(match series.source {
            DemandSource::WonderProvisionalResidence => "Residence",
            DemandSource::WonderProvisionalOccurrence => "Occurrence",
        })),
        ("county_fips", string(&step.cell.county_fips)),
        ("month", string(&step.cell.month)),
        ("query_support_digest", string(series.query_support)),
        ("county_catalog_sha256", string(series.county_catalog_sha256)),
        ("population_vintage", string(&series.population_vintage)),
        ("edition", string(&series.edition)),
        ("before_state", string(count_state(earlier, &step.cell))),
        ("after_state", string(count_state(later, &step.cell))),
        ("from", manifest_json(earlier, old_inputs)),
        ("to", manifest_json(later, new_inputs)),
        ("change", change_json(step.change, refs)),
    ]), claims, text))
}

struct Page {
    values: Vec<JsonValue>, claims: Vec<EnvelopeClaim>, text: String,
    pairs: usize, matching: usize, protected_lanes: BTreeSet<DemandSource>,
}

fn select(
    loaded: &LoadedNativeArchive, filter: &Filter<'_>, offset: usize, limit: usize,
    query: Digest32, as_of: &str, synthetic: bool,
) -> Result<Page, ReadError> {
    let archive = &loaded.archive;
    let mut snapshots = archive.manifest_index().into_iter().map(|pin| {
        archive.snapshot(pin).ok_or_else(|| ReadError(235, "native archive index is incomplete".into()))
    }).collect::<Result<Vec<_>, _>>()?;
    // Query criteria distinguish recorded support, but they do not establish a
    // cross-query overlap lattice. County filters cannot establish that either.
    let protected_lanes = snapshots.iter().filter(|snapshot| snapshot.rows().iter().any(|row|
        matches!(row.deaths, SourceCount::Count(CountCell::Suppressed { .. }) | SourceCount::Withheld)))
        .map(|snapshot| source(snapshot)).collect::<BTreeSet<_>>();
    snapshots.retain(|snapshot| filter.lane.is_none_or(|lane| lane == source(snapshot)));
    snapshots.sort_by_key(|snapshot| (source(snapshot), snapshot.metadata().data_vintage));
    if filter.since.is_some_and(|since| !snapshots.iter().any(|snapshot| snapshot.metadata().data_vintage == since)) {
        return Err(ReadError::usage("native --since does not name a configured source vintage in this lane"));
    }
    let mut page = Page { values: Vec::new(), claims: Vec::new(), text: String::new(),
        pairs: 0, matching: 0, protected_lanes };
    let mut bytes = 0;
    let mut full = false;
    for pair in snapshots.windows(2) {
        let [earlier, later] = pair else { unreachable!("windows(2) has two elements"); };
        if source(earlier) != source(later)
            || filter.since.is_some_and(|since| earlier.metadata().data_vintage < since) { continue; }
        page.pairs += 1;
        let revisions = archive.revisions(earlier.digest(), later.digest())
            .map_err(|error| ReadError(error.code(), error.to_string()))?;
        for mut step in revisions {
            if page.protected_lanes.contains(&source(earlier)) && matches!(step.change, RevisionChange::DerivedNet { .. }) {
                step.change = RevisionChange::Protected;
            }
            if filter.county.is_some_and(|county| step.cell.county_fips != county) { continue; }
            let index = page.matching;
            page.matching += 1;
            if index < offset || full { continue; }
            let (value, claims, text) = render_step(&step, earlier, later, loaded, query, as_of, synthetic)?;
            let size = value.to_canonical_json().len() + 1 + claims.iter()
                .map(|claim| claim.to_json_value().to_canonical_json().len() + 1).sum::<usize>();
            if size > PAGE_BYTES {
                return Err(ReadError(526, "native revision exceeds the bounded display size".into()));
            }
            if page.values.len() == limit || bytes + size > PAGE_BYTES { full = true; continue; }
            bytes += size;
            page.values.push(value);
            page.claims.extend(claims);
            page.text.push_str(&text);
        }
    }
    if offset > page.matching { return Err(ReadError::usage("native demand cursor exceeds the revision list")); }
    Ok(page)
}

pub(super) fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries, env: &CliEnv,
    config: super::demand_source::Configuration,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() { return Err(ReadError::usage("native demand revisions takes no positional arguments")); }
    let filter = filter(parsed)?;
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>().ok()
        .filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let continuation = parsed.cursor.as_deref().map(cursor).transpose()?;
    let (now, _) = clock(env)?;
    let at = continuation.as_ref().map_or(now, |cursor| cursor.at);
    if at > now { return Err(ReadError::usage("native demand cursor observation time is in the future")); }
    let as_of = format_unix_utc(at.as_micros().div_euclid(1_000_000));
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "native demand revisions requires a bound world".into()))?;
    let tenant = env.get("FDCARE_TENANT").map(TenantId::mint).transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?;
    let tenant = tenant.as_ref().map(|tenant| tenant.as_str().to_owned());
    let world_data = *bound.descriptor().data_hash();
    let loaded = super::demand_native_source::load(config, at)?;
    let digest = loaded.archive.replay_digest();
    let pin = query_pin(digest, world_data, &parsed.world_id, tenant.as_deref(), at, parsed);
    if continuation.as_ref().is_some_and(|cursor| cursor.pin != pin) {
        return Err(ReadError::usage("native demand cursor belongs to a different archive, world, tenant or query"));
    }
    let offset = continuation.as_ref().map_or(0, |cursor| cursor.offset);
    let page = select(&loaded, &filter, offset, limit as usize, pin, &as_of, bound.world().kind() == WorldKind::Sim)?;
    let returned = page.values.len();
    let end = offset + returned;
    let more = end < page.matching;
    let next = more.then(|| format!("native1:{pin}:{}:{end}", at.as_micros().div_euclid(1_000_000)));
    let pagination = ListPage::new(limit, parsed.cursor.clone(), next.clone(), more)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let data = object([
        ("source_mode", string("native_wonder_archive")),
        ("archive_digest", string(digest)),
        ("admission_registry_digest", string(loaded.admission_registry)),
        ("world_data_digest", string(world_data)),
        ("as_of", string(&as_of)),
        ("source_profile", string("original operator-provided native WONDER county/month exports")),
        ("observation_basis", string("authenticated TSV, interpretation sidecar, county catalog, terms and retained source registry")),
        ("comparison_basis", string("adjacent configured source vintages with identical query, edition, basis and population exposure")),
        ("revision_basis", string("minimal nonnegative decomposition of net changes; causes remain Unattributed")),
        ("protection_basis", string("every configured native capture contributes to whole-lane protection before filters and pagination; cross-query overlap is not inferred")),
        ("protected_lanes", JsonValue::Array(page.protected_lanes.iter().map(|lane| string(lane.lane())).collect())),
        ("freshness", string("HistoricalCaptureOnly")),
        ("publisher_witness", string("NotAssessed")),
        ("use", string("internal retained-capture comparison; no publication, rates, imputation or nowcast")),
        ("verified_bytes", string(loaded.verified_bytes)),
        ("configured_snapshots", string(loaded.captures.len())),
        ("compared_pairs", string(page.pairs)),
        ("matching_steps", string(page.matching)),
        ("returned_steps", string(returned)),
        ("steps", JsonValue::Array(page.values)),
    ]);
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld { kind: bound.world().kind(), instance: bound.world().instance().as_str().to_owned(), tenant })
        .anchor(EnvelopeAnchor::empty(AnchorFreshness::Unknown, Some(&as_of)))
        .data_extension("demand", data)
        .data_extension("reliability", object([
            ("state", string("Unavailable")),
            ("reason", string("native captures preserve source flags but do not carry the confidence limits and edition-specific rules required for a rate reliability assessment")),
        ]))
        .data_extension("world_support", object([
            ("state", string("Unavailable")), ("world", string(&parsed.world_id)),
            ("world_data_digest", string(world_data)),
            ("reason", string("the bound catalog does not attest Ordinary or Stressed world support")),
        ])).list_page(pagination);
    for claim in page.claims { builder = builder.add_claim(claim); }
    if let Some(next) = &next {
        let mut argv = vec!["--world".to_owned(), parsed.world_id.clone(), "--json".to_owned()];
        if let Some(lane) = parsed.forecast_arg("--lane") { argv.extend(["--lane".to_owned(), lane.to_owned()]); }
        for flag in ["--geo", "--since"] {
            if let Some(value) = parsed.read_options.get(flag) { argv.extend([flag.to_owned(), value.clone()]); }
        }
        argv.extend(["--limit".to_owned(), limit.to_string(), "--cursor".to_owned(), next.clone()]);
        builder = builder.add_next_action(NextAction { command: fdcare_cmd("demand revisions", argv),
            why: "read the next complete native revisions with the same original observation time".into(),
            requires: "the same pinned native archive, world and tenant".into() });
    }
    let envelope = builder.seal(DeterminismClass::Exact).build()
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut text = format!("native WONDER revisions: {} matching steps across {} configured pairs, showing {offset}..{end}\n{}",
        page.matching, page.pairs, page.text);
    if let Some(next) = next { let _ = writeln!(text, "next cursor: {next}"); }
    text.push_str("Historical native inputs; no live freshness or publisher witness is asserted. Protected lanes expose no numeric revisions.\n");
    Ok(CliResult { exit_code: 0, stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(), trace_event: format!("{}\n{{\"event\":\"native_demand_revisions_read\",\"archive\":\"{digest}\",\"steps\":\"{returned}\",\"world\":\"{}\"}}",
            format_trace(&row.name, 0, None, None, &parsed.world_id, regs.catalog.refusals_digest()), escape_json(&parsed.world_id)) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::parse_raw_args;

    fn args(values: &[&str]) -> ParsedArgs {
        parse_raw_args(&values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn native_filters_preserve_county_and_source_vintage_identity() {
        let parsed = args(&["--lane", "wonder-provisional-residence", "--geo", "01001", "--since", "2026-11-01"]);
        let filter = filter(&parsed).unwrap();
        assert_eq!(filter.county, Some("01001"));
        assert_eq!(filter.since.unwrap().to_string(), "2026-11-01");
        for values in [["--geo", "US-AL"], ["--geo", "1001"], ["--geo", "01001/../"],
            ["--since", "2026-11-01"], ["--lane", "statcan-13-10-0768"]] {
            assert!(super::filter(&args(&values)).is_err());
        }
    }

    #[test]
    fn native_cursors_are_canonical_and_cannot_be_aggregate_cursors() {
        let pin = Digest32::blake3(b"native-cursor");
        assert_eq!(cursor(&format!("native1:{pin}:1700000000:2")).unwrap().offset, 2);
        for value in [format!("demand1:{pin}:1700000000:2"), format!("native1:{pin}:01700000000:2"),
            format!("native1:{pin}:1700000000:02"), format!("native1:{pin}:1700000000:-1"),
            format!("native1:{pin}:1700000000:2:extra")] { assert!(cursor(&value).is_err()); }
    }

    #[test]
    fn native_query_identity_binds_archive_partition_clock_and_all_filters() {
        let a = Digest32::blake3(b"a");
        let b = Digest32::blake3(b"b");
        let at = DcInstant::from_secs(1000).unwrap();
        let base = query_pin(a, b, "sim:W-native", None, at, &args(&[]));
        assert_ne!(base, query_pin(b, b, "sim:W-native", None, at, &args(&[])));
        assert_ne!(base, query_pin(a, a, "sim:W-native", None, at, &args(&[])));
        assert_ne!(base, query_pin(a, b, "sim:other", None, at, &args(&[])));
        assert_ne!(base, query_pin(a, b, "sim:W-native", Some("other"), at, &args(&[])));
        assert_ne!(base, query_pin(a, b, "sim:W-native", None, DcInstant::from_secs(1001).unwrap(), &args(&[])));
        for flag in ["--lane", "--geo", "--since"] {
            assert_ne!(base, query_pin(a, b, "sim:W-native", None, at, &args(&[flag, "changed"])));
        }
    }
}
