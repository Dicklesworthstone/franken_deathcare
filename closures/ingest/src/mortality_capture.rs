//! Immutable native mortality captures and authenticated vintage comparisons.
//!
//! A native capture is an operator-provided observation, never a witness,
//! forecast registration or closure crossing. Its FMT-VINTAGE-1 V2 manifest
//! addresses the original export. An existing FMT-LINEAGE-1 node binds, in
//! order, the export (ValueSource), metadata (Selection), county support
//! (Selection), terms (Selection), and source registry (Selection). The exact
//! input bytes and the lineage node all remain in the shared BLAKE3 CAS.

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
    AccessState, FreshnessState, InputRole, LicenceLane, LineageNode, OdblClass, Shape,
    SourceEditionId, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};

use crate::lanes::{LaneAdmission, LaneGate};
use crate::snapshot::{
    CaptureStatus, SnapshotRefusal, SnapshotStore, SourceCatalog, SourceManifest, read_bounded,
    validate_manifest_semantics,
};
use crate::wonder::{Revision, WonderBatch, WonderMetadata, parse_export};

const SOURCE_ID: &str = "1.02";
const DOMAIN: &str = "us-native-mortality-observation";
const TRANSFORM: &[u8] = b"fdcare:wonder-native-capture:v1\0";
const MAX_DATA_BYTES: usize = 16 * 1024 * 1024;
const MAX_METADATA_BYTES: usize = 16 * 1024;
const MAX_COUNTY_BYTES: usize = 128 * 1024;
const MAX_TERMS_BYTES: usize = 1024 * 1024;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_HISTORY_BYTES: usize = 8 * 1024 * 1024;
const MAX_HISTORY_RECORDS: usize = 4096;
const MAX_REPLAY_BYTES: usize = 512 * 1024 * 1024;
const MAX_LINEAGE_BYTES: usize = 512;
const INPUT_LIMITS: [usize; 5] = [
    MAX_DATA_BYTES,
    MAX_METADATA_BYTES,
    MAX_COUNTY_BYTES,
    MAX_TERMS_BYTES,
    MAX_REGISTRY_BYTES,
];
const INPUT_ROLES: [InputRole; 5] = [
    InputRole::ValueSource,
    InputRole::Selection,
    InputRole::Selection,
    InputRole::Selection,
    InputRole::Selection,
];

fn corrupt() -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(
        Some(SOURCE_ID.into()),
        "native mortality capture or its retained interpretation inputs are invalid or inaccessible",
    )
}

fn terms_drift() -> SnapshotRefusal {
    SnapshotRefusal::terms_drift_quarantined(
        Some(SOURCE_ID.into()),
        "native mortality terms differ from a prior capture or have not been explicitly confirmed",
    )
}

/// Explicit operator declarations; neither declaration asserts an independent witness.
#[derive(Clone, Copy, Debug, Default)]
pub struct CaptureDeclarations {
    pub terms_confirmed: bool,
    pub pii_stripped: bool,
}

impl CaptureDeclarations {
    fn validate(self) -> Result<(), SnapshotRefusal> {
        if !self.terms_confirmed {
            return Err(terms_drift());
        }
        if !self.pii_stripped {
            return Err(SnapshotRefusal::pii_at_ingest(
                Some(SOURCE_ID.into()),
                "explicit operator PII-stripping declaration is required before capture",
            ));
        }
        Ok(())
    }
}

/// Exact operator inputs; metadata uses the unchanged six-field WONDER sidecar.
#[derive(Clone, Copy, Debug)]
pub struct WonderCaptureInput<'a> {
    pub metadata: &'a [u8],
    pub data: &'a [u8],
    pub counties: &'a [u8],
    pub terms: &'a [u8],
    pub declarations: CaptureDeclarations,
}

/// A capture location and digest, without raw observations or eligibility claims.
#[derive(Clone, Debug)]
pub struct MortalityCaptureReceipt {
    pub manifest_digest: Digest32,
    pub content_digest: Digest32,
    pub interpretation_digest: Digest32,
    pub normalized_digest: Digest32,
    pub fetched: DcInstant,
    pub row_count: usize,
}

/// A batch reconstructed exclusively from authenticated retained bytes.
#[derive(Clone, Debug)]
pub struct VerifiedWonderCapture {
    pub manifest: SourceManifest,
    pub batch: WonderBatch,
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

fn open_store(root: &Path, create: bool) -> Result<(SnapshotStore, fs::File), SnapshotRefusal> {
    if !root.is_absolute() {
        return Err(corrupt());
    }
    private_directory(root, create)?;
    let lock_path = root.join("mortality-capture.lock");
    reject_symlinks(&lock_path)?;
    if fs::symlink_metadata(&lock_path).is_ok_and(|m| !m.is_file()) {
        return Err(corrupt());
    }
    let mut options = fs::OpenOptions::new();
    options.read(true).write(create).create(create).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(lock_path).map_err(|_| corrupt())?;
    lock.lock().map_err(|_| corrupt())?;
    for directory in ["cas", "cas/blake3", "manifests", "quarantine", ".pending"] {
        private_directory(&root.join(directory), create)?;
    }
    reject_symlinks(&root.join("snapshot_history.jsonl"))?;
    Ok((SnapshotStore::open(root)?, lock))
}

fn validate_text(bytes: &[u8]) -> Result<(), SnapshotRefusal> {
    let text = std::str::from_utf8(bytes).map_err(|_| corrupt())?;
    let lower = text.to_ascii_lowercase();
    if detect_personal_data(text).is_some()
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
            "personal or credential data cannot be retained in mortality capture inputs",
        ));
    }
    Ok(())
}

fn catalog(bytes: &[u8]) -> Result<SourceCatalog, SnapshotRefusal> {
    if bytes.is_empty() || bytes.len() > MAX_REGISTRY_BYTES {
        return Err(corrupt());
    }
    let catalog = SourceCatalog::parse_str(std::str::from_utf8(bytes).map_err(|_| corrupt())?)?;
    let source = catalog.require_admitted(SOURCE_ID)?;
    if source.tier != "T1" {
        return Err(SnapshotRefusal::rights_label_weakened(
            Some(SOURCE_ID.into()),
            "native mortality adapter requires the registered T1 source",
        ));
    }
    Ok(catalog)
}

// Administrative registry changes do not invalidate historical interpretation.
// Source ID, publisher, identity, acquisition method and terms tier cannot be rebound.
fn same_source(a: &SourceRow, b: &SourceRow) -> bool {
    a.id == b.id
        && a.name == b.name
        && a.publisher == b.publisher
        && a.access == b.access
        && a.tier == b.tier
        && a.disposition == b.disposition
}

fn lineage(digests: &[Digest32; 5]) -> LineageNode {
    LineageNode {
        inputs: digests.iter().copied().zip(INPUT_ROLES).collect(),
        transform: Digest32::blake3(TRANSFORM),
        odbl: OdblClass::NotDerived,
    }
}

fn lineage_bytes(digests: &[Digest32; 5]) -> Vec<u8> {
    let mut bytes = Vec::new();
    lineage(digests).encode_canonical(&mut bytes);
    bytes
}

// This reads the existing canonical lineage encoding, with the exact adapter
// profile above. Re-encoding checks the domain, count, roles, transform and class.
fn lineage_inputs(bytes: &[u8]) -> Result<[Digest32; 5], SnapshotRefusal> {
    const PREFIX: &[u8] = b"fdcare:lineage-node:v1\0";
    let offset = PREFIX.len() + 8;
    if bytes.len() != offset + 5 * 33 + 32 + 1 {
        return Err(corrupt());
    }
    let mut digests = [Digest32::from_bytes([0; 32]); 5];
    for (i, digest) in digests.iter_mut().enumerate() {
        let start = offset + i * 33;
        *digest = Digest32::from_bytes(bytes[start..start + 32].try_into().map_err(|_| corrupt())?);
    }
    if lineage_bytes(&digests) != bytes {
        return Err(corrupt());
    }
    Ok(digests)
}

fn manifest(
    batch: &WonderBatch,
    data: &[u8],
    digests: &[Digest32; 5],
    fetched: DcInstant,
) -> Result<SourceManifest, SnapshotRefusal> {
    let pull_date_utc = CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000))
        .map_err(|_| corrupt())?;
    if batch.metadata.data_vintage > pull_date_utc {
        return Err(SnapshotRefusal::registered_after_availability(
            Some(SOURCE_ID.into()),
            "declared mortality vintage is later than the actual capture date",
        ));
    }
    let interpretation = lineage(digests).digest();
    let mut declaration = b"fdcare:mortality:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(interpretation.as_bytes());
    Ok(SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: SOURCE_ID.into(),
        tape_lane: batch.metadata.basis.lane().into(),
        domain: DOMAIN.into(),
        lane: LicenceLane::WonderSuppressed,
        pull_date_utc,
        fetched,
        data_vintage: batch.metadata.data_vintage.to_string(),
        pop_vintage: Some(batch.metadata.population_vintage.clone()),
        cas_blake3: digests[0],
        content_sha256: Sha256::digest(data),
        terms_sha256: batch.metadata.terms_sha256,
        rights: SourceRights::wonder_suppressed(interpretation, digests[3], "NCHS-9"),
        edition: Some(
            SourceEditionId::new(SOURCE_ID, &batch.metadata.edition).map_err(|_| corrupt())?,
        ),
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::OperatorProvided {
            byte_len: data.len() as u64,
        },
    })
}

struct ReplayBudget {
    remaining: usize,
}

impl ReplayBudget {
    fn read(&mut self, path: &Path, limit: usize) -> Result<Vec<u8>, SnapshotRefusal> {
        if self.remaining == 0 {
            return Err(corrupt());
        }
        let bytes = read(path, limit.min(self.remaining))?;
        self.remaining = self.remaining.checked_sub(bytes.len()).ok_or_else(corrupt)?;
        Ok(bytes)
    }
}

fn cas_read(
    store: &SnapshotStore,
    digest: Digest32,
    limit: usize,
    budget: &mut ReplayBudget,
) -> Result<Vec<u8>, SnapshotRefusal> {
    let bytes = budget.read(&store.cas_blob_path(digest), limit)?;
    if Digest32::blake3(&bytes) != digest {
        return Err(corrupt());
    }
    Ok(bytes)
}

fn reopen(
    store: &SnapshotStore,
    current: &SourceCatalog,
    captured: &SourceManifest,
    budget: &mut ReplayBudget,
) -> Result<VerifiedWonderCapture, SnapshotRefusal> {
    if captured.source_id != SOURCE_ID || captured.domain != DOMAIN {
        return Err(corrupt());
    }
    let node = cas_read(store, captured.rights.lineage, MAX_LINEAGE_BYTES, budget)?;
    let digests = lineage_inputs(&node)?;
    if digests[0] != captured.cas_blake3 {
        return Err(corrupt());
    }
    let mut inputs = Vec::with_capacity(5);
    for (digest, limit) in digests.into_iter().zip(INPUT_LIMITS) {
        inputs.push(cas_read(store, digest, limit, budget)?);
    }
    for bytes in &inputs[..4] {
        validate_text(bytes)?;
    }
    let retained = catalog(&inputs[4])?;
    if !same_source(
        retained.require_admitted(SOURCE_ID)?,
        current.require_admitted(SOURCE_ID)?,
    ) {
        return Err(SnapshotRefusal::manifest_corrupt(
            Some(SOURCE_ID.into()),
            "registered mortality source identity differs from the retained capture",
        ));
    }
    let batch = parse_export(
        &inputs[0],
        WonderMetadata::from_toml(&inputs[1])?,
        &inputs[2],
        &inputs[3],
    )?;
    let expected = manifest(&batch, &inputs[0], &digests, captured.fetched)?;
    if expected != *captured {
        return Err(corrupt());
    }
    validate_manifest_semantics(captured, Some(current), Some(&inputs[0]), true)?;
    Ok(VerifiedWonderCapture {
        manifest: captured.clone(),
        batch,
    })
}

/// Bounded, canonical, complete history; no latest-only terms or corruption check.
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
        let captured = SourceManifest::from_json_line(line).map_err(|_| corrupt())?;
        if captured.to_canonical_json() != line || !seen.insert(captured.canonical_digest()) {
            return Err(corrupt());
        }
        records.push(captured);
    }
    Ok(records)
}

fn verify_history(
    store: &SnapshotStore,
    current: &SourceCatalog,
    records: &[SourceManifest],
    selected: &BTreeSet<Digest32>,
    next: Option<&SourceManifest>,
    reserved_replay_bytes: usize,
) -> Result<BTreeMap<Digest32, VerifiedWonderCapture>, SnapshotRefusal> {
    // Reserve the next capture's full replay cost before validating old records,
    // so a successful append can never make its own history exceed this limit.
    let mut budget = ReplayBudget {
        remaining: MAX_REPLAY_BYTES.checked_sub(reserved_replay_bytes).ok_or_else(corrupt)?,
    };
    let mut verified = BTreeMap::new();
    let mut clocks = BTreeMap::new();
    let mut accepted_terms = None;
    for captured in records {
        if captured.source_id != SOURCE_ID {
            continue;
        }
        let canonical = format!("{}\n", captured.to_canonical_json());
        if budget.read(
            &store.manifest_file_path(SOURCE_ID, captured.canonical_digest()),
            MAX_METADATA_BYTES,
        )? != canonical.as_bytes()
        {
            return Err(corrupt());
        }
        if accepted_terms.is_some_and(|terms| terms != captured.terms_sha256) {
            return Err(terms_drift());
        }
        accepted_terms = Some(captured.terms_sha256);
        if clocks
            .insert(captured.tape_lane.clone(), captured.fetched)
            .is_some_and(|prior| prior > captured.fetched)
        {
            return Err(corrupt());
        }
        // Legacy source captures stay in history but cannot be interpreted as
        // native mortality captures without their original interpretation inputs.
        if captured.domain == DOMAIN
            || (captured.wire_version == ManifestVersion::V2
                && captured.resolver.is_none()
                && matches!(captured.capture_status, CaptureStatus::OperatorProvided { .. }))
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
                        "actual mortality capture clock precedes a retained capture",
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
            "requested native mortality capture is absent from the authenticated history",
        ));
    }
    Ok(verified)
}

fn publish(store: &SnapshotStore, bytes: &[u8], limit: usize) -> Result<(), SnapshotRefusal> {
    let path = store.cas_blob_path(Digest32::blake3(bytes));
    reject_symlinks(&path)?;
    private_directory(path.parent().ok_or_else(corrupt)?, true)?;
    crate::snapshot::aggregate::publish_immutable(store.root(), &path, bytes, limit)
        .map_err(|_| corrupt())?;
    Ok(())
}

/// Append a native WONDER export with its original interpretation inputs.
/// All source, terms, PII, native parsing, history and clock checks precede CAS
/// publication. The sole capture clock is read from the running process.
pub fn capture_wonder(
    root: &Path,
    sources_path: &Path,
    input: WonderCaptureInput<'_>,
) -> Result<MortalityCaptureReceipt, SnapshotRefusal> {
    input.declarations.validate()?;
    let registry = read(sources_path, MAX_REGISTRY_BYTES)?;
    let current = catalog(&registry)?;
    let inputs = [input.data, input.metadata, input.counties, input.terms, &registry];
    for (bytes, limit) in inputs.iter().zip(INPUT_LIMITS) {
        if bytes.is_empty() || bytes.len() > limit {
            return Err(corrupt());
        }
    }
    for bytes in &inputs[..4] {
        validate_text(bytes)?;
    }
    let batch = parse_export(
        input.data,
        WonderMetadata::from_toml(input.metadata)?,
        input.counties,
        input.terms,
    )?;
    let digests = inputs.map(Digest32::blake3);
    let node = lineage_bytes(&digests);
    let (store, _lock) = open_store(root, true)?;
    let store_admission = store.lock_admission()?;
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| corrupt())?
        .as_micros();
    let fetched = DcInstant::from_micros(i64::try_from(micros).map_err(|_| corrupt())?);
    let captured = manifest(&batch, input.data, &digests, fetched)?;
    validate_manifest_semantics(&captured, Some(&current), Some(input.data), true)?;
    let admission = LaneAdmission {
        manifest: &captured,
        raw_bytes: Some(input.data),
        sensitivity: Sensitivity::Internal,
        shape: Shape::CountTable,
    };
    fdcare_core::rights::firewall::guard_265_lane_disagreement(
        captured.lane, &admission.label(), admission.shape,
    ).map_err(|error| crate::lanes::firewall_to_snapshot(&error, SOURCE_ID))?;
    let records = history(&store)?;
    if records.len() >= MAX_HISTORY_RECORDS
        || records
            .iter()
            .map(|record| record.to_canonical_json().len() + 1)
            .sum::<usize>()
            .saturating_add(captured.to_canonical_json().len() + 1)
            > MAX_HISTORY_BYTES
    {
        return Err(corrupt());
    }
    let replay_bytes = captured.to_canonical_json().len() + 1 + node.len()
        + inputs.iter().map(|bytes| bytes.len()).sum::<usize>();
    verify_history(&store, &current, &records, &BTreeSet::new(), Some(&captured), replay_bytes)?;
    let manifest_path = store.manifest_file_path(SOURCE_ID, captured.canonical_digest());
    reject_symlinks(&manifest_path)?;
    if fs::symlink_metadata(&manifest_path).is_ok() {
        return Err(corrupt());
    }
    private_directory(manifest_path.parent().ok_or_else(corrupt)?, true)?;
    let objects: Vec<_> = inputs.into_iter().zip(INPUT_LIMITS)
        .chain([(node.as_slice(), MAX_LINEAGE_BYTES)]).collect();
    // Detect corrupt pre-existing targets before publishing any new payload.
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
        publish(&store, bytes, limit)?;
    }
    let admitted = LaneGate::new(&store, Some(&current))
        .require_pop_vintage(true)
        .admit_with_guard(&admission, &store_admission)?;
    Ok(MortalityCaptureReceipt {
        manifest_digest: admitted.manifest_digest,
        content_digest: captured.cas_blake3,
        interpretation_digest: captured.rights.lineage,
        normalized_digest: batch.normalized_digest(),
        fetched,
        row_count: batch.rows().len(),
    })
}

/// Reopen a capture without accepting replacement metadata, terms or counties.
/// Current registry admission and source identity are checked independently of
/// the registry bytes retained with the original capture.
pub fn read_wonder_capture(
    root: &Path,
    sources_path: &Path,
    digest: Digest32,
) -> Result<VerifiedWonderCapture, SnapshotRefusal> {
    let current = catalog(&read(sources_path, MAX_REGISTRY_BYTES)?)?;
    let (store, _lock) = open_store(root, false)?;
    let _store_admission = store.lock_admission()?;
    let records = history(&store)?;
    verify_history(&store, &current, &records, &BTreeSet::from([digest]), None, 0)?
        .remove(&digest)
        .ok_or_else(corrupt)
}

/// Exact observed pairs produce signed deltas. Protected, absent and missing
/// observations retain typed states and never participate in arithmetic.
pub fn wonder_revisions(
    root: &Path,
    sources_path: &Path,
    from: Digest32,
    to: Digest32,
) -> Result<BTreeMap<(String, String), Revision>, SnapshotRefusal> {
    let current = catalog(&read(sources_path, MAX_REGISTRY_BYTES)?)?;
    let (store, _lock) = open_store(root, false)?;
    let _store_admission = store.lock_admission()?;
    let records = history(&store)?;
    let verified = verify_history(&store, &current, &records, &BTreeSet::from([from, to]), None, 0)?;
    let old = verified.get(&from).ok_or_else(corrupt)?;
    let new = verified.get(&to).ok_or_else(corrupt)?;
    if new.manifest.fetched <= old.manifest.fetched {
        return Err(corrupt());
    }
    new.batch.revisions_from(&old.batch)
}

pub(crate) fn options<'a>(
    args: &'a [String],
    flags: &[&str],
    declarations: bool,
) -> Option<BTreeMap<&'a str, &'a str>> {
    let mut parsed = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        if declarations && matches!(flag, "--terms-confirmed" | "--pii-stripped") {
            if parsed.insert(flag, "true").is_some() {
                return None;
            }
            i += 1;
        } else if flags.contains(&flag) && i + 1 < args.len() {
            if parsed.insert(flag, args[i + 1].as_str()).is_some() {
                return None;
            }
            i += 2;
        } else {
            return None;
        }
    }
    flags.iter().all(|flag| parsed.contains_key(flag)).then_some(parsed)
}

fn print_result(result: Result<String, SnapshotRefusal>) -> i32 {
    let (text, exit_code) = match result {
        Ok(text) => (text, 0),
        Err(error) => (format!("{}\n", error.to_json_line()), error.exit_code),
    };
    if io::stdout().lock().write_all(text.as_bytes()).is_err() {
        return 8;
    }
    exit_code
}

/// `wonder-snapshot` keeps the read-only native metadata schema unchanged.
pub fn run_wonder_snapshot_cli(args: &[String]) -> i32 {
    let Some(options) = options(
        args,
        &["--root", "--sources", "--config", "--data", "--counties", "--terms"],
        true,
    ) else {
        eprintln!("usage: fdcare-ingest wonder-snapshot --root DIR --sources REGISTRY --config META.toml --data EXPORT.tsv --counties FIPS.txt --terms TERMS.txt --terms-confirmed --pii-stripped");
        return 2;
    };
    print_result((|| {
        let metadata = read(Path::new(options["--config"]), MAX_METADATA_BYTES)?;
        let data = read(Path::new(options["--data"]), MAX_DATA_BYTES)?;
        let counties = read(Path::new(options["--counties"]), MAX_COUNTY_BYTES)?;
        let terms = read(Path::new(options["--terms"]), MAX_TERMS_BYTES)?;
        let receipt = capture_wonder(
            Path::new(options["--root"]),
            Path::new(options["--sources"]),
            WonderCaptureInput {
                metadata: &metadata,
                data: &data,
                counties: &counties,
                terms: &terms,
                declarations: CaptureDeclarations {
                    terms_confirmed: options.contains_key("--terms-confirmed"),
                    pii_stripped: options.contains_key("--pii-stripped"),
                },
            },
        )?;
        Ok(format!(
            "{{\"ok\":true,\"command\":\"wonder-snapshot\",\"capture_status\":\"OperatorProvided\",\"witnessed\":false,\"manifest_digest\":\"{}\",\"content_digest\":\"{}\",\"interpretation_digest\":\"{}\",\"normalized_digest\":\"{}\",\"fetched_us\":{},\"row_count\":{}}}\n",
            receipt.manifest_digest, receipt.content_digest, receipt.interpretation_digest,
            receipt.normalized_digest, receipt.fetched.as_micros(), receipt.row_count,
        ))
    })())
}

/// Compare two original captures; no external interpretation overrides are accepted.
pub fn run_wonder_revisions_cli(args: &[String]) -> i32 {
    let Some(options) = options(args, &["--root", "--sources", "--from", "--to"], false) else {
        eprintln!("usage: fdcare-ingest wonder-revisions --root DIR --sources REGISTRY --from MANIFEST_B3 --to MANIFEST_B3");
        return 2;
    };
    print_result((|| {
        let from = Digest32::from_hex(options["--from"]).map_err(|_| corrupt())?;
        let to = Digest32::from_hex(options["--to"]).map_err(|_| corrupt())?;
        let revisions = wonder_revisions(
            Path::new(options["--root"]), Path::new(options["--sources"]), from, to,
        )?;
        let mut out = format!(
            "{{\"ok\":true,\"command\":\"wonder-revisions\",\"from_manifest\":\"{from}\",\"to_manifest\":\"{to}\",\"witnessed\":false,\"row_count\":{}}}\n",
            revisions.len(),
        );
        for ((county, month), revision) in revisions {
            out.push_str("{\"county_fips\":");
            push_json_str(&mut out, &county);
            out.push_str(",\"month\":");
            push_json_str(&mut out, &month);
            match revision {
                Revision::ObservedDelta(delta) => {
                    out.push_str(&format!(",\"kind\":\"observed_delta\",\"delta\":\"{delta}\""));
                }
                Revision::ProtectedOrMissing => out.push_str(",\"kind\":\"protected_or_missing\""),
                Revision::NewlyPublished => out.push_str(",\"kind\":\"newly_published\""),
                Revision::NoLongerPublished => out.push_str(",\"kind\":\"no_longer_published\""),
            }
            out.push_str("}\n");
        }
        Ok(out)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_lineage_profile_rejects_changed_roles_transform_class_and_trailing_bytes() {
        let digests = std::array::from_fn(|i| Digest32::blake3(&[i as u8]));
        let encoded = lineage_bytes(&digests);
        assert_eq!(lineage_inputs(&encoded).unwrap(), digests);
        let prefix = b"fdcare:lineage-node:v1\0".len();
        for index in [
            0, prefix, prefix + 8 + 32, prefix + 8 + 33 + 32,
            prefix + 8 + 5 * 33, encoded.len() - 1,
        ] {
            let mut altered = encoded.clone();
            altered[index] ^= 1;
            assert_eq!(lineage_inputs(&altered).unwrap_err().code_num, 251);
        }
        let mut appended = encoded;
        appended.push(0);
        assert_eq!(lineage_inputs(&appended).unwrap_err().code_num, 251);
    }

    #[test]
    fn replay_budget_bounds_actual_reads_and_refuses_before_allocating_an_oversized_file() {
        let base = std::env::var_os("BUILD_SSD")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
        let directory = base.join(format!(
            "mortality-replay-budget-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
        ));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("input.txt");
        fs::write(&path, b"abcd").unwrap();
        let mut too_small = ReplayBudget { remaining: 3 };
        assert_eq!(too_small.read(&path, 64).unwrap_err().code_num, 251);
        assert_eq!(too_small.remaining, 3);
        let mut exact = ReplayBudget { remaining: 4 };
        assert_eq!(exact.read(&path, 64).unwrap(), b"abcd");
        assert_eq!(exact.remaining, 0);
        assert_eq!(exact.read(&path, 64).unwrap_err().code_num, 251);
    }
}
