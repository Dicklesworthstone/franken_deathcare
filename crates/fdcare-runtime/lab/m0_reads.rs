//! `fdcare-lab --m0-reads-seed <dir> <registries>`: provision the Sim partition `e2e:m0-reads-core`
//! reads (BD-058, plan §12.6). `--m0-reads-seed <dir> --units-probe` provisions instead a partition
//! of `CELL-SITE` and `CELL-CLAIM` holding the two cooler-probe readings
//! `fdcare_ledger::claims::seed_cooler_probe_claims` commits, the claims `units map` converts, and
//! records their ids in `ids.txt` (`probe_p1`, `probe_p2`). `xtask` never links `fdcare-runtime` (`INV-CX-1`), so the shared
//! e2e harness reaches `FilesystemStore` through this never-shipped binary, as WP-04 does.
//!
//! `<dir>` receives `catalog.toml` (world `sim:W-reads`), `keys.toml`, the partition under
//! `ledger/`, and `ids.txt` with the digests later phases read. The partition holds the real
//! §10.4 week-1 tape in `CELL-TAPE`, an empty `CELL-CASE`, three replay certificates stored as CAS
//! objects (one minted from a real replay of that tape, one from a replay of the claims as well,
//! and the first with one bit of
//! its certified output flipped), and `CELL-CLAIM`: claims derived from that tape through
//! `fdcare_ledger::claims::seed_week_1_claims` with source metadata from
//! `registries/sources.toml` (snapshot-age leaves, their oldest-age derived claim, an A2
//! none-found claim, and one forged copy whose colour byte was raised). Nothing here fetches data
//! or claims a real-world fact.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::kernelctl::KernelRegistry;
use fdcare_core::registry::{Milestone, load_sources, parse_toml};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cert::{GitRev, SeedPlanId, TargetTriple, ToolchainId};
use fdcare_ledger::claims::{SeededRole, seed_cooler_probe_claims, seed_week_1_claims};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerReader, LedgerWriter, NoopTraceSink, Store};
use fdcare_ledger::replay::certified::{
    LEDGER_PROJECTION_KERNEL_IDS, ReplayBuild, replay_and_certify, store_replay_certificate,
};
use fdcare_ledger::tape::{TapeRegistry, populate_section_10_4_week_1_tape};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

/// Catalog world the partition belongs to.
pub const WORLD: &str = "sim:W-reads";
/// Tenant the partition is provisioned for (an operator account, not a person).
pub const TENANT: &str = "operator-reads";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The tape cut, and the instant the cooler-probe readings are taken.
const CUT_SECS: i64 = 8_600_000;

fn provision(dir: &Path) -> Result<(WorldSelector, FilesystemStore), String> {
    provision_cells(
        dir,
        &[
            (CellId::Tape, "tape", 0x57),
            (CellId::Case, "case", 0x58),
            (CellId::Claim, "claim", 0x59),
        ],
    )
}

/// Provision `dir` with one MAC key per `(cell, keys.toml name, key byte)`.
fn provision_cells(
    dir: &Path,
    cells: &[(CellId, &str, u8)],
) -> Result<(WorldSelector, FilesystemStore), String> {
    if dir.join("ledger").exists() {
        return Err("partition already provisioned in this directory".into());
    }
    fs::create_dir_all(dir).map_err(err)?;
    let selector = WorldSelector::parse(WORLD).map_err(err)?;
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bundle")).map_err(err)?,
    ])
    .map_err(err)?;
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).map_err(err)?;
    let names: String = cells
        .iter()
        .map(|(_, name, byte)| {
            let key = format!("{byte:02x}").repeat(32);
            format!("{name} = \"{key}\"\n")
        })
        .collect();
    fs::write(dir.join("keys.toml"), names).map_err(err)?;
    let keys: BTreeMap<_, _> = cells
        .iter()
        .map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32])))
        .collect();
    let identity = StoreIdentity::new(
        selector.world().clone(),
        TenantId::mint(TENANT).map_err(err)?,
    );
    let store = FilesystemStore::create(&dir.join("ledger"), identity, keys).map_err(err)?;
    Ok((selector, store))
}

/// Provision `dir` and return the one-line JSON summary printed on success.
pub fn seed(dir: &Path, registries: &Path) -> Result<String, String> {
    let (selector, mut store) = provision(dir)?;
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let committed = populate_section_10_4_week_1_tape(
        &mut TapeRegistry::new(WorldKind::Sim),
        &mut store,
        &mut writer,
        DcInstant::from_secs(CUT_SECS).map_err(err)?,
        DcInstant::EPOCH,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    writer.close(&mut store).map_err(err)?;
    let sources = load_sources(
        &parse_toml(&fs::read_to_string(registries.join("sources.toml")).map_err(err)?)
            .map_err(err)?,
        Milestone::M0,
    )
    .map_err(err)?;
    let claims = seed_week_1_claims(
        &mut store,
        selector.world(),
        &committed,
        &sources,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let claim_id = |role: SeededRole, lane: Option<&str>| {
        claims
            .claims
            .iter()
            .find(|c| c.role == role && (lane.is_none() || c.lane.as_deref() == lane))
            .map(|c| c.id.as_digest().to_hex())
            .ok_or_else(|| format!("seed committed no {role:?} claim"))
    };
    let absence_lane = claims
        .first(SeededRole::Absence)
        .and_then(|c| c.lane.clone())
        .ok_or("seed committed no absence claim")?;
    let claim_ids = format!(
        "claim_leaf={}\nclaim_derived={}\nclaim_absence={}\nclaim_forged={}\n",
        claim_id(SeededRole::Leaf, Some(&absence_lane))?,
        claim_id(SeededRole::Derived, None)?,
        claim_id(SeededRole::Absence, None)?,
        claim_id(SeededRole::Forged, None)?,
    );

    let registry = KernelRegistry::from_toml(
        &fs::read_to_string(registries.join("kernels.toml")).map_err(err)?,
        &fs::read_to_string(registries.join("lifts.toml")).map_err(err)?,
        Milestone::M0,
    )
    .map_err(err)?;
    let anchor = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(&mut store, &[CellId::Case, CellId::Tape], &mut NoopTraceSink)
        .map_err(err)?;
    // The certificate names no git revision or host target this fixture cannot vouch for.
    let build = ReplayBuild {
        code_rev: GitRev::parse("fixture-unrecorded").map_err(err)?,
        toolchain: ToolchainId::parse("nightly-2026-08-31").map_err(err)?,
        target: TargetTriple::parse("fixture-unrecorded").map_err(err)?,
        seed_plan: SeedPlanId::parse("no-draws").map_err(err)?,
    };
    let (replayed, certificate, anchor_bytes) = replay_and_certify(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &LEDGER_PROJECTION_KERNEL_IDS,
        &registry,
        &build,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let good = store_replay_certificate(&mut store, WorldKind::Sim, &certificate, &anchor_bytes)
        .map_err(err)?;
    // The first replays the tape alone. This one adds the claims made from it.
    let every_cell = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(
            &mut store,
            &[CellId::Case, CellId::Claim, CellId::Tape],
            &mut NoopTraceSink,
        )
        .map_err(err)?;
    let (_, whole, whole_anchor) = replay_and_certify(
        &mut store,
        WorldKind::Sim,
        &every_cell,
        &LEDGER_PROJECTION_KERNEL_IDS,
        &registry,
        &build,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let whole = store_replay_certificate(&mut store, WorldKind::Sim, &whole, &whole_anchor)
        .map_err(err)?;
    let mut altered = certificate;
    let mut output = altered.output.into_bytes();
    output[0] ^= 1;
    altered.output = Digest32::from_bytes(output);
    let tampered = store_replay_certificate(&mut store, WorldKind::Sim, &altered, &anchor_bytes)
        .map_err(err)?;
    // Immutable input fixtures for the adjacent BD-308 rule reads. These are Synthetic inputs,
    // not cached answers: the CLI must execute the actual edition/kernel to produce its result.
    let rule_input = |payments: &str, earnings: &str, cancellation: &str| format!(
        "schema = \"fdcare.rules_inputs/1\"\nedition = \"US-TX-PRENEED-2026-SYNTH\"\nas_of = \"2026-12-01\"\ncurrency = \"USD\"\ncontract_price_minor = \"1000000\"\npayments_minor = [{payments}]\nearnings_minor = \"{earnings}\"\ncancellation = \"{cancellation}\"\n"
    );
    let mut rule_ids = String::new();
    for (name, bytes) in [
        ("law08", rule_input("\"1000000\"", "60000", "PurchaserStandard")),
        ("law09", rule_input("\"100000\", \"50000\", \"50000\"", "0", "PurchaserFirstYear")),
    ] {
        let digest = fdcare_ledger::cas::compute_cas_digest(bytes.as_bytes());
        store.put_cas_object(WorldKind::Sim, digest, bytes.as_bytes()).map_err(err)?;
        store.fsync_cas(WorldKind::Sim, digest).map_err(err)?;
        rule_ids.push_str(&format!("{name}={digest}\n"));
    }
    fs::write(dir.join("law-ids.txt"), rule_ids).map_err(err)?;
    drop(store);
    let body = committed
        .first()
        .ok_or("week-1 tape committed no entries")?
        .body_digest;
    fs::write(
        dir.join("ids.txt"),
        format!(
            "body={}\ngood={}\ntampered={}\n{claim_ids}whole={}\n",
            body.to_hex(),
            good.to_hex(),
            tampered.to_hex(),
            whole.to_hex()
        ),
    )
    .map_err(err)?;
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"seed\",\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"tape_entries\":{},\"replayed_records\":{},\"certificates\":3,\"claims\":{},\"claim_lanes_skipped\":{}}}",
        committed.len(),
        replayed.replayed_records,
        claims.claims.len(),
        claims.skipped.len()
    ))
}

// Keep the week-one metadata-only partition intact. Demand discovery needs
// actual committed document dependencies, including on the opposite basis.
fn seed_demand(dir: &Path) -> Result<String, String> {
    use fdcare_core::ids::{Sha256, VintageRef};
    use fdcare_core::rights::source_manifest::ManifestVersion;
    use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER, SourceManifest, source_policy};
    use fdcare_core::rights::{AccessState, FreshnessState};
    use fdcare_core::time::CivilDate;
    use fdcare_ledger::cas::MetadataContract;
    use fdcare_ledger::ledger::{AppendRequest, RecordKind, RecordTime};
    use fdcare_ledger::tape::{LaneState, Section10Lane, SnapshotId, TapeEntry};
    use fdcare_world::demand::DemandSource::{
        WonderProvisionalOccurrence as Occurrence, WonderProvisionalResidence as Residence,
    };

    let (_, mut store) = provision(dir)?;
    // One set of original bytes feeds both real readers. The archive has
    // its own replay digest and never inherits Tape's ledger authority.
    let archive_dir = dir.join("archive");
    fs::create_dir(&archive_dir).map_err(err)?;
    fs::create_dir(archive_dir.join("objects")).map_err(err)?;
    fs::create_dir(archive_dir.join("manifests")).map_err(err)?;
    let mut archive = fdcare_world::demand::DemandArchive::new();
    let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink)
        .map_err(err)?;
    let terms = b"Synthetic Sim source terms for demand discovery";
    let terms_digest = Digest32::blake3(terms);
    fs::write(archive_dir.join("objects").join(terms_digest.to_hex()), terms).map_err(err)?;
    for (source, vintage, release, deaths) in [
        (Residence, "res-1", 8_600_000, 12),
        (Occurrence, "occ-1", 8_601_000, 50),
        (Residence, "res-2", 8_602_000, 11),
    ] {
        let lane = Section10Lane::from_slug(source.lane()).ok_or("unknown Sim source")?;
        let policy = source_policy("1.02", source.lane()).map_err(err)?;
        let content = format!("{OBSERVATION_HEADER}\nq-deaths,month-a,{},US-TX,30,{deaths}000000,observed\n",
            source.measurand()).into_bytes();
        let content_digest = Digest32::blake3(&content);
        let manifest = SourceManifest {
            wire_version: ManifestVersion::V2, content_len: Some(content.len() as u64),
            source_id: "1.02".into(), resolver_lane: source.lane().into(), adapter: ADAPTER_ID.into(),
            endpoint_url: "https://wonder.cdc.gov/synthetic".into(),
            fetched: DcInstant::from_secs(release + 1).map_err(err)?,
            release_available_lo: DcInstant::from_secs(release).map_err(err)?,
            pull_date_utc: CivilDate::from_unix_days((release + 1).div_euclid(86_400)).map_err(err)?,
            data_vintage: vintage.into(), pop_vintage: Some("PEP-2025".into()),
            content_digest, terms_digest, content_sha256: Sha256::digest(&content), terms_sha256: Sha256::digest(terms),
            rights: policy.rights(content_digest, terms_digest), lane: policy.licence_lane,
            edition: Some("synthetic-edition-a".into()), access: AccessState::OperatorControlled,
            acquisition: None, pii_stripped_attestation: None, freshness: FreshnessState::Current,
            max_age_seconds: policy.max_age_seconds,
        };
        manifest.verify_content(&content, terms).map_err(err)?;
        let bytes = manifest.to_canonical_bytes().map_err(err)?;
        let manifest_digest = Digest32::blake3(&bytes);
        archive.import_aggregate(manifest_digest, &bytes, &content, terms).map_err(err)?;
        fs::write(archive_dir.join("manifests").join(format!("{manifest_digest}.jsonl")), &bytes).map_err(err)?;
        fs::write(archive_dir.join("objects").join(content_digest.to_hex()), &content).map_err(err)?;
        let entry = TapeEntry {
            source: lane.source_id(), lane: lane.lane_id(),
            vintage: VintageRef::mint(&format!("1.02:{vintage}")).map_err(err)?,
            population_vintage: Some(VintageRef::mint("PEP-2025").map_err(err)?),
            snapshot: SnapshotId::parse(format!("source-{manifest_digest}")).map_err(err)?,
            manifest_digest, content_digest, terms_digest, captured: manifest.fetched,
            release_available_lo: manifest.release_available_lo, endpoint_url: manifest.endpoint_url,
            lane_state: LaneState::Live,
        };
        let mut append = |kind, body_bytes, deps| -> Result<_, String> {
            let request = AppendRequest {
                world: WorldKind::Sim, kind, body_bytes, deps,
                recorded: RecordTime::new(entry.captured.as_micros(), "sim-demand-clock", 0).map_err(err)?,
                metadata: MetadataContract::non_personal(), expected_seq: None,
            };
            let record = writer.append(&mut store, request, &mut NoopTraceSink).map_err(err)?.record;
            Ok((CellId::Tape, record.seq))
        };
        let payload = append(RecordKind::ClaimCommit, content, vec![])?;
        let licence = append(RecordKind::ClaimCommit, terms.to_vec(), vec![])?;
        let document = append(RecordKind::ClaimCommit, bytes, vec![payload, licence])?;
        append(RecordKind::TapeEntry, entry.to_canonical_bytes().map_err(err)?, vec![document])?;
    }
    writer.close(&mut store).map_err(err)?;
    let root = archive_dir.canonicalize().map_err(err)?.into_os_string().into_string()
        .map_err(|_| "Sim archive path must be UTF-8")?;
    let pins = archive.manifest_index();
    let manifests = pins.iter().map(|pin| format!("\"{pin}\"")).collect::<Vec<_>>().join(",");
    let config = format!(
        "schema = \"fdcare.demand-read/1\"\nworld = \"{WORLD}\"\ningest_root = {}\narchive_digest = \"{}\"\nmanifests = [{manifests}]\n",
        fdcare_claim::envelope::JsonValue::Str(root).to_canonical_json(), archive.replay_digest(),
    );
    fs::write(archive_dir.join("demand.toml"), config).map_err(err)?;
    Ok(format!("{{\"world\":\"{WORLD}\",\"captures\":{}}}", pins.len()))
}

/// Provision `dir` with the cooler-probe readings at the tape cut and record their claim ids.
fn seed_units(dir: &Path) -> Result<String, String> {
    let cells = [(CellId::Site, "site", 0x61), (CellId::Claim, "claim", 0x62)];
    let (selector, mut store) = provision_cells(dir, &cells)?;
    let probes = seed_cooler_probe_claims(
        &mut store,
        selector.world(),
        &TenantId::mint(TENANT).map_err(err)?,
        DcInstant::from_secs(CUT_SECS).map_err(err)?,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let ids: String = probes
        .iter()
        .map(|p| {
            format!(
                "probe_{}={}\n",
                p.probe.replace('-', "").to_ascii_lowercase(),
                p.id.as_digest().to_hex()
            )
        })
        .collect();
    fs::write(dir.join("ids.txt"), ids).map_err(err)?;
    Ok(format!(
        "{{\"world\":\"{WORLD}\",\"probes\":{}}}",
        probes.len()
    ))
}

/// Entry point for the Sim read fixtures.
pub fn run(args: &[String]) -> i32 {
    let [dir, registries] = args else {
        eprintln!(
            "Usage: fdcare-lab --m0-reads-seed <dir> <registries-dir|--documented-demand|--units-probe>"
        );
        return 2;
    };
    let result = match registries.as_str() {
        "--documented-demand" => seed_demand(Path::new(dir)),
        "--units-probe" => seed_units(Path::new(dir)),
        _ => seed(Path::new(dir), Path::new(registries)),
    };
    match result {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("m0-reads seed failed: {e}");
            5
        }
    }
}

#[cfg(test)]
mod tests {
    use fdcare_ledger::ledger::Store;

    use super::*;

    fn test_paths() -> (std::path::PathBuf, std::path::PathBuf) {
        // The store refuses a root with `..` components, as the xtask fixture's canonical root has none.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let dir = root.join("target/test-tmp").join(format!(
            "lab-m0-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        (root, dir)
    }

    #[test]
    fn units_seed_records_both_probe_claims_once() {
        let (_, dir) = test_paths();
        let args = [dir.to_str().unwrap().to_owned(), "--units-probe".to_owned()];
        assert_eq!(run(&args), 0);
        assert!(seed_units(&dir).is_err(), "a second seed must not append");
        let keys = fs::read_to_string(dir.join("keys.toml")).unwrap();
        assert_eq!(
            keys,
            format!(
                "site = \"{}\"\nclaim = \"{}\"\n",
                "61".repeat(32),
                "62".repeat(32)
            )
        );
        let ids = fs::read_to_string(dir.join("ids.txt")).unwrap();
        let ids: BTreeMap<&str, &str> = ids.lines().filter_map(|l| l.split_once('=')).collect();
        assert_eq!(
            ids.keys().copied().collect::<Vec<_>>(),
            ["probe_p1", "probe_p2"]
        );
        let mut store = FilesystemStore::open_read_only(
            &dir.join("ledger"),
            StoreIdentity::new(
                WorldSelector::parse(WORLD).unwrap().world().clone(),
                TenantId::mint(TENANT).unwrap(),
            ),
            BTreeMap::from([
                (CellId::Site, CellMacKey::from_bytes([0x61; 32])),
                (CellId::Claim, CellMacKey::from_bytes([0x62; 32])),
            ]),
        )
        .unwrap();
        let cells = [CellId::Site, CellId::Claim];
        let view = fdcare_ledger::claims::ClaimLedgerView::open(
            &mut store,
            WorldKind::Sim,
            &cells,
            &mut NoopTraceSink,
        )
        .unwrap();
        for (key, unit) in [("probe_p1", "degF"), ("probe_p2", "degC")] {
            let id = fdcare_core::ids::ClaimId::from_digest(Digest32::from_hex(ids[key]).unwrap());
            assert_eq!(view.read(&store, id).unwrap().qty().unit, unit);
        }
    }

    #[test]
    fn documented_seed_reopens_original_documents_on_both_bases_once() {
        use fdcare_ledger::source_resolver::read_source_capture;
        let (_, dir) = test_paths();
        let args = [dir.to_str().unwrap().to_owned(), "--documented-demand".to_owned()];
        assert_eq!(run(&args), 0);
        assert!(seed_demand(&dir).is_err());
        let mut store = open_seed(&dir);
        let tape = TapeRegistry::open(&mut store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        let root = dir.join("archive");
        let mut archive = fdcare_world::demand::DemandArchive::new();
        assert_eq!(tape.lanes().len(), 2);
        for lane in tape.lanes() {
            for record in tape.entries_after(&lane, None) {
                let source = read_source_capture(&store, &tape, record.entry_id, 64 * 1024).unwrap();
                let id = record.entry.manifest_digest;
                let manifest = fs::read(root.join("manifests").join(format!("{id}.jsonl"))).unwrap();
                let content = fs::read(root.join("objects").join(record.entry.content_digest.to_hex())).unwrap();
                let terms = fs::read(root.join("objects").join(record.entry.terms_digest.to_hex())).unwrap();
                assert_eq!(source.manifest_bytes, manifest);
                assert_eq!(source.content, content);
                assert_eq!(source.terms, terms);
                archive.import_aggregate(id, &manifest, &content, &terms).unwrap();
            }
        }
        assert_eq!(archive.manifest_index().len(), 3);
        let config = parse_toml(&fs::read_to_string(root.join("demand.toml")).unwrap()).unwrap();
        assert_eq!(config.get("archive_digest").unwrap().as_str().unwrap(), archive.replay_digest().to_hex());
    }

    #[test]
    fn seed_provisions_a_partition_with_three_distinct_certificates_once() {
        let (root, dir) = test_paths();
        let summary = seed(&dir, &root.join("registries")).unwrap_or_else(|e| panic!("seed: {e}"));
        assert!(summary.contains("\"certificates\":3"));
        // Six admitted lane leaves, the derived claim, one absence and the forged copy; the
        // Texas lane (3.03) has no admitted source policy (265).
        assert!(summary.contains("\"claims\":9,\"claim_lanes_skipped\":1"));
        let ids = fs::read_to_string(dir.join("ids.txt")).unwrap();
        let digests: Vec<&str> = ids
            .lines()
            .map(|l| l.split_once('=').unwrap().1)
            .collect();
        assert_eq!(digests.len(), 8);
        assert_ne!(digests[1], digests[2]);
        assert!(!digests[1..3].contains(&digests[7]), "the third certificate has its own anchor");
        assert_ne!(digests[5], digests[6], "the forged claim has its own address");
        let store = open_seed(&dir);
        for d in &digests {
            let digest = Digest32::from_hex(d).unwrap();
            let bytes = store.read_cas_object(WorldKind::Sim, digest).unwrap().unwrap();
            assert_eq!(Digest32::blake3(&bytes), digest);
        }
        assert!(seed(&dir, &root.join("registries")).is_err());
        assert_eq!(run(&["only-one".to_owned()]), 2);
    }

    fn open_seed(dir: &Path) -> FilesystemStore {
        FilesystemStore::open_read_only(
            &dir.join("ledger"),
            StoreIdentity::new(
                WorldSelector::parse(WORLD).unwrap().world().clone(),
                TenantId::mint(TENANT).unwrap(),
            ),
            BTreeMap::from([
                (CellId::Tape, CellMacKey::from_bytes([0x57; 32])),
                (CellId::Case, CellMacKey::from_bytes([0x58; 32])),
                (CellId::Claim, CellMacKey::from_bytes([0x59; 32])),
            ]),
        )
        .unwrap()
    }
}
