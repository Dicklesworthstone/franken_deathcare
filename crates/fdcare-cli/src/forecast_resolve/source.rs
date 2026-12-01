//! Read only operator-owned captures. A path or environment variable is context,
//! never authority. The first-capture marker, not a directory scan or latest ref,
//! chooses the immutable measurement. Linux's effective credentials are checked
//! before filesystem access; unsupported platforms fail closed.
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Component, Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::parse_toml;
use fdcare_core::rights::vintage::{
    MAX_CONTENT_BYTES, MAX_MANIFEST_BYTES, MAX_TERMS_BYTES, SourceManifest, capture_key,
};
use fdcare_ledger::source_resolver::{MAX_BINDING_BYTES, SourceResolverBinding};

use crate::{CliEnv, store_read::ReadError};

fn separation() -> ReadError {
    ReadError(
        318,
        "source resolution requires an independently owned, caller-read-only operator capture tree"
            .into(),
    )
}
fn corrupt() -> ReadError {
    ReadError(
        251,
        "operator source capture is incomplete, changed, or corrupt".into(),
    )
}
fn missing() -> ReadError {
    ReadError(
        250,
        "no operator-provisioned source binding or first capture is available".into(),
    )
}

#[cfg(any(target_os = "linux", test))]
fn isolated_credentials(status: &str) -> bool {
    let mut uids = None;
    let mut caps = [None, None, None, None];
    for line in status.lines() {
        if let Some(raw) = line.strip_prefix("Uid:") {
            if uids.is_some() {
                return false;
            }
            uids = Some(
                raw.split_whitespace()
                    .map(str::parse::<u32>)
                    .collect::<Result<Vec<_>, _>>(),
            );
        }
        for (index, field) in ["CapInh:", "CapPrm:", "CapEff:", "CapAmb:"]
            .into_iter()
            .enumerate()
        {
            if let Some(raw) = line.strip_prefix(field) {
                if caps[index].is_some() {
                    return false;
                }
                caps[index] = Some(u64::from_str_radix(raw.trim(), 16));
            }
        }
    }
    matches!(uids, Some(Ok(values)) if values.len() == 4 && values.iter().all(|uid| *uid != 0))
        && caps.iter().all(|value| matches!(value, Some(Ok(0))))
}

#[cfg(any(target_os = "linux", test))]
fn identity_namespace_map(mapping: &str) -> bool {
    mapping.split_whitespace().eq(["0", "0", "4294967295"])
}

#[cfg(target_os = "linux")]
fn proc_text(path: &str, limit: usize) -> Result<String, ReadError> {
    let mut text = String::new();
    File::open(path)
        .map_err(|_| separation())?
        .take(limit as u64 + 1)
        .read_to_string(&mut text)
        .map_err(|_| separation())?;
    if text.len() > limit {
        return Err(separation());
    }
    Ok(text)
}

/// Root and a process retaining root credentials or filesystem capabilities can
/// write ostensibly read-only files. They cannot act as the agent-side resolver.
pub(super) fn require_isolated_process() -> Result<(), ReadError> {
    #[cfg(target_os = "linux")]
    {
        let status = proc_text("/proc/self/status", 32 * 1024)?;
        if !isolated_credentials(&status) {
            return Err(separation());
        }
        // Rootless mappings can make an agent-owned host file appear root-owned.
        // This adapter requires an operator-controlled namespace and genuine procfs;
        // these identity maps reject remapping, not attest arbitrary container hosts.
        for path in ["/proc/self/uid_map", "/proc/self/gid_map"] {
            if !identity_namespace_map(&proc_text(path, 4096)?) {
                return Err(separation());
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err(separation())
    }
}

#[cfg(unix)]
fn protected_metadata(metadata: &Metadata, directory: bool) -> bool {
    use std::os::unix::fs::MetadataExt;
    metadata.uid() == 0
        && metadata.mode() & 0o022 == 0
        && if directory {
            metadata.is_dir()
        } else {
            // The native publisher retains protected staging hard links. Every
            // alias shares these inode permissions; protected ancestors and
            // the write-open probe prevent caller replacement or modification.
            metadata.is_file()
        }
}

#[cfg(not(unix))]
fn protected_metadata(_: &Metadata, _: bool) -> bool {
    false
}

#[cfg(unix)]
fn same_file(first: &Metadata, second: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    first.dev() == second.dev() && first.ino() == second.ino()
}

#[cfg(not(unix))]
fn same_file(_: &Metadata, _: &Metadata) -> bool {
    false
}

fn ancestry(path: &Path, directory: bool) -> Result<Metadata, ReadError> {
    if !path.is_absolute() {
        return Err(separation());
    }
    let mut prefix = PathBuf::new();
    let components = path.components().collect::<Vec<_>>();
    let mut last = None;
    for (index, component) in components.iter().enumerate() {
        if !matches!(component, Component::RootDir | Component::Normal(_)) {
            return Err(separation());
        }
        prefix.push(component.as_os_str());
        let meta = fs::symlink_metadata(&prefix).map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                missing()
            } else {
                separation()
            }
        })?;
        if !protected_metadata(&meta, index + 1 != components.len() || directory) {
            return Err(separation());
        }
        last = Some(meta);
    }
    last.ok_or_else(separation)
}

fn protected_read(path: &Path, limit: usize) -> Result<Vec<u8>, ReadError> {
    let meta = ancestry(path, false)?;
    if meta.len() > limit as u64 {
        return Err(corrupt());
    }
    // No create, truncate, or write is requested: success itself proves that
    // this process is not separated from the producer, including through ACLs.
    match OpenOptions::new().write(true).open(path) {
        Ok(_) => return Err(separation()),
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
            ) => {}
        Err(_) => return Err(separation()),
    }
    let file = File::open(path).map_err(|_| missing())?;
    let opened = file.metadata().map_err(|_| corrupt())?;
    if !same_file(&meta, &opened) || !protected_metadata(&opened, false) {
        return Err(separation());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| corrupt())?;
    if bytes.len() > limit || !same_file(&opened, &ancestry(path, false)?) {
        return Err(corrupt());
    }
    Ok(bytes)
}

fn reference(bytes: &[u8]) -> Result<Digest32, ReadError> {
    if bytes.len() != 65 || bytes[64] != b'\n' {
        return Err(corrupt());
    }
    let text = std::str::from_utf8(&bytes[..64]).map_err(|_| corrupt())?;
    let digest = Digest32::from_hex(text).map_err(|_| corrupt())?;
    if digest.to_hex() != text {
        return Err(corrupt());
    }
    Ok(digest)
}

pub(super) struct CapturedInput {
    pub binding: SourceResolverBinding,
    pub manifest: Vec<u8>,
    pub content: Vec<u8>,
    pub terms: Vec<u8>,
    pub manifest_digest: Digest32,
}

pub(super) fn read(
    partition: &Path,
    binding_digest: Digest32,
    env: &CliEnv,
) -> Result<CapturedInput, ReadError> {
    require_isolated_process()?;
    // Provisioned beside the authenticated partition identity, beneath protected
    // ancestors. The mutable cells and CAS directories may separately grant writes.
    let configuration = protected_read(&partition.join("source-resolver.toml"), 4096)?;
    let configuration = std::str::from_utf8(&configuration).map_err(|_| corrupt())?;
    let configuration = parse_toml(configuration).map_err(|_| corrupt())?;
    if configuration.root.len() != 1 {
        return Err(corrupt());
    }
    let root = configuration
        .root
        .get("ingest_root")
        .and_then(|value| value.as_str())
        .ok_or_else(corrupt)?;
    let root = Path::new(root);
    if env
        .get("FDCARE_INGEST_ROOT")
        .is_some_and(|context| Path::new(context) != root)
    {
        return Err(separation());
    }
    ancestry(root, true)?;
    let bytes = protected_read(
        &partition
            .join("forecast-resolvers")
            .join(format!("{}.json", binding_digest.to_hex())),
        MAX_BINDING_BYTES,
    )?;
    if Digest32::blake3(&bytes) != binding_digest {
        return Err(corrupt());
    }
    let binding = SourceResolverBinding::decode_canonical(&bytes).map_err(|e| {
        ReadError(
            e.code(),
            "the frozen source resolver binding is invalid".into(),
        )
    })?;
    let key = capture_key(&binding.source_id, &binding.lane, &binding.data_vintage);
    let first = root.join("first").join(format!("{}.ref", key.to_hex()));
    let marker = protected_read(&first, 65)?;
    let manifest_digest = reference(&marker)?;
    let manifest = protected_read(
        &root
            .join("manifests")
            .join(format!("{}.jsonl", manifest_digest.to_hex())),
        MAX_MANIFEST_BYTES,
    )?;
    if Digest32::blake3(&manifest) != manifest_digest {
        return Err(corrupt());
    }
    let decoded = SourceManifest::decode_canonical(&manifest).map_err(|e| {
        ReadError(
            e.code(),
            "the first-capture source manifest is invalid".into(),
        )
    })?;
    if decoded.source_id != binding.source_id
        || decoded.resolver_lane != binding.lane
        || decoded.data_vintage != binding.data_vintage
    {
        return Err(corrupt());
    }
    let content = protected_read(
        &root.join("objects").join(decoded.content_digest.to_hex()),
        MAX_CONTENT_BYTES,
    )?;
    let terms = protected_read(
        &root.join("objects").join(decoded.terms_digest.to_hex()),
        MAX_TERMS_BYTES,
    )?;
    decoded.verify_content(&content, &terms).map_err(|e| {
        ReadError(
            e.code(),
            "the source measurement or terms did not authenticate".into(),
        )
    })?;
    if protected_read(&first, 65)? != marker {
        return Err(corrupt());
    }
    Ok(CapturedInput {
        binding,
        manifest,
        content,
        terms,
        manifest_digest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operating_system_identity_cannot_be_spoofed_with_user_environment() {
        let normal =
            "Uid:\t1000\t1000\t1000\t1000\nCapInh:\t0\nCapPrm:\t0\nCapEff:\t0\nCapAmb:\t0\n";
        assert!(isolated_credentials(normal));
        for status in [
            normal.replace("1000\t1000\t1000\t1000", "0\t0\t0\t0"),
            normal.replace("1000\t1000\t1000\t1000", "1000\t1000\t0\t1000"),
            normal.replace("1000\t1000\t1000\t1000", "1000\t1000\t1000\t0"),
            normal.replace("CapEff:\t0", "CapEff:\t0000000000000002"),
            normal.replace("CapPrm:\t0", "CapPrm:\t0000000000000002"),
            normal.replace("CapAmb:\t0", "CapAmb:\t0000000000000002"),
            normal.replace("CapInh:\t0", "CapInh:\t0000000000000002"),
            normal.replace("CapEff:\t0\n", ""),
            normal.replace("1000\t1000\t1000\t1000", "1000\t1000\t1000"),
            format!("{normal}Uid: 1000 1000 1000 1000\n"),
            format!("{normal}CapEff: 0\n"),
        ] {
            assert!(!isolated_credentials(&status), "accepted {status:?}");
        }
    }

    #[test]
    fn rootless_or_partial_namespace_mappings_cannot_establish_operator_ownership() {
        assert!(identity_namespace_map("         0          0 4294967295\n"));
        for mapping in [
            "",
            "0 1000 1\n",
            "0 0 1\n",
            "1000 1000 1\n",
            "0 100000 65536\n",
            "0 0 4294967295\n1 1 1\n",
            "0 0 -1\n",
        ] {
            assert!(!identity_namespace_map(mapping), "accepted {mapping:?}");
        }
    }

    #[test]
    fn first_capture_marker_requires_exact_canonical_digest() {
        let digest = Digest32::blake3(b"immutable first capture");
        assert_eq!(reference(format!("{digest}\n").as_bytes()).unwrap(), digest);
        for bytes in [
            digest.to_hex().into_bytes(),
            format!("{digest}\r\n").into_bytes(),
            format!("{}\n", digest.to_hex().to_uppercase()).into_bytes(),
            b"../manifest\n".to_vec(),
        ] {
            assert_eq!(reference(&bytes).err().unwrap().0, 251);
        }
    }

    #[test]
    fn caller_owned_sources_and_symlinks_never_supply_evidence() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-logs")
            .join(format!(
                "source-isolation-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        fs::create_dir_all(&path).unwrap();
        let path = path.canonicalize().unwrap();
        let file = path.join("capture");
        fs::write(&file, b"untrusted capture").unwrap();
        assert_eq!(protected_read(&file, 1024).err().unwrap().0, 318);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&file, path.join("alias")).unwrap();
            assert_eq!(
                protected_read(&path.join("alias"), 1024).err().unwrap().0,
                318
            );
        }
        assert_eq!(
            ancestry(Path::new("relative/capture"), false)
                .err()
                .unwrap()
                .0,
            318
        );
    }
}
