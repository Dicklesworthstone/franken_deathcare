//! Durable native StatCan observations (BD-039, ADR-DATA-02).
//!
//! Each operator capture retains the original CSV, WDS metadata, confirmed
//! terms and source registry in CAS. An existing FMT-LINEAGE-1 node binds their
//! interpretation to a canonical FMT-VINTAGE-1 manifest. Replays accept only a
//! manifest identity, never replacement metadata or a caller-supplied capture
//! clock. These observations are not witnesses, registrations or scoreable epochs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::SourceRow;
use fdcare_core::rights::firewall::{Sensitivity, detect_personal_data, push_json_str};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass,
    Shape, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};

use crate::lanes::{LaneAdmission, LaneGate};
use crate::snapshot::{
    CaptureStatus, SnapshotRefusal, SnapshotStore, SourceCatalog, SourceManifest, read_bounded,
    read_manifest_with_staleness_check, validate_manifest_semantics,
};
use crate::statcan::{
    MAX_CSV_BYTES, MAX_METADATA_BYTES, StatCanBatch, StatCanComparison, StatCanMetadata,
    StatCanRevision,
};

const SOURCE_ID: &str = "1.22";
const TAPE_LANE: &str = "statcan-13-10-0768";
const DOMAIN: &str = "ca-native-mortality-observation";
const TRANSFORM: &[u8] = b"fdcare:statcan-native-capture:v1\0";
const MAX_TERMS_BYTES: usize = 1024 * 1024;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_HISTORY_BYTES: usize = 8 * 1024 * 1024;
const MAX_HISTORY_RECORDS: usize = 4096;
const MAX_MANIFEST_BYTES: usize = 16 * 1024;
const MAX_LINEAGE_BYTES: usize = 256;
const MAX_REPLAY_BYTES: usize = 512 * 1024 * 1024;
const INPUT_LIMITS: [usize; 4] = [
    MAX_CSV_BYTES,
    MAX_METADATA_BYTES,
    MAX_TERMS_BYTES,
    MAX_REGISTRY_BYTES,
];
const INPUT_ROLES: [InputRole; 4] = [
    InputRole::ValueSource,
    InputRole::Selection,
    InputRole::Selection,
    InputRole::Selection,
];

fn corrupt() -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(
        Some(SOURCE_ID.into()),
        "native StatCan capture or retained interpretation inputs are invalid or inaccessible",
    )
}

fn terms_drift() -> SnapshotRefusal {
    SnapshotRefusal::terms_drift_quarantined(
        Some(SOURCE_ID.into()),
        "StatCan terms differ from an admitted capture or have not been explicitly confirmed",
    )
}

/// Exact operator inputs. `population_vintage` is a declaration required by the
/// shared mortality manifest guard; this count adapter makes no population or rate claim.
#[derive(Clone, Copy, Debug)]
pub struct StatCanCaptureInput<'a> {
    pub metadata: &'a [u8],
    pub data: &'a [u8],
    pub terms: &'a [u8],
    pub population_vintage: &'a str,
    pub terms_confirmed: bool,
    pub pii_stripped: bool,
}

/// Addresses and source-clock state of an immutable operator observation.
#[derive(Clone, Debug)]
pub struct StatCanCaptureReceipt {
    pub manifest_digest: Digest32,
    pub content_digest: Digest32,
    pub interpretation_digest: Digest32,
    pub normalized_digest: Digest32,
    pub fetched: DcInstant,
    pub freshness: FreshnessState,
    pub observation_count: usize,
}

/// A batch reconstructed exclusively from the original authenticated CAS inputs.
#[derive(Clone, Debug)]
pub struct VerifiedStatCanCapture {
    pub manifest: SourceManifest,
    pub batch: StatCanBatch,
}

/// Complete changes with both authenticated captures retained as provenance.
/// This is a descriptive read, not a witnessed release or forecast resolution.
#[derive(Clone, Debug)]
pub struct StatCanRevisionReport {
    pub from: VerifiedStatCanCapture,
    pub to: VerifiedStatCanCapture,
    pub comparison: StatCanComparison,
}

fn reject_symlinks(path: &Path) -> Result<(), SnapshotRefusal> {
    let mut part = PathBuf::new();
    for component in path.components() {
        if matches!(component, Component::ParentDir | Component::CurDir) {
            return Err(corrupt());
        }
        part.push(component);
        match fs::symlink_metadata(&part) {
            Ok(metadata) if metadata.file_type().is_symlink() => return Err(corrupt()),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(corrupt()),
        }
    }
    Ok(())
}

fn read(path: &Path, limit: usize) -> Result<Vec<u8>, SnapshotRefusal> {
    reject_symlinks(path)?;
    read_bounded(path, limit).map_err(|_| corrupt())
}

fn private_directory(path: &Path, create: bool) -> Result<(), SnapshotRefusal> {
    reject_symlinks(path)?;
    if create {
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(path).map_err(|_| corrupt())?;
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| corrupt())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(corrupt());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o022 != 0 {
            return Err(corrupt());
        }
    }
    Ok(())
}

fn open_store(root: &Path, create: bool) -> Result<SnapshotStore, SnapshotRefusal> {
    if !root.is_absolute() {
        return Err(corrupt());
    }
    private_directory(root, create)?;
    for directory in ["cas", "cas/blake3", "manifests", "quarantine", ".pending"] {
        private_directory(&root.join(directory), create)?;
    }
    reject_symlinks(&root.join("snapshot_history.jsonl"))?;
    SnapshotStore::open(root)
}

fn validate_text(bytes: &[u8]) -> Result<(), SnapshotRefusal> {
    let text = std::str::from_utf8(bytes).map_err(|_| corrupt())?;
    let lower = text.to_ascii_lowercase();
    if detect_personal_data(text).is_some()
        || text
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '"'))
            .any(|s| s.contains('@') && !s.contains("://"))
        || [
            "-----begin private key",
            "-----begin rsa private key",
            "-----begin openssh private key",
            "authorization: bearer ",
            "aws_secret_access_key=",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return Err(SnapshotRefusal::pii_at_ingest(
            Some(SOURCE_ID.into()),
            "personal or credential data cannot be retained in StatCan inputs",
        ));
    }
    Ok(())
}

fn catalog(bytes: &[u8]) -> Result<SourceCatalog, SnapshotRefusal> {
    if bytes.is_empty() || bytes.len() > MAX_REGISTRY_BYTES {
        return Err(corrupt());
    }
    let catalog = SourceCatalog::parse_str(std::str::from_utf8(bytes).map_err(|_| corrupt())?)?;
    if catalog.require_admitted(SOURCE_ID)?.tier != "T1" {
        return Err(SnapshotRefusal::rights_label_weakened(
            Some(SOURCE_ID.into()),
            "native StatCan capture requires the registered T1 source",
        ));
    }
    Ok(catalog)
}

fn same_source(a: &SourceRow, b: &SourceRow) -> bool {
    a.id == b.id
        && a.name == b.name
        && a.publisher == b.publisher
        && a.access == b.access
        && a.tier == b.tier
        && a.disposition == b.disposition
}

fn lineage(digests: &[Digest32; 4]) -> LineageNode {
    LineageNode {
        inputs: digests.iter().copied().zip(INPUT_ROLES).collect(),
        transform: Digest32::blake3(TRANSFORM),
        odbl: OdblClass::NotDerived,
    }
}

fn lineage_bytes(digests: &[Digest32; 4]) -> Vec<u8> {
    let mut bytes = Vec::new();
    lineage(digests).encode_canonical(&mut bytes);
    bytes
}

fn lineage_inputs(bytes: &[u8]) -> Result<[Digest32; 4], SnapshotRefusal> {
    let offset = b"fdcare:lineage-node:v1\0".len() + 8;
    if bytes.len() != offset + 4 * 33 + 32 + 1 {
        return Err(corrupt());
    }
    let mut digests = [Digest32::from_bytes([0; 32]); 4];
    for (i, digest) in digests.iter_mut().enumerate() {
        let start = offset + i * 33;
        *digest = Digest32::from_bytes(bytes[start..start + 32].try_into().map_err(|_| corrupt())?);
    }
    // Exact re-encoding checks the domain, count, every role, transform and class.
    if lineage_bytes(&digests) != bytes {
        return Err(corrupt());
    }
    Ok(digests)
}

fn manifest(
    batch: &StatCanBatch,
    inputs: [&[u8]; 4],
    population_vintage: &str,
    fetched: DcInstant,
) -> Result<SourceManifest, SnapshotRefusal> {
    if population_vintage.trim().is_empty() {
        return Err(SnapshotRefusal::pop_vintage_missing(
            Some(SOURCE_ID.into()),
            "an explicit population-vintage declaration is required",
        ));
    }
    if population_vintage.len() > 128 || population_vintage.chars().any(char::is_control) {
        return Err(corrupt());
    }
    validate_text(population_vintage.as_bytes())?;
    let digests = inputs.map(Digest32::blake3);
    let interpretation = lineage(&digests).digest();
    let freshness = batch.metadata.capture_freshness(fetched)?;
    let mut declaration = b"fdcare:statcan:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(interpretation.as_bytes());
    let mut rights = SourceRights::public_core(interpretation, digests[2]);
    rights
        .obligations
        .insert(LicenceObligation::Attribution { text: digests[2] });
    Ok(SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: SOURCE_ID.into(),
        tape_lane: TAPE_LANE.into(),
        domain: DOMAIN.into(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000))
            .map_err(|_| corrupt())?,
        fetched,
        data_vintage: batch.metadata.vintage_key(),
        pop_vintage: Some(population_vintage.into()),
        cas_blake3: digests[0],
        content_sha256: Sha256::digest(inputs[0]),
        terms_sha256: Sha256::digest(inputs[2]),
        rights,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)),
        freshness,
        capture_status: CaptureStatus::OperatorProvided {
            byte_len: inputs[0].len() as u64,
        },
    })
}

struct ReplayBudget(usize);

impl ReplayBudget {
    fn read(&mut self, path: &Path, limit: usize) -> Result<Vec<u8>, SnapshotRefusal> {
        if self.0 == 0 {
            return Err(corrupt());
        }
        let bytes = read(path, limit.min(self.0))?;
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(corrupt)?;
        Ok(bytes)
    }

    fn cas(
        &mut self,
        store: &SnapshotStore,
        digest: Digest32,
        limit: usize,
    ) -> Result<Vec<u8>, SnapshotRefusal> {
        let bytes = self.read(&store.cas_blob_path(digest), limit)?;
        if Digest32::blake3(&bytes) != digest {
            return Err(corrupt());
        }
        Ok(bytes)
    }
}

fn reopen(
    store: &SnapshotStore,
    current: &SourceCatalog,
    captured: &SourceManifest,
    budget: &mut ReplayBudget,
) -> Result<VerifiedStatCanCapture, SnapshotRefusal> {
    if captured.source_id != SOURCE_ID || captured.domain != DOMAIN {
        return Err(corrupt());
    }
    let digests =
        lineage_inputs(&budget.cas(store, captured.rights.lineage, MAX_LINEAGE_BYTES)?)?;
    if digests[0] != captured.cas_blake3 {
        return Err(corrupt());
    }
    let mut inputs = Vec::with_capacity(4);
    for (digest, limit) in digests.into_iter().zip(INPUT_LIMITS) {
        inputs.push(budget.cas(store, digest, limit)?);
    }
    for bytes in &inputs[..3] {
        validate_text(bytes)?;
    }
    let retained = catalog(&inputs[3])?;
    if !same_source(
        retained.require_admitted(SOURCE_ID)?,
        current.require_admitted(SOURCE_ID)?,
    ) {
        return Err(corrupt());
    }
    let batch = StatCanBatch::parse(StatCanMetadata::parse(&inputs[1])?, &inputs[0])?;
    let expected = manifest(
        &batch,
        [&inputs[0], &inputs[1], &inputs[2], &inputs[3]],
        captured.pop_vintage.as_deref().ok_or_else(corrupt)?,
        captured.fetched,
    )?;
    if expected != *captured {
        return Err(corrupt());
    }
    validate_manifest_semantics(captured, Some(current), Some(&inputs[0]), true)?;
    Ok(VerifiedStatCanCapture {
        manifest: captured.clone(),
        batch,
    })
}

fn history(store: &SnapshotStore) -> Result<Vec<SourceManifest>, SnapshotRefusal> {
    let path = store.history_log_path();
    reject_symlinks(&path)?;
    let bytes = match fs::symlink_metadata(&path) {
        Ok(_) => read(&path, MAX_HISTORY_BYTES)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(corrupt()),
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| corrupt())?;
    if (!text.is_empty() && !text.ends_with('\n')) || text.contains('\r') {
        return Err(corrupt());
    }
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    for line in text.lines() {
        if records.len() >= MAX_HISTORY_RECORDS {
            return Err(corrupt());
        }
        let record = SourceManifest::from_json_line(line).map_err(|_| corrupt())?;
        if record.to_canonical_json() != line || !seen.insert(record.canonical_digest()) {
            return Err(corrupt());
        }
        records.push(record);
    }
    Ok(records)
}

fn verify_history(
    store: &SnapshotStore,
    current: &SourceCatalog,
    records: &[SourceManifest],
    selected: &BTreeSet<Digest32>,
    next: Option<&SourceManifest>,
    reserve: usize,
) -> Result<BTreeMap<Digest32, VerifiedStatCanCapture>, SnapshotRefusal> {
    let mut budget = ReplayBudget(MAX_REPLAY_BYTES.checked_sub(reserve).ok_or_else(corrupt)?);
    let mut verified = BTreeMap::new();
    let mut clocks = BTreeMap::new();
    let mut accepted_terms = None;
    for captured in records.iter().filter(|m| m.source_id == SOURCE_ID) {
        let canonical = format!("{}\n", captured.to_canonical_json());
        if budget.read(
            &store.manifest_file_path(SOURCE_ID, captured.canonical_digest()),
            MAX_MANIFEST_BYTES,
        )? != canonical.as_bytes()
        {
            return Err(corrupt());
        }
        if accepted_terms.is_some_and(|terms| terms != captured.terms_sha256) {
            return Err(terms_drift());
        }
        accepted_terms = Some(captured.terms_sha256);
        if clocks
            .insert(captured.tape_lane.as_str(), captured.fetched)
            .is_some_and(|previous| previous > captured.fetched)
        {
            return Err(corrupt());
        }
        // Metadata-only and legacy snapshots remain historical, but cannot be
        // reinterpreted as observation captures without their original inputs.
        if captured.domain == DOMAIN
            || (captured.wire_version == ManifestVersion::V2
                && captured.resolver.is_none()
                && matches!(
                    captured.capture_status,
                    CaptureStatus::OperatorProvided { .. }
                ))
        {
            let capture = reopen(store, current, captured, &mut budget)?;
            if selected.contains(&captured.canonical_digest()) {
                verified.insert(captured.canonical_digest(), capture);
            }
        }
        if let Some(next) = next {
            if captured.terms_sha256 != next.terms_sha256 {
                return Err(terms_drift());
            }
            if captured.tape_lane == next.tape_lane {
                if captured.fetched > next.fetched {
                    return Err(SnapshotRefusal::registered_after_availability(
                        Some(SOURCE_ID.into()),
                        "actual capture clock precedes a retained StatCan capture",
                    ));
                }
                if captured.pull_date_utc == next.pull_date_utc
                    && captured.data_vintage == next.data_vintage
                {
                    return Err(corrupt());
                }
            }
        }
    }
    if selected.iter().any(|digest| !verified.contains_key(digest)) {
        return Err(SnapshotRefusal::source_missing(
            Some(SOURCE_ID.into()),
            "requested native StatCan capture is absent from authenticated history",
        ));
    }
    Ok(verified)
}

/// Append an operator-provided native batch after validating the complete source
/// history. All integrity, terms, source, PII and clock checks precede CAS publication.
/// The shared admission lock serializes this operation with every snapshot writer.
pub fn capture_statcan(
    root: &Path,
    sources_path: &Path,
    input: StatCanCaptureInput<'_>,
) -> Result<StatCanCaptureReceipt, SnapshotRefusal> {
    if !input.terms_confirmed {
        return Err(terms_drift());
    }
    if !input.pii_stripped {
        return Err(SnapshotRefusal::pii_at_ingest(
            Some(SOURCE_ID.into()),
            "explicit operator PII-stripping declaration is required before capture",
        ));
    }
    let registry = read(sources_path, MAX_REGISTRY_BYTES)?;
    let current = catalog(&registry)?;
    let inputs = [input.data, input.metadata, input.terms, registry.as_slice()];
    for (bytes, limit) in inputs.iter().zip(INPUT_LIMITS) {
        if bytes.is_empty() || bytes.len() > limit {
            return Err(corrupt());
        }
    }
    for bytes in &inputs[..3] {
        validate_text(bytes)?;
    }
    let batch = StatCanBatch::parse(StatCanMetadata::parse(input.metadata)?, input.data)?;
    let node = lineage_bytes(&inputs.map(Digest32::blake3));
    let store = open_store(root, true)?;
    let admission = store.lock_admission()?;
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| corrupt())?
        .as_micros();
    let fetched = DcInstant::from_micros(i64::try_from(micros).map_err(|_| corrupt())?);
    let captured = manifest(&batch, inputs, input.population_vintage, fetched)?;
    validate_manifest_semantics(&captured, Some(&current), Some(input.data), true)?;
    let request = LaneAdmission {
        manifest: &captured,
        raw_bytes: Some(input.data),
        sensitivity: Sensitivity::Public,
        shape: Shape::CountTable,
    };
    fdcare_core::rights::firewall::guard_265_lane_disagreement(
        captured.lane,
        &request.label(),
        request.shape,
    )
    .map_err(|error| crate::lanes::firewall_to_snapshot(&error, SOURCE_ID))?;
    let records = history(&store)?;
    let manifest_bytes = captured.to_canonical_json().len() + 1;
    if records.len() >= MAX_HISTORY_RECORDS
        || records
            .iter()
            .map(|r| r.to_canonical_json().len() + 1)
            .sum::<usize>()
            .saturating_add(manifest_bytes)
            > MAX_HISTORY_BYTES
    {
        return Err(corrupt());
    }
    verify_history(
        &store,
        &current,
        &records,
        &BTreeSet::new(),
        Some(&captured),
        manifest_bytes + node.len() + inputs.iter().map(|bytes| bytes.len()).sum::<usize>(),
    )?;
    let manifest_path = store.manifest_file_path(SOURCE_ID, captured.canonical_digest());
    reject_symlinks(&manifest_path)?;
    if fs::symlink_metadata(&manifest_path).is_ok() {
        return Err(corrupt());
    }
    private_directory(manifest_path.parent().ok_or_else(corrupt)?, true)?;
    let objects: Vec<_> = inputs
        .into_iter()
        .zip(INPUT_LIMITS)
        .chain([(node.as_slice(), MAX_LINEAGE_BYTES)])
        .collect();
    // Check every target before any new payload is published; a corrupt older
    // CAS object must not leave a partially published new interpretation.
    for (bytes, limit) in &objects {
        let path = store.cas_blob_path(Digest32::blake3(bytes));
        reject_symlinks(&path)?;
        private_directory(path.parent().ok_or_else(corrupt)?, true)?;
        match fs::symlink_metadata(&path) {
            Ok(_) if read(&path, *limit)? != *bytes => return Err(corrupt()),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(corrupt()),
        }
    }
    for (bytes, limit) in objects {
        let path = store.cas_blob_path(Digest32::blake3(bytes));
        crate::snapshot::aggregate::publish_immutable(store.root(), &path, bytes, limit)
            .map_err(|_| corrupt())?;
    }
    let admitted = LaneGate::new(&store, Some(&current))
        .require_pop_vintage(true)
        .admit_with_guard(&request, &admission)?;
    Ok(StatCanCaptureReceipt {
        manifest_digest: admitted.manifest_digest,
        content_digest: captured.cas_blake3,
        interpretation_digest: captured.rights.lineage,
        normalized_digest: batch.canonical_digest(),
        fetched,
        freshness: captured.freshness,
        observation_count: batch.observations().len(),
    })
}

/// Reopen a native capture from retained inputs, subject to current source admission.
/// This is a descriptive read; the caller selects an as-of date when rendering freshness.
pub fn read_statcan_capture(
    root: &Path,
    sources_path: &Path,
    digest: Digest32,
) -> Result<VerifiedStatCanCapture, SnapshotRefusal> {
    let current = catalog(&read(sources_path, MAX_REGISTRY_BYTES)?)?;
    let store = open_store(root, false)?;
    let _admission = store.lock_admission()?;
    let records = history(&store)?;
    verify_history(
        &store,
        &current,
        &records,
        &BTreeSet::from([digest]),
        None,
        0,
    )?
    .remove(&digest)
    .ok_or_else(corrupt)
}

/// Compare observed pairs from two authenticated captures. Confidential,
/// unavailable and absent observations do not enter arithmetic. This operation
/// creates neither a witness nor a forecast resolution, including on stale data.
pub fn statcan_revisions(
    root: &Path,
    sources_path: &Path,
    from: Digest32,
    to: Digest32,
) -> Result<Vec<StatCanRevision>, SnapshotRefusal> {
    Ok(statcan_revision_report(root, sources_path, from, to)?
        .comparison
        .observed_revisions())
}

/// Compare all source-state changes, including published and disappeared weeks,
/// with exact source support and original input provenance. Every retained
/// native capture is authenticated before any part of the report is returned.
pub fn statcan_revision_report(
    root: &Path,
    sources_path: &Path,
    from: Digest32,
    to: Digest32,
) -> Result<StatCanRevisionReport, SnapshotRefusal> {
    let current = catalog(&read(sources_path, MAX_REGISTRY_BYTES)?)?;
    let store = open_store(root, false)?;
    let _admission = store.lock_admission()?;
    let records = history(&store)?;
    let mut verified = verify_history(
        &store,
        &current,
        &records,
        &BTreeSet::from([from, to]),
        None,
        0,
    )?;
    let old = verified.remove(&from).ok_or_else(corrupt)?;
    let new = verified.remove(&to).ok_or_else(corrupt)?;
    if new.manifest.fetched <= old.manifest.fetched {
        return Err(corrupt());
    }
    let comparison = new.batch.compare_since(&old.batch)?;
    Ok(StatCanRevisionReport {
        from: old,
        to: new,
        comparison,
    })
}

fn revision_provenance(capture: &VerifiedStatCanCapture) -> String {
    let manifest = &capture.manifest;
    let metadata = &capture.batch.metadata;
    let mut out = format!(
        "{{\"fetched_at_micros\":{},\"cube_start\":\"{}\",\"cube_end\":\"{}\",\"release_at_micros\":{},\"source_digest\":\"{}\",\"metadata_digest\":\"{}\",\"interpretation_digest\":\"{}\",\"normalized_digest\":\"{}\",\"terms_sha256\":\"{}\",\"observation_count\":{},\"data_vintage\":",
        manifest.fetched.as_micros(),
        metadata.cube_start,
        metadata.cube_end,
        metadata.release_at.as_micros(),
        capture.batch.source_digest,
        metadata.content_digest,
        manifest.rights.lineage,
        capture.batch.canonical_digest(),
        manifest.terms_sha256,
        capture.batch.observations().len(),
    );
    push_json_str(&mut out, &manifest.data_vintage);
    out.push_str(",\"population_vintage\":");
    if let Some(vintage) = &manifest.pop_vintage {
        push_json_str(&mut out, vintage);
    } else {
        out.push_str("null");
    }
    out.push('}');
    out
}

fn options<'a>(
    args: &'a [String],
    required: &[&str],
    flags: &[&str],
) -> Option<BTreeMap<&'a str, &'a str>> {
    let mut parsed = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let key = args[i].as_str();
        let value = if flags.contains(&key) {
            i += 1;
            "true"
        } else if required.contains(&key) && i + 1 < args.len() {
            i += 2;
            args[i - 1].as_str()
        } else {
            return None;
        };
        if parsed.insert(key, value).is_some() {
            return None;
        }
    }
    required
        .iter()
        .all(|key| parsed.contains_key(key))
        .then_some(parsed)
}

fn print_result(result: Result<(Vec<u8>, i32), SnapshotRefusal>) -> i32 {
    let (bytes, exit) = match result {
        Ok(value) => value,
        Err(error) => (
            format!("{}\n", error.to_json_line()).into_bytes(),
            error.exit_code,
        ),
    };
    if io::stdout().lock().write_all(&bytes).is_err() {
        8
    } else {
        exit
    }
}

/// Persist original source inputs with an actual process capture clock.
pub fn run_snapshot_cli(args: &[String]) -> i32 {
    let Some(opts) = options(
        args,
        &[
            "--root",
            "--sources",
            "--metadata",
            "--data",
            "--terms",
            "--pop-vintage",
        ],
        &["--terms-confirmed", "--pii-stripped"],
    ) else {
        eprintln!(
            "usage: fdcare-ingest statcan-snapshot --root DIR --sources REGISTRY --metadata WDS.json --data TABLE.csv --terms TERMS.txt --pop-vintage VINTAGE --terms-confirmed --pii-stripped"
        );
        return 2;
    };
    print_result((|| {
        let metadata = read(Path::new(opts["--metadata"]), MAX_METADATA_BYTES)?;
        let data = read(Path::new(opts["--data"]), MAX_CSV_BYTES)?;
        let terms = read(Path::new(opts["--terms"]), MAX_TERMS_BYTES)?;
        let receipt = capture_statcan(
            Path::new(opts["--root"]),
            Path::new(opts["--sources"]),
            StatCanCaptureInput {
                metadata: &metadata,
                data: &data,
                terms: &terms,
                population_vintage: opts["--pop-vintage"],
                terms_confirmed: opts.contains_key("--terms-confirmed"),
                pii_stripped: opts.contains_key("--pii-stripped"),
            },
        )?;
        let (freshness, silent_days) = match receipt.freshness {
            FreshnessState::Stale { silent_days } => ("Stale", Some(silent_days)),
            _ => ("Current", None),
        };
        Ok((format!(
            "{{\"ok\":true,\"command\":\"statcan-snapshot\",\"capture_status\":\"OperatorProvided\",\"witnessed\":false,\"manifest_digest\":\"{}\",\"content_digest\":\"{}\",\"interpretation_digest\":\"{}\",\"normalized_digest\":\"{}\",\"fetched_us\":{},\"freshness_state\":\"{freshness}\",\"silent_days\":{},\"observation_count\":{}}}\n",
            receipt.manifest_digest, receipt.content_digest, receipt.interpretation_digest, receipt.normalized_digest,
            receipt.fetched.as_micros(), silent_days.map_or_else(|| "null".into(), |n| n.to_string()), receipt.observation_count,
        ).into_bytes(), 0))
    })())
}

/// Replay retained observations with the native source clock and stale-read policy.
pub fn run_replay_cli(args: &[String]) -> i32 {
    let Some(opts) = options(
        args,
        &["--root", "--sources", "--manifest", "--as-of"],
        &["--gate-eligible"],
    ) else {
        eprintln!(
            "usage: fdcare-ingest statcan-replay --root DIR --sources REGISTRY --manifest DIGEST --as-of YYYY-MM-DD [--gate-eligible]"
        );
        return 2;
    };
    print_result((|| {
        let digest = Digest32::from_hex(opts["--manifest"]).map_err(|_| corrupt())?;
        let date = crate::statcan::parse_date(opts["--as-of"])?;
        let capture = read_statcan_capture(
            Path::new(opts["--root"]),
            Path::new(opts["--sources"]),
            digest,
        )?;
        // A source's historical release date cannot backdate when this operator
        // observation became available. Native reads retain the capture clock.
        read_manifest_with_staleness_check(
            &capture.manifest,
            date,
            crate::statcan::STALE_AFTER_DAYS,
            opts.contains_key("--gate-eligible"),
        )?;
        let mut output = Vec::new();
        let exit =
            capture
                .batch
                .write_jsonl(&mut output, date, opts.contains_key("--gate-eligible"))?;
        Ok((output, exit))
    })())
}

/// Compare authenticated original vintages, with no external interpretation overrides.
pub fn run_revisions_cli(args: &[String]) -> i32 {
    let Some(opts) = options(args, &["--root", "--sources", "--from", "--to"], &[]) else {
        eprintln!(
            "usage: fdcare-ingest statcan-revisions --root DIR --sources REGISTRY --from DIGEST --to DIGEST"
        );
        return 2;
    };
    print_result((|| {
        let from = Digest32::from_hex(opts["--from"]).map_err(|_| corrupt())?;
        let to = Digest32::from_hex(opts["--to"]).map_err(|_| corrupt())?;
        let report = statcan_revision_report(
            Path::new(opts["--root"]),
            Path::new(opts["--sources"]),
            from,
            to,
        )?;
        let observed_revision_count = report
            .comparison
            .changes
            .iter()
            .filter(|change| change.delta().is_some_and(|delta| delta != 0))
            .count();
        let mut output = format!(
            "{{\"ok\":true,\"command\":\"statcan-revisions\",\"from_manifest\":\"{from}\",\"to_manifest\":\"{to}\",\"witnessed\":false,\"source_id\":\"{SOURCE_ID}\",\"product_id\":{},\"domain\":\"{DOMAIN}\",\"observation_count\":{},\"compared_observation_count\":{},\"unchanged_observation_count\":{},\"observed_revision_count\":{},\"from_capture\":{},\"to_capture\":{}}}\n",
            crate::statcan::PRODUCT_ID,
            report.comparison.changes.len(),
            report.comparison.compared_observation_count,
            report.comparison.unchanged_observation_count,
            observed_revision_count,
            revision_provenance(&report.from),
            revision_provenance(&report.to),
        );
        for change in report.comparison.changes {
            output.push_str(&change.to_json_line());
            output.push('\n');
        }
        Ok((output.into_bytes(), 0))
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_lineage_profile_binds_order_roles_transform_and_class() {
        let digests = std::array::from_fn(|i| Digest32::blake3(&[i as u8]));
        let bytes = lineage_bytes(&digests);
        assert_eq!(lineage_inputs(&bytes).unwrap(), digests);
        let prefix = b"fdcare:lineage-node:v1\0".len();
        for index in [0, prefix, prefix + 8 + 32, bytes.len() - 2, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[index] ^= 1;
            assert_eq!(lineage_inputs(&bad).unwrap_err().code_num, 251);
        }
        let mut extra = bytes;
        extra.push(0);
        assert_eq!(lineage_inputs(&extra).unwrap_err().code_num, 251);
    }

    #[test]
    fn input_options_reject_duplicates_unknowns_and_incomplete_pairs() {
        let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert!(options(&args("--root path --flag"), &["--root"], &["--flag"]).is_some());
        for invalid in [
            "--root a --root b",
            "--root a --flag --flag",
            "--root",
            "--root a --unknown b",
        ] {
            assert!(options(&args(invalid), &["--root"], &["--flag"]).is_none());
        }
    }
}
