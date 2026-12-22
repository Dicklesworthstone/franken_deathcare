//! `fdcare-lab` seeders for `e2e:forecast-register` (`BD-061`) and `e2e:statcan-stale` (`BD-039`).
//!
//! `xtask` never links `fdcare-runtime` (`INV-CX-1`), so the shared e2e harness provisions Sim
//! `FilesystemStore` partitions (`CELL-FCST` + `CELL-TAPE`) through this never-shipped binary:
//!
//! - `--forecast-register-seed <dir>`: seeds `sim:W-fcst-e2e` with week-1 §10.4 tape captures,
//!   a pre-seeded historical baseline forecast (resolved against WONDER first-capture so
//!   `forecast score` can be tested fresh, stale `234`, and pooled-lane `226`), and operator
//!   templates (`old_template`, `late_template`, `base_template`, `primary_template`) plus
//!   distribution JSON inputs (`dist_ok.json`, `dist_primary.json`, `dist_low_mass.json`).
//! - `--statcan-stale-seed <dir>`: seeds `sim:W-statcan-e2e` with a fresh StatCan `13-10-0768`
//!   capture at `T0 = 8_600_000s` (cube end vintage `statcan-cube-2026-03-21`), a StatCan baseline
//!   forecast resolved against that capture, and a second unresolved prospective registration so
//!   `e2e:statcan-stale` can advance the synthetic clock past the 45-day threshold (`Stale` exit 4,
//!   scoring refused `234`, registrations render `Stale` with `n_eff = 0`).
//! - `--statcan-stale-release <dir>`: appends a fresh StatCan `13-10-0768` capture (`T1 = 12_660_800s`,
//!   cube end vintage `statcan-cube-2026-05-02`) to an existing `statcan-stale` partition so the
//!   lane transitions cleanly back to `Live` (exit 0) without rewriting prior entries (`INV-TAPE-1`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::ids::{
    ClaimId, Digest32, MeasurandId, ModelFamilyId, TenantId, VintageRef, WorldKind,
};
use fdcare_core::time::DcInstant;
use fdcare_ledger::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution,
    ForecastPurpose, ForecastRecord, ForecastRegistry, GuaranteeScope, LambdaRange, LossTransform,
    NullContract, NullDirection, Principal, PrincipalKind, Ratio, RegistrationRule, ScoringRule,
    SegmentKey, SlotId, TestRegime, UpdateBlock,
};
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerWriter, NoopTraceSink, RecordTime, Store};
use fdcare_ledger::tape::{
    LaneState, QuestionId, ResolutionKind, Section10Lane, SnapshotId, SourceManifestRef,
    StalenessMonitor, TapeEntry, TapeRegistry, populate_section_10_4_week_1_tape,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

pub const FCST_WORLD: &str = "sim:W-fcst-e2e";
pub const FCST_TENANT: &str = "operator-fcst";
pub const STATCAN_WORLD: &str = "sim:W-statcan-e2e";
pub const STATCAN_TENANT: &str = "operator-statcan";

/// Initial capture timestamp for both fixtures (`8_600_000` seconds).
pub const CAPTURE_T0_SECS: i64 = 8_600_000;
/// New StatCan release timestamp (`CAPTURE_T0_SECS + 47 * 86_400`, after the 45-day threshold).
pub const STATCAN_RELEASE_T1_SECS: i64 = 8_600_000 + 47 * 86_400;
/// Far-future slot cutoff (`2099-01-01T00:00:00Z`) so live registration always precedes cutoff.
const FUTURE_CUTOFF_SECS: i64 = 4_070_908_800;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn instant(secs: i64) -> Result<DcInstant, String> {
    DcInstant::from_secs(secs).map_err(err)
}

fn keys_map() -> BTreeMap<CellId, CellMacKey> {
    BTreeMap::from([
        (CellId::Forecast, CellMacKey::from_bytes([0x42; 32])),
        (CellId::Tape, CellMacKey::from_bytes([0x37; 32])),
    ])
}

fn keys_toml() -> String {
    format!(
        "forecast = \"{}\"\ntape = \"{}\"\n",
        "42".repeat(32),
        "37".repeat(32)
    )
}

pub(super) struct RecordSpec<'a> {
    pub(super) question: &'a str,
    pub(super) slot: &'a str,
    pub(super) author: Principal,
    pub(super) lane: Section10Lane,
    pub(super) region: &'a str,
    pub(super) purpose: ForecastPurpose,
    pub(super) cutoff_secs: i64,
    pub(super) registered_secs: i64,
    pub(super) required_baselines: Vec<String>,
}

pub(super) fn make_record(spec: RecordSpec<'_>) -> Result<ForecastRecord, String> {
    Ok(ForecastRecord {
        question: QuestionId::parse(spec.question).map_err(err)?,
        slot: SlotId::parse(spec.slot).map_err(err)?,
        author: spec.author.clone(),
        lane: spec.lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("baseline-seasonal").map_err(err)?,
            estimand: "monthly-deaths".to_owned(),
            lane: spec.lane.lane_id(),
            region: spec.region.to_owned(),
            horizon_days: 30,
            author: spec.author,
        },
        measurand: MeasurandId::mint(match spec.lane {
            Section10Lane::StatCan13100768 => "deaths.statcan.weekly",
            Section10Lane::WonderProvisionalOccurrence => "deaths.provisional.occurrence",
            _ => "deaths.provisional.residence",
        })
        .map_err(err)?,
        world: WorldKind::Sim,
        purpose: spec.purpose,
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(instant(spec.cutoff_secs)?),
        outcome_rule: spec.lane.default_outcome_rule(),
        scoring_rule: ScoringRule::Log {
            min_mass: Ratio::new(1, 100).map_err(err)?,
        },
        null_contract: NullContract {
            filtration: FiltrationSpec::conditional("F_{t-1}: prior releases & vintage tape")
                .map_err(err)?,
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("region-month", 1).map_err(err)?,
            loss_transform: LossTransform::bounded("log-diff-scaled").map_err(err)?,
            lambda: LambdaRange::new(0, 500_000).map_err(err)?,
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest)
                .map_err(err)?,
        },
        required_baselines: spec.required_baselines,
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::categorical_ppm(vec![500_000, 500_000]).map_err(err)?,
        registered_at: instant(spec.registered_secs)?,
        code_digest: Digest32::blake3(b"bd061-e2e-code-v1"),
        config_digest: Digest32::blake3(b"bd061-e2e-cfg-v1"),
    })
}

fn admit_template(partition: &Path, record: &ForecastRecord) -> Result<String, String> {
    let dir = partition.join("forecast-templates");
    fs::create_dir_all(&dir).map_err(err)?;
    let bytes = record.to_canonical_bytes().map_err(err)?;
    let digest = Digest32::blake3(&bytes).to_hex();
    fs::write(dir.join(format!("{digest}.fdfc")), bytes).map_err(err)?;
    Ok(digest)
}

fn seed_forecast_register(dir: &Path) -> Result<String, String> {
    if dir.join("ledger").exists() {
        return Err("forecast-register partition already exists".into());
    }
    fs::create_dir_all(dir).map_err(err)?;
    let selector = WorldSelector::parse(FCST_WORLD).map_err(err)?;
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bd061-bundle")).map_err(err)?,
    ])
    .map_err(err)?;
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).map_err(err)?;
    fs::write(dir.join("keys.toml"), keys_toml()).map_err(err)?;

    let tenant = TenantId::mint(FCST_TENANT).map_err(err)?;
    let identity = StoreIdentity::new(selector.world().clone(), tenant);
    let mut store =
        FilesystemStore::create(&dir.join("ledger"), identity, keys_map()).map_err(err)?;
    let partition = store.partition_path().to_owned();

    let lane = Section10Lane::WonderProvisionalResidence;
    let base_author = Principal::new(PrincipalKind::Baseline, "seasonal-naive").map_err(err)?;
    let agent_author = Principal::new(PrincipalKind::Agent, "sim-forecaster").map_err(err)?;

    let mut fcst_writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink)
            .map_err(err)?;
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let mut tape = TapeRegistry::new(WorldKind::Sim);

    let t0 = instant(CAPTURE_T0_SECS)?;
    let snapshots = populate_section_10_4_week_1_tape(
        &mut tape,
        &mut store,
        &mut tape_writer,
        t0,
        DcInstant::EPOCH,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let wonder_snap = snapshots
        .iter()
        .find(|c| c.entry.lane == lane.lane_id())
        .ok_or("week-1 tape missing WONDER residence capture")?;

    // Pre-seeded historical baseline slot (idempotent retry & resolved for scoring checks).
    let old_rec = make_record(RecordSpec {
        question: "q-bd061",
        slot: "old-slot",
        author: base_author.clone(),
        lane,
        region: "US-TX-48201",
        purpose: ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_owned(),
        },
        cutoff_secs: 2_000,
        registered_secs: 1_000,
        required_baselines: vec![],
    })?;
    let old_template = admit_template(&partition, &old_rec)?;
    let committed_old = registry
        .register(
            &mut store,
            &mut fcst_writer,
            old_rec,
            None,
            RecordTime::new(instant(1_000)?.as_micros(), "sim-clock", 0).map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;

    let resolve_at = instant(CAPTURE_T0_SECS + 100)?;
    registry
        .resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &committed_old.forecast_id,
            &wonder_snap.entry.vintage,
            wonder_snap.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"bd061-wonder-outcome")),
            Some(0),
            ResolutionKind::First,
            resolve_at,
            StalenessMonitor {
                max_age: lane.default_max_age(),
            },
            RecordTime::new(resolve_at.as_micros(), "sim-clock", 0).map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;

    tape_writer.close(&mut store).map_err(err)?;
    fcst_writer.close(&mut store).map_err(err)?;
    drop(store);

    // Admitted templates for late (221), no-baseline (222), low-mass (228), and live idempotent pair.
    let late_rec = make_record(RecordSpec {
        question: "q-bd061",
        slot: "expired-slot",
        author: base_author.clone(),
        lane,
        region: "US-TX-48201",
        purpose: ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_owned(),
        },
        cutoff_secs: 2_000,
        registered_secs: 1_000,
        required_baselines: vec![],
    })?;
    let late_template = admit_template(&partition, &late_rec)?;

    let live_base_rec = make_record(RecordSpec {
        question: "q-bd061",
        slot: "live-slot",
        author: base_author,
        lane,
        region: "US-TX-48201",
        purpose: ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_owned(),
        },
        cutoff_secs: FUTURE_CUTOFF_SECS,
        registered_secs: 1_000,
        required_baselines: vec![],
    })?;
    let live_base_template = admit_template(&partition, &live_base_rec)?;

    let mut live_primary_rec = make_record(RecordSpec {
        question: "q-bd061",
        slot: "live-slot",
        author: agent_author,
        lane,
        region: "US-TX-48201",
        purpose: ForecastPurpose::ProspectivePrimary,
        cutoff_secs: FUTURE_CUTOFF_SECS,
        registered_secs: 1_000,
        required_baselines: vec!["seasonal-naive".to_owned()],
    })?;
    live_primary_rec.config_digest = Digest32::blake3(b"bd061-e2e-primary-cfg-v1");
    let live_primary_template = admit_template(&partition, &live_primary_rec)?;

    fs::write(dir.join("dist_ok.json"), r#"{"probs_ppm":[500000,500000]}"#).map_err(err)?;
    fs::write(
        dir.join("dist_primary.json"),
        r#"{"probs_ppm":[600000,400000]}"#,
    )
    .map_err(err)?;
    fs::write(
        dir.join("dist_low_mass.json"),
        r#"{"probs_ppm":[5000,995000]}"#,
    )
    .map_err(err)?;

    let fixtures_toml = format!(
        "question = \"q-bd061\"\n\
         resolved_forecast_id = \"{}\"\n\
         old_template = \"{old_template}\"\n\
         late_template = \"{late_template}\"\n\
         live_base_template = \"{live_base_template}\"\n\
         live_primary_template = \"{live_primary_template}\"\n",
        committed_old.forecast_id.as_str()
    );
    fs::write(dir.join("fixtures.toml"), fixtures_toml).map_err(err)?;

    Ok(format!(
        "{{\"ok\":true,\"phase\":\"seed\",\"world\":\"{FCST_WORLD}\",\"resolved_forecast_id\":\"{}\",\"tape_entries\":{}}}",
        committed_old.forecast_id.as_str(),
        snapshots.len()
    ))
}

fn make_statcan_entry(
    vintage_str: &str,
    snapshot_str: &str,
    captured: DcInstant,
    content_tag: &[u8],
) -> Result<TapeEntry, String> {
    let spec = Section10Lane::StatCan13100768;
    let vintage = VintageRef::mint(vintage_str).map_err(err)?;
    let snapshot = SnapshotId::parse(snapshot_str).map_err(err)?;
    let content_digest = Digest32::blake3(content_tag);
    let terms_digest = Digest32::blake3(b"statcan-open-licence-terms-v1");
    let manifest_ref = SourceManifestRef {
        source: spec.source_id(),
        vintage: vintage.clone(),
        snapshot: snapshot.clone(),
        captured,
        content_digest,
        terms_digest,
        endpoint_url: spec.default_endpoint_url().to_owned(),
    };
    let manifest_digest = manifest_ref.manifest_digest().map_err(err)?;
    Ok(TapeEntry {
        source: spec.source_id(),
        lane: spec.lane_id(),
        vintage,
        population_vintage: Some(VintageRef::mint("statcan-pop-2025").map_err(err)?),
        snapshot,
        manifest_digest,
        content_digest,
        terms_digest,
        captured,
        release_available_lo: captured,
        endpoint_url: spec.default_endpoint_url().to_owned(),
        lane_state: LaneState::Live,
    })
}

fn seed_statcan_stale(dir: &Path) -> Result<String, String> {
    if dir.join("ledger").exists() {
        return Err("statcan-stale partition already exists".into());
    }
    fs::create_dir_all(dir).map_err(err)?;
    let selector = WorldSelector::parse(STATCAN_WORLD).map_err(err)?;
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bd039-statcan-bundle"))
            .map_err(err)?,
    ])
    .map_err(err)?;
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).map_err(err)?;
    fs::write(dir.join("keys.toml"), keys_toml()).map_err(err)?;

    let tenant = TenantId::mint(STATCAN_TENANT).map_err(err)?;
    let identity = StoreIdentity::new(selector.world().clone(), tenant);
    let mut store =
        FilesystemStore::create(&dir.join("ledger"), identity, keys_map()).map_err(err)?;

    let lane = Section10Lane::StatCan13100768;
    let base_author = Principal::new(PrincipalKind::Baseline, "ca-seasonal-naive").map_err(err)?;
    let agent_author = Principal::new(PrincipalKind::Agent, "ca-nowcast-agent").map_err(err)?;

    let mut fcst_writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .map_err(err)?;
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink)
            .map_err(err)?;
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let mut tape = TapeRegistry::new(WorldKind::Sim);

    let t0 = instant(CAPTURE_T0_SECS)?;
    let entry = make_statcan_entry(
        "statcan-cube-2026-03-21",
        "snap-statcan-2026-03-21",
        t0,
        b"statcan-13-10-0768-release-1",
    )?;
    let committed_tape = tape
        .append_entry(
            &mut store,
            &mut tape_writer,
            entry,
            RecordTime::new(t0.as_micros(), "statcan-wds-clock", 0).map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;

    // Register baseline (resolved against release-1) + unresolved prospective registration.
    let base_rec = make_record(RecordSpec {
        question: "q-statcan-ca",
        slot: "ca-2026-m03",
        author: base_author,
        lane,
        region: "CA-ON",
        purpose: ForecastPurpose::Baseline {
            baseline_name: "ca-seasonal-naive".to_owned(),
        },
        cutoff_secs: CAPTURE_T0_SECS - 1_000,
        registered_secs: CAPTURE_T0_SECS - 2_000,
        required_baselines: vec![],
    })?;
    let committed_base = registry
        .register(
            &mut store,
            &mut fcst_writer,
            base_rec,
            None,
            RecordTime::new(instant(CAPTURE_T0_SECS - 2_000)?.as_micros(), "sim-clock", 0)
                .map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;

    let resolve_at = instant(CAPTURE_T0_SECS + 100)?;
    registry
        .resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &committed_base.forecast_id,
            &committed_tape.entry.vintage,
            committed_tape.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"statcan-ca-on-outcome-1")),
            Some(0),
            ResolutionKind::First,
            resolve_at,
            StalenessMonitor {
                max_age: lane.default_max_age(),
            },
            RecordTime::new(resolve_at.as_micros(), "sim-clock", 0).map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;

    let pending_rec = make_record(RecordSpec {
        question: "q-statcan-ca",
        slot: "ca-2026-m05",
        author: agent_author,
        lane,
        region: "CA-ON",
        purpose: ForecastPurpose::ProspectivePrimary,
        cutoff_secs: STATCAN_RELEASE_T1_SECS,
        registered_secs: CAPTURE_T0_SECS + 200,
        required_baselines: vec!["ca-seasonal-naive".to_owned()],
    })?;
    let committed_pending = registry
        .register(
            &mut store,
            &mut fcst_writer,
            pending_rec,
            None,
            RecordTime::new(instant(CAPTURE_T0_SECS + 200)?.as_micros(), "sim-clock", 0)
                .map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;

    tape_writer.close(&mut store).map_err(err)?;
    fcst_writer.close(&mut store).map_err(err)?;
    drop(store);

    fs::write(
        dir.join("fixtures.toml"),
        format!(
            "resolved_forecast_id = \"{}\"\npending_forecast_id = \"{}\"\n",
            committed_base.forecast_id.as_str(),
            committed_pending.forecast_id.as_str()
        ),
    )
    .map_err(err)?;

    Ok(format!(
        "{{\"ok\":true,\"phase\":\"seed\",\"world\":\"{STATCAN_WORLD}\",\"resolved_forecast_id\":\"{}\",\"initial_vintage\":\"statcan-cube-2026-03-21\"}}",
        committed_base.forecast_id.as_str()
    ))
}

fn append_statcan_release(dir: &Path) -> Result<String, String> {
    let selector = WorldSelector::parse(STATCAN_WORLD).map_err(err)?;
    let tenant = TenantId::mint(STATCAN_TENANT).map_err(err)?;
    let identity = StoreIdentity::new(selector.world().clone(), tenant);
    let mut store = FilesystemStore::open_read_write(&dir.join("ledger"), identity, keys_map())
        .map_err(err)?;
    let mut tape = TapeRegistry::open(&mut store, WorldKind::Sim, &mut NoopTraceSink)
        .map_err(err)?;
    let epoch = store
        .active_epoch(WorldKind::Sim, CellId::Tape)
        .map_err(err)?
        .unwrap_or(1);
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, epoch, &mut NoopTraceSink)
            .map_err(err)?;
    let t1 = instant(STATCAN_RELEASE_T1_SECS)?;
    let entry = make_statcan_entry(
        "statcan-cube-2026-05-02",
        "snap-statcan-2026-05-02",
        t1,
        b"statcan-13-10-0768-release-2",
    )?;
    let committed = tape
        .append_entry(
            &mut store,
            &mut tape_writer,
            entry,
            RecordTime::new(t1.as_micros(), "statcan-wds-clock", 0).map_err(err)?,
            &mut NoopTraceSink,
        )
        .map_err(err)?;
    tape_writer.close(&mut store).map_err(err)?;
    drop(store);
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"new-release\",\"vintage\":\"statcan-cube-2026-05-02\",\"seq\":{},\"captured_us\":{}}}",
        committed.seq,
        t1.as_micros()
    ))
}

pub fn run_forecast_register_seed(args: &[String]) -> i32 {
    let [dir] = args else {
        eprintln!("Usage: fdcare-lab --forecast-register-seed <dir>");
        return 2;
    };
    match seed_forecast_register(Path::new(dir)) {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("forecast-register seed failed: {e}");
            5
        }
    }
}

pub fn run_statcan_stale_seed(args: &[String]) -> i32 {
    let [dir] = args else {
        eprintln!("Usage: fdcare-lab --statcan-stale-seed <dir>");
        return 2;
    };
    match seed_statcan_stale(Path::new(dir)) {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("statcan-stale seed failed: {e}");
            5
        }
    }
}

pub fn run_statcan_stale_release(args: &[String]) -> i32 {
    let [dir] = args else {
        eprintln!("Usage: fdcare-lab --statcan-stale-release <dir>");
        return 2;
    };
    match append_statcan_release(Path::new(dir)) {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("statcan-stale release failed: {e}");
            5
        }
    }
}
