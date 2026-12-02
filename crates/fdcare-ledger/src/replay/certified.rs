//! Certified ledger replay: binds an `FMT-CERT-1` [`Certificate`] to [`replay_at_anchor`]
//! (plan §12.4, §12.6 `replay <certificate>`, `INV-DET-1`, `INV-LEDGER-2`; BD-058).
//!
//! A ledger-replay certificate has exactly one input, the [`AnchorRef`](fdcare_core::ids::AnchorRef)
//! of the dependency-closed high-water mark it replayed. The canonical `FMT-ANCHOR-1` bytes of that
//! anchor are stored as a raw CAS object, so the input digest is also the CAS digest. Every named
//! kernel must hold an active `registries/kernels.toml` row whose closure digest and class match
//! (`242`/`241`), and must be one of this crate's built-in projection kernels. Replay re-runs the
//! kernels in certificate order over the committed records and compares the combined output digest
//! with the certificate's `output`: equal is a match, anything else refuses `236 ReplayDivergence`.
//!
//! The certificate binds only the combined output, so a divergence over several kernels cannot
//! name which kernel moved; the refusal then names the full kernel list.
//!
//! Sans-I/O: all bytes flow through the [`Store`] trait. Minting writes two raw CAS objects and is
//! an operator act; agents only call [`replay_certificate`] on a read-only store.

use std::fmt;

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::{DeterminismClass, KernelCtlRefusal, KernelRegistry};

use super::{
    CustodyProjectionKernel, ForecastProjectionKernel, OperationsProjectionKernel, ReplayKernel,
    ReplayResult, replay_at_anchor,
};
use crate::cas::{compute_cas_digest, read_cas_verified};
use crate::cert::{
    CertRefusal, Certificate, GitRev, KernelRef, SeedPlanId, TargetTriple, ToolchainId,
};
use crate::ledger::{
    Anchor, CellId, LedgerReader, LedgerRefusal, LedgerTraceEvent, Store, TraceSink,
};
use crate::witness::{decode_anchor_canonical, encode_anchor_canonical};

/// Built-in projection kernels a ledger-replay certificate may name, in canonical id order.
pub const LEDGER_PROJECTION_KERNEL_IDS: [&str; 3] = [
    "kernel-ledger-custody-proj",
    "kernel-ledger-forecast-proj",
    "kernel-ledger-ops-proj",
];

/// Cell label used for CAS objects (anchors, certificates) that no ledger cell references.
const UNCELLED_CAS_LABEL: CellId = CellId::Quarantine;

/// Construct the built-in projection kernel implementing `id`, if this crate has one.
#[must_use]
pub fn ledger_projection_kernel(id: &str) -> Option<Box<dyn ReplayKernel>> {
    match id {
        "kernel-ledger-custody-proj" => Some(Box::new(CustodyProjectionKernel::new())),
        "kernel-ledger-forecast-proj" => Some(Box::new(ForecastProjectionKernel::new())),
        "kernel-ledger-ops-proj" => Some(Box::new(OperationsProjectionKernel::new())),
        _ => None,
    }
}

/// Build identity bound into a minted replay certificate (§12.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReplayBuild {
    pub code_rev: GitRev,
    pub toolchain: ToolchainId,
    pub target: TargetTriple,
    pub seed_plan: SeedPlanId,
}

/// Why a certificate could not be replayed, or why its replay diverged.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CertifiedReplayRefusal {
    /// `FMT-CERT-1` failed to decode or validate (`241` for `ThreadVariant`).
    Certificate(CertRefusal),
    /// A named kernel is unregistered, has a different closure or class than its row, has no
    /// ledger replay implementation (`242`), or is registered below the certified class (`241`).
    Kernel(KernelCtlRefusal),
    /// The certificate is well formed but does not describe a ledger replay.
    NotLedgerReplay { detail: String },
    /// The anchor the certificate names is not stored in this partition (`232`).
    AnchorUnavailable { anchor: Digest32 },
    /// Ledger, CAS or replay failure, including `236 ReplayDivergence`.
    Ledger(LedgerRefusal),
}

impl CertifiedReplayRefusal {
    /// Catalogue refusal code, where the catalogue defines one.
    #[must_use]
    pub fn code(&self) -> Option<u16> {
        match self {
            Self::Certificate(e) => e.refusal_code(),
            Self::Kernel(e) => e.refusal_code(),
            Self::NotLedgerReplay { .. } => None,
            Self::AnchorUnavailable { .. } => Some(232),
            Self::Ledger(e) => Some(e.code()),
        }
    }
}

impl fmt::Display for CertifiedReplayRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Certificate(e) => write!(f, "certificate: {e}"),
            Self::Kernel(e) => write!(f, "kernel: {e}"),
            Self::NotLedgerReplay { detail } => write!(f, "not a ledger replay: {detail}"),
            Self::AnchorUnavailable { anchor } => {
                write!(f, "certified anchor {anchor} is not stored in this partition")
            }
            Self::Ledger(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CertifiedReplayRefusal {}

impl From<LedgerRefusal> for CertifiedReplayRefusal {
    fn from(e: LedgerRefusal) -> Self {
        Self::Ledger(e)
    }
}

fn unregistered(kernel_id: &str, detail: impl Into<String>) -> CertifiedReplayRefusal {
    CertifiedReplayRefusal::Kernel(KernelCtlRefusal::KernelUnregistered {
        kernel_id: kernel_id.to_owned(),
        detail: detail.into(),
    })
}

/// Resolve one kernel reference against the registry and this crate's implementations.
fn resolve_kernel(
    kref: &KernelRef,
    required: DeterminismClass,
    registry: &KernelRegistry,
) -> Result<Box<dyn ReplayKernel>, CertifiedReplayRefusal> {
    let id = kref.id.as_str();
    let registered = registry.lookup(id).map_err(CertifiedReplayRefusal::Kernel)?;
    if registered.closure() != kref.closure {
        return Err(unregistered(
            id,
            format!(
                "certified closure {} differs from the registered closure {}",
                kref.closure,
                registered.closure()
            ),
        ));
    }
    registered
        .require_class(required)
        .map_err(CertifiedReplayRefusal::Kernel)?;
    let kernel = ledger_projection_kernel(id)
        .ok_or_else(|| unregistered(id, "no fdcare-ledger replay implementation for this id"))?;
    if kernel.determinism_class() != registered.determinism() {
        return Err(unregistered(
            id,
            format!(
                "registered class {} differs from the implementation class {}",
                registered.determinism().as_str(),
                kernel.determinism_class().as_str()
            ),
        ));
    }
    Ok(kernel)
}

/// Replay every kernel over `anchor`, in the given order.
fn run_kernels<S: Store>(
    store: &mut S,
    world: WorldKind,
    anchor: &Anchor,
    kernels: &mut [Box<dyn ReplayKernel>],
    sink: &mut dyn TraceSink,
) -> Result<ReplayResult, LedgerRefusal> {
    let mut refs: Vec<&mut dyn ReplayKernel> = Vec::with_capacity(kernels.len());
    for kernel in kernels.iter_mut() {
        refs.push(kernel.as_mut());
    }
    replay_at_anchor(
        store,
        world,
        anchor,
        &LedgerReader::new(world),
        &mut refs,
        sink,
    )
}

/// Replay `anchor` through the registered kernels named by `kernel_ids` (sorted into canonical
/// order) and mint the `FMT-CERT-1` certificate binding the anchor, kernels, class and output.
///
/// Returns the replay, the certificate and the canonical `FMT-ANCHOR-1` bytes whose BLAKE3
/// digest is the certificate's single input. Nothing is written.
pub fn replay_and_certify<S: Store>(
    store: &mut S,
    world: WorldKind,
    anchor: &Anchor,
    kernel_ids: &[&str],
    registry: &KernelRegistry,
    build: &ReplayBuild,
    sink: &mut dyn TraceSink,
) -> Result<(ReplayResult, Certificate, Vec<u8>), CertifiedReplayRefusal> {
    if kernel_ids.is_empty() {
        return Err(CertifiedReplayRefusal::NotLedgerReplay {
            detail: "a replay certificate names at least one kernel".to_owned(),
        });
    }
    let mut ids: Vec<&str> = kernel_ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    let mut refs = Vec::with_capacity(ids.len());
    let mut class = DeterminismClass::Exact;
    for id in &ids {
        let registered = registry.lookup(id).map_err(CertifiedReplayRefusal::Kernel)?;
        if !registered.determinism().satisfies(class) {
            class = registered.determinism();
        }
        let kernel_id = registered.id().clone();
        refs.push(
            KernelRef::new(kernel_id, registered.closure())
                .map_err(CertifiedReplayRefusal::Certificate)?,
        );
    }
    let mut kernels = refs
        .iter()
        .map(|k| resolve_kernel(k, class, registry))
        .collect::<Result<Vec<_>, _>>()?;
    let anchor_bytes = encode_anchor_canonical(anchor).map_err(|e| {
        CertifiedReplayRefusal::NotLedgerReplay {
            detail: e.to_string(),
        }
    })?;
    let result = run_kernels(store, world, anchor, &mut kernels, sink)?;
    if compute_cas_digest(&anchor_bytes) != result.anchor_ref.as_digest() {
        return Err(CertifiedReplayRefusal::NotLedgerReplay {
            detail: "canonical anchor bytes do not hash to the replayed AnchorRef".to_owned(),
        });
    }
    let certificate = Certificate {
        inputs: vec![result.anchor_ref.as_digest()],
        code_rev: build.code_rev.clone(),
        toolchain: build.toolchain.clone(),
        target: build.target.clone(),
        seed_plan: build.seed_plan.clone(),
        class,
        kernels: refs,
        output: result.combined_digest,
    };
    certificate
        .validate()
        .map_err(CertifiedReplayRefusal::Certificate)?;
    Ok((result, certificate, anchor_bytes))
}

/// Store `bytes` as a raw CAS object addressed by its BLAKE3 digest (idempotent).
fn put_raw_cas<S: Store>(
    store: &mut S,
    world: WorldKind,
    bytes: &[u8],
) -> Result<Digest32, LedgerRefusal> {
    let digest = compute_cas_digest(bytes);
    if store.has_durable_cas_object(world, digest)? {
        read_cas_verified(store, world, UNCELLED_CAS_LABEL, digest)?;
        return Ok(digest);
    }
    store.put_cas_object(world, digest, bytes)?;
    store.fsync_cas(world, digest)?;
    Ok(digest)
}

/// Persist a minted certificate and its anchor as raw CAS objects (an operator write).
///
/// Returns the certificate's CAS digest, the id `cert show` and `replay` take.
pub fn store_replay_certificate<S: Store>(
    store: &mut S,
    world: WorldKind,
    certificate: &Certificate,
    anchor_bytes: &[u8],
) -> Result<Digest32, CertifiedReplayRefusal> {
    if certificate.inputs.as_slice() != [compute_cas_digest(anchor_bytes)] {
        return Err(CertifiedReplayRefusal::NotLedgerReplay {
            detail: "anchor bytes are not the certificate's single input".to_owned(),
        });
    }
    let cert_bytes = certificate
        .to_canonical_bytes()
        .map_err(CertifiedReplayRefusal::Certificate)?;
    put_raw_cas(store, world, anchor_bytes)?;
    Ok(put_raw_cas(store, world, &cert_bytes)?)
}

/// Read and decode the `FMT-CERT-1` certificate stored under `digest`.
///
/// `Ok(None)` when no object has that digest; `235` when the stored bytes fail verification.
pub fn read_certificate<S: Store>(
    store: &S,
    world: WorldKind,
    digest: Digest32,
) -> Result<Option<Certificate>, CertifiedReplayRefusal> {
    if store.read_cas_object(world, digest)?.is_none() {
        return Ok(None);
    }
    let bytes = read_cas_verified(store, world, UNCELLED_CAS_LABEL, digest)?;
    Certificate::decode_canonical(&bytes)
        .map(Some)
        .map_err(CertifiedReplayRefusal::Certificate)
}

/// Re-execute a ledger-replay certificate against `store` (`replay <certificate>`).
///
/// `Ok` means the combined output digest matched the certificate bit for bit. A different
/// output refuses `236 ReplayDivergence` naming the kernel(s) and certified class.
pub fn replay_certificate<S: Store>(
    store: &mut S,
    world: WorldKind,
    certificate: &Certificate,
    registry: &KernelRegistry,
    sink: &mut dyn TraceSink,
) -> Result<ReplayResult, CertifiedReplayRefusal> {
    certificate
        .validate()
        .map_err(CertifiedReplayRefusal::Certificate)?;
    let [anchor_digest] = certificate.inputs.as_slice() else {
        return Err(CertifiedReplayRefusal::NotLedgerReplay {
            detail: format!(
                "a ledger replay certifies exactly one anchor input (found {})",
                certificate.inputs.len()
            ),
        });
    };
    if certificate.kernels.is_empty() {
        return Err(CertifiedReplayRefusal::NotLedgerReplay {
            detail: "the certificate names no kernel".to_owned(),
        });
    }
    let mut kernels = certificate
        .kernels
        .iter()
        .map(|k| resolve_kernel(k, certificate.class, registry))
        .collect::<Result<Vec<_>, _>>()?;
    if store.read_cas_object(world, *anchor_digest)?.is_none() {
        return Err(CertifiedReplayRefusal::AnchorUnavailable {
            anchor: *anchor_digest,
        });
    }
    let anchor_bytes = read_cas_verified(store, world, UNCELLED_CAS_LABEL, *anchor_digest)?;
    let anchor = decode_anchor_canonical(&anchor_bytes).map_err(|e| {
        CertifiedReplayRefusal::NotLedgerReplay {
            detail: format!("certified input is not an FMT-ANCHOR-1 anchor: {e}"),
        }
    })?;
    let result = run_kernels(store, world, &anchor, &mut kernels, sink)?;
    let trace_cell = anchor.0.first().map_or(UNCELLED_CAS_LABEL, |(c, _, _)| *c);
    if result.combined_digest != certificate.output {
        let kernel_id = certificate
            .kernels
            .iter()
            .map(|k| k.id.as_str())
            .collect::<Vec<_>>()
            .join("+");
        let err = LedgerRefusal::ReplayDivergence {
            kernel_id,
            class: certificate.class,
            expected: certificate.output,
            actual: result.combined_digest,
        };
        sink.emit(LedgerTraceEvent {
            event: "certified_replay_divergence",
            world,
            cell: trace_cell,
            epoch: 0,
            seq: Some(result.replayed_records),
            digest: Some(result.combined_digest),
            body: Some(certificate.output),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: format!("anchor={}", result.anchor_ref),
        });
        return Err(CertifiedReplayRefusal::Ledger(err));
    }
    sink.emit(LedgerTraceEvent {
        event: "certified_replay_match",
        world,
        cell: trace_cell,
        epoch: 0,
        seq: Some(result.replayed_records),
        digest: Some(result.combined_digest),
        body: Some(result.anchor_ref.as_digest()),
        refusal_code: None,
        exit_code: None,
        detail: format!("anchor={} kernels={}", result.anchor_ref, kernels.len()),
    });
    Ok(result)
}

#[cfg(test)]
mod tests {
    use fdcare_core::kernelctl::KernelId;
    use fdcare_core::registry::Milestone;

    use super::*;
    use crate::cas::{MetadataContract, RetentionClass};
    use crate::ledger::{
        AppendRequest, InMemoryFaultStore, LedgerWriter, RecordKind, RecordTime, VecTraceSink,
    };

    /// The live repository registries (sans-I/O: embedded at compile time).
    fn repo_registry() -> KernelRegistry {
        KernelRegistry::from_toml(
            include_str!("../../../../registries/kernels.toml"),
            include_str!("../../../../registries/lifts.toml"),
            Milestone::M0,
        )
        .expect("kernel registry")
    }

    fn build() -> ReplayBuild {
        ReplayBuild {
            code_rev: GitRev::parse("bd058-unit").expect("rev"),
            toolchain: ToolchainId::parse("nightly-2026-08-31").expect("toolchain"),
            target: TargetTriple::parse("fixture-unrecorded").expect("target"),
            seed_plan: SeedPlanId::parse("no-draws").expect("seed plan"),
        }
    }

    /// A Sim custody cell with two records, then its dependency-closed anchor.
    fn custody_store(label: &[u8]) -> (InMemoryFaultStore, Anchor) {
        let mut store = InMemoryFaultStore::new(label);
        let mut sink = VecTraceSink::new();
        let mut w = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .expect("open custody");
        for (seq, body) in [b"custody_intake:bay=A1".as_slice(), b"custody_move:bay=B2"]
            .into_iter()
            .enumerate()
        {
            w.append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    body_bytes: body.to_vec(),
                    deps: Vec::new(),
                    recorded: RecordTime::new(1_000_000 * (seq as i64 + 1), "sim", 0)
                        .expect("time"),
                    metadata: MetadataContract::protected(
                        "custody_chain",
                        RetentionClass::StatutoryCustody,
                    ),
                    expected_seq: Some(seq as u64),
                },
                &mut sink,
            )
            .expect("append");
        }
        w.close(&mut store).expect("close");
        let anchor = LedgerReader::new(WorldKind::Sim)
            .snapshot_anchor(&mut store, &[CellId::Custody], &mut sink)
            .expect("anchor");
        (store, anchor)
    }

    fn mint(store: &mut InMemoryFaultStore, anchor: &Anchor) -> (Certificate, Digest32) {
        let reg = repo_registry();
        let (_, cert, anchor_bytes) = replay_and_certify(
            store,
            WorldKind::Sim,
            anchor,
            &LEDGER_PROJECTION_KERNEL_IDS,
            &reg,
            &build(),
            &mut VecTraceSink::new(),
        )
        .expect("certify");
        let digest = store_replay_certificate(store, WorldKind::Sim, &cert, &anchor_bytes)
            .expect("store certificate");
        (cert, digest)
    }

    #[test]
    fn every_projection_kernel_is_registered_with_its_implementation_class() {
        let reg = repo_registry();
        for id in LEDGER_PROJECTION_KERNEL_IDS {
            let registered = reg.lookup(id).expect("registered projection kernel");
            let kernel = ledger_projection_kernel(id).expect("implementation");
            assert_eq!(kernel.kernel_id().as_str(), id);
            assert_eq!(kernel.determinism_class(), registered.determinism());
        }
        assert!(ledger_projection_kernel("kernel-core-exact").is_none());
    }

    #[test]
    fn minted_certificate_round_trips_through_cas_and_replays_to_match() {
        let (mut store, anchor) = custody_store(b"certified-match");
        let (cert, digest) = mint(&mut store, &anchor);
        assert_eq!(cert.class, DeterminismClass::Exact);
        assert_eq!(cert.kernels.len(), 3);
        let read = read_certificate(&store, WorldKind::Sim, digest)
            .expect("read")
            .expect("stored certificate");
        assert_eq!(read, cert);
        let mut sink = VecTraceSink::new();
        let result = replay_certificate(&mut store, WorldKind::Sim, &read, &repo_registry(), &mut sink)
            .expect("replay matches");
        assert_eq!(result.combined_digest, cert.output);
        assert_eq!(result.replayed_records, 2);
        assert!(sink.events.iter().any(|e| e.event == "certified_replay_match"));
        // Minting is idempotent: the same bytes land at the same digests.
        assert_eq!(mint(&mut store, &anchor).1, digest);
    }

    #[test]
    fn tampered_output_refuses_236_and_names_the_certified_kernels() {
        let (mut store, anchor) = custody_store(b"certified-tamper");
        let (mut cert, _) = mint(&mut store, &anchor);
        cert.output = Digest32::blake3(b"tampered output");
        let mut sink = VecTraceSink::new();
        let err = replay_certificate(&mut store, WorldKind::Sim, &cert, &repo_registry(), &mut sink)
            .expect_err("tampered output diverges");
        assert_eq!(err.code(), Some(236));
        match err {
            CertifiedReplayRefusal::Ledger(LedgerRefusal::ReplayDivergence {
                kernel_id,
                class,
                expected,
                ..
            }) => {
                assert_eq!(
                    kernel_id,
                    "kernel-ledger-custody-proj+kernel-ledger-forecast-proj+kernel-ledger-ops-proj"
                );
                assert_eq!(class, DeterminismClass::Exact);
                assert_eq!(expected, cert.output);
            }
            other => panic!("expected 236, got {other:?}"),
        }
        assert!(
            sink.events
                .iter()
                .any(|e| e.event == "certified_replay_divergence" && e.refusal_code == Some(236))
        );
    }

    #[test]
    fn unregistered_kernel_forged_closure_and_missing_anchor_refuse() {
        let (mut store, anchor) = custody_store(b"certified-refusals");
        let (cert, _) = mint(&mut store, &anchor);
        let reg = repo_registry();
        let mut sink = VecTraceSink::new();

        let mut unknown = cert.clone();
        unknown.kernels = vec![
            KernelRef::new(
                KernelId::parse("kernel-not-registered").expect("id"),
                Digest32::blake3(b"closure"),
            )
            .expect("ref"),
        ];
        let err = replay_certificate(&mut store, WorldKind::Sim, &unknown, &reg, &mut sink)
            .expect_err("unregistered");
        assert_eq!(err.code(), Some(242));

        let mut forged = cert.clone();
        forged.kernels[0].closure = Digest32::blake3(b"forged closure");
        let err = replay_certificate(&mut store, WorldKind::Sim, &forged, &reg, &mut sink)
            .expect_err("forged closure");
        assert_eq!(err.code(), Some(242));

        let mut core = cert.clone();
        let registered = reg.lookup("kernel-core-exact").expect("core kernel");
        core.kernels = vec![
            KernelRef::new(registered.id().clone(), registered.closure()).expect("ref"),
        ];
        let err = replay_certificate(&mut store, WorldKind::Sim, &core, &reg, &mut sink)
            .expect_err("registered kernel without a ledger replay implementation");
        assert_eq!(err.code(), Some(242));

        let mut dangling = cert.clone();
        dangling.inputs = vec![Digest32::blake3(b"no such anchor")];
        let err = replay_certificate(&mut store, WorldKind::Sim, &dangling, &reg, &mut sink)
            .expect_err("dangling anchor");
        assert_eq!(err.code(), Some(232));

        let mut two = cert.clone();
        two.inputs.push(Digest32::blake3(b"second input"));
        let err = replay_certificate(&mut store, WorldKind::Sim, &two, &reg, &mut sink)
            .expect_err("two inputs");
        assert!(matches!(err, CertifiedReplayRefusal::NotLedgerReplay { .. }));

        assert_eq!(
            read_certificate(&store, WorldKind::Sim, Digest32::blake3(b"absent")).expect("read"),
            None
        );
    }

    #[test]
    fn certificate_is_dangling_in_a_partition_without_its_anchor() {
        let (mut store, anchor) = custody_store(b"certified-other-a");
        let (cert, _) = mint(&mut store, &anchor);
        // A second partition never received the certified anchor object, so the certificate
        // cannot be resolved there (232), even though its custody records are byte-identical.
        let (mut other, _) = custody_store(b"certified-other-b");
        let err = replay_certificate(
            &mut other,
            WorldKind::Sim,
            &cert,
            &repo_registry(),
            &mut VecTraceSink::new(),
        )
        .expect_err("other history");
        assert_eq!(err.code(), Some(232));
    }
}
