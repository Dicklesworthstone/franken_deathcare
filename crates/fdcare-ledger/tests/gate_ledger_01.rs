//! `GATE-LEDGER-01` crash, real-filesystem restart, and cross-cell race verification suite
//! (plan §12.6, §35.2, `BD-031`, `ADR-LEDGER-07`, `ADR-LEDGER-08`, `ADR-LEDGER-10`).
//!
//! Covers every clause of `GATE-LEDGER-01`:
//! 1. **Crash suite (`seeds 0..=999`):** crashes the writer at every reserve/CAS/segment/head/dir
//!    and rotation boundary over all 1,000 Philox4x32-10 seeds -> `0` torn records published,
//!    `0` duplicate applies, `100%` chain audit, bit-identical as-of replay.
//! 2. **Real-filesystem process restarts (`FsStore` on real OS files + `sync_all` + atomic rename):**
//!    (a) acknowledged-tail corruption, (b) missing CAS root, (c) stale-fence competing writer,
//!    (d) cross-cell operation cut mid-publish -> each quarantines or recovers to a
//!    dependency-closed anchor, and none publishes corrupted or uncommitted data.
//! 3. **Cross-cell race suite (`seeds 0..=999`, R3-M18):** same-cell "two 70-unit reservations
//!    on 100", custody move vs licence revocation, reservation vs budget debit, licence revocation
//!    vs disposition commit, sequencer crash between `CELL-OPJ` decision and cell publication
//!    (exactly-once republish), and restore below `HighWaterWitness` refusing action verbs (`233`)
//!    until a performed `RestoreReconciled` act lifts recovery quarantine.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use fdcare_core::acts::{HumanId, HumanRoleKey};
use fdcare_core::ids::{Digest32, RoleId, TenantId, WorldKind};
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_ledger::cas::{
    MetadataContract, RetentionClass, put_cas_chunked_with_size, read_cas_verified,
};
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, BudgetSequencer, CellId, CellMacKey, CommitSequencer, CommittedHead,
    EPOCH_HANDOVER_LEN, EpochHandover, HighWaterWitness, InMemoryFaultStore, InvariantScopeId,
    LedgerReader, LedgerRefusal, LedgerWriter, NoopTraceSink, OperationId, PlannedCellWrite,
    QuarantineInfo, RecordKind, RecordTime, RestoreReconciliation, SEGMENT_HEADER_LEN,
    SequencedOperationRequest, Store, StoreFault, StoreOp, WitnessedState, WriterLease,
    check_recovery_quarantine, guard_action_authority, handover_cell_epoch, reconcile_restore,
    recover_cell, verify_cell,
};
use fdcare_ledger::replay::{
    CustodyProjectionKernel, OperationsProjectionKernel, ReplayKernel, replay_at_anchor,
    verify_replay_match,
};

fn sim_time(us: i64) -> RecordTime {
    RecordTime::new(us, "sim_virtual_clock", 0).expect("valid sim RecordTime")
}

fn non_personal_req(body: Vec<u8>, us: i64, expected_seq: Option<u64>) -> AppendRequest {
    AppendRequest {
        world: WorldKind::Sim,
        kind: RecordKind::ClaimCommit,
        body_bytes: body,
        deps: Vec::new(),
        recorded: sim_time(us),
        metadata: MetadataContract::non_personal(),
        expected_seq,
    }
}

// ============================================================================
// 1. GATE-LEDGER-01 Crash Suite: Seeds 0..=999 across every durability boundary
// ============================================================================

#[test]
fn gate_ledger_01_crash_suite_seeds_0_to_999() {
    let mut sink = NoopTraceSink;
    let mut total_crash_cycles: u64 = 0;
    let mut torn_records_published: u64 = 0;
    let mut duplicate_applies: u64 = 0;
    let mut chain_audits_passed: u64 = 0;
    let mut replays_bit_identical: u64 = 0;

    // All 1,000 seeds `0..=999` (Philox4x32-10 L-03 deterministic schedule).
    for seed in 0u32..=999 {
        let blk = philox4x32_10([seed, 0x4352_4153, 0, 0], [0xFDC0_0031, seed]);
        // Pick deterministic partial-write cut byte offset inside frame wire (1..=64 bytes).
        let torn_cut = 1usize + (blk[0] as usize % 64);
        // Small rotation threshold (~220B) so multi-segment rotation is hit on every seed!
        let rotation_bytes = 190usize + (blk[1] as usize % 120);
        // Pre-crash committed prefix count (1..=3 records, crossing segment boundary on >= 2).
        let pre_count = 1u64 + u64::from(blk[2] % 3);

        let crash_boundaries: &[(&str, StoreFault, bool)] = &[
            (
                "put_cas",
                StoreFault::FailOn {
                    op: StoreOp::PutCas,
                    after_hits: 0,
                },
                false,
            ),
            (
                "fsync_cas",
                StoreFault::FailOn {
                    op: StoreOp::FsyncCas,
                    after_hits: 0,
                },
                false,
            ),
            (
                "append_segment",
                StoreFault::FailOn {
                    op: StoreOp::AppendSegment,
                    after_hits: 0,
                },
                false,
            ),
            (
                "partial_segment_torn_write",
                StoreFault::PartialSegmentWrite {
                    max_bytes: torn_cut,
                },
                false,
            ),
            (
                "fsync_segment",
                StoreFault::FailOn {
                    op: StoreOp::FsyncSegment,
                    after_hits: 0,
                },
                false,
            ),
            (
                "write_head",
                StoreFault::FailOn {
                    op: StoreOp::WriteHead,
                    after_hits: 0,
                },
                false,
            ),
            (
                "fsync_head_post_commit",
                StoreFault::FailOn {
                    op: StoreOp::FsyncHead,
                    after_hits: 0,
                },
                true,
            ),
            (
                "fsync_dir_post_commit",
                StoreFault::FailOn {
                    op: StoreOp::FsyncDir,
                    after_hits: 0,
                },
                true,
            ),
        ];

        // Build clean pre-crash prefix once per seed, then clone across all 8 crash boundaries.
        let mut base_store = InMemoryFaultStore::new(&seed.to_le_bytes());
        let mut base_writer = LedgerWriter::open_with_rotation_bytes(
            &mut base_store,
            WorldKind::Sim,
            CellId::Custody,
            1,
            rotation_bytes,
            &mut sink,
        )
        .expect("open base writer");
        let mut pre_head = None;
        for seq in 0..pre_count {
            let payload = format!("seed={seed};pre={seq};op=custody_leg");
            let c = base_writer
                .append(
                    &mut base_store,
                    non_personal_req(
                        payload.into_bytes(),
                        1_700_000_000_000_000 + (seq as i64) * 1000,
                        Some(seq),
                    ),
                    &mut sink,
                )
                .expect("pre append");
            pre_head = Some(c.head);
        }
        base_writer.close(&mut base_store).expect("close base");
        let pre_head = pre_head.expect("pre head present");

        let target_payload = format!("seed={seed};target_seq={pre_count};op=custody_transfer");
        let target_body_digest = fdcare_ledger::cas::compute_cas_digest(target_payload.as_bytes());

        for &(label, fault, head_already_advanced) in crash_boundaries {
            total_crash_cycles += 1;
            let mut store = base_store.clone();
            let mut writer = LedgerWriter::open_with_rotation_bytes(
                &mut store,
                WorldKind::Sim,
                CellId::Custody,
                1,
                rotation_bytes,
                &mut sink,
            )
            .expect("reopen writer");

            store.set_fault(Some(fault));
            let err = writer
                .append(
                    &mut store,
                    non_personal_req(
                        target_payload.as_bytes().to_vec(),
                        1_700_000_000_000_000 + (pre_count as i64) * 1000,
                        Some(pre_count),
                    ),
                    &mut sink,
                )
                .expect_err("injected crash boundary must fail append");
            assert!(
                matches!(err, LedgerRefusal::StoreIo { .. }),
                "seed={seed} boundary={label}: expected StoreIo, got {err}"
            );

            // Process restart & recovery
            store.simulate_restart();
            let rec = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .unwrap_or_else(|e| panic!("seed={seed} boundary={label} recovery failed: {e}"));

            let expected_count_after_crash = if head_already_advanced {
                pre_count + 1
            } else {
                pre_count
            };
            if rec.record_count != expected_count_after_crash {
                torn_records_published += 1;
            }
            if !head_already_advanced {
                assert_eq!(
                    rec.recovered_head,
                    Some(pre_head),
                    "seed={seed} boundary={label}: head must remain at prior committed head"
                );
            }

            // Full chain audit must pass 100% with 0 remaining tail bytes.
            let verify = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .unwrap_or_else(|e| {
                    panic!("seed={seed} boundary={label} post-recovery verify failed: {e}")
                });
            assert_eq!(verify.uncommitted_tail_bytes, 0);
            assert_eq!(verify.record_count, expected_count_after_crash);
            chain_audits_passed += 1;

            // Idempotent caller retry after restart: check committed records first so a post-head
            // crash NEVER produces a duplicate apply!
            let reader = LedgerReader::new(WorldKind::Sim).with_cell_epoch(CellId::Custody, 1);
            let committed_now = reader
                .read_committed_records(&mut store, CellId::Custody, &mut sink)
                .expect("read committed");
            let already_committed = committed_now.iter().any(|r| r.body == target_body_digest);
            if !already_committed {
                let mut w_retry = LedgerWriter::open_with_rotation_bytes(
                    &mut store,
                    WorldKind::Sim,
                    CellId::Custody,
                    1,
                    rotation_bytes,
                    &mut sink,
                )
                .expect("reopen retry");
                let c_retry = w_retry
                    .append(
                        &mut store,
                        non_personal_req(
                            target_payload.as_bytes().to_vec(),
                            1_700_000_000_000_000 + (pre_count as i64) * 1000,
                            Some(pre_count),
                        ),
                        &mut sink,
                    )
                    .expect("retry append succeeds");
                assert_eq!(c_retry.record.seq, pre_count);
                w_retry.close(&mut store).expect("close retry");
            }

            // Assert exact record count = pre_count + 1 and exact-once occurrence of target body!
            let final_records = reader
                .read_committed_records(&mut store, CellId::Custody, &mut sink)
                .expect("read final records");
            let target_matches = final_records
                .iter()
                .filter(|r| r.body == target_body_digest)
                .count();
            if target_matches != 1 || final_records.len() as u64 != pre_count + 1 {
                duplicate_applies += 1;
            }

            // Bit-identical as-of replay check at the recovered anchor!
            let anchor = reader
                .snapshot_anchor(&mut store, &[CellId::Custody], &mut sink)
                .expect("snapshot anchor");
            let mut k1_c = CustodyProjectionKernel::new();
            let mut k1_o = OperationsProjectionKernel::new();
            let mut ks1: [&mut dyn ReplayKernel; 2] = [&mut k1_c, &mut k1_o];
            let rep1 = replay_at_anchor(
                &mut store,
                WorldKind::Sim,
                &anchor,
                &reader,
                &mut ks1,
                &mut sink,
            )
            .expect("replay 1");

            let mut k2_c = CustodyProjectionKernel::new();
            let mut k2_o = OperationsProjectionKernel::new();
            let mut ks2: [&mut dyn ReplayKernel; 2] = [&mut k2_c, &mut k2_o];
            let rep2 = replay_at_anchor(
                &mut store,
                WorldKind::Sim,
                &anchor,
                &reader,
                &mut ks2,
                &mut sink,
            )
            .expect("replay 2");

            verify_replay_match(&rep1, &rep2, &mut sink)
                .unwrap_or_else(|e| panic!("seed={seed} boundary={label} replay diverged: {e}"));
            assert_eq!(k1_c.total_events, pre_count + 1);
            replays_bit_identical += 1;
        }
    }

    assert_eq!(total_crash_cycles, 1000 * 8);
    assert_eq!(torn_records_published, 0);
    assert_eq!(duplicate_applies, 0);
    assert_eq!(chain_audits_passed, total_crash_cycles);
    assert_eq!(replays_bit_identical, total_crash_cycles);
}

// ============================================================================
// 2. Real-Filesystem Process Restarts (`FsStore` inside tests/ only!)
// ============================================================================

/// Real POSIX filesystem `Store` implementation for integration restart tests
/// (real files, `File::sync_all()`, atomic temp-file + `fs::rename()` for heads,
/// directory `sync_all`, zero shared in-memory state across cold restarts).
struct FsStore {
    root: PathBuf,
    key_seed: Vec<u8>,
    leases: BTreeMap<(WorldKind, CellId, u64), u64>,
    next_lease_token: u64,
}

impl FsStore {
    fn open(root: PathBuf, key_seed: &[u8]) -> Self {
        fs::create_dir_all(root.join("cas")).expect("create cas dir");
        fs::create_dir_all(root.join("cells")).expect("create cells dir");
        fs::create_dir_all(root.join("witnesses")).expect("create witnesses dir");
        Self {
            root,
            key_seed: key_seed.to_vec(),
            leases: BTreeMap::new(),
            next_lease_token: 1,
        }
    }

    fn world_dir(world: WorldKind) -> &'static str {
        match world {
            WorldKind::Sim => "sim",
            WorldKind::Replay => "replay",
            WorldKind::Shadow => "shadow",
            WorldKind::Real => "real",
        }
    }

    fn cas_path(&self, world: WorldKind, digest: Digest32) -> PathBuf {
        self.root
            .join("cas")
            .join(Self::world_dir(world))
            .join(format!("{}.obj", digest.to_hex()))
    }

    fn cell_dir(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.root
            .join("cells")
            .join(Self::world_dir(world))
            .join(cell.cli_slug())
    }

    fn segment_path(&self, world: WorldKind, cell: CellId, epoch: u64, seg_idx: u64) -> PathBuf {
        self.cell_dir(world, cell)
            .join(format!("ep{epoch:08}_seg{seg_idx:08}.fdlg"))
    }

    fn head_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("committed_head.bin")
    }

    fn active_epoch_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("active_epoch.txt")
    }

    fn handovers_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("handovers.bin")
    }

    fn quarantine_path(&self, world: WorldKind, cell: CellId) -> PathBuf {
        self.cell_dir(world, cell).join("quarantine.txt")
    }

    fn map_io(op: &'static str, err: std::io::Error) -> LedgerRefusal {
        LedgerRefusal::StoreIo {
            op,
            detail: err.to_string(),
        }
    }

    fn atomic_write_file(op: &'static str, path: &Path, bytes: &[u8]) -> Result<(), LedgerRefusal> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Self::map_io(op, e))?;
        }
        let tmp = path.with_extension("tmp");
        let mut f = File::create(&tmp).map_err(|e| Self::map_io(op, e))?;
        f.write_all(bytes).map_err(|e| Self::map_io(op, e))?;
        f.sync_all().map_err(|e| Self::map_io(op, e))?;
        drop(f);
        fs::rename(&tmp, path).map_err(|e| Self::map_io(op, e))?;
        Ok(())
    }

    fn sync_dir_path(op: &'static str, dir: &Path) -> Result<(), LedgerRefusal> {
        fs::create_dir_all(dir).map_err(|e| Self::map_io(op, e))?;
        let d = File::open(dir).map_err(|e| Self::map_io(op, e))?;
        d.sync_all().map_err(|e| Self::map_io(op, e))?;
        Ok(())
    }
}

impl Store for FsStore {
    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        let p = self.cas_path(world, digest);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| Self::map_io("put_cas_object", e))?;
        }
        let mut f = File::create(&p).map_err(|e| Self::map_io("put_cas_object", e))?;
        f.write_all(bytes)
            .map_err(|e| Self::map_io("put_cas_object", e))?;
        Ok(())
    }

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal> {
        let p = self.cas_path(world, digest);
        let f = OpenOptions::new()
            .read(true)
            .open(&p)
            .map_err(|e| Self::map_io("fsync_cas", e))?;
        f.sync_all().map_err(|e| Self::map_io("fsync_cas", e))?;
        if let Some(parent) = p.parent() {
            Self::sync_dir_path("fsync_cas_dir", parent)?;
        }
        Ok(())
    }

    fn read_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<Option<Vec<u8>>, LedgerRefusal> {
        let p = self.cas_path(world, digest);
        if !p.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&p).map_err(|e| Self::map_io("read_cas_object", e))?;
        Ok(Some(bytes))
    }

    fn has_durable_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        Ok(self.cas_path(world, digest).exists())
    }

    fn append_segment_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.append_segment_part_bytes(world, cell, epoch, 0, bytes)
    }

    fn fsync_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<(), LedgerRefusal> {
        self.fsync_segment_part(world, cell, epoch, 0)
    }

    fn read_segment_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        self.read_segment_part_bytes(world, cell, epoch, 0)
    }

    fn truncate_segment(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        self.truncate_segment_part(world, cell, epoch, 0, new_len)
    }

    fn list_segment_indices(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u64>, LedgerRefusal> {
        let dir = self.cell_dir(world, cell);
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let prefix = format!("ep{epoch:08}_seg");
        let mut indices = Vec::new();
        for entry in fs::read_dir(&dir).map_err(|e| Self::map_io("list_segment_indices", e))? {
            let entry = entry.map_err(|e| Self::map_io("list_segment_indices", e))?;
            let name = entry.file_name();
            let Some(s) = name.to_str() else { continue };
            if let Some(rest) = s.strip_prefix(&prefix)
                && let Some(num_str) = rest.strip_suffix(".fdlg")
                && let Ok(idx) = num_str.parse::<u64>()
                && entry
                    .metadata()
                    .map_err(|e| Self::map_io("list_segment_indices", e))?
                    .len()
                    > 0
            {
                indices.push(idx);
            }
        }
        indices.sort_unstable();
        Ok(indices)
    }

    fn append_segment_part_bytes(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| Self::map_io("append_segment_part_bytes", e))?;
        }
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .map_err(|e| Self::map_io("append_segment_part_bytes", e))?;
        f.write_all(bytes)
            .map_err(|e| Self::map_io("append_segment_part_bytes", e))?;
        Ok(())
    }

    fn fsync_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<(), LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        let f = OpenOptions::new()
            .read(true)
            .open(&p)
            .map_err(|e| Self::map_io("fsync_segment_part", e))?;
        f.sync_all()
            .map_err(|e| Self::map_io("fsync_segment_part", e))?;
        Ok(())
    }

    fn read_segment_part_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        if !p.exists() {
            return Ok(Vec::new());
        }
        fs::read(&p).map_err(|e| Self::map_io("read_segment_part_bytes", e))
    }

    fn truncate_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        let p = self.segment_path(world, cell, epoch, segment_index);
        if !p.exists() {
            return Ok(());
        }
        let f = OpenOptions::new()
            .write(true)
            .open(&p)
            .map_err(|e| Self::map_io("truncate_segment_part", e))?;
        f.set_len(new_len as u64)
            .map_err(|e| Self::map_io("truncate_segment_part", e))?;
        f.sync_all()
            .map_err(|e| Self::map_io("truncate_segment_part", e))?;
        Ok(())
    }

    fn write_committed_head(
        &mut self,
        world: WorldKind,
        head: CommittedHead,
    ) -> Result<(), LedgerRefusal> {
        let p = self.head_path(world, head.cell);
        Self::atomic_write_file("write_committed_head", &p, &head.to_canonical_bytes())?;
        let ep_p = self.active_epoch_path(world, head.cell);
        let cur = self.active_epoch(world, head.cell)?.unwrap_or(0);
        if head.epoch >= cur {
            Self::atomic_write_file(
                "write_active_epoch",
                &ep_p,
                head.epoch.to_string().as_bytes(),
            )?;
        }
        Ok(())
    }

    fn fsync_head(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        let p = self.head_path(world, cell);
        let f = OpenOptions::new()
            .read(true)
            .open(&p)
            .map_err(|e| Self::map_io("fsync_head", e))?;
        f.sync_all().map_err(|e| Self::map_io("fsync_head", e))?;
        Ok(())
    }

    fn read_committed_head(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Option<CommittedHead>, LedgerRefusal> {
        let p = self.head_path(world, cell);
        if !p.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&p).map_err(|e| Self::map_io("read_committed_head", e))?;
        Ok(Some(CommittedHead::decode_canonical(&bytes)?))
    }

    fn fsync_dir(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        let dir = self.cell_dir(world, cell);
        Self::sync_dir_path("fsync_dir", &dir)
    }

    fn acquire_writer_lease(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<WriterLease, LedgerRefusal> {
        if let Some(active) = self.active_epoch(world, cell)?
            && epoch < active
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: format!("fs stale epoch {epoch} fenced by active epoch {active}"),
            });
        }
        let key = (world, cell, epoch);
        if self.leases.contains_key(&key) {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "fs writer lease already held".to_string(),
            });
        }
        let token = self.next_lease_token;
        self.next_lease_token = self.next_lease_token.saturating_add(1);
        self.leases.insert(key, token);
        let ep_p = self.active_epoch_path(world, cell);
        let cur = self.active_epoch(world, cell)?.unwrap_or(0);
        if epoch >= cur {
            Self::atomic_write_file("write_active_epoch", &ep_p, epoch.to_string().as_bytes())?;
        }
        Ok(WriterLease {
            world,
            cell,
            epoch,
            token,
        })
    }

    fn release_writer_lease(&mut self, lease: WriterLease) -> Result<(), LedgerRefusal> {
        let key = (lease.world, lease.cell, lease.epoch);
        if self.leases.get(&key).copied() == Some(lease.token) {
            self.leases.remove(&key);
            Ok(())
        } else {
            Err(LedgerRefusal::WriterConflict {
                cell: lease.cell,
                epoch: lease.epoch,
                detail: "fs release non-active lease".to_string(),
            })
        }
    }

    fn is_writer_lease_active(&self, lease: WriterLease) -> bool {
        if let Ok(Some(active)) = self.active_epoch(lease.world, lease.cell)
            && lease.epoch < active
        {
            return false;
        }
        self.leases
            .get(&(lease.world, lease.cell, lease.epoch))
            .copied()
            == Some(lease.token)
    }

    fn active_epoch(&self, world: WorldKind, cell: CellId) -> Result<Option<u64>, LedgerRefusal> {
        let p = self.active_epoch_path(world, cell);
        if p.exists() {
            let text = fs::read_to_string(&p).map_err(|e| Self::map_io("active_epoch", e))?;
            if let Ok(ep) = text.trim().parse::<u64>() {
                return Ok(Some(ep));
            }
        }
        Ok(self.read_committed_head(world, cell)?.map(|h| h.epoch))
    }

    fn record_epoch_handover(
        &mut self,
        world: WorldKind,
        handover: EpochHandover,
    ) -> Result<(), LedgerRefusal> {
        let cell = handover.cell;
        self.leases
            .retain(|&(w, c, e), _| !(w == world && c == cell && e <= handover.from_epoch));
        let mut all = self.read_epoch_handovers(world, cell)?;
        if !all.contains(&handover) {
            all.push(handover);
            all.sort_by_key(|h| (h.from_epoch, h.to_epoch));
        }
        let mut raw = Vec::with_capacity(all.len() * EPOCH_HANDOVER_LEN);
        for ho in &all {
            raw.extend_from_slice(&ho.to_canonical_bytes());
        }
        let ho_path = self.handovers_path(world, cell);
        Self::atomic_write_file("record_epoch_handover", &ho_path, &raw)?;
        let ep_p = self.active_epoch_path(world, cell);
        Self::atomic_write_file(
            "write_active_epoch",
            &ep_p,
            handover.to_epoch.to_string().as_bytes(),
        )?;
        Ok(())
    }

    fn read_epoch_handovers(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Vec<EpochHandover>, LedgerRefusal> {
        let p = self.handovers_path(world, cell);
        if !p.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read(&p).map_err(|e| Self::map_io("read_epoch_handovers", e))?;
        let mut out = Vec::new();
        for chunk in raw.chunks(EPOCH_HANDOVER_LEN) {
            out.push(EpochHandover::decode_canonical(chunk)?);
        }
        Ok(out)
    }

    fn quarantine_cell(&mut self, info: QuarantineInfo) {
        let p = self.quarantine_path(info.world, info.cell);
        let content = format!("{}\n{}", info.preserved_segment_len, info.detail);
        let _ = Self::atomic_write_file("quarantine_cell", &p, content.as_bytes());
    }

    fn quarantine_info(&self, world: WorldKind, cell: CellId) -> Option<QuarantineInfo> {
        let p = self.quarantine_path(world, cell);
        if !p.exists() {
            return None;
        }
        let text = fs::read_to_string(&p).ok()?;
        let mut lines = text.lines();
        let preserved_segment_len = lines
            .next()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let detail = lines.collect::<Vec<_>>().join("\n");
        Some(QuarantineInfo {
            world,
            cell,
            detail,
            preserved_segment_len,
        })
    }

    fn cell_mac_key(&self, world: WorldKind, cell: CellId) -> Option<CellMacKey> {
        Some(CellMacKey::derive_for_test(&self.key_seed, world, cell))
    }
}

fn fs_test_dir(case_name: &str) -> PathBuf {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("test-tmp")
        .join(format!(
            "gate-ledger-01-pid{}-{case_name}",
            std::process::id()
        ));
    fs::create_dir_all(&base).expect("create fs test dir");
    base
}

#[test]
fn gate_ledger_01_real_filesystem_process_restarts() {
    let mut sink = NoopTraceSink;

    // ------------------------------------------------------------------------
    // Case (a): Acknowledged-tail corruption on disk -> cold restart quarantines (235),
    // preserves raw bytes untouched, and NEVER publishes!
    // Also verify uncommitted tail past CommittedHead on disk recovers cleanly.
    // ------------------------------------------------------------------------
    {
        let dir = fs_test_dir("case_a_ack_tail_corrupt");
        let seed = b"fs-restart-case-a";
        {
            let mut store = FsStore::open(dir.clone(), seed);
            let mut w =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect("open fs writer");
            for i in 0u64..3 {
                w.append(
                    &mut store,
                    non_personal_req(
                        format!("fs_ack_record_{i}").into_bytes(),
                        1_700_000_000_000_000 + (i as i64) * 1000,
                        Some(i),
                    ),
                    &mut sink,
                )
                .expect("fs append");
            }
            w.close(&mut store).expect("close");

            // First test: append uncommitted garbage bytes strictly beyond CommittedHead on disk.
            let seg_path = store.segment_path(WorldKind::Sim, CellId::Custody, 1, 0);
            let mut f = OpenOptions::new()
                .append(true)
                .open(&seg_path)
                .expect("open seg");
            f.write_all(b"UNCOMMITTED_TORN_TAIL_BYTES")
                .expect("write tail");
            f.sync_all().expect("sync tail");
        }
        // Cold restart #1: uncommitted tail is abandoned cleanly and head stays at seq 2!
        {
            let mut store = FsStore::open(dir.clone(), seed);
            let rec = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect("cold restart must abandon uncommitted tail cleanly");
            assert_eq!(rec.record_count, 3);
            assert_eq!(
                rec.abandoned_tail_bytes,
                b"UNCOMMITTED_TORN_TAIL_BYTES".len()
            );

            // Now corrupt 1 byte INSIDE the acknowledged/committed prefix on disk!
            let seg_path = store.segment_path(WorldKind::Sim, CellId::Custody, 1, 0);
            let mut raw = fs::read(&seg_path).expect("read seg");
            raw[SEGMENT_HEADER_LEN + 24] ^= 0x01;
            fs::write(&seg_path, &raw).expect("write corrupt seg");
        }
        // Cold restart #2: MUST quarantine (235), preserve corrupt bytes, refuse writes!
        {
            let mut store = FsStore::open(dir.clone(), seed);
            let seg_path = store.segment_path(WorldKind::Sim, CellId::Custody, 1, 0);
            let before = fs::read(&seg_path).expect("read corrupt seg");
            let err = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("acknowledged-prefix corruption on disk must quarantine");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            assert!(
                store
                    .quarantine_info(WorldKind::Sim, CellId::Custody)
                    .is_some()
            );
            assert_eq!(fs::read(&seg_path).expect("read post"), before);

            // Cold restart #3: quarantined cell persists across restart and NEVER publishes!
            let mut store2 = FsStore::open(dir, seed);
            let open_err =
                LedgerWriter::open(&mut store2, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect_err("quarantined fs cell must refuse writes after restart");
            assert_eq!(open_err.code(), 235);
        }
    }

    // ------------------------------------------------------------------------
    // Case (b): Missing CAS root on disk -> cold restart quarantines (235),
    // NEVER recreates the missing CAS object, and refuses writes!
    // ------------------------------------------------------------------------
    {
        let dir = fs_test_dir("case_b_missing_cas_root");
        let seed = b"fs-restart-case-b";
        let root_digest;
        {
            let mut store = FsStore::open(dir.clone(), seed);
            let payload: Vec<u8> = (0..(4 * 512))
                .map(|i| ((i * 17 + 3) & 0xFF) as u8)
                .collect();
            let put = put_cas_chunked_with_size(
                &mut store,
                WorldKind::Sim,
                CellId::Custody,
                &payload,
                512,
            )
            .expect("put chunked cas on disk");
            root_digest = put.manifest.object.root;
            let mut w =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect("open");
            w.append_with_prestored_body(
                &mut store,
                non_personal_req(Vec::new(), 1_700_000_000_000_000, Some(0)),
                root_digest,
                &mut sink,
            )
            .expect("commit chunked body");
            w.close(&mut store).expect("close");

            // Simulate missing CAS root on disk by moving the root file aside (zero deletion!).
            let cas_root_path = store.cas_path(WorldKind::Sim, root_digest);
            let moved_aside = cas_root_path.with_extension("missing_sim");
            fs::rename(&cas_root_path, &moved_aside).expect("move CAS root aside");
        }
        // Cold restart: MUST quarantine with 235 and NEVER recreate the CAS root!
        {
            let mut store = FsStore::open(dir, seed);
            let err = recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("missing CAS root on disk must quarantine with 235");
            assert_eq!(err.code(), 235);
            assert_eq!(err.exit_code(), 8);
            assert!(
                store
                    .quarantine_info(WorldKind::Sim, CellId::Custody)
                    .is_some()
            );
            assert!(
                !store.cas_path(WorldKind::Sim, root_digest).exists(),
                "missing CAS root must NEVER be recreated"
            );
            let open_err =
                LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                    .expect_err("cannot write to quarantined cell");
            assert_eq!(open_err.code(), 235);
        }
    }

    // ------------------------------------------------------------------------
    // Case (c): Stale-fence competing writer on disk -> old epoch refused (231),
    // never publishes; new epoch continues chain cleanly across handover!
    // ------------------------------------------------------------------------
    {
        let dir = fs_test_dir("case_c_stale_fence");
        let seed = b"fs-restart-case-c";
        let mut stale_store = FsStore::open(dir.clone(), seed);
        let mut stale_writer = LedgerWriter::open(
            &mut stale_store,
            WorldKind::Sim,
            CellId::Custody,
            1,
            &mut sink,
        )
        .expect("open epoch 1");
        let c0 = stale_writer
            .append(
                &mut stale_store,
                non_personal_req(b"fs_epoch1_seq0".to_vec(), 1_700_000_000_000_000, Some(0)),
                &mut sink,
            )
            .expect("commit epoch 1 seq 0");

        // Second process cold-opens store, records handover 1 -> 2, and commits seq 1 in epoch 2!
        let head_ep2;
        {
            let mut proc2 = FsStore::open(dir.clone(), seed);
            let _ho =
                handover_cell_epoch(&mut proc2, WorldKind::Sim, CellId::Custody, 1, 2, &mut sink)
                    .expect("handover 1 -> 2 on disk");
            let mut w2 =
                LedgerWriter::open(&mut proc2, WorldKind::Sim, CellId::Custody, 2, &mut sink)
                    .expect("open epoch 2");
            let c1 = w2
                .append(
                    &mut proc2,
                    non_personal_req(b"fs_epoch2_seq1".to_vec(), 1_700_000_000_001_000, Some(1)),
                    &mut sink,
                )
                .expect("commit epoch 2 seq 1");
            assert_eq!(c1.record.prev, c0.digest);
            head_ep2 = c1.head;
            w2.close(&mut proc2).expect("close w2");
        }

        // Stale Process A (still holding epoch 1 writer!) tries to append -> REFUSED 231, never publishes!
        let stale_err = stale_writer
            .append(
                &mut stale_store,
                non_personal_req(
                    b"stale_epoch1_illegal".to_vec(),
                    1_700_000_000_002_000,
                    Some(1),
                ),
                &mut sink,
            )
            .expect_err("stale-fence competing writer must refuse 231");
        assert_eq!(stale_err.code(), 231);
        assert_eq!(stale_err.exit_code(), 6);

        // Cold restart verifies head is untouched at epoch 2 seq 1 and stale epoch 1 open is refused!
        let mut proc3 = FsStore::open(dir, seed);
        let stale_open =
            LedgerWriter::open(&mut proc3, WorldKind::Sim, CellId::Custody, 1, &mut sink)
                .expect_err("cold stale epoch 1 open must refuse 231");
        assert_eq!(stale_open.code(), 231);
        let rep = verify_cell(&mut proc3, WorldKind::Sim, CellId::Custody, 2, &mut sink)
            .expect("epoch 2 chain clean");
        assert_eq!(rep.head, Some(head_ep2));
        assert_eq!(rep.record_count, 2);
    }

    // ------------------------------------------------------------------------
    // Case (d): Cross-cell operation cut mid-publish on disk -> cold restart
    // recovers cleanly to a dependency-closed anchor via exact-once republish!
    // ------------------------------------------------------------------------
    {
        let dir = fs_test_dir("case_d_cross_cell_mid_publish");
        let seed = b"fs-restart-case-d";
        let tenant = TenantId::mint("tenant-fs-01").expect("tenant");

        // Process 1 commits CELL-OPJ, publishes CELL-CUST, then crashes before CELL-RESV!
        {
            let mut store = FsStore::open(dir.clone(), seed);
            let mut seq = CommitSequencer::new(WorldKind::Sim, tenant.clone(), 1)
                .with_cell_epoch(CellId::Custody, 1)
                .with_cell_epoch(CellId::Reservation, 1);
            let reads = seq
                .snapshot_read_vector(
                    &mut store,
                    &[CellId::Custody, CellId::Reservation],
                    &mut sink,
                )
                .expect("reads");
            let req = SequencedOperationRequest {
                op: OperationId::from_label("fs-cross-cell-op-1"),
                reads,
                scopes: vec![InvariantScopeId::new("custody:resv:atomic").expect("scope")],
                writes: vec![
                    PlannedCellWrite {
                        cell: CellId::Custody,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"fs_custody_move:bay=C3".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(1_700_000_000_000_000),
                        metadata: MetadataContract::non_personal(),
                    },
                    PlannedCellWrite {
                        cell: CellId::Reservation,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"fs_resv_commit:retort=R1".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(1_700_000_000_000_000),
                        metadata: MetadataContract::non_personal(),
                    },
                ],
                lease: None,
                recorded: sim_time(1_700_000_000_000_000),
            };
            let crash = seq
                .submit_with_crash_after_publishes(
                    &mut store,
                    req,
                    |_, _| Ok(()),
                    Some(1),
                    &mut sink,
                )
                .expect_err("mid-publish crash after CELL-CUST");
            assert!(matches!(crash, LedgerRefusal::StoreIo { .. }));
        }

        // Cold restart Process 2: before republish, CELL-CUST cites CELL-OPJ#0 so an anchor
        // omitting CELL-OPJ refuses 232; then `recover_and_republish` publishes CELL-RESV ONCE
        // without duplicating CELL-CUST and produces a verified dependency-closed anchor!
        {
            let mut store = FsStore::open(dir, seed);
            let reader = LedgerReader::new(WorldKind::Sim);
            let cust_head = store
                .read_committed_head(WorldKind::Sim, CellId::Custody)
                .expect("read head")
                .expect("custody published");
            let unclosed_anchor = Anchor(vec![(CellId::Custody, cust_head.seq, cust_head.digest)]);
            let dep_err = reader
                .read_at_anchor(&mut store, CellId::Custody, &unclosed_anchor, &mut sink)
                .expect_err("anchor missing CELL-OPJ dependency must refuse 232");
            assert_eq!(dep_err.code(), 232);

            let mut seq = CommitSequencer::new(WorldKind::Sim, tenant, 1)
                .with_cell_epoch(CellId::Custody, 1)
                .with_cell_epoch(CellId::Reservation, 1);
            let rec = seq
                .recover_and_republish(&mut store, &mut sink)
                .expect("fs recover_and_republish");
            assert_eq!(rec.committed_entries, 1);
            assert_eq!(rec.already_published_writes, 1);
            assert_eq!(rec.republished_writes, 1);

            // Dependency-closed anchor now resolves ALL three cells cleanly!
            let cust_recs = reader
                .read_at_anchor(&mut store, CellId::Custody, &rec.closed_anchor, &mut sink)
                .expect("read custody at closed anchor");
            let resv_recs = reader
                .read_at_anchor(
                    &mut store,
                    CellId::Reservation,
                    &rec.closed_anchor,
                    &mut sink,
                )
                .expect("read reservation at closed anchor");
            assert_eq!(cust_recs.len(), 1);
            assert_eq!(resv_recs.len(), 1);
        }
    }
}

// ============================================================================
// 3. GATE-LEDGER-01 Cross-Cell Race Suite: Seeds 0..=999 (R3-M18 + INV-LEDGER-8)
// ============================================================================

fn read_sum_prefixed(
    store: &InMemoryFaultStore,
    world: WorldKind,
    cell: CellId,
    prefix: &str,
) -> i64 {
    let mut tmp = store.clone();
    let reader = LedgerReader::new(world).with_cell_epoch(cell, 1);
    let mut total = 0i64;
    if let Ok(recs) = reader.read_committed_records(&mut tmp, cell, &mut NoopTraceSink) {
        for rec in recs {
            if let Ok(body) = read_cas_verified(store, world, cell, rec.body)
                && let Ok(text) = std::str::from_utf8(&body)
                && let Some(val_str) = text.strip_prefix(prefix)
                && let Ok(v) = val_str.parse::<i64>()
            {
                total += v;
            }
        }
    }
    total
}

fn is_licence_revoked(store: &InMemoryFaultStore, world: WorldKind, role: &str) -> bool {
    let mut tmp = store.clone();
    let reader = LedgerReader::new(world).with_cell_epoch(CellId::Site, 1);
    let marker = format!("licence_revoked:{role}");
    if let Ok(recs) = reader.read_committed_records(&mut tmp, CellId::Site, &mut NoopTraceSink) {
        for rec in recs {
            if let Ok(body) = read_cas_verified(store, world, CellId::Site, rec.body)
                && body == marker.as_bytes()
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn gate_ledger_01_cross_cell_races_seeds_0_to_999() {
    let mut sink = NoopTraceSink;
    let tenant = TenantId::mint("tenant-race-01").expect("tenant");

    let mut same_cell_70_70_ok: u64 = 0;
    let mut custody_vs_licence_ok: u64 = 0;
    let mut resv_vs_budget_ok: u64 = 0;
    let mut disp_vs_licence_ok: u64 = 0;
    let mut sequencer_crash_republishes_exact: u64 = 0;

    // All 1,000 seeds `0..=999` driven by lifted L-03 Philox4x32-10.
    for seed in 0u32..=999 {
        let blk = philox4x32_10([seed, 0x5233_4D31, 8, 0], [0xFDC0_1800, seed]);
        let scenario = seed % 4;
        let first_is_a = (blk[0] & 1) == 0;
        let inject_seq_crash = blk[1].is_multiple_of(5); // 200+ sequencer crashes across 0..=999!
        let crash_after = usize::from((blk[2] & 1) as u8); // 0 (before any cell) or 1 (between cells)

        let mut store = InMemoryFaultStore::new(&seed.to_le_bytes());
        let mut seq = CommitSequencer::new(WorldKind::Sim, tenant.clone(), 1)
            .with_cell_epoch(CellId::Custody, 1)
            .with_cell_epoch(CellId::Site, 1)
            .with_cell_epoch(CellId::Reservation, 1)
            .with_cell_epoch(CellId::Trust, 1);
        let t0 = 1_700_000_000_000_000i64 + i64::from(seed) * 10_000;

        match scenario {
            // ----------------------------------------------------------------
            // Family 0: Same-cell "two 70-unit reservations on 100"
            // ----------------------------------------------------------------
            0 => {
                let cut = seq
                    .snapshot_read_vector(&mut store, &[CellId::Reservation], &mut sink)
                    .expect("cut");
                let make_resv = |tag: &str, reads| SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-resv-{tag}")),
                    reads,
                    scopes: vec![InvariantScopeId::new("capacity:cooler-100").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: CellId::Reservation,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"resv:70".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0),
                        metadata: MetadataContract::non_personal(),
                    }],
                    lease: None,
                    recorded: sim_time(t0),
                };

                let (w_tag, l_tag) = if first_is_a { ("A", "B") } else { ("B", "A") };
                if inject_seq_crash {
                    let crash_res = seq.submit_with_crash_after_publishes(
                        &mut store,
                        make_resv(w_tag, cut.clone()),
                        |s, w| {
                            if read_sum_prefixed(s, w, CellId::Reservation, "resv:") + 70 <= 100 {
                                Ok(())
                            } else {
                                Err(191)
                            }
                        },
                        Some(0),
                        &mut sink,
                    );
                    assert!(matches!(crash_res, Err(LedgerRefusal::StoreIo { .. })));
                    store.simulate_restart();
                    let rec = seq
                        .recover_and_republish(&mut store, &mut sink)
                        .expect("recover");
                    assert_eq!(rec.republished_writes, 1);
                    sequencer_crash_republishes_exact += 1;
                } else {
                    seq.submit(
                        &mut store,
                        make_resv(w_tag, cut.clone()),
                        |s, w| {
                            if read_sum_prefixed(s, w, CellId::Reservation, "resv:") + 70 <= 100 {
                                Ok(())
                            } else {
                                Err(191)
                            }
                        },
                        &mut sink,
                    )
                    .expect("first 70-unit reservation commits");
                }

                // Second 70-unit reservation at stale cut -> 231; retry at fresh cut -> refused!
                let err_stale = seq
                    .submit(&mut store, make_resv(l_tag, cut), |_, _| Ok(()), &mut sink)
                    .expect_err("stale second 70-unit reservation must refuse 231");
                assert_eq!(err_stale.code(), 231);

                let fresh = seq
                    .snapshot_read_vector(&mut store, &[CellId::Reservation], &mut sink)
                    .expect("fresh");
                let err_cap = seq
                    .submit(
                        &mut store,
                        make_resv(l_tag, fresh),
                        |s, w| {
                            if read_sum_prefixed(s, w, CellId::Reservation, "resv:") + 70 <= 100 {
                                Ok(())
                            } else {
                                Err(191)
                            }
                        },
                        &mut sink,
                    )
                    .expect_err("second 70-unit reservation exceeding 100 must refuse");
                assert_eq!(err_cap.code(), 231);

                let total = read_sum_prefixed(&store, WorldKind::Sim, CellId::Reservation, "resv:");
                assert_eq!(
                    total, 70,
                    "seed={seed}: two 70s on 100 must yield exactly 70"
                );
                same_cell_70_70_ok += 1;
            }

            // ----------------------------------------------------------------
            // Family 1: Cross-cell Custody move (CELL-CUST) vs Licence revocation (CELL-SITE)
            // ----------------------------------------------------------------
            1 => {
                let cut = seq
                    .snapshot_read_vector(&mut store, &[CellId::Custody, CellId::Site], &mut sink)
                    .expect("cut");
                let make_move = |reads| SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-custody-move")),
                    reads,
                    scopes: vec![InvariantScopeId::new("licence:fd-tx-42").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: CellId::Custody,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"custody_move:role=fd-tx-42:bay=B1".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0),
                        metadata: MetadataContract::protected(
                            "custody_move",
                            RetentionClass::StatutoryCustody,
                        ),
                    }],
                    lease: None,
                    recorded: sim_time(t0),
                };
                let make_revoke = |reads| SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-licence-revoke")),
                    reads,
                    scopes: vec![InvariantScopeId::new("licence:fd-tx-42").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: CellId::Site,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"licence_revoked:fd-tx-42".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0),
                        metadata: MetadataContract::non_personal(),
                    }],
                    lease: None,
                    recorded: sim_time(t0),
                };

                if first_is_a {
                    // Serializable order: Move commits first (licence active), then Revoke retries & commits.
                    let mv = seq
                        .submit(
                            &mut store,
                            make_move(cut.clone()),
                            |s, w| {
                                if !is_licence_revoked(s, w, "fd-tx-42") {
                                    Ok(())
                                } else {
                                    Err(330)
                                }
                            },
                            &mut sink,
                        )
                        .expect("move commits while licence active");
                    assert_eq!(
                        seq.submit(&mut store, make_revoke(cut), |_, _| Ok(()), &mut sink)
                            .expect_err("stale revoke refuses 231")
                            .code(),
                        231
                    );
                    let fresh = seq
                        .snapshot_read_vector(
                            &mut store,
                            &[CellId::Custody, CellId::Site],
                            &mut sink,
                        )
                        .expect("fresh");
                    let rv = seq
                        .submit(&mut store, make_revoke(fresh), |_, _| Ok(()), &mut sink)
                        .expect("revoke commits strictly after move");
                    assert!(mv.opj_record.record.seq < rv.opj_record.record.seq);
                } else {
                    // Serializable order: Revoke commits first -> Move refuses at stale cut AND at fresh cut!
                    seq.submit(
                        &mut store,
                        make_revoke(cut.clone()),
                        |_, _| Ok(()),
                        &mut sink,
                    )
                    .expect("revoke commits first");
                    assert_eq!(
                        seq.submit(&mut store, make_move(cut), |_, _| Ok(()), &mut sink)
                            .expect_err("stale move refuses 231")
                            .code(),
                        231
                    );
                    let fresh = seq
                        .snapshot_read_vector(
                            &mut store,
                            &[CellId::Custody, CellId::Site],
                            &mut sink,
                        )
                        .expect("fresh");
                    assert!(
                        seq.submit(
                            &mut store,
                            make_move(fresh),
                            |s, w| {
                                if !is_licence_revoked(s, w, "fd-tx-42") {
                                    Ok(())
                                } else {
                                    Err(330)
                                }
                            },
                            &mut sink,
                        )
                        .is_err(),
                        "seed={seed}: move MUST NOT commit after licence revocation"
                    );
                    let reader = LedgerReader::new(WorldKind::Sim);
                    assert!(
                        reader
                            .read_committed_records(&mut store, CellId::Custody, &mut sink)
                            .expect("read custody")
                            .is_empty()
                    );
                }
                custody_vs_licence_ok += 1;
            }

            // ----------------------------------------------------------------
            // Family 2: Cross-cell Reservation (CELL-RESV, 70) vs Budget debit (CELL-TRUST, 60)
            //           on shared 100-unit budget (writes land in different cells!)
            // ----------------------------------------------------------------
            2 => {
                let mut budget_seq = BudgetSequencer::new();
                budget_seq.set_limit("corp-cap-100", 100);
                let cut = seq
                    .snapshot_read_vector(
                        &mut store,
                        &[CellId::Reservation, CellId::Trust],
                        &mut sink,
                    )
                    .expect("cut");

                let total_budget = |s: &InMemoryFaultStore, w: WorldKind| -> i64 {
                    read_sum_prefixed(s, w, CellId::Reservation, "resv_cost:")
                        + read_sum_prefixed(s, w, CellId::Trust, "debit_cost:")
                };

                let (first_cell, first_prefix, first_amt, second_cell, second_prefix, second_amt) =
                    if first_is_a {
                        (
                            CellId::Reservation,
                            "resv_cost:",
                            70i64,
                            CellId::Trust,
                            "debit_cost:",
                            60i64,
                        )
                    } else {
                        (
                            CellId::Trust,
                            "debit_cost:",
                            60i64,
                            CellId::Reservation,
                            "resv_cost:",
                            70i64,
                        )
                    };

                let lease1 = budget_seq
                    .acquire_lease("corp-cap-100", first_amt)
                    .expect("first lease within 100");
                let req1 = SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-budget-first")),
                    reads: cut.clone(),
                    scopes: vec![InvariantScopeId::new("budget:corp-cap-100").expect("scope")],
                    writes: vec![
                        PlannedCellWrite {
                            cell: first_cell,
                            kind: RecordKind::ClaimCommit,
                            body_bytes: format!("{first_prefix}{first_amt}").into_bytes(),
                            extra_deps: Vec::new(),
                            recorded: sim_time(t0),
                            metadata: MetadataContract::non_personal(),
                        },
                        PlannedCellWrite {
                            cell: CellId::Contract,
                            kind: RecordKind::ClaimCommit,
                            body_bytes: format!("audit_budget_entry:{first_amt}").into_bytes(),
                            extra_deps: Vec::new(),
                            recorded: sim_time(t0),
                            metadata: MetadataContract::non_personal(),
                        },
                    ],
                    lease: Some(lease1),
                    recorded: sim_time(t0),
                };

                if inject_seq_crash {
                    let crash_res = seq.submit_with_crash_after_publishes(
                        &mut store,
                        req1,
                        |s, w| {
                            if total_budget(s, w) + first_amt <= 100 {
                                Ok(())
                            } else {
                                Err(191)
                            }
                        },
                        Some(crash_after),
                        &mut sink,
                    );
                    assert!(matches!(crash_res, Err(LedgerRefusal::StoreIo { .. })));
                    store.simulate_restart();
                    let rec = seq
                        .recover_and_republish(&mut store, &mut sink)
                        .expect("recover");
                    assert_eq!(rec.republished_writes + rec.already_published_writes, 2);
                    sequencer_crash_republishes_exact += 1;
                } else {
                    seq.submit(
                        &mut store,
                        req1,
                        |s, w| {
                            if total_budget(s, w) + first_amt <= 100 {
                                Ok(())
                            } else {
                                Err(191)
                            }
                        },
                        &mut sink,
                    )
                    .expect("first budget op commits");
                }

                // Second op (other cell) MUST refuse on stale cut AND on fresh cut (70+60 > 100)!
                let req2_stale = SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-budget-second-stale")),
                    reads: cut,
                    scopes: vec![InvariantScopeId::new("budget:corp-cap-100").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: second_cell,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: format!("{second_prefix}{second_amt}").into_bytes(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0 + 1000),
                        metadata: MetadataContract::non_personal(),
                    }],
                    lease: None,
                    recorded: sim_time(t0 + 1000),
                };
                assert_eq!(
                    seq.submit(&mut store, req2_stale, |_, _| Ok(()), &mut sink)
                        .expect_err("stale second budget op must refuse 231")
                        .code(),
                    231
                );

                let fresh = seq
                    .snapshot_read_vector(
                        &mut store,
                        &[CellId::Reservation, CellId::Trust],
                        &mut sink,
                    )
                    .expect("fresh");
                let req2_fresh = SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-budget-second-fresh")),
                    reads: fresh,
                    scopes: vec![InvariantScopeId::new("budget:corp-cap-100").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: second_cell,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: format!("{second_prefix}{second_amt}").into_bytes(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0 + 2000),
                        metadata: MetadataContract::non_personal(),
                    }],
                    lease: None,
                    recorded: sim_time(t0 + 2000),
                };
                assert!(
                    seq.submit(
                        &mut store,
                        req2_fresh,
                        |s, w| {
                            if total_budget(s, w) + second_amt <= 100 {
                                Ok(())
                            } else {
                                Err(191)
                            }
                        },
                        &mut sink,
                    )
                    .is_err()
                );

                let spent = total_budget(&store, WorldKind::Sim);
                assert!(spent <= 100 && spent == first_amt);
                resv_vs_budget_ok += 1;
            }

            // ----------------------------------------------------------------
            // Family 3: Cross-cell Licence revocation (CELL-SITE) vs Disposition commit (CELL-CUST)
            // ----------------------------------------------------------------
            _ => {
                let cut = seq
                    .snapshot_read_vector(&mut store, &[CellId::Custody, CellId::Site], &mut sink)
                    .expect("cut");
                let make_disp = |reads| SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-disposition-commit")),
                    reads,
                    scopes: vec![InvariantScopeId::new("licence:crem-op-07").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: CellId::Custody,
                        kind: RecordKind::HumanAct,
                        body_bytes: b"disposition_commit:retort=R1:role=crem-op-07".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0),
                        metadata: MetadataContract::protected(
                            "disposition_release",
                            RetentionClass::StatutoryCustody,
                        ),
                    }],
                    lease: None,
                    recorded: sim_time(t0),
                };
                let make_revoke = |reads| SequencedOperationRequest {
                    op: OperationId::from_label(&format!("seed-{seed}-crem-licence-revoke")),
                    reads,
                    scopes: vec![InvariantScopeId::new("licence:crem-op-07").expect("scope")],
                    writes: vec![PlannedCellWrite {
                        cell: CellId::Site,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"licence_revoked:crem-op-07".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(t0),
                        metadata: MetadataContract::non_personal(),
                    }],
                    lease: None,
                    recorded: sim_time(t0),
                };

                if first_is_a {
                    let disp = seq
                        .submit(
                            &mut store,
                            make_disp(cut.clone()),
                            |s, w| {
                                if !is_licence_revoked(s, w, "crem-op-07") {
                                    Ok(())
                                } else {
                                    Err(330)
                                }
                            },
                            &mut sink,
                        )
                        .expect("disposition commits while licence active");
                    assert_eq!(
                        seq.submit(&mut store, make_revoke(cut), |_, _| Ok(()), &mut sink)
                            .expect_err("stale revoke refuses 231")
                            .code(),
                        231
                    );
                    let fresh = seq
                        .snapshot_read_vector(
                            &mut store,
                            &[CellId::Custody, CellId::Site],
                            &mut sink,
                        )
                        .expect("fresh");
                    let rev = seq
                        .submit(&mut store, make_revoke(fresh), |_, _| Ok(()), &mut sink)
                        .expect("revoke commits strictly after disposition");
                    assert!(disp.opj_record.record.seq < rev.opj_record.record.seq);
                } else {
                    seq.submit(
                        &mut store,
                        make_revoke(cut.clone()),
                        |_, _| Ok(()),
                        &mut sink,
                    )
                    .expect("revoke commits first");
                    assert_eq!(
                        seq.submit(&mut store, make_disp(cut), |_, _| Ok(()), &mut sink)
                            .expect_err("stale disposition refuses 231")
                            .code(),
                        231
                    );
                    let fresh = seq
                        .snapshot_read_vector(
                            &mut store,
                            &[CellId::Custody, CellId::Site],
                            &mut sink,
                        )
                        .expect("fresh");
                    assert!(
                        seq.submit(
                            &mut store,
                            make_disp(fresh),
                            |s, w| {
                                if !is_licence_revoked(s, w, "crem-op-07") {
                                    Ok(())
                                } else {
                                    Err(330)
                                }
                            },
                            &mut sink,
                        )
                        .is_err(),
                        "seed={seed}: disposition MUST NOT commit after licence revocation"
                    );
                }
                disp_vs_licence_ok += 1;
            }
        }
    }

    assert_eq!(same_cell_70_70_ok, 250);
    assert_eq!(custody_vs_licence_ok, 250);
    assert_eq!(resv_vs_budget_ok, 250);
    assert_eq!(disp_vs_licence_ok, 250);
    assert!(
        sequencer_crash_republishes_exact >= 50,
        "expected >= 50 sequencer-crash exact-once republishes across seeds 0..=999, got {sequencer_crash_republishes_exact}"
    );

    // ------------------------------------------------------------------------
    // High-Water Witness recovery quarantine across ALL 5 WitnessedState kinds
    // (SpentAuthority, CampaignAlpha, HumanActNonce, EffectDedup, ErasureTombstone)
    // ------------------------------------------------------------------------
    let all_witness_kinds = [
        (CellId::Trust, WitnessedState::SpentAuthority),
        (CellId::Forecast, WitnessedState::CampaignAlpha),
        (CellId::Custody, WitnessedState::HumanActNonce),
        (CellId::Effect, WitnessedState::EffectDedup),
        (CellId::Quarantine, WitnessedState::ErasureTombstone),
    ];
    for (cell, kind) in all_witness_kinds {
        let mut store = InMemoryFaultStore::new(&[kind.tag(); 16]);
        let mut w =
            LedgerWriter::open(&mut store, WorldKind::Sim, cell, 1, &mut sink).expect("open cell");
        w.append(
            &mut store,
            non_personal_req(b"hw_seq_0".to_vec(), 1_000, Some(0)),
            &mut sink,
        )
        .expect("seq 0");
        w.close(&mut store).expect("close");
        let backup = store.clone();

        let mut w2 =
            LedgerWriter::open(&mut store, WorldKind::Sim, cell, 1, &mut sink).expect("reopen");
        let c1 = w2
            .append(
                &mut store,
                non_personal_req(b"hw_seq_1".to_vec(), 2_000, Some(1)),
                &mut sink,
            )
            .expect("seq 1");
        w2.close(&mut store).expect("close");

        let witness = HighWaterWitness {
            cell,
            kind,
            seq: c1.record.seq,
            digest: c1.digest,
            receipt: Digest32::blake3(&[kind.tag(), 0xAA]),
        };
        store
            .put_high_water_witness(WorldKind::Sim, witness)
            .expect("put witness");

        // Restore older backup below witness!
        store.restore_from_backup_keeping_witnesses(&backup);
        assert!(
            check_recovery_quarantine(&store, WorldKind::Sim)
                .expect("check")
                .is_some()
        );

        // Reads MUST work; EVERY action verb MUST refuse 233 StaleAnchor!
        let reader = LedgerReader::new(WorldKind::Sim).with_cell_epoch(cell, 1);
        assert_eq!(
            reader
                .read_committed_records(&mut store, cell, &mut sink)
                .expect("reads work under recovery quarantine")
                .len(),
            1
        );
        assert_eq!(
            guard_action_authority(&store, WorldKind::Sim, cell, &mut sink)
                .expect_err("guard refuses 233")
                .code(),
            233
        );
        let mut seq_q = CommitSequencer::new(WorldKind::Sim, tenant.clone(), 1);
        let seq_err = seq_q
            .submit(
                &mut store,
                SequencedOperationRequest {
                    op: OperationId::from_label("blocked-by-hww"),
                    reads: Vec::new(),
                    scopes: Vec::new(),
                    writes: vec![PlannedCellWrite {
                        cell,
                        kind: RecordKind::ClaimCommit,
                        body_bytes: b"blocked".to_vec(),
                        extra_deps: Vec::new(),
                        recorded: sim_time(3_000),
                        metadata: MetadataContract::non_personal(),
                    }],
                    lease: None,
                    recorded: sim_time(3_000),
                },
                |_, _| Ok(()),
                &mut sink,
            )
            .expect_err("sequencer refuses 233 under recovery quarantine");
        assert_eq!(seq_err.code(), 233);
        assert_eq!(seq_err.exit_code(), 6);

        // Performed RestoreReconciled lifts quarantine!
        let rec = RestoreReconciliation::from_performed_restore_act(
            HumanRoleKey {
                human: HumanId::mint(9001),
                role: RoleId::mint("ops-reconciler").expect("role"),
                tenant: tenant.clone(),
            },
            Digest32::blake3(&[kind.tag(), 0xBB]),
            vec![witness],
        )
        .expect("reconciliation");
        reconcile_restore(&mut store, WorldKind::Sim, rec, &mut sink).expect("reconcile");
        assert!(
            check_recovery_quarantine(&store, WorldKind::Sim)
                .expect("check")
                .is_none()
        );
        assert!(guard_action_authority(&store, WorldKind::Sim, cell, &mut sink).is_ok());
    }
}
