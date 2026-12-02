//! Bounded, read-only statute-source diagnostics. Source text never leaves this
//! adapter; the CLI reports source identities, capture times and content digests.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use fdcare_claim::envelope::{
    ListPage, MAX_PAGE_LIMIT, format_dc_instant_rfc3339, parse_dc_instant_rfc3339,
    parse_json_bounded,
};
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::source_watch::{
    SourceDiagnostic, SourceSnapshot, SourceWatchCatalog, SourceWatchError,
};
use fdcare_law::{Edition, decode_fmt_edition_1};

use super::store_read::{ReadError, clock};
use super::*;

const MAX_HISTORY_BYTES: usize = 8 * 1024 * 1024;
const MAX_CAPTURE_BYTES: usize = 16 * 1024 * 1024;
const MAX_READ_BYTES: usize = 64 * 1024 * 1024;
const MAX_MANIFEST_BYTES: usize = 64 * 1024;
const MAX_EDITION_BYTES: usize = 1024 * 1024;
const MAX_CAPTURES: usize = 10_000;
const MAX_EDITIONS: usize = 512;
const PAGE_BYTES: usize = 10 * 1024;

#[derive(Default)]
struct VerifiedCaptures {
    snapshots: Vec<SourceSnapshot>,
    kinds: BTreeMap<(String, DcInstant), &'static str>,
}

impl VerifiedCaptures {
    fn push(&mut self, snapshot: SourceSnapshot, kind: &'static str) -> Result<(), ReadError> {
        let identity = (snapshot.source_id().to_owned(), snapshot.fetched());
        if self
            .kinds
            .insert(identity, kind)
            .is_some_and(|old| old != kind)
        {
            return Err(corrupt("conflicting source provenance at the same instant"));
        }
        self.snapshots.push(snapshot);
        Ok(())
    }

    fn kind(&self, source: &SourceDiagnostic) -> Option<&'static str> {
        source
            .fetched
            .and_then(|time| self.kinds.get(&(source.source_id.clone(), time)).copied())
    }
}

fn corrupt(detail: &'static str) -> ReadError {
    ReadError(251, detail.into())
}
fn source_error(error: SourceWatchError) -> ReadError {
    ReadError(error.code(), error.detail().into())
}

/// Native captures carry microseconds. Keep the current diagnostic clock at
/// that precision so a capture earlier in this second is not rejected as future.
fn diagnostic_clock(env: &CliEnv) -> Result<(DcInstant, String), ReadError> {
    if env.get("SOURCE_DATE_EPOCH").is_some() {
        return clock(env);
    }
    let micros = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| i64::try_from(elapsed.as_micros()).ok())
        .ok_or_else(|| ReadError(248, "system UTC clock unavailable".into()))?;
    let instant = DcInstant::from_micros(micros);
    Ok((instant, format_dc_instant_rfc3339(instant)))
}

fn capture_date(fetched: DcInstant) -> Result<CivilDate, ReadError> {
    if fetched.as_micros() < 0 {
        return Err(corrupt("invalid source capture time"));
    }
    CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000))
        .map_err(|_| corrupt("source capture time is outside the supported date range"))
}

/// The input path is operator-selected context, but a manifest never chooses a
/// path. Every traversed component and file must be ordinary, not a symlink.
fn metadata(path: &Path, directory: bool) -> Result<fs::Metadata, ReadError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| corrupt("cannot resolve source diagnostic directory"))?
            .join(path)
    };
    let mut prefix = PathBuf::new();
    let parts: Vec<_> = absolute.components().collect();
    let mut last = None;
    for (index, part) in parts.iter().enumerate() {
        match part {
            Component::RootDir | Component::Normal(_) => prefix.push(part.as_os_str()),
            _ => return Err(corrupt("source diagnostic path contains traversal")),
        }
        let meta = fs::symlink_metadata(&prefix).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                ReadError(250, "source diagnostic input is missing".into())
            } else {
                corrupt("cannot inspect source diagnostic input")
            }
        })?;
        let want_directory = directory || index + 1 != parts.len();
        if meta.file_type().is_symlink()
            || (want_directory && !meta.is_dir())
            || (!want_directory && !meta.is_file())
        {
            return Err(corrupt(
                "source diagnostic inputs must be regular files and directories",
            ));
        }
        last = Some(meta);
    }
    last.ok_or_else(|| corrupt("empty source diagnostic path"))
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

fn read_file(path: &Path, limit: usize) -> Result<Vec<u8>, ReadError> {
    let before = metadata(path, false)?;
    if before.len() > limit as u64 {
        return Err(corrupt("source diagnostic input exceeds its byte limit"));
    }
    let file = File::open(path).map_err(|_| corrupt("cannot read source diagnostic input"))?;
    let opened = file
        .metadata()
        .map_err(|_| corrupt("cannot inspect opened source input"))?;
    if !same_file(&before, &opened) {
        return Err(corrupt("source diagnostic input changed while opening"));
    }
    let mut bytes = Vec::with_capacity(before.len() as usize);
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| corrupt("cannot read source diagnostic input"))?;
    let after = metadata(path, false)?;
    if bytes.len() > limit
        || !same_file(&opened, &after)
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
    {
        return Err(corrupt("source diagnostic input changed during the read"));
    }
    Ok(bytes)
}

fn text_file(path: &Path, limit: usize) -> Result<String, ReadError> {
    String::from_utf8(read_file(path, limit)?)
        .map_err(|_| corrupt("source diagnostic metadata is not UTF-8"))
}

fn repository_root() -> PathBuf {
    // Compile-time Cargo paths are trusted; remove their two known trailing
    // directory components without allowing traversal in operator input paths.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace crate path")
        .to_path_buf()
}

fn read_editions(directory: &Path) -> Result<Vec<Edition>, ReadError> {
    let mut pending = vec![(directory.to_path_buf(), 0usize)];
    let mut files = Vec::new();
    let mut visited = 0;
    while let Some((dir, depth)) = pending.pop() {
        visited += 1;
        if visited > MAX_EDITIONS {
            return Err(corrupt("edition registry exceeds its directory limit"));
        }
        metadata(&dir, true)?;
        let entries = fs::read_dir(&dir).map_err(|_| corrupt("cannot read edition directory"))?;
        for entry in entries {
            let path = entry
                .map_err(|_| corrupt("cannot read edition directory entry"))?
                .path();
            let meta =
                fs::symlink_metadata(&path).map_err(|_| corrupt("cannot inspect edition entry"))?;
            if meta.file_type().is_symlink() {
                return Err(corrupt("edition directories cannot contain symlinks"));
            }
            if meta.is_dir() {
                if depth >= 4 {
                    return Err(corrupt("edition directory nesting exceeds the limit"));
                }
                pending.push((path, depth + 1));
            } else if meta.is_file() && path.extension().is_some_and(|s| s == "toml") {
                files.push(path);
            } else {
                return Err(corrupt("unexpected entry in the edition registry"));
            }
            if files.len() + pending.len() > MAX_EDITIONS {
                return Err(corrupt("edition registry exceeds its row limit"));
            }
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(ReadError(110, "law pack contains no editions".into()));
    }
    let mut editions = Vec::with_capacity(files.len());
    let mut identities = BTreeSet::new();
    let mut bytes_read = 0;
    for path in files {
        let raw = text_file(&path, MAX_EDITION_BYTES)?;
        bytes_read += raw.len();
        if bytes_read > MAX_HISTORY_BYTES {
            return Err(corrupt("edition registry exceeds its total byte limit"));
        }
        let edition = decode_fmt_edition_1(&raw).map_err(|_| {
            ReadError(
                110,
                "law edition is malformed or its digest does not verify".into(),
            )
        })?;
        if !identities.insert(edition.id.as_str().to_owned()) {
            return Err(ReadError(
                110,
                "law pack contains duplicate edition identities".into(),
            ));
        }
        editions.push(edition);
    }
    editions.sort_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
    Ok(editions)
}

fn json_text<'a>(row: &'a JsonObject, key: &str) -> Result<&'a str, ReadError> {
    row.get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| corrupt("historical statute manifest is incomplete"))
}

/// The existing BD-005 archive is a historical observation, with its original
/// Unconfirmed terms and Synthetic/Assumed labels. This read does not recapture
/// a statute, attest current source availability or change those labels.
fn read_historical_archive(
    root: &Path,
    catalog: &SourceWatchCatalog,
) -> Result<VerifiedCaptures, ReadError> {
    let known: BTreeMap<_, _> = catalog
        .rows()
        .map(|row| (row.source_id.as_str(), row.source_url.as_str()))
        .collect();
    let text = text_file(&root.join("manifest.jsonl"), MAX_HISTORY_BYTES)?;
    let mut captures = VerifiedCaptures::default();
    let mut bytes_read = 0;
    for (index, line) in text.lines().enumerate() {
        if index >= MAX_CAPTURES || line.len() > MAX_MANIFEST_BYTES {
            return Err(corrupt("historical source history exceeds its limit"));
        }
        let value = parse_json_bounded(line, MAX_MANIFEST_BYTES)
            .map_err(|_| corrupt("invalid historical source manifest"))?;
        let row = value
            .as_object()
            .ok_or_else(|| corrupt("invalid historical source manifest"))?;
        if json_text(row, "schema")? != "fdcare.tx-fetch.source_manifest/1" {
            return Err(corrupt("unknown historical statute manifest schema"));
        }
        let source = json_text(row, "source_id")?;
        let Some(expected_url) = known.get(source) else {
            continue;
        };
        if json_text(row, "url")? != *expected_url {
            return Err(corrupt(
                "historical source URL does not match its registered identity",
            ));
        }
        let fetched = parse_dc_instant_rfc3339(json_text(row, "retrieved_utc")?, "law_source")
            .map_err(|_| corrupt("historical source has an invalid capture time"))?;
        if capture_date(fetched)?.to_string() != json_text(row, "pull_date_utc")? {
            return Err(corrupt(
                "historical source capture time and pull date disagree",
            ));
        }
        if row.get("http_status").and_then(JsonValue::as_i64) != Some(200) {
            captures.push(
                SourceSnapshot::missing(source, fetched).map_err(source_error)?,
                "HistoricalArchive",
            )?;
            continue;
        }
        let digest = Digest32::from_hex(json_text(row, "cas_blake3")?)
            .map_err(|_| corrupt("invalid historical source content digest"))?;
        let sha = Sha256::from_hex(json_text(row, "content_sha256")?)
            .map_err(|_| corrupt("invalid historical source SHA-256"))?;
        let bytes = read_file(
            &root.join("cas").join(format!("{}.bin", digest.to_hex())),
            MAX_CAPTURE_BYTES,
        )?;
        bytes_read += bytes.len();
        if bytes_read > MAX_READ_BYTES {
            return Err(corrupt("source archive exceeds the diagnostic read budget"));
        }
        if row.get("byte_length").and_then(JsonValue::as_u64) != Some(bytes.len() as u64) {
            return Err(corrupt(
                "historical statute length differs from its manifest",
            ));
        }
        captures.push(
            SourceSnapshot::verify_archived(source, fetched, digest, sha, &bytes)
                .map_err(source_error)?,
            "HistoricalArchive",
        )?;
    }
    Ok(captures)
}

fn read_snapshot_store(
    root: &Path,
    catalog: &SourceWatchCatalog,
) -> Result<VerifiedCaptures, ReadError> {
    let known: BTreeMap<_, _> = catalog
        .rows()
        .map(|row| (row.source_id.as_str(), row.source_url.as_str()))
        .collect();
    let history = text_file(&root.join("snapshot_history.jsonl"), MAX_HISTORY_BYTES)?;
    if !history.is_empty() && !history.ends_with('\n') {
        return Err(corrupt("source history has an unterminated record"));
    }
    let mut captures = VerifiedCaptures::default();
    let mut bytes_read = 0;
    for (index, line) in history.split_terminator('\n').enumerate() {
        if index >= MAX_CAPTURES || line.len() > MAX_MANIFEST_BYTES {
            return Err(corrupt("source history exceeds its row or byte limit"));
        }
        let manifest = SourceManifest::from_json_line(line)
            .map_err(|_| corrupt("invalid source snapshot manifest"))?;
        let canonical = manifest.to_canonical_json();
        if canonical != line {
            return Err(corrupt("source history is not canonical JSONL"));
        }
        let Some(expected_url) = known.get(manifest.source_id.as_str()) else {
            continue;
        };
        // Current observations pin the exact registered ID/URL in their rights provenance.
        // Historical V1 manifests retain their original lineage and replay identity.
        if manifest.wire_version == ManifestVersion::V2
            && manifest.rights.lineage
                != fdcare_core::registry::source_watch::source_identity(
                    &manifest.source_id,
                    expected_url,
                )
        {
            return Err(corrupt(
                "law source provenance does not match its registered ID and URL",
            ));
        }
        if capture_date(manifest.fetched)? != manifest.pull_date_utc {
            return Err(corrupt("source capture time and pull date disagree"));
        }
        let digest = manifest.canonical_digest();
        let stored_path = root
            .join("manifests")
            .join(&manifest.source_id)
            .join(format!("{}.jsonl", digest.to_hex()));
        let stored = text_file(&stored_path, MAX_MANIFEST_BYTES)?;
        if stored != format!("{canonical}\n") {
            return Err(corrupt(
                "source history differs from its immutable manifest",
            ));
        }
        let expected_length = match &manifest.capture_status {
            CaptureStatus::Captured {
                url,
                http_status,
                byte_len,
            } => {
                if url.as_str() != *expected_url {
                    return Err(corrupt(
                        "captured statute URL does not match its source row",
                    ));
                }
                (200..300).contains(http_status).then_some(*byte_len)
            }
            CaptureStatus::OperatorProvided { byte_len }
            | CaptureStatus::Fixture { byte_len, .. } => Some(*byte_len),
            CaptureStatus::Missing { .. } => None,
        };
        let Some(expected_length) = expected_length else {
            captures.push(
                SourceSnapshot::missing(&manifest.source_id, manifest.fetched)
                    .map_err(source_error)?,
                manifest.capture_status.kind_str(),
            )?;
            continue;
        };
        let hex = manifest.cas_blake3.to_hex();
        let bytes = read_file(
            &root.join("cas/blake3").join(&hex[..2]).join(&hex),
            MAX_CAPTURE_BYTES,
        )?;
        bytes_read += bytes.len();
        if bytes_read > MAX_READ_BYTES || expected_length != bytes.len() as u64 {
            return Err(corrupt(
                "source length differs from its manifest or exceeds the read budget",
            ));
        }
        captures.push(
            SourceSnapshot::verify(
                &manifest.source_id,
                manifest.fetched,
                manifest.cas_blake3,
                manifest.content_sha256,
                &bytes,
            )
            .map_err(source_error)?,
            manifest.capture_status.kind_str(),
        )?;
    }
    Ok(captures)
}

fn describe(source: &SourceDiagnostic, captures: &VerifiedCaptures) -> JsonValue {
    let mut item = JsonObject::new();
    item.insert("edition", JsonValue::Str(source.edition_id.clone()));
    item.insert("source", JsonValue::Str(source.source_id.clone()));
    item.insert(
        "capture_kind",
        captures
            .kind(source)
            .map_or(JsonValue::Null, |kind| JsonValue::Str(kind.into())),
    );
    item.insert(
        "pinned_digest",
        JsonValue::Str(source.pinned_digest.to_hex()),
    );
    item.insert(
        "current_digest",
        source
            .current_digest
            .map_or(JsonValue::Null, |d| JsonValue::Str(d.to_hex())),
    );
    item.insert(
        "captured_us",
        source.fetched.map_or(JsonValue::Null, |time| {
            JsonValue::Str(time.as_micros().to_string())
        }),
    );
    item.insert(
        "cadence_days",
        JsonValue::Str(source.cadence_days.to_string()),
    );
    item.insert("changed", JsonValue::Bool(source.changed()));
    item.insert("overdue", JsonValue::Bool(source.overdue));
    item.insert(
        "original_replayable",
        JsonValue::Bool(source.original_replayable),
    );
    item.insert(
        "state",
        JsonValue::Str(
            if source.current_digest.is_none() {
                "Missing"
            } else if source.changed() {
                "Changed"
            } else {
                "Unchanged"
            }
            .into(),
        ),
    );
    JsonValue::Object(item)
}

fn read_report(row: &VerbRow, parsed: &ParsedArgs, regs: &CliRegistries, env: &CliEnv) -> Result<CliResult, ReadError> {
    if parsed.remote.is_some() {
        return Err(ReadError::usage(
            "--remote applies to the anchor component only",
        ));
    }
    let limit = parsed
        .limit
        .as_deref()
        .unwrap_or("50")
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=MAX_PAGE_LIMIT).contains(n))
        .ok_or_else(|| ReadError::usage("--limit must be in 1..=1000"))?;
    let offset = parsed
        .cursor
        .as_deref()
        .unwrap_or("0")
        .parse::<usize>()
        .map_err(|_| ReadError::usage("--cursor must be a nonnegative offset"))?;
    let (now, as_of) = diagnostic_clock(env)?;
    let registry_dir = env
        .get("FDCARE_REGISTRIES_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repository_root().join("registries"));
    let raw = text_file(&registry_dir.join("sources.toml"), 2 * 1024 * 1024)?;
    let catalog = SourceWatchCatalog::from_sources_toml(&raw).map_err(source_error)?;
    let editions = read_editions(&registry_dir.join("editions"))?;
    // Validate all bindings before any source text is read.
    for edition in &editions {
        catalog.bind(edition).map_err(source_error)?;
    }
    let (captures, origin) = if let Some(root) = env.get("FDCARE_LAW_SNAPSHOT_ROOT") {
        if root.trim().is_empty() {
            return Err(ReadError::usage(
                "FDCARE_LAW_SNAPSHOT_ROOT must name a snapshot store",
            ));
        }
        (
            read_snapshot_store(Path::new(root), &catalog)?,
            "immutable_snapshot_store",
        )
    } else {
        (
            read_historical_archive(&repository_root().join("data/law/tx"), &catalog)?,
            "historical_tx_archive",
        )
    };
    let mut diagnostics = Vec::new();
    for edition in &editions {
        diagnostics.extend(
            catalog
                .bind(edition)
                .map_err(source_error)?
                .diagnose(&captures.snapshots, now)
                .map_err(source_error)?,
        );
    }
    if offset > diagnostics.len() {
        return Err(ReadError::usage("--cursor exceeds the law source list"));
    }
    let changed = diagnostics.iter().filter(|s| s.changed()).count();
    let missing = diagnostics
        .iter()
        .filter(|s| s.current_digest.is_none())
        .count();
    let overdue = diagnostics.iter().filter(|s| s.overdue).count();
    let unreplayable = diagnostics
        .iter()
        .filter(|s| !s.original_replayable)
        .count();
    let source_degraded = diagnostics.iter().any(SourceDiagnostic::degraded);
    let pack = super::doctor::law_pack_report(&super::doctor::ProbeContext { regs, env, parsed });
    let degraded = source_degraded || pack.health != super::doctor::Health::Healthy;
    let exit = if degraded { 4 } else { 0 };
    let mut sources = Vec::new();
    let mut changes = Vec::new();
    let mut size = 0;
    let mut text = format!(
        "doctor component=law_pack status={} capture_origin={origin}\neditions={} sources={} changed={changed} missing={missing} overdue={overdue} original_unavailable={unreplayable}\n",
        if degraded { "degraded" } else { "ok" },
        editions.len(),
        diagnostics.len()
    );
    for source in diagnostics.iter().skip(offset).take(limit as usize) {
        let value = describe(source, &captures);
        // Changed entries are deliberately present in both lists. Charge their
        // bytes twice so the aggregate data stays within the envelope budget.
        let cost = value.to_canonical_json().len() * if source.changed() { 2 } else { 1 };
        if size > 0 && size + cost > PAGE_BYTES {
            break;
        }
        size += cost;
        if source.changed() {
            changes.push(value.clone());
        }
        sources.push(value);
        text.push_str(&format!(
            "{} {}: {} capture_kind={} original={} current={} overdue={} original_replayable={}\n",
            source.edition_id,
            source.source_id,
            if source.current_digest.is_none() {
                "Missing"
            } else if source.changed() {
                "Changed"
            } else {
                "Unchanged"
            },
            captures.kind(source).unwrap_or("Unavailable"),
            source.pinned_digest,
            source
                .current_digest
                .map_or_else(|| "missing".into(), |digest| digest.to_hex()),
            source.overdue,
            source.original_replayable
        ));
    }
    text.push_str(&format!("law verification: {} ({})\n", pack.state, pack.detail));
    let end = offset + sources.len();
    let more = end < diagnostics.len();
    let mut data = JsonObject::new();
    data.insert("component", JsonValue::Str("law_pack".into()));
    data.insert("capture_origin", JsonValue::Str(origin.into()));
    data.insert("source_status", JsonValue::Str(if source_degraded { "degraded" } else { "healthy" }.into()));
    data.insert("verification", JsonValue::Object(pack.full()));
    data.insert(
        "status",
        JsonValue::Str(if degraded { "degraded" } else { "healthy" }.into()),
    );
    data.insert("source_text_returned", JsonValue::Bool(false));
    data.insert("automatic_edition_review", JsonValue::Bool(false));
    data.insert("shadow_packets_invalidated", JsonValue::Bool(false));
    data.insert("independent_verification_supplied", JsonValue::Bool(false));
    data.insert("terms_confirmation_supplied", JsonValue::Bool(false));
    data.insert("new_capture_performed", JsonValue::Bool(false));
    for (key, count) in [
        ("editions", editions.len()),
        ("source_checks", diagnostics.len()),
        ("changed_count", changed),
        ("missing_count", missing),
        ("overdue_count", overdue),
        ("original_unavailable_count", unreplayable),
    ] {
        data.insert(key, JsonValue::Str(count.to_string()));
    }
    data.insert("sources", JsonValue::Array(sources));
    data.insert("changes", JsonValue::Array(changes));
    let report_digest = Digest32::blake3(
        JsonValue::Object(data.clone())
            .to_canonical_json()
            .as_bytes(),
    )
    .to_hex();
    let stdout = if parsed.json_mode {
        let page = ListPage::new(
            limit,
            parsed.cursor.as_ref().map(|_| offset.to_string()),
            more.then(|| end.to_string()),
            more,
        )
        .map_err(|_| corrupt("cannot construct source diagnostic page"))?;
        let mut builder = EnvelopeBuilder::new(
            row.name.as_str(),
            if degraded {
                EnvelopeStatus::Degraded
            } else {
                EnvelopeStatus::Ok
            },
            exit,
        )
        .anchor(EnvelopeAnchor {
            heads: Vec::new(),
            as_of: Some(as_of.clone()),
            freshness: AnchorFreshness::Current,
        })
        .data_extension("doctor", JsonValue::Object(data))
        .list_page(page)
        .seal(DeterminismClass::Exact);
        if let Some(world) = envelope_world(&parsed.world_id) {
            builder = builder.world(world);
        }
        if more {
            builder = builder.add_next_action(NextAction {
                command: fdcare_cmd(
                    "doctor",
                    vec![
                        "--component".into(),
                        "law_pack".into(),
                        "--cursor".into(),
                        end.to_string(),
                        "--limit".into(),
                        limit.to_string(),
                    ],
                ),
                why: "continue law source diagnostics".into(),
                requires: "none".into(),
            });
        }
        let envelope = builder
            .build()
            .map_err(|_| corrupt("source diagnostic envelope exceeds its contract"))?;
        format!("{}\n", envelope.to_canonical_json())
    } else {
        text
    };
    Ok(CliResult {
        exit_code: exit,
        stdout,
        stderr: String::new(),
        trace_event: format_trace(
            &row.name,
            exit,
            None,
            None,
            &parsed.world_id,
            &report_digest,
        ),
    })
}

pub(super) fn handle(
    row: &VerbRow,
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    match read_report(row, parsed, regs, env) {
        Ok(report) => report,
        Err(ReadError(code, detail)) => {
            let refusal = regs
                .catalog
                .raise(
                    RefusalCode::new(code).expect("source diagnostic refusal"),
                    RaiseContext::new(
                        detail,
                        Locator::resource("component", "law_pack"),
                        RefusalBasis::EpistemicRule {
                            rule: "ADR-LAW-02".into(),
                        },
                    ),
                )
                .expect("registered source diagnostic refusal");
            build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                None,
                parsed.json_mode,
                None,
            )
        }
    }
}

#[cfg(test)]
mod clock_tests {
    use super::*;

    fn system_micros() -> i64 {
        i64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_micros(),
        )
        .unwrap()
    }

    #[test]
    fn default_diagnostic_clock_stays_inside_the_observed_microsecond_interval() {
        let before = system_micros();
        let (observed, as_of) = diagnostic_clock(&CliEnv::default()).unwrap();
        let after = system_micros();
        assert!(
            (before..=after).contains(&observed.as_micros()),
            "diagnostic clock {} fell outside actual interval {before}..={after}",
            observed.as_micros(),
        );
        assert_eq!(
            parse_dc_instant_rfc3339(&as_of, "law_clock").unwrap(),
            observed
        );
    }

    #[test]
    fn explicit_source_date_epoch_keeps_its_exact_existing_semantics() {
        let mut env = CliEnv::default();
        env.vars.insert("SOURCE_DATE_EPOCH".into(), "1".into());
        let (observed, as_of) = diagnostic_clock(&env).unwrap();
        assert_eq!(observed.as_micros(), 1_000_000);
        assert_eq!(as_of, "1970-01-01T00:00:01Z");
        env.vars
            .insert("SOURCE_DATE_EPOCH".into(), "not-an-epoch".into());
        assert!(diagnostic_clock(&env).is_err());
    }
}
