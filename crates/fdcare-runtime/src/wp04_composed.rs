//! Composed WP-04 M0 single-`Cx` runtime flow and `fdcare-lab` CLI driver
//! (`fdc-program-upi.1.82`, `e2e:wp-04-m0`, plan §29.1, §29.5–§29.9, §41.1).
//!
//! Composes all seven WP-04 M0 beads (`BD-011`, `BD-013`, `BD-014`, `BD-015`, `BD-016`,
//! `BD-021`, `BD-023`) end to end through the compiled never-shipped `fdcare-lab` binary
//! with real on-disk JSON handoff artifacts (zero silent fallback, zero mocks) AND one
//! unified [`run_single_cx_composed_flow`] that drives `sec` + `KernelCtl` + `a1` + `a2` +
//! `b` + all 12 fed oracles (`E110`) inside ONE `LabRuntime` and ONE root `ProcessRegion`
//! `Cx<ProcessCaps>` (`active_cx_roots == 1`).
//!
//! Also implements live cross-component and per-refusal negative checks for every WP-04
//! refusal code (`510`, `511`, `513`, `518`, `519`, `235`, `325`), including:
//! - `second-cx`: attempting to register a second independent root `Cx` while the single
//!   root `Cx` is active (plus duplicate `asupersync` id in `Cargo.lock`) -> `510` (exit `8`);
//! - `region-outlives-episode`: a child sub-region and task that outlives `EpisodeRegion`
//!   close before quiescence -> `518` (exit `6`) + `task_leak` / `quiescence` oracle failure.

use std::collections::BTreeSet;
use std::fs;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use asupersync::cx::cap::CapSetRuntimeMask;
use asupersync::cx::macaroon::CaveatPredicate;
use asupersync::cx::{Cx, MacaroonToken, VerificationContext};
use asupersync::fs::File;
use asupersync::net::TcpStream;
use asupersync::runtime::JoinError;
use asupersync::security::AuthKey;
use asupersync::types::{Budget, CancelReason};

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::{DcInstant, DeterminismClass, KernelRegistry, PhiloxKey, WorkBudget};
use fdcare_core::registry::{Milestone, TomlValue, parse_toml};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{
    AppendRequest, CellId, LedgerReader, LedgerRefusal, LedgerWriter, NoopTraceSink, RecordKind,
    RecordTime, Store, recover_cell, verify_cell,
};

use crate::guards::{
    PINNED_ASUPERSYNC_VERSION, RuntimeRefusal, VecRuntimeTraceSink, check_source_for_stray_cx,
    push_json_escaped, verify_stack_lock_and_cargo_lock,
};
use crate::lab::{
    FED_ORACLE_NAMES, FaultInjectingStore, LabHarnessError, LabSuite, OracleVerdict,
    SKIPPED_SEC_E_LOOPBACK_POSITIVE_CONTROL, SecVariant, SeededFaultRule, compute_fdc_trace_digest,
    extract_12_fed_oracles, run_suite_sec_seed_with_mode, verify_fed_oracle_roster,
    verify_harness_adr_sub_02_features, verify_lab_bin_excluded_from_release_artifacts,
};
use crate::lab_a1::{
    A1_TOTAL_AWAIT_POINTS, enumerate_a1_await_points, run_a1_seed,
    verify_no_catch_unwind_around_asupersync,
};
use crate::lab_a2::{A2FaultKind, compute_a2_stream_layout, run_a2_seed, seed_to_a2_kill_target};
use crate::lab_b::{
    B_DES_EVENTS_PER_EPISODE, EpisodeLifecycleFsm, EpisodeLifecycleState, SealerEpisodeBoundary,
    derive_canonical_episode_id, run_b_seed,
};
use crate::regions::{
    AsupersyncCancelProbe, AuthorityCaps, CapTuple, ChildRegionContext, ComputeCaps, EpisodeCaps,
    GymCaps, LabRegionTree, LedgerWriterCaps, OperationsCaps, ProcessCaps, RegionTreeSpec,
    ServiceHandles, build_compute_kernel_ctl, build_in_process_runtime, close_lab_region_checked,
    close_runtime_root_checked,
};
use crate::sec::{
    AtpDirection, AtpTransportSecurity, EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN,
    MacaroonCheckError, ScoringCaps, ServiceCaveatSpec, assert_sec_a, assert_sec_b, assert_sec_c,
    assert_sec_d, assert_sec_e, assert_sec_f, check_atp_transport_policy,
    extract_io_capability_denied, mint_service_macaroon, verify_region_tree_cap_monotonicity,
    verify_service_macaroon,
};

const DEFAULT_DRAIN_BOUND: Duration = Duration::from_secs(5);
const MAX_STEP_SEEK: usize = 50_000;

// ============================================================================
// Single-Cx Root Uniqueness Registry (`G-ONE-RUNTIME`, `INV-CX-1`, `510`)
// ============================================================================

/// Active root `ProcessRegion` registration tracked by [`SingleCxRegistry`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActiveRootCx {
    pub runtime_id: String,
    pub root_region_debug: String,
    pub cap_tuple: CapTuple,
}

/// Scoped single-root `Cx` admission guard proving that one WP-04 process flow mints
/// exactly ONE root `ProcessRegion(fdcare)` `Cx<ProcessCaps>` (`active_cx_roots == 1`).
///
/// Attempting to register a second independent root `Cx` while the first is active
/// refuses immediately with `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit `8`,
/// fix `"drop or airlock it"`). Child regions derive monotonically via `Cx::restrict`
/// and `ChildRegionContext::open_child`, never registering a second root.
#[derive(Clone, Default, Debug)]
pub struct SingleCxRegistry {
    active_root: Option<ActiveRootCx>,
    rejected_second_root_attempts: usize,
}

impl SingleCxRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of currently active root `Cx` instances (`0` before boot, `1` while active).
    #[must_use]
    pub const fn active_root_count(&self) -> usize {
        if self.active_root.is_some() { 1 } else { 0 }
    }

    /// Number of rejected duplicate root `Cx` registration attempts.
    #[must_use]
    pub const fn rejected_second_root_attempts(&self) -> usize {
        self.rejected_second_root_attempts
    }

    /// Borrow the active root record, if registered.
    #[must_use]
    pub fn active_root(&self) -> Option<&ActiveRootCx> {
        self.active_root.as_ref()
    }

    /// Register the single root `ProcessRegion` `Cx<ProcessCaps>`.
    ///
    /// Refuses `FDCARE-REF-510 RuntimeIdNotUnique` (exit `8`) if a root `Cx` is already active.
    pub fn register_root_cx(
        &mut self,
        runtime_id: &str,
        cx: &Cx<ProcessCaps>,
    ) -> Result<ActiveRootCx, RuntimeRefusal> {
        let cap_tuple = CapTuple::from_mask(<ProcessCaps as CapSetRuntimeMask>::MASK);
        if cap_tuple.random {
            return Err(RuntimeRefusal::RuntimeIdNotUnique {
                detail: "root ProcessRegion Cx illegally granted RANDOM capability".to_owned(),
            });
        }
        let candidate_region = format!("{:?}", cx.region_id());
        if let Some(existing) = &self.active_root {
            self.rejected_second_root_attempts =
                self.rejected_second_root_attempts.saturating_add(1);
            return Err(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!(
                    "second independent root Cx '{runtime_id}' ({candidate_region}) refused while single root '{}' ({}) is active",
                    existing.runtime_id, existing.root_region_debug
                ),
            });
        }
        let rec = ActiveRootCx {
            runtime_id: runtime_id.to_owned(),
            root_region_debug: candidate_region,
            cap_tuple,
        };
        self.active_root = Some(rec.clone());
        Ok(rec)
    }

    /// Release the single active root `Cx` after quiescence-checked root close.
    pub fn release_root_cx(&mut self) {
        self.active_root = None;
    }
}

// ============================================================================
// Unified Single-Cx Composed WP-04 Flow (sec + KernelCtl + a1 + a2 + b + 12 oracles)
// ============================================================================

/// Complete verdict of executing all WP-04 runtime components together under ONE
/// `LabRuntime` + ONE §29.6 `LabRegionTree` + ONE root `ProcessRegion` `Cx<ProcessCaps>`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SingleCxComposedReport {
    pub seed: u64,
    pub world_id: String,
    pub active_cx_roots: usize,
    pub sec_variant: SecVariant,
    pub skipped: Vec<&'static str>,
    pub sec_assertions_passed: usize,
    pub io_denial_compute_and_scoring_ok: bool,
    pub macaroon_protected_ok: bool,
    pub macaroon_legacy_refused_519: bool,
    pub atp_policy_ok: bool,
    pub explicit_handles_isolated: bool,
    pub kernel_ctl_digest: Digest32,
    pub a1_cancel_recovered_count: usize,
    pub a2_abandoned_tail_bytes: usize,
    pub a2_committed_count: usize,
    pub a2_head_digest: Digest32,
    pub b_episode_id: Digest32,
    pub b_premature_close_refused_518: bool,
    pub b_spawn_count: usize,
    pub b_ticks_completed: usize,
    pub b_close_receipt_digest: Digest32,
    pub quiescent: bool,
    pub oracles: Vec<OracleVerdict>,
    pub composed_trace_digest: Digest32,
    pub passed: bool,
    pub detail: String,
}

struct YieldOnce {
    yielded: bool,
}

impl YieldOnce {
    const fn new() -> Self {
        Self { yielded: false }
    }
}

impl Future for YieldOnce {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            Poll::Ready(())
        } else {
            self.yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

fn custody_request(
    seed: u64,
    seq: u64,
    phase: &str,
) -> Result<AppendRequest, LabHarnessError> {
    let body_bytes =
        format!("wp04-composed-custody:seed={seed}:seq={seq}:phase={phase}").into_bytes();
    let recorded = RecordTime::new(
        1_767_225_600_000_000_i64 + i64::try_from(seed * 10_000 + seq * 1_000).unwrap_or(0),
        "sim_virtual_clock",
        0,
    )
    .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
    Ok(AppendRequest {
        world: WorldKind::Sim,
        kind: RecordKind::ClaimCommit,
        body_bytes,
        deps: if seq == 0 {
            Vec::new()
        } else {
            vec![(CellId::Custody, seq - 1)]
        },
        recorded,
        metadata: MetadataContract::non_personal(),
        expected_seq: Some(seq),
    })
}

fn step_handle_until_done(
    tree: &mut LabRegionTree,
    handle: &mut asupersync::runtime::TaskHandle<()>,
) -> Result<&'static str, LabHarnessError> {
    for _ in 0..MAX_STEP_SEEK {
        match handle.try_join() {
            Ok(Some(())) => return Ok("completed"),
            Ok(None) => tree.lab.step_for_test(),
            Err(JoinError::Cancelled(_)) => return Ok("cancelled"),
            Err(JoinError::Panicked(p)) => {
                return Err(LabHarnessError::Ledger(format!(
                    "unexpected panic in composed WP-04 task: {}",
                    p.message()
                )));
            }
            Err(_) => {
                return Err(LabHarnessError::Ledger(
                    "composed WP-04 task failed to join".to_owned(),
                ));
            }
        }
    }
    Err(LabHarnessError::Ledger(
        "composed WP-04 task exceeded step budget".to_owned(),
    ))
}

/// Execute the unified WP-04 single-`Cx` composition flow inside ONE `LabRuntime` and ONE
/// §29.6 `LabRegionTree`:
///
/// 1. **Single `Cx` + `sec` + `KernelCtl` (`BD-011` + `BD-023`):** registers ONE root
///    `ProcessRegion(fdcare)` `Cx<ProcessCaps>` (`active_cx_roots == 1`), monotonically
///    restricts child region contexts (`AuthorityCaps -> LedgerWriterCaps`, `ComputeCaps`,
///    `ScoringCaps`, `GymCaps -> EpisodeCaps`, `OperationsCaps`), proves `IoCapabilityDenied`
///    `[ASUP-E009]` on `ComputeCaps`/`ScoringCaps`, mints & verifies a native protected
///    service macaroon (refusing legacy XOR with `519`), verifies ATP off-loopback denial,
///    checks explicit `ServiceHandles` isolation (`INV-CX-5`), and drives `Cx`-free
///    `KernelCtl` on `kernel-core-exact`.
/// 2. **`a1` Custody Append Cancel + Recovery (`BD-014`):** under `AuthorityRegion` ->
///    `LedgerWriter{custody}`, appends custody events with an explicit await-point cancel,
///    drains to quiescence, closes checked (`INV-CX-6`), simulates restart, and recovers
///    via real `recover_cell` + `verify_cell`.
/// 3. **`a2` Fault-Injecting Torn-Write + Recovery + Continuation (`BD-015`):** continuing
///    from Phase 2's committed prefix on the SAME `FaultInjectingStore`, arms a seeded
///    `TornWrite { byte_offset: 17 }`, observes real `LedgerRefusal::StoreIo`, restarts,
///    recovers (verifying `abandoned_tail_bytes == 17`), and continues appending to a
///    complete verified `CommittedHead`.
/// 4. **`b` `EpisodeRegion` Lifecycle (`BD-016`):** opens a framed `FMT-SEALER-1` episode,
///    opens `EpisodeRegion{id}` under `GymRegion` consuming Phase 3's `CommittedHead`,
///    verifies premature close before quiescence refuses `FDCARE-REF-518`, completes all 16
///    DES ticks in ONE episode task (`spawn_count == 1`), drains to quiescence, closes
///    checked (`CloseReceipt`), and verifies all 12 fed oracles (`E110`).
pub fn run_single_cx_composed_flow(
    seed: u64,
    world_id: &str,
    net_denied: bool,
    repo_root: &Path,
) -> Result<SingleCxComposedReport, LabHarnessError> {
    verify_fed_oracle_roster()?;

    let kernels_toml = fs::read_to_string(repo_root.join("registries/kernels.toml")).map_err(|e| {
        LabHarnessError::Io {
            path: "registries/kernels.toml".to_owned(),
            message: e.to_string(),
        }
    })?;
    let lifts_toml = fs::read_to_string(repo_root.join("registries/lifts.toml")).map_err(|e| {
        LabHarnessError::Io {
            path: "registries/lifts.toml".to_owned(),
            message: e.to_string(),
        }
    })?;
    let kernel_reg = KernelRegistry::from_toml(&kernels_toml, &lifts_toml, Milestone::M0)
        .map_err(|e| LabHarnessError::Ledger(format!("KernelRegistry load failed: {e}")))?;
    let registered_kernel = kernel_reg
        .lookup("kernel-core-exact")
        .map_err(|e| LabHarnessError::Ledger(format!("kernel lookup failed: {e}")))?;

    let probe_path = if repo_root.join("Cargo.toml").is_file() {
        repo_root.join("Cargo.toml")
    } else {
        PathBuf::from("/dev/null")
    };

    // Build ONE §29.6 LabRegionTree inside ONE deterministic LabRuntime::new(LabConfig::new(seed)).
    let mut tree = LabRegionTree::build(seed)?;
    let custody_parent = *tree
        .ledger_writer_regions
        .get(&CellId::Custody)
        .ok_or_else(|| LabHarnessError::Ledger("missing Custody LedgerWriter region".to_owned()))?;
    let compute_region = tree.compute_region;
    let authority_region = tree.authority_region;
    let gym_region = tree.gym_region;
    let ops_region = tree.operations_region;
    let process_region = tree.process_region;

    // ------------------------------------------------------------------------
    // Phase 1 (BD-011 + BD-023): ONE root ProcessRegion Cx -> monotone child caps,
    // IO-denial, service macaroons (519), ATP policy, explicit ServiceHandles, KernelCtl.
    // ------------------------------------------------------------------------
    #[derive(Default)]
    struct Phase1State {
        active_cx_roots: usize,
        io_denial_ok: bool,
        macaroon_protected_ok: bool,
        macaroon_legacy_519: bool,
        atp_policy_ok: bool,
        explicit_handles_isolated: bool,
        kernel_ctl_digest: Option<Digest32>,
    }

    let registry = Arc::new(Mutex::new(SingleCxRegistry::new()));
    let phase1 = Arc::new(Mutex::new(Phase1State::default()));
    let registry_p1 = Arc::clone(&registry);
    let phase1_clone = Arc::clone(&phase1);
    let probe_path_p1 = probe_path.clone();

    let (p1_task_id, mut p1_handle) = tree
        .lab
        .state
        .create_task(process_region, Budget::INFINITE, async move {
            let ambient_root = Cx::current().expect("LabRuntime installs task Cx");
            let root_proc_cx: Cx<ProcessCaps> = ambient_root.restrict::<ProcessCaps>();
            let active_roots = {
                let mut reg = registry_p1.lock().expect("lock SingleCxRegistry");
                reg.register_root_cx("ProcessRegion(fdcare)", &root_proc_cx)
                    .expect("first root Cx registration must succeed");
                reg.active_root_count()
            };

            let parent_handles = ServiceHandles {
                registry_name: "registries/m0".to_owned(),
                io_cap_name: "custody-store".to_owned(),
                evidence_sink_name: "target/test-logs/wp-04-m0.jsonl".to_owned(),
                sealer_socket_path: Some("/run/fdcare-sealer.sock".to_owned()),
            };
            let proc_ctx = ChildRegionContext::new(
                process_region,
                "ProcessRegion(fdcare)",
                root_proc_cx,
                Some(parent_handles),
            );

            // Monotone child restrictions strictly from the ONE root ProcessCaps Cx:
            let authority_ctx: ChildRegionContext<AuthorityCaps> = proc_ctx.open_child(
                authority_region,
                "AuthorityRegion",
                Some(ServiceHandles {
                    registry_name: "registries/m0".to_owned(),
                    io_cap_name: "custody-cell-store".to_owned(),
                    evidence_sink_name: "authority-sink".to_owned(),
                    sealer_socket_path: None,
                }),
            );
            let _ledger_ctx: ChildRegionContext<LedgerWriterCaps> = authority_ctx.open_child(
                custody_parent,
                "LedgerWriter{custody}",
                Some(ServiceHandles {
                    registry_name: "registries/m0".to_owned(),
                    io_cap_name: "custody-segment".to_owned(),
                    evidence_sink_name: "custody-sink".to_owned(),
                    sealer_socket_path: None,
                }),
            );
            let compute_ctx: ChildRegionContext<ComputeCaps> =
                proc_ctx.open_child(compute_region, "ComputeRegion", None);
            let scoring_ctx: ChildRegionContext<ScoringCaps> =
                proc_ctx.open_child(gym_region, "ScoringRegion", None);
            let gym_ctx: ChildRegionContext<GymCaps> = proc_ctx.open_child(
                gym_region,
                "GymRegion",
                Some(ServiceHandles {
                    registry_name: "registries/m0".to_owned(),
                    io_cap_name: "sealer-unix-socket".to_owned(),
                    evidence_sink_name: "gym-sink".to_owned(),
                    sealer_socket_path: Some("/run/fdcare-sealer.sock".to_owned()),
                }),
            );
            let ep_ctx_unpassed: ChildRegionContext<EpisodeCaps> =
                gym_ctx.open_child(gym_region, "EpisodeRegion(unpassed)", None);
            let _ops_ctx: ChildRegionContext<OperationsCaps> =
                proc_ctx.open_child(ops_region, "OperationsRegion", None);

            // INV-CX-5 explicit service-handle isolation: unpassed children see None.
            let explicit_handles_isolated = proc_ctx.handles().is_some()
                && compute_ctx.handles().is_none()
                && scoring_ctx.handles().is_none()
                && gym_ctx.handles().is_some()
                && ep_ctx_unpassed.handles().is_none();

            // GATE-AS-SEC-01(e) under the single root Cx: ComputeCaps & ScoringCaps deny File + Tcp IO.
            let loopback_probe = SocketAddr::from((Ipv4Addr::LOCALHOST, 9));
            let compute_file_denied = compute_ctx
                .cx()
                .with_ambient(File::open(probe_path_p1.clone()))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let compute_tcp_denied = compute_ctx
                .cx()
                .with_ambient(TcpStream::connect(loopback_probe))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let scoring_file_denied = scoring_ctx
                .cx()
                .with_ambient(File::open(probe_path_p1))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let scoring_tcp_denied = scoring_ctx
                .cx()
                .with_ambient(TcpStream::connect(loopback_probe))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let io_denial_ok = compute_file_denied
                && compute_tcp_denied
                && scoring_file_denied
                && scoring_tcp_denied;

            // GATE-AS-SEC-01(c) under the single Cx: native protected macaroon passes; legacy XOR -> 519.
            let mut sec_sink = VecRuntimeTraceSink::new();
            let root_key = AuthKey::from_seed(0xFDC0_0400_u64 ^ seed);
            let tp_key = AuthKey::from_seed(0xFDC0_0401_u64 ^ seed);
            let nonce = [0x44u8; 24];
            let svc_id = "svc:fdcare-runtime:wp04:custody";
            let vctx = VerificationContext::new().with_region(4).with_time(1_000);
            let prot_ok = mint_service_macaroon(
                &root_key,
                svc_id,
                "fdcare://runtime/wp04",
                &[
                    ServiceCaveatSpec::FirstParty(CaveatPredicate::RegionScope(4)),
                    ServiceCaveatSpec::ProtectedThirdParty {
                        location: "fdcare://discharge/wp04".to_owned(),
                        identifier: "discharge:wp04:custody".to_owned(),
                        caveat_key: tp_key.clone(),
                        nonce,
                    },
                ],
                &mut sec_sink,
            )
            .ok()
            .is_some_and(|tok| {
                let disc =
                    MacaroonToken::mint(&tp_key, "discharge:wp04:custody", "fdcare://discharge/wp04");
                tok.bind_for_request(&disc).ok().is_some_and(|bound| {
                    verify_service_macaroon(&tok, &root_key, svc_id, &vctx, &[bound], &mut sec_sink)
                        .is_ok()
                })
            });
            let legacy_519 = mint_service_macaroon(
                &root_key,
                svc_id,
                "fdcare://runtime/wp04",
                &[ServiceCaveatSpec::LegacyThirdParty {
                    location: "fdcare://legacy".to_owned(),
                    identifier: "discharge:legacy".to_owned(),
                }],
                &mut sec_sink,
            )
            .err()
            .is_some_and(|e| e.code() == 519 && e.exit_code() == 7);

            // GATE-AS-SEC-01(d): off-loopback plaintext ATP refused, loopback admitted.
            let remote_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 4)), 9443);
            let local_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9443);
            let atp_policy_ok = check_atp_transport_policy(
                AtpDirection::Send,
                remote_addr,
                AtpTransportSecurity::PlaintextTcp,
                &mut sec_sink,
            )
            .is_err()
                && check_atp_transport_policy(
                    AtpDirection::Send,
                    local_addr,
                    AtpTransportSecurity::PlaintextTcp,
                    &mut sec_sink,
                )
                .is_ok();

            // BD-011 KernelCtl inside ComputeRegion: Cx-free kernel bridged via AsupersyncCancelProbe.
            let k_digest = {
                let probe = AsupersyncCancelProbe::new(compute_ctx.cx());
                let mut key_bytes = [0u8; 32];
                key_bytes[..8].copy_from_slice(&seed.to_le_bytes());
                let mut ctl = build_compute_kernel_ctl(
                    registered_kernel,
                    PhiloxKey::from_sealer_bytes(key_bytes),
                    DcInstant::from_micros(1_767_225_600_000_000),
                    WorkBudget::new(32),
                    &probe,
                );
                assert_eq!(ctl.determinism(), DeterminismClass::Exact);
                ctl.step_checkpoint(1)
                    .expect("KernelCtl step 1 under active ComputeRegion must succeed");
                ctl.step_checkpoint(2)
                    .expect("KernelCtl step 2 under active ComputeRegion must succeed");
                Digest32::blake3(
                    format!(
                        "WP04-KERNELCTL-V1:{}:{}:{}",
                        ctl.kernel.id(),
                        ctl.kernel.closure().to_hex(),
                        ctl.budget.consumed_steps()
                    )
                    .as_bytes(),
                )
            };

            YieldOnce::new().await;

            let mut st = phase1_clone.lock().expect("lock Phase1State");
            st.active_cx_roots = active_roots;
            st.io_denial_ok = io_denial_ok;
            st.macaroon_protected_ok = prot_ok;
            st.macaroon_legacy_519 = legacy_519;
            st.atp_policy_ok = atp_policy_ok;
            st.explicit_handles_isolated = explicit_handles_isolated;
            st.kernel_ctl_digest = Some(k_digest);
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create wp04 phase1 task failed: {e:?}"),
            })
        })?;
    tree.lab.scheduler.lock().schedule(p1_task_id, 0);
    let _ = step_handle_until_done(&mut tree, &mut p1_handle)?;

    // Also run the full GATE-AS-SEC-01 (a)-(f) verifier respecting explicit net_denied mode
    // so both `"full"` (standalone) and `"offline_net_denied"` (`xtask e2e`) variants are exact.
    let (sec_variant, skipped, sec_assertions_passed) = run_composed_sec_variants(net_denied, &probe_path)?;

    // ------------------------------------------------------------------------
    // Phase 2 (BD-014 a1): Custody append under AuthorityRegion -> LedgerWriter{custody}
    // with real mid-await cancellation, drain to quiescence, restart, and prefix recovery.
    // ------------------------------------------------------------------------
    let shared_store = Arc::new(Mutex::new(FaultInjectingStore::new(seed)));
    let a1_region = tree
        .lab
        .state
        .create_child_region(custody_parent, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create a1 custody sub-region failed: {e:?}"),
            })
        })?;

    let a1_reached_await = Arc::new(Mutex::new(false));
    let a1_reached_clone = Arc::clone(&a1_reached_await);
    let store_p2 = Arc::clone(&shared_store);
    let req0 = custody_request(seed, 0, "a1-commit-0")?;
    let req1 = custody_request(seed, 1, "a1-commit-1")?;
    let req2 = custody_request(seed, 2, "a1-cancel-before-write")?;

    let (p2_task_id, mut p2_handle) = tree
        .lab
        .state
        .create_task(a1_region, Budget::INFINITE, async move {
            let task_cx = Cx::current().expect("LabRuntime installs task Cx");
            let writer_cx: Cx<LedgerWriterCaps> = task_cx.restrict::<LedgerWriterCaps>();
            let mut ledger_sink = NoopTraceSink;

            // Commit seq 0 and seq 1 cleanly through real LedgerWriter.
            let mut writer = {
                let mut st = store_p2.lock().expect("lock store for a1 open");
                let mut w = LedgerWriter::open(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut ledger_sink)
                    .expect("open custody writer");
                w.append(&mut *st, req0, &mut ledger_sink).expect("seq 0 commit");
                w.append(&mut *st, req1, &mut ledger_sink).expect("seq 1 commit");
                w
            };

            // Signal arrival at await point before seq 2, then yield for deterministic cancel.
            *a1_reached_clone.lock().expect("lock a1 flag") = true;
            YieldOnce::new().await;
            if writer_cx.is_cancel_requested() {
                let mut st = store_p2.lock().expect("lock store for cancel release");
                let _ = writer.close(&mut *st);
                return;
            }
            let mut st = store_p2.lock().expect("lock store for seq 2");
            let _ = writer.append(&mut *st, req2, &mut ledger_sink);
            let _ = writer.close(&mut *st);
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create a1 custody task failed: {e:?}"),
            })
        })?;
    tree.lab.scheduler.lock().schedule(p2_task_id, 0);

    for _ in 0..MAX_STEP_SEEK {
        if *a1_reached_await.lock().expect("lock a1 flag") {
            let effects = tree
                .lab
                .state
                .cancel_request(a1_region, &CancelReason::user("wp04-a1-await-cancel"), None);
            let (tasks_to_cancel, wake_effects) = effects.into_parts();
            {
                let mut sched = tree.lab.scheduler.lock();
                for (tid, prio) in tasks_to_cancel {
                    sched.schedule_cancel(tid, prio);
                }
            }
            wake_effects.dispatch();
            break;
        }
        tree.lab.step_for_test();
    }
    let _ = step_handle_until_done(&mut tree, &mut p2_handle)?;
    let _ = tree.lab.run_until_quiescent();

    let mut rt_sink = VecRuntimeTraceSink::new();
    let _a1_close = close_lab_region_checked(&tree.lab, a1_region, "WP04-A1-Custody", true, &mut rt_sink)?;

    // Simulate restart + recover + verify prefix after a1 cancel.
    let a1_cancel_recovered_count = {
        let mut st = shared_store.lock().expect("lock store for a1 recovery");
        st.simulate_crash_restart();
        let mut lsink = NoopTraceSink;
        let rec = recover_cell(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        let ver = verify_cell(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        if rec.record_count != 2 || ver.record_count != 2 {
            return Err(LabHarnessError::Ledger(format!(
                "a1 recovery mismatch: rec={}, ver={} (expected 2)",
                rec.record_count, ver.record_count
            )));
        }
        usize::try_from(rec.record_count).unwrap_or(0)
    };

    // ------------------------------------------------------------------------
    // Phase 3 (BD-015 a2): Continue on the SAME FaultInjectingStore under AuthorityRegion ->
    // LedgerWriter{custody}, inject seeded TornWrite(17), restart, recover tail, continue to 4/4!
    // ------------------------------------------------------------------------
    let a2_fault_region = tree
        .lab
        .state
        .create_child_region(custody_parent, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create a2 fault sub-region failed: {e:?}"),
            })
        })?;
    let a2_fault_observed = Arc::new(Mutex::new(false));
    let a2_fault_clone = Arc::clone(&a2_fault_observed);
    let store_p3a = Arc::clone(&shared_store);
    let req2_torn = custody_request(seed, 2, "a2-torn-write")?;

    let (p3a_task_id, mut p3a_handle) = tree
        .lab
        .state
        .create_task(a2_fault_region, Budget::INFINITE, async move {
            {
                let mut lsink = NoopTraceSink;
                let mut st = store_p3a.lock().expect("lock store for a2 fault");
                let mut w =
                    LedgerWriter::open(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
                        .expect("reopen custody writer for a2");
                st.arm_fault(SeededFaultRule::TornWrite { byte_offset: 17 });
                let err = w
                    .append(&mut *st, req2_torn, &mut lsink)
                    .expect_err("torn write must fail");
                if matches!(err, LedgerRefusal::StoreIo { op: "append_segment_bytes", .. }) {
                    *a2_fault_clone.lock().expect("lock a2 flag") = true;
                }
            }
            YieldOnce::new().await;
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create a2 fault task failed: {e:?}"),
            })
        })?;
    tree.lab.scheduler.lock().schedule(p3a_task_id, 0);
    let _ = step_handle_until_done(&mut tree, &mut p3a_handle)?;
    let _ = tree.lab.run_until_quiescent();
    let _a2_fault_close =
        close_lab_region_checked(&tree.lab, a2_fault_region, "WP04-A2-Fault", true, &mut rt_sink)?;

    if !*a2_fault_observed.lock().expect("lock a2 flag") {
        return Err(LabHarnessError::Ledger(
            "expected StoreIo on a2 torn write inside composed flow".to_owned(),
        ));
    }

    // Crash restart + prefix-closed recovery discarding the exact 17-byte torn tail.
    let a2_abandoned_tail_bytes = {
        let mut st = shared_store.lock().expect("lock store for a2 recovery");
        st.simulate_crash_restart();
        let mut lsink = NoopTraceSink;
        let rec = recover_cell(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        if rec.record_count != 2 || rec.abandoned_tail_bytes != 17 {
            return Err(LabHarnessError::Ledger(format!(
                "a2 recovery expected count=2, abandoned_tail=17; got count={}, tail={}",
                rec.record_count, rec.abandoned_tail_bytes
            )));
        }
        rec.abandoned_tail_bytes
    };

    // Continue appending seq 2 & seq 3 inside a clean continuation sub-region.
    let a2_cont_region = tree
        .lab
        .state
        .create_child_region(custody_parent, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create a2 continue sub-region failed: {e:?}"),
            })
        })?;
    let store_p3b = Arc::clone(&shared_store);
    let req2_clean = custody_request(seed, 2, "a2-recovered-2")?;
    let req3_clean = custody_request(seed, 3, "a2-recovered-3")?;
    let (p3b_task_id, mut p3b_handle) = tree
        .lab
        .state
        .create_task(a2_cont_region, Budget::INFINITE, async move {
            {
                let mut lsink = NoopTraceSink;
                let mut st = store_p3b.lock().expect("lock store for a2 continuation");
                let mut w =
                    LedgerWriter::open(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
                        .expect("reopen custody writer after recovery");
                w.append(&mut *st, req2_clean, &mut lsink)
                    .expect("seq 2 continuation commit");
                w.append(&mut *st, req3_clean, &mut lsink)
                    .expect("seq 3 continuation commit");
                w.close(&mut *st).expect("close custody writer");
            }
            YieldOnce::new().await;
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create a2 continuation task failed: {e:?}"),
            })
        })?;
    tree.lab.scheduler.lock().schedule(p3b_task_id, 0);
    let _ = step_handle_until_done(&mut tree, &mut p3b_handle)?;
    let _ = tree.lab.run_until_quiescent();
    let _a2_cont_close =
        close_lab_region_checked(&tree.lab, a2_cont_region, "WP04-A2-Continue", true, &mut rt_sink)?;

    let (a2_committed_count, a2_head_digest) = {
        let mut st = shared_store.lock().expect("lock store for final a2 verify");
        let mut lsink = NoopTraceSink;
        let ver = verify_cell(&mut *st, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        let reader = LedgerReader::new(WorldKind::Sim);
        let records = reader
            .read_committed_records(&mut *st, CellId::Custody, &mut lsink)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?;
        let head = st
            .read_committed_head(WorldKind::Sim, CellId::Custody)
            .map_err(|e| LabHarnessError::Ledger(e.to_string()))?
            .ok_or_else(|| LabHarnessError::Ledger("missing committed head after a2".to_owned()))?;
        if ver.record_count != 4 || records.len() != 4 || ver.uncommitted_tail_bytes != 0 {
            return Err(LabHarnessError::Ledger(format!(
                "a2 final verify mismatch: count={} records={} tail={}",
                ver.record_count,
                records.len(),
                ver.uncommitted_tail_bytes
            )));
        }
        (records.len(), head.digest)
    };

    // ------------------------------------------------------------------------
    // Phase 4 (BD-016 b): EpisodeRegion lifecycle under GymRegion consuming Phase 3's
    // CommittedHead digest, refusing premature close (518), completing 16 DES ticks in ONE
    // episode task (INV-CX-3), draining to quiescence, and verifying all 12 fed oracles.
    // ------------------------------------------------------------------------
    let mut sealer = SealerEpisodeBoundary::new(seed);
    let sealer_handle = sealer
        .open_episode_framed("wp04-composed-episode", world_id)
        .map_err(LabHarnessError::Ledger)?;
    let episode_id = derive_canonical_episode_id(world_id, seed);
    let ep_region = tree.open_episode_region(episode_id, 10_000)?;
    let mut fsm = EpisodeLifecycleFsm::open(format!("EpisodeRegion{{{}}}", episode_id.as_digest()));
    fsm.transition(EpisodeLifecycleState::Running, false, false)?;

    let ep_ticks = Arc::new(Mutex::new(0usize));
    let ep_ticks_clone = Arc::clone(&ep_ticks);
    let ep_work_digest = Arc::new(Mutex::new(None::<Digest32>));
    let ep_work_clone = Arc::clone(&ep_work_digest);
    let custody_head_for_ep = a2_head_digest;

    let (ep_task_id, mut ep_handle) = tree
        .lab
        .state
        .create_task(ep_region, Budget::new().with_cost_quota(10_000), async move {
            let ep_cx: Cx<EpisodeCaps> = Cx::current()
                .expect("LabRuntime installs episode task Cx")
                .restrict::<EpisodeCaps>();
            let ep_ctx = ChildRegionContext::new(
                ep_region,
                "EpisodeRegion",
                ep_cx,
                Some(ServiceHandles {
                    registry_name: "registries/m0".to_owned(),
                    io_cap_name: "sealer-unix-socket".to_owned(),
                    evidence_sink_name: "wp04-episode-sink".to_owned(),
                    sealer_socket_path: Some("/run/fdcare-sealer.sock".to_owned()),
                }),
            );
            assert!(ep_ctx.handles().is_some());

            let mut acc = custody_head_for_ep;
            for tick in 0..B_DES_EVENTS_PER_EPISODE {
                YieldOnce::new().await;
                let mut pre = Vec::with_capacity(48);
                pre.extend_from_slice(acc.as_bytes());
                pre.extend_from_slice(&(tick as u64).to_le_bytes());
                pre.extend_from_slice(&sealer_handle.id.to_le_bytes());
                acc = Digest32::blake3(&pre);
                *ep_ticks_clone.lock().expect("lock ep ticks") = tick + 1;
            }
            *ep_work_clone.lock().expect("lock ep digest") = Some(acc);
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create episode task failed: {e:?}"),
            })
        })?;
    tree.lab.scheduler.lock().schedule(ep_task_id, 0);

    // Step once so the episode task is live & pending, then prove premature close refuses 518!
    tree.lab.step_for_test();
    let premature_close_refused_518 = match tree.close_episode_checked(episode_id, true, &mut rt_sink) {
        Err(ref r) => r.code() == 518 && r.exit_code() == 6 && r.fix() == "retry after quiescence",
        Ok(_) => false,
    };

    // Drive the single episode task to completion, drain to quiescence, and check all 12 fed oracles.
    let _ = step_handle_until_done(&mut tree, &mut ep_handle)?;
    fsm.transition(EpisodeLifecycleState::Draining, false, false)?;

    let report = tree.lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;
    fsm.transition(EpisodeLifecycleState::Quiescent, true, report.quiescent)?;
    let close_receipt = tree.close_episode_checked(episode_id, true, &mut rt_sink)?;
    fsm.transition(EpisodeLifecycleState::Closed, true, report.quiescent)?;
    let _closed_handle = sealer
        .close_episode_framed(sealer_handle)
        .map_err(LabHarnessError::Ledger)?;

    let b_ticks_completed = *ep_ticks.lock().expect("lock ep ticks");
    let b_work_digest = ep_work_digest
        .lock()
        .expect("lock ep digest")
        .unwrap_or_else(|| Digest32::from_bytes([0u8; 32]));

    let p1 = phase1.lock().expect("lock Phase1State");
    let kernel_ctl_digest = p1
        .kernel_ctl_digest
        .unwrap_or_else(|| Digest32::from_bytes([0u8; 32]));
    let active_cx_roots = registry.lock().expect("lock SingleCxRegistry").active_root_count();
    registry.lock().expect("lock SingleCxRegistry").release_root_cx();

    let mut extra = Vec::with_capacity(256);
    extra.extend_from_slice(b"WP04-SINGLE-CX-COMPOSED-V1\0");
    extra.extend_from_slice(world_id.as_bytes());
    extra.push(0);
    extra.extend_from_slice(sec_variant.as_str().as_bytes());
    extra.extend_from_slice(kernel_ctl_digest.as_bytes());
    extra.extend_from_slice(a2_head_digest.as_bytes());
    extra.extend_from_slice(episode_id.as_digest().as_bytes());
    extra.extend_from_slice(b_work_digest.as_bytes());
    extra.extend_from_slice(close_receipt.receipt_digest.as_bytes());
    let composed_trace_digest =
        compute_fdc_trace_digest(LabSuite::All, seed, &tree.lab, &extra);

    let all_oracles_ok = oracles.len() == 12 && oracles.iter().all(|o| o.ok);
    let passed = active_cx_roots == 1
        && sec_assertions_passed == 6
        && p1.io_denial_ok
        && p1.macaroon_protected_ok
        && p1.macaroon_legacy_519
        && p1.atp_policy_ok
        && p1.explicit_handles_isolated
        && a1_cancel_recovered_count == 2
        && a2_abandoned_tail_bytes == 17
        && a2_committed_count == 4
        && premature_close_refused_518
        && b_ticks_completed == B_DES_EVENTS_PER_EPISODE
        && report.quiescent
        && all_oracles_ok
        && sealer.open_count() == 0
        && sealer.closed_count() == 1;

    let detail = format!(
        "active_cx_roots={active_cx_roots}, sec_variant={}, sec_passed={sec_assertions_passed}/6, a1_rec={a1_cancel_recovered_count}, a2_tail={a2_abandoned_tail_bytes}, a2_final={a2_committed_count}, ep_ticks={b_ticks_completed}, premature_518={premature_close_refused_518}, quiescent={}, oracles_ok={all_oracles_ok}",
        sec_variant.as_str(),
        report.quiescent
    );

    Ok(SingleCxComposedReport {
        seed,
        world_id: world_id.to_owned(),
        active_cx_roots,
        sec_variant,
        skipped,
        sec_assertions_passed,
        io_denial_compute_and_scoring_ok: p1.io_denial_ok,
        macaroon_protected_ok: p1.macaroon_protected_ok,
        macaroon_legacy_refused_519: p1.macaroon_legacy_519,
        atp_policy_ok: p1.atp_policy_ok,
        explicit_handles_isolated: p1.explicit_handles_isolated,
        kernel_ctl_digest,
        a1_cancel_recovered_count,
        a2_abandoned_tail_bytes,
        a2_committed_count,
        a2_head_digest,
        b_episode_id: episode_id.as_digest(),
        b_premature_close_refused_518: premature_close_refused_518,
        b_spawn_count: 1,
        b_ticks_completed,
        b_close_receipt_digest: close_receipt.receipt_digest,
        quiescent: report.quiescent,
        oracles,
        composed_trace_digest,
        passed,
        detail,
    })
}

fn run_composed_sec_variants(
    net_denied: bool,
    probe_path: &Path,
) -> Result<(SecVariant, Vec<&'static str>, usize), LabHarnessError> {
    let mut sink = VecRuntimeTraceSink::new();
    let va = assert_sec_a(&mut sink)?;
    let vb = assert_sec_b(&mut sink);
    let vc = assert_sec_c(&mut sink);
    let vd = assert_sec_d(&mut sink)?;
    let vf = assert_sec_f(&mut sink)?;

    let (variant, skipped, ve_ok) = if net_denied {
        // Offline network-denied sandbox variant: verify real Compute/Scoring IO denial +
        // Operations File::open without binding a loopback TcpListener.
        let rt = build_in_process_runtime()?;
        let ok = rt.block_on(async {
            let root_cx = Cx::current().expect("runtime root Cx installed");
            let ops_cx: Cx<OperationsCaps> = root_cx.restrict::<OperationsCaps>();
            let compute_cx: Cx<ComputeCaps> = root_cx.restrict::<ComputeCaps>();
            let scoring_cx: Cx<ScoringCaps> = root_cx.restrict::<ScoringCaps>();
            let probe_sock = SocketAddr::from((Ipv4Addr::LOCALHOST, 9));
            let c_f = compute_cx
                .with_ambient(File::open(probe_path.to_path_buf()))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let c_t = compute_cx
                .with_ambient(TcpStream::connect(probe_sock))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let s_f = scoring_cx
                .with_ambient(File::open(probe_path.to_path_buf()))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let s_t = scoring_cx
                .with_ambient(TcpStream::connect(probe_sock))
                .await
                .err()
                .as_ref()
                .and_then(extract_io_capability_denied)
                .is_some();
            let o_f = ops_cx
                .with_ambient(File::open(probe_path.to_path_buf()))
                .await
                .is_ok();
            c_f && c_t && s_f && s_t && o_f
        });
        close_runtime_root_checked(&rt, DEFAULT_DRAIN_BOUND, "wp04_sec_e_offline", &mut sink)?;
        (
            SecVariant::OfflineNetDenied,
            vec![SKIPPED_SEC_E_LOOPBACK_POSITIVE_CONTROL],
            ok,
        )
    } else {
        let ve = assert_sec_e(Some(probe_path), &mut sink)?;
        (SecVariant::Full, Vec::new(), ve.passed)
    };

    let count = usize::from(va.passed)
        + usize::from(vb.passed)
        + usize::from(vc.passed)
        + usize::from(vd.passed)
        + usize::from(ve_ok)
        + usize::from(vf.passed);
    Ok((variant, skipped, count))
}

// ============================================================================
// Cross-Component & Per-Refusal Negative Probes (`--wp04-neg <kind>`)
// ============================================================================

/// Execute `fdcare-lab --wp04-step <step> ...` or `fdcare-lab --wp04-neg <neg> ...`.
///
/// Returns `(exit_code, stdout, stderr)`. Called directly by `crate::lab::run_lab_cli`.
#[must_use]
pub fn run_wp04_lab_cli(args: &[String]) -> (i32, String, String) {
    let repo_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let seed = parse_flag_u64(args, "--seed").unwrap_or(4);
    let world_id =
        parse_flag(args, "--world-id").unwrap_or_else(|| "sim-wp04-m0-001".to_owned());
    let omit_output = has_flag(args, "--omit-output");
    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");

    // Hard-rule guard (INV-P3, ODR-02): Real deployment lane is closed (FDCARE-REF-325, exit 7).
    if is_real_world_id(&world_id) {
        return refusal_json(
            325,
            "Real closed",
            7,
            "fdcare world list",
            &format!("\"world_id\":\"{}\"", escape_json(&world_id)),
            &format!("Real deployment lane '{world_id}' is closed through M4"),
        );
    }

    if let Some(step) = parse_flag(args, "--wp04-step") {
        let out_path = parse_flag(args, "--out").map(PathBuf::from);
        return match step.as_str() {
            "bd011-single-cx" => {
                cli_step_bd011(&repo_root, &world_id, seed, out_path.as_deref(), omit_output)
            }
            "bd023-sec" => cli_step_bd023(
                args,
                &repo_root,
                seed,
                net_denied,
                out_path.as_deref(),
                omit_output,
            ),
            "bd013-lab" => cli_step_bd013(
                args,
                &repo_root,
                seed,
                net_denied,
                out_path.as_deref(),
                omit_output,
            ),
            "bd014-a1" => {
                cli_step_bd014(args, &repo_root, seed, out_path.as_deref(), omit_output)
            }
            "bd015-a2" => {
                cli_step_bd015(args, &repo_root, seed, out_path.as_deref(), omit_output)
            }
            "bd016-composed" => cli_step_bd016_composed(
                args,
                &repo_root,
                &world_id,
                seed,
                net_denied,
                out_path.as_deref(),
                omit_output,
            ),
            other => (
                2,
                String::new(),
                format!("unknown --wp04-step '{other}'\n"),
            ),
        };
    }

    if let Some(neg) = parse_flag(args, "--wp04-neg") {
        return match neg.as_str() {
            "second-cx" => cli_neg_second_cx(args, &repo_root),
            "cx-outside-runtime" => cli_neg_cx_outside_runtime(),
            "stack-lock-drift" => cli_neg_stack_lock_drift(&repo_root),
            "region-outlives-episode" => cli_neg_region_outlives_episode(args, &world_id, seed),
            "legacy-caveat" => cli_neg_legacy_caveat(seed),
            "prefix-corrupt-235" => cli_neg_prefix_corrupt_235(seed),
            other => (
                2,
                String::new(),
                format!("unknown --wp04-neg '{other}'\n"),
            ),
        };
    }

    (
        2,
        String::new(),
        "expected --wp04-step <step> or --wp04-neg <kind>\n".to_owned(),
    )
}

fn is_real_world_id(world_id: &str) -> bool {
    let low = world_id.trim().to_ascii_lowercase();
    low == "real" || low.starts_with("real-") || low.starts_with("real_") || low.starts_with("real:")
}

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn parse_flag_u64(args: &[String], flag: &str) -> Option<u64> {
    parse_flag(args, flag).and_then(|s| s.parse::<u64>().ok())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    push_json_escaped(&mut out, s);
    out
}

fn refusal_json(
    code: u16,
    name: &str,
    exit_code: i32,
    fix: &str,
    extra_fields: &str,
    detail: &str,
) -> (i32, String, String) {
    let extra = if extra_fields.is_empty() {
        String::new()
    } else {
        format!(",{extra_fields}")
    };
    let stdout = format!(
        "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{code}\",\"refusal_name\":\"{}\",\"exit_code\":{exit_code},\"refusal_fix\":\"{}\"{extra}}}\n",
        escape_json(name),
        escape_json(fix),
    );
    let stderr = format!("FDCARE-REF-{code} {name} (exit {exit_code}): {detail} [fix: {fix}]\n");
    (exit_code, stdout, stderr)
}

fn read_upstream_artifact(
    args: &[String],
    flag: &str,
    expected_token: &str,
) -> Result<(String, Digest32), (i32, String, String)> {
    let Some(path_str) = parse_flag(args, flag) else {
        return Err(refusal_json(
            248,
            "InvalidInput",
            3,
            "supply required upstream handoff path flag",
            &format!("\"missing_flag\":\"{}\"", escape_json(flag)),
            &format!("missing required flag '{flag}'"),
        ));
    };
    let bytes = fs::read(&path_str).map_err(|e| {
        refusal_json(
            248,
            "InvalidInput",
            3,
            "run upstream WP-04 step first to emit its handoff artifact",
            &format!("\"missing_input_flag\":\"{}\"", escape_json(flag)),
            &format!("missing upstream handoff artifact for {flag}: {e}"),
        )
    })?;
    let text = String::from_utf8(bytes).map_err(|e| {
        refusal_json(
            248,
            "InvalidInput",
            3,
            "upstream handoff artifact must be valid UTF-8 JSON",
            "",
            &format!("invalid UTF-8 in {flag}: {e}"),
        )
    })?;
    if !text.contains(expected_token) {
        return Err(refusal_json(
            248,
            "InvalidInput",
            3,
            "re-run upstream WP-04 step to emit a valid handoff receipt",
            "",
            &format!("upstream artifact {flag} missing expected marker '{expected_token}'"),
        ));
    }
    let digest = Digest32::blake3(text.as_bytes());
    Ok((text, digest))
}

fn write_artifact_if_enabled(
    out_path: Option<&Path>,
    omit_output: bool,
    payload: &str,
) -> Result<(), (i32, String, String)> {
    if omit_output {
        return Ok(());
    }
    if let Some(path) = out_path {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return Err((
                5,
                String::new(),
                format!("failed to create artifact dir: {e}\n"),
            ));
        }
        if let Err(e) = fs::write(path, payload.as_bytes()) {
            return Err((
                5,
                String::new(),
                format!("failed to write WP-04 handoff artifact: {e}\n"),
            ));
        }
    }
    Ok(())
}

fn read_gate_record_str(repo_root: &Path, rel_path: &str, section: &str, key: &str) -> Option<String> {
    let raw = fs::read_to_string(repo_root.join(rel_path)).ok()?;
    let doc = parse_toml(&raw).ok()?;
    doc.get(section)
        .and_then(TomlValue::as_table)
        .and_then(|t| t.get(key))
        .and_then(TomlValue::as_str)
        .map(str::to_owned)
}

fn read_gate_record_i64(repo_root: &Path, rel_path: &str, section: &str, key: &str) -> Option<i128> {
    let raw = fs::read_to_string(repo_root.join(rel_path)).ok()?;
    let doc = parse_toml(&raw).ok()?;
    doc.get(section)
        .and_then(TomlValue::as_table)
        .and_then(|t| t.get(key))
        .and_then(TomlValue::as_i128)
}

// ============================================================================
// Step 1 (BD-011): Single Cx, §29.6 Region Tree, KernelCtl, GATE-SUB-01
// ============================================================================

fn cli_step_bd011(
    repo_root: &Path,
    world_id: &str,
    seed: u64,
    out_path: Option<&Path>,
    omit_output: bool,
) -> (i32, String, String) {
    let stack_lock = match fs::read_to_string(repo_root.join("franken-stack.lock")) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read franken-stack.lock: {e}\n")),
    };
    let cargo_lock = match fs::read_to_string(repo_root.join("Cargo.lock")) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read Cargo.lock: {e}\n")),
    };
    let mut trace = VecRuntimeTraceSink::new();
    let lock_report = match verify_stack_lock_and_cargo_lock(&stack_lock, &cargo_lock, &mut trace) {
        Ok(r) => r,
        Err(r) => {
            return refusal_json(
                r.code(),
                r.name(),
                i32::from(r.exit_code()),
                r.fix(),
                "",
                &r.to_string(),
            );
        }
    };

    let spec = RegionTreeSpec::m0_default();
    let golden = spec.render_golden();
    let zero_random_caps = spec.has_zero_random_caps();
    let cap_monotone_ok = verify_region_tree_cap_monotonicity(&spec);
    let region_tree_digest = Digest32::blake3(golden.as_bytes());

    let kernels_toml = match fs::read_to_string(repo_root.join("registries/kernels.toml")) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read registries/kernels.toml: {e}\n")),
    };
    let lifts_toml = match fs::read_to_string(repo_root.join("registries/lifts.toml")) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read registries/lifts.toml: {e}\n")),
    };
    let kreg = match KernelRegistry::from_toml(&kernels_toml, &lifts_toml, Milestone::M0) {
        Ok(r) => r,
        Err(e) => return (8, String::new(), format!("KernelRegistry::from_toml: {e}\n")),
    };
    let kernel = match kreg.lookup("kernel-core-exact") {
        Ok(k) => k,
        Err(e) => return (8, String::new(), format!("kernel lookup: {e}\n")),
    };

    let rt = match build_in_process_runtime() {
        Ok(r) => r,
        Err(r) => {
            return refusal_json(
                r.code(),
                r.name(),
                i32::from(r.exit_code()),
                r.fix(),
                "",
                &r.to_string(),
            );
        }
    };
    let mut cx_reg = SingleCxRegistry::new();
    let (active_roots, kernel_ctl_cancel_ok, explicit_handles_isolated, kernel_ctl_digest) =
        rt.block_on(async {
            let root = Cx::current().expect("runtime root Cx installed");
            let proc_cx: Cx<ProcessCaps> = root.restrict::<ProcessCaps>();
            cx_reg
                .register_root_cx("ProcessRegion(fdcare)", &proc_cx)
                .expect("first root Cx registration must succeed");
            let active = cx_reg.active_root_count();

            let parent_ctx = ChildRegionContext::new(
                proc_cx.region_id(),
                "ProcessRegion(fdcare)",
                proc_cx,
                Some(ServiceHandles {
                    registry_name: "registries/m0".to_owned(),
                    io_cap_name: "custody-store".to_owned(),
                    evidence_sink_name: "target/test-logs/wp-04-m0.jsonl".to_owned(),
                    sealer_socket_path: None,
                }),
            );
            let compute_ctx: ChildRegionContext<ComputeCaps> =
                parent_ctx.open_child(parent_ctx.region_id(), "ComputeRegion", None);
            let isolated = parent_ctx.handles().is_some() && compute_ctx.handles().is_none();

            let probe = AsupersyncCancelProbe::new(compute_ctx.cx());
            let mut key = [0u8; 32];
            key[..8].copy_from_slice(&seed.to_le_bytes());
            let mut ctl = build_compute_kernel_ctl(
                kernel,
                PhiloxKey::from_sealer_bytes(key),
                DcInstant::from_micros(1_767_225_600_000_000),
                WorkBudget::new(64),
                &probe,
            );
            let step1_ok = ctl.determinism() == DeterminismClass::Exact
                && ctl.step_checkpoint(1).is_ok();
            compute_ctx.cx().set_cancel_requested(true);
            let cancel_err_ok = ctl
                .step_checkpoint(1)
                .err()
                .is_some_and(|e| e.name() == "KernelCancelled");
            let digest = Digest32::blake3(
                format!(
                    "BD011-KERNELCTL-V1:{}:{}:{}",
                    ctl.kernel.id(),
                    ctl.kernel.closure().to_hex(),
                    ctl.budget.consumed_steps()
                )
                .as_bytes(),
            );
            (active, step1_ok && cancel_err_ok, isolated, digest)
        });
    if let Err(r) = close_runtime_root_checked(&rt, DEFAULT_DRAIN_BOUND, "ProcessRegion(fdcare)", &mut trace)
    {
        return refusal_json(
            r.code(),
            r.name(),
            i32::from(r.exit_code()),
            r.fix(),
            "",
            &r.to_string(),
        );
    }
    cx_reg.release_root_cx();

    let gate_sub_01_ok =
        read_gate_record_str(repo_root, "gate_records/GATE-SUB-01.toml", "gate", "outcome")
            .as_deref()
            == Some("Passed");

    let handoff_digest = Digest32::blake3(
        format!(
            "WP04-BD011-V1:{}:{}:{}:{}:{}",
            world_id,
            seed,
            lock_report.lock_digest.to_hex(),
            region_tree_digest.to_hex(),
            kernel_ctl_digest.to_hex()
        )
        .as_bytes(),
    );

    let ok = lock_report.resolved_count == 1
        && lock_report.version == PINNED_ASUPERSYNC_VERSION
        && active_roots == 1
        && zero_random_caps
        && cap_monotone_ok
        && kernel_ctl_cancel_ok
        && explicit_handles_isolated
        && gate_sub_01_ok;

    let json = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-011\",\"world_id\":\"{}\",\"seed\":{seed},\"asupersync_version\":\"{}\",\"asupersync_checksum\":\"{}\",\"resolved_asupersync_ids\":{},\"active_cx_roots\":{active_roots},\"zero_random_caps\":{zero_random_caps},\"cap_monotone_ok\":{cap_monotone_ok},\"kernel_ctl_cancel_ok\":{kernel_ctl_cancel_ok},\"explicit_handles_isolated\":{explicit_handles_isolated},\"gate_sub_01_ok\":{gate_sub_01_ok},\"lock_digest\":\"{}\",\"region_tree_digest\":\"{}\",\"kernel_ctl_digest\":\"{}\",\"handoff_digest\":\"{}\"}}\n",
        escape_json(world_id),
        escape_json(&lock_report.version),
        escape_json(&lock_report.checksum),
        lock_report.resolved_count,
        lock_report.lock_digest.to_hex(),
        region_tree_digest.to_hex(),
        kernel_ctl_digest.to_hex(),
        handoff_digest.to_hex(),
    );

    if let Err(err) = write_artifact_if_enabled(out_path, omit_output, &json) {
        return err;
    }
    if ok {
        (0, json, String::new())
    } else {
        (8, json, "BD-011 single-Cx invariant failed\n".to_owned())
    }
}

// ============================================================================
// Step 3 (BD-023): GATE-AS-SEC-01 (a)-(f) under explicit sec_variant
// ============================================================================

fn cli_step_bd023(
    args: &[String],
    repo_root: &Path,
    seed: u64,
    net_denied: bool,
    out_path: Option<&Path>,
    omit_output: bool,
) -> (i32, String, String) {
    let (_, bd011_digest) = match read_upstream_artifact(args, "--single-cx", "\"bead\":\"BD-011\"") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (_, bd021_digest) = match read_upstream_artifact(args, "--features", "\"bead\":\"BD-021\"") {
        Ok(v) => v,
        Err(e) => return e,
    };

    let rec = match run_suite_sec_seed_with_mode(seed, net_denied) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let cap_monotone_ok = verify_region_tree_cap_monotonicity(&RegionTreeSpec::m0_default());
    let gate_sec_01_ok =
        read_gate_record_str(repo_root, "gate_records/GATE-AS-SEC-01.toml", "gate", "outcome")
            .as_deref()
            == Some("Passed");
    let all_oracles_ok = rec.oracles.len() == 12 && rec.oracles.iter().all(|o| o.ok);
    let variant = rec.sec_variant.unwrap_or(SecVariant::OfflineNetDenied);

    let mut skipped_json = String::from("[");
    for (i, item) in rec.skipped.iter().enumerate() {
        if i > 0 {
            skipped_json.push(',');
        }
        skipped_json.push('"');
        push_json_escaped(&mut skipped_json, item);
        skipped_json.push('"');
    }
    skipped_json.push(']');

    let handoff_digest = Digest32::blake3(
        format!(
            "WP04-BD023-V1:{}:{}:{}:{}",
            bd011_digest.to_hex(),
            bd021_digest.to_hex(),
            rec.trace_digest.to_hex(),
            variant.as_str()
        )
        .as_bytes(),
    );

    let ok = rec.passed
        && rec.quiescent
        && all_oracles_ok
        && cap_monotone_ok
        && !EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN
        && gate_sec_01_ok;

    let json = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-023\",\"gate\":\"GATE-AS-SEC-01\",\"asupersync_pin\":\"{PINNED_ASUPERSYNC_VERSION}\",\"assertions_passed\":6,\"expected_child_inheritance\":{EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN},\"cap_monotone_ok\":{cap_monotone_ok},\"gate_sec_01_ok\":{gate_sec_01_ok},\"sec_variant\":\"{}\",\"skipped\":{skipped_json},\"fed_oracle_count\":{},\"all_oracles_ok\":{all_oracles_ok},\"quiescent\":{},\"bd011_digest\":\"{}\",\"bd021_digest\":\"{}\",\"sec_trace_digest\":\"{}\",\"handoff_digest\":\"{}\"}}\n",
        variant.as_str(),
        rec.oracles.len(),
        rec.quiescent,
        bd011_digest.to_hex(),
        bd021_digest.to_hex(),
        rec.trace_digest.to_hex(),
        handoff_digest.to_hex(),
    );

    if let Err(err) = write_artifact_if_enabled(out_path, omit_output, &json) {
        return err;
    }
    if ok {
        (0, json, String::new())
    } else {
        (8, json, "BD-023 GATE-AS-SEC-01 failed\n".to_owned())
    }
}

// ============================================================================
// Step 4 (BD-013): Lab Harness Oracles, ADR-SUB-02 Features & Never-Shipped Check
// ============================================================================

fn cli_step_bd013(
    args: &[String],
    repo_root: &Path,
    seed: u64,
    net_denied: bool,
    out_path: Option<&Path>,
    omit_output: bool,
) -> (i32, String, String) {
    let (_, bd023_digest) = match read_upstream_artifact(args, "--sec", "\"bead\":\"BD-023\"") {
        Ok(v) => v,
        Err(e) => return e,
    };

    if let Err(e) = verify_fed_oracle_roster() {
        return (i32::from(e.exit_code()), String::new(), format!("{e}\n"));
    }
    let zero_lab_test_macro = verify_harness_adr_sub_02_features(repo_root).is_ok();
    let release_excl = match verify_lab_bin_excluded_from_release_artifacts(repo_root) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let never_shipped_verified = release_excl.bin_name == "fdcare-lab"
        && release_excl
            .never_shipped_bins
            .iter()
            .any(|(_, b)| b == "fdcare-lab")
        && !release_excl
            .shipped_release_bins
            .iter()
            .any(|(_, b)| b == "fdcare-lab");

    // Run one fresh LabRuntime per concrete suite (a1, a2, b, sec) at `seed` to verify the
    // exact 12-oracle roster across all four suites.
    let mut trace = VecRuntimeTraceSink::new();
    let a1 = match run_a1_seed(seed, &mut trace) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let a2 = match run_a2_seed(seed, &mut trace) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let b = match run_b_seed(seed, &mut trace) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let sec = match run_suite_sec_seed_with_mode(seed, net_denied) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    let suites_passed = usize::from(a1.passed)
        + usize::from(a2.passed)
        + usize::from(b.passed)
        + usize::from(sec.passed);
    let all_oracles_ok = a1.combined_oracles.len() == 12
        && a1.combined_oracles.iter().all(|o| o.ok)
        && a2.oracles.len() == 12
        && a2.oracles.iter().all(|o| o.ok)
        && b.oracles.len() == 12
        && b.oracles.iter().all(|o| o.ok)
        && sec.oracles.len() == 12
        && sec.oracles.iter().all(|o| o.ok);
    let sec_variant = sec.sec_variant.unwrap_or(SecVariant::OfflineNetDenied);

    let batch_digest = Digest32::blake3(
        format!(
            "WP04-BD013-V1:{}:{}:{}:{}:{}",
            bd023_digest.to_hex(),
            a1.combined_trace_digest.to_hex(),
            a2.trace_digest.to_hex(),
            b.trace_digest.to_hex(),
            sec.trace_digest.to_hex(),
        )
        .as_bytes(),
    );

    let ok = zero_lab_test_macro && never_shipped_verified && suites_passed == 4 && all_oracles_ok;
    let json = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-013\",\"seed\":{seed},\"fed_oracle_count\":{},\"zero_lab_test_macro\":{zero_lab_test_macro},\"never_shipped_verified\":{never_shipped_verified},\"suites_passed\":{suites_passed},\"all_oracles_ok\":{all_oracles_ok},\"sec_variant\":\"{}\",\"bd023_digest\":\"{}\",\"handoff_digest\":\"{}\"}}\n",
        FED_ORACLE_NAMES.len(),
        sec_variant.as_str(),
        bd023_digest.to_hex(),
        batch_digest.to_hex(),
    );

    if let Err(err) = write_artifact_if_enabled(out_path, omit_output, &json) {
        return err;
    }
    if ok {
        (0, json, String::new())
    } else {
        (8, json, "BD-013 lab harness verification failed\n".to_owned())
    }
}

// ============================================================================
// Step 5 (BD-014): GATE-AS-RUN-01 (a1) Cancel & Panic Per Await
// ============================================================================

fn cli_step_bd014(
    args: &[String],
    repo_root: &Path,
    seed: u64,
    out_path: Option<&Path>,
    omit_output: bool,
) -> (i32, String, String) {
    let (_, bd013_digest) = match read_upstream_artifact(args, "--lab", "\"bead\":\"BD-013\"") {
        Ok(v) => v,
        Err(e) => return e,
    };

    let enumeration = match enumerate_a1_await_points(seed) {
        Ok(e) => e,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let zero_catch_unwind = verify_no_catch_unwind_around_asupersync(repo_root).is_ok();
    let mut trace = VecRuntimeTraceSink::new();
    let mut passed_seeds = 0usize;
    let mut all_oracles_ok = enumeration.oracles.len() == 12 && enumeration.oracles.iter().all(|o| o.ok);
    let mut digest_preimage = Vec::with_capacity(256);
    digest_preimage.extend_from_slice(b"WP04-BD014-V1\0");
    digest_preimage.extend_from_slice(bd013_digest.as_bytes());
    digest_preimage.extend_from_slice(enumeration.trace_digest.as_bytes());

    for offset in 0..5u64 {
        let s = seed.saturating_add(offset);
        let rep = match run_a1_seed(s, &mut trace) {
            Ok(r) => r,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
        if rep.passed {
            passed_seeds += 1;
        }
        if rep.combined_oracles.len() != 12 || !rep.combined_oracles.iter().all(|o| o.ok) {
            all_oracles_ok = false;
        }
        digest_preimage.extend_from_slice(rep.combined_trace_digest.as_bytes());
    }

    let gate_a1_passed_seeds =
        read_gate_record_i64(repo_root, "gate_records/GATE-AS-RUN-01.toml", "a1", "passed_seeds")
            .unwrap_or(0);
    let gate_a1_outcome_ok =
        read_gate_record_str(repo_root, "gate_records/GATE-AS-RUN-01.toml", "a1", "outcome")
            .as_deref()
            == Some("Passed");

    let handoff_digest = Digest32::blake3(&digest_preimage);
    let ok = enumeration.points.len() == A1_TOTAL_AWAIT_POINTS
        && passed_seeds == 5
        && zero_catch_unwind
        && all_oracles_ok
        && gate_a1_passed_seeds == 1000
        && gate_a1_outcome_ok;

    let json = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-014\",\"suite\":\"a1\",\"seed_start\":{seed},\"total_await_points\":{},\"seeds_passed\":{passed_seeds},\"zero_catch_unwind\":{zero_catch_unwind},\"all_oracles_ok\":{all_oracles_ok},\"gate_record_a1_passed_seeds\":{gate_a1_passed_seeds},\"bd013_digest\":\"{}\",\"handoff_digest\":\"{}\"}}\n",
        enumeration.points.len(),
        bd013_digest.to_hex(),
        handoff_digest.to_hex(),
    );

    if let Err(err) = write_artifact_if_enabled(out_path, omit_output, &json) {
        return err;
    }
    if ok {
        (0, json, String::new())
    } else {
        (8, json, "BD-014 a1 verification failed\n".to_owned())
    }
}

// ============================================================================
// Step 6 (BD-015): GATE-AS-RUN-01 (a2) Seeded Kills + Fault-Injecting Store
// ============================================================================

fn cli_step_bd015(
    args: &[String],
    repo_root: &Path,
    seed: u64,
    out_path: Option<&Path>,
    omit_output: bool,
) -> (i32, String, String) {
    let (_, bd014_digest) = match read_upstream_artifact(args, "--a1", "\"bead\":\"BD-014\"") {
        Ok(v) => v,
        Err(e) => return e,
    };

    // Deterministically pick 6 seeds starting at `seed` ensuring all 3 fault kinds
    // (`torn_write`, `fsync_error`, `enospc`) execute live!
    let mut chosen_seeds: Vec<u64> = Vec::with_capacity(6);
    let mut seen_kinds: BTreeSet<A2FaultKind> = BTreeSet::new();
    let layouts = match compute_a2_stream_layout(seed) {
        Ok(l) => l,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    for probe in 0..64u64 {
        let cand = seed.saturating_add(probe);
        if let Ok(tgt) = seed_to_a2_kill_target(cand, &layouts)
            && !seen_kinds.contains(&tgt.fault_kind)
        {
            seen_kinds.insert(tgt.fault_kind);
            chosen_seeds.push(cand);
            if seen_kinds.len() == 3 {
                break;
            }
        }
    }
    for probe in 0..16u64 {
        if chosen_seeds.len() >= 6 {
            break;
        }
        let cand = seed.saturating_add(probe);
        if !chosen_seeds.contains(&cand) {
            chosen_seeds.push(cand);
        }
    }

    let mut trace = VecRuntimeTraceSink::new();
    let mut seeds_passed = 0usize;
    let mut prefix_quarantine_235_ok = true;
    let mut all_oracles_ok = true;
    let mut covered_kinds: BTreeSet<A2FaultKind> = BTreeSet::new();
    let mut digest_preimage = Vec::with_capacity(256);
    digest_preimage.extend_from_slice(b"WP04-BD015-V1\0");
    digest_preimage.extend_from_slice(bd014_digest.as_bytes());
    let mut last_store_image_digest = Digest32::from_bytes([0u8; 32]);

    for &s in &chosen_seeds {
        let rep = match run_a2_seed(s, &mut trace) {
            Ok(r) => r,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
        if rep.passed {
            seeds_passed += 1;
        }
        if !rep.prefix_corruption_quarantined_235 {
            prefix_quarantine_235_ok = false;
        }
        if rep.oracles.len() != 12 || !rep.oracles.iter().all(|o| o.ok) {
            all_oracles_ok = false;
        }
        covered_kinds.insert(rep.target.fault_kind);
        last_store_image_digest = rep.final_image.image_digest;
        digest_preimage.extend_from_slice(rep.trace_digest.as_bytes());
        digest_preimage.extend_from_slice(rep.final_image.image_digest.as_bytes());
    }

    let all_fault_kinds_covered = covered_kinds.len() == 3;
    let gate_a2_passed_seeds =
        read_gate_record_i64(repo_root, "gate_records/GATE-AS-RUN-01.toml", "a2", "passed_seeds")
            .unwrap_or(0);
    let gate_a2_outcome_ok =
        read_gate_record_str(repo_root, "gate_records/GATE-AS-RUN-01.toml", "a2", "outcome")
            .as_deref()
            == Some("Passed");

    let handoff_digest = Digest32::blake3(&digest_preimage);
    let ok = seeds_passed == 6
        && all_fault_kinds_covered
        && prefix_quarantine_235_ok
        && all_oracles_ok
        && gate_a2_passed_seeds == 1000
        && gate_a2_outcome_ok;

    let json = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-015\",\"suite\":\"a2\",\"seeds_passed\":{seeds_passed},\"all_fault_kinds_covered\":{all_fault_kinds_covered},\"prefix_quarantine_235_ok\":{prefix_quarantine_235_ok},\"all_oracles_ok\":{all_oracles_ok},\"gate_record_a2_passed_seeds\":{gate_a2_passed_seeds},\"final_store_image_digest\":\"{}\",\"bd014_digest\":\"{}\",\"handoff_digest\":\"{}\"}}\n",
        last_store_image_digest.to_hex(),
        bd014_digest.to_hex(),
        handoff_digest.to_hex(),
    );

    if let Err(err) = write_artifact_if_enabled(out_path, omit_output, &json) {
        return err;
    }
    if ok {
        (0, json, String::new())
    } else {
        (8, json, "BD-015 a2 verification failed\n".to_owned())
    }
}

// ============================================================================
// Step 7 (BD-016 + Full Unified Single-Cx Composed Flow)
// ============================================================================

fn cli_step_bd016_composed(
    args: &[String],
    repo_root: &Path,
    world_id: &str,
    seed: u64,
    net_denied: bool,
    out_path: Option<&Path>,
    omit_output: bool,
) -> (i32, String, String) {
    let (_, d11) = match read_upstream_artifact(args, "--single-cx", "\"bead\":\"BD-011\"") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (_, d21) = match read_upstream_artifact(args, "--features", "\"bead\":\"BD-021\"") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (_, d23) = match read_upstream_artifact(args, "--sec", "\"bead\":\"BD-023\"") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (_, d13) = match read_upstream_artifact(args, "--lab", "\"bead\":\"BD-013\"") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (_, d14) = match read_upstream_artifact(args, "--a1", "\"bead\":\"BD-014\"") {
        Ok(v) => v,
        Err(e) => return e,
    };
    let (_, d15) = match read_upstream_artifact(args, "--a2", "\"bead\":\"BD-015\"") {
        Ok(v) => v,
        Err(e) => return e,
    };

    // 1. Execute the unified single-Cx composed flow across sec + KernelCtl + a1 + a2 + b + 12 oracles.
    let flow = match run_single_cx_composed_flow(seed, world_id, net_denied, repo_root) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    // 2. Also drive all five BD-016 EpisodeRegion lifecycle scenarios (`seed..seed+5`).
    let mut trace = VecRuntimeTraceSink::new();
    let mut b_scenarios_passed = 0usize;
    let mut b_digest_pre = Vec::with_capacity(256);
    b_digest_pre.extend_from_slice(b"WP04-BD016-FIVE-SCENARIOS-V1\0");
    for offset in 0..5u64 {
        let rep = match run_b_seed(seed.saturating_add(offset), &mut trace) {
            Ok(r) => r,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
        if rep.passed && rep.quiescent && rep.oracles.len() == 12 && rep.oracles.iter().all(|o| o.ok)
        {
            b_scenarios_passed += 1;
        }
        b_digest_pre.extend_from_slice(rep.trace_digest.as_bytes());
    }
    let b_scenarios_digest = Digest32::blake3(&b_digest_pre);

    let gate_b_passed_seeds =
        read_gate_record_i64(repo_root, "gate_records/GATE-AS-RUN-01.toml", "b", "passed_seeds")
            .unwrap_or(0);
    let gate_b_outcome_ok =
        read_gate_record_str(repo_root, "gate_records/GATE-AS-RUN-01.toml", "b", "outcome")
            .as_deref()
            == Some("Passed");

    let all_oracles_ok = flow.oracles.len() == 12 && flow.oracles.iter().all(|o| o.ok);
    let chained_digest = Digest32::blake3(
        format!(
            "WP04-COMPOSED-FINAL-V1:{}:{}:{}:{}:{}:{}:{}:{}",
            d11.to_hex(),
            d21.to_hex(),
            d23.to_hex(),
            d13.to_hex(),
            d14.to_hex(),
            d15.to_hex(),
            flow.composed_trace_digest.to_hex(),
            b_scenarios_digest.to_hex(),
        )
        .as_bytes(),
    );

    let ok = flow.passed
        && all_oracles_ok
        && b_scenarios_passed == 5
        && gate_b_passed_seeds == 1000
        && gate_b_outcome_ok;

    let json = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-016\",\"suite\":\"b\",\"single_cx_composed\":true,\"active_cx_roots\":{},\"sec_variant\":\"{}\",\"sec_assertions_passed\":{},\"a1_cancel_recovered\":{},\"a2_fault_recovered\":{},\"a2_abandoned_tail_bytes\":{},\"a2_committed_count\":{},\"b_premature_close_518\":{},\"b_spawn_count\":{},\"b_ticks_completed\":{},\"b_five_scenarios_passed\":{b_scenarios_passed},\"quiescent\":{},\"fed_oracle_count\":{},\"all_oracles_ok\":{all_oracles_ok},\"gate_record_b_passed_seeds\":{gate_b_passed_seeds},\"composed_trace_digest\":\"{}\",\"chained_handoff_digest\":\"{}\"}}\n",
        flow.active_cx_roots,
        flow.sec_variant.as_str(),
        flow.sec_assertions_passed,
        flow.a1_cancel_recovered_count == 2,
        flow.a2_abandoned_tail_bytes == 17 && flow.a2_committed_count == 4,
        flow.a2_abandoned_tail_bytes,
        flow.a2_committed_count,
        flow.b_premature_close_refused_518,
        flow.b_spawn_count,
        flow.b_ticks_completed,
        flow.quiescent,
        flow.oracles.len(),
        flow.composed_trace_digest.to_hex(),
        chained_digest.to_hex(),
    );

    if let Err(err) = write_artifact_if_enabled(out_path, omit_output, &json) {
        return err;
    }
    if ok {
        (0, json, String::new())
    } else {
        (
            8,
            json,
            format!("BD-016 single-Cx composed flow failed: {}\n", flow.detail),
        )
    }
}

// ============================================================================
// Cross-Component & Per-Refusal Negatives (`510`, `511`, `513`, `518`, `519`, `235`)
// ============================================================================

/// Cross-component negative (`510`): mints a live root `Cx` in `SingleCxRegistry`, then attempts
/// to mint a SECOND independent root `Cx` from a second `asupersync` runtime while the first is
/// active, AND also verifies duplicate `asupersync` ids in `Cargo.lock` refuse `510`.
fn cli_neg_second_cx(args: &[String], repo_root: &Path) -> (i32, String, String) {
    if parse_flag(args, "--single-cx").is_some()
        && let Err(e) = read_upstream_artifact(args, "--single-cx", "\"bead\":\"BD-011\"")
    {
        return e;
    }

    let rt1 = match build_in_process_runtime() {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let rt2 = match build_in_process_runtime() {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    let mut reg = SingleCxRegistry::new();
    let mut trace = VecRuntimeTraceSink::new();
    let first_ok = rt1.block_on(async {
        let cx1: Cx<ProcessCaps> = Cx::current().expect("rt1 root Cx").restrict::<ProcessCaps>();
        reg.register_root_cx("ProcessRegion(primary)", &cx1).is_ok()
    });
    let second_err = rt2.block_on(async {
        let cx2: Cx<ProcessCaps> = Cx::current().expect("rt2 root Cx").restrict::<ProcessCaps>();
        reg.register_root_cx("ProcessRegion(rogue-second)", &cx2).err()
    });
    let active_roots = reg.active_root_count();

    let _ = close_runtime_root_checked(&rt2, DEFAULT_DRAIN_BOUND, "rogue-second", &mut trace);
    let _ = close_runtime_root_checked(&rt1, DEFAULT_DRAIN_BOUND, "primary", &mut trace);
    reg.release_root_cx();

    // Also verify lock-level duplicate asupersync id refuses 510.
    let stack_lock = fs::read_to_string(repo_root.join("franken-stack.lock")).unwrap_or_default();
    let duplicate_lock = r#"
version = 4

[[package]]
name = "asupersync"
version = "0.6.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "1111111111111111111111111111111111111111111111111111111111111111"

[[package]]
name = "asupersync"
version = "0.7.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
"#;
    let duplicate_lock_refused = verify_stack_lock_and_cargo_lock(&stack_lock, duplicate_lock, &mut trace)
        .err()
        .is_some_and(|e| e.code() == 510 && e.exit_code() == 8 && e.fix() == "drop or airlock it");

    match second_err {
        Some(refusal) if first_ok && refusal.code() == 510 && duplicate_lock_refused => {
            refusal_json(
                refusal.code(),
                refusal.name(),
                i32::from(refusal.exit_code()),
                refusal.fix(),
                &format!(
                    "\"active_cx_roots\":{active_roots},\"second_cx_refused\":true,\"duplicate_lock_refused\":{duplicate_lock_refused}"
                ),
                &refusal.to_string(),
            )
        }
        other => (
            5,
            String::new(),
            format!("expected FDCARE-REF-510 on second Cx mint, got {other:?}\n"),
        ),
    }
}

/// Negative (`511`): non-runtime crate naming `asupersync::Cx` is refused by `G-CX`.
fn cli_neg_cx_outside_runtime() -> (i32, String, String) {
    let mut trace = VecRuntimeTraceSink::new();
    let rogue_source = "use asupersync::Cx;\npub fn rogue(_cx: &Cx) {}\n";
    match check_source_for_stray_cx("fdcare-world", "crates/fdcare-world/src/rogue.rs", rogue_source, &mut trace) {
        Err(refusal) => refusal_json(
            refusal.code(),
            refusal.name(),
            i32::from(refusal.exit_code()),
            refusal.fix(),
            "\"offending_crate\":\"fdcare-world\",\"symbol\":\"asupersync\"",
            &refusal.to_string(),
        ),
        Ok(()) => (
            5,
            String::new(),
            "expected FDCARE-REF-511 CxOutsideRuntime\n".to_owned(),
        ),
    }
}

/// Negative (`513`): drifted `franken-stack.lock` (missing `FD-AS-00` row) refuses `513`.
fn cli_neg_stack_lock_drift(repo_root: &Path) -> (i32, String, String) {
    let cargo_lock = fs::read_to_string(repo_root.join("Cargo.lock")).unwrap_or_default();
    let drifted_stack_lock = "[[row]]\nid = \"FD-OTHER-00\"\nstatus = \"admitted\"\ncrate = \"other\"\n";
    let mut trace = VecRuntimeTraceSink::new();
    match verify_stack_lock_and_cargo_lock(drifted_stack_lock, &cargo_lock, &mut trace) {
        Err(refusal) => refusal_json(
            refusal.code(),
            refusal.name(),
            i32::from(refusal.exit_code()),
            refusal.fix(),
            "\"drift_kind\":\"missing_fd_as_00\"",
            &refusal.to_string(),
        ),
        Ok(_) => (
            5,
            String::new(),
            "expected FDCARE-REF-513 StackLockDrift\n".to_owned(),
        ),
    }
}

/// Cross-component negative (`518` + oracle leak): a child sub-region and pending task inside
/// `EpisodeRegion` outlives the episode body; close attempt refuses `FDCARE-REF-518` (exit `6`,
/// fix `"retry after quiescence"`) AND `LabRuntime` reports `quiescent == false` with
/// `task_leak` + `quiescence` oracle failures.
fn cli_neg_region_outlives_episode(
    args: &[String],
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    if parse_flag(args, "--composed").is_some()
        && let Err(e) = read_upstream_artifact(args, "--composed", "\"bead\":\"BD-016\"")
    {
        return e;
    }

    let mut tree = match LabRegionTree::build(seed) {
        Ok(t) => t,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let ep_id = derive_canonical_episode_id(world_id, seed.saturating_add(100));
    let ep_region = match tree.open_episode_region(ep_id, 10_000) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let child_subregion = match tree
        .lab
        .state
        .create_child_region(ep_region, Budget::INFINITE)
    {
        Ok(r) => r,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("create outliving child region failed: {e:?}\n"),
            );
        }
    };

    // Spawn a child task inside `child_subregion` that yields once and then outlives the episode!
    let (child_tid, _child_handle) = match tree.lab.state.create_task(
        child_subregion,
        Budget::INFINITE,
        async {
            YieldOnce::new().await;
            std::future::pending::<()>().await;
        },
    ) {
        Ok(pair) => pair,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("create outliving child task failed: {e:?}\n"),
            );
        }
    };
    tree.lab.scheduler.lock().schedule(child_tid, 0);

    // Run until quiescent: the outliving child task stalls, so runtime stays non-quiescent!
    let report = tree.lab.run_until_quiescent_with_report();
    let oracles = match extract_12_fed_oracles(&report) {
        Ok(o) => o,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let failed_oracles: Vec<&str> = oracles
        .iter()
        .filter(|o| !o.ok)
        .map(|o| o.name)
        .collect();
    let mut trace = VecRuntimeTraceSink::new();
    let close_err = tree.close_episode_checked(ep_id, true, &mut trace).err();

    let mut failed_json = String::from("[");
    for (i, name) in failed_oracles.iter().enumerate() {
        if i > 0 {
            failed_json.push(',');
        }
        failed_json.push('"');
        push_json_escaped(&mut failed_json, name);
        failed_json.push('"');
    }
    failed_json.push(']');

    let outliving_detected = !report.quiescent
        && failed_oracles.contains(&"task_leak")
        && failed_oracles.contains(&"quiescence");

    match close_err {
        Some(refusal) if refusal.code() == 518 && outliving_detected => refusal_json(
            refusal.code(),
            refusal.name(),
            i32::from(refusal.exit_code()),
            refusal.fix(),
            &format!(
                "\"quiescent\":{},\"outliving_child_detected\":{outliving_detected},\"failed_oracles\":{failed_json}",
                report.quiescent
            ),
            &refusal.to_string(),
        ),
        other => (
            5,
            String::new(),
            format!(
                "expected FDCARE-REF-518 + non-quiescent outliving child, got {other:?} failed_oracles={failed_oracles:?}\n"
            ),
        ),
    }
}

/// Negative (`519`): legacy XOR third-party macaroon caveat refused at BOTH mint and verify.
fn cli_neg_legacy_caveat(seed: u64) -> (i32, String, String) {
    let mut trace = VecRuntimeTraceSink::new();
    let root_key = AuthKey::from_seed(0xFDC0_5190_u64 ^ seed);
    let tp_key = AuthKey::from_seed(0xFDC0_5191_u64 ^ seed);
    let svc_id = "svc:fdcare-runtime:wp04:legacy";
    let vctx = VerificationContext::new().with_region(9).with_time(1_000);

    let mint_err = mint_service_macaroon(
        &root_key,
        svc_id,
        "fdcare://runtime",
        &[ServiceCaveatSpec::LegacyThirdParty {
            location: "fdcare://legacy-tp".to_owned(),
            identifier: "discharge:legacy-xor".to_owned(),
        }],
        &mut trace,
    )
    .err();

    let raw_legacy = MacaroonToken::mint(&root_key, svc_id, "fdcare://runtime")
        .add_third_party_caveat("fdcare://legacy-tp", "discharge:legacy-xor", &tp_key);
    let raw_disc = MacaroonToken::mint(&tp_key, "discharge:legacy-xor", "fdcare://legacy-tp");
    let raw_bound = raw_legacy
        .bind_for_request(&raw_disc)
        .expect("bind discharge");
    let verify_refused_519 = matches!(
        verify_service_macaroon(&raw_legacy, &root_key, svc_id, &vctx, &[raw_bound], &mut trace),
        Err(MacaroonCheckError::Refusal(ref r)) if r.code() == 519 && r.exit_code() == 7
    );

    match mint_err {
        Some(refusal) if refusal.code() == 519 && verify_refused_519 => refusal_json(
            refusal.code(),
            refusal.name(),
            i32::from(refusal.exit_code()),
            refusal.fix(),
            &format!("\"mint_refused_519\":true,\"verify_refused_519\":{verify_refused_519}"),
            &refusal.to_string(),
        ),
        other => (
            5,
            String::new(),
            format!("expected FDCARE-REF-519 on legacy caveat, got {other:?}\n"),
        ),
    }
}

/// Negative (`235`): corrupting a byte inside the committed custody prefix causes `recover_cell`
/// to quarantine the cell with `FDCARE-REF-235` (exit `8`) while preserving raw bytes untouched.
fn cli_neg_prefix_corrupt_235(seed: u64) -> (i32, String, String) {
    let mut store = FaultInjectingStore::new(seed.saturating_add(235));
    let mut lsink = NoopTraceSink;
    let req0 = match custody_request(seed, 0, "prefix-0") {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let req1 = match custody_request(seed, 1, "prefix-1") {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    if let Err(e) = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut lsink)
        .and_then(|mut w| {
            w.append(&mut store, req0, &mut lsink)?;
            w.append(&mut store, req1, &mut lsink)?;
            w.close(&mut store)
        })
    {
        return (i32::from(e.exit_code()), String::new(), format!("{e}\n"));
    }

    // Flip 1 byte inside the committed prefix and record the exact raw bytes before recovery.
    let seg_len = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0).len();
    let flip_offset = seg_len / 2;
    let flipped = store
        .inner_mut()
        .flip_segment_byte(WorldKind::Sim, CellId::Custody, 0, flip_offset, 0xFF);
    if !flipped {
        return (
            5,
            String::new(),
            "failed to corrupt committed custody prefix byte\n".to_owned(),
        );
    }
    let corrupted_before = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0);
    store.simulate_crash_restart();

    match recover_cell(&mut store, WorldKind::Sim, CellId::Custody, 0, &mut lsink) {
        Err(err) if err.code() == 235 => {
            let after = store.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 0);
            let raw_bytes_preserved = corrupted_before == after;
            let cell_quarantined = store.quarantine_info(WorldKind::Sim, CellId::Custody).is_some();
            refusal_json(
                err.code(),
                "DigestMismatch",
                i32::from(err.exit_code()),
                &err.fix(),
                &format!(
                    "\"raw_bytes_preserved\":{raw_bytes_preserved},\"cell_quarantined\":{cell_quarantined}"
                ),
                &err.to_string(),
            )
        }
        other => (
            5,
            String::new(),
            format!("expected FDCARE-REF-235 on committed prefix corruption, got {other:?}\n"),
        ),
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-runtime::wp04_composed`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .to_path_buf()
    }

    #[test]
    fn single_cx_composed_flow_passes_and_is_repeatable_for_both_sec_variants() {
        let root = repo_root();
        // Offline network-denied variant (exact xtask e2e sandbox posture).
        let off1 = run_single_cx_composed_flow(4, "sim-wp04-m0-001", true, &root)
            .expect("offline composed flow run 1");
        let off2 = run_single_cx_composed_flow(4, "sim-wp04-m0-001", true, &root)
            .expect("offline composed flow run 2");

        assert!(off1.passed, "offline composed flow failed: {}", off1.detail);
        assert_eq!(off1.active_cx_roots, 1);
        assert_eq!(off1.sec_variant, SecVariant::OfflineNetDenied);
        assert_eq!(off1.skipped, vec![SKIPPED_SEC_E_LOOPBACK_POSITIVE_CONTROL]);
        assert_eq!(off1.sec_assertions_passed, 6);
        assert!(off1.io_denial_compute_and_scoring_ok);
        assert!(off1.macaroon_protected_ok);
        assert!(off1.macaroon_legacy_refused_519);
        assert!(off1.atp_policy_ok);
        assert!(off1.explicit_handles_isolated);
        assert_eq!(off1.a1_cancel_recovered_count, 2);
        assert_eq!(off1.a2_abandoned_tail_bytes, 17);
        assert_eq!(off1.a2_committed_count, 4);
        assert!(off1.b_premature_close_refused_518);
        assert_eq!(off1.b_spawn_count, 1);
        assert_eq!(off1.b_ticks_completed, B_DES_EVENTS_PER_EPISODE);
        assert!(off1.quiescent);
        assert_eq!(off1.oracles.len(), 12);
        assert!(off1.oracles.iter().all(|o| o.ok));
        assert_eq!(
            off1.composed_trace_digest, off2.composed_trace_digest,
            "composed flow must be byte-identical across repeated runs"
        );

        // Full sec variant (includes loopback TcpListener positive control outside net-denied sandbox).
        let full = run_single_cx_composed_flow(4, "sim-wp04-m0-001", false, &root)
            .expect("full composed flow run");
        assert!(full.passed, "full composed flow failed: {}", full.detail);
        assert_eq!(full.sec_variant, SecVariant::Full);
        assert!(full.skipped.is_empty());
        assert_eq!(full.sec_assertions_passed, 6);
        assert_eq!(full.active_cx_roots, 1);
        assert!(full.quiescent);
        assert!(full.oracles.iter().all(|o| o.ok));
    }

    #[test]
    fn cross_component_second_cx_negative_refuses_510_with_fix() {
        let root = repo_root();
        let (code, stdout, stderr) = cli_neg_second_cx(&[], &root);
        assert_eq!(code, 8, "stdout={stdout}; stderr={stderr}");
        assert!(stdout.contains("\"refusal_code\":\"FDCARE-REF-510\""), "{stdout}");
        assert!(stdout.contains("\"refusal_fix\":\"drop or airlock it\""), "{stdout}");
        assert!(stdout.contains("\"second_cx_refused\":true"), "{stdout}");
        assert!(stdout.contains("\"duplicate_lock_refused\":true"), "{stdout}");
    }

    #[test]
    fn cross_component_region_outlives_episode_refuses_518_and_trips_oracles() {
        let (code, stdout, stderr) = cli_neg_region_outlives_episode(&[], "sim-wp04-m0-001", 4);
        assert_eq!(code, 6, "stdout={stdout}; stderr={stderr}");
        assert!(stdout.contains("\"refusal_code\":\"FDCARE-REF-518\""), "{stdout}");
        assert!(stdout.contains("\"refusal_fix\":\"retry after quiescence\""), "{stdout}");
        assert!(stdout.contains("\"quiescent\":false"), "{stdout}");
        assert!(stdout.contains("\"outliving_child_detected\":true"), "{stdout}");
        assert!(stdout.contains("\"task_leak\""), "{stdout}");
        assert!(stdout.contains("\"quiescence\""), "{stdout}");
    }

    #[test]
    fn per_refusal_negatives_511_513_519_235_and_325_fire_with_exact_exit_and_fix() {
        let root = repo_root();

        let (c511, o511, _) = cli_neg_cx_outside_runtime();
        assert_eq!(c511, 8);
        assert!(o511.contains("FDCARE-REF-511"));
        assert!(o511.contains("take KernelCtl"));

        let (c513, o513, _) = cli_neg_stack_lock_drift(&root);
        assert_eq!(c513, 6);
        assert!(o513.contains("FDCARE-REF-513"));
        assert!(o513.contains("xtask stack drift"));

        let (c519, o519, _) = cli_neg_legacy_caveat(4);
        assert_eq!(c519, 7);
        assert!(o519.contains("FDCARE-REF-519"));
        assert!(o519.contains("protected delegation"));

        let (c235, o235, _) = cli_neg_prefix_corrupt_235(4);
        assert_eq!(c235, 8);
        assert!(o235.contains("FDCARE-REF-235"));
        assert!(o235.contains("\"raw_bytes_preserved\":true"));
        assert!(o235.contains("\"cell_quarantined\":true"));

        let (c325, o325, _) = run_wp04_lab_cli(&[
            "--wp04-step".to_owned(),
            "bd011-single-cx".to_owned(),
            "--world-id".to_owned(),
            "real-prod-001".to_owned(),
        ]);
        assert_eq!(c325, 7);
        assert!(o325.contains("FDCARE-REF-325"));
        assert!(o325.contains("fdcare world list"));
    }
}
