//! Offline BD-047 composition fixture for the real `fdcare doctor --component law_pack` command.
//!
//! Every invented source is explicitly a `Fixture`. Commands run inside the shared e2e public
//! sandbox, append real immutable manifests and CAS objects, and forward the CLI's own envelope.
//! They do not fetch statutes, create a review, change an edition, or assert legal verification.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::{CaptureStatus, ManifestVersion, SourceManifest};
use fdcare_core::rights::{AccessState, FreshnessState, LicenceLane, SourceRights};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::source_watch::SourceWatchCatalog;
use fdcare_law::{NonEmpty, build_tx_assumed_holding_edition, encode_fmt_edition_1};

pub const FIXTURE_EPOCH: i64 = 1_795_996_800;
pub const CHANGED_SOURCE: &str = "synthetic-law-source-1";
pub const CHANGED_BYTES: &[u8] = b"synthetic amended statute text for source 1";
pub const FIXTURE_EDITION: &str = "doctor-law/registries/editions/holding.toml";
pub const FIXTURE_HISTORY: &str = "doctor-law/snapshots/snapshot_history.jsonl";

fn source_id(index: usize) -> String {
    format!("synthetic-law-source-{index}")
}

#[must_use]
pub fn original_bytes(index: usize) -> Vec<u8> {
    format!("synthetic original statute text for source {index}").into_bytes()
}

fn immutable_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    match OpenOptions::new().create_new(true).write(true).open(path) {
        Ok(mut file) => {
            file.write_all(bytes).map_err(|error| error.to_string())?;
            file.sync_all().map_err(|error| error.to_string())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            if fs::read(path).map_err(|error| error.to_string())? == bytes {
                Ok(())
            } else {
                Err("fixture refuses to overwrite an immutable artifact".into())
            }
        }
        Err(error) => Err(error.to_string()),
    }
}

fn cas_path(root: &Path, content: &[u8]) -> PathBuf {
    let digest = Digest32::blake3(content).to_hex();
    root.join("doctor-law/snapshots/cas/blake3")
        .join(&digest[..2])
        .join(digest)
}

fn append_capture(root: &Path, source: &str, bytes: &[u8], second: i64) -> Result<(), String> {
    let content_digest = Digest32::blake3(bytes);
    let catalog_text = fs::read_to_string(root.join("doctor-law/registries/sources.toml"))
        .map_err(|error| error.to_string())?;
    let catalog =
        SourceWatchCatalog::from_sources_toml(&catalog_text).map_err(|error| error.to_string())?;
    let row = catalog
        .rows()
        .find(|row| row.source_id == source)
        .ok_or_else(|| "fixture source has no exact catalog binding".to_owned())?;
    let mut rights =
        SourceRights::public_core(content_digest, Digest32::blake3(b"synthetic fixture terms"));
    rights.lineage = fdcare_core::registry::source_watch::source_identity(source, &row.source_url);
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: source.into(),
        tape_lane: "law-source-watch".into(),
        domain: "law".into(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::new(2026, 11, 30).map_err(|error| error.to_string())?,
        fetched: DcInstant::from_secs(FIXTURE_EPOCH + second).map_err(|error| error.to_string())?,
        data_vintage: format!("doctor-law-fixture-{second}"),
        pop_vintage: None,
        cas_blake3: content_digest,
        content_sha256: Sha256::digest(bytes),
        terms_sha256: Sha256::digest(b"synthetic fixture terms"),
        rights,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture {
            fixture_id: "doctor-law-synthetic".into(),
            byte_len: bytes.len() as u64,
        },
    };
    let text = format!("{}\n", manifest.to_canonical_json());
    immutable_write(&cas_path(root, bytes), bytes)?;
    immutable_write(
        &root
            .join("doctor-law/snapshots/manifests")
            .join(source)
            .join(format!("{}.jsonl", manifest.canonical_digest())),
        text.as_bytes(),
    )?;
    let history = root.join(FIXTURE_HISTORY);
    let previous = match fs::read_to_string(&history) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.to_string()),
    };
    if !previous.lines().any(|line| line == text.trim_end()) {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(history)
            .map_err(|error| error.to_string())?;
        file.write_all(text.as_bytes())
            .map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn seed(root: &Path) -> Result<(), String> {
    let mut edition = build_tx_assumed_holding_edition().map_err(|error| error.to_string())?;
    let mut citations = edition.sources.as_slice().to_vec();
    if citations.len() != 3 {
        return Err("doctor-law fixture requires the holding edition's three cited sources".into());
    }
    let mut registry = String::new();
    for (index, citation) in citations.iter_mut().enumerate() {
        let source = source_id(index);
        citation.source_hash = Digest32::blake3(&original_bytes(index));
        registry.push_str(&format!(
            "[[source]]\nid=\"{source}\"\nname=\"Synthetic law source\"\npublisher=\"Offline test\"\ntier=\"T0\"\ndisposition=\"Admitted\"\naccess=\"operator-controlled\"\nverification=\"U\"\nstatus=\"active\"\nmilestone=\"M0\"\nsource_url=\"{}\"\ncadence_days=7\nwatched_by=[\"{}\"]\n",
            citation.source_url, edition.id.as_str(),
        ));
    }
    edition.sources = NonEmpty::new(citations)
        .ok_or_else(|| "doctor-law fixture requires source citations".to_owned())?;
    let encoded = encode_fmt_edition_1(&edition).map_err(|error| error.to_string())?;
    immutable_write(
        &root.join("doctor-law/registries/sources.toml"),
        registry.as_bytes(),
    )?;
    immutable_write(&root.join(FIXTURE_EDITION), encoded.as_bytes())?;
    immutable_write(
        &root.join("doctor-law/original-edition.toml"),
        encoded.as_bytes(),
    )?;
    // Source health and edition verification are separate facts. Supply the real catalog
    // required by the law-pack probe while retaining this fixture's Assumed edition.
    let registry_dir = root.join("doctor-law/registries");
    for (name, text) in [
        ("reserved_acts.toml", include_str!("../../registries/reserved_acts.toml")),
        ("interlocks.toml", include_str!("../../registries/interlocks.toml")),
        ("kernels.toml", include_str!("../../registries/kernels.toml")),
        ("lifts.toml", include_str!("../../registries/lifts.toml")),
    ] {
        immutable_write(&registry_dir.join(name), text.as_bytes())?;
    }
    let reserved = fdcare_law::ReservedLawRegistry::from_toml(
        include_str!("../../registries/reserved_acts.toml"),
        include_str!("../../registries/interlocks.toml"),
    )
    .map_err(|error| error.to_string())?;
    let editions = fdcare_law::EditionSet::from_editions(vec![edition])
        .map_err(|error| error.to_string())?;
    let coverage = fdcare_law::CoverageMap::build_from_registries(
        &editions,
        &reserved,
        &mut fdcare_law::NullLawTraceSink,
    )
    .map_err(|error| error.to_string())?;
    immutable_write(
        &registry_dir.join("coverage.toml"),
        coverage.to_canonical_toml().as_bytes(),
    )?;
    for index in 0..3 {
        append_capture(
            root,
            &source_id(index),
            &original_bytes(index),
            index as i64,
        )?;
    }
    Ok(())
}

fn audit_originals(root: &Path) -> Result<(), String> {
    if fs::read(root.join(FIXTURE_EDITION)).map_err(|error| error.to_string())?
        != fs::read(root.join("doctor-law/original-edition.toml"))
            .map_err(|error| error.to_string())?
    {
        return Err("source diagnostics unexpectedly mutated the edition".into());
    }
    for index in 0..3 {
        let bytes = original_bytes(index);
        if fs::read(cas_path(root, &bytes)).map_err(|error| error.to_string())? != bytes {
            return Err("original source bytes are no longer replayable".into());
        }
    }
    Ok(())
}

fn invoke_doctor(root: &Path, binary: &Path) -> Result<(i32, String, String), String> {
    let resolved_fdcare = crate::m0_reads::validate_fdcare_bin(binary)?;
    let output = Command::new(&resolved_fdcare)
        .env_clear()
        .env("FDCARE_REGISTRIES_DIR", root.join("doctor-law/registries"))
        .env(
            "FDCARE_LAW_SNAPSHOT_ROOT",
            root.join("doctor-law/snapshots"),
        )
        .env("SOURCE_DATE_EPOCH", (FIXTURE_EPOCH + 100).to_string())
        .env(
            "FDCARE_TRACE_LOG",
            root.join("doctor-law/fdcare-trace.jsonl"),
        )
        .envs([crate::e2e::run::TRACE_KEY])
        .args(["doctor", "--component", "law_pack", "--json"])
        .output()
        .map_err(|error| error.to_string())?;
    Ok((
        output.status.code().unwrap_or(5),
        String::from_utf8(output.stdout).map_err(|error| error.to_string())?,
        String::from_utf8(output.stderr).map_err(|error| error.to_string())?,
    ))
}

/// Execute a fixture phase against an explicit e2e sandbox, without modifying process globals.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    if args.len() != 1 {
        return (
            2,
            String::new(),
            "Usage: xtask doctor-law-fixture <seed|doctor|change|restore|corrupt|audit>\n".into(),
        );
    }
    let phase = args[0].as_str();
    let result = match phase {
        "seed" => seed(world_dir),
        "change" => append_capture(world_dir, CHANGED_SOURCE, CHANGED_BYTES, 20),
        "restore" => append_capture(world_dir, CHANGED_SOURCE, &original_bytes(1), 30),
        "corrupt" => {
            // A deliberate negative plant changes only the earlier amended capture; originals
            // stay intact, and the reader must detect corrupt history despite a good latest row.
            fs::write(cas_path(world_dir, CHANGED_BYTES), b"synthetic tampering")
                .map_err(|error| error.to_string())
        }
        "audit" => audit_originals(world_dir),
        "doctor" => {
            return match fdcare_bin {
                Some(binary) => invoke_doctor(world_dir, binary)
                    .unwrap_or_else(|error| (5, String::new(), format!("{error}\n"))),
                None => (
                    5,
                    String::new(),
                    "real fdcare binary is required for doctor-law\n".into(),
                ),
            };
        }
        _ => {
            return (
                2,
                String::new(),
                "unknown doctor-law fixture phase\n".into(),
            );
        }
    };
    match result {
        Ok(()) => (
            0,
            format!("{{\"ok\":true,\"phase\":\"{phase}\",\"provenance\":\"Fixture\"}}\n"),
            String::new(),
        ),
        Err(error) => (
            5,
            String::new(),
            format!("doctor-law fixture failed: {error}\n"),
        ),
    }
}

/// Driver entry point used by the real xtask executable inside the shared harness.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/doctor-law-standalone"));
    let fdcare = std::env::var_os("FDCARE_BIN").map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, fdcare.as_deref())
}
