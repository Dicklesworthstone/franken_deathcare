//! Read-only native StatCan replay from the existing ingest capture layout.
//! All original CSV, WDS metadata, terms and source-registry inputs authenticate
//! before display filters, and the reviewed binary supplies source admission.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::rights::native_statcan::{MAX_CSV_BYTES, MAX_METADATA_BYTES};
use fdcare_core::rights::source_manifest::{ManifestVersion, SourceManifest};
use fdcare_core::rights::{InputRole, LineageNode, OdblClass};
use fdcare_core::time::DcInstant;
use fdcare_world::demand::{NativeStatCanArchive, NativeStatCanInput};

use super::{CliEnv, demand_source, store_read::ReadError};

const CONFIG_SCHEMA: &str = "fdcare.native-statcan-read/1";
const MAX_MANIFEST_BYTES: usize = 16 * 1024;
const MAX_LINEAGE_BYTES: usize = 256;
const MAX_TERMS_BYTES: usize = 1024 * 1024;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_CAPTURES: usize = 1024;
const MAX_INPUT_BYTES: usize = 128 * 1024 * 1024;
const INPUT_LIMITS: [usize; 4] = [MAX_CSV_BYTES, MAX_METADATA_BYTES, MAX_TERMS_BYTES, MAX_REGISTRY_BYTES];
const ZERO: Digest32 = Digest32::from_bytes([0; 32]);
const ADMISSION_SOURCES: &[u8] = include_bytes!("../../../registries/sources.toml");

struct Configuration {
    root: PathBuf,
    archive: Digest32,
    manifests: BTreeSet<Digest32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StatCanCaptureInputs {
    pub(super) lineage: Digest32,
    /// Original producer order: CSV, WDS metadata, terms, source registry.
    pub(super) inputs: [Digest32; 4],
}

pub(super) struct LoadedStatCanArchive {
    pub(super) archive: NativeStatCanArchive,
    pub(super) captures: BTreeMap<Digest32, StatCanCaptureInputs>,
    pub(super) admission_registry: Digest32,
    pub(super) verified_bytes: usize,
}

fn corrupt() -> ReadError {
    ReadError(251, "native StatCan archive input is malformed, ambiguous, or changed".into())
}

fn digest(value: &str) -> Result<Digest32, ReadError> {
    let pin = Digest32::from_hex(value).map_err(|_| corrupt())?;
    if pin == ZERO || pin.to_hex() != value { return Err(corrupt()); }
    Ok(pin)
}

fn configuration(bytes: &[u8], world: &str) -> Result<Configuration, ReadError> {
    let text = std::str::from_utf8(bytes).map_err(|_| corrupt())?;
    let doc = parse_toml(text).map_err(|_| corrupt())?;
    let fields = ["schema", "world", "ingest_root", "archive_digest", "manifests"];
    if doc.root.len() != fields.len() || fields.iter().any(|field| !doc.root.contains_key(*field)) {
        return Err(corrupt());
    }
    let text = |key| doc.get(key).and_then(TomlValue::as_str).ok_or_else(corrupt);
    if text("schema")? != CONFIG_SCHEMA { return Err(corrupt()); }
    if text("world")? != world {
        return Err(ReadError(308, "native StatCan archive configuration belongs to a different world".into()));
    }
    let root = demand_source::absolute(text("ingest_root")?)?;
    let archive = digest(text("archive_digest")?)?;
    let values = doc.get("manifests").and_then(TomlValue::as_array).ok_or_else(corrupt)?;
    if values.is_empty() || values.len() > MAX_CAPTURES { return Err(corrupt()); }
    let mut manifests = BTreeSet::new();
    for value in values {
        if !manifests.insert(digest(value.as_str().ok_or_else(corrupt)?)?) { return Err(corrupt()); }
    }
    Ok(Configuration { root, archive, manifests })
}

fn read_counted(path: &Path, limit: usize, total: &mut usize) -> Result<Vec<u8>, ReadError> {
    let remaining = MAX_INPUT_BYTES.checked_sub(*total).ok_or_else(corrupt)?;
    let bytes = demand_source::read_bounded(path, limit.min(remaining))?;
    *total = total.checked_add(bytes.len()).ok_or_else(corrupt)?;
    Ok(bytes)
}

fn read_cas(root: &Path, pin: Digest32, limit: usize, total: &mut usize) -> Result<Vec<u8>, ReadError> {
    let hex = pin.to_hex();
    let path = root.join("cas").join("blake3").join(&hex[..2]).join(hex);
    let bytes = read_counted(&path, limit, total)?;
    if Digest32::blake3(&bytes) != pin {
        return Err(ReadError(235, "pinned native StatCan CAS bytes differ".into()));
    }
    Ok(bytes)
}

fn lineage_inputs(bytes: &[u8], data: Digest32) -> Result<[Digest32; 4], ReadError> {
    let node = LineageNode::decode_canonical(bytes).map_err(|_| corrupt())?;
    let roles = [InputRole::ValueSource, InputRole::Selection, InputRole::Selection, InputRole::Selection];
    if node.inputs.len() != roles.len()
        || node.transform != Digest32::blake3(b"fdcare:statcan-native-capture:v1\0")
        || node.odbl != OdblClass::NotDerived
        || node.to_canonical_bytes().as_slice() != bytes
        || node.inputs.iter().zip(roles).any(|((pin, role), expected)| *pin == ZERO || *role != expected)
    {
        return Err(corrupt());
    }
    let pins = std::array::from_fn(|index| node.inputs[index].0);
    if pins[0] != data { return Err(corrupt()); }
    Ok(pins)
}

pub(super) fn load(env: &CliEnv, world: &str, at: DcInstant) -> Result<LoadedStatCanArchive, ReadError> {
    let config = configuration(&demand_source::configuration_bytes(env)?, world)?;
    demand_source::metadata(&config.root, true)?;
    let mut archive = NativeStatCanArchive::new(ADMISSION_SOURCES)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut verified_bytes = ADMISSION_SOURCES.len();
    let mut captures = BTreeMap::new();
    for pin in config.manifests {
        let manifest = read_counted(
            &config.root.join("manifests").join("1.22").join(format!("{}.jsonl", pin.to_hex())),
            MAX_MANIFEST_BYTES, &mut verified_bytes,
        )?;
        if Digest32::blake3(&manifest) != pin {
            return Err(ReadError(235, "pinned native StatCan manifest bytes differ".into()));
        }
        let text = std::str::from_utf8(&manifest).map_err(|_| corrupt())?;
        let captured = SourceManifest::from_json_line(text)
            .map_err(|error| ReadError(error.code_num, "native StatCan source manifest is invalid or unsupported".into()))?;
        if captured.wire_version != ManifestVersion::V2
            || format!("{}\n", captured.to_canonical_json()).as_bytes() != manifest.as_slice()
        {
            return Err(corrupt());
        }
        if captured.fetched > at {
            return Err(ReadError(251, "native StatCan capture is later than the observation time".into()));
        }
        let lineage = captured.rights.lineage;
        let node = read_cas(&config.root, lineage, MAX_LINEAGE_BYTES, &mut verified_bytes)?;
        let inputs = lineage_inputs(&node, captured.cas_blake3)?;
        let mut originals = Vec::with_capacity(inputs.len());
        for (input, limit) in inputs.into_iter().zip(INPUT_LIMITS) {
            originals.push(read_cas(&config.root, input, limit, &mut verified_bytes)?);
        }
        archive.import(pin, NativeStatCanInput {
            manifest: &manifest, data: &originals[0], metadata: &originals[1],
            terms: &originals[2], source_registry: &originals[3],
        }).map_err(|error| ReadError(error.code(), error.to_string()))?;
        captures.insert(pin, StatCanCaptureInputs { lineage, inputs });
    }
    if archive.replay_digest() != config.archive {
        return Err(ReadError(235, "native StatCan archive differs from its independently pinned manifest set".into()));
    }
    Ok(LoadedStatCanArchive { archive, captures,
        admission_registry: Digest32::blake3(ADMISSION_SOURCES), verified_bytes })
}
