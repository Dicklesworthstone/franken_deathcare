//! Witness and anchor receipts (`FMT-WITNESS-1`, `FMT-ANCHOR-1`, `GATE-ANCHOR-01`;
//! plan §10.6–§10.7, §12.4–§12.6, ADR-FCST-07, ADR-LEDGER-08, OPEN-LEDGER-1; BD-032).
//!
//! # Layer law (S1, sans-I/O)
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero `serde`, zero `asupersync`, zero `Cx`,
//! zero floats (`DeterminismClass::Exact`), zero ambient wall clocks, and zero direct OS,
//! filesystem, process, or network I/O. Physical git anchoring (`xtask anchor push`) and
//! environment inspection (`fdcare doctor --component anchor`) live in outer tooling/CLI
//! layers and feed verified inputs into this module.
//!
//! # Threat model (T9 — host back-dating defense)
//!
//! An agent operating the host could manufacture its own track record by back-dating
//! registrations. Outside `Sim`, every calibration- or promotion-eligible registration batch
//! must carry a [`WitnessReceipt`] whose **independent remote accepted-time upper bound**
//! strictly precedes the batch cutoff's lower bound (`accepted.hi() < cutoff_lower`).
//!
//! - Commit author and committer dates are recorded for audit only and are **never** used
//!   to determine accepted time or eligibility.
//! - A host-date-only receipt is refused as a witness (`239 WitnessInvalid`, exit `8`).
//! - Any tampered token byte or cross-field mismatch refuses `239 WitnessInvalid` (exit `8`),
//!   leaving the batch gate-ineligible.
//! - Missing witness, missing cutoff bound, early release, delayed pull, boundary equality,
//!   or overlapping intervals leave non-Sim batches strictly descriptive (`225 UnwitnessedForGate`,
//!   exit `3`).
//! - Anchors bind cryptographically to real BD-031 committed ledger heads (`snapshot_anchor`)
//!   and transitive cross-cell dependency closure (`232`, `233`, `235`).

use std::collections::BTreeSet;
use std::fmt;

use fdcare_core::ids::{
    AnchorEntry, AnchorRef, Digest32, WorldKind, decode_canonical_anchor_bytes,
    encode_canonical_anchor_bytes,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::time::{DcInstant, Interval};

pub use crate::ledger::{Anchor, HighWaterWitness, WitnessedState};
use crate::ledger::{CellId, LedgerReader, LedgerRefusal, Store, TraceSink};

// ============================================================================
// Format Constants & Domain Separators (FMT-WITNESS-1, FMT-ANCHOR-1)
// ============================================================================

/// Magic bytes for canonical `FMT-WITNESS-1` [`WitnessReceipt`] encodings.
pub const FMT_WITNESS_MAGIC: [u8; 4] = *b"FDWT";

/// Current canonical `FMT-WITNESS-1` format version `N`.
///
/// Readers accept `N` (`1`) and `N - 1` (`0`) per `ADR-LEDGER-03`, and refuse any version
/// above `N` with `239 WitnessInvalid`.
pub const FMT_WITNESS_VERSION_CURRENT: u16 = 1;

/// Previous `FMT-WITNESS-1` format version `N - 1` accepted by the N/N-1 reader.
pub const FMT_WITNESS_VERSION_PREV: u16 = 0;

/// Magic bytes for canonical M0 [`GitAnchorToken`] encodings inside [`WitnessReceipt::token`].
pub const GIT_ANCHOR_TOKEN_MAGIC: [u8; 4] = *b"FDGT";

/// Current canonical version for [`GitAnchorToken`].
pub const GIT_ANCHOR_TOKEN_VERSION: u16 = 1;

/// Hard allocation ceiling for a single witness token (64 KiB, `ADR-LEDGER-03`).
pub const MAX_WITNESS_TOKEN_BYTES: usize = 64 * 1024;

/// Hard allocation ceiling for `Anchor` cell entries inside `FMT-WITNESS-1`.
pub const MAX_ANCHOR_ENTRIES: usize = 4_096;

/// Maximum byte length of a remote URL in a [`GitAnchorToken`].
pub const MAX_REMOTE_URL_LEN: usize = 1_024;

/// Maximum byte length of a git ref name in a [`GitAnchorToken`].
pub const MAX_REF_NAME_LEN: usize = 256;

/// Maximum byte length of an attestation key identifier.
pub const MAX_KEY_ID_LEN: usize = 128;

/// Maximum byte length of a batch identifier.
pub const MAX_BATCH_ID_LEN: usize = 256;

/// Canonical BLAKE3 domain tag for [`WitnessReceiptId`].
const WITNESS_RECEIPT_ID_DOMAIN: &[u8] = b"FDCARE-FMT-WITNESS-1-RECEIPT-ID\0";

/// Canonical keyed BLAKE3 domain tag for [`GitAnchorToken`] attestation MACs.
const GIT_ANCHOR_MAC_DOMAIN: &[u8] = b"FDCARE-FMT-WITNESS-1-GIT-ANCHOR-MAC\0";

/// Canonical BLAKE3 domain tag for [`RegistrationBatchCommitment`] body digests (`ADR-FCST-07`).
const BATCH_BODY_DOMAIN: &[u8] = b"FDCARE-ADR-FCST-07-BATCH-BODY\0";

/// Sensitive environment variables that must not be exposed to an agent account for anchor remotes.
pub const AGENT_FORBIDDEN_ANCHOR_ENV_VARS: &[&str] = &[
    "FDCARE_ANCHOR_PUSH_KEY",
    "FDCARE_ANCHOR_CREDENTIAL",
    "FDCARE_ANCHOR_TOKEN",
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_SSH_COMMAND",
    "GIT_SSH",
    "SSH_AUTH_SOCK",
    "GH_TOKEN",
    "GITHUB_TOKEN",
];

// ============================================================================
// Refusals (catalogue codes 225, 232, 233, 235, 239, 244, 248, 325)
// ============================================================================

/// Structured refusal enum for `fdcare-ledger::witness`.
///
/// Every code and exit class matches `registries/refusals.toml` and
/// `registries/refusal_families.toml` verbatim (`GATE-REG-01`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WitnessRefusal {
    /// `FDCARE-REF-225` (`UnwitnessedForGate`, family `FCST`, exit `3`): witness or cutoff
    /// bound missing, boundary-equal, late, or overlapping; batch stays descriptive.
    UnwitnessedForGate { detail: String },
    /// `FDCARE-REF-232` (`DanglingReference`, family `STALE`, exit `6`): anchor omits a
    /// required cross-cell dependency or cites an uncommitted sequence.
    AnchorNotClosed {
        cell: CellId,
        seq: u64,
        anchor_ref: String,
        detail: String,
    },
    /// `FDCARE-REF-233` (`StaleAnchor`, family `STALE`, exit `6`): anchor sits behind the
    /// current committed ledger head or behind a persisted [`HighWaterWitness`].
    StaleAnchor { detail: String },
    /// `FDCARE-REF-235` (`DigestMismatch`, family `VERIFY`, exit `8`): anchor head digest
    /// disagrees with the verified committed record in the ledger.
    WrongHead { cell: CellId, detail: String },
    /// `FDCARE-REF-239` (`WitnessInvalid`, family `VERIFY`, exit `8`): tampered token,
    /// cross-field mismatch, unsupported version/kind, malformed `FMT-WITNESS-1` bytes, or
    /// failed witness verification.
    WitnessInvalid { detail: String },
    /// `FDCARE-REF-239` (`WitnessInvalid`, family `VERIFY`, exit `8`): receipt relies solely
    /// on host commit author/committer dates without an independent remote receipt time.
    HostDateOnly { detail: String },
    /// `FDCARE-REF-239` (`WitnessInvalid`, family `VERIFY`, exit `8`): doctor detected that
    /// the agent account holds write access or credentials for the anchor remote (threat T9).
    AgentWritableRemote { remote_url: String, detail: String },
    /// `FDCARE-REF-244` (`CrossWorldMerge`, family `LEDGER`, exit `3`): cross-world anchor or
    /// witness boundary violation.
    CrossWorldMerge {
        target: WorldKind,
        source: WorldKind,
    },
    /// `FDCARE-REF-248` (`NonCanonicalScalar` / invalid canonical input, family `LEDGER`, exit `3`).
    InvalidInput { detail: String },
    /// `FDCARE-REF-325` (`RealClosed`, family `AUTH-SAFE`, exit `7`): Real deployment lane
    /// is closed through M4 (`INV-P3`, `ODR-02`).
    RealDeploymentClosed { detail: String },
    /// Underlying [`LedgerRefusal`] surfaced during real ledger head / closure verification.
    Ledger(LedgerRefusal),
}

impl WitnessRefusal {
    /// Numeric refusal code matching `registries/refusals.toml`.
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::UnwitnessedForGate { .. } => 225,
            Self::AnchorNotClosed { .. } => 232,
            Self::StaleAnchor { .. } => 233,
            Self::WrongHead { .. } => 235,
            Self::WitnessInvalid { .. }
            | Self::HostDateOnly { .. }
            | Self::AgentWritableRemote { .. } => 239,
            Self::CrossWorldMerge { .. } => 244,
            Self::InvalidInput { .. } => 248,
            Self::RealDeploymentClosed { .. } => 325,
            Self::Ledger(inner) => inner.code(),
        }
    }

    /// Canonical refusal name matching `registries/refusals.toml`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::UnwitnessedForGate { .. } => "UnwitnessedForGate",
            Self::AnchorNotClosed { .. } => "DanglingReference",
            Self::StaleAnchor { .. } => "StaleAnchor",
            Self::WrongHead { .. } => "DigestMismatch",
            Self::WitnessInvalid { .. }
            | Self::HostDateOnly { .. }
            | Self::AgentWritableRemote { .. } => "WitnessInvalid",
            Self::CrossWorldMerge { .. } => "CrossWorldMerge",
            Self::InvalidInput { .. } => "InvalidInput",
            Self::RealDeploymentClosed { .. } => "Real closed",
            Self::Ledger(inner) => inner.name(),
        }
    }

    /// CLI exit code matching `registries/refusal_families.toml`.
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::UnwitnessedForGate { .. }
            | Self::CrossWorldMerge { .. }
            | Self::InvalidInput { .. } => 3,
            Self::AnchorNotClosed { .. } | Self::StaleAnchor { .. } => 6,
            Self::RealDeploymentClosed { .. } => 7,
            Self::WrongHead { .. }
            | Self::WitnessInvalid { .. }
            | Self::HostDateOnly { .. }
            | Self::AgentWritableRemote { .. } => 8,
            Self::Ledger(inner) => inner.exit_code(),
        }
    }

    /// Actionable catalogue fix text (never empty, never contains personal data).
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::UnwitnessedForGate { detail } => {
                format!(
                    "kept descriptive; witness or cutoff bound missing or overlapping ({detail})"
                )
            }
            Self::AnchorNotClosed {
                cell,
                seq,
                anchor_ref,
                detail,
            } => format!(
                "names the unresolvable id and its anchor (cell={}, seq={seq}, anchor={anchor_ref}: {detail})",
                cell.canonical_id()
            ),
            Self::StaleAnchor { detail } => format!("`fdcare ledger head` ({detail})"),
            Self::WrongHead { cell, detail } => format!(
                "never repaired in place; `fdcare ledger verify --cell {}` ({detail})",
                cell.canonical_id()
            ),
            Self::WitnessInvalid { detail } => {
                format!("re-anchor; the batch stays gate-ineligible ({detail})")
            }
            Self::HostDateOnly { detail } => {
                format!(
                    "re-anchor; the batch stays gate-ineligible (host commit dates are never accepted as an independent witness: {detail})"
                )
            }
            Self::AgentWritableRemote { remote_url, detail } => {
                format!(
                    "re-anchor; the batch stays gate-ineligible (remove write access/credentials from agent account for remote '{remote_url}'; run `fdcare doctor --component anchor`: {detail})"
                )
            }
            Self::CrossWorldMerge { target, source } => {
                format!("worlds never merge (INV-P3; target={target:?}, source={source:?})")
            }
            Self::InvalidInput { detail } => {
                format!("supply valid canonical FMT-WITNESS-1 / FMT-ANCHOR-1 fields ({detail})")
            }
            Self::RealDeploymentClosed { detail } => {
                format!("`fdcare world list` (Real lane is closed through M4: {detail})")
            }
            Self::Ledger(inner) => inner.fix(),
        }
    }
}

impl fmt::Display for WitnessRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} (exit {}): {}",
            self.code(),
            self.name(),
            self.exit_code(),
            self.fix()
        )
    }
}

impl std::error::Error for WitnessRefusal {}

impl From<LedgerRefusal> for WitnessRefusal {
    fn from(value: LedgerRefusal) -> Self {
        match value {
            LedgerRefusal::DanglingReference {
                cell,
                seq,
                anchor_ref,
                detail,
            } => Self::AnchorNotClosed {
                cell,
                seq,
                anchor_ref,
                detail,
            },
            LedgerRefusal::StaleAnchor { detail } => Self::StaleAnchor { detail },
            LedgerRefusal::DigestMismatch { cell, detail, .. } => Self::WrongHead { cell, detail },
            LedgerRefusal::CrossWorldMerge { target, source } => {
                Self::CrossWorldMerge { target, source }
            }
            other => Self::Ledger(other),
        }
    }
}

// ============================================================================
// Structured Non-PII Trace Events
// ============================================================================

/// Structured decision-point event emitted by `fdcare-ledger::witness` (zero PII).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WitnessTraceEvent {
    pub event: &'static str,
    pub batch_id: Option<String>,
    pub world: Option<WorldKind>,
    pub receipt_id: Option<WitnessReceiptId>,
    pub anchor_ref: Option<AnchorRef>,
    pub accepted_lo_us: Option<i64>,
    pub accepted_hi_us: Option<i64>,
    pub cutoff_lower_us: Option<i64>,
    pub eligible: Option<bool>,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub detail: String,
}

impl WitnessTraceEvent {
    /// Render one canonical JSONL line (hand-written RFC 8259, zero `serde`, zero PII).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let batch_json = opt_str_json(self.batch_id.as_deref());
        let world_json = match self.world {
            Some(w) => format!("\"{}\"", world_label(w)),
            None => "null".to_owned(),
        };
        let receipt_json = match self.receipt_id {
            Some(id) => format!("\"{}\"", id.to_hex()),
            None => "null".to_owned(),
        };
        let anchor_json = match self.anchor_ref {
            Some(a) => format!("\"{}\"", a.as_digest().to_hex()),
            None => "null".to_owned(),
        };
        let acc_lo = opt_i64_json(self.accepted_lo_us);
        let acc_hi = opt_i64_json(self.accepted_hi_us);
        let cut_lo = opt_i64_json(self.cutoff_lower_us);
        let elig = match self.eligible {
            Some(v) => v.to_string(),
            None => "null".to_owned(),
        };
        let code_json = match self.refusal_code {
            Some(c) => format!("\"FDCARE-REF-{c}\""),
            None => "null".to_owned(),
        };
        let exit_json = match self.exit_code {
            Some(e) => e.to_string(),
            None => "null".to_owned(),
        };
        format!(
            "{{\"event\":\"{}\",\"batch_id\":{},\"world\":{},\"receipt_id\":{},\"anchor_ref\":{},\"accepted_lo_us\":{},\"accepted_hi_us\":{},\"cutoff_lower_us\":{},\"eligible\":{},\"refusal_code\":{},\"exit_code\":{},\"detail\":\"{}\"}}",
            escape_json_str(self.event),
            batch_json,
            world_json,
            receipt_json,
            anchor_json,
            acc_lo,
            acc_hi,
            cut_lo,
            elig,
            code_json,
            exit_json,
            escape_json_str(&self.detail),
        )
    }
}

/// Sans-I/O structured trace sink for witness verification and eligibility decisions.
pub trait WitnessTraceSink {
    fn emit(&mut self, event: WitnessTraceEvent);
}

/// No-op sink for callers that discard witness traces.
#[derive(Default)]
pub struct NullWitnessTraceSink;

impl WitnessTraceSink for NullWitnessTraceSink {
    fn emit(&mut self, _event: WitnessTraceEvent) {}
}

/// In-memory sink capturing all structured witness events in emission order.
#[derive(Default, Clone, Debug)]
pub struct VecWitnessTraceSink {
    pub events: Vec<WitnessTraceEvent>,
}

impl WitnessTraceSink for VecWitnessTraceSink {
    fn emit(&mut self, event: WitnessTraceEvent) {
        self.events.push(event);
    }
}

// ============================================================================
// Witness Types (`FMT-WITNESS-1`, §12.4)
// ============================================================================

/// Content-addressed BLAKE3 identifier of one canonical `FMT-WITNESS-1` [`WitnessReceipt`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WitnessReceiptId(Digest32);

impl WitnessReceiptId {
    /// Wrap a raw 32-byte BLAKE3 digest.
    #[must_use]
    pub const fn from_digest(digest: Digest32) -> Self {
        Self(digest)
    }

    /// Compute the canonical [`WitnessReceiptId`] of `receipt`.
    pub fn from_receipt(receipt: &WitnessReceipt) -> Result<Self, WitnessRefusal> {
        let canonical = receipt.to_canonical_bytes()?;
        let mut h = Blake3::new();
        h.update(WITNESS_RECEIPT_ID_DOMAIN);
        h.update(&canonical);
        Ok(Self(Digest32::from_bytes(h.finalize().0)))
    }

    /// Underlying 32-byte BLAKE3 digest.
    #[must_use]
    pub const fn as_digest(self) -> Digest32 {
        self.0
    }

    /// Lowercase 64-character hex string.
    #[must_use]
    pub fn to_hex(self) -> String {
        self.0.to_hex()
    }
}

impl From<WitnessReceiptId> for Digest32 {
    fn from(value: WitnessReceiptId) -> Self {
        value.0
    }
}

impl fmt::Debug for WitnessReceiptId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WitnessReceiptId({})", self.0.to_hex())
    }
}

impl fmt::Display for WitnessReceiptId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.to_hex())
    }
}

/// Construct a [`HighWaterWitness`] bound to a canonical [`WitnessReceiptId`] (writers land in BD-314).
#[must_use]
pub const fn high_water_witness_for_receipt(
    cell: CellId,
    kind: WitnessedState,
    seq: u64,
    digest: Digest32,
    receipt: WitnessReceiptId,
) -> HighWaterWitness {
    HighWaterWitness {
        cell,
        kind,
        seq,
        digest,
        receipt: receipt.as_digest(),
    }
}

/// External witness mechanism (`§12.4`, `OPEN-LEDGER-1`).
///
/// M0 implements [`WitnessKind::GitAnchor`]; [`WitnessKind::Rfc3161`] is reserved for the
/// M2 `OPEN-LEDGER-1` decision and refuses verification cleanly at M0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum WitnessKind {
    /// Git commit anchored to an operator-only remote with independent remote receipt time.
    GitAnchor = 1,
    /// RFC 3161 time-stamp authority token (deferred to M2 `OPEN-LEDGER-1`).
    Rfc3161 = 2,
}

impl WitnessKind {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Result<Self, WitnessRefusal> {
        match tag {
            1 => Ok(Self::GitAnchor),
            2 => Ok(Self::Rfc3161),
            other => Err(WitnessRefusal::WitnessInvalid {
                detail: format!("unknown WitnessKind tag {other}"),
            }),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GitAnchor => "GitAnchor",
            Self::Rfc3161 => "Rfc3161",
        }
    }

    #[must_use]
    pub const fn is_implemented_at_m0(self) -> bool {
        matches!(self, Self::GitAnchor)
    }
}

/// Provenance of the accepted-time bounds recorded in a [`GitAnchorToken`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum AcceptedTimeSource {
    /// Hosting service's own push-receive timestamp obtained via its API.
    RemoteReceiveEvent = 1,
    /// Remote-signed git push certificate whose timestamp is attested by the remote.
    SignedPushCert = 2,
    /// Local bare-repo stand-in with an independent receipt-time shim (`e2e:anchor`).
    /// Always explicitly labeled `SimWitness`; never satisfies a production non-Sim release.
    SimShimReceiveEvent = 3,
    /// Host commit author/committer date only — **always refused** as a witness (threat T9).
    HostCommitDateOnly = 4,
}

impl AcceptedTimeSource {
    #[must_use]
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub fn from_tag(tag: u8) -> Result<Self, WitnessRefusal> {
        match tag {
            1 => Ok(Self::RemoteReceiveEvent),
            2 => Ok(Self::SignedPushCert),
            3 => Ok(Self::SimShimReceiveEvent),
            4 => Ok(Self::HostCommitDateOnly),
            other => Err(WitnessRefusal::WitnessInvalid {
                detail: format!("unknown AcceptedTimeSource tag {other}"),
            }),
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RemoteReceiveEvent => "RemoteReceiveEvent",
            Self::SignedPushCert => "SignedPushCert",
            Self::SimShimReceiveEvent => "SimShimReceiveEvent",
            Self::HostCommitDateOnly => "HostCommitDateOnly",
        }
    }

    /// True iff this source is independent of the agent host clock.
    #[must_use]
    pub const fn is_independent_of_host(self) -> bool {
        !matches!(self, Self::HostCommitDateOnly)
    }

    /// True iff this source is a local stand-in shim (labeled `SimWitness`).
    #[must_use]
    pub const fn is_sim_witness(self) -> bool {
        matches!(self, Self::SimShimReceiveEvent)
    }
}

/// Secret verification key attesting independent remote receipt tokens (kept off the agent account).
///
/// [`Debug`] always redacts the raw key bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct WitnessVerifierKey {
    key_id: String,
    bytes: [u8; 32],
}

impl WitnessVerifierKey {
    /// Construct a validated verifier key (non-empty ASCII key id, non-zero 32-byte key).
    pub fn new(key_id: impl Into<String>, bytes: [u8; 32]) -> Result<Self, WitnessRefusal> {
        let key_id = key_id.into();
        validate_safe_ascii(&key_id, "attestation_key_id", MAX_KEY_ID_LEN)?;
        if bytes.iter().all(|&b| b == 0) {
            return Err(WitnessRefusal::InvalidInput {
                detail: "WitnessVerifierKey bytes must not be all-zero".to_owned(),
            });
        }
        Ok(Self { key_id, bytes })
    }

    /// Derive a deterministic test/shim key from a domain label (never for production secrets).
    #[must_use]
    pub fn derive_deterministic_for_sim(key_id: &str, seed_label: &[u8]) -> Self {
        let mut h = Blake3::new();
        h.update(b"FDCARE-SIM-WITNESS-KEY\0");
        h.update(key_id.as_bytes());
        h.update(&[0]);
        h.update(seed_label);
        Self {
            key_id: key_id.to_owned(),
            bytes: h.finalize().0,
        }
    }

    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    #[must_use]
    pub(crate) fn compute_mac(&self, message: &[u8]) -> [u8; 32] {
        Digest32::blake3_keyed(&self.bytes, message).into_bytes()
    }

    #[must_use]
    pub(crate) fn verify_mac(&self, message: &[u8], tag: &[u8; 32]) -> bool {
        let expected = self.compute_mac(message);
        ct_eq_32(&expected, tag)
    }
}

impl fmt::Debug for WitnessVerifierKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WitnessVerifierKey")
            .field("key_id", &self.key_id)
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

// ============================================================================
// Git Anchor Token (canonical payload inside `WitnessReceipt::token`)
// ============================================================================

/// Parameters for minting an attested M0 [`GitAnchorToken`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GitAnchorMintInput {
    pub remote_url: String,
    pub ref_name: String,
    pub commit_oid: String,
    pub batch_body: Digest32,
    pub anchor_ref: AnchorRef,
    pub prior_remote_accepted: DcInstant,
    pub remote_received_at: DcInstant,
    pub accepted_source: AcceptedTimeSource,
    /// Recorded for audit/forensics only — NEVER used for accepted bounds or eligibility.
    pub commit_author_time: Option<DcInstant>,
    /// Recorded for audit/forensics only — NEVER used for accepted bounds or eligibility.
    pub commit_committer_time: Option<DcInstant>,
}

/// Canonical authenticated M0 git-anchor proof stored in [`WitnessReceipt::token`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GitAnchorToken {
    pub remote_url: String,
    pub ref_name: String,
    pub commit_oid: String,
    pub batch_body: Digest32,
    pub anchor_ref: AnchorRef,
    pub prior_remote_accepted: DcInstant,
    pub remote_received_at: DcInstant,
    pub accepted_source: AcceptedTimeSource,
    /// Recorded for audit only; never used to establish accepted-time bounds.
    pub commit_author_time: Option<DcInstant>,
    /// Recorded for audit only; never used to establish accepted-time bounds.
    pub commit_committer_time: Option<DcInstant>,
    pub attestation_key_id: String,
    pub attestation_mac: [u8; 32],
}

impl GitAnchorToken {
    /// Mint a MAC-authenticated [`GitAnchorToken`] bound to `input.batch_body`, `input.anchor_ref`,
    /// `input.commit_oid`, and the remote's independent receipt interval.
    ///
    /// Refuses [`AcceptedTimeSource::HostCommitDateOnly`] (`239`), embedded URL credentials
    /// (`239`), invalid git OIDs, or inverted accepted intervals (`prior > received`).
    pub fn mint_attested(
        key: &WitnessVerifierKey,
        input: GitAnchorMintInput,
    ) -> Result<Self, WitnessRefusal> {
        if !input.accepted_source.is_independent_of_host() {
            return Err(WitnessRefusal::HostDateOnly {
                detail: "cannot mint attested witness token from HostCommitDateOnly".to_owned(),
            });
        }
        validate_git_anchor_fields(
            &input.remote_url,
            &input.ref_name,
            &input.commit_oid,
            input.prior_remote_accepted,
            input.remote_received_at,
            key.key_id(),
        )?;
        let mut token = Self {
            remote_url: input.remote_url,
            ref_name: input.ref_name,
            commit_oid: input.commit_oid,
            batch_body: input.batch_body,
            anchor_ref: input.anchor_ref,
            prior_remote_accepted: input.prior_remote_accepted,
            remote_received_at: input.remote_received_at,
            accepted_source: input.accepted_source,
            commit_author_time: input.commit_author_time,
            commit_committer_time: input.commit_committer_time,
            attestation_key_id: key.key_id().to_owned(),
            attestation_mac: [0u8; 32],
        };
        let mac_msg = token.canonical_mac_input()?;
        token.attestation_mac = key.compute_mac(&mac_msg);
        Ok(token)
    }

    /// Construct a negative-fixture token whose time source is `HostCommitDateOnly`
    /// (for testing that host-date-only receipts are ALWAYS refused as witnesses).
    pub fn build_host_date_only_fixture(
        key: &WitnessVerifierKey,
        mut input: GitAnchorMintInput,
    ) -> Result<Self, WitnessRefusal> {
        input.accepted_source = AcceptedTimeSource::HostCommitDateOnly;
        validate_git_anchor_fields(
            &input.remote_url,
            &input.ref_name,
            &input.commit_oid,
            input.prior_remote_accepted,
            input.remote_received_at,
            key.key_id(),
        )?;
        let mut token = Self {
            remote_url: input.remote_url,
            ref_name: input.ref_name,
            commit_oid: input.commit_oid,
            batch_body: input.batch_body,
            anchor_ref: input.anchor_ref,
            prior_remote_accepted: input.prior_remote_accepted,
            remote_received_at: input.remote_received_at,
            accepted_source: AcceptedTimeSource::HostCommitDateOnly,
            commit_author_time: input.commit_author_time,
            commit_committer_time: input.commit_committer_time,
            attestation_key_id: key.key_id().to_owned(),
            attestation_mac: [0u8; 32],
        };
        let mac_msg = token.canonical_mac_input()?;
        token.attestation_mac = key.compute_mac(&mac_msg);
        Ok(token)
    }

    /// Accepted-time interval `[prior_remote_accepted, remote_received_at]`.
    ///
    /// Strictly uses the remote's own bounds and ignores `commit_author_time` / `commit_committer_time`.
    pub fn accepted_interval(&self) -> Result<Interval<DcInstant>, WitnessRefusal> {
        Interval::new(self.prior_remote_accepted, self.remote_received_at).map_err(|e| {
            WitnessRefusal::WitnessInvalid {
                detail: format!("invalid accepted interval in GitAnchorToken: {e}"),
            }
        })
    }

    fn canonical_mac_input(&self) -> Result<Vec<u8>, WitnessRefusal> {
        let mut msg = Vec::with_capacity(256);
        msg.extend_from_slice(GIT_ANCHOR_MAC_DOMAIN);
        encode_u16(GIT_ANCHOR_TOKEN_VERSION, &mut msg);
        encode_str(&self.remote_url, &mut msg)?;
        encode_str(&self.ref_name, &mut msg)?;
        encode_str(&self.commit_oid, &mut msg)?;
        self.batch_body.encode_canonical(&mut msg);
        self.anchor_ref.as_digest().encode_canonical(&mut msg);
        encode_i64(self.prior_remote_accepted.as_micros(), &mut msg);
        encode_i64(self.remote_received_at.as_micros(), &mut msg);
        msg.push(self.accepted_source.tag());
        encode_opt_instant(self.commit_author_time, &mut msg);
        encode_opt_instant(self.commit_committer_time, &mut msg);
        encode_str(&self.attestation_key_id, &mut msg)?;
        Ok(msg)
    }

    /// Encode to canonical little-endian bytes (`b"FDGT" || version || fields || mac`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, WitnessRefusal> {
        validate_git_anchor_fields(
            &self.remote_url,
            &self.ref_name,
            &self.commit_oid,
            self.prior_remote_accepted,
            self.remote_received_at,
            &self.attestation_key_id,
        )?;
        let mut out = Vec::with_capacity(256);
        out.extend_from_slice(&GIT_ANCHOR_TOKEN_MAGIC);
        encode_u16(GIT_ANCHOR_TOKEN_VERSION, &mut out);
        encode_str(&self.remote_url, &mut out)?;
        encode_str(&self.ref_name, &mut out)?;
        encode_str(&self.commit_oid, &mut out)?;
        self.batch_body.encode_canonical(&mut out);
        self.anchor_ref.as_digest().encode_canonical(&mut out);
        encode_i64(self.prior_remote_accepted.as_micros(), &mut out);
        encode_i64(self.remote_received_at.as_micros(), &mut out);
        out.push(self.accepted_source.tag());
        encode_opt_instant(self.commit_author_time, &mut out);
        encode_opt_instant(self.commit_committer_time, &mut out);
        encode_str(&self.attestation_key_id, &mut out)?;
        out.extend_from_slice(&self.attestation_mac);
        if out.len() > MAX_WITNESS_TOKEN_BYTES {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "GitAnchorToken byte length {} exceeds ceiling {MAX_WITNESS_TOKEN_BYTES}",
                    out.len()
                ),
            });
        }
        Ok(out)
    }

    /// Decode from canonical little-endian bytes, enforcing magic, version, bounds, and zero
    /// trailing bytes. Any decode violation returns `239 WitnessInvalid`.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, WitnessRefusal> {
        if input.len() > MAX_WITNESS_TOKEN_BYTES {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "GitAnchorToken byte length {} exceeds ceiling {MAX_WITNESS_TOKEN_BYTES}",
                    input.len()
                ),
            });
        }
        if input.len() < 6 {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: "truncated GitAnchorToken header".to_owned(),
            });
        }
        if input[..4] != GIT_ANCHOR_TOKEN_MAGIC {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: "invalid GitAnchorToken magic bytes".to_owned(),
            });
        }
        let (version, rest) = decode_u16(&input[4..])?;
        if version != GIT_ANCHOR_TOKEN_VERSION {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!("unsupported GitAnchorToken version {version}"),
            });
        }
        let (remote_url, rest) = decode_str(rest, MAX_REMOTE_URL_LEN)?;
        let (ref_name, rest) = decode_str(rest, MAX_REF_NAME_LEN)?;
        let (commit_oid, rest) = decode_str(rest, 64)?;
        let (batch_body, rest) = decode_digest32(rest)?;
        let (anchor_digest, rest) = decode_digest32(rest)?;
        let (prior_us, rest) = decode_i64(rest)?;
        let (received_us, rest) = decode_i64(rest)?;
        let (source_tag, rest) = decode_u8(rest)?;
        let accepted_source = AcceptedTimeSource::from_tag(source_tag)?;
        let (commit_author_time, rest) = decode_opt_instant(rest)?;
        let (commit_committer_time, rest) = decode_opt_instant(rest)?;
        let (attestation_key_id, rest) = decode_str(rest, MAX_KEY_ID_LEN)?;
        let (mac_digest, rest) = decode_digest32(rest)?;
        if !rest.is_empty() {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!("trailing {} byte(s) in GitAnchorToken", rest.len()),
            });
        }

        let prior_remote_accepted = DcInstant::from_micros(prior_us);
        let remote_received_at = DcInstant::from_micros(received_us);
        validate_git_anchor_fields(
            &remote_url,
            &ref_name,
            &commit_oid,
            prior_remote_accepted,
            remote_received_at,
            &attestation_key_id,
        )?;

        Ok(Self {
            remote_url,
            ref_name,
            commit_oid,
            batch_body,
            anchor_ref: AnchorRef::from_digest(anchor_digest),
            prior_remote_accepted,
            remote_received_at,
            accepted_source,
            commit_author_time,
            commit_committer_time,
            attestation_key_id,
            attestation_mac: mac_digest.into_bytes(),
        })
    }

    /// Verify key identity, non-host-only time source, and constant-time MAC authenticity.
    pub fn verify_mac(&self, key: &WitnessVerifierKey) -> Result<(), WitnessRefusal> {
        if !self.accepted_source.is_independent_of_host() {
            return Err(WitnessRefusal::HostDateOnly {
                detail: format!(
                    "token for commit {} carries HostCommitDateOnly",
                    self.commit_oid
                ),
            });
        }
        if self.attestation_key_id != key.key_id() {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "attestation key mismatch: token='{}', verifier='{}'",
                    self.attestation_key_id,
                    key.key_id()
                ),
            });
        }
        let mac_msg = self.canonical_mac_input()?;
        if !key.verify_mac(&mac_msg, &self.attestation_mac) {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "GitAnchorToken attestation MAC mismatch for commit {}",
                    self.commit_oid
                ),
            });
        }
        Ok(())
    }
}

// ============================================================================
// WitnessReceipt (`FMT-WITNESS-1`, §12.4)
// ============================================================================

/// Canonical external witness receipt (`FMT-WITNESS-1`, plan §12.4).
///
/// `accepted` carries **strictly** the witness's own accepted-time bounds, never host
/// author/committer timestamps.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WitnessReceipt {
    pub body: Digest32,
    pub head: Anchor,
    pub witness: WitnessKind,
    pub token: Vec<u8>,
    pub accepted: Interval<DcInstant>,
}

impl WitnessReceipt {
    /// Construct a `FMT-WITNESS-1` [`WitnessReceipt`] directly from a real [`Anchor`] and a
    /// verified/minted [`GitAnchorToken`], normalizing `head` to canonical sorted cell order.
    pub fn from_git_anchor_token(
        body: Digest32,
        head: Anchor,
        token: &GitAnchorToken,
    ) -> Result<Self, WitnessRefusal> {
        let canonical_head = canonicalize_anchor(&head)?;
        let accepted = token.accepted_interval()?;
        let token_bytes = token.to_canonical_bytes()?;
        Ok(Self {
            body,
            head: canonical_head,
            witness: WitnessKind::GitAnchor,
            token: token_bytes,
            accepted,
        })
    }

    /// Canonical BLAKE3 [`WitnessReceiptId`].
    pub fn receipt_id(&self) -> Result<WitnessReceiptId, WitnessRefusal> {
        WitnessReceiptId::from_receipt(self)
    }

    /// Encode to canonical `FMT-WITNESS-1` (`version = 1`) little-endian bytes:
    /// `b"FDWT" || version(u16 LE) || body(32B) || anchor_len(u32 LE) || FMT-ANCHOR-1 ||
    ///  witness_kind(u8) || accepted_lo_us(i64 LE) || accepted_hi_us(i64 LE) ||
    ///  token_len(u32 LE) || token_bytes`.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, WitnessRefusal> {
        self.encode_with_version(FMT_WITNESS_VERSION_CURRENT)
    }

    /// Encode using version `N - 1` (`0`) solely for N/N-1 backwards-compatibility testing.
    pub fn to_v0_compat_bytes(&self) -> Result<Vec<u8>, WitnessRefusal> {
        self.encode_with_version(FMT_WITNESS_VERSION_PREV)
    }

    fn encode_with_version(&self, version: u16) -> Result<Vec<u8>, WitnessRefusal> {
        if self.token.len() > MAX_WITNESS_TOKEN_BYTES {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "WitnessReceipt token length {} exceeds ceiling {MAX_WITNESS_TOKEN_BYTES}",
                    self.token.len()
                ),
            });
        }
        let anchor_bytes = encode_anchor_canonical(&self.head)?;
        let anchor_len =
            u32::try_from(anchor_bytes.len()).map_err(|_| WitnessRefusal::WitnessInvalid {
                detail: "canonical FMT-ANCHOR-1 length exceeds u32::MAX".to_owned(),
            })?;
        let token_len =
            u32::try_from(self.token.len()).map_err(|_| WitnessRefusal::WitnessInvalid {
                detail: "witness token length exceeds u32::MAX".to_owned(),
            })?;

        let mut out = Vec::with_capacity(64 + anchor_bytes.len() + self.token.len());
        out.extend_from_slice(&FMT_WITNESS_MAGIC);
        encode_u16(version, &mut out);
        self.body.encode_canonical(&mut out);
        encode_u32(anchor_len, &mut out);
        out.extend_from_slice(&anchor_bytes);
        out.push(self.witness.tag());
        encode_i64(self.accepted.lo().as_micros(), &mut out);
        encode_i64(self.accepted.hi().as_micros(), &mut out);
        encode_u32(token_len, &mut out);
        out.extend_from_slice(&self.token);
        Ok(out)
    }

    /// Decode canonical `FMT-WITNESS-1` bytes (accepting versions `N = 1` and `N - 1 = 0`).
    ///
    /// Any format violation (bad magic, unsupported version, empty/duplicate/unsorted/sealed
    /// anchor, inverted accepted interval, oversize token, or trailing bytes) refuses `239`.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, WitnessRefusal> {
        if input.len() < 6 {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: "truncated FMT-WITNESS-1 header".to_owned(),
            });
        }
        if input[..4] != FMT_WITNESS_MAGIC {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: "invalid FMT-WITNESS-1 magic bytes".to_owned(),
            });
        }
        let (version, rest) = decode_u16(&input[4..])?;
        if version != FMT_WITNESS_VERSION_CURRENT && version != FMT_WITNESS_VERSION_PREV {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "unsupported FMT-WITNESS-1 version {version} (supported: {FMT_WITNESS_VERSION_PREV}..={FMT_WITNESS_VERSION_CURRENT})"
                ),
            });
        }
        let (body, rest) = decode_digest32(rest)?;
        let (anchor_len, rest) = decode_u32(rest)?;
        let anchor_len_usize = usize::try_from(anchor_len).unwrap_or(usize::MAX);
        if rest.len() < anchor_len_usize {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: "truncated FMT-ANCHOR-1 section inside FMT-WITNESS-1".to_owned(),
            });
        }
        let (anchor_bytes, rest) = rest.split_at(anchor_len_usize);
        let head = decode_anchor_canonical(anchor_bytes)?;

        let (kind_tag, rest) = decode_u8(rest)?;
        let witness = WitnessKind::from_tag(kind_tag)?;

        let (lo_us, rest) = decode_i64(rest)?;
        let (hi_us, rest) = decode_i64(rest)?;
        let accepted = Interval::new(DcInstant::from_micros(lo_us), DcInstant::from_micros(hi_us))
            .map_err(|e| WitnessRefusal::WitnessInvalid {
                detail: format!("invalid accepted interval in FMT-WITNESS-1: {e}"),
            })?;

        let (token_len, rest) = decode_u32(rest)?;
        let token_len_usize = usize::try_from(token_len).unwrap_or(usize::MAX);
        if token_len_usize > MAX_WITNESS_TOKEN_BYTES {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "FMT-WITNESS-1 token length {token_len_usize} exceeds ceiling {MAX_WITNESS_TOKEN_BYTES}"
                ),
            });
        }
        if rest.len() < token_len_usize {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: "truncated token payload inside FMT-WITNESS-1".to_owned(),
            });
        }
        let (token_slice, rest) = rest.split_at(token_len_usize);
        if !rest.is_empty() {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!("trailing {} byte(s) in FMT-WITNESS-1", rest.len()),
            });
        }

        Ok(Self {
            body,
            head,
            witness,
            token: token_slice.to_vec(),
            accepted,
        })
    }
}

// ============================================================================
// Canonical FMT-ANCHOR-1 Encoding, Validation & Dependency Closure
// ============================================================================

/// Validate an [`Anchor`] (non-empty, bounded, unique `CellId`s) and sort canonically by `CellId`.
pub fn canonicalize_anchor(anchor: &Anchor) -> Result<Anchor, WitnessRefusal> {
    if anchor.0.is_empty() {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "FMT-ANCHOR-1 anchor must contain at least one cell head".to_owned(),
        });
    }
    if anchor.0.len() > MAX_ANCHOR_ENTRIES {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!(
                "FMT-ANCHOR-1 entry count {} exceeds ceiling {MAX_ANCHOR_ENTRIES}",
                anchor.0.len()
            ),
        });
    }
    let mut seen = BTreeSet::new();
    for &(cell, _, _) in &anchor.0 {
        if !seen.insert(cell) {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "duplicate cell '{}' in FMT-ANCHOR-1 anchor",
                    cell.canonical_id()
                ),
            });
        }
    }
    let mut sorted = anchor.0.clone();
    sorted.sort_by_key(|(c, seq, _)| (*c, *seq));
    Ok(Anchor(sorted))
}

/// Encode an [`Anchor`] into canonical S0 `FMT-ANCHOR-1` bytes (validating uniqueness and sorting).
pub fn encode_anchor_canonical(anchor: &Anchor) -> Result<Vec<u8>, WitnessRefusal> {
    let canonical = canonicalize_anchor(anchor)?;
    let mut entries = Vec::with_capacity(canonical.0.len());
    for (cell, seq, digest) in canonical.0 {
        let entry = AnchorEntry::new(cell.canonical_id(), seq, digest).map_err(|e| {
            WitnessRefusal::WitnessInvalid {
                detail: format!("failed to build AnchorEntry: {e}"),
            }
        })?;
        entries.push(entry);
    }
    encode_canonical_anchor_bytes(&entries).map_err(|e| WitnessRefusal::WitnessInvalid {
        detail: format!("failed to encode FMT-ANCHOR-1: {e}"),
    })
}

/// Decode canonical S0 `FMT-ANCHOR-1` bytes back into an [`Anchor`], enforcing non-empty,
/// valid non-sealed `CellId`s (`CELL-GYM` refused), uniqueness, and canonical sort order.
pub fn decode_anchor_canonical(bytes: &[u8]) -> Result<Anchor, WitnessRefusal> {
    let raw_entries =
        decode_canonical_anchor_bytes(bytes).map_err(|e| WitnessRefusal::WitnessInvalid {
            detail: format!("failed to decode FMT-ANCHOR-1: {e}"),
        })?;
    if raw_entries.is_empty() {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "decoded FMT-ANCHOR-1 anchor is empty".to_owned(),
        });
    }
    if raw_entries.len() > MAX_ANCHOR_ENTRIES {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!(
                "decoded FMT-ANCHOR-1 entry count {} exceeds ceiling {MAX_ANCHOR_ENTRIES}",
                raw_entries.len()
            ),
        });
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(raw_entries.len());
    for entry in raw_entries {
        let cell = CellId::parse(&entry.cell_id).map_err(|e| WitnessRefusal::WitnessInvalid {
            detail: format!("invalid cell '{}' in FMT-ANCHOR-1: {e}", entry.cell_id),
        })?;
        if cell.canonical_id() != entry.cell_id {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "non-canonical cell id '{}' in FMT-ANCHOR-1 (expected '{}')",
                    entry.cell_id,
                    cell.canonical_id()
                ),
            });
        }
        if !seen.insert(cell) {
            return Err(WitnessRefusal::WitnessInvalid {
                detail: format!(
                    "duplicate cell '{}' in decoded FMT-ANCHOR-1 anchor",
                    cell.canonical_id()
                ),
            });
        }
        out.push((cell, entry.seq, entry.digest));
    }
    // Enforce canonical sorted order (no duplicate canonical representations).
    let mut sorted = out.clone();
    sorted.sort_by_key(|(c, seq, _)| (*c, *seq));
    if out != sorted {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "FMT-ANCHOR-1 entries are not in canonical sorted order".to_owned(),
        });
    }
    Ok(Anchor(out))
}

/// Freshness requirement when verifying an [`Anchor`] against a live BD-031 ledger store.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnchorFreshness {
    /// Anchor may cite an earlier verified committed prefix, provided it is not behind any
    /// supplied [`HighWaterWitness`].
    HistoricalPrefixAllowed,
    /// Anchor must match the live current committed head for every cell in the anchor;
    /// any cell whose live head advanced past the anchor refuses `233 StaleAnchor` (exit `6`).
    RequireCurrentHead,
}

/// Verify that `anchor` binds to real committed records in `store` and is transitively
/// dependency-closed across every cell in `anchor` (`INV-LEDGER-6`).
pub fn verify_anchor_dependency_closure<S: Store>(
    reader: &LedgerReader,
    store: &mut S,
    anchor: &Anchor,
    ledger_sink: &mut dyn TraceSink,
) -> Result<AnchorRef, WitnessRefusal> {
    let canonical = canonicalize_anchor(anchor)?;
    let anchor_ref = canonical
        .to_anchor_ref()
        .map_err(|e| WitnessRefusal::WitnessInvalid {
            detail: format!("failed to compute AnchorRef: {e}"),
        })?;

    // Reading every cell at `canonical` via BD-031's `read_at_anchor` checks:
    // 1. Committed-prefix MAC/chain integrity,
    // 2. Exact digest equality at every anchored `(cell, seq)`,
    // 3. Every cross-cell dependency `(dep_cell, dep_seq)` of every visible record in every
    //    cell of `canonical` is present in `canonical` with `anchor_dep_seq >= dep_seq`.
    for &(cell, _, _) in &canonical.0 {
        let _ = reader.read_at_anchor(store, cell, &canonical, ledger_sink)?;
    }

    Ok(anchor_ref)
}

/// Verify `anchor` against a real BD-031 ledger (`snapshot_anchor` / `read_at_anchor`),
/// enforcing transitive dependency closure (`232`), head digest equality (`235`),
/// high-water witness monotonicity (`233`), and optional current-head freshness (`233`).
pub fn verify_anchor_against_ledger<S: Store>(
    reader: &LedgerReader,
    store: &mut S,
    anchor: &Anchor,
    freshness: AnchorFreshness,
    high_water_witnesses: &[HighWaterWitness],
    ledger_sink: &mut dyn TraceSink,
    witness_sink: &mut dyn WitnessTraceSink,
) -> Result<AnchorRef, WitnessRefusal> {
    let canonical = canonicalize_anchor(anchor)?;
    let anchor_ref = verify_anchor_dependency_closure(reader, store, &canonical, ledger_sink)?;

    // Check against persisted external HighWaterWitnesses (INV-LEDGER-8 / stale anchor).
    for hww in high_water_witnesses {
        match canonical.hwm(hww.cell) {
            Some((anchor_seq, anchor_digest)) => {
                if anchor_seq < hww.seq {
                    let detail = format!(
                        "anchor for cell {} at seq {anchor_seq} sits below HighWaterWitness {:?} seq {}",
                        hww.cell.canonical_id(),
                        hww.kind,
                        hww.seq
                    );
                    witness_sink.emit(WitnessTraceEvent {
                        event: "verify_anchor_stale",
                        batch_id: None,
                        world: None,
                        receipt_id: None,
                        anchor_ref: Some(anchor_ref),
                        accepted_lo_us: None,
                        accepted_hi_us: None,
                        cutoff_lower_us: None,
                        eligible: None,
                        refusal_code: Some(233),
                        exit_code: Some(6),
                        detail: detail.clone(),
                    });
                    return Err(WitnessRefusal::StaleAnchor { detail });
                }
                if anchor_seq == hww.seq && anchor_digest != hww.digest {
                    let detail = format!(
                        "anchor for cell {} at seq {anchor_seq} digest {anchor_digest} disagrees with HighWaterWitness digest {}",
                        hww.cell.canonical_id(),
                        hww.digest
                    );
                    witness_sink.emit(WitnessTraceEvent {
                        event: "verify_anchor_wrong_head",
                        batch_id: None,
                        world: None,
                        receipt_id: None,
                        anchor_ref: Some(anchor_ref),
                        accepted_lo_us: None,
                        accepted_hi_us: None,
                        cutoff_lower_us: None,
                        eligible: None,
                        refusal_code: Some(235),
                        exit_code: Some(8),
                        detail: detail.clone(),
                    });
                    return Err(WitnessRefusal::WrongHead {
                        cell: hww.cell,
                        detail,
                    });
                }
            }
            None => {
                let detail = format!(
                    "anchor omits cell {} required by HighWaterWitness {:?} at seq {}",
                    hww.cell.canonical_id(),
                    hww.kind,
                    hww.seq
                );
                witness_sink.emit(WitnessTraceEvent {
                    event: "verify_anchor_stale",
                    batch_id: None,
                    world: None,
                    receipt_id: None,
                    anchor_ref: Some(anchor_ref),
                    accepted_lo_us: None,
                    accepted_hi_us: None,
                    cutoff_lower_us: None,
                    eligible: None,
                    refusal_code: Some(233),
                    exit_code: Some(6),
                    detail: detail.clone(),
                });
                return Err(WitnessRefusal::StaleAnchor { detail });
            }
        }
    }

    if freshness == AnchorFreshness::RequireCurrentHead {
        let cells: Vec<CellId> = canonical.0.iter().map(|&(c, _, _)| c).collect();
        let current = reader.snapshot_anchor(store, &cells, ledger_sink)?;
        for &(cell, anchor_seq, anchor_digest) in &canonical.0 {
            let Some((live_seq, live_digest)) = current.hwm(cell) else {
                return Err(WitnessRefusal::AnchorNotClosed {
                    cell,
                    seq: anchor_seq,
                    anchor_ref: anchor_ref.to_string(),
                    detail: "cell has no committed head in live store".to_owned(),
                });
            };
            if live_seq > anchor_seq {
                let detail = format!(
                    "anchor for cell {} is stale: anchored seq={anchor_seq}, live head seq={live_seq}",
                    cell.canonical_id()
                );
                witness_sink.emit(WitnessTraceEvent {
                    event: "verify_anchor_stale",
                    batch_id: None,
                    world: None,
                    receipt_id: None,
                    anchor_ref: Some(anchor_ref),
                    accepted_lo_us: None,
                    accepted_hi_us: None,
                    cutoff_lower_us: None,
                    eligible: None,
                    refusal_code: Some(233),
                    exit_code: Some(6),
                    detail: detail.clone(),
                });
                return Err(WitnessRefusal::StaleAnchor { detail });
            }
            if live_seq == anchor_seq && live_digest != anchor_digest {
                let detail = format!(
                    "anchor head digest mismatch on cell {} at seq {anchor_seq}: anchor={anchor_digest}, live={live_digest}",
                    cell.canonical_id()
                );
                witness_sink.emit(WitnessTraceEvent {
                    event: "verify_anchor_wrong_head",
                    batch_id: None,
                    world: None,
                    receipt_id: None,
                    anchor_ref: Some(anchor_ref),
                    accepted_lo_us: None,
                    accepted_hi_us: None,
                    cutoff_lower_us: None,
                    eligible: None,
                    refusal_code: Some(235),
                    exit_code: Some(8),
                    detail: detail.clone(),
                });
                return Err(WitnessRefusal::WrongHead { cell, detail });
            }
            if live_seq < anchor_seq {
                return Err(WitnessRefusal::AnchorNotClosed {
                    cell,
                    seq: anchor_seq,
                    anchor_ref: anchor_ref.to_string(),
                    detail: format!("anchored seq {anchor_seq} exceeds live head seq {live_seq}"),
                });
            }
        }
    }

    witness_sink.emit(WitnessTraceEvent {
        event: "verify_anchor_ok",
        batch_id: None,
        world: None,
        receipt_id: None,
        anchor_ref: Some(anchor_ref),
        accepted_lo_us: None,
        accepted_hi_us: None,
        cutoff_lower_us: None,
        eligible: None,
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "verified {} dependency-closed cell head(s) (freshness={freshness:?})",
            canonical.0.len()
        ),
    });

    Ok(anchor_ref)
}

// ============================================================================
// Registration Batch Commitment (ADR-FCST-07) & Anchor Commit Payload
// ============================================================================

/// Stable digests committed by a registration batch before witnessing (`ADR-FCST-07`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RegistrationBatchCommitment {
    pub batch_id: String,
    pub world: WorldKind,
    pub slot_digest: Digest32,
    pub baseline_digest: Digest32,
    pub info_anchor_ref: AnchorRef,
    pub distribution_digest: Digest32,
    pub resolver_digest: Digest32,
}

impl RegistrationBatchCommitment {
    /// Validate batch metadata and compute its deterministic BLAKE3 commitment digest.
    pub fn body_digest(&self) -> Result<Digest32, WitnessRefusal> {
        validate_safe_ascii(&self.batch_id, "batch_id", MAX_BATCH_ID_LEN)?;
        let mut h = Blake3::new();
        h.update(BATCH_BODY_DOMAIN);
        h.update(&[world_tag(self.world)]);
        let mut len_buf = Vec::with_capacity(4 + self.batch_id.len());
        encode_str(&self.batch_id, &mut len_buf)?;
        h.update(&len_buf);
        h.update(self.slot_digest.as_bytes());
        h.update(self.baseline_digest.as_bytes());
        h.update(self.info_anchor_ref.as_digest().as_bytes());
        h.update(self.distribution_digest.as_bytes());
        h.update(self.resolver_digest.as_bytes());
        Ok(Digest32::from_bytes(h.finalize().0))
    }

    /// Render the canonical deterministic UTF-8 anchor payload committed to the git anchor
    /// repository, binding the batch body digest to the real dependency-closed [`Anchor`].
    pub fn render_anchor_payload(&self, head: &Anchor) -> Result<String, WitnessRefusal> {
        let body = self.body_digest()?;
        let canonical_head = canonicalize_anchor(head)?;
        let anchor_ref =
            canonical_head
                .to_anchor_ref()
                .map_err(|e| WitnessRefusal::WitnessInvalid {
                    detail: format!("failed to compute anchor_ref for anchor payload: {e}"),
                })?;
        let mut out = String::with_capacity(512);
        out.push_str("format = \"FMT-ANCHOR-1\"\n");
        out.push_str(&format!("batch_id = \"{}\"\n", self.batch_id));
        out.push_str(&format!("world = \"{}\"\n", world_label(self.world)));
        out.push_str(&format!("body_digest = \"{}\"\n", body.to_hex()));
        out.push_str(&format!(
            "anchor_ref = \"{}\"\n",
            anchor_ref.as_digest().to_hex()
        ));
        out.push_str(&format!(
            "slot_digest = \"{}\"\n",
            self.slot_digest.to_hex()
        ));
        out.push_str(&format!(
            "baseline_digest = \"{}\"\n",
            self.baseline_digest.to_hex()
        ));
        out.push_str(&format!(
            "info_anchor_ref = \"{}\"\n",
            self.info_anchor_ref.as_digest().to_hex()
        ));
        out.push_str(&format!(
            "distribution_digest = \"{}\"\n",
            self.distribution_digest.to_hex()
        ));
        out.push_str(&format!(
            "resolver_digest = \"{}\"\n",
            self.resolver_digest.to_hex()
        ));
        for &(cell, seq, digest) in &canonical_head.0 {
            out.push_str(&format!(
                "head = [\"{}\", {}, \"{}\"]\n",
                cell.canonical_id(),
                seq,
                digest.to_hex()
            ));
        }
        Ok(out)
    }
}

// ============================================================================
// Witness Verification
// ============================================================================

/// Verified cryptographic summary of a [`WitnessReceipt`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct VerifiedWitness {
    pub receipt_id: WitnessReceiptId,
    pub witness_kind: WitnessKind,
    pub body: Digest32,
    pub anchor_ref: AnchorRef,
    pub accepted: Interval<DcInstant>,
    pub accepted_source: AcceptedTimeSource,
    pub remote_url: String,
    pub ref_name: String,
    pub commit_oid: String,
    pub is_sim_witness: bool,
}

/// Cryptographically verify a [`WitnessReceipt`] against `expected_body`, optional
/// `expected_anchor`, and `key`.
///
/// Refuses with `239 WitnessInvalid` (exit `8`) on any byte-level tamper, key mismatch,
/// host-date-only time source, body/anchor/interval cross-field mismatch, unsupported witness
/// kind at M0, or `SimWitness` when `allow_sim_witness == false`.
pub fn verify_witness_receipt(
    receipt: &WitnessReceipt,
    expected_body: Digest32,
    expected_anchor: Option<&Anchor>,
    key: &WitnessVerifierKey,
    allow_sim_witness: bool,
    sink: &mut dyn WitnessTraceSink,
) -> Result<VerifiedWitness, WitnessRefusal> {
    if !receipt.witness.is_implemented_at_m0() {
        let detail = format!(
            "witness kind {} is deferred to OPEN-LEDGER-1 (M2); M0 accepts GitAnchor only",
            receipt.witness.as_str()
        );
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: None,
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(239),
            exit_code: Some(8),
            detail: detail.clone(),
        });
        return Err(WitnessRefusal::WitnessInvalid { detail });
    }

    if receipt.body != expected_body {
        let detail = format!(
            "receipt body digest {} does not match expected batch body {}",
            receipt.body.to_hex(),
            expected_body.to_hex()
        );
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: None,
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(239),
            exit_code: Some(8),
            detail: detail.clone(),
        });
        return Err(WitnessRefusal::WitnessInvalid { detail });
    }

    let canonical_head = canonicalize_anchor(&receipt.head)?;
    let receipt_anchor_ref =
        canonical_head
            .to_anchor_ref()
            .map_err(|e| WitnessRefusal::WitnessInvalid {
                detail: format!("invalid anchor in WitnessReceipt: {e}"),
            })?;

    if let Some(exp) = expected_anchor {
        let exp_canonical = canonicalize_anchor(exp)?;
        if canonical_head != exp_canonical {
            let detail = format!(
                "receipt anchor {} does not match expected anchor",
                receipt_anchor_ref.as_digest().to_hex()
            );
            sink.emit(WitnessTraceEvent {
                event: "verify_witness_refused",
                batch_id: None,
                world: None,
                receipt_id: None,
                anchor_ref: Some(receipt_anchor_ref),
                accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
                accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
                cutoff_lower_us: None,
                eligible: Some(false),
                refusal_code: Some(239),
                exit_code: Some(8),
                detail: detail.clone(),
            });
            return Err(WitnessRefusal::WitnessInvalid { detail });
        }
    }

    let token = GitAnchorToken::decode_canonical(&receipt.token)?;
    if let Err(err) = token.verify_mac(key) {
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: Some(receipt_anchor_ref),
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.fix(),
        });
        return Err(err);
    }

    if token.accepted_source.is_sim_witness() && !allow_sim_witness {
        let detail =
            "SimShimReceiveEvent witness receipt cannot certify a production non-Sim release"
                .to_owned();
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: Some(receipt_anchor_ref),
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(239),
            exit_code: Some(8),
            detail: detail.clone(),
        });
        return Err(WitnessRefusal::WitnessInvalid { detail });
    }

    // Enforce exact cryptographic binding across every receipt field and the signed token.
    if token.batch_body != receipt.body {
        let detail = format!(
            "token batch_body {} disagrees with receipt body {}",
            token.batch_body.to_hex(),
            receipt.body.to_hex()
        );
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: Some(receipt_anchor_ref),
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(239),
            exit_code: Some(8),
            detail: detail.clone(),
        });
        return Err(WitnessRefusal::WitnessInvalid { detail });
    }
    if token.anchor_ref != receipt_anchor_ref {
        let detail = format!(
            "token anchor_ref {} disagrees with receipt head anchor_ref {}",
            token.anchor_ref.as_digest().to_hex(),
            receipt_anchor_ref.as_digest().to_hex()
        );
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: Some(receipt_anchor_ref),
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(239),
            exit_code: Some(8),
            detail: detail.clone(),
        });
        return Err(WitnessRefusal::WitnessInvalid { detail });
    }
    let token_accepted = token.accepted_interval()?;
    if token_accepted != receipt.accepted {
        let detail = format!(
            "token accepted interval [{}, {}] disagrees with receipt accepted [{}, {}]",
            token_accepted.lo().as_micros(),
            token_accepted.hi().as_micros(),
            receipt.accepted.lo().as_micros(),
            receipt.accepted.hi().as_micros(),
        );
        sink.emit(WitnessTraceEvent {
            event: "verify_witness_refused",
            batch_id: None,
            world: None,
            receipt_id: None,
            anchor_ref: Some(receipt_anchor_ref),
            accepted_lo_us: Some(receipt.accepted.lo().as_micros()),
            accepted_hi_us: Some(receipt.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(239),
            exit_code: Some(8),
            detail: detail.clone(),
        });
        return Err(WitnessRefusal::WitnessInvalid { detail });
    }

    let receipt_id = receipt.receipt_id()?;
    let verified = VerifiedWitness {
        receipt_id,
        witness_kind: receipt.witness,
        body: receipt.body,
        anchor_ref: receipt_anchor_ref,
        accepted: token_accepted,
        accepted_source: token.accepted_source,
        remote_url: token.remote_url,
        ref_name: token.ref_name,
        commit_oid: token.commit_oid,
        is_sim_witness: token.accepted_source.is_sim_witness(),
    };

    sink.emit(WitnessTraceEvent {
        event: "verify_witness_ok",
        batch_id: None,
        world: None,
        receipt_id: Some(verified.receipt_id),
        anchor_ref: Some(verified.anchor_ref),
        accepted_lo_us: Some(verified.accepted.lo().as_micros()),
        accepted_hi_us: Some(verified.accepted.hi().as_micros()),
        cutoff_lower_us: None,
        eligible: None,
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "verified {} commit={} source={} sim_witness={}",
            verified.witness_kind.as_str(),
            verified.commit_oid,
            verified.accepted_source.as_str(),
            verified.is_sim_witness,
        ),
    });

    Ok(verified)
}

/// End-to-end verification combining cryptographic [`verify_witness_receipt`] with live
/// BD-031 ledger verification ([`verify_anchor_against_ledger`]).
///
/// Catches tampered receipts (`239`), stale anchors (`233`), wrong heads (`235`/`239`),
/// and unclosed cross-cell dependencies (`232`).
#[allow(clippy::too_many_arguments)]
pub fn verify_witness_receipt_against_ledger<S: Store>(
    reader: &LedgerReader,
    store: &mut S,
    receipt: &WitnessReceipt,
    expected_body: Digest32,
    freshness: AnchorFreshness,
    high_water_witnesses: &[HighWaterWitness],
    key: &WitnessVerifierKey,
    allow_sim_witness: bool,
    ledger_sink: &mut dyn TraceSink,
    witness_sink: &mut dyn WitnessTraceSink,
) -> Result<VerifiedWitness, WitnessRefusal> {
    let verified = verify_witness_receipt(
        receipt,
        expected_body,
        None,
        key,
        allow_sim_witness,
        witness_sink,
    )?;
    let checked_anchor_ref = verify_anchor_against_ledger(
        reader,
        store,
        &receipt.head,
        freshness,
        high_water_witnesses,
        ledger_sink,
        witness_sink,
    )?;
    if checked_anchor_ref != verified.anchor_ref {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "verified anchor_ref diverged from ledger anchor_ref".to_owned(),
        });
    }
    Ok(verified)
}

// ============================================================================
// Eligibility Rule & GATE-ANCHOR-01 Evaluator (INV-FCST-1 / INV-FCST-5)
// ============================================================================

/// Cutoff rule for a registration batch (plan §10.6–§10.7).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CutoffSpec {
    /// Strict rule: cutoff lower bound is `valid.start`.
    Strict { valid_start: DcInstant },
    /// Availability rule: cutoff lower bound is the source-availability lower bound.
    /// `None` models a missing/unknown availability bound (fails closed to Descriptive `225`).
    Availability { lower_bound: Option<DcInstant> },
}

impl CutoffSpec {
    /// Lower bound of the declared cutoff, if known.
    #[must_use]
    pub const fn declared_lower_bound(self) -> Option<DcInstant> {
        match self {
            Self::Strict { valid_start } => Some(valid_start),
            Self::Availability { lower_bound } => lower_bound,
        }
    }

    /// Effective cutoff lower bound accounting for an observed release timestamp (early-release
    /// guard: if a release was published before the scheduled cutoff, the release timestamp
    /// tightens the cutoff lower bound).
    #[must_use]
    pub fn effective_lower_bound(
        self,
        observed_release_at: Option<DcInstant>,
    ) -> Option<DcInstant> {
        match (self.declared_lower_bound(), observed_release_at) {
            (Some(declared), Some(released)) => Some(if released < declared {
                released
            } else {
                declared
            }),
            (Some(declared), None) => Some(declared),
            (None, _) => None,
        }
    }
}

/// Pure eligibility order rule (`INV-FCST-1`, `INV-FCST-5`, `GATE-ANCHOR-01`).
///
/// Outside `Sim`, a registration batch is eligible **if and only if** both an independent
/// witness accepted interval and the effective cutoff lower bound exist AND the witness's
/// accepted **upper** bound strictly precedes the cutoff's **lower** bound:
/// `accepted.hi() < cutoff_lower`.
///
/// Equal bounds (`accepted.hi() == cutoff_lower`), overlapping intervals
/// (`lo < cutoff_lower <= hi`), post-cutoff witnesses (`lo >= cutoff_lower`), and any
/// missing bound are strictly ineligible.
#[must_use]
pub fn is_witness_strictly_before_cutoff(
    accepted: Option<Interval<DcInstant>>,
    cutoff_lower: Option<DcInstant>,
) -> bool {
    match (accepted, cutoff_lower) {
        (Some(acc), Some(cutoff)) => *acc.hi() < cutoff,
        _ => false,
    }
}

/// Specific reason a non-Sim registration batch remains descriptive (never gate-eligible).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DescriptiveReason {
    /// No witness receipt was attached (e.g., anchoring unavailable / witness-failed; B7 §6.20).
    MissingWitness,
    /// Declared cutoff lower bound is absent.
    MissingCutoffBound,
    /// Witness token failed verification, was tampered, or carried `HostCommitDateOnly` (`239`).
    WitnessInvalid,
    /// Source release published at or before the witness accepted upper bound (early release).
    EarlyRelease,
    /// Witness accepted interval started at or after the cutoff lower bound (delayed pull).
    DelayedPull,
    /// Witness accepted interval overlaps the cutoff lower bound (`lo < cutoff <= hi`).
    OverlappingInterval,
    /// Witness accepted upper bound equals the cutoff lower bound (`hi == cutoff`, not strict `<`).
    BoundaryEqual,
}

impl DescriptiveReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingWitness => "missing_witness",
            Self::MissingCutoffBound => "missing_cutoff_bound",
            Self::WitnessInvalid => "witness_invalid",
            Self::EarlyRelease => "early_release",
            Self::DelayedPull => "delayed_pull",
            Self::OverlappingInterval => "overlapping_interval",
            Self::BoundaryEqual => "boundary_equal",
        }
    }
}

/// Derived eligibility classification for one registration batch (`INV-FCST-6`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum BatchEligibility {
    /// Non-Sim registration whose verified independent witness accepted upper bound strictly
    /// precedes the effective cutoff lower bound.
    Eligible {
        receipt_id: WitnessReceiptId,
        accepted: Interval<DcInstant>,
        effective_cutoff_lower: DcInstant,
        is_sim_witness: bool,
    },
    /// Non-Sim registration kept strictly descriptive (`225 UnwitnessedForGate` or
    /// `239 WitnessInvalid`); carries zero calibration or promotion eligibility.
    Descriptive {
        reason: DescriptiveReason,
        refusal_code: u16,
        exit_code: u8,
        fix: String,
    },
    /// `Sim`-world registration: requires no external witness and is always explicitly
    /// labeled `"Sim"` (never counted toward non-Sim calibration or promotion gates).
    SimOnly { label: &'static str },
}

impl BatchEligibility {
    #[must_use]
    pub const fn is_eligible(&self) -> bool {
        matches!(self, Self::Eligible { .. })
    }

    #[must_use]
    pub const fn is_descriptive(&self) -> bool {
        matches!(self, Self::Descriptive { .. })
    }

    #[must_use]
    pub const fn is_sim_only(&self) -> bool {
        matches!(self, Self::SimOnly { .. })
    }

    #[must_use]
    pub const fn refusal_code(&self) -> Option<u16> {
        match self {
            Self::Descriptive { refusal_code, .. } => Some(*refusal_code),
            Self::Eligible { .. } | Self::SimOnly { .. } => None,
        }
    }
}

/// Complete audit record for one registration batch under `GATE-ANCHOR-01`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BatchWitnessAssessment {
    pub batch_id: String,
    pub world: WorldKind,
    pub body_digest: Digest32,
    pub cutoff: CutoffSpec,
    pub observed_release_at: Option<DcInstant>,
    pub effective_cutoff_lower: Option<DcInstant>,
    pub accepted: Option<Interval<DcInstant>>,
    pub accepted_source: Option<AcceptedTimeSource>,
    pub receipt_id: Option<WitnessReceiptId>,
    pub anchor_ref: Option<AnchorRef>,
    pub eligibility: BatchEligibility,
    pub verification_refusal: Option<WitnessRefusal>,
}

/// Assess a registration batch's witness receipt and cutoff ordering (`GATE-ANCHOR-01`).
///
/// - `WorldKind::Real` immediately refuses with `325 RealClosed` (exit `7`).
/// - `WorldKind::Sim` requires no witness and returns `BatchEligibility::SimOnly { label: "Sim" }`
///   (if a witness receipt IS supplied in Sim, it is still verified so tampered tokens never pass
///   silently, while keeping the batch labeled `Sim`).
/// - Non-Sim (`Shadow` | `Replay`) batches return `Eligible` iff the verified independent
///   witness has `accepted.hi() < effective_cutoff_lower`; otherwise they remain strictly
///   `Descriptive` with `225 UnwitnessedForGate` (or `239 WitnessInvalid` for tampered /
///   host-date-only tokens).
#[allow(clippy::too_many_arguments)]
pub fn assess_batch_eligibility(
    batch: &RegistrationBatchCommitment,
    cutoff: CutoffSpec,
    observed_release_at: Option<DcInstant>,
    receipt: Option<&WitnessReceipt>,
    expected_anchor: Option<&Anchor>,
    verifier_key: &WitnessVerifierKey,
    allow_sim_witness: bool,
    sink: &mut dyn WitnessTraceSink,
) -> Result<BatchWitnessAssessment, WitnessRefusal> {
    if batch.world == WorldKind::Real {
        let err = WitnessRefusal::RealDeploymentClosed {
            detail: format!("batch '{}' targets Real world", batch.batch_id),
        };
        sink.emit(WitnessTraceEvent {
            event: "assess_batch_refused",
            batch_id: Some(batch.batch_id.clone()),
            world: Some(batch.world),
            receipt_id: None,
            anchor_ref: None,
            accepted_lo_us: None,
            accepted_hi_us: None,
            cutoff_lower_us: cutoff
                .effective_lower_bound(observed_release_at)
                .map(DcInstant::as_micros),
            eligible: Some(false),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.fix(),
        });
        return Err(err);
    }

    let body_digest = batch.body_digest()?;
    let effective_cutoff_lower = cutoff.effective_lower_bound(observed_release_at);

    if batch.world == WorldKind::Sim {
        let (accepted, accepted_source, receipt_id, anchor_ref, verification_refusal) =
            match receipt {
                None => (None, None, None, None, None),
                Some(r) => match verify_witness_receipt(
                    r,
                    body_digest,
                    expected_anchor,
                    verifier_key,
                    true,
                    sink,
                ) {
                    Ok(v) => (
                        Some(v.accepted),
                        Some(v.accepted_source),
                        Some(v.receipt_id),
                        Some(v.anchor_ref),
                        None,
                    ),
                    Err(e) => (None, None, None, None, Some(e)),
                },
            };
        let assessment = BatchWitnessAssessment {
            batch_id: batch.batch_id.clone(),
            world: batch.world,
            body_digest,
            cutoff,
            observed_release_at,
            effective_cutoff_lower,
            accepted,
            accepted_source,
            receipt_id,
            anchor_ref,
            eligibility: BatchEligibility::SimOnly { label: "Sim" },
            verification_refusal,
        };
        sink.emit(WitnessTraceEvent {
            event: "assess_batch",
            batch_id: Some(assessment.batch_id.clone()),
            world: Some(assessment.world),
            receipt_id: assessment.receipt_id,
            anchor_ref: assessment.anchor_ref,
            accepted_lo_us: assessment.accepted.map(|i| i.lo().as_micros()),
            accepted_hi_us: assessment.accepted.map(|i| i.hi().as_micros()),
            cutoff_lower_us: assessment.effective_cutoff_lower.map(DcInstant::as_micros),
            eligible: Some(false),
            refusal_code: None,
            exit_code: None,
            detail: "Sim registration labeled Sim (no external witness required)".to_owned(),
        });
        return Ok(assessment);
    }

    // Non-Sim (Shadow or Replay) registration batch:
    let Some(r) = receipt else {
        let refusal = WitnessRefusal::UnwitnessedForGate {
            detail: format!(
                "non-Sim batch '{}' has no witness receipt (uncounted / descriptive)",
                batch.batch_id
            ),
        };
        let assessment = BatchWitnessAssessment {
            batch_id: batch.batch_id.clone(),
            world: batch.world,
            body_digest,
            cutoff,
            observed_release_at,
            effective_cutoff_lower,
            accepted: None,
            accepted_source: None,
            receipt_id: None,
            anchor_ref: None,
            eligibility: BatchEligibility::Descriptive {
                reason: DescriptiveReason::MissingWitness,
                refusal_code: refusal.code(),
                exit_code: refusal.exit_code(),
                fix: refusal.fix(),
            },
            verification_refusal: Some(refusal.clone()),
        };
        sink.emit(WitnessTraceEvent {
            event: "assess_batch",
            batch_id: Some(assessment.batch_id.clone()),
            world: Some(assessment.world),
            receipt_id: None,
            anchor_ref: None,
            accepted_lo_us: None,
            accepted_hi_us: None,
            cutoff_lower_us: assessment.effective_cutoff_lower.map(DcInstant::as_micros),
            eligible: Some(false),
            refusal_code: Some(refusal.code()),
            exit_code: Some(refusal.exit_code()),
            detail: refusal.fix(),
        });
        return Ok(assessment);
    };

    let verified = match verify_witness_receipt(
        r,
        body_digest,
        expected_anchor,
        verifier_key,
        allow_sim_witness,
        sink,
    ) {
        Ok(v) => v,
        Err(refusal) => {
            let assessment = BatchWitnessAssessment {
                batch_id: batch.batch_id.clone(),
                world: batch.world,
                body_digest,
                cutoff,
                observed_release_at,
                effective_cutoff_lower,
                accepted: None,
                accepted_source: None,
                receipt_id: None,
                anchor_ref: None,
                eligibility: BatchEligibility::Descriptive {
                    reason: DescriptiveReason::WitnessInvalid,
                    refusal_code: refusal.code(),
                    exit_code: refusal.exit_code(),
                    fix: refusal.fix(),
                },
                verification_refusal: Some(refusal.clone()),
            };
            sink.emit(WitnessTraceEvent {
                event: "assess_batch",
                batch_id: Some(assessment.batch_id.clone()),
                world: Some(assessment.world),
                receipt_id: None,
                anchor_ref: None,
                accepted_lo_us: None,
                accepted_hi_us: None,
                cutoff_lower_us: assessment.effective_cutoff_lower.map(DcInstant::as_micros),
                eligible: Some(false),
                refusal_code: Some(refusal.code()),
                exit_code: Some(refusal.exit_code()),
                detail: refusal.fix(),
            });
            return Ok(assessment);
        }
    };

    let Some(eff_cutoff) = effective_cutoff_lower else {
        let refusal = WitnessRefusal::UnwitnessedForGate {
            detail: format!("batch '{}' missing cutoff lower bound", batch.batch_id),
        };
        let assessment = BatchWitnessAssessment {
            batch_id: batch.batch_id.clone(),
            world: batch.world,
            body_digest,
            cutoff,
            observed_release_at,
            effective_cutoff_lower: None,
            accepted: Some(verified.accepted),
            accepted_source: Some(verified.accepted_source),
            receipt_id: Some(verified.receipt_id),
            anchor_ref: Some(verified.anchor_ref),
            eligibility: BatchEligibility::Descriptive {
                reason: DescriptiveReason::MissingCutoffBound,
                refusal_code: refusal.code(),
                exit_code: refusal.exit_code(),
                fix: refusal.fix(),
            },
            verification_refusal: Some(refusal.clone()),
        };
        sink.emit(WitnessTraceEvent {
            event: "assess_batch",
            batch_id: Some(assessment.batch_id.clone()),
            world: Some(assessment.world),
            receipt_id: assessment.receipt_id,
            anchor_ref: assessment.anchor_ref,
            accepted_lo_us: Some(verified.accepted.lo().as_micros()),
            accepted_hi_us: Some(verified.accepted.hi().as_micros()),
            cutoff_lower_us: None,
            eligible: Some(false),
            refusal_code: Some(refusal.code()),
            exit_code: Some(refusal.exit_code()),
            detail: refusal.fix(),
        });
        return Ok(assessment);
    };

    if is_witness_strictly_before_cutoff(Some(verified.accepted), Some(eff_cutoff)) {
        let assessment = BatchWitnessAssessment {
            batch_id: batch.batch_id.clone(),
            world: batch.world,
            body_digest,
            cutoff,
            observed_release_at,
            effective_cutoff_lower: Some(eff_cutoff),
            accepted: Some(verified.accepted),
            accepted_source: Some(verified.accepted_source),
            receipt_id: Some(verified.receipt_id),
            anchor_ref: Some(verified.anchor_ref),
            eligibility: BatchEligibility::Eligible {
                receipt_id: verified.receipt_id,
                accepted: verified.accepted,
                effective_cutoff_lower: eff_cutoff,
                is_sim_witness: verified.is_sim_witness,
            },
            verification_refusal: None,
        };
        sink.emit(WitnessTraceEvent {
            event: "assess_batch",
            batch_id: Some(assessment.batch_id.clone()),
            world: Some(assessment.world),
            receipt_id: assessment.receipt_id,
            anchor_ref: assessment.anchor_ref,
            accepted_lo_us: Some(verified.accepted.lo().as_micros()),
            accepted_hi_us: Some(verified.accepted.hi().as_micros()),
            cutoff_lower_us: Some(eff_cutoff.as_micros()),
            eligible: Some(true),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "eligible: accepted_hi_us={} < cutoff_lower_us={} (sim_witness={})",
                verified.accepted.hi().as_micros(),
                eff_cutoff.as_micros(),
                verified.is_sim_witness,
            ),
        });
        return Ok(assessment);
    }

    // Ineligible non-Sim batch: classify exact descriptive reason (225 UnwitnessedForGate).
    let declared_cutoff = cutoff.declared_lower_bound();
    let reason = if let (Some(decl), Some(rel)) = (declared_cutoff, observed_release_at)
        && rel < decl
        && *verified.accepted.hi() < decl
    {
        DescriptiveReason::EarlyRelease
    } else if *verified.accepted.lo() >= eff_cutoff {
        DescriptiveReason::DelayedPull
    } else if *verified.accepted.hi() == eff_cutoff {
        DescriptiveReason::BoundaryEqual
    } else {
        DescriptiveReason::OverlappingInterval
    };

    let refusal = WitnessRefusal::UnwitnessedForGate {
        detail: format!(
            "batch '{}' ineligible ({}): accepted=[{}, {}], effective_cutoff_lower={}",
            batch.batch_id,
            reason.as_str(),
            verified.accepted.lo().as_micros(),
            verified.accepted.hi().as_micros(),
            eff_cutoff.as_micros(),
        ),
    };
    let assessment = BatchWitnessAssessment {
        batch_id: batch.batch_id.clone(),
        world: batch.world,
        body_digest,
        cutoff,
        observed_release_at,
        effective_cutoff_lower: Some(eff_cutoff),
        accepted: Some(verified.accepted),
        accepted_source: Some(verified.accepted_source),
        receipt_id: Some(verified.receipt_id),
        anchor_ref: Some(verified.anchor_ref),
        eligibility: BatchEligibility::Descriptive {
            reason,
            refusal_code: refusal.code(),
            exit_code: refusal.exit_code(),
            fix: refusal.fix(),
        },
        verification_refusal: Some(refusal.clone()),
    };
    sink.emit(WitnessTraceEvent {
        event: "assess_batch",
        batch_id: Some(assessment.batch_id.clone()),
        world: Some(assessment.world),
        receipt_id: assessment.receipt_id,
        anchor_ref: assessment.anchor_ref,
        accepted_lo_us: Some(verified.accepted.lo().as_micros()),
        accepted_hi_us: Some(verified.accepted.hi().as_micros()),
        cutoff_lower_us: Some(eff_cutoff.as_micros()),
        eligible: Some(false),
        refusal_code: Some(refusal.code()),
        exit_code: Some(refusal.exit_code()),
        detail: refusal.fix(),
    });
    Ok(assessment)
}

/// Summary of a `GATE-ANCHOR-01` audit over a set of [`BatchWitnessAssessment`] records.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateAnchor01Outcome {
    pub passed: bool,
    pub total_batches: usize,
    pub non_sim_batches: usize,
    pub eligible_batches: usize,
    pub descriptive_225_batches: usize,
    pub invalid_239_batches: usize,
    pub sim_only_batches: usize,
    pub violations: Vec<String>,
}

/// Evaluate `GATE-ANCHOR-01` (plan §12.6):
///
/// 100% of non-Sim registration batches either carry a verified independent witness whose
/// accepted upper bound strictly precedes the effective cutoff lower bound, or are recorded
/// descriptive (`225` / `239`). **One** eligible record without that strict order fails the gate.
#[must_use]
pub fn evaluate_gate_anchor_01(assessments: &[BatchWitnessAssessment]) -> GateAnchor01Outcome {
    let mut non_sim_batches = 0usize;
    let mut eligible_batches = 0usize;
    let mut descriptive_225_batches = 0usize;
    let mut invalid_239_batches = 0usize;
    let mut sim_only_batches = 0usize;
    let mut violations = Vec::new();

    for a in assessments {
        match a.world {
            WorldKind::Real => {
                violations.push(format!(
                    "batch '{}' targets Real world (325 violation)",
                    a.batch_id
                ));
                continue;
            }
            WorldKind::Sim => {
                sim_only_batches += 1;
                if a.eligibility.is_eligible() {
                    violations.push(format!(
                        "Sim batch '{}' must be labeled SimOnly, never non-Sim Eligible",
                        a.batch_id
                    ));
                }
                continue;
            }
            WorldKind::Shadow | WorldKind::Replay => {
                non_sim_batches += 1;
            }
        }

        match &a.eligibility {
            BatchEligibility::Eligible {
                accepted,
                effective_cutoff_lower,
                ..
            } => {
                eligible_batches += 1;
                let source_ok = a
                    .accepted_source
                    .is_some_and(AcceptedTimeSource::is_independent_of_host);
                let order_ok = is_witness_strictly_before_cutoff(
                    Some(*accepted),
                    Some(*effective_cutoff_lower),
                );
                let cutoff_matches = a.effective_cutoff_lower == Some(*effective_cutoff_lower);
                if !source_ok || !order_ok || !cutoff_matches || a.verification_refusal.is_some() {
                    violations.push(format!(
                        "GATE-ANCHOR-01 violation: non-Sim batch '{}' marked Eligible without valid strict pre-cutoff independent witness",
                        a.batch_id
                    ));
                }
            }
            BatchEligibility::Descriptive { refusal_code, .. } => {
                if *refusal_code == 239 {
                    invalid_239_batches += 1;
                } else if *refusal_code == 225 {
                    descriptive_225_batches += 1;
                } else {
                    violations.push(format!(
                        "non-Sim descriptive batch '{}' carried unexpected refusal code {refusal_code}",
                        a.batch_id
                    ));
                }
            }
            BatchEligibility::SimOnly { .. } => {
                violations.push(format!(
                    "non-Sim batch '{}' cannot carry SimOnly eligibility",
                    a.batch_id
                ));
            }
        }
    }

    GateAnchor01Outcome {
        passed: violations.is_empty(),
        total_batches: assessments.len(),
        non_sim_batches,
        eligible_batches,
        descriptive_225_batches,
        invalid_239_batches,
        sim_only_batches,
        violations,
    }
}

// ============================================================================
// Sans-I/O Anchor Doctor Precondition Checker (Threat T9)
// ============================================================================

/// Observed environment and filesystem permissions for `fdcare doctor --component anchor`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AnchorDoctorSnapshot {
    pub remote_url: String,
    pub agent_account: String,
    pub remote_is_local_path: bool,
    pub agent_can_write_remote_path: bool,
    pub url_contains_embedded_credentials: bool,
    pub credential_env_vars_present: Vec<String>,
    pub ssh_agent_or_key_accessible: bool,
    pub git_credential_helper_writable: bool,
}

/// Verified report emitted when the agent account has zero write paths to the anchor remote.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AnchorDoctorReport {
    pub component: &'static str,
    pub remote_url: String,
    pub agent_account: String,
    pub checks_passed: u32,
    pub writable_paths_found: u32,
    pub credentials_found: u32,
}

/// Detect embedded credentials in a git remote URL (e.g., `https://token@host/repo.git`
/// or `https://user:pass@host/repo.git`).
///
/// Allows standard `git@host:org/repo.git` SSH remotes only as transport usernames, while
/// flagging `http(s)://user@`, `http(s)://user:pass@`, `ssh://user:pass@`, or any URL
/// containing `:password@` in the authority segment.
#[must_use]
pub fn url_has_embedded_credentials(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(scheme_pos) = trimmed.find("://") else {
        return false;
    };
    let scheme = &trimmed[..scheme_pos];
    let after_scheme = &trimmed[scheme_pos + 3..];
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(after_scheme);
    let Some(at_pos) = authority.rfind('@') else {
        return false;
    };
    let userinfo = &authority[..at_pos];
    if userinfo.is_empty() {
        return false;
    }
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        // Any userinfo in an HTTP(S) git remote URL embeds a token or username/password.
        return true;
    }
    // For ssh:// or git:// URLs, any password segment `user:pass@` is an embedded secret.
    userinfo.contains(':')
}

/// Enforce the T9 precondition checked by `fdcare doctor --component anchor`:
/// the agent account must hold **zero** write permissions and **zero** push credentials to
/// the anchor remote. Any write capability refuses with `239 WitnessInvalid` (exit `8`).
pub fn check_anchor_doctor_precondition(
    snapshot: &AnchorDoctorSnapshot,
) -> Result<AnchorDoctorReport, WitnessRefusal> {
    if snapshot.remote_url.trim().is_empty() {
        return Err(WitnessRefusal::AgentWritableRemote {
            remote_url: snapshot.remote_url.clone(),
            detail: "anchor remote URL is empty".to_owned(),
        });
    }
    let mut failures = Vec::new();
    if snapshot.agent_can_write_remote_path {
        failures.push("agent account has filesystem write permission to local anchor remote path");
    }
    if snapshot.url_contains_embedded_credentials
        || url_has_embedded_credentials(&snapshot.remote_url)
    {
        failures.push("anchor remote URL contains embedded credentials");
    }
    if !snapshot.credential_env_vars_present.is_empty() {
        failures.push("anchor push/git credential environment variable(s) present in agent env");
    }
    if snapshot.ssh_agent_or_key_accessible {
        failures.push("SSH agent socket or writable push key accessible from agent account");
    }
    if snapshot.git_credential_helper_writable {
        failures.push("git credential store or netrc accessible from agent account");
    }

    if !failures.is_empty() {
        let env_detail = if snapshot.credential_env_vars_present.is_empty() {
            String::new()
        } else {
            format!(" [env: {}]", snapshot.credential_env_vars_present.join(","))
        };
        return Err(WitnessRefusal::AgentWritableRemote {
            remote_url: snapshot.remote_url.clone(),
            detail: format!("{}{env_detail}", failures.join("; ")),
        });
    }

    Ok(AnchorDoctorReport {
        component: "anchor",
        remote_url: snapshot.remote_url.clone(),
        agent_account: snapshot.agent_account.clone(),
        checks_passed: 5,
        writable_paths_found: 0,
        credentials_found: 0,
    })
}

// ============================================================================
// Private Helpers (Canonical Codecs, Validation, Constant-Time Compare)
// ============================================================================

fn validate_safe_ascii(s: &str, field: &str, max_len: usize) -> Result<(), WitnessRefusal> {
    if s.trim().is_empty() || s.len() > max_len {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!("{field} length {} outside 1..={max_len}", s.len()),
        });
    }
    if s.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!("{field} contains disallowed ASCII control byte"),
        });
    }
    Ok(())
}

fn validate_git_oid(oid: &str) -> Result<(), WitnessRefusal> {
    let valid_len = oid.len() == 40 || oid.len() == 64;
    let valid_hex = oid
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !valid_len || !valid_hex {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!(
                "invalid git commit_oid '{oid}' (expected 40 or 64 lowercase hex chars)"
            ),
        });
    }
    Ok(())
}

fn validate_git_anchor_fields(
    remote_url: &str,
    ref_name: &str,
    commit_oid: &str,
    prior_remote_accepted: DcInstant,
    remote_received_at: DcInstant,
    attestation_key_id: &str,
) -> Result<(), WitnessRefusal> {
    validate_safe_ascii(remote_url, "remote_url", MAX_REMOTE_URL_LEN)?;
    if url_has_embedded_credentials(remote_url) {
        return Err(WitnessRefusal::AgentWritableRemote {
            remote_url: remote_url.to_owned(),
            detail: "git anchor token remote_url must never carry embedded credentials".to_owned(),
        });
    }
    validate_safe_ascii(ref_name, "ref_name", MAX_REF_NAME_LEN)?;
    validate_git_oid(commit_oid)?;
    validate_safe_ascii(attestation_key_id, "attestation_key_id", MAX_KEY_ID_LEN)?;
    if prior_remote_accepted > remote_received_at {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!(
                "inverted witness accepted interval: prior={} > received={}",
                prior_remote_accepted.as_micros(),
                remote_received_at.as_micros()
            ),
        });
    }
    Ok(())
}

fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn encode_u16(v: u16, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_u32(v: u32, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_i64(v: i64, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn encode_str(s: &str, out: &mut Vec<u8>) -> Result<(), WitnessRefusal> {
    let len = u32::try_from(s.len()).map_err(|_| WitnessRefusal::WitnessInvalid {
        detail: "string byte length exceeds u32::MAX".to_owned(),
    })?;
    encode_u32(len, out);
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn encode_opt_instant(opt: Option<DcInstant>, out: &mut Vec<u8>) {
    match opt {
        Some(ts) => {
            out.push(1);
            encode_i64(ts.as_micros(), out);
        }
        None => {
            out.push(0);
            encode_i64(0, out);
        }
    }
}

fn decode_u8(input: &[u8]) -> Result<(u8, &[u8]), WitnessRefusal> {
    let (&first, rest) = input
        .split_first()
        .ok_or_else(|| WitnessRefusal::WitnessInvalid {
            detail: "unexpected EOF decoding u8".to_owned(),
        })?;
    Ok((first, rest))
}

fn decode_u16(input: &[u8]) -> Result<(u16, &[u8]), WitnessRefusal> {
    if input.len() < 2 {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "unexpected EOF decoding u16".to_owned(),
        });
    }
    let (head, rest) = input.split_at(2);
    Ok((u16::from_le_bytes([head[0], head[1]]), rest))
}

fn decode_u32(input: &[u8]) -> Result<(u32, &[u8]), WitnessRefusal> {
    if input.len() < 4 {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "unexpected EOF decoding u32".to_owned(),
        });
    }
    let (head, rest) = input.split_at(4);
    Ok((
        u32::from_le_bytes([head[0], head[1], head[2], head[3]]),
        rest,
    ))
}

fn decode_i64(input: &[u8]) -> Result<(i64, &[u8]), WitnessRefusal> {
    if input.len() < 8 {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "unexpected EOF decoding i64".to_owned(),
        });
    }
    let (head, rest) = input.split_at(8);
    Ok((
        i64::from_le_bytes([
            head[0], head[1], head[2], head[3], head[4], head[5], head[6], head[7],
        ]),
        rest,
    ))
}

fn decode_digest32(input: &[u8]) -> Result<(Digest32, &[u8]), WitnessRefusal> {
    if input.len() < 32 {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "unexpected EOF decoding Digest32".to_owned(),
        });
    }
    let (head, rest) = input.split_at(32);
    let mut arr = [0u8; 32];
    arr.copy_from_slice(head);
    Ok((Digest32::from_bytes(arr), rest))
}

fn decode_str(input: &[u8], max_len: usize) -> Result<(String, &[u8]), WitnessRefusal> {
    let (len_u32, rest) = decode_u32(input)?;
    let len = usize::try_from(len_u32).unwrap_or(usize::MAX);
    if len > max_len {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: format!("string length {len} exceeds ceiling {max_len}"),
        });
    }
    if rest.len() < len {
        return Err(WitnessRefusal::WitnessInvalid {
            detail: "unexpected EOF decoding UTF-8 string".to_owned(),
        });
    }
    let (raw, rest) = rest.split_at(len);
    let s = std::str::from_utf8(raw).map_err(|e| WitnessRefusal::WitnessInvalid {
        detail: format!("invalid UTF-8 in witness payload: {e}"),
    })?;
    Ok((s.to_owned(), rest))
}

fn decode_opt_instant(input: &[u8]) -> Result<(Option<DcInstant>, &[u8]), WitnessRefusal> {
    let (flag, rest) = decode_u8(input)?;
    let (raw_us, rest) = decode_i64(rest)?;
    match flag {
        0 => {
            if raw_us != 0 {
                return Err(WitnessRefusal::WitnessInvalid {
                    detail: "non-zero payload for None optional DcInstant".to_owned(),
                });
            }
            Ok((None, rest))
        }
        1 => Ok((Some(DcInstant::from_micros(raw_us)), rest)),
        other => Err(WitnessRefusal::WitnessInvalid {
            detail: format!("invalid optional DcInstant flag {other}"),
        }),
    }
}

const fn world_tag(world: WorldKind) -> u8 {
    match world {
        WorldKind::Sim => 1,
        WorldKind::Replay => 2,
        WorldKind::Shadow => 3,
        WorldKind::Real => 4,
    }
}

const fn world_label(world: WorldKind) -> &'static str {
    match world {
        WorldKind::Sim => "Sim",
        WorldKind::Replay => "Replay",
        WorldKind::Shadow => "Shadow",
        WorldKind::Real => "Real",
    }
}

fn opt_str_json(opt: Option<&str>) -> String {
    match opt {
        Some(s) => format!("\"{}\"", escape_json_str(s)),
        None => "null".to_owned(),
    }
}

fn opt_i64_json(opt: Option<i64>) -> String {
    match opt {
        Some(v) => v.to_string(),
        None => "null".to_owned(),
    }
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

// ============================================================================
// Unit & Property Tests (`unit:fdcare-ledger::witness`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::MetadataContract;
    use crate::ledger::{
        AppendRequest, InMemoryFaultStore, LedgerWriter, NoopTraceSink, RecordKind, RecordTime,
        RegistrationPayload,
    };
    use fdcare_core::lift::philox::philox4x32_10;

    fn t(us: i64) -> DcInstant {
        DcInstant::from_micros(us)
    }

    fn sim_record_time(us: i64) -> RecordTime {
        RecordTime::new(us, "sim_virtual_clock", 0).expect("valid RecordTime")
    }

    fn test_key() -> WitnessVerifierKey {
        WitnessVerifierKey::derive_deterministic_for_sim(
            "witness-key-m0-test",
            b"bd-032-unit-seed-v1",
        )
    }

    /// Build a real BD-031 ledger store with a cross-cell dependency (`CELL-TAPE` -> `CELL-FCST`),
    /// returning `(store, reader, real_anchor_from_snapshot_anchor, batch_commitment)`.
    fn build_real_ledger_and_batch(
        world: WorldKind,
        batch_id: &str,
    ) -> (
        InMemoryFaultStore,
        LedgerReader,
        Anchor,
        RegistrationBatchCommitment,
    ) {
        let mut store = InMemoryFaultStore::new(b"bd-032-unit-ledger-seed-v1");
        let mut ledger_sink = NoopTraceSink;

        // Commit a real tape entry in CELL-TAPE (seq 0).
        let mut tape_writer =
            LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut ledger_sink)
                .expect("open CELL-TAPE writer");
        let tape_rec = tape_writer
            .append(
                &mut store,
                AppendRequest {
                    world,
                    kind: RecordKind::TapeEntry,
                    body_bytes: b"wonder-2026-01-vintage-manifest-digest".to_vec(),
                    deps: Vec::new(),
                    recorded: sim_record_time(1_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                &mut ledger_sink,
            )
            .expect("append CELL-TAPE seq 0");
        assert_eq!(tape_rec.record.seq, 0);
        tape_writer.close(&mut store).expect("close CELL-TAPE");

        // Snapshot real anchor over CELL-TAPE for the registration payload.
        let reader = LedgerReader::new(world);
        let tape_anchor = reader
            .snapshot_anchor(&mut store, &[CellId::Tape], &mut ledger_sink)
            .expect("snapshot CELL-TAPE anchor");
        let info_anchor_ref = tape_anchor.to_anchor_ref().expect("tape anchor ref");

        // Commit a real registration record in CELL-FCST (seq 0) depending on (CELL-TAPE, 0).
        let mut fcst_writer =
            LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut ledger_sink)
                .expect("open CELL-FCST writer");
        let reg_payload = RegistrationPayload {
            forecast_id: format!("F-{batch_id}"),
            question_id: format!("Q-{batch_id}"),
            author_principal: "model:demand-ensemble:v1".to_owned(),
            registered_at_us: 2_000_000,
            availability_cutoff_lo_us: 5_000_000,
            prediction_digest: Digest32::blake3(b"dist-quantiles-v1"),
            amends_forecast_id: None,
        };
        let fcst_rec = fcst_writer
            .append(
                &mut store,
                AppendRequest {
                    world,
                    kind: RecordKind::Registration,
                    body_bytes: reg_payload.to_canonical_bytes().expect("reg bytes"),
                    deps: vec![(CellId::Tape, 0)],
                    recorded: sim_record_time(2_000_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(0),
                },
                &mut ledger_sink,
            )
            .expect("append CELL-FCST seq 0");
        assert_eq!(fcst_rec.record.seq, 0);
        fcst_writer.close(&mut store).expect("close CELL-FCST");

        // Snapshot the real dependency-closed anchor over BOTH cells using BD-031's snapshot_anchor!
        let real_anchor = reader
            .snapshot_anchor(
                &mut store,
                &[CellId::Forecast, CellId::Tape],
                &mut ledger_sink,
            )
            .expect("snapshot real BD-031 anchor");

        let batch = RegistrationBatchCommitment {
            batch_id: batch_id.to_owned(),
            world,
            slot_digest: Digest32::blake3(b"slot-tx-mortality-2026-m0"),
            baseline_digest: Digest32::blake3(b"baseline-seasonal-naive-v1"),
            info_anchor_ref,
            distribution_digest: Digest32::blake3(b"dist-quantiles-v1"),
            resolver_digest: Digest32::blake3(b"resolver-wonder-v1"),
        };

        (store, reader, real_anchor, batch)
    }

    #[allow(clippy::too_many_arguments)]
    fn mint_receipt(
        batch: &RegistrationBatchCommitment,
        anchor: &Anchor,
        key: &WitnessVerifierKey,
        prior_us: i64,
        received_us: i64,
        source: AcceptedTimeSource,
        author_us: Option<i64>,
        committer_us: Option<i64>,
    ) -> WitnessReceipt {
        let body = batch.body_digest().expect("batch body digest");
        let canonical = canonicalize_anchor(anchor).expect("canonical anchor");
        let anchor_ref = canonical.to_anchor_ref().expect("anchor ref");
        let token = GitAnchorToken::mint_attested(
            key,
            GitAnchorMintInput {
                remote_url: "https://anchors.example.invalid/franken-deathcare/anchors.git"
                    .to_owned(),
                ref_name: "refs/heads/anchors".to_owned(),
                commit_oid: "0123456789abcdef0123456789abcdef01234567".to_owned(),
                batch_body: body,
                anchor_ref,
                prior_remote_accepted: t(prior_us),
                remote_received_at: t(received_us),
                accepted_source: source,
                commit_author_time: author_us.map(t),
                commit_committer_time: committer_us.map(t),
            },
        )
        .expect("mint attested token");
        WitnessReceipt::from_git_anchor_token(body, canonical, &token)
            .expect("build WitnessReceipt")
    }

    #[test]
    fn eligibility_order_table_covers_strict_equal_overlap_after_missing_early_release_and_delayed_pull()
     {
        let key = test_key();
        let (_store, _reader, anchor, batch) =
            build_real_ledger_and_batch(WorldKind::Shadow, "batch-order-table");
        let mut sink = VecWitnessTraceSink::default();

        // Cutoff lower bound = 5_000_000 us.
        let cutoff = CutoffSpec::Strict {
            valid_start: t(5_000_000),
        };

        // 1. upper < lower (4_999_999 < 5_000_000) -> ELIGIBLE.
        let r_early = mint_receipt(
            &batch,
            &anchor,
            &key,
            4_000_000,
            4_999_999,
            AcceptedTimeSource::RemoteReceiveEvent,
            Some(9_999_999), // Host commit date AFTER cutoff is ignored!
            Some(9_999_999),
        );
        let a_early = assess_batch_eligibility(
            &batch,
            cutoff,
            None,
            Some(&r_early),
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(a_early.eligibility.is_eligible());

        // 2. upper == lower (5_000_000 == 5_000_000) -> INELIGIBLE (Descriptive 225, BoundaryEqual).
        let r_eq = mint_receipt(
            &batch,
            &anchor,
            &key,
            4_000_000,
            5_000_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            Some(1_000_000), // Backdated author date cannot rescue!
            Some(1_000_000),
        );
        let a_eq = assess_batch_eligibility(
            &batch,
            cutoff,
            None,
            Some(&r_eq),
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(!a_eq.eligibility.is_eligible());
        assert_eq!(a_eq.eligibility.refusal_code(), Some(225));
        assert!(matches!(
            a_eq.eligibility,
            BatchEligibility::Descriptive {
                reason: DescriptiveReason::BoundaryEqual,
                ..
            }
        ));

        // 3. overlapping interval [4_500_000, 5_500_000] straddles 5_000_000 -> INELIGIBLE (225).
        let r_overlap = mint_receipt(
            &batch,
            &anchor,
            &key,
            4_500_000,
            5_500_000,
            AcceptedTimeSource::SignedPushCert,
            Some(1_000_000),
            Some(1_000_000),
        );
        let a_overlap = assess_batch_eligibility(
            &batch,
            cutoff,
            None,
            Some(&r_overlap),
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(!a_overlap.eligibility.is_eligible());
        assert_eq!(a_overlap.eligibility.refusal_code(), Some(225));
        assert!(matches!(
            a_overlap.eligibility,
            BatchEligibility::Descriptive {
                reason: DescriptiveReason::OverlappingInterval,
                ..
            }
        ));

        // 4. delayed-pull [5_000_001, 6_000_000] -> INELIGIBLE (225, DelayedPull).
        let r_late = mint_receipt(
            &batch,
            &anchor,
            &key,
            5_000_001,
            6_000_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            Some(1_000_000),
            Some(1_000_000),
        );
        let a_late = assess_batch_eligibility(
            &batch,
            cutoff,
            None,
            Some(&r_late),
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(!a_late.eligibility.is_eligible());
        assert_eq!(a_late.eligibility.refusal_code(), Some(225));
        assert!(matches!(
            a_late.eligibility,
            BatchEligibility::Descriptive {
                reason: DescriptiveReason::DelayedPull,
                ..
            }
        ));

        // 5. early-release: scheduled cutoff 5_000_000, witness [3_000_000, 4_500_000],
        //    but release was published early at 4_200_000 -> INELIGIBLE (225, EarlyRelease).
        let r_early_rel = mint_receipt(
            &batch,
            &anchor,
            &key,
            3_000_000,
            4_500_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            None,
            None,
        );
        let a_early_rel = assess_batch_eligibility(
            &batch,
            cutoff,
            Some(t(4_200_000)),
            Some(&r_early_rel),
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(!a_early_rel.eligibility.is_eligible());
        assert_eq!(a_early_rel.eligibility.refusal_code(), Some(225));
        assert!(matches!(
            a_early_rel.eligibility,
            BatchEligibility::Descriptive {
                reason: DescriptiveReason::EarlyRelease,
                ..
            }
        ));

        // 6. missing witness (anchoring lost) -> INELIGIBLE (225, MissingWitness).
        let a_missing_w = assess_batch_eligibility(
            &batch,
            cutoff,
            None,
            None,
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(!a_missing_w.eligibility.is_eligible());
        assert_eq!(a_missing_w.eligibility.refusal_code(), Some(225));
        assert!(matches!(
            a_missing_w.eligibility,
            BatchEligibility::Descriptive {
                reason: DescriptiveReason::MissingWitness,
                ..
            }
        ));

        // 7. missing cutoff bound (Availability { lower_bound: None }) -> INELIGIBLE (225).
        let a_missing_c = assess_batch_eligibility(
            &batch,
            CutoffSpec::Availability { lower_bound: None },
            None,
            Some(&r_early),
            Some(&anchor),
            &key,
            false,
            &mut sink,
        )
        .expect("assess");
        assert!(!a_missing_c.eligibility.is_eligible());
        assert_eq!(a_missing_c.eligibility.refusal_code(), Some(225));
        assert!(matches!(
            a_missing_c.eligibility,
            BatchEligibility::Descriptive {
                reason: DescriptiveReason::MissingCutoffBound,
                ..
            }
        ));

        // GATE-ANCHOR-01 passes over this batch set (1 eligible + 6 descriptive 225).
        let gate = evaluate_gate_anchor_01(&[
            a_early.clone(),
            a_eq,
            a_overlap,
            a_late,
            a_early_rel,
            a_missing_w,
            a_missing_c,
        ]);
        assert!(gate.passed, "unexpected violations: {:?}", gate.violations);
        assert_eq!(gate.eligible_batches, 1);
        assert_eq!(gate.descriptive_225_batches, 6);

        // Planted GATE-ANCHOR-01 failure: ONE late record falsely marked Eligible MUST fail the gate!
        let mut forged_late = a_early;
        forged_late.eligibility = BatchEligibility::Eligible {
            receipt_id: forged_late.receipt_id.expect("id"),
            accepted: Interval::new(t(4_000_000), t(5_000_000)).expect("interval"),
            effective_cutoff_lower: t(5_000_000),
            is_sim_witness: false,
        };
        let bad_gate = evaluate_gate_anchor_01(&[forged_late]);
        assert!(!bad_gate.passed);
        assert_eq!(bad_gate.violations.len(), 1);
    }

    #[test]
    fn host_date_only_receipt_is_refused_and_commit_dates_never_override_remote_receipt_time() {
        let key = test_key();
        let (_store, _reader, anchor, batch) =
            build_real_ledger_and_batch(WorldKind::Shadow, "batch-host-date");
        let body = batch.body_digest().expect("body");
        let anchor_ref = canonicalize_anchor(&anchor)
            .expect("canonical")
            .to_anchor_ref()
            .expect("anchor_ref");

        // Attempting to mint a normal attested token with HostCommitDateOnly refuses 239.
        let mint_err = GitAnchorToken::mint_attested(
            &key,
            GitAnchorMintInput {
                remote_url: "https://anchors.example.invalid/anchors.git".to_owned(),
                ref_name: "refs/heads/anchors".to_owned(),
                commit_oid: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
                batch_body: body,
                anchor_ref,
                prior_remote_accepted: t(1_000_000),
                remote_received_at: t(2_000_000),
                accepted_source: AcceptedTimeSource::HostCommitDateOnly,
                commit_author_time: Some(t(1_000_000)),
                commit_committer_time: Some(t(1_000_000)),
            },
        )
        .expect_err("HostCommitDateOnly must be refused on mint");
        assert_eq!(mint_err.code(), 239);
        assert_eq!(mint_err.exit_code(), 8);

        // Even a MAC-signed HostCommitDateOnly fixture token is refused on verification (239)
        // and leaves the batch descriptive / ineligible!
        let bad_tok = GitAnchorToken::build_host_date_only_fixture(
            &key,
            GitAnchorMintInput {
                remote_url: "https://anchors.example.invalid/anchors.git".to_owned(),
                ref_name: "refs/heads/anchors".to_owned(),
                commit_oid: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_owned(),
                batch_body: body,
                anchor_ref,
                prior_remote_accepted: t(1_000_000),
                remote_received_at: t(2_000_000),
                accepted_source: AcceptedTimeSource::HostCommitDateOnly,
                commit_author_time: Some(t(500_000)),
                commit_committer_time: Some(t(500_000)),
            },
        )
        .expect("fixture build");
        let receipt =
            WitnessReceipt::from_git_anchor_token(body, anchor.clone(), &bad_tok).expect("receipt");
        let mut sink = VecWitnessTraceSink::default();
        let ver_err = verify_witness_receipt(&receipt, body, Some(&anchor), &key, true, &mut sink)
            .expect_err("HostCommitDateOnly must fail verify_witness_receipt");
        assert_eq!(ver_err.code(), 239);
        assert_eq!(ver_err.exit_code(), 8);

        let assessed = assess_batch_eligibility(
            &batch,
            CutoffSpec::Strict {
                valid_start: t(5_000_000),
            },
            None,
            Some(&receipt),
            Some(&anchor),
            &key,
            true,
            &mut sink,
        )
        .expect("assess");
        assert!(!assessed.eligibility.is_eligible());
        assert_eq!(assessed.eligibility.refusal_code(), Some(239));

        // SimShimReceiveEvent cannot certify a production (allow_sim_witness = false) check.
        let sim_receipt = mint_receipt(
            &batch,
            &anchor,
            &key,
            1_000_000,
            2_000_000,
            AcceptedTimeSource::SimShimReceiveEvent,
            None,
            None,
        );
        let prod_err =
            verify_witness_receipt(&sim_receipt, body, Some(&anchor), &key, false, &mut sink)
                .expect_err("SimShimReceiveEvent must not pass when allow_sim_witness=false");
        assert_eq!(prod_err.code(), 239);
        assert_eq!(prod_err.exit_code(), 8);
    }

    #[test]
    fn token_tamper_at_every_single_byte_and_receipt_field_tamper_refuse_239() {
        let key = test_key();
        let (_store, _reader, anchor, batch) =
            build_real_ledger_and_batch(WorldKind::Shadow, "batch-byte-tamper");
        let body = batch.body_digest().expect("body");
        let receipt = mint_receipt(
            &batch,
            &anchor,
            &key,
            1_000_000,
            2_000_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            Some(1_500_000),
            Some(1_500_000),
        );
        let mut sink = NullWitnessTraceSink;
        assert!(
            verify_witness_receipt(&receipt, body, Some(&anchor), &key, false, &mut sink).is_ok()
        );

        // Flip EVERY single byte of `receipt.token` with two distinct masks (0x01 and 0xFF).
        assert!(
            receipt.token.len() > 150,
            "expected substantial canonical token"
        );
        for idx in 0..receipt.token.len() {
            for mask in [0x01u8, 0xFFu8] {
                let mut mutated = receipt.clone();
                mutated.token[idx] ^= mask;
                let err =
                    verify_witness_receipt(&mutated, body, Some(&anchor), &key, false, &mut sink)
                        .expect_err("single-byte token tamper must refuse 239");
                assert_eq!(
                    err.code(),
                    239,
                    "byte {idx} (mask {mask:#x}) returned {} instead of 239",
                    err.code()
                );
                assert_eq!(err.exit_code(), 8);
            }
        }

        // Tampered receipt body -> 239.
        let mut bad_body = receipt.clone();
        bad_body.body = Digest32::blake3(b"tampered-body");
        let err = verify_witness_receipt(&bad_body, body, Some(&anchor), &key, false, &mut sink)
            .expect_err("tampered body must refuse 239");
        assert_eq!(err.code(), 239);
        assert_eq!(err.exit_code(), 8);

        // Tampered receipt accepted interval -> 239.
        let mut bad_acc = receipt.clone();
        bad_acc.accepted = Interval::new(t(1_000_000), t(1_999_999)).expect("interval");
        let err = verify_witness_receipt(&bad_acc, body, Some(&anchor), &key, false, &mut sink)
            .expect_err("tampered accepted interval must refuse 239");
        assert_eq!(err.code(), 239);
        assert_eq!(err.exit_code(), 8);

        // Tampered receipt witness kind (Rfc3161 unimplemented at M0) -> 239.
        let mut bad_kind = receipt.clone();
        bad_kind.witness = WitnessKind::Rfc3161;
        let err = verify_witness_receipt(&bad_kind, body, Some(&anchor), &key, false, &mut sink)
            .expect_err("Rfc3161 at M0 must refuse 239");
        assert_eq!(err.code(), 239);
        assert_eq!(err.exit_code(), 8);

        // Wrong verifier key -> 239.
        let wrong_key =
            WitnessVerifierKey::derive_deterministic_for_sim("witness-key-m0-test", b"wrong-key");
        let err =
            verify_witness_receipt(&receipt, body, Some(&anchor), &wrong_key, false, &mut sink)
                .expect_err("wrong key must refuse 239");
        assert_eq!(err.code(), 239);
        assert_eq!(err.exit_code(), 8);
    }

    #[test]
    fn fmt_witness_1_canonical_roundtrip_golden_digest_and_n_minus_1_reader() {
        let key = test_key();
        let (_store, _reader, anchor, batch) =
            build_real_ledger_and_batch(WorldKind::Shadow, "batch-golden-v1");
        let receipt = mint_receipt(
            &batch,
            &anchor,
            &key,
            1_700_000_000_000_000,
            1_700_000_001_000_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            Some(1_700_000_000_500_000),
            Some(1_700_000_000_500_000),
        );

        let encoded = receipt.to_canonical_bytes().expect("encode FMT-WITNESS-1");
        assert_eq!(&encoded[..4], b"FDWT");
        assert_eq!(u16::from_le_bytes([encoded[4], encoded[5]]), 1);

        // Round-trip decode and re-encode byte-for-byte identical.
        let decoded = WitnessReceipt::decode_canonical(&encoded).expect("decode FMT-WITNESS-1");
        assert_eq!(decoded, receipt);
        assert_eq!(decoded.to_canonical_bytes().expect("re-encode"), encoded);

        // Golden canonical digest and byte length pinned for regression detection (pure Exact BLAKE3).
        let id = receipt.receipt_id().expect("receipt_id");
        let id2 = decoded.receipt_id().expect("receipt_id 2");
        assert_eq!(id, id2);
        assert_eq!(encoded.len(), 470);
        assert_eq!(
            Digest32::blake3(&encoded).to_hex(),
            "1289fe6557f9ae7abb3f1227e6eb839c47b5ea2c2cd6f7f01281651e4dc31c77",
            "FMT-WITNESS-1 golden digest drifted"
        );

        // N-1 reader accepts version 0 compat bytes and re-encodes to version 1.
        let v0 = receipt.to_v0_compat_bytes().expect("v0 compat");
        assert_eq!(u16::from_le_bytes([v0[4], v0[5]]), 0);
        let decoded_v0 = WitnessReceipt::decode_canonical(&v0).expect("N-1 v0 decode");
        assert_eq!(decoded_v0, receipt);

        // Planted format negatives: future version 2, bad magic, trailing byte, inverted interval.
        let mut future_ver = encoded.clone();
        future_ver[4..6].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(
            WitnessReceipt::decode_canonical(&future_ver)
                .expect_err("version 2 must fail")
                .code(),
            239
        );

        let mut bad_magic = encoded.clone();
        bad_magic[0] = b'X';
        assert_eq!(
            WitnessReceipt::decode_canonical(&bad_magic)
                .expect_err("bad magic must fail")
                .code(),
            239
        );

        let mut trailing = encoded.clone();
        trailing.push(0x00);
        assert_eq!(
            WitnessReceipt::decode_canonical(&trailing)
                .expect_err("trailing byte must fail")
                .code(),
            239
        );

        // Truncated prefix at every cut point fails cleanly with 239 (never panics).
        for cut in [0, 3, 5, 37, 45, encoded.len() - 1] {
            assert_eq!(
                WitnessReceipt::decode_canonical(&encoded[..cut])
                    .expect_err("truncated must fail")
                    .code(),
                239
            );
        }
    }

    #[test]
    fn anchor_dependency_closure_stale_anchor_and_wrong_head_against_real_ledger() {
        let key = test_key();
        let (mut store, reader, real_anchor, batch) =
            build_real_ledger_and_batch(WorldKind::Shadow, "batch-real-head");
        let body = batch.body_digest().expect("body");
        let mut ledger_sink = NoopTraceSink;
        let mut witness_sink = VecWitnessTraceSink::default();

        // 1. Real dependency-closed anchor from BD-031 `snapshot_anchor` passes!
        let receipt = mint_receipt(
            &batch,
            &real_anchor,
            &key,
            3_000_000,
            4_000_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            None,
            None,
        );
        let verified = verify_witness_receipt_against_ledger(
            &reader,
            &mut store,
            &receipt,
            body,
            AnchorFreshness::RequireCurrentHead,
            &[],
            &key,
            false,
            &mut ledger_sink,
            &mut witness_sink,
        )
        .expect("real dependency-closed anchor must pass");
        assert_eq!(
            verified.anchor_ref,
            real_anchor.to_anchor_ref().expect("ref")
        );

        // 2. Unclosed anchor (missing CELL-TAPE dependency of CELL-FCST seq 0) refuses 232!
        let fcst_only = Anchor(
            real_anchor
                .0
                .iter()
                .copied()
                .filter(|(c, _, _)| *c == CellId::Forecast)
                .collect(),
        );
        let err_unclosed =
            verify_anchor_dependency_closure(&reader, &mut store, &fcst_only, &mut ledger_sink)
                .expect_err("missing dependency cell must refuse 232");
        assert_eq!(err_unclosed.code(), 232);
        assert_eq!(err_unclosed.exit_code(), 6);

        // 3. Planted negative — WRONG HEAD: mutated digest at real seq 0 refuses 235!
        let mut wrong_head = real_anchor.clone();
        wrong_head.0[0].2 = Digest32::blake3(b"forged-head-digest");
        let wrong_receipt = mint_receipt(
            &batch,
            &wrong_head,
            &key,
            3_000_000,
            4_000_000,
            AcceptedTimeSource::RemoteReceiveEvent,
            None,
            None,
        );
        let err_wrong_head = verify_witness_receipt_against_ledger(
            &reader,
            &mut store,
            &wrong_receipt,
            body,
            AnchorFreshness::HistoricalPrefixAllowed,
            &[],
            &key,
            false,
            &mut ledger_sink,
            &mut witness_sink,
        )
        .expect_err("wrong head digest must refuse 235");
        assert_eq!(err_wrong_head.code(), 235);
        assert_eq!(err_wrong_head.exit_code(), 8);

        // 4. Planted negative — STALE ANCHOR (HighWaterWitness above anchor) refuses 233!
        let hww = high_water_witness_for_receipt(
            CellId::Tape,
            WitnessedState::SpentAuthority,
            5,
            Digest32::blake3(b"later-hwm"),
            verified.receipt_id,
        );
        let err_hww_stale = verify_witness_receipt_against_ledger(
            &reader,
            &mut store,
            &receipt,
            body,
            AnchorFreshness::HistoricalPrefixAllowed,
            &[hww],
            &key,
            false,
            &mut ledger_sink,
            &mut witness_sink,
        )
        .expect_err("anchor below HighWaterWitness must refuse 233");
        assert_eq!(err_hww_stale.code(), 233);
        assert_eq!(err_hww_stale.exit_code(), 6);

        // 5. Planted negative — STALE ANCHOR (live ledger head advanced past anchored seq) refuses 233!
        let mut tape_writer = LedgerWriter::open(
            &mut store,
            WorldKind::Shadow,
            CellId::Tape,
            1,
            &mut ledger_sink,
        )
        .expect("re-open CELL-TAPE");
        let _ = tape_writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Shadow,
                    kind: RecordKind::TapeEntry,
                    body_bytes: b"wonder-2026-02-vintage-manifest".to_vec(),
                    deps: Vec::new(),
                    recorded: sim_record_time(3_500_000),
                    metadata: MetadataContract::non_personal(),
                    expected_seq: Some(1),
                },
                &mut ledger_sink,
            )
            .expect("append seq 1");
        tape_writer.close(&mut store).expect("close CELL-TAPE");
        let err_live_stale = verify_witness_receipt_against_ledger(
            &reader,
            &mut store,
            &receipt,
            body,
            AnchorFreshness::RequireCurrentHead,
            &[],
            &key,
            false,
            &mut ledger_sink,
            &mut witness_sink,
        )
        .expect_err("anchor behind live head must refuse 233");
        assert_eq!(err_live_stale.code(), 233);
        assert_eq!(err_live_stale.exit_code(), 6);

        // HistoricalPrefixAllowed still permits reading the verified historical prefix when no HWW supersedes it.
        assert!(
            verify_witness_receipt_against_ledger(
                &reader,
                &mut store,
                &receipt,
                body,
                AnchorFreshness::HistoricalPrefixAllowed,
                &[],
                &key,
                false,
                &mut ledger_sink,
                &mut witness_sink,
            )
            .is_ok()
        );
    }

    #[test]
    fn sim_world_needs_no_witness_and_is_labeled_sim_while_real_world_refuses_325() {
        let key = test_key();
        let (_store, _reader, anchor, sim_batch) =
            build_real_ledger_and_batch(WorldKind::Sim, "batch-sim-only");
        let mut sink = VecWitnessTraceSink::default();

        let assessed = assess_batch_eligibility(
            &sim_batch,
            CutoffSpec::Strict {
                valid_start: t(5_000_000),
            },
            None,
            None,
            Some(&anchor),
            &key,
            true,
            &mut sink,
        )
        .expect("Sim batch without witness succeeds");
        assert!(matches!(
            assessed.eligibility,
            BatchEligibility::SimOnly { label: "Sim" }
        ));
        assert!(!assessed.eligibility.is_eligible());

        let gate = evaluate_gate_anchor_01(&[assessed]);
        assert!(gate.passed);
        assert_eq!(gate.sim_only_batches, 1);
        assert_eq!(gate.non_sim_batches, 0);

        // Real deployment lane is closed (325, exit 7).
        let mut real_batch = sim_batch;
        real_batch.world = WorldKind::Real;
        let err = assess_batch_eligibility(
            &real_batch,
            CutoffSpec::Strict {
                valid_start: t(5_000_000),
            },
            None,
            None,
            None,
            &key,
            false,
            &mut sink,
        )
        .expect_err("Real batch must refuse 325");
        assert_eq!(err.code(), 325);
        assert_eq!(err.exit_code(), 7);
    }

    #[test]
    fn doctor_detects_agent_writable_remote_and_credentials_with_239() {
        let clean = AnchorDoctorSnapshot {
            remote_url: "https://anchors.example.invalid/org/anchors.git".to_owned(),
            agent_account: "fdcare-agent".to_owned(),
            remote_is_local_path: false,
            agent_can_write_remote_path: false,
            url_contains_embedded_credentials: false,
            credential_env_vars_present: Vec::new(),
            ssh_agent_or_key_accessible: false,
            git_credential_helper_writable: false,
        };
        let ok = check_anchor_doctor_precondition(&clean).expect("clean doctor must pass");
        assert_eq!(ok.checks_passed, 5);
        assert_eq!(ok.writable_paths_found, 0);
        assert_eq!(ok.credentials_found, 0);

        // 1. Agent-writable local remote path -> 239 exit 8.
        let mut writable = clean.clone();
        writable.remote_is_local_path = true;
        writable.agent_can_write_remote_path = true;
        let e1 = check_anchor_doctor_precondition(&writable).expect_err("writable remote");
        assert_eq!(e1.code(), 239);
        assert_eq!(e1.exit_code(), 8);

        // 2. Embedded HTTPS token in URL -> 239 exit 8.
        let mut cred_url = clean.clone();
        cred_url.remote_url =
            "https://ghp_secret@anchors.example.invalid/org/anchors.git".to_owned();
        assert!(url_has_embedded_credentials(&cred_url.remote_url));
        let e2 = check_anchor_doctor_precondition(&cred_url).expect_err("cred URL");
        assert_eq!(e2.code(), 239);
        assert_eq!(e2.exit_code(), 8);

        // 3. Push credential env var exposed to agent -> 239 exit 8.
        let mut env_leak = clean.clone();
        env_leak.credential_env_vars_present = vec!["FDCARE_ANCHOR_PUSH_KEY".to_owned()];
        let e3 = check_anchor_doctor_precondition(&env_leak).expect_err("env leak");
        assert_eq!(e3.code(), 239);
        assert_eq!(e3.exit_code(), 8);

        // 4. SSH agent / key accessible -> 239 exit 8.
        let mut ssh_leak = clean.clone();
        ssh_leak.ssh_agent_or_key_accessible = true;
        let e4 = check_anchor_doctor_precondition(&ssh_leak).expect_err("ssh leak");
        assert_eq!(e4.code(), 239);
        assert_eq!(e4.exit_code(), 8);

        // 5. Git credential helper writable -> 239 exit 8.
        let mut helper_leak = clean;
        helper_leak.git_credential_helper_writable = true;
        let e5 = check_anchor_doctor_precondition(&helper_leak).expect_err("helper leak");
        assert_eq!(e5.code(), 239);
        assert_eq!(e5.exit_code(), 8);
    }

    #[test]
    fn proptest_witness_eligibility_equals_brute_force_rule() {
        let key = test_key();
        let (_store, _reader, anchor, batch) =
            build_real_ledger_and_batch(WorldKind::Shadow, "batch-proptest");
        let mut sink = NullWitnessTraceSink;

        // 5,000 deterministic Philox4x32-10 trials comparing full assess_batch_eligibility
        // against the brute-force rule over random intervals, cutoffs, early releases, and missing bounds.
        let philox_key = [0xBD03_2001u32, 0xCAFE_BABEu32];
        let mut eligible_seen = 0u32;
        let mut descriptive_seen = 0u32;

        for trial in 0..5_000u32 {
            let r = philox4x32_10([trial, 0, 0x414E_4348, 0], philox_key);
            let mode = r[0] % 8;
            let lo = i64::from((r[1] % 200) as i32) * 1_000 - 100_000;
            let span = i64::from((r[2] % 60) as i32) * 1_000;
            let hi = lo + span;
            let declared_cutoff_us = i64::from((r[3] % 200) as i32) * 1_000 - 100_000;
            let release_offset = i64::from(((r[0] >> 4) % 80) as i32) * 1_000 - 40_000;

            let (cutoff, observed_release, has_witness) = match mode {
                0 => (CutoffSpec::Availability { lower_bound: None }, None, true),
                1 => (
                    CutoffSpec::Strict {
                        valid_start: t(declared_cutoff_us),
                    },
                    None,
                    false,
                ),
                2 | 3 => (
                    CutoffSpec::Strict {
                        valid_start: t(declared_cutoff_us),
                    },
                    Some(t(declared_cutoff_us + release_offset)),
                    true,
                ),
                _ => (
                    CutoffSpec::Availability {
                        lower_bound: Some(t(declared_cutoff_us)),
                    },
                    None,
                    true,
                ),
            };

            let receipt = if has_witness {
                Some(mint_receipt(
                    &batch,
                    &anchor,
                    &key,
                    lo,
                    hi,
                    AcceptedTimeSource::RemoteReceiveEvent,
                    // Random hostile author date must never affect outcome!
                    Some(lo - 10_000_000),
                    Some(lo - 10_000_000),
                ))
            } else {
                None
            };

            let assessed = assess_batch_eligibility(
                &batch,
                cutoff,
                observed_release,
                receipt.as_ref(),
                Some(&anchor),
                &key,
                false,
                &mut sink,
            )
            .expect("assess");

            // Brute-force oracle:
            let brute_eff_cutoff: Option<i64> = match cutoff {
                CutoffSpec::Availability { lower_bound: None } => None,
                CutoffSpec::Strict { valid_start } => {
                    let d = valid_start.as_micros();
                    Some(match observed_release {
                        Some(rel) if rel.as_micros() < d => rel.as_micros(),
                        _ => d,
                    })
                }
                CutoffSpec::Availability {
                    lower_bound: Some(lb),
                } => {
                    let d = lb.as_micros();
                    Some(match observed_release {
                        Some(rel) if rel.as_micros() < d => rel.as_micros(),
                        _ => d,
                    })
                }
            };
            let brute_eligible = match (has_witness, brute_eff_cutoff) {
                (true, Some(cut)) => hi < cut,
                _ => false,
            };

            assert_eq!(
                assessed.eligibility.is_eligible(),
                brute_eligible,
                "trial {trial} mismatch: lo={lo}, hi={hi}, cutoff={brute_eff_cutoff:?}, has_witness={has_witness}"
            );
            if brute_eligible {
                eligible_seen += 1;
            } else {
                descriptive_seen += 1;
                assert_eq!(assessed.eligibility.refusal_code(), Some(225));
            }
        }

        assert!(
            eligible_seen > 500,
            "expected diverse eligible trials, got {eligible_seen}"
        );
        assert!(
            descriptive_seen > 500,
            "expected diverse descriptive trials, got {descriptive_seen}"
        );
    }

    #[test]
    fn lint_no_float_no_clock_no_cx_no_os_io_in_witness_source() {
        let src = include_str!("witness.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
        let code_only: String = prod
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let forbidden = [
            "f32",
            "f64",
            "SystemTime",
            "std::time::Instant",
            "asupersync",
            "std::fs",
            "std::process",
            "std::net",
            "std::env",
        ];
        for needle in forbidden {
            assert!(
                !code_only.contains(needle),
                "forbidden token '{needle}' found in sans-I/O S1 witness.rs production code"
            );
        }
    }
}
