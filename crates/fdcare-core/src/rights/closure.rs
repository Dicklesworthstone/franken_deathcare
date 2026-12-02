//! Deterministic ingest source-closure fingerprints (plan §29.5, §29.12).
//!
//! The build script and the independent stack checker supply bytes to this pure S0 codec.
//! A fingerprint identifies build inputs; it is not a binary digest, an admission decision,
//! or an independently witnessed `FMT-CLOSURE-1` receipt.

use std::collections::BTreeMap;
use std::fmt;

use crate::ids::Digest32;

/// Repository-root files that affect the in-repository ingest/S0 build.
pub const INGEST_ROOT_INPUTS: &[&str] = &["Cargo.toml", "rust-toolchain.toml", "LICENSE"];

/// Source trees included in an ingest build, excluding generated target directories.
pub const INGEST_TREE_INPUTS: &[&str] = &["closures/ingest", "crates/fdcare-core"];

const REQUIRED_INPUTS: &[&str] = &[
    "Cargo.toml",
    "rust-toolchain.toml",
    "LICENSE",
    "closures/ingest/Cargo.toml",
    "closures/ingest/Cargo.lock",
    "closures/ingest/rust-toolchain.toml",
    "closures/ingest/build.rs",
    "closures/ingest/src/lib.rs",
    "closures/ingest/src/main.rs",
    "crates/fdcare-core/Cargo.toml",
    "crates/fdcare-core/src/lib.rs",
];

/// Invalid or incomplete build inputs must never produce an apparently valid fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClosureDigestError {
    InvalidPath(String),
    DuplicatePath(String),
    MissingInput(&'static str),
}

impl fmt::Display for ClosureDigestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath(path) => write!(f, "non-canonical closure input path: {path}"),
            Self::DuplicatePath(path) => write!(f, "duplicate closure input path: {path}"),
            Self::MissingInput(path) => write!(f, "missing required closure input: {path}"),
        }
    }
}

impl std::error::Error for ClosureDigestError {}

fn canonical_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains(['\\', '\0'])
        && path
            .split('/')
            .all(|component| !matches!(component, "" | "." | ".."))
}

/// Whether a canonical repository-relative path belongs to the ingest build inputs.
/// Generated build output and Git metadata are never inputs, even with nested target roots.
#[must_use]
pub fn is_ingest_closure_input(path: &str) -> bool {
    canonical_path(path)
        && !path.split('/').any(|component| {
            matches!(component, "target" | ".git") || component.starts_with(".rch-target")
        })
        && (INGEST_ROOT_INPUTS.contains(&path)
            || INGEST_TREE_INPUTS.iter().any(|tree| {
                path.strip_prefix(tree)
                    .is_some_and(|suffix| suffix.starts_with('/'))
            }))
}

/// Hash the complete supplied source closure in a platform-independent order.
///
/// The v2 domain distinguishes this closure (which includes the linked S0 source and inherited
/// workspace configuration) from the old ingest-directory-only digest. Every selected path is
/// length-framed with its bytes; duplicate or incomplete input sets are errors. The caller owns
/// filesystem traversal and must fail on read errors or symlinks instead of omitting inputs.
pub fn ingest_closure_digest<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> Result<Digest32, ClosureDigestError> {
    let mut ordered = BTreeMap::new();
    for (path, bytes) in files {
        if !canonical_path(path) {
            return Err(ClosureDigestError::InvalidPath(path.to_owned()));
        }
        if !is_ingest_closure_input(path) {
            continue;
        }
        if ordered.insert(path, bytes).is_some() {
            return Err(ClosureDigestError::DuplicatePath(path.to_owned()));
        }
    }
    for required in REQUIRED_INPUTS {
        if !ordered.contains_key(required) {
            return Err(ClosureDigestError::MissingInput(required));
        }
    }
    let mut bytes = b"fdcare:ingest-closure:v2\0".to_vec();
    for (path, content) in ordered {
        bytes.extend_from_slice(&(path.len() as u64).to_le_bytes());
        bytes.extend_from_slice(path.as_bytes());
        bytes.extend_from_slice(&(content.len() as u64).to_le_bytes());
        bytes.extend_from_slice(content);
    }
    Ok(Digest32::blake3(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs() -> Vec<(&'static str, &'static [u8])> {
        REQUIRED_INPUTS
            .iter()
            .map(|path| (*path, b"input".as_slice()))
            .collect()
    }

    #[test]
    fn file_order_and_build_outputs_do_not_change_fingerprint() {
        let mut files = inputs();
        let digest = ingest_closure_digest(files.iter().copied()).unwrap();
        files.reverse();
        files.push(("closures/ingest/target/debug/fdcare-ingest", b"binary"));
        files.push(("closures/ingest/.rch-target-123/output", b"binary"));
        files.push(("crates/fdcare-core/target/debug/cache", b"cache"));
        assert_eq!(digest, ingest_closure_digest(files).unwrap());
    }

    #[test]
    fn source_lockfile_and_inherited_manifest_changes_change_fingerprint() {
        let original = inputs();
        let digest = ingest_closure_digest(original.iter().copied()).unwrap();
        for changed in [
            "Cargo.toml",
            "closures/ingest/Cargo.lock",
            "closures/ingest/src/lib.rs",
            "crates/fdcare-core/src/lib.rs",
        ] {
            let mut files = original.clone();
            files
                .iter_mut()
                .find(|(path, _)| *path == changed)
                .unwrap()
                .1 = b"changed";
            assert_ne!(digest, ingest_closure_digest(files).unwrap(), "{changed}");
        }
    }

    #[test]
    fn missing_duplicate_and_ambiguous_paths_refuse() {
        let mut files = inputs();
        files.pop();
        assert!(matches!(
            ingest_closure_digest(files),
            Err(ClosureDigestError::MissingInput(_))
        ));
        let mut files = inputs();
        files.push(files[0]);
        assert!(matches!(
            ingest_closure_digest(files),
            Err(ClosureDigestError::DuplicatePath(_))
        ));
        for path in [
            "/Cargo.toml",
            "crates/../Cargo.toml",
            "crates//a",
            "crates\\a",
            "./Cargo.toml",
        ] {
            let mut files = inputs();
            files.push((path, b"bad"));
            assert!(matches!(
                ingest_closure_digest(files),
                Err(ClosureDigestError::InvalidPath(_))
            ));
        }
    }

    #[test]
    fn selection_is_scoped_to_real_ingest_dependencies() {
        assert!(is_ingest_closure_input("crates/fdcare-core/src/rights.rs"));
        assert!(is_ingest_closure_input("closures/ingest/build.rs"));
        assert!(!is_ingest_closure_input("crates/fdcare-runtime/src/lib.rs"));
        assert!(!is_ingest_closure_input("closures/ingest-other/src/lib.rs"));
        assert!(!is_ingest_closure_input("closures/ingest/.git/config"));
    }
}
