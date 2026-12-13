//! Single-read selection of a pinned mortality archive and aggregate replay.
//!
//! This is operator configuration, not a new capture format. Files use the existing
//! aggregate snapshot writer's manifests/<digest>.jsonl and objects/<digest>
//! layout. Every configured capture is imported before any display filter runs.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::rights::vintage::{
    MAX_CONTENT_BYTES, MAX_MANIFEST_BYTES, MAX_TERMS_BYTES, SourceManifest,
};
use fdcare_core::time::DcInstant;
use fdcare_world::demand::DemandArchive;

use super::{CliEnv, store_read::ReadError};

const CONFIG_SCHEMA: &str = "fdcare.demand-read/1";
const MAX_CONFIG_BYTES: usize = 128 * 1024;
const MAX_CAPTURES: usize = 1024;
pub(super) const MAX_INPUT_BYTES: usize = 128 * 1024 * 1024;
const ZERO: Digest32 = Digest32::from_bytes([0; 32]);

/// One validated configuration owns the exact inputs used by dispatch and replay.
/// Keep operator paths and the original configuration out of logs and cursors.
pub(super) struct Configuration {
    profile: DemandReadProfile,
    pub(super) root: PathBuf,
    pub(super) archive: Digest32,
    pub(super) manifests: BTreeSet<Digest32>,
}

impl Configuration {
    pub(super) fn profile(&self) -> DemandReadProfile {
        self.profile
    }

    pub(super) fn require(self, expected: DemandReadProfile) -> Result<Self, ReadError> {
        if self.profile != expected {
            return Err(corrupt());
        }
        Ok(self)
    }
}

fn corrupt() -> ReadError {
    ReadError(251, "demand archive input is malformed, ambiguous, or changed".into())
}

fn missing() -> ReadError {
    ReadError(250, "a pinned demand archive input is unavailable".into())
}

fn absolute(raw: &str) -> Result<PathBuf, ReadError> {
    let path = PathBuf::from(raw);
    if !path.is_absolute()
        || path.components().any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
    {
        return Err(ReadError::usage("demand input paths must be absolute without traversal"));
    }
    Ok(path)
}

pub(super) fn metadata(path: &Path, directory: bool) -> Result<fs::Metadata, ReadError> {
    let parts: Vec<_> = path.components().collect();
    let mut prefix = PathBuf::new();
    let mut last = None;
    if !path.is_absolute() {
        return Err(corrupt());
    }
    for (index, part) in parts.iter().enumerate() {
        if !matches!(part, Component::RootDir | Component::Normal(_)) {
            return Err(corrupt());
        }
        prefix.push(part.as_os_str());
        let meta = fs::symlink_metadata(&prefix).map_err(|_| missing())?;
        let want_directory = directory || index + 1 != parts.len();
        if meta.file_type().is_symlink()
            || (want_directory && !meta.is_dir())
            || (!want_directory && !meta.is_file())
        {
            return Err(corrupt());
        }
        last = Some(meta);
    }
    last.ok_or_else(corrupt)
}

#[cfg(unix)]
fn same_file(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    first.dev() == second.dev() && first.ino() == second.ino()
}

#[cfg(not(unix))]
fn same_file(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    first.len() == second.len() && first.modified().ok() == second.modified().ok()
}

/// No write, create, lock or recovery is requested, including on refusal paths.
fn read_bounded(path: &Path, limit: usize) -> Result<Vec<u8>, ReadError> {
    let before = metadata(path, false)?;
    if before.len() > limit as u64 {
        return Err(corrupt());
    }
    let file = File::open(path).map_err(|_| missing())?;
    let opened = file.metadata().map_err(|_| corrupt())?;
    if !opened.is_file() || !same_file(&before, &opened) {
        return Err(corrupt());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|_| corrupt())?;
    let after = metadata(path, false)?;
    if bytes.len() > limit
        || bytes.len() as u64 != after.len()
        || before.len() != after.len()
        || before.modified().ok() != after.modified().ok()
        || !same_file(&opened, &after)
    {
        return Err(corrupt());
    }
    Ok(bytes)
}

// Reserve the remaining archive budget before allocating even the last object.
// Shared objects count on each verification, including native lineage bytes.
pub(super) fn read_counted(path: &Path, limit: usize, total: &mut usize) -> Result<Vec<u8>, ReadError> {
    let remaining = MAX_INPUT_BYTES.checked_sub(*total).ok_or_else(corrupt)?;
    let bytes = read_bounded(path, limit.min(remaining))?;
    *total = total.checked_add(bytes.len()).ok_or_else(corrupt)?;
    Ok(bytes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DemandReadProfile {
    Aggregate,
    NativeWonder,
    NativeStatCan,
}

pub(super) fn select(env: &CliEnv, world: &str) -> Result<Configuration, ReadError> {
    let raw = env.get("FDCARE_DEMAND_CONFIG").filter(|value| !value.is_empty())
        .ok_or_else(|| ReadError::usage("set FDCARE_DEMAND_CONFIG to a pinned demand archive configuration"))?;
    configuration(&read_bounded(&absolute(raw)?, MAX_CONFIG_BYTES)?, world)
}

fn digest(value: &str) -> Result<Digest32, ReadError> {
    let pin = Digest32::from_hex(value).map_err(|_| corrupt())?;
    if pin == ZERO || pin.to_hex() != value {
        return Err(corrupt());
    }
    Ok(pin)
}

pub(super) fn configuration(bytes: &[u8], world: &str) -> Result<Configuration, ReadError> {
    if bytes.is_empty() || bytes.len() > MAX_CONFIG_BYTES {
        return Err(corrupt());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| corrupt())?;
    let doc = parse_toml(text).map_err(|_| corrupt())?;
    let fields = ["schema", "world", "ingest_root", "archive_digest", "manifests"];
    if doc.root.len() != fields.len() || fields.iter().any(|field| !doc.root.contains_key(*field)) {
        return Err(corrupt());
    }
    let text = |key| doc.get(key).and_then(TomlValue::as_str).ok_or_else(corrupt);
    let profile = match text("schema")? {
        CONFIG_SCHEMA => DemandReadProfile::Aggregate,
        "fdcare.native-demand-read/1" => DemandReadProfile::NativeWonder,
        "fdcare.native-statcan-read/1" => DemandReadProfile::NativeStatCan,
        _ => return Err(corrupt()),
    };
    if text("world")? != world {
        return Err(ReadError(308, "demand archive configuration belongs to a different world".into()));
    }
    let root = absolute(text("ingest_root")?)?;
    let archive = digest(text("archive_digest")?)?;
    let values = doc.get("manifests").and_then(TomlValue::as_array).ok_or_else(corrupt)?;
    if values.is_empty() || values.len() > MAX_CAPTURES {
        return Err(corrupt());
    }
    let mut manifests = BTreeSet::new();
    for value in values {
        if !manifests.insert(digest(value.as_str().ok_or_else(corrupt)?)?) {
            return Err(corrupt());
        }
    }
    Ok(Configuration { profile, root, archive, manifests })
}

pub(super) fn load(config: Configuration, at: DcInstant) -> Result<DemandArchive, ReadError> {
    let config = config.require(DemandReadProfile::Aggregate)?;
    metadata(&config.root, true)?;
    let mut archive = DemandArchive::new();
    let mut input_bytes = 0_usize;
    for pin in config.manifests {
        let manifest = read_counted(
            &config.root.join("manifests").join(format!("{}.jsonl", pin.to_hex())),
            MAX_MANIFEST_BYTES,
            &mut input_bytes,
        )?;
        if Digest32::blake3(&manifest) != pin {
            return Err(ReadError(235, "pinned demand manifest bytes differ".into()));
        }
        let decoded = SourceManifest::decode_canonical(&manifest)
            .map_err(|error| ReadError(error.code(), "demand source manifest is invalid or unsupported".into()))?;
        if decoded.fetched > at {
            return Err(ReadError(251, "demand capture is later than the observation time".into()));
        }
        let objects = config.root.join("objects");
        let content = read_counted(&objects.join(decoded.content_digest.to_hex()), MAX_CONTENT_BYTES, &mut input_bytes)?;
        let terms = read_counted(&objects.join(decoded.terms_digest.to_hex()), MAX_TERMS_BYTES, &mut input_bytes)?;
        archive.import_aggregate(pin, &manifest, &content, &terms)
            .map_err(|error| ReadError(error.code(), error.to_string()))?;
    }
    if archive.replay_digest() != config.archive {
        return Err(ReadError(235, "demand archive differs from its independently pinned manifest set".into()));
    }
    Ok(archive)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(manifests: &str) -> String {
        format!("schema = \"{CONFIG_SCHEMA}\"\nworld = \"sim:W-demand\"\ningest_root = \"/operator/captures\"\narchive_digest = \"{}\"\nmanifests = [{manifests}]\n", Digest32::blake3(b"archive"))
    }

    #[test]
    fn config_requires_exact_fields_world_and_unique_nonzero_pins() {
        let pin = format!("\"{}\"", Digest32::blake3(b"capture"));
        assert!(configuration(config(&pin).as_bytes(), "sim:W-demand").is_ok());
        assert_eq!(configuration(config(&pin).as_bytes(), "sim:other").err().unwrap().0, 308);
        for bad in [config(""), config(&format!("{pin},{pin}")), config(&format!("\"{ZERO}\"")),
            format!("{}unknown = true\n", config(&pin)),
            config(&pin).replace("/operator/captures", "relative/captures")]
        {
            assert!(configuration(bad.as_bytes(), "sim:W-demand").is_err());
        }
        assert!(absolute("/operator/../captures").is_err());
    }

    #[test]
    fn all_profiles_share_the_manifest_and_configuration_bounds() {
        let pins: Vec<_> = (0..=MAX_CAPTURES)
            .map(|i| format!("\"{}\"", Digest32::blake3(&i.to_le_bytes())))
            .collect();
        for schema in [CONFIG_SCHEMA, "fdcare.native-demand-read/1", "fdcare.native-statcan-read/1"] {
            let document = |count: usize| config(&pins[..count].join(",")).replace(CONFIG_SCHEMA, schema);
            let full = document(MAX_CAPTURES);
            let selected = configuration(full.as_bytes(), "sim:W-demand").unwrap();
            assert_eq!(selected.manifests.len(), MAX_CAPTURES);
            assert_eq!(configuration(full.as_bytes(), "sim:other").err().unwrap().0, 308);
            for invalid in [
                document(0),
                document(MAX_CAPTURES + 1),
                full.replace(&pins[1], &pins[0]),
                full.replace(&pins[0], &format!("\"{ZERO}\"")),
                format!("{full}#{}", "x".repeat(MAX_CONFIG_BYTES)),
            ] {
                assert_eq!(configuration(invalid.as_bytes(), "sim:W-demand").err().unwrap().0, 251);
            }
        }
    }
}
