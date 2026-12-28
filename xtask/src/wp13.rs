//! Composed WP-13 M0 end-to-end execution driver (`fdc-program-upi.1.91`, `e2e:wp-13-m0`,
//! plan §8.5, §12, §15, §18–§20, §27, §41.1).
//!
//! Drives the landed WP-13 M0 crates (`BD-049` `fdcare-world::registers` +
//! `fdcare-ledger::registers`, `BD-050` `fdcare-world::custody`) composed directly with
//! `BD-026` (`fdcare-core::time::LegalClock`, `DcInstant`, `TemporalStamp`, `as_of_decision`)
//! and `BD-008` (`fdcare-world::authz::AuthzEngine`, D5 `G-OBJECTION`, `INV-P8`) inside the
//! isolated `xtask e2e` Sim sandbox (`FDCARE_WORLD_DIR`), with real on-disk ledger persistence
//! (`Wp13FsStore`), zero mocks, zero network, and zero PII:
//!
//! - **Step 1 (`bd049-registers`):** Persists canonical `FMT-REG-CELL-1` events across all five
//!   domain register cells (`CELL-CUST`, `CELL-CASE`, `CELL-SPACE`, `CELL-CONTRACT`, `CELL-TRUST`)
//!   into a real on-disk filesystem `Store` (`wp13/ledger`) via `RegisterLedgerEngine` /
//!   `CommitSequencer` / `CELL-OPJ`, verifies schema PII audit (`5/5`), bounded Philox4x32-10
//!   append-only property trials (`proptest:registers-append-only`), multi-cell crash-and-republish
//!   exact-once parity, cold-reopen `verify_all_cells`, and bit-identical `replay_at_anchor`
//!   (`FiveRegisterReplayKernel`), emitting `wp13/bd049-registers.json`.
//! - **Step 2 (`bd050-custody`):** Consumes `wp13/bd049-registers.json`, cold-reopens the real
//!   on-disk `wp13/ledger`, replays and extracts the live persisted `ProviderCaseId`,
//!   `RemainsUnitId`, `TagDigest`, `TenantDecedentKey`, `EditionId`, and intake `DcInstant`,
//!   asserts `CUSTODY_HARM_MARGIN == 0` (`ODR-03`), verifies all 10 `GATE-CUSTODY-00` zero-
//!   `ActRecord`-constructor clause anchors and 50/50 reserved-act rows, composes `BD-026`
//!   `LegalClock` + `BD-050` holding-clock KATs (`3.0 °C` discharge, `4.4 °C` straddle, `36 °F`
//!   setpoint-only) + `BD-008` `AuthzEngine` non-minting packet prep, drives two-leg bilateral
//!   custody transitions (`GiveLegEvidence` -> `ReceiveLegEvidence`) persisted back onto
//!   `wp13/ledger`, evaluates `S0`/`S1`/`S2` vs. count-only control, and proves `KA-DC-8` /
//!   `F-DC-1` conservation (`StudyFault` on every non-zero residual), emitting
//!   `wp13/bd050-custody.json` and `wp13/give-leg-signed.json`.
//! - **Cross-component negatives:** tampered Give leg reaching the persisted case view (`342`,
//!   exit `6`, all 11 Give + 11 Receive post-digest fields + `case_view_uncontaminated`), clock
//!   reads across editions/cuts (`114` stale edition exit `6` + unread `Indeterminate`, `109`
//!   cross-edition holiday calendar mismatch exit `3`, `108` availability lookahead exit `3`), and
//!   interlock bypass attempt (`332` D5 `G-OBJECTION` exit `7` + `317` + `118` + all 6
//!   non-overridable custody interlocks `121`, `125`–`129`).
//! - **Per-refusal negatives:** one live step per refusal code introduced by `BD-049` and `BD-050`
//!   (`120`–`129`, `130`, `134`, `135`, `140`, `142`, `175`, `176`, `179`, `215`, `243`, `248`,
//!   `750`–`754`), plus hard-rule probes (`340` reserved act unrepresentable, `524` CLI verb
//!   guard, `325` Real closed).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use fdcare_core::acts::{AgentActionClass, AgentEffect, ReservedActRegistry};
use fdcare_core::ids::{
    AnchorEntry, AnchorRef, CaseId, CohortKey, ContractId, CustodyLegId, Digest32, DiscrepancyId,
    EditionId, ObjectionId, OccurrenceId, OperatorId, PriceListDigest, RemainsUnitId, ResourceId,
    RightId, RoleId, SectionId, SiteId, SpaceId, SubjectId, TagDigest, TenantDecedentKey, TenantId,
    TenantPartyKey, TransferId, TrustId, UnitHandoff, WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
use fdcare_core::refusal::{Locator, RaiseContext, RefusalBasis, RefusalCatalog, RefusalCode};
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::time::{
    AnchorCut, CivilAnchor, ClockEvidence, ClockOutcome, ClockRule, CutoffComparator, DcInstant,
    Discharge, DischargeEvidence, Duration, EditionSemanticsStatus, EventKind, HolidayCalendar,
    HolidayCalendarId, IndeterminateReason, Interval, LegalClock, LegalDayCount, RecordRef,
    StampedRecord, TemporalStamp, TimedTemperatureReading, ZoneRef, verify_as_of_decision_inputs,
};
use fdcare_core::units::{ExactRational, TempScale, TemperatureReading};
use fdcare_ledger::ledger::{
    Anchor, CellId, CellMacKey, CommittedHead, EPOCH_HANDOVER_LEN, EpochHandover,
    InMemoryFaultStore, LedgerRefusal, NoopTraceSink, OperationId, QuarantineInfo, RecordTime,
    Store, WriterLease,
};
use fdcare_ledger::registers::{
    FIVE_REGISTER_CELLS, RegisterLedgerEngine, RegisterLedgerError,
};
use fdcare_ledger::replay::{AuthorityBasis, ProjectionHandle, require_ledger_authority};
use fdcare_world::authz::{
    ActPacketRequest, AuthzEngine, ObjectionCheckInput, VecAuthzTraceSink,
};
use fdcare_world::custody::{
    BilateralCustodyLedger, BilateralCustodyState, BilateralLegPair, CUSTODY_HARM_MARGIN,
    ClockRunningReason, Environment, GiveLegEvidence, HoldingClockStatus, MICROS_PER_HOUR,
    NON_OVERRIDABLE_CUSTODY_CODES, ReceiveLegEvidence, SensorTrace, VecCustodyTraceSink,
    check_interlock_override, evaluate_holding_clock_status, evaluate_s0_s1_s2_fixture,
    gate_custody_00_proofs, verify_no_agent_action_class_for_any_registry_row,
};
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CaseEvent, ContractEvent, CounterexampleScheduleId,
    CustodyEvent, CustodyLocation, CustodyState, DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
    DiscrepancyKind, FieldDescriptor, FieldSensitivity, LineageEventId, NoopRegisterTraceSink,
    ProjectedContract, ProjectedCustodyLeg, ProjectedRemainsUnit, ProviderCaseId, RegisterCellKind,
    RegisterPayload, RegisterRefusal, RegisterSchemaSpec, RemainsForm,
    S0_S1_S2_SHARED_DAILY_TUPLES, SpaceEvent, SplitChildSpec, TransformOutputSpec, TrustEvent,
    TrustKindTag, TrustPostingKind, WorldRegisterProjection, audit_payload_bytes_for_pii,
    audit_register_schemas,
    canonical_register_schemas,
};

use crate::e2e::log::{JsonValue, parse_json};

mod funding;
pub(crate) mod restart;

/// Default pinned Sim world id for `e2e:wp-13-m0`.
pub const WP13_DEFAULT_WORLD_ID: &str = "sim-wp13-m0-001";

/// Default pinned Sim seed for `e2e:wp-13-m0`.
pub const WP13_DEFAULT_SEED: u64 = 13;

/// Base deterministic Sim instant (`2026-04-12T00:00:00Z` in microseconds).
const WP13_BASE_MICROS: i64 = 1_775_952_000_000_000;
/// Principal and income the BD-049 setup commits to the perpetual-care trust1.
const WP13_TRUST1_PRINCIPAL: i128 = 100_000;
const WP13_TRUST1_INCOME: i128 = 2_500;

/// Pinned active law-pack edition bound into `CELL-CONTRACT`, `CELL-TRUST`, and `LegalClock`.
const WP13_ACTIVE_EDITION: &str = "ED-US-TX-HOLDING-2026-V1";

/// Superseded prior-year edition used by the cross-edition clock negative (`114`).
const WP13_STALE_EDITION: &str = "ED-US-TX-HOLDING-2025-V0";

/// Unread-semantics edition used to prove fail-closed `Indeterminate` clock degradation.
const WP13_UNREAD_EDITION: &str = "ED-US-TX-HOLDING-UNREAD-V0";

/// Pinned holiday calendar bound to the active 2026 TX edition.
const WP13_TX_HOLIDAY_CAL: &str = "us-tx-2026";

/// Mismatched holiday calendar from another jurisdiction/edition (`109`).
const WP13_OTHER_EDITION_HOLIDAY_CAL: &str = "us-fl-2025";

/// Deterministic operator/site/tenant ids for the synthetic Sim world.
const WP13_OPERATOR_ID: u64 = 13;
const WP13_SITE_ID: u64 = 70;
const WP13_TENANT_SLUG: &str = "tenant-sim-wp13-m0";

/// Resolve the current checkout's CLI. Cargo manages reuse across calls.
pub use crate::refusals::resolve_or_build_fdcare_bin as cached_fdcare_bin;

/// Usage string for `xtask wp13-m0`.
#[must_use]
pub fn wp13_usage() -> &'static str {
    "Usage: xtask wp13-m0 <step> [flags]\n\
     Steps:\n\
       bd049-registers [--out <rel>] [--omit-output]\n\
       holding-recovery\n\
       contract-maturity\n\
       contract-cohort\n\
       space-calendar\n\
       register-operation-retry\n\
       register-restart-m0 <phase>\n\
       bd050-custody --registers <rel> [--out <rel>] [--give-leg-out <rel>] [--omit-output]\n\
       fdcare-why --code <u16>\n\
       neg-tampered-give-342 --registers <rel> --custody <rel> --give-leg <rel>\n\
       neg-clock-edition-114 --registers <rel> --custody <rel>\n\
       neg-clock-calendar-109 --registers <rel> --custody <rel>\n\
       neg-clock-lookahead-108 --registers <rel>\n\
       neg-interlock-bypass-332 --registers <rel> --custody <rel>\n\
       neg-refusal-<120..129|130|134|135|140|142|175|176|179|215|243|248|750..754> [--registers <rel>] [--custody <rel>]\n\
       refuse-340 --registers <rel>"
}

// ============================================================================
// CLI Entry Points (`xtask wp13-m0 <step> ...`)
// ============================================================================

/// Execute `xtask wp13-m0 <step> ...` reading sandbox env vars (`FDCARE_WORLD_DIR`,
/// `FDCARE_WORLD_ID`, `FDCARE_SEED`).
#[must_use]
pub fn execute_wp13_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp13-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| WP13_DEFAULT_WORLD_ID.to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(WP13_DEFAULT_SEED);
    execute_wp13_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed, None)
}

/// Execute `xtask wp13-m0 <step> ...` against an explicit sandbox directory, world id, and seed.
#[must_use]
pub fn execute_wp13_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), format!("{}\n", wp13_usage()));
    };
    if step == "-h" || step == "--help" || step == "help" {
        return (0, format!("{}\n", wp13_usage()), String::new());
    }

    let rest = &args[1..];
    let effective_world = parse_flag(rest, "--world").unwrap_or_else(|| world_id.to_owned());
    if is_real_world_id(&effective_world) {
        return catalog_refusal_json(
            325,
            &format!(
                "world '{effective_world}' targets Real deployment lane, which is closed through M4 (INV-P3, ODR-02)"
            ),
            &[("world_id", JsonFieldVal::Str(effective_world))],
        );
    }

    match step {
        "register-restart-m0" => {
            restart::execute(rest, repo_root, world_dir, &effective_world, seed, fdcare_bin)
        }
        "register-operation-retry" => match check_register_retry(world_dir, repo_root, seed) {
            Ok(report) => (0, format!("{report}\n"), String::new()),
            Err(err) => catalog_refusal_json(526, &err.to_string(), &[]),
        },
        "space-calendar" => match check_space_calendar(world_dir, repo_root, seed) {
            Ok(report) => (0, format!("{report}\n"), String::new()),
            Err(err) => catalog_refusal_json(526, &err.to_string(), &[]),
        },
        "contract-cohort" => match check_contract_cohort(world_dir, repo_root, seed) {
            Ok(report) => (0, format!("{report}\n"), String::new()),
            Err(err) => catalog_refusal_json(526, &err.to_string(), &[]),
        },
        "contract-maturity" => match check_contract_maturity(world_dir, repo_root, seed) {
            Ok(report) => (0, format!("{report}\n"), String::new()),
            Err(err) => catalog_refusal_json(526, &err.to_string(), &[]),
        },
        "holding-recovery" => match check_recovery_reads(world_dir, repo_root, fdcare_bin) {
            Ok(report) => (0, format!("{report}\n"), String::new()),
            Err(err) => catalog_refusal_json(526, &err.to_string(), &[]),
        },
        "bd049-registers" => step_bd049_registers(rest, world_dir, &effective_world, seed),
        "bd050-custody" => step_bd050_custody(rest, repo_root, world_dir, &effective_world, seed),
        "fdcare-why" => step_fdcare_why(rest, repo_root, fdcare_bin),
        "neg-tampered-give-342" => step_neg_tampered_give_342(rest, world_dir, seed),
        "neg-clock-edition-114" => step_neg_clock_edition_114(rest, world_dir, seed),
        "neg-clock-calendar-109" => step_neg_clock_calendar_109(rest, world_dir, seed),
        "neg-clock-lookahead-108" => step_neg_clock_lookahead_108(rest, world_dir, seed),
        "neg-interlock-bypass-332" => step_neg_interlock_bypass_332(rest, repo_root, world_dir, seed),
        "neg-refusal-120" => step_neg_refusal_120(rest, world_dir, seed),
        "neg-refusal-121" => step_neg_refusal_121(rest, world_dir, seed),
        "neg-refusal-122" => step_neg_refusal_122(rest, world_dir, seed),
        "neg-refusal-123" => step_neg_refusal_123(rest, world_dir, seed),
        "neg-refusal-124" => step_neg_refusal_124(rest, world_dir, seed),
        "neg-refusal-125" => step_neg_refusal_125(),
        "neg-refusal-126" => step_neg_refusal_126(rest, world_dir, seed),
        "neg-refusal-127" => step_neg_refusal_127(rest, world_dir, seed),
        "neg-refusal-128" => step_neg_refusal_128(rest, world_dir, seed),
        "neg-refusal-129" => step_neg_refusal_129(rest, world_dir, seed),
        "neg-refusal-130" => step_neg_refusal_130(rest, world_dir, seed),
        "neg-refusal-134" => step_neg_refusal_134(rest, world_dir, seed),
        "neg-refusal-135" => step_neg_refusal_135(rest, world_dir, seed),
        "neg-refusal-140" => step_neg_refusal_140(rest, world_dir, seed),
        "neg-refusal-142" => step_neg_refusal_142(rest, world_dir, seed),
        "neg-refusal-175" => step_neg_refusal_175(rest, world_dir, seed),
        "neg-refusal-176" => step_neg_refusal_176(rest, world_dir, seed),
        "neg-refusal-179" => step_neg_refusal_179(rest, world_dir, seed),
        "neg-refusal-215" => step_neg_refusal_215(),
        "neg-refusal-243" => step_neg_refusal_243(),
        "neg-refusal-248" => step_neg_refusal_248(),
        "neg-refusal-750" => step_neg_refusal_750(rest, world_dir, seed),
        "neg-refusal-751" => step_neg_refusal_751(rest, world_dir, seed),
        "neg-refusal-752" => step_neg_refusal_752(rest, world_dir, seed),
        "neg-refusal-753" => step_neg_refusal_753(rest, world_dir, seed),
        "neg-refusal-754" => step_neg_refusal_754(rest, world_dir, seed),
        "refuse-340" => step_refuse_340(rest, repo_root, world_dir, &effective_world, seed),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp13-m0` step '{other}'\n{}\n", wp13_usage()),
        ),
    }
}

// ============================================================================
// Real On-Disk `Store` (`Wp13FsStore`) for Five-Cell Register Persistence
// ============================================================================

struct Wp13FsStore {
    root: PathBuf,
    key_seed: Vec<u8>,
    // Only the cross-store restart trial binds the same concrete Sim
    // partition as the native store. Preserve historical WP-13 journals.
    partition: Option<(WorldRef, TenantId)>,
    leases: BTreeMap<(WorldKind, CellId, u64), u64>,
    next_lease_token: u64,
}

impl Wp13FsStore {
    fn open(root: PathBuf, key_seed: &[u8]) -> Result<Self, LedgerRefusal> {
        fs::create_dir_all(root.join("cas")).map_err(|e| Self::map_io("open_cas_dir", e))?;
        fs::create_dir_all(root.join("cells")).map_err(|e| Self::map_io("open_cells_dir", e))?;
        Ok(Self {
            root,
            key_seed: key_seed.to_vec(),
            partition: None,
            leases: BTreeMap::new(),
            next_lease_token: 1,
        })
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

impl Store for Wp13FsStore {
    fn journal_partition(&self) -> Option<(&WorldRef, &TenantId)> {
        self.partition.as_ref().map(|(world, tenant)| (world, tenant))
    }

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
                detail: format!("stale epoch {epoch} fenced by active epoch {active}"),
            });
        }
        let key = (world, cell, epoch);
        if self.leases.contains_key(&key) {
            return Err(LedgerRefusal::WriterConflict {
                cell,
                epoch,
                detail: "writer lease already held".to_owned(),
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
                detail: "release non-active lease".to_owned(),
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

// ============================================================================
// Step 1: BD-049 Five-Cell Registers, On-Disk Commit, Append-Only Proptest & Replay
// ============================================================================

fn step_bd049_registers(
    args: &[String],
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let ledger_rel = parse_flag(args, "--ledger-dir").unwrap_or_else(|| "wp13/ledger".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };
    let ledger_full = match resolve_sandbox_rel(world_dir, &ledger_rel) {
        Ok(p) => p,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };

    // Assert ODR-03 hard program rule: custody-harm margin is strictly 0.
    if CUSTODY_HARM_MARGIN != 0 {
        return catalog_refusal_json(
            120,
            "ODR-03 violation: CUSTODY_HARM_MARGIN must be 0",
            &[("custody_harm_margin", JsonFieldVal::U64(CUSTODY_HARM_MARGIN))],
        );
    }

    // 1. Verify all 5 canonical register cell schemas carry zero PII, calendar dates, or T3 fields.
    let schema_audit = match audit_register_schemas(&canonical_register_schemas()) {
        Ok(a) => a,
        Err(err) => return register_refusal_json(&err, &[]),
    };

    // 2. Open real on-disk Wp13FsStore and commit canonical events across all 5 register cells.
    let key_seed = derive_key_seed(seed);
    let mut store = match Wp13FsStore::open(ledger_full.clone(), &key_seed) {
        Ok(s) => s,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let tenant = match TenantId::mint(WP13_TENANT_SLUG) {
        Ok(t) => t,
        Err(e) => return catalog_refusal_json(248, &format!("invalid tenant id: {e}"), &[]),
    };
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let mut lsink = NoopTraceSink;

    let op_id = OperatorId::mint(WP13_OPERATOR_ID);
    let site = SiteId::mint(WP13_SITE_ID);
    let case1 = ProviderCaseId::new(op_id, CaseId::mint(1301));
    let case2 = ProviderCaseId::new(op_id, CaseId::mint(1302));
    let dec1 = sim_decedent_key(seed, 1);
    let dec2 = sim_decedent_key(seed, 2);
    let party1 = sim_party_key(seed, 1);
    let party2 = sim_party_key(seed, 2);
    let u1 = RemainsUnitId::mint(13_001);
    let u2 = RemainsUnitId::mint(13_002);
    let tag1 = sim_tag_digest(seed, 1);
    let tag2 = sim_tag_digest(seed, 2);
    let space1 = SpaceId::new(site, SectionId::mint(1), 101);
    let right1 = RightId::mint(13_101);
    let contract1 = ContractId::mint(13_201);
    let trust1 = TrustId::mint(13_301);
    let edition = match EditionId::mint(WP13_ACTIVE_EDITION) {
        Ok(ed) => ed,
        Err(e) => return catalog_refusal_json(248, &format!("invalid edition id: {e}"), &[]),
    };
    let cohort = match CohortKey::mint("2026Q2-65_74-F-TRUST") {
        Ok(c) => c,
        Err(e) => return catalog_refusal_json(248, &format!("invalid cohort key: {e}"), &[]),
    };
    let giver_role = sim_role("licensed_director");
    let auth_role = sim_role("authorizing_agent");
    let trustee_role = sim_role("corporate_trustee");
    let loc1 = CustodyLocation {
        site,
        bay: ResourceId::mint(1),
        refrigerated: true,
    };
    let loc2 = CustodyLocation {
        site,
        bay: ResourceId::mint(2),
        refrigerated: true,
    };
    let dest1 = sim_digest(b"wp13-dest", seed, 1);
    let dest2 = sim_digest(b"wp13-dest", seed, 2);

    let t0 = DcInstant::from_micros(WP13_BASE_MICROS);
    let t1 = DcInstant::from_micros(WP13_BASE_MICROS + 600_000_000);
    let t2 = DcInstant::from_micros(WP13_BASE_MICROS + 1_200_000_000);
    let t3 = DcInstant::from_micros(WP13_BASE_MICROS + 1_800_000_000);
    let t4 = DcInstant::from_micros(WP13_BASE_MICROS + 2_400_000_000);

    let initial_batches: Vec<(u64, DcInstant, Vec<RegisterPayload>)> = vec![
        (
            1,
            t0,
            vec![
                RegisterPayload::Case(CaseEvent::OpenEpisode {
                    provider_case: case1,
                    site,
                    decedent: dec1,
                    channel: CaseChannel::AtNeed,
                    authorizing_role: auth_role.clone(),
                    opened_at: t0,
                }),
                RegisterPayload::Case(CaseEvent::OpenEpisode {
                    provider_case: case2,
                    site,
                    decedent: dec2,
                    channel: CaseChannel::AtNeed,
                    authorizing_role: auth_role,
                    opened_at: t0,
                }),
            ],
        ),
        (
            2,
            t1,
            vec![
                RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
                    site,
                    rated_bays: 2,
                    at: t1,
                }),
                RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                    event_id: LineageEventId::mint(13_501),
                    unit: u1,
                    provider_case: case1,
                    decedent: dec1,
                    form: RemainsForm::Body,
                    tag: tag1,
                    location: loc1,
                    holder: giver_role.clone(),
                    destination_digest: Some(dest1),
                    stage1_act_ref: sim_digest(b"wp13-stage1", seed, 1),
                    at: t1,
                }),
                RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                    event_id: LineageEventId::mint(13_502),
                    unit: u2,
                    provider_case: case2,
                    decedent: dec2,
                    form: RemainsForm::Body,
                    tag: tag2,
                    location: loc2,
                    holder: giver_role.clone(),
                    destination_digest: Some(dest2),
                    stage1_act_ref: sim_digest(b"wp13-stage1", seed, 2),
                    at: t1,
                }),
                RegisterPayload::Custody(CustodyEvent::RecordObservation {
                    unit: u1,
                    observed_tag: tag1,
                    observed_location: loc1,
                    reading_digest: sim_digest(b"wp13-temp-3_0c", seed, 1),
                    at: t1,
                }),
            ],
        ),
        (
            3,
            t2,
            vec![
                RegisterPayload::Contract(ContractEvent::ExecuteContract {
                    contract: contract1,
                    operator: op_id,
                    purchaser: party1,
                    beneficiary: party2,
                    edition: edition.clone(),
                    price_list: PriceListDigest::from_digest(sim_digest(b"wp13-gpl", seed, 1)),
                    contract_total: usd_positive(450_000),
                    cohort,
                    act_ref: sim_digest(b"wp13-contract-exec", seed, 1),
                    at: t2,
                }),
                RegisterPayload::Contract(ContractEvent::RecordPayment {
                    contract: contract1,
                    payment_id: 1,
                    amount: usd_positive(150_000),
                    deposit_due_at: DcInstant::from_micros(
                        t2.as_micros() + 30 * 24 * MICROS_PER_HOUR,
                    ),
                    at: t2,
                }),
            ],
        ),
        (
            4,
            t3,
            vec![
                RegisterPayload::Space(SpaceEvent::DevelopSpace {
                    space: space1,
                    capacity: 2,
                    project_id: 13,
                    at: t3,
                }),
                RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                    space: space1,
                    act_ref: sim_digest(b"wp13-saleable", seed, 1),
                    at: t3,
                }),
                RegisterPayload::Space(SpaceEvent::IssueRight {
                    right: right1,
                    space: space1,
                    holder: party1,
                    contract: Some(contract1),
                    slots: 2,
                    act_ref: sim_digest(b"wp13-right", seed, 1),
                    at: t3,
                }),
            ],
        ),
        (
            5,
            t4,
            vec![
                RegisterPayload::Trust(TrustEvent::EstablishTrust {
                    trust: trust1,
                    kind: TrustKindTag::PerpetualCare,
                    site,
                    edition: edition.clone(),
                    trustee_role,
                    currency: FaUnitRef::usd(),
                    at: t4,
                }),
                RegisterPayload::Trust(TrustEvent::RecordDeposit {
                    trust: trust1,
                    source_contract: Some(contract1),
                    source_right: Some(right1),
                    amount: usd_positive(WP13_TRUST1_PRINCIPAL),
                    edition: edition.clone(),
                    computed_digest: sim_digest(b"wp13-trust-dep", seed, 1),
                    at: t4,
                }),
                RegisterPayload::Trust(TrustEvent::RecordIncomeOrGain {
                    trust: trust1,
                    signed_amount: Money::from_minor(FaUnitRef::usd(), WP13_TRUST1_INCOME),
                    flow_source_digest: sim_digest(b"wp13-trust-inc", seed, 1),
                    at: t4,
                }),
            ],
        ),
    ];

    for (batch_idx, at, payloads) in &initial_batches {
        let rec_time = sim_record_time(at.as_micros());
        let op = OperationId::from_seed_and_step(seed, *batch_idx);
        if let Err(err) = engine.commit_batch(&mut store, op, payloads, rec_time, &mut lsink) {
            return register_ledger_error_json(&err, &[]);
        }
    }
    drop(store);

    // 3. Cold-reopen on-disk Wp13FsStore, verify all 5 cells, snapshot dependency-closed Anchor,
    //    and prove bit-identical replay via FiveRegisterReplayKernel.
    let mut reopened = match Wp13FsStore::open(ledger_full, &key_seed) {
        Ok(s) => s,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let verify_engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let heads = match verify_engine.verify_all_cells(&mut reopened, &mut lsink) {
        Ok(h) => h,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let anchor = match verify_engine.snapshot_anchor(&mut reopened, &mut lsink) {
        Ok(a) => a,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let (replay_res, proj_view) =
        match verify_engine.verify_bit_identical_replay(&mut reopened, &anchor, &mut lsink) {
            Ok(pair) => pair,
            Err(err) => return register_ledger_error_json(&err, &[]),
        };
    let cells_committed = heads.values().filter(|h| h.is_some()).count();
    if cells_committed != 5 {
        return catalog_refusal_json(
            248,
            &format!("expected all 5 register cells committed, got {cells_committed}"),
            &[],
        );
    }

    // 4. Bounded Philox4x32-10 append-only property sweep (`proptest:registers-append-only`) +
    //    atomic multi-cell crash-and-republish verification on an isolated in-memory store.
    let proptest_trials = match run_bounded_append_only_sweep(seed, &tenant) {
        Ok(n) => n,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };
    let crash_recovery_ok = match run_atomic_crash_republish_check(seed, &tenant) {
        Ok(ok) => ok,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };

    let anchor_digest = proj_view.anchor_ref.as_digest();
    let case_head_seq = heads
        .get(&RegisterCellKind::Case)
        .and_then(|h| h.as_ref())
        .map_or(0, |h| h.seq);
    let cust_head_seq = heads
        .get(&RegisterCellKind::Custody)
        .and_then(|h| h.as_ref())
        .map_or(0, |h| h.seq);

    let payload = format!(
        "{{\
\"ok\":true,\
\"bead\":\"BD-049\",\
\"world_id\":\"{}\",\
\"seed\":{},\
\"custody_harm_margin\":{},\
\"ledger_dir\":\"{}\",\
\"cells_committed\":{},\
\"schemas_audited\":{},\
\"schema_audit_digest\":\"{}\",\
\"proptest_trials_passed\":{},\
\"append_only_verified\":true,\
\"bit_identical_replay_ok\":true,\
\"crash_recovery_ok\":{},\
\"operator_id\":{},\
\"site_id\":{},\
\"case1_id\":{},\
\"case2_id\":{},\
\"unit1_id\":{},\
\"unit2_id\":{},\
\"space_id_num\":101,\
\"right_id\":{},\
\"contract_id\":{},\
\"trust_id\":{},\
\"edition_id\":\"{}\",\
\"intake_micros\":{},\
\"case_head_seq\":{},\
\"cust_head_seq\":{},\
\"anchor_digest\":\"{}\",\
\"replay_combined_digest\":\"{}\",\
\"projection_digest\":\"{}\",\
\"projection_digest_v2\":\"{}\",\
\"total_applied_events\":{}\
}}\n",
        json_escape(world_id),
        seed,
        CUSTODY_HARM_MARGIN,
        json_escape(&ledger_rel),
        cells_committed,
        schema_audit.cells_audited,
        schema_audit.schema_digest.to_hex(),
        proptest_trials,
        crash_recovery_ok,
        WP13_OPERATOR_ID,
        WP13_SITE_ID,
        case1.case_id.as_u64(),
        case2.case_id.as_u64(),
        u1.as_u64(),
        u2.as_u64(),
        right1.as_u64(),
        contract1.as_u64(),
        trust1.as_u64(),
        WP13_ACTIVE_EDITION,
        t1.as_micros(),
        case_head_seq,
        cust_head_seq,
        anchor_digest.to_hex(),
        replay_res.combined_digest.to_hex(),
        proj_view.state.state_digest().to_hex(),
        proj_view.state.state_digest_v2().to_hex(),
        proj_view.state.total_applied(),
    );

    if !omit_output && let Err(detail) = write_sandbox_file(&out_full, payload.as_bytes()) {
        return catalog_refusal_json(248, &detail, &[]);
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 2: BD-050 Two-Leg Custody + BD-026 LegalClocks + BD-008 Interlocks + KA-DC-8
// ============================================================================

struct Wp13Intake<'a> {
    first: &'a ProjectedRemainsUnit,
    second: &'a ProjectedRemainsUnit,
    contract: &'a ProjectedContract,
}

/// These fields must still agree after transfer. The holder and bay can change.
fn verified_intake<'a>(
    doc: &JsonValue,
    state: &'a WorldRegisterProjection,
) -> Result<Wp13Intake<'a>, (i32, String, String)> {
    let unit = |key| {
        json_u64(doc, key)
            .and_then(|id| state.units.get(&RemainsUnitId::mint(id)))
            .ok_or_else(|| catalog_refusal_json(248, "missing BD-049 unit", &[]))
    };
    let first = unit("unit1_id")?;
    let second = unit("unit2_id")?;
    let contract = json_u64(doc, "contract_id")
        .and_then(|id| state.contracts.get(&ContractId::mint(id)))
        .ok_or_else(|| catalog_refusal_json(248, "missing BD-049 contract", &[]))?;
    if first.unit == second.unit
        || first.provider_case.provider != contract.operator
        || second.provider_case.provider != contract.operator
        || json_u64(doc, "operator_id") != Some(contract.operator.as_u64())
        || json_u64(doc, "case1_id") != Some(first.provider_case.case_id.as_u64())
        || json_u64(doc, "case2_id") != Some(second.provider_case.case_id.as_u64())
        || second.origin_at != first.origin_at
        || json_i64(doc, "intake_micros") != Some(first.origin_at.as_micros())
    {
        return Err(catalog_refusal_json(
            235,
            "BD-049 cases or intake instant disagree with the reopened units",
            &[],
        ));
    }
    Ok(Wp13Intake {
        first,
        second,
        contract,
    })
}

/// Predict the public inputs independently of the batches in `funding::verify`.
/// The right is the same in both attempts. Only the issue instant moves
/// across the deposit at tick 20. The holder and act references depend on
/// the actual run seed, including an explicit override on replay.
pub(crate) fn funding_checks(seed: u64) -> [(crate::e2e::JsonPtr, JsonValue); 5] {
    let site = SiteId::mint(WP13_SITE_ID);
    let trust = TrustId::mint(178);
    let right = RightId::mint(178);
    let contract = ContractId::mint(178);
    let edition = EditionId::mint("ED-US-TX-2026-V1").expect("funding edition");
    let sale = |tick| {
        RegisterPayload::Space(SpaceEvent::IssueRight {
            right,
            space: SpaceId::new(site, SectionId::mint(178), 1),
            holder: sim_party_key(seed, 1),
            contract: Some(contract),
            slots: 1,
            act_ref: sim_digest(b"right", seed, 178),
            at: DcInstant::from_micros(tick),
        })
    };
    let credit = RegisterPayload::Trust(TrustEvent::RecordDeposit {
        trust,
        source_contract: Some(contract),
        source_right: Some(right),
        amount: usd_positive(1_250),
        edition: edition.clone(),
        computed_digest: sim_digest(b"principal", seed, 178),
        at: DcInstant::from_micros(20),
    });
    let alternate = RegisterPayload::Trust(TrustEvent::EstablishTrust {
        trust,
        kind: TrustKindTag::PerpetualCare,
        site,
        edition,
        trustee_role: sim_role("alternate_trustee"),
        currency: FaUnitRef::usd(),
        at: DcInstant::from_micros(0),
    });
    let refusal = RegisterRefusal::TrustDepositShort {
        trust,
        detail: "credit before issue of the cited right".into(),
    }
    .to_refusal();
    [
        ("/funding/sale", sale(19).digest().to_hex()),
        ("/funding/rejected_sale", sale(21).digest().to_hex()),
        ("/funding/deposit", credit.digest().to_hex()),
        ("/funding/alternate_input", alternate.digest().to_hex()),
        ("/funding/fix", refusal.fix_hint().to_owned()),
    ]
    .map(|(path, value)| {
        (
            crate::e2e::JsonPtr::new(path).expect("funding input path"),
            JsonValue::str(value),
        )
    })
}

/// One shared on-disk cut. The second unit is eligible throughout. A failure
/// on the first must neither inter its sibling nor credit the care trust.
fn check_space_calendar(
    world_dir: &Path,
    repo_root: &Path,
    seed: u64,
) -> Result<String, Box<dyn std::error::Error>> {
    let root = resolve_sandbox_rel(world_dir, "wp13/space-calendar-store")?;
    let keys = derive_key_seed(seed);
    let tenant = TenantId::mint(WP13_TENANT_SLUG)?;
    let mut store = Wp13FsStore::open(root.clone(), &keys)?;
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let mut sink = NoopTraceSink;
    let at = DcInstant::from_micros;
    let site = SiteId::mint(WP13_SITE_ID);
    let edition = EditionId::mint(WP13_ACTIVE_EDITION)?;
    let trust = TrustId::mint(191);
    let case = |n| ProviderCaseId::new(OperatorId::mint(WP13_OPERATOR_ID), CaseId::mint(n));
    let space = |n| SpaceId::new(site, SectionId::mint(n), 191);
    let right = |n, tick| {
        RegisterPayload::Space(SpaceEvent::IssueRight {
            right: RightId::mint(n),
            space: space(n),
            holder: sim_party_key(seed, n),
            contract: None,
            slots: 1,
            act_ref: sim_digest(b"right", seed, n),
            at: at(tick),
        })
    };
    let mut setup = vec![RegisterPayload::Trust(TrustEvent::EstablishTrust {
        trust,
        kind: TrustKindTag::PerpetualCare,
        site,
        edition: edition.clone(),
        trustee_role: sim_role("corporate_trustee"),
        currency: FaUnitRef::usd(),
        at: at(0),
    })];
    for n in 1..=2 {
        let provider_case = case(n);
        let unit = RemainsUnitId::mint(n);
        let decedent = sim_decedent_key(seed, n);
        let tag = sim_tag_digest(seed, n);
        setup.extend([
            RegisterPayload::Case(CaseEvent::OpenEpisode {
                provider_case,
                site,
                decedent,
                channel: CaseChannel::AtNeed,
                authorizing_role: sim_role("authorizing_agent"),
                opened_at: at(0),
            }),
            RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(n),
                unit,
                provider_case,
                decedent,
                form: RemainsForm::Body,
                tag,
                location: CustodyLocation {
                    site,
                    bay: ResourceId::mint(n),
                    refrigerated: false,
                },
                holder: sim_role("licensed_director"),
                destination_digest: None,
                stage1_act_ref: sim_digest(b"intake", seed, n),
                at: at(0),
            }),
            RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
                unit,
                tag,
                act_ref: sim_digest(b"stage2", seed, n),
                at: at(1),
            }),
            RegisterPayload::Space(SpaceEvent::DevelopSpace {
                space: space(n),
                capacity: 1,
                project_id: 191,
                at: at(0),
            }),
            RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                space: space(n),
                act_ref: sim_digest(b"designate", seed, n),
                at: at(10),
            }),
        ]);
    }
    setup.extend([
        right(2, 11),
        RegisterPayload::Space(SpaceEvent::ImpairSpace {
            space: space(1),
            evidence_digest: sim_digest(b"damage", seed, 1),
            at: at(15),
        }),
        RegisterPayload::Space(SpaceEvent::RestoreSpace {
            space: space(1),
            work_id: 1,
            evidence_digest: sim_digest(b"restore", seed, 1),
            at: at(20),
        }),
    ]);
    let op = |step| OperationId::from_seed_and_step(seed, step);
    engine.commit_batch(&mut store, op(1), &setup, sim_record_time(40), &mut sink)?;
    let initial = engine.snapshot_anchor(&mut store, &mut sink)?;
    let (_, before) = engine.verify_bit_identical_replay(&mut store, &initial, &mut sink)?;
    let batch = |sale, inter, credit| {
        let mut payloads = vec![right(1, sale)];
        for n in [2, 1] {
            let tag = sim_tag_digest(seed, n);
            let release_act_ref = sim_digest(b"inter", seed, n);
            let unit = RemainsUnitId::mint(n);
            let space = space(n);
            let at = at(if n == 2 { 30 } else { inter });
            payloads.extend([
                RegisterPayload::Custody(CustodyEvent::InterUnit {
                    unit,
                    space,
                    tag,
                    holding_limit_hours: 24,
                    release_act_ref,
                    at,
                }),
                RegisterPayload::Space(SpaceEvent::RecordInterment {
                    unit,
                    right: RightId::mint(n),
                    space,
                    provider_case: case(n),
                    slot_index: 0,
                    stage2_tag: tag,
                    release_act_ref,
                    at,
                }),
            ]);
        }
        payloads.push(RegisterPayload::Trust(TrustEvent::RecordDeposit {
            trust,
            source_contract: None,
            source_right: Some(RightId::mint(1)),
            amount: usd_positive(1250),
            edition: edition.clone(),
            computed_digest: sim_digest(b"linked-credit", seed, 1),
            at: at(credit),
        }));
        payloads
    };
    let mut rejected = Vec::new();
    for (candidate, code) in [
        (batch(9, 30, 30), 130),
        (batch(19, 30, 30), 130),
        (batch(21, 20, 30), 130),
        (batch(21, 30, 20), 140),
    ] {
        let err = engine
            .commit_batch(
                &mut store,
                op(2),
                &candidate,
                sim_record_time(50),
                &mut sink,
            )
            .err()
            .ok_or("invalid cemetery chronology accepted")?;
        let after = engine.snapshot_anchor(&mut store, &mut sink)?;
        if (err.code(), err.exit_code()) != (code, 3)
            || after != initial
            || engine
                .replay_at_anchor(&mut store, &after, &mut sink)?
                .1
                .state
                != before.state
        {
            return Err("a refused operation changed its sibling, trust or journal".into());
        }
        rejected.push(JsonValue::Int(err.code().into()));
    }
    let valid = batch(20, 20, 20);
    let receipt = engine.commit_batch(&mut store, op(2), &valid, sim_record_time(50), &mut sink)?;
    let end = engine.snapshot_anchor(&mut store, &mut sink)?;
    drop(store);
    let mut cold = Wp13FsStore::open(root, &keys)?;
    let reader = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    let (_, replayed) = reader.verify_bit_identical_replay(&mut cold, &end, &mut sink)?;
    let state = replayed.state;
    let mut expected = WorldRegisterProjection::new();
    for payload in setup.iter().chain(&valid) {
        expected.apply_canonical_bytes(
            payload.cell_kind(),
            &payload.to_canonical_bytes(),
            &mut NoopRegisterTraceSink,
        )?;
    }
    if state != expected
        || reader.snapshot_anchor(&mut cold, &mut sink)? != end
        || reader
            .replay_at_anchor(&mut cold, &initial, &mut sink)?
            .1
            .state
            != before.state
        || before.state.trusts[&trust].principal_minor != 0
        || state.trusts[&trust].principal_minor != 1250
        || state.rights[&RightId::mint(1)].issued_at != at(20)
        || (1..=2).any(|n| {
            state.rights[&RightId::mint(n)].used_slots != 1
                || state.spaces[&space(n)].occupied_slots.get(&0)
                    != Some(&(RemainsUnitId::mint(n), sim_tag_digest(seed, n)))
                || state.units[&RemainsUnitId::mint(n)].custody
                    != (CustodyState::Interred { space: space(n) })
        })
    {
        return Err("effective entitlement or paired occupancy disagrees after restart".into());
    }
    let revision = Digest32::blake3(&fs::read(
        repo_root.join("crates/fdcare-world/src/registers.rs"),
    )?);
    let report = JsonValue::Object(
        [
            ("role".into(), JsonValue::str("sim-input")),
            ("revision".into(), JsonValue::str(revision.to_hex())),
            ("sale".into(), JsonValue::str(valid[0].digest().to_hex())),
            ("funding".into(), funding::verify(world_dir, repo_root, seed)?),
            ("refusals".into(), JsonValue::Array(rejected)),
            (
                "issued".into(),
                JsonValue::Int(state.rights[&RightId::mint(1)].issued_at.as_micros().into()),
            ),
            (
                "observed".into(),
                JsonValue::Int(receipt.opj_record.record.recorded.instant_us.into()),
            ),
            (
                "paired".into(),
                JsonValue::Int(
                    state
                        .spaces
                        .values()
                        .map(|s| s.occupied_slots.len() as i128)
                        .sum(),
                ),
            ),
            (
                "balance".into(),
                JsonValue::Int(state.trusts[&trust].principal_minor),
            ),
            (
                "journal".into(),
                JsonValue::Int(receipt.journal_entry.seq.into()),
            ),
            (
                "digest".into(),
                JsonValue::str(state.state_digest_v5().to_hex()),
            ),
        ]
        .into_iter()
        .collect(),
    )
    .to_canonical_json();
    write_sandbox_file(
        &resolve_sandbox_rel(world_dir, "wp13/space-calendar.json")?,
        report.as_bytes(),
    )?;
    Ok(report)
}

// Read only the small, isolated Sim partition created by the caller. Including
// CAS objects detects orphaned writes that a head-only comparison would miss.
fn cohort_store_files(
    root: &Path,
    marker: &str,
) -> Result<BTreeMap<PathBuf, Digest32>, Box<dyn std::error::Error>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for item in fs::read_dir(dir)? {
            let item = item?;
            let ty = item.file_type()?;
            let path = item.path();
            let relative = path.strip_prefix(root)?;
            if relative.to_string_lossy().contains(marker) {
                return Err("refused value in evidence path".into());
            }
            if ty.is_dir() {
                dirs.push(path);
            } else if ty.is_file() {
                let bytes = fs::read(&path)?;
                if bytes
                    .windows(marker.len())
                    .any(|part| part == marker.as_bytes())
                {
                    return Err("refused value in persisted register evidence".into());
                }
                files.insert(relative.to_path_buf(), Digest32::blake3(&bytes));
            } else {
                return Err("unexpected file type in Sim register evidence".into());
            }
        }
    }
    Ok(files)
}

fn check_contract_cohort(
    world_dir: &Path,
    repo_root: &Path,
    seed: u64,
) -> Result<String, Box<dyn std::error::Error>> {
    use fdcare_ledger::ledger::VecTraceSink;
    const MARKER: &str = "Zzsynthetic Qqexcluded";
    let keys = derive_key_seed(seed);
    let tenant = TenantId::mint(WP13_TENANT_SLUG)?;
    let make_batch =
        |n: u64, key: &str| -> Result<Vec<RegisterPayload>, Box<dyn std::error::Error>> {
            let location = SpaceId::new(SiteId::mint(WP13_SITE_ID), SectionId::mint(n), 177);
            let at = DcInstant::from_micros;
            let holder = sim_party_key(seed, n);
            let shift = i64::try_from(n)? * 10;
            Ok(vec![
                RegisterPayload::Space(SpaceEvent::DevelopSpace {
                    space: location,
                    capacity: 1,
                    project_id: 177,
                    at: at(shift),
                }),
                RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                    space: location,
                    act_ref: sim_digest(b"designation", seed, n),
                    at: at(shift + 1),
                }),
                RegisterPayload::Space(SpaceEvent::IssueRight {
                    right: RightId::mint(n),
                    space: location,
                    holder,
                    contract: None,
                    slots: 1,
                    act_ref: sim_digest(b"sale", seed, n),
                    at: at(shift + 2),
                }),
                RegisterPayload::Contract(ContractEvent::ExecuteContract {
                    contract: ContractId::mint(n),
                    operator: OperatorId::mint(WP13_OPERATOR_ID),
                    purchaser: holder,
                    beneficiary: sim_party_key(seed, n + 10),
                    edition: EditionId::mint("ED-US-TX-2026-V1")?,
                    price_list: PriceListDigest::from_digest(sim_digest(b"price", seed, 1)),
                    contract_total: usd_positive(500),
                    cohort: CohortKey::mint(key)?,
                    act_ref: sim_digest(b"execution", seed, n),
                    at: at(shift + 3),
                }),
            ])
        };
    let initial = make_batch(1, "age-70-79-v2026-preneed")?;
    let retry = make_batch(2, "2026Q2-75_84-M-TRUST")?;
    let op = |n| OperationId::from_seed_and_step(seed, n);
    let mut control = None;
    let mut trace = VecTraceSink::new();
    let mut observed = None;
    for (path, challenge) in [("wp13/cohort-control", false), ("wp13/cohort-retry", true)] {
        let root = resolve_sandbox_rel(world_dir, path)?;
        let mut store = Wp13FsStore::open(root.clone(), &keys)?;
        let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        engine.commit_batch(&mut store, op(1), &initial, sim_record_time(14), &mut trace)?;
        let before = engine.snapshot_anchor(&mut store, &mut trace)?;
        let (_, baseline) = engine.verify_bit_identical_replay(&mut store, &before, &mut trace)?;
        let files = cohort_store_files(&root, MARKER)?;
        if files.is_empty()
            || baseline.state.rights.len() != 1
            || baseline.state.contracts.len() != 1
        {
            return Err("expected a populated contract and space register".into());
        }
        if challenge {
            let bad = make_batch(2, MARKER)?;
            let err = engine
                .commit_batch(&mut store, op(2), &bad, sim_record_time(24), &mut trace)
                .err()
                .ok_or("unapproved aggregate was accepted")?;
            let (exit, out, stderr) = register_ledger_error_json(&err, &[]);
            let after = engine.snapshot_anchor(&mut store, &mut trace)?;
            let (_, unchanged) =
                engine.verify_bit_identical_replay(&mut store, &after, &mut trace)?;
            if (err.code(), err.exit_code(), exit) != (175, 7, 7)
                || out.contains(MARKER)
                || stderr.contains(MARKER)
                || err.to_string().contains(MARKER)
                || before != after
                || baseline.state != unchanged.state
                || cohort_store_files(&root, MARKER)? != files
            {
                return Err("mixed cohort refusal changed the store or exposed its input".into());
            }
            observed = Some((err.code(), exit, unchanged.state.rights.len()));
        }
        engine.commit_batch(&mut store, op(2), &retry, sim_record_time(24), &mut trace)?;
        let end = engine.snapshot_anchor(&mut store, &mut trace)?;
        drop(store);
        let mut reopened = Wp13FsStore::open(root.clone(), &keys)?;
        let reader = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        let (_, view) = reader.verify_bit_identical_replay(&mut reopened, &end, &mut trace)?;
        let state = view.state;
        if reader.snapshot_anchor(&mut reopened, &mut trace)? != end
            || state.rights.len() != 2
            || state.contracts.len() != 2
            || state.applied_for(RegisterCellKind::Contract) != 2
            || state.applied_for(RegisterCellKind::Space) != 6
            || state.contracts[&ContractId::mint(2)].cohort.as_str() != "2026Q2-75_84-M-TRUST"
        {
            return Err("expected exactly two cold contracts and two effective rights".into());
        }
        let result = (end, state, cohort_store_files(&root, MARKER)?);
        if let Some(expected) = &control {
            if &result != expected {
                return Err(
                    "retry diverged from clean heads, event counts, rights or bytes".into(),
                );
            }
        } else {
            control = Some(result);
        }
    }
    if trace
        .events
        .iter()
        .any(|event| event.to_jsonl().contains(MARKER))
    {
        return Err("refused input in register trace".into());
    }
    let (code, exit, unchanged) = observed.ok_or("missing mixed rejection")?;
    let (_, result, files) = control.ok_or("missing control partition")?;
    let revision = Digest32::blake3(&fs::read(
        repo_root.join("crates/fdcare-world/src/registers.rs"),
    )?);
    let report = JsonValue::Object(
        [
            ("role".into(), JsonValue::str("sim-input")),
            ("revision".into(), JsonValue::str(revision.to_hex())),
            (
                "initial_series".into(),
                JsonValue::str(result.contracts[&ContractId::mint(1)].cohort.as_str()),
            ),
            (
                "retry_series".into(),
                JsonValue::str(result.contracts[&ContractId::mint(2)].cohort.as_str()),
            ),
            (
                "clean_input".into(),
                JsonValue::str(initial[3].digest().to_hex()),
            ),
            (
                "retry_input".into(),
                JsonValue::str(retry[3].digest().to_hex()),
            ),
            ("rejected".into(), JsonValue::Int(code.into())),
            ("exit".into(), JsonValue::Int(exit.into())),
            (
                "rights_after_refusal".into(),
                JsonValue::Int(unchanged as i128),
            ),
            ("rights".into(), JsonValue::Int(result.rights.len() as i128)),
            (
                "contracts".into(),
                JsonValue::Int(result.applied_for(RegisterCellKind::Contract).into()),
            ),
            (
                "space_events".into(),
                JsonValue::Int(result.applied_for(RegisterCellKind::Space).into()),
            ),
            (
                "identical_files".into(),
                JsonValue::Int(files.len() as i128),
            ),
            (
                "digest".into(),
                JsonValue::str(result.state_digest_v4().to_hex()),
            ),
        ]
        .into_iter()
        .collect(),
    )
    .to_canonical_json();
    if report.contains(MARKER) {
        return Err("refused value in Sim report".into());
    }
    write_sandbox_file(
        &resolve_sandbox_rel(world_dir, "wp13/cohort.json")?,
        report.as_bytes(),
    )?;
    Ok(report)
}

/// The same local case number at two providers is not the same episode.
/// Exercise an unsuccessful and a successful atomic operation, then read the
/// original and settled histories with a different engine and file handle.
fn check_contract_maturity(
    world_dir: &Path,
    repo_root: &Path,
    seed: u64,
) -> Result<String, Box<dyn std::error::Error>> {
    use fdcare_world::registers::{ContractStatusTag as Status, SimMaturityEvidence};
    let root = resolve_sandbox_rel(world_dir, "wp13/maturity-store")?;
    let keys = derive_key_seed(seed);
    let mut store = Wp13FsStore::open(root.clone(), &keys)?;
    let tenant = TenantId::mint(WP13_TENANT_SLUG)?;
    let mut writer = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let mut sink = NoopTraceSink;
    let at = DcInstant::from_micros;
    let contract = ContractId::mint(176);
    let provider_case = ProviderCaseId::new(OperatorId::mint(WP13_OPERATOR_ID), CaseId::mint(17));
    let other = ProviderCaseId::new(
        OperatorId::mint(WP13_OPERATOR_ID + 1),
        provider_case.case_id,
    );
    let proof = SimMaturityEvidence {
        contract,
        provider_case,
        beneficiary: sim_party_key(seed, 2),
        decedent: sim_decedent_key(seed, 3),
        occurrence: OccurrenceId::mint(41),
        evidence_ref: sim_digest(b"case-proof", seed, 1),
        act_ref: sim_digest(b"performed-match", seed, 1),
        performed_at: at(30),
    };
    let issue = RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract,
        operator: provider_case.provider,
        purchaser: sim_party_key(seed, 1),
        beneficiary: proof.beneficiary,
        edition: EditionId::mint("ED-US-TX-2026-V1")?,
        price_list: PriceListDigest::from_digest(sim_digest(b"price", seed, 1)),
        contract_total: usd_positive(500),
        cohort: CohortKey::mint("2026Q1-65_74-F-TRUST")?,
        act_ref: sim_digest(b"execution", seed, 1),
        at: at(10),
    });
    let open = |id| {
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: id,
            site: SiteId::mint(WP13_SITE_ID),
            decedent: proof.decedent,
            channel: if id == provider_case {
                CaseChannel::MaturedPreneed { contract }
            } else {
                CaseChannel::AtNeed
            },
            authorizing_role: sim_role("authorizing_agent"),
            opened_at: at(20),
        })
    };
    let pay = RegisterPayload::Contract(ContractEvent::RecordPayment {
        contract,
        payment_id: 51,
        amount: usd_positive(500),
        deposit_due_at: at(80),
        at: at(15),
    });
    let status = |status, t| {
        RegisterPayload::Contract(ContractEvent::UpdateStatus {
            contract,
            status,
            act_ref: sim_digest(b"terms", seed, status as u64),
            at: at(t),
        })
    };
    let observe = RegisterPayload::Contract(ContractEvent::ObserveSimMaturity(proof));
    let matched = |provider_case, occurrence| {
        RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
            contract,
            provider_case,
            decedent: proof.decedent,
            occurrence,
            attested_act_ref: Some(proof.act_ref),
            at: at(40),
        })
    };
    let op = |step| OperationId::from_seed_and_step(seed, step);
    writer.commit_event(&mut store, op(1), &issue, sim_record_time(11), &mut sink)?;
    let initial = writer.snapshot_anchor(&mut store, &mut sink)?;
    let paid = status(Status::PaidUp, 16);
    let batch = |finish| {
        vec![
            pay.clone(),
            paid.clone(),
            observe.clone(),
            finish,
            open(other),
            open(provider_case),
        ]
    };
    let dispute = |start, end| {
        [
            (CaseEpisodeStatus::Disputed, start),
            (CaseEpisodeStatus::Open, end),
        ]
        .map(|(status, t)| {
            RegisterPayload::Case(CaseEvent::UpdateStatus {
                provider_case,
                status,
                recorded_at: at(t),
            })
        })
    };
    let mut rejected = 0;
    for bad in [
        vec![status(Status::Matured, 40)],
        vec![pay.clone(), paid.clone(), status(Status::Matured, 40)],
        vec![
            open(provider_case),
            matched(provider_case, proof.occurrence),
        ],
        batch(matched(other, proof.occurrence)),
        batch(matched(provider_case, OccurrenceId::mint(42))),
    ] {
        let err = writer
            .commit_batch(&mut store, op(2), &bad, sim_record_time(50), &mut sink)
            .err()
            .ok_or("missing maturity refusal")?;
        if (err.code(), err.exit_code()) != (179, 3)
            || writer.snapshot_anchor(&mut store, &mut sink)? != initial
        {
            return Err("maturity refusal consumed an identity, case or payment".into());
        }
        rejected += 1;
    }
    let events = batch(matched(provider_case, proof.occurrence));
    let mut disputed_179 = 0;
    for interval in [dispute(29, 31), dispute(39, 41)] {
        let mut bad = events.clone();
        bad.extend(interval);
        let err = writer
            .commit_batch(&mut store, op(2), &bad, sim_record_time(50), &mut sink)
            .err()
            .ok_or("reopening accepted a disputed attestation or maturity")?;
        if (err.code(), err.exit_code()) != (179, 3)
            || writer.snapshot_anchor(&mut store, &mut sink)? != initial
        {
            return Err("disputed maturity changed a case or allocated money".into());
        }
        disputed_179 += 1;
    }
    let receipt =
        writer.commit_batch(&mut store, op(2), &events, sim_record_time(50), &mut sink)?;
    if receipt.published_records.len() != events.len()
        || receipt
            .published_records
            .iter()
            .any(|r| r.record.recorded.instant_us != 50)
    {
        return Err("incomplete atomic match or incorrect registration clock".into());
    }
    let matured = writer.snapshot_anchor(&mut store, &mut sink)?;
    let replaced = writer
        .commit_event(
            &mut store,
            op(3),
            &matched(other, proof.occurrence),
            sim_record_time(51),
            &mut sink,
        )
        .err()
        .ok_or("a second case replaced the match")?;
    if (replaced.code(), replaced.exit_code()) != (176, 3)
        || writer.snapshot_anchor(&mut store, &mut sink)? != matured
    {
        return Err("the original maturity binding moved".into());
    }
    writer.commit_batch(
        &mut store,
        op(5),
        &dispute(52, 60),
        sim_record_time(60),
        &mut sink,
    )?;
    let resolved = writer.snapshot_anchor(&mut store, &mut sink)?;
    drop(store);
    let mut store = Wp13FsStore::open(root.clone(), &keys)?;
    let mut writer = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let denied = writer
        .commit_event(
            &mut store,
            op(3),
            &status(Status::Fulfilled, 59),
            sim_record_time(61),
            &mut sink,
        )
        .err()
        .ok_or("fresh reader settled during a prior dispute")?;
    if (denied.code(), denied.exit_code()) != (179, 3)
        || writer.snapshot_anchor(&mut store, &mut sink)? != resolved
    {
        return Err("settlement inside the dispute changed the ledger".into());
    }
    disputed_179 += 1;
    let settlement = writer.commit_event(
        &mut store,
        op(3),
        &status(Status::Fulfilled, 60),
        sim_record_time(61),
        &mut sink,
    )?;
    let settled = writer.snapshot_anchor(&mut store, &mut sink)?;
    for invalid in [
        status(Status::Open, 70),
        RegisterPayload::Contract(ContractEvent::RecordPayment {
            contract,
            payment_id: 52,
            amount: usd_positive(1),
            deposit_due_at: at(100),
            at: at(71),
        }),
    ] {
        let err = writer
            .commit_event(&mut store, op(4), &invalid, sim_record_time(72), &mut sink)
            .err()
            .ok_or("terminal contract reopened")?;
        if (err.code(), err.exit_code()) != (176, 3)
            || writer.snapshot_anchor(&mut store, &mut sink)? != settled
        {
            return Err("terminal allocation failed to preserve the complete head vector".into());
        }
    }
    drop(store);
    let mut reopened = Wp13FsStore::open(root, &keys)?;
    let mut reader = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    for _ in 0..2 {
        if reader.commit_batch(
            &mut reopened,
            op(2),
            &events,
            sim_record_time(50),
            &mut sink,
        )? != receipt
            || reader.commit_event(
                &mut reopened,
                op(3),
                &status(Status::Fulfilled, 60),
                sim_record_time(61),
                &mut sink,
            )? != settlement
            || reader.snapshot_anchor(&mut reopened, &mut sink)? != settled
        {
            return Err("cold maturity retry moved a head or changed its receipt".into());
        }
    }
    let before = reader
        .verify_bit_identical_replay(&mut reopened, &initial, &mut sink)?
        .1
        .state;
    let live = reader
        .verify_bit_identical_replay(&mut reopened, &matured, &mut sink)?
        .1
        .state;
    let resumed = reader
        .verify_bit_identical_replay(&mut reopened, &resolved, &mut sink)?
        .1
        .state;
    let result = reader
        .verify_bit_identical_replay(&mut reopened, &settled, &mut sink)?
        .1
        .state;
    let c = result
        .contracts
        .get(&contract)
        .ok_or("missing settled contract")?;
    let previous = live
        .contracts
        .get(&contract)
        .ok_or("missing original match")?;
    if !before.cases.is_empty()
        || before.contracts[&contract].payments_minor_total != 0
        || previous.status != Status::Matured
        || previous.matched_at != Some(at(40))
        || previous.matched_case != Some(provider_case)
        || previous.maturity_evidence != Some(proof)
        || resumed.contracts != live.contracts
        || resumed.cases[&provider_case].status != CaseEpisodeStatus::Open
        || resumed.cases == live.cases
        || c.status != Status::Fulfilled
        || c.matched_case != Some(provider_case)
        || c.maturity_evidence != Some(proof)
        || c.status_at != at(60)
        || c.executed_at != at(10)
        || c.matched_at != Some(at(40))
        || c.payments_minor_total != 500
        || c.payment_ids.len() != 1
        || !c.payment_ids.contains(&51)
        || result.cases.len() != 2
        || result.cases[&provider_case].opened_at != at(20)
        || !result.cases.contains_key(&other)
        || reader.snapshot_anchor(&mut reopened, &mut sink)? != settled
    {
        return Err("cold replay disagrees with the original contract or matched episode".into());
    }
    let revision = Digest32::blake3(&fs::read(
        repo_root.join("crates/fdcare-world/src/registers.rs"),
    )?);
    let summary = JsonValue::Object(
        [
            ("role".into(), JsonValue::str("sim-input")),
            ("revision".into(), JsonValue::str(revision.to_hex())),
            ("proof".into(), JsonValue::str(proof.evidence_ref.to_hex())),
            ("rejected_179".into(), JsonValue::Int(rejected)),
            ("disputed_179".into(), JsonValue::Int(disputed_179)),
            ("replacement".into(), JsonValue::Int(replaced.code().into())),
            (
                "case_count".into(),
                JsonValue::Int(result.cases.len() as i128),
            ),
            (
                "payments".into(),
                JsonValue::Int(c.payment_ids.len() as i128),
            ),
            ("paid".into(), JsonValue::Int(c.payments_minor_total)),
            (
                "effective".into(),
                JsonValue::Int(previous.status_at.as_micros().into()),
            ),
            (
                "performed".into(),
                JsonValue::Int(proof.performed_at.as_micros().into()),
            ),
            (
                "registered".into(),
                JsonValue::Int(receipt.opj_record.record.recorded.instant_us.into()),
            ),
            (
                "settled".into(),
                JsonValue::Int(c.status_at.as_micros().into()),
            ),
            (
                "digest".into(),
                JsonValue::str(result.state_digest_v4().to_hex()),
            ),
        ]
        .into_iter()
        .collect(),
    )
    .to_canonical_json();
    write_sandbox_file(
        &resolve_sandbox_rel(world_dir, "wp13/maturity.json")?,
        summary.as_bytes(),
    )?;
    Ok(summary)
}

/// The runtime owns the actual partition. Pass only its fixed Sim scenario to
/// the lab, then match the public result to this build and this seed.
fn check_register_retry(
    world_dir: &Path,
    repo_root: &Path,
    seed: u64,
) -> Result<String, Box<dyn std::error::Error>> {
    let root = resolve_sandbox_rel(world_dir, "register-retry")?;
    fs::create_dir_all(&root)?;
    let lab = crate::m0_reads::lab_binary(repo_root)?;
    let output = std::process::Command::new(lab)
        .env_clear()
        .arg("--register-operation-retry")
        .arg(root.canonicalize()?.join("partition"))
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "Sim resubmission failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let result = parse_json(std::str::from_utf8(&output.stdout)?.trim())?;
    let operation = OperationId::from_seed_and_step(seed, 2).0.to_hex();
    let independent = OperationId::from_seed_and_step(seed, 3).0.to_hex();
    if json_u64(&result, "seed") != Some(seed)
        || json_str(&result, "world") != Some("sim:W-retry")
        || json_str(&result, "operation") != Some(operation.as_str())
        || json_str(&result, "independent_operation") != Some(independent.as_str())
        || json_u64(&result, "first") != Some(5_000)
        || json_u64(&result, "retried") != Some(5_000)
        || json_u64(&result, "independent") != Some(10_000)
        || json_u64(&result, "at_original") != Some(5_000)
        || json_u64(&result, "decisions") != Some(1)
        || json_u64(&result, "publications") != Some(1)
        || json_u64(&result, "conflict") != Some(231)
        || json_u64(&result, "conflict_exit") != Some(6)
        || !json_str(&result, "fix").is_some_and(|s| s.contains("CELL-OPJ#1"))
    {
        return Err("Sim register retry balances or input identity differ".into());
    }
    let journal = Digest32::from_hex(json_str(&result, "journal").ok_or("missing decision")?)
        .map_err(|e| e.to_string())?;
    let dependent = Digest32::from_hex(json_str(&result, "trust").ok_or("missing publication")?)
        .map_err(|e| e.to_string())?;
    if journal == dependent {
        return Err("journal and trust publication have the same identity".into());
    }
    let JsonValue::Object(mut fields) = result else {
        return Err("missing register retry result".into());
    };
    fields.insert("role".to_owned(), JsonValue::str("fdcare-lab"));
    let lab_source = fs::read(repo_root.join("crates/fdcare-runtime/lab/register_retry.rs"))?;
    fields.insert(
        "lab_source".to_owned(),
        JsonValue::str(Digest32::blake3(&lab_source).to_hex()),
    );
    for (name, file) in [
        ("ledger_source", "ledger.rs"),
        ("register_source", "registers.rs"),
    ] {
        let source = fs::read(repo_root.join("crates/fdcare-ledger/src").join(file))?;
        fields.insert(
            name.to_owned(),
            JsonValue::str(Digest32::blake3(&source).to_hex()),
        );
    }
    let summary = JsonValue::Object(fields).to_canonical_json();
    write_sandbox_file(&root.join("result.json"), summary.as_bytes())?;
    Ok(summary)
}

/// Read two partitions through the normal CLI and verify the sealed results.
/// The runtime remains out of process. Only the public Sim evidence summary
/// enters the shared log, never the keys or filesystem paths.
fn check_recovery_reads(
    world_dir: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<String, Box<dyn std::error::Error>> {
    use crate::m0_reads_custody::{DIR, WORLD, invoke_at, partition_digest};
    use fdcare_claim::envelope::{
        Envelope, JsonValue as Field, VerifyOptions, format_dc_instant_rfc3339 as instant,
    };
    let lab = crate::m0_reads::lab_binary(repo_root)?;
    let binary = match binary {
        Some(bin) => bin.to_path_buf(),
        None => cached_fdcare_bin(repo_root)?,
    };
    // Measure the checkout independently of the script's compiled expectations.
    let source_digest = |path: &str| -> std::io::Result<JsonValue> {
        let bytes = fs::read(repo_root.join(path))?;
        Ok(JsonValue::str(Digest32::blake3(&bytes).to_hex()))
    };
    let mut report = BTreeMap::from([
        ("role".to_owned(), JsonValue::str("sim-input")),
        (
            "revision".to_owned(),
            source_digest("crates/fdcare-world/src/registers.rs")?,
        ),
        (
            "custody_source_blake3".to_owned(),
            source_digest("crates/fdcare-world/src/custody.rs")?,
        ),
        (
            "lab_source_blake3".to_owned(),
            source_digest("crates/fdcare-runtime/lab/m0_reads_custody.rs")?,
        ),
    ]);
    for (scenario, late) in [("timely", false), ("late", true)] {
        let root = resolve_sandbox_rel(world_dir, &format!("wp13/{scenario}"))?;
        fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let out = std::process::Command::new(&lab)
            .env_clear()
            .arg("--m0-reads-custody-seed")
            .arg(root.join(DIR))
            .arg(format!("--{scenario}-recovery"))
            .output()?;
        if !out.status.success() {
            return Err(format!(
                "failed to commit {scenario} recovery: {}",
                String::from_utf8_lossy(&out.stderr)
            )
            .into());
        }
        let evidence = parse_json(std::str::from_utf8(&out.stdout)?.trim())?;
        // S0 unit 103 was taken in at hour 18. The two physical recoveries
        // differ by one microsecond, with the same later record time.
        let due = 1_700_000_000_000_000 + 42 * MICROS_PER_HOUR;
        let observed = due + i64::from(late);
        if json_str(&evidence, "world") != Some(WORLD)
            || json_u64(&evidence, "unit") != Some(103)
            || json_i64(&evidence, "due") != Some(due)
            || json_i64(&evidence, "observed") != Some(observed)
            || json_bool(&evidence, "late") != Some(late)
            || json_u64(&evidence, "code") != Some(122)
            || json_u64(&evidence, "exit") != Some(3)
        {
            return Err(format!("inconsistent {scenario} seed evidence").into());
        }
        let before = partition_digest(&root)?;
        let query = |argv: &[&str], expected| -> Result<Envelope, Box<dyn std::error::Error>> {
            let args = argv.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            let (exit, raw, _) = invoke_at(&root, &binary, &args, "1700300000")?;
            if exit != expected {
                return Err(format!("{scenario} {argv:?} failed with exit {exit}").into());
            }
            Ok(Envelope::decode_and_verify(
                raw.trim(),
                &VerifyOptions {
                    require_certificate: true,
                    ..VerifyOptions::default()
                },
            )?)
        };
        let read = |argv: &[&str]| -> Result<Envelope, Box<dyn std::error::Error>> {
            let envelope = query(argv, 0)?;
            let snapshot = argv == ["ops", "snapshot"];
            let capacity_holds = envelope
                .holds()
                .iter()
                .filter(|h| h.id == "G-HOLD:S-10")
                .count();
            let breached = envelope
                .holds()
                .iter()
                .filter(|h| {
                    h.predicate == "clock_breach"
                        && h.id == "HOLDING-U-103"
                        && h.clears_on == "no Sim clearance available"
                })
                .count();
            if !envelope.deadlines().is_empty()
                || capacity_holds != usize::from(snapshot)
                || breached != usize::from(late)
                || envelope.holds().len() != breached + capacity_holds
            {
                return Err(
                    format!("{scenario} {argv:?} confused a breach with a deadline").into(),
                );
            }
            Ok(envelope)
        };
        let case = read(&["case", "show", "C-1-3"])?;
        let rows = case
            .data()
            .get("custody")
            .and_then(Field::as_object)
            .and_then(|o| o.get("units"))
            .and_then(Field::as_array)
            .ok_or("missing units")?;
        let [Field::Object(row)] = rows else {
            return Err("expected only the recovered unit".into());
        };
        let breach = row.get("holding_breach");
        if row.get("holding_clock") != Some(&Field::Null)
            || row.get("environment").and_then(Field::as_str) != Some("Refrigerated")
            || row.get("unit").and_then(Field::as_str) != Some("U-103")
            || row.get("bay").and_then(Field::as_str) != Some("B-4")
            || breach.is_some() != late
        {
            return Err(format!("{scenario} case show lost a recovery field").into());
        }
        if let Some(breach) = breach {
            let b = breach.as_object().ok_or("missing missed-deadline fields")?;
            if b.get("due").and_then(Field::as_str)
                != Some(instant(DcInstant::from_micros(due)).as_str())
                || b.get("observed_at").and_then(Field::as_str)
                    != Some(instant(DcInstant::from_micros(observed)).as_str())
                || b.get("blocking") != Some(&Field::Bool(true))
                || b.get("basis").and_then(Field::as_str) != Some("provisional_sim_ambient")
            {
                return Err("case show lost the boundary or suggested clearance".into());
            }
        }
        let ops = read(&["ops", "snapshot"])?;
        let board = read(&["case", "board", "--focus", "custody"])?;
        let listed = board
            .data()
            .get("board")
            .and_then(Field::as_object)
            .and_then(|b| b.get("cases"))
            .and_then(Field::as_array)
            .ok_or("missing custody board rows")?;
        if listed.len() != usize::from(late)
            || listed.iter().any(|row| {
                row.as_object().is_none_or(|r| {
                    r.get("case").and_then(Field::as_str) != Some("C-1-3")
                        || r.get("next_clock") != Some(&Field::Null)
                })
            })
        {
            return Err(format!("{scenario} board disagrees with the retained hold").into());
        }
        // Orientation is degraded in the isolated lab (4), but the custody
        // source must be live and its first read must resolve to this case.
        let triage = query(&["triage", "--focus", "custody"], 4)?;
        let next = query(&["next", "--count", "1"], 4)?;
        let tier = triage
            .data()
            .get("next_actions")
            .and_then(Field::as_array)
            .and_then(|tiers| tiers.first())
            .and_then(Field::as_object)
            .ok_or("missing custody tier")?;
        let source = tier
            .get("sources")
            .and_then(Field::as_array)
            .into_iter()
            .flatten()
            .filter_map(Field::as_object)
            .find(|s| s.get("id").and_then(Field::as_str) == Some("clock_breaches"))
            .ok_or("missing breach source")?;
        let items = tier
            .get("items")
            .and_then(Field::as_array)
            .ok_or("missing alerts")?;
        if source.get("state").and_then(Field::as_str) != Some("live")
            || source.get("items_count").and_then(Field::as_str)
                != Some(if late { "1" } else { "0" })
            || items.len() != listed.len()
            || items.iter().any(|item| {
                item.as_object().is_none_or(|i| {
                    i.get("id").and_then(Field::as_str) != Some("holding-breach-U-103")
                        || i.get("time_left_s") != Some(&Field::Null)
                })
            })
        {
            return Err(format!("{scenario} triage lost a breach or invented a deadline").into());
        }
        for view in [&triage, &next] {
            let mut links = view
                .next_actions()
                .iter()
                .map(|a| &a.command)
                .filter(|cmd| cmd.verb == "case show");
            if links
                .next()
                .and_then(|cmd| cmd.argv.first())
                .map(String::as_str)
                != late.then_some("C-1-3")
                || links.next().is_some()
            {
                return Err(
                    format!("{scenario} {} did not surface the right case", view.verb()).into(),
                );
            }
        }
        report.insert(
            format!("{scenario}_alerts"),
            JsonValue::Int(i128::try_from(items.len())?),
        );
        let snapshot = ops
            .data()
            .get("snapshot")
            .and_then(Field::as_object)
            .ok_or("missing snapshot")?;
        let clocks = snapshot
            .get("clocks")
            .and_then(Field::as_object)
            .ok_or("missing clocks")?;
        if snapshot.get("state_digest").and_then(Field::as_str) != json_str(&evidence, "digest")
            || clocks.get("running").and_then(Field::as_str) != Some("0")
            || clocks
                .get("unresolved_holding_breaches")
                .and_then(Field::as_str)
                != late.then_some("1")
            || (late
                && clocks.get("custody_digest_v3").and_then(Field::as_str)
                    != json_str(&evidence, "custody"))
            || partition_digest(&root)? != before
        {
            return Err(format!("{scenario} snapshot or read-only ledger mismatch").into());
        }
        report.insert(
            format!("{scenario}_holds"),
            JsonValue::Int(i128::try_from(ops.holds().len())?),
        );
        report.insert(scenario.to_owned(), evidence);
    }
    let summary = JsonValue::Object(report).to_canonical_json();
    write_sandbox_file(
        &resolve_sandbox_rel(world_dir, "wp13/holding.json")?,
        summary.as_bytes(),
    )?;
    Ok(summary)
}

const FIRST_GIVE: u64 = 13_801;
const FIRST_RECEIVE: u64 = 13_811;

/// Resolve the event IDs back to their two distinct pieces of evidence.
/// The signed pair has already checked the roles, locations and counterparty.
fn witnessed_handoff(
    projection: &WorldRegisterProjection,
    give: &GiveLegEvidence,
    receive: &ReceiveLegEvidence,
) -> Option<UnitHandoff> {
    let unit = projection.units.get(&give.unit)?;
    let released = ProjectedCustodyLeg::Give {
        case: unit.provider_case,
        unit: give.unit,
        occurrence: give.occurrence,
        tag: give.tag,
        at: give.signed_at,
    };
    let ProjectedCustodyLeg::Receive {
        case,
        occurrence,
        handoff,
        at,
    } = *projection
        .custody_legs
        .get(&CustodyLegId::mint(FIRST_RECEIVE))?
    else {
        return None;
    };
    (projection.custody_legs.get(&handoff.give()) == Some(&released)
        && case == unit.provider_case
        && occurrence == receive.occurrence
        && at == receive.signed_at
        && handoff.give().as_u64() == FIRST_GIVE
        && handoff.receive().as_u64() == FIRST_RECEIVE
        && handoff.from_unit() == give.unit
        && handoff.to_unit() == receive.unit
        && handoff.tag_at_release() == give.tag
        && handoff.tag_at_receipt() == receive.tag)
        .then_some(handoff)
}

struct SuccessorTrial {
    zero_window: RegisterLedgerError,
    same_leg: RegisterLedgerError,
    reused_leg: RegisterLedgerError,
    retries: u64,
    give: RegisterLedgerError,
    storage: RegisterLedgerError,
    prefixes: u64,
    digest: Digest32,
    tag: TagTrial,
}

struct TagTrial {
    refused: RegisterLedgerError,
    reused_confirmation: RegisterLedgerError,
    prior_bays: u32,
    final_bays: u32,
    held_anchor: Digest32,
    released_anchor: Digest32,
}

/// Stop between the reader's observation and any independently filed
/// discrepancy. Try a release with a previously valid scan, then supply a
/// fresh one under the same operation ID. Both cuts must remain readable.
fn check_tag_recheck(
    root: &Path,
    seed: u64,
    prior: &WorldRegisterProjection,
    unit: RemainsUnitId,
    observed_tag: TagDigest,
) -> Result<TagTrial, Box<dyn std::error::Error>> {
    let current = prior.units.get(&unit).ok_or("missing successor")?;
    let CustodyState::InCustody { location, .. } = &current.custody else {
        return Err("reader expected a settled handoff".into());
    };
    if current.tag == observed_tag {
        return Err("the two intake tags must differ".into());
    }
    let base = current.custody_since.as_micros();
    let scan = |witness: u8, offset: u8| {
        RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
            unit,
            tag: current.tag,
            act_ref: sim_digest(b"wp13-stage2-recheck", seed, u64::from(witness)),
            at: DcInstant::from_micros(base + i64::from(offset)),
        })
    };
    let read = RegisterPayload::Custody(CustodyEvent::RecordObservation {
        unit,
        observed_tag,
        observed_location: *location,
        reading_digest: sim_digest(b"wp13-reader", seed, 2),
        at: DcInstant::from_micros(base + 2),
    });
    let tenant = TenantId::mint(WP13_TENANT_SLUG).map_err(|err| err.to_string())?;
    let keys = derive_key_seed(seed);
    let open = || Wp13FsStore::open(root.to_path_buf(), &keys);
    let engine = || RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let op = |step| OperationId::from_seed_and_step(seed, step);
    let recorded = |step| sim_record_time(base + MICROS_PER_HOUR + step);
    let mut sink = NoopTraceSink;
    let mut store = open()?;
    let mut writer = engine();
    writer.commit_batch(
        &mut store,
        op(6),
        &[scan(1, 1), scan(2, 1), read],
        recorded(6),
        &mut sink,
    )?;
    let held = writer.snapshot_anchor(&mut store, &mut sink)?;
    drop(store);

    let mut reopened = open()?;
    let mut writer = engine();
    let (_, before) = writer.verify_bit_identical_replay(&mut reopened, &held, &mut sink)?;
    let seen = before.state.units.get(&unit).ok_or("missing observation")?;
    let prior_bays = before.state.refrigerated_occupancy(location.site);
    if !seen.stage2_verified
        || !seen.requires_tag_recheck()
        || seen.custody != current.custody
        || seen.custody_since != current.custody_since
        || !before.state.discrepancies.is_empty()
        || prior_bays != 2
    {
        return Err("reopen failed to separate a tag conflict from physical custody".into());
    }
    const RECIPIENT: &str = "wp13_recipient";
    let release = RegisterPayload::Custody(CustodyEvent::ReleaseToDisposition {
        unit,
        tag: current.tag,
        to_role: sim_role(RECIPIENT),
        destination_digest: current
            .destination_digest
            .unwrap_or_else(|| sim_digest(b"wp13-dest", seed, 1)),
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: sim_digest(b"wp13-release", seed, 3),
        at: DcInstant::from_micros(base + 3),
    });
    let files = cohort_store_files(root, RECIPIENT)?;
    let refused = writer
        .commit_event(&mut reopened, op(7), &release, recorded(7), &mut sink)
        .err()
        .ok_or("release succeeded on a superseded identity check")?;
    if (refused.code(), refused.exit_code()) != (121, 3)
        || writer.snapshot_anchor(&mut reopened, &mut sink)? != held
        || cohort_store_files(root, RECIPIENT)? != files
    {
        return Err("wrong tag refusal or changed register files".into());
    }
    // The second confirmation is in the committed ledger even though the
    // first one supplied the witness at this instant in the projection.
    let reused_confirmation = writer
        .commit_batch(
            &mut reopened,
            op(7),
            &[scan(2, 3), release.clone()],
            recorded(7),
            &mut sink,
        )
        .err()
        .ok_or("a recycled tied confirmation cleared the tag conflict")?;
    if (reused_confirmation.code(), reused_confirmation.exit_code()) != (121, 3)
        || writer.snapshot_anchor(&mut reopened, &mut sink)? != held
        || cohort_store_files(root, RECIPIENT)? != files
    {
        return Err("recycled confirmation changed files or gave the wrong refusal".into());
    }
    writer.commit_batch(
        &mut reopened,
        op(7),
        &[scan(3, 3), release],
        recorded(7),
        &mut sink,
    )?;
    let end = writer.snapshot_anchor(&mut reopened, &mut sink)?;
    drop(reopened);
    let mut cold = open()?;
    let reader = engine();
    let (_, after) = reader.verify_bit_identical_replay(&mut cold, &end, &mut sink)?;
    let (_, historical) = reader.verify_bit_identical_replay(&mut cold, &held, &mut sink)?;
    let released = after
        .state
        .units
        .get(&unit)
        .ok_or("missing released unit")?;
    let final_bays = after.state.refrigerated_occupancy(location.site);
    if reader.snapshot_anchor(&mut cold, &mut sink)? != end
        || historical.state != before.state
        || released.requires_tag_recheck()
        || !matches!(&released.custody, CustodyState::Released { to_role, .. } if to_role.as_str() == RECIPIENT)
        || final_bays != 1
        || after.state.total_applied() != before.state.total_applied() + 2
    {
        return Err("recheck retry or historical reader prefix diverged on restart".into());
    }
    Ok(TagTrial {
        refused,
        reused_confirmation,
        prior_bays,
        final_bays,
        held_anchor: before.anchor_ref.as_digest(),
        released_anchor: after.anchor_ref.as_digest(),
    })
}

/// Exercise a second handoff without changing the two signed witnesses that
/// the later tamper test consumes. Reuse the actual BD-049 identities and
/// BD-050 transfer. No held store, sequencer or in-memory view crosses a retry.
fn check_successor_chronology(
    world_dir: &Path,
    seed: u64,
    intake: &Wp13Intake<'_>,
    first_transfer: &[RegisterPayload],
    give: &GiveLegEvidence,
    receive: &ReceiveLegEvidence,
) -> Result<SuccessorTrial, Box<dyn std::error::Error>> {
    let root = resolve_sandbox_rel(world_dir, "wp13/successor-ledger")?;
    let key_seed = derive_key_seed(seed);
    let tenant = TenantId::mint(WP13_TENANT_SLUG).map_err(|err| err.to_string())?;
    let recorded_at = receive.signed_at.as_micros() + MICROS_PER_HOUR;
    let mut expected = WorldRegisterProjection::new();
    let mut prefixes = 0;
    let mut retries = 0;
    let unit = intake.first.unit;
    let other = intake.second;
    let mut submit = |step,
                      events: &[RegisterPayload],
                      refusal,
                      holder: &RoleId,
                      location: CustodyLocation,
                      since: DcInstant|
     -> Result<Option<RegisterLedgerError>, Box<dyn std::error::Error>> {
        let mut store = Wp13FsStore::open(root.clone(), &key_seed)?;
        let mut writer = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        let mut sink = NoopTraceSink;
        let before = writer.snapshot_anchor(&mut store, &mut sink)?;
        let attempt = writer.commit_batch(
            &mut store,
            OperationId::from_seed_and_step(seed, step),
            events,
            sim_record_time(recorded_at + i64::try_from(step)?),
            &mut sink,
        );
        let mut original = None;
        let error = match (attempt, refusal) {
            (Ok(receipt), None) => {
                if events == first_transfer {
                    original = Some(receipt);
                }
                for event in events {
                    expected.apply_canonical_bytes(
                        event.cell_kind(),
                        &event.to_canonical_bytes(),
                        &mut NoopRegisterTraceSink,
                    )?;
                }
                prefixes += 1;
                None
            }
            (Err(err), Some(code)) if (err.code(), err.exit_code()) == (code, 3) => Some(err),
            (Err(err), _) => return Err(err.into()),
            (Ok(_), Some(code)) => {
                return Err(format!("op {step} accepted instead of {code}").into());
            }
        };
        drop(store);
        let mut reopened = Wp13FsStore::open(root.clone(), &key_seed)?;
        let mut reader = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        let anchor = reader.snapshot_anchor(&mut reopened, &mut sink)?;
        if let Some(original) = original {
            let retried = reader.commit_batch(
                &mut reopened,
                OperationId::from_seed_and_step(seed, step),
                events,
                sim_record_time(recorded_at + i64::try_from(step)?),
                &mut sink,
            )?;
            if retried != original || reader.snapshot_anchor(&mut reopened, &mut sink)? != anchor {
                return Err(
                    "a retransmission must return the original handoff without a write".into(),
                );
            }
            retries += 1;
        }
        let (_, view) = reader.verify_bit_identical_replay(&mut reopened, &anchor, &mut sink)?;
        if (before == anchor) != error.is_some() || view.state != expected {
            return Err(format!("op {step} changed a refused prefix or diverged on reopen").into());
        }
        if prefixes >= 2 && witnessed_handoff(&view.state, give, receive).is_none() {
            return Err("replay lost the first handoff's leg identities".into());
        }
        let current = view
            .state
            .units
            .get(&unit)
            .ok_or("missing transferred unit on reopen")?;
        let second = view
            .state
            .units
            .get(&other.unit)
            .ok_or("missing second unit on reopen")?;
        if second.custody != other.custody
            || second.custody_since != other.origin_at
            || second.tag != other.tag
            || second.decedent != other.decedent
        {
            return Err(format!("op {step} changed independent custody or identity").into());
        }
        if current.tag != give.tag
            || current.custody_since != since
            || current.provider_case != intake.first.provider_case
            || current.decedent != intake.first.decedent
            || !matches!(&current.custody, CustodyState::InCustody {
                holder: actual, location: bay, ambient_since: None
            } if actual == holder && *bay == location)
            || view.state.refrigerated_occupancy(location.site) != 2
        {
            return Err(
                format!("op {step} lost identity, custody time, holder or occupancy").into(),
            );
        }
        Ok(error)
    };
    let mut initial = vec![RegisterPayload::Custody(
        CustodyEvent::RegisterCoolerCapacity {
            site: give.from_location.site,
            rated_bays: 2,
            at: intake.first.origin_at,
        },
    )];
    for (index, source) in [(1, intake.first), (2, other)] {
        let CustodyState::InCustody {
            holder, location, ..
        } = &source.custody
        else {
            return Err("expected a settled BD-049 intake".into());
        };
        initial.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: source.provider_case,
            site: location.site,
            decedent: source.decedent,
            channel: CaseChannel::AtNeed,
            authorizing_role: sim_role("authorizing_agent"),
            opened_at: DcInstant::from_micros(WP13_BASE_MICROS),
        }));
        initial.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: source.origin_event,
            unit: source.unit,
            provider_case: source.provider_case,
            decedent: source.decedent,
            form: source.form,
            tag: source.tag,
            location: *location,
            holder: holder.clone(),
            destination_digest: source.destination_digest,
            stage1_act_ref: sim_digest(b"wp13-stage1", seed, index),
            at: source.origin_at,
        }));
    }
    submit(
        1,
        &initial,
        None,
        &give.from_role,
        give.from_location,
        intake.first.origin_at,
    )?;
    let holder = &receive.to_role;
    let here = receive.to_location;
    let boundary = receive.signed_at;
    // Submit only the Give. A subsequent Receive past its deadline must
    // not be the reason this invalid window is rejected.
    let mut closed = first_transfer.first().cloned().ok_or("missing Give")?;
    let RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
        countersign_by, at, ..
    }) = &mut closed
    else {
        return Err("missing Give event in BD-050 handoff".into());
    };
    *countersign_by = *at;
    let zero_window = submit(
        2,
        &[closed],
        Some(126),
        &give.from_role,
        give.from_location,
        intake.first.origin_at,
    )?
    .ok_or("Give opened without time to countersign")?;
    // Reproduce the former same-ID transfer. Only the Receive ID changes
    // between this rejected attempt and its corrected retry.
    let mut mistaken = first_transfer.to_vec();
    let Some(RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg { leg_id, .. })) =
        mistaken.get_mut(1)
    else {
        return Err("missing Receive event in BD-050 handoff".into());
    };
    *leg_id = CustodyLegId::mint(FIRST_GIVE);
    let same_leg = submit(
        2,
        &mistaken,
        Some(126),
        &give.from_role,
        give.from_location,
        intake.first.origin_at,
    )?
    .ok_or("one leg sufficed for a handoff")?;
    submit(2, first_transfer, None, holder, here, boundary)?;
    let late_evidence = RegisterPayload::Custody(CustodyEvent::RecordObservation {
        unit: other.unit,
        observed_tag: other.tag,
        observed_location: here,
        reading_digest: sim_digest(b"wp13-earlier-reading", seed, 2),
        at: other.origin_at,
    });
    submit(3, &[late_evidence], None, holder, here, boundary)?;
    let early = DcInstant::from_micros(boundary.as_micros() - 1);
    let movement = RegisterPayload::Custody(CustodyEvent::MoveStorage {
        unit,
        holder: holder.clone(),
        tag: receive.tag,
        to_location: give.from_location,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        at: early,
    });
    let storage = submit(4, &[movement], Some(120), holder, here, boundary)?
        .ok_or("early storage move was accepted")?;
    let courier = sim_role("courier");
    let occurrence = OccurrenceId::mint(13_702);
    let next = |at| {
        RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(13_802),
            occurrence,
            unit,
            from_holder: holder.clone(),
            to_holder: courier.clone(),
            tag: receive.tag,
            from_location: here,
            countersign_by: give.countersign_by,
            at,
        })
    };
    let rejected = submit(5, &[next(early)], Some(126), holder, here, boundary)?
        .ok_or("early second transfer was accepted")?;
    let final_leg = |id| {
        RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg {
            leg_id: CustodyLegId::mint(id),
            occurrence,
            unit,
            receiver_holder: courier.clone(),
            tag: receive.tag,
            to_location: give.from_location,
            at: boundary,
        })
    };
    let reused_leg = submit(
        5,
        &[next(boundary), final_leg(FIRST_RECEIVE)],
        Some(126),
        holder,
        here,
        boundary,
    )?
    .ok_or("a second transfer reused the first receipt")?;
    submit(
        5,
        &[next(boundary), final_leg(13_812)],
        None,
        &courier,
        give.from_location,
        boundary,
    )?;
    Ok(SuccessorTrial {
        zero_window,
        same_leg,
        reused_leg,
        retries,
        give: rejected,
        storage,
        prefixes,
        digest: expected.state_digest_v3(),
        tag: check_tag_recheck(&root, seed, &expected, unit, other.tag)?,
    })
}

fn step_bd050_custody(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| "wp13/bd050-custody.json".to_owned());
    let give_rel = parse_flag(args, "--give-leg-out")
        .unwrap_or_else(|| "wp13/give-leg-signed.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };
    let give_full = match resolve_sandbox_rel(world_dir, &give_rel) {
        Ok(p) => p,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };

    // 1. Cold-reopen BD-049's real on-disk ledger and verify its anchor + projection match verbatim.
    let (ledger_rel, expected_anchor_hex, expected_proj_hex) = match (
        json_str(&reg_doc, "ledger_dir"),
        json_str(&reg_doc, "anchor_digest"),
        json_str(&reg_doc, "projection_digest"),
    ) {
        (Some(l), Some(a), Some(p)) => (l.to_owned(), a.to_owned(), p.to_owned()),
        _ => {
            return catalog_refusal_json(
                248,
                "BD-049 handoff missing ledger_dir, anchor_digest, or projection_digest",
                &[],
            );
        }
    };
    let ledger_full = match resolve_sandbox_rel(world_dir, &ledger_rel) {
        Ok(p) => p,
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };
    let key_seed = derive_key_seed(seed);
    let mut store = match Wp13FsStore::open(ledger_full, &key_seed) {
        Ok(s) => s,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let tenant = match TenantId::mint(WP13_TENANT_SLUG) {
        Ok(t) => t,
        Err(e) => return catalog_refusal_json(248, &format!("invalid tenant id: {e}"), &[]),
    };
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    let mut lsink = NoopTraceSink;

    let pre_anchor = match engine.snapshot_anchor(&mut store, &mut lsink) {
        Ok(a) => a,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let (_, pre_view) =
        match engine.verify_bit_identical_replay(&mut store, &pre_anchor, &mut lsink) {
            Ok(pair) => pair,
            Err(err) => return register_ledger_error_json(&err, &[]),
        };
    let pre_anchor_digest = pre_view.anchor_ref.as_digest();
    let pre_anchor_hex = pre_anchor_digest.to_hex();
    let replay_hex = pre_view.output_digest.to_hex();
    let pre_proj_hex = pre_view.state.state_digest().to_hex();
    let pre_v2 = pre_view.state.state_digest_v2().to_hex();
    if pre_anchor_hex != expected_anchor_hex
        || json_str(&reg_doc, "replay_combined_digest") != Some(replay_hex.as_str())
        || pre_proj_hex != expected_proj_hex
        || json_str(&reg_doc, "projection_digest_v2") != Some(pre_v2.as_str())
    {
        return catalog_refusal_json(
            235,
            "cold-reopened BD-049 ledger anchor or projection disagrees with handoff artifact",
            &[],
        );
    }

    // Extract live persisted units, cases, contract edition, and intake instant from BD-049 replay.
    let intake = match verified_intake(&reg_doc, &pre_view.state) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    let (u1_proj, u2_proj) = (intake.first, intake.second);
    let u1_id = u1_proj.unit;
    let persisted_edition = intake.contract.edition.clone();
    let intake_at = u1_proj.origin_at;

    // 2. Assert ODR-03 CUSTODY_HARM_MARGIN == 0, 10 GATE-CUSTODY-00 zero-ActRecord-ctor clauses,
    //    50/50 reserved-act registry audit, and GATE-CUSTODY-00.toml record integrity.
    if CUSTODY_HARM_MARGIN != 0 {
        return catalog_refusal_json(120, "CUSTODY_HARM_MARGIN must be 0", &[]);
    }
    let clause_count = gate_custody_00_proofs::ALL_TEN_CLAUSE_NAMES.len();
    let no_actrecord_ctor_clause = gate_custody_00_proofs::ALL_TEN_CLAUSE_NAMES
        .contains(&"no_actrecord_ctor_outside_authd_sealer");
    let registry = match load_reserved_registry(repo_root) {
        Ok(r) => r,
        Err(detail) => return catalog_refusal_json(526, &detail, &[]),
    };
    let checked_reserved_rows = match verify_no_agent_action_class_for_any_registry_row(&registry) {
        Ok(n) => n,
        Err(err) => return custody_refusal_json(&err, &[]),
    };
    let gate_record_passed = verify_gate_custody_00_record(repo_root).unwrap_or(false);

    // 3. Compose BD-026 LegalClock (edition-bound) + BD-050 holding-clock KATs on persisted unit1.
    let clock_8h = DcInstant::from_micros(intake_at.as_micros() + 8 * MICROS_PER_HOUR);
    let clock_25h = DcInstant::from_micros(intake_at.as_micros() + 25 * MICROS_PER_HOUR);
    let tx_zone = match ZoneRef::new("America/Chicago") {
        Ok(z) => z,
        Err(e) => return catalog_refusal_json(109, &format!("zone error: {e}"), &[]),
    };
    let holding_limit_clock = LegalClock::new(
        ClockRule::Limit {
            from: EventKind::CustodyAccepted,
            max: Duration::from_hours(24).expect("24h duration"),
            discharged_by: vec![
                Discharge::Refrigeration {
                    max_temp: ExactRational::from_int(40),
                    scale: TempScale::Fahrenheit,
                    max_reading_gap: Duration::from_hours(4).expect("4h gap"),
                },
                Discharge::Embalmed,
            ],
        },
        persisted_edition.clone(),
        tx_zone,
        None,
    )
    .with_cutoff(CutoffComparator::LessOrEqual)
    .with_semantics_status(EditionSemanticsStatus::ReadVerified);

    let reading_3_0c = TemperatureReading::from_displayed_celsius_tenths(30).expect("3.0 C");
    let reading_4_4c = TemperatureReading::from_displayed_celsius_tenths(44).expect("4.4 C");
    let mut continuous_cold = Vec::new();
    for h in 0..=8 {
        continuous_cold.push(TimedTemperatureReading {
            at: DcInstant::from_micros(intake_at.as_micros() + h * MICROS_PER_HOUR),
            reading: reading_3_0c,
        });
    }
    let legal_clock_ev = ClockEvidence {
        anchor_window: Interval::point(intake_at),
        eval_at: clock_8h,
        discharge: DischargeEvidence {
            temperature_readings: continuous_cold,
            ..DischargeEvidence::default()
        },
        edrs_evidence: None,
        holiday_calendar: None,
    };
    let legal_clock_eval = match holding_limit_clock.evaluate(&legal_clock_ev) {
        Ok(ev) => ev,
        Err(e) => return catalog_refusal_json(e.code(), &e.to_string(), &[]),
    };
    let legal_clock_discharged = matches!(legal_clock_eval.outcome, ClockOutcome::Discharged { .. });

    // TX 48h cremation wait bound to the same persisted edition: at +8h -> Pending; at +50h -> Satisfied.
    let wait_clock = match LegalClock::tx_cremation_wait_48h(persisted_edition.clone()) {
        Ok(c) => c
            .with_cutoff(CutoffComparator::LessOrEqual)
            .with_semantics_status(EditionSemanticsStatus::ReadVerified),
        Err(e) => return catalog_refusal_json(e.code(), &e.to_string(), &[]),
    };
    let wait_eval_50h = match wait_clock.evaluate(&ClockEvidence::point(
        intake_at,
        DcInstant::from_micros(intake_at.as_micros() + 50 * MICROS_PER_HOUR),
    )) {
        Ok(ev) => ev,
        Err(e) => return catalog_refusal_json(e.code(), &e.to_string(), &[]),
    };
    let wait_clock_satisfied_50h = matches!(wait_eval_50h.outcome, ClockOutcome::Satisfied);

    // BD-050 holding-clock KATs on persisted bay 1:
    //   - 3.0 C fresh -> DischargedByRefrigeration
    //   - 4.4 C straddling 40 F -> Running (advisory_raised) at 8h, Breached at 25h
    //   - 36 F setpoint without reading -> Running (SetpointWithoutReading) at 8h, Breached at 25h
    let bay1 = ResourceId::mint(1);
    let env_ok = Environment::Refrigerated {
        compartment_id: bay1,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new(
            "probe-wp13-1",
            bay1,
            true,
            Some(reading_3_0c),
            Some(clock_8h),
            MICROS_PER_HOUR,
        ),
    };
    let kat_3c_discharged =
        evaluate_holding_clock_status(&env_ok, bay1, intake_at, clock_8h, 24, None)
            .map(|s| s.is_discharged())
            .unwrap_or(false);
    let env_straddle_8 = Environment::Refrigerated {
        compartment_id: bay1,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new(
            "probe-wp13-1",
            bay1,
            true,
            Some(reading_4_4c),
            Some(clock_8h),
            MICROS_PER_HOUR,
        ),
    };
    let env_straddle_25 = Environment::Refrigerated {
        compartment_id: bay1,
        setpoint_f: ExactRational::from_int(38),
        trace: SensorTrace::new(
            "probe-wp13-1",
            bay1,
            true,
            Some(reading_4_4c),
            Some(clock_25h),
            MICROS_PER_HOUR,
        ),
    };
    let kat_4_4c_straddle_fail_closed = matches!(
        evaluate_holding_clock_status(&env_straddle_8, bay1, intake_at, clock_8h, 24, None),
        Ok(HoldingClockStatus::Running {
            reason: ClockRunningReason::ReadingStraddledBound,
            advisory_raised: true,
            ..
        })
    ) && matches!(
        evaluate_holding_clock_status(&env_straddle_25, bay1, intake_at, clock_25h, 24, None),
        Ok(HoldingClockStatus::Breached {
            reason: ClockRunningReason::ReadingStraddledBound,
            opens_discrepancy: DiscrepancyKind::ClockBreach,
            ..
        })
    );
    let env_no_reading = Environment::Refrigerated {
        compartment_id: bay1,
        setpoint_f: ExactRational::from_int(36),
        trace: SensorTrace::new("probe-wp13-1", bay1, true, None, None, MICROS_PER_HOUR),
    };
    let kat_setpoint_without_reading_fail_closed = matches!(
        evaluate_holding_clock_status(&env_no_reading, bay1, intake_at, clock_8h, 24, None),
        Ok(HoldingClockStatus::Running {
            reason: ClockRunningReason::SetpointWithoutReading,
            advisory_raised: true,
            ..
        })
    ) && matches!(
        evaluate_holding_clock_status(&env_no_reading, bay1, intake_at, clock_25h, 24, None),
        Ok(HoldingClockStatus::Breached {
            reason: ClockRunningReason::SetpointWithoutReading,
            ..
        })
    );

    // 4. Compose BD-008 AuthzEngine non-minting packet prep & clear-interlock check on unit1.
    let authz = match AuthzEngine::new(registry) {
        Ok(a) => a,
        Err(errs) => return catalog_refusal_json(526, &format!("AuthzEngine error: {errs:?}"), &[]),
    };
    let sim_world = sim_world_ref(world_id);
    let mut authz_sink = VecAuthzTraceSink::new();
    let packet_draft = match authz.prepare_act_packet(
        &ActPacketRequest {
            world: sim_world.clone(),
            act_id: "DispositionReleased".to_owned(),
            jurisdiction: "US-TX".to_owned(),
            stage: Some("retort".to_owned()),
            subject: SubjectId::Unit(u1_id),
            evidence_digests: vec![pre_anchor_digest],
        },
        &mut authz_sink,
    ) {
        Ok(d) => d,
        Err(e) => return catalog_refusal_json(e.code(), &e.to_string(), &[]),
    };
    let interlock_clear_ok = authz
        .check_objection_interlock(
            &ObjectionCheckInput {
                world: &sim_world,
                act_id: "DispositionReleased",
                jurisdiction: "US-TX",
                stage: Some("retort"),
                subject: SubjectId::Unit(u1_id),
                objection_open: false,
                resolution_verified_performed: true,
                resolver_recognized: true,
            },
            &mut authz_sink,
        )
        .is_ok();

    // 5. Compose BD-050 BilateralCustodyLedger directly from BD-049's replayed units, execute
    //    a signed two-leg Give -> Receive transfer, persist the Give/Receive/Link events back onto
    //    the real on-disk wp13/ledger, verify S0/S1/S2 and KA-DC-8 conservation.
    let mut custody_sink = VecCustodyTraceSink::new();
    let mut bilateral = BilateralCustodyLedger::new();
    let site = SiteId::mint(WP13_SITE_ID);
    let giver = sim_role("licensed_director");
    let receiver = sim_role("crematory_operator");
    let loc1 = CustodyLocation {
        site,
        bay: ResourceId::mint(1),
        refrigerated: true,
    };
    let loc2 = CustodyLocation {
        site,
        bay: ResourceId::mint(2),
        refrigerated: true,
    };

    for (u_proj, loc) in [(u1_proj, loc1), (u2_proj, loc2)] {
        if !matches!(
            &u_proj.custody,
            CustodyState::InCustody { holder, location, .. } if holder == &giver && *location == loc
        ) {
            return catalog_refusal_json(235, "reopened unit disagrees with intake custody", &[]);
        }
        if let Err(err) = bilateral.intake_unit(
            u_proj.unit,
            u_proj.decedent,
            u_proj.provider_case,
            u_proj.form,
            u_proj.tag,
            giver.clone(),
            loc,
            intake_at,
            &mut custody_sink,
        ) {
            return custody_refusal_json(&err, &[]);
        }
    }

    let give_at = DcInstant::from_micros(intake_at.as_micros() + MICROS_PER_HOUR);
    let recv_at = DcInstant::from_micros(give_at.as_micros() + MICROS_PER_HOUR);
    let countersign_by = DcInstant::from_micros(give_at.as_micros() + 3 * MICROS_PER_HOUR);
    let occ1 = OccurrenceId::mint(13_701);

    let signed_give = |deadline| {
        GiveLegEvidence::new_signed(
            u1_id,
            occ1,
            giver.clone(),
            receiver.clone(),
            u1_proj.tag,
            loc1,
            give_at,
            deadline,
        )
    };
    let before_give = bilateral.clone();
    let zero_window = match bilateral.record_give_leg(signed_give(give_at), &mut custody_sink) {
        Err(err) if (err.code(), err.exit_code()) == (126, 3) && bilateral == before_give => err,
        Err(err) => return custody_refusal_json(&err, &[]),
        Ok(()) => return unexpected_refusal(126, "signed Give had no time to countersign"),
    };
    let give1 = signed_give(countersign_by);
    let signed_receive = |at| {
        ReceiveLegEvidence::new_signed(
            u1_id,
            occ1,
            giver.clone(),
            receiver.clone(),
            u1_proj.tag,
            loc2,
            at,
            give1.leg_digest,
        )
    };

    if let Err(err) = bilateral.record_give_leg(give1.clone(), &mut custody_sink) {
        return custody_refusal_json(&err, &[]);
    }
    let open_leg_holder_is_giver = bilateral
        .units
        .get(&u1_id)
        .and_then(|u| u.accountable_holder())
        == Some(&giver)
        && bilateral.signed_receipt(give1.leg_digest).is_none();
    let open_receipt = match bilateral.audit_conservation(site, None, &mut custody_sink) {
        Ok(r) => r,
        Err(fault) => return catalog_refusal_json(fault.refusal_code, &fault.to_string(), &[]),
    };

    // A correctly chained Receive can still predate the open Give. Retry on
    // the very same ledger so a refusal that consumes the Give fails here.
    let early_at = DcInstant::from_micros(give_at.as_micros() - 1);
    let early_signed = signed_receive(early_at);
    let early_signed_error =
        match bilateral.record_receive_leg(early_signed.clone(), &mut custody_sink) {
            Err(err) if (err.code(), err.exit_code()) == (126, 3) => err,
            Err(err) => return custody_refusal_json(&err, &[]),
            Ok(()) => return unexpected_refusal(126, "signed ledger accepted a backdated Receive"),
        };
    let recv1 = signed_receive(recv_at);
    if bilateral.signed_receipt(give1.leg_digest).is_some() {
        return unexpected_refusal(126, "backdated Receive left a signed receipt");
    }
    if let Err(err) = bilateral.record_receive_leg(recv1.clone(), &mut custody_sink) {
        return custody_refusal_json(&err, &[]);
    }
    let transfer_completed = bilateral.signed_receipt(give1.leg_digest) == Some(recv1.leg_digest)
        && matches!(
            bilateral.units.get(&u1_id).map(|u| &u.state),
            Some(BilateralCustodyState::InCustody { holder, location })
                if holder == &receiver && *location == loc2
        );
    let after_receipt = match bilateral.audit_conservation(site, None, &mut custody_sink) {
        Ok(r) => r,
        Err(fault) => return catalog_refusal_json(fault.refusal_code, &fault.to_string(), &[]),
    };

    // KA-DC-8 non-zero residual checks (-1, +1, +2) MUST all yield StudyFault (margin == 0).
    let mut ka_dc_8_faults_caught = 0u64;
    for expected_override in [1usize, 3usize, 4usize] {
        if let Err(fault) =
            bilateral.audit_conservation(site, Some(expected_override), &mut custody_sink)
            && fault.fault_id == "KA-DC-8"
            && fault.law == "F-DC-1"
            && fault.refusal_code == 120
            && fault.residual != 0
        {
            ka_dc_8_faults_caught += 1;
        }
    }

    // Persist the two-leg custody transition + case link back onto the real on-disk wp13/ledger!
    let transfer_events = |receive: &ReceiveLegEvidence| {
        [
            RegisterPayload::Custody(CustodyEvent::RecordGiveLeg {
                leg_id: CustodyLegId::mint(FIRST_GIVE),
                occurrence: occ1,
                unit: u1_id,
                from_holder: giver.clone(),
                to_holder: receiver.clone(),
                tag: u1_proj.tag,
                from_location: loc1,
                countersign_by,
                at: give_at,
            }),
            RegisterPayload::Custody(CustodyEvent::RecordReceiveLeg {
                leg_id: CustodyLegId::mint(FIRST_RECEIVE),
                occurrence: occ1,
                unit: u1_id,
                receiver_holder: receiver.clone(),
                tag: u1_proj.tag,
                to_location: loc2,
                at: receive.signed_at,
            }),
            RegisterPayload::Case(CaseEvent::LinkTransferReceipt {
                provider_case: u1_proj.provider_case,
                transfer_id: TransferId::mint(13_901),
                receipt_digest: receive.leg_digest,
                linked_at: receive.signed_at,
            }),
        ]
    };
    let transfer_op = OperationId::from_seed_and_step(seed, 50);
    // The proposed batch includes a case receipt. No cell, including the
    // operation journal, may advance on the failed attempt.
    let early_register_error = match engine.commit_batch(
        &mut store,
        transfer_op,
        &transfer_events(&early_signed),
        sim_record_time(recv_at.as_micros()),
        &mut lsink,
    ) {
        Err(err) if (err.code(), err.exit_code()) == (126, 3) => err,
        Err(err) => return register_ledger_error_json(&err, &[]),
        Ok(_) => return unexpected_refusal(126, "register accepted a backdated Receive"),
    };
    let early_anchor_unchanged = match engine.snapshot_anchor(&mut store, &mut lsink) {
        Ok(anchor) => anchor == pre_anchor,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    if !early_anchor_unchanged {
        return catalog_refusal_json(526, "refused handoff advanced the ledger", &[]);
    }
    if let Err(err) = engine.commit_batch(
        &mut store,
        transfer_op,
        &transfer_events(&recv1),
        sim_record_time(recv_at.as_micros()),
        &mut lsink,
    ) {
        return register_ledger_error_json(&err, &[]);
    }
    let post_heads = match engine.verify_all_cells(&mut store, &mut lsink) {
        Ok(h) => h,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let post_anchor = match engine.snapshot_anchor(&mut store, &mut lsink) {
        Ok(a) => a,
        Err(err) => return ledger_refusal_json(&err, &[]),
    };
    let (_, post_view) = match engine.verify_bit_identical_replay(&mut store, &post_anchor, &mut lsink)
    {
        Ok(pair) => pair,
        Err(err) => return register_ledger_error_json(&err, &[]),
    };
    let case_links_count = post_view
        .state
        .cases
        .get(&u1_proj.provider_case)
        .map_or(0, |c| c.linked_transfers.len());
    let receive_replayed = matches!(
        post_view.state.units.get(&u1_id).map(|u| &u.custody),
        Some(CustodyState::InCustody { holder, location, .. })
            if holder == &receiver && *location == loc2
    ) && post_view
        .state
        .cases
        .get(&u1_proj.provider_case)
        .is_some_and(|case| {
            case.linked_transfers.as_slice() == [(TransferId::mint(13_901), recv1.leg_digest)]
        });
    let Some(handoff) = witnessed_handoff(&post_view.state, &give1, &recv1) else {
        return catalog_refusal_json(526, "BD-050 replay lost the two distinct legs", &[]);
    };
    if !receive_replayed {
        return catalog_refusal_json(526, "retry failed custody and case receipt replay", &[]);
    }
    let successor = match check_successor_chronology(
        world_dir,
        seed,
        &intake,
        &transfer_events(&recv1),
        &give1,
        &recv1,
    ) {
        Ok(trial) => trial,
        Err(err) => return catalog_refusal_json(526, &err.to_string(), &[]),
    };
    let register_source = match fs::read(repo_root.join("crates/fdcare-world/src/registers.rs")) {
        Ok(source) => Digest32::blake3(&source),
        Err(err) => return catalog_refusal_json(248, &err.to_string(), &[]),
    };
    let custody_source = match fs::read(repo_root.join("crates/fdcare-world/src/custody.rs")) {
        Ok(source) => Digest32::blake3(&source),
        Err(err) => return catalog_refusal_json(248, &err.to_string(), &[]),
    };

    // 6. S0/S1/S2 §15.2 fixture vs. count-only control.
    let [(c0, v0), (c1, v1), (c2, v2)] = evaluate_s0_s1_s2_fixture(&mut custody_sink);
    let s0_s1_s2_verified = c0.schedule_id == CounterexampleScheduleId::S0Clean
        && c1.schedule_id == CounterexampleScheduleId::S1Ambient30hBreach
        && c2.schedule_id == CounterexampleScheduleId::S2TokenSwap
        && c0.passed
        && c1.passed
        && c2.passed
        && c0.daily_tuples.as_slice() == S0_S1_S2_SHARED_DAILY_TUPLES.as_slice()
        && c1.daily_tuples.as_slice() == S0_S1_S2_SHARED_DAILY_TUPLES.as_slice()
        && c2.daily_tuples.as_slice() == S0_S1_S2_SHARED_DAILY_TUPLES.as_slice()
        && v0.passed
        && v0.ex1_body_hours == 0
        && !v1.passed
        && v1.ex1_body_hours == 30
        && v1.refusal_codes.contains(&122)
        && !v2.passed
        && v2.refusal_codes.contains(&121);

    let post_case_head_seq = post_heads
        .get(&RegisterCellKind::Case)
        .and_then(|h| h.as_ref())
        .map_or(0, |h| h.seq);
    let post_cust_head_seq = post_heads
        .get(&RegisterCellKind::Custody)
        .and_then(|h| h.as_ref())
        .map_or(0, |h| h.seq);
    let post_anchor_hex = post_view.anchor_ref.as_digest().to_hex();

    // Write signed Give leg handoff artifact for the cross-component 342 tamper negative!
    let give_json = format!(
        "{{\
\"unit_id\":{},\
\"occurrence_id\":{},\
\"from_role\":\"{}\",\
\"to_role\":\"{}\",\
\"tag_hex\":\"{}\",\
\"from_site_id\":{},\
\"from_bay_id\":{},\
\"from_refrigerated\":{},\
\"signed_at_micros\":{},\
\"countersign_by_micros\":{},\
\"give_leg_digest\":\"{}\",\
\"recv_at_micros\":{},\
\"recv_bay_id\":{},\
\"recv_leg_digest\":\"{}\"\
}}\n",
        give1.unit.as_u64(),
        give1.occurrence.as_u64(),
        give1.from_role.as_str(),
        give1.to_role.as_str(),
        give1.tag.as_digest().to_hex(),
        give1.from_location.site.as_u64(),
        give1.from_location.bay.as_u64(),
        give1.from_location.refrigerated,
        give1.signed_at.as_micros(),
        give1.countersign_by.as_micros(),
        give1.leg_digest.to_hex(),
        recv1.signed_at.as_micros(),
        recv1.to_location.bay.as_u64(),
        recv1.leg_digest.to_hex(),
    );

    let payload = format!(
        "{{\
\"ok\":true,\
\"bead\":\"BD-050\",\
\"gate\":\"GATE-CUSTODY-00\",\
\"world_id\":\"{}\",\
\"seed\":{},\
\"custody_harm_margin\":{},\
\"matches_bd049_anchor\":true,\
\"gate_custody_00_clauses\":{},\
\"no_actrecord_ctor_clause\":{},\
\"reserved_acts_audited\":{},\
\"gate_record_passed\":{},\
\"edition_id\":\"{}\",\
\"legal_clock_discharged\":{},\
\"wait_clock_satisfied_50h\":{},\
\"kat_3c_discharged\":{},\
\"kat_4_4c_straddle_fail_closed\":{},\
\"kat_setpoint_without_reading_fail_closed\":{},\
\"act_packet_digest\":\"{}\",\
\"interlock_clear_ok\":{},\
\"open_leg_holder_is_giver\":{},\
\"open_leg_residual\":{},\
\"early_signed_code\":{},\
\"early_signed_exit\":{},\
\"early_register_code\":{},\
\"early_register_exit\":{},\
\"early_anchor_unchanged\":{},\
\"zero_window_signed_code\":{},\
\"zero_window_signed_exit\":{},\
\"zero_window_register_code\":{},\
\"zero_window_register_exit\":{},\
\"same_leg_code\":{},\
\"same_leg_exit\":{},\
\"reused_leg_code\":{},\
\"handoff_retries\":{},\
\"give_leg_id\":{},\
\"receive_leg_id\":{},\
\"role\":\"xtask\",\
\"register_source_blake3\":\"{}\",\
\"custody_source_blake3\":\"{}\",\
\"successor_give_code\":{},\
\"successor_give_exit\":{},\
\"successor_move_code\":{},\
\"successor_move_exit\":{},\
\"successor_reopened_prefixes\":{},\
\"successor_digest_v3\":\"{}\",\
\"observed_tag_code\":{},\
\"observed_tag_exit\":{},\
\"reused_confirmation_code\":{},\
\"reused_confirmation_exit\":{},\
\"observed_tag_held_bays\":{},\
\"observed_tag_released_bays\":{},\
\"observed_tag_held_anchor\":\"{}\",\
\"observed_tag_released_anchor\":\"{}\",\
\"receive_replayed\":{},\
\"transfer_completed\":{},\
\"after_transfer_residual\":{},\
\"ka_dc_8_faults_caught\":{},\
\"s0_s1_s2_verified\":{},\
\"case_links_count\":{},\
\"post_case_head_seq\":{},\
\"post_cust_head_seq\":{},\
\"post_anchor_digest\":\"{}\",\
\"post_projection_digest\":\"{}\",\
\"post_projection_digest_v2\":\"{}\",\
\"post_projection_digest_v3\":\"{}\",\
\"give_leg_digest\":\"{}\",\
\"recv_leg_digest\":\"{}\"\
}}\n",
        json_escape(world_id),
        seed,
        CUSTODY_HARM_MARGIN,
        clause_count,
        no_actrecord_ctor_clause,
        checked_reserved_rows,
        gate_record_passed,
        persisted_edition.as_str(),
        legal_clock_discharged,
        wait_clock_satisfied_50h,
        kat_3c_discharged,
        kat_4_4c_straddle_fail_closed,
        kat_setpoint_without_reading_fail_closed,
        packet_draft.packet_digest.to_hex(),
        interlock_clear_ok,
        open_leg_holder_is_giver,
        open_receipt.residual,
        early_signed_error.code(),
        early_signed_error.exit_code(),
        early_register_error.code(),
        early_register_error.exit_code(),
        early_anchor_unchanged,
        zero_window.code(),
        zero_window.exit_code(),
        successor.zero_window.code(),
        successor.zero_window.exit_code(),
        successor.same_leg.code(),
        successor.same_leg.exit_code(),
        successor.reused_leg.code(),
        successor.retries,
        handoff.give().as_u64(),
        handoff.receive().as_u64(),
        register_source.to_hex(),
        custody_source.to_hex(),
        successor.give.code(),
        successor.give.exit_code(),
        successor.storage.code(),
        successor.storage.exit_code(),
        successor.prefixes,
        successor.digest.to_hex(),
        successor.tag.refused.code(),
        successor.tag.refused.exit_code(),
        successor.tag.reused_confirmation.code(),
        successor.tag.reused_confirmation.exit_code(),
        successor.tag.prior_bays,
        successor.tag.final_bays,
        successor.tag.held_anchor.to_hex(),
        successor.tag.released_anchor.to_hex(),
        receive_replayed,
        transfer_completed,
        after_receipt.residual,
        ka_dc_8_faults_caught,
        s0_s1_s2_verified,
        case_links_count,
        post_case_head_seq,
        post_cust_head_seq,
        post_anchor_hex,
        post_view.state.state_digest().to_hex(),
        post_view.state.state_digest_v2().to_hex(),
        post_view.state.state_digest_v3().to_hex(),
        give1.leg_digest.to_hex(),
        recv1.leg_digest.to_hex(),
    );

    if let Err(detail) = write_sandbox_file(&give_full, give_json.as_bytes()) {
        return catalog_refusal_json(248, &detail, &[]);
    }
    if !omit_output && let Err(detail) = write_sandbox_file(&out_full, payload.as_bytes()) {
        return catalog_refusal_json(248, &detail, &[]);
    }

    (0, payload, String::new())
}

// ============================================================================
// Cross-Component Negatives (342, 114, 109, 108, 332)
// ============================================================================

/// Decode the two original witnesses. Recomputing their digests here would
/// silently accept a changed handoff as the control for the tamper trial.
fn read_transfer(doc: &JsonValue) -> Option<(GiveLegEvidence, ReceiveLegEvidence)> {
    let digest = |key| Digest32::from_hex(json_str(doc, key)?).ok();
    let site = SiteId::mint(json_u64(doc, "from_site_id")?);
    let give = GiveLegEvidence {
        unit: RemainsUnitId::mint(json_u64(doc, "unit_id")?),
        occurrence: OccurrenceId::mint(json_u64(doc, "occurrence_id")?),
        from_role: RoleId::mint(json_str(doc, "from_role")?).ok()?,
        to_role: RoleId::mint(json_str(doc, "to_role")?).ok()?,
        tag: TagDigest::from_digest(digest("tag_hex")?),
        from_location: CustodyLocation {
            site,
            bay: ResourceId::mint(json_u64(doc, "from_bay_id")?),
            refrigerated: json_bool(doc, "from_refrigerated")?,
        },
        signed_at: DcInstant::from_micros(json_i64(doc, "signed_at_micros")?),
        countersign_by: DcInstant::from_micros(json_i64(doc, "countersign_by_micros")?),
        leg_digest: digest("give_leg_digest")?,
    };
    let receive = ReceiveLegEvidence {
        unit: give.unit,
        occurrence: give.occurrence,
        from_role: give.from_role.clone(),
        to_role: give.to_role.clone(),
        tag: give.tag,
        to_location: CustodyLocation {
            site,
            bay: ResourceId::mint(json_u64(doc, "recv_bay_id")?),
            refrigerated: true,
        },
        signed_at: DcInstant::from_micros(json_i64(doc, "recv_at_micros")?),
        give_leg_digest: give.leg_digest,
        leg_digest: digest("recv_leg_digest")?,
    };
    Some((give, receive))
}

/// Cross-component negative 1: tampered Give (11 fields) & Receive (11 fields) legs loaded from
/// `wp13/give-leg-signed.json` attempted against the live persisted BD-049/BD-050 case & custody
/// view -> refuses `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, exit `6`) and proves the
/// persisted on-disk `CELL-CASE` / `CELL-CUST` view stays completely uncontaminated.
fn step_neg_tampered_give_342(
    args: &[String],
    world_dir: &Path,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let cust_rel =
        parse_flag(args, "--custody").unwrap_or_else(|| "wp13/bd050-custody.json".to_owned());
    let give_rel = parse_flag(args, "--give-leg")
        .unwrap_or_else(|| "wp13/give-leg-signed.json".to_owned());

    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    // The terminal-omission rehearsal deliberately withholds this file. When
    // present it must be readable and agree with both reopened digests.
    let cust_doc = match resolve_sandbox_rel(world_dir, &cust_rel) {
        Ok(path) if path.try_exists().is_ok_and(|exists| !exists) => None,
        Ok(_) => match load_handoff_json(world_dir, &cust_rel, "BD-050 custody") {
            Ok(doc) => Some(doc),
            Err(resp) => return resp,
        },
        Err(detail) => return catalog_refusal_json(248, &detail, &[]),
    };
    let give_doc = match load_handoff_json(world_dir, &give_rel, "BD-050 give leg") {
        Ok(v) => v,
        Err(resp) => return resp,
    };

    let (proj_before, case_head_before, cust_head_before) =
        match reopen_persisted_projection(world_dir, &reg_doc, seed) {
            Ok(v) => v,
            Err(resp) => return resp,
        };
    let Some((give, recv)) = read_transfer(&give_doc) else {
        return catalog_refusal_json(248, "incomplete or invalid BD-050 leg evidence", &[]);
    };
    if let Some(doc) = cust_doc {
        let legacy = proj_before.state_digest().to_hex();
        let v2 = proj_before.state_digest_v2().to_hex();
        if json_str(&doc, "post_projection_digest") != Some(legacy.as_str())
            || json_str(&doc, "post_projection_digest_v2") != Some(v2.as_str())
            || json_str(&doc, "post_projection_digest_v3") != Some(proj_before.state_digest_v3().to_hex().as_str())
            || json_str(&doc, "give_leg_digest") != Some(give.leg_digest.to_hex().as_str())
            || json_str(&doc, "recv_leg_digest") != Some(recv.leg_digest.to_hex().as_str())
            || json_u64(&doc, "give_leg_id") != Some(FIRST_GIVE)
            || json_u64(&doc, "receive_leg_id") != Some(FIRST_RECEIVE)
        {
            return catalog_refusal_json(235, "BD-050 post-transfer projection mismatch", &[]);
        }
    }

    let intake = match verified_intake(&reg_doc, &proj_before) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    let u1_proj = intake.first;
    let u1 = u1_proj.unit;
    let u2 = intake.second.unit;
    let linked = proj_before
        .cases
        .get(&u1_proj.provider_case)
        .is_some_and(|case| {
            case.linked_transfers.as_slice() == [(TransferId::mint(13_901), recv.leg_digest)]
        });
    if !linked
        || witnessed_handoff(&proj_before, &give, &recv).is_none()
        || give.unit != u1
        || give.tag != u1_proj.tag
        || give.signed_at < u1_proj.origin_at
        || BilateralLegPair::pair(give.clone(), recv.clone()).is_err()
    {
        return catalog_refusal_json(235, "BD-050 leg evidence disagrees with replay", &[]);
    }
    let stranger = sim_role("unassigned_driver");
    let countersign_by = give.countersign_by;
    let recv_at = recv.signed_at;
    let mut sink = VecCustodyTraceSink::new();
    let mut bilateral = BilateralCustodyLedger::new();
    if let Err(err) = bilateral.intake_unit(
        u1_proj.unit,
        u1_proj.decedent,
        u1_proj.provider_case,
        u1_proj.form,
        u1_proj.tag,
        give.from_role.clone(),
        give.from_location,
        u1_proj.origin_at,
        &mut sink,
    ) {
        return custody_refusal_json(&err, &[]);
    }

    // Tamper ALL 11 mutable Give fields while keeping prior leg_digest unchanged.
    let tampered_gives: [GiveLegEvidence; 11] = [
        { let mut g = give.clone(); g.unit = u2; g },
        { let mut g = give.clone(); g.occurrence = OccurrenceId::mint(99_991); g },
        { let mut g = give.clone(); g.from_role = stranger.clone(); g },
        { let mut g = give.clone(); g.to_role = stranger.clone(); g },
        { let mut g = give.clone(); g.tag = sim_tag_digest(seed, 88); g },
        { let mut g = give.clone(); g.from_location.site = SiteId::mint(88); g },
        { let mut g = give.clone(); g.from_location.bay = ResourceId::mint(88); g },
        { let mut g = give.clone(); g.from_location.refrigerated = !g.from_location.refrigerated; g },
        { let mut g = give.clone(); g.signed_at = recv_at; g },
        { let mut g = give.clone(); g.countersign_by = DcInstant::from_micros(countersign_by.as_micros() + MICROS_PER_HOUR); g },
        { let mut g = give.clone(); g.leg_digest = Digest32::blake3(b"tampered-give-wp13"); g },
    ];
    let mut give_refused_342 = 0u64;
    let mut first_err_detail = String::new();
    for tg in &tampered_gives {
        if let Err(err) = bilateral.record_give_leg(tg.clone(), &mut sink)
            && err.code() == 342
            && err.exit_code() == 6
            && matches!(BilateralLegPair::pair(tg.clone(), recv.clone()), Err(e) if e.code() == 342)
        {
            if first_err_detail.is_empty() {
                first_err_detail = err.to_string();
            }
            give_refused_342 += 1;
        }
    }

    // Open the untampered Give leg and tamper ALL 11 mutable Receive fields.
    if let Err(err) = bilateral.record_give_leg(give.clone(), &mut sink) {
        return custody_refusal_json(&err, &[]);
    }
    let tampered_recvs: [ReceiveLegEvidence; 11] = [
        { let mut r = recv.clone(); r.unit = u2; r },
        { let mut r = recv.clone(); r.occurrence = OccurrenceId::mint(99_992); r },
        { let mut r = recv.clone(); r.from_role = stranger.clone(); r },
        { let mut r = recv.clone(); r.to_role = stranger; r },
        { let mut r = recv.clone(); r.tag = sim_tag_digest(seed, 88); r },
        { let mut r = recv.clone(); r.to_location.site = SiteId::mint(88); r },
        { let mut r = recv.clone(); r.to_location.bay = ResourceId::mint(88); r },
        { let mut r = recv.clone(); r.to_location.refrigerated = !r.to_location.refrigerated; r },
        { let mut r = recv.clone(); r.signed_at = countersign_by; r },
        { let mut r = recv.clone(); r.give_leg_digest = Digest32::blake3(b"wrong-give-wp13"); r },
        { let mut r = recv.clone(); r.leg_digest = Digest32::blake3(b"tampered-recv-wp13"); r },
    ];
    let mut recv_refused_342 = 0u64;
    for tr in &tampered_recvs {
        if let Err(err) = bilateral.record_receive_leg(tr.clone(), &mut sink)
            && err.code() == 342
            && err.exit_code() == 6
            && matches!(BilateralLegPair::pair(give.clone(), tr.clone()), Err(e) if e.code() == 342)
        {
            recv_refused_342 += 1;
        }
    }

    // Re-open the persisted on-disk ledger and verify the case view & heads are untouched!
    let (proj_after, case_head_after, cust_head_after) =
        match reopen_persisted_projection(world_dir, &reg_doc, seed) {
            Ok(v) => v,
            Err(resp) => return resp,
        };
    let case_view_uncontaminated = proj_after.state_digest() == proj_before.state_digest()
        && proj_after == proj_before
        && case_head_after == case_head_before
        && cust_head_after == cust_head_before
        && matches!(
            bilateral.units.get(&u1).map(|u| &u.state),
            Some(BilateralCustodyState::InTransfer { .. })
        );

    if give_refused_342 != 11 || recv_refused_342 != 11 || !case_view_uncontaminated {
        return (
            8,
            format!(
                "{{\"ok\":false,\"detail\":\"expected 11/11 give & 11/11 recv 342 refusals with uncontaminated case view, got {give_refused_342}/{recv_refused_342}/{case_view_uncontaminated}\"}}\n"
            ),
            "tampered give-leg negative failed\n".to_owned(),
        );
    }

    let retry_matches = bilateral.record_receive_leg(recv, &mut sink).is_ok()
        && matches!(
            (bilateral.units.get(&u1).map(|u| &u.state), &u1_proj.custody),
            (
                Some(BilateralCustodyState::InCustody { holder, location }),
                CustodyState::InCustody { holder: recorded, location: bay, .. }
            ) if holder == recorded && location == bay
        );
    if !retry_matches {
        return unexpected_refusal(
            342,
            "original Receive leg did not restore the recorded custody",
        );
    }
    catalog_refusal_json(
        342,
        &first_err_detail,
        &[
            ("retry_matches_replay", JsonFieldVal::Bool(retry_matches)),
            ("give_fields_refused_342", JsonFieldVal::U64(give_refused_342)),
            ("recv_fields_refused_342", JsonFieldVal::U64(recv_refused_342)),
            (
                "case_view_uncontaminated",
                JsonFieldVal::Bool(case_view_uncontaminated),
            ),
            ("custody_harm_margin", JsonFieldVal::U64(CUSTODY_HARM_MARGIN)),
        ],
    )
}

/// Cross-component negative 2: clock read across editions — evaluates a `BD-026` `LegalClock`
/// bound to a superseded 2025 edition against the persisted 2026 case/contract `EditionId`
/// (`FDCARE-REF-114` `EditionStale`, exit `6`) AND verifies an unread edition degrades fail-closed
/// to `ClockOutcome::Indeterminate(MissingEditionSemantics)`.
fn step_neg_clock_edition_114(
    args: &[String],
    world_dir: &Path,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let cust_rel =
        parse_flag(args, "--custody").unwrap_or_else(|| "wp13/bd050-custody.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let _cust_doc = load_handoff_json(world_dir, &cust_rel, "BD-050 custody").ok();
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let intake = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    let persisted_edition = intake.contract.edition.clone();
    let intake_at = intake.first.origin_at;
    let eval_at = DcInstant::from_micros(intake_at.as_micros() + 8 * MICROS_PER_HOUR);

    // 1. Unread edition degrades fail-closed to Indeterminate(MissingEditionSemantics).
    let unread_edition = EditionId::mint(WP13_UNREAD_EDITION).expect("unread edition id");
    let unread_clock = LegalClock::tx_holding_limit_24h_unread_default(
        unread_edition,
        Duration::from_hours(4).expect("4h gap"),
    )
    .expect("unread tx holding clock");
    let unread_eval = unread_clock
        .evaluate(&ClockEvidence::point(intake_at, eval_at))
        .expect("unread clock eval");
    let unread_fail_closed = matches!(
        unread_eval.outcome,
        ClockOutcome::Indeterminate(IndeterminateReason::MissingEditionSemantics)
    );

    // 2. Stale/superseded clock edition disagrees with the persisted case/contract EditionId -> 114.
    let stale_edition = EditionId::mint(WP13_STALE_EDITION).expect("stale edition id");
    let stale_clock = LegalClock::tx_cremation_wait_48h(stale_edition.clone()).expect("stale clock");
    let cross_edition_mismatch = stale_clock.edition != persisted_edition;

    if !unread_fail_closed || !cross_edition_mismatch {
        return (
            8,
            "{\"ok\":false,\"detail\":\"cross-edition clock check did not trip\"}\n".to_owned(),
            "cross-edition clock check failed\n".to_owned(),
        );
    }

    catalog_refusal_json(
        114,
        &format!(
            "clock edition '{}' disagrees with persisted case/contract in-force edition '{}' at {}",
            stale_clock.edition.as_str(),
            persisted_edition.as_str(),
            eval_at
        ),
        &[
            (
                "persisted_edition",
                JsonFieldVal::Str(persisted_edition.as_str().to_owned()),
            ),
            (
                "attempted_clock_edition",
                JsonFieldVal::Str(stale_clock.edition.as_str().to_owned()),
            ),
            ("cross_edition_mismatch", JsonFieldVal::Bool(true)),
            ("unread_edition_indeterminate", JsonFieldVal::Bool(unread_fail_closed)),
        ],
    )
}

/// Cross-component negative 3: `BD-026` `LegalClock::evaluate` with a cross-edition holiday
/// calendar (`us-fl-2025` supplied to a `us-tx-2026` business-day legal clock) -> refuses
/// `FDCARE-REF-109` (`CalendarMismatch`, exit `3`).
fn step_neg_clock_calendar_109(
    args: &[String],
    world_dir: &Path,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let cust_rel =
        parse_flag(args, "--custody").unwrap_or_else(|| "wp13/bd050-custody.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let _cust_doc = load_handoff_json(world_dir, &cust_rel, "BD-050 custody").ok();
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let intake = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    let contract_proj = intake.contract;
    let intake_at = intake.first.origin_at;
    let tx_zone = ZoneRef::new("America/Chicago").expect("tx zone");
    let tx_cal_id = HolidayCalendarId::mint(WP13_TX_HOLIDAY_CAL).expect("tx cal");
    let other_cal_id = HolidayCalendarId::mint(WP13_OTHER_EDITION_HOLIDAY_CAL).expect("other cal");

    let clock = LegalClock::new(
        ClockRule::CivilDeadline {
            anchor: CivilAnchor::Event(EventKind::CustodyAccepted),
            days: 5,
            count: LegalDayCount::Business {
                holidays: tx_cal_id,
            },
        },
        contract_proj.edition.clone(),
        tx_zone,
        None,
    );
    let mut ev = ClockEvidence::point(
        intake_at,
        DcInstant::from_micros(intake_at.as_micros() + 24 * MICROS_PER_HOUR),
    );
    ev.holiday_calendar = Some(HolidayCalendar::new(other_cal_id, BTreeSet::new()));

    match clock.evaluate(&ev) {
        Err(err) if err.code() == 109 => catalog_refusal_json(
            109,
            &err.to_string(),
            &[
                ("expected_calendar", JsonFieldVal::Str(WP13_TX_HOLIDAY_CAL.to_owned())),
                (
                    "supplied_calendar",
                    JsonFieldVal::Str(WP13_OTHER_EDITION_HOLIDAY_CAL.to_owned()),
                ),
            ],
        ),
        other => (
            8,
            format!("{{\"ok\":false,\"detail\":\"expected 109 CalendarMismatch, got {other:?}\"}}\n"),
            "expected 109 CalendarMismatch\n".to_owned(),
        ),
    }
}

/// Cross-component negative 4: `BD-026` `verify_as_of_decision_inputs` refuses lookahead across
/// temporal cuts on a persisted `CELL-CUST` record (`available > decision_time`) -> `FDCARE-REF-108`
/// (`AvailabilityLookahead`, exit `3`).
fn step_neg_clock_lookahead_108(
    args: &[String],
    world_dir: &Path,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (proj, _, head) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let intake_at = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake.first.origin_at,
        Err(resp) => return resp,
    };
    let decision_time = DcInstant::from_micros(intake_at.as_micros() + 2 * MICROS_PER_HOUR);
    let future_available = DcInstant::from_micros(decision_time.as_micros() + 4 * MICROS_PER_HOUR);
    let cell = head.cell.canonical_id();
    let rec_ref = match RecordRef::new(cell, head.seq, future_available, None) {
        Ok(record) => record,
        Err(err) => return unexpected_refusal(108, &err.to_string()),
    };
    let anchor_entry = AnchorEntry {
        cell_id: cell.to_owned(),
        seq: head.seq,
        digest: head.digest,
    };
    let anchor_cut = match AnchorCut::from_entries(&[anchor_entry]) {
        Ok(cut) => cut,
        Err(err) => return unexpected_refusal(108, &err.to_string()),
    };
    let future_record = StampedRecord {
        stamp: TemporalStamp {
            valid: Interval::point(intake_at),
            collected: Some(intake_at),
            available: future_available,
            recorded: rec_ref,
            vintage: None,
        },
        source: None,
        payload: "late_temp_trace",
    };

    let records = std::slice::from_ref(&future_record);
    let admitted = anchor_cut.contains_record(&future_record.stamp.recorded)
        && verify_as_of_decision_inputs(records, future_available, &anchor_cut).is_ok();
    if !admitted {
        return unexpected_refusal(108, "record unavailable at its exact availability instant");
    }
    match verify_as_of_decision_inputs(records, decision_time, &anchor_cut) {
        Err(err) if err.code() == 108 => catalog_refusal_json(
            108,
            &err.to_string(),
            &[
                ("cell", JsonFieldVal::Str(cell.to_owned())),
                ("cust_head_seq", JsonFieldVal::U64(head.seq)),
                ("available_at_cutoff", JsonFieldVal::Bool(admitted)),
            ],
        ),
        other => (
            8,
            format!("{{\"ok\":false,\"detail\":\"expected 108 AvailabilityLookahead, got {other:?}\"}}\n"),
            "expected 108 AvailabilityLookahead\n".to_owned(),
        ),
    }
}

/// Cross-component negative 5: interlock bypass attempt composing live `AuthzEngine` (D5
/// `G-OBJECTION` non-expiring interlock -> `332` exit `7`, missing `ResolutionVerified` -> `317`
/// exit `7`, unrecognized authority -> `118` exit `3`) with BD-050 `check_interlock_override`
/// (all 6 non-overridable custody interlocks `121`, `125`–`129` refused exit `3`).
fn step_neg_interlock_bypass_332(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let cust_rel =
        parse_flag(args, "--custody").unwrap_or_else(|| "wp13/bd050-custody.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let _cust_doc = load_handoff_json(world_dir, &cust_rel, "BD-050 custody").ok();
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u1_id = RemainsUnitId::mint(json_u64(&reg_doc, "unit1_id").unwrap_or(13_001));
    if !proj.units.contains_key(&u1_id) {
        return catalog_refusal_json(248, "persisted unit1 missing", &[]);
    }
    let registry = match load_reserved_registry(repo_root) {
        Ok(r) => r,
        Err(detail) => return catalog_refusal_json(526, &detail, &[]),
    };
    let authz = match AuthzEngine::new(registry) {
        Ok(a) => a,
        Err(errs) => return catalog_refusal_json(526, &format!("AuthzEngine error: {errs:?}"), &[]),
    };
    let sim_world = sim_world_ref(WP13_DEFAULT_WORLD_ID);
    let mut sink = VecAuthzTraceSink::new();

    // 1. D5 open right-to-control objection blocks DispositionReleased:retort -> 332 (exit 7).
    let err_332 = authz.check_objection_interlock(
        &ObjectionCheckInput {
            world: &sim_world,
            act_id: "DispositionReleased",
            jurisdiction: "US-TX",
            stage: Some("retort"),
            subject: SubjectId::Unit(u1_id),
            objection_open: true,
            resolution_verified_performed: false,
            resolver_recognized: false,
        },
        &mut sink,
    );
    // 2. Attempting ObjectionResolved without performed ResolutionVerified -> 317 (exit 7).
    let err_317 = authz.check_objection_interlock(
        &ObjectionCheckInput {
            world: &sim_world,
            act_id: "ObjectionResolved",
            jurisdiction: "US-TX",
            stage: None,
            subject: SubjectId::Unit(u1_id),
            objection_open: true,
            resolution_verified_performed: false,
            resolver_recognized: true,
        },
        &mut sink,
    );
    // 3. Attempting ObjectionResolved with unrecognized resolving authority -> 118 (exit 3).
    let err_118 = authz.check_objection_interlock(
        &ObjectionCheckInput {
            world: &sim_world,
            act_id: "ObjectionResolved",
            jurisdiction: "US-TX",
            stage: None,
            subject: SubjectId::Unit(u1_id),
            objection_open: true,
            resolution_verified_performed: true,
            resolver_recognized: false,
        },
        &mut sink,
    );
    // 4. Attempting to override all 6 non-overridable custody interlocks (121, 125..=129) -> exit 3.
    let mut non_overridable_refused = 0u64;
    for code in NON_OVERRIDABLE_CUSTODY_CODES {
        if let Err(err) = check_interlock_override(code)
            && err.code() == code
            && err.exit_code() == 3
        {
            non_overridable_refused += 1;
        }
    }

    let ok_317 = matches!(err_317, Err(e) if e.code() == 317 && e.exit_code() == 7);
    let ok_118 = matches!(err_118, Err(e) if e.code() == 118 && e.exit_code() == 3);
    match err_332 {
        Err(e) if e.code() == 332 && e.exit_code() == 7 && ok_317 && ok_118 && non_overridable_refused == 6 => {
            catalog_refusal_json(
                332,
                &e.to_string(),
                &[
                    ("g_objection_blocked_332", JsonFieldVal::Bool(true)),
                    ("missing_resolution_blocked_317", JsonFieldVal::Bool(ok_317)),
                    ("unrecognized_authority_blocked_118", JsonFieldVal::Bool(ok_118)),
                    (
                        "non_overridable_custody_refused",
                        JsonFieldVal::U64(non_overridable_refused),
                    ),
                ],
            )
        }
        other => (
            8,
            format!("{{\"ok\":false,\"detail\":\"interlock bypass check unexpected: {other:?}\"}}\n"),
            "interlock bypass check failed\n".to_owned(),
        ),
    }
}

// ============================================================================
// Per-Refusal Negatives for ALL BD-049 & BD-050 Refusal Codes
// ============================================================================

/// `120 CustodyConservation` (exit 3): duplicate `(OperatorId, TenantDecedentKey)` episode in
/// `CELL-CASE` AND `KA-DC-8` `StudyFault` on non-zero residual (`CUSTODY_HARM_MARGIN == 0`).
fn step_neg_refusal_120(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel =
        parse_flag(args, "--registers").unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let intake = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    // Only the second unit still has its original custody after the live
    // handoff. Omit the first unit from this count to exercise KA-DC-8.
    let mut csink = VecCustodyTraceSink::new();
    let (bilateral, _, location) = match signed_intake(intake.second, &mut csink) {
        Ok(setup) => setup,
        Err(detail) => return unexpected_refusal(120, &detail),
    };
    let site = location.site;
    let intake_at = intake.second.origin_at;
    let expected = proj.refrigerated_occupancy(site);
    if expected != 2 || !location.refrigerated {
        return unexpected_refusal(120, "expected both reopened units in refrigeration");
    }
    let fault = match bilateral.audit_conservation(site, Some(expected as usize), &mut csink) {
        Err(f)
            if f.fault_id == "KA-DC-8"
                && f.refusal_code == 120
                && f.residual == -1
                && f.observed_active == 1 =>
        {
            f
        }
        other => return unexpected_refusal(120, &format!("{other:?}")),
    };
    let dup_case = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case: ProviderCaseId::new(
            intake.first.provider_case.provider,
            CaseId::mint(99_120),
        ),
        site,
        decedent: intake.first.decedent,
        channel: CaseChannel::AtNeed,
        authorizing_role: sim_role("authorizing_agent"),
        opened_at: DcInstant::from_micros(intake_at.as_micros() + 5 * MICROS_PER_HOUR),
    });
    let original = proj.clone();
    match proj.apply_payload(&dup_case, &mut NoopRegisterTraceSink) {
        Err(err) if err.code() == 120 && proj == original => register_refusal_json(
            &err,
            &[
                ("ka_dc_8_study_fault", JsonFieldVal::Bool(true)),
                (
                    "custody_harm_margin",
                    JsonFieldVal::U64(CUSTODY_HARM_MARGIN),
                ),
                (
                    "intake_us",
                    JsonFieldVal::Str(intake_at.as_micros().to_string()),
                ),
                ("expected_active", JsonFieldVal::U64(u64::from(expected))),
                (
                    "observed_active",
                    JsonFieldVal::U64(fault.observed_active as u64),
                ),
            ],
        ),
        other => unexpected_refusal(120, &format!("{other:?}")),
    }
}

/// The first unit's authentic tag cannot complete a transfer of the second.
/// Recording a corrected receipt does not clear the disputed identity.
fn step_neg_refusal_121(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel =
        parse_flag(args, "--registers").unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let intake = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    let input = intake.second;
    let mut sink = VecCustodyTraceSink::new();
    let (mut book, giver, from) = match signed_intake(input, &mut sink) {
        Ok(setup) => setup,
        Err(detail) => return unexpected_refusal(121, &detail),
    };
    let Some(destination) = input.destination_digest else {
        return unexpected_refusal(121, "missing bound destination");
    };
    let receiver = sim_role("receiving_director");
    let t1 = DcInstant::from_micros(input.origin_at.as_micros() + MICROS_PER_HOUR);
    let t2 = DcInstant::from_micros(t1.as_micros() + MICROS_PER_HOUR);
    let deadline = DcInstant::from_micros(t1.as_micros() + 3 * MICROS_PER_HOUR);
    let occ = OccurrenceId::mint(13_121);
    let give = GiveLegEvidence::new_signed(
        input.unit,
        occ,
        giver.clone(),
        receiver.clone(),
        input.tag,
        from,
        t1,
        deadline,
    );
    let digest = give.leg_digest;
    let to = CustodyLocation {
        bay: ResourceId::mint(1),
        ..from
    };
    let receive = |tag| {
        ReceiveLegEvidence::new_signed(
            input.unit,
            occ,
            giver.clone(),
            receiver.clone(),
            tag,
            to,
            t2,
            digest,
        )
    };
    let swapped = receive(intake.first.tag);
    if !matches!(BilateralLegPair::pair(give.clone(), swapped.clone()), Err(e) if e.code() == 121) {
        return unexpected_refusal(121, "pairing did not reject the other unit's tag");
    }
    if let Err(error) = book.record_give_leg(give, &mut sink) {
        return unexpected_refusal(121, &error.to_string());
    }
    let refusal = match book.record_receive_leg(swapped, &mut sink) {
        Err(error) if (error.code(), error.exit_code()) == (121, 3) => error,
        other => return unexpected_refusal(121, &format!("{other:?}")),
    };
    let pending = &book.units[&input.unit];
    if pending.accountable_holder() != Some(&giver)
        || pending.occupied_location() != Some(from)
        || pending.custody_since != t1
        || !matches!(
            pending.open_discrepancies.as_slice(),
            [(_, DiscrepancyKind::IdentityMismatch)]
        )
    {
        return unexpected_refusal(121, "tag mismatch moved custody or lost the discrepancy");
    }
    if let Err(error) = book.record_receive_leg(receive(input.tag), &mut sink) {
        return unexpected_refusal(121, &error.to_string());
    }
    let corrected = &book.units[&input.unit];
    let received_at = corrected.custody_since;
    if corrected.accountable_holder() != Some(&receiver)
        || corrected.occupied_location() != Some(to)
        || received_at != t2
        || !matches!(book.audit_conservation(from.site, None, &mut sink), Ok(a) if a.active_units == 1 && a.residual == 0)
    {
        return unexpected_refusal(121, "corrected receipt does not conserve the original unit");
    }
    let held = book.clone();
    match book.release_unit(
        input.unit,
        input.tag,
        sim_role("crematory_operator"),
        destination,
        t2,
        &mut sink,
    ) {
        Err(error) if (error.code(), error.exit_code()) == (129, 3) && book == held => {
            custody_refusal_json(
                &refusal,
                &[
                    (
                        "receipt_us",
                        JsonFieldVal::Str(received_at.as_micros().to_string()),
                    ),
                    (
                        "retained_identity_hold",
                        JsonFieldVal::U64(u64::from(error.code())),
                    ),
                ],
            )
        }
        other => unexpected_refusal(
            121,
            &format!("expected identity hold after correction, observed {other:?}"),
        ),
    }
}

// Use the actual persisted custody, including its effective intake instant.
// A later transition is not evidence of the holder or bay at intake.
fn signed_intake(
    input: &ProjectedRemainsUnit,
    sink: &mut VecCustodyTraceSink,
) -> Result<(BilateralCustodyLedger, RoleId, CustodyLocation), String> {
    let CustodyState::InCustody {
        holder, location, ..
    } = &input.custody
    else {
        return Err("missing accountable holder at intake".into());
    };
    if input.custody_since != input.origin_at || input.holding_breach.is_some() {
        return Err("a subsequent custody state cannot stand in for intake".into());
    }
    let mut ledger = BilateralCustodyLedger::new();
    ledger
        .intake_unit(
            input.unit,
            input.decedent,
            input.provider_case,
            input.form,
            input.tag,
            holder.clone(),
            *location,
            input.origin_at,
            sink,
        )
        .map_err(|e| e.to_string())?;
    Ok((ledger, holder.clone(), *location))
}

// Compare the projection's move out of the cooler with a signed handoff
// into the same ambient bay. Both clocks must start at the actual transition.
fn check_timed_terminal(
    input: &ProjectedRemainsUnit,
    ambient: CustodyLocation,
    start: i64,
    destination: Digest32,
) -> Result<DcInstant, String> {
    let mut sink = VecCustodyTraceSink::new();
    let (mut ledger, holder, location) = signed_intake(input, &mut sink)?;
    if !location.refrigerated || ambient.refrigerated {
        return Err("holding comparison requires a cold-to-ambient transition".into());
    }
    let receiver = sim_role("receiving_director");
    let at = DcInstant::from_micros;
    let occurrence = OccurrenceId::mint(13_122);
    let give = GiveLegEvidence::new_signed(
        input.unit,
        occurrence,
        holder.clone(),
        receiver.clone(),
        input.tag,
        location,
        at(start - 1),
        at(start),
    );
    let receive = ReceiveLegEvidence::new_signed(
        input.unit,
        occurrence,
        holder,
        receiver,
        input.tag,
        ambient,
        at(start),
        give.leg_digest,
    );
    let pair = BilateralLegPair::pair(give, receive).map_err(|e| e.to_string())?;
    ledger
        .apply_two_leg_transfer(pair, &mut sink)
        .map_err(|e| e.to_string())?;
    let due = start + 24 * MICROS_PER_HOUR;
    let baseline = ledger;
    let close =
        |book: &mut BilateralCustodyLedger, consume: bool, t, trace: &mut VecCustodyTraceSink| {
            if consume {
                book.consume_unit(input.unit, LineageEventId::mint(13_122), at(t), trace)
            } else {
                book.release_unit(
                    input.unit,
                    input.tag,
                    sim_role("crematory_operator"),
                    destination,
                    at(t),
                    trace,
                )
            }
        };
    let exercise = |consume: bool, sink: &mut VecCustodyTraceSink| {
        let mut trial = baseline.clone();
        for (t, expected) in [
            (start - 1, 120),
            (due + 1, 122),
            (due + 6 * MICROS_PER_HOUR, 122),
        ] {
            match close(&mut trial, consume, t, sink) {
                Err(e) if (e.code(), e.exit_code()) == (expected, 3) && trial == baseline => {}
                _ => {
                    return Err(format!(
                        "timed terminal action at {t} did not preserve custody on {expected}"
                    ));
                }
            }
        }
        close(&mut trial, consume, due, sink).map_err(|e| e.to_string())?;
        let audit = trial
            .audit_conservation(ambient.site, None, sink)
            .map_err(|e| e.to_string())?;
        let actual = trial.units[&input.unit].custody_since;
        if audit.residual != 0 || audit.active_units != 0 {
            return Err("invalid terminal clock or nonzero conservation residual".to_owned());
        }
        Ok(actual)
    };
    let released = exercise(false, &mut sink)?;
    let consumed = exercise(true, &mut sink)?;
    if released != consumed || released != at(due) {
        return Err("release and lineage must both reach the signed deadline".into());
    }
    Ok(released)
}

/// `122 HoldingClockExceeded` (exit 3) measures ambient exposure from the move out
/// of refrigeration. The separate temperature straddle is exercised by BD-050.
fn step_neg_refusal_122(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let input = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake.second,
        Err(resp) => return resp,
    };
    let u2 = input.unit;
    let tag = input.tag;
    let Some(destination_digest) = input.destination_digest else {
        return unexpected_refusal(122, "second intake has no bound recipient");
    };
    let start = input.origin_at.as_micros() + MICROS_PER_HOUR;
    let ambient_loc = CustodyLocation {
        site: SiteId::mint(WP13_SITE_ID),
        bay: ResourceId::mint(9),
        refrigerated: false,
    };
    let signed_due = match check_timed_terminal(input, ambient_loc, start, destination_digest) {
        Ok(at) => at,
        Err(detail) => return unexpected_refusal(122, &detail),
    };
    let CustodyState::InCustody { holder, .. } = &input.custody else {
        return unexpected_refusal(122, "missing holder for the storage move");
    };
    let move_ambient = CustodyEvent::MoveStorage {
        unit: u2,
        holder: holder.clone(),
        tag,
        to_location: ambient_loc,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        at: DcInstant::from_micros(start),
    };
    let stage2 = CustodyEvent::RecordStage2Identity {
        unit: u2,
        tag,
        act_ref: sim_digest(b"wp13-s2-122", seed, 2),
        at: DcInstant::from_micros(start + MICROS_PER_HOUR),
    };
    if replay_custody_event(&mut proj, move_ambient).is_err() {
        return unexpected_refusal(122, "move out of refrigeration failed");
    }
    if replay_custody_event(&mut proj, stage2).is_err() {
        return unexpected_refusal(122, "stage-2 scan before holding-clock trial failed");
    }
    let release = |micros| CustodyEvent::ReleaseToDisposition {
        unit: u2,
        tag,
        to_role: sim_role("crematory_operator"),
        destination_digest,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: sim_digest(b"wp13-rel-122", seed, 2),
        at: DcInstant::from_micros(micros),
    };
    let limit = start + 24 * MICROS_PER_HOUR;
    let late = release(start + 30 * MICROS_PER_HOUR);
    let Some(refusal) = unchanged_custody_refusal(&mut proj, late, 122) else {
        return unexpected_refusal(122, "30 hours ambient did not refuse atomically");
    };
    let Some(over) = unchanged_custody_refusal(&mut proj, release(limit + 1), 122) else {
        return unexpected_refusal(
            122,
            "one microsecond past 24 hours did not refuse atomically",
        );
    };
    let released = replay_custody_event(&mut proj, release(limit)).is_ok()
        && matches!(
            proj.units.get(&u2).map(|u| &u.custody),
            Some(CustodyState::Released { destination_digest: dest, .. }) if *dest == destination_digest
        );
    if !released {
        return unexpected_refusal(122, "release at exactly 24 hours ambient failed");
    }
    register_refusal_json(
        &refusal,
        &[
            ("over_limit_code", JsonFieldVal::U64(u64::from(over.code()))),
            ("released_at_limit", JsonFieldVal::Bool(released)),
            (
                "signed_terminal_due_us",
                JsonFieldVal::Str(signed_due.as_micros().to_string()),
            ),
        ],
    )
}

/// `123 CoolerOverCapacity` (exit 3): admitting 3rd unit into 2-bay persisted cooler.
fn step_neg_refusal_123(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let op_id = OperatorId::mint(WP13_OPERATOR_ID);
    let site = SiteId::mint(WP13_SITE_ID);
    let case3 = ProviderCaseId::new(op_id, CaseId::mint(1303));
    let dec3 = sim_decedent_key(seed, 3);
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 3 * MICROS_PER_HOUR);
    let mut rsink = NoopRegisterTraceSink;
    let _ = proj.apply_payload(
        &RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: case3,
            site,
            decedent: dec3,
            channel: CaseChannel::AtNeed,
            authorizing_role: sim_role("authorizing_agent"),
            opened_at: at,
        }),
        &mut rsink,
    );
    let intake3 = RegisterPayload::Custody(CustodyEvent::IntakeUnit {
        event_id: LineageEventId::mint(13_503),
        unit: RemainsUnitId::mint(13_003),
        provider_case: case3,
        decedent: dec3,
        form: RemainsForm::Body,
        tag: sim_tag_digest(seed, 3),
        location: CustodyLocation {
            site,
            bay: ResourceId::mint(3),
            refrigerated: true,
        },
        holder: sim_role("licensed_director"),
        destination_digest: None,
        stage1_act_ref: sim_digest(b"wp13-s1-123", seed, 3),
        at,
    });
    match proj.apply_payload(&intake3, &mut rsink) {
        Err(err) if err.code() == 123 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(123, &format!("{other:?}")),
    }
}

/// `124 DispositionPreconditionIndeterminate` (exit 3): missing and future stage-2 evidence.
fn step_neg_refusal_124(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(unit_id) = json_u64(&reg_doc, "unit2_id") else {
        return catalog_refusal_json(248, "missing persisted unit2 id", &[]);
    };
    let u2 = RemainsUnitId::mint(unit_id);
    let Some(unit) = proj.units.get(&u2) else {
        return catalog_refusal_json(248, "persisted unit2 missing", &[]);
    };
    let Some(destination_digest) = unit.destination_digest else {
        return unexpected_refusal(124, "missing persisted destination");
    };
    let tag = unit.tag;
    let before = DcInstant::from_micros(WP13_BASE_MICROS + 3 * MICROS_PER_HOUR);
    let scanned = DcInstant::from_micros(before.as_micros() + 1);
    let release = |at| CustodyEvent::ReleaseToDisposition {
        unit: u2,
        tag,
        to_role: sim_role("crematory_operator"),
        destination_digest,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: sim_digest(b"wp13-rel-124", seed, 2),
        at,
    };
    let Some(missing) = unchanged_custody_refusal(&mut proj, release(before), 124) else {
        return unexpected_refusal(124, "release without a scan");
    };
    let scan = CustodyEvent::RecordStage2Identity {
        unit: u2,
        tag,
        act_ref: sim_digest(b"wp13-s2-124", seed, unit_id),
        at: scanned,
    };
    // Give this fork room for two children in place of one parent. The
    // original two-bay projection still drives the release and burial checks.
    let mut division = proj.clone();
    let site = SiteId::mint(WP13_SITE_ID);
    let capacity = CustodyEvent::RegisterCoolerCapacity {
        site,
        rated_bays: 3,
        at: before,
    };
    if replay_custody_event(&mut division, capacity).is_err() {
        return unexpected_refusal(124, "division capacity setup failed");
    }
    let event_id = LineageEventId::mint(13_124);
    let children = [131_241, 131_242].map(|id| SplitChildSpec {
        unit: RemainsUnitId::mint(id),
        tag: sim_tag_digest(seed, id),
        destination_digest: sim_digest(b"wp13-dest-124", seed, id),
    });
    let split = |at| CustodyEvent::SplitUnit {
        event_id,
        parent: u2,
        children: children.to_vec(),
        act_ref: sim_digest(b"wp13-divide-124", seed, unit_id),
        at,
    };
    let Some(unverified) = unchanged_custody_refusal(&mut division, split(scanned), 124) else {
        return unexpected_refusal(124, "division without a scan");
    };
    if replay_custody_event(&mut division, scan.clone()).is_err() {
        return unexpected_refusal(124, "division scan failed");
    }
    let Some(early_split) = unchanged_custody_refusal(&mut division, split(before), 124) else {
        return unexpected_refusal(124, "division before the recorded scan");
    };
    let split_at_scan = replay_custody_event(&mut division, split(scanned)).is_ok()
        && matches!(
            division.units.get(&u2).map(|u| &u.custody),
            Some(CustodyState::Consumed { by }) if *by == event_id
        )
        && division.refrigerated_occupancy(site) == 3;
    let unverified_children = children
        .iter()
        .filter(|child| {
            division.lineage_reaches(u2, child.unit)
                && division.units.get(&child.unit).is_some_and(|unit| {
                    unit.tag == child.tag
                        && unit.destination_digest == Some(child.destination_digest)
                        && !unit.stage2_verified
                })
        })
        .count();
    if !split_at_scan || unverified_children != children.len() {
        return unexpected_refusal(124, "division at the scan instant lost custody or identity");
    }
    if replay_custody_event(&mut proj, scan).is_err() {
        return unexpected_refusal(124, "stage-2 setup failed");
    }
    let Some(early) = unchanged_custody_refusal(&mut proj, release(before), 124) else {
        return unexpected_refusal(124, "release before the recorded scan");
    };
    let inter = CustodyEvent::InterUnit {
        unit: u2,
        space: SpaceId::new(SiteId::mint(WP13_SITE_ID), SectionId::mint(1), 101),
        tag,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: sim_digest(b"wp13-inter-124", seed, unit_id),
        at: before,
    };
    let Some(burial) = unchanged_custody_refusal(&mut proj, inter, 124) else {
        return unexpected_refusal(124, "interment before the recorded scan");
    };
    let retried = replay_custody_event(&mut proj, release(scanned)).is_ok()
        && matches!(
            proj.units.get(&u2).map(|u| &u.custody),
            Some(CustodyState::Released { destination_digest: d, .. }) if *d == destination_digest
        );
    if !retried {
        return unexpected_refusal(124, "release at the scan instant failed");
    }
    register_refusal_json(
        &missing,
        &[
            (
                "early_release_code",
                JsonFieldVal::U64(u64::from(early.code())),
            ),
            (
                "early_interment_code",
                JsonFieldVal::U64(u64::from(burial.code())),
            ),
            ("released_at_scan", JsonFieldVal::Bool(retried)),
            ("unverified_split_code", JsonFieldVal::U64(u64::from(unverified.code()))),
            ("early_split_code", JsonFieldVal::U64(u64::from(early_split.code()))),
            ("split_at_scan", JsonFieldVal::Bool(split_at_scan)),
            ("unverified_children", JsonFieldVal::U64(unverified_children as u64)),
        ],
    )
}

/// `125 DispositionMethodNotLawful` (exit 3): non-overridable lawful-disposition interlock.
fn step_neg_refusal_125() -> (i32, String, String) {
    match check_interlock_override(125) {
        Err(err) if err.code() == 125 => custody_refusal_json(&err, &[]),
        other => unexpected_refusal(125, &format!("{other:?}")),
    }
}

/// `126 UnilateralCustodyLeg` (exit 3): Receive before Give + release during open Give leg.
fn step_neg_refusal_126(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u2_proj = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake.second,
        Err(resp) => return resp,
    };
    let u2 = u2_proj.unit;
    let mut csink = VecCustodyTraceSink::new();
    let (mut bilateral, giver, loc2) = match signed_intake(u2_proj, &mut csink) {
        Ok(setup) => setup,
        Err(detail) => return unexpected_refusal(126, &detail),
    };
    let receiver = sim_role("crematory_operator");
    let unilateral_recv = ReceiveLegEvidence::new_signed(
        u2,
        OccurrenceId::mint(13_126),
        giver,
        receiver,
        u2_proj.tag,
        loc2,
        DcInstant::from_micros(u2_proj.origin_at.as_micros() + MICROS_PER_HOUR),
        Digest32::blake3(b"missing-give"),
    );
    match bilateral.record_receive_leg(unilateral_recv, &mut csink) {
        Err(err) if err.code() == 126 => custody_refusal_json(&err, &[]),
        other => unexpected_refusal(126, &format!("{other:?}")),
    }
}

/// `127 DecedentCustodyUnknown` (exit 3): open Give leg expiring past `countersign_by` escalates
/// unit to `CustodyUnknown` and blocks downstream release.
fn step_neg_refusal_127(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u2_proj = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake.second,
        Err(resp) => return resp,
    };
    let u2 = u2_proj.unit;
    let mut csink = VecCustodyTraceSink::new();
    let (mut bilateral, giver, loc2) = match signed_intake(u2_proj, &mut csink) {
        Ok(setup) => setup,
        Err(detail) => return unexpected_refusal(127, &detail),
    };
    let receiver = sim_role("crematory_operator");
    let t0 = u2_proj.origin_at;
    let t1 = DcInstant::from_micros(t0.as_micros() + MICROS_PER_HOUR);
    let t_win = DcInstant::from_micros(t1.as_micros() + 2 * MICROS_PER_HOUR);
    let t_late = DcInstant::from_micros(t_win.as_micros() + MICROS_PER_HOUR);
    if let Err(error) = bilateral.record_give_leg(
        GiveLegEvidence::new_signed(
            u2,
            OccurrenceId::mint(13_127),
            giver,
            receiver.clone(),
            u2_proj.tag,
            loc2,
            t1,
            t_win,
        ),
        &mut csink,
    ) {
        return unexpected_refusal(127, &error.to_string());
    }
    let escalated = match bilateral.sweep_expired_open_legs(t_late, &mut csink) {
        Ok(ids) => ids,
        Err(error) => return unexpected_refusal(127, &error.to_string()),
    };
    if escalated != vec![u2] {
        return unexpected_refusal(127, "expected expired open leg to escalate unit2");
    }
    match bilateral.release_unit(
        u2,
        u2_proj.tag,
        receiver,
        Digest32::blake3(b"d127"),
        t_late,
        &mut csink,
    ) {
        Err(err) if err.code() == 127 => custody_refusal_json(&err, &[]),
        other => unexpected_refusal(127, &format!("{other:?}")),
    }
}

fn replay_custody_event(
    state: &mut WorldRegisterProjection,
    event: CustodyEvent,
) -> Result<Digest32, RegisterRefusal> {
    let payload = RegisterPayload::Custody(event);
    state.apply_canonical_bytes(
        payload.cell_kind(),
        &payload.to_canonical_bytes(),
        &mut NoopRegisterTraceSink,
    )
}

/// A negative trial must leave every register and counter available for retry.
fn unchanged_custody_refusal(
    state: &mut WorldRegisterProjection,
    event: CustodyEvent,
    code: u16,
) -> Option<RegisterRefusal> {
    let before = state.clone();
    replay_custody_event(state, event)
        .err()
        .filter(|err| err.code() == code && err.exit_code() == 3 && *state == before)
}

/// `128 RightToControlObjectionOpen` (exit 3): open objection on persisted case blocks release.
fn step_neg_refusal_128(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(unit_id) = json_u64(&reg_doc, "unit2_id") else {
        return catalog_refusal_json(248, "missing persisted unit2 id", &[]);
    };
    let u2 = RemainsUnitId::mint(unit_id);
    let Some(unit) = proj.units.get(&u2) else {
        return catalog_refusal_json(248, "persisted unit2 missing", &[]);
    };
    let Some(destination_digest) = unit.destination_digest else {
        return unexpected_refusal(128, "missing persisted destination");
    };
    let tag = unit.tag;
    let provider_case = unit.provider_case;
    let objection_id = ObjectionId::mint(13_128);
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 3 * MICROS_PER_HOUR);
    for event in [
        CustodyEvent::RecordStage2Identity {
            unit: u2,
            tag,
            act_ref: sim_digest(b"wp13-s2-128", seed, 2),
            at,
        },
        CustodyEvent::OpenObjection {
            objection_id,
            provider_case,
            at,
        },
    ] {
        if replay_custody_event(&mut proj, event).is_err() {
            return unexpected_refusal(128, "identity scan or objection setup failed");
        }
    }
    let resolve = |at| CustodyEvent::ResolveObjection {
        objection_id,
        provider_case,
        act_ref: sim_digest(b"wp13-resolve-128", seed, unit_id),
        at,
    };
    let release = |at| CustodyEvent::ReleaseToDisposition {
        unit: u2,
        tag,
        to_role: sim_role("crematory_operator"),
        destination_digest,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: sim_digest(b"wp13-rel-128", seed, 2),
        at,
    };
    let early = DcInstant::from_micros(at.as_micros() - 1);
    let before = DcInstant::from_micros(at.as_micros() + MICROS_PER_HOUR);
    let cleared = DcInstant::from_micros(before.as_micros() + 1);
    let Some(premature) = unchanged_custody_refusal(&mut proj, resolve(early), 120) else {
        return unexpected_refusal(120, "premature objection resolution");
    };
    let Some(open) = unchanged_custody_refusal(&mut proj, release(before), 128) else {
        return unexpected_refusal(128, "release while objection open");
    };
    if replay_custody_event(&mut proj, resolve(cleared)).is_err() {
        return unexpected_refusal(128, "valid objection resolution failed");
    }
    let Some(backdated) = unchanged_custody_refusal(&mut proj, release(before), 128) else {
        return unexpected_refusal(128, "release within the resolved interval");
    };
    let retried = replay_custody_event(&mut proj, release(cleared)).is_ok()
        && matches!(
            proj.units.get(&u2).map(|u| &u.custody),
            Some(CustodyState::Released { .. })
        );
    if !retried {
        return unexpected_refusal(128, "release at the resolution instant failed");
    }
    register_refusal_json(
        &open,
        &[
            (
                "early_resolution_code",
                JsonFieldVal::U64(u64::from(premature.code())),
            ),
            (
                "backdated_release_code",
                JsonFieldVal::U64(u64::from(backdated.code())),
            ),
            ("released_at_resolution", JsonFieldVal::Bool(retried)),
        ],
    )
}

/// Test both the directly affected unit and a sibling on a fork of the reopened Sim projection.
fn step_neg_refusal_129(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(unit_id) = json_u64(&reg_doc, "unit2_id") else {
        return catalog_refusal_json(248, "missing persisted unit2 id", &[]);
    };
    let u2 = RemainsUnitId::mint(unit_id);
    let Some(u2_proj) = proj.units.get(&u2).cloned() else {
        return catalog_refusal_json(248, "persisted unit2 missing", &[]);
    };
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 3 * MICROS_PER_HOUR);
    let mut rsink = NoopRegisterTraceSink;
    let sibling = RemainsUnitId::mint(13_129);
    let discrepancy_id = DiscrepancyId::mint(13_129);
    let setup = [
        CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(13_129),
            unit: sibling,
            provider_case: u2_proj.provider_case,
            decedent: u2_proj.decedent,
            form: RemainsForm::Part,
            tag: sim_tag_digest(seed, 129),
            location: CustodyLocation {
                site: SiteId::mint(WP13_SITE_ID),
                bay: ResourceId::mint(9),
                refrigerated: false,
            },
            holder: sim_role("licensed_director"),
            destination_digest: None,
            stage1_act_ref: sim_digest(b"wp13-s1-129", seed, 129),
            at,
        },
        CustodyEvent::RecordStage2Identity {
            unit: u2,
            tag: u2_proj.tag,
            act_ref: sim_digest(b"wp13-s2-129", seed, 2),
            at,
        },
    ];
    for event in setup {
        if let Err(err) = proj.apply_payload(&RegisterPayload::Custody(event), &mut rsink) {
            return unexpected_refusal(129, &format!("setup failed: {err}"));
        }
    }
    let Some(destination_digest) = u2_proj.destination_digest else {
        return unexpected_refusal(129, "missing persisted destination");
    };
    let release = |at| CustodyEvent::ReleaseToDisposition {
        unit: u2,
        tag: u2_proj.tag,
        to_role: sim_role("crematory_operator"),
        destination_digest,
        holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
        release_act_ref: sim_digest(b"wp13-rel-129", seed, 2),
        at,
    };
    let later = DcInstant::from_micros(at.as_micros() + MICROS_PER_HOUR);
    let mut checked = Vec::new();
    let mut backdated_refusals = 0;
    for unit in [u2, sibling] {
        let mut trial = proj.clone();
        let open = RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id,
            kind: DiscrepancyKind::IdentityMismatch,
            unit,
            at,
        });
        if let Err(err) = trial.apply_payload(&open, &mut rsink) {
            return unexpected_refusal(129, &format!("opening hold failed: {err}"));
        }
        let expected = RegisterRefusal::OpenIdentityDiscrepancy {
            unit,
            discrepancy_id,
        };
        let err = match unchanged_custody_refusal(&mut trial, release(later), 129) {
            Some(err) if err == expected => err,
            _ => return unexpected_refusal(129, "wrong hold or release changed the projection"),
        };
        let close = RegisterPayload::Custody(CustodyEvent::CloseDiscrepancy {
            discrepancy_id,
            unit,
            restored_holder: None,
            restored_location: None,
            act_ref: sim_digest(b"wp13-close-129", seed, unit.as_u64()),
            at: DcInstant::from_micros(at.as_micros() + 1),
        });
        if trial.apply_payload(&close, &mut rsink).is_err() {
            return unexpected_refusal(129, "valid discrepancy closure failed");
        }
        if unchanged_custody_refusal(&mut trial, release(at), 129) != Some(expected) {
            return unexpected_refusal(129, "later closure cleared a backdated release");
        }
        backdated_refusals += 1;
        if trial
            .apply_payload(&RegisterPayload::Custody(release(later)), &mut rsink)
            .is_err()
            || !matches!(trial.units[&u2].custody, CustodyState::Released { .. })
        {
            return unexpected_refusal(129, "release did not recover after closure");
        }
        checked.push(err);
    }
    let [direct, sibling_hold] = checked.as_slice() else {
        return unexpected_refusal(129, "missing case hold check");
    };
    register_refusal_json(
        direct,
        &[
            (
                "sibling_code",
                JsonFieldVal::U64(u64::from(sibling_hold.code())),
            ),
            ("sibling_unit", JsonFieldVal::U64(sibling.as_u64())),
            ("backdated_refusals", JsonFieldVal::U64(backdated_refusals)),
            ("release_retries", JsonFieldVal::U64(checked.len() as u64)),
        ],
    )
}

/// `130 SpaceNotSaleable` (exit 3): issuing right on undesignated space in persisted `CELL-SPACE`.
fn step_neg_refusal_130(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let site = SiteId::mint(WP13_SITE_ID);
    let unsaleable = SpaceId::new(site, SectionId::mint(2), 201);
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR);
    let mut rsink = NoopRegisterTraceSink;
    let _ = proj.apply_payload(
        &RegisterPayload::Space(SpaceEvent::DevelopSpace {
            space: unsaleable,
            capacity: 2,
            project_id: 13,
            at,
        }),
        &mut rsink,
    );
    let bad_right = RegisterPayload::Space(SpaceEvent::IssueRight {
        right: RightId::mint(13_130),
        space: unsaleable,
        holder: sim_party_key(seed, 3),
        contract: None,
        slots: 1,
        act_ref: sim_digest(b"wp13-130", seed, 1),
        at,
    });
    match proj.apply_payload(&bad_right, &mut rsink) {
        Err(err) if err.code() == 130 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(130, &format!("{other:?}")),
    }
}

/// `134 RightDoubleIssue` (exit 3): issuing duplicate right on persisted saleable space1.
fn step_neg_refusal_134(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let space1 = SpaceId::new(SiteId::mint(WP13_SITE_ID), SectionId::mint(1), 101);
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR);
    let mut rsink = NoopRegisterTraceSink;
    let dup_right = RegisterPayload::Space(SpaceEvent::IssueRight {
        right: RightId::mint(13_134),
        space: space1,
        holder: sim_party_key(seed, 4),
        contract: None,
        slots: 1,
        act_ref: sim_digest(b"wp13-134", seed, 1),
        at,
    });
    match proj.apply_payload(&dup_right, &mut rsink) {
        Err(err) if err.code() == 134 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(134, &format!("{other:?}")),
    }
}

/// `135 InterOverCapacity` (exit 3): interment slot index exceeding persisted space1 capacity.
fn step_neg_refusal_135(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u2 = RemainsUnitId::mint(json_u64(&reg_doc, "unit2_id").unwrap_or(13_002));
    let Some(u2_proj) = proj.units.get(&u2).cloned() else {
        return catalog_refusal_json(248, "persisted unit2 missing", &[]);
    };
    let space1 = SpaceId::new(SiteId::mint(WP13_SITE_ID), SectionId::mint(1), 101);
    let right1 = RightId::mint(json_u64(&reg_doc, "right_id").unwrap_or(13_101));
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR);
    let mut rsink = NoopRegisterTraceSink;
    let over_cap = RegisterPayload::Space(SpaceEvent::RecordInterment {
        right: right1,
        space: space1,
        provider_case: u2_proj.provider_case,
        unit: u2,
        slot_index: 5,
        stage2_tag: u2_proj.tag,
        release_act_ref: sim_digest(b"wp13-135", seed, 1),
        at,
    });
    match proj.apply_payload(&over_cap, &mut rsink) {
        Err(err) if err.code() == 135 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(135, &format!("{other:?}")),
    }
}

/// `140 TrustDepositShort` (exit 3): deposit into unknown trust in persisted `CELL-TRUST`.
fn step_neg_refusal_140(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let mut rsink = NoopRegisterTraceSink;
    let bad_dep = RegisterPayload::Trust(TrustEvent::RecordDeposit {
        trust: TrustId::mint(99_140),
        source_contract: None,
        source_right: None,
        amount: usd_positive(10_000),
        edition: EditionId::mint(WP13_ACTIVE_EDITION).expect("ed"),
        computed_digest: sim_digest(b"wp13-140", seed, 1),
        at: DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR),
    });
    match proj.apply_payload(&bad_dep, &mut rsink) {
        Err(err) if err.code() == 140 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(140, &format!("{other:?}")),
    }
}

/// `142 PrincipalSourceNotPermitted` (exit 3): perpetual-care principal backs no debit of any kind on
/// the persisted trust1. The reopened account must hold exactly the deposit and income the setup
/// committed. Each kind of debit of the whole income, dated one microsecond before the income took effect,
/// refuses: income that is in the account but not yet effective funds nothing. A distribution far past the
/// income refuses, as does each kind of debit one unit past it. A distribution of exactly the income is then
/// accepted in memory, after which no kind may draw one more unit. Nothing is written to the ledger.
fn step_neg_refusal_142(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let trust1 = TrustId::mint(json_u64(&reg_doc, "trust_id").unwrap_or(13_301));
    let contract1 = ContractId::mint(json_u64(&reg_doc, "contract_id").unwrap_or(13_201));
    let draw_at = |kind: u8, amount: i128, n: u64, at: DcInstant| {
        let (amount, act_ref) = (usd_positive(amount), sim_digest(b"wp13-142", seed, n));
        RegisterPayload::Trust(match kind {
            0 => TrustEvent::RecordWithdrawal {
                trust: trust1,
                amount,
                act_ref,
                at,
            },
            1 => TrustEvent::RecordDistribution {
                trust: trust1,
                amount,
                act_ref,
                at,
            },
            _ => TrustEvent::RecordRefund {
                trust: trust1,
                contract: contract1,
                amount,
                act_ref,
                at,
            },
        })
    };
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR);
    let draw = |kind: u8, amount: i128, n: u64| draw_at(kind, amount, n, at);
    let account = |proj: &WorldRegisterProjection| {
        proj.trusts.get(&trust1).map(|t| {
            (
                t.principal_minor,
                t.income_minor,
                t.checked_debits_minor(),
                t.checked_spendable_minor(),
            )
        })
    };
    let committed = Some((
        WP13_TRUST1_PRINCIPAL,
        WP13_TRUST1_INCOME,
        Some(0),
        Some(WP13_TRUST1_INCOME),
    ));
    if account(&proj) != committed {
        return unexpected_refusal(
            142,
            &format!(
                "reopened trust1 {:?} is not the committed deposit and income",
                account(&proj)
            ),
        );
    }
    let mut rsink = NoopRegisterTraceSink;
    let Some(earned) = proj.trusts[&trust1]
        .postings
        .iter()
        .find(|p| p.kind == TrustPostingKind::Income)
        .map(|p| p.at)
    else {
        return unexpected_refusal(142, "reopened trust1 has no income posting");
    };
    let early = DcInstant::from_micros(earned.as_micros() - 1);
    let mut early_refused = 0_u64;
    for kind in 0..3 {
        let debit = draw_at(kind, WP13_TRUST1_INCOME, 21 + u64::from(kind), early);
        match proj.apply_payload(&debit, &mut rsink) {
            Err(err) if err.code() == 142 => early_refused += 1,
            other => {
                return unexpected_refusal(
                    142,
                    &format!("debit kind {kind} before the income took effect: {other:?}"),
                );
            }
        }
    }
    if account(&proj) != committed {
        return unexpected_refusal(142, "a refused early debit changed trust1");
    }
    let first = match proj.apply_payload(&draw(1, 50_000, 1), &mut rsink) {
        Err(err) if err.code() == 142 => err,
        other => return unexpected_refusal(142, &format!("{other:?}")),
    };
    let mut refused = 1_u64;
    let mut n = 1;
    for (amount, after) in [(WP13_TRUST1_INCOME + 1, false), (1, true)] {
        if after
            && let Err(err) = proj.apply_payload(&draw(1, WP13_TRUST1_INCOME, 9), &mut rsink)
        {
            return unexpected_refusal(142, &format!("the eligible distribution refused: {err}"));
        }
        for kind in 0..3 {
            n += 1;
            match proj.apply_payload(&draw(kind, amount, n), &mut rsink) {
                Err(err) if err.code() == 142 => refused += 1,
                other => {
                    return unexpected_refusal(
                        142,
                        &format!("debit kind {kind} of {amount}: {other:?}"),
                    );
                }
            }
        }
        if !after && account(&proj) != committed {
            return unexpected_refusal(142, "a refused debit changed trust1");
        }
    }
    let balance = proj.trusts[&trust1].checked_balance_minor();
    let minor = |v: Option<i128>| {
        JsonFieldVal::U64(v.and_then(|v| u64::try_from(v).ok()).unwrap_or(u64::MAX))
    };
    register_refusal_json(
        &first,
        &[
            ("principal", minor(Some(WP13_TRUST1_PRINCIPAL))),
            ("income_drawn", minor(Some(WP13_TRUST1_INCOME))),
            ("refused_debits", JsonFieldVal::U64(refused)),
            ("early_debits_refused", JsonFieldVal::U64(early_refused)),
            ("balance_after", minor(balance)),
        ],
    )
}

/// `175 CohortKeyPiiField` (exit 7): forbidden token inside `CELL-CONTRACT` `CohortKey`.
fn step_neg_refusal_175(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let mut rsink = NoopRegisterTraceSink;
    let bad_contract = RegisterPayload::Contract(ContractEvent::ExecuteContract {
        contract: ContractId::mint(13_175),
        operator: OperatorId::mint(WP13_OPERATOR_ID),
        purchaser: sim_party_key(seed, 5),
        beneficiary: sim_party_key(seed, 6),
        edition: EditionId::mint(WP13_ACTIVE_EDITION).expect("ed"),
        price_list: PriceListDigest::from_digest(sim_digest(b"wp13-175", seed, 1)),
        contract_total: usd_positive(200_000),
        cohort: CohortKey::mint("2026Q2-t3_tag").expect("cohort key syntax valid"),
        act_ref: sim_digest(b"wp13-175-act", seed, 1),
        at: DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR),
    });
    match proj.apply_payload(&bad_contract, &mut rsink) {
        Err(err) if err.code() == 175 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(175, &format!("{other:?}")),
    }
}

/// `176 PaymentAllocationInvalid` (exit 3): duplicate `payment_id = 1` on persisted contract1.
fn step_neg_refusal_176(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let contract1 = ContractId::mint(json_u64(&reg_doc, "contract_id").unwrap_or(13_201));
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR);
    let mut rsink = NoopRegisterTraceSink;
    let dup_pay = RegisterPayload::Contract(ContractEvent::RecordPayment {
        contract: contract1,
        payment_id: 1,
        amount: usd_positive(25_000),
        deposit_due_at: DcInstant::from_micros(at.as_micros() + 30 * 24 * MICROS_PER_HOUR),
        at,
    });
    match proj.apply_payload(&dup_pay, &mut rsink) {
        Err(err) if err.code() == 176 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(176, &format!("{other:?}")),
    }
}

/// `179 MaturityMatchUnattested` (exit 3): maturity match on persisted contract1 without human attestation.
fn step_neg_refusal_179(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let contract1 = ContractId::mint(json_u64(&reg_doc, "contract_id").unwrap_or(13_201));
    let case1 = ProviderCaseId::new(
        OperatorId::mint(WP13_OPERATOR_ID),
        CaseId::mint(json_u64(&reg_doc, "case1_id").unwrap_or(1301)),
    );
    let mut rsink = NoopRegisterTraceSink;
    let unattested = RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
        contract: contract1,
        provider_case: case1,
        decedent: sim_decedent_key(seed, 1),
        occurrence: OccurrenceId::mint(13_179),
        attested_act_ref: None,
        at: DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR),
    });
    match proj.apply_payload(&unattested, &mut rsink) {
        Err(err) if err.code() == 179 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(179, &format!("{other:?}")),
    }
}

/// `215 PiiInRegister` (exit 7): register schema PII audit + raw byte T3/PII audit both refuse `215`.
fn step_neg_refusal_215() -> (i32, String, String) {
    let bad_schema = vec![RegisterSchemaSpec {
        cell: RegisterCellKind::Case,
        schema_name: "wp13_bad_case_pii".to_owned(),
        fields: vec![FieldDescriptor::new(
            "decedent_name",
            "String",
            FieldSensitivity::ForbiddenDirectPii,
        )],
    }];
    let schema_err = audit_register_schemas(&bad_schema);
    let byte_err = audit_payload_bytes_for_pii(RegisterCellKind::Case, b"tier3_unlicensed_payload");
    match (schema_err, byte_err) {
        (Err(e1), Err(e2)) if e1.code() == 215 && e2.code() == 215 => register_refusal_json(
            &e1,
            &[
                ("schema_audit_refused_215", JsonFieldVal::Bool(true)),
                ("byte_audit_refused_215", JsonFieldVal::Bool(true)),
            ],
        ),
        other => unexpected_refusal(215, &format!("{other:?}")),
    }
}

/// `243 ProjectionAsAuthority` (exit 3): consulting projection without ledger record/high-water mark.
fn step_neg_refusal_243() -> (i32, String, String) {
    let mut sink = NoopTraceSink;
    let handle = ProjectionHandle {
        projection_name: "wp13_case_view".to_owned(),
        high_water_mark: Anchor(Vec::new()),
        anchor_ref: AnchorRef::from_digest(Digest32::blake3(b"wp13-243-anchor")),
        output_digest: Digest32::blake3(b"wp13-243-output"),
    };
    match require_ledger_authority(AuthorityBasis::Projection(&handle), &mut sink) {
        Err(err) if err.code() == 243 => ledger_refusal_json(&err, &[]),
        other => unexpected_refusal(243, &format!("{other:?}")),
    }
}

/// `248 NonCanonicalScalar` / malformed `FMT-REG-CELL-1` bytes (exit 3).
fn step_neg_refusal_248() -> (i32, String, String) {
    match RegisterPayload::decode_canonical(b"BAD!0000") {
        Err(err) if err.code() == 248 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(248, &format!("{other:?}")),
    }
}

/// `750 ConsumedUnitReused` (exit 3): consuming persisted unit2 and attempting reuse.
fn step_neg_refusal_750(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u2_proj = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake.second,
        Err(resp) => return resp,
    };
    let u2 = u2_proj.unit;
    let mut csink = VecCustodyTraceSink::new();
    let (mut bilateral, _, _) = match signed_intake(u2_proj, &mut csink) {
        Ok(setup) => setup,
        Err(detail) => return unexpected_refusal(750, &detail),
    };
    let at = DcInstant::from_micros(u2_proj.origin_at.as_micros() + MICROS_PER_HOUR);
    if let Err(error) = bilateral.consume_unit(u2, LineageEventId::mint(13_750), at, &mut csink) {
        return unexpected_refusal(750, &error.to_string());
    }
    match bilateral.release_unit(
        u2,
        u2_proj.tag,
        sim_role("crematory_operator"),
        Digest32::blake3(b"d750"),
        at,
        &mut csink,
    ) {
        Err(err) if err.code() == 750 => custody_refusal_json(&err, &[]),
        other => unexpected_refusal(750, &format!("{other:?}")),
    }
}

/// `751 UnauthorizedRemainsSplit` (exit 3): split on persisted unit2 with zero named children.
fn step_neg_refusal_751(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u2 = RemainsUnitId::mint(json_u64(&reg_doc, "unit2_id").unwrap_or(13_002));
    let mut rsink = NoopRegisterTraceSink;
    let bad_split = RegisterPayload::Custody(CustodyEvent::SplitUnit {
        event_id: LineageEventId::mint(13_751),
        parent: u2,
        children: Vec::new(),
        act_ref: sim_digest(b"wp13-751", seed, 1),
        at: DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR),
    });
    match proj.apply_payload(&bad_split, &mut rsink) {
        Err(err) if err.code() == 751 => register_refusal_json(&err, &[]),
        other => unexpected_refusal(751, &format!("{other:?}")),
    }
}

/// Check both forms of cross-decedent linkage on the reopened Sim projection.
fn step_neg_refusal_752(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel =
        parse_flag(args, "--registers").unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (Some(first), Some(second)) = (
        json_u64(&reg_doc, "unit1_id"),
        json_u64(&reg_doc, "unit2_id"),
    ) else {
        return catalog_refusal_json(248, "missing persisted unit id", &[]);
    };
    let u1 = RemainsUnitId::mint(first);
    let u2 = RemainsUnitId::mint(second);
    let (Some(left), Some(right)) = (proj.units.get(&u1), proj.units.get(&u2)) else {
        return catalog_refusal_json(248, "persisted lineage input missing", &[]);
    };
    if left.decedent == right.decedent {
        return unexpected_refusal(752, "expected distinct persisted decedents");
    }
    let provider_case = right.provider_case;
    let decedent = right.decedent;
    let event_id = LineageEventId::mint(13_752);
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR);
    let commingle = CustodyEvent::ReuniteUnits {
        event_id,
        inputs: vec![u1, u2],
        output: RemainsUnitId::mint(13_752),
        output_tag: sim_tag_digest(seed, 52),
        act_ref: sim_digest(b"wp13-752", seed, 1),
        at,
    };
    let Some(refusal) = unchanged_custody_refusal(&mut proj, commingle, 752) else {
        return unexpected_refusal(752, "cross-decedent reunion");
    };
    let link = |event_id, parent, child| CustodyEvent::RecordLineageEdge {
        event_id,
        parent,
        child,
        act_ref: sim_digest(b"wp13-link-752", seed, 2),
        at,
    };
    let mut refused = 0;
    for (parent, child) in [(u1, u2), (u2, u1)] {
        if unchanged_custody_refusal(&mut proj, link(event_id, parent, child), 752).is_none() {
            return unexpected_refusal(752, "cross-decedent lineage link");
        }
        refused += 1;
    }
    let part = RemainsUnitId::mint(13_753);
    let returned = CustodyEvent::ReturnUnit {
        event_id: LineageEventId::mint(13_751),
        unit: part,
        provider_case,
        decedent,
        form: RemainsForm::Part,
        tag: sim_tag_digest(seed, 53),
        location: CustodyLocation {
            site: SiteId::mint(WP13_SITE_ID),
            bay: ResourceId::mint(9),
            refrigerated: false,
        },
        holder: sim_role("licensed_director"),
        transfer_receipt_digest: sim_digest(b"wp13-return-752", seed, 2),
        at,
    };
    if replay_custody_event(&mut proj, returned).is_err() {
        return unexpected_refusal(752, "same-decedent part return failed");
    }
    let mut alternate = proj.clone();
    let retried = replay_custody_event(&mut proj, link(event_id, u2, part)).is_ok()
        && proj.lineage_reaches(u2, part)
        && !proj.lineage_reaches(u1, part);
    if !retried {
        return unexpected_refusal(752, "same-decedent lineage retry failed");
    }
    let other_id = LineageEventId::mint(13_754);
    if replay_custody_event(&mut alternate, link(other_id, u2, part)).is_err() {
        return unexpected_refusal(752, "alternate lineage ID setup failed");
    }
    let ids_bound = alternate.units == proj.units
        && alternate.lineage_children == proj.lineage_children
        && alternate.cell_state_digest(RegisterCellKind::Custody)
            != proj.cell_state_digest(RegisterCellKind::Custody)
        && alternate.state_digest() != proj.state_digest();
    if !ids_bound {
        return unexpected_refusal(752, "lineage replay did not distinguish spent IDs");
    }
    register_refusal_json(
        &refusal,
        &[
            ("edge_refusals", JsonFieldVal::U64(refused)),
            ("returned_part_linked", JsonFieldVal::Bool(retried)),
            ("lineage_ids_bound", JsonFieldVal::Bool(ids_bound)),
        ],
    )
}

/// Exercise the direct release and a process output on the same verified input.
/// The trial runs on the reopened projection and never appends to the seed ledger.
fn step_neg_refusal_753(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel =
        parse_flag(args, "--registers").unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let Some(unit_id) = json_u64(&reg_doc, "unit2_id") else {
        return catalog_refusal_json(248, "missing persisted unit2 id", &[]);
    };
    let u2 = RemainsUnitId::mint(unit_id);
    let Some(input) = proj.units.get(&u2) else {
        return catalog_refusal_json(248, "persisted unit2 missing", &[]);
    };
    let Some(recipient) = input.destination_digest else {
        return unexpected_refusal(753, "persisted unit has no bound recipient");
    };
    let tag = input.tag;
    let output = RemainsUnitId::mint(13_753);
    let output_tag = sim_tag_digest(seed, 753);
    let other = Digest32::blake3(b"wrong-recipient-wp13");
    let at = DcInstant::from_micros(WP13_BASE_MICROS + 3 * MICROS_PER_HOUR);
    let scan = |unit: RemainsUnitId, tag| CustodyEvent::RecordStage2Identity {
        unit,
        tag,
        act_ref: sim_digest(b"wp13-s2-753", seed, unit.as_u64()),
        at,
    };
    let transform = |destination_digest| CustodyEvent::TransformUnit {
        event_id: LineageEventId::mint(13_753),
        process_id: 753,
        inputs: vec![u2],
        outputs: vec![TransformOutputSpec {
            unit: output,
            form: RemainsForm::Cremated,
            tag: output_tag,
            destination_digest,
        }],
        act_ref: sim_digest(b"wp13-transform-753", seed, unit_id),
        at,
    };
    let release =
        |unit: RemainsUnitId, tag, destination_digest| CustodyEvent::ReleaseToDisposition {
            unit,
            tag,
            to_role: sim_role("crematory_operator"),
            destination_digest,
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            release_act_ref: sim_digest(b"wp13-rel-753", seed, unit.as_u64()),
            at: DcInstant::from_micros(at.as_micros() + MICROS_PER_HOUR),
        };
    if replay_custody_event(&mut proj, scan(u2, tag)).is_err() {
        return unexpected_refusal(753, "input identity scan failed");
    }
    let Some(direct) = unchanged_custody_refusal(&mut proj, release(u2, tag, other), 753) else {
        return unexpected_refusal(753, "wrong direct release was not refused atomically");
    };
    let Some(conflict) = unchanged_custody_refusal(&mut proj, transform(Some(other)), 753) else {
        return unexpected_refusal(753, "recipient replacement was not refused atomically");
    };
    if replay_custody_event(&mut proj, transform(None)).is_err() {
        return unexpected_refusal(753, "transform retry failed");
    }
    let inherited = proj
        .units
        .get(&output)
        .is_some_and(|unit| unit.destination_digest == Some(recipient) && !unit.stage2_verified);
    if !inherited || replay_custody_event(&mut proj, scan(output, output_tag)).is_err() {
        return unexpected_refusal(753, "missing inherited recipient or new identity scan");
    }
    let Some(after) = unchanged_custody_refusal(&mut proj, release(output, output_tag, other), 753)
    else {
        return unexpected_refusal(753, "wrong output release was not refused atomically");
    };
    let released = replay_custody_event(&mut proj, release(output, output_tag, recipient)).is_ok()
        && matches!(proj.units.get(&output).map(|u| &u.custody),
            Some(CustodyState::Released { destination_digest, .. }) if *destination_digest == recipient);
    if !released {
        return unexpected_refusal(753, "release to the original recipient failed");
    }
    register_refusal_json(
        &direct,
        &[
            (
                "transform_code",
                JsonFieldVal::U64(u64::from(conflict.code())),
            ),
            ("recipient_inherited", JsonFieldVal::Bool(inherited)),
            (
                "output_release_code",
                JsonFieldVal::U64(u64::from(after.code())),
            ),
            ("correct_release", JsonFieldVal::Bool(released)),
        ],
    )
}

/// `754 LineageIncomplete` (exit 3): self-loop and premature derivation on reopened units.
fn step_neg_refusal_754(args: &[String], world_dir: &Path, seed: u64) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let (mut proj, _, _) = match reopen_persisted_projection(world_dir, &reg_doc, seed) {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let intake = match verified_intake(&reg_doc, &proj) {
        Ok(intake) => intake,
        Err(resp) => return resp,
    };
    let u1 = intake.first.unit;
    let input = intake.second;
    let u2 = input.unit;
    let scan = |unit, tag, at| CustodyEvent::RecordStage2Identity {
        unit,
        tag,
        act_ref: sim_digest(b"wp13-origin-scan", seed, 754),
        at,
    };
    let tag = input.tag;
    let origin = input.origin_at;
    let Some(before) = origin
        .as_micros()
        .checked_sub(1)
        .map(DcInstant::from_micros)
    else {
        return unexpected_refusal(754, "no representable instant before intake");
    };
    let event_id = LineageEventId::mint(13_754);
    let cycle = CustodyEvent::RecordLineageEdge {
        event_id,
        parent: u1,
        child: u1,
        act_ref: sim_digest(b"wp13-754", seed, 1),
        at: DcInstant::from_micros(WP13_BASE_MICROS + 4 * MICROS_PER_HOUR),
    };
    let Some(refusal) = unchanged_custody_refusal(&mut proj, cycle, 754) else {
        return unexpected_refusal(754, "self-loop accepted or state changed");
    };
    let Some(early_scan) = unchanged_custody_refusal(&mut proj, scan(u2, tag, before), 124) else {
        return unexpected_refusal(124, "scan before the original intake");
    };
    let output = RemainsUnitId::mint(13_754);
    let output_tag = sim_tag_digest(seed, 54);
    let transform = |at| CustodyEvent::TransformUnit {
        event_id,
        process_id: 754,
        inputs: vec![u2],
        outputs: vec![TransformOutputSpec {
            unit: output,
            form: RemainsForm::Cremated,
            tag: output_tag,
            destination_digest: None,
        }],
        act_ref: sim_digest(b"wp13-origin-transform", seed, 754),
        at,
    };
    let Some(early_step) = unchanged_custody_refusal(&mut proj, transform(before), 754) else {
        return unexpected_refusal(754, "transformation before the original intake");
    };
    let retried = replay_custody_event(&mut proj, transform(origin)).is_ok()
        && proj.lineage_reaches(u2, output)
        && proj
            .units
            .get(&output)
            .is_some_and(|u| u.origin_at == origin)
        && unchanged_custody_refusal(&mut proj, scan(output, output_tag, before), 124).is_some()
        && replay_custody_event(&mut proj, scan(output, output_tag, origin)).is_ok()
        && proj.units.get(&output).is_some_and(|u| u.stage2_verified);
    if !retried {
        return unexpected_refusal(754, "transform and output verification at origin failed");
    }
    register_refusal_json(
        &refusal,
        &[
            (
                "early_scan_code",
                JsonFieldVal::U64(u64::from(early_scan.code())),
            ),
            (
                "early_transform_code",
                JsonFieldVal::U64(u64::from(early_step.code())),
            ),
            ("verified_at_origin", JsonFieldVal::Bool(retried)),
        ],
    )
}

// ============================================================================
// Hard-Rule Probe: `340 ReservedActByAgent` + Unrepresentable `ActRecord`
// ============================================================================

fn step_refuse_340(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let reg_rel = parse_flag(args, "--registers")
        .unwrap_or_else(|| "wp13/bd049-registers.json".to_owned());
    let reg_doc = match load_handoff_json(world_dir, &reg_rel, "BD-049 registers") {
        Ok(v) => v,
        Err(resp) => return resp,
    };
    let u1_id = RemainsUnitId::mint(json_u64(&reg_doc, "unit1_id").unwrap_or(13_001));
    let registry = match load_reserved_registry(repo_root) {
        Ok(r) => r,
        Err(detail) => return catalog_refusal_json(526, &detail, &[]),
    };
    let checked_rows = match verify_no_agent_action_class_for_any_registry_row(&registry) {
        Ok(n) => n,
        Err(err) => return custody_refusal_json(&err, &[]),
    };
    let authz = match AuthzEngine::new(registry) {
        Ok(a) => a,
        Err(errs) => return catalog_refusal_json(526, &format!("AuthzEngine error: {errs:?}"), &[]),
    };
    let sim_world = sim_world_ref(world_id);
    let effect = AgentEffect {
        effect_id: sim_digest(b"wp13-agent-340", seed, u1_id.as_u64()),
        world: sim_world,
        subject: SubjectId::Unit(u1_id),
        action_class: AgentActionClass::R0,
        intent: "agent_attempt_disposition_release".to_owned(),
        packet_digest: sim_digest(b"wp13-pkt-340", seed, u1_id.as_u64()),
    };
    let mut sink = VecAuthzTraceSink::new();
    match authz.refuse_agent_reserved_act(
        &effect,
        "DispositionReleased",
        "US-TX",
        Some("retort"),
        &mut sink,
    ) {
        Err(err) if err.code() == 340 => {
            let fix = err.fix();
            let detail = err.to_string();
            let body = format!(
                "{{\
\"ok\":false,\
\"exit_code\":{},\
\"refusal_code\":\"FDCARE-REF-340\",\
\"refusal_fix\":\"{}\",\
\"act_id\":\"DispositionReleased\",\
\"reserved_acts_audited\":{},\
\"gate_custody_00_clauses\":{},\
\"custody_harm_margin\":{},\
\"detail\":\"{}\"\
}}\n",
                err.exit_code(),
                json_escape(&fix),
                checked_rows,
                gate_custody_00_proofs::ALL_TEN_CLAUSE_NAMES.len(),
                CUSTODY_HARM_MARGIN,
                json_escape(&detail),
            );
            (i32::from(err.exit_code()), body, format!("{detail}\n"))
        }
        other => unexpected_refusal(340, &format!("{other:?}")),
    }
}

// ============================================================================
// Bounded Append-Only Proptest & Crash-Republish Helpers (BD-049 Done-When)
// ============================================================================

/// Check both append orders at a single instant, reusing one operation
/// and one lineage event. Only the scan-first batch may publish records.
fn check_division_order(
    engine: &mut RegisterLedgerEngine,
    store: &mut InMemoryFaultStore,
    op: OperationId,
    split: RegisterPayload,
    scan: RegisterPayload,
    recorded: RecordTime,
) -> Result<(), String> {
    let mut sink = NoopTraceSink;
    let anchor = engine
        .snapshot_anchor(store, &mut sink)
        .map_err(|e| e.to_string())?;
    let mut batch = [split, scan];
    for attempt in [&batch[..1], &batch[..]] {
        match engine.commit_batch(store, op, attempt, recorded.clone(), &mut sink) {
            Err(e) if (e.code(), e.exit_code()) == (124, 3) => {}
            Err(e) => return Err(format!("expected 124 before the scan, got {e}")),
            Ok(_) => return Err("divided an unverified parent".to_owned()),
        }
        if engine
            .snapshot_anchor(store, &mut sink)
            .map_err(|e| e.to_string())?
            != anchor
        {
            return Err("refused division changed the ledger".to_owned());
        }
    }
    batch.swap(0, 1);
    let receipt = engine
        .commit_batch(store, op, &batch, recorded, &mut sink)
        .map_err(|e| e.to_string())?;
    if receipt.published_records.len() != batch.len() {
        return Err("failed to publish both scan and division".to_owned());
    }
    Ok(())
}

fn run_bounded_append_only_sweep(seed_base: u64, tenant: &TenantId) -> Result<u64, String> {
    const TRIALS: u64 = 12;
    const OPS_PER_TRIAL: u64 = 12;
    const KEY: [u32; 2] = [0x0013_CAFE, 0xFDC0_0013];

    let op_id = OperatorId::mint(WP13_OPERATOR_ID);
    let site = SiteId::mint(WP13_SITE_ID);
    let mut lsink = NoopTraceSink;

    for trial in 0..TRIALS {
        let t_seed = seed_base.wrapping_mul(31).wrapping_add(trial);
        let mut store = InMemoryFaultStore::new(&derive_key_seed(t_seed));
        let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
        let mut prev_prefixes: BTreeMap<CellId, Vec<(u64, Digest32)>> = BTreeMap::new();

        let case1 = ProviderCaseId::new(op_id, CaseId::mint(1));
        let dec1 = sim_decedent_key(t_seed, 1);
        let u1 = RemainsUnitId::mint(1);
        let tag1 = sim_tag_digest(t_seed, 1);
        let space1 = SpaceId::new(site, SectionId::mint(1), 1);
        let contract1 = ContractId::mint(1);
        let trust1 = TrustId::mint(1);
        let ed = EditionId::mint(WP13_ACTIVE_EDITION).map_err(|e| e.to_string())?;

        for step in 0..OPS_PER_TRIAL {
            let [r0, _, _, _] = philox4x32_10([step as u32, t_seed as u32, 0, 0], KEY);
            let at = DcInstant::from_micros(WP13_BASE_MICROS + (step as i64) * 60_000_000);
            let rec_time = sim_record_time(at.as_micros());
            let (payload, expect_ok) = match step {
                0 => (
                    RegisterPayload::Case(CaseEvent::OpenEpisode {
                        provider_case: case1,
                        site,
                        decedent: dec1,
                        channel: CaseChannel::AtNeed,
                        authorizing_role: sim_role("authorizing_agent"),
                        opened_at: at,
                    }),
                    true,
                ),
                1 => (
                    RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                        event_id: LineageEventId::mint(1),
                        unit: u1,
                        provider_case: case1,
                        decedent: dec1,
                        form: RemainsForm::Body,
                        tag: tag1,
                        location: CustodyLocation {
                            site,
                            bay: ResourceId::mint(1),
                            refrigerated: true,
                        },
                        holder: sim_role("licensed_director"),
                        destination_digest: None,
                        stage1_act_ref: sim_digest(b"pt-s1", t_seed, step),
                        at,
                    }),
                    true,
                ),
                2 => (
                    RegisterPayload::Space(SpaceEvent::DevelopSpace {
                        space: space1,
                        capacity: 2,
                        project_id: 1,
                        at,
                    }),
                    true,
                ),
                3 => (
                    RegisterPayload::Contract(ContractEvent::ExecuteContract {
                        contract: contract1,
                        operator: op_id,
                        purchaser: sim_party_key(t_seed, 1),
                        beneficiary: sim_party_key(t_seed, 2),
                        edition: ed.clone(),
                        price_list: PriceListDigest::from_digest(sim_digest(b"pt-gpl", t_seed, 1)),
                        contract_total: usd_positive(300_000),
                        cohort: CohortKey::mint("2026Q2-75_84-M-TRUST")
                            .map_err(|e| e.to_string())?,
                        act_ref: sim_digest(b"pt-cexec", t_seed, 1),
                        at,
                    }),
                    true,
                ),
                4 => (
                    RegisterPayload::Trust(TrustEvent::EstablishTrust {
                        trust: trust1,
                        kind: TrustKindTag::PreneedFuneral,
                        site,
                        edition: ed.clone(),
                        trustee_role: sim_role("corporate_trustee"),
                        currency: FaUnitRef::usd(),
                        at,
                    }),
                    true,
                ),
                5 if r0.is_multiple_of(2) => (
                    // Invalid duplicate episode -> must refuse 120 and leave all chains unchanged.
                    RegisterPayload::Case(CaseEvent::OpenEpisode {
                        provider_case: ProviderCaseId::new(op_id, CaseId::mint(99)),
                        site,
                        decedent: dec1,
                        channel: CaseChannel::AtNeed,
                        authorizing_role: sim_role("authorizing_agent"),
                        opened_at: at,
                    }),
                    false,
                ),
                6 => (
                    // Invalid self-loop lineage -> must refuse 754 and leave all chains unchanged.
                    RegisterPayload::Custody(CustodyEvent::RecordLineageEdge {
                        event_id: LineageEventId::mint(700 + step),
                        parent: u1,
                        child: u1,
                        act_ref: sim_digest(b"pt-bad", t_seed, step),
                        at,
                    }),
                    false,
                ),
                7 => (
                    RegisterPayload::Custody(CustodyEvent::SplitUnit {
                        event_id: LineageEventId::mint(2),
                        parent: u1,
                        children: vec![
                            SplitChildSpec {
                                unit: RemainsUnitId::mint(2),
                                tag: sim_tag_digest(t_seed, 2),
                                destination_digest: sim_digest(b"pt-urn", t_seed, 2),
                            },
                            SplitChildSpec {
                                unit: RemainsUnitId::mint(3),
                                tag: sim_tag_digest(t_seed, 3),
                                destination_digest: sim_digest(b"pt-urn", t_seed, 3),
                            },
                        ],
                        act_ref: sim_digest(b"pt-split", t_seed, step),
                        at,
                    }),
                    true,
                ),
                8 => (
                    RegisterPayload::Space(SpaceEvent::DesignateSaleable {
                        space: space1,
                        act_ref: sim_digest(b"pt-sale", t_seed, step),
                        at,
                    }),
                    true,
                ),
                9 => (
                    RegisterPayload::Contract(ContractEvent::RecordPayment {
                        contract: contract1,
                        payment_id: step,
                        amount: usd_positive(10_000),
                        deposit_due_at: DcInstant::from_micros(
                            at.as_micros() + 30 * 24 * MICROS_PER_HOUR,
                        ),
                        at,
                    }),
                    true,
                ),
                10 => (
                    RegisterPayload::Trust(TrustEvent::RecordDeposit {
                        trust: trust1,
                        source_contract: Some(contract1),
                        source_right: None,
                        amount: usd_positive(10_000),
                        edition: ed.clone(),
                        computed_digest: sim_digest(b"pt-tdep", t_seed, step),
                        at,
                    }),
                    true,
                ),
                _ => (
                    RegisterPayload::Case(CaseEvent::UpdateStatus {
                        provider_case: case1,
                        status: CaseEpisodeStatus::DispositionScheduled,
                        recorded_at: at,
                    }),
                    true,
                ),
            };

            let op = OperationId::from_seed_and_step(t_seed, step);
            let res = if let RegisterPayload::Custody(CustodyEvent::SplitUnit { parent, .. }) =
                &payload
            {
                let scan = RegisterPayload::Custody(CustodyEvent::RecordStage2Identity {
                    unit: *parent,
                    tag: tag1,
                    act_ref: sim_digest(b"pt-parent-check", t_seed, step),
                    at,
                });
                check_division_order(&mut engine, &mut store, op, payload, scan, rec_time)
            } else {
                engine
                    .commit_event(&mut store, op, &payload, rec_time, &mut lsink)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            };
            if expect_ok {
                res.map_err(|e| format!("proptest trial {trial} step {step} failed: {e}"))?;
            } else if res.is_ok() {
                return Err(format!(
                    "proptest trial {trial} step {step} unexpectedly accepted invalid op"
                ));
            }

            // Verify monotonic append-only prefix across ALL 5 cells after every step.
            let reader = engine.reader();
            for cell in FIVE_REGISTER_CELLS {
                let recs = reader
                    .read_committed_records(&mut store, cell, &mut lsink)
                    .map_err(|e| e.to_string())?;
                let cur: Vec<(u64, Digest32)> = recs
                    .into_iter()
                    .map(|r| (r.seq, r.digest().expect("rec digest")))
                    .collect();
                if let Some(old) = prev_prefixes.get(&cell) {
                    if !expect_ok && &cur != old {
                        return Err(format!(
                            "refused op mutated {cell:?} on trial {trial} step {step}"
                        ));
                    }
                    if cur.len() < old.len() || &cur[..old.len()] != old.as_slice() {
                        return Err(format!(
                            "append-only prefix violated on {cell:?} trial {trial} step {step}"
                        ));
                    }
                }
                prev_prefixes.insert(cell, cur);
            }
        }

        engine
            .verify_all_cells(&mut store, &mut lsink)
            .map_err(|e| e.to_string())?;
        let anchor = engine
            .snapshot_anchor(&mut store, &mut lsink)
            .map_err(|e| e.to_string())?;
        engine
            .verify_bit_identical_replay(&mut store, &anchor, &mut lsink)
            .map_err(|e| e.to_string())?;
    }

    Ok(TRIALS)
}

fn run_atomic_crash_republish_check(seed: u64, tenant: &TenantId) -> Result<bool, String> {
    let mut store = InMemoryFaultStore::new(&derive_key_seed(seed ^ 0x55AA));
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant.clone(), 1);
    let mut lsink = NoopTraceSink;
    let op_id = OperatorId::mint(WP13_OPERATOR_ID);
    let site = SiteId::mint(WP13_SITE_ID);
    let case1 = ProviderCaseId::new(op_id, CaseId::mint(501));
    let dec1 = sim_decedent_key(seed, 501);
    let at = DcInstant::from_micros(WP13_BASE_MICROS);
    let rec_time = sim_record_time(at.as_micros());

    let batch = vec![
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: case1,
            site,
            decedent: dec1,
            channel: CaseChannel::AtNeed,
            authorizing_role: sim_role("authorizing_agent"),
            opened_at: at,
        }),
        RegisterPayload::Custody(CustodyEvent::IntakeUnit {
            event_id: LineageEventId::mint(501),
            unit: RemainsUnitId::mint(501),
            provider_case: case1,
            decedent: dec1,
            form: RemainsForm::Body,
            tag: sim_tag_digest(seed, 501),
            location: CustodyLocation {
                site,
                bay: ResourceId::mint(1),
                refrigerated: true,
            },
            holder: sim_role("licensed_director"),
            destination_digest: None,
            stage1_act_ref: sim_digest(b"crash-s1", seed, 501),
            at,
        }),
    ];

    let op = OperationId::from_seed_and_step(seed ^ 0x55AA, 1);
    let crash_res = engine.commit_batch_with_crash_after_publishes(
        &mut store,
        op,
        &batch,
        rec_time,
        1,
        &mut lsink,
    );
    if crash_res.is_ok() {
        return Err("expected crash injection after 1 publish".to_owned());
    }
    let recovery = engine
        .recover_and_republish(&mut store, &mut lsink)
        .map_err(|e| e.to_string())?;
    let heads = engine
        .verify_all_cells(&mut store, &mut lsink)
        .map_err(|e| e.to_string())?;
    let anchor = engine
        .snapshot_anchor(&mut store, &mut lsink)
        .map_err(|e| e.to_string())?;
    let (_, view) = engine
        .verify_bit_identical_replay(&mut store, &anchor, &mut lsink)
        .map_err(|e| e.to_string())?;

    let both_present = heads
        .get(&RegisterCellKind::Case)
        .and_then(|h| h.as_ref())
        .is_some()
        && heads
            .get(&RegisterCellKind::Custody)
            .and_then(|h| h.as_ref())
            .is_some()
        && view.state.cases.contains_key(&case1)
        && view.state.units.contains_key(&RemainsUnitId::mint(501))
        && recovery.republished_writes >= 1;
    Ok(both_present)
}

// ============================================================================
// Shared Persistence, Refusal, Parsing & Formatting Helpers
// ============================================================================

fn reopen_persisted_projection(
    world_dir: &Path,
    reg_doc: &JsonValue,
    seed: u64,
) -> Result<(WorldRegisterProjection, CommittedHead, CommittedHead), (i32, String, String)> {
    let ledger_rel = json_str(reg_doc, "ledger_dir")
        .ok_or_else(|| catalog_refusal_json(248, "BD-049 handoff missing ledger_dir", &[]))?;
    let ledger_full = resolve_sandbox_rel(world_dir, ledger_rel)
        .map_err(|detail| catalog_refusal_json(248, &detail, &[]))?;
    if !ledger_full.join("cells").is_dir() {
        return Err(catalog_refusal_json(
            248,
            &format!("persisted WP-13 ledger directory '{}' missing", ledger_rel),
            &[],
        ));
    }
    let key_seed = derive_key_seed(seed);
    let mut store = Wp13FsStore::open(ledger_full, &key_seed)
        .map_err(|err| ledger_refusal_json(&err, &[]))?;
    let tenant = TenantId::mint(WP13_TENANT_SLUG)
        .map_err(|e| catalog_refusal_json(248, &format!("invalid tenant id: {e}"), &[]))?;
    let engine = RegisterLedgerEngine::new(WorldKind::Sim, tenant, 1);
    let mut lsink = NoopTraceSink;
    let heads = engine
        .verify_all_cells(&mut store, &mut lsink)
        .map_err(|err| ledger_refusal_json(&err, &[]))?;
    let anchor = engine
        .snapshot_anchor(&mut store, &mut lsink)
        .map_err(|err| ledger_refusal_json(&err, &[]))?;
    let (_, view) = engine
        .verify_bit_identical_replay(&mut store, &anchor, &mut lsink)
        .map_err(|err| register_ledger_error_json(&err, &[]))?;
    let head = |kind| {
        let head = heads
            .get(&kind)
            .copied()
            .flatten()
            .ok_or_else(|| catalog_refusal_json(248, "missing persisted register head", &[]))?;
        if view.high_water_mark.hwm(head.cell) != Some((head.seq, head.digest)) {
            return Err(catalog_refusal_json(
                235,
                "register head disagrees with replay",
                &[],
            ));
        }
        Ok(head)
    };
    let case = head(RegisterCellKind::Case)?;
    let custody = head(RegisterCellKind::Custody)?;
    Ok((view.state, case, custody))
}

fn load_reserved_registry(repo_root: &Path) -> Result<ReservedActRegistry, String> {
    let acts_raw = fs::read_to_string(repo_root.join("registries/reserved_acts.toml"))
        .map_err(|e| format!("failed reading registries/reserved_acts.toml: {e}"))?;
    let il_raw = fs::read_to_string(repo_root.join("registries/interlocks.toml"))
        .map_err(|e| format!("failed reading registries/interlocks.toml: {e}"))?;
    ReservedActRegistry::from_toml(&acts_raw, &il_raw)
        .map_err(|e| format!("failed parsing reserved_acts/interlocks: {e:?}"))
}

fn verify_gate_custody_00_record(repo_root: &Path) -> Result<bool, String> {
    let raw = fs::read_to_string(repo_root.join("gate_records/GATE-CUSTODY-00.toml"))
        .map_err(|e| e.to_string())?;
    let parsed = parse_toml(&raw).map_err(|e| format!("{e:?}"))?;
    let gate_ok = parsed
        .get("gate")
        .and_then(TomlValue::as_table)
        .is_some_and(|t| {
            t.get("id").and_then(TomlValue::as_str) == Some("GATE-CUSTODY-00")
                && t.get("outcome").and_then(TomlValue::as_str) == Some("Passed")
        });
    let ka_ok = parsed
        .get("ka_dc_8")
        .and_then(TomlValue::as_table)
        .is_some_and(|t| {
            t.get("id").and_then(TomlValue::as_str) == Some("KA-DC-8")
                && t.get("custody_harm_margin").and_then(TomlValue::as_i128) == Some(0)
                && t.get("outcome").and_then(TomlValue::as_str) == Some("Passed")
        });
    Ok(gate_ok && ka_ok)
}

enum JsonFieldVal {
    Bool(bool),
    U64(u64),
    Str(String),
}

fn catalog_refusal_json(
    code: u16,
    detail: &str,
    extra: &[(&str, JsonFieldVal)],
) -> (i32, String, String) {
    let cat = RefusalCatalog::embedded_m0();
    let (exit_code, fix_hint) = RefusalCode::new(code)
        .and_then(|rc| {
            let ctx = RaiseContext::new(
                detail.to_owned(),
                Locator::resource("wp13", "xtask::wp13"),
                RefusalBasis::EpistemicRule {
                    rule: format!("wp13-m0-refusal-{code}"),
                },
            );
            cat.raise(rc, ctx).ok()
        })
        .map_or_else(
            || (3u8, format!("inspect FDCARE-REF-{code}")),
            |r| (r.exit().as_u8(), r.fix_hint().to_owned()),
        );
    let mut body = format!(
        "{{\"ok\":false,\"exit_code\":{exit_code},\"refusal_code\":\"FDCARE-REF-{code}\",\"refusal_fix\":\"{}\",\"detail\":\"{}\"",
        json_escape(&fix_hint),
        json_escape(detail),
    );
    for (k, v) in extra {
        body.push_str(",\"");
        body.push_str(&json_escape(k));
        body.push_str("\":");
        match v {
            JsonFieldVal::Bool(b) => body.push_str(if *b { "true" } else { "false" }),
            JsonFieldVal::U64(n) => body.push_str(&n.to_string()),
            JsonFieldVal::Str(s) => {
                body.push('"');
                body.push_str(&json_escape(s));
                body.push('"');
            }
        }
    }
    body.push_str("}\n");
    (i32::from(exit_code), body, format!("{detail}\n"))
}

fn register_refusal_json(
    err: &fdcare_world::registers::RegisterRefusal,
    extra: &[(&str, JsonFieldVal)],
) -> (i32, String, String) {
    catalog_refusal_json(err.code(), &err.to_string(), extra)
}

fn custody_refusal_json(
    err: &fdcare_world::custody::CustodyRefusal,
    extra: &[(&str, JsonFieldVal)],
) -> (i32, String, String) {
    catalog_refusal_json(err.code(), &err.to_string(), extra)
}

fn ledger_refusal_json(
    err: &LedgerRefusal,
    extra: &[(&str, JsonFieldVal)],
) -> (i32, String, String) {
    catalog_refusal_json(err.code(), &err.to_string(), extra)
}

fn register_ledger_error_json(
    err: &RegisterLedgerError,
    extra: &[(&str, JsonFieldVal)],
) -> (i32, String, String) {
    catalog_refusal_json(err.code(), &err.to_string(), extra)
}

fn unexpected_refusal(expected_code: u16, observed: &str) -> (i32, String, String) {
    let msg = format!("expected FDCARE-REF-{expected_code}, observed: {observed}");
    (
        8,
        format!("{{\"ok\":false,\"detail\":\"{}\"}}\n", json_escape(&msg)),
        format!("{msg}\n"),
    )
}

fn load_handoff_json(
    world_dir: &Path,
    rel: &str,
    label: &str,
) -> Result<JsonValue, (i32, String, String)> {
    let full = resolve_sandbox_rel(world_dir, rel)
        .map_err(|detail| catalog_refusal_json(248, &detail, &[]))?;
    let raw = fs::read_to_string(&full).map_err(|e| {
        catalog_refusal_json(
            248,
            &format!("missing upstream {label} handoff '{rel}': {e}"),
            &[],
        )
    })?;
    parse_json(raw.trim()).map_err(|e| {
        catalog_refusal_json(
            248,
            &format!("invalid JSON in {label} handoff '{rel}': {e}"),
            &[],
        )
    })
}

fn resolve_sandbox_rel(world_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if p.is_absolute()
        || p.components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(format!(
            "sandbox path '{rel}' must be relative without '..' traversal"
        ));
    }
    Ok(world_dir.join(p))
}

fn write_sandbox_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed creating parent dir {}: {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("failed writing {}: {e}", path.display()))
}

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == flag {
            return args.get(i + 1).cloned();
        }
        if let Some(rest) = args[i].strip_prefix(flag)
            && let Some(val) = rest.strip_prefix('=')
        {
            return Some(val.to_owned());
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn is_real_world_id(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    lower == "real"
        || lower.starts_with("real-")
        || lower.starts_with("real:")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod-")
        || lower.starts_with("prod:")
        || lower.starts_with("prod_")
}

fn derive_key_seed(seed: u64) -> Vec<u8> {
    let mut h = Blake3::new();
    h.update(b"FDCARE-WP13-M0-KEY-SEED-V1\0");
    h.update(&seed.to_le_bytes());
    h.finalize().0.to_vec()
}

fn sim_record_time(us: i64) -> RecordTime {
    RecordTime::new(us, "sim_virtual_clock", 0).expect("valid sim RecordTime")
}

fn sim_decedent_key(seed: u64, idx: u64) -> TenantDecedentKey {
    let mut nonce = [0u8; 32];
    nonce[..8].copy_from_slice(&seed.to_le_bytes());
    nonce[8..16].copy_from_slice(&idx.to_le_bytes());
    TenantDecedentKey::derive_from_salt_and_nonce(&[0x13u8; 32], &nonce)
}

fn sim_party_key(seed: u64, idx: u64) -> TenantPartyKey {
    let mut nonce = [0u8; 32];
    nonce[..8].copy_from_slice(&seed.to_le_bytes());
    nonce[8..16].copy_from_slice(&idx.to_le_bytes());
    TenantPartyKey::derive_from_salt_and_nonce(&[0x23u8; 32], &nonce)
}

fn sim_tag_digest(seed: u64, idx: u64) -> TagDigest {
    let mut buf = [0u8; 20];
    buf[..4].copy_from_slice(b"WP13");
    buf[4..12].copy_from_slice(&seed.to_le_bytes());
    buf[12..20].copy_from_slice(&idx.to_le_bytes());
    TagDigest::from_digest(Digest32::blake3(&buf))
}

fn sim_digest(tag: &[u8], a: u64, b: u64) -> Digest32 {
    let mut h = Blake3::new();
    h.update(tag);
    h.update(&a.to_le_bytes());
    h.update(&b.to_le_bytes());
    Digest32::from_bytes(h.finalize().0)
}

fn sim_role(slug: &str) -> RoleId {
    RoleId::mint(slug).expect("valid synthetic RoleId")
}

fn usd_positive(cents: i128) -> PositiveMoney {
    PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), cents)).expect("positive USD cents")
}

fn sim_world_ref(world_id: &str) -> WorldRef {
    let instance = WorldInstance::mint(world_id)
        .unwrap_or_else(|_| WorldInstance::mint(WP13_DEFAULT_WORLD_ID).expect("valid world"));
    WorldRef::new(WorldKind::Sim, instance)
}

fn json_str<'a>(val: &'a JsonValue, key: &str) -> Option<&'a str> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Str(s)) = map.get(key)
    {
        return Some(s.as_str());
    }
    None
}

fn json_u64(val: &JsonValue, key: &str) -> Option<u64> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Int(n)) = map.get(key)
    {
        return u64::try_from(*n).ok();
    }
    None
}

fn json_i64(val: &JsonValue, key: &str) -> Option<i64> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Int(n)) = map.get(key)
    {
        return i64::try_from(*n).ok();
    }
    None
}

fn json_bool(val: &JsonValue, key: &str) -> Option<bool> {
    if let JsonValue::Object(map) = val
        && let Some(JsonValue::Bool(b)) = map.get(key)
    {
        return Some(*b);
    }
    None
}

/// Spawn the selected `fdcare` binary on
/// `fdcare why <code> --json` and normalize both pre-BD-055
/// top-level JSON and post-BD-055 `FMT-ENV-1` (`/data/why`) payloads deterministically.
fn step_fdcare_why(
    args: &[String],
    repo_root: &Path,
    fdcare_bin_override: Option<&Path>,
) -> (i32, String, String) {
    let Some(code_str) = parse_flag(args, "--code") else {
        return (2, String::new(), "missing --code <u16>\n".to_owned());
    };
    let bin = match crate::refusals::selected_fdcare_bin(repo_root, fdcare_bin_override) {
        Ok(bin) => bin,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("resolve fdcare bin failed: {e}\n"),
            );
        }
    };
    let out = match crate::refusals::fdcare_command(&bin)
        .args(["why", &code_str, "--json"])
        .current_dir(repo_root)
        .output()
    {
        Ok(o) => o,
        Err(e) => return (5, String::new(), format!("spawn fdcare failed: {e}\n")),
    };
    let status_code = out.status.code().unwrap_or(5);
    let raw_stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let raw_stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if status_code != 0 {
        return (status_code, raw_stdout, raw_stderr);
    }
    match normalize_fdcare_why_payload(raw_stdout.trim()) {
        Ok(normalized) => (0, normalized, String::new()),
        Err(err) => (8, String::new(), format!("{err}\n")),
    }
}

fn json_int_or_str_i64(val: &JsonValue, key: &str) -> Result<i64, String> {
    match val {
        JsonValue::Object(map) => match map.get(key) {
            Some(JsonValue::Int(n)) => i64::try_from(*n).map_err(|e| e.to_string()),
            Some(JsonValue::Str(s)) => s
                .parse::<i64>()
                .map_err(|e| format!("non-integer '{key}': {e}")),
            _ => Err(format!("missing integer/string field '{key}'")),
        },
        _ => Err("expected JSON object".to_owned()),
    }
}

fn normalize_fdcare_why_payload(raw_json: &str) -> Result<String, String> {
    let parsed = parse_json(raw_json).map_err(|e| format!("invalid fdcare why JSON: {e}"))?;
    let target = match &parsed {
        JsonValue::Object(root) => match root.get("data") {
            Some(JsonValue::Object(data)) => data.get("why").unwrap_or(&parsed),
            _ => &parsed,
        },
        _ => &parsed,
    };
    let id = json_str(target, "id").ok_or_else(|| "fdcare why missing id".to_owned())?;
    let code = json_int_or_str_i64(target, "code")?;
    let name = json_str(target, "name").ok_or_else(|| "fdcare why missing name".to_owned())?;
    let family =
        json_str(target, "family").ok_or_else(|| "fdcare why missing family".to_owned())?;
    let exit = json_int_or_str_i64(target, "exit")?;
    let fix_hint =
        json_str(target, "fix_hint").ok_or_else(|| "fdcare why missing fix_hint".to_owned())?;
    let recovery_class = json_str(target, "recovery_class")
        .or_else(|| {
            if let JsonValue::Object(map) = target
                && let Some(rec) = map.get("recovery")
            {
                return json_str(rec, "class");
            }
            None
        })
        .ok_or_else(|| "fdcare why missing recovery_class / recovery.class".to_owned())?;

    Ok(format!(
        "{{\"ok\":true,\"command\":\"fdcare-why\",\"id\":\"{}\",\"code\":{code},\"name\":\"{}\",\"family\":\"{}\",\"exit\":{exit},\"recovery_class\":\"{}\",\"fix_hint\":\"{}\"}}\n",
        json_escape(id),
        json_escape(name),
        json_escape(family),
        json_escape(recovery_class),
        json_escape(fix_hint),
    ))
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn funding_checks_bind_the_issue_instant_and_public_seed() {
        let checks = |seed| {
            funding_checks(seed)
                .into_iter()
                .map(|(path, value)| (path.to_string(), value))
                .collect::<BTreeMap<_, _>>()
        };
        let first = checks(WP13_DEFAULT_SEED);
        let other = checks(29);
        assert_eq!(first.len(), 5);
        assert_eq!(first, checks(WP13_DEFAULT_SEED));
        assert_ne!(first["/funding/sale"], first["/funding/rejected_sale"]);
        for key in [
            "/funding/sale",
            "/funding/rejected_sale",
            "/funding/deposit",
        ] {
            assert_ne!(first[key], other[key], "{key}");
        }
        for key in ["/funding/alternate_input", "/funding/fix"] {
            assert_eq!(first[key], other[key], "{key}");
        }
    }

    #[test]
    fn wp13_positive_handoff_and_cross_component_negatives_work_end_to_end() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf();
        let tmp = std::env::temp_dir().join(format!(
            "fdcare-wp13-unit-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).expect("create tmp");

        let (c1, out1, err1) = execute_wp13_subcommand_in_sandbox(
            &[
                "bd049-registers".to_owned(),
                "--out".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c1, 0, "bd049-registers failed: stdout={out1} stderr={err1}");
        assert!(tmp.join("wp13/bd049-registers.json").is_file());

        // The authentic ledger and the legacy digest remain intact in every trial.
        // A refused handoff must not consume the give leg or block the real retry.
        let original = fs::read_to_string(tmp.join("wp13/bd049-registers.json"))
            .expect("BD-049 handoff bytes");
        let doc = parse_json(original.trim()).expect("BD-049 registers");
        let v2 = json_str(&doc, "projection_digest_v2").expect("custody constraints");
        let legacy = json_str(&doc, "projection_digest").expect("legacy projection");
        assert_ne!(v2, legacy);
        let at = json_i64(&doc, "intake_micros").expect("intake time");
        let fields = doc.as_object().expect("handoff object");
        let mismatch = (8, "FDCARE-REF-235");
        let missing = (3, "FDCARE-REF-248");
        let late = JsonValue::Int(i128::from(at) + 1);
        for (key, value, (exit, refusal)) in [
            (
                "projection_digest_v2",
                Some(JsonValue::str(legacy)),
                mismatch,
            ),
            ("projection_digest_v2", None, mismatch),
            ("replay_combined_digest", Some(JsonValue::str(v2)), mismatch),
            ("intake_micros", Some(late), mismatch),
            ("intake_micros", None, mismatch),
            ("unit2_id", Some(fields["unit1_id"].clone()), mismatch),
            ("case2_id", Some(fields["case1_id"].clone()), mismatch),
            ("operator_id", None, mismatch),
            ("unit1_id", None, missing),
            ("contract_id", None, missing),
        ] {
            let mut trial = fields.clone();
            let kind = if value.is_some() { "changed" } else { "absent" };
            let name = format!("wp13/{key}-{kind}.json");
            if let Some(value) = value {
                trial.insert(key.to_owned(), value);
            } else {
                trial.remove(key);
            }
            assert_ne!(&trial, fields);
            let altered = JsonValue::Object(trial).to_canonical_json();
            write_sandbox_file(&tmp.join(&name), altered.as_bytes()).expect("altered handoff");
            let (code, out, err) = execute_wp13_subcommand_in_sandbox(
                &[
                    "bd050-custody".to_owned(),
                    "--registers".to_owned(),
                    name.clone(),
                ],
                &repo_root,
                &tmp,
                WP13_DEFAULT_WORLD_ID,
                WP13_DEFAULT_SEED,
                None,
            );
            assert_eq!(code, exit, "{name}: {out} {err}");
            let refused = parse_json(out.trim()).expect("handoff refusal");
            assert_eq!(json_str(&refused, "refusal_code"), Some(refusal));
            if key == "unit1_id" || (key == "intake_micros" && kind == "changed") {
                for trial in [120, 121, 122, 126, 127, 750] {
                    let (observed, out, err) = execute_wp13_subcommand_in_sandbox(
                        &[
                            format!("neg-refusal-{trial}"),
                            "--registers".to_owned(),
                            name.clone(),
                        ],
                        &repo_root,
                        &tmp,
                        WP13_DEFAULT_WORLD_ID,
                        WP13_DEFAULT_SEED,
                        None,
                    );
                    assert_eq!(observed, exit, "{name} trial {trial}: {out} {err}");
                    let rejected = parse_json(out.trim()).expect("invalid trial input");
                    assert_eq!(
                        json_str(&rejected, "refusal_code"),
                        Some(refusal),
                        "{name} trial {trial}"
                    );
                }
            }
            assert!(!tmp.join("wp13/give-leg-signed.json").exists());
            assert!(!tmp.join("wp13/bd050-custody.json").exists());
        }

        let (c2, out2, err2) = execute_wp13_subcommand_in_sandbox(
            &[
                "bd050-custody".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
                "--out".to_owned(),
                "wp13/bd050-custody.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c2, 0, "bd050-custody failed: stdout={out2} stderr={err2}");
        let handoff = parse_json(out2.trim()).expect("BD-050 custody evidence");
        assert_eq!(json_u64(&handoff, "successor_give_code"), Some(126));
        assert_eq!(json_u64(&handoff, "successor_move_code"), Some(120));
        assert_eq!(json_u64(&handoff, "successor_reopened_prefixes"), Some(4));
        assert_eq!(json_u64(&handoff, "observed_tag_code"), Some(121));
        assert_eq!(json_u64(&handoff, "observed_tag_exit"), Some(3));
        assert_eq!(json_u64(&handoff, "reused_confirmation_code"), Some(121));
        assert_eq!(json_u64(&handoff, "reused_confirmation_exit"), Some(3));
        assert_eq!(json_u64(&handoff, "observed_tag_held_bays"), Some(2));
        assert_eq!(json_u64(&handoff, "observed_tag_released_bays"), Some(1));
        let held = json_str(&handoff, "observed_tag_held_anchor").unwrap();
        let released = json_str(&handoff, "observed_tag_released_anchor").unwrap();
        assert_eq!((held.len(), released.len()), (64, 64));
        assert_ne!(held, released);
        let (after, _, _) = reopen_persisted_projection(&tmp, &doc, WP13_DEFAULT_SEED)
            .expect("cold replay of both original legs");
        assert_eq!(
            json_str(&handoff, "post_projection_digest_v3"),
            Some(after.state_digest_v3().to_hex().as_str())
        );
        let mut wrong_time = after.clone();
        let first = verified_intake(&doc, &after).unwrap().first;
        wrong_time.units.get_mut(&first.unit).unwrap().custody_since = first.origin_at;
        assert_eq!(after.state_digest_v2(), wrong_time.state_digest_v2());
        assert_ne!(after.state_digest_v3(), wrong_time.state_digest_v3());
        let mut stale_time = handoff.as_object().unwrap().clone();
        stale_time.insert(
            "post_projection_digest_v3".to_owned(),
            JsonValue::str(wrong_time.state_digest_v3().to_hex()),
        );
        write_sandbox_file(
            &tmp.join("wp13/early.json"),
            JsonValue::Object(stale_time).to_canonical_json().as_bytes(),
        )
        .unwrap();
        let (exit, out, _) = step_neg_tampered_give_342(
            &["--custody".to_owned(), "wp13/early.json".to_owned()],
            &tmp,
            WP13_DEFAULT_SEED,
        );
        assert_eq!(exit, 8, "{out}");
        assert!(out.contains("FDCARE-REF-235"));
        for key in [
            "early_signed_code",
            "early_register_code",
            "zero_window_signed_code",
            "zero_window_register_code",
        ] {
            assert_eq!(json_u64(&handoff, key), Some(126), "{key}");
        }
        for key in [
            "early_signed_exit",
            "early_register_exit",
            "zero_window_signed_exit",
            "zero_window_register_exit",
        ] {
            assert_eq!(json_u64(&handoff, key), Some(3), "{key}");
        }
        for key in [
            "early_anchor_unchanged",
            "transfer_completed",
            "receive_replayed",
        ] {
            assert_eq!(json_bool(&handoff, key), Some(true), "{key}");
        }
        assert_eq!(json_u64(&handoff, "case_links_count"), Some(1));
        assert!(tmp.join("wp13/bd050-custody.json").is_file());
        assert!(tmp.join("wp13/give-leg-signed.json").is_file());

        let (c122, out122, err122) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-122".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c122, 3, "122 holding clock failed: {out122} {err122}");
        let clock = parse_json(out122.trim()).expect("WP-13 holding clock");
        assert_eq!(json_str(&clock, "refusal_code"), Some("FDCARE-REF-122"));
        assert_eq!(json_u64(&clock, "over_limit_code"), Some(122));
        assert_eq!(json_bool(&clock, "released_at_limit"), Some(true));
        assert_eq!(
            json_str(&clock, "signed_terminal_due_us"),
            Some((at + 25 * MICROS_PER_HOUR).to_string().as_str())
        );

        let (c124, out124, err124) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-124".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c124, 3, "124 identity check failed: {out124} {err124}");
        let checks = parse_json(out124.trim()).expect("WP-13 stage-2 checks");
        assert_eq!(json_str(&checks, "refusal_code"), Some("FDCARE-REF-124"));
        assert_eq!(json_u64(&checks, "early_release_code"), Some(124));
        assert_eq!(json_u64(&checks, "early_interment_code"), Some(124));
        assert_eq!(json_bool(&checks, "released_at_scan"), Some(true));
        assert_eq!(json_u64(&checks, "unverified_split_code"), Some(124));
        assert_eq!(json_u64(&checks, "early_split_code"), Some(124));
        assert_eq!(json_bool(&checks, "split_at_scan"), Some(true));
        assert_eq!(json_u64(&checks, "unverified_children"), Some(2));

        let (c128, out128, err128) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-128".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c128, 3, "128 hold failed: {out128} {err128}");
        let objections = parse_json(out128.trim()).expect("WP-13 objections");
        assert_eq!(
            json_str(&objections, "refusal_code"),
            Some("FDCARE-REF-128")
        );
        assert_eq!(json_u64(&objections, "early_resolution_code"), Some(120));
        assert_eq!(json_u64(&objections, "backdated_release_code"), Some(128));
        assert_eq!(json_bool(&objections, "released_at_resolution"), Some(true));

        let (c129, out129, err129) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-129".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c129, 3, "129 case hold failed: {out129} {err129}");
        let holds = parse_json(out129.trim()).expect("WP-13 case holds");
        assert_eq!(json_str(&holds, "refusal_code"), Some("FDCARE-REF-129"));
        assert_eq!(json_u64(&holds, "sibling_code"), Some(129));
        assert_eq!(json_u64(&holds, "sibling_unit"), Some(13_129));
        assert_eq!(json_u64(&holds, "backdated_refusals"), Some(2));
        assert_eq!(json_u64(&holds, "release_retries"), Some(2));

        let (c752, out752, err752) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-752".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c752, 3, "752 lineage failed: {out752} {err752}");
        let lineage = parse_json(out752.trim()).expect("WP-13 lineage checks");
        assert_eq!(json_str(&lineage, "refusal_code"), Some("FDCARE-REF-752"));
        assert_eq!(json_u64(&lineage, "edge_refusals"), Some(2));
        assert_eq!(json_bool(&lineage, "returned_part_linked"), Some(true));
        assert_eq!(json_bool(&lineage, "lineage_ids_bound"), Some(true));

        let (c753, out753, err753) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-753".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c753, 3, "753 recipient check failed: {out753} {err753}");
        let recipients = parse_json(out753.trim()).expect("WP-13 recipient checks");
        assert_eq!(
            json_str(&recipients, "refusal_code"),
            Some("FDCARE-REF-753")
        );
        for key in ["transform_code", "output_release_code"] {
            assert_eq!(json_u64(&recipients, key), Some(753), "{key}");
        }
        for key in ["recipient_inherited", "correct_release"] {
            assert_eq!(json_bool(&recipients, key), Some(true), "{key}");
        }

        let (c754, out754, err754) = execute_wp13_subcommand_in_sandbox(
            &["neg-refusal-754".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c754, 3, "754 origin check failed: {out754} {err754}");
        let timing = parse_json(out754.trim()).expect("WP-13 origin checks");
        assert_eq!(json_str(&timing, "refusal_code"), Some("FDCARE-REF-754"));
        assert_eq!(json_u64(&timing, "early_scan_code"), Some(124));
        assert_eq!(json_u64(&timing, "early_transform_code"), Some(754));
        assert_eq!(json_bool(&timing, "verified_at_origin"), Some(true));

        let mut stale = handoff.as_object().expect("BD-050 handoff").clone();
        stale.insert("post_projection_digest_v2".to_owned(), JsonValue::str(v2));
        let stale = JsonValue::Object(stale).to_canonical_json();
        write_sandbox_file(&tmp.join("wp13/stale.json"), stale.as_bytes()).expect("stale handoff");
        let (stale_exit, stale_out, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-tampered-give-342".to_owned(),
                "--custody".to_owned(),
                "wp13/stale.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(stale_exit, 8, "{stale_out}");
        let rejected = parse_json(stale_out.trim()).expect("stale custody refusal");
        assert_eq!(json_str(&rejected, "refusal_code"), Some("FDCARE-REF-235"));

        let raw = fs::read_to_string(tmp.join("wp13/give-leg-signed.json")).expect("BD-050 legs");
        let transfer = parse_json(raw.trim()).expect("transfer JSON");
        let fields = transfer.as_object().expect("transfer object");
        assert_eq!(fields.len(), 14);
        for key in fields.keys() {
            let mut trial = fields.clone();
            trial.remove(key);
            assert!(read_transfer(&JsonValue::Object(trial)).is_none(), "{key}");
        }
        for key in ["tag_hex", "give_leg_digest", "recv_leg_digest", "from_role"] {
            let mut trial = fields.clone();
            let replacement = if key == "from_role" {
                "other_director".to_owned()
            } else {
                Digest32::blake3(b"altered-handoff").to_hex()
            };
            trial.insert(key.to_owned(), JsonValue::str(replacement));
            let name = format!("wp13/altered-{key}.json");
            let bytes = JsonValue::Object(trial).to_canonical_json();
            write_sandbox_file(&tmp.join(&name), bytes.as_bytes()).expect("altered transfer");
            let (code, out, err) = execute_wp13_subcommand_in_sandbox(
                &[
                    "neg-tampered-give-342".to_owned(),
                    "--give-leg".to_owned(),
                    name,
                ],
                &repo_root,
                &tmp,
                WP13_DEFAULT_WORLD_ID,
                WP13_DEFAULT_SEED,
                None,
            );
            assert_eq!(code, 8, "{key}: {out} {err}");
            let invalid = parse_json(out.trim()).expect("transfer mismatch");
            assert_eq!(json_str(&invalid, "refusal_code"), Some("FDCARE-REF-235"));
        }

        let (c342, out342, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-tampered-give-342".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
                "--custody".to_owned(),
                "wp13/bd050-custody.json".to_owned(),
                "--give-leg".to_owned(),
                "wp13/give-leg-signed.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c342, 6, "342 tamper failed: {out342}");
        assert!(out342.contains("FDCARE-REF-342"));
        assert!(out342.contains("\"case_view_uncontaminated\":true"));
        let retried = parse_json(out342.trim()).expect("transfer replay");
        assert_eq!(json_bool(&retried, "retry_matches_replay"), Some(true));

        let (c114, out114, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-clock-edition-114".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
                "--custody".to_owned(),
                "wp13/bd050-custody.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c114, 6, "114 cross-edition clock failed: {out114}");
        assert!(out114.contains("FDCARE-REF-114"));

        let (c109, out109, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-clock-calendar-109".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
                "--custody".to_owned(),
                "wp13/bd050-custody.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c109, 3, "109 calendar mismatch failed: {out109}");
        assert!(out109.contains("FDCARE-REF-109"));

        let (c108, out108, err108) = execute_wp13_subcommand_in_sandbox(
            &["neg-clock-lookahead-108".to_owned()],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c108, 3, "108 lookahead failed: {out108} {err108}");
        let cut = parse_json(out108.trim()).expect("WP-13 availability");
        assert_eq!(json_str(&cut, "refusal_code"), Some("FDCARE-REF-108"));
        assert_eq!(json_str(&cut, "cell"), Some("CELL-CUST"));
        let post_seq = json_u64(&handoff, "post_cust_head_seq").expect("custody head");
        assert!(post_seq > json_u64(&doc, "cust_head_seq").expect("initial custody head"));
        assert_eq!(json_u64(&cut, "cust_head_seq"), Some(post_seq));
        assert_eq!(json_bool(&cut, "available_at_cutoff"), Some(true));

        for probe in [
            "neg-clock-lookahead-108",
            "neg-clock-calendar-109",
            "neg-clock-edition-114",
            "neg-refusal-122",
            "neg-tampered-give-342",
            "neg-refusal-754",
        ] {
            let (code, out, err) = execute_wp13_subcommand_in_sandbox(
                &[
                    probe.to_owned(),
                    "--registers".to_owned(),
                    "wp13/intake_micros-absent.json".to_owned(),
                ],
                &repo_root,
                &tmp,
                WP13_DEFAULT_WORLD_ID,
                WP13_DEFAULT_SEED,
                None,
            );
            assert_eq!(code, 8, "{probe}: {out} {err}");
            let invalid = parse_json(out.trim()).expect("missing intake refusal");
            assert_eq!(json_str(&invalid, "refusal_code"), Some("FDCARE-REF-235"));
        }

        let (c332, out332, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-interlock-bypass-332".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
                "--custody".to_owned(),
                "wp13/bd050-custody.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c332, 7, "332 interlock bypass failed: {out332}");
        assert!(out332.contains("FDCARE-REF-332"));

        let (c340, out340, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "refuse-340".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c340, 7, "340 reserved act failed: {out340}");
        assert!(out340.contains("FDCARE-REF-340"));

        let (c142, out142, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-refusal-142".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c142, 3, "142 principal draw failed: {out142}");
        assert!(out142.contains("FDCARE-REF-142"));

        let (c175, out175, _) = execute_wp13_subcommand_in_sandbox(
            &[
                "neg-refusal-175".to_owned(),
                "--registers".to_owned(),
                "wp13/bd049-registers.json".to_owned(),
            ],
            &repo_root,
            &tmp,
            WP13_DEFAULT_WORLD_ID,
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c175, 7, "175 cohort key PII failed: {out175}");
        assert!(out175.contains("FDCARE-REF-175"));

        let (c325, out325, _) = execute_wp13_subcommand_in_sandbox(
            &["bd049-registers".to_owned()],
            &repo_root,
            &tmp,
            "real-prod-001",
            WP13_DEFAULT_SEED,
            None,
        );
        assert_eq!(c325, 7, "325 real lane guard failed: {out325}");
        assert!(out325.contains("FDCARE-REF-325"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn normalize_fdcare_why_supports_both_pre_and_post_bd055_envelopes() {
        let legacy = r#"{"id":"FDCARE-REF-342","code":342,"name":"ActPacketMismatch","family":"AUTH-STALE","exit":6,"recovery":{"class":"RefreshSnapshot","retryable":true},"fix_hint":"regenerate packet"}"#;
        let fmt_env_1 = r#"{"v":"1.0","status":"ok","data":{"why":{"id":"FDCARE-REF-342","code":"342","name":"ActPacketMismatch","family":"AUTH-STALE","exit":"6","recovery_class":"RefreshSnapshot","fix_hint":"regenerate packet"}}}"#;
        let norm_legacy = normalize_fdcare_why_payload(legacy).expect("legacy why payload");
        let norm_env = normalize_fdcare_why_payload(fmt_env_1).expect("FMT-ENV-1 why payload");
        assert_eq!(norm_legacy, norm_env);
        assert!(norm_env.contains("\"id\":\"FDCARE-REF-342\""));
        assert!(norm_env.contains("\"code\":342"));
        assert!(norm_env.contains("\"family\":\"AUTH-STALE\""));
        assert!(norm_env.contains("\"exit\":6"));
        assert!(norm_env.contains("\"recovery_class\":\"RefreshSnapshot\""));
    }
}
