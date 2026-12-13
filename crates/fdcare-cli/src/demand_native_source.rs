//! Read-only replay of an independently pinned set of native WONDER captures.
//!
//! The existing native ingest layout retains a source manifest, its canonical
//! five-input lineage, and the original TSV, sidecar, county catalog, terms and
//! source registry. Loading them does not initialize or recover an ingest store,
//! manufacture a crossing, or attest to captures outside the configured set.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fdcare_core::ids::Digest32;
use fdcare_core::rights::native_wonder::{
    MAX_COUNTY_BYTES, MAX_EXPORT_BYTES, MAX_SIDECAR_BYTES, MAX_TERMS_BYTES,
};
use fdcare_core::rights::source_manifest::{ManifestVersion, SourceManifest};
use fdcare_core::rights::{InputRole, LineageNode, OdblClass};
use fdcare_core::time::DcInstant;
use fdcare_world::demand::{NativeWonderArchive, NativeWonderInput};

use super::demand_source::{self, Configuration, DemandReadProfile, read_counted};
use super::store_read::ReadError;

const MAX_MANIFEST_BYTES: usize = 16 * 1024;
const MAX_LINEAGE_BYTES: usize = 512;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const INPUT_LIMITS: [usize; 5] = [
    MAX_EXPORT_BYTES,
    MAX_SIDECAR_BYTES,
    MAX_COUNTY_BYTES,
    MAX_TERMS_BYTES,
    MAX_REGISTRY_BYTES,
];
const ZERO: Digest32 = Digest32::from_bytes([0; 32]);
// Admission is supplied by this binary's reviewed registry, never by a path or
// bytes in the operator read configuration. The retained registry is a separate
// authenticated capture input and must agree on the admitted source identity.
const ADMISSION_SOURCES: &[u8] = include_bytes!("../../../registries/sources.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NativeCaptureInputs {
    pub(super) lineage: Digest32,
    /// Exact producer order: TSV, sidecar, county catalog, terms, source registry.
    pub(super) inputs: [Digest32; 5],
}

pub(super) struct LoadedNativeArchive {
    pub(super) archive: NativeWonderArchive,
    pub(super) captures: BTreeMap<Digest32, NativeCaptureInputs>,
    pub(super) admission_registry: Digest32,
    /// Authenticated capture bytes plus the compiled admission registry. Shared
    /// objects are counted each time they are checked for a configured capture.
    pub(super) verified_bytes: usize,
}

fn corrupt() -> ReadError {
    ReadError(251, "native demand archive input is malformed, ambiguous, or changed".into())
}

fn cas_path(root: &Path, pin: Digest32) -> PathBuf {
    let hex = pin.to_hex();
    root.join("cas").join("blake3").join(&hex[..2]).join(hex)
}

fn read_cas(
    root: &Path,
    pin: Digest32,
    limit: usize,
    total: &mut usize,
) -> Result<Vec<u8>, ReadError> {
    let bytes = read_counted(&cas_path(root, pin), limit, total)?;
    if Digest32::blake3(&bytes) != pin {
        return Err(ReadError(235, "pinned native demand CAS bytes differ".into()));
    }
    Ok(bytes)
}

fn lineage_inputs(bytes: &[u8], data: Digest32) -> Result<[Digest32; 5], ReadError> {
    let node = LineageNode::decode_canonical(bytes).map_err(|_| corrupt())?;
    let roles = [
        InputRole::ValueSource,
        InputRole::Selection,
        InputRole::Selection,
        InputRole::Selection,
        InputRole::Selection,
    ];
    if node.inputs.len() != roles.len()
        || node.transform != Digest32::blake3(b"fdcare:wonder-native-capture:v1\0")
        || node.odbl != OdblClass::NotDerived
        || node.to_canonical_bytes().as_slice() != bytes
        || node.inputs.iter().zip(roles).any(|((pin, role), expected)| *pin == ZERO || *role != expected)
    {
        return Err(corrupt());
    }
    let pins = std::array::from_fn(|index| node.inputs[index].0);
    if pins[0] != data {
        return Err(corrupt());
    }
    Ok(pins)
}

pub(super) fn load(config: Configuration, at: DcInstant) -> Result<LoadedNativeArchive, ReadError> {
    let config = config.require(DemandReadProfile::NativeWonder)?;
    demand_source::metadata(&config.root, true)?;
    let mut archive = NativeWonderArchive::new(ADMISSION_SOURCES)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    let mut verified_bytes = ADMISSION_SOURCES.len();
    let mut captures = BTreeMap::new();
    // No source, vintage, geography or display filtering is permitted here.
    // Even a capture omitted from the rendered page must validate in full.
    for pin in config.manifests {
        let manifest = read_counted(
            &config.root.join("manifests").join("1.02").join(format!("{}.jsonl", pin.to_hex())),
            MAX_MANIFEST_BYTES,
            &mut verified_bytes,
        )?;
        if Digest32::blake3(&manifest) != pin {
            return Err(ReadError(235, "pinned native demand manifest bytes differ".into()));
        }
        let text = std::str::from_utf8(&manifest).map_err(|_| corrupt())?;
        let captured = SourceManifest::from_json_line(text)
            .map_err(|error| ReadError(error.code_num, "native demand source manifest is invalid or unsupported".into()))?;
        if captured.wire_version != ManifestVersion::V2
            || format!("{}\n", captured.to_canonical_json()).as_bytes() != manifest.as_slice()
        {
            return Err(corrupt());
        }
        if captured.fetched > at {
            return Err(ReadError(251, "native demand capture is later than the observation time".into()));
        }
        let lineage = captured.rights.lineage;
        let node = read_cas(&config.root, lineage, MAX_LINEAGE_BYTES, &mut verified_bytes)?;
        let inputs = lineage_inputs(&node, captured.cas_blake3)?;
        let mut originals = Vec::with_capacity(inputs.len());
        for (input, limit) in inputs.into_iter().zip(INPUT_LIMITS) {
            originals.push(read_cas(&config.root, input, limit, &mut verified_bytes)?);
        }
        archive.import(pin, NativeWonderInput {
            manifest: &manifest,
            data: &originals[0],
            metadata: &originals[1],
            counties: &originals[2],
            terms: &originals[3],
            source_registry: &originals[4],
        }).map_err(|error| ReadError(error.code(), error.to_string()))?;
        captures.insert(pin, NativeCaptureInputs { lineage, inputs });
    }
    if archive.replay_digest() != config.archive {
        return Err(ReadError(235, "native demand archive differs from its independently pinned manifest set".into()));
    }
    Ok(LoadedNativeArchive {
        archive,
        captures,
        admission_registry: Digest32::blake3(ADMISSION_SOURCES),
        verified_bytes,
    })
}

#[cfg(test)]
mod tests;
