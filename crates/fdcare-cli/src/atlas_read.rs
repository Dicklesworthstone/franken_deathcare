//! Read-only M0 gaps census over an authenticated atlas crossing and anchored claims.
//!
//! The census counts evidence states; it never estimates a missing attribute. Pages retain
//! complete row denominators and bind to the census, world, tenant, filters and original
//! observation time. Access metadata is not an acquisition permission or a cost ranking.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use fdcare_claim::envelope::{ListPage, format_dc_instant_rfc3339};
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::ids::{PolicyRef, WorldKind};
use fdcare_core::rights::AccessState;
use fdcare_ledger::ledger::{LedgerReader, VecTraceSink};
use fdcare_runtime::atlas::{AtlasReadRequest, load_atlas};
use fdcare_world::atlas::{GapsCell, GapsFilter, JurisdictionFilter};

use super::store_read::{ReadError, RetainedCursor as Cursor, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, escape_json, format_trace,
};

const PAGE_BYTES: usize = 16 * 1024;
const CURSOR_FAMILY: &str = "gaps1";

/// Two registered reads share one authenticated census, with separate query
/// identities and flag spellings. The data view is not a national inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View { Atlas, Data }

impl View {
    fn for_verb(verb: &str) -> Result<Self, ReadError> {
        match verb {
            "atlas gaps" => Ok(Self::Atlas),
            "data gaps" => Ok(Self::Data),
            _ => Err(ReadError::usage("unsupported gaps view")),
        }
    }

    fn verb(self) -> &'static str {
        match self { Self::Atlas => "atlas gaps", Self::Data => "data gaps" }
    }

    fn geo_flag(self) -> &'static str {
        match self { Self::Atlas => "--state", Self::Data => "--geo" }
    }

    fn attribute_flag(self) -> &'static str {
        match self { Self::Atlas => "--attr", Self::Data => "--attribute" }
    }

    fn trace_event(self) -> &'static str {
        match self { Self::Atlas => "atlas_gaps_read", Self::Data => "data_gaps_read" }
    }
}


pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let mut sink = VecTraceSink::new();
    let result = read(row, rest, parsed, regs, env, &mut sink);
    let mut result = match result {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("atlas refusal is a registered code"),
                RaiseContext::new(
                    detail,
                    Locator::resource(if row.name == "data gaps" { "data" } else { "atlas" }, "gaps"),
                    RefusalBasis::EpistemicRule { rule: "INV-ATLAS-1-4-11".to_owned() },
                ),
            ).expect("atlas refusal is active at M0");
            build_refusal_cli_result(
                &regs.catalog, &row.name, Some(&parsed.world_id), as_of, &refusal,
                Some(if code == 346 {
                    fdcare_cmd(&row.name, vec!["--help".to_owned()])
                } else {
                    fdcare_cmd("why", vec![code.to_string()])
                }),
                parsed.json_mode, None,
            )
        }
    };
    for event in &sink.events {
        result.trace_event.push('\n');
        result.trace_event.push_str(&event.to_jsonl());
    }
    result
}

fn cursor(raw: &str) -> Result<Cursor, ReadError> {
    Cursor::parse(CURSOR_FAMILY, raw)
}

fn filter(view: View, parsed: &ParsedArgs) -> Result<GapsFilter, ReadError> {
    let jurisdiction = match parsed.read_options.get(view.geo_flag()).map(String::as_str) {
        None => None,
        Some("Unknown") => Some(JurisdictionFilter::Unknown),
        Some(value) if !value.is_empty() && value.len() <= 64
            && value.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-') => {
            Some(JurisdictionFilter::Known(value.to_owned()))
        }
        Some(_) => return Err(ReadError::usage(&format!(
            "{} requires an exact jurisdiction such as US-TX or CA-ON, or Unknown", view.geo_flag(),
        ))),
    };
    let attribute = parsed.read_options.get(view.attribute_flag()).cloned();
    if attribute.as_ref().is_some_and(|value| value.is_empty() || value.len() > 128
        || !value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))) {
        return Err(ReadError::usage(&format!("{} requires an exact bounded attribute identifier", view.attribute_flag())));
    }
    let access = parsed.read_options.get("--access").map(|value| match value.as_str() {
        "BulkDownload" => Ok(AccessState::BulkDownload),
        "PublicIndividualDocument" => Ok(AccessState::PublicIndividualDocument),
        "PublicOnRequest" => Ok(AccessState::PublicOnRequest),
        "OperatorControlled" => Ok(AccessState::OperatorControlled),
        "Licensed" => Ok(AccessState::Licensed),
        "RestrictedPartner" => Ok(AccessState::RestrictedPartner),
        "NotCollected" => Ok(AccessState::NotCollected),
        "UnknownAvailability" => Ok(AccessState::UnknownAvailability),
        value if value.starts_with("Forbidden:") => {
            let policy = value.strip_prefix("Forbidden:").expect("prefix checked");
            if policy.is_empty() || policy.len() > 128 || policy.contains(':') {
                return Err(ReadError::usage("Forbidden access requires one exact policy identifier"));
            }
            PolicyRef::mint(policy).map(|policy| AccessState::Forbidden { policy })
                .map_err(|_| ReadError::usage("invalid Forbidden access policy identifier"))
        }
        _ => Err(ReadError::usage(
            "--access requires BulkDownload, PublicIndividualDocument, PublicOnRequest, OperatorControlled, Licensed, RestrictedPartner, NotCollected, UnknownAvailability, or Forbidden:<policy>",
        )),
    }).transpose()?;
    Ok(GapsFilter { jurisdiction, attribute, access })
}

fn query_pin(
    census: Digest32, anchor: Digest32, world_data: Digest32,
    view: View, world: &str, tenant: &str, parsed: &ParsedArgs,
) -> Digest32 {
    let mut bytes = b"fdcare:gaps-query:v2\0".to_vec();
    bytes.extend_from_slice(census.as_bytes());
    bytes.extend_from_slice(anchor.as_bytes());
    bytes.extend_from_slice(world_data.as_bytes());
    for value in [Some(view.verb()), Some(world), Some(tenant),
        parsed.read_options.get(view.geo_flag()).map(String::as_str),
        parsed.read_options.get(view.attribute_flag()).map(String::as_str),
        parsed.read_options.get("--access").map(String::as_str)] {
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

fn ratio(numerator: u64, denominator: u64) -> JsonValue {
    object([("numerator", string(numerator)), ("denominator", string(denominator))])
}

fn cell_json(cell: &GapsCell) -> JsonValue {
    let c = &cell.counts;
    let total = c.total();
    object([
        ("jurisdiction", cell.jurisdiction.as_ref().map_or(JsonValue::Null, string)),
        ("jurisdiction_state", string(if cell.jurisdiction.is_some() { "Known" } else { "Unknown" })),
        ("attribute", string(&cell.attribute)),
        ("vintage", string(cell.vintage.as_str())),
        ("counts", object([
            ("known", string(c.known)), ("estimated", string(c.estimated)),
            ("unknown", string(c.unknown)), ("conflicted", string(c.conflicted)),
            ("stale", string(c.stale)), ("not_observable", string(c.not_observable)),
            ("redacted", string(c.redacted)), ("indeterminate", string(c.indeterminate)),
            ("not_applicable", string(c.not_applicable)),
        ])),
        ("total", string(total)),
        ("by_access", JsonValue::Array(cell.by_access.iter().map(|(access, count)| object([
            ("access", string(access.as_str())),
            ("policy", match access {
                AccessState::Forbidden { policy } => string(policy.as_str()),
                _ => JsonValue::Null,
            }),
            ("count", string(count)),
        ])).collect())),
        ("decision_linked", string(cell.decision_linked)),
        ("unknown_fraction", ratio(c.unknown, total)),
        ("non_known_fraction", ratio(total - c.known, total)),
    ])
}

fn read(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<CliResult, ReadError> {
    let view = View::for_verb(&row.name)?;
    if !rest.is_empty() {
        return Err(ReadError::usage(&format!("{} takes no positional arguments", view.verb())));
    }
    for flag in [view.geo_flag(), view.attribute_flag(), "--access", "--limit", "--cursor"] {
        if parsed.passed_flags.iter().filter(|passed| passed.as_str() == flag).count() > 1 {
            return Err(ReadError::usage("gaps value flags may only be supplied once"));
        }
    }
    let filter = filter(view, parsed)?;
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>()
        .ok().filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let cursor = parsed.cursor.as_deref().map(cursor).transpose()?;
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, format!("{} requires a bound world", view.verb())))?;
    let inputs = super::atlas_source::load(env)?;
    if inputs.fixture_sources != 0 && !matches!(bound.world().kind(), WorldKind::Sim | WorldKind::Replay) {
        return Err(ReadError(308, "fixture atlas sources require a Sim or Replay world".to_owned()));
    }
    let (mut store, cells) = read_store(env, bound.world())?;
    let tenant = store.identity().tenant().as_str().to_owned();
    let loaded = load_atlas(&mut store, &cells, AtlasReadRequest {
        artifact_root: &inputs.root,
        vintage: inputs.vintage.clone(),
        manifest: inputs.manifest,
        producer: inputs.producer,
        catalog: &inputs.catalog,
    }, sink).map_err(|error| ReadError(error.code(), error.to_string()))?;
    // Observe after opening the snapshot. A historical clock may not turn a
    // later capture, committed dependency, or claim into available evidence.
    let (now, _) = precise_clock(env)?;
    let at = cursor.as_ref().map_or(now, |cursor| cursor.at);
    if at > now {
        return Err(ReadError::usage("gaps cursor observation time is in the future"));
    }
    if inputs.latest_source_fetched > at {
        return Err(ReadError(108, "observation time precedes an authenticated atlas source capture".into()));
    }
    let reader = LedgerReader::new(bound.world().kind());
    for (cell, _, _) in &loaded.anchor.0 {
        for record in reader.read_at_anchor(&mut store, *cell, &loaded.anchor, sink)
            .map_err(|error| ReadError(error.code(), error.to_string()))?
        {
            let upper = i128::from(record.recorded.instant_us)
                + i128::from(record.recorded.evidence.offset_bound_us);
            if upper > i128::from(at.as_micros()) {
                return Err(ReadError(108, "observation time precedes committed atlas evidence".into()));
            }
        }
    }
    for site in loaded.atlas.sites(&inputs.vintage)
        .map_err(|error| ReadError(error.code(), error.to_string()))?
    {
        for id in std::iter::once(site.loc).chain(site.operator)
            .chain(site.attrs.values().map(|reference| reference.claim))
        {
            let claim = loaded.atlas.site_claim(&inputs.vintage, site.id, id)
                .map_err(|error| ReadError(error.code(), error.to_string()))?;
            if claim.time().available > at || claim.time().recorded.recorded_at > at {
                return Err(ReadError(108, "observation time precedes the atlas claim's availability".into()));
            }
        }
    }
    let as_of = format_dc_instant_rfc3339(at);
    let census = loaded.atlas.gaps_census(&inputs.vintage, at, &BTreeSet::new())
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let rows = census.filtered(&filter)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let anchor = loaded.anchor.to_anchor_ref()
        .map_err(|error| ReadError(error.code(), error.to_string()))?.as_digest();
    let pin = query_pin(census.digest(), anchor, *bound.descriptor().data_hash(),
        view, &parsed.world_id, &tenant, parsed);
    if cursor.as_ref().is_some_and(|cursor| !cursor.matches(pin)) {
        return Err(ReadError::usage("gaps cursor belongs to a different command, world, query, or snapshot"));
    }
    let offset = cursor.as_ref().map_or(0, |cursor| cursor.offset);
    if offset > rows.len() {
        return Err(ReadError::usage("atlas cursor exceeds the result list"));
    }
    let mut selected = Vec::new();
    let mut bytes = 0;
    for cell in rows.iter().skip(offset).take(limit as usize) {
        let value = cell_json(cell);
        let size = value.to_canonical_json().len();
        if size > PAGE_BYTES {
            return Err(ReadError(526, "atlas census row exceeds the bounded display size".to_owned()));
        }
        if bytes + size > PAGE_BYTES { break; }
        bytes += size;
        selected.push(value);
    }
    let selected_count = selected.len();
    let end = offset + selected_count;
    let more = end < rows.len();
    let next = more.then(|| Cursor::encode(CURSOR_FAMILY, pin, at, end));
    let page = ListPage::new(limit, parsed.cursor.clone(), next.clone(), more)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let data = object([
        ("format", string("FMT-ATLAS-2")),
        ("census_digest", string(census.digest().to_hex())),
        ("core_manifest_digest", string(loaded.manifest.to_hex())),
        ("core_content_digest", string(loaded.content.to_hex())),
        ("catalog_digest", string(loaded.catalog.to_hex())),
        ("decision_reads_digest", string(census.decision_reads_digest().to_hex())),
        ("vintage", string(inputs.vintage.as_str())),
        ("as_of", string(&as_of)),
        ("layer", string("Observed")),
        ("evidence_class", string("Derived")),
        ("lane", string("CoreT0T1")),
        ("fixture_sources", string(inputs.fixture_sources)),
        ("basis", string("counts of declared attributes in this snapshot; no national coverage inference")),
        ("access_basis", string("unranked source-catalog access metadata; no acquisition permission")),
        ("filter_semantics", string("exact row selection; access filters retain complete row denominators")),
        ("total_rows", string(census.rows().len())),
        ("matching_rows", string(rows.len())),
        ("returned_rows", string(selected_count)),
        ("rows", JsonValue::Array(selected)),
    ]);
    let (extension, data) = match view {
        View::Atlas => ("atlas", data),
        View::Data => ("sources", object([
            ("profile", string("AuthenticatedAtlasCensus")),
            ("source_catalog_digest", string(loaded.catalog.to_hex())),
            ("lane_isolation_digest", string(pin.to_hex())),
            ("lane_isolation_basis", string("authenticated core crossing, catalog rights and this read query; no firewall gate certificate")),
            ("freshness_state", string("Unknown")),
            ("freshness_basis", string("attribute validity is evaluated at the observation time; live publisher freshness is not established")),
            ("selection_state", string(if rows.is_empty() { "NoDeclaredRows" } else { "DeclaredRows" })),
            ("geography_filter", parsed.read_options.get(view.geo_flag()).map_or(JsonValue::Null, string)),
            ("attribute_filter", parsed.read_options.get(view.attribute_flag()).map_or(JsonValue::Null, string)),
            ("knowledge_coverage", data),
        ])),
    };
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: Some(tenant),
        })
        .anchor(EnvelopeAnchor {
            heads: loaded.anchor.0.iter().map(|(cell, seq, digest)| AnchorHead {
                cell: cell.canonical_id().to_owned(), seq: *seq, digest: digest.to_hex(),
            }).collect(),
            as_of: Some(as_of), freshness: AnchorFreshness::Current,
        })
        .data_extension(extension, data)
        .list_page(page);
    if let Some(next) = &next {
        let mut argv = vec!["--world".to_owned(), parsed.world_id.clone(), "--json".to_owned()];
        for flag in [view.geo_flag(), view.attribute_flag(), "--access"] {
            if let Some(value) = parsed.read_options.get(flag) {
                argv.extend([flag.to_owned(), value.clone()]);
            }
        }
        argv.extend(["--limit".to_owned(), limit.to_string(), "--cursor".to_owned(), next.clone()]);
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd(view.verb(), argv),
            why: "read the next complete census rows at the same observation time".to_owned(),
            requires: "the same provisioned atlas and ledger snapshot".to_owned(),
        });
    }
    if selected_count != 0 {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("data rights show", vec![
                "--world".to_owned(), parsed.world_id.clone(), "--json".to_owned(),
                "--artifact".to_owned(), format!("atlas:{}", loaded.manifest),
            ]),
            why: "see the sources and rights these counts rest on".to_owned(),
            requires: "the same provisioned atlas".to_owned(),
        });
    }
    let envelope = builder.seal(DeterminismClass::Exact).build()
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut text = format!("{} {}: {} matching rows, showing {}..{}\n", view.verb(), inputs.vintage.as_str(), rows.len(), offset, end);
    for cell in &rows[offset..end] {
        let total = cell.counts.total();
        let _ = writeln!(text, "{} {}: unknown {}/{total}; non-known {}/{total}; decision-linked {}",
            cell.jurisdiction.as_deref().unwrap_or("Unknown"), cell.attribute,
            cell.counts.unknown, total - cell.counts.known, cell.decision_linked);
        let c = &cell.counts;
        let _ = writeln!(text,
            "  known={} estimated={} unknown={} conflicted={} stale={} not_observable={} redacted={} indeterminate={} not_applicable={}",
            c.known, c.estimated, c.unknown, c.conflicted, c.stale, c.not_observable,
            c.redacted, c.indeterminate, c.not_applicable);
        for (access, count) in &cell.by_access {
            let label = match access {
                AccessState::Forbidden { policy } => format!("Forbidden:{}", policy.as_str()),
                _ => access.as_str().to_owned(),
            };
            let _ = writeln!(text, "  {label}: {count}");
        }
    }
    if let Some(next) = next { let _ = writeln!(text, "next cursor: {next}"); }
    if inputs.fixture_sources != 0 {
        let _ = writeln!(text, "Source provenance: {} explicitly labelled synthetic fixture sources.", inputs.fixture_sources);
    }
    text.push_str("Counts describe this snapshot's declared attributes. Access states are unranked metadata.\n");
    Ok(CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"{}\",\"census\":\"{}\",\"rows\":\"{}\",\"world\":\"{}\"}}",
            format_trace(&row.name, 0, None, None, &parsed.world_id, regs.catalog.refusals_digest()),
            view.trace_event(), census.digest().to_hex(), selected_count, escape_json(&parsed.world_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::parse_raw_args;
    use fdcare_core::time::DcInstant;

    fn args(values: &[&str]) -> ParsedArgs {
        parse_raw_args(&values.iter().map(|value| (*value).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn typed_filters_are_exact_and_unknown_jurisdiction_is_explicit() {
        let parsed = args(&["atlas", "gaps", "--state", "US-TX", "--attr", "capacity", "--access", "PublicOnRequest"]);
        let value = filter(View::Atlas, &parsed).unwrap();
        assert!(matches!(value.jurisdiction, Some(JurisdictionFilter::Known(ref v)) if v == "US-TX"));
        assert_eq!(value.attribute.as_deref(), Some("capacity"));
        assert_eq!(value.access, Some(AccessState::PublicOnRequest));
        assert!(matches!(filter(View::Atlas, &args(&["--state", "Unknown"])).unwrap().jurisdiction, Some(JurisdictionFilter::Unknown)));
        for input in [["--state", "us-tx"], ["--attr", "capacity value"], ["--access", "bulk"], ["--access", "Forbidden:"]] {
            assert_eq!(filter(View::Atlas, &args(&input)).unwrap_err().0, 346);
        }
    }

    #[test]
    fn data_flags_select_the_same_typed_census_filters() {
        let parsed = args(&["data", "gaps", "--geo", "US-TX", "--attribute", "capacity"]);
        let value = filter(View::Data, &parsed).unwrap();
        assert!(matches!(value.jurisdiction, Some(JurisdictionFilter::Known(ref v)) if v == "US-TX"));
        assert_eq!(value.attribute.as_deref(), Some("capacity"));
        assert!(value.access.is_none());
        assert!(matches!(filter(View::Data, &args(&["--geo", "Unknown"])).unwrap().jurisdiction,
            Some(JurisdictionFilter::Unknown)));
        for input in [["--geo", "us-tx"], ["--attribute", "capacity value"]] {
            assert_eq!(filter(View::Data, &args(&input)).unwrap_err().0, 346);
        }
        assert_eq!(View::for_verb("data gaps").unwrap(), View::Data);
        assert_eq!(View::for_verb("data status").unwrap_err().0, 346);
    }

    #[test]
    fn cursors_reject_noncanonical_numbers_and_bind_every_filter() {
        let pin = Digest32::blake3(b"census");
        let value = cursor(&Cursor::encode(CURSOR_FAMILY, pin, DcInstant::from_secs(1_700_000_000).unwrap(), 12)).unwrap();
        assert!(value.matches(pin));
        assert_eq!(value.offset, 12);
        assert_eq!(value.at, DcInstant::from_secs(1_700_000_000).unwrap());
        for suffix in ["1700000000:012", "+1700000000:12", "1700000000:-1", "1700000000:12:extra"] {
            assert!(cursor(&format!("gaps1:{}:{suffix}", pin.to_hex())).is_err());
        }
        let changed = Digest32::blake3(b"changed world data");
        let base = query_pin(pin, pin, pin, View::Atlas, "sim:W-atlas", "tenant", &args(&[]));
        assert_ne!(base, query_pin(pin, pin, pin, View::Data, "sim:W-atlas", "tenant", &args(&[])));
        assert_ne!(base, query_pin(pin, pin, changed, View::Atlas, "sim:W-atlas", "tenant", &args(&[])));
        assert_ne!(base, query_pin(pin, pin, pin, View::Atlas, "sim:W-other", "tenant", &args(&[])));
        assert_ne!(base, query_pin(pin, pin, pin, View::Atlas, "sim:W-atlas", "other", &args(&[])));
        for flag in ["--state", "--attr", "--access"] {
            assert_ne!(base, query_pin(pin, pin, pin, View::Atlas, "sim:W-atlas", "tenant", &args(&[flag, "value"])));
        }
    }
}
