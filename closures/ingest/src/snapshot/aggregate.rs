//! Immutable operator aggregate captures. The first marker is the durable
//! commit point; directory enumeration and caller-supplied timestamps never
//! choose the first observation.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::vintage::{
    ADAPTER_ID, AccessState, FreshnessState, MAX_CONTENT_BYTES, MAX_MANIFEST_BYTES,
    MAX_TERMS_BYTES, SourceManifest, VintageError, capture_key, decode_observations, source_policy,
    valid_identifier,
};
use fdcare_core::time::{CivilDate, DcInstant};

const MAX_CONFIG_BYTES: usize = 16 * 1024;
static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotConfig {
    pub source_id: String,
    pub resolver_lane: String,
    pub data_vintage: String,
    pub endpoint_url: String,
    pub release_available_lo: DcInstant,
    pub pop_vintage: Option<String>,
    pub edition: Option<String>,
    pub acquisition: Option<String>,
    pub expected_terms_sha256: Sha256,
    /// Explicit operator declaration; the strict schema also excludes natural
    /// person/name/address columns. This is not an automated PII-proof claim.
    pub aggregate_only: bool,
    pub pii_stripped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotError {
    code: u16,
    reason: &'static str,
}

impl SnapshotError {
    const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }
    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }
    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self.code {
            250 | 252 => 3,
            251 => 8,
            _ => 7,
        }
    }
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for SnapshotError {}

impl From<VintageError> for SnapshotError {
    fn from(value: VintageError) -> Self {
        Self::new(value.code(), "source crossing failed validation")
    }
}

const fn malformed() -> SnapshotError {
    SnapshotError::new(251, "invalid capture configuration or stored receipt")
}
const fn storage_error() -> SnapshotError {
    SnapshotError::new(251, "capture storage failed verification or durability")
}

impl SnapshotConfig {
    /// Deliberately narrow TOML subset: unique flat keys and quoted ASCII
    /// strings, integer release time, and explicit boolean attestations.
    /// Unknown fields (including `fetched` or a category) are refused.
    pub fn from_toml(input: &[u8]) -> Result<Self, SnapshotError> {
        if input.len() > MAX_CONFIG_BYTES {
            return Err(malformed());
        }
        let text = std::str::from_utf8(input).map_err(|_| malformed())?;
        let mut fields = BTreeMap::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or_else(malformed)?;
            let key = key.trim();
            let value = value.trim();
            if !matches!(
                key,
                "source_id"
                    | "resolver_lane"
                    | "data_vintage"
                    | "endpoint_url"
                    | "release_available_lo_micros"
                    | "pop_vintage"
                    | "edition"
                    | "acquisition"
                    | "expected_terms_sha256"
                    | "aggregate_only"
                    | "pii_stripped"
            ) || fields.insert(key, value).is_some()
            {
                return Err(malformed());
            }
        }
        let string = |key| -> Result<String, SnapshotError> {
            let value = fields.get(key).ok_or_else(malformed)?;
            let s = value
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .ok_or_else(malformed)?;
            if !s.is_ascii() || s.bytes().any(|b| b < 0x20 || matches!(b, b'"' | b'\\')) {
                return Err(malformed());
            }
            Ok(s.into())
        };
        let optional = |key| {
            if fields.contains_key(key) {
                string(key).map(Some)
            } else {
                Ok(None)
            }
        };
        let declared = |key| -> Result<bool, SnapshotError> {
            match fields.get(key).copied() {
                Some("true") => Ok(true),
                Some("false") => Ok(false),
                _ => Err(malformed()),
            }
        };
        let release = fields
            .get("release_available_lo_micros")
            .ok_or_else(malformed)?;
        let micros: i64 = release.parse().map_err(|_| malformed())?;
        if micros.to_string() != *release {
            return Err(malformed());
        }
        let config = Self {
            source_id: string("source_id")?,
            resolver_lane: string("resolver_lane")?,
            data_vintage: string("data_vintage")?,
            endpoint_url: string("endpoint_url")?,
            release_available_lo: DcInstant::from_micros(micros),
            pop_vintage: optional("pop_vintage")?,
            edition: optional("edition")?,
            acquisition: optional("acquisition")?,
            expected_terms_sha256: Sha256::from_hex(&string("expected_terms_sha256")?)
                .map_err(|_| malformed())?,
            aggregate_only: declared("aggregate_only")?,
            pii_stripped: declared("pii_stripped")?,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), SnapshotError> {
        source_policy(&self.source_id, &self.resolver_lane)?;
        if !self.aggregate_only || !self.pii_stripped {
            return Err(SnapshotError::new(
                258,
                "operator aggregate-only and PII-stripped declarations are required",
            ));
        }
        if !valid_identifier(&self.data_vintage)
            || self
                .pop_vintage
                .as_ref()
                .is_some_and(|s| !valid_identifier(s))
            || self.edition.as_ref().is_some_and(|s| !valid_identifier(s))
            || self
                .acquisition
                .as_ref()
                .is_some_and(|s| !valid_identifier(s))
            || self.release_available_lo.as_micros() < 0
        {
            return Err(malformed());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureReceipt {
    pub manifest_digest: Digest32,
    pub first_manifest_digest: Digest32,
    pub is_first_capture: bool,
    pub observation_count: usize,
    pub fetched: DcInstant,
}

/// Capture an already prepared aggregate export. No network fetching, category
/// calculation, or publisher accuracy claim is performed here.
pub fn capture(
    root: &Path,
    config: &SnapshotConfig,
    content: &[u8],
    terms: &[u8],
) -> Result<CaptureReceipt, SnapshotError> {
    config.validate()?;
    let observations = decode_observations(content)?;
    if terms.is_empty()
        || terms.len() > MAX_TERMS_BYTES
        || terms.contains(&0)
        || has_secret_marker(terms)
    {
        return Err(SnapshotError::new(
            258,
            "terms input contains a prohibited credential marker or invalid payload",
        ));
    }
    if Sha256::digest(terms) != config.expected_terms_sha256 {
        return Err(SnapshotError::new(
            260,
            "terms differ from the operator-confirmed checksum",
        ));
    }
    ensure_root(root)?;
    let lock_path = root.join("snapshot.lock");
    reject_symlink_if_present(&lock_path)?;
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    private_file(&mut options);
    let lock = options.open(&lock_path).map_err(|_| storage_error())?;
    lock.lock().map_err(|_| storage_error())?;
    for dir in [
        "objects",
        "manifests",
        "first",
        "latest",
        "terms",
        ".pending",
    ] {
        ensure_directory(&root.join(dir))?;
    }
    sync_dir(root)?;
    let now = capture_clock()?;
    if config.release_available_lo > now {
        return Err(SnapshotError::new(
            251,
            "release availability cannot be in the future",
        ));
    }
    let policy = source_policy(&config.source_id, &config.resolver_lane)?;
    let content_digest = Digest32::blake3(content);
    let terms_digest = Digest32::blake3(terms);
    let terms_marker = format!(
        "{} {}\n",
        config.expected_terms_sha256.to_hex(),
        terms_digest.to_hex()
    );
    let terms_path = root.join("terms").join(format!(
        "{}.ref",
        Digest32::blake3(config.source_id.as_bytes()).to_hex()
    ));
    if let Some(existing) = read_optional(&terms_path, 130)?
        && existing != terms_marker.as_bytes()
    {
        return Err(SnapshotError::new(
            260,
            "source terms drifted from the first admitted capture",
        ));
    }
    let key = capture_key(
        &config.source_id,
        &config.resolver_lane,
        &config.data_vintage,
    )
    .to_hex();
    let first_path = root.join("first").join(format!("{key}.ref"));
    let latest_path = root.join("latest").join(format!("{key}.ref"));
    let first = read_optional(&first_path, 65)?
        .map(|bytes| parse_ref(&bytes))
        .transpose()?;
    let latest = read_optional(&latest_path, 65)?
        .map(|bytes| parse_ref(&bytes))
        .transpose()?;
    if latest.is_some() && first.is_none() {
        return Err(storage_error());
    }
    let mut first_fetched = None;
    for (id, is_first) in first
        .into_iter()
        .map(|d| (d, true))
        .chain(latest.map(|d| (d, false)))
    {
        let prior = read_verified_manifest(root, id)?;
        if prior.source_id != config.source_id
            || prior.resolver_lane != config.resolver_lane
            || prior.data_vintage != config.data_vintage
            || prior.fetched > now
            || prior.terms_sha256 != config.expected_terms_sha256
            || prior.terms_digest != terms_digest
        {
            return Err(storage_error());
        }
        if is_first {
            first_fetched = Some(prior.fetched);
        } else if first_fetched.is_some_and(|first_time| first_time > prior.fetched) {
            return Err(storage_error());
        }
    }
    let elapsed = (now.as_micros() - config.release_available_lo.as_micros()) as u64;
    let freshness = if elapsed > policy.max_age_seconds * 1_000_000 {
        FreshnessState::Stale {
            silent_days: (elapsed / 86_400_000_000)
                .try_into()
                .map_err(|_| malformed())?,
        }
    } else {
        FreshnessState::Current
    };
    // This digest records the operator declarations and exact dataset. It is
    // evidence of that declaration, not a fabricated third-party audit.
    let mut attestation = b"fdcare:operator:aggregate-only:pii-stripped:v1\0".to_vec();
    attestation.extend_from_slice(content_digest.as_bytes());
    attestation.extend_from_slice(terms_digest.as_bytes());
    let manifest = SourceManifest {
        wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
        content_len: Some(content.len() as u64),
        source_id: config.source_id.clone(),
        resolver_lane: config.resolver_lane.clone(),
        adapter: ADAPTER_ID.into(),
        endpoint_url: config.endpoint_url.clone(),
        fetched: now,
        release_available_lo: config.release_available_lo,
        pull_date_utc: CivilDate::from_unix_days(now.as_micros().div_euclid(86_400_000_000))
            .map_err(|_| malformed())?,
        data_vintage: config.data_vintage.clone(),
        pop_vintage: config.pop_vintage.clone(),
        content_digest,
        terms_digest,
        content_sha256: Sha256::digest(content),
        terms_sha256: config.expected_terms_sha256,
        rights: policy.rights(content_digest, terms_digest),
        lane: policy.licence_lane,
        edition: config.edition.clone(),
        access: AccessState::OperatorControlled,
        acquisition: config.acquisition.clone(),
        pii_stripped_attestation: Some(Digest32::blake3(&attestation)),
        freshness,
        max_age_seconds: policy.max_age_seconds,
    };
    manifest.verify_content(content, terms)?;
    let bytes = manifest.to_canonical_bytes()?;
    let manifest_digest = Digest32::blake3(&bytes);
    publish_immutable(
        root,
        &root.join("objects").join(content_digest.to_hex()),
        content,
        MAX_CONTENT_BYTES,
    )?;
    publish_immutable(
        root,
        &root.join("objects").join(terms_digest.to_hex()),
        terms,
        MAX_TERMS_BYTES,
    )?;
    sync_dir(&root.join("objects"))?;
    publish_immutable(
        root,
        &root
            .join("manifests")
            .join(format!("{}.jsonl", manifest_digest.to_hex())),
        &bytes,
        MAX_MANIFEST_BYTES,
    )?;
    sync_dir(&root.join("manifests"))?;
    publish_immutable(root, &terms_path, terms_marker.as_bytes(), 130)?;
    sync_dir(&root.join("terms"))?;
    let first_manifest_digest = first.unwrap_or(manifest_digest);
    let first_marker = format!("{}\n", first_manifest_digest.to_hex());
    let is_first_capture = publish_immutable(root, &first_path, first_marker.as_bytes(), 65)?;
    sync_dir(&root.join("first"))?;
    let latest_marker = format!("{}\n", manifest_digest.to_hex());
    let staged = stage(root, latest_marker.as_bytes())?;
    reject_symlink_if_present(&latest_path)?;
    fs::rename(staged, &latest_path).map_err(|_| storage_error())?;
    sync_dir(&root.join("latest"))?;
    Ok(CaptureReceipt {
        manifest_digest,
        first_manifest_digest,
        is_first_capture,
        observation_count: observations.len(),
        fetched: now,
    })
}

/// Open and authenticate all bytes reachable from a manifest identity. Readers
/// need no lock: immutable objects precede the atomic reference publication.
pub fn read_verified_manifest(
    root: &Path,
    digest: Digest32,
) -> Result<SourceManifest, SnapshotError> {
    let bytes = read_bounded(
        &root
            .join("manifests")
            .join(format!("{}.jsonl", digest.to_hex())),
        MAX_MANIFEST_BYTES,
    )?;
    if Digest32::blake3(&bytes) != digest {
        return Err(storage_error());
    }
    let manifest = SourceManifest::decode_canonical(&bytes)?;
    let content = read_bounded(
        &root.join("objects").join(manifest.content_digest.to_hex()),
        MAX_CONTENT_BYTES,
    )?;
    let terms = read_bounded(
        &root.join("objects").join(manifest.terms_digest.to_hex()),
        MAX_TERMS_BYTES,
    )?;
    manifest.verify_content(&content, &terms)?;
    Ok(manifest)
}

/// Read regular files only, bounded before allocation and again while reading.
pub fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, SnapshotError> {
    reject_symlink_if_present(path)?;
    let file = File::open(path).map_err(|_| storage_error())?;
    let metadata = file.metadata().map_err(|_| storage_error())?;
    if !metadata.is_file() || metadata.len() > limit as u64 {
        return Err(storage_error());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| storage_error())?;
    if bytes.len() > limit {
        return Err(storage_error());
    }
    Ok(bytes)
}

pub fn read_config(path: &Path) -> Result<SnapshotConfig, SnapshotError> {
    SnapshotConfig::from_toml(&read_bounded(path, MAX_CONFIG_BYTES)?)
}

fn read_optional(path: &Path, limit: usize) -> Result<Option<Vec<u8>>, SnapshotError> {
    match fs::symlink_metadata(path) {
        Ok(_) => read_bounded(path, limit).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(storage_error()),
    }
}

fn parse_ref(bytes: &[u8]) -> Result<Digest32, SnapshotError> {
    if bytes.len() != 65 || bytes[64] != b'\n' {
        return Err(storage_error());
    }
    let text = std::str::from_utf8(&bytes[..64]).map_err(|_| storage_error())?;
    let digest = Digest32::from_hex(text).map_err(|_| storage_error())?;
    if digest.to_hex() != text {
        return Err(storage_error());
    }
    Ok(digest)
}

fn ensure_root(root: &Path) -> Result<(), SnapshotError> {
    if !root.is_absolute() {
        return Err(SnapshotError::new(
            251,
            "capture root must be an absolute trusted directory",
        ));
    }
    let mut ancestor = PathBuf::new();
    for component in root.components() {
        if matches!(component, Component::ParentDir | Component::CurDir) {
            return Err(storage_error());
        }
        ancestor.push(component);
        match fs::symlink_metadata(&ancestor) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err(storage_error()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                ensure_directory(&ancestor)?
            }
            Err(_) => return Err(storage_error()),
        }
    }
    ensure_directory(root)
}

pub(super) fn ensure_directory(path: &Path) -> Result<(), SnapshotError> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(path) {
        Ok(()) => {
            sync_parent(path)?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(storage_error()),
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| storage_error())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(storage_error());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o022 != 0 {
            return Err(SnapshotError::new(
                251,
                "capture directory must not be writable by other users",
            ));
        }
    }
    Ok(())
}

fn reject_symlink_if_present(path: &Path) -> Result<(), SnapshotError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => Ok(()),
        Ok(_) => Err(storage_error()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(storage_error()),
    }
}

fn private_file(options: &mut OpenOptions) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = options;
}

fn capture_clock() -> Result<DcInstant, SnapshotError> {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| storage_error())?
        .as_micros();
    Ok(DcInstant::from_micros(
        micros.try_into().map_err(|_| storage_error())?,
    ))
}

fn stage(root: &Path, bytes: &[u8]) -> Result<PathBuf, SnapshotError> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| storage_error())?
        .as_nanos();
    for _ in 0..16 {
        let sequence = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = root
            .join(".pending")
            .join(format!("{}-{stamp}-{sequence}", std::process::id()));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        private_file(&mut options);
        match options.open(&path) {
            Ok(mut file) => {
                file.write_all(bytes).map_err(|_| storage_error())?;
                file.sync_all().map_err(|_| storage_error())?;
                return Ok(path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(storage_error()),
        }
    }
    Err(storage_error())
}

pub(crate) fn publish_immutable(
    root: &Path,
    path: &Path,
    bytes: &[u8],
    limit: usize,
) -> Result<bool, SnapshotError> {
    if let Some(existing) = read_optional(path, limit)? {
        if existing != bytes {
            return Err(storage_error());
        }
        File::open(path)
            .and_then(|file| file.sync_all())
            .map_err(|_| storage_error())?;
        sync_parent(path)?;
        return Ok(false);
    }
    let temporary = stage(root, bytes)?;
    let published = match fs::hard_link(&temporary, path) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if read_bounded(path, limit)? != bytes {
                return Err(storage_error());
            }
            File::open(path)
                .and_then(|file| file.sync_all())
                .map_err(|_| storage_error())?;
            false
        }
        Err(_) => return Err(storage_error()),
    };
    sync_parent(path)?;
    Ok(published)
}

/// Replace a validated mutable commit pointer only after the staged bytes have
/// been synced. Callers retain their store's exclusive admission lock throughout.
pub(super) fn replace_synced(root: &Path, path: &Path, bytes: &[u8]) -> Result<(), SnapshotError> {
    reject_symlink_if_present(path)?;
    let temporary = stage(root, bytes)?;
    fs::rename(temporary, path).map_err(|_| storage_error())?;
    sync_parent(path)
}

fn sync_parent(path: &Path) -> Result<(), SnapshotError> {
    if let Some(parent) = path.parent() {
        sync_dir(if parent.as_os_str().is_empty() { Path::new(".") } else { parent })?;
    }
    Ok(())
}

fn sync_dir(path: &Path) -> Result<(), SnapshotError> {
    File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|_| storage_error())
}

fn has_secret_marker(bytes: &[u8]) -> bool {
    let lower: Vec<u8> = bytes.iter().map(u8::to_ascii_lowercase).collect();
    [
        b"-----begin private key".as_slice(),
        b"-----begin rsa private key",
        b"authorization: bearer ",
        b"aws_secret_access_key=",
    ]
    .iter()
    .any(|needle| lower.windows(needle.len()).any(|window| window == *needle))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::rights::vintage::OBSERVATION_HEADER;

    fn fixture() -> (PathBuf, SnapshotConfig, Vec<u8>, Vec<u8>) {
        let root = std::env::temp_dir().join(format!(
            "fdc-ingest-{}-{}",
            std::process::id(),
            STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let terms = b"BLS public statistical data terms v1".to_vec();
        let config = SnapshotConfig {
            source_id: "2.04".into(),
            resolver_lane: "cpi-segd02".into(),
            data_vintage: "2026-11".into(),
            endpoint_url: "https://api.bls.gov/publicAPI/v2/timeseries/data/".into(),
            release_available_lo: DcInstant::from_micros(
                capture_clock().unwrap().as_micros() - 1_000_000,
            ),
            pop_vintage: None,
            edition: None,
            acquisition: None,
            expected_terms_sha256: Sha256::digest(&terms),
            aggregate_only: true,
            pii_stripped: true,
        };
        let data =
            format!("{OBSERVATION_HEADER}\nq1,s1,cpi,US,30,301250000,observed\n").into_bytes();
        (root, config, data, terms)
    }

    #[test]
    fn first_capture_is_immutable_across_independent_calls_and_later_revisions() {
        let (root, config, data, terms) = fixture();
        let first = capture(&root, &config, &data, &terms).unwrap();
        assert!(first.is_first_capture);
        let later = String::from_utf8(data.clone())
            .unwrap()
            .replace("301250000", "401250000")
            .into_bytes();
        let second = capture(&root, &config, &later, &terms).unwrap();
        assert!(!second.is_first_capture);
        assert_eq!(second.first_manifest_digest, first.manifest_digest);
        assert_ne!(second.manifest_digest, first.manifest_digest);
        let original = read_verified_manifest(&root, first.manifest_digest).unwrap();
        assert_eq!(original.content_digest, Digest32::blake3(&data));
        let key = capture_key(
            &config.source_id,
            &config.resolver_lane,
            &config.data_vintage,
        )
        .to_hex();
        assert_eq!(
            parse_ref(&read_bounded(&root.join("first").join(format!("{key}.ref")), 65).unwrap())
                .unwrap(),
            first.manifest_digest
        );
        assert_eq!(
            parse_ref(&read_bounded(&root.join("latest").join(format!("{key}.ref")), 65).unwrap())
                .unwrap(),
            second.manifest_digest
        );
    }

    #[test]
    fn terms_changes_are_held_across_vintages_and_malformed_content_is_not_published() {
        let (root, mut config, data, terms) = fixture();
        let first = capture(&root, &config, &data, &terms).unwrap();
        config.data_vintage = "2026-12".into();
        let changed = b"BLS public statistical data terms v2";
        config.expected_terms_sha256 = Sha256::digest(changed);
        assert_eq!(
            capture(&root, &config, &data, changed).unwrap_err().code(),
            260
        );
        let key = capture_key(
            &config.source_id,
            &config.resolver_lane,
            &config.data_vintage,
        )
        .to_hex();
        assert!(!root.join("first").join(format!("{key}.ref")).exists());
        assert!(read_verified_manifest(&root, first.manifest_digest).is_ok());
        config.expected_terms_sha256 = Sha256::digest(&terms);
        assert_eq!(
            capture(&root, &config, b"name,address\nprivate,private\n", &terms)
                .unwrap_err()
                .code(),
            251
        );
        config.release_available_lo = DcInstant::from_micros(i64::MAX);
        assert_eq!(
            capture(&root, &config, &data, &terms).unwrap_err().code(),
            251
        );
    }

    #[test]
    fn simultaneous_publishers_cannot_replace_first_capture() {
        let (root, config, data, terms) = fixture();
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let (root, config, data, terms) =
                    (root.clone(), config.clone(), data.clone(), terms.clone());
                std::thread::spawn(move || capture(&root, &config, &data, &terms).unwrap())
            })
            .collect();
        let captures: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(captures.iter().filter(|r| r.is_first_capture).count(), 1);
        let first = captures[0].first_manifest_digest;
        assert!(captures.iter().all(|r| r.first_manifest_digest == first));
        read_verified_manifest(&root, first).unwrap();
    }

    #[test]
    fn content_corruption_and_symlink_indices_fail_without_new_capture() {
        let (root, config, data, terms) = fixture();
        let first = capture(&root, &config, &data, &terms).unwrap();
        let manifest = read_verified_manifest(&root, first.manifest_digest).unwrap();
        fs::write(
            root.join("objects").join(manifest.content_digest.to_hex()),
            b"corrupt",
        )
        .unwrap();
        assert_eq!(
            capture(&root, &config, &data, &terms).unwrap_err().code(),
            251
        );
        #[cfg(unix)]
        {
            let (other_root, config, data, terms) = fixture();
            ensure_root(&other_root).unwrap();
            std::os::unix::fs::symlink(&root, other_root.join("first")).unwrap();
            assert_eq!(
                capture(&other_root, &config, &data, &terms)
                    .unwrap_err()
                    .code(),
                251
            );
        }
    }

    #[test]
    fn config_requires_explicit_declarations_and_rejects_injected_fields() {
        let text = format!(
            "source_id = \"2.04\"\nresolver_lane = \"cpi-segd02\"\ndata_vintage = \"2026-11\"\nendpoint_url = \"https://api.bls.gov/data/\"\nrelease_available_lo_micros = 1\nexpected_terms_sha256 = \"{}\"\naggregate_only = true\npii_stripped = true\n",
            Sha256::digest(b"terms").to_hex()
        );
        assert!(SnapshotConfig::from_toml(text.as_bytes()).is_ok());
        assert!(SnapshotConfig::from_toml(format!("{text}fetched = 1\n").as_bytes()).is_err());
        assert!(
            SnapshotConfig::from_toml(format!("{text}source_id = \"2.04\"\n").as_bytes()).is_err()
        );
        assert_eq!(
            SnapshotConfig::from_toml(
                text.replace("pii_stripped = true", "pii_stripped = false")
                    .as_bytes()
            )
            .unwrap_err()
            .code(),
            258
        );
    }
}
