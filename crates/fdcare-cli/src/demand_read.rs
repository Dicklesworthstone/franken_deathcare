//! M0 read-only signed revisions from an authenticated aggregate capture archive.
//!
//! All configured vintages participate in suppression before lane, geography or
//! since filters run. A revision is an adjacent archived comparison, not a claim
//! about missing publisher releases, gross correction causes or a live lane.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{EnvelopeClaim, EnvelopeClaimProvenance, ListPage};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::count::CountCell;
use fdcare_core::ids::{TenantId, WorldKind};
use fdcare_core::rights::FreshnessState;
use fdcare_core::rights::vintage::{SourceManifest, valid_identifier};
use fdcare_core::time::DcInstant;
use fdcare_world::demand::{
    DemandArchive, DemandCount, DemandSeries, DemandSnapshot, DemandSource, RevisionChange,
    RevisionStep,
};

use super::store_read::{ReadError, clock};
use super::{
    AnchorFreshness, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, escape_json, format_trace, format_unix_utc,
};

const PAGE_BYTES: usize = 16 * 1024;
const CURSOR_MAX_BYTES: usize = 128;

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    if parsed.read_options.contains_key("--from") || parsed.read_options.contains_key("--to") {
        return super::demand_tape_read::handle(row, rest, parsed, regs, env, as_of);
    }
    match read(row, rest, parsed, regs, env) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("demand refusal is a registered code"),
                RaiseContext::new(
                    detail,
                    Locator::resource("demand", "revisions"),
                    RefusalBasis::EpistemicRule { rule: "INV-DEMAND-1-2-9".to_owned() },
                ),
            ).expect("demand refusal is active at M0");
            build_refusal_cli_result(
                &regs.catalog, &row.name, Some(&parsed.world_id), as_of, &refusal,
                Some(if code == 346 {
                    fdcare_cmd("demand revisions", vec!["--help".to_owned()])
                } else {
                    fdcare_cmd("why", vec![code.to_string()])
                }),
                parsed.json_mode, None,
            )
        }
    }
}

struct Filter<'a> {
    lane: Option<DemandSource>,
    geo: Option<&'a str>,
    since: Option<&'a str>,
}

fn filter(parsed: &ParsedArgs) -> Result<Filter<'_>, ReadError> {
    let lane = parsed.forecast_arg("--lane").map(|value| match value {
        "wonder-provisional-residence" => Ok(DemandSource::WonderProvisionalResidence),
        "wonder-provisional-occurrence" => Ok(DemandSource::WonderProvisionalOccurrence),
        _ => Err(ReadError::usage("--lane requires wonder-provisional-residence or wonder-provisional-occurrence")),
    }).transpose()?;
    let geo = parsed.read_options.get("--geo").map(String::as_str);
    let since = parsed.read_options.get("--since").map(String::as_str);
    if [geo, since].into_iter().flatten().any(|value| !valid_identifier(value)) {
        return Err(ReadError::usage("--geo and --since require exact bounded identifiers"));
    }
    if since.is_some() && lane.is_none() {
        return Err(ReadError::usage("--since requires --lane to identify one source vintage"));
    }
    Ok(Filter { lane, geo, since })
}

struct Cursor {
    pin: Digest32,
    at: DcInstant,
    offset: usize,
}

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    let invalid = || ReadError::usage("invalid demand continuation cursor; restart demand revisions");
    if raw.len() > CURSOR_MAX_BYTES { return Err(invalid()); }
    let fields: Vec<_> = raw.split(':').collect();
    let ["demand1", pin, seconds, offset] = fields.as_slice() else { return Err(invalid()); };
    let pin = Digest32::from_hex(pin).map_err(|_| invalid())?;
    let seconds = seconds.parse::<i64>().map_err(|_| invalid())?;
    let offset = offset.parse::<usize>().map_err(|_| invalid())?;
    if pin.to_hex() != fields[1] || seconds.to_string() != fields[2] || offset.to_string() != fields[3] {
        return Err(invalid());
    }
    let at = DcInstant::from_secs(seconds).map_err(|_| invalid())?;
    Ok(Cursor { pin, at, offset })
}

fn query_pin(archive: Digest32, world_data: Digest32, world: &str, tenant: Option<&str>, at: DcInstant, parsed: &ParsedArgs) -> Digest32 {
    // The pin includes the release policy version, so a continuation cannot
    // resume an older per-key-only view after the whole-lane protection change.
    let mut bytes = b"fdcare:demand-revisions-query:v2\0whole-lane-protection;typed-net-claims\0".to_vec();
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

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut object = JsonObject::new();
    for (key, value) in fields { object.insert(key, value); }
    JsonValue::Object(object)
}

fn manifest_json(pin: Digest32, manifest: &SourceManifest) -> JsonValue {
    let mut rights = Vec::new();
    manifest.rights.encode_canonical(&mut rights);
    object([
        ("manifest", string(pin.to_hex())),
        ("vintage", string(&manifest.data_vintage)),
        ("edition", manifest.edition.as_ref().map_or(JsonValue::Null, string)),
        ("population_vintage", manifest.pop_vintage.as_ref().map_or(JsonValue::Null, string)),
        ("release_available_micros", string(manifest.release_available_lo.as_micros())),
        ("fetched_micros", string(manifest.fetched.as_micros())),
        ("freshness_at_capture", string(manifest.freshness.as_str())),
        ("silent_days_at_capture", match manifest.freshness {
            FreshnessState::Stale { silent_days } => string(silent_days),
            _ => JsonValue::Null,
        }),
        ("rights_digest", string(Digest32::blake3(&rights).to_hex())),
    ])
}

fn change_json(change: RevisionChange, claim_refs: JsonObject) -> JsonValue {
    match change {
        RevisionChange::DerivedNet { .. } => object([
            ("state", string("DerivedNet")),
            ("claim_refs", JsonValue::Object(claim_refs)),
            ("cause", string("Unattributed")),
            ("evidence_class", string("Derived")),
        ]),
        RevisionChange::Protected => object([("state", string("Protected"))]),
        RevisionChange::NewlyPublished => object([("state", string("NewlyPublished"))]),
        RevisionChange::NoLongerPublished => object([("state", string("NoLongerPublished"))]),
        RevisionChange::Unavailable => object([("state", string("Unavailable"))]),
    }
}

fn render_step(
    step: &RevisionStep,
    earlier: &DemandSnapshot,
    later: &DemandSnapshot,
    archive: Digest32,
    query: Digest32,
    as_of: &str,
    synthetic: bool,
) -> Result<(JsonValue, Vec<EnvelopeClaim>), ReadError> {
    let population_vintage = earlier.manifest().pop_vintage.clone()
        .ok_or_else(|| ReadError(726, "demand revision lacks its population vintage".into()))?;
    let selector = DemandSeries {
        source: earlier.source(), population_vintage, key: step.cell.clone(),
    }.digest();
    let mut claims = Vec::new();
    let mut claim_refs = JsonObject::new();
    if let RevisionChange::DerivedNet { added, removed, .. } = step.change {
        let first = earlier.manifest();
        let last = later.manifest();
        for (name, number) in [("added", added), ("removed", removed)] {
            // The aggregate codec stores i64 microunits, so admitted integral
            // counts fit this range. Keep the exact envelope boundary explicit.
            if number > (1_u64 << 53) {
                return Err(ReadError(526, "demand revision exceeds the exact count representation".into()));
            }
            let mut identity = b"fdcare:demand-archive-net-claim:v1\0".to_vec();
            for digest in [query, selector, step.from, step.to] {
                identity.extend_from_slice(digest.as_bytes());
            }
            identity.extend_from_slice(name.as_bytes());
            let id = format!("demand-{}", Digest32::blake3(&identity));
            let mut provenance = EnvelopeClaimProvenance::observed(
                vec![
                    format!("archive:{archive}"),
                    format!("manifest:{}", step.from), format!("manifest:{}", step.to),
                    format!("content:{}", first.content_digest), format!("content:{}", last.content_digest),
                    format!("terms:{}", first.terms_digest), format!("terms:{}", last.terms_digest),
                ],
                if first.edition == last.edition { first.edition.clone() } else { None },
                vec![first.resolver_lane.clone(), first.lane.as_str().to_owned(), last.lane.as_str().to_owned()],
            );
            // Match kernel claim projection: Sim carries a synthetic marker;
            // other worlds retain pinned-input provenance without a publisher attestation.
            provenance.synthetic = synthetic;
            let claim = EnvelopeClaim::new_interval(
                &id, "count:deaths", format!("declared-source-selector:{selector}"), as_of,
                EvidenceClass::Derived, Color::Amber, KnowledgeState::Known, FamilyKind::World,
                CalibrationFlag::Uncalibrated, None, None, Some(number as f64), Some(number as f64),
                "Enclosure", provenance,
            ).map_err(|error| ReadError(error.code(), "demand revision cannot be represented as a typed claim".into()))?;
            claim_refs.insert(name, string(id));
            claims.push(claim);
        }
    }
    Ok((object([
        ("selector_digest", string(selector)),
        ("lane", string(earlier.source().lane())),
        ("basis", string(match earlier.source() {
            DemandSource::WonderProvisionalResidence => "Residence",
            DemandSource::WonderProvisionalOccurrence => "Occurrence",
        })),
        ("question", string(&step.cell.question)),
        ("slot", string(&step.cell.slot)),
        ("measurand", string(&step.cell.measurand)),
        ("region", string(&step.cell.region)),
        ("horizon_days", string(step.cell.horizon_days)),
        ("from", manifest_json(step.from, earlier.manifest())),
        ("to", manifest_json(step.to, later.manifest())),
        ("change", change_json(step.change, claim_refs)),
    ]), claims))
}

fn step_text(step: &RevisionStep, earlier: &DemandSnapshot, later: &DemandSnapshot) -> String {
    let change = match step.change {
        RevisionChange::DerivedNet { added, removed, .. } => {
            format!("Derived net: added={added}, removed={removed}; cause Unattributed")
        }
        RevisionChange::Protected => "Protected; no values or deltas".to_owned(),
        RevisionChange::NewlyPublished => "NewlyPublished".to_owned(),
        RevisionChange::NoLongerPublished => "NoLongerPublished".to_owned(),
        RevisionChange::Unavailable => "Unavailable".to_owned(),
    };
    format!("{} {} {} {} {}d, {} -> {}: {change}\n",
        earlier.source().lane(), step.cell.region, step.cell.question, step.cell.slot,
        step.cell.horizon_days, earlier.manifest().data_vintage, later.manifest().data_vintage)
}

struct SelectedPage {
    values: Vec<JsonValue>,
    claims: Vec<EnvelopeClaim>,
    text: String,
    pairs: usize,
    matching: usize,
}

/// Retain only one bounded display page; never materialize every pair's rendered
/// rows. Protection covers each complete lane before filters: this aggregate
/// profile has no overlap model that could prove totals or complements safe.
fn select(
    archive: &DemandArchive,
    filter: &Filter<'_>,
    offset: usize,
    limit: usize,
    query: Digest32,
    as_of: &str,
    synthetic: bool,
) -> Result<SelectedPage, ReadError> {
    let mut snapshots: Vec<_> = archive.manifest_index().into_iter()
        .map(|pin| archive.snapshot(pin).expect("archive index resolves to its immutable capture"))
        .collect();
    let protected: BTreeSet<_> = snapshots.iter()
        .filter(|snapshot| snapshot.cells().values().any(|value|
            matches!(value, DemandCount::Count(CountCell::Suppressed { .. }))))
        .map(|snapshot| snapshot.source()).collect();
    snapshots.retain(|snapshot| filter.lane.is_none_or(|source| source == snapshot.source()));
    snapshots.sort_by_key(|snapshot| (snapshot.source(), snapshot.manifest().release_available_lo));
    let since = filter.since.map(|vintage| {
        snapshots.iter().find(|snapshot| snapshot.manifest().data_vintage == vintage)
            .map(|snapshot| snapshot.manifest().release_available_lo)
            .ok_or_else(|| ReadError::usage("--since does not name a configured vintage in this lane"))
    }).transpose()?;
    let mut page = SelectedPage { values: Vec::new(), claims: Vec::new(), text: String::new(), pairs: 0, matching: 0 };
    let archive_digest = archive.replay_digest();
    let mut bytes = 0;
    let mut full = false;
    for pair in snapshots.windows(2) {
        let [earlier, later] = pair else { unreachable!("windows(2) always has two elements"); };
        if earlier.source() != later.source()
            || since.is_some_and(|at| earlier.manifest().release_available_lo < at)
        {
            continue;
        }
        page.pairs += 1;
        let revisions = archive.revisions(earlier.digest(), later.digest())
            .map_err(|error| ReadError(error.code(), error.to_string()))?;
        for mut step in revisions {
            if protected.contains(&earlier.source()) && matches!(step.change, RevisionChange::DerivedNet { .. }) {
                step.change = RevisionChange::Protected;
            }
            if filter.geo.is_some_and(|geo| step.cell.region != geo) { continue; }
            let index = page.matching;
            page.matching += 1;
            if index < offset || full { continue; }
            let (value, claims) = render_step(&step, earlier, later, archive_digest, query, as_of, synthetic)?;
            // Charge actual typed claims as well as row metadata and separators.
            // Half the envelope remains available for its fixed context and seals.
            let size = value.to_canonical_json().len() + 1 + claims.iter()
                .map(|claim| claim.to_json_value().to_canonical_json().len() + 1).sum::<usize>();
            if size > PAGE_BYTES {
                return Err(ReadError(526, "demand revision exceeds the bounded display size".into()));
            }
            if page.values.len() == limit || bytes + size > PAGE_BYTES {
                full = true;
                continue;
            }
            bytes += size;
            page.text.push_str(&step_text(&step, earlier, later));
            page.values.push(value);
            page.claims.extend(claims);
        }
    }
    if offset > page.matching {
        return Err(ReadError::usage("demand cursor exceeds the revision list"));
    }
    Ok(page)
}

fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
) -> Result<CliResult, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage("demand revisions takes no positional arguments"));
    }
    let config = super::demand_source::select(env, &parsed.world_id)?;
    match config.profile() {
        super::demand_source::DemandReadProfile::NativeWonder => return super::demand_native_read::read(row, rest, parsed, regs, env, config),
        super::demand_source::DemandReadProfile::NativeStatCan => return super::demand_statcan_read::read(row, rest, parsed, regs, env, config),
        super::demand_source::DemandReadProfile::Aggregate => {}
    }
    let filter = filter(parsed)?;
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>()
        .ok().filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let cursor = parsed.cursor.as_deref().map(cursor).transpose()?;
    let (now, _) = clock(env)?;
    let at = cursor.as_ref().map_or(now, |cursor| cursor.at);
    if at > now {
        return Err(ReadError::usage("demand cursor observation time is in the future"));
    }
    let as_of = format_unix_utc(at.as_micros().div_euclid(1_000_000));
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "demand revisions requires a bound world".into()))?;
    let tenant = env.get("FDCARE_TENANT").map(TenantId::mint).transpose()
        .map_err(|_| ReadError::usage("FDCARE_TENANT must be a valid tenant identifier"))?;
    let tenant = tenant.as_ref().map(|tenant| tenant.as_str().to_owned());
    let world_data = *bound.descriptor().data_hash();
    let archive = super::demand_source::load(config, at)?;
    let digest = archive.replay_digest();
    let pin = query_pin(digest, world_data, &parsed.world_id, tenant.as_deref(), at, parsed);
    if cursor.as_ref().is_some_and(|cursor| cursor.pin != pin) {
        return Err(ReadError::usage("demand cursor belongs to a different world, query, or archive"));
    }
    let offset = cursor.as_ref().map_or(0, |cursor| cursor.offset);
    let page = select(&archive, &filter, offset, limit as usize, pin, &as_of,
        bound.world().kind() == WorldKind::Sim)?;
    let returned = page.values.len();
    let end = offset + returned;
    let more = end < page.matching;
    let next = more.then(|| format!("demand1:{}:{}:{end}", pin.to_hex(), at.as_micros().div_euclid(1_000_000)));
    let pagination = ListPage::new(limit, parsed.cursor.clone(), next.clone(), more)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let data = object([
        ("source_mode", string("pinned_archive")),
        ("archive_digest", string(digest.to_hex())),
        ("world_data_digest", string(world_data.to_hex())),
        ("as_of", string(&as_of)),
        ("source_profile", string("operator aggregate measurements")),
        ("evidence_class", string("Derived")),
        ("observation_basis", string("pinned source bytes and terms; no live capture or witness attestation")),
        ("comparison_basis", string("adjacent configured captures; missing publisher releases are not inferred")),
        ("revision_basis", string("minimal nonnegative split of the net change; gross additions, removals and causes are not observed")),
        ("protection_basis", string("any suppressed count in a lane's complete configured history withholds all numeric revisions for that lane before display filters")),
        ("use", string("internal read; no publication, released counts, rates or nowcast")),
        ("configured_snapshots", string(archive.manifest_index().len())),
        ("compared_pairs", string(page.pairs)),
        ("matching_steps", string(page.matching)),
        ("returned_steps", string(returned)),
        ("steps", JsonValue::Array(page.values)),
    ]);
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant,
        })
        // A file archive has no authenticated ledger head or live freshness.
        .anchor(EnvelopeAnchor::empty(AnchorFreshness::Unknown, Some(&as_of)))
        .data_extension("demand", data)
        .data_extension("reliability", object([
            ("state", string("Unavailable")),
            ("reason", string("the aggregate profile has no source-edition rate reliability rule or confidence interval; no assessment is inferred")),
        ]))
        .data_extension("world_support", object([
            ("state", string("Unavailable")),
            ("world", string(&parsed.world_id)),
            ("world_data_digest", string(world_data)),
            ("reason", string("the bound world catalog does not attest Ordinary or Stressed support")),
        ]))
        .list_page(pagination);
    for claim in page.claims { builder = builder.add_claim(claim); }
    if let Some(next) = &next {
        let mut argv = vec!["--world".to_owned(), parsed.world_id.clone(), "--json".to_owned()];
        if let Some(lane) = parsed.forecast_arg("--lane") {
            argv.extend(["--lane".to_owned(), lane.to_owned()]);
        }
        for flag in ["--geo", "--since"] {
            if let Some(value) = parsed.read_options.get(flag) {
                argv.extend([flag.to_owned(), value.clone()]);
            }
        }
        argv.extend(["--limit".to_owned(), limit.to_string(), "--cursor".to_owned(), next.clone()]);
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("demand revisions", argv),
            why: "read the next complete revisions from the same pinned archive".into(),
            requires: "the same configured archive and original observation time".into(),
        });
    }
    let envelope = builder.seal(DeterminismClass::Exact).build()
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut text = format!("demand revisions: {} matching steps across {} archived pairs, showing {offset}..{end}\n{}",
        page.matching, page.pairs, page.text);
    if let Some(next) = next { let _ = writeln!(text, "next cursor: {next}"); }
    text.push_str("Derived internal comparisons of pinned aggregate captures. Any protected count withholds all numeric revisions in its lane.\n");
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"demand_revisions_read\",\"archive\":\"{}\",\"steps\":\"{}\",\"world\":\"{}\"}}",
            format_trace(&row.name, 0, None, None, &parsed.world_id, regs.catalog.refusals_digest()),
            digest.to_hex(), returned, escape_json(&parsed.world_id)),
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
    fn revision_filters_require_typed_lane_and_exact_selectors() {
        let parsed = args(&["--lane", "wonder-provisional-residence", "--geo", "US-TX", "--since", "v1"]);
        let value = filter(&parsed).unwrap();
        assert_eq!(value.lane, Some(DemandSource::WonderProvisionalResidence));
        assert_eq!(value.geo, Some("US-TX"));
        assert_eq!(value.since, Some("v1"));
        for values in [["--lane", "statcan-13-10-0768"], ["--geo", "US TX"], ["--since", "v1"]] {
            assert!(filter(&args(&values)).is_err());
        }
    }

    #[test]
    fn revision_cursor_binds_all_filters_and_observation_time() {
        let archive = Digest32::blake3(b"archive");
        let at = DcInstant::from_secs(1000).unwrap();
        let base = query_pin(archive, archive, "sim:W-demand", None, at, &args(&[]));
        assert_ne!(base, query_pin(archive, archive, "sim:other", None, at, &args(&[])));
        assert_ne!(base, query_pin(archive, Digest32::blake3(b"other world data"), "sim:W-demand", None, at, &args(&[])));
        assert_ne!(base, query_pin(archive, archive, "sim:W-demand", Some("other"), at, &args(&[])));
        assert_ne!(base, query_pin(archive, archive, "sim:W-demand", None, DcInstant::from_secs(1001).unwrap(), &args(&[])));
        for flag in ["--lane", "--geo", "--since"] {
            assert_ne!(base, query_pin(archive, archive, "sim:W-demand", None, at, &args(&[flag, "value"])));
        }
        let valid = format!("demand1:{}:1000:2", base.to_hex());
        assert_eq!(cursor(&valid).unwrap().offset, 2);
        for invalid in [valid.replace(":1000:", ":01000:"), valid.replace(":2", ":02"), format!("{valid}:extra")] {
            assert!(cursor(&invalid).is_err());
        }
    }
}
