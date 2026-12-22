//! Verify an explicitly selected ingest artifact against an independently loaded airlock row.
//!
//! This path always checks the row's binary pin, including on hosts where a source rebuild
//! cannot be compared. It does not build a replacement, infer a producer from the submission,
//! or turn source/build measurements into admission receipts. The actual pinned ingest
//! executable verifies private checked copies of the crossing, source catalog, and CAS bytes.
//! When `--closure-receipt` is supplied, the `FMT-CLOSURE-1` receipt is also strictly verified
//! against the active airlock row (`closure_receipt_verified = true`); independent multi-builder
//! receipt verification and artifact admission remain explicitly unclaimed (`false`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use fdcare_core::lift::hash::Blake3;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::rights::source_manifest::{
    SnapshotRefusal, SourceManifest, ingest_crossing_lineage_digest, ingest_crossing_rights_digest,
};

use crate::airlock::{
    AIRLOCKS_REGISTRY, AirlockFailure, AirlockRow, CallSpec, EffectClass, INGEST_BIN,
    ResourceBudget, RunOutcome, SCHEMA_NDJSON_OBJECT, parse_airlock_rows_text, row_digest,
    run_airlocked,
};
use crate::e2e::log::{JsonValue, parse_json};
use crate::stack::{ClosureReceipt, ClosureReceiptError, SiblingTreeDigest};

// Linux x86_64 ELF debug builds of the 190-crate `fdcare-ingest` closure embed full DWARF
// debuginfo and exceed 512 MiB (macOS Mach-O leaves DWARF in object files); keep a hard 1 GiB cap.
const MAX_BINARY_BYTES: u64 = 1 << 30;
pub(crate) const MAX_CROSSING_BYTES: u64 = 16 << 20;
pub(crate) const MAX_REGISTRY_BYTES: u64 = 2 << 20;
const MAX_RECEIPT_BYTES: u64 = 1 << 20;
const MAX_HEADER_BYTES: usize = 1 << 20;
pub(crate) const MAX_MANIFEST_BYTES: usize = 64 << 10;
const MAX_ROWS: usize = 10_000;
pub(crate) const MAX_CAS_BLOB_BYTES: u64 = 256 << 20;
const MAX_CAS_TOTAL_BYTES: u64 = 1 << 30;

/// The selected artifact and the submitted crossing/store; none is discovered from stdout.
#[derive(Clone, Debug)]
pub struct ArtifactRequest {
    pub binary: PathBuf,
    pub manifest: PathBuf,
    pub store: PathBuf,
    pub sources: PathBuf,
}

/// A refusal from the airlock supervisor, input checks, or actual ingest verifier.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactFailure {
    pub code: String,
    pub name: String,
    pub exit_code: i32,
    pub fix: String,
    pub stage: String,
    pub detail: Box<str>,
}

impl From<AirlockFailure> for ArtifactFailure {
    fn from(value: AirlockFailure) -> Self {
        Self {
            code: value.code.to_owned(),
            name: value.name.to_owned(),
            exit_code: value.exit_code,
            fix: value.fix.to_owned(),
            stage: value.limit.to_owned(),
            detail: value.detail.into_boxed_str(),
        }
    }
}

impl ArtifactFailure {
    fn corrupt(stage: &str, detail: impl Into<String>) -> Self {
        let value = SnapshotRefusal::manifest_corrupt(None, detail);
        Self {
            code: value.code.to_owned(),
            name: value.name.to_owned(),
            exit_code: value.exit_code,
            fix: value.fix.to_owned(),
            stage: stage.to_owned(),
            detail: value.detail.into_boxed_str(),
        }
    }

    fn from_closure_receipt(error: ClosureReceiptError) -> Self {
        let name = match error.code {
            "FDCARE-REF-529" => "ClosureNotReproducible",
            "FDCARE-REF-513" => "StackLockDrift",
            "FDCARE-REF-514" => "AirlockDigestMismatch",
            "FDCARE-REF-524" => "NotOnAllowlist",
            _ => "ContractIncomplete",
        };
        Self {
            code: error.code.to_owned(),
            name: name.to_owned(),
            exit_code: error.exit_code,
            fix: error.fix.to_owned(),
            stage: "closure-receipt".to_owned(),
            detail: error.detail.into_boxed_str(),
        }
    }

    fn io(stage: &'static str, path: &Path, error: impl fmt::Display) -> Self {
        let detail = format!("{}: {error}", path.display());
        match stage {
            "binary" | "workspace" => AirlockFailure::unavailable(detail).into(),
            "row" => AirlockFailure::not_on_allowlist("row", detail).into(),
            _ => Self::corrupt(stage, detail),
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        JsonValue::Object(BTreeMap::from([
            ("command".to_owned(), JsonValue::str("verify-ingest-artifact")),
            ("detail".to_owned(), JsonValue::str(self.detail.as_ref())),
            ("exit_code".to_owned(), JsonValue::Int(i128::from(self.exit_code))),
            ("ok".to_owned(), JsonValue::Bool(false)),
            ("refusal_code".to_owned(), JsonValue::str(&self.code)),
            ("refusal_fix".to_owned(), JsonValue::str(&self.fix)),
            ("refusal_name".to_owned(), JsonValue::str(&self.name)),
            ("stage".to_owned(), JsonValue::str(&self.stage)),
        ]))
        .to_canonical_json()
    }
}

impl fmt::Display for ArtifactFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} (exit {}, stage={}): {} [fix: {}]",
            self.code, self.name, self.exit_code, self.stage, self.detail, self.fix
        )
    }
}

impl std::error::Error for ArtifactFailure {}

/// Verified facts about one artifact and one submitted crossing. No timing or scratch paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactReport {
    pub row: String,
    pub row_digest: String,
    pub binary_digest: String,
    pub producer: String,
    pub crossing_digest: String,
    pub contract_digest: String,
    pub sources_digest: String,
    pub verifier_stdout_digest: String,
    pub total_rows: usize,
    pub verified_blobs: usize,
    pub missing_lanes: usize,
    pub unique_cas_objects: usize,
    pub copied_cas_bytes: u64,
    pub closure_receipt_verified: bool,
    pub closure_receipt_digest: Option<String>,
}

impl ArtifactReport {
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut fields = BTreeMap::from([
            ("command".to_owned(), JsonValue::str("verify-ingest-artifact")),
            ("ok".to_owned(), JsonValue::Bool(true)),
            ("verification_scope".to_owned(), JsonValue::str("pinned-artifact")),
            ("artifact_admission".to_owned(), JsonValue::Bool(false)),
            ("binary_pin_verified".to_owned(), JsonValue::Bool(true)),
            ("producer_binding_verified".to_owned(), JsonValue::Bool(true)),
            ("producer_kind".to_owned(), JsonValue::str("source-fingerprint")),
            ("crossing_integrity_verified".to_owned(), JsonValue::Bool(true)),
            ("cas_content_verified".to_owned(), JsonValue::Bool(true)),
            (
                "closure_receipt_verified".to_owned(),
                JsonValue::Bool(self.closure_receipt_verified),
            ),
            ("independent_receipts_verified".to_owned(), JsonValue::Bool(false)),
            ("input_snapshot".to_owned(), JsonValue::str("private-checked-copy")),
        ]);
        if let Some(ref digest) = self.closure_receipt_digest {
            fields.insert("closure_receipt_digest".to_owned(), JsonValue::str(digest));
        }
        for (key, value) in [
            ("row", &self.row),
            ("row_digest", &self.row_digest),
            ("binary_digest", &self.binary_digest),
            ("producer", &self.producer),
            ("crossing_digest", &self.crossing_digest),
            ("contract_digest", &self.contract_digest),
            ("sources_digest", &self.sources_digest),
            ("verifier_stdout_digest", &self.verifier_stdout_digest),
        ] {
            fields.insert(key.to_owned(), JsonValue::str(value));
        }
        for (key, value) in [
            ("total_rows", self.total_rows),
            ("verified_blobs", self.verified_blobs),
            ("missing_lanes", self.missing_lanes),
            ("unique_cas_objects", self.unique_cas_objects),
        ] {
            fields.insert(key.to_owned(), JsonValue::Int(value as i128));
        }
        fields.insert(
            "copied_cas_bytes".to_owned(),
            JsonValue::Int(i128::from(self.copied_cas_bytes)),
        );
        JsonValue::Object(fields).to_canonical_json()
    }

    #[must_use]
    pub fn summary_line(&self) -> String {
        let receipt_part = match self.closure_receipt_digest {
            Some(ref d) => format!(", closure_receipt_digest={d}"),
            None => String::new(),
        };
        format!(
            "ok: verify-ingest-artifact (row={}, binary={}, producer={}, crossing={}, rows={}, verified_blobs={}, missing_lanes={}, artifact_admission=false, closure_receipt_verified={}{receipt_part}, independent_receipts_verified=false)",
            self.row,
            self.binary_digest,
            self.producer,
            self.crossing_digest,
            self.total_rows,
            self.verified_blobs,
            self.missing_lanes,
            self.closure_receipt_verified
        )
    }
}

fn limit(stage: &'static str, detail: impl Into<String>) -> ArtifactFailure {
    AirlockFailure::not_on_allowlist(stage, detail).into()
}

fn mismatch(stage: &'static str, detail: impl Into<String>) -> ArtifactFailure {
    AirlockFailure::digest_mismatch(stage, detail).into()
}

pub(crate) fn absolute(path: &Path) -> Result<PathBuf, ArtifactFailure> {
    if path.as_os_str().is_empty() {
        return Err(limit("path", "an input path is empty"));
    }
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| ArtifactFailure::io("path", path, e))?
            .join(path)
    };
    if resolved
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
    {
        return Err(limit(
            "path",
            format!("{} must not contain '.' or '..' components", path.display()),
        ));
    }
    Ok(resolved)
}

/// Reject symlinks in every component, not only the last path element.
pub(crate) fn metadata(
    path: &Path,
    directory: bool,
    stage: &'static str,
) -> Result<Metadata, ArtifactFailure> {
    let mut current = PathBuf::new();
    for part in path.components() {
        current.push(part.as_os_str());
        let item = fs::symlink_metadata(&current)
            .map_err(|e| ArtifactFailure::io(stage, &current, e))?;
        if item.file_type().is_symlink() {
            return Err(limit(
                "path",
                format!("{} is a symlink", current.display()),
            ));
        }
        if current != path && !item.is_dir() {
            return Err(limit(
                "path",
                format!("{} is not a directory", current.display()),
            ));
        }
    }
    let value = fs::symlink_metadata(path)
        .map_err(|e| ArtifactFailure::io(stage, path, e))?;
    if (directory && !value.is_dir()) || (!directory && !value.is_file()) {
        return Err(limit(
            "path",
            format!("{} is not a regular {}", path.display(), if directory { "directory" } else { "file" }),
        ));
    }
    Ok(value)
}

#[cfg(unix)]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

#[cfg(not(unix))]
fn same_file(a: &Metadata, b: &Metadata) -> bool {
    a.len() == b.len() && a.created().ok() == b.created().ok()
}

fn unchanged(a: &Metadata, b: &Metadata) -> bool {
    same_file(a, b) && a.len() == b.len() && a.modified().ok() == b.modified().ok()
}

fn open_input(
    path: &Path,
    maximum: u64,
    stage: &'static str,
) -> Result<(File, Metadata), ArtifactFailure> {
    let before = metadata(path, false, stage)?;
    if before.len() > maximum {
        return Err(limit(stage, format!("{} exceeds {maximum} bytes", path.display())));
    }
    let file = File::open(path).map_err(|e| ArtifactFailure::io(stage, path, e))?;
    let opened = file.metadata().map_err(|e| ArtifactFailure::io(stage, path, e))?;
    let after = metadata(path, false, stage)?;
    if !opened.is_file() || !unchanged(&before, &opened) || !unchanged(&opened, &after) {
        return Err(limit("input-race", format!("{} changed while opening", path.display())));
    }
    Ok((file, opened))
}

fn check_read(
    path: &Path,
    file: &File,
    opened: &Metadata,
    count: u64,
    stage: &'static str,
) -> Result<(), ArtifactFailure> {
    let held = file.metadata().map_err(|e| ArtifactFailure::io(stage, path, e))?;
    let after = metadata(path, false, stage)?;
    if count != opened.len() || !unchanged(opened, &held) || !unchanged(opened, &after) {
        return Err(limit("input-race", format!("{} changed while reading", path.display())));
    }
    Ok(())
}

pub(crate) fn read_input(
    path: &Path,
    maximum: u64,
    stage: &'static str,
) -> Result<Vec<u8>, ArtifactFailure> {
    let (mut file, opened) = open_input(path, maximum, stage)?;
    let mut bytes = Vec::new();
    Read::by_ref(&mut file)
        .take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| ArtifactFailure::io(stage, path, e))?;
    if bytes.len() as u64 > maximum {
        return Err(limit(stage, format!("{} exceeds {maximum} bytes", path.display())));
    }
    check_read(path, &file, &opened, bytes.len() as u64, stage)?;
    Ok(bytes)
}

fn private_directory(path: &Path) -> Result<(), ArtifactFailure> {
    match fs::symlink_metadata(path) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or_else(|| limit("path", "workspace has no parent"))?;
            if fs::symlink_metadata(parent).is_err() {
                private_directory(parent)?;
            } else {
                metadata(parent, true, "workspace")?;
            }
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(ArtifactFailure::io("workspace", path, error)),
            }
        }
        Err(error) => return Err(ArtifactFailure::io("workspace", path, error)),
    }
    let value = metadata(path, true, "workspace")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if value.permissions().mode() & 0o077 != 0 {
            return Err(limit("workspace", format!("{} must have private permissions", path.display())));
        }
    }
    #[cfg(not(unix))]
    let _ = value;
    Ok(())
}

fn fresh_workspace(base: &Path) -> Result<PathBuf, ArtifactFailure> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    private_directory(base)?;
    for _ in 0..128 {
        let path = base.join(format!(
            "ingest-artifact-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&path) {
            Ok(()) => {
                private_directory(&path)?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(ArtifactFailure::io("workspace", &path, error)),
        }
    }
    Err(limit("workspace", "cannot reserve a fresh private workspace"))
}

fn new_file(path: &Path) -> Result<File, ArtifactFailure> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).map_err(|e| ArtifactFailure::io("workspace", path, e))
}

fn seal_file(path: &Path, executable: bool) -> Result<(), ArtifactFailure> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(if executable { 0o500 } else { 0o400 }))
            .map_err(|e| ArtifactFailure::io("workspace", path, e))
    }
    #[cfg(not(unix))]
    {
        let _ = executable;
        let mut permissions = metadata(path, false, "workspace")?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions)
            .map_err(|e| ArtifactFailure::io("workspace", path, e))
    }
}

fn write_snapshot(path: &Path, bytes: &[u8]) -> Result<(), ArtifactFailure> {
    let mut file = new_file(path)?;
    file.write_all(bytes).map_err(|e| ArtifactFailure::io("workspace", path, e))?;
    file.sync_all().map_err(|e| ArtifactFailure::io("workspace", path, e))?;
    drop(file);
    seal_file(path, false)
}

/// Stream bounded bytes through the real S0 BLAKE3 implementation, optionally to a new file.
fn digest_input(
    path: &Path,
    maximum: u64,
    stage: &'static str,
    mut destination: Option<&mut File>,
) -> Result<(String, u64), ArtifactFailure> {
    let (mut file, opened) = open_input(path, maximum, stage)?;
    let mut hasher = Blake3::new();
    let mut count = 0_u64;
    let mut buffer = [0_u8; 64 << 10];
    loop {
        let read = file.read(&mut buffer).map_err(|e| ArtifactFailure::io(stage, path, e))?;
        if read == 0 {
            break;
        }
        count = count.checked_add(read as u64).ok_or_else(|| limit(stage, "byte count overflow"))?;
        if count > maximum {
            return Err(limit(stage, format!("{} exceeds {maximum} bytes", path.display())));
        }
        hasher.update(&buffer[..read]);
        if let Some(output) = destination.as_deref_mut() {
            output.write_all(&buffer[..read]).map_err(|e| ArtifactFailure::io("workspace", path, e))?;
        }
    }
    check_read(path, &file, &opened, count, stage)?;
    Ok((hasher.finalize().to_hex(), count))
}

fn copy_snapshot(
    source: &Path,
    destination: &Path,
    maximum: u64,
    expected: &str,
    executable: bool,
) -> Result<u64, ArtifactFailure> {
    let stage = if executable { "binary" } else { "cas" };
    let mut output = new_file(destination)?;
    let (digest, count) = digest_input(source, maximum, stage, Some(&mut output))?;
    if digest != expected {
        let detail = format!("{} hashes to {digest}, expected {expected}", source.display());
        return Err(if executable {
            mismatch("binary", detail)
        } else {
            ArtifactFailure::corrupt("cas", detail)
        });
    }
    output.sync_all().map_err(|e| ArtifactFailure::io("workspace", destination, e))?;
    drop(output);
    seal_file(destination, executable)?;
    Ok(count)
}

fn validate_row(row: &AirlockRow) -> Result<(), ArtifactFailure> {
    if row.bin != INGEST_BIN || row.lane != "ingest" || row.effect != EffectClass::Pure {
        return Err(limit("row", "the selected row does not admit the Pure fdcare-ingest operation"));
    }
    for (name, value) in [("binary", &row.binary), ("producer", &row.producer), ("closure", &row.closure)] {
        if Digest32::from_hex(value).is_err() {
            return Err(limit("row", format!("{name} is not a 64-digit digest")));
        }
    }
    if row.closure != row.producer {
        return Err(mismatch("producer", "row producer and source-closure fingerprint differ"));
    }
    let b = &row.budget;
    if b.schema != SCHEMA_NDJSON_OBJECT
        || [b.stdout_max_bytes, b.stderr_max_bytes, b.line_max_bytes, b.max_lines,
            b.cpu_ms, b.memory_bytes, b.deadline_ms].contains(&0)
    {
        return Err(limit("row", "the selected row must have a recognized schema and bounded nonzero limits"));
    }
    Ok(())
}

pub(crate) struct CrossingInputs {
    digest: String,
    pub(crate) manifests: Vec<SourceManifest>,
    pub(crate) missing_lanes: usize,
}

pub(crate) fn crossing_inputs(bytes: &[u8], producer: &str) -> Result<CrossingInputs, ArtifactFailure> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|e| ArtifactFailure::corrupt("crossing", format!("crossing is not UTF-8: {e}")))?;
    if !raw.ends_with('\n') || raw.contains('\r') {
        return Err(ArtifactFailure::corrupt("crossing", "canonical crossing requires LF-terminated lines"));
    }
    let mut lines = raw.lines();
    let header = lines.next().ok_or_else(|| ArtifactFailure::corrupt("crossing", "missing crossing header"))?;
    if header.len() > MAX_HEADER_BYTES {
        return Err(limit("crossing", "crossing header exceeds its byte limit"));
    }
    let expected = Digest32::from_hex(producer)
        .map_err(|_| limit("row", "the independent producer pin is invalid"))?;
    crate::stack::verify_ingest_crossing_producer(raw, expected)
        .map_err(|e| mismatch("producer", e.detail))?;
    let parsed = parse_json(header)
        .map_err(|e| ArtifactFailure::corrupt("crossing", format!("invalid header: {e}")))?;
    let count = parsed.as_object()
        .and_then(|object| object.get("manifest_count"))
        .and_then(JsonValue::as_i128)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| ArtifactFailure::corrupt("crossing", "manifest_count is not a nonnegative integer"))?;
    if count > MAX_ROWS {
        return Err(limit("crossing", format!("manifest_count exceeds {MAX_ROWS}")));
    }
    let mut manifests = Vec::with_capacity(count);
    let mut missing_lanes = 0;
    for line in lines {
        if line.is_empty() || line.len() > MAX_MANIFEST_BYTES {
            return Err(limit("crossing", "crossing contains an empty or oversized manifest row"));
        }
        if manifests.len() >= MAX_ROWS {
            return Err(limit("crossing", format!("crossing exceeds {MAX_ROWS} rows")));
        }
        let manifest = SourceManifest::from_json_line(line)
            .map_err(|e| ArtifactFailure::corrupt("crossing", e.detail))?;
        missing_lanes += usize::from(manifest.capture_status.is_missing());
        manifests.push(manifest);
    }
    if manifests.len() != count {
        return Err(ArtifactFailure::corrupt("crossing", "manifest_count differs from submitted row count"));
    }
    // This wrapper may select an older, independently pinned native binary. Enforce the S0
    // derived bindings here too, rather than trusting that binary to contain newer checks.
    let contract = parsed.as_object()
        .and_then(|header| header.get("contract"))
        .and_then(JsonValue::as_object)
        .ok_or_else(|| ArtifactFailure::corrupt("crossing-contract", "crossing contract is missing"))?;
    let references: Vec<Digest32> = manifests.iter().map(SourceManifest::canonical_digest).collect();
    let supplied = contract.get("manifests").and_then(JsonValue::as_array)
        .ok_or_else(|| ArtifactFailure::corrupt("crossing-contract", "contract manifest references are missing"))?;
    if supplied.len() != references.len()
        || supplied.iter().zip(&references).any(|(raw, expected)| {
            raw.as_str().and_then(|value| Digest32::from_hex(value).ok()) != Some(*expected)
        })
    {
        return Err(ArtifactFailure::corrupt(
            "crossing-contract", "contract manifest references differ from the submitted rows",
        ));
    }
    for (key, expected) in [
        ("rights", ingest_crossing_rights_digest(&manifests)),
        ("lineage", ingest_crossing_lineage_digest(&references)),
    ] {
        if contract.get(key).and_then(JsonValue::as_str)
            .and_then(|value| Digest32::from_hex(value).ok()) != Some(expected)
        {
            return Err(ArtifactFailure::corrupt(
                "crossing-contract", format!("contract {key} differs from the submitted row bindings"),
            ));
        }
    }
    Ok(CrossingInputs {
        digest: Digest32::blake3(bytes).to_hex(),
        manifests,
        missing_lanes,
    })
}

fn verification_budget(row: &AirlockRow) -> ResourceBudget {
    let mut budget = row.budget.clone();
    // Tightening the operation schema never expands any admitted resource limit.
    budget.max_lines = 1;
    if !budget.required_keys.iter().any(|key| key == "ok") {
        budget.required_keys.push("ok".to_owned());
    }
    budget
}

fn verifier_object(outcome: &RunOutcome) -> Result<BTreeMap<String, JsonValue>, ArtifactFailure> {
    if outcome.lines != 1 {
        return Err(limit("verifier-schema", "verify must emit exactly one JSON object"));
    }
    let raw = std::str::from_utf8(&outcome.stdout)
        .map_err(|e| limit("verifier-schema", format!("verifier stdout is not UTF-8: {e}")))?;
    match parse_json(raw).map_err(|e| limit("verifier-schema", format!("verifier stdout: {e}")))? {
        JsonValue::Object(object) => Ok(object),
        _ => Err(limit("verifier-schema", "verifier stdout is not an object")),
    }
}

fn json_str<'a>(object: &'a BTreeMap<String, JsonValue>, key: &str) -> Option<&'a str> {
    object.get(key).and_then(JsonValue::as_str)
}

fn verifier_failure(
    object: &BTreeMap<String, JsonValue>,
    outcome: &RunOutcome,
) -> ArtifactFailure {
    let invalid = || limit("verifier-schema", "verifier failed without a valid catalogued refusal");
    let Some(code) = json_str(object, "refusal_code") else { return invalid() };
    let Some(number) = code.strip_prefix("FDCARE-REF-").and_then(|raw| raw.parse::<u16>().ok()) else {
        return invalid();
    };
    let Some(expected_exit) = RefusalCatalog::embedded_m0().exit_for_code(number) else {
        return invalid();
    };
    if code != format!("FDCARE-REF-{number:03}")
        || object.get("ok").and_then(JsonValue::as_bool) != Some(false)
        || outcome.exit_code != Some(expected_exit.as_i32())
        || object.get("exit_code").and_then(JsonValue::as_i128) != Some(i128::from(expected_exit.as_i32()))
    {
        return invalid();
    }
    let (Some(name), Some(fix), Some(detail)) = (
        json_str(object, "refusal_name"),
        json_str(object, "refusal_fix"),
        json_str(object, "detail"),
    ) else {
        return invalid();
    };
    ArtifactFailure {
        code: code.to_owned(),
        name: name.to_owned(),
        exit_code: expected_exit.as_i32(),
        fix: fix.to_owned(),
        stage: "verifier".to_owned(),
        detail: detail.into(),
    }
}

fn path_arg(path: &Path) -> Result<String, ArtifactFailure> {
    path.to_str().map(ToOwned::to_owned)
        .ok_or_else(|| limit("path", "verifier arguments require UTF-8 paths"))
}

pub(crate) fn verify_closure_receipt_for_row(
    row: &AirlockRow,
    receipt_path: &Path,
    allow_n_minus_1: bool,
) -> Result<String, ArtifactFailure> {
    let resolved = absolute(receipt_path)?;
    let bytes = read_input(&resolved, MAX_RECEIPT_BYTES, "closure-receipt")?;
    let raw = std::str::from_utf8(&bytes).map_err(|e| {
        ArtifactFailure::corrupt("closure-receipt", format!("closure receipt is not UTF-8: {e}"))
    })?;
    let (receipt, _) = ClosureReceipt::decode_with_compat(raw, allow_n_minus_1)
        .map_err(ArtifactFailure::from_closure_receipt)?;
    if receipt.row != row.id {
        return Err(limit(
            "closure-receipt",
            format!(
                "closure receipt row '{}' does not match active airlock row '{}'",
                receipt.row, row.id
            ),
        ));
    }
    if receipt.source_tree.to_hex() != row.closure {
        return Err(mismatch(
            "closure-receipt",
            format!(
                "closure receipt source_tree={} disagrees with row '{}' closure={}",
                receipt.source_tree.to_hex(),
                row.id,
                row.closure
            ),
        ));
    }
    if receipt.output.to_hex() != row.binary {
        return Err(mismatch(
            "closure-receipt",
            format!(
                "closure receipt output={} disagrees with row '{}' binary={}",
                receipt.output.to_hex(),
                row.id,
                row.binary
            ),
        ));
    }
    let mut expected_siblings = Vec::with_capacity(row.sibling_trees.len());
    for sib in &row.sibling_trees {
        let blake3 = Digest32::from_hex(&sib.digest).map_err(|e| {
            limit(
                "row",
                format!("invalid sibling digest '{}' on row '{}': {e}", sib.digest, row.id),
            )
        })?;
        expected_siblings.push(SiblingTreeDigest {
            name: sib.path.clone(),
            blake3,
        });
    }
    expected_siblings.sort();
    if receipt.sibling_trees != expected_siblings {
        return Err(mismatch(
            "closure-receipt",
            format!(
                "closure receipt sibling_trees ({}) disagree with row '{}' ({})",
                receipt.sibling_trees.len(),
                row.id,
                expected_siblings.len()
            ),
        ));
    }
    Ok(receipt.canonical_digest().to_hex())
}

/// Verify a real selected binary and a submitted crossing/store against independently trusted pins.
///
/// The input tree is never passed to the child. A bounded private copy of the hash-matched
/// executable and referenced inputs prevents input-path replacement from changing what is
/// verified. The original executable is rehashed after the call as well. Normal OS permissions
/// are not a sandbox against another hostile process with the same user identity.
pub fn verify_ingest_artifact(
    row: &AirlockRow,
    request: &ArtifactRequest,
    work_root: &Path,
) -> Result<ArtifactReport, ArtifactFailure> {
    verify_ingest_artifact_with_receipt(row, request, None, false, work_root)
}

/// Verify a real selected binary, submitted crossing/store, and an optional `FMT-CLOSURE-1`
/// closure receipt bound to the same active airlock row.
pub fn verify_ingest_artifact_with_receipt(
    row: &AirlockRow,
    request: &ArtifactRequest,
    closure_receipt: Option<&Path>,
    allow_n_minus_1: bool,
    work_root: &Path,
) -> Result<ArtifactReport, ArtifactFailure> {
    validate_row(row)?;
    if !request.binary.is_absolute() {
        return Err(limit("binary", "select an absolute --binary path"));
    }
    let closure_receipt_digest = match closure_receipt {
        Some(path) => Some(verify_closure_receipt_for_row(row, path, allow_n_minus_1)?),
        None => None,
    };
    let closure_receipt_verified = closure_receipt_digest.is_some();
    let binary = absolute(&request.binary)?;
    let manifest = absolute(&request.manifest)?;
    let store = absolute(&request.store)?;
    let sources = absolute(&request.sources)?;
    let (binary_digest, _) = digest_input(&binary, MAX_BINARY_BYTES, "binary", None)?;
    if binary_digest != row.binary {
        return Err(mismatch("binary", format!("selected binary hashes to {binary_digest}, row admits {}", row.binary)));
    }
    metadata(&store, true, "cas")?;
    let crossing_bytes = read_input(&manifest, MAX_CROSSING_BYTES, "crossing")?;
    let crossing = crossing_inputs(&crossing_bytes, &row.producer)?;
    let sources_bytes = read_input(&sources, MAX_REGISTRY_BYTES, "sources")?;
    let workspace = fresh_workspace(&absolute(work_root)?)?;
    let private_binary = workspace.join(INGEST_BIN);
    copy_snapshot(&binary, &private_binary, MAX_BINARY_BYTES, &row.binary, true)?;
    let private_manifest = workspace.join("crossing.jsonl");
    let private_sources = workspace.join("sources.toml");
    write_snapshot(&private_manifest, &crossing_bytes)?;
    write_snapshot(&private_sources, &sources_bytes)?;
    let private_store = workspace.join("store");
    for relative in ["", "cas", "cas/blake3", "manifests", "quarantine"] {
        private_directory(&private_store.join(relative))?;
    }
    let mut seen = BTreeSet::new();
    let mut copied_cas_bytes = 0_u64;
    for entry in &crossing.manifests {
        if entry.capture_status.is_missing() {
            continue;
        }
        let digest = entry.cas_blake3.to_hex();
        if !seen.insert(digest.clone()) {
            continue;
        }
        let relative = PathBuf::from("cas").join("blake3").join(&digest[..2]).join(&digest);
        let destination = private_store.join(&relative);
        private_directory(destination.parent().ok_or_else(|| limit("cas", "CAS path has no parent"))?)?;
        let remaining = MAX_CAS_TOTAL_BYTES.saturating_sub(copied_cas_bytes);
        copied_cas_bytes += copy_snapshot(
            &store.join(&relative),
            &destination,
            MAX_CAS_BLOB_BYTES.min(remaining),
            &digest,
            false,
        )?;
    }
    let spec = CallSpec {
        args: vec![
            "verify".to_owned(),
            "--manifest".to_owned(), path_arg(&private_manifest)?,
            "--store".to_owned(), path_arg(&private_store)?,
            "--sources".to_owned(), path_arg(&private_sources)?,
            "--expected-producer".to_owned(), row.producer.clone(),
        ],
        cwd: Some(&workspace),
        expect_binary: Some(row.binary.clone()),
        ..CallSpec::default()
    };
    let outcome = run_airlocked(&private_binary, &spec, &verification_budget(row))?;
    for checked in [&private_binary, &binary] {
        let (digest, _) = digest_input(checked, MAX_BINARY_BYTES, "binary", None)?;
        if digest != row.binary {
            return Err(mismatch("binary", format!("{} changed during verification", checked.display())));
        }
    }
    let output = verifier_object(&outcome)?;
    if outcome.exit_code != Some(0) || output.get("ok").and_then(JsonValue::as_bool) != Some(true) {
        return Err(verifier_failure(&output, &outcome));
    }
    if json_str(&output, "command") != Some("verify")
        || json_str(&output, "crossing_digest") != Some(crossing.digest.as_str())
    {
        return Err(mismatch("verifier-output", "verifier output is not bound to the submitted canonical crossing"));
    }
    let verified_blobs = crossing.manifests.len() - crossing.missing_lanes;
    for (key, count) in [
        ("total_rows", crossing.manifests.len()),
        ("verified_blobs", verified_blobs),
        ("missing_lanes", crossing.missing_lanes),
    ] {
        if output.get(key).and_then(JsonValue::as_i128) != Some(count as i128) {
            return Err(limit("verifier-schema", format!("verifier returned a different {key}")));
        }
    }
    let contract_digest = json_str(&output, "contract_digest")
        .filter(|value| Digest32::from_hex(value).is_ok())
        .ok_or_else(|| limit("verifier-schema", "verifier returned an invalid contract_digest"))?;
    Ok(ArtifactReport {
        row: row.id.clone(),
        row_digest: row_digest(row),
        binary_digest,
        producer: row.producer.clone(),
        crossing_digest: crossing.digest,
        contract_digest: contract_digest.to_owned(),
        sources_digest: Digest32::blake3(&sources_bytes).to_hex(),
        verifier_stdout_digest: Digest32::blake3(&outcome.stdout).to_hex(),
        total_rows: crossing.manifests.len(),
        verified_blobs,
        missing_lanes: crossing.missing_lanes,
        unique_cas_objects: seen.len(),
        copied_cas_bytes,
        closure_receipt_verified,
        closure_receipt_digest,
    })
}

/// Load exactly one active ingest row from a bounded snapshot of the independent registry.
pub fn load_ingest_row(repo_root: &Path) -> Result<AirlockRow, ArtifactFailure> {
    let path = absolute(&repo_root.join(AIRLOCKS_REGISTRY))?;
    let bytes = read_input(&path, MAX_REGISTRY_BYTES, "row")?;
    let raw = std::str::from_utf8(&bytes)
        .map_err(|e| limit("row", format!("airlock registry is not UTF-8: {e}")))?;
    let document = crate::toml_lite::parse(raw)
        .map_err(|e| limit("row", format!("invalid airlock registry: {e}")))?;
    for (key, expected) in [
        ("schema", "fdcare.airlocks/1"),
        ("format", "FMT-AIRLOCK-1"),
        ("milestone", "M0"),
    ] {
        if document.get_path(&["meta", key]).and_then(crate::toml_lite::Value::as_str) != Some(expected) {
            return Err(limit("row", format!("airlock registry meta.{key} must be {expected}")));
        }
    }
    if let Some(entries) = document.get("airlock").and_then(crate::toml_lite::Value::as_array) {
        for entry in entries {
            let Some(fields) = entry.as_table() else { continue };
            let text = |key: &str| fields.get(key).and_then(crate::toml_lite::Value::as_str);
            if text("status") == Some("active")
                && text("bin") == Some(INGEST_BIN)
                && text("milestone") != Some("M0")
            {
                return Err(limit("row", "an active ingest row is outside the M0 admission milestone"));
            }
        }
    }
    let mut rows = parse_airlock_rows_text(raw)?.into_iter().filter(|row| row.bin == INGEST_BIN);
    let row = rows.next().ok_or_else(|| limit("row", "no active fdcare-ingest row"))?;
    if rows.next().is_some() {
        return Err(limit("row", "more than one active fdcare-ingest row"));
    }
    validate_row(&row)?;
    Ok(row)
}

const USAGE: &str = "Usage: xtask verify-ingest-artifact --binary ABS_PATH --manifest PATH --store PATH [--sources PATH] [--closure-receipt PATH [--allow-n-minus-1]] [--json]\n";

/// Execute the additive, strict artifact verifier. Producer pins cannot be set by CLI input.
pub fn execute_verify_ingest_artifact_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    if args.len() == 1 && matches!(args[0].as_str(), "--help" | "-h" | "help") {
        return (0, USAGE.to_owned(), String::new());
    }
    let bad_args = |detail: &str| (2, String::new(), format!("{detail}\n{USAGE}"));
    let mut values = BTreeMap::new();
    let mut json = false;
    let mut allow_n_minus_1 = false;
    let mut index = 0;
    while index < args.len() {
        let flag = args[index].as_str();
        if flag == "--json" {
            if json {
                return bad_args("duplicate --json");
            }
            json = true;
            index += 1;
            continue;
        }
        if flag == "--allow-n-minus-1" {
            if allow_n_minus_1 {
                return bad_args("duplicate --allow-n-minus-1");
            }
            allow_n_minus_1 = true;
            index += 1;
            continue;
        }
        if !matches!(
            flag,
            "--binary" | "--manifest" | "--store" | "--sources" | "--closure-receipt"
        ) {
            return bad_args(&format!("unknown option {flag}"));
        }
        let Some(value) = args.get(index + 1).filter(|value| !value.starts_with("--")) else {
            return bad_args(&format!("missing value for {flag}"));
        };
        if values.insert(flag, value.as_str()).is_some() {
            return bad_args(&format!("duplicate {flag}"));
        }
        index += 2;
    }
    if allow_n_minus_1 && !values.contains_key("--closure-receipt") {
        return bad_args("--allow-n-minus-1 requires --closure-receipt");
    }
    let (Some(binary), Some(manifest), Some(store)) = (
        values.get("--binary"), values.get("--manifest"), values.get("--store"),
    ) else {
        return bad_args("--binary, --manifest and --store are required");
    };
    if !Path::new(binary).is_absolute() {
        return bad_args("--binary must be an absolute path");
    }
    let closure_receipt = values.get("--closure-receipt").map(PathBuf::from);
    let request = ArtifactRequest {
        binary: PathBuf::from(*binary),
        manifest: PathBuf::from(*manifest),
        store: PathBuf::from(*store),
        sources: values.get("--sources")
            .map(|value| PathBuf::from(*value))
            .unwrap_or_else(|| repo_root.join("registries/sources.toml")),
    };
    let work_root = std::env::var_os("BUILD_SSD")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target"))
        .join("ingest-artifact-verification");
    let result = load_ingest_row(repo_root).and_then(|row| {
        verify_ingest_artifact_with_receipt(
            &row,
            &request,
            closure_receipt.as_deref(),
            allow_n_minus_1,
            &work_root,
        )
    });
    match result {
        Ok(report) => (
            0,
            format!("{}\n", if json { report.to_json() } else { report.summary_line() }),
            String::new(),
        ),
        Err(error) => (
            error.exit_code,
            if json { format!("{}\n", error.to_json()) } else { String::new() },
            format!("{error}\n"),
        ),
    }
}
