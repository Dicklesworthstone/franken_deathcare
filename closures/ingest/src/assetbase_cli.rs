//! `fdcare-ingest assetbase` and `assetbase-odbl`: write the atlas crossings that main reads
//! (BD-043, plan §13.4, §29.4).
//!
//! The rows arrive in the shared `FMT-ASSETBASE` codec, holding claims main has already committed.
//! These commands add no value to them. They check every source against its stored snapshot, seal the
//! rows under this build's closure digest and publish the artifact once, never overwriting.

use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::path::Path;

use fdcare_core::ids::{Digest32, SourceId};
use fdcare_core::rights::AccessState;
use fdcare_core::rights::assetbase::{
    AssetbaseCatalog, AssetbaseCore, AssetbaseError, MAX_CONTENT_BYTES, MAX_PARTS, read_core_rows,
    read_odbl_rows,
};
use fdcare_core::rights::source_manifest::wire::parse_json;

use crate::assetbase_core::{
    ArtifactReceipt, AtlasWriterContext, AtlasWriterError, CoreArtifact, read_bounded,
};
use crate::assetbase_odbl::OdblArtifact;
use crate::mortality_capture::options;
use crate::producer::closure_digest;
use crate::snapshot::{SnapshotStore, SourceCatalog, SourceManifest};

const CORE_USAGE: &str = "usage: fdcare-ingest assetbase --root STORE --sources REGISTRY --manifests MANIFESTS.jsonl --access ID=STATE[,ID=STATE] --rows ROWS.csv [--rows ROWS.csv]... --out ATLAS_ROOT";
const ODBL_USAGE: &str = "usage: fdcare-ingest assetbase-odbl --root STORE --sources REGISTRY --manifests MANIFESTS.jsonl --access ID=STATE[,ID=STATE] --rows ROWS.jsonl --core MANIFEST_B3 --core-manifests MANIFESTS.jsonl --core-access ID=STATE[,ID=STATE] --out ATLAS_ROOT";
const MAX_MANIFESTS_BYTES: usize = 8 * 1024 * 1024;

type Options<'a> = BTreeMap<&'a str, &'a str>;

/// What puts a failed digest (235) right depends on the files it was found in.
type Attempt<T> = Result<T, (AtlasWriterError, &'static str)>;
const LISTED: &str =
    "list each source once, exactly as the store holds it, and capture a missing one first";
const CORE_FILE: &str = "restore the named core, or write it again with `assetbase`";
const OUTPUT: &str =
    "name a writable --out folder with no link in its path and no changed file in it";

fn from<E: Into<AtlasWriterError>>(
    fix: &'static str,
) -> impl Fn(E) -> (AtlasWriterError, &'static str) {
    move |error| (error.into(), fix)
}

/// What the caller says about the sources, checked against the store by [`AtlasWriterContext`].
struct Sources {
    manifests: Vec<SourceManifest>,
    access: BTreeMap<SourceId, AccessState>,
}

impl Sources {
    fn read(
        options: &Options,
        manifests: &str,
        access: BTreeMap<SourceId, AccessState>,
    ) -> Result<Self, AtlasWriterError> {
        let manifests = read_manifests(options, manifests)?;
        // A state for a source that is not here is a typing error, not something to pass over.
        if access.keys().any(|id| {
            !manifests
                .iter()
                .any(|manifest| manifest.source_id == id.as_str())
        }) {
            return Err(AtlasWriterError::new(
                250,
                "access is stated for a source without a manifest",
            ));
        }
        Ok(Self { manifests, access })
    }

    fn context<'a>(
        &'a self,
        snapshots: &'a SnapshotStore,
        catalog: &'a SourceCatalog,
    ) -> AtlasWriterContext<'a> {
        AtlasWriterContext {
            snapshots,
            catalog,
            catalog_access: &self.access,
            manifests: &self.manifests,
            producer: closure_digest(),
        }
    }
}

/// `ID=STATE[,ID=STATE]`. A forbidden source has no state here because it can never be read.
fn parse_access(text: &str) -> Option<BTreeMap<SourceId, AccessState>> {
    let states = [
        AccessState::BulkDownload,
        AccessState::PublicIndividualDocument,
        AccessState::PublicOnRequest,
        AccessState::OperatorControlled,
        AccessState::Licensed,
        AccessState::RestrictedPartner,
        AccessState::NotCollected,
        AccessState::UnknownAvailability,
    ];
    let mut access = BTreeMap::new();
    for part in text.split(',') {
        let (id, state) = part.split_once('=')?;
        let state = states.iter().find(|known| known.as_str() == state)?;
        if access
            .insert(SourceId::mint(id).ok()?, state.clone())
            .is_some()
        {
            return None;
        }
    }
    Some(access)
}

fn input(options: &Options, flag: &str, limit: usize) -> Result<Vec<u8>, AtlasWriterError> {
    read_file(options[flag], flag, limit)
}

fn read_file(path: &str, flag: &str, limit: usize) -> Result<Vec<u8>, AtlasWriterError> {
    read_bounded(Path::new(path), limit).map_err(|_| {
        AtlasWriterError::new(
            250,
            match flag {
                "--rows" => "a --rows file is missing, too large or not a plain file",
                "--manifests" => "the --manifests file is missing, too large or not a plain file",
                _ => "the --core-manifests file is missing, too large or not a plain file",
            },
        )
    })
}

/// The codec says only that something is malformed; here it can only be the rows, or their number.
fn in_rows(error: AssetbaseError) -> AtlasWriterError {
    if error.code() == 251 {
        AtlasWriterError::new(
            251,
            "a --rows file breaks the atlas row format or has more than 100,000 sites",
        )
    } else {
        error.into()
    }
}

/// The exact lines main reads through `FDCARE_ATLAS_SOURCES`, so both sides can share one file.
fn read_manifests(options: &Options, flag: &str) -> Result<Vec<SourceManifest>, AtlasWriterError> {
    let malformed = || {
        AtlasWriterError::new(
            251,
            "source manifests must be canonical FMT-VINTAGE-1 lines",
        )
    };
    let bytes = input(options, flag, MAX_MANIFESTS_BYTES)?;
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.strip_suffix('\n'))
        .ok_or_else(malformed)?
        .split('\n')
        .map(|line| {
            SourceManifest::from_json_line(line)
                .ok()
                .filter(|manifest| manifest.to_canonical_json() == line)
                .ok_or_else(malformed)
        })
        .collect()
}

/// Opening a store creates it, so a mistyped path has to stop before that.
fn open_store(options: &Options) -> Result<(SnapshotStore, SourceCatalog), AtlasWriterError> {
    let root = Path::new(options["--root"]);
    if !root.join("manifests").is_dir() {
        return Err(AtlasWriterError::new(
            250,
            "the snapshot store does not exist",
        ));
    }
    let store = SnapshotStore::open(root).map_err(|error| {
        AtlasWriterError::new(error.code_num, "the snapshot store cannot be opened")
    })?;
    let registry =
        SourceCatalog::load_from_path(Path::new(options["--sources"])).map_err(|error| {
            AtlasWriterError::new(error.code_num, "the source registry cannot be read")
        })?;
    Ok((store, registry))
}

struct Published {
    lane: &'static str,
    rows: usize,
    /// How many artifacts hold the rows. When there are several, the receipt is for the list of them.
    parts: usize,
    catalog: Digest32,
    core: Option<Digest32>,
    receipt: ArtifactReceipt,
}

/// One JSON line. Paths are relative to `--out`; a refusal never repeats a row or a key.
fn report(command: &str, out: &str, result: Attempt<Published>) -> i32 {
    let (line, exit) = match result {
        Ok(done) => {
            let relative =
                |path: &Path| path.strip_prefix(out).unwrap_or(path).display().to_string();
            let core = done
                .core
                .map_or("null".to_owned(), |digest| format!("\"{digest}\""));
            (
                format!(
                    "{{\"ok\":true,\"command\":\"{command}\",\"lane\":\"{}\",\"artifact_digest\":\"{}\",\"content_digest\":\"{}\",\"catalog_digest\":\"{}\",\"core_digest\":{core},\"producer\":\"{}\",\"row_count\":{},\"parts\":{},\"content_path\":\"{}\",\"manifest_path\":\"{}\"}}\n",
                    done.lane,
                    done.receipt.artifact_digest,
                    done.receipt.content_digest,
                    done.catalog,
                    closure_digest(),
                    done.rows,
                    done.parts,
                    relative(&done.receipt.content_path),
                    relative(&done.receipt.manifest_path),
                ),
                0,
            )
        }
        Err((error, changed)) => {
            let fix = match error.code() {
                235 => changed,
                250 => "name an existing input, and capture the source first",
                253 | 254 => "send OpenStreetMap-derived rows through `assetbase-odbl`",
                514 => "write the core with this build first",
                701 => "record the merge, then send one row for the site",
                _ => "correct what the detail names; no manifest was written",
            };
            (
                format!(
                    "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{code}\",\"code_num\":{code},\"exit_code\":{},\"refusal_fix\":\"{fix}\",\"detail\":\"{}\"}}\n",
                    error.exit_code(),
                    error.reason(),
                    code = error.code(),
                ),
                i32::from(error.exit_code()),
            )
        }
    };
    if io::stdout().lock().write_all(line.as_bytes()).is_err() {
        return 8;
    }
    exit
}

/// `assetbase`: the T0/T1 core. `--rows` stands once for each file of a vintage that needs several;
/// a site and its attributes stay in one file.
pub fn run_core_cli(args: &[String]) -> i32 {
    let flags = ["--root", "--sources", "--manifests", "--access", "--out"];
    let (mut files, mut others) = (Vec::new(), Vec::new());
    for pair in args.chunks(2) {
        match pair {
            [flag, file] if flag == "--rows" => files.push(file.as_str()),
            _ => others.extend_from_slice(pair),
        }
    }
    let parsed = options(&others, &flags, false)
        .filter(|_| (1..=MAX_PARTS).contains(&files.len()))
        .and_then(|options| Some((parse_access(options["--access"])?, options)));
    let Some((access, options)) = parsed else {
        eprintln!("{CORE_USAGE}");
        return 2;
    };
    let publish = || -> Attempt<Published> {
        let (store, registry) = open_store(&options).map_err(from(LISTED))?;
        let sources = Sources::read(&options, "--manifests", access).map_err(from(LISTED))?;
        let context = sources.context(&store, &registry);
        let catalog = context.core_catalog().map_err(from(LISTED))?;
        let mut sites = Vec::new();
        for file in &files {
            let rows = read_file(file, "--rows", MAX_CONTENT_BYTES).map_err(from(LISTED))?;
            let rows = read_core_rows(&rows, &catalog)
                .map_err(in_rows)
                .map_err(from(LISTED))?;
            if rows.is_empty() {
                let empty = AtlasWriterError::new(251, "a --rows file names no site");
                return Err((empty, LISTED));
            }
            sites.extend(rows);
        }
        let artifact = CoreArtifact::build(sites, &context).map_err(from(LISTED))?;
        Ok(Published {
            lane: "core",
            rows: artifact.assetbase().sites().len(),
            parts: artifact.assetbase().parts().len().max(1),
            catalog: artifact.catalog().digest(),
            core: None,
            receipt: artifact
                .write(Path::new(options["--out"]))
                .map_err(from(OUTPUT))?,
        })
    };
    report("assetbase", options["--out"], publish())
}

/// `assetbase-odbl`: the OpenStreetMap layer, in its own store, joined to one core by site id.
pub fn run_odbl_cli(args: &[String]) -> i32 {
    let flags = [
        "--root",
        "--sources",
        "--manifests",
        "--access",
        "--rows",
        "--core",
        "--core-manifests",
        "--core-access",
        "--out",
    ];
    let parsed = options(args, &flags, false).and_then(|options| {
        Some((
            parse_access(options["--access"])?,
            parse_access(options["--core-access"])?,
            Digest32::from_hex(options["--core"]).ok()?,
            options,
        ))
    });
    let Some((access, core_access, core_digest, options)) = parsed else {
        eprintln!("{ODBL_USAGE}");
        return 2;
    };
    let publish = || -> Attempt<Published> {
        let (store, registry) = open_store(&options).map_err(from(LISTED))?;
        let out = Path::new(options["--out"]);
        let core_sources =
            Sources::read(&options, "--core-manifests", core_access).map_err(from(LISTED))?;
        let core_catalog = core_sources
            .context(&store, &registry)
            .core_catalog()
            .map_err(from(LISTED))?;
        let core = open_core(out, core_digest, &core_catalog).map_err(from(CORE_FILE))?;
        let sources = Sources::read(&options, "--manifests", access).map_err(from(LISTED))?;
        let context = sources.context(&store, &registry);
        let rows = input(&options, "--rows", MAX_CONTENT_BYTES).map_err(from(LISTED))?;
        let rows = read_odbl_rows(&rows)
            .map_err(in_rows)
            .map_err(from(LISTED))?;
        let artifact = OdblArtifact::build(&core, rows, &context).map_err(from(LISTED))?;
        Ok(Published {
            lane: "odbl",
            rows: artifact.assetbase().by_site().len(),
            parts: 1,
            catalog: artifact.catalog().digest(),
            core: Some(core_digest),
            receipt: artifact.write(out).map_err(from(OUTPUT))?,
        })
    };
    report("assetbase-odbl", options["--out"], publish())
}

/// The core this layer joins, as this build wrote it.
fn open_core(
    out: &Path,
    digest: Digest32,
    catalog: &AssetbaseCatalog,
) -> Result<AssetbaseCore, AtlasWriterError> {
    let missing = |_| {
        AtlasWriterError::new(
            250,
            "the named core artifact, or a part of it, is not under --out",
        )
    };
    let changed = || AtlasWriterError::new(235, "the named core manifest has changed");
    let root = out.join("core");
    let core = AssetbaseCore::open_with(digest, catalog, |digest| {
        let manifest = read_bounded(
            &root
                .join("manifests")
                .join(format!("{}.json", digest.to_hex())),
            MAX_CONTENT_BYTES,
        )
        .map_err(missing)?;
        if Digest32::blake3(&manifest) != digest {
            return Err(changed());
        }
        let content = std::str::from_utf8(&manifest)
            .ok()
            .and_then(|text| parse_json(text.trim_end()).ok())
            .and_then(|value| {
                value
                    .as_object()?
                    .get("content_blake3")?
                    .as_str()
                    .map(str::to_owned)
            })
            .and_then(|hex| Digest32::from_hex(&hex).ok())
            .ok_or_else(changed)?;
        let csv = read_bounded(
            &root.join("csv").join(format!("{}.csv", content.to_hex())),
            MAX_CONTENT_BYTES,
        )
        .map_err(missing)?;
        Ok((manifest, csv))
    })?;
    if core.contract().producer != closure_digest() {
        return Err(AtlasWriterError::new(
            514,
            "the named core was not written by this build",
        ));
    }
    Ok(core)
}
