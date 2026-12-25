//! Durable, explicitly provisioned filesystem storage for the ledger.
//!
//! A store is bound to one full WorldRef and TenantId. Operators supply cell
//! authentication keys; keys are never read from environment variables or written
//! into the ledger. Real is closed and Replay opens are read-only. Local filesystem
//! locks fence cooperating writers across processes, not just across Rust objects.
//!
//! This adapter stores ledger data. It does not certify external effects or provide
//! an independent rollback witness authority. Witness and restore-certification
//! mutations refuse explicitly. The containing filesystem must be operator-owned,
//! support atomic same-directory rename, durable fsync, and OS file locks.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File, TryLockError};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, TenantId, WorldKind, WorldRef};
use fdcare_ledger::cas::{
    BoundedCasReadError, BoundedCasReader, CasManifest, MAX_CAS_OBJECT_BYTES, compute_cas_digest,
};
use fdcare_ledger::ledger::{
    CellId, CellMacKey, CommittedHead, EPOCH_HANDOVER_LEN, EpochHandover, GENESIS_PREV,
    HighWaterWitness, LedgerReader, LedgerRefusal, NoopTraceSink, QuarantineInfo, RecoveryReport,
    RestoreReconciliation, Store, TraceSink, WriterLease, handover_cell_epoch, recover_cell,
    verify_cell,
};
use fdcare_ledger::registers::{
    FIVE_REGISTER_CELLS, FiveRegisterReplayKernel, RegisterLedgerError,
};
use fdcare_ledger::replay::{ProjectionView, replay_at_anchor};
use fdcare_world::registers::WorldRegisterProjection;

mod disk;
#[cfg(test)]
mod tests;

const MANIFEST_MAGIC: &[u8] = b"FDCARE-FILESYSTEM-STORE-V1\0";
const PARTITION_DOMAIN: &[u8] = b"FDCARE-FILESYSTEM-PARTITION-V1\0";
const KEY_DOMAIN: &[u8] = b"FDCARE-FILESYSTEM-CELL-KEY-V1\0";
const CONFIRM_DOMAIN: &[u8] = b"FDCARE-FILESYSTEM-KEY-CONFIRM-V1\0";
const METADATA_DOMAIN: &[u8] = b"FDCARE-FILESYSTEM-METADATA-V1\0";
const METADATA_MAGIC: &[u8; 4] = b"FDM1";
const METADATA_LIMIT: usize = 4 * 1024 * 1024;
const MANIFEST_LIMIT: usize = 4096;
/// Default ledger rotation is 64 MiB; this adapter bounds individual reads to 256 MiB.
pub const MAX_FILESYSTEM_SEGMENT_BYTES: usize = 256 * 1024 * 1024;
static NEXT_LEASE: AtomicU64 = AtomicU64::new(1);

/// Explicit authenticated configuration input. A world kind alone never selects storage.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StoreIdentity {
    world: WorldRef,
    tenant: TenantId,
}

impl StoreIdentity {
    #[must_use]
    pub fn new(world: WorldRef, tenant: TenantId) -> Self {
        Self { world, tenant }
    }

    #[must_use]
    pub fn world(&self) -> &WorldRef {
        &self.world
    }

    #[must_use]
    pub fn tenant(&self) -> &TenantId {
        &self.tenant
    }

    fn canonical_bytes(&self) -> Vec<u8> {
        let mut bytes = self.world.to_canonical_bytes();
        self.tenant.encode_canonical(&mut bytes);
        bytes
    }

    fn partition_name(&self) -> String {
        let mut bytes = PARTITION_DOMAIN.to_vec();
        bytes.extend(self.canonical_bytes());
        Digest32::blake3(&bytes).to_hex()
    }
}

/// Opening errors retain the deployment/read-only refusal instead of disguising it as IO.
#[derive(Debug)]
pub enum FilesystemStoreError {
    RealClosed,
    ReadOnlyWorld,
    Ledger(LedgerRefusal),
}

impl FilesystemStoreError {
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::RealClosed => 325,
            Self::ReadOnlyWorld => 329,
            Self::Ledger(error) => error.code(),
        }
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::RealClosed | Self::ReadOnlyWorld => 7,
            Self::Ledger(error) => error.exit_code(),
        }
    }
}

impl fmt::Display for FilesystemStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RealClosed => f.write_str("Real deployment remains closed"),
            Self::ReadOnlyWorld => f.write_str("Replay storage is read-only"),
            Self::Ledger(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for FilesystemStoreError {}

impl From<LedgerRefusal> for FilesystemStoreError {
    fn from(error: LedgerRefusal) -> Self {
        Self::Ledger(error)
    }
}

struct HeldLease {
    lease: WriterLease,
    file: File,
}

/// OS-backed Store with no implicit provisioning, world selection, tenant, or keys.
///
/// Every provisioned cell has authenticated empty-head, handover, and quarantine
/// metadata. A missing head is corruption, never permission to erase a prefix.
/// Drop closes held lock descriptors; close each LedgerWriter normally when possible.
pub struct FilesystemStore {
    identity: StoreIdentity,
    partition: PathBuf,
    keys: BTreeMap<CellId, CellMacKey>,
    writable: bool,
    leases: BTreeMap<CellId, HeldLease>,
    read_locks: BTreeMap<CellId, File>,
    projection_read: bool,
    dirty_segments: BTreeSet<(CellId, u64, u64)>,
    quarantines: BTreeMap<CellId, QuarantineInfo>,
    write_failure: Option<String>,
}

impl fmt::Debug for FilesystemStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilesystemStore")
            .field("identity", &self.identity)
            .field("partition", &self.partition)
            .field("writable", &self.writable)
            .field("provisioned_cells", &self.keys.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl FilesystemStore {
    /// Provision a new partition. Refuses an existing partition, including an
    /// incomplete prior provisioning; opening it never silently initializes it.
    ///
    /// Key material must be operator-provisioned. Each effective cell key is
    /// domain-separated by the complete world, tenant, and cell identity.
    pub fn create(
        base: &Path,
        identity: StoreIdentity,
        keys: BTreeMap<CellId, CellMacKey>,
    ) -> Result<Self, FilesystemStoreError> {
        let mut store = Self::configured(base, identity, keys, true)?;
        disk::create_base(base)?;
        disk::create_directory(&store.partition)?;
        disk::sync_directory(base)?;
        disk::create_directory(&store.partition.join("cas"))?;
        disk::create_directory(&store.partition.join("cells"))?;
        disk::provision_file(&store.partition.join("cas.lock"), &[])?;
        for (&cell, key) in &store.keys {
            let path = store.cell_path(cell);
            disk::create_directory(&path)?;
            disk::provision_file(&path.join("writer.lock"), &[])?;
            for name in ["head", "handovers", "quarantine"] {
                disk::provision_file(&path.join(name), &seal_metadata(key, name, &[]))?;
            }
            disk::sync_directory(&path)?;
        }
        disk::sync_directory(&store.partition.join("cells"))?;
        disk::sync_directory(&store.partition.join("cas"))?;
        // Manifest last: an interrupted provisioning cannot open as healthy.
        disk::provision_file(&store.partition.join("identity"), &store.manifest())?;
        disk::sync_directory(&store.partition)?;
        disk::sync_directory(base)?;
        store.validate_layout()?;
        Ok(store)
    }

    /// Open an existing partition for writes without creating directories or files.
    pub fn open_read_write(
        base: &Path,
        identity: StoreIdentity,
        keys: BTreeMap<CellId, CellMacKey>,
    ) -> Result<Self, FilesystemStoreError> {
        Self::open(base, identity, keys, true)
    }

    /// Authenticate an existing partition without creating, repairing, fsyncing,
    /// or acquiring a writer lock. Read failures retain bytes unchanged.
    pub fn open_read_only(
        base: &Path,
        identity: StoreIdentity,
        keys: BTreeMap<CellId, CellMacKey>,
    ) -> Result<Self, FilesystemStoreError> {
        Self::open(base, identity, keys, false)
    }

    fn open(
        base: &Path,
        identity: StoreIdentity,
        keys: BTreeMap<CellId, CellMacKey>,
        writable: bool,
    ) -> Result<Self, FilesystemStoreError> {
        let mut store = Self::configured(base, identity, keys, writable)?;
        disk::checked_root(base)?;
        store.validate_layout()?;
        Ok(store)
    }

    fn configured(
        base: &Path,
        identity: StoreIdentity,
        keys: BTreeMap<CellId, CellMacKey>,
        writable: bool,
    ) -> Result<Self, FilesystemStoreError> {
        if identity.world.kind() == WorldKind::Real {
            return Err(FilesystemStoreError::RealClosed);
        }
        if writable && identity.world.kind() == WorldKind::Replay {
            return Err(FilesystemStoreError::ReadOnlyWorld);
        }
        if keys.is_empty() || keys.values().any(|key| key.as_bytes() == &[0; 32]) {
            return Err(LedgerRefusal::InvalidInput {
                detail: "explicit nonzero operator-provisioned cell keys are required".to_owned(),
            }
            .into());
        }
        if !base.is_absolute() {
            return Err(LedgerRefusal::InvalidInput {
                detail: "store base must be an explicit absolute path".to_owned(),
            }
            .into());
        }
        let identity_bytes = identity.canonical_bytes();
        let effective_keys = keys
            .into_iter()
            .map(|(cell, key)| {
                let mut context = KEY_DOMAIN.to_vec();
                context.extend_from_slice(&identity_bytes);
                context.push(cell.tag());
                let effective = Digest32::blake3_keyed(key.as_bytes(), &context);
                (cell, CellMacKey::from_bytes(effective.into_bytes()))
            })
            .collect();
        Ok(Self {
            partition: base.join(identity.partition_name()),
            identity,
            keys: effective_keys,
            writable,
            leases: BTreeMap::new(),
            read_locks: BTreeMap::new(),
            projection_read: false,
            dirty_segments: BTreeSet::new(),
            quarantines: BTreeMap::new(),
            write_failure: None,
        })
    }

    fn validate_layout(&mut self) -> Result<(), LedgerRefusal> {
        disk::directory(&self.partition)?;
        disk::directory(&self.partition.join("cas"))?;
        disk::directory(&self.partition.join("cells"))?;
        let actual = disk::required(&self.partition.join("identity"), MANIFEST_LIMIT)?;
        if !constant_time_eq(&actual, &self.manifest()) {
            return Err(disk::error(
                "open_store",
                "identity manifest or supplied key set does not authenticate",
            ));
        }
        disk::existing_file(&self.partition.join("cas.lock"), false)?;
        for &cell in self.keys.keys() {
            disk::directory(&self.cell_path(cell))?;
            let lock = disk::existing_file(&self.cell_path(cell).join("writer.lock"), false)?;
            if !self.writable {
                Self::lock_shared(&lock, cell)?;
                self.read_locks.insert(cell, lock);
            }
        }
        for &cell in self.keys.keys() {
            // Authenticate all required metadata, including the empty head.
            self.read_metadata(cell, "head")?;
            self.read_metadata(cell, "handovers")?;
            self.read_metadata(cell, "quarantine")?;
        }
        Ok(())
    }

    fn manifest(&self) -> Vec<u8> {
        let mut bytes = MANIFEST_MAGIC.to_vec();
        bytes.extend(self.identity.canonical_bytes());
        bytes.push(self.keys.len() as u8);
        for (&cell, key) in &self.keys {
            bytes.push(cell.tag());
            let mut context = CONFIRM_DOMAIN.to_vec();
            context.extend(self.identity.canonical_bytes());
            context.push(cell.tag());
            bytes.extend_from_slice(Digest32::blake3_keyed(key.as_bytes(), &context).as_bytes());
        }
        bytes
    }

    #[must_use]
    pub fn identity(&self) -> &StoreIdentity {
        &self.identity
    }

    #[must_use]
    pub fn partition_path(&self) -> &Path {
        &self.partition
    }

    #[must_use]
    pub const fn is_read_only(&self) -> bool {
        !self.writable
    }

    /// Verify and rebuild the actual five-register projection at its current
    /// dependency-closed anchor. Missing configured cells are errors, not an empty
    /// operational dashboard. The returned projection never grants authority.
    pub fn register_projection(
        &mut self,
        sink: &mut dyn TraceSink,
    ) -> Result<ProjectionView<WorldRegisterProjection>, RegisterLedgerError> {
        let world = self.identity.world.kind();
        let mut cells = vec![CellId::OperationJournal];
        cells.extend_from_slice(&FIVE_REGISTER_CELLS);
        for &cell in &cells {
            self.require_cell(world, cell)?;
        }
        let _read_locks = self.lock_cells_for_read(&cells)?;
        self.projection_read = true;
        let result = (|| {
            let reader = LedgerReader::for_tenant(world, self.identity.tenant().clone());
            let anchor = reader.snapshot_anchor(self, &cells, sink)?;
            let mut kernel = FiveRegisterReplayKernel::for_world(world);
            let result = replay_at_anchor(self, world, &anchor, &reader, &mut [&mut kernel], sink)?;
            Ok(ProjectionView {
                projection_name: "five_register_world_projection".to_owned(),
                state: kernel.rebuild_projection()?,
                high_water_mark: result.high_water_mark,
                anchor_ref: result.anchor_ref,
                output_digest: result.combined_digest,
            })
        })();
        self.projection_read = false;
        result
    }

    /// Recover only uncommitted tails while holding the cell's OS lease for the
    /// complete verify/truncate/barrier sequence.
    pub fn recover(
        &mut self,
        cell: CellId,
        epoch: u64,
        sink: &mut dyn TraceSink,
    ) -> Result<RecoveryReport, LedgerRefusal> {
        let world = self.identity.world.kind();
        let lease = self.acquire_writer_lease(world, cell, epoch)?;
        let result = recover_cell(self, world, cell, epoch, sink);
        let released = self.release_writer_lease(lease);
        match result {
            Err(error) => Err(error),
            Ok(report) => released.map(|()| report),
        }
    }

    /// Recover and hand over under one OS lock. Use this when a prior writer
    /// crashed with an uncommitted tail; no lease-free recovery is permitted.
    pub fn handover(
        &mut self,
        cell: CellId,
        from_epoch: u64,
        to_epoch: u64,
        sink: &mut dyn TraceSink,
    ) -> Result<EpochHandover, LedgerRefusal> {
        let world = self.identity.world.kind();
        let lease = self.acquire_writer_lease(world, cell, from_epoch)?;
        let result = handover_cell_epoch(self, world, cell, from_epoch, to_epoch, sink);
        let released = self.release_writer_lease(lease);
        match result {
            Err(error) => Err(error),
            Ok(handover) => released.map(|()| handover),
        }
    }

    fn cell_path(&self, cell: CellId) -> PathBuf {
        self.partition.join("cells").join(cell.cli_slug())
    }

    fn segment_path(&self, cell: CellId, epoch: u64, index: u64) -> PathBuf {
        self.cell_path(cell)
            .join(format!("ep{epoch:020}_seg{index:020}.fdlg"))
    }

    fn cas_path(&self, digest: Digest32) -> PathBuf {
        self.partition
            .join("cas")
            .join(format!("{}.obj", digest.to_hex()))
    }

    fn decode_cas_address(
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<Option<CasManifest>, LedgerRefusal> {
        if bytes.len() > MAX_CAS_OBJECT_BYTES {
            return Err(disk::error("verify_cas_address", "CAS object exceeds its format size limit"));
        }
        if compute_cas_digest(bytes) == digest {
            return Ok(None);
        }
        let manifest = CasManifest::decode_canonical(bytes)
            .map_err(|error| disk::error("verify_cas_address", error))?;
        if manifest.object.root != digest {
            return Err(disk::error("verify_cas_address", "CAS manifest root does not match its address"));
        }
        Ok(Some(manifest))
    }

    /// Validate a manifest's complete raw-chunk closure without changing storage. Duplicate
    /// digests are read once, but their lengths count for every occurrence in the logical body.
    fn verify_cas_children(
        &self,
        world: WorldKind,
        manifest: &CasManifest,
    ) -> Result<BTreeMap<Digest32, usize>, LedgerRefusal> {
        let mut remaining = manifest.total_bytes;
        let mut children = BTreeMap::new();
        for &digest in &manifest.object.chunks {
            let size = if let Some(&size) = children.get(&digest) {
                size
            } else {
                let limit = remaining.min(MAX_CAS_OBJECT_BYTES as u64) as usize;
                let bytes = self.read_cas_object_bounded(world, digest, limit)
                    .map_err(|error| match error {
                        BoundedCasReadError::LimitExceeded => disk::error(
                            "verify_cas_children", "CAS child exceeds the remaining declared size",
                        ),
                        BoundedCasReadError::Ledger(error) => error,
                    })?
                    .ok_or_else(|| disk::error("verify_cas_children", "CAS manifest child is missing"))?;
                if compute_cas_digest(&bytes) != digest {
                    return Err(disk::error("verify_cas_children", "CAS manifest child digest mismatch"));
                }
                children.insert(digest, bytes.len());
                bytes.len()
            };
            remaining = remaining.checked_sub(size as u64)
                .ok_or_else(|| disk::error("verify_cas_children", "CAS children exceed the declared total"))?;
        }
        if remaining != 0 {
            return Err(disk::error("verify_cas_children", "CAS children do not fill the declared total"));
        }
        Ok(children)
    }

    fn scope(&self, world: WorldKind) -> Result<(), LedgerRefusal> {
        if world != self.identity.world.kind() {
            return Err(LedgerRefusal::CrossWorldMerge {
                target: self.identity.world.kind(),
                source: world,
            });
        }
        Ok(())
    }

    fn require_cell(&self, world: WorldKind, cell: CellId) -> Result<CellMacKey, LedgerRefusal> {
        self.scope(world)?;
        self.keys.get(&cell).copied().ok_or_else(|| {
            disk::error(
                "cell_mac_key",
                format!("{} has no operator-provisioned key", cell.cli_slug()),
            )
        })
    }

    fn write_access(&self, world: WorldKind) -> Result<(), LedgerRefusal> {
        self.scope(world)?;
        if !self.writable {
            return Err(disk::error("write", "store was opened read-only"));
        }
        if let Some(detail) = &self.write_failure {
            return Err(disk::error(
                "write",
                format!("store must reopen after durability failure: {detail}"),
            ));
        }
        Ok(())
    }

    fn require_lease(&self, world: WorldKind, cell: CellId) -> Result<WriterLease, LedgerRefusal> {
        self.write_access(world)?;
        self.require_cell(world, cell)?;
        self.leases
            .get(&cell)
            .map(|held| held.lease)
            .ok_or_else(|| LedgerRefusal::WriterConflict {
                cell,
                epoch: 0,
                detail: "mutation requires this store's active OS writer lease".to_owned(),
            })
    }

    fn finish_write<T>(&mut self, result: Result<T, LedgerRefusal>) -> Result<T, LedgerRefusal> {
        if let Err(error) = &result {
            // An uncertain barrier cannot be retried using the old writer's cached
            // sequence/digest. Reopen and authenticate/recover before continuing.
            self.write_failure = Some(error.to_string());
            self.leases.clear();
        }
        result
    }

    fn corruption(cell: CellId, detail: impl Into<String>) -> LedgerRefusal {
        LedgerRefusal::DigestMismatch {
            cell,
            detail: detail.into(),
            quarantined: false,
        }
    }

    fn read_metadata(&self, cell: CellId, name: &'static str) -> Result<Vec<u8>, LedgerRefusal> {
        let key = self.require_cell(self.identity.world.kind(), cell)?;
        disk::directory(&self.cell_path(cell))?;
        let bytes = disk::required(&self.cell_path(cell).join(name), METADATA_LIMIT)
            .map_err(|error| Self::corruption(cell, format!("{name} metadata: {error}")))?;
        open_metadata(&key, name, &bytes)
            .map_err(|detail| Self::corruption(cell, format!("{name} metadata: {detail}")))
    }

    fn publish_metadata(
        &self,
        cell: CellId,
        name: &'static str,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        if bytes.len() > METADATA_LIMIT - 44 {
            return Err(disk::error("publish_metadata", "metadata limit exceeded"));
        }
        let key = self.require_cell(self.identity.world.kind(), cell)?;
        disk::publish(
            &self.cell_path(cell).join(name),
            &seal_metadata(&key, name, bytes),
        )
    }

    fn lock_cell(&self, cell: CellId, epoch: u64) -> Result<File, LedgerRefusal> {
        let file = disk::existing_file(&self.cell_path(cell).join("writer.lock"), true)?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "another handle or process holds the cell writer lease".to_owned(),
            }),
            Err(TryLockError::Error(error)) => Err(disk::error("writer_lock", error)),
        }
    }

    fn lock_shared(file: &File, cell: CellId) -> Result<(), LedgerRefusal> {
        match file.try_lock_shared() {
            Ok(()) => Ok(()),
            Err(TryLockError::WouldBlock) => Err(LedgerRefusal::WriterConflict {
                cell,
                epoch: 0,
                detail: "a writer is active; retry the authenticated read after it closes"
                    .to_owned(),
            }),
            Err(TryLockError::Error(error)) => Err(disk::error("reader_lock", error)),
        }
    }

    fn lock_cells_for_read(&self, cells: &[CellId]) -> Result<Vec<File>, LedgerRefusal> {
        let ordered: BTreeSet<_> = cells.iter().copied().collect();
        let mut locks = Vec::new();
        for cell in ordered {
            // The exclusive lease already fences this store's own cell. Read-only
            // handles keep shared locks for their entire lifetime.
            if self.leases.contains_key(&cell) || self.read_locks.contains_key(&cell) {
                continue;
            }
            let file = disk::existing_file(&self.cell_path(cell).join("writer.lock"), false)?;
            Self::lock_shared(&file, cell)?;
            locks.push(file);
        }
        Ok(locks)
    }

    fn decode_quarantine(&self, cell: CellId) -> Result<Option<QuarantineInfo>, LedgerRefusal> {
        let bytes = self.read_metadata(cell, "quarantine")?;
        if bytes.is_empty() {
            return Ok(None);
        }
        if bytes.len() < 8 {
            return Err(Self::corruption(cell, "truncated quarantine metadata"));
        }
        let preserved = u64::from_le_bytes(
            bytes[..8]
                .try_into()
                .map_err(|_| Self::corruption(cell, "invalid quarantine length"))?,
        );
        let preserved_segment_len = usize::try_from(preserved)
            .map_err(|_| Self::corruption(cell, "quarantine length overflows platform"))?;
        let detail = String::from_utf8(bytes[8..].to_vec())
            .map_err(|_| Self::corruption(cell, "quarantine detail is not UTF-8"))?;
        Ok(Some(QuarantineInfo {
            world: self.identity.world.kind(),
            cell,
            detail,
            preserved_segment_len,
        }))
    }
}

impl BoundedCasReader for FilesystemStore {
    fn read_cas_object_bounded(
        &self,
        world: WorldKind,
        digest: Digest32,
        max_bytes: usize,
    ) -> Result<Option<Vec<u8>>, BoundedCasReadError> {
        self.scope(world)?;
        let path = self.cas_path(digest);
        if !disk::regular(&path)? {
            return Ok(None);
        }
        let mut file = File::open(&path).map_err(|error| disk::error("read_cas_bounded", error))?;
        let limit = max_bytes.min(MAX_CAS_OBJECT_BYTES);
        let size = file.metadata().map_err(|error| disk::error("read_cas_metadata", error))?.len();
        if size > limit as u64 {
            return Err(BoundedCasReadError::LimitExceeded);
        }
        // A fixed buffer prevents both read_to_end growth and an unchecked allocation if the
        // file changes after metadata inspection. The extra byte only detects growth.
        let mut bytes = vec![0; limit + 1];
        let mut length = 0;
        loop {
            match file.read(&mut bytes[length..]) {
                Ok(0) => break,
                Ok(count) => {
                    length += count;
                    if length > limit {
                        return Err(BoundedCasReadError::LimitExceeded);
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(disk::error("read_cas_bounded", error).into()),
            }
        }
        bytes.truncate(length);
        Ok(Some(bytes))
    }
}

impl Store for FilesystemStore {
    fn journal_partition(&self) -> Option<(&WorldRef, &TenantId)> {
        Some((self.identity.world(), self.identity.tenant()))
    }

    fn put_cas_object(
        &mut self,
        world: WorldKind,
        digest: Digest32,
        bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.write_access(world)?;
        let manifest = Self::decode_cas_address(digest, bytes)?;
        let result = (|| {
            let lock = disk::existing_file(&self.partition.join("cas.lock"), true)?;
            lock.try_lock()
                .map_err(|error| disk::error("cas_lock", error))?;
            let path = self.cas_path(digest);
            let existing = disk::read(&path, MAX_CAS_OBJECT_BYTES)?;
            if existing.as_ref().is_some_and(|existing| existing != bytes) {
                return Err(disk::error(
                    "put_cas_object",
                    "existing CAS bytes disagree; preserving corruption",
                ));
            }
            if let Some(manifest) = &manifest {
                // Direct manifest publication must prove its children too. Keep their validation
                // and durability barriers under the same CAS lock as immutable root publication.
                let children = self.verify_cas_children(world, manifest)?;
                for child in children.keys() {
                    disk::sync_file(&self.cas_path(*child))?;
                }
                disk::sync_directory(&self.partition.join("cas"))?;
            }
            if existing.is_some() {
                // A previous process may have failed after rename but before
                // its directory barrier. Reestablish durability on duplicate
                // put as well, rather than trusting mere pathname presence.
                disk::sync_file(&path)?;
                return disk::sync_directory(&self.partition.join("cas"));
            }
            // CAS is already durable on successful put; fsync_cas is an additional
            // idempotent barrier for the Store publication protocol.
            disk::publish(&path, bytes)
        })();
        self.finish_write(result)
    }

    fn fsync_cas(&mut self, world: WorldKind, digest: Digest32) -> Result<(), LedgerRefusal> {
        self.write_access(world)?;
        let result = disk::sync_file(&self.cas_path(digest))
            .and_then(|()| disk::sync_directory(&self.partition.join("cas")));
        self.finish_write(result)
    }

    fn read_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<Option<Vec<u8>>, LedgerRefusal> {
        self.scope(world)?;
        disk::read(&self.cas_path(digest), MAX_CAS_OBJECT_BYTES)
    }

    fn has_durable_cas_object(
        &self,
        world: WorldKind,
        digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        self.scope(world)?;
        // Publication keeps the exclusive CAS lock through the final directory barrier. A
        // shared observation must not call a newly renamed root durable before that completes.
        let lock = disk::existing_file(&self.partition.join("cas.lock"), false)?;
        lock.try_lock_shared().map_err(|error| disk::error("cas_read_lock", error))?;
        let Some(bytes) = self.read_cas_object(world, digest)? else { return Ok(false); };
        match Self::decode_cas_address(digest, &bytes) {
            Ok(None) => Ok(true),
            Ok(Some(manifest)) => {
                self.verify_cas_children(world, &manifest)?;
                Ok(true)
            }
            // Preserve the existing raw-object contract: malformed contents are not durable.
            // A later put still refuses the collision and never replaces those retained bytes.
            Err(_) => Ok(false),
        }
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

    fn write_committed_head(
        &mut self,
        world: WorldKind,
        head: CommittedHead,
    ) -> Result<(), LedgerRefusal> {
        let lease = self.require_lease(world, head.cell)?;
        let key = self.require_cell(world, head.cell)?;
        if lease.epoch != head.epoch || self.active_epoch(world, head.cell)? != Some(head.epoch) {
            return Err(LedgerRefusal::WriterConflict {
                cell: head.cell,
                epoch: head.epoch,
                detail: "head does not match the active fenced epoch".to_owned(),
            });
        }
        if !head.verify_mac(&key, world) {
            return Err(Self::corruption(
                head.cell,
                "head MAC does not authenticate this partition",
            ));
        }
        let current = self.read_committed_head(world, head.cell)?;
        if current == Some(head) {
            return Ok(());
        }
        let next = match current {
            Some(previous) => previous.seq.checked_add(1),
            None => Some(0),
        };
        if next != Some(head.seq) {
            return Err(LedgerRefusal::WriterConflict {
                cell: head.cell,
                epoch: head.epoch,
                detail: "head must advance by exactly one committed sequence".to_owned(),
            });
        }
        if self
            .dirty_segments
            .iter()
            .any(|&(cell, _, _)| cell == head.cell)
        {
            return Err(disk::error(
                "write_committed_head",
                "segment durability barrier has not completed",
            ));
        }
        let result = self.publish_metadata(head.cell, "head", &head.to_canonical_bytes());
        self.finish_write(result)
    }

    fn fsync_head(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        self.require_lease(world, cell)?;
        let result = disk::sync_file(&self.cell_path(cell).join("head"));
        self.finish_write(result)
    }

    fn read_committed_head(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Option<CommittedHead>, LedgerRefusal> {
        let key = self.require_cell(world, cell)?;
        let bytes = self.read_metadata(cell, "head")?;
        if bytes.is_empty() {
            return Ok(None);
        }
        let head = CommittedHead::decode_canonical(&bytes)
            .map_err(|error| Self::corruption(cell, format!("invalid committed head: {error}")))?;
        if head.cell != cell || !head.verify_mac(&key, world) {
            return Err(Self::corruption(
                cell,
                "committed head identity or MAC does not authenticate",
            ));
        }
        Ok(Some(head))
    }

    fn fsync_dir(&mut self, world: WorldKind, cell: CellId) -> Result<(), LedgerRefusal> {
        self.write_access(world)?;
        self.require_cell(world, cell)?;
        let result = disk::sync_directory(&self.cell_path(cell));
        self.finish_write(result)
    }

    fn acquire_writer_lease(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<WriterLease, LedgerRefusal> {
        self.write_access(world)?;
        self.require_cell(world, cell)?;
        if self.leases.contains_key(&cell) {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "this store already holds the cell lease".to_owned(),
            });
        }
        let file = self.lock_cell(cell, epoch)?;
        if let Some(info) = self.quarantine_info(world, cell) {
            return Err(Self::corruption(
                cell,
                format!("cell is quarantined: {}", info.detail),
            ));
        }
        // Recheck after taking the OS lock, not only in LedgerWriter::open's
        // preflight, so another process cannot hand over between check and lease.
        if let Some(active) = self.active_epoch(world, cell)?
            && active != epoch
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: format!(
                    "requested epoch differs from authenticated active epoch {active}; handover required"
                ),
            });
        }
        let token = NEXT_LEASE
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .map_err(|_| disk::error("writer_lease", "lease token space exhausted"))?;
        let lease = WriterLease {
            world,
            cell,
            epoch,
            token,
        };
        self.leases.insert(cell, HeldLease { lease, file });
        Ok(lease)
    }

    fn release_writer_lease(&mut self, lease: WriterLease) -> Result<(), LedgerRefusal> {
        self.scope(lease.world)?;
        if self
            .leases
            .get(&lease.cell)
            .is_none_or(|held| held.lease != lease)
        {
            return Err(LedgerRefusal::WriterConflict {
                cell: lease.cell,
                epoch: lease.epoch,
                detail: "lease belongs to another handle or has already closed".to_owned(),
            });
        }
        let held = self
            .leases
            .remove(&lease.cell)
            .ok_or_else(|| disk::error("release_writer_lease", "lease disappeared"))?;
        let result = held
            .file
            .unlock()
            .map_err(|error| disk::error("writer_unlock", error));
        // Closing this descriptor releases the OS lock even when unlock fails.
        drop(held);
        self.finish_write(result)
    }

    fn is_writer_lease_active(&self, lease: WriterLease) -> bool {
        self.write_access(lease.world).is_ok()
            && self
                .leases
                .get(&lease.cell)
                .is_some_and(|held| held.lease == lease)
            && self
                .active_epoch(lease.world, lease.cell)
                .is_ok_and(|epoch| epoch == Some(lease.epoch))
    }

    fn quarantine_cell(&mut self, info: QuarantineInfo) {
        if self.scope(info.world).is_err() || !self.keys.contains_key(&info.cell) {
            return;
        }
        self.quarantines.insert(info.cell, info.clone());
        // Read-only readers record the diagnostic only in their own memory.
        if !self.writable || self.projection_read || self.write_failure.is_some() {
            return;
        }
        let result = (|| {
            let _temporary_lock = if self.leases.contains_key(&info.cell) {
                None
            } else {
                Some(self.lock_cell(info.cell, 0)?)
            };
            let mut bytes = (info.preserved_segment_len as u64).to_le_bytes().to_vec();
            bytes.extend_from_slice(info.detail.as_bytes());
            self.publish_metadata(info.cell, "quarantine", &bytes)
        })();
        let _ = self.finish_write(result);
    }

    fn quarantine_info(&self, world: WorldKind, cell: CellId) -> Option<QuarantineInfo> {
        if self.scope(world).is_err() || !self.keys.contains_key(&cell) {
            return None;
        }
        if let Some(info) = self.quarantines.get(&cell) {
            return Some(info.clone());
        }
        match self.decode_quarantine(cell) {
            Ok(info) => info,
            Err(error) => Some(QuarantineInfo {
                world,
                cell,
                detail: error.to_string(),
                preserved_segment_len: 0,
            }),
        }
    }

    fn cell_mac_key(&self, world: WorldKind, cell: CellId) -> Option<CellMacKey> {
        self.require_cell(world, cell).ok()
    }

    fn list_segment_indices(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
    ) -> Result<Vec<u64>, LedgerRefusal> {
        self.require_cell(world, cell)?;
        let path = self.cell_path(cell);
        disk::directory(&path)?;
        let mut indices = Vec::new();
        let prefix = format!("ep{epoch:020}_seg");
        for entry in fs::read_dir(path).map_err(|error| disk::error("list_segments", error))? {
            let entry = entry.map_err(|error| disk::error("list_segments", error))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(suffix) = name.strip_prefix(&prefix) else {
                continue;
            };
            let Some(index) = suffix.strip_suffix(".fdlg") else {
                return Err(Self::corruption(cell, "malformed segment file name"));
            };
            let parsed = index
                .parse::<u64>()
                .map_err(|_| Self::corruption(cell, "malformed segment index"))?;
            if index != format!("{parsed:020}")
                || !entry
                    .file_type()
                    .map_err(|error| disk::error("list_segments", error))?
                    .is_file()
            {
                return Err(Self::corruption(
                    cell,
                    "noncanonical segment name or non-regular segment",
                ));
            }
            indices.push(parsed);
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
        let lease = self.require_lease(world, cell)?;
        if epoch != lease.epoch {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "append epoch does not match the OS lease".to_owned(),
            });
        }
        let result = disk::append(
            &self.segment_path(cell, epoch, segment_index),
            bytes,
            MAX_FILESYSTEM_SEGMENT_BYTES,
        );
        self.finish_write(result)?;
        self.dirty_segments.insert((cell, epoch, segment_index));
        Ok(())
    }

    fn fsync_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<(), LedgerRefusal> {
        self.require_lease(world, cell)?;
        let result = disk::sync_file(&self.segment_path(cell, epoch, segment_index));
        self.finish_write(result)?;
        self.dirty_segments.remove(&(cell, epoch, segment_index));
        Ok(())
    }

    fn read_segment_part_bytes(
        &self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
    ) -> Result<Vec<u8>, LedgerRefusal> {
        self.require_cell(world, cell)?;
        Ok(disk::read(
            &self.segment_path(cell, epoch, segment_index),
            MAX_FILESYSTEM_SEGMENT_BYTES,
        )?
        .unwrap_or_default())
    }

    fn truncate_segment_part(
        &mut self,
        world: WorldKind,
        cell: CellId,
        epoch: u64,
        segment_index: u64,
        new_len: usize,
    ) -> Result<(), LedgerRefusal> {
        let lease = self.require_lease(world, cell)?;
        let path = self.segment_path(cell, epoch, segment_index);
        let file = disk::existing_file(&path, true)?;
        let old_len = file
            .metadata()
            .map_err(|error| disk::error("truncate_metadata", error))?
            .len();
        if new_len as u64 > old_len {
            return Err(disk::error(
                "truncate_segment",
                "recovery may not extend a segment",
            ));
        }
        // Reverify under the still-held lease. Never allow even a direct Store
        // caller to truncate an acknowledged prefix.
        let report = verify_cell(self, world, cell, lease.epoch, &mut NoopTraceSink)?;
        if let Some(head) = report.head {
            let protected = epoch < head.epoch
                || (epoch == head.epoch && segment_index < report.last_committed_segment_index);
            let cuts_head = epoch == head.epoch
                && segment_index == report.last_committed_segment_index
                && new_len < report.committed_end_offset;
            if (protected && new_len as u64 != old_len) || cuts_head {
                return Err(Self::corruption(
                    cell,
                    "refusing to truncate the acknowledged committed prefix",
                ));
            }
        }
        let result = file
            .set_len(new_len as u64)
            .map_err(|error| disk::error("truncate_segment", error));
        self.finish_write(result)?;
        self.dirty_segments.insert((cell, epoch, segment_index));
        Ok(())
    }

    fn active_epoch(&self, world: WorldKind, cell: CellId) -> Result<Option<u64>, LedgerRefusal> {
        self.require_cell(world, cell)?;
        let handovers = self.read_epoch_handovers(world, cell)?;
        let head = self.read_committed_head(world, cell)?;
        if let Some(last) = handovers.last() {
            if let Some(head) = head
                && head.epoch != handovers[0].from_epoch
                && !handovers
                    .iter()
                    .any(|handover| handover.to_epoch == head.epoch)
            {
                return Err(Self::corruption(
                    cell,
                    "head epoch is absent from the authenticated handover chain",
                ));
            }
            return Ok(Some(last.to_epoch));
        }
        Ok(head
            .map(|head| head.epoch)
            .or_else(|| self.leases.get(&cell).map(|held| held.lease.epoch)))
    }

    fn record_epoch_handover(
        &mut self,
        world: WorldKind,
        handover: EpochHandover,
    ) -> Result<(), LedgerRefusal> {
        self.write_access(world)?;
        let cell = handover.cell;
        let key = self.require_cell(world, cell)?;
        let _temporary_lock = if let Some(held) = self.leases.get(&cell) {
            if held.lease.epoch != handover.from_epoch {
                return Err(LedgerRefusal::WriterConflict {
                    cell,
                    epoch: handover.from_epoch,
                    detail: "handover source differs from held lease".to_owned(),
                });
            }
            None
        } else {
            Some(self.lock_cell(cell, handover.from_epoch)?)
        };
        if handover.to_epoch <= handover.from_epoch || !handover.verify_mac(&key, world) {
            return Err(Self::corruption(cell, "invalid handover transition or MAC"));
        }
        if self
            .active_epoch(world, cell)?
            .is_some_and(|active| active != handover.from_epoch)
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch: handover.from_epoch,
                detail: "handover source is not the active epoch".to_owned(),
            });
        }
        if self.quarantine_info(world, cell).is_some() {
            return Err(Self::corruption(
                cell,
                "cannot hand over a quarantined cell",
            ));
        }
        let head = self.read_committed_head(world, cell)?;
        if head.map(|head| head.seq) != handover.handover_seq
            || head.map_or(GENESIS_PREV, |head| head.digest) != handover.handover_digest
        {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch: handover.from_epoch,
                detail: "committed head changed before handover acquired the OS lock".to_owned(),
            });
        }
        let mut handovers = self.read_epoch_handovers(world, cell)?;
        handovers.push(handover);
        let bytes: Vec<u8> = handovers
            .iter()
            .flat_map(EpochHandover::to_canonical_bytes)
            .collect();
        let result = self.publish_metadata(cell, "handovers", &bytes);
        self.finish_write(result)
    }

    fn read_epoch_handovers(
        &self,
        world: WorldKind,
        cell: CellId,
    ) -> Result<Vec<EpochHandover>, LedgerRefusal> {
        let key = self.require_cell(world, cell)?;
        let bytes = self.read_metadata(cell, "handovers")?;
        if !bytes.len().is_multiple_of(EPOCH_HANDOVER_LEN) {
            return Err(Self::corruption(cell, "truncated epoch handover list"));
        }
        let mut handovers: Vec<EpochHandover> = Vec::new();
        for chunk in bytes.as_chunks::<EPOCH_HANDOVER_LEN>().0 {
            let handover = EpochHandover::decode_canonical(chunk)
                .map_err(|error| Self::corruption(cell, error.to_string()))?;
            if handover.cell != cell
                || handover.to_epoch <= handover.from_epoch
                || !handover.verify_mac(&key, world)
                || handovers
                    .last()
                    .is_some_and(|previous| previous.to_epoch != handover.from_epoch)
            {
                return Err(Self::corruption(
                    cell,
                    "invalid or disconnected epoch handover chain",
                ));
            }
            handovers.push(handover);
        }
        Ok(handovers)
    }

    fn list_cas_digests(&self, world: WorldKind) -> Result<Vec<Digest32>, LedgerRefusal> {
        self.scope(world)?;
        let mut digests = Vec::new();
        for entry in fs::read_dir(self.partition.join("cas"))
            .map_err(|error| disk::error("list_cas", error))?
        {
            let entry = entry.map_err(|error| disk::error("list_cas", error))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with(".pending-") {
                continue;
            }
            let digest = name
                .strip_suffix(".obj")
                .and_then(|value| Digest32::from_hex(value).ok())
                .ok_or_else(|| disk::error("list_cas", "noncanonical CAS file name"))?;
            if name != format!("{}.obj", digest.to_hex())
                || !entry
                    .file_type()
                    .map_err(|error| disk::error("list_cas", error))?
                    .is_file()
            {
                return Err(disk::error(
                    "list_cas",
                    "noncanonical name or non-regular CAS object",
                ));
            }
            digests.push(digest);
        }
        digests.sort_unstable();
        Ok(digests)
    }

    fn delete_cas_object(
        &mut self,
        world: WorldKind,
        _digest: Digest32,
    ) -> Result<bool, LedgerRefusal> {
        self.write_access(world)?;
        Err(disk::error(
            "delete_cas_object",
            "concurrent filesystem CAS garbage collection is not provisioned",
        ))
    }

    fn put_high_water_witness(
        &mut self,
        world: WorldKind,
        _witness: HighWaterWitness,
    ) -> Result<(), LedgerRefusal> {
        self.write_access(world)?;
        Err(disk::error(
            "put_high_water_witness",
            "no independent external witness authority is provisioned",
        ))
    }

    fn read_high_water_witnesses(
        &self,
        world: WorldKind,
    ) -> Result<Vec<HighWaterWitness>, LedgerRefusal> {
        self.scope(world)?;
        // This data store has never accepted external witness writes. Empty is
        // factual, not a claim that rollback-proof action authority was checked.
        Ok(Vec::new())
    }

    fn record_restore_reconciliation(
        &mut self,
        world: WorldKind,
        _rec: RestoreReconciliation,
    ) -> Result<(), LedgerRefusal> {
        self.write_access(world)?;
        Err(disk::error(
            "record_restore_reconciliation",
            "no independent external witness authority is provisioned",
        ))
    }

    fn read_restore_reconciliations(
        &self,
        world: WorldKind,
    ) -> Result<Vec<RestoreReconciliation>, LedgerRefusal> {
        self.scope(world)?;
        Ok(Vec::new())
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |diff, (&a, &b)| diff | (a ^ b)) == 0
}

fn seal_metadata(key: &CellMacKey, name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut encoded = METADATA_MAGIC.to_vec();
    encoded.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    encoded.extend_from_slice(bytes);
    let mut authenticated = METADATA_DOMAIN.to_vec();
    authenticated.extend_from_slice(name.as_bytes());
    authenticated.push(0);
    authenticated.extend_from_slice(&encoded);
    encoded.extend_from_slice(Digest32::blake3_keyed(key.as_bytes(), &authenticated).as_bytes());
    encoded
}

fn open_metadata(key: &CellMacKey, name: &str, bytes: &[u8]) -> Result<Vec<u8>, &'static str> {
    if bytes.len() < 44 || &bytes[..4] != METADATA_MAGIC {
        return Err("truncated or unsupported authenticated metadata");
    }
    let len = u64::from_le_bytes(
        bytes[4..12]
            .try_into()
            .map_err(|_| "invalid metadata length")?,
    );
    let len = usize::try_from(len).map_err(|_| "metadata length overflows platform")?;
    if len.checked_add(44) != Some(bytes.len()) {
        return Err("metadata length does not match its authenticated payload");
    }
    let payload = &bytes[12..12 + len];
    if !constant_time_eq(bytes, &seal_metadata(key, name, payload)) {
        return Err("metadata authentication failed");
    }
    Ok(payload.to_vec())
}
