//! Read-only M0 law surfaces over the persisted edition, coverage and reserved-act registries.
//!
//! The coverage document is authoritative for whether an aspect has a row. A fresh projection
//! is used only to check its bindings and enumerate missing rows; it never replaces that document.
//! Evaluation consumes an immutable CAS object in the bound partition and calls the registered
//! exact kernel through the production runtime cancellation bridge. No ledger writes occur here.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::envelope::{EnvelopeClaim, EnvelopeClaimProvenance, ListPage};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::FamilyKind;
use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::ids::{EditionId, WorldRef};
use fdcare_core::kernelctl::KernelRegistry;
use fdcare_core::money::{FaUnitRef, Money};
use fdcare_core::refusal::CommandTemplate;
use fdcare_core::registry::{TomlDocument, TomlValue, parse_toml};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    CancellationKind, CoverageGap, CoverageKey, CoverageMap, CoverageResolution, Edition,
    EditionSet, LawRefusal, LawTopic, NullLawTraceSink, ReservedLawRegistry, RuleAspect,
    TxPreneedComputation, TxPreneedEvaluation, TxPreneedQuery, VecLawTraceSink,
    basis_kind_label, decode_fmt_edition_1, edition_canonical_digest, evaluate_tx_preneed,
};
use fdcare_ledger::cas::{BoundedCasReadError, read_cas_verified_bounded};
use fdcare_ledger::ledger::{CellId, LedgerReader, NoopTraceSink};

use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, Milestone, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    WorldKind, build_refusal_cli_result, format_trace,
};

/// What the plan calls a topic, where the edition that answers has a shorter name.
const TOPIC_NAMES: [(&str, &str); 4] = [
    ("holding-clock", "holding"),
    ("preneed-deposit", "preneed"),
    ("preneed-refund", "preneed"),
    ("waiting-period", "waiting"),
];
/// Topics of a later milestone. They exist, so asking for one is no spelling mistake.
const LATER_TOPICS: [&str; 1] = ["ftc-civil-penalty"];
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_CATALOG_BYTES: usize = 8 * 1024 * 1024;
const MAX_EDITIONS: usize = 512;
const MAX_INPUT_BYTES: usize = 64 * 1024;
const MAX_PAYMENTS: usize = 256;
const PAGE_BYTES: usize = 6 * 1024;
const COMPUTABLE_ASPECT: &str = "preneed_retention_deposit_cancellation";

pub(super) struct LawCatalog {
    pub(super) editions: EditionSet,
    pub(super) coverage: CoverageMap,
    pub(super) reserved: ReservedLawRegistry,
    pub(super) kernels: KernelRegistry,
    expected_keys: BTreeSet<CoverageKey>,
    digest: Digest32,
}

impl LawCatalog {
    /// Counts the stored rows against the source-backed universe without filling any gap.
    pub(super) fn coverage_completeness(&self) -> (usize, usize) {
        (self.expected_keys.len(), self.coverage.rows().len())
    }
}

fn bad_catalog(detail: &'static str) -> ReadError {
    ReadError(526, detail.into())
}

fn law_error(error: LawRefusal) -> ReadError {
    // A malformed imported document can contain arbitrary prose. Preserve its typed refusal,
    // while avoiding propagation of that prose into the trusted envelope or the trace.
    ReadError(error.code(), format!("Law guard refused this request. {}", error.fix()))
}

fn metadata(path: &Path, directory: bool) -> Result<fs::Metadata, ReadError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| bad_catalog("cannot resolve law registry directory"))?
            .join(path)
    };
    let parts: Vec<_> = absolute.components().collect();
    let mut prefix = PathBuf::new();
    let mut result = None;
    for (index, part) in parts.iter().enumerate() {
        match part {
            Component::RootDir | Component::Normal(_) => prefix.push(part.as_os_str()),
            _ => return Err(bad_catalog("law registry path contains traversal")),
        }
        let meta = fs::symlink_metadata(&prefix)
            .map_err(|_| bad_catalog("law registry input is missing or unreadable"))?;
        let want_dir = directory || index + 1 != parts.len();
        if meta.file_type().is_symlink()
            || (want_dir && !meta.is_dir())
            || (!want_dir && !meta.is_file())
        {
            return Err(bad_catalog("law registries require ordinary files and directories"));
        }
        result = Some(meta);
    }
    result.ok_or_else(|| bad_catalog("empty law registry path"))
}

#[cfg(unix)]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

#[cfg(not(unix))]
fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

fn read_text(path: &Path) -> Result<String, ReadError> {
    let before = metadata(path, false)?;
    if before.len() > MAX_FILE_BYTES as u64 {
        return Err(bad_catalog("law registry file exceeds its byte limit"));
    }
    let file = File::open(path).map_err(|_| bad_catalog("cannot open law registry file"))?;
    let opened = file.metadata().map_err(|_| bad_catalog("cannot inspect law registry file"))?;
    if !same_file(&before, &opened) {
        return Err(bad_catalog("law registry file changed while opening"));
    }
    let mut bytes = Vec::with_capacity(before.len() as usize);
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| bad_catalog("cannot read law registry file"))?;
    let after = metadata(path, false)?;
    if bytes.len() > MAX_FILE_BYTES
        || !same_file(&opened, &after)
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
    {
        return Err(bad_catalog("law registry file changed during the read"));
    }
    String::from_utf8(bytes).map_err(|_| bad_catalog("law registry text is not UTF-8"))
}

/// Shared by the rule commands and the live law-pack probe. No built-in synthetic fixture is
/// used as a substitute for a missing, corrupt or stale operator registry.
pub(super) fn load_catalog(env: &CliEnv) -> Result<LawCatalog, ReadError> {
    let directory = env.law_registry_dir()?;
    let mut pending = vec![(directory.join("editions"), 0usize)];
    let mut paths = Vec::new();
    let mut directories = 0;
    while let Some((path, depth)) = pending.pop() {
        directories += 1;
        if directories > MAX_EDITIONS {
            return Err(bad_catalog("edition directory count exceeds its limit"));
        }
        metadata(&path, true)?;
        for entry in fs::read_dir(path).map_err(|_| bad_catalog("cannot read edition directory"))? {
            let path = entry.map_err(|_| bad_catalog("cannot read edition entry"))?.path();
            let meta = fs::symlink_metadata(&path)
                .map_err(|_| bad_catalog("cannot inspect edition entry"))?;
            if meta.file_type().is_symlink() {
                return Err(bad_catalog("edition registry cannot contain symlinks"));
            }
            if meta.is_dir() && depth < 4 {
                pending.push((path, depth + 1));
            } else if meta.is_file() && path.extension().is_some_and(|ext| ext == "toml") {
                paths.push(path);
            } else {
                return Err(bad_catalog("unexpected or deeply nested edition entry"));
            }
            if paths.len() + pending.len() > MAX_EDITIONS {
                return Err(bad_catalog("edition count exceeds its limit"));
            }
        }
    }
    if paths.is_empty() {
        return Err(ReadError(110, "law pack contains no persisted editions".into()));
    }
    paths.sort();
    let mut total_bytes = 0;
    let mut editions = Vec::new();
    for path in paths {
        let raw = read_text(&path)?;
        total_bytes += raw.len();
        if total_bytes > MAX_CATALOG_BYTES {
            return Err(bad_catalog("edition registry exceeds its total byte limit"));
        }
        editions.push(decode_fmt_edition_1(&raw).map_err(law_error)?);
    }
    editions.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
    let editions = EditionSet::from_editions(editions).map_err(law_error)?;
    let coverage = CoverageMap::from_toml(&read_text(&directory.join("coverage.toml"))?)
        .map_err(law_error)?;
    let reserved = ReservedLawRegistry::from_toml(
        &read_text(&directory.join("reserved_acts.toml"))?,
        &read_text(&directory.join("interlocks.toml"))?,
    )
    .map_err(law_error)?;
    let kernels = KernelRegistry::from_toml(
        &read_text(&directory.join("kernels.toml"))?,
        &read_text(&directory.join("lifts.toml"))?,
        Milestone::M0,
    )
    .map_err(|_| bad_catalog("kernel registry failed validation"))?;
    // The persisted map has one row per key; an edition set may additionally contain dated
    // predecessors/successors. Enumerate their union, and validate each present binding against
    // the exact source edition it names, without manufacturing a replacement coverage map.
    let reserved_coverage = CoverageMap::build_from_registries(
        &EditionSet::new(), &reserved, &mut NullLawTraceSink,
    ).map_err(law_error)?;
    let mut expected_keys: BTreeSet<_> = reserved_coverage.keys().into_iter().collect();
    for edition in editions.editions() {
        if edition.topic.as_str() == "reserved-acts" {
            return Err(bad_catalog("edition cannot replace the reserved-act namespace"));
        }
        for aspect in edition.aspects.keys() {
            expected_keys.insert(CoverageKey::new(
                edition.jurisdiction.clone(), edition.topic.clone(), aspect.clone(),
            ).map_err(law_error)?);
        }
    }
    for (key, row) in coverage.rows() {
        if key.topic.as_str() == "reserved-acts" {
            if reserved_coverage.get_exact(key) != Some(row) {
                return Err(bad_catalog("persisted reserved coverage differs from its registry"));
            }
            continue;
        }
        let edition = row.edition_id.as_ref().and_then(|id| {
            editions.editions().iter().find(|edition| &edition.id == id)
        }).ok_or_else(|| bad_catalog("coverage row does not name a loaded source edition"))?;
        let aspect = edition.aspects.get(&key.aspect)
            .ok_or_else(|| bad_catalog("coverage aspect is absent from its source edition"))?;
        if key.jurisdiction != edition.jurisdiction || key.topic != edition.topic {
            return Err(bad_catalog("coverage row jurisdiction or topic differs from its edition"));
        }
        let expected = fdcare_law::CoverageRow {
            id: key.canonical_row_id(), key: key.clone(), aspect_class: aspect.clone(),
            edition_id: Some(edition.id.clone()),
            edition_digest: Some(edition_canonical_digest(edition).map_err(law_error)?),
            verification_label: edition.verification.label().into(),
            effective: Some(edition.effective), verified_to: Some(edition.verified_to),
            basis_kind: None, persona_class: None,
        };
        if row != &expected {
            return Err(bad_catalog("persisted coverage row does not match its source edition"));
        }
    }
    let mut identity = String::from("fdcare:rules-catalog:v1\0");
    identity.push_str(&coverage.digest().to_hex());
    identity.push_str(&reserved.digest().to_hex());
    for edition in editions.editions() {
        identity.push_str(&edition_canonical_digest(edition).map_err(law_error)?.to_hex());
        if let Some(kernel) = &edition.kernel {
            let registered = kernels.lookup(kernel.as_str())
                .map_err(|_| ReadError(242, "edition refers to an unregistered kernel".into()))?;
            identity.push_str(&registered.closure().to_hex());
        }
    }
    Ok(LawCatalog {
        editions, coverage, reserved, kernels, expected_keys,
        digest: Digest32::blake3(identity.as_bytes()),
    })
}

fn string(value: impl ToString) -> JsonValue {
    JsonValue::Str(value.to_string())
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut out = JsonObject::new();
    for (key, value) in fields {
        out.insert(key, value);
    }
    JsonValue::Object(out)
}

fn gap_name(gap: &CoverageGap) -> &'static str {
    match gap {
        CoverageGap::EditionUnverified => "EditionUnverified",
        CoverageGap::EditionMissing => "EditionMissing",
        CoverageGap::EditionStale => "EditionStale",
        CoverageGap::SourceUnread => "SourceUnread",
        CoverageGap::ClockSemanticsUnread => "ClockSemanticsUnread",
        CoverageGap::ParameterMissing { .. } => "ParameterMissing",
        CoverageGap::JurisdictionUnsupported => "JurisdictionUnsupported",
        CoverageGap::RowMissing { .. } => "RowMissing",
        CoverageGap::ReservedActRequired { .. } => "ReservedActRequired",
        CoverageGap::WorldNotAdmitted { .. } => "WorldNotAdmitted",
    }
}

fn aspect_json(aspect: &RuleAspect) -> JsonValue {
    match aspect {
        RuleAspect::Computable { kernel, inputs } => object([
            ("classification", string("Computable")),
            ("kernel", string(kernel.as_str())),
            ("inputs", string(inputs.as_str())),
        ]),
        RuleAspect::Reserved { reference } => object([
            ("classification", string("Reserved")),
            ("act", string(reference.as_str())),
            ("executing_verbs", JsonValue::Array(Vec::new())),
        ]),
        RuleAspect::Indeterminate { reason } => object([
            ("classification", string("Indeterminate")),
            ("reason", string(gap_name(reason))),
        ]),
    }
}

fn date(raw: &str) -> Result<CivilDate, ReadError> {
    let bytes = raw.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-'
        || bytes.iter().enumerate().any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
    {
        return Err(ReadError::usage("law dates must be valid YYYY-MM-DD civil dates"));
    }
    CivilDate::new(
        raw[..4].parse().map_err(|_| ReadError::usage("invalid law year"))?,
        raw[5..7].parse().map_err(|_| ReadError::usage("invalid law month"))?,
        raw[8..].parse().map_err(|_| ReadError::usage("invalid law day"))?,
    )
    .map_err(|_| ReadError::usage("invalid law civil date"))
}

fn query_date(raw: Option<&str>, now: DcInstant) -> Result<CivilDate, ReadError> {
    match raw {
        Some(raw) => date(raw),
        None => CivilDate::from_unix_days(now.as_micros().div_euclid(86_400_000_000))
            .map_err(|_| ReadError(248, "UTC clock is outside the supported civil date range".into())),
    }
}

fn required<'a>(parsed: &'a ParsedArgs, flag: &str) -> Result<&'a str, ReadError> {
    parsed.law_arg(flag).ok_or_else(|| ReadError::usage("required law option is missing; inspect verb help"))
}

fn bound(parsed: &ParsedArgs) -> Result<&WorldRef, ReadError> {
    parsed.bound_world.as_ref().map(|bound| bound.world())
        .ok_or_else(|| ReadError(345, "rules reads require a bound world".into()))
}

fn base(row: &VerbRow, world: &WorldRef, as_of: &str, degraded: bool) -> EnvelopeBuilder {
    EnvelopeBuilder::new(
        row.name.as_str(),
        if degraded { EnvelopeStatus::Degraded } else { EnvelopeStatus::Ok },
        if degraded { 4 } else { 0 },
    )
    .world(EnvelopeWorld {
        kind: world.kind(), instance: world.instance().as_str().to_owned(), tenant: None,
    })
    .anchor(EnvelopeAnchor {
        heads: Vec::new(), as_of: Some(as_of.into()), freshness: AnchorFreshness::Current,
    })
}

struct Reply {
    builder: EnvelopeBuilder,
    text: String,
    degraded: bool,
}

pub(super) fn handle(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, regs: &CliRegistries,
    env: &CliEnv, as_of: &str,
) -> CliResult {
    let mut sink = VecLawTraceSink::new();
    let result = read(row, rest, parsed, env, &mut sink).and_then(|reply| {
        let exit = if reply.degraded { 4 } else { 0 };
        let envelope = reply.builder.seal(DeterminismClass::Exact).build()
            .map_err(|e| ReadError(e.code(), "cannot encode the bounded rule result".into()))?;
        Ok(CliResult {
            exit_code: exit,
            stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else { reply.text },
            stderr: String::new(),
            trace_event: format_trace(&row.name, exit, None, None, &parsed.world_id, regs.catalog.refusals_digest()),
        })
    });
    let mut result = match result {
        Ok(result) => result,
        Err(ReadError(code, detail)) => {
            let refusal = regs.catalog.raise(
                RefusalCode::new(code).expect("law read refusal code"),
                RaiseContext::new(detail, Locator::resource("law", &row.name),
                    RefusalBasis::EpistemicRule { rule: "G-LAW-EDITION".into() }),
            ).expect("law read refusal exists in catalogue");
            build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id), as_of,
                &refusal, corrected(row, parsed, env, code), parsed.json_mode, None)
        }
    };
    for (index, event) in sink.events.iter().enumerate() {
        result.trace_event.push('\n');
        result.trace_event.push_str(&event.to_jsonl(index, "rules_read", &row.name));
    }
    result
}

fn edition_topic(topic: &str) -> &str {
    TOPIC_NAMES.iter().find(|(name, _)| *name == topic).map_or(topic, |(_, edition)| *edition)
}

fn has_topic(catalog: &LawCatalog, topic: &str) -> bool {
    catalog.editions.editions().iter().any(|edition| edition.topic.as_str() == topic)
}

/// The name closest to `topic` among those with an edition in this jurisdiction.
fn nearest_topic<'a>(
    topic: &str, jurisdiction: &fdcare_law::Jurisdiction, catalog: &'a LawCatalog,
) -> Option<&'a str> {
    let topics: BTreeSet<&str> = catalog.editions.editions().iter()
        .filter(|edition| edition.jurisdiction == *jurisdiction)
        .map(|edition| edition.topic.as_str()).collect();
    let names = TOPIC_NAMES.iter()
        .filter(|(_, edition)| topics.contains(edition)).map(|(name, _)| *name);
    topics.iter().copied().chain(names)
        .min_by_key(|name| (damerau_levenshtein(topic, name), *name))
}

/// The same read with the closest topic, when no edition has the one asked for.
fn corrected(row: &VerbRow, parsed: &ParsedArgs, env: &CliEnv, code: u16) -> Option<CommandTemplate> {
    if code != 346 || row.id != "verb-rules-show" {
        return None;
    }
    let jurisdiction = required(parsed, "--jur").ok()?;
    let topic = required(parsed, "--topic").ok()?;
    let catalog = load_catalog(env).ok()?;
    if has_topic(&catalog, edition_topic(topic)) {
        return None;
    }
    let place = fdcare_law::Jurisdiction::parse(jurisdiction).ok()?;
    let mut args = ["--jur", jurisdiction, "--topic", nearest_topic(topic, &place, &catalog)?]
        .map(str::to_owned).to_vec();
    if let Some(date) = parsed.law_arg("--date") {
        args.extend(["--date", date].map(str::to_owned));
    }
    Some(fdcare_cmd("rules show", args))
}

fn read(
    row: &VerbRow, rest: &[String], parsed: &ParsedArgs, env: &CliEnv, sink: &mut VecLawTraceSink,
) -> Result<Reply, ReadError> {
    if !rest.is_empty() {
        return Err(ReadError::usage("rules reads accept named options only"));
    }
    let world = bound(parsed)?;
    if world.kind() == WorldKind::Real {
        return Err(ReadError(325, "Real deployment is closed".into()));
    }
    let (now, as_of) = clock(env)?;
    let catalog = load_catalog(env)?;
    match row.id.as_str() {
        "verb-rules-show" => show(row, parsed, &catalog, world, now, &as_of, sink),
        "verb-rules-coverage" => coverage(row, parsed, &catalog, world, now, &as_of, sink),
        "verb-rules-evaluate" => evaluate(row, parsed, env, &catalog, world, now, &as_of, sink),
        _ => Err(ReadError::usage("unrecognized law read verb")),
    }
}

fn show(
    row: &VerbRow, parsed: &ParsedArgs, catalog: &LawCatalog, world: &WorldRef,
    now: DcInstant, as_of: &str, sink: &mut VecLawTraceSink,
) -> Result<Reply, ReadError> {
    let jurisdiction = fdcare_law::Jurisdiction::parse(required(parsed, "--jur")?)
        .map_err(|_| ReadError::usage("invalid jurisdiction slug"))?;
    let asked = required(parsed, "--topic")?;
    if LATER_TOPICS.contains(&asked) {
        return Err(ReadError(524, format!("law topic '{asked}' belongs to M1, above the active milestone M0")));
    }
    let topic = edition_topic(asked);
    if !has_topic(catalog, topic) {
        let nearest = nearest_topic(asked, &jurisdiction, catalog)
            .map_or(String::new(), |name| format!(" the nearest is '{name}';"));
        return Err(ReadError(346, format!(
            "unknown law topic;{nearest} use rules coverage to inspect available topics")));
    }
    let topic = LawTopic::parse(topic).map_err(law_error)?;
    let at = query_date(parsed.law_arg("--date"), now)?;
    let edition = catalog.editions.resolve(&jurisdiction, &topic, at).map_err(law_error)?;
    let admission = edition.check_world_admission(world, sink).map_err(law_error)?;
    let card = edition.show_summary().map_err(law_error)?;
    let degraded = matches!(admission, fdcare_law::WorldAdmission::Indeterminate { .. });
    let mut data = JsonObject::new();
    for (key, value) in [
        ("edition", card.edition_id), ("jurisdiction", card.jurisdiction),
        ("topic", card.topic), ("effective_from", card.effective_from.to_string()),
        ("verified_to", card.verified_to.to_string()), ("verification", card.verification),
        ("status", card.status), ("aggregation", card.aggregation),
        ("edition_digest", card.canonical_digest.to_hex()), ("as_of", at.to_string()),
    ] {
        data.insert(key, string(value));
    }
    data.insert("effective_to", card.effective_to.map_or(JsonValue::Null, string));
    let closure = card.kernel.as_deref().map(|id| catalog.kernels.lookup(id))
        .transpose().map_err(|_| ReadError(242, "edition kernel is unregistered".into()))?;
    data.insert("kernel", card.kernel.map_or(JsonValue::Null, string));
    data.insert("kernel_closure", closure.map_or(JsonValue::Null, |kernel| string(kernel.closure().to_hex())));
    data.insert("kats", JsonValue::Array(card.kat_ids.into_iter().map(string).collect()));
    data.insert("aspects", JsonValue::Array(edition.aspects.iter().map(|(name, aspect)| {
        object([("aspect", string(name)), ("rule", aspect_json(aspect))])
    }).collect()));
    data.insert("world_admission", string(if degraded { "Indeterminate" } else { "Admitted" }));
    if let fdcare_law::WorldAdmission::Indeterminate { reason, .. } = admission {
        data.insert("reason", string(gap_name(&reason)));
    }
    let citation_bytes: usize = card.citations.iter().map(String::len).sum();
    if citation_bytes > PAGE_BYTES || edition.aspects.len() > 64 {
        return Err(bad_catalog("edition display exceeds the bounded result size"));
    }
    let text = format!(
        "{} {} {} verification={} date={}\n{}\n",
        edition.id.as_str(), edition.jurisdiction.as_str(), edition.topic.as_str(),
        edition.verification.label(), at, card.citations.join("\n"),
    );
    Ok(Reply {
        builder: base(row, world, as_of, degraded)
            .data_extension("rules", JsonValue::Object(data))
            .untrusted_value("citations", JsonValue::Array(card.citations.into_iter().map(string).collect())),
        text, degraded,
    })
}

fn page(
    parsed: &ParsedArgs, digest: Digest32, rows: &[JsonValue],
) -> Result<(Vec<JsonValue>, ListPage), ReadError> {
    let limit = parsed.limit.as_deref().unwrap_or("50").parse::<u32>()
        .ok().filter(|n| (1..=1000).contains(n))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let offset = if let Some(cursor) = &parsed.cursor {
        let (pin, raw) = cursor.split_once(':')
            .ok_or_else(|| ReadError::usage("invalid rules continuation cursor"))?;
        if pin != digest.to_hex() {
            return Err(ReadError::usage("rules cursor belongs to a different query or registry snapshot"));
        }
        let n = raw.parse::<usize>().map_err(|_| ReadError::usage("invalid rules cursor offset"))?;
        if n.to_string() != raw { return Err(ReadError::usage("noncanonical rules cursor offset")); }
        n
    } else { 0 };
    if offset > rows.len() { return Err(ReadError::usage("rules cursor exceeds the result list")); }
    let mut selected = Vec::new();
    let mut bytes = 0;
    for row in rows.iter().skip(offset).take(limit as usize) {
        let size = row.to_canonical_json().len();
        if size > PAGE_BYTES { return Err(bad_catalog("law result row exceeds its byte limit")); }
        if bytes + size > PAGE_BYTES { break; }
        selected.push(row.clone());
        bytes += size;
    }
    let end = offset + selected.len();
    let more = end < rows.len();
    let page = ListPage::new(limit, parsed.cursor.clone(),
        more.then(|| format!("{}:{end}", digest.to_hex())), more)
        .map_err(|_| ReadError::usage("invalid rules page"))?;
    Ok((selected, page))
}

fn resolution_json(resolution: &CoverageResolution, catalog: &LawCatalog) -> JsonValue {
    let row = catalog.coverage.get_exact(&resolution.key);
    object([
        ("id", string(resolution.key.canonical_row_id())),
        ("topic", string(resolution.key.topic.as_str())),
        ("aspect", string(&resolution.key.aspect)),
        ("rule", aspect_json(&resolution.aspect)),
        ("edition", resolution.edition_id.as_ref().map_or(JsonValue::Null, |id| string(id.as_str()))),
        ("edition_digest", resolution.row_digest.map_or(JsonValue::Null, |digest| string(digest.to_hex()))),
        ("verification", row.map_or(JsonValue::Null, |row| string(&row.verification_label))),
        ("coverage_row_present", JsonValue::Bool(row.is_some())),
    ])
}

fn resolve_catalog_coverage(
    catalog: &LawCatalog, key: &CoverageKey, at: CivilDate, world: &WorldRef,
    sink: &mut VecLawTraceSink,
) -> Result<CoverageResolution, ReadError> {
    let mut resolution = catalog.coverage.resolve_aspect(
        &key.jurisdiction, &key.topic, &key.aspect, at, world, sink,
    ).map_err(law_error)?;
    if resolution.is_computable() {
        // The stored projection intentionally has no lifecycle status. Its already-checked
        // source binding must also admit this date/world before coverage offers computation.
        let edition = resolution.edition_id.as_ref().and_then(|id| {
            catalog.editions.editions().iter().find(|edition| &edition.id == id)
        }).ok_or_else(|| bad_catalog("computable coverage has no loaded source edition"))?;
        edition.check_date_admissible(at).map_err(law_error)?;
        if let fdcare_law::WorldAdmission::Indeterminate { reason, fix } =
            edition.check_world_admission(world, sink).map_err(law_error)?
        {
            resolution.aspect = RuleAspect::Indeterminate { reason };
            resolution.fix = Some(fix);
        }
    }
    Ok(resolution)
}

fn coverage(
    row: &VerbRow, parsed: &ParsedArgs, catalog: &LawCatalog, world: &WorldRef,
    now: DcInstant, as_of: &str, sink: &mut VecLawTraceSink,
) -> Result<Reply, ReadError> {
    let jurisdiction = fdcare_law::Jurisdiction::parse(required(parsed, "--jur")?)
        .map_err(|_| ReadError::usage("invalid jurisdiction slug"))?;
    let at = query_date(parsed.law_arg("--as-of"), now)?;
    let mut keys: BTreeSet<CoverageKey> = catalog.expected_keys.iter()
        .filter(|key| key.jurisdiction == jurisdiction && key.topic.as_str() != "reserved-acts")
        .cloned()
        .collect();
    if keys.is_empty() {
        keys.insert(CoverageKey::new(jurisdiction.clone(), LawTopic::parse("coverage").map_err(law_error)?, "jurisdiction")
            .map_err(law_error)?);
    }
    let mut resolutions = Vec::new();
    for key in keys {
        resolutions.push(resolve_catalog_coverage(catalog, &key, at, world, sink)?);
    }
    let mut topics = Vec::new();
    for topic in resolutions.iter().map(|r| r.key.topic.as_str()).collect::<BTreeSet<_>>() {
        let editions: Vec<_> = catalog.editions.editions().iter()
            .filter(|e| e.jurisdiction == jurisdiction && e.topic.as_str() == topic).collect();
        topics.push(object([
            ("topic", string(topic)), ("editions", string(editions.len())),
            ("verified_editions", string(editions.iter().filter(|e| e.verification.is_verified()).count())),
            ("computable", string(resolutions.iter().filter(|r| r.key.topic.as_str() == topic && r.is_computable()).count())),
            ("reserved", string(resolutions.iter().filter(|r| r.key.topic.as_str() == topic && r.is_reserved()).count())),
            ("indeterminate", string(resolutions.iter().filter(|r| r.key.topic.as_str() == topic && r.is_indeterminate()).count())),
        ]));
    }
    let reserved: Vec<_> = catalog.reserved.rows().iter().map(|act| object([
        ("act", string(act.id.as_str())), ("jurisdiction", string(act.jurisdiction.as_str())),
        ("basis", string(basis_kind_label(&act.basis))), ("persona", string(act.persona.as_str())),
        ("legal_status", string(format!("{:?}", act.legal_status))),
        ("stages", JsonValue::Array(act.stages.iter().map(string).collect())),
        ("executing_verbs", JsonValue::Array(Vec::new())),
    ])).collect();
    if reserved.iter().map(|r| r.to_canonical_json().len()).sum::<usize>() > 12 * 1024 {
        return Err(bad_catalog("reserved-act display exceeds its bounded result size"));
    }
    let rows: Vec<_> = resolutions.iter().map(|r| resolution_json(r, catalog)).collect();
    let pin = Digest32::blake3(format!("{}:{}:{}:{}", catalog.digest, jurisdiction.as_str(), at, parsed.world_id).as_bytes());
    let (rows, page) = page(parsed, pin, &rows)?;
    let gaps: BTreeSet<_> = resolutions.iter().filter_map(|r| r.coverage_gap().map(gap_name)).collect();
    let degraded = !gaps.is_empty();
    let data = object([
        ("jurisdiction", string(jurisdiction.as_str())), ("as_of", string(at)),
        ("coverage_digest", string(catalog.coverage.digest().to_hex())),
        ("reserved_registry_digest", string(catalog.reserved.digest().to_hex())),
        ("topics", JsonValue::Array(topics)), ("rows", JsonValue::Array(rows)),
        ("aspect_count", string(resolutions.len())),
        ("gaps", JsonValue::Array(gaps.iter().map(string).collect())),
        ("reserved_act_count", string(reserved.len())), ("reserved_acts", JsonValue::Array(reserved)),
        ("caveats", JsonValue::Array(vec![string("Non-Verified editions compute in Sim only"), string("Reserved determinations require a human act; no agent executing verbs exist")])),
    ]);
    let mut text = format!("rules coverage {} at {}: {} aspects; {} reserved acts\n", jurisdiction.as_str(), at, resolutions.len(), catalog.reserved.rows().len());
    for resolution in &resolutions {
        text.push_str(&format!("{}/{} {}\n", resolution.key.topic.as_str(), resolution.key.aspect,
            if resolution.is_computable() { "Computable" } else if resolution.is_reserved() { "Reserved" } else { "Indeterminate" }));
    }
    Ok(Reply { builder: base(row, world, as_of, degraded).data_extension("rules", data).list_page(page), text, degraded })
}

fn input_text<'a>(document: &'a TomlDocument, key: &str) -> Result<&'a str, ReadError> {
    document.get(key).and_then(TomlValue::as_str)
        .ok_or_else(|| ReadError::usage("rules input field is missing or has the wrong type"))
}

fn minor(raw: &str) -> Result<Money, ReadError> {
    let value = raw.parse::<i128>().map_err(|_| ReadError::usage("money inputs require exact decimal minor-unit strings"))?;
    if value < 0 || value.to_string() != raw {
        return Err(ReadError::usage("money inputs require canonical non-negative minor-unit strings"));
    }
    Ok(Money::from_minor(FaUnitRef::usd(), value))
}

fn inputs(raw: &[u8], edition: &Edition) -> Result<TxPreneedQuery, ReadError> {
    let raw = std::str::from_utf8(raw).map_err(|_| ReadError::usage("rules input object is not UTF-8"))?;
    let document = parse_toml(raw).map_err(|_| ReadError::usage("rules input object is not valid TOML"))?;
    let fields = ["schema", "edition", "as_of", "currency", "contract_price_minor", "payments_minor", "earnings_minor", "cancellation"];
    if document.root.len() != fields.len() || document.root.keys().any(|key| !fields.contains(&key.as_str())) {
        return Err(ReadError::usage("rules inputs require exactly the fdcare.rules_inputs/1 fields"));
    }
    if input_text(&document, "schema")? != "fdcare.rules_inputs/1"
        || input_text(&document, "edition")? != edition.id.as_str()
        || input_text(&document, "currency")? != "USD"
    {
        return Err(ReadError::usage("rules input schema, edition or currency does not match this evaluation"));
    }
    let raw_payments = document.get("payments_minor").and_then(TomlValue::as_array)
        .ok_or_else(|| ReadError::usage("payments_minor must be an array of exact decimal strings"))?;
    if raw_payments.is_empty() || raw_payments.len() > MAX_PAYMENTS {
        return Err(ReadError::usage("rules inputs require between 1 and 256 payments"));
    }
    let payments = raw_payments.iter().map(|payment| {
        payment.as_str().ok_or_else(|| ReadError::usage("payments must be exact decimal strings")).and_then(minor)
    }).collect::<Result<Vec<_>, _>>()?;
    let cancellation = match input_text(&document, "cancellation")? {
        "PurchaserStandard" => CancellationKind::PurchaserStandard,
        "PurchaserFirstYear" => CancellationKind::PurchaserFirstYear,
        "SellerSolicited" => CancellationKind::SellerSolicited,
        _ => return Err(ReadError::usage("unknown cancellation kind in rules inputs")),
    };
    Ok(TxPreneedQuery {
        as_of: date(input_text(&document, "as_of")?)?,
        contract_price: minor(input_text(&document, "contract_price_minor")?)?,
        payments, earnings: minor(input_text(&document, "earnings_minor")?)?, cancellation,
    })
}

fn money(value: &Money) -> JsonValue {
    object([("minor", string(value.mantissa())), ("currency", string("USD")), ("unit", string("USD-cent")), ("scale", string("2"))])
}

fn money_claim(name: &str, value: &Money, result: &TxPreneedComputation, input: Digest32, as_of: &str) -> Result<EnvelopeClaim, ReadError> {
    if value.mantissa().unsigned_abs() > (1_u128 << 53) {
        return Err(ReadError(107, "exact money exceeds the numeric envelope claim range".into()));
    }
    EnvelopeClaim::new_interval(
        format!("rules-{name}-{input}"), "USD-cent", result.edition_id.as_str(), as_of,
        EvidenceClass::Derived, Color::Green, KnowledgeState::Known, FamilyKind::World,
        CalibrationFlag::Uncalibrated, None, None,
        Some(value.mantissa() as f64), Some(value.mantissa() as f64), "Enclosure",
        EnvelopeClaimProvenance::synthetic(
            vec![input.to_hex(), result.edition_digest.to_hex(), result.output_digest.to_hex()],
            Some(result.edition_id.as_str().to_owned()), vec!["rules-evaluate".into()],
        ),
    ).map_err(|e| ReadError(e.code(), "cannot represent exact law output as a typed claim".into()))
}

#[allow(clippy::too_many_arguments)]
fn evaluate(
    row: &VerbRow, parsed: &ParsedArgs, env: &CliEnv, catalog: &LawCatalog, world: &WorldRef,
    now: DcInstant, as_of: &str, sink: &mut VecLawTraceSink,
) -> Result<Reply, ReadError> {
    let id = EditionId::mint(required(parsed, "--edition")?)
        .map_err(|_| ReadError::usage("invalid edition identity"))?;
    let edition = catalog.editions.editions().iter().find(|edition| edition.id == id)
        .ok_or_else(|| ReadError(110, "edition is not present in the loaded law pack".into()))?;
    if edition.kernel.as_ref().is_none_or(|id| id.as_str() != fdcare_law::TX_PRENEED_KERNEL_ID) {
        return Err(ReadError(242, "no supported read kernel is registered for this edition".into()));
    }
    let raw = required(parsed, "--inputs")?;
    if raw.len() != 64 || !raw.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(ReadError::usage("--inputs requires a 64-character lowercase immutable CAS digest"));
    }
    let input = Digest32::from_hex(raw).map_err(|_| ReadError::usage("invalid CAS input digest"))?;
    let (mut store, cells) = read_store(env, world)?;
    // A <=64 KiB payload needs at most one canonical 4 MiB-format chunk. Apply both
    // limits at the storage boundary, before reading any oversized body or traversing chunks.
    let bytes = read_cas_verified_bounded(
        &store, world.kind(), CellId::Quarantine, input, MAX_INPUT_BYTES, 1,
    ).map_err(|error| match error {
        BoundedCasReadError::LimitExceeded => ReadError::usage("rules input exceeds its 64 KiB or one-chunk limit"),
        BoundedCasReadError::Ledger(error) => ReadError(error.code(), "rules input CAS verification failed".into()),
    })?;
    let query = inputs(&bytes, edition)?;
    edition.check_date_admissible(query.as_of).map_err(law_error)?;
    let resolution = catalog.coverage.resolve_aspect(
        &edition.jurisdiction, &edition.topic, COMPUTABLE_ASPECT, query.as_of, world, sink,
    ).map_err(law_error)?;
    let evaluation = match &resolution.aspect {
        RuleAspect::Computable { kernel, .. } => {
            let digest = edition_canonical_digest(edition).map_err(law_error)?;
            if resolution.edition_id.as_ref() != Some(&edition.id)
                || resolution.row_digest != Some(digest)
            {
                return Err(ReadError(116, "computable coverage is bound to a different edition".into()));
            }
            let registered = catalog.kernels.lookup(kernel.as_str())
                .map_err(|_| ReadError(242, "law kernel is not registered".into()))?;
            fdcare_runtime::regions::run_exact_read(registered, now, MAX_PAYMENTS as u64 + 16, |ctl| {
                evaluate_tx_preneed(edition, world, &query, ctl, sink)
            }).map_err(|e| ReadError(e.code(), "exact law runtime refused this evaluation".into()))?
                .map_err(law_error)?
        }
        RuleAspect::Indeterminate { reason } => TxPreneedEvaluation::Indeterminate {
            edition_id: edition.id.clone(), edition_digest: edition_canonical_digest(edition).map_err(law_error)?,
            verification_label: edition.verification.label(), reason: reason.clone(), fix: reason.fix_text(),
        },
        RuleAspect::Reserved { reference } => {
            let reason = CoverageGap::ReservedActRequired { act_id: reference.as_str().to_owned() };
            TxPreneedEvaluation::Indeterminate {
                edition_id: edition.id.clone(), edition_digest: edition_canonical_digest(edition).map_err(law_error)?,
                verification_label: edition.verification.label(), fix: reason.fix_text(), reason,
            }
        }
    };
    let anchor = LedgerReader::new(world.kind()).snapshot_closed_anchor(&mut store, &cells, &mut NoopTraceSink)
        .map_err(|e| ReadError(e.code(), "rules input snapshot is not dependency-closed".into()))?;
    let heads = anchor.0.into_iter().map(|(cell, seq, digest)| AnchorHead {
        cell: cell.canonical_id().into(), seq, digest: digest.to_hex(),
    }).collect();
    let degraded = matches!(evaluation, TxPreneedEvaluation::Indeterminate { .. });
    let mut builder = base(row, world, as_of, degraded)
        .world(EnvelopeWorld { kind: world.kind(), instance: world.instance().as_str().into(), tenant: Some(store.identity().tenant().as_str().into()) })
        .anchor(EnvelopeAnchor { heads, as_of: Some(as_of.into()), freshness: AnchorFreshness::Current });
    let mut data = JsonObject::new();
    data.insert("inputs_ref", string(input.to_hex()));
    data.insert("coverage_digest", string(catalog.coverage.digest().to_hex()));
    data.insert("as_of", string(query.as_of));
    let text;
    match evaluation {
        TxPreneedEvaluation::Indeterminate { edition_id, edition_digest, verification_label, reason, .. } => {
            data.insert("status", string("Indeterminate"));
            data.insert("edition", string(edition_id.as_str()));
            data.insert("edition_digest", string(edition_digest.to_hex()));
            data.insert("verification", string(verification_label));
            data.insert("reason", string(gap_name(&reason)));
            data.insert("result", JsonValue::Null);
            text = format!("{} {}: Indeterminate ({})\n", edition_id.as_str(), verification_label, gap_name(&reason));
        }
        TxPreneedEvaluation::Computed(result) => {
            for (key, value) in [
                ("status", "Computed".to_owned()), ("edition", result.edition_id.as_str().to_owned()),
                ("edition_digest", result.edition_digest.to_hex()), ("verification", result.verification_label.to_owned()),
                ("kernel", result.kernel_id.as_str().to_owned()), ("kernel_closure", result.kernel_closure.to_hex()),
                ("output_digest", result.output_digest.to_hex()), ("cancellation", result.cancellation.as_str().to_owned()),
            ] { data.insert(key, string(value)); }
            let amounts = [
                ("contract_price", &result.contract_price), ("total_paid", &result.total_paid),
                ("retention_cap", &result.retention_cap), ("total_retained", &result.total_retained),
                ("total_deposited", &result.total_deposited), ("earnings", &result.earnings),
                ("purchaser_earnings_share", &result.purchaser_earnings_share), ("seller_earnings_share", &result.seller_earnings_share),
                ("refund", &result.refund), ("trust_payout", &result.trust_payout),
                ("seller_funded", &result.seller_funded), ("net_seller_retained", &result.net_seller_retained),
            ];
            let mut totals = JsonObject::new();
            for (name, value) in amounts {
                totals.insert(name, money(value));
                builder = builder.add_claim(money_claim(name, value, &result, input, as_of)?);
            }
            if let Some(floor) = &result.first_year_floor {
                totals.insert("first_year_floor", money(floor));
                builder = builder.add_claim(money_claim("first_year_floor", floor, &result, input, as_of)?);
            } else { totals.insert("first_year_floor", JsonValue::Null); }
            data.insert("totals", JsonValue::Object(totals));
            data.insert("deposit_within", object([("value", string(result.deposit_within_days)), ("unit", string("days"))]));
            let schedule: Vec<_> = result.schedule.iter().map(|payment| object([
                ("payment_index", string(payment.payment_index)), ("payment", money(&payment.payment)),
                ("retained", money(&payment.retained)), ("deposited", money(&payment.deposited)),
                ("cumulative_retained", money(&payment.cumulative_retained)),
            ])).collect();
            let pin = Digest32::blake3(format!("{}:{}:{}:{}", catalog.digest, result.output_digest, input, parsed.world_id).as_bytes());
            let (schedule, page) = page(parsed, pin, &schedule)?;
            data.insert("payment_count", string(result.schedule.len()));
            data.insert("schedule", JsonValue::Array(schedule));
            builder = builder.list_page(page);
            text = format!("{} {}: refund {} USD cents; retained {}; deposited {}\n", result.edition_id.as_str(), result.verification_label,
                result.refund.mantissa(), result.total_retained.mantissa(), result.total_deposited.mantissa());
        }
    }
    Ok(Reply { builder: builder.data_extension("rules", JsonValue::Object(data)), text, degraded })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::acts::HumanId;
    use fdcare_core::ids::WorldInstance;
    use fdcare_law::{CoiDeclarationRef, DistinctReview, EditionStatus, VerificationState, VerifierBasis};

    fn lifecycle_catalog(status: EditionStatus) -> (LawCatalog, CoverageKey) {
        let mut catalog = load_catalog(&CliEnv::default()).unwrap();
        let mut editions = catalog.editions.editions().to_vec();
        let edition = editions.iter_mut().find(|edition| edition.id.as_str() == "US-TX-PRENEED-2026-SYNTH").unwrap();
        edition.status = status;
        edition.verification = VerificationState::Verified(DistinctReview::new(
            HumanId::mint(3001), HumanId::mint(3002), VerifierBasis::Counsel,
            CoiDeclarationRef::parse("COI-RULES-LIFECYCLE-OFFLINE").unwrap(),
            Digest32::blake3(b"offline distinct-review fixture; no human review asserted"),
            DcInstant::from_micros(1_800_000_000_000_000),
        ).unwrap());
        let key = CoverageKey::new(edition.jurisdiction.clone(), edition.topic.clone(), COMPUTABLE_ASPECT).unwrap();
        catalog.editions = EditionSet::from_editions(editions).unwrap();
        // Only this offline test fixture constructs its persisted projection. The read resolver
        // receives it as-is and must never rebuild a deleted row or replace a source binding.
        catalog.coverage = CoverageMap::build_from_registries(
            &catalog.editions, &catalog.reserved, &mut NullLawTraceSink,
        ).unwrap();
        (catalog, key)
    }

    fn world(kind: WorldKind) -> WorldRef {
        WorldRef::new(kind, WorldInstance::mint("W-rules-lifecycle-offline").unwrap())
    }

    #[test]
    fn stored_coverage_draft_requires_sim_even_with_distinct_review() {
        let (mut catalog, key) = lifecycle_catalog(EditionStatus::Draft);
        let at = CivilDate::new(2026, 12, 1).unwrap();
        let original = catalog.coverage.get_exact(&key).unwrap().clone();
        let mut sink = VecLawTraceSink::new();
        // Pure policy tests exercise later-world semantics without changing CLI M0 admission.
        for kind in [WorldKind::Shadow, WorldKind::Replay] {
            let resolution = resolve_catalog_coverage(&catalog, &key, at, &world(kind), &mut sink).unwrap();
            assert!(matches!(resolution.aspect, RuleAspect::Indeterminate {
                reason: CoverageGap::WorldNotAdmitted { verification_label: "Verified", .. },
            }));
            assert_eq!(resolution.edition_id, original.edition_id);
            assert_eq!(resolution.row_digest, original.edition_digest);
        }
        assert!(resolve_catalog_coverage(&catalog, &key, at, &world(WorldKind::Sim), &mut sink).unwrap().is_computable());
        assert_eq!(catalog.coverage.get_exact(&key), Some(&original));
        catalog.coverage = catalog.coverage.without_row(&key);
        let missing = resolve_catalog_coverage(&catalog, &key, at, &world(WorldKind::Shadow), &mut sink).unwrap();
        assert!(matches!(missing.aspect, RuleAspect::Indeterminate { reason: CoverageGap::RowMissing { .. } }));
        assert!(catalog.coverage.get_exact(&key).is_none());
    }

    #[test]
    fn stored_coverage_superseded_refuses_shadow_but_preserves_replay() {
        let (catalog, key) = lifecycle_catalog(EditionStatus::Superseded {
            by: EditionId::mint("US-TX-PRENEED-SUCCESSOR-OFFLINE").unwrap(),
        });
        let at = CivilDate::new(2026, 12, 1).unwrap();
        let mut sink = VecLawTraceSink::new();
        let error = resolve_catalog_coverage(&catalog, &key, at, &world(WorldKind::Shadow), &mut sink).unwrap_err();
        assert_eq!(error.0, 114);
        for kind in [WorldKind::Sim, WorldKind::Replay] {
            assert!(resolve_catalog_coverage(&catalog, &key, at, &world(kind), &mut sink).unwrap().is_computable());
        }
    }
}
