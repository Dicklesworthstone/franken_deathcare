//! Section §29.6 structured-concurrency region tree, capability sets (zero `RANDOM`),
//! explicit service-handle passing (`INV-CX-5`), quiescence-checked close (`INV-CX-6`,
//! `518`), and `KernelCtl` bridge (`INV-CX-2`) over `asupersync =0.7.0` (`BD-011`).
//!
//! # Compile-time Capability Discipline (`INV-CX-2`: zero `RANDOM` anywhere)
//!
//! Every region capability set sets `RANDOM = false`. Any attempt to construct a region
//! with `RANDOM = true` or widen a capability context to gain `RANDOM` fails at compile
//! time:
//!
//! ```compile_fail
//! use asupersync::cx::cap::CapSet;
//! use fdcare_runtime::regions::assert_no_random_cap;
//!
//! type BadRandomCaps = CapSet<true, true, true, true, false>;
//! assert_no_random_cap::<BadRandomCaps>();
//! ```
//!
//! ```compile_fail
//! use asupersync::cx::Cx;
//! use asupersync::cx::cap::CapSet;
//! use fdcare_runtime::regions::ProcessCaps;
//!
//! fn try_widen_to_random(cx: &Cx<ProcessCaps>) {
//!     type WithRandom = CapSet<true, true, true, true, false>;
//!     let _bad: Cx<WithRandom> = cx.restrict::<WithRandom>();
//! }
//! ```

use std::collections::BTreeMap;
use std::time::Duration;

use asupersync::cx::Cx;
use asupersync::cx::cap::{CapMask, CapSet, CapSetRuntimeMask, SubsetOf};
use asupersync::lab::{LabConfig, LabRuntime};
use asupersync::runtime::{RootDrainOutcome, Runtime, RuntimeBuilder};
use asupersync::supervision::RestartPolicy;
use asupersync::types::{Budget, Outcome, RegionId};

use fdcare_core::ids::Digest32;
use fdcare_core::kernelctl::{
    CancelProbe, DcInstant, KernelCtl, PhiloxKey, RegisteredKernel, WorkBudget,
};
use fdcare_ledger::ledger::CellId;

use crate::guards::{RuntimeRefusal, RuntimeTraceEvent, RuntimeTraceSink};

// ============================================================================
// Type-Level Capability Sets (CapSet order: SPAWN, TIME, RANDOM, IO, REMOTE)
// ============================================================================

/// Root process region capabilities (`<1,1,0,1,0>` — never grants `RANDOM` or `REMOTE`).
pub type ProcessCaps = CapSet<true, true, false, true, false>;

/// `AuthorityRegion` capabilities (`<1,1,0,1,0>`, `rest_for_one`).
pub type AuthorityCaps = CapSet<true, true, false, true, false>;

/// `LedgerWriter{cell}*` capabilities (`<0,1,0,1,0>` per plan §29.6).
pub type LedgerWriterCaps = CapSet<false, true, false, true, false>;

/// `ObjectStore` (CAS) capabilities (`<0,0,0,1,0>` per plan §29.6).
pub type ObjectStoreCaps = CapSet<false, false, false, true, false>;

/// `ComputeRegion` capabilities (`<0,0,0,0,0>` per plan §29.6 — Cx-free kernels, zero caps).
pub type ComputeCaps = CapSet<false, false, false, false, false>;

/// `GymRegion` capabilities (`<1,1,0,1,0>`, `one_for_one`, sealer via Unix socket).
pub type GymCaps = CapSet<true, true, false, true, false>;

/// `EpisodeRegion{id}*` capabilities (`<0,1,0,1,0>`, Budget = DES ticks, Unix socket to sealer).
pub type EpisodeCaps = CapSet<false, true, false, true, false>;

/// `BridgeRegion` capabilities (`<1,1,0,1,0>` per plan §29.6 — local airlock processes).
pub type BridgeCaps = CapSet<true, true, false, true, false>;

/// `OperationsRegion` capabilities (`<1,1,0,1,0>` per plan §29.6 — CLI front door, doctor).
pub type OperationsCaps = CapSet<true, true, false, true, false>;

mod sealed_caps {
    use asupersync::cx::cap::CapSet;

    /// Sealed marker implemented ONLY for capability sets with `RANDOM = false` (`INV-CX-2`).
    pub trait SealedNoRandom {}

    impl<const S: bool, const T: bool, const I: bool, const R: bool> SealedNoRandom
        for CapSet<S, T, false, I, R>
    {
    }
}

/// Marker trait proving at compile time that a capability set NEVER grants `RANDOM` (`INV-CX-2`).
pub trait NoRandomCap: sealed_caps::SealedNoRandom + CapSetRuntimeMask {}

impl<const S: bool, const T: bool, const I: bool, const R: bool> NoRandomCap
    for CapSet<S, T, false, I, R>
{
}

/// Compile-time assertion that `C` has `RANDOM = false`.
pub const fn assert_no_random_cap<C: NoRandomCap>() {}

/// Compile-time assertion that `Child` is a monotone subset of `ProcessCaps` and grants no `RANDOM`.
pub const fn assert_valid_region_cap<Child: SubsetOf<ProcessCaps> + NoRandomCap>() {}

// Static compile-time verification of every §29.6 region capability set.
const _: () = {
    assert_valid_region_cap::<ProcessCaps>();
    assert_valid_region_cap::<AuthorityCaps>();
    assert_valid_region_cap::<LedgerWriterCaps>();
    assert_valid_region_cap::<ObjectStoreCaps>();
    assert_valid_region_cap::<ComputeCaps>();
    assert_valid_region_cap::<GymCaps>();
    assert_valid_region_cap::<EpisodeCaps>();
    assert_valid_region_cap::<BridgeCaps>();
    assert_valid_region_cap::<OperationsCaps>();
};

/// The six §29.6 register cells hosted under `AuthorityRegion` (`LedgerWriter{cell}*`).
pub const AUTHORITY_LEDGER_CELLS: [CellId; 6] = [
    CellId::Custody,
    CellId::Case,
    CellId::Space,
    CellId::Contract,
    CellId::Trust,
    CellId::FaOutbox,
];

/// Binary hosting the in-process region tree through M1 (`fdcared` does not exist before M2).
pub const M0_HOST_BINARY: &str = "fdcare";

// ============================================================================
// Region Tree Specification & Deterministic Golden Rendering (plan §29.6)
// ============================================================================

/// Supervision mode tag mirroring `asupersync::supervision::RestartPolicy`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegionSupervision {
    RestForOne,
    OneForOne,
    Leaf,
}

impl RegionSupervision {
    /// Convert to `asupersync::supervision::RestartPolicy` for supervised regions.
    #[must_use]
    pub const fn as_restart_policy(self) -> Option<RestartPolicy> {
        match self {
            Self::RestForOne => Some(RestartPolicy::RestForOne),
            Self::OneForOne => Some(RestartPolicy::OneForOne),
            Self::Leaf => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RestForOne => "rest_for_one",
            Self::OneForOne => "one_for_one",
            Self::Leaf => "leaf",
        }
    }
}

/// Five-bit capability tuple in plan §29.6 order: `[SPAWN, TIME, RANDOM, IO, REMOTE]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CapTuple {
    pub spawn: bool,
    pub time: bool,
    pub random: bool,
    pub io: bool,
    pub remote: bool,
}

impl CapTuple {
    #[must_use]
    pub const fn from_mask(mask: CapMask) -> Self {
        let bits = mask.bits();
        Self {
            spawn: (bits & (1 << 0)) != 0,
            time: (bits & (1 << 1)) != 0,
            random: (bits & (1 << 2)) != 0,
            io: (bits & (1 << 3)) != 0,
            remote: (bits & (1 << 4)) != 0,
        }
    }

    /// Format as `<S,T,R,I,Re>` matching plan §29.6.
    #[must_use]
    pub fn format_angle(self) -> String {
        format!(
            "<{},{},{},{},{}>",
            u8::from(self.spawn),
            u8::from(self.time),
            u8::from(self.random),
            u8::from(self.io),
            u8::from(self.remote),
        )
    }
}

/// Declarative descriptor of one node in the §29.6 region tree.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegionNodeSpec {
    pub name: String,
    pub supervision: RegionSupervision,
    pub caps: CapTuple,
    pub notes: String,
    pub children: Vec<RegionNodeSpec>,
}

/// Complete §29.6 region tree specification for M0–M1 (`fdcare` in-process; no `fdcared`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegionTreeSpec {
    pub host_binary: &'static str,
    pub root: RegionNodeSpec,
}

impl RegionTreeSpec {
    /// Construct the normative M0–M1 §29.6 region tree.
    #[must_use]
    pub fn m0_default() -> Self {
        let mut authority_children: Vec<RegionNodeSpec> = AUTHORITY_LEDGER_CELLS
            .iter()
            .map(|cell| RegionNodeSpec {
                name: format!("LedgerWriter{{{}}}", cell.cli_slug()),
                supervision: RegionSupervision::Leaf,
                caps: CapTuple::from_mask(<LedgerWriterCaps as CapSetRuntimeMask>::MASK),
                notes: format!("single-writer cell {}", cell.canonical_id()),
                children: Vec::new(),
            })
            .collect();
        authority_children.push(RegionNodeSpec {
            name: "ObjectStore".to_owned(),
            supervision: RegionSupervision::Leaf,
            caps: CapTuple::from_mask(<ObjectStoreCaps as CapSetRuntimeMask>::MASK),
            notes: "CAS (lifted BLAKE3 L-01)".to_owned(),
            children: Vec::new(),
        });

        let root = RegionNodeSpec {
            name: "ProcessRegion(fdcare)".to_owned(),
            supervision: RegionSupervision::RestForOne,
            caps: CapTuple::from_mask(<ProcessCaps as CapSetRuntimeMask>::MASK),
            notes: "in-process through M1; fdcared deferred to M2".to_owned(),
            children: vec![
                RegionNodeSpec {
                    name: "AuthorityRegion".to_owned(),
                    supervision: RegionSupervision::RestForOne,
                    caps: CapTuple::from_mask(<AuthorityCaps as CapSetRuntimeMask>::MASK),
                    notes: "append-only cells and CAS".to_owned(),
                    children: authority_children,
                },
                RegionNodeSpec {
                    name: "ComputeRegion".to_owned(),
                    supervision: RegionSupervision::Leaf,
                    caps: CapTuple::from_mask(<ComputeCaps as CapSetRuntimeMask>::MASK),
                    notes: "Cx-free kernels via KernelCtl".to_owned(),
                    children: Vec::new(),
                },
                RegionNodeSpec {
                    name: "GymRegion".to_owned(),
                    supervision: RegionSupervision::OneForOne,
                    caps: CapTuple::from_mask(<GymCaps as CapSetRuntimeMask>::MASK),
                    notes: "EpisodeRegion{id}*; Budget = DES ticks; sealer via Unix socket"
                        .to_owned(),
                    children: vec![RegionNodeSpec {
                        name: "EpisodeRegion{id}*".to_owned(),
                        supervision: RegionSupervision::Leaf,
                        caps: CapTuple::from_mask(<EpisodeCaps as CapSetRuntimeMask>::MASK),
                        notes: "one task per episode (INV-CX-3); FDC digest id (INV-CX-8)"
                            .to_owned(),
                        children: Vec::new(),
                    }],
                },
                RegionNodeSpec {
                    name: "BridgeRegion".to_owned(),
                    supervision: RegionSupervision::Leaf,
                    caps: CapTuple::from_mask(<BridgeCaps as CapSetRuntimeMask>::MASK),
                    notes: "local airlock processes: fa, focr, fw, frankensim".to_owned(),
                    children: Vec::new(),
                },
                RegionNodeSpec {
                    name: "OperationsRegion".to_owned(),
                    supervision: RegionSupervision::Leaf,
                    caps: CapTuple::from_mask(<OperationsCaps as CapSetRuntimeMask>::MASK),
                    notes: "CLI front door, doctor".to_owned(),
                    children: Vec::new(),
                },
            ],
        };

        Self {
            host_binary: M0_HOST_BINARY,
            root,
        }
    }

    /// Render the canonical deterministic golden representation of the §29.6 region tree.
    #[must_use]
    pub fn render_golden(&self) -> String {
        let mut lines = Vec::new();
        render_node(&self.root, 0, &mut lines);
        lines.join("\n")
    }

    /// Verify that ZERO nodes in the entire tree grant the `RANDOM` capability (`INV-CX-2`).
    #[must_use]
    pub fn has_zero_random_caps(&self) -> bool {
        fn check(node: &RegionNodeSpec) -> bool {
            !node.caps.random && node.children.iter().all(check)
        }
        check(&self.root)
    }
}

fn render_node(node: &RegionNodeSpec, depth: usize, out: &mut Vec<String>) {
    let indent = "  ".repeat(depth);
    out.push(format!(
        "{indent}{} [{}] {}",
        node.name,
        node.supervision.as_str(),
        node.caps.format_angle()
    ));
    for child in &node.children {
        render_node(child, depth + 1, out);
    }
}

// ============================================================================
// Explicit Service Handle Passing (INV-CX-5) & KernelCtl Bridge (INV-CX-2)
// ============================================================================

/// Explicit service handles passed downward into owned child regions (`INV-CX-5`).
///
/// Child regions never inherit parent handles ambiently; a child constructed without
/// explicit handles sees `None`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ServiceHandles {
    pub registry_name: String,
    pub io_cap_name: String,
    pub evidence_sink_name: String,
    pub sealer_socket_path: Option<String>,
}

/// Owned child-region capability context with strictly explicit [`ServiceHandles`].
#[derive(Debug)]
pub struct ChildRegionContext<Caps: NoRandomCap> {
    region_id: RegionId,
    region_name: String,
    cx: Cx<Caps>,
    handles: Option<ServiceHandles>,
}

impl<Caps: NoRandomCap> ChildRegionContext<Caps> {
    /// Construct a child-region context carrying a narrowed `Cx<Caps>` and optional
    /// explicitly passed [`ServiceHandles`] (`INV-CX-5`).
    #[must_use]
    pub fn new(
        region_id: RegionId,
        region_name: impl Into<String>,
        cx: Cx<Caps>,
        handles: Option<ServiceHandles>,
    ) -> Self {
        Self {
            region_id,
            region_name: region_name.into(),
            cx,
            handles,
        }
    }

    #[must_use]
    pub const fn region_id(&self) -> RegionId {
        self.region_id
    }

    #[must_use]
    pub fn region_name(&self) -> &str {
        &self.region_name
    }

    #[must_use]
    pub const fn cx(&self) -> &Cx<Caps> {
        &self.cx
    }

    /// Borrow explicitly passed service handles (`None` when the parent did not pass them).
    #[must_use]
    pub fn handles(&self) -> Option<&ServiceHandles> {
        self.handles.as_ref()
    }

    /// Narrow capabilities monotonically into a sub-region context.
    ///
    /// Notice parent `handles` are **never** forwarded automatically (`INV-CX-5`): the
    /// caller must pass `child_handles` explicitly (`None` yields an isolated child).
    #[must_use]
    pub fn open_child<SubCaps>(
        &self,
        child_region_id: RegionId,
        child_name: impl Into<String>,
        child_handles: Option<ServiceHandles>,
    ) -> ChildRegionContext<SubCaps>
    where
        SubCaps: SubsetOf<Caps> + NoRandomCap,
    {
        let narrowed_cx = self.cx.restrict::<SubCaps>();
        ChildRegionContext {
            region_id: child_region_id,
            region_name: child_name.into(),
            cx: narrowed_cx,
            handles: child_handles,
        }
    }
}

/// Adapter bridging `asupersync::Cx` cancellation into the S0 `Cx`-free [`CancelProbe`]
/// carried by [`KernelCtl`] (`INV-CX-1`, `INV-CX-2`).
pub struct AsupersyncCancelProbe<'a, Caps> {
    cx: &'a Cx<Caps>,
}

impl<'a, Caps> AsupersyncCancelProbe<'a, Caps> {
    /// Wrap a region `Cx` reference as a read-only S0 [`CancelProbe`].
    #[must_use]
    pub const fn new(cx: &'a Cx<Caps>) -> Self {
        Self { cx }
    }
}

impl<Caps> CancelProbe for AsupersyncCancelProbe<'_, Caps> {
    fn is_cancelled(&self) -> bool {
        self.cx.is_cancel_requested()
    }
}

/// Populate a `Cx`-free [`KernelCtl`] inside `ComputeRegion` from a registry-minted
/// [`RegisteredKernel`], sealer [`PhiloxKey`], [`DcInstant`], [`WorkBudget`], and
/// `asupersync` cancel probe (`ADR-DET-03`, `INV-CX-2`).
#[must_use]
pub fn build_compute_kernel_ctl<'a>(
    kernel: RegisteredKernel,
    seed: PhiloxKey,
    now: DcInstant,
    budget: WorkBudget,
    cancel_probe: &'a AsupersyncCancelProbe<'a, ComputeCaps>,
) -> KernelCtl<'a> {
    KernelCtl::new(kernel, seed, now, budget, cancel_probe)
}

// ============================================================================
// Episode Identity (INV-CX-8) & Quiescence-Checked Region Close (INV-CX-6, 518)
// ============================================================================

/// FDC-owned episode identity digest (`INV-CX-8`: NEVER `asupersync::trace_fingerprint`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EpisodeId(Digest32);

impl EpisodeId {
    /// Derive a deterministic episode identity from world label, episode label, and seed bytes.
    #[must_use]
    pub fn derive(world_label: &str, episode_label: &str, seed: &PhiloxKey) -> Self {
        let mut preimage = Vec::with_capacity(64 + world_label.len() + episode_label.len());
        preimage.extend_from_slice(b"FDCARE-EPISODE-ID-V1\0");
        preimage.extend_from_slice(world_label.as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(episode_label.as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(seed.as_bytes());
        Self(Digest32::blake3(&preimage))
    }

    #[must_use]
    pub const fn as_digest(self) -> Digest32 {
        self.0
    }
}

/// Verified close receipt emitted only when a region is both drained AND quiescent (`INV-CX-6`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CloseReceipt {
    pub region_name: String,
    pub region_id_debug: String,
    pub receipt_digest: Digest32,
    pub drained: bool,
    pub quiescent_verified: bool,
}

/// Close the live `asupersync::runtime::Runtime` root region, enforcing `INV-CX-6`:
/// both `drain_root_region(drain_bound) == RootDrainOutcome::Quiescent` AND
/// `runtime.is_quiescent()` must hold; otherwise refuses `FDCARE-REF-518` (exit `6`).
pub fn close_runtime_root_checked(
    runtime: &Runtime,
    drain_bound: Duration,
    region_name: &str,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<CloseReceipt, RuntimeRefusal> {
    let drain_outcome = runtime.drain_root_region(drain_bound);
    let drained = matches!(drain_outcome, RootDrainOutcome::Quiescent);
    let quiescent = runtime.is_quiescent();

    if !drained || !quiescent {
        let err = RuntimeRefusal::CloseWithoutQuiescence {
            region: region_name.to_owned(),
            detail: format!("drained={drained}, is_quiescent={quiescent}"),
        };
        sink.emit(RuntimeTraceEvent {
            event: "close_refused",
            component: "ProcessRegion",
            id: region_name.to_owned(),
            digest: None,
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(err);
    }

    let receipt_digest = Digest32::blake3(
        format!("FDCARE-CLOSE-RECEIPT-V1:{region_name}:drained=true:quiescent=true").as_bytes(),
    );
    sink.emit(RuntimeTraceEvent {
        event: "region_closed",
        component: "ProcessRegion",
        id: region_name.to_owned(),
        digest: Some(receipt_digest),
        refusal_code: None,
        exit_code: None,
        detail: "drained=true, is_quiescent=true".to_owned(),
    });
    Ok(CloseReceipt {
        region_name: region_name.to_owned(),
        region_id_debug: "root".to_owned(),
        receipt_digest,
        drained: true,
        quiescent_verified: true,
    })
}

/// Close a `LabRuntime` region with strict `INV-CX-6` quiescence check (`518`).
///
/// Refuses `FDCARE-REF-518 CloseWithoutQuiescence` if `drained` is false OR if
/// `lab.is_quiescent()` is false (never relies on drain alone!).
pub fn close_lab_region_checked(
    lab: &LabRuntime,
    region_id: RegionId,
    region_name: &str,
    drained: bool,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<CloseReceipt, RuntimeRefusal> {
    let quiescent = lab.is_quiescent();
    if !drained || !quiescent {
        let err = RuntimeRefusal::CloseWithoutQuiescence {
            region: region_name.to_owned(),
            detail: format!("drained={drained}, lab.is_quiescent()={quiescent}"),
        };
        sink.emit(RuntimeTraceEvent {
            event: "close_refused",
            component: "LabRegionTree",
            id: region_name.to_owned(),
            digest: None,
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(err);
    }

    let region_id_debug = format!("{region_id:?}");
    let receipt_digest = Digest32::blake3(
        format!(
            "FDCARE-LAB-CLOSE-RECEIPT-V1:{region_name}:{region_id_debug}:drained=true:quiescent=true"
        )
        .as_bytes(),
    );
    sink.emit(RuntimeTraceEvent {
        event: "region_closed",
        component: "LabRegionTree",
        id: region_name.to_owned(),
        digest: Some(receipt_digest),
        refusal_code: None,
        exit_code: None,
        detail: format!("region={region_id_debug} drained=true is_quiescent=true"),
    });
    Ok(CloseReceipt {
        region_name: region_name.to_owned(),
        region_id_debug,
        receipt_digest,
        drained: true,
        quiescent_verified: true,
    })
}

/// Live `asupersync::lab::LabRuntime` instantiation of the §29.6 region tree.
pub struct LabRegionTree {
    pub lab: LabRuntime,
    pub process_region: RegionId,
    pub authority_region: RegionId,
    pub ledger_writer_regions: BTreeMap<CellId, RegionId>,
    pub object_store_region: RegionId,
    pub compute_region: RegionId,
    pub gym_region: RegionId,
    pub bridge_region: RegionId,
    pub operations_region: RegionId,
    pub episodes: BTreeMap<EpisodeId, RegionId>,
}

impl LabRegionTree {
    /// Materialize the full §29.6 region hierarchy inside a deterministic `LabRuntime`.
    pub fn build(seed: u64) -> Result<Self, RuntimeRefusal> {
        let mut lab = LabRuntime::new(LabConfig::new(seed));
        let process_region = lab.state.create_root_region(Budget::INFINITE);

        let authority_region = lab
            .state
            .create_child_region(process_region, Budget::INFINITE)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create AuthorityRegion failed: {e:?}"),
            })?;

        let mut ledger_writer_regions = BTreeMap::new();
        for cell in AUTHORITY_LEDGER_CELLS {
            let rid = lab
                .state
                .create_child_region(authority_region, Budget::INFINITE)
                .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("create LedgerWriter{{{}}} failed: {e:?}", cell.cli_slug()),
                })?;
            ledger_writer_regions.insert(cell, rid);
        }

        let object_store_region = lab
            .state
            .create_child_region(authority_region, Budget::INFINITE)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create ObjectStore region failed: {e:?}"),
            })?;

        let compute_region = lab
            .state
            .create_child_region(process_region, Budget::INFINITE)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create ComputeRegion failed: {e:?}"),
            })?;

        let gym_region = lab
            .state
            .create_child_region(process_region, Budget::INFINITE)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create GymRegion failed: {e:?}"),
            })?;

        let bridge_region = lab
            .state
            .create_child_region(process_region, Budget::INFINITE)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create BridgeRegion failed: {e:?}"),
            })?;

        let operations_region = lab
            .state
            .create_child_region(process_region, Budget::INFINITE)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create OperationsRegion failed: {e:?}"),
            })?;

        Ok(Self {
            lab,
            process_region,
            authority_region,
            ledger_writer_regions,
            object_store_region,
            compute_region,
            gym_region,
            bridge_region,
            operations_region,
            episodes: BTreeMap::new(),
        })
    }

    /// Open a budgeted `EpisodeRegion{id}` under `GymRegion` (`Budget` = DES ticks, `INV-CX-8`).
    pub fn open_episode_region(
        &mut self,
        episode_id: EpisodeId,
        des_tick_budget: u64,
    ) -> Result<RegionId, RuntimeRefusal> {
        let budget = Budget::new().with_cost_quota(des_tick_budget);
        let region_id = self
            .lab
            .state
            .create_child_region(self.gym_region, budget)
            .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create EpisodeRegion failed: {e:?}"),
            })?;
        self.episodes.insert(episode_id, region_id);
        Ok(region_id)
    }

    /// Close an episode region only after quiescence (`INV-CX-6`, refuses `518` otherwise).
    pub fn close_episode_checked(
        &self,
        episode_id: EpisodeId,
        drained: bool,
        sink: &mut dyn RuntimeTraceSink,
    ) -> Result<CloseReceipt, RuntimeRefusal> {
        let Some(&region_id) = self.episodes.get(&episode_id) else {
            return Err(RuntimeRefusal::CloseWithoutQuiescence {
                region: format!("EpisodeRegion{{{}}}", episode_id.as_digest()),
                detail: "episode region not open".to_owned(),
            });
        };
        close_lab_region_checked(
            &self.lab,
            region_id,
            &format!("EpisodeRegion{{{}}}", episode_id.as_digest()),
            drained,
            sink,
        )
    }
}

/// Build an in-process single-threaded production `asupersync::runtime::Runtime` for `fdcare`.
pub fn build_in_process_runtime() -> Result<Runtime, RuntimeRefusal> {
    RuntimeBuilder::current_thread()
        .build()
        .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!("failed to build asupersync current_thread runtime: {e}"),
        })
}

/// Failure to enter or quiescently close a bounded, exact, read-only kernel invocation.
///
/// Domain errors returned by the callback remain its return value. This adapter reports only
/// the registered determinism admission and the production runtime's own refusals.
#[derive(Debug)]
pub enum KernelReadRefusal {
    Kernel(fdcare_core::kernelctl::KernelCtlRefusal),
    Runtime(RuntimeRefusal),
}

impl KernelReadRefusal {
    #[must_use]
    pub fn code(&self) -> u16 {
        match self {
            // The only kernel error created by this adapter is require_class(Exact), code 241.
            Self::Kernel(error) => error.refusal_code().unwrap_or(241),
            Self::Runtime(error) => error.code(),
        }
    }
}

impl std::fmt::Display for KernelReadRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Kernel(error) => std::fmt::Display::fmt(error, f),
            Self::Runtime(error) => std::fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for KernelReadRefusal {}

/// Execute a registered Exact kernel with the production runtime cancellation bridge.
///
/// The caller supplies the clock and deterministic work bound. The callback receives the
/// zero-capability ComputeRegion control surface and cannot name or widen the runtime context.
/// The root must drain and become quiescent before a result is released, including a domain
/// error. This is for non-stochastic read kernels: its unused zero Philox key is not entropy,
/// a sealer-issued seed, or a substitute for the simulation seed protocol.
pub fn run_exact_read<T>(
    kernel: RegisteredKernel,
    now: DcInstant,
    max_steps: u64,
    read: impl FnOnce(&mut KernelCtl<'_>) -> T,
) -> Result<T, KernelReadRefusal> {
    kernel
        .require_class(fdcare_core::kernelctl::DeterminismClass::Exact)
        .map_err(KernelReadRefusal::Kernel)?;
    let runtime = build_in_process_runtime().map_err(KernelReadRefusal::Runtime)?;
    let result = runtime.block_on(async {
        let full_cx = Cx::current().ok_or_else(|| {
            KernelReadRefusal::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: "exact read runtime did not install its context".to_owned(),
            })
        })?;
        let compute_cx: Cx<ComputeCaps> = full_cx.restrict::<ComputeCaps>();
        let probe = AsupersyncCancelProbe::new(&compute_cx);
        let mut ctl = build_compute_kernel_ctl(
            kernel,
            PhiloxKey::from_sealer_bytes([0; 32]),
            now,
            WorkBudget::new(max_steps),
            &probe,
        );
        Ok(read(&mut ctl))
    });
    close_runtime_root_checked(
        &runtime,
        Duration::from_secs(2),
        "ExactReadComputeRegion",
        &mut crate::guards::NoopRuntimeTraceSink,
    )
    .map_err(KernelReadRefusal::Runtime)?;
    result
}

/// Classify a kernel outcome explicitly without `?` on `asupersync::types::Outcome` (pin policy `P-5`).
#[must_use]
pub fn outcome_is_ok<T, E>(outcome: &Outcome<T, E>) -> bool {
    matches!(outcome, Outcome::Ok(_))
}

// ============================================================================
// Unit Tests (`unit:fdcare-runtime::regions`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::VecRuntimeTraceSink;
    use fdcare_core::kernelctl::{DeterminismClass, KernelRegistry};
    use fdcare_core::registry::Milestone;
    use std::path::Path;

    const EXPECTED_REGION_TREE_GOLDEN: &str = "\
ProcessRegion(fdcare) [rest_for_one] <1,1,0,1,0>
  AuthorityRegion [rest_for_one] <1,1,0,1,0>
    LedgerWriter{custody} [leaf] <0,1,0,1,0>
    LedgerWriter{case} [leaf] <0,1,0,1,0>
    LedgerWriter{space} [leaf] <0,1,0,1,0>
    LedgerWriter{contract} [leaf] <0,1,0,1,0>
    LedgerWriter{trust} [leaf] <0,1,0,1,0>
    LedgerWriter{fa-outbox} [leaf] <0,1,0,1,0>
    ObjectStore [leaf] <0,0,0,1,0>
  ComputeRegion [leaf] <0,0,0,0,0>
  GymRegion [one_for_one] <1,1,0,1,0>
    EpisodeRegion{id}* [leaf] <0,1,0,1,0>
  BridgeRegion [leaf] <1,1,0,1,0>
  OperationsRegion [leaf] <1,1,0,1,0>";

    #[test]
    fn region_tree_shape_matches_section_29_6_golden_and_has_zero_random_caps() {
        let spec = RegionTreeSpec::m0_default();
        assert_eq!(spec.host_binary, "fdcare");
        assert_eq!(spec.render_golden(), EXPECTED_REGION_TREE_GOLDEN);
        assert!(spec.has_zero_random_caps());
        assert!(!spec.render_golden().contains("fdcared"));

        assert_eq!(
            spec.root.supervision.as_restart_policy(),
            Some(RestartPolicy::RestForOne)
        );
        assert_eq!(
            spec.root.children[0].supervision.as_restart_policy(),
            Some(RestartPolicy::RestForOne)
        );
        assert_eq!(
            spec.root.children[2].supervision.as_restart_policy(),
            Some(RestartPolicy::OneForOne)
        );
    }

    #[test]
    fn explicit_service_handles_are_never_inherited_implicitly_inv_cx_5() {
        let tree = LabRegionTree::build(42).expect("build LabRegionTree");
        let rt = build_in_process_runtime().expect("build current_thread runtime");
        rt.block_on(async {
            let full_cx = Cx::current().expect("block_on installs runtime Cx");
            let proc_cx: Cx<ProcessCaps> = full_cx.restrict::<ProcessCaps>();

            let parent_handles = ServiceHandles {
                registry_name: "registries/m0".to_owned(),
                io_cap_name: "custody-store".to_owned(),
                evidence_sink_name: "target/test-logs".to_owned(),
                sealer_socket_path: Some("/run/fdcare-sealer.sock".to_owned()),
            };

            let parent = ChildRegionContext::new(
                tree.process_region,
                "ProcessRegion",
                proc_cx,
                Some(parent_handles.clone()),
            );
            assert_eq!(parent.handles(), Some(&parent_handles));

            // Child opened WITHOUT explicit handles cannot see parent handles!
            let isolated_child: ChildRegionContext<ComputeCaps> =
                parent.open_child(tree.compute_region, "ComputeRegion", None);
            assert_eq!(isolated_child.handles(), None);
            assert!(isolated_child.cx().registry_handle().is_none());

            // Child opened WITH explicit handles receives only what was explicitly passed.
            let passed_handles = ServiceHandles {
                registry_name: "registries/m0".to_owned(),
                io_cap_name: "sealer-unix-socket".to_owned(),
                evidence_sink_name: "gym-sink".to_owned(),
                sealer_socket_path: Some("/run/fdcare-sealer.sock".to_owned()),
            };
            let gym_child: ChildRegionContext<GymCaps> =
                parent.open_child(tree.gym_region, "GymRegion", Some(passed_handles.clone()));
            assert_eq!(gym_child.handles(), Some(&passed_handles));
        });
    }

    #[test]
    fn exact_read_runs_registered_kernel_with_bounded_production_context() {
        let registry = KernelRegistry::from_toml(
            include_str!("../../../registries/kernels.toml"),
            include_str!("../../../registries/lifts.toml"),
            Milestone::M0,
        )
        .expect("registered kernels");
        let now = DcInstant::from_micros(1_700_000_000_123_456);
        let result = run_exact_read(
            registry.lookup("kernel-core-exact").expect("exact kernel"),
            now,
            3,
            |ctl| {
                assert_eq!(ctl.determinism(), DeterminismClass::Exact);
                assert_eq!(ctl.now, now);
                assert!(!ctl.is_cancelled());
                ctl.step_checkpoint(3).expect("three bounded steps");
                ctl.step_checkpoint(1)
            },
        )
        .expect("production runtime closes after a domain error");
        assert_eq!(result.expect_err("budget exhausted").name(), "WorkBudgetExhausted");
        let value = run_exact_read(
            registry.lookup("kernel-core-exact").expect("exact kernel"),
            now,
            1,
            |ctl| {
                ctl.step_checkpoint(1).expect("one bounded step");
                42
            },
        )
        .expect("subsequent production invocation closes");
        assert_eq!(value, 42);
    }

    #[test]
    fn exact_read_refuses_weaker_kernel_before_invoking_reader() {
        let registry = KernelRegistry::from_toml(
            include_str!("../../../registries/kernels.toml"),
            include_str!("../../../registries/lifts.toml"),
            Milestone::M0,
        )
        .expect("registered kernels");
        let mut called = false;
        let error = run_exact_read(
            registry.lookup("kernel-det-l02").expect("weaker kernel"),
            DcInstant::from_micros(0),
            1,
            |_| {
                called = true;
            },
        )
        .expect_err("non-exact kernels cannot enter this read adapter");
        assert_eq!(error.code(), 241);
        assert!(!called);
    }

    #[test]
    fn compute_region_populates_cx_free_kernelctl_and_propagates_cancel() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let kernels_toml =
            std::fs::read_to_string(root.join("registries/kernels.toml")).expect("kernels.toml");
        let lifts_toml =
            std::fs::read_to_string(root.join("registries/lifts.toml")).expect("lifts.toml");
        let reg = KernelRegistry::from_toml(&kernels_toml, &lifts_toml, Milestone::M0)
            .expect("kernel registry");
        let kernel = reg.lookup("kernel-core-exact").expect("registered");

        let rt = build_in_process_runtime().expect("build current_thread runtime");
        rt.block_on(async {
            let full_cx = Cx::current().expect("block_on installs runtime Cx");
            let compute_cx: Cx<ComputeCaps> = full_cx.restrict::<ComputeCaps>();
            let probe = AsupersyncCancelProbe::new(&compute_cx);

            let mut ctl = build_compute_kernel_ctl(
                kernel,
                PhiloxKey::from_sealer_bytes([0x22u8; 32]),
                DcInstant::from_micros(1_700_000_000_000_000),
                WorkBudget::new(100),
                &probe,
            );
            assert_eq!(ctl.determinism(), DeterminismClass::Exact);
            ctl.step_checkpoint(1).expect("step before cancel succeeds");

            // Trigger asupersync cancellation -> KernelCtl observes it without ever naming Cx!
            compute_cx.set_cancel_requested(true);
            let cancel_err = ctl
                .step_checkpoint(1)
                .expect_err("cancel from asupersync must halt KernelCtl at step boundary");
            assert_eq!(cancel_err.name(), "KernelCancelled");
        });
    }

    #[test]
    fn quiescence_required_for_close_in_lab_and_live_runtime_inv_cx_6() {
        let mut sink = VecRuntimeTraceSink::new();
        let mut tree = LabRegionTree::build(7).expect("build lab tree");
        assert_eq!(tree.ledger_writer_regions.len(), 6);

        let ep_id = EpisodeId::derive(
            "sim-tx-01",
            "ep-0001",
            &PhiloxKey::from_sealer_bytes([0x77u8; 32]),
        );
        let ep_region = tree
            .open_episode_region(ep_id, 10_000)
            .expect("open episode region");

        // Spawn one task inside EpisodeRegion so lab.is_quiescent() is false.
        let (task_id, _handle) = tree
            .lab
            .state
            .create_task(ep_region, Budget::INFINITE, async { 42u64 })
            .expect("create episode task");
        tree.lab.scheduler.lock().schedule(task_id, 0);
        assert!(!tree.lab.is_quiescent());

        // Attempting close before quiescence (even if caller claims drained=true) MUST refuse 518!
        let err_not_quiescent = tree
            .close_episode_checked(ep_id, true, &mut sink)
            .expect_err("close before is_quiescent() must refuse 518");
        assert_eq!(err_not_quiescent.code(), 518);
        assert_eq!(err_not_quiescent.name(), "CloseWithoutQuiescence");
        assert_eq!(err_not_quiescent.exit_code(), 6);
        assert_eq!(err_not_quiescent.fix(), "retry after quiescence");

        // Run LabRuntime until quiescent; close with drained=false STILL refuses 518,
        // and close with drained=true + is_quiescent()==true succeeds!
        let _steps = tree.lab.run_until_quiescent();
        assert!(tree.lab.is_quiescent());

        let err_not_drained = tree
            .close_episode_checked(ep_id, false, &mut sink)
            .expect_err("close without drain must refuse 518");
        assert_eq!(err_not_drained.code(), 518);

        let receipt = tree
            .close_episode_checked(ep_id, true, &mut sink)
            .expect("drained + quiescent episode closes cleanly");
        assert!(receipt.drained);
        assert!(receipt.quiescent_verified);

        // Also verify real in-process Runtime drain + is_quiescent() path.
        let rt = build_in_process_runtime().expect("build current_thread Runtime");
        let val = rt.block_on(async { 99u64 });
        assert_eq!(val, 99);
        assert!(outcome_is_ok(&Outcome::<u64, ()>::Ok(val)));
        let root_receipt =
            close_runtime_root_checked(&rt, Duration::from_secs(2), "ProcessRegion(fdcare)", &mut sink)
                .expect("quiescent in-process runtime closes cleanly");
        assert!(root_receipt.quiescent_verified);
    }
}
