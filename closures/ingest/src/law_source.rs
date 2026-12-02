//! Operator capture of registered statutory sources (BD-047, ADR-LAW-02).
//!
//! Supplied bytes retain `OperatorProvided` provenance. This importer never
//! claims to have fetched, verified, or interpreted a statute. It writes the
//! same immutable manifest/CAS store consumed by `doctor --component law_pack`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::{
    AccessState, FreshnessState, LicenceLane, LicenceObligation, Purpose, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};

use crate::snapshot::{
    CaptureStatus, SnapshotRefusal, SnapshotStore, SourceCatalog, SourceManifest, read_bounded,
};

const MAX_CONFIG_BYTES: usize = 16 * 1024;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;
const MAX_TERMS_BYTES: usize = 1024 * 1024;
const MAX_HISTORY_BYTES: usize = 8 * 1024 * 1024;
const MAX_HISTORY_RECORDS: usize = 4096;

fn corrupt() -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, "invalid or inaccessible law-source input")
}

/// Explicit operator declarations; source admission and URL come from the registry.
#[derive(Clone, Debug)]
pub struct LawSourceConfig {
    source_id: String,
    data_vintage: String,
    expected_terms_sha256: Sha256,
}

impl LawSourceConfig {
    /// Parse a bounded configuration, refusing unknown fields and missing attestations.
    pub fn from_toml(raw: &[u8]) -> Result<Self, SnapshotRefusal> {
        if raw.len() > MAX_CONFIG_BYTES {
            return Err(corrupt());
        }
        let raw = std::str::from_utf8(raw).map_err(|_| corrupt())?;
        let doc = parse_toml(raw).map_err(|_| corrupt())?;
        let expected = [
            "source_id",
            "data_vintage",
            "expected_terms_sha256",
            "terms_confirmed",
            "pii_stripped",
        ];
        if doc.root.len() != expected.len()
            || doc.root.keys().any(|key| !expected.contains(&key.as_str()))
        {
            return Err(corrupt());
        }
        if doc.get("terms_confirmed").and_then(TomlValue::as_bool) != Some(true) {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                None,
                "operator must explicitly confirm the pinned source terms",
            ));
        }
        if doc.get("pii_stripped").and_then(TomlValue::as_bool) != Some(true) {
            return Err(SnapshotRefusal::pii_at_ingest(
                None,
                "PII attestation is required",
            ));
        }
        let string = |key: &str| doc.get(key).and_then(TomlValue::as_str).ok_or_else(corrupt);
        let source_id = string("source_id")?;
        if source_id.is_empty()
            || source_id.len() > 128
            || !source_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            || matches!(source_id, "." | "..")
        {
            return Err(corrupt());
        }
        let data_vintage = string("data_vintage")?;
        if data_vintage.trim().is_empty()
            || data_vintage.len() > 128
            || data_vintage.bytes().any(|b| b.is_ascii_control())
        {
            return Err(SnapshotRefusal::pop_vintage_missing(
                None,
                "source vintage is required",
            ));
        }
        let expected_terms_sha256 =
            Sha256::from_hex(string("expected_terms_sha256")?).map_err(|_| corrupt())?;
        Ok(Self {
            source_id: source_id.to_owned(),
            data_vintage: data_vintage.to_owned(),
            expected_terms_sha256,
        })
    }
}

/// Result of a successful immutable append, sufficient to locate and verify the capture.
#[derive(Clone, Debug)]
pub struct LawCaptureReceipt {
    pub manifest_digest: Digest32,
    pub content_digest: Digest32,
    pub fetched: DcInstant,
}

fn read(path: &Path, limit: usize) -> Result<Vec<u8>, SnapshotRefusal> {
    read_bounded(path, limit).map_err(|_| corrupt())
}

fn validate_text_input(bytes: &[u8]) -> Result<(), SnapshotRefusal> {
    let text = std::str::from_utf8(bytes).map_err(|_| corrupt())?;
    if fdcare_core::rights::firewall::detect_personal_data(text).is_some() {
        return Err(SnapshotRefusal::pii_at_ingest(
            None,
            "personal data must be stripped from source and terms text before capture",
        ));
    }
    let lower = text.to_ascii_lowercase();
    if [
        "-----begin private key",
        "-----begin rsa private key",
        "-----begin openssh private key",
        "authorization: bearer ",
        "aws_secret_access_key=",
    ]
    .iter()
    .any(|marker| lower.contains(*marker))
    {
        return Err(SnapshotRefusal::pii_at_ingest(
            None,
            "credential material cannot be persisted in source or terms text",
        ));
    }
    Ok(())
}

fn ensure_private_directory(path: &Path) -> Result<(), SnapshotRefusal> {
    reject_symlinks(path)?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path).map_err(|_| corrupt())?;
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

fn lock_capture(root: &Path) -> Result<fs::File, SnapshotRefusal> {
    let path = root.join("law-source.lock");
    reject_symlinks(&path)?;
    if let Ok(metadata) = fs::symlink_metadata(&path)
        && !metadata.is_file()
    {
        return Err(corrupt());
    }
    let mut options = fs::OpenOptions::new();
    options.create(true).truncate(false).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(path).map_err(|_| corrupt())?;
    lock.lock().map_err(|_| corrupt())?;
    Ok(lock)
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
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(corrupt()),
        }
    }
    Ok(())
}

fn require_watched_source(raw: &str, source_id: &str) -> Result<Digest32, SnapshotRefusal> {
    let doc = parse_toml(raw).map_err(|_| corrupt())?;
    let rows = doc
        .get("source")
        .and_then(TomlValue::as_array)
        .ok_or_else(corrupt)?;
    let mut matches = rows
        .iter()
        .filter_map(TomlValue::as_table)
        .filter(|row| row.get("id").and_then(TomlValue::as_str) == Some(source_id));
    let row = matches.next().ok_or_else(|| {
        SnapshotRefusal::source_missing(None, "law source has no snapshotter row")
    })?;
    if matches.next().is_some() {
        return Err(corrupt());
    }
    let url = row
        .get("source_url")
        .and_then(TomlValue::as_str)
        .ok_or_else(corrupt)?;
    let host = url
        .strip_prefix("https://")
        .and_then(|value| value.split('/').next());
    let cadence = row
        .get("cadence_days")
        .and_then(TomlValue::as_i128)
        .ok_or_else(corrupt)?;
    let watched = row
        .get("watched_by")
        .and_then(TomlValue::as_array)
        .ok_or_else(corrupt)?;
    if host.is_none_or(|host| host.is_empty() || host.contains('@'))
        || url.len() > 2048
        || url
            .bytes()
            .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        || !(1..=3650).contains(&cadence)
        || watched.is_empty()
        || watched
            .iter()
            .any(|value| value.as_str().is_none_or(str::is_empty))
        || row.get("tier").and_then(TomlValue::as_str) != Some("T0")
    {
        return Err(SnapshotRefusal::source_missing(
            None,
            "source is not a registered public law source",
        ));
    }
    Ok(fdcare_core::registry::source_watch::source_identity(
        source_id, url,
    ))
}

/// Authenticate bounded canonical history before the inherited store rereads it.
/// The caller holds law-source.lock through this check and admission.
fn validate_capture_history(
    store: &SnapshotStore,
    manifest: &SourceManifest,
) -> Result<(), SnapshotRefusal> {
    let path = store.history_log_path();
    reject_symlinks(&path)?;
    let raw = match fs::symlink_metadata(&path) {
        Ok(_) => read(&path, MAX_HISTORY_BYTES)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(_) => return Err(corrupt()),
    };
    let history = std::str::from_utf8(&raw).map_err(|_| corrupt())?;
    if (!history.is_empty() && !history.ends_with('\n'))
        || history.contains('\r')
        || history.lines().count() >= MAX_HISTORY_RECORDS
        || history
            .len()
            .saturating_add(manifest.to_canonical_json().len())
            .saturating_add(1)
            > MAX_HISTORY_BYTES
    {
        return Err(corrupt());
    }
    for line in history.lines() {
        let prior = SourceManifest::from_json_line(line).map_err(|_| corrupt())?;
        if prior.to_canonical_json() != line {
            return Err(corrupt());
        }
        if prior.source_id != manifest.source_id {
            continue;
        }
        if prior.terms_sha256 != manifest.terms_sha256 {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                Some(manifest.source_id.clone()),
                "G-TERMS-DRIFT: source terms differ from the prior admitted capture",
            ));
        }
        // Historical V1 captures bind their source URL directly; their lineage
        // need not use the V2 operator source-identity convention.
        let identity_matches = match prior.wire_version {
            ManifestVersion::V1 => match &prior.capture_status {
                CaptureStatus::Captured { url, .. } => {
                    fdcare_core::registry::source_watch::source_identity(&prior.source_id, url)
                        == manifest.rights.lineage
                }
                _ => false,
            },
            ManifestVersion::V2 => prior.rights.lineage == manifest.rights.lineage,
        };
        if !identity_matches
            || prior.domain != manifest.domain
            || prior.tape_lane != manifest.tape_lane
            || prior.resolver.is_some()
        {
            return Err(SnapshotRefusal::manifest_corrupt(
                Some(manifest.source_id.clone()),
                "law source ID or URL differs from the prior admitted capture",
            ));
        }
    }
    Ok(())
}

/// Capture operator-supplied public source bytes with the actual capture clock.
/// Terms must match the explicitly confirmed digest; neither source text nor
/// terms are echoed in errors. Source and PII guards precede output storage;
/// prior terms are checked before any CAS or history publication.
pub fn capture_law_source(
    root: &Path,
    sources_path: &Path,
    config: &LawSourceConfig,
    content: &[u8],
    terms: &[u8],
) -> Result<LawCaptureReceipt, SnapshotRefusal> {
    let micros = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| corrupt())?
        .as_micros();
    let fetched = DcInstant::from_micros(i64::try_from(micros).map_err(|_| corrupt())?);
    capture_at(root, sources_path, config, content, terms, fetched)
}

fn capture_at(
    root: &Path,
    sources_path: &Path,
    config: &LawSourceConfig,
    content: &[u8],
    terms: &[u8],
    fetched: DcInstant,
) -> Result<LawCaptureReceipt, SnapshotRefusal> {
    if !root.is_absolute()
        || content.is_empty()
        || content.len() > MAX_SOURCE_BYTES
        || terms.is_empty()
        || terms.len() > MAX_TERMS_BYTES
    {
        return Err(corrupt());
    }
    validate_text_input(content)?;
    validate_text_input(terms)?;
    if Sha256::digest(terms) != config.expected_terms_sha256 {
        return Err(SnapshotRefusal::terms_drift_quarantined(
            None,
            "source terms do not match the confirmed digest",
        ));
    }
    let raw_catalog = read(sources_path, MAX_REGISTRY_BYTES)?;
    let raw_catalog = std::str::from_utf8(&raw_catalog).map_err(|_| corrupt())?;
    // Admission and watch metadata must come from the same bounded registry bytes.
    let catalog = SourceCatalog::parse_str(raw_catalog)?;
    catalog.require_admitted(&config.source_id)?;
    let source_identity = require_watched_source(raw_catalog, &config.source_id)?;
    let content_digest = Digest32::blake3(content);
    let terms_digest = Digest32::blake3(terms);
    let mut rights = SourceRights::public_core(content_digest, terms_digest);
    rights.lineage = source_identity;
    rights
        .obligations
        .insert(LicenceObligation::Attribution { text: terms_digest });
    rights.purposes = BTreeSet::from([Purpose::Declared("RegulatoryRuleCuration".to_owned())]);
    // No export permission is inferred from an operator accepting source terms.
    rights.export.clear();
    let pull_date_utc = CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000))
        .map_err(|_| corrupt())?;
    let mut attestation = b"fdcare:law-source:operator-pii-attestation:v1\0".to_vec();
    attestation.extend_from_slice(content_digest.as_bytes());
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: config.source_id.clone(),
        tape_lane: format!("law-source-{}", config.source_id),
        domain: "law-source-observation".to_owned(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc,
        fetched,
        data_vintage: config.data_vintage.clone(),
        pop_vintage: None,
        cas_blake3: content_digest,
        content_sha256: Sha256::digest(content),
        terms_sha256: config.expected_terms_sha256,
        rights,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&attestation)),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::OperatorProvided {
            byte_len: content.len() as u64,
        },
    };
    crate::snapshot::validate_manifest_semantics(&manifest, Some(&catalog), Some(content), false)?;
    let hash = content_digest.to_hex();
    let terms_hash = terms_digest.to_hex();
    for path in [
        root.to_path_buf(),
        root.join("snapshot_history.jsonl"),
        root.join("quarantine"),
        root.join("manifests").join(&config.source_id),
        root.join("cas/blake3").join(&hash[..2]).join(&hash),
        root.join("cas/blake3")
            .join(&terms_hash[..2])
            .join(&terms_hash),
    ] {
        reject_symlinks(&path)?;
    }
    ensure_private_directory(root)?;
    let _capture_lock = lock_capture(root)?;
    for directory in ["cas", "cas/blake3", "manifests", "quarantine", ".pending"] {
        ensure_private_directory(&root.join(directory))?;
    }
    let store = SnapshotStore::open(root)?;
    let admission = store.lock_admission()?;
    // Freeze all accepted source identity and terms pins before any CAS publication.
    validate_capture_history(&store, &manifest)?;
    let manifest_path = store.manifest_file_path(&manifest.source_id, manifest.canonical_digest());
    reject_symlinks(&manifest_path)?;
    for path in [
        manifest_path,
        store.cas_blob_path(manifest.cas_blake3),
        store.cas_blob_path(Digest32::blake3(terms)),
    ] {
        ensure_private_directory(path.parent().ok_or_else(corrupt)?)?;
    }
    let terms_path = store.cas_blob_path(terms_digest);
    crate::snapshot::aggregate::publish_immutable(root, &terms_path, terms, MAX_TERMS_BYTES)
        .map_err(|_| corrupt())?;
    let manifest_digest = admission.admit_snapshot(&manifest, Some(content), Some(&catalog), false)?;
    Ok(LawCaptureReceipt {
        manifest_digest,
        content_digest,
        fetched,
    })
}

/// `law-snapshot --root DIR --sources REGISTRY --config CONFIG --data TEXT --terms TERMS`.
pub fn run_cli(args: &[String]) -> i32 {
    const FLAGS: [&str; 5] = ["--root", "--sources", "--config", "--data", "--terms"];
    let mut options = BTreeMap::new();
    if args.len() != 2 * FLAGS.len() {
        eprintln!(
            "usage: fdcare-ingest law-snapshot --root DIR --sources REGISTRY --config CONFIG --data TEXT --terms TERMS"
        );
        return 2;
    }
    for pair in args.as_chunks::<2>().0 {
        if !FLAGS.contains(&pair[0].as_str())
            || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            eprintln!("law-snapshot requires exactly one of each named option");
            return 2;
        }
    }
    let result = (|| {
        let config =
            LawSourceConfig::from_toml(&read(Path::new(options["--config"]), MAX_CONFIG_BYTES)?)?;
        let content = read(Path::new(options["--data"]), MAX_SOURCE_BYTES)?;
        let terms = read(Path::new(options["--terms"]), MAX_TERMS_BYTES)?;
        capture_law_source(
            Path::new(options["--root"]),
            Path::new(options["--sources"]),
            &config,
            &content,
            &terms,
        )
    })();
    match result {
        Ok(receipt) => {
            println!(
                "{{\"ok\":true,\"capture_status\":\"OperatorProvided\",\"manifest_digest\":\"{}\",\"content_digest\":\"{}\",\"fetched_us\":{}}}",
                receipt.manifest_digest.to_hex(),
                receipt.content_digest.to_hex(),
                receipt.fetched.as_micros()
            );
            0
        }
        Err(error) => {
            println!("{}", error.to_json_line());
            error.exit_code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    const TERMS: &[u8] = b"Synthetic law-source terms, attribution required";
    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn config() -> Vec<u8> {
        format!("source_id = \"tx-statute-hs-716\"\ndata_vintage = \"2026-12-01\"\nexpected_terms_sha256 = \"{}\"\nterms_confirmed = true\npii_stripped = true\n", Sha256::digest(TERMS).to_hex()).into_bytes()
    }

    fn root() -> PathBuf {
        let base = std::env::var_os("BUILD_SSD")
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
        base.join(format!(
            "law-capture-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn sources() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("registries/sources.toml")
    }

    #[test]
    fn capture_change_restore_preserves_original_bytes_and_operator_provenance() {
        let root = root();
        let config = LawSourceConfig::from_toml(&config()).unwrap();
        let original = b"Synthetic statutory source, first version.";
        let day = 86_400_000_000;
        let first = capture_at(
            &root,
            &sources(),
            &config,
            original,
            TERMS,
            DcInstant::from_micros(20_800 * day),
        )
        .unwrap();
        let changed = capture_at(
            &root,
            &sources(),
            &config,
            b"Synthetic statutory source, revised version.",
            TERMS,
            DcInstant::from_micros(20_801 * day),
        )
        .unwrap();
        let restored = capture_at(
            &root,
            &sources(),
            &config,
            original,
            TERMS,
            DcInstant::from_micros(20_802 * day),
        )
        .unwrap();
        assert_ne!(first.content_digest, changed.content_digest);
        assert_eq!(first.content_digest, restored.content_digest);
        assert_ne!(first.manifest_digest, restored.manifest_digest);
        let store = SnapshotStore::open(&root).unwrap();
        let history = store.load_history().unwrap();
        assert_eq!(history.len(), 3);
        assert_eq!(store.read_cas_blob(&history[0]).unwrap(), original);
        assert!(
            history
                .iter()
                .all(|row| matches!(row.capture_status, CaptureStatus::OperatorProvided { .. }))
        );
        assert!(history.iter().all(|row| row.rights.export.is_empty()));
        assert!(history.iter().all(|row| row.resolver.is_none()));
    }

    #[test]
    fn missing_attestations_unknown_fields_and_terms_drift_refuse_before_write() {
        let text = String::from_utf8(config()).unwrap();
        assert_eq!(
            LawSourceConfig::from_toml(
                text.replace("terms_confirmed = true", "terms_confirmed = false")
                    .as_bytes()
            )
            .unwrap_err()
            .code_num,
            260
        );
        assert_eq!(
            LawSourceConfig::from_toml(
                text.replace("pii_stripped = true", "pii_stripped = false")
                    .as_bytes()
            )
            .unwrap_err()
            .code_num,
            258
        );
        assert!(
            LawSourceConfig::from_toml(format!("{text}unexpected = true\n").as_bytes()).is_err()
        );
        let root = root();
        let config = LawSourceConfig::from_toml(text.as_bytes()).unwrap();
        assert_eq!(
            capture_law_source(
                &root,
                &sources(),
                &config,
                b"Synthetic law source",
                b"changed terms"
            )
            .unwrap_err()
            .code_num,
            260
        );
        assert!(!root.exists());
    }

    #[test]
    fn non_law_sources_and_relative_output_roots_are_not_admitted() {
        let mut config = LawSourceConfig::from_toml(&config()).unwrap();
        config.source_id = "2.04".to_owned();
        let root = root();
        assert!(
            capture_law_source(&root, &sources(), &config, b"Synthetic law source", TERMS).is_err()
        );
        assert!(!root.exists());
        assert_eq!(
            capture_law_source(
                Path::new("relative-root"),
                &sources(),
                &config,
                b"Synthetic law source",
                TERMS
            )
            .unwrap_err()
            .code_num,
            251
        );
    }
    #[test]
    fn malformed_or_oversized_history_refuses_before_new_cas_publication() {
        let day = 86_400_000_000;
        for fault in [
            "unfinished",
            "blank",
            "whitespace",
            "oversized",
            "record-limit",
        ] {
            let root = root();
            let config = LawSourceConfig::from_toml(&config()).unwrap();
            capture_at(
                &root,
                &sources(),
                &config,
                b"Synthetic original statute.",
                TERMS,
                DcInstant::from_micros(20_800 * day),
            )
            .unwrap();
            let store = SnapshotStore::open(&root).unwrap();
            let path = store.history_log_path();
            let original = fs::read_to_string(&path).unwrap();
            match fault {
                "unfinished" => fs::write(&path, original.trim_end_matches('\n')).unwrap(),
                "blank" => fs::write(&path, format!("{original}\n")).unwrap(),
                "whitespace" => fs::write(&path, format!(" {original}")).unwrap(),
                "oversized" => fs::OpenOptions::new()
                    .write(true)
                    .open(&path)
                    .unwrap()
                    .set_len(MAX_HISTORY_BYTES as u64 + 1)
                    .unwrap(),
                "record-limit" => fs::write(&path, original.repeat(MAX_HISTORY_RECORDS)).unwrap(),
                _ => unreachable!(),
            }
            let before_len = fs::metadata(&path).unwrap().len();
            let changed = b"Synthetic replacement refused for malformed history.";
            let error = capture_at(
                &root,
                &sources(),
                &config,
                changed,
                TERMS,
                DcInstant::from_micros(20_801 * day),
            )
            .unwrap_err();
            assert_eq!(error.code_num, 251, "{fault}");
            assert_eq!(fs::metadata(&path).unwrap().len(), before_len, "{fault}");
            assert!(
                !store.cas_blob_path(Digest32::blake3(changed)).exists(),
                "{fault}"
            );
        }
    }

    #[test]
    fn an_older_wrong_source_binding_cannot_hide_behind_a_valid_latest_capture() {
        let root = root();
        let config = LawSourceConfig::from_toml(&config()).unwrap();
        let day = 86_400_000_000;
        capture_at(
            &root,
            &sources(),
            &config,
            b"Synthetic original statute.",
            TERMS,
            DcInstant::from_micros(20_800 * day),
        )
        .unwrap();
        let store = SnapshotStore::open(&root).unwrap();
        let original = fs::read_to_string(store.history_log_path()).unwrap();
        let mut wrong = store.load_history().unwrap().remove(0);
        wrong.rights.lineage = Digest32::blake3(b"unrelated source identity");
        let corrupted = format!("{}\n{original}", wrong.to_canonical_json());
        fs::write(store.history_log_path(), &corrupted).unwrap();
        let changed = b"Synthetic replacement refused for incompatible history.";
        let error = capture_at(
            &root,
            &sources(),
            &config,
            changed,
            TERMS,
            DcInstant::from_micros(20_801 * day),
        )
        .unwrap_err();
        assert_eq!(error.code_num, 251);
        assert_eq!(
            fs::read_to_string(store.history_log_path()).unwrap(),
            corrupted
        );
        assert!(!store.cas_blob_path(Digest32::blake3(changed)).exists());
    }

    #[test]
    fn archived_v1_requires_its_recorded_url_and_keeps_its_historical_bytes() {
        let day = 86_400_000_000;
        for matching_url in [true, false] {
            let root = root();
            let config = LawSourceConfig::from_toml(&config()).unwrap();
            let original = b"Synthetic original statute.";
            capture_at(
                &root,
                &sources(),
                &config,
                original,
                TERMS,
                DcInstant::from_micros(20_800 * day),
            )
            .unwrap();
            let store = SnapshotStore::open(&root).unwrap();
            let mut legacy = store.load_history().unwrap().remove(0);
            legacy.wire_version = ManifestVersion::V1;
            legacy.rights.lineage = legacy.cas_blake3;
            legacy.capture_status = CaptureStatus::Captured {
                url: if matching_url {
                    "https://tcss.legis.texas.gov/resources/HS/htm/HS.716.htm"
                } else {
                    "https://example.gov/unrelated-statute"
                }
                .into(),
                http_status: 200,
                byte_len: original.len() as u64,
            };
            let legacy_bytes = format!("{}\n", legacy.to_canonical_json()).into_bytes();
            let legacy_path =
                store.manifest_file_path(&legacy.source_id, legacy.canonical_digest());
            fs::write(&legacy_path, &legacy_bytes).unwrap();
            fs::write(store.history_log_path(), &legacy_bytes).unwrap();
            let changed = b"Synthetic later statute.";
            let result = capture_at(
                &root,
                &sources(),
                &config,
                changed,
                TERMS,
                DcInstant::from_micros(20_801 * day),
            );
            if matching_url {
                result.unwrap();
                let history = store.load_history().unwrap();
                assert_eq!(history.len(), 2);
                assert_eq!(history[0].wire_version, ManifestVersion::V1);
                assert_eq!(history[0].canonical_digest(), legacy.canonical_digest());
                assert_eq!(history[1].wire_version, ManifestVersion::V2);
                assert!(
                    fs::read(store.history_log_path())
                        .unwrap()
                        .starts_with(&legacy_bytes)
                );
            } else {
                assert_eq!(result.unwrap_err().code_num, 251);
                assert_eq!(fs::read(store.history_log_path()).unwrap(), legacy_bytes);
                assert!(!store.cas_blob_path(Digest32::blake3(changed)).exists());
            }
            assert_eq!(fs::read(legacy_path).unwrap(), legacy_bytes);
        }
    }
}
