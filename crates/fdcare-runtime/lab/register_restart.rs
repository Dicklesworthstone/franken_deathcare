//! A single phase of the register restart trial per process. All events
//! (including synthetic observations of reserved acts) are fixed Sim inputs.
//! No arguments supply payloads, identities, amounts or authority.

use std::fs;
use std::path::Path;

use fdcare_core::ids::{SiteId, TenantId, TrustId, WorldKind};
use fdcare_core::kernelctl::KernelRegistry;
use fdcare_core::registry::Milestone;
use fdcare_ledger::cert::{GitRev, SeedPlanId, TargetTriple, ToolchainId};
use fdcare_ledger::ledger::{
    Anchor, CellId, LedgerRefusal, NoopTraceSink, OperationId, RecordTime, Store, verify_cell,
};
use fdcare_ledger::registers::{RegisterLedgerEngine, RegisterLedgerError};
use fdcare_ledger::replay::certified::{
    LEDGER_PROJECTION_KERNEL_IDS, ReplayBuild, replay_and_certify, store_replay_certificate,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::WorldSelector;

use crate::m0_reads_custody::{TENANT, WORLD, cell_keys, create_empty};

// Only these two test binaries compile the fixed observations. Neither
// depends on the other's store implementation.
#[path = "../../fdcare-world/tests/support/register_restart.rs"]
mod inputs;
use inputs::{DEFECTS, History, SEED, at, input_id};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const SIM: WorldKind = WorldKind::Sim;
const JOURNAL: CellId = CellId::OperationJournal;
const CUT: usize = 8; // Through the deposit, before the draw or custody publications.

fn open(dir: &Path, writer: bool) -> Result<FilesystemStore> {
    let identity = StoreIdentity::new(
        WorldSelector::parse(WORLD)?.world().clone(),
        TenantId::mint(TENANT)?,
    );
    let base = dir.join("ledger");
    Ok(if writer {
        FilesystemStore::open_read_write(&base, identity, cell_keys())?
    } else {
        FilesystemStore::open_read_only(&base, identity, cell_keys())?
    })
}

fn engine() -> Result<RegisterLedgerEngine> {
    Ok(RegisterLedgerEngine::new(SIM, TenantId::mint(TENANT)?, 1))
}

fn op(step: u64) -> OperationId {
    OperationId::from_seed_and_step(SEED, step)
}

fn recorded(hour: i64) -> Result<RecordTime> {
    Ok(RecordTime::new(
        at(hour).as_micros(),
        "sim_virtual_clock",
        0,
    )?)
}

// Compare the entire native projection to both the typed input and the
// ledger's independent cold fold. A summary digest alone is insufficient.
fn verify(store: &mut FilesystemStore, history: &History, decisions: usize) -> Result<Anchor> {
    let mut sink = NoopTraceSink;
    let reader = engine()?;
    // A snapshot follows caller cell order. Replay and receipts use wire order.
    let mut anchor = reader.snapshot_anchor(store, &mut sink)?;
    anchor.0.sort_by_key(|entry| entry.0);
    let view = store.register_projection(&mut sink)?;
    let (_, replay) = reader.verify_bit_identical_replay(store, &anchor, &mut sink)?;
    if view.high_water_mark != anchor
        || replay.high_water_mark != anchor
        || view.state != replay.state
    {
        return Err("native readers disagree on the committed register cut".into());
    }
    view.state
        .compare_state(&history.projected(decisions)?)
        .map_err(|cell| format!("native register mismatch in {}", cell.canonical_id()))?;
    Ok(anchor)
}

/// Persist part of the actual next journal frame without making a decision.
/// This is a different crash from losing a dependency after journal commit.
fn tear(store: &mut FilesystemStore, clean: &Path, history: &History) -> Result<usize> {
    verify(store, history, 1)?;
    let mut control = open(clean, false)?;
    verify(&mut control, history, 2)?;
    let prefix = store.read_segment_bytes(SIM, JOURNAL, 1)?;
    let bytes = control.read_segment_bytes(SIM, JOURNAL, 1)?;
    let frame = bytes
        .strip_prefix(prefix.as_slice())
        .ok_or("different committed journal prefix")?;
    if frame.len() < 2 {
        return Err("no settlement frame to interrupt".into());
    }
    let partial = &frame[..frame.len() / 2];
    let lease = store.acquire_writer_lease(SIM, JOURNAL, 1)?;
    let result = store
        .append_segment_bytes(SIM, JOURNAL, 1, partial)
        .and_then(|()| store.fsync_segment(SIM, JOURNAL, 1));
    let released = store.release_writer_lease(lease);
    result?;
    released?;
    Ok(partial.len())
}

fn reopen_torn(store: &mut FilesystemStore, history: &History) -> Result<usize> {
    let mut sink = NoopTraceSink;
    let before = verify_cell(store, SIM, JOURNAL, 1, &mut sink)?;
    if before.uncommitted_tail_bytes == 0 || before.record_count != 1 {
        return Err("expected an uncommitted journal tail".into());
    }
    verify(store, history, 1)?;
    let repaired = store.recover(JOURNAL, 1, &mut sink)?;
    if repaired.abandoned_tail_bytes != before.uncommitted_tail_bytes
        || repaired.record_count != 1
        || repaired.recovered_head != before.head
        || verify_cell(store, SIM, JOURNAL, 1, &mut sink)?.uncommitted_tail_bytes != 0
    {
        return Err("tail recovery changed committed history".into());
    }
    Ok(repaired.abandoned_tail_bytes)
}

fn pending(store: &mut FilesystemStore, clean: &Path, history: &History) -> Result<()> {
    let mut sink = NoopTraceSink;
    let mut control = open(clean, false)?;
    let settled = verify(&mut control, history, 2)?;
    let cut = engine()?.snapshot_anchor(store, &mut sink)?;
    // The decision, sale and performed match are durable. The trust has
    // just received the deposit. No new custody record has been published.
    for (cell, seq, _) in &settled.0 {
        let (published, _) = cut.hwm(*cell).ok_or("missing cell at publication cut")?;
        let missing = match cell {
            CellId::Trust => 1,
            CellId::Custody => 3,
            _ => 0,
        };
        let bytes = store.read_segment_bytes(SIM, *cell, 1)?;
        let reference = control.read_segment_bytes(SIM, *cell, 1)?;
        if published.checked_add(missing) != Some(*seq)
            || !reference.starts_with(&bytes)
            || (reference.len() == bytes.len()) != (missing == 0)
        {
            return Err("interruption did not preserve the expected publication prefix".into());
        }
    }
    let partial = store
        .register_projection(&mut sink)
        .err()
        .ok_or("published a partial register view")?;
    if (partial.code(), partial.exit_code()) != (121, 3) {
        return Err(partial.into());
    }
    let retry = engine()?
        .commit_batch(store, op(2), &history.settle, recorded(8)?, &mut sink)
        .err()
        .ok_or("retried a decision with missing publications")?;
    if (retry.code(), retry.exit_code()) != (231, 6) {
        return Err(retry.into());
    }
    Ok(())
}

fn certify(
    store: &mut FilesystemStore,
    anchor: &Anchor,
    registries: &Path,
    revision: &str,
) -> Result<String> {
    let registry = KernelRegistry::from_toml(
        &fs::read_to_string(registries.join("kernels.toml"))?,
        &fs::read_to_string(registries.join("lifts.toml"))?,
        Milestone::M0,
    )?;
    let build = ReplayBuild {
        code_rev: GitRev::parse(&format!("sim-source-{revision}"))?,
        toolchain: ToolchainId::parse("nightly-2026-08-31")?,
        target: TargetTriple::parse("fixture-unrecorded")?,
        seed_plan: SeedPlanId::parse("register-restart-185")?,
    };
    let (replay, cert, bytes) = replay_and_certify(
        store,
        SIM,
        anchor,
        &LEDGER_PROJECTION_KERNEL_IDS,
        &registry,
        &build,
        &mut NoopTraceSink,
    )?;
    let digest = store_replay_certificate(store, SIM, &cert, &bytes)?;
    Ok(format!(
        r#","certificate":"{}","output":"{}","records":{}"#,
        digest.to_hex(),
        replay.combined_digest.to_hex(),
        replay.replayed_records
    ))
}

fn execute(phase: &str, dir: &Path, other: Option<&Path>) -> Result<Option<String>> {
    if !dir.is_absolute() || other.is_some_and(|path| !path.is_absolute()) {
        return Err("restart trial needs explicit absolute directories".into());
    }
    let history = History::new()?;
    let revision = inputs::revision();
    let mut store = if phase == "seed" {
        if dir.exists() {
            return Err("each arm requires a new Sim directory".into());
        }
        create_empty(dir)?
    } else {
        open(dir, !matches!(phase, "prefix" | "settled" | "final"))?
    };
    let mut sink = NoopTraceSink;
    let mut writer = engine()?;
    let mut extra = String::new();
    let decisions = match phase {
        "seed" => {
            writer.commit_batch(&mut store, op(1), &history.prefix, recorded(4)?, &mut sink)?;
            1
        }
        "prefix" => 1,
        "tear" => {
            let bytes = tear(&mut store, other.ok_or("missing clean arm")?, &history)?;
            extra = format!(r#","torn":{bytes}"#);
            1
        }
        "repair" => {
            let bytes = reopen_torn(&mut store, &history)?;
            extra = format!(r#","abandoned":{bytes}"#);
            1
        }
        "lose-reply" => {
            verify(&mut store, &history, 1)?;
            writer.commit_batch(&mut store, op(2), &history.settle, recorded(8)?, &mut sink)?;
            // No receipt or report reaches the caller. A new process must
            // resolve the original operation from the persisted decision.
            return Ok(None);
        }
        "interrupt" => {
            verify(&mut store, &history, 1)?;
            let err = writer
                .commit_batch_with_crash_after_publishes(
                    &mut store,
                    op(2),
                    &history.settle,
                    recorded(8)?,
                    CUT,
                    &mut sink,
                )
                .err()
                .ok_or("publication cut completed")?;
            if !matches!(
                &err,
                RegisterLedgerError::Ledger(LedgerRefusal::StoreIo {
                    op: "sequencer_publish_cell",
                    ..
                })
            ) || (err.code(), err.exit_code()) != (235, 8)
            {
                return Err(err.into());
            }
            return Ok(Some(format!(
                r#"{{"interrupted":{CUT},"refusal":{},"exit":{}}}"#,
                err.code(),
                err.exit_code()
            )));
        }
        "republish" | "again" => {
            let missing = if phase == "republish" {
                pending(&mut store, other.ok_or("missing clean arm")?, &history)?;
                history.settle.len() - CUT
            } else {
                verify(&mut store, &history, 2)?;
                0
            };
            let result = writer.recover_and_republish(&mut store, &mut sink)?;
            if result.committed_entries != 2
                || result.already_published_writes
                    != history.prefix.len() + history.settle.len() - missing
                || result.republished_writes != missing
                || result.closed_anchor.to_anchor_ref()?
                    != writer
                        .snapshot_anchor(&mut store, &mut sink)?
                        .to_anchor_ref()?
            {
                return Err("incorrect publication recovery counts or heads".into());
            }
            extra = format!(
                r#","republished":{},"present":{}"#,
                result.republished_writes, result.already_published_writes
            );
            2
        }
        "settled" => 2,
        "retry" | "historical" => {
            let n = if phase == "retry" { 2 } else { 3 };
            let before = verify(&mut store, &history, n)?;
            if n == 3 {
                let independent = writer.commit_batch(
                    &mut store,
                    op(3),
                    &history.recovery,
                    recorded(25)?,
                    &mut sink,
                )?;
                if independent.journal_entry.op != op(3)
                    || before.hwm(JOURNAL) != Some((2, independent.opj_record.digest))
                    || independent.published_records.len() != history.recovery.len()
                    || independent.closed_anchor.hwm(CellId::Custody) != before.hwm(CellId::Custody)
                {
                    return Err("independent retry lost its recovery receipt".into());
                }
            }
            let receipt =
                writer.commit_batch(&mut store, op(2), &history.settle, recorded(8)?, &mut sink)?;
            let conflict = writer
                .commit_batch(
                    &mut store,
                    op(2),
                    &history.change("conflict")?,
                    recorded(8)?,
                    &mut sink,
                )
                .err()
                .ok_or("accepted different funding under the committed identity")?;
            if receipt.journal_entry.op != op(2)
                || receipt.journal_entry.seq != 1
                || receipt.published_records.len() != history.settle.len()
                || (conflict.code(), conflict.exit_code()) != (231, 6)
                || before.to_anchor_ref()?
                    != writer
                        .snapshot_anchor(&mut store, &mut sink)?
                        .to_anchor_ref()?
                || receipt.closed_anchor.hwm(JOURNAL) != Some((1, receipt.opj_record.digest))
            {
                return Err("retry changed its decision, publications or heads".into());
            }
            let (_, original) = writer.verify_bit_identical_replay(
                &mut store,
                &receipt.closed_anchor,
                &mut sink,
            )?;
            if original.state != history.projected(2)? {
                return Err("lost the original five-cell receipt".into());
            }
            extra = format!(
                r#","receipt":"{}","decision":"{}","conflict":{},"conflict_exit":{}"#,
                receipt.closed_anchor.to_anchor_ref()?,
                receipt.opj_record.digest.to_hex(),
                conflict.code(),
                conflict.exit_code()
            );
            n
        }
        "recover-unit" => {
            verify(&mut store, &history, 2)?;
            writer.commit_batch(
                &mut store,
                op(3),
                &history.recovery,
                recorded(25)?,
                &mut sink,
            )?;
            3
        }
        "certify" => {
            let anchor = verify(&mut store, &history, 3)?;
            extra = certify(
                &mut store,
                &anchor,
                other.ok_or("missing registries")?,
                &revision,
            )?;
            3
        }
        "final" => 3,
        name => {
            let &(_, code, exit) = DEFECTS
                .iter()
                .find(|d| d.0 == name)
                .ok_or("unknown restart phase")?;
            let proposal = history.change(name)?;
            let before = verify(&mut store, &history, 1)?;
            let failure = writer
                .commit_batch(&mut store, op(2), &proposal, recorded(8)?, &mut sink)
                .err()
                .ok_or("accepted defective operation")?;
            // The sequencer screens canonical contract bodies before it
            // hands a request to the register's domain preview.
            let expected_layer = match name {
                "cohort" => matches!(
                    &failure,
                    RegisterLedgerError::Ledger(LedgerRefusal::CohortKeyPiiField { at: None })
                ),
                _ => matches!(&failure, RegisterLedgerError::Domain(_)),
            };
            if (failure.code(), failure.exit_code()) != (code, exit)
                || !expected_layer
                || before.to_anchor_ref()?
                    != writer
                        .snapshot_anchor(&mut store, &mut sink)?
                        .to_anchor_ref()?
            {
                return Err(format!(
                    "unexpected refusal or changed heads for {name} (code {})",
                    failure.code()
                )
                .into());
            }
            extra = format!(
                r#","refusal":{},"exit":{},"proposal":"{}""#,
                failure.code(),
                failure.exit_code(),
                input_id(&proposal)
            );
            1
        }
    };
    let anchor = verify(&mut store, &history, decisions)?;
    let input = input_id(&history.settle);
    let state = store.register_projection(&mut sink)?.state;
    let account = state
        .trusts
        .get(&TrustId::mint(inputs::ACCOUNT))
        .ok_or("missing care account")?;
    let balance = account.checked_balance_minor().ok_or("balance overflow")?;
    let available = account.checked_spendable_minor().ok_or("income overflow")?;
    let occupied = state.refrigerated_occupancy(SiteId::mint(inputs::SITE));
    let records: u64 = anchor.0.iter().map(|(_, seq, _)| seq + 1).sum();
    Ok(Some(format!(
        r#"{{"world":"{WORLD}","seed":{SEED},"lab":"{revision}","input":"{input}","balance":{balance},"available":{available},"refrigerated":{occupied},"total":{records},"anchor":"{}"{extra}}}"#,
        anchor.to_anchor_ref()?
    )))
}

pub fn run(args: &[String]) -> i32 {
    let (phase, dir, other) = match args {
        [phase, dir] if !matches!(phase.as_str(), "tear" | "republish" | "certify") => {
            (phase, dir, None)
        }
        [phase, dir, other] if matches!(phase.as_str(), "tear" | "republish" | "certify") => {
            (phase, dir, Some(Path::new(other)))
        }
        _ => return 2,
    };
    match execute(phase, Path::new(dir), other) {
        Ok(report) => {
            if let Some(report) = report {
                println!("{report}");
            }
            0
        }
        Err(error) => {
            eprintln!("register restart ({phase}) failed: {error}");
            5
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_lab_takes_only_fixed_phases_and_cannot_overwrite_a_partition() {
        assert_eq!(run(&[]), 2);
        assert_eq!(
            run(&["seed".into(), "path".into(), "arbitrary-input".into()]),
            2
        );
        assert_eq!(run(&["tear".into(), "missing-control".into()]), 2);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let dir = root.join("target/test-tmp").join(format!(
            "lab-restart-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let first = execute("seed", &dir, None).unwrap();
        assert!(first.is_some());
        assert!(execute("seed", &dir, None).is_err());
        assert!(execute("repair", &dir, None).is_err());
        assert!(execute("unknown", &dir, None).is_err());
        assert_eq!(execute("prefix", &dir, None).unwrap(), first);
        assert!(execute("lose-reply", &dir, None).unwrap().is_none());
        assert_ne!(execute("settled", &dir, None).unwrap(), first);
        assert!(execute("lose-reply", &dir, None).is_err());
        let retry = execute("retry", &dir, None).unwrap().unwrap();
        assert!(retry.contains("\"conflict\":231"));
        assert!(retry.contains("\"conflict_exit\":6"));
        assert_eq!(execute("retry", &dir, None).unwrap(), Some(retry));
    }
}
