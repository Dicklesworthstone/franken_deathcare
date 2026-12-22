//! M0 node and site discovery reads over one authenticated atlas snapshot.
//!
//! Every attribute is projected through the world renderer and retains its
//! complete claim provenance. Unknown and expired values have no numeric payload.
//! Continuations bind the snapshot, world, tenant, filters and observation time;
//! these reads do not reconstruct an earlier ledger cut or provide routing.

use std::fmt::Write as _;

use fdcare_claim::envelope::{Envelope, EnvelopeClaim, EnvelopeClaimRepr, EnvelopeError, ListPage};
use fdcare_claim::guards::RenderSink;
use fdcare_claim::{Color, ForecastLedger, KnowledgeState};
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::ids::{ClaimId, SiteId, WorldKind};
use fdcare_core::rights::assetbase::{AttributeRef, CoreSiteRecord, SiteKindTag};
use fdcare_core::rights::AccessState;
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{LedgerReader, VecTraceSink};
use fdcare_runtime::atlas::{AtlasReadRequest, LoadedAtlas, load_atlas};
use fdcare_world::atlas::{AtlasError, AttributeValue, AttributeView};

use super::atlas_source::AtlasInputs;
use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, escape_json, format_trace, format_unix_utc,
};

const CURSOR_MAX_BYTES: usize = 128;
pub(super) const KINDS: [&str; 8] = [
    "Cemetery", "FuneralEstablishment", "Crematory", "HydrolysisFacility",
    "NorFacility", "CareCentre", "TransferService", "Combination",
];

fn atlas_error(error: AtlasError) -> ReadError {
    ReadError(error.code(), error.to_string())
}

fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut result = JsonObject::new();
    for (key, value) in fields { result.insert(key, value); }
    JsonValue::Object(result)
}

fn site_label(site: SiteId) -> String { format!("S-{}", site.as_u64()) }

fn site_id(raw: &str) -> Result<SiteId, ReadError> {
    let invalid = || ReadError::usage("site requires an exact S-<unsigned integer> ID from atlas search");
    let digits = raw.strip_prefix("S-").ok_or_else(invalid)?;
    let value = digits.parse::<u64>().map_err(|_| invalid())?;
    if value.to_string() != digits { return Err(invalid()); }
    Ok(SiteId::mint(value))
}

fn claim_id(id: ClaimId) -> String { format!("C-{}", id.as_digest().to_hex()) }

fn state_name(state: KnowledgeState) -> &'static str {
    match state {
        KnowledgeState::Known => "known",
        KnowledgeState::Estimated => "estimated",
        KnowledgeState::Unknown => "unknown",
        KnowledgeState::Conflicted => "conflicted",
        KnowledgeState::Stale => "stale",
        KnowledgeState::NotObservable => "not_observable",
        KnowledgeState::Redacted => "redacted",
        KnowledgeState::Indeterminate => "indeterminate",
        KnowledgeState::NotApplicable => "not_applicable",
    }
}

#[derive(Debug)]
struct Cursor { pin: Digest32, at: DcInstant, offset: usize }

fn parse_cursor(raw: &str) -> Result<Cursor, ReadError> {
    let invalid = || ReadError::usage("invalid atlas node continuation; restart the original read");
    if raw.len() > CURSOR_MAX_BYTES { return Err(invalid()); }
    let fields: Vec<_> = raw.split(':').collect();
    let ["atlas1", pin, seconds, offset] = fields.as_slice() else { return Err(invalid()); };
    let pin = Digest32::from_hex(pin).map_err(|_| invalid())?;
    let seconds = seconds.parse::<i64>().map_err(|_| invalid())?;
    let offset = offset.parse::<usize>().map_err(|_| invalid())?;
    if pin.to_hex() != fields[1] || seconds.to_string() != fields[2] || offset.to_string() != fields[3] {
        return Err(invalid());
    }
    let at = DcInstant::from_secs(seconds).map_err(|_| invalid())?;
    Ok(Cursor { pin, at, offset })
}

struct Query<'a> {
    site: Option<SiteId>,
    kind: Option<&'a str>,
    state: Option<&'a str>,
    attr: Option<&'a str>,
    limit: u32,
    cursor: Option<Cursor>,
}

fn query<'a>(row: &VerbRow, rest: &[String], parsed: &'a ParsedArgs) -> Result<Query<'a>, ReadError> {
    let site = match (row.id.as_str(), rest) {
        ("verb-atlas-node-show", [id]) => Some(site_id(id)?),
        ("verb-atlas-search", []) => None,
        ("verb-atlas-node-show", _) => return Err(ReadError::usage("atlas node show requires exactly one S-<site> ID")),
        _ => return Err(ReadError::usage("atlas search takes no positional arguments")),
    };
    let kind = parsed.read_options.get("--kind").map(String::as_str);
    let state = parsed.read_options.get("--state").map(String::as_str);
    let attr = parsed.read_options.get("--attr").map(String::as_str);
    if kind.is_some_and(|kind| !KINDS.contains(&kind)) {
        return Err(ReadError::usage("--kind requires an exact site category: Cemetery, FuneralEstablishment, Crematory, HydrolysisFacility, NorFacility, CareCentre, TransferService, or Combination"));
    }
    if state.is_some_and(|state| state != "Unknown" && (state.is_empty() || state.len() > 64
        || !state.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-'))) {
        return Err(ReadError::usage("--state requires an exact jurisdiction such as US-TX or CA-ON, or Unknown"));
    }
    if attr.is_some_and(|attr| attr.is_empty() || attr.len() > 128
        || !attr.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))) {
        return Err(ReadError::usage("--attr requires an exact bounded attribute identifier"));
    }
    if (site.is_some() && (kind.is_some() || state.is_some())) || (site.is_none() && attr.is_some()) {
        return Err(ReadError::usage("node show accepts --attr; atlas search accepts --kind and --state"));
    }
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>().ok()
        .filter(|limit| (1..=1000).contains(limit))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let cursor = parsed.cursor.as_deref().map(parse_cursor).transpose()?;
    Ok(Query { site, kind, state, attr, limit, cursor })
}

#[allow(clippy::too_many_arguments)]
fn query_pin(
    loaded: &LoadedAtlas, world_data: Digest32, world: &str, tenant: &str,
    vintage: &str, verb: &str, at: DcInstant, query: &Query<'_>,
) -> Result<Digest32, ReadError> {
    let mut bytes = b"fdcare:atlas-node-read:v1\0safe-claim-view;no-routing\0".to_vec();
    for digest in [loaded.manifest, loaded.content, loaded.catalog, world_data,
        loaded.anchor.to_anchor_ref().map_err(|error| ReadError(error.code(), error.to_string()))?.as_digest()] {
        bytes.extend_from_slice(digest.as_bytes());
    }
    bytes.extend_from_slice(&at.as_micros().to_le_bytes());
    let site = query.site.map(site_label);
    for value in [Some(world), Some(tenant), Some(vintage), Some(verb), site.as_deref(),
        query.kind, query.state, query.attr] {
        match value {
            None => bytes.push(0),
            Some(value) => {
                bytes.push(1);
                bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
                bytes.extend_from_slice(value.as_bytes());
            }
        }
    }
    Ok(Digest32::blake3(&bytes))
}

fn kind_components(kind: &SiteKindTag) -> JsonValue {
    JsonValue::Array(match kind {
        SiteKindTag::Combination(kinds) => kinds.iter().map(|kind| string(kind.as_str())).collect(),
        _ => vec![string(kind.as_str())],
    })
}

fn node_metadata(site: &CoreSiteRecord) -> JsonValue {
    object([
        ("site_id", string(site_label(site.id))),
        ("kind", string(site.kind.as_str())),
        ("kind_components", kind_components(&site.kind)),
        ("source_id", string(site.source.as_str())),
        ("source_vintage", string(site.source_vintage.as_str())),
        ("lane", string("CoreT0T1")),
        ("location_claim_id", string(claim_id(site.loc))),
        ("operator_claim_id", site.operator.map_or(JsonValue::Null, |id| string(claim_id(id)))),
        ("declared_attributes", string(site.attrs.len())),
    ])
}

fn jurisdiction(loaded: &LoadedAtlas, inputs: &AtlasInputs, site: &CoreSiteRecord, at: DcInstant)
    -> Result<Option<AttributeView>, ReadError>
{
    if !site.attrs.contains_key("jurisdiction") { return Ok(None); }
    loaded.atlas.render_attribute(&inputs.vintage, site.id, "jurisdiction", at, RenderSink::AgentEnvelope)
        .map(Some).map_err(atlas_error)
}

fn jurisdiction_code(view: Option<&AttributeView>) -> Option<&str> {
    match view {
        Some(AttributeView { state: KnowledgeState::Known, value: AttributeValue::Category(code), .. })
            if code.scheme == "jurisdiction" => Some(&code.code),
        _ => None,
    }
}

/// One complete row and its claim travel together across byte-bounded pages.
struct Item {
    value: JsonValue,
    claims: Vec<EnvelopeClaim>,
    untrusted: Vec<(String, String)>,
    text: String,
}

fn attribute_item(
    loaded: &LoadedAtlas, inputs: &AtlasInputs, site: &CoreSiteRecord,
    name: &str, reference: &AttributeRef, at: DcInstant,
) -> Result<Item, ReadError> {
    let view = loaded.atlas.render_attribute(&inputs.vintage, site.id, name, at, RenderSink::AgentEnvelope)
        .map_err(atlas_error)?;
    let claim = loaded.atlas.site_claim(&inputs.vintage, site.id, reference.claim).map_err(atlas_error)?;
    let source = inputs.catalog.source(&reference.source).map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut projected = EnvelopeClaim::from_claim(claim, &ForecastLedger::new());
    projected.provenance.synthetic |= inputs.fixture_sources != 0;
    projected.state = view.state;
    projected.color = claim.color().meet(Color::derive_intrinsic(
        claim.evidence(), view.state, claim.repr(), claim.family(),
    ));
    // The retained claim is immutable. This is its observation-time projection,
    // with the world renderer deciding whether a value may leave the kernel.
    projected.repr = match &view.value {
        AttributeValue::Point(value) => EnvelopeClaimRepr::Interval {
            lo: Some(*value), hi: Some(*value), kind: "Enclosure".to_owned(),
        },
        AttributeValue::Interval { lo, hi, kind } => EnvelopeClaimRepr::Interval {
            lo: match lo { fdcare_claim::Bound::Finite(value) => Some(*value), fdcare_claim::Bound::Unbounded => None },
            hi: match hi { fdcare_claim::Bound::Finite(value) => Some(*value), fdcare_claim::Bound::Unbounded => None },
            kind: format!("{kind:?}"),
        },
        AttributeValue::Category(code) => EnvelopeClaimRepr::Category {
            code_class: code.scheme.clone(), value: code.code.clone(),
        },
        AttributeValue::State(state) => EnvelopeClaimRepr::StateOnly { state: state_name(*state).to_owned() },
        AttributeValue::Exact(_) => EnvelopeClaimRepr::StateOnly { state: state_name(view.state).to_owned() },
    };
    let exact = match &view.value {
        AttributeValue::Exact(value) => {
            let fdcare_claim::Representation::Projected { policy, of, .. } = claim.repr() else {
                return Err(ReadError(248, "exact atlas value lacks its authenticated projection identity".into()));
            };
            object([
                ("mantissa", string(value.mantissa())),
                ("scale", string(value.scale())),
                ("unit", string(value.unit().code())),
                ("unit_version", string(value.unit().version())),
                ("projection_policy", string(policy.as_str())),
                ("projected_from", string(claim_id(*of))),
            ])
        },
        _ => JsonValue::Null,
    };
    let basis_key = format!("atlas-basis-{}", reference.claim.as_digest().to_hex());
    let mut rights = Vec::new();
    source.rights.encode_canonical(&mut rights);
    let value = object([
        ("attribute", string(name)),
        ("claim_ref", string(&projected.id)),
        ("state", string(state_name(view.state))),
        ("access", string(view.access.as_str())),
        ("access_policy", match &view.access {
            AccessState::Forbidden { policy } => string(policy.as_str()),
            _ => JsonValue::Null,
        }),
        ("source_id", string(view.source_id.as_str())),
        ("source_vintage", string(view.source_vintage.as_str())),
        ("source_manifest", string(source.manifest)),
        ("rights_digest", string(Digest32::blake3(&rights))),
        ("lane", string("CoreT0T1")),
        ("unit", string(&view.unit)),
        ("basis_ref", string(format!("x-fdcare-untrusted/{basis_key}"))),
        ("exact_value", exact),
    ]);
    let range = match &view.value {
        AttributeValue::Point(value) => value.to_string(),
        AttributeValue::Interval { lo, hi, .. } => format!("{lo:?}..{hi:?}"),
        AttributeValue::Category(code) => format!("{}:{}", code.scheme, code.code),
        AttributeValue::Exact(value) => format!("{} * 10^-{}", value.mantissa(), value.scale()),
        AttributeValue::State(state) => state_name(*state).to_owned(),
    };
    Ok(Item {
        value,
        claims: vec![projected],
        untrusted: vec![(basis_key, view.basis)],
        text: format!("  {name}: {range} [{}; {}; {}] {}\n",
            state_name(view.state), view.unit, view.access.as_str(), claim_id(reference.claim)),
    })
}

fn search_item(loaded: &LoadedAtlas, inputs: &AtlasInputs, site: &CoreSiteRecord, at: DcInstant) -> Result<Item, ReadError> {
    let jurisdiction = jurisdiction(loaded, inputs, site, at)?;
    let code = jurisdiction_code(jurisdiction.as_ref());
    let mut claims = Vec::new();
    let mut untrusted = Vec::new();
    if let Some(reference) = site.attrs.get("jurisdiction") {
        let item = attribute_item(loaded, inputs, site, "jurisdiction", reference, at)?;
        claims = item.claims;
        untrusted = item.untrusted;
    }
    Ok(Item {
        value: object([
            ("node", node_metadata(site)),
            ("jurisdiction", code.map_or(JsonValue::Null, string)),
            ("jurisdiction_state", string(jurisdiction.as_ref().map_or("unknown", |view| state_name(view.state)))),
            ("jurisdiction_claim_ref", claims.first().map_or(JsonValue::Null, |claim| string(&claim.id))),
        ]),
        claims, untrusted,
        text: format!("{}  {}  jurisdiction={}  source={}@{}\n", site_label(site.id),
            site.kind.as_str(), code.unwrap_or("Unknown"), site.source.as_str(), site.source_vintage.as_str()),
    })
}

struct Frame<'a> {
    row: &'a VerbRow,
    parsed: &'a ParsedArgs,
    world: EnvelopeWorld,
    anchor: EnvelopeAnchor,
    inputs: &'a AtlasInputs,
    loaded: &'a LoadedAtlas,
    world_data: Digest32,
    pin: Digest32,
    at: DcInstant,
    query: &'a Query<'a>,
    node: Option<&'a CoreSiteRecord>,
    total: usize,
}

fn finish(frame: &Frame<'_>, items: &[Item], offset: usize) -> Result<Envelope, EnvelopeError> {
    let end = offset + items.len();
    let more = end < frame.total;
    let next = more.then(|| format!("atlas1:{}:{}:{end}", frame.pin, frame.at.as_micros().div_euclid(1_000_000)));
    let degraded = items.iter().flat_map(|item| &item.claims).any(|claim| claim.state == KnowledgeState::Stale);
    let mut builder = EnvelopeBuilder::new(
        &frame.row.name, if degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok },
        if degraded { 4 } else { 0 },
    ).world(frame.world.clone()).anchor(frame.anchor.clone())
        .list_page(ListPage::new(frame.query.limit, frame.parsed.cursor.clone(), next.clone(), more)?)
        .data_extension("atlas", object([
            ("profile", string(if frame.node.is_some() { "node-attributes" } else { "site-discovery" })),
            ("core_manifest_digest", string(frame.loaded.manifest)),
            ("core_content_digest", string(frame.loaded.content)),
            ("catalog_digest", string(frame.loaded.catalog)),
            ("world_data_digest", string(frame.world_data)),
            ("query_digest", string(frame.pin)),
            ("vintage", string(frame.inputs.vintage.as_str())),
            ("observed_at", string(format_unix_utc(frame.at.as_micros().div_euclid(1_000_000)))),
            ("layer", string("Observed")),
            ("lane", string("CoreT0T1")),
            ("fixture_sources", string(frame.inputs.fixture_sources)),
            ("node", frame.node.map_or(JsonValue::Null, node_metadata)),
            ("matching_rows", string(frame.total)),
            ("returned_rows", string(items.len())),
            ("ordering", string(if frame.node.is_some() { "attribute identifier" } else { "ascending opaque SiteId; no proximity ranking" })),
            ("basis", string("declared evidence in one provisioned snapshot; no national coverage, routing, operating-status or capacity inference")),
            ("rows", JsonValue::Array(items.iter().map(|item| item.value.clone()).collect())),
        ]));
    for item in items {
        for claim in &item.claims { builder = builder.add_claim(claim.clone()); }
        for (key, value) in &item.untrusted { builder = builder.untrusted_text(key.clone(), value.clone()); }
    }
    if let Some(next) = next {
        let mut argv = Vec::new();
        if let Some(site) = frame.query.site { argv.push(site_label(site)); }
        argv.extend(["--world".to_owned(), frame.parsed.world_id.clone(), "--json".to_owned()]);
        for (flag, value) in [("--kind", frame.query.kind), ("--state", frame.query.state), ("--attr", frame.query.attr)] {
            if let Some(value) = value { argv.extend([flag.to_owned(), value.to_owned()]); }
        }
        argv.extend(["--limit".to_owned(), frame.query.limit.to_string(), "--cursor".to_owned(), next]);
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd(&frame.row.name, argv),
            why: "read the next complete rows and claims at the same observation time".to_owned(),
            requires: "the same provisioned atlas, world, tenant and ledger snapshot".to_owned(),
        });
    }
    if let Some(node) = frame.node {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("claim show", vec![node.loc.as_digest().to_hex(), "--world".to_owned(), frame.parsed.world_id.clone(), "--json".to_owned()]),
            why: "inspect the separately authenticated location claim".to_owned(),
            requires: "the same provisioned world and ledger".to_owned(),
        });
    } else if let Some(item) = items.first()
        && let Some(site) = item.value.as_object().and_then(|value| value.get("node"))
            .and_then(JsonValue::as_object).and_then(|value| value.get("site_id")).and_then(JsonValue::as_str)
    {
            builder = builder.add_next_action(NextAction {
                command: fdcare_cmd("atlas node show", vec![site.to_owned(), "--world".to_owned(), frame.parsed.world_id.clone(), "--json".to_owned()]),
                why: "inspect the first matching site's factual attributes".to_owned(),
                requires: "the same provisioned atlas and ledger".to_owned(),
            });
    }
    builder.seal(DeterminismClass::Exact).build()
}

pub(super) fn handle(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str,
) -> CliResult {
    let mut sink = VecTraceSink::new();
    let mut result = match read(row, rest, parsed, regs, env, &mut sink) {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("registered atlas read refusal"),
                RaiseContext::new(detail, Locator::resource("atlas", &row.name),
                    RefusalBasis::EpistemicRule { rule: "INV-ATLAS-1-2-4-11;INV-TIME-2".into() }),
            ).expect("atlas read refusal is active at M0");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id), as_of,
                &refusal, Some(if code == 346 {
                    fdcare_cmd(&row.name, vec!["--help".into()])
                } else { fdcare_cmd("why", vec![code.to_string()]) }), parsed.json_mode, None)
        }
    };
    for event in &sink.events {
        result.trace_event.push('\n');
        result.trace_event.push_str(&event.to_jsonl());
    }
    result
}

fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, sink: &mut VecTraceSink,
) -> Result<CliResult, ReadError> {
    let query = query(row, rest, parsed)?;
    let bound = parsed.bound_world.as_ref()
        .ok_or_else(|| ReadError(345, "atlas reads require a bound world".into()))?;
    let inputs = super::atlas_source::load(env)?;
    if inputs.fixture_sources != 0 && !matches!(bound.world().kind(), WorldKind::Sim | WorldKind::Replay) {
        return Err(ReadError(308, "fixture atlas sources require a Sim or Replay world".into()));
    }
    let (mut store, cells) = read_store(env, bound.world())?;
    let tenant = store.identity().tenant().as_str().to_owned();
    let loaded = load_atlas(&mut store, &cells, AtlasReadRequest {
        artifact_root: &inputs.root, vintage: inputs.vintage.clone(),
        manifest: inputs.manifest, producer: inputs.producer, catalog: &inputs.catalog,
    }, sink).map_err(|error| ReadError(error.code(), error.to_string()))?;
    // Sample after opening the snapshot. A frozen clock cannot make later
    // committed or semantically unavailable evidence appear historical.
    let (now, _) = clock(env)?;
    let at = query.cursor.as_ref().map_or(now, |cursor| cursor.at);
    if at > now { return Err(ReadError::usage("atlas cursor observation time is in the future")); }
    if inputs.latest_source_fetched > at {
        return Err(ReadError(108, "observation time precedes an authenticated atlas source capture".into()));
    }
    let reader = LedgerReader::new(bound.world().kind());
    for (cell, _, _) in &loaded.anchor.0 {
        for record in reader.read_at_anchor(&mut store, *cell, &loaded.anchor, sink)
            .map_err(|error| ReadError(error.code(), error.to_string()))?
        {
            let upper = i128::from(record.recorded.instant_us) + i128::from(record.recorded.evidence.offset_bound_us);
            if upper > i128::from(at.as_micros()) {
                return Err(ReadError(108, "observation time precedes committed atlas evidence".into()));
            }
        }
    }
    let sites = loaded.atlas.sites(&inputs.vintage).map_err(atlas_error)?;
    for site in sites {
        for id in std::iter::once(site.loc).chain(site.operator).chain(site.attrs.values().map(|reference| reference.claim)) {
            let claim = loaded.atlas.site_claim(&inputs.vintage, site.id, id).map_err(atlas_error)?;
            if claim.time().available > at || claim.time().recorded.recorded_at > at {
                return Err(ReadError(108, "observation time precedes the atlas claim's availability".into()));
            }
        }
    }
    let world_data = *bound.descriptor().data_hash();
    let pin = query_pin(&loaded, world_data, &parsed.world_id, &tenant, inputs.vintage.as_str(), &row.name, at, &query)?;
    if query.cursor.as_ref().is_some_and(|cursor| cursor.pin != pin) {
        return Err(ReadError::usage("atlas continuation belongs to a different snapshot, world, tenant, query or observation time"));
    }
    let selected_node = query.site.map(|id| sites.iter().find(|site| site.id == id)
        .ok_or_else(|| ReadError(248, "site is absent from the selected atlas snapshot".into()))).transpose()?;
    let mut matching_sites = Vec::new();
    let mut attributes = Vec::new();
    if let Some(site) = selected_node {
        if query.attr.is_some_and(|attr| !site.attrs.contains_key(attr)) {
            return Err(ReadError(700, "attribute has no declared evidence in this snapshot".into()));
        }
        attributes = site.attrs.iter().filter(|(name, _)| query.attr.is_none_or(|attr| attr == name.as_str())).collect();
    } else {
        for site in sites {
            if query.kind.is_some_and(|kind| kind != site.kind.as_str()) { continue; }
            let jurisdiction = jurisdiction(&loaded, &inputs, site, at)?;
            let code = jurisdiction_code(jurisdiction.as_ref());
            if query.state.is_some_and(|state| match state {
                "Unknown" => code.is_some(),
                _ => code != Some(state),
            }) { continue; }
            matching_sites.push(site);
        }
        matching_sites.sort_by_key(|site| site.id);
    }
    let total = if selected_node.is_some() { attributes.len() } else { matching_sites.len() };
    let offset = query.cursor.as_ref().map_or(0, |cursor| cursor.offset);
    if offset > total { return Err(ReadError::usage("atlas continuation exceeds the result list")); }
    let frame = Frame {
        row, parsed, world: EnvelopeWorld { kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(), tenant: Some(tenant) },
        anchor: EnvelopeAnchor {
            heads: loaded.anchor.0.iter().map(|(cell, seq, digest)| AnchorHead {
                cell: cell.canonical_id().to_owned(), seq: *seq, digest: digest.to_hex(),
            }).collect(),
            as_of: Some(format_unix_utc(at.as_micros().div_euclid(1_000_000))),
            freshness: AnchorFreshness::Current,
        },
        inputs: &inputs, loaded: &loaded, world_data, pin, at, query: &query, node: selected_node, total,
    };
    let mut items = Vec::new();
    for index in offset..total.min(offset.saturating_add(query.limit as usize)) {
        let item = if let Some(site) = selected_node {
            let (name, reference) = attributes[index];
            attribute_item(&loaded, &inputs, site, name, reference, at)?
        } else { search_item(&loaded, &inputs, matching_sites[index], at)? };
        items.push(item);
        match finish(&frame, &items, offset) {
            Ok(_) => {}
            Err(error) if error.code() == 526 && error.detail().starts_with("envelope still exceeds") => {
                items.pop();
                if items.is_empty() {
                    return Err(ReadError(526, "one atlas row with its complete claim exceeds the envelope bound".into()));
                }
                break;
            }
            Err(error) => return Err(ReadError(error.code(), error.to_string())),
        }
    }
    let envelope = finish(&frame, &items, offset).map_err(|error| ReadError(error.code(), error.to_string()))?;
    let exit = envelope.exit();
    let mut text = format!("{} {}: {} matching rows, showing {}..{}\n", row.name,
        inputs.vintage.as_str(), total, offset, offset + items.len());
    if let Some(site) = selected_node {
        let _ = writeln!(text, "{} {} source={}@{} lane=CoreT0T1\nlocation claim={} operator claim={}",
            site_label(site.id), site.kind.as_str(), site.source.as_str(), site.source_vintage.as_str(),
            claim_id(site.loc), site.operator.map_or_else(|| "unavailable".into(), claim_id));
    }
    for item in &items { text.push_str(&item.text); }
    if let Some(cursor) = envelope.page().and_then(|page| page.list.as_ref()).and_then(|page| page.next_cursor.as_ref()) {
        let _ = writeln!(text, "next cursor: {cursor}");
    }
    if inputs.fixture_sources != 0 {
        let _ = writeln!(text, "Source provenance: {} explicitly labelled synthetic fixture sources.", inputs.fixture_sources);
    }
    text.push_str("This is the provisioned snapshot's evidence. Search order does not imply distance, activity or capacity.\n");
    Ok(CliResult {
        exit_code: exit,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { text },
        stderr: String::new(),
        trace_event: format!("{}\n{{\"event\":\"atlas_node_read\",\"query\":\"{}\",\"rows\":\"{}\",\"world\":\"{}\"}}",
            format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest()),
            pin, items.len(), escape_json(&parsed.world_id)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_renderer_preserves_projection_identity_and_suppresses_expired_values() {
        use std::collections::{BTreeMap, BTreeSet};
        use fdcare_claim::{
            Additivity, AoaStatus, Claim, ClaimConfidentiality, CodeClass, EpistemicStatus,
            LeafClaimInput, LeafEvidenceSource, MeasurandFamily, Producer,
            ProvenanceNode, QtySpec, Representation, SensitivityTier, Support,
            SupportUnit, TemporalSupport, Validity,
        };
        use fdcare_claim::envelope::VerifyOptions;
        use fdcare_core::ids::{MeasurandId, ProjectionPolicyId, SourceId, SubjectId, VintageRef, WorldInstance, WorldRef};
        use fdcare_core::rights::assetbase::{AssetbaseCatalog, AssetbaseCore, CatalogSource};
        use fdcare_core::rights::{InputRole, LineageNode, OdblClass, SourceRights};
        use fdcare_core::time::{Interval, RecordRef, TemporalStamp};
        use fdcare_core::units::{ExactQty, UnitRef};
        use fdcare_ledger::ledger::Anchor;
        use fdcare_world::atlas::Atlas;

        // Exercise the real in-memory kernel renderer. Persisted Projected claims
        // remain refused by FMT-CLAIM-1 until its independent codec can round-trip them.
        let at = DcInstant::from_secs(1_700_000_000).unwrap();
        let expired = DcInstant::from_secs(1_700_086_401).unwrap();
        let vintage = VintageRef::mint("synthetic-exact-v1").unwrap();
        let world = WorldRef::new(WorldKind::Replay, WorldInstance::mint("synthetic-exact-atlas").unwrap());
        let site_id = SiteId::mint(7);
        let mut site_bytes = Vec::new();
        site_id.encode_canonical(&mut site_bytes);
        let root = Digest32::blake3(b"synthetic-exact-source");
        let source = CatalogSource {
            source: SourceId::mint("synthetic-exact-source").unwrap(),
            vintage: vintage.clone(),
            manifest: Digest32::blake3(b"synthetic-exact-source-manifest"),
            access: AccessState::BulkDownload,
            rights: SourceRights::public_core(root, Digest32::blake3(b"synthetic-exact-terms")),
            lineage: LineageNode {
                inputs: vec![(root, InputRole::ValueSource)],
                transform: Digest32::blake3(b"synthetic-exact-transform"),
                odbl: OdblClass::NotDerived,
            },
        };
        let leaf = |attribute: &str, repr| Claim::derive_leaf(LeafClaimInput {
            world: world.clone(),
            subject: SubjectId::Manifest(Digest32::blake3(&site_bytes)),
            measurand: MeasurandId::mint(attribute).unwrap(),
            family: MeasurandFamily::World,
            qty: QtySpec::new("length", "m", "synthetic-register", vintage.as_str()),
            support: Support::new(SupportUnit::Site(site_id), TemporalSupport::Instant, None),
            additivity: Additivity::NonAdditive { rule: None },
            repr,
            epistemic: EpistemicStatus::KnownKnown,
            source_kind: LeafEvidenceSource::AuthenticatedRegisterLog,
            absence: None,
            uu: None,
            validity: Validity::new(at, DcInstant::from_secs(1_700_086_400).unwrap(), AoaStatus::Inside, "synthetic-exact-atlas"),
            provenance: ProvenanceNode::leaf("synthetic.exact.register", vec![], vec![]),
            confidentiality: ClaimConfidentiality::new(source.rights.clone(), BTreeSet::new(), SensitivityTier::Public, BTreeSet::new()),
            producer: Producer::Public { source: source.source.clone(), vintage: vintage.clone() },
            forecast: None,
            time: TemporalStamp {
                valid: Interval::new(at, at).unwrap(), collected: Some(at), available: at,
                recorded: RecordRef::new("CELL-ATLAS", 1, at, None).unwrap(), vintage: Some(vintage.clone()),
            },
            determinism: DeterminismClass::Exact,
            supersedes: None,
        }).unwrap();
        let location = leaf("location", Representation::Category(CodeClass::new("synthetic-location", "site-seven")));
        let original = leaf("length", Representation::Interval {
            lo: fdcare_claim::Bound::Finite(9_007_199_254_740.0),
            hi: fdcare_claim::Bound::Finite(9_007_199_254_741.0),
            kind: fdcare_claim::IntervalKind::Enclosure,
        });
        let policy = ProjectionPolicyId::mint("synthetic-exact-policy").unwrap();
        let exact = leaf("length", Representation::Projected {
            value: ExactQty::new(9_007_199_254_740_993, 3, UnitRef::new("m", 7).unwrap()).unwrap(),
            policy: policy.clone(), of: original.id(),
        });
        let reference = AttributeRef { claim: exact.id(), source: source.source.clone() };
        let site = CoreSiteRecord {
            id: site_id, kind: SiteKindTag::Cemetery, loc: location.id(), operator: None,
            attrs: BTreeMap::from([("length".to_owned(), reference.clone())]),
            source: source.source.clone(), source_vintage: vintage.clone(),
        };
        let catalog = AssetbaseCatalog::new(vec![source]).unwrap();
        let producer = Digest32::blake3(b"synthetic-exact-writer");
        let core = AssetbaseCore::build(vec![site.clone()], &catalog, producer).unwrap();
        let claims = BTreeMap::from([(location.id(), location), (exact.id(), exact)]);
        let mut atlas = Atlas::new(world.clone()).unwrap();
        atlas.import_core(vintage.clone(), &core.manifest_bytes(), core.digest(), core.content(), &catalog, &claims).unwrap();
        let loaded = LoadedAtlas {
            atlas, anchor: Anchor(Vec::new()), manifest: core.digest(),
            content: Digest32::blake3(core.content()), catalog: catalog.digest(),
        };
        let inputs = AtlasInputs {
            root: std::path::PathBuf::new(), manifest: core.digest(), vintage,
            producer, catalog, fixture_sources: 1, latest_source_fetched: at,
        };
        let item = attribute_item(&loaded, &inputs, &site, "length", &reference, at).unwrap();
        let row = item.value.as_object().unwrap();
        let value = row.get("exact_value").and_then(JsonValue::as_object).unwrap();
        for (key, expected) in [
            ("mantissa", "9007199254740993"), ("scale", "3"), ("unit", "m"),
            ("unit_version", "7"), ("projection_policy", policy.as_str()),
        ] {
            assert_eq!(value.get(key).and_then(JsonValue::as_str), Some(expected));
        }
        assert_eq!(value.get("projected_from").and_then(JsonValue::as_str), Some(claim_id(original.id()).as_str()));
        assert_eq!(row.get("claim_ref").and_then(JsonValue::as_str), Some(item.claims[0].id.as_str()));
        assert_eq!(item.claims[0].state, KnowledgeState::Known);
        assert!(item.claims[0].provenance.synthetic, "Replay fixture evidence must remain synthetic");
        let mut builder = EnvelopeBuilder::new("atlas node show", EnvelopeStatus::Ok, 0)
            .world(EnvelopeWorld { kind: world.kind(), instance: world.instance().as_str().to_owned(), tenant: None })
            .data_extension("atlas", item.value.clone()).add_claim(item.claims[0].clone());
        for (key, value) in item.untrusted { builder = builder.untrusted_text(key, value); }
        let envelope = builder.seal(DeterminismClass::Exact).build().unwrap();
        let decoded = Envelope::decode_and_verify(&envelope.to_canonical_json(), &VerifyOptions {
            require_certificate: true, ..VerifyOptions::default()
        }).unwrap();
        assert_eq!(decoded.data().get("atlas"), Some(&item.value));

        let stale = attribute_item(&loaded, &inputs, &site, "length", &reference, expired).unwrap();
        assert_eq!(stale.value.as_object().unwrap().get("exact_value"), Some(&JsonValue::Null));
        assert_eq!(stale.claims[0].state, KnowledgeState::Stale);
        assert!(matches!(&stale.claims[0].repr, EnvelopeClaimRepr::StateOnly { state } if state == "stale"));
        assert!(!stale.value.to_canonical_json().contains("9007199254740993"));
        assert!(!stale.text.contains("9007199254740993"));
    }

    #[test]
    fn site_ids_and_cursors_require_canonical_bounded_encodings() {
        assert_eq!(site_id("S-18446744073709551615").unwrap().as_u64(), u64::MAX);
        for raw in ["1", "S-01", "S-+1", "S--1", "S-", "S-18446744073709551616"] {
            assert!(site_id(raw).is_err(), "{raw}");
        }
        let pin = Digest32::blake3(b"atlas");
        let parsed = parse_cursor(&format!("atlas1:{pin}:1700000000:2")).unwrap();
        assert_eq!(parsed.pin, pin);
        assert_eq!(parsed.offset, 2);
        for suffix in ["1700000000:02", "+1700000000:2", "1700000000:-2", "1700000000:2:extra"] {
            assert!(parse_cursor(&format!("atlas1:{pin}:{suffix}")).is_err());
        }
    }
}
