//! Normative `KernelCtl` schema passed from `fdcare-runtime` into Cx-free kernels
//! (plan §12.4, §29.6; `ADR-DET-03`, `INV-CX-2`, `BD-011`).
//!
//! # Layer law (S0)
//!
//! Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, zero `#![feature(...)]`,
//! and checkable on both `nightly-2026-08-31` (`FD-RUST-00`) and stable `1.100`.
//!
//! # Compile-fail discipline (`ADR-DET-03`, `FDCARE-REF-242`)
//!
//! Callers cannot construct a [`RegisteredKernel`] directly (its fields are private;
//! only [`KernelRegistry::lookup`] mints one) and cannot set or mutate its determinism
//! class:
//!
//! ```compile_fail
//! use fdcare_core::ids::Digest32;
//! use fdcare_core::kernelctl::{DeterminismClass, KernelId, RegisteredKernel};
//!
//! let _forged = RegisteredKernel {
//!     id: KernelId::parse("forged").unwrap(),
//!     class: DeterminismClass::Exact,
//!     closure: Digest32::blake3(b"forged"),
//! };
//! ```
//!
//! ```compile_fail
//! use fdcare_core::kernelctl::{DeterminismClass, KernelCtl};
//!
//! fn try_override(ctl: &mut KernelCtl<'_>) {
//!     ctl.set_determinism(DeterminismClass::Exact);
//! }
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::ids::Digest32;
use crate::lift::hash::Blake3;
use crate::registry::{KernelRow, LiftRow, Milestone, load_kernels, load_lifts, parse_toml};

/// Maximum length in bytes of a [`KernelId`] slug.
pub const MAX_KERNEL_ID_LEN: usize = 128;

/// Domain tag for computing canonical [`RegisteredKernel`] closure digests.
const KERNEL_CLOSURE_DOMAIN: &[u8] = b"FDCARE-KERNEL-CLOSURE-V1\0";

// ============================================================================
// Refusal & Error Types (242 KernelUnregistered, 241 DeterminismClassInsufficient)
// ============================================================================

/// Typed refusal produced by `fdcare-core::kernelctl` (`241`, `242`, cancellation, budget).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum KernelCtlRefusal {
    /// `FDCARE-REF-242` (`KernelUnregistered`, exit `3`): kernel id has no active row in
    /// `registries/kernels.toml`, or cites an unregistered lift closure row.
    KernelUnregistered { kernel_id: String, detail: String },
    /// `FDCARE-REF-241` (`DeterminismClassInsufficient`, exit `3`): kernel's registered
    /// determinism class is weaker than required (or `ThreadVariant`, which is never certified).
    DeterminismClassInsufficient {
        kernel_id: String,
        required: DeterminismClass,
        actual: DeterminismClass,
    },
    /// Cancellation observed at a step boundary via [`CancelProbe`] (yields no scoreable output).
    Cancelled {
        kernel_id: String,
        completed_steps: u64,
    },
    /// Deterministic [`WorkBudget`] exhausted before completion.
    BudgetExhausted {
        kernel_id: String,
        max_steps: u64,
        consumed_steps: u64,
        requested_steps: u64,
    },
    /// Malformed registry TOML or invalid identifier input.
    InvalidInput { detail: String },
}

impl KernelCtlRefusal {
    /// Catalogue numeric refusal code where defined (`242`, `241`).
    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::KernelUnregistered { .. } => Some(242),
            Self::DeterminismClassInsufficient { .. } => Some(241),
            Self::Cancelled { .. } | Self::BudgetExhausted { .. } | Self::InvalidInput { .. } => {
                None
            }
        }
    }

    /// Canonical catalogue refusal name.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::KernelUnregistered { .. } => "KernelUnregistered",
            Self::DeterminismClassInsufficient { .. } => "DeterminismClassInsufficient",
            Self::Cancelled { .. } => "KernelCancelled",
            Self::BudgetExhausted { .. } => "WorkBudgetExhausted",
            Self::InvalidInput { .. } => "KernelCtlInvalidInput",
        }
    }

    /// CLI exit code (`3` for `241`/`242`, `None` for non-refusal control interrupts).
    #[must_use]
    pub const fn exit_code(&self) -> Option<u8> {
        match self {
            Self::KernelUnregistered { .. } | Self::DeterminismClassInsufficient { .. } => Some(3),
            Self::Cancelled { .. } | Self::BudgetExhausted { .. } | Self::InvalidInput { .. } => {
                None
            }
        }
    }

    /// Actionable catalogue fix hint (plan §12.5).
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        match self {
            Self::KernelUnregistered { .. } => "add the registries/kernels.toml row by bead",
            Self::DeterminismClassInsufficient { .. } => {
                "re-run in the required class, or use stored outputs"
            }
            Self::Cancelled { .. } => {
                "record the interruption in the attempt log; cancelled runs emit no scoreable output"
            }
            Self::BudgetExhausted { .. } => {
                "increase the region WorkBudget or narrow the scenario horizon"
            }
            Self::InvalidInput { .. } => "supply valid canonical kernel registry inputs",
        }
    }
}

impl fmt::Display for KernelCtlRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KernelUnregistered { kernel_id, detail } => write!(
                f,
                "FDCARE-REF-242 KernelUnregistered (exit 3) for '{kernel_id}': {detail}; fix={}",
                self.fix()
            ),
            Self::DeterminismClassInsufficient {
                kernel_id,
                required,
                actual,
            } => write!(
                f,
                "FDCARE-REF-241 DeterminismClassInsufficient (exit 3) for '{kernel_id}': required {required:?}, actual {actual:?}; fix={}",
                self.fix()
            ),
            Self::Cancelled {
                kernel_id,
                completed_steps,
            } => write!(
                f,
                "kernel '{kernel_id}' cancelled at step boundary after {completed_steps} step(s)"
            ),
            Self::BudgetExhausted {
                kernel_id,
                max_steps,
                consumed_steps,
                requested_steps,
            } => write!(
                f,
                "kernel '{kernel_id}' exhausted WorkBudget ({consumed_steps}/{max_steps}, requested +{requested_steps})"
            ),
            Self::InvalidInput { detail } => write!(f, "invalid KernelCtl input: {detail}"),
        }
    }
}

impl std::error::Error for KernelCtlRefusal {}

// ============================================================================
// Normative Types (§12.4, §29.6, ADR-DET-01, ADR-DET-03)
// ============================================================================

/// Four determinism classes with fixed assignments (plan §12.4, `ADR-DET-01`).
///
/// Ordered from strongest (`Exact`) to weakest (`ThreadVariant`). `ThreadVariant`
/// is interactive-exploration only and is never certified (`INV-DET-1`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum DeterminismClass {
    /// Integers, rationals, hashes (ledger, money, time, legal clocks, identities).
    Exact = 0,
    /// Bitwise identical across `x86_64-linux` and `aarch64-darwin` via lifted `det`.
    BitwisePortable = 1,
    /// Identical on one ISA and OS (optimizer challengers, single-ISA M0 week 1).
    DeterministicPerIsa = 2,
    /// Depends on thread count; interactive exploration only, never certified.
    ThreadVariant = 3,
}

impl DeterminismClass {
    /// Parse a canonical `registries/kernels.toml` determinism class name.
    pub fn parse(raw: &str) -> Result<Self, KernelCtlRefusal> {
        match raw.trim() {
            "Exact" => Ok(Self::Exact),
            "BitwisePortable" => Ok(Self::BitwisePortable),
            "DeterministicPerIsa" => Ok(Self::DeterministicPerIsa),
            "ThreadVariant" => Ok(Self::ThreadVariant),
            other => Err(KernelCtlRefusal::InvalidInput {
                detail: format!("unknown DeterminismClass '{other}'"),
            }),
        }
    }

    /// Canonical registry string representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "Exact",
            Self::BitwisePortable => "BitwisePortable",
            Self::DeterministicPerIsa => "DeterministicPerIsa",
            Self::ThreadVariant => "ThreadVariant",
        }
    }

    /// Returns `true` iff this class is admissible for certified outputs (`INV-DET-1`).
    #[must_use]
    pub const fn is_certifiable(self) -> bool {
        !matches!(self, Self::ThreadVariant)
    }

    /// Returns `true` iff `self` is at least as strong as `required`.
    #[must_use]
    pub const fn satisfies(self, required: Self) -> bool {
        (self as u8) <= (required as u8)
    }
}

impl fmt::Display for DeterminismClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Validated opaque kernel identifier matching a row `id` in `registries/kernels.toml`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct KernelId(String);

impl KernelId {
    /// Validate and wrap a kernel slug (non-empty, `<= 128` bytes, ASCII printable).
    pub fn parse(raw: &str) -> Result<Self, KernelCtlRefusal> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_KERNEL_ID_LEN {
            return Err(KernelCtlRefusal::InvalidInput {
                detail: format!(
                    "KernelId length {} outside 1..={MAX_KERNEL_ID_LEN}",
                    trimmed.len()
                ),
            });
        }
        if !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
        {
            return Err(KernelCtlRefusal::InvalidInput {
                detail: format!("KernelId '{trimmed}' contains invalid characters"),
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Borrow the underlying canonical identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for KernelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Keyed seed stream supplied by `fdcare-sealer` (plan §12.4, `INV-CX-2`).
///
/// Never derived from OS entropy; raw bytes are redacted in `Debug` to prevent seed
/// leakage into structured logs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PhiloxKey([u8; 32]);

impl PhiloxKey {
    /// Wrap 32 seed bytes received from the sealer or deterministic Lab harness.
    #[must_use]
    pub const fn from_sealer_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Borrow the underlying 32 key bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Extract the 64-bit Philox4x32-10 key pair `[u32; 2]` in canonical little-endian order.
    #[must_use]
    pub const fn to_philox4x32_key(&self) -> [u32; 2] {
        let k0 = u32::from_le_bytes([self.0[0], self.0[1], self.0[2], self.0[3]]);
        let k1 = u32::from_le_bytes([self.0[4], self.0[5], self.0[6], self.0[7]]);
        [k0, k1]
    }
}

impl fmt::Debug for PhiloxKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PhiloxKey([REDACTED])")
    }
}

pub use crate::time::DcInstant;

/// Deterministic work budget (DES ticks or solver steps) checked by a kernel (plan §12.4).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WorkBudget {
    max_steps: u64,
    consumed_steps: u64,
}

impl WorkBudget {
    /// Create a fresh work budget permitting at most `max_steps` deterministic units.
    #[must_use]
    pub const fn new(max_steps: u64) -> Self {
        Self {
            max_steps,
            consumed_steps: 0,
        }
    }

    /// Maximum permitted steps.
    #[must_use]
    pub const fn max_steps(&self) -> u64 {
        self.max_steps
    }

    /// Steps consumed so far.
    #[must_use]
    pub const fn consumed_steps(&self) -> u64 {
        self.consumed_steps
    }

    /// Remaining deterministic steps.
    #[must_use]
    pub const fn remaining(&self) -> u64 {
        self.max_steps.saturating_sub(self.consumed_steps)
    }

    /// Returns `true` when zero steps remain.
    #[must_use]
    pub const fn is_exhausted(&self) -> bool {
        self.consumed_steps >= self.max_steps
    }

    /// Attempt to consume `steps`; fails cleanly without mutating if exceeding `max_steps`.
    pub fn try_consume(&mut self, steps: u64) -> Result<(), u64> {
        let next = self
            .consumed_steps
            .checked_add(steps)
            .ok_or(self.remaining())?;
        if next > self.max_steps {
            return Err(self.remaining());
        }
        self.consumed_steps = next;
        Ok(())
    }
}

/// Pure S0 cancellation probe polled at kernel step boundaries (plan §12.4, §29.6).
///
/// `fdcare-runtime` implements this trait over `asupersync::Cx::is_cancel_requested()` so
/// kernels remain completely `Cx`-free (`INV-CX-1`, `INV-CX-2`).
pub trait CancelProbe {
    /// Returns `true` if the owning runtime region has requested cancellation.
    fn is_cancelled(&self) -> bool;
}

/// Trivial probe that never cancels (for deterministic unit fixtures).
#[derive(Clone, Copy, Default, Debug)]
pub struct NeverCancelProbe;

impl CancelProbe for NeverCancelProbe {
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Atomic cancellation probe that counts every step-boundary poll and supports
/// triggering cancellation after an exact step count or explicitly.
#[derive(Debug)]
pub struct AtomicCancelProbe {
    cancelled: AtomicBool,
    polls: AtomicU64,
    cancel_after_polls: Option<u64>,
}

impl Default for AtomicCancelProbe {
    fn default() -> Self {
        Self::new()
    }
}

impl AtomicCancelProbe {
    /// Create a probe starting uncancelled.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            polls: AtomicU64::new(0),
            cancel_after_polls: None,
        }
    }

    /// Create a probe that observes cancellation on the `(limit + 1)`-th poll.
    #[must_use]
    pub const fn cancel_after_polls(limit: u64) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            polls: AtomicU64::new(0),
            cancel_after_polls: Some(limit),
        }
    }

    /// Request cancellation immediately.
    pub fn trigger_cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Total number of times [`CancelProbe::is_cancelled`] has been polled.
    #[must_use]
    pub fn poll_count(&self) -> u64 {
        self.polls.load(Ordering::SeqCst)
    }
}

impl CancelProbe for AtomicCancelProbe {
    fn is_cancelled(&self) -> bool {
        let prior = self.polls.fetch_add(1, Ordering::SeqCst);
        if self.cancelled.load(Ordering::SeqCst) {
            return true;
        }
        if let Some(limit) = self.cancel_after_polls
            && prior >= limit
        {
            self.cancelled.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }
}

// ============================================================================
// RegisteredKernel & KernelRegistry (minted by registry lookup only; 242)
// ============================================================================

/// Handle to a kernel registered in `registries/kernels.toml` (plan §12.4, `ADR-DET-03`).
///
/// Fields are strictly private with **no** public constructor and **no** setter:
/// only [`KernelRegistry::lookup`] may mint a `RegisteredKernel`, so no caller or runtime
/// can fabricate or override a kernel's [`DeterminismClass`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegisteredKernel {
    /// The `registries/kernels.toml` row id; minted by [`KernelRegistry::lookup`] only.
    id: KernelId,
    /// Determinism class read from the row; never set by a caller.
    class: DeterminismClass,
    /// BLAKE3 over the row and its pinned lift closure.
    closure: Digest32,
}

impl RegisteredKernel {
    /// Registered kernel identifier from `registries/kernels.toml`.
    #[must_use]
    pub fn id(&self) -> &KernelId {
        &self.id
    }

    /// Determinism class derived strictly from the `registries/kernels.toml` row.
    #[must_use]
    pub const fn determinism(&self) -> DeterminismClass {
        self.class
    }

    /// Canonical BLAKE3 digest pinning this kernel's lift closure, SIMD, reduction, and ISAs.
    #[must_use]
    pub const fn closure(&self) -> Digest32 {
        self.closure
    }

    /// Assert that this kernel's registered determinism class meets or exceeds `required`
    /// (`FDCARE-REF-241 DeterminismClassInsufficient`, exit `3`).
    pub fn require_class(&self, required: DeterminismClass) -> Result<(), KernelCtlRefusal> {
        if !self.class.is_certifiable() || !self.class.satisfies(required) {
            return Err(KernelCtlRefusal::DeterminismClassInsufficient {
                kernel_id: self.id.as_str().to_owned(),
                required,
                actual: self.class,
            });
        }
        Ok(())
    }
}

/// Verified in-memory index of active rows from `registries/kernels.toml` and `registries/lifts.toml`.
#[derive(Clone, Debug)]
pub struct KernelRegistry {
    kernels: BTreeMap<String, RegisteredKernel>,
}

impl KernelRegistry {
    /// Parse `registries/kernels.toml` and `registries/lifts.toml` for `active_milestone`
    /// using the std-only S0 registry loader (`crate::registry`).
    pub fn from_toml(
        kernels_toml: &str,
        lifts_toml: &str,
        active_milestone: Milestone,
    ) -> Result<Self, KernelCtlRefusal> {
        let kernels_doc = parse_toml(kernels_toml).map_err(|e| KernelCtlRefusal::InvalidInput {
            detail: format!("failed to parse kernels.toml: {e}"),
        })?;
        let lifts_doc = parse_toml(lifts_toml).map_err(|e| KernelCtlRefusal::InvalidInput {
            detail: format!("failed to parse lifts.toml: {e}"),
        })?;

        let kernel_rows = load_kernels(&kernels_doc, active_milestone).map_err(|e| {
            KernelCtlRefusal::InvalidInput {
                detail: format!("failed to load kernels.toml rows: {e}"),
            }
        })?;
        let (lift_rows, _) = load_lifts(&lifts_doc, active_milestone).map_err(|e| {
            KernelCtlRefusal::InvalidInput {
                detail: format!("failed to load lifts.toml rows: {e}"),
            }
        })?;

        Self::from_rows(&kernel_rows, &lift_rows)
    }

    /// Build a [`KernelRegistry`] from already-loaded S0 [`KernelRow`] and [`LiftRow`] slices.
    pub fn from_rows(
        kernel_rows: &[KernelRow],
        lift_rows: &[LiftRow],
    ) -> Result<Self, KernelCtlRefusal> {
        let lift_by_id: BTreeMap<&str, &LiftRow> =
            lift_rows.iter().map(|l| (l.id.as_str(), l)).collect();

        let mut kernels = BTreeMap::new();
        for row in kernel_rows {
            let id = KernelId::parse(&row.id)?;
            let class = DeterminismClass::parse(&row.class)?;
            let closure = compute_kernel_closure_digest(row, &lift_by_id)?;
            let registered = RegisteredKernel { id, class, closure };
            if kernels.insert(row.id.clone(), registered).is_some() {
                return Err(KernelCtlRefusal::InvalidInput {
                    detail: format!("duplicate kernel id '{}' in kernels.toml", row.id),
                });
            }
        }
        Ok(Self { kernels })
    }

    /// Look up and mint a [`RegisteredKernel`] by `kernel_id`.
    ///
    /// Refuses `FDCARE-REF-242` (`KernelUnregistered`, exit `3`) if no active row exists.
    pub fn lookup(&self, kernel_id: &str) -> Result<RegisteredKernel, KernelCtlRefusal> {
        self.kernels
            .get(kernel_id)
            .cloned()
            .ok_or_else(|| KernelCtlRefusal::KernelUnregistered {
                kernel_id: kernel_id.to_owned(),
                detail: "no active row in registries/kernels.toml".to_owned(),
            })
    }

    /// Number of active registered kernels in this registry.
    #[must_use]
    pub fn len(&self) -> usize {
        self.kernels.len()
    }

    /// Returns `true` if no active kernels are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kernels.is_empty()
    }
}

fn compute_kernel_closure_digest(
    row: &KernelRow,
    lift_by_id: &BTreeMap<&str, &LiftRow>,
) -> Result<Digest32, KernelCtlRefusal> {
    let mut hasher = Blake3::new();
    hasher.update(KERNEL_CLOSURE_DOMAIN);
    hash_len_str(&mut hasher, &row.id);
    hash_len_str(&mut hasher, &row.class);
    hash_len_str(&mut hasher, &row.target);
    hash_len_str(&mut hasher, &row.simd);
    hash_len_str(&mut hasher, &row.reduction);

    let mut isas = row.isas.clone();
    isas.sort();
    hash_len_u32(&mut hasher, isas.len());
    for isa in &isas {
        hash_len_str(&mut hasher, isa);
    }

    let mut lift_ids = row.closure.clone();
    lift_ids.sort();
    hash_len_u32(&mut hasher, lift_ids.len());
    for lift_id in &lift_ids {
        let Some(lift) = lift_by_id.get(lift_id.as_str()) else {
            return Err(KernelCtlRefusal::KernelUnregistered {
                kernel_id: row.id.clone(),
                detail: format!("kernel closure references unknown lift '{lift_id}'"),
            });
        };
        hash_len_str(&mut hasher, &lift.id);
        hash_len_str(&mut hasher, &lift.origin);
        hash_len_str(&mut hasher, &lift.rev);
        hash_len_str(&mut hasher, &lift.target);
        hash_len_u32(&mut hasher, lift.paths.len());
        for p in &lift.paths {
            hash_len_str(&mut hasher, p);
        }
    }

    Ok(Digest32::from_bytes(hasher.finalize().0))
}

fn hash_len_u32(hasher: &mut Blake3, len: usize) {
    let n = u32::try_from(len).unwrap_or(u32::MAX);
    hasher.update(&n.to_le_bytes());
}

fn hash_len_str(hasher: &mut Blake3, s: &str) {
    hash_len_u32(hasher, s.len());
    hasher.update(s.as_bytes());
}

// ============================================================================
// KernelCtl — The One Normative Kernel Context (plan §12.4, §29.6, ADR-DET-03)
// ============================================================================

/// The only context a pure domain kernel receives (plan §12.4, §29.6; `ADR-DET-03`).
///
/// `Cx`-free, I/O-free, clock-free, entropy-free. Filled by `fdcare-runtime` with:
/// - `kernel`: a [`RegisteredKernel`] minted solely by [`KernelRegistry::lookup`] (`242` if absent)
/// - `seed`: a [`PhiloxKey`] from `fdcare-sealer` (never OS entropy)
/// - `now`: a [`DcInstant`] from world or journaled time (never a wall clock)
/// - `budget`: a deterministic [`WorkBudget`] (DES ticks or solver steps)
/// - `cancel`: a [`CancelProbe`] fed by `asupersync` cancellation and polled at step boundaries
///
/// The plan's copy of this struct and of the example below is generated from this file
/// (GATE-DOCSCHEMA-01, `cargo run -p xtask -- docschema --write`); edit here, never there.
///
/// ```rust
/// use fdcare_core::kernelctl::{
///     DcInstant, DeterminismClass, KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey,
///     WorkBudget,
/// };
/// use fdcare_core::registry::Milestone;
///
/// let kernels = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registries/kernels.toml"));
/// let lifts = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../registries/lifts.toml"));
/// let registry = KernelRegistry::from_toml(kernels, lifts, Milestone::M0)?;
/// let kernel = registry.lookup("kernel-core-exact")?; // an absent row refuses 242
/// let probe = NeverCancelProbe;
/// let mut ctl = KernelCtl::new(
///     kernel,
///     PhiloxKey::from_sealer_bytes([7; 32]), // from the sealer, never OS entropy
///     DcInstant::from_micros(0),             // world or journaled time, never a wall clock
///     WorkBudget::new(1_000),
///     &probe,
/// );
/// assert_eq!(ctl.determinism(), DeterminismClass::Exact); // derived from the row
/// ctl.step_checkpoint(10)?; // polls cancellation first, then debits the budget
/// assert!(ctl.step_checkpoint(5_000).is_err()); // over budget: no scoreable output
/// assert!(registry.lookup("kernel-not-registered").is_err());
/// # Ok::<(), fdcare_core::kernelctl::KernelCtlRefusal>(())
/// ```
pub struct KernelCtl<'a> {
    /// Row of `registries/kernels.toml`; `determinism()` derives from it, never set.
    pub kernel: RegisteredKernel,
    /// Keyed stream from the sealer; never OS entropy.
    pub seed: PhiloxKey,
    /// World or journaled time; never a wall clock; civil time via a site calendar (§8.5).
    pub now: DcInstant,
    /// DES ticks or solver steps, checked by the kernel.
    pub budget: WorkBudget,
    /// Polled at step boundaries; fed by the runtime's cancellation (§29.6).
    pub cancel: &'a dyn CancelProbe,
}

impl<'a> KernelCtl<'a> {
    /// Construct a [`KernelCtl`] from a registry-minted [`RegisteredKernel`] and runtime inputs.
    ///
    /// Notice there is no `determinism` parameter: [`Self::determinism`] derives strictly
    /// from `kernel` (`ADR-DET-03`).
    #[must_use]
    pub fn new(
        kernel: RegisteredKernel,
        seed: PhiloxKey,
        now: DcInstant,
        budget: WorkBudget,
        cancel: &'a dyn CancelProbe,
    ) -> Self {
        Self {
            kernel,
            seed,
            now,
            budget,
            cancel,
        }
    }

    /// Determinism class derived strictly from the kernel's `registries/kernels.toml` row.
    #[must_use]
    pub const fn determinism(&self) -> DeterminismClass {
        self.kernel.determinism()
    }

    /// Poll the cancellation probe without consuming work budget.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Poll [`CancelProbe`] and debit `steps` from [`WorkBudget`] at a kernel step boundary.
    ///
    /// Cancellation is always polled first so a cancelled run halts immediately and emits
    /// no scoreable output (plan §12.4).
    pub fn step_checkpoint(&mut self, steps: u64) -> Result<(), KernelCtlRefusal> {
        if self.cancel.is_cancelled() {
            return Err(KernelCtlRefusal::Cancelled {
                kernel_id: self.kernel.id().as_str().to_owned(),
                completed_steps: self.budget.consumed_steps(),
            });
        }
        if self.budget.try_consume(steps).is_err() {
            return Err(KernelCtlRefusal::BudgetExhausted {
                kernel_id: self.kernel.id().as_str().to_owned(),
                max_steps: self.budget.max_steps(),
                consumed_steps: self.budget.consumed_steps(),
                requested_steps: steps,
            });
        }
        Ok(())
    }
}

impl fmt::Debug for KernelCtl<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KernelCtl")
            .field("kernel", &self.kernel)
            .field("seed", &self.seed)
            .field("now", &self.now)
            .field("budget", &self.budget)
            .field("cancelled", &self.cancel.is_cancelled())
            .finish()
    }
}

// ============================================================================
// Unit Tests (`unit:fdcare-core::kernelctl`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn load_repo_kernel_registry() -> KernelRegistry {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let kernels_toml = std::fs::read_to_string(root.join("registries/kernels.toml"))
            .expect("read kernels.toml");
        let lifts_toml =
            std::fs::read_to_string(root.join("registries/lifts.toml")).expect("read lifts.toml");
        KernelRegistry::from_toml(&kernels_toml, &lifts_toml, Milestone::M0)
            .expect("parse M0 kernel registry")
    }

    #[test]
    fn registry_lookup_mints_registered_kernel_and_refuses_unregistered_242() {
        let reg = load_repo_kernel_registry();
        assert!(reg.len() >= 2);
        assert!(!reg.is_empty());

        let exact = reg
            .lookup("kernel-core-exact")
            .expect("kernel-core-exact registered");
        assert_eq!(exact.id().as_str(), "kernel-core-exact");
        assert_eq!(exact.determinism(), DeterminismClass::Exact);
        assert!(exact.require_class(DeterminismClass::Exact).is_ok());
        assert!(
            exact
                .require_class(DeterminismClass::BitwisePortable)
                .is_ok()
        );

        let det_l02 = reg
            .lookup("kernel-det-l02")
            .expect("kernel-det-l02 registered");
        assert_eq!(det_l02.determinism(), DeterminismClass::DeterministicPerIsa);
        assert_ne!(exact.closure(), det_l02.closure());

        let class_err = det_l02
            .require_class(DeterminismClass::BitwisePortable)
            .expect_err("DeterministicPerIsa cannot satisfy BitwisePortable");
        assert_eq!(class_err.refusal_code(), Some(241));
        assert_eq!(class_err.exit_code(), Some(3));
        assert_eq!(class_err.name(), "DeterminismClassInsufficient");

        let err = reg
            .lookup("kernel-unregistered-foo")
            .expect_err("unregistered kernel must refuse 242");
        assert_eq!(err.refusal_code(), Some(242));
        assert_eq!(err.exit_code(), Some(3));
        assert_eq!(err.name(), "KernelUnregistered");
        assert_eq!(err.fix(), "add the registries/kernels.toml row by bead");
        assert!(err.to_string().contains("FDCARE-REF-242"));
    }

    #[test]
    fn kernel_with_unknown_lift_closure_refuses_242() {
        let bad_kernels = r#"
[meta]
schema = "fdcare.kernels/1"
owner = "§12.4"
edit = "curated"
milestone = "M0"
digest = "0000000000000000000000000000000000000000000000000000000000000000"

[[kernel]]
id = "kernel-missing-lift"
class = "Exact"
target = "Exact"
closure = ["L-99"]
simd = "scalar"
reduction = "fixed-order-chunks"
isas = ["aarch64-darwin"]
status = "active"
milestone = "M0"
"#;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let lifts_toml =
            std::fs::read_to_string(root.join("registries/lifts.toml")).expect("read lifts.toml");
        let err = KernelRegistry::from_toml(bad_kernels, &lifts_toml, Milestone::M0)
            .expect_err("unknown lift closure must refuse 242");
        assert_eq!(err.refusal_code(), Some(242));
        assert_eq!(err.exit_code(), Some(3));
    }

    #[test]
    fn kernelctl_derives_class_from_registry_and_polls_cancel_probe_at_step_boundaries() {
        let reg = load_repo_kernel_registry();
        let kernel = reg.lookup("kernel-core-exact").expect("registered");
        let seed = PhiloxKey::from_sealer_bytes([0x5Au8; 32]);
        assert_eq!(format!("{seed:?}"), "PhiloxKey([REDACTED])");
        assert_eq!(seed.to_philox4x32_key(), [0x5A5A_5A5A, 0x5A5A_5A5A]);

        let now = DcInstant::from_micros(1_700_000_000_000_000);
        assert_eq!(
            now.checked_add_micros(500).expect("add").as_micros(),
            1_700_000_000_000_500
        );
        assert_eq!(now.checked_sub_micros(now), Some(0));

        // Probe triggers cancellation on the 4th poll (after 3 clean steps).
        let probe = AtomicCancelProbe::cancel_after_polls(3);
        let mut ctl = KernelCtl::new(kernel, seed, now, WorkBudget::new(10), &probe);
        assert_eq!(ctl.determinism(), DeterminismClass::Exact);

        // Execute a deterministic step loop polling cancel at every step boundary.
        let mut completed = 0u64;
        let outcome: Result<u64, KernelCtlRefusal> = (|| {
            for _ in 0..10 {
                ctl.step_checkpoint(1)?;
                completed += 1;
            }
            Ok(completed)
        })();

        assert_eq!(completed, 3);
        assert_eq!(probe.poll_count(), 4);
        assert!(ctl.is_cancelled());
        assert_eq!(
            outcome,
            Err(KernelCtlRefusal::Cancelled {
                kernel_id: "kernel-core-exact".to_owned(),
                completed_steps: 3,
            })
        );
    }

    #[test]
    fn work_budget_enforcement_and_never_cancel_probe() {
        let reg = load_repo_kernel_registry();
        let kernel = reg.lookup("kernel-core-exact").expect("registered");
        let probe = NeverCancelProbe;
        let mut ctl = KernelCtl::new(
            kernel,
            PhiloxKey::from_sealer_bytes([0x11u8; 32]),
            DcInstant::from_micros(42),
            WorkBudget::new(5),
            &probe,
        );
        assert!(!ctl.is_cancelled());
        ctl.step_checkpoint(3).expect("3 of 5 steps");
        assert_eq!(ctl.budget.remaining(), 2);
        assert!(!ctl.budget.is_exhausted());

        let err = ctl
            .step_checkpoint(3)
            .expect_err("exceeding budget must refuse without mutating consumed_steps");
        assert_eq!(
            err,
            KernelCtlRefusal::BudgetExhausted {
                kernel_id: "kernel-core-exact".to_owned(),
                max_steps: 5,
                consumed_steps: 3,
                requested_steps: 3,
            }
        );
        assert_eq!(ctl.budget.consumed_steps(), 3);
        ctl.step_checkpoint(2).expect("remaining 2 of 5 steps");
        assert!(ctl.budget.is_exhausted());
    }

    #[test]
    fn determinism_class_ordering_and_thread_variant_never_certifiable() {
        assert!(DeterminismClass::Exact.is_certifiable());
        assert!(DeterminismClass::BitwisePortable.is_certifiable());
        assert!(DeterminismClass::DeterministicPerIsa.is_certifiable());
        assert!(!DeterminismClass::ThreadVariant.is_certifiable());

        assert!(DeterminismClass::Exact.satisfies(DeterminismClass::BitwisePortable));
        assert!(!DeterminismClass::DeterministicPerIsa.satisfies(DeterminismClass::Exact));
        assert_eq!(
            DeterminismClass::parse("BitwisePortable").expect("parse"),
            DeterminismClass::BitwisePortable
        );
        assert!(DeterminismClass::parse("InvalidClass").is_err());

        // AtomicCancelProbe explicit trigger
        let explicit = AtomicCancelProbe::new();
        assert!(!explicit.is_cancelled());
        explicit.trigger_cancel();
        assert!(explicit.is_cancelled());
        assert_eq!(explicit.poll_count(), 2);
    }
}
