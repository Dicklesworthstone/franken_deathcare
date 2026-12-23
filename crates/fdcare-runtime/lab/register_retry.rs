//! A dropped response and a second independent income event in one private
//! Sim partition. No external input supplies a trust, amount or authority.
use std::path::Path;

use fdcare_core::ids::{Digest32, EditionId, RoleId, SiteId, TenantId, TrustId, WorldKind};
use fdcare_core::money::{FaUnitRef, Money};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::read_cas_verified;
use fdcare_ledger::ledger::{
    Anchor, CellId, CommitDecision, NoopTraceSink, OperationId, PlannedOpEnvelope, RecordTime,
};
use fdcare_ledger::registers::{RegisterLedgerEngine, RegisterLedgerError};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::WorldSelector;
use fdcare_world::registers::{RegisterPayload, TrustEvent, TrustKindTag};

use crate::m0_reads_custody::cell_keys;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const WORLD: &str = "sim:W-retry";
const SEED: u64 = 190;

fn tenant() -> Result<TenantId> {
    Ok(TenantId::mint("operator-retry").map_err(|e| e.to_string())?)
}

fn identity() -> Result<StoreIdentity> {
    let selector = WorldSelector::parse(WORLD).map_err(|e| e.to_string())?;
    Ok(StoreIdentity::new(selector.world().clone(), tenant()?))
}

fn engine() -> Result<RegisterLedgerEngine> {
    Ok(RegisterLedgerEngine::new(WorldKind::Sim, tenant()?, 1))
}

fn gain(amount: i128) -> RegisterPayload {
    RegisterPayload::Trust(TrustEvent::RecordIncomeOrGain {
        trust: TrustId::mint(81),
        signed_amount: Money::from_minor(FaUnitRef::usd(), amount),
        flow_source_digest: Digest32::blake3(b"sim-income-source"),
        at: DcInstant::from_micros(2),
    })
}

fn read(dir: &Path) -> Result<(Anchor, i128)> {
    let mut reader = FilesystemStore::open_read_only(dir, identity()?, cell_keys())?;
    let projection = reader.register_projection(&mut NoopTraceSink)?;
    let state = &projection.state;
    let trust = state
        .trusts
        .get(&TrustId::mint(81))
        .ok_or("trust missing on reopen")?;
    if trust.income_minor != trust.balance_minor() || trust.principal_minor != 0 {
        return Err("income and total balance disagree".into());
    }
    let anchor = engine()?.snapshot_anchor(&mut reader, &mut NoopTraceSink)?;
    let (_, replay) =
        engine()?.verify_bit_identical_replay(&mut reader, &anchor, &mut NoopTraceSink)?;
    if &replay.state != state {
        return Err("the independent Sim projections disagree".into());
    }
    Ok((anchor, trust.income_minor))
}

// Count the original identity, not the body digest. Both legitimate occurrences
// have the same amount, recorded time, flow source and canonical payload bytes.
fn inspect(dir: &Path, op: OperationId, original: &Anchor) -> Result<(usize, usize, i128)> {
    let mut store = FilesystemStore::open_read_only(dir, identity()?, cell_keys())?;
    let mut sink = NoopTraceSink;
    let ledger = engine()?;
    let reader = ledger.reader();
    let decisions =
        reader.read_committed_records(&mut store, CellId::OperationJournal, &mut sink)?;
    let postings = reader.read_committed_records(&mut store, CellId::Trust, &mut sink)?;
    if decisions.len() != 3 || postings.len() != 3 {
        return Err("expected establishment followed by two distinct gains".into());
    }
    let mut owned = Vec::new();
    for decision in &decisions {
        let bytes = read_cas_verified(
            &store,
            WorldKind::Sim,
            CellId::OperationJournal,
            decision.body,
        )?;
        let plan = PlannedOpEnvelope::decode_canonical(&bytes)?;
        if plan.entry.op == op && plan.entry.decision == CommitDecision::Committed {
            owned.push(decision.seq);
        }
    }
    let count = postings
        .iter()
        .filter(|record| {
            record
                .deps
                .iter()
                .any(|(cell, seq)| *cell == CellId::OperationJournal && owned.contains(seq))
        })
        .count();
    if owned.as_slice() != [1] || count != 1 || postings[1].body != postings[2].body {
        return Err("the two identical gains do not each have one owning decision".into());
    }
    let (_, replay) = ledger.verify_bit_identical_replay(&mut store, original, &mut sink)?;
    let historical = replay
        .state
        .trusts
        .get(&TrustId::mint(81))
        .ok_or("historical trust missing")?;
    Ok((owned.len(), count, historical.income_minor))
}

fn probe(dir: &Path) -> Result<String> {
    let mut store = FilesystemStore::create(dir, identity()?, cell_keys())?;
    let mut sink = NoopTraceSink;
    let mut writer = engine()?;
    writer.commit_event(
        &mut store,
        OperationId::from_seed_and_step(SEED, 1),
        &RegisterPayload::Trust(TrustEvent::EstablishTrust {
            trust: TrustId::mint(81),
            kind: TrustKindTag::PerpetualCare,
            site: SiteId::mint(3),
            edition: EditionId::mint("ED-US-TX-HOLDING-2026-V1").map_err(|e| e.to_string())?,
            trustee_role: RoleId::mint("corporate_trustee").map_err(|e| e.to_string())?,
            currency: FaUnitRef::usd(),
            at: DcInstant::from_micros(1),
        }),
        RecordTime::new(1, "sim_retry", 0)?,
        &mut sink,
    )?;
    let op = OperationId::from_seed_and_step(SEED, 2);
    let recorded = RecordTime::new(2, "sim_retry", 0)?;
    // Lose the caller's reply. The next engine sees no prior in-memory state.
    writer.commit_event(&mut store, op, &gain(5_000), recorded.clone(), &mut sink)?;
    drop(store);
    let (before, first) = read(dir)?;
    let mut restarted = FilesystemStore::open_read_write(dir, identity()?, cell_keys())?;
    let retry = engine()?.commit_event(
        &mut restarted,
        op,
        &gain(5_000),
        recorded.clone(),
        &mut sink,
    )?;
    drop(restarted);
    let (after, retried) = read(dir)?;
    let heads = |a: &Anchor| (a.hwm(CellId::OperationJournal), a.hwm(CellId::Trust));
    let (Some((journal, journal_digest)), Some((trust, trust_digest))) = heads(&before) else {
        return Err("missing journal or dependent head".into());
    };
    if first != 5_000 || retried != first || before != after {
        return Err(format!("lost reply changed committed state: first={first} retry={retried} journal={journal}->{:?} trust={trust}->{:?}",
            after.hwm(CellId::OperationJournal).map(|p| p.0), after.hwm(CellId::Trust).map(|p| p.0)).into());
    }
    if retry.journal_entry.op != op
        || retry.journal_entry.seq != journal
        || retry.opj_record.digest != journal_digest
        || retry.published_records.len() != 1
        || retry.published_records[0].digest != trust_digest
    {
        return Err("repeated result is not linked to the original decision".into());
    }
    let mut next = FilesystemStore::open_read_write(dir, identity()?, cell_keys())?;
    let independent_op = OperationId::from_seed_and_step(SEED, 3);
    engine()?.commit_event(
        &mut next,
        independent_op,
        &gain(5_000),
        recorded.clone(),
        &mut sink,
    )?;
    let Err(RegisterLedgerError::Ledger(conflict)) =
        engine()?.commit_event(&mut next, op, &gain(5_001), recorded.clone(), &mut sink)
    else {
        return Err("changed gain did not refuse on the current read vector".into());
    };
    let refusal = conflict.code();
    let refusal_exit = conflict.exit_code();
    if (refusal, refusal_exit) != (231, 6) {
        return Err(conflict.into());
    }
    let fix = fdcare_claim::envelope::JsonValue::Str(conflict.fix()).to_canonical_json();
    let historical = engine()?.commit_event(&mut next, op, &gain(5_000), recorded, &mut sink)?;
    if historical != retry {
        return Err("a later operation changed the original receipt".into());
    }
    drop(next);
    let (final_heads, independent) = read(dir)?;
    if independent != 10_000
        || final_heads.hwm(CellId::OperationJournal).map(|p| p.0) != Some(journal + 1)
        || final_heads.hwm(CellId::Trust).map(|p| p.0) != Some(trust + 1)
    {
        return Err("the independent occurrence failed to post once".into());
    }
    let (decisions, publications, at_original) = inspect(dir, op, &before)?;
    if at_original != first {
        return Err("historic income changed after a later posting".into());
    }
    Ok(format!(
        concat!(
            r#"{{"world":"{}","seed":{},"first":{},"retried":{},"independent":{},"at_original":{},"#,
            r#""operation":"{}","independent_operation":"{}","journal":"{}","trust":"{}","#,
            r#""decisions":{},"publications":{},"conflict":{},"conflict_exit":{},"fix":{}}}"#
        ),
        WORLD,
        SEED,
        first,
        retried,
        independent,
        at_original,
        op.0.to_hex(),
        independent_op.0.to_hex(),
        journal_digest.to_hex(),
        trust_digest.to_hex(),
        decisions,
        publications,
        refusal,
        refusal_exit,
        fix,
    ))
}

pub fn run(args: &[String]) -> i32 {
    let dir = match args {
        [dir] => Path::new(dir).to_path_buf(),
        [] => std::env::temp_dir().join(format!(
            "fdcare-retry-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        )),
        _ => {
            eprintln!("Usage: fdcare-lab --register-operation-retry [new Sim partition directory]");
            return 2;
        }
    };
    match probe(&dir) {
        Ok(summary) => {
            println!("{summary}");
            0
        }
        Err(err) => {
            eprintln!("register retry probe failed: {err}");
            5
        }
    }
}
