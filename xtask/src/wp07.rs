//! `e2e:wp-07-m0` (bead 1.85): the forecast ledger, its witness, its tape and its scores as one.
//!
//! Each part has a scenario of its own (`anchor`, `tape-register`, `forecast-register`,
//! `kpi-register`, `scalar-goldens`). Here they share the store that `forecast-register-fixture`
//! seeds, and each works on what the one before it filed: the witness is given for the registration
//! found in the files, the ledger takes the bound of that very receipt, the score that `fdcare`
//! prints is worked out again from the stored distribution, and its text is what the scalar reader
//! gets. The files are read here frame by frame. Whatever would change them (a torn write, a second
//! witness, another lane, a refusal) is done to a copy in memory, and at the end the files must still
//! begin with the bytes they had at the start.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, ForecastId, MeasurandId, TenantId, VintageSplitId, WorldKind};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::rights::SourceRights;
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::{CasError, DataShape, DocRef, MetadataContract, Url};
use fdcare_ledger::forecast::{
    self, CommittedForecast, FiltrationSpec, ForecastAssessment, ForecastDistribution,
    ForecastPurpose, ForecastRecord, ForecastRefusal, ForecastRegistry,
    ForecastRegistryProjectionKernel, SlotId, TestRegime, WitnessTimeBound,
    validate_skill_claim_wording,
};
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, CommitSequencer, CommittedHead, Frame, GENESIS_PREV,
    InMemoryFaultStore, InvariantScopeId, LedgerReader, LedgerRecord, LedgerRefusal, LedgerWriter,
    NoopTraceSink, OperationId, PlannedCellWrite, RecordKind, RecordTime, RegistrationPayload,
    ResolutionPayload, SegmentHeader, SequencedOperationRequest, Store, StoreFault, StoreOp,
    WitnessedState, record_bytes_digest, recover_cell,
};
use fdcare_ledger::replay::{
    AuthorityBasis, ForecastProjectionKernel, ProjectionHandle, ReplayKernel, ReplayResult,
    replay_at_anchor, require_ledger_authority, verify_replay_match,
};
use fdcare_ledger::scalar::{CanonicalF64, ScalarRefusal, SignedZeroPolicy, parse_text_f64};
use fdcare_ledger::score::{
    NoopScoreTraceSink, ScoreRefusal, evaluate_clipping_counterexample_witness, neg_ln_nanos,
};
use fdcare_ledger::tape::{
    FMT_TAPE_MAGIC, Resolution, Section10Lane, StalenessMonitor, TapeEntry, TapeProjectionKernel,
    TapeRefusal, TapeRegistry,
};
use fdcare_ledger::witness::{
    AnchorFreshness, BatchEligibility, CutoffSpec, NullWitnessTraceSink,
    RegistrationBatchCommitment, WitnessReceipt, WitnessRefusal, assess_batch_eligibility,
    high_water_witness_for_receipt, verify_witness_receipt_against_ledger,
};

use crate::anchor::{self, AnchorScratchGuard, SIM_STANDIN_REMOTE_URI, sim_shim_verifier_key};
use crate::atlas::{at, text, verdict};
use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};
use crate::forecast_register::{FRESH_EPOCH, invoke_fdcare};
use crate::wp09::{answered, list, only, stated};

const SIM: WorldKind = WorldKind::Sim;
const CELLS: [CellId; 2] = [CellId::Forecast, CellId::Tape];
const STORE: &str = "forecast-register/ledger";
/// What one phase files for a later one.
const DIR: &str = "wp07";
/// When a score is asked for: 40,000 seconds after the captures.
const FRESH_SECS: i64 = 8_640_000;
/// The witness last looked at 1,100 s. It took the first receipt well before the cutoff at 2,000 s,
/// the second exactly then.
const PRIOR_SECS: i64 = 1_100;
const EARLY_SECS: i64 = 1_200;
/// Every durable step of an append, in its order.
const BARRIERS: [StoreOp; 7] = [
    StoreOp::PutCas,
    StoreOp::FsyncCas,
    StoreOp::AppendSegment,
    StoreOp::FsyncSegment,
    StoreOp::WriteHead,
    StoreOp::FsyncHead,
    StoreOp::FsyncDir,
];
/// Refusals of the libraries: code, exit, what was tried, and the forecast records that are in the
/// ledger afterwards. Four were seeded; a case that needs another registration has two more.
const REFUSALS: [(u16, i32, &str, i128); 22] = [
    (215, 7, "identifier", 4),
    (216, 7, "unlabelled-keys", 4),
    (220, 3, "unregistered", 4),
    (223, 3, "precision", 6),
    (224, 3, "hindcast", 4),
    (225, 3, "secondary-view", 6),
    (227, 3, "mixed-regime", 4),
    (229, 3, "unqualified-claim", 4),
    (230, 6, "edited", 4),
    (231, 6, "stale-basis", 6),
    (232, 6, "dangling", 4),
    (233, 6, "restored-too-old", 4),
    (235, 8, "changed-byte", 4),
    (236, 8, "forgetful-replay", 4),
    (238, 8, "forged-field", 4),
    (239, 8, "changed-batch", 4),
    (243, 3, "projection", 4),
    (244, 3, "other-world", 4),
    (247, 3, "marginal-null", 4),
    (248, 3, "not-a-number", 4),
    (257, 7, "excluded-source", 4),
    (618, 7, "sealed-cell", 4),
];
const USAGE: &str = "Usage: xtask wp07-fixture <chain|recovery|journal|anchor|tape|closed-cut|formats|loss|scalar|append-only|neg-246|neg-CODE>\n";

type Output = (i32, String, String);
type Facts = Vec<(&'static str, JsonValue)>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Why something was refused: with the code and exit of the library that did it, or with neither if
/// the scenario itself went wrong.
#[derive(Debug)]
struct Refused {
    code: Option<(u16, u8)>,
    detail: String,
}

macro_rules! refusals_of {
    ($($library:ty),+) => {$(
        impl From<$library> for Refused {
            fn from(refusal: $library) -> Self {
                Self {
                    code: Some((refusal.code(), refusal.exit_code())),
                    detail: refusal.to_string(),
                }
            }
        }
    )+};
}

refusals_of!(
    LedgerRefusal,
    CasError,
    ForecastRefusal,
    TapeRefusal,
    WitnessRefusal,
    ScalarRefusal,
    ScoreRefusal
);

impl From<String> for Refused {
    fn from(detail: String) -> Self {
        Self { code: None, detail }
    }
}

impl From<&str> for Refused {
    fn from(detail: &str) -> Self {
        detail.to_owned().into()
    }
}

/// The code of a refusal, 0 if there was none.
fn code_of<T>(result: Result<T, Refused>) -> Result<JsonValue, Refused> {
    match result {
        Ok(_) => Ok(JsonValue::Int(0)),
        Err(Refused {
            code: Some((code, _)),
            ..
        }) => Ok(JsonValue::Int(code.into())),
        Err(fault) => Err(fault),
    }
}

fn int(n: usize) -> JsonValue {
    JsonValue::Int(n as i128)
}

fn object(facts: Facts) -> JsonValue {
    JsonValue::Object(
        facts
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}

fn report(ok: bool, mut facts: Facts) -> Output {
    facts.push(("ok", JsonValue::Bool(ok)));
    verdict((ok, format!("{}\n", object(facts).to_canonical_json())))
}

// ---------------------------------------------------------------------------------------------
// The books, read without the ledger's reader
// ---------------------------------------------------------------------------------------------

/// One cell: its bytes, its records with their bodies, where each frame starts, and its last digest.
struct Books {
    bytes: Vec<u8>,
    records: Vec<(LedgerRecord, Vec<u8>)>,
    starts: Vec<usize>,
    head: Digest32,
}

/// Follow a segment from its header to its last byte. Every record must name the one before it, and
/// every body must have the digest its record gives.
fn follow(
    bytes: Vec<u8>,
    cell: CellId,
    body: impl Fn(Digest32) -> Result<Vec<u8>, String>,
) -> Result<Books, String> {
    let (header, mut rest) = SegmentHeader::decode_canonical(&bytes).map_err(err)?;
    if (header.cell, header.epoch) != (cell, 1) {
        return Err(format!("the segment of {cell} is of another cell or epoch"));
    }
    let (mut records, mut starts, mut head) = (Vec::new(), Vec::new(), GENESIS_PREV);
    while !rest.is_empty() {
        starts.push(bytes.len() - rest.len());
        let (frame, _, after) = Frame::decode_next(rest).map_err(err)?;
        let record = LedgerRecord::decode_canonical(&frame.record).map_err(err)?;
        let place = (cell, 1, records.len() as u64, head);
        if (record.cell, record.epoch, record.seq, record.prev) != place {
            return Err(format!("{cell} breaks after {} records", records.len()));
        }
        let content = body(record.body)?;
        if Digest32::blake3(&content) != record.body {
            return Err(format!("{cell}#{} has another body", record.seq));
        }
        head = record_bytes_digest(&frame.record);
        records.push((record, content));
        rest = after;
    }
    if records.is_empty() {
        return Err(format!("{cell} is empty"));
    }
    Ok(Books {
        bytes,
        records,
        starts,
        head,
    })
}

fn partition(root: &Path) -> Result<PathBuf, String> {
    let store = root.join(STORE);
    let mut found: Vec<PathBuf> = fs::read_dir(&store)
        .map_err(|e| format!("nothing was seeded at {STORE}: {e}"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.join("cells").is_dir())
        .collect();
    match (found.pop(), found.len()) {
        (Some(only), 0) => Ok(only),
        _ => Err(format!("{STORE} should hold one partition")),
    }
}

/// The books of a cell as they are on disk.
fn on_disk(partition: &Path, cell: CellId) -> Result<Books, String> {
    let segment = format!("cells/{}/ep{:020}_seg{:020}.fdlg", cell.cli_slug(), 1, 0);
    let bytes = fs::read(partition.join(segment)).map_err(err)?;
    follow(bytes, cell, |digest| {
        fs::read(partition.join(format!("cas/{}.obj", digest.to_hex()))).map_err(err)
    })
}

/// The books of a cell of a copy.
fn in_copy(store: &InMemoryFaultStore, cell: CellId) -> Result<Books, String> {
    follow(store.raw_segment_bytes(SIM, cell, 1), cell, |digest| {
        store
            .read_cas_object(SIM, digest)
            .map_err(err)?
            .ok_or_else(|| format!("{cell} lost a body"))
    })
}

/// Both cells in memory under a key of its own, so that the files keep theirs.
fn copy(root: &Path) -> Result<InMemoryFaultStore, String> {
    let partition = partition(root)?;
    let mut store = InMemoryFaultStore::new(b"wp-07");
    for cell in CELLS {
        let books = on_disk(&partition, cell)?;
        for (record, body) in &books.records {
            store.put_cas_object(SIM, record.body, body).map_err(err)?;
            store.fsync_cas(SIM, record.body).map_err(err)?;
        }
        let key = store.cell_mac_key(SIM, cell).ok_or("the copy has no key")?;
        let last = books.records.len() as u64 - 1;
        let head = CommittedHead::new_authenticated(&key, SIM, cell, 1, last, books.head);
        store.set_raw_segment_bytes(SIM, cell, 1, books.bytes);
        store.write_committed_head(SIM, head).map_err(err)?;
    }
    Ok(store)
}

/// Whether the registration that was seeded precedes its cutoff, going by the stored bytes alone:
/// the clock's upper bound, the time the forecast states, and every witness of it.
fn before_cutoff(store: &InMemoryFaultStore) -> Result<bool, String> {
    let books = in_copy(store, CellId::Forecast)?;
    let (record, body) = books
        .records
        .iter()
        .find(|(record, _)| record.kind == RecordKind::Registration)
        .ok_or("nothing is registered")?;
    let stated = RegistrationPayload::decode_canonical(body).map_err(err)?;
    let mut latest = record
        .recorded
        .upper_bound_us()
        .max(stated.registered_at_us.into());
    for (witness, body) in &books.records {
        if witness.kind == RecordKind::Witness && witness.deps == [(CellId::Forecast, record.seq)] {
            let (_, bound) = WitnessTimeBound::decode_committed_bytes(body).map_err(err)?;
            latest = latest.max(bound.accepted_hi.as_micros().into());
        }
    }
    Ok(latest < i128::from(stated.availability_cutoff_lo_us))
}

// ---------------------------------------------------------------------------------------------
// What the libraries do with a copy
// ---------------------------------------------------------------------------------------------

fn clock(at: DcInstant) -> Result<RecordTime, Refused> {
    Ok(RecordTime::new(at.as_micros(), "sim-clock", 0)?)
}

fn seconds(at: i64) -> Result<DcInstant, String> {
    DcInstant::from_secs(at).map_err(err)
}

/// The dependency-closed cut of now.
fn cut(store: &mut InMemoryFaultStore) -> Result<Anchor, Refused> {
    Ok(LedgerReader::new(SIM).snapshot_closed_anchor(store, &CELLS, &mut NoopTraceSink)?)
}

/// The cut at which the forecast had just been registered.
fn registration_cut(of: &CommittedForecast) -> Anchor {
    Anchor(vec![(CellId::Forecast, of.reg_seq, of.reg_record_digest)])
}

/// The one forecast the seed registered and resolved.
fn seeded(store: &mut InMemoryFaultStore) -> Result<CommittedForecast, Refused> {
    let registry = ForecastRegistry::open(store, SIM, &mut NoopTraceSink)?;
    registry
        .ledger_records()
        .into_iter()
        .min_by_key(|one| one.reg_seq)
        .cloned()
        .ok_or_else(|| "the seed has no forecast".into())
}

fn register(
    store: &mut InMemoryFaultStore,
    record: ForecastRecord,
    witness: Option<WitnessTimeBound>,
) -> Result<CommittedForecast, Refused> {
    let mut registry = ForecastRegistry::open(store, SIM, &mut NoopTraceSink)?;
    let mut writer = LedgerWriter::open(store, SIM, CellId::Forecast, 1, &mut NoopTraceSink)?;
    let recorded = clock(record.registered_at)?;
    let done = registry.register_prospective(
        store,
        &mut writer,
        record,
        witness,
        recorded,
        &mut NoopTraceSink,
    );
    writer.close(store)?;
    Ok(done?)
}

fn append(store: &mut InMemoryFaultStore, request: AppendRequest) -> Result<(), Refused> {
    let mut writer = LedgerWriter::open(store, SIM, CellId::Forecast, 1, &mut NoopTraceSink)?;
    let done = writer.append(store, request, &mut NoopTraceSink);
    writer.close(store)?;
    done?;
    Ok(())
}

fn note(body: &[u8], metadata: MetadataContract) -> Result<AppendRequest, Refused> {
    Ok(AppendRequest {
        world: SIM,
        kind: RecordKind::ClaimCommit,
        body_bytes: body.to_vec(),
        deps: Vec::new(),
        recorded: clock(seconds(FRESH_SECS)?)?,
        metadata,
        expected_seq: None,
    })
}

/// The mean loss of forecasts scored together against the tape of the copy.
fn score(store: &mut InMemoryFaultStore, ids: &[&ForecastId]) -> Result<i64, Refused> {
    let registry = ForecastRegistry::open(store, SIM, &mut NoopTraceSink)?;
    let tape = TapeRegistry::open(store, SIM, &mut NoopTraceSink)?;
    let max_age = Section10Lane::WonderProvisionalResidence.default_max_age();
    let ids: Vec<ForecastId> = ids.iter().copied().cloned().collect();
    let scored = registry.score_lane_author(
        &tape,
        &ids,
        seconds(FRESH_SECS)?,
        StalenessMonitor::new(max_age)?,
        &mut NoopTraceSink,
    )?;
    Ok(scored.mean_proper_loss_ppm)
}

/// What an assessment at `cut` calls the forecast.
fn eligibility(
    store: &mut InMemoryFaultStore,
    id: &ForecastId,
    cut: &Anchor,
) -> Result<JsonValue, Refused> {
    let registry = ForecastRegistry::new(SIM);
    let assessed = registry.assess_at_verified_cut(store, id, cut, &mut NoopTraceSink)?;
    Ok(JsonValue::str(format!("{:?}", assessed.eligible())))
}

fn replay(store: &mut InMemoryFaultStore, cut: &Anchor) -> Result<ReplayResult, Refused> {
    let mut forecasts = ForecastRegistryProjectionKernel::new();
    let mut tape = TapeProjectionKernel::new();
    Ok(replay_at_anchor(
        store,
        SIM,
        cut,
        &LedgerReader::new(SIM),
        &mut [&mut forecasts, &mut tape],
        &mut NoopTraceSink,
    )?)
}

fn slot(record: &ForecastRecord, name: &str) -> Result<ForecastRecord, Refused> {
    let mut other = record.clone();
    other.slot = SlotId::parse(name)?;
    Ok(other)
}

/// The same forecast for deaths by place of occurrence.
fn other_lane(record: &ForecastRecord) -> Result<ForecastRecord, Refused> {
    let mut other = record.clone();
    other.lane = Section10Lane::WonderProvisionalOccurrence.lane_id();
    other.segment.lane = other.lane.clone();
    other.measurand = MeasurandId::mint("deaths.provisional.occurrence").map_err(err)?;
    Ok(other)
}

// ---------------------------------------------------------------------------------------------
// BD-012 and BD-031: the chain, its recovery and its journal
// ---------------------------------------------------------------------------------------------

/// The compiled program must see the chain that the files hold, and the files are kept for the end.
fn chain(
    root: &Path,
    fdcare: impl Fn(&[&str]) -> Result<Output, String>,
) -> Result<Output, String> {
    let partition = partition(root)?;
    let head = answered(fdcare(&["ledger", "head"])?)?;
    let verified = answered(fdcare(&["ledger", "verify"])?)?;
    let mut ok = at(&verified, &["data", "verified"]) == Some(&JsonValue::Bool(true));
    let mut held = Vec::new();
    for cell in CELLS {
        let books = on_disk(&partition, cell)?;
        let count = books.records.len();
        let digest = books.head.to_hex();
        let of = |rows: &[JsonValue]| -> Result<JsonValue, String> {
            rows.iter()
                .find(|row| text(row, &["cell"]).is_ok_and(|id| id == cell.canonical_id()))
                .cloned()
                .ok_or_else(|| format!("fdcare does not list {cell}"))
        };
        let shown = of(list(&head, &["anchor", "heads"])?)?;
        ok &= at(&shown, &["seq"]) == Some(&int(count - 1)) && text(&shown, &["digest"])? == digest;
        let row = of(list(&verified, &["data", "cells"])?)?;
        ok &= text(&row, &["head_digest"])? == digest
            && text(&row, &["record_count"])? == count.to_string()
            && text(&row, &["uncommitted_tail_bytes"])? == "0";
        fs::create_dir_all(root.join(DIR)).map_err(err)?;
        fs::write(kept(root, cell), &books.bytes).map_err(err)?;
        held.push(int(count));
    }
    let [forecasts, tape] = held.as_slice() else {
        return Err("two cells were read".into());
    };
    Ok(report(
        ok,
        vec![
            ("forecast_records", forecasts.clone()),
            ("tape_records", tape.clone()),
        ],
    ))
}

fn kept(root: &Path, cell: CellId) -> PathBuf {
    root.join(DIR).join(format!("{}.fdlg", cell.cli_slug()))
}

/// Interrupt the next registration at every byte of its write and at every durable step of it.
fn recovery(original: &InMemoryFaultStore) -> Result<(bool, Facts), Refused> {
    let quiet = &mut NoopTraceSink;
    let mut first = original.clone();
    let closed = cut(&mut first)?;
    let replayed = replay(&mut first, &closed)?;
    let next = slot(&seeded(&mut first)?.record, "next-slot")?;
    let mut whole = original.clone();
    let done = register(&mut whole, next.clone(), None)?;
    let before = in_copy(original, CellId::Forecast)?;
    let after = whole.raw_segment_bytes(SIM, CellId::Forecast, 1);
    let tail = after
        .strip_prefix(before.bytes.as_slice())
        .ok_or("a registration rewrote what was there")?;
    let head = original.read_committed_head(SIM, CellId::Forecast)?;

    let mut recovered = 0;
    for torn in 1..=tail.len() {
        let mut store = original.clone();
        store.append_raw_tail(SIM, CellId::Forecast, 1, &tail[..torn]);
        let found = recover_cell(&mut store, SIM, CellId::Forecast, 1, quiet)?;
        recovered += usize::from(
            found.recovered_head == head
                && found.abandoned_tail_bytes == torn
                && store.raw_segment_bytes(SIM, CellId::Forecast, 1) == before.bytes,
        );
    }

    // A committed record that lost bytes is not a torn write, and nothing repairs it.
    let last = *before.starts.last().ok_or("no record")?;
    let lost = before.bytes.len() - last;
    let mut reported = 0;
    for length in last..before.bytes.len() {
        let mut store = original.clone();
        store.truncate_segment_raw(SIM, CellId::Forecast, 1, length);
        let refused = recover_cell(&mut store, SIM, CellId::Forecast, 1, quiet);
        reported += usize::from(refused.is_err_and(|refusal| refusal.code() == 235));
    }

    let [mut crashes, mut once, mut same, mut orphans] = [0; 4];
    for op in BARRIERS {
        for after_hits in [0, 1] {
            let mut store = original.clone();
            let mut registry = ForecastRegistry::open(&mut store, SIM, quiet)?;
            let mut writer = LedgerWriter::open(&mut store, SIM, CellId::Forecast, 1, quiet)?;
            store.set_fault(Some(StoreFault::FailOn { op, after_hits }));
            let recorded = clock(next.registered_at)?;
            if registry
                .register(&mut store, &mut writer, next.clone(), None, recorded, quiet)
                .is_ok()
            {
                return Err(format!("{op:?} was not interrupted").into());
            }
            crashes += 1;
            store.simulate_restart();
            recover_cell(&mut store, SIM, CellId::Forecast, 1, quiet)?;
            let again = register(&mut store, next.clone(), None)?;
            same +=
                usize::from(again.forecast_id == done.forecast_id && again.record == done.record);
            let books = in_copy(&store, CellId::Forecast)?;
            let registered = books
                .records
                .iter()
                .filter(|(record, body)| {
                    record.kind == RecordKind::Registration
                        && RegistrationPayload::decode_canonical(body)
                            .is_ok_and(|one| one.forecast_id == done.forecast_id.as_str())
                })
                .count();
            once += usize::from(registered == 1 && books.bytes.starts_with(&before.bytes));
            // The body was committed and its registration was not: the retry commits both again.
            orphans += usize::from(books.records.len() == before.records.len() + 3);
            verify_replay_match(&replayed, &replay(&mut store, &closed)?, quiet)?;
        }
    }
    let ok = recovered == tail.len() && reported == lost && once == crashes && same == crashes;
    Ok((
        ok,
        vec![
            ("torn_writes", int(tail.len())),
            ("torn_writes_recovered", int(recovered)),
            ("lost_bytes", int(lost)),
            ("lost_bytes_reported", int(reported)),
            ("crashes", int(crashes)),
            ("registered_once", int(once)),
            ("same_forecast", int(same)),
            ("bodies_left_over", int(orphans)),
        ],
    ))
}

/// A write to a cell that goes through the journal names the journal entry that allowed it.
fn journal(original: &InMemoryFaultStore) -> Result<(bool, Facts), Refused> {
    let mut store = original.clone();
    let mut sequencer = sequencer()?;
    let reads =
        sequencer.snapshot_read_vector(&mut store, &[CellId::Forecast], &mut NoopTraceSink)?;
    let request = through_journal(reads)?;
    let receipt = sequencer.submit(&mut store, request, |_, _| Ok(()), &mut NoopTraceSink)?;
    let entry = receipt.opj_record.record.seq;
    let written = in_copy(&store, CellId::Forecast)?;
    let (last, _) = written.records.last().ok_or("nothing was written")?;
    let named = last.deps == [(CellId::OperationJournal, entry)];
    let entries = in_copy(&store, CellId::OperationJournal)?.records.len();
    Ok((
        named && receipt.published_records.len() == 1,
        vec![
            ("journal_entries", int(entries)),
            ("forecast_records", int(written.records.len())),
            ("the_write_names_its_entry", JsonValue::Bool(named)),
        ],
    ))
}

fn sequencer() -> Result<CommitSequencer, Refused> {
    let tenant = TenantId::mint("operator-fcst").map_err(err)?;
    Ok(CommitSequencer::new(SIM, tenant, 1).with_cell_epoch(CellId::Forecast, 1))
}

fn through_journal(
    reads: Vec<(CellId, u64, Digest32)>,
) -> Result<SequencedOperationRequest, Refused> {
    let recorded = clock(seconds(FRESH_SECS)?)?;
    Ok(SequencedOperationRequest {
        op: OperationId::from_label("wp-07 note"),
        reads,
        scopes: vec![InvariantScopeId::new("budget:wp-07")?],
        writes: vec![PlannedCellWrite {
            cell: CellId::Forecast,
            kind: RecordKind::ClaimCommit,
            body_bytes: b"{\"note\":\"wp-07\"}".to_vec(),
            extra_deps: Vec::new(),
            recorded: recorded.clone(),
            metadata: MetadataContract::non_personal(),
        }],
        lease: None,
        recorded,
    })
}

// ---------------------------------------------------------------------------------------------
// BD-032: the witness
// ---------------------------------------------------------------------------------------------

/// A batch of one: the forecast as the ledger holds it.
fn batch(of: &CommittedForecast, world: WorldKind) -> Result<RegistrationBatchCommitment, Refused> {
    let record = &of.record;
    let slot = format!("{}/{}", record.question, record.slot);
    Ok(RegistrationBatchCommitment {
        batch_id: "wp07-seeded".to_owned(),
        world,
        slot_digest: Digest32::blake3(slot.as_bytes()),
        baseline_digest: Digest32::blake3(record.author.canonical_label().as_bytes()),
        info_anchor_ref: registration_cut(of).to_anchor_ref()?,
        distribution_digest: of.content_digest,
        resolver_digest: Digest32::blake3(record.lane.as_str().as_bytes()),
    })
}

/// What the ledger may keep of a receipt, once the receipt is checked against the ledger.
fn bound(
    store: &mut InMemoryFaultStore,
    receipt: &WitnessReceipt,
    batch: &RegistrationBatchCommitment,
    freshness: AnchorFreshness,
) -> Result<WitnessTimeBound, Refused> {
    let verified = verify_witness_receipt_against_ledger(
        &LedgerReader::new(SIM),
        store,
        receipt,
        batch.body_digest()?,
        freshness,
        &[],
        &sim_shim_verifier_key(),
        true,
        &mut NoopTraceSink,
        &mut NullWitnessTraceSink,
    )?;
    Ok(WitnessTimeBound {
        receipt_id: forecast::WitnessReceiptId::parse(verified.receipt_id.to_string())?,
        accepted_lo: *verified.accepted.lo(),
        accepted_hi: *verified.accepted.hi(),
        detached_token_digest: Digest32::blake3(&receipt.token),
        verified: true,
    })
}

/// How a batch stands at the cutoff, and the code that says why it does not count.
fn standing(
    batch: &RegistrationBatchCommitment,
    of: &CommittedForecast,
    receipt: Option<&WitnessReceipt>,
) -> Result<JsonValue, Refused> {
    let assessed = assess_batch_eligibility(
        batch,
        CutoffSpec::Strict {
            valid_start: of.record.cutoff_rule.lower_bound(),
        },
        None,
        receipt,
        receipt.map(|_| registration_cut(of)).as_ref(),
        &sim_shim_verifier_key(),
        true,
        &mut NullWitnessTraceSink,
    )?;
    Ok(JsonValue::Str(match assessed.eligibility {
        BatchEligibility::Eligible { .. } => "eligible".to_owned(),
        BatchEligibility::Descriptive {
            reason,
            refusal_code,
            ..
        } => format!("{refusal_code} {}", reason.as_str()),
        BatchEligibility::SimOnly { label } => label.to_owned(),
    }))
}

/// The receipts of a batch: one from well before the cutoff, one from the moment of the cutoff.
type Receipts = [WitnessReceipt; 2];

/// Every way a receipt and a cutoff can meet, for the batch in the ledger's own world and in one
/// where a witness counts.
fn witnessed(
    original: &InMemoryFaultStore,
    of: &CommittedForecast,
    own: &Receipts,
    shadow: &Receipts,
) -> Result<(bool, Facts), Refused> {
    let mut store = original.clone();
    let batches = [batch(of, SIM)?, batch(of, WorldKind::Shadow)?];
    let mut verified = 0;
    for receipt in own {
        bound(
            &mut store,
            receipt,
            &batches[0],
            AnchorFreshness::HistoricalPrefixAllowed,
        )?;
        verified += 1;
    }
    let moved_on = bound(
        &mut store,
        &own[0],
        &batches[0],
        AnchorFreshness::RequireCurrentHead,
    );
    let real = standing(&batch(of, WorldKind::Real)?, of, None);
    Ok((
        verified == 2,
        vec![
            ("receipts_in_the_ledger", int(verified)),
            ("own_world", standing(&batches[0], of, Some(&own[0]))?),
            ("early", standing(&batches[1], of, Some(&shadow[0]))?),
            (
                "at_the_cutoff",
                standing(&batches[1], of, Some(&shadow[1]))?,
            ),
            ("without_a_receipt", standing(&batches[1], of, None)?),
            ("real", code_of(real)?),
            ("after_the_ledger_moved_on", code_of(moved_on)?),
        ],
    ))
}

fn receipt_file(root: &Path, which: &str) -> PathBuf {
    root.join(DIR).join(format!("{which}.receipt"))
}

/// Push the registration to the local stand-in, and file the receipts for the ledger.
fn anchored(root: &Path) -> Result<Output, Refused> {
    let mut store = copy(root)?;
    let of = seeded(&mut store)?;
    let cutoff = of.record.cutoff_rule.lower_bound();
    // Runs beside each other in one process must not share it.
    let run = Digest32::blake3(root.as_os_str().as_encoded_bytes()).to_hex();
    let scratch = AnchorScratchGuard(std::env::temp_dir().join(format!(
        "fdcare-xtask-wp07-{}-{}",
        std::process::id(),
        &run[..16]
    )));
    let push = |name: &str, world: WorldKind, received: DcInstant| {
        let bare = scratch.0.join(format!("{name}.git"));
        anchor::init_local_bare_repo(&bare)?;
        let pushed = anchor::push_anchor_to_local_bare_standin(
            &bare,
            &scratch.0.join(name),
            &batch(&of, world)?,
            &registration_cut(&of),
            seconds(PRIOR_SECS)?.as_micros(),
            received.as_micros(),
            &sim_shim_verifier_key(),
            SIM_STANDIN_REMOTE_URI,
        )?;
        Ok::<WitnessReceipt, Refused>(pushed.receipt)
    };
    let early = seconds(EARLY_SECS)?;
    let own = [
        push("own-early", SIM, early)?,
        push("own-equal", SIM, cutoff)?,
    ];
    let shadow = [
        push("shadow-early", WorldKind::Shadow, early)?,
        push("shadow-equal", WorldKind::Shadow, cutoff)?,
    ];
    let (ok, facts) = witnessed(&store, &of, &own, &shadow)?;
    fs::create_dir_all(root.join(DIR)).map_err(err)?;
    for (which, receipt) in ["early", "equal"].iter().zip(&own) {
        let bytes = receipt.to_canonical_bytes()?;
        fs::write(receipt_file(root, which), bytes).map_err(err)?;
    }
    Ok(report(ok, facts))
}

fn filed_receipts(root: &Path) -> Result<Receipts, Refused> {
    let read = |which: &str| -> Result<WitnessReceipt, Refused> {
        let bytes = fs::read(receipt_file(root, which))
            .map_err(|e| format!("BD-032 filed no {which} receipt: {e}"))?;
        Ok(WitnessReceipt::decode_canonical(&bytes)?)
    };
    Ok([read("early")?, read("equal")?])
}

// ---------------------------------------------------------------------------------------------
// BD-033: the tape, and four operations at one closed cut
// ---------------------------------------------------------------------------------------------

/// The resolution names a capture: the program shows it, it is the first of its vintage, and the
/// forecast was registered before it was resolved and before the figures existed.
fn tape(
    root: &Path,
    fdcare: impl Fn(&[&str]) -> Result<Output, String>,
) -> Result<Output, Refused> {
    let partition = partition(root)?;
    let [forecasts, tape] = CELLS.map(|cell| on_disk(&partition, cell));
    let (forecasts, tape) = (forecasts?, tape?);
    let find = |books: &Books, kind: RecordKind| {
        books
            .records
            .iter()
            .find(|(record, _)| record.kind == kind)
            .cloned()
            .ok_or_else(|| format!("no {kind:?} is in the books"))
    };
    let (registered, registration) = find(&forecasts, RecordKind::Registration)?;
    let registration = RegistrationPayload::decode_canonical(&registration)?;
    let (settled, settlement) = find(&forecasts, RecordKind::Resolution)?;
    let settlement = ResolutionPayload::decode_canonical(&settlement)?;
    // The tape holds its resolutions as tape entries too, told apart from its captures by the body's magic (tape.rs
    // `record_resolution`, as `reencoded` reads them).
    let capture = |body: &[u8]| body.starts_with(&FMT_TAPE_MAGIC);
    let (resolved, resolution) = tape
        .records
        .iter()
        .find(|(record, body)| record.kind == RecordKind::TapeEntry && !capture(body))
        .cloned()
        .ok_or("no resolution is on the tape")?;
    let resolution = Resolution::decode_canonical(&resolution)?;

    let mut entries = Vec::new();
    for (record, body) in &tape.records {
        if record.kind == RecordKind::TapeEntry && capture(body) {
            let entry = TapeEntry::decode_canonical(body)?;
            entries.push((entry.entry_id()?, entry));
        }
    }
    let named = entries
        .iter()
        .position(|(id, _)| *id == resolution.entry)
        .ok_or("the resolution names no capture")?;
    let (id, capture) = &entries[named];
    let first = entries
        .iter()
        .position(|(_, one)| (&one.lane, &one.vintage) == (&capture.lane, &capture.vintage));

    let shown = answered(fdcare(&[
        "tape",
        "show",
        "--source",
        capture.source.as_str(),
    ])?)?;
    let captures = list(&shown, &["data", "captures"])?;
    let mut listed = false;
    for row in captures {
        listed |= text(row, &["entry_id"])? == id.to_string()
            && text(row, &["seq"])? == named.to_string()
            && text(row, &["vintage"])? == capture.vintage.as_str()
            && text(row, &["content_digest"])? == capture.content_digest.to_hex();
    }
    let facts = [
        ("the_named_capture_is_shown", listed),
        ("it_is_the_first_of_its_vintage", first == Some(named)),
        (
            "both_cells_name_the_same_resolution",
            settlement.outcome_digest == resolution.digest()?
                && settled.deps.starts_with(&[
                    (CellId::Forecast, registered.seq),
                    (CellId::Tape, resolved.seq),
                ]),
        ),
        ("registered_before_resolved", registered.seq < settled.seq),
        (
            "captured_after_the_cutoff",
            capture.captured.as_micros() >= registration.availability_cutoff_lo_us,
        ),
    ];
    let ok = facts.iter().all(|(_, holds)| *holds);
    let mut facts: Facts = facts
        .map(|(name, holds)| (name, JsonValue::Bool(holds)))
        .to_vec();
    facts.push(("captures", int(captures.len())));
    Ok(report(ok, facts))
}

/// Chain length, the seeded forecast's identity, and whether it counts: by the bytes and by the
/// registry.
fn state(store: &mut InMemoryFaultStore, of: &CommittedForecast) -> Result<JsonValue, Refused> {
    let now = cut(store)?;
    let registry = ForecastRegistry::open_at_anchor(store, SIM, &now, &mut NoopTraceSink)?;
    let same = registry.get(&of.forecast_id).is_some_and(|held| {
        held.record == of.record && held.reg_record_digest == of.reg_record_digest
    });
    Ok(object(vec![
        (
            "records",
            int(in_copy(store, CellId::Forecast)?.records.len()),
        ),
        ("same_forecast", JsonValue::Bool(same)),
        ("before_cutoff", JsonValue::Bool(before_cutoff(store)?)),
        ("registry", eligibility(store, &of.forecast_id, &now)?),
    ]))
}

/// The bound of a receipt becomes a record of the ledger, for the registration it is about.
fn keep_witness(
    store: &mut InMemoryFaultStore,
    of: &CommittedForecast,
    bound: &WitnessTimeBound,
) -> Result<(), Refused> {
    let request = AppendRequest {
        world: SIM,
        kind: RecordKind::Witness,
        body_bytes: bound.encode_committed_bytes(&of.forecast_id)?,
        deps: vec![(CellId::Forecast, of.reg_seq)],
        recorded: clock(bound.accepted_hi)?,
        metadata: MetadataContract::non_personal(),
        expected_seq: None,
    };
    append(store, request)
}

/// Retry the registration, move its witness to the cutoff, swap its lane and leave out what it
/// depends on: each from the same closed cut on a copy of its own, and each beside a case that is
/// allowed.
fn closed_cut(
    original: &InMemoryFaultStore,
    receipts: &Receipts,
) -> Result<(bool, Facts), Refused> {
    let mut start = original.clone();
    let of = seeded(&mut start)?;
    let closed = cut(&mut start)?;
    let id = &of.forecast_id;
    let own = batch(&of, SIM)?;
    let mut bounds = Vec::new();
    for receipt in receipts {
        bounds.push(bound(
            &mut start,
            receipt,
            &own,
            AnchorFreshness::HistoricalPrefixAllowed,
        )?);
    }
    let [early, equal] = bounds.as_slice() else {
        return Err("two receipts were filed".into());
    };
    let mut facts = vec![("start", state(&mut start, &of)?)];

    let mut retried = original.clone();
    register(&mut retried, of.record.clone(), None)?;
    facts.push(("retry", state(&mut retried, &of)?));
    let late_witness = register(&mut retried, of.record.clone(), Some(equal.clone()))?;
    facts.push(("retry_with_a_witness", state(&mut retried, &of)?));
    let ignored = late_witness.witness.is_none();

    for (name, scored, bound) in [
        ("witness_early", "witness_early_loss", early),
        ("witness_equal", "witness_equal_score", equal),
    ] {
        let mut store = original.clone();
        keep_witness(&mut store, &of, bound)?;
        facts.push((name, state(&mut store, &of)?));
        let loss = score(&mut store, &[id]);
        facts.push(match loss {
            Ok(loss) => (scored, JsonValue::Int(loss.into())),
            refused => (scored, code_of(refused)?),
        });
        if name == "witness_equal" {
            // What was true at the old cut stays true there.
            facts.push(("at_the_old_cut", eligibility(&mut store, id, &closed)?));
        }
    }

    let swapped = other_lane(&of.record)?;
    let mut store = original.clone();
    let refused = register(&mut store, swapped.clone(), None);
    facts.push(("lane_swapped", code_of(refused)?));
    facts.push(("lane_swapped_state", state(&mut store, &of)?));
    let beside = register(&mut store, slot(&swapped, "other-slot")?, None)?;
    facts.push(("lane_in_its_own_slot", state(&mut store, &of)?));
    let pooled = score(&mut store, &[id, &beside.forecast_id]);
    facts.push(("scored_across_lanes", code_of(pooled)?));

    let mut store = original.clone();
    let mut open_at = |anchor: &Anchor| {
        code_of(
            ForecastRegistry::open_at_anchor(&mut store, SIM, anchor, &mut NoopTraceSink)
                .map_err(Refused::from),
        )
    };
    let (seq, digest) = closed.hwm(CellId::Forecast).ok_or("no forecast head")?;
    let whole = (CellId::Forecast, seq, digest);
    facts.push(("tape_left_out", open_at(&Anchor(vec![whole]))?));
    let tape = in_copy(original, CellId::Tape)?;
    let (last, _) = tape.records.last().ok_or("no tape record")?;
    let short = Anchor(vec![whole, (CellId::Tape, last.seq - 1, last.prev)]);
    facts.push(("tape_one_record_short", open_at(&short)?));
    facts.push(("nothing_left_out", open_at(&closed)?));
    facts.push(("dropped_state", state(&mut store, &of)?));
    let registered = registration_cut(&of);
    facts.push((
        "before_it_was_resolved",
        eligibility(&mut store, id, &registered)?,
    ));

    let mut intact = true;
    for cell in CELLS {
        intact &= original.raw_segment_bytes(SIM, cell, 1) == start.raw_segment_bytes(SIM, cell, 1);
    }
    facts.push(("original_intact", JsonValue::Bool(intact)));
    Ok((ignored && intact, facts))
}

// ---------------------------------------------------------------------------------------------
// BD-034, BD-219 and BD-220: formats, losses, numbers
// ---------------------------------------------------------------------------------------------

/// The category that came about, as an observation in the ledger states it.
fn category(body: &[u8]) -> Option<usize> {
    let index = body.strip_prefix(b"FDCO\x01\x00")?;
    usize::try_from(u64::from_le_bytes(index.try_into().ok()?)).ok()
}

/// Every body in the books comes back from its codec byte for byte.
fn reencoded(books: &Books) -> Result<usize, Refused> {
    for (record, body) in &books.records {
        let again = match (record.cell, record.kind) {
            (CellId::Forecast, RecordKind::ClaimCommit) if category(body).is_some() => body.clone(),
            (CellId::Forecast, RecordKind::ClaimCommit) => {
                ForecastRecord::decode_canonical(body)?.to_canonical_bytes()?
            }
            (CellId::Forecast, RecordKind::Registration) => {
                RegistrationPayload::decode_canonical(body)?.to_canonical_bytes()?
            }
            (CellId::Forecast, RecordKind::Resolution) => {
                ResolutionPayload::decode_canonical(body)?.to_canonical_bytes()?
            }
            // A resolution goes onto the tape as a tape entry too: the ledger tells the two apart by their magic.
            (CellId::Tape, RecordKind::TapeEntry) if body.starts_with(&FMT_TAPE_MAGIC) => {
                TapeEntry::decode_canonical(body)?.to_canonical_bytes()?
            }
            (CellId::Tape, RecordKind::TapeEntry) => {
                Resolution::decode_canonical(body)?.to_canonical_bytes()?
            }
            (cell, kind) => return Err(format!("{cell} holds a {kind:?}").into()),
        };
        if again != *body {
            return Err(
                format!("{}#{} changes when written again", record.cell, record.seq).into(),
            );
        }
    }
    Ok(books.records.len())
}

fn formats(root: &Path, repo_root: &Path) -> Result<Output, Refused> {
    let partition = partition(root)?;
    let mut same = 0;
    for cell in CELLS {
        same += reencoded(&on_disk(&partition, cell)?)?;
    }
    let receipts = filed_receipts(root)?;
    for (which, receipt) in ["early", "equal"].iter().zip(&receipts) {
        let filed = fs::read(receipt_file(root, which)).map_err(err)?;
        same += usize::from(receipt.to_canonical_bytes()? == filed);
    }
    let registry = fs::read_to_string(repo_root.join("registries/formats.toml")).map_err(err)?;
    let registry = parse_toml(&registry).map_err(err)?;
    let rows = registry
        .get("format")
        .and_then(TomlValue::as_array)
        .ok_or("the format registry has no rows")?;
    let used = [
        "FMT-LEDGER-1",
        "FMT-CAS-1",
        "FMT-ANCHOR-1",
        "FMT-WITNESS-1",
        "FMT-FCST-1",
        "FMT-TAPE-1",
        "FMT-SCALAR-1",
    ];
    let is = |row: &TomlValue, key: &str, value: &str| {
        row.get(key).and_then(TomlValue::as_str) == Some(value)
    };
    let frozen = used
        .iter()
        .filter(|id| {
            rows.iter().any(|row| {
                is(row, "id", id)
                    && is(row, "freeze_status", "frozen")
                    && is(row, "status", "active")
            })
        })
        .count();
    Ok(report(
        frozen == used.len(),
        vec![("same_bytes_again", int(same)), ("frozen", int(frozen))],
    ))
}

/// The loss `fdcare` prints is minus the logarithm of the probability the stored forecast gave to
/// what the stored observation says happened. A clipped score would have paid for a lie.
fn loss(
    root: &Path,
    fdcare: impl Fn(&[&str]) -> Result<Output, String>,
) -> Result<Output, Refused> {
    let books = on_disk(&partition(root)?, CellId::Forecast)?;
    let (_, body) = books.records.first().ok_or("no record")?;
    let forecast = ForecastRecord::decode_canonical(body)?;
    let happened = books
        .records
        .iter()
        .find_map(|(_, body)| category(body))
        .ok_or("no observation is in the books")?;
    let ForecastDistribution::Categorical { probs_ppm } = &forecast.distribution else {
        return Err("the seeded forecast is not categorical".into());
    };
    let given = *probs_ppm.get(happened).ok_or("no such category")?;
    let expected = (-(f64::from(given) / 1e6).ln() * 1e6).round();
    let nanos = neg_ln_nanos(given.into(), 1_000_000)?;

    let id = forecast.forecast_id()?;
    let answer = answered(fdcare(&["forecast", "score", id.as_str()])?)?;
    let claim = text(only(&answer, &["data", "claims"])?, &["id"])?;
    let printed = stated(&answer, &claim)?;
    let clipped = evaluate_clipping_counterexample_witness(&mut NoopScoreTraceSink)?;
    fs::create_dir_all(root.join(DIR)).map_err(err)?;
    fs::write(root.join(DIR).join("loss.txt"), &printed).map_err(err)?;
    Ok(report(
        printed.parse::<f64>().ok() == Some(expected),
        vec![
            ("printed", JsonValue::Str(printed)),
            ("nanos", JsonValue::Int(nanos)),
            (
                "clipped_lie",
                JsonValue::Str(clipped.lie_q0_formatted.clone()),
            ),
            (
                "clipped_truth",
                JsonValue::Str(clipped.truth_formatted.clone()),
            ),
            (
                "both_refused_unclipped",
                JsonValue::Bool(
                    clipped.unrestricted_q0_refused_228 && clipped.unrestricted_truth_refused_228,
                ),
            ),
        ],
    ))
}

/// The text of that loss is one number, in decimal and in hexadecimal.
fn scalar(root: &Path) -> Result<Output, Refused> {
    let printed = fs::read_to_string(root.join(DIR).join("loss.txt"))
        .map_err(|e| format!("BD-219 filed no loss: {e}"))?;
    let read = |raw: &str| parse_text_f64(raw, SignedZeroPolicy::RejectNegativeZero, "proper_loss");
    let value = read(&printed)?;
    let hex = value.to_canonical_hex();
    let same = read(&hex)? == value && printed.parse::<f64>().ok() == Some(value.as_f64());
    Ok(report(same, vec![("hexadecimal", JsonValue::Str(hex))]))
}

/// After every write of the scenario the files begin as they did, and the program agrees with them.
fn append_only(
    root: &Path,
    fdcare: impl Fn(&[&str]) -> Result<Output, String>,
) -> Result<Output, String> {
    let partition = partition(root)?;
    let verified = answered(fdcare(&["ledger", "verify"])?)?;
    let mut facts = Vec::new();
    let mut ok = true;
    for (cell, name) in [
        (CellId::Forecast, "forecast_records"),
        (CellId::Tape, "tape_records"),
    ] {
        let before = fs::read(kept(root, cell))
            .map_err(|e| format!("BD-012 kept nothing of {cell}: {e}"))?;
        let books = on_disk(&partition, cell)?;
        let count = books.records.len();
        ok &= books.bytes.starts_with(&before)
            && list(&verified, &["data", "cells"])?.iter().any(|row| {
                let is = |key: &str, value: &str| text(row, &[key]).is_ok_and(|held| held == value);
                is("cell", cell.canonical_id())
                    && is("record_count", &count.to_string())
                    && is("head_digest", &books.head.to_hex())
            });
        facts.push((name, int(count)));
        if cell == CellId::Forecast {
            let registered = books
                .records
                .iter()
                .filter(|(record, _)| record.kind == RecordKind::Registration)
                .count();
            facts.push(("registrations", int(registered)));
        }
    }
    Ok(report(ok, facts))
}

// ---------------------------------------------------------------------------------------------
// Refusals
// ---------------------------------------------------------------------------------------------

/// The forecast projection with a fault: it never learns that a forecast was resolved.
struct Forgetful(ForecastProjectionKernel);

impl ReplayKernel for Forgetful {
    fn kernel_id(&self) -> &KernelId {
        self.0.kernel_id()
    }

    fn determinism_class(&self) -> DeterminismClass {
        self.0.determinism_class()
    }

    fn apply_record(&mut self, record: &LedgerRecord, body: &[u8]) -> Result<(), LedgerRefusal> {
        match record.kind {
            RecordKind::Resolution => Ok(()),
            _ => self.0.apply_record(record, body),
        }
    }

    fn state_digest(&self) -> Digest32 {
        self.0.state_digest()
    }
}

/// Do the one thing that `code` refuses. Everything before it must be allowed.
fn attempt(
    code: u16,
    store: &mut InMemoryFaultStore,
    early: &WitnessReceipt,
) -> Result<(), Refused> {
    let quiet = &mut NoopTraceSink;
    let first = seeded(store)?;
    let id = &first.forecast_id;
    let mut record = first.record.clone();
    match code {
        215 => append(
            store,
            note(
                b"{\"decedent_name\":\"synthetic\"}",
                MetadataContract::non_personal(),
            )?,
        ),
        216 => append(
            store,
            note(
                b"{\"note\":\"wp-07\"}",
                MetadataContract::unlabelled_pseudonymous(),
            )?,
        ),
        220 => {
            let unknown = format!("fcst:{}", Digest32::blake3(b"never registered").to_hex());
            score(store, &[&ForecastId::mint(&unknown).map_err(err)?]).map(drop)
        }
        223 => {
            record = slot(&record, "two-releases")?;
            record.min_resolved_epochs_for_precision = 2;
            let strict = register(store, record, None)?;
            score(store, &[id, &strict.forecast_id]).map(drop)
        }
        224 => {
            record = slot(&record, "hindcast")?;
            record.purpose = ForecastPurpose::Hindcast {
                split: VintageSplitId::mint("wp07-split").map_err(err)?,
            };
            register(store, record, None).map(drop)
        }
        225 => {
            record.purpose = ForecastPurpose::ProspectiveSecondaryView;
            record.registered_at = seconds(PRIOR_SECS)?;
            record.distribution = ForecastDistribution::categorical_ppm(vec![600_000, 400_000])?;
            let view = register(store, record, None)?;
            score(store, &[&view.forecast_id]).map(drop)
        }
        227 => {
            record = slot(&record, "fixed-n")?;
            record.test_regime = TestRegime::FixedN { target_n: 12 };
            register(store, record, None).map(drop)
        }
        229 => {
            // One suppressed cell more, and the same words say too much.
            let said = "beats the seasonal baseline";
            validate_skill_claim_wording(said, 0, true, true)?;
            Ok(validate_skill_claim_wording(said, 1, true, true)?)
        }
        230 => {
            record.distribution = ForecastDistribution::categorical_ppm(vec![800_000, 200_000])?;
            register(store, record, None).map(drop)
        }
        231 => {
            let mut sequencer = sequencer()?;
            let reads = sequencer.snapshot_read_vector(store, &[CellId::Forecast], quiet)?;
            register(store, slot(&record, "in-between")?, None)?;
            sequencer.submit(store, through_journal(reads)?, |_, _| Ok(()), quiet)?;
            Ok(())
        }
        232 => {
            let (seq, digest) = cut(store)?.hwm(CellId::Forecast).ok_or("no head")?;
            let alone = Anchor(vec![(CellId::Forecast, seq, digest)]);
            ForecastRegistry::open_at_anchor(store, SIM, &alone, quiet)?;
            Ok(())
        }
        233 => {
            let backup = store.clone();
            register(store, slot(&record, "witnessed")?, None)?;
            let head = store
                .read_committed_head(SIM, CellId::Forecast)?
                .ok_or("no head")?;
            let spent = high_water_witness_for_receipt(
                CellId::Forecast,
                WitnessedState::SpentAuthority,
                head.seq,
                head.digest,
                early.receipt_id()?,
            );
            store.put_high_water_witness(SIM, spent)?;
            store.restore_from_backup_keeping_witnesses(&backup);
            register(store, slot(&record, "after-the-restore")?, None).map(drop)
        }
        235 => {
            let last = store.raw_segment_bytes(SIM, CellId::Forecast, 1).len() - 1;
            store.flip_segment_byte(SIM, CellId::Forecast, 1, last, 1);
            cut(store).map(drop)
        }
        236 => {
            let closed = cut(store)?;
            let reader = LedgerReader::new(SIM);
            let mut honest = ForecastProjectionKernel::new();
            let mut forgetful = Forgetful(ForecastProjectionKernel::new());
            let kept = replay_at_anchor(store, SIM, &closed, &reader, &mut [&mut honest], quiet)?;
            let lost =
                replay_at_anchor(store, SIM, &closed, &reader, &mut [&mut forgetful], quiet)?;
            verify_replay_match(&kept, &kept, quiet)?;
            verify_replay_match(&kept, &lost, quiet)?;
            Ok(())
        }
        238 => {
            let closed = cut(store)?;
            let honest =
                ForecastRegistry::new(SIM).assess_at_verified_cut(store, id, &closed, quiet)?;
            let wire = honest.to_wire_bytes()?;
            ForecastAssessment::decode_wire_verified(&wire, &honest)?;
            // Eligible becomes descriptive, with a reason.
            let mut forged = wire;
            let place = 6 + 4 + id.as_str().len();
            forged[place] = 1;
            forged.insert(place + 1, 0);
            ForecastAssessment::decode_wire_verified(&forged, &honest)?;
            Ok(())
        }
        239 => {
            let mut changed = batch(&first, SIM)?;
            let freshness = AnchorFreshness::HistoricalPrefixAllowed;
            bound(store, early, &changed, freshness)?;
            changed.distribution_digest = Digest32::blake3(b"another forecast");
            bound(store, early, &changed, freshness).map(drop)
        }
        243 => {
            let closed = cut(store)?;
            let handle = ProjectionHandle {
                projection_name: "forecasts due".to_owned(),
                anchor_ref: closed.to_anchor_ref()?,
                output_digest: replay(store, &closed)?.combined_digest,
                high_water_mark: closed,
            };
            require_ledger_authority(AuthorityBasis::Projection(&handle), quiet)?;
            Ok(())
        }
        244 => {
            record = slot(&record, "shadow")?;
            record.world = WorldKind::Shadow;
            register(store, record, None).map(drop)
        }
        247 => {
            record = slot(&record, "marginal")?;
            record.null_contract.filtration = FiltrationSpec::MarginalMeanOnly;
            register(store, record, None).map(drop)
        }
        248 => {
            let policy = SignedZeroPolicy::CanonicalizeToPlusZero;
            CanonicalF64::from_f64(f64::NAN, policy, "proper_loss")?;
            Ok(())
        }
        257 => {
            let stored = |rights: SourceRights| {
                let locator = Url::parse("https://example.org/deaths")?;
                DocRef::stored(first.content_digest, locator, &rights, DataShape::Document)
            };
            let [lineage, terms] = [b"lineage".as_slice(), b"terms"].map(Digest32::blake3);
            stored(SourceRights::public_core(lineage, terms))?;
            stored(SourceRights::excluded_t3(lineage, "a site we never read"))?;
            Ok(())
        }
        618 => {
            CellId::parse("CELL-FCST")?;
            Ok(CellId::parse("CELL-GYM").map(drop)?)
        }
        _ => Err(format!("{code} is not among the refusals").into()),
    }
}

/// The records that the head of a cell counts.
fn counted(store: &InMemoryFaultStore, cell: CellId) -> Result<JsonValue, String> {
    let head = store.read_committed_head(SIM, cell).map_err(err)?;
    Ok(JsonValue::Int(
        head.map_or(0, |head| i128::from(head.seq) + 1),
    ))
}

fn refusal(
    code: u16,
    store: &mut InMemoryFaultStore,
    early: &WitnessReceipt,
) -> Result<Output, String> {
    let refused = match attempt(code, store, early) {
        Ok(()) => {
            return Ok(report(
                true,
                vec![("attempted", JsonValue::Int(code.into()))],
            ));
        }
        Err(refused) => refused,
    };
    let Some((code, exit)) = refused.code else {
        return Err(refused.detail);
    };
    let catalog = RefusalCatalog::embedded_m0();
    let entry = catalog
        .get_active(code)
        .ok_or_else(|| format!("{code} is not in the catalog"))?;
    if entry.exit.as_u8() != exit {
        return Err(format!("{code} exits {exit}, not as the catalog says"));
    }
    let facts = vec![
        ("ok", JsonValue::Bool(false)),
        ("refusal_code", JsonValue::Str(entry.id.clone())),
        ("refusal_name", JsonValue::Str(entry.name.clone())),
        ("exit_code", JsonValue::Int(exit.into())),
        ("refusal_fix", JsonValue::Str(entry.fix_hint.clone())),
        ("detail", JsonValue::Str(refused.detail)),
        ("forecast_records", counted(store, CellId::Forecast)?),
        ("tape_records", counted(store, CellId::Tape)?),
    ];
    let answer = format!("{}\n", object(facts).to_canonical_json());
    Ok((exit.into(), answer, String::new()))
}

// ---------------------------------------------------------------------------------------------
// Phases and script
// ---------------------------------------------------------------------------------------------

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<Output, Refused> {
    let at = |epoch: Option<&'static str>| {
        move |argv: &[&str]| {
            let binary = binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?;
            invoke_fdcare(root, binary, argv, epoch)
        }
    };
    let judged = |(ok, facts): (bool, Facts)| report(ok, facts);
    match phase {
        "chain" => Ok(chain(root, at(FRESH_EPOCH))?),
        "recovery" => recovery(&copy(root)?).map(judged),
        "journal" => journal(&copy(root)?).map(judged),
        "anchor" => anchored(root),
        "tape" => tape(root, at(FRESH_EPOCH)),
        "closed-cut" => closed_cut(&copy(root)?, &filed_receipts(root)?).map(judged),
        "formats" => formats(root, repo_root),
        "loss" => loss(root, at(FRESH_EPOCH)),
        "scalar" => scalar(root),
        // The store has registrations by the machine's clock by now, so it is read by that clock.
        "append-only" => Ok(append_only(root, at(None))?),
        // Only the sealer may know such a key.
        "neg-246" => Ok(at(FRESH_EPOCH)(&["key", "show", "WDK-SEALER-PROBE-999"])?),
        _ => {
            let code = phase
                .strip_prefix("neg-")
                .and_then(|code| code.parse::<u16>().ok())
                .filter(|code| REFUSALS.iter().any(|(known, ..)| known == code));
            let Some(code) = code else {
                return Ok((
                    2,
                    String::new(),
                    format!("FDCARE-REF-346: unknown phase '{phase}'\n{USAGE}"),
                ));
            };
            let [early, _] = filed_receipts(root)?;
            Ok(refusal(code, &mut copy(root)?, &early)?)
        }
    }
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Output {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(|e| Refused::from(err(e)))
        .and_then(|root| run(phase, &root, repo_root, fdcare_bin))
        .unwrap_or_else(|fault| {
            let code = fault
                .code
                .map_or(String::new(), |(code, _)| format!("refused {code}: "));
            let detail = fault.detail;
            (
                5,
                String::new(),
                format!("wp-07 {phase} failed: {code}{detail}\n"),
            )
        })
}

/// CLI entry point for `xtask wp07-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = var("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/wp07-standalone"));
    execute_in_sandbox(args, &world_dir, repo_root, var("FDCARE_BIN").as_deref())
}

/// `e2e:wp-07-m0`.
#[must_use]
pub fn e2e_script() -> Script {
    let n = JsonValue::Int;
    let s = |value: &str| JsonValue::str(value);
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    let expect = |expect: Expect, facts: &[(&str, JsonValue)]| {
        facts
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("wp-07 expectation")
    };
    let step = |name: &str, [fixture, phase]: [&str; 2], facts: &[(&str, JsonValue)]| {
        let argv = ["xtask", fixture, phase].map(str::to_owned);
        Step::new(name, argv.to_vec(), expect(Expect::ok(), facts))
    };
    let here = |name: &str, phase: &str, facts: &[(&str, JsonValue)]| {
        step(name, ["wp07-fixture", phase], facts)
    };
    let refused = |name: &str, argv: &[&str], exit: i32, code: u16, facts: &[(&str, JsonValue)]| {
        let refusal = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        let argv = argv.iter().map(|arg| (*arg).to_owned()).collect();
        Step::new(name, argv, expect(refusal, facts))
    };
    let store = "forecast-register-fixture";
    let by_fdcare = |name: &str, phase: &str, exit: i32, code: u16| {
        let id = s(&format!("FDCARE-REF-{code}"));
        let fixture = if phase == "neg-246" {
            "wp07-fixture"
        } else {
            store
        };
        let argv = ["xtask", fixture, phase];
        refused(name, &argv, exit, code, &[("/refusal/code", id)])
    };

    let mut steps = vec![
        step(
            "seed-store",
            [store, "seed"],
            &[("/ok", yes()), ("/tape_entries", n(7))],
        ),
        here(
            "bd-012-chain",
            "chain",
            &[
                ("/ok", yes()),
                ("/forecast_records", n(4)),
                ("/tape_records", n(8)),
            ],
        ),
        here(
            "bd-031-recovery",
            "recovery",
            &[
                ("/ok", yes()),
                ("/crashes", n(14)),
                ("/registered_once", n(14)),
                ("/same_forecast", n(14)),
                ("/bodies_left_over", n(7)),
            ],
        ),
        here(
            "bd-031-journal",
            "journal",
            &[
                ("/ok", yes()),
                ("/journal_entries", n(1)),
                ("/forecast_records", n(5)),
            ],
        ),
        here(
            "bd-032-anchor",
            "anchor",
            &[
                ("/ok", yes()),
                ("/receipts_in_the_ledger", n(2)),
                ("/own_world", s("Sim")),
                ("/early", s("eligible")),
                ("/at_the_cutoff", s("225 boundary_equal")),
                ("/without_a_receipt", s("225 missing_witness")),
                ("/real", n(325)),
                ("/after_the_ledger_moved_on", n(233)),
            ],
        ),
        here(
            "bd-033-tape",
            "tape",
            &[("/ok", yes()), ("/captures", n(2))],
        ),
        here("bd-033-closed-cut", "closed-cut", &closed_cut_expected()),
        here(
            "bd-034-formats",
            "formats",
            &[
                ("/ok", yes()),
                // Twelve bodies and two receipts.
                ("/same_bytes_again", n(14)),
                ("/frozen", n(7)),
            ],
        ),
        step(
            "bd-061-retry",
            [store, "hist-retry-1"],
            &[
                ("/verb", s("forecast register")),
                ("/data/registration/registered", yes()),
            ],
        ),
        by_fdcare("neg-221-late", "late-221", 3, 221),
        by_fdcare("neg-222-no-baseline", "no-baseline-222", 3, 222),
        by_fdcare("neg-226-pooled", "pooled-score-226", 3, 226),
        by_fdcare("neg-228-low-mass", "low-mass-228", 3, 228),
        by_fdcare("neg-234-stale", "score-stale-234", 6, 234),
        by_fdcare("neg-246-sealed-key", "neg-246", 3, 246),
        by_fdcare("neg-318-own-outcome", "resolve-refused-318", 7, 318),
        here(
            "bd-219-loss",
            "loss",
            &[
                ("/ok", yes()),
                ("/printed", s("693147.0")),
                ("/nanos", n(693_147_181)),
                ("/clipped_lie", s("0.000460517")),
                ("/clipped_truth", s("0.000560512")),
                ("/both_refused_unclipped", yes()),
            ],
        ),
        here(
            "bd-220-scalar",
            "scalar",
            &[("/ok", yes()), ("/hexadecimal", s("0x1.52736p+19"))],
        ),
        Step::new(
            "bd-220-two-isas",
            ["xtask", "check-scalar", "--json"]
                .map(str::to_owned)
                .to_vec(),
            expect(
                Expect::ok(),
                &[
                    ("/ok", yes()),
                    ("/live_matches_own_golden", yes()),
                    ("/two_isa_equal", yes()),
                    ("/two_isa_selected", s("BitwisePortable")),
                ],
            ),
        ),
    ];
    steps.extend(REFUSALS.iter().map(|(code, exit, tried, records)| {
        let phase = format!("neg-{code}");
        refused(
            &format!("neg-{code}-{tried}"),
            &["xtask", "wp07-fixture", &phase],
            *exit,
            *code,
            &[
                ("/ok", no()),
                ("/forecast_records", n(*records)),
                ("/tape_records", n(8)),
            ],
        )
    }));
    steps.extend([
        step(
            "bd-061-live",
            [store, "live-idempotent"],
            &[
                ("/ok", yes()),
                ("/same_forecast_id", yes()),
                ("/ledger_entries", n(3)),
                ("/triage_due_count", n(2)),
            ],
        ),
        step(
            "bd-042-releases",
            ["sci-fixture", "kpi-releases"],
            &[("/ok", yes()), ("/read_as_printed", n(48))],
        ),
        step(
            "bd-042-freeze",
            ["sci-fixture", "kpi-freeze"],
            &[("/ok", yes()), ("/forecasts", n(12))],
        ),
        step(
            "bd-042-register",
            ["sci-fixture", "kpi-register"],
            &[
                ("/ok", yes()),
                ("/eligible", n(12)),
                ("/witness", s("SimWitness")),
                ("/at_a_gate", n(239)),
            ],
        ),
        step(
            "bd-042-live",
            [store, "kpi-vector"],
            &[
                ("/ok", yes()),
                ("/refused_without_its_reference", yes()),
                ("/registered", n(4)),
                ("/eligible", n(4)),
                ("/same_answer_again", n(4)),
            ],
        ),
        // Two registrations of BD-061 and four of BD-042, with a body each, after the seeded four.
        here(
            "append-only",
            "append-only",
            &[
                ("/ok", yes()),
                ("/forecast_records", n(16)),
                ("/registrations", n(7)),
                ("/tape_records", n(8)),
            ],
        ),
        refused(
            "neg-261-splice",
            &["xtask", "sci-fixture", "kpi-neg-splice"],
            3,
            261,
            &[],
        ),
        refused(
            "neg-308-made-up-filings",
            &["xtask", "sci-fixture", "kpi-neg-shadow"],
            7,
            308,
            &[],
        ),
        refused(
            "no-agent-publishes",
            &["fdcare", "act", "attest", "PublishConsumerDoc", "--json"],
            8,
            524,
            &[("/refusal/code", s("FDCARE-REF-524"))],
        ),
        refused(
            "real-is-closed",
            &[
                "fdcare",
                "--world",
                "real-prod-001",
                "scope",
                "status",
                "--json",
            ],
            7,
            325,
            &[
                ("/refusal/code", s("FDCARE-REF-325")),
                ("/refusal/fix_cmd/verb", s("world list")),
            ],
        ),
    ]);
    Script {
        name: "wp-07-m0".to_owned(),
        description: "WP-07 at M0 as one run over one store: its files are followed frame by frame, the next registration is torn at every byte and interrupted at every durable step, the registration in it is witnessed by the local stand-in, and at one closed cut it is retried, witnessed at its very cutoff, moved to another lane and read without its tape. The score fdcare prints is worked out again from the stored distribution, forecasts of a synthetic operator join the store, and at the end the files still begin with the bytes they had. Every refusal names itself and says how many records the ledger holds after it".to_owned(),
        world_id: "sim-wp07-m0-001".to_owned(),
        seed: 85,
        steps,
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// What the closed cut should report. The seeded forecast has four records and is in time.
fn closed_cut_expected() -> Vec<(&'static str, JsonValue)> {
    let n = JsonValue::Int;
    let s = |value: &str| JsonValue::str(value);
    let (yes, no) = (JsonValue::Bool(true), JsonValue::Bool(false));
    let mut expected = vec![("/ok", yes.clone()), ("/original_intact", yes.clone())];
    macro_rules! state {
        ($name:literal, $records:literal, $before:expr, $registry:literal) => {
            expected.extend([
                (concat!("/", $name, "/records"), n($records)),
                (concat!("/", $name, "/same_forecast"), yes.clone()),
                (concat!("/", $name, "/before_cutoff"), $before.clone()),
                (concat!("/", $name, "/registry"), s($registry)),
            ])
        };
    }
    state!("start", 4, yes, "Eligible");
    state!("retry", 4, yes, "Eligible");
    state!("retry_with_a_witness", 4, yes, "Eligible");
    state!("witness_early", 5, yes, "Eligible");
    state!("witness_equal", 5, no, "Descriptive(OverlappingTimeBounds)");
    state!("lane_swapped_state", 4, yes, "Eligible");
    state!("lane_in_its_own_slot", 6, yes, "Eligible");
    state!("dropped_state", 4, yes, "Eligible");
    expected.extend([
        ("/witness_early_loss", n(693_147)),
        ("/witness_equal_score", n(221)),
        ("/at_the_old_cut", s("Eligible")),
        ("/lane_swapped", n(230)),
        ("/scored_across_lanes", n(226)),
        ("/tape_left_out", n(232)),
        ("/tape_one_record_short", n(232)),
        ("/nothing_left_out", n(0)),
        ("/before_it_was_resolved", s("Eligible")),
    ]);
    expected
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    use fdcare_core::ids::ClaimId;
    use fdcare_ledger::forecast::PrincipalKind;
    use fdcare_ledger::tape::{ResolutionKind, populate_section_10_4_week_1_tape};
    use fdcare_ledger::witness::{AcceptedTimeSource, GitAnchorMintInput, GitAnchorToken};

    use crate::e2e::parse_json;
    use crate::tape::make_sim_forecast;

    const CAPTURED_SECS: i64 = 8_600_000;

    /// What `forecast-register-fixture seed` leaves on disk, in memory.
    fn store() -> Result<InMemoryFaultStore, Refused> {
        let quiet = &mut NoopTraceSink;
        let lane = Section10Lane::WonderProvisionalResidence;
        let mut store = InMemoryFaultStore::new(b"wp-07 unit");
        let mut forecasts = LedgerWriter::open(&mut store, SIM, CellId::Forecast, 1, quiet)?;
        let mut captures = LedgerWriter::open(&mut store, SIM, CellId::Tape, 1, quiet)?;
        let mut registry = ForecastRegistry::new(SIM);
        let mut tape = TapeRegistry::new(SIM);
        let entries = populate_section_10_4_week_1_tape(
            &mut tape,
            &mut store,
            &mut captures,
            seconds(CAPTURED_SECS)?,
            DcInstant::EPOCH,
            quiet,
        )?;
        let mut record = make_sim_forecast(
            "q-bd061",
            "old-slot",
            PrincipalKind::Baseline,
            "seasonal-naive",
            lane,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".to_owned(),
            },
            1_000,
            2_000,
            vec![500_000, 500_000],
        );
        record.required_baselines.clear();
        let recorded = clock(record.registered_at)?;
        let first = registry.register(&mut store, &mut forecasts, record, None, recorded, quiet)?;
        let capture = entries
            .iter()
            .find(|entry| entry.entry.lane == lane.lane_id())
            .ok_or("no capture")?;
        let at = seconds(CAPTURED_SECS + 100)?;
        registry.resolve_from_tape(
            &mut store,
            &mut forecasts,
            &mut captures,
            &mut tape,
            &first.forecast_id,
            &capture.entry.vintage,
            capture.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"outcome")),
            Some(0),
            ResolutionKind::First,
            at,
            StalenessMonitor::new(lane.default_max_age())?,
            clock(at)?,
            quiet,
        )?;
        captures.close(&mut store)?;
        forecasts.close(&mut store)?;
        Ok(store)
    }

    /// The receipt the local stand-in would give, without a repository.
    fn receipt(
        of: &CommittedForecast,
        world: WorldKind,
        received: i64,
    ) -> Result<WitnessReceipt, Refused> {
        let body = batch(of, world)?.body_digest()?;
        let head = registration_cut(of);
        let token = GitAnchorToken::mint_attested(
            &sim_shim_verifier_key(),
            GitAnchorMintInput {
                remote_url: SIM_STANDIN_REMOTE_URI.to_owned(),
                ref_name: anchor::ANCHOR_GIT_REF.to_owned(),
                commit_oid: "0123456789abcdef0123456789abcdef01234567".to_owned(),
                batch_body: body,
                anchor_ref: head.to_anchor_ref()?,
                prior_remote_accepted: seconds(PRIOR_SECS)?,
                remote_received_at: seconds(received)?,
                accepted_source: AcceptedTimeSource::SimShimReceiveEvent,
                commit_author_time: None,
                commit_committer_time: None,
            },
        )?;
        Ok(WitnessReceipt::from_git_anchor_token(body, head, &token)?)
    }

    fn receipts(of: &CommittedForecast, world: WorldKind) -> Result<Receipts, Refused> {
        Ok([receipt(of, world, EARLY_SECS)?, receipt(of, world, 2_000)?])
    }

    /// The step of the scenario has to expect what the same check says of the store in memory.
    fn holds(step: &str, (ok, facts): (bool, Facts)) {
        let (_, answer, _) = report(ok, facts);
        let answer = parse_json(answer.trim()).expect("json");
        let script = e2e_script();
        let step = script.steps.iter().find(|one| one.name == step);
        for (path, expected) in &step.expect("a step").expect.json_paths {
            assert_eq!(
                path.resolve(&answer),
                Some(expected),
                "{}: {}",
                path.as_str(),
                answer.to_canonical_json()
            );
        }
    }

    #[test]
    fn a_registration_survives_every_cut_of_it_once() {
        holds("bd-031-recovery", recovery(&store().unwrap()).unwrap());
    }

    #[test]
    fn a_write_through_the_journal_names_its_entry() {
        holds("bd-031-journal", journal(&store().unwrap()).unwrap());
    }

    #[test]
    fn a_witness_counts_only_before_the_cutoff_and_outside_the_synthetic_world() {
        let store = store().unwrap();
        let of = seeded(&mut store.clone()).unwrap();
        let [own, shadow] = [SIM, WorldKind::Shadow].map(|world| receipts(&of, world).unwrap());
        holds(
            "bd-032-anchor",
            witnessed(&store, &of, &own, &shadow).unwrap(),
        );
        // Neither receipt speaks for the batch of the other world.
        assert!(witnessed(&store, &of, &shadow, &own).is_err());
    }

    #[test]
    fn four_operations_at_one_closed_cut_leave_the_original_as_it_was() {
        let store = store().unwrap();
        let of = seeded(&mut store.clone()).unwrap();
        let own = receipts(&of, SIM).unwrap();
        holds("bd-033-closed-cut", closed_cut(&store, &own).unwrap());
    }

    #[test]
    fn every_refusal_comes_from_its_own_attempt_and_leaves_the_expected_records() {
        let store = store().unwrap();
        let of = seeded(&mut store.clone()).unwrap();
        let [early, _] = receipts(&of, SIM).unwrap();
        for (code, exit, tried, records) in REFUSALS {
            let (left, answer, _) = refusal(code, &mut store.clone(), &early)
                .unwrap_or_else(|fault| panic!("{tried}: {fault}"));
            assert_eq!(left, exit, "{tried}: {answer}");
            let answer = parse_json(answer.trim()).expect("json");
            let id = text(&answer, &["refusal_code"]);
            assert_eq!(id, Ok(format!("FDCARE-REF-{code}")), "{tried}");
            assert_eq!(
                at(&answer, &["forecast_records"]),
                Some(&JsonValue::Int(records)),
                "{tried}"
            );
        }
        assert!(attempt(999, &mut store.clone(), &early).is_err_and(|fault| fault.code.is_none()));
    }

    #[test]
    fn the_books_are_followed_only_while_every_link_holds() {
        let store = store().unwrap();
        let books = in_copy(&store, CellId::Forecast).unwrap();
        assert_eq!((books.records.len(), books.starts.len()), (4, 4));
        let head = store.read_committed_head(SIM, CellId::Forecast).unwrap();
        assert_eq!(
            head.map(|head| (head.seq, head.digest)),
            Some((3, books.head))
        );
        assert_eq!(reencoded(&books).unwrap(), 4);
        assert_eq!(
            reencoded(&in_copy(&store, CellId::Tape).unwrap()).unwrap(),
            8
        );

        let bodies = |digest: Digest32| {
            let body = store.read_cas_object(SIM, digest).map_err(err)?;
            body.ok_or_else(|| "missing".to_owned())
        };
        let read = |bytes: &[u8]| follow(bytes.to_vec(), CellId::Forecast, bodies);
        assert!(read(&books.bytes).is_ok());
        assert!(read(&books.bytes[..books.starts[0]]).is_err(), "no record");
        assert!(read(&books.bytes[..books.bytes.len() - 1]).is_err(), "torn");
        let mut skipped = books.bytes[..books.starts[1]].to_vec();
        skipped.extend_from_slice(&books.bytes[books.starts[2]..]);
        assert!(read(&skipped).is_err(), "a record is missing");
        assert!(follow(books.bytes.clone(), CellId::Tape, bodies).is_err());
        let other = |_: Digest32| Ok(b"another body".to_vec());
        assert!(follow(books.bytes.clone(), CellId::Forecast, other).is_err());
    }

    #[test]
    fn a_category_is_read_only_from_an_observation() {
        let observed = [b"FDCO\x01\x00".as_slice(), &7u64.to_le_bytes()].concat();
        assert_eq!(category(&observed), Some(7));
        assert_eq!(category(&observed[..13]), None);
        assert_eq!(category(b"FDFC\x01\x00\0\0\0\0\0\0\0\0"), None);
    }

    #[test]
    fn each_part_has_its_step_and_every_refusal_its_code() {
        let script = e2e_script();
        let names: BTreeSet<&str> = script.steps.iter().map(|step| step.name.as_str()).collect();
        assert_eq!(names.len(), script.steps.len(), "a step name is used twice");
        for part in [
            "012", "031", "032", "033", "034", "042", "061", "219", "220",
        ] {
            let part = format!("bd-{part}-");
            assert!(names.iter().any(|name| name.starts_with(&part)), "{part}");
        }
        for step in &script.steps {
            let refusal = step.expect.refusal.is_some();
            assert_eq!(
                step.name.starts_with("neg-"),
                refusal && step.argv[0] == "xtask",
                "{}",
                step.name
            );
        }
        let at = |name: &str| script.steps.iter().position(|step| step.name == name);
        let kept = at("append-only").expect("a step");
        assert!(
            at("bd-042-live").is_some_and(|live| live < kept),
            "nothing registers after it"
        );
    }
}
