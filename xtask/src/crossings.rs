//! `xtask check-crossings` (plan §29.4, `INV-SUB-1`): open, as main, everything ingest handed over.
//!
//! Three kinds cross at M0: source snapshots (`FMT-VINTAGE-1`, alone or sealed under `FMT-CROSS-1`),
//! `AssetbaseCore` and `AssetbaseOdbl`. Each is opened with `fdcare-core`'s readers against the
//! producer of the active airlock row. No file name, label or digest found in a file is believed:
//! digests are taken again from the bytes, and `registries/sources.toml` says which sources are
//! admitted and how wide a lane each may have. An atlas is accepted only with the snapshots it was
//! built from and the lineage node (`FMT-LINEAGE-1`) its contract names.
//!
//! Any other file in an atlas store refuses 517, the kinds of later milestones included. What the
//! operator commands store without a producer (a WONDER or StatCan capture) is checked only where an
//! atlas names it as a source.

#![forbid(unsafe_code)]

pub mod bench;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::registry::{Milestone, SourceRow, load_sources, parse_toml};
use fdcare_core::rights::assetbase::{
    ArtifactProvenance, AssetbaseCatalog, AssetbaseCore, AssetbaseError, AssetbaseOdbl,
    CatalogSource, MAX_CONTENT_BYTES,
};
use fdcare_core::rights::source_manifest::SourceManifest;
use fdcare_core::rights::{CrossingContract, LicenceLane, LineageNode, OdblClass};

use crate::airlock_artifact::{
    ArtifactFailure, MAX_CAS_BLOB_BYTES, MAX_CROSSING_BYTES, MAX_MANIFEST_BYTES,
    MAX_REGISTRY_BYTES, absolute, crossing_inputs, load_ingest_row, metadata, read_input,
    verify_closure_receipt_for_row,
};
use crate::e2e::log::{JsonValue, parse_json};
use crate::formats::validate_text_format_payload;

const USAGE: &str = "Usage: xtask check-crossings --store DIR [--crossing FILE] [--atlas DIR --catalog FILE [--catalog FILE]...] [--closure-receipt FILE] [--json]\n";
const CORE: &str = "core";
const ODBL: &str = "odbl";
const CORE_LINEAGE: &str = "core/lineage";
const ODBL_LINEAGE: &str = "odbl/lineage";
/// The folders of an atlas store, and the one kind of file each holds.
const FOLDERS: [(&str, &str); 6] = [
    ("core/csv", "csv"),
    ("core/manifests", "json"),
    ("odbl/jsonl", "jsonl"),
    ("odbl/manifests", "json"),
    (CORE_LINEAGE, "bin"),
    (ODBL_LINEAGE, "bin"),
];
/// Where the writer stages a file before it has its name. Main never reads there.
const STAGING: &str = ".pending";
const MAX_FILES: usize = 100_000;
const MAX_LIST_BYTES: u64 = 8 << 20;

/// What to open. Nothing is discovered: an atlas is opened with the source lists named for it.
#[derive(Clone, Debug, Default)]
pub struct Request {
    pub store: PathBuf,
    pub crossing: Option<PathBuf>,
    pub atlas: Option<PathBuf>,
    pub catalogs: Vec<PathBuf>,
}

/// The first thing that did not hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: u16,
    item: String,
    detail: String,
}

fn refuse(code: u16, item: impl fmt::Display, detail: impl Into<String>) -> Refusal {
    Refusal {
        code,
        item: item.to_string(),
        detail: detail.into(),
    }
}

impl From<ArtifactFailure> for Refusal {
    fn from(failure: ArtifactFailure) -> Self {
        let code = failure
            .code
            .rsplit('-')
            .next()
            .and_then(|code| code.parse().ok())
            .unwrap_or(251);
        refuse(code, failure.stage, failure.detail)
    }
}

impl From<AssetbaseError> for Refusal {
    fn from(error: AssetbaseError) -> Self {
        of(CORE, error)
    }
}

/// One opened atlas artifact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub digest: Digest32,
    /// The core an OpenStreetMap layer joins.
    pub core: Option<Digest32>,
    pub rows: usize,
    pub sources: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    pub cores: Vec<Artifact>,
    pub odbl: Vec<Artifact>,
    /// Intact content and lineage nodes that no published manifest names: an interrupted write,
    /// finished by a retry.
    pub unreferenced: usize,
    pub unfinished: usize,
}

/// `(snapshots, of which the source delivered none)` of a sealed crossing.
pub type Snapshots = (usize, usize);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub snapshots: Option<Snapshots>,
    pub atlas: Option<Atlas>,
}

/// What the reader knows without asking the files.
struct Reader<'a> {
    producer: Digest32,
    sources: &'a [SourceRow],
    store: PathBuf,
}

impl Reader<'_> {
    /// The source is admitted to the lane it names, and the store holds the bytes it pins.
    fn snapshot(&self, manifest: &SourceManifest) -> Result<(), Refusal> {
        let id = &manifest.source_id;
        let row = self
            .sources
            .iter()
            .find(|row| row.id == *id)
            .ok_or_else(|| refuse(250, id, "the source registry does not list it"))?;
        if row.disposition != "Admitted" || manifest.rights.disposition.is_excluded() {
            return Err(refuse(257, id, "an excluded source may not cross"));
        }
        // A label narrower than the tier is no harm; a wider one is.
        let share_alike = row.tier == "T1-SA";
        let held = match manifest.lane {
            LicenceLane::CoreT0T1 => matches!(row.tier.as_str(), "T0" | "T1"),
            lane => share_alike == (lane == LicenceLane::OdblT1Sa),
        };
        if !held {
            return Err(refuse(
                if share_alike { 253 } else { 265 },
                id,
                format!(
                    "its tier is {}, the snapshot is labelled {}",
                    row.tier,
                    manifest.lane.as_str()
                ),
            ));
        }
        if manifest.capture_status.is_missing() {
            return Ok(());
        }
        let digest = manifest.canonical_digest().to_hex();
        let kept = self.stored(
            id,
            &format!("manifests/{id}/{digest}.jsonl"),
            MAX_MANIFEST_BYTES as u64,
        )?;
        if kept != format!("{}\n", manifest.to_canonical_json()).as_bytes() {
            return Err(refuse(251, id, "the stored manifest has changed"));
        }
        let content = manifest.cas_blake3.to_hex();
        let bytes = self.stored(
            id,
            &format!("cas/blake3/{}/{content}", &content[..2]),
            MAX_CAS_BLOB_BYTES,
        )?;
        if Digest32::blake3(&bytes) != manifest.cas_blake3
            || Sha256::digest(&bytes) != manifest.content_sha256
        {
            return Err(refuse(251, id, "the stored bytes have changed"));
        }
        Ok(())
    }

    fn stored(&self, source: &str, relative: &str, limit: u64) -> Result<Vec<u8>, Refusal> {
        let path = self.store.join(relative);
        if fs::symlink_metadata(&path).is_err() {
            return Err(refuse(250, source, format!("the store has no {relative}")));
        }
        Ok(read_input(&path, limit, "store")?)
    }

    fn crossing(&self, path: &Path) -> Result<Snapshots, Refusal> {
        let bytes = read_input(&absolute(path)?, MAX_CROSSING_BYTES, "crossing")?;
        let crossing = crossing_inputs(&bytes, &self.producer.to_hex())?;
        std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|text| validate_text_format_payload("FMT-CROSS-1", text, false))
            .map_err(|e| refuse(251, "crossing", e))?;
        let mut seen = BTreeSet::new();
        for manifest in &crossing.manifests {
            if !seen.insert(manifest.canonical_digest()) {
                return Err(refuse(
                    251,
                    &manifest.source_id,
                    "one snapshot stands twice",
                ));
            }
            self.snapshot(manifest)?;
        }
        Ok((crossing.manifests.len(), crossing.missing_lanes))
    }

    /// A catalog from the lines `FDCARE_ATLAS_SOURCES` holds, each checked against the store.
    fn catalog(&self, path: &Path) -> Result<AssetbaseCatalog, Refusal> {
        let bytes = read_input(&absolute(path)?, MAX_LIST_BYTES, "catalog")?;
        let malformed = || refuse(251, "catalog", "it must hold canonical FMT-VINTAGE-1 lines");
        let text = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| text.strip_suffix('\n'))
            .ok_or_else(malformed)?;
        let mut sources = Vec::new();
        for line in text.split('\n') {
            let manifest = SourceManifest::from_json_line(line)
                .ok()
                .filter(|manifest| manifest.to_canonical_json() == line)
                .ok_or_else(malformed)?;
            if manifest.capture_status.is_missing() {
                return Err(refuse(250, &manifest.source_id, "nothing was captured"));
            }
            self.snapshot(&manifest)?;
            sources.push(
                CatalogSource::from_snapshot(&manifest).map_err(|e| of(&manifest.source_id, e))?,
            );
        }
        AssetbaseCatalog::new(sources).map_err(|e| of("catalog", e))
    }

    fn atlas(&self, root: &Path, lists: &[PathBuf]) -> Result<Atlas, Refusal> {
        let root = absolute(root)?;
        metadata(&root, true, "atlas")?;
        let mut files = list(&root)?;
        let mut catalogs = BTreeMap::new();
        for path in lists {
            let catalog = self.catalog(path)?;
            catalogs.insert(catalog.digest(), catalog);
        }
        let mut atlas = Atlas::default();
        let mut cores = BTreeMap::new();
        let mut nodes = BTreeSet::new();
        let parts = files.artifacts(CORE, "csv", &catalogs)?;
        for part in &parts {
            // A vintage in parts is a core that lists others of this store.
            let core = AssetbaseCore::open_with(part.digest, part.catalog, |digest| {
                parts
                    .iter()
                    .find(|part| part.digest == digest)
                    .map(|part| (part.manifest.clone(), part.rows.clone()))
                    .ok_or_else(|| refuse(250, CORE, format!("its part {digest} is not here")))
            })
            .map_err(|refusal| Refusal {
                item: part.digest.to_string(),
                ..refusal
            })?;
            // `fdcare atlas` reads no core whose source list names OpenStreetMap, used or not.
            if part
                .catalog
                .sources()
                .values()
                .any(|source| source.lineage.odbl != OdblClass::NotDerived)
            {
                return Err(refuse(
                    253,
                    part.digest,
                    "the source list of this core names an OpenStreetMap source",
                ));
            }
            self.wrote(part.digest, core.contract())?;
            nodes.insert(files.recorded(part.digest, core.provenance())?);
            atlas.cores.push(Artifact {
                digest: part.digest,
                core: None,
                rows: core.sites().len(),
                sources: part.catalog.sources().len(),
            });
            cores.insert(part.digest, core);
        }
        for part in files.artifacts(ODBL, "jsonl", &catalogs)? {
            let joined = part.pin("core_blake3")?;
            let core = cores
                .get(&joined)
                .ok_or_else(|| refuse(250, part.digest, "the core it joins is not here"))?;
            let layer =
                AssetbaseOdbl::open(&part.manifest, part.digest, &part.rows, part.catalog, core)
                    .map_err(|e| of(part.digest, e))?;
            self.wrote(part.digest, layer.contract())?;
            nodes.insert(files.recorded(part.digest, layer.provenance())?);
            atlas.odbl.push(Artifact {
                digest: part.digest,
                core: Some(joined),
                rows: layer.by_site().len(),
                sources: part.catalog.sources().len(),
            });
        }
        // Two artifacts of the same rows name one node, so it is struck off only here.
        files.found.retain(|key, _| !nodes.contains(key));
        for ((_, digest), path) in &files.found {
            if Digest32::blake3(&read_input(path, MAX_CONTENT_BYTES as u64, "atlas")?) != *digest {
                return Err(refuse(
                    235,
                    digest,
                    "a file that no manifest names has changed",
                ));
            }
        }
        atlas.unreferenced = files.found.len();
        atlas.unfinished = files.unfinished;
        Ok(atlas)
    }

    fn wrote(&self, artifact: Digest32, contract: &CrossingContract) -> Result<(), Refusal> {
        if contract.producer == self.producer {
            Ok(())
        } else {
            Err(refuse(
                514,
                artifact,
                format!(
                    "the admitted build did not write it; {} did",
                    contract.producer
                ),
            ))
        }
    }
}

fn of(item: impl fmt::Display, error: AssetbaseError) -> Refusal {
    refuse(error.code(), item, error.to_string())
}

/// A manifest and the content it names, not yet opened.
struct Part<'a> {
    digest: Digest32,
    manifest: Vec<u8>,
    rows: Vec<u8>,
    catalog: &'a AssetbaseCatalog,
}

impl Part<'_> {
    fn pin(&self, name: &str) -> Result<Digest32, Refusal> {
        pin(self.digest, &self.manifest, name)
    }
}

/// A digest a manifest states. It only says where to look; the reader decides whether it holds.
fn pin(artifact: Digest32, manifest: &[u8], name: &str) -> Result<Digest32, Refusal> {
    std::str::from_utf8(manifest)
        .ok()
        .and_then(|text| parse_json(text.trim_end()).ok())
        .and_then(|value| Digest32::from_hex(value.as_object()?.get(name)?.as_str()?).ok())
        .ok_or_else(|| refuse(251, artifact, format!("the manifest states no {name}")))
}

#[derive(Debug, Default)]
struct Files {
    found: BTreeMap<(&'static str, Digest32), PathBuf>,
    unfinished: usize,
}

impl Files {
    /// Take every manifest of a lane, with its content, out of the listing.
    fn artifacts<'a>(
        &mut self,
        lane: &str,
        content: &str,
        catalogs: &'a BTreeMap<Digest32, AssetbaseCatalog>,
    ) -> Result<Vec<Part<'a>>, Refusal> {
        let folder = |kind: &str| {
            let path = format!("{lane}/{kind}");
            FOLDERS
                .iter()
                .find(|(folder, _)| *folder == path)
                .map_or("", |(folder, _)| *folder)
        };
        let (manifests, contents) = (folder("manifests"), folder(content));
        let digests: Vec<Digest32> = self
            .found
            .keys()
            .filter(|(kind, _)| *kind == manifests)
            .map(|(_, digest)| *digest)
            .collect();
        let mut named = BTreeSet::new();
        let mut parts = Vec::new();
        for digest in digests {
            let path = self.found.remove(&(manifests, digest)).unwrap_or_default();
            let manifest = read_input(&path, MAX_MANIFEST_BYTES as u64, "atlas")?;
            if Digest32::blake3(&manifest) != digest {
                return Err(refuse(235, digest, "the manifest has changed"));
            }
            let catalog = catalogs
                .get(&pin(digest, &manifest, "catalog_blake3")?)
                .ok_or_else(|| refuse(250, digest, "no --catalog lists the sources it names"))?;
            let rows = pin(digest, &manifest, "content_blake3")?;
            let path = self
                .found
                .get(&(contents, rows))
                .ok_or_else(|| refuse(250, digest, "its content is not here"))?;
            named.insert(rows);
            parts.push(Part {
                digest,
                rows: read_input(path, MAX_CONTENT_BYTES as u64, "atlas")?,
                manifest,
                catalog,
            });
        }
        for rows in named {
            self.found.remove(&(contents, rows));
        }
        Ok(parts)
    }

    /// Where the lineage node of an opened artifact stands, once it proves to be the artifact's own.
    fn recorded(
        &self,
        artifact: Digest32,
        provenance: &ArtifactProvenance,
    ) -> Result<(&'static str, Digest32), Refusal> {
        let folder = if provenance.lane() == LicenceLane::OdblT1Sa {
            ODBL_LINEAGE
        } else {
            CORE_LINEAGE
        };
        let key = (folder, provenance.lineage().digest());
        let node = match self.found.get(&key) {
            None => None,
            Some(path) => {
                let bytes = read_input(path, MAX_MANIFEST_BYTES as u64, "atlas")?;
                if Digest32::blake3(&bytes) != key.1 {
                    return Err(refuse(235, artifact, "its lineage node has changed"));
                }
                let node = LineageNode::decode_canonical(&bytes);
                Some(node.map_err(|_| refuse(251, artifact, "its lineage node is malformed"))?)
            }
        };
        provenance
            .check_recorded(node.as_ref())
            .map_err(|refusal| refuse(refusal.code_u16(), artifact, refusal.detail))?;
        Ok(key)
    }
}

/// Every file of an atlas store. One that is not a listed kind, or not a plain file, refuses 517.
fn list(root: &Path) -> Result<Files, Refusal> {
    let mut files = Files::default();
    let mut pending = vec![PathBuf::new()];
    while let Some(dir) = pending.pop() {
        let unreadable = |e: std::io::Error| refuse(251, dir.display(), e.to_string());
        for entry in fs::read_dir(root.join(&dir)).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let path = dir.join(entry.file_name());
            let unlisted = || refuse(517, path.display(), "nothing that crosses is kept here");
            let text = path.to_str().ok_or_else(unlisted)?;
            let kind = entry.file_type().map_err(unreadable)?;
            if kind.is_dir() {
                let known = FOLDERS.iter().any(|(folder, _)| {
                    Path::new(folder).starts_with(&path) || format!("{folder}/{STAGING}") == text
                });
                if !known {
                    return Err(unlisted());
                }
                pending.push(path);
                continue;
            }
            let (folder, name) = text.rsplit_once('/').ok_or_else(unlisted)?;
            if !kind.is_file() {
                return Err(unlisted());
            }
            if folder.ends_with(STAGING) {
                files.unfinished += 1;
                continue;
            }
            let found = FOLDERS
                .iter()
                .find(|(known, _)| *known == folder)
                .and_then(|(known, extension)| {
                    let hex = name.strip_suffix(extension)?.strip_suffix('.')?;
                    let digest = Digest32::from_hex(hex).ok()?;
                    (digest.to_hex() == hex).then_some((*known, digest))
                })
                .ok_or_else(unlisted)?;
            if files.found.len() == MAX_FILES {
                return Err(refuse(251, "atlas", "it holds too many files"));
            }
            files.found.insert(found, root.join(&path));
        }
    }
    Ok(files)
}

/// Open everything the request names, as main would, with a producer and a source registry that do
/// not come from it.
pub fn open(
    request: &Request,
    producer: Digest32,
    sources: &[SourceRow],
) -> Result<Opened, Refusal> {
    let store = absolute(&request.store)?;
    metadata(&store, true, "store")?;
    let reader = Reader {
        producer,
        sources,
        store,
    };
    Ok(Opened {
        snapshots: request
            .crossing
            .as_deref()
            .map(|path| reader.crossing(path))
            .transpose()?,
        atlas: request
            .atlas
            .as_deref()
            .map(|root| reader.atlas(root, &request.catalogs))
            .transpose()?,
    })
}

pub(crate) fn registered_sources(repo_root: &Path) -> Result<Vec<SourceRow>, Refusal> {
    let path = absolute(&repo_root.join("registries/sources.toml"))?;
    let bytes = read_input(&path, MAX_REGISTRY_BYTES, "sources")?;
    std::str::from_utf8(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|text| parse_toml(text).map_err(|e| e.to_string()))
        .and_then(|doc| load_sources(&doc, Milestone::M0).map_err(|e| e.to_string()))
        .map_err(|e| refuse(251, "sources", e))
}

fn object(fields: impl IntoIterator<Item = (&'static str, JsonValue)>) -> JsonValue {
    JsonValue::Object(
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

fn count(n: usize) -> JsonValue {
    JsonValue::Int(n as i128)
}

fn artifacts(items: &[Artifact]) -> JsonValue {
    JsonValue::Array(
        items
            .iter()
            .map(|item| {
                object([
                    (
                        "core",
                        item.core
                            .map_or(JsonValue::Null, |core| JsonValue::str(core.to_hex())),
                    ),
                    ("digest", JsonValue::str(item.digest.to_hex())),
                    ("rows", count(item.rows)),
                    ("sources", count(item.sources)),
                ])
            })
            .collect(),
    )
}

fn answer(producer: &str, receipt: Option<String>, opened: &Opened) -> JsonValue {
    object([
        ("command", JsonValue::str("check-crossings")),
        ("ok", JsonValue::Bool(true)),
        ("producer", JsonValue::str(producer)),
        (
            "closure_receipt",
            receipt.map_or(JsonValue::Null, JsonValue::str),
        ),
        (
            "snapshots",
            opened.snapshots.map_or(JsonValue::Null, |(rows, missing)| {
                object([("missing", count(missing)), ("rows", count(rows))])
            }),
        ),
        (
            "atlas",
            opened.atlas.as_ref().map_or(JsonValue::Null, |atlas| {
                object([
                    ("cores", artifacts(&atlas.cores)),
                    ("odbl", artifacts(&atlas.odbl)),
                    ("unfinished", count(atlas.unfinished)),
                    ("unreferenced", count(atlas.unreferenced)),
                ])
            }),
        ),
    ])
}

/// Exit, stdout and stderr of a refusal, worded as the registry has it.
pub(crate) fn refused(refusal: &Refusal, json: bool) -> (i32, String, String) {
    let entry = RefusalCatalog::embedded_m0().get_active(refusal.code);
    let (name, fix) = entry.map_or(("", ""), |entry| {
        (entry.name.as_str(), entry.fix_hint.as_str())
    });
    let exit = RefusalCatalog::embedded_m0()
        .exit_for_code(refusal.code)
        .map_or(8, |exit| exit.as_i32());
    let code = format!("FDCARE-REF-{:03}", refusal.code);
    let Refusal { item, detail, .. } = refusal;
    if json {
        let body = object([
            ("command", JsonValue::str("check-crossings")),
            ("detail", JsonValue::str(detail)),
            ("exit_code", JsonValue::Int(i128::from(exit))),
            ("item", JsonValue::str(item)),
            ("ok", JsonValue::Bool(false)),
            ("refusal_code", JsonValue::str(code)),
            ("refusal_fix", JsonValue::str(fix)),
            ("refusal_name", JsonValue::str(name)),
        ]);
        (
            exit,
            format!("{}\n", body.to_canonical_json()),
            String::new(),
        )
    } else {
        (
            exit,
            String::new(),
            format!("{code} {name}: {item}: {detail} [fix: {fix}]\n"),
        )
    }
}

fn parse(args: &[String]) -> Option<(Request, Option<PathBuf>, bool)> {
    let mut request = Request::default();
    let mut store = None;
    let mut receipt = None;
    let mut json = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        if flag == "--json" {
            if std::mem::replace(&mut json, true) {
                return None;
            }
            continue;
        }
        let value = PathBuf::from(args.next().filter(|value| !value.starts_with("--"))?);
        let slot = match flag.as_str() {
            "--store" => &mut store,
            "--crossing" => &mut request.crossing,
            "--atlas" => &mut request.atlas,
            "--closure-receipt" => &mut receipt,
            "--catalog" => {
                request.catalogs.push(value);
                continue;
            }
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    request.store = store?;
    let named = request.crossing.is_some() || request.atlas.is_some();
    (named && request.atlas.is_some() != request.catalogs.is_empty())
        .then_some((request, receipt, json))
}

/// CLI entry point. The producer comes from the airlock row and cannot be given.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    if matches!(args, [arg] if arg == "--help" || arg == "-h") {
        return (0, USAGE.to_owned(), String::new());
    }
    let Some((request, receipt, json)) = parse(args) else {
        return (2, String::new(), USAGE.to_owned());
    };
    let result = || -> Result<JsonValue, Refusal> {
        let row = load_ingest_row(repo_root)?;
        let receipt = receipt
            .as_deref()
            .map(|path| verify_closure_receipt_for_row(&row, path, false))
            .transpose()?;
        let producer = Digest32::from_hex(&row.producer)
            .map_err(|e| refuse(514, &row.id, format!("the row pins no producer: {e}")))?;
        let opened = open(&request, producer, &registered_sources(repo_root)?)?;
        Ok(answer(&row.producer, receipt, &opened))
    };
    match result() {
        Ok(body) if json => (0, format!("{}\n", body.to_canonical_json()), String::new()),
        Ok(body) => (
            0,
            format!("ok: check-crossings {}\n", body.to_canonical_json()),
            String::new(),
        ),
        Err(refusal) => refused(&refusal, json),
    }
}
