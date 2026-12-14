//! Immutable retention and exact replay of already captured SEC filing evidence.
//!
//! A bundle is a fixed profile of the existing FMT-LINEAGE-1 codec, addressed by
//! its canonical BLAKE3 digest. Its ordered inputs retain the original manifest,
//! filing, terms, independently pinned recipe and complete reproduction report.
//! Retention never changes a source manifest or capture clock, appends capture
//! history, or creates an admission/witness. Replay accepts no replacement input
//! or observation date and performs no filesystem writes.
//!
//! Storage uses the existing synchronized immutable CAS publisher. The root is
//! installed only after all dependencies, so an interrupted write is retryable
//! and cannot make an incomplete new bundle visible. As with the snapshot
//! store, the root and its ancestors must be stable, operator-controlled paths;
//! these std-only checks are not an adversarial filesystem sandbox.

use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json};
use fdcare_core::rights::{InputRole, LineageNode, OdblClass};
use fdcare_core::time::CivilDate;

use crate::snapshot::{SnapshotRefusal, SnapshotStore, read_bounded};

use super::MAX_MANIFEST_BYTES;
use super::reproduce::{
    ADAPTER_VERSION, MAX_FILING_BYTES, MAX_RECIPE_BYTES, MAX_TERMS_BYTES,
    ReproductionReport, reproduce_filing,
};

/// Maximum retained complete report, checked before publication and while reading.
pub const MAX_REPORT_BYTES: usize = 64 * 1024 * 1024;
/// Maximum canonical lineage root; this profile has exactly five ordered inputs.
pub const MAX_BUNDLE_BYTES: usize = 512;
const MAX_HEADER_BYTES: usize = 32 * 1024;
const TRANSFORM: &[u8] = b"fdcare:edgar-retained-reproduction:v1\0";
const ROLES: [InputRole; 5] = [
    InputRole::Selection,
    InputRole::ValueSource,
    InputRole::Selection,
    InputRole::Selection,
    InputRole::Rendering,
];
const LIMITS: [usize; 5] = [
    MAX_MANIFEST_BYTES, MAX_FILING_BYTES, MAX_TERMS_BYTES, MAX_RECIPE_BYTES,
    MAX_REPORT_BYTES,
];

/// Original bytes plus the independently supplied recipe pin and observation date.
/// The date bounds the reproduction; it never becomes a new source capture clock.
#[derive(Clone, Copy, Debug)]
pub struct ReproductionInputs<'a> {
    pub manifest: &'a [u8],
    pub filing: &'a [u8],
    pub terms: &'a [u8],
    pub recipe: &'a [u8],
    pub expected_recipe_digest: Digest32,
    pub as_of: CivilDate,
}

/// Addresses of a durable reproduction archive, not source-capture admission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetentionReceipt {
    pub bundle_digest: Digest32,
    pub report_digest: Digest32,
    pub recipe_digest: Digest32,
    pub as_of: CivilDate,
    pub exit_code: i32,
}

impl RetentionReceipt {
    /// Deterministic receipt with no generated capture date or witness claim.
    pub fn to_json_line(&self) -> String {
        format!(
            "{{\"record\":\"edgar_retention\",\"bundle_digest\":\"{}\",\"report_digest\":\"{}\",\"recipe_digest\":\"{}\",\"as_of\":\"{}\",\"exit\":{},\"new_source_capture\":false,\"source_manifest_rewritten\":false,\"independent_witness\":false,\"public_gate_passed\":false}}",
            self.bundle_digest, self.report_digest, self.recipe_digest, self.as_of,
            self.exit_code,
        )
    }
}

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

fn missing() -> SnapshotRefusal {
    SnapshotRefusal::source_missing(None, "a retained SEC reproduction object is unavailable")
}

fn digest_mismatch() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-235", code_num: 235, name: "DigestMismatch", exit_code: 8,
        fix: "never repaired in place; verify the independently pinned bundle and original evidence",
        source_id: None, detail: "retained SEC reproduction bytes differ from their content address".into(),
    }
}

fn divergence() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-236", code_num: 236, name: "ReplayDivergence", exit_code: 8,
        fix: "replay with the original reader and retained interpretation; never replace recorded output",
        source_id: None, detail: "the retained SEC reader identity or reproduced report differs".into(),
    }
}

fn safe_components(path: &Path) -> Result<(), SnapshotRefusal> {
    if !path.is_absolute() || path.parent().is_none() || path.as_os_str().len() > 4096
        || path.components().any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
    {
        return Err(invalid("SEC archive paths require an absolute root without traversal"));
    }
    Ok(())
}

fn private_permissions(metadata: &fs::Metadata) -> Result<(), SnapshotRefusal> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o022 != 0 {
            return Err(invalid("SEC archive objects and directories must not be writable by other users"));
        }
    }
    #[cfg(not(unix))]
    let _ = metadata;
    Ok(())
}

/// Inspect every existing ancestor without following a symlink. Missing paths
/// are permitted only during a writer's no-publication preflight.
fn inspect(path: &Path, file: bool, allow_missing: bool)
    -> Result<Option<fs::Metadata>, SnapshotRefusal>
{
    safe_components(path)?;
    let parts: Vec<_> = path.components().collect();
    let mut ancestor = PathBuf::new();
    let mut last = None;
    for (index, part) in parts.iter().enumerate() {
        ancestor.push(part.as_os_str());
        let metadata = match fs::symlink_metadata(&ancestor) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound && allow_missing => return Ok(None),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(missing()),
            Err(_) => return Err(invalid("a SEC archive path is inaccessible")),
        };
        let want_file = file && index + 1 == parts.len();
        if metadata.file_type().is_symlink()
            || (want_file && !metadata.is_file())
            || (!want_file && !metadata.is_dir())
        {
            return Err(invalid("SEC archive paths must use real directories and regular files"));
        }
        last = Some(metadata);
    }
    Ok(last)
}

fn directory(path: &Path, create: bool) -> Result<(), SnapshotRefusal> {
    safe_components(path)?;
    if !create {
        let metadata = inspect(path, false, false)?.ok_or_else(missing)?;
        return private_permissions(&metadata);
    }
    let mut ancestor = PathBuf::new();
    for component in path.components() {
        ancestor.push(component.as_os_str());
        match fs::symlink_metadata(&ancestor) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let mut builder = fs::DirBuilder::new();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    builder.mode(0o700);
                }
                match builder.create(&ancestor) {
                    Ok(()) => {
                        File::open(ancestor.parent().ok_or_else(|| invalid("SEC archive parent is absent"))?)
                            .and_then(|file| file.sync_all())
                            .map_err(|_| invalid("cannot synchronize a SEC archive directory"))?;
                    }
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(_) => return Err(invalid("cannot create a private SEC archive directory")),
                }
                let metadata = fs::symlink_metadata(&ancestor)
                    .map_err(|_| invalid("cannot inspect a SEC archive directory"))?;
                if !metadata.is_dir() || metadata.file_type().is_symlink() {
                    return Err(invalid("a SEC archive directory changed during creation"));
                }
                private_permissions(&metadata)?;
            }
            _ => return Err(invalid("SEC archive directories must not be files or symlinks")),
        }
    }
    private_permissions(&fs::symlink_metadata(path)
        .map_err(|_| invalid("cannot inspect the SEC archive root"))?)
}

#[cfg(unix)]
fn same_file(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(not(unix))]
fn same_file(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    left.len() == right.len() && left.modified().ok() == right.modified().ok()
}

fn cas_path(root: &Path, digest: Digest32) -> PathBuf {
    let hex = digest.to_hex();
    root.join("cas/blake3").join(&hex[..2]).join(hex)
}

fn read_object(root: &Path, digest: Digest32, limit: usize) -> Result<Vec<u8>, SnapshotRefusal> {
    let path = cas_path(root, digest);
    directory(path.parent().ok_or_else(|| invalid("SEC CAS parent is absent"))?, false)?;
    let before = inspect(&path, true, false)?.ok_or_else(missing)?;
    private_permissions(&before)?;
    if before.len() > limit as u64 {
        return Err(invalid("a retained SEC object exceeds its byte bound"));
    }
    let bytes = read_bounded(&path, limit)
        .map_err(|_| invalid("cannot read a bounded retained SEC object"))?;
    let after = inspect(&path, true, false)?.ok_or_else(missing)?;
    if !same_file(&before, &after) || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
    {
        return Err(invalid("a retained SEC object changed while being read"));
    }
    if Digest32::blake3(&bytes) != digest { return Err(digest_mismatch()); }
    Ok(bytes)
}

fn lineage(digests: [Digest32; 5]) -> LineageNode {
    LineageNode {
        inputs: digests.into_iter().zip(ROLES).collect(),
        transform: Digest32::blake3(TRANSFORM),
        odbl: OdblClass::NotDerived,
    }
}

fn bundle_inputs(bytes: &[u8]) -> Result<[Digest32; 5], SnapshotRefusal> {
    if bytes.is_empty() || bytes.len() > MAX_BUNDLE_BYTES {
        return Err(invalid("retained SEC bundle exceeds its byte bound"));
    }
    let node = LineageNode::decode_canonical(bytes)
        .map_err(|_| invalid("retained SEC bundle is not canonical FMT-LINEAGE-1"))?;
    if node.inputs.len() != ROLES.len()
        || node.inputs.iter().zip(ROLES).any(|((_, role), expected)| *role != expected)
        || node.transform != Digest32::blake3(TRANSFORM) || node.odbl != OdblClass::NotDerived
    {
        return Err(invalid("retained SEC bundle has an unsupported input profile"));
    }
    let mut digests = [Digest32::from_bytes([0; 32]); 5];
    for (slot, (digest, _)) in digests.iter_mut().zip(node.inputs) { *slot = digest; }
    if lineage(digests).to_canonical_bytes() != bytes {
        return Err(invalid("retained SEC bundle has a noncanonical encoding"));
    }
    Ok(digests)
}

fn retained_date(report: &[u8], recipe_digest: Digest32) -> Result<CivilDate, SnapshotRefusal> {
    let end = report.iter().position(|byte| *byte == b'\n')
        .ok_or_else(|| invalid("retained SEC report has no complete header"))?;
    if end > MAX_HEADER_BYTES || report.last() != Some(&b'\n') {
        return Err(invalid("retained SEC report header or framing is invalid"));
    }
    let header = parse_json(std::str::from_utf8(&report[..end])
        .map_err(|_| invalid("retained SEC report header is not UTF-8"))?)
        .map_err(|_| invalid("retained SEC report header is malformed"))?;
    let fields = header.as_object().ok_or_else(|| invalid("retained SEC report header is not an object"))?;
    let text = |name: &str| fields.get(name).and_then(JsonValue::as_str);
    if text("record") != Some("reproduction")
        || text("schema") != Some("fdcare.edgar-reproduction-read/1")
    {
        return Err(invalid("retained SEC report has an unsupported schema"));
    }
    let adapter_digest = Digest32::blake3(include_bytes!("reproduce.rs")).to_hex();
    if text("adapter") != Some(ADAPTER_VERSION)
        || text("adapter_digest") != Some(adapter_digest.as_str())
    { return Err(divergence()); }
    let expected_recipe = recipe_digest.to_hex();
    if text("recipe_digest") != Some(expected_recipe.as_str()) {
        return Err(digest_mismatch());
    }
    super::date(text("as_of").ok_or_else(|| invalid("retained SEC observation date is absent"))?)
}

/// Retain a fully reproduced selection, publishing its content-addressed root last.
/// Original capture bytes and dates survive unchanged. A failed validation never
/// creates the archive, and exact retries reuse immutable objects without rewriting.
pub fn retain_reproduction(
    root: &Path,
    input: ReproductionInputs<'_>,
) -> Result<RetentionReceipt, SnapshotRefusal> {
    safe_components(root)?;
    let report = reproduce_filing(input.manifest, input.filing, input.terms,
        input.recipe, input.expected_recipe_digest, input.as_of)?;
    let report_text = report.to_jsonl();
    if report_text.len() > MAX_REPORT_BYTES {
        return Err(invalid("reproduced SEC report exceeds the retention byte bound"));
    }
    let objects = [input.manifest, input.filing, input.terms, input.recipe, report_text.as_bytes()];
    let digests = objects.map(Digest32::blake3);
    let node = lineage(digests);
    let node_bytes = node.to_canonical_bytes();
    let bundle_digest = node.digest();
    let receipt = RetentionReceipt {
        bundle_digest, report_digest: digests[4], recipe_digest: digests[3],
        as_of: input.as_of, exit_code: report.exit_code(),
    };

    directory(root, true)?;
    let store = SnapshotStore::open(root.to_path_buf())?;
    for child in ["cas", "cas/blake3", ".pending"] { directory(&root.join(child), false)?; }
    let _admission = store.lock_admission()?;
    let mut writes: Vec<_> = objects.into_iter().zip(LIMITS).collect();
    writes.push((node_bytes.as_slice(), MAX_BUNDLE_BYTES));
    // Validate all existing targets before publishing even the first new object.
    for (bytes, limit) in &writes {
        let digest = Digest32::blake3(bytes);
        let path = cas_path(root, digest);
        if inspect(&path, true, true)?.is_some()
            && read_object(root, digest, *limit)? != *bytes
        { return Err(digest_mismatch()); }
    }
    for (bytes, limit) in writes {
        let path = cas_path(root, Digest32::blake3(bytes));
        directory(path.parent().ok_or_else(|| invalid("SEC CAS parent is absent"))?, true)?;
        crate::snapshot::aggregate::publish_immutable(root, &path, bytes, limit)
            .map_err(|_| invalid("cannot publish an immutable SEC reproduction object"))?;
    }
    Ok(receipt)
}

/// Reproduce exclusively from a caller-pinned retained bundle, at its original
/// observation date. The source reader and complete output must agree exactly;
/// no timestamps, replacement recipes, capture records or CAS writes are accepted.
pub fn replay_reproduction(
    root: &Path,
    bundle_digest: Digest32,
) -> Result<ReproductionReport, SnapshotRefusal> {
    directory(root, false)?;
    for child in ["cas", "cas/blake3"] { directory(&root.join(child), false)?; }
    let node = read_object(root, bundle_digest, MAX_BUNDLE_BYTES)?;
    let digests = bundle_inputs(&node)?;
    let mut objects = Vec::with_capacity(digests.len());
    for (digest, limit) in digests.into_iter().zip(LIMITS) {
        objects.push(read_object(root, digest, limit)?);
    }
    let as_of = retained_date(&objects[4], digests[3])?;
    let report = reproduce_filing(&objects[0], &objects[1], &objects[2], &objects[3], digests[3], as_of)?;
    let observed = report.to_jsonl();
    if observed.len() > MAX_REPORT_BYTES || observed.as_bytes() != objects[4].as_slice() {
        return Err(divergence());
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineage_profile_binds_exact_order_roles_transform_and_class() {
        let digests = std::array::from_fn(|index| Digest32::blake3(&[index as u8]));
        let node = lineage(digests);
        let bytes = node.to_canonical_bytes();
        assert_eq!(bundle_inputs(&bytes).unwrap(), digests);
        let mut bad = node.clone();
        bad.inputs.swap(0, 1);
        assert_eq!(bundle_inputs(&bad.to_canonical_bytes()).unwrap_err().code_num, 251);
        let mut bad = node.clone();
        bad.inputs[4].1 = InputRole::ValueSource;
        assert_eq!(bundle_inputs(&bad.to_canonical_bytes()).unwrap_err().code_num, 251);
        let mut bad = node.clone();
        bad.transform = Digest32::blake3(b"another transform");
        assert_eq!(bundle_inputs(&bad.to_canonical_bytes()).unwrap_err().code_num, 251);
        let mut bad = node;
        bad.odbl = OdblClass::RulingPending;
        assert_eq!(bundle_inputs(&bad.to_canonical_bytes()).unwrap_err().code_num, 251);
        for value in [Vec::new(), vec![0; MAX_BUNDLE_BYTES + 1], bytes[..bytes.len() - 1].to_vec()] {
            assert_eq!(bundle_inputs(&value).unwrap_err().code_num, 251);
        }
    }

    #[test]
    fn root_paths_reject_relative_parent_and_filesystem_root() {
        for path in [Path::new("archive"), Path::new("/"), Path::new("/retained/../elsewhere")] {
            assert_eq!(safe_components(path).unwrap_err().code_num, 251);
        }
        safe_components(Path::new("/retained/edgar")).unwrap();
    }
}
