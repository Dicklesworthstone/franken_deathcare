//! `fdcare-lab --m0-reads-custody-seed <dir>`: provision the Sim partition the `e2e:m0-reads-custody`
//! reads use (BD-307, plan §15.7, §16.12). `xtask` never links `fdcare-runtime` (`INV-CX-1`), so the
//! shared e2e harness reaches `FilesystemStore` through this never-shipped binary.
//!
//! `<dir>` receives `catalog.toml` (world `sim:W-custody`), `keys.toml` (`CELL-OPJ` and the five
//! register cells) and the partition under `ledger/`. The partition holds the §15.2 `S0` schedule
//! (`fdcare_world::registers::build_s0_s1_s2_schedules`, the clean schedule `GATE-CUSTODY-00`
//! checks) committed event by event through the real `RegisterLedgerEngine` sequencer, through
//! the move of its ambient unit into refrigeration at fixture hour 36: the instant its four-bay
//! cooler is full. Nothing here fetches data, invents a number or claims a real-world fact.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::ids::{Digest32, DiscrepancyId, TenantId, WorldKind};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, CellMacKey, NoopTraceSink, OperationId, RecordTime};
use fdcare_ledger::registers::RegisterLedgerEngine;
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};
use fdcare_world::custody::MICROS_PER_HOUR;
use fdcare_world::registers::{
    CaseEvent, CounterexampleScheduleId, CustodyEvent, CustodyState, DiscrepancyKind,
    RegisterPayload, build_s0_s1_s2_schedules,
};

/// Catalog world the partition belongs to.
pub const WORLD: &str = "sim:W-custody";
/// Tenant the partition is provisioned for (an operator account, not a person).
pub const TENANT: &str = "operator-custody";
/// Cell-key file entries: the operation journal and the five register cells, one key each.
pub const KEYS: [(CellId, &str, u8); 6] = [
    (CellId::OperationJournal, "opj", 0x61),
    (CellId::Custody, "custody", 0x62),
    (CellId::Case, "case", 0x63),
    (CellId::Space, "space", 0x64),
    (CellId::Contract, "contract", 0x65),
    (CellId::Trust, "trust", 0x66),
];
/// Register epoch for `CELL-OPJ` and the five register cells.
const EPOCH: u64 = 1;
/// Seed of the deterministic operation ids (`OperationId::from_seed_and_step`).
const OPERATION_SEED: u64 = 307;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The `S0` events the partition holds: every event of the clean schedule up to and including the
/// first `MoveStorage` (the ambient unit's move into refrigeration at fixture hour 36).
pub fn s0_events_through_cooler_full() -> Result<Vec<RegisterPayload>, String> {
    let [s0, _, _] = build_s0_s1_s2_schedules();
    if s0.id != CounterexampleScheduleId::S0Clean {
        return Err("the first §15.2 schedule is not S0".into());
    }
    let mut out = Vec::new();
    for event in s0.all_events() {
        let last = matches!(event, RegisterPayload::Custody(CustodyEvent::MoveStorage { .. }));
        out.push(event);
        if last {
            return Ok(out);
        }
    }
    Err("the S0 schedule has no MoveStorage event".into())
}

/// The instant a register event names (recorded as its ledger record time).
fn event_instant(event: &RegisterPayload) -> Result<DcInstant, String> {
    match event {
        RegisterPayload::Case(CaseEvent::OpenEpisode { opened_at, .. }) => Ok(*opened_at),
        RegisterPayload::Custody(
            CustodyEvent::RegisterCoolerCapacity { at, .. }
            | CustodyEvent::IntakeUnit { at, .. }
            | CustodyEvent::MoveStorage { at, .. },
        ) => Ok(*at),
        _ => Err("the S0 prefix holds an event kind this seed does not commit".into()),
    }
}

/// Cell keys of the partition.
pub fn cell_keys() -> BTreeMap<CellId, CellMacKey> {
    KEYS.iter()
        .map(|&(cell, _, byte)| (cell, CellMacKey::from_bytes([byte; 32])))
        .collect()
}

/// Provision `dir` and return the one-line JSON summary printed on success.
pub fn seed(dir: &Path) -> Result<String, String> {
    provision(dir, None)
}

/// Provision just the private Sim partition, before any observations.
pub(crate) fn create_empty(dir: &Path) -> Result<FilesystemStore, String> {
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
    let key_file: String = KEYS
        .iter()
        .map(|&(_, name, byte)| format!("{name} = \"{}\"\n", format!("{byte:02x}").repeat(32)))
        .collect();
    fs::write(dir.join("keys.toml"), key_file).map_err(err)?;
    let tenant = TenantId::mint(TENANT).map_err(err)?;
    let identity = StoreIdentity::new(selector.world().clone(), tenant);
    FilesystemStore::create(&dir.join("ledger"), identity, cell_keys()).map_err(err)
}

fn provision(dir: &Path, late_recovery: Option<bool>) -> Result<String, String> {
    let mut store = create_empty(dir)?;
    let tenant = TenantId::mint(TENANT).map_err(err)?;
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, EPOCH);
    let mut events = s0_events_through_cooler_full()?;
    let move_event = late_recovery.and_then(|_| events.pop());
    for (step, event) in events.iter().enumerate() {
        let at = event_instant(event)?;
        engine
            .commit_event(
                &mut store,
                OperationId::from_seed_and_step(OPERATION_SEED, step as u64),
                event,
                RecordTime::new(at.as_micros(), "s0_fixture_clock", 0).map_err(err)?,
                &mut NoopTraceSink,
            )
            .map_err(err)?;
    }
    if let Some(late) = late_recovery {
        return recover(
            dir,
            store,
            engine,
            move_event.ok_or("missing S0 move")?,
            late,
        );
    }
    let view = store.register_projection(&mut NoopTraceSink).map_err(err)?;
    let sites = &view.state.cooler_capacity;
    let (site, rated) = sites
        .iter()
        .next()
        .map(|(site, rated)| (*site, *rated))
        .ok_or("S0 registers no cooler capacity")?;
    let occupied = view.state.refrigerated_occupancy(site);
    drop(store);
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"seed\",\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"fixture\":\"S0Clean\",\"events\":\"{}\",\"cases\":\"{}\",\"units\":\"{}\",\"site\":\"S-{}\",\"rated_bays\":\"{rated}\",\"refrigerated\":\"{occupied}\"}}",
        events.len(),
        view.state.cases.len(),
        view.state.units.len(),
        site.as_u64()
    ))
}

/// Branch from the same populated S0 prefix. First attempt a prohibited move,
/// then reuse its operation id for real evidence of loss and recovery. The
/// command has no caller-supplied events, roles, keys or deployment selector.
fn recover(
    dir: &Path,
    mut store: FilesystemStore,
    mut engine: RegisterLedgerEngine,
    move_event: RegisterPayload,
    late: bool,
) -> Result<String, String> {
    let RegisterPayload::Custody(CustodyEvent::MoveStorage {
        unit,
        holder,
        tag,
        to_location,
        holding_limit_hours,
        ..
    }) = move_event
    else {
        return Err("S0 must end with a move".to_owned());
    };
    let mut sink = NoopTraceSink;
    let before = store.register_projection(&mut sink).map_err(err)?;
    let initial = before
        .state
        .units
        .get(&unit)
        .ok_or("missing ambient unit")?;
    let CustodyState::InCustody {
        ambient_since: Some(start),
        ..
    } = &initial.custody
    else {
        return Err("missing S0 ambient interval".to_owned());
    };
    let deadline = start.as_micros() + 24 * MICROS_PER_HOUR;
    let op = OperationId::from_seed_and_step(OPERATION_SEED, 100);
    let anchor = engine.snapshot_anchor(&mut store, &mut sink).map_err(err)?;
    let recorded = RecordTime::new(deadline + 10, "sim_recovery_clock", 0).map_err(err)?;
    let attempt = RegisterPayload::Custody(CustodyEvent::MoveStorage {
        unit,
        holder,
        tag,
        to_location,
        holding_limit_hours,
        at: DcInstant::from_micros(deadline + 1),
    });
    let denied = engine
        .commit_event(&mut store, op, &attempt, recorded.clone(), &mut sink)
        .err()
        .ok_or("accepted overdue move")?;
    if (denied.code(), denied.exit_code()) != (122, 3)
        || engine.snapshot_anchor(&mut store, &mut sink).map_err(err)? != anchor
        || store.register_projection(&mut sink).map_err(err)?.state != before.state
    {
        return Err("refusal did not preserve the populated custody register".to_owned());
    }
    let at = DcInstant::from_micros(deadline + i64::from(late));
    let discrepancy_id = DiscrepancyId::mint(174);
    let recovery = [
        RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id,
            kind: DiscrepancyKind::RestoreGap,
            unit,
            at: DcInstant::from_micros(deadline - MICROS_PER_HOUR),
        }),
        RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
            discrepancy_id,
            unit,
            restored_holder: None,
            restored_location: Some(to_location),
            act_ref: Digest32::blake3(b"sim-s0-recovery"),
            at,
        }),
    ];
    engine
        .commit_batch(&mut store, op, &recovery, recorded, &mut sink)
        .map_err(err)?;
    let after = engine.snapshot_anchor(&mut store, &mut sink).map_err(err)?;
    if after == anchor {
        return Err("recovery did not commit".to_owned());
    }
    drop(store);
    let identity = StoreIdentity::new(
        WorldSelector::parse(WORLD).map_err(err)?.world().clone(),
        TenantId::mint(TENANT).map_err(err)?,
    );
    let mut reopened =
        FilesystemStore::open_read_only(&dir.join("ledger"), identity, cell_keys()).map_err(err)?;
    let replay =
        RegisterLedgerEngine::new(WorldKind::Sim, TenantId::mint(TENANT).map_err(err)?, EPOCH);
    let (_, view) = replay
        .verify_bit_identical_replay(&mut reopened, &after, &mut sink)
        .map_err(err)?;
    let current = view
        .state
        .units
        .get(&unit)
        .ok_or("recovered unit missing")?;
    if current
        .holding_breach
        .map(|b| (b.started_at, b.due_at.as_micros(), b.observed_at))
        != late.then_some((*start, deadline, at))
        || current.tag != tag
        || current.custody_since != at
        || !matches!(current.custody, CustodyState::InCustody { location, ambient_since: None, .. }
            if location == to_location)
        || view.state.refrigerated_occupancy(to_location.site) != 4
    {
        return Err("replay disagrees with the physical recovery".to_owned());
    }
    Ok(format!(
        r#"{{"world":"{WORLD}","unit":{},"due":{deadline},"observed":{},"late":{late},"code":{},"exit":{},"custody":"{}","digest":"{}"}}"#,
        unit.as_u64(),
        at.as_micros(),
        denied.code(),
        denied.exit_code(),
        view.state
            .cell_state_digest_v3(fdcare_world::registers::RegisterCellKind::Custody)
            .to_hex(),
        view.state.state_digest().to_hex(),
    ))
}

/// Entry point for `--m0-reads-custody-seed <dir> [--timely-recovery|--late-recovery]`.
pub fn run(args: &[String]) -> i32 {
    let result = match args {
        [dir] => seed(Path::new(dir)),
        [dir, option] if matches!(option.as_str(), "--timely-recovery" | "--late-recovery") => {
            provision(Path::new(dir), Some(option == "--late-recovery"))
        }
        _ => {
            eprintln!(
                "Usage: fdcare-lab --m0-reads-custody-seed <dir> [--timely-recovery|--late-recovery]"
            );
            return 2;
        }
    };
    match result {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(e) => {
            eprintln!("m0-reads-custody seed failed: {e}");
            5
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_recoveries_reopen_after_a_refused_proposal() {
        for late in [false, true] {
            let dir = std::env::temp_dir().join(format!(
                "fdcare-cold-{}-{late}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let summary = provision(&dir, Some(late)).unwrap();
            assert!(summary.contains(&format!(r#""late":{late},"code":122,"exit":3"#)));
            assert!(provision(&dir, Some(late)).is_err());
        }
    }

    #[test]
    fn seed_commits_the_s0_prefix_to_a_full_cooler_once() {
        // The store refuses a root with `..` components, as the xtask fixture's canonical root has none.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let dir = root.join("target/test-tmp").join(format!(
            "lab-m0-reads-custody-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let summary = seed(&dir).unwrap_or_else(|e| panic!("seed: {e}"));
        assert!(summary.contains("\"events\":\"10\""), "{summary}");
        assert!(summary.contains("\"rated_bays\":\"4\",\"refrigerated\":\"4\""), "{summary}");

        let mut store = FilesystemStore::open_read_only(
            &dir.join("ledger"),
            StoreIdentity::new(
                WorldSelector::parse(WORLD).unwrap().world().clone(),
                TenantId::mint(TENANT).unwrap(),
            ),
            cell_keys(),
        )
        .unwrap();
        let view = store.register_projection(&mut NoopTraceSink).unwrap();
        assert_eq!(view.state.cases.len(), 4);
        assert!(view.state.units.values().all(|u| matches!(
            u.custody,
            CustodyState::InCustody { ambient_since: None, .. }
        )));
        assert!(view.high_water_mark.hwm(CellId::OperationJournal).is_some());
        assert!(seed(&dir).is_err(), "a second seed refuses");
        assert_eq!(run(&[]), 2);
    }

    #[test]
    fn the_prefix_ends_at_the_first_move_into_refrigeration() {
        let events = s0_events_through_cooler_full().unwrap();
        assert_eq!(events.len(), 10);
        assert!(matches!(
            events.last(),
            Some(RegisterPayload::Custody(CustodyEvent::MoveStorage { .. }))
        ));
        assert!(events.iter().all(|e| event_instant(e).is_ok()));
    }
}
