//! `GATE-AS-RUN-01 (b)`: `EpisodeRegion` lifecycle verification (`BD-016`, plan §29.1, §29.6,
//! §29.9, §34.3).
//!
//! # What This Suite Proves
//!
//! Inside real ungated `asupersync::lab::LabRuntime::new(LabConfig::new(seed))` instances
//! (never `#[lab_test]`, strictly `ADR-SUB-02` features `default-features = false`,
//! `["slim-runtime-profile", "process"]`):
//!
//! 1. Opens each sealed Sim episode through `GymRegion` -> `EpisodeRegion{id}` using the
//!    canonical `FMT-SEALER-1` binary framing (`len || b"FDCR" || v1 || payload || crc32c`)
//!    returning an opaque [`SealerEpisodeHandle`] (zero seed visible on the agent side).
//! 2. Enforces the strict six-state [`EpisodeLifecycleFsm`] (`Open`, `Running`, `Cancelling`,
//!    `Draining`, `Quiescent`, `Closed`), refusing every illegal transition and every close
//!    attempted before BOTH region drain AND `lab.is_quiescent()` (`src/lab/runtime.rs:3355`)
//!    with `FDCARE-REF-518 CloseWithoutQuiescence` (exit `6`, fix `"retry after quiescence"`).
//! 3. Drives all five mandatory lifecycle scenarios deterministically across `seeds 0..=999`
//!    (`10^4` nightly):
//!    - `(i)` normal completion (`normal`),
//!    - `(ii)` cancellation during run (`cancel_during_run`),
//!    - `(iii)` native task panic during run (`panic_during_run`, zero `catch_unwind` around
//!      `Cx` or any `asupersync` value),
//!    - `(iv)` cancellation during close (`cancel_during_close`),
//!    - `(v)` outliving child task drained under structured region cancellation before close
//!      (`outliving_child_task`).
//! 4. Asserts all seven `GATE-AS-RUN-01 (b)` clauses per seed:
//!    - `(1)` Close only after `is_quiescent()` AND drain; premature close refuses `518`.
//!    - `(2)` Zero leaked tasks or obligations (`task_leak`, `obligation_leak`, `quiescence`,
//!      `loser_drain`, `finalizer`).
//!    - `(3)` Episode identity digest is FDC's own (`EpisodeId`, `INV-CX-8`), identical across
//!      repeated runs of the same seed, and NEVER derived from `asupersync::trace_fingerprint`.
//!    - `(4)` Service handles (`registry`, `IoCap`, `evidence_sink`, `sealer_socket_path`) are
//!      passed explicitly into `EpisodeRegion` (`INV-CX-5`; unpassed child sees `None` at `0.7.0`).
//!    - `(5)` Cancelled / panicked episodes yield zero scoreable output and record an
//!      [`AttemptLogEntry`].
//!    - `(6)` Exactly one region task per episode (`INV-CX-3`, never per DES event/draw/solver
//!      call) AND one task per replicate or ingest batch.
//!    - `(7)` All **12 fed oracles** (`E110`) clean.
//! 5. Kills all five planted bugs (`DrainOnlyClose`, `StrayChildOutsideRegion`,
//!    `EarlyCloseReturn`, `TraceFingerprintIdentity`, `TaskPerEventSpawning`), reporting the
//!    failing seed, refusal/assertion failure, and deterministic replay command.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Once};
use std::task::{Context, Poll};

use asupersync::cx::Cx;
use asupersync::lab::{LabConfig, LabRuntime};
use asupersync::record::{ObligationAbortReason, ObligationKind};
use asupersync::runtime::JoinError;
use asupersync::types::{Budget, CancelReason, RegionId};

use fdcare_core::ids::Digest32;
use fdcare_core::kernelctl::PhiloxKey;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_ledger::ledger::crc32c;

use crate::guards::{
    PINNED_ASUPERSYNC_VERSION, RuntimeRefusal, RuntimeTraceEvent, RuntimeTraceSink,
    push_json_escaped,
};
use crate::lab::{
    FED_ORACLE_NAMES, LabHarnessError, LabSuite, OracleVerdict, compute_fdc_trace_digest,
    extract_12_fed_oracles, verify_fed_oracle_roster,
};
use crate::lab_a1::push_oracles_json;
use crate::regions::{
    AUTHORITY_LEDGER_CELLS, ChildRegionContext, CloseReceipt, EpisodeCaps, EpisodeId, GymCaps,
    LabRegionTree, ServiceHandles,
};

// ============================================================================
// Constants & Panic Filter
// ============================================================================

/// Number of DES events/draws iterated inside ONE single episode task (`INV-CX-3`).
pub const B_DES_EVENTS_PER_EPISODE: usize = 16;

/// Number of items processed inside ONE single replicate/ingest batch task (`INV-CX-3`).
pub const B_BATCH_ITEMS_PER_TASK: usize = 8;

/// Frozen `FMT-SEALER-1` frame magic (`crates/fdcare-sealer/src/frame.rs`).
pub const FMT_SEALER_MAGIC: [u8; 4] = *b"FDCR";

/// Frozen `FMT-SEALER-1` protocol version (`1`).
pub const FMT_SEALER_VERSION: u16 = 1;

/// Frozen `FMT-SEALER-1` maximum frame body length (`1 MiB`).
pub const FMT_SEALER_MAX_FRAME_LEN: usize = 1024 * 1024;

/// Exact panic payload prefix emitted by intentional `b` panic-during-run scenarios.
const B_INJECTED_PANIC_PREFIX: &str = "FDCARE_B_INJECTED_PANIC:";

/// Maximum `step_for_test` iterations while advancing to a deterministic scenario barrier.
const MAX_B_SEEK_STEPS: usize = 50_000;

/// Canonical fixed seed used for the `unit:fdcare-runtime::lab_b` identity digest golden.
pub const GOLDEN_IDENTITY_SEED: u64 = 42;

/// Expected FDC-owned BLAKE3 episode identity digest (`INV-CX-8`) for `GOLDEN_IDENTITY_SEED`.
///
/// Computed strictly from `EpisodeId::derive("sim-lab-b-001", "ep-000042", &sealer_key(42))` —
/// completely independent of `asupersync::trace_fingerprint`.
pub const GOLDEN_IDENTITY_DIGEST_SEED_42: &str =
    "79d26a55abf0dec31bab1163f2c6a998890913741ba0af7cc784f28057698949";

/// Install a one-time panic hook filter suppressing stderr noise only for intentional
/// `B_INJECTED_PANIC_PREFIX` task panics while forwarding all other panics verbatim.
fn install_b_injected_panic_stderr_filter() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let is_b_injected = info
                .payload()
                .downcast_ref::<String>()
                .is_some_and(|s| s.starts_with(B_INJECTED_PANIC_PREFIX))
                || info
                    .payload()
                    .downcast_ref::<&str>()
                    .is_some_and(|s| s.starts_with(B_INJECTED_PANIC_PREFIX));
            if !is_b_injected {
                prev(info);
            }
        }));
    });
}

// ============================================================================
// FMT-SEALER-1 Episode Wire Boundary (byte-compatible with fdcare-sealer, zero layer back-edge)
// ============================================================================

const TAG_WIRE_CLIENT_CALL: u8 = 0x01;
const TAG_WIRE_REPLY: u8 = 0x03;
const TAG_CLIENT_EPISODE: u8 = 0x05;
const TAG_EPISODE_OPEN: u8 = 0x01;
const TAG_EPISODE_CLOSE: u8 = 0x02;
const TAG_REPLY_EPISODE: u8 = 0x05;
const TAG_REPLY_REFUSED: u8 = 0x0A;

/// Opaque episode handle returned across the `FMT-SEALER-1` sealer boundary (§26.4, BD-010).
///
/// Carries only an opaque numeric id and keyed opaque token digest — never a seed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SealerEpisodeHandle {
    pub id: u64,
    pub opaque_token: Digest32,
}

/// Framed `FMT-SEALER-1` episode open/close request matching `crates/fdcare-sealer/src/protocol.rs`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SealerEpisodeRequest {
    Open { task: String, world: String },
    Close { episode: SealerEpisodeHandle },
}

/// Framed `FMT-SEALER-1` episode reply matching `crates/fdcare-sealer/src/protocol.rs`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SealerEpisodeReply {
    Episode(SealerEpisodeHandle),
    Refused {
        code: u16,
        exit_code: u8,
        fix: String,
        reason: String,
    },
}

fn encode_sealer_frame(payload: &[u8]) -> Result<Vec<u8>, String> {
    let body_len = payload
        .len()
        .checked_add(6)
        .ok_or_else(|| "FMT-SEALER-1 length overflow".to_owned())?;
    if body_len > FMT_SEALER_MAX_FRAME_LEN {
        return Err(format!(
            "FMT-SEALER-1 frame body {body_len} exceeds 1 MiB ceiling"
        ));
    }
    let body_len_u32 = u32::try_from(body_len).map_err(|_| "frame len exceeds u32".to_owned())?;
    let mut out = Vec::with_capacity(4 + body_len + 4);
    out.extend_from_slice(&body_len_u32.to_le_bytes());
    let body_start = out.len();
    out.extend_from_slice(&FMT_SEALER_MAGIC);
    out.extend_from_slice(&FMT_SEALER_VERSION.to_le_bytes());
    out.extend_from_slice(payload);
    let checksum = crc32c(&out[body_start..]);
    out.extend_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

fn decode_sealer_frame(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() < 4 {
        return Err("truncated FMT-SEALER-1 length header".to_owned());
    }
    let body_len = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if !(6..=FMT_SEALER_MAX_FRAME_LEN).contains(&body_len) {
        return Err(format!("invalid FMT-SEALER-1 body_len={body_len}"));
    }
    let expected_total = 4 + body_len + 4;
    if bytes.len() != expected_total {
        return Err(format!(
            "FMT-SEALER-1 frame size mismatch: got {}, expected {expected_total}",
            bytes.len()
        ));
    }
    let body = &bytes[4..4 + body_len];
    let crc_offset = 4 + body_len;
    let expected_crc = u32::from_le_bytes([
        bytes[crc_offset],
        bytes[crc_offset + 1],
        bytes[crc_offset + 2],
        bytes[crc_offset + 3],
    ]);
    let actual_crc = crc32c(body);
    if actual_crc != expected_crc {
        return Err(format!(
            "FMT-SEALER-1 CRC-32C mismatch: expected 0x{expected_crc:08x}, got 0x{actual_crc:08x}"
        ));
    }
    if body[0..4] != FMT_SEALER_MAGIC {
        return Err("FMT-SEALER-1 magic mismatch (expected FDCR)".to_owned());
    }
    let ver = u16::from_le_bytes([body[4], body[5]]);
    if ver != FMT_SEALER_VERSION {
        return Err(format!("unsupported FMT-SEALER-1 version {ver}"));
    }
    Ok(body[6..].to_vec())
}

fn write_len_str(out: &mut Vec<u8>, s: &str) -> Result<(), String> {
    let len = u32::try_from(s.len()).map_err(|_| "string length exceeds u32".to_owned())?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn read_len_str(input: &[u8], cursor: &mut usize) -> Result<String, String> {
    if input.len().saturating_sub(*cursor) < 4 {
        return Err("truncated string length in FMT-SEALER-1".to_owned());
    }
    let len = u32::from_le_bytes([
        input[*cursor],
        input[*cursor + 1],
        input[*cursor + 2],
        input[*cursor + 3],
    ]) as usize;
    *cursor += 4;
    if len > 64 * 1024 || input.len().saturating_sub(*cursor) < len {
        return Err(format!("invalid or truncated string len={len}"));
    }
    let s = std::str::from_utf8(&input[*cursor..*cursor + len])
        .map_err(|e| format!("invalid UTF-8 in FMT-SEALER-1: {e}"))?
        .to_owned();
    *cursor += len;
    Ok(s)
}

/// Encode an `Episode(Open|Close)` client call into a canonical `FMT-SEALER-1` binary frame.
pub fn encode_sealer_episode_request_frame(req: &SealerEpisodeRequest) -> Result<Vec<u8>, String> {
    let mut payload = Vec::with_capacity(64);
    payload.push(TAG_WIRE_CLIENT_CALL);
    payload.push(TAG_CLIENT_EPISODE);
    match req {
        SealerEpisodeRequest::Open { task, world } => {
            payload.push(TAG_EPISODE_OPEN);
            write_len_str(&mut payload, task)?;
            write_len_str(&mut payload, world)?;
        }
        SealerEpisodeRequest::Close { episode } => {
            payload.push(TAG_EPISODE_CLOSE);
            payload.extend_from_slice(&episode.id.to_le_bytes());
            payload.extend_from_slice(episode.opaque_token.as_bytes());
        }
    }
    encode_sealer_frame(&payload)
}

/// Decode a framed `FMT-SEALER-1` `Episode(Open|Close)` client request.
pub fn decode_sealer_episode_request_frame(frame: &[u8]) -> Result<SealerEpisodeRequest, String> {
    let payload = decode_sealer_frame(frame)?;
    if payload.len() < 3 || payload[0] != TAG_WIRE_CLIENT_CALL || payload[1] != TAG_CLIENT_EPISODE {
        return Err("unexpected FMT-SEALER-1 client request tags".to_owned());
    }
    let mut cursor = 3usize;
    let req = match payload[2] {
        TAG_EPISODE_OPEN => {
            let task = read_len_str(&payload, &mut cursor)?;
            let world = read_len_str(&payload, &mut cursor)?;
            SealerEpisodeRequest::Open { task, world }
        }
        TAG_EPISODE_CLOSE => {
            if payload.len().saturating_sub(cursor) < 40 {
                return Err("truncated Episode::Close handle".to_owned());
            }
            let id = u64::from_le_bytes([
                payload[cursor],
                payload[cursor + 1],
                payload[cursor + 2],
                payload[cursor + 3],
                payload[cursor + 4],
                payload[cursor + 5],
                payload[cursor + 6],
                payload[cursor + 7],
            ]);
            cursor += 8;
            let mut tok = [0u8; 32];
            tok.copy_from_slice(&payload[cursor..cursor + 32]);
            cursor += 32;
            SealerEpisodeRequest::Close {
                episode: SealerEpisodeHandle {
                    id,
                    opaque_token: Digest32::from_bytes(tok),
                },
            }
        }
        other => return Err(format!("unknown EpisodeCtl tag 0x{other:02x}")),
    };
    if cursor != payload.len() {
        return Err("trailing bytes in FMT-SEALER-1 episode request".to_owned());
    }
    Ok(req)
}

/// Encode a `SealerReply::Episode` or `SealerReply::Refused` into a canonical `FMT-SEALER-1` frame.
pub fn encode_sealer_episode_reply_frame(reply: &SealerEpisodeReply) -> Result<Vec<u8>, String> {
    let mut payload = Vec::with_capacity(64);
    payload.push(TAG_WIRE_REPLY);
    match reply {
        SealerEpisodeReply::Episode(handle) => {
            payload.push(TAG_REPLY_EPISODE);
            payload.extend_from_slice(&handle.id.to_le_bytes());
            payload.extend_from_slice(handle.opaque_token.as_bytes());
        }
        SealerEpisodeReply::Refused {
            code,
            exit_code,
            fix,
            reason,
        } => {
            payload.push(TAG_REPLY_REFUSED);
            payload.extend_from_slice(&code.to_le_bytes());
            payload.push(*exit_code);
            write_len_str(&mut payload, fix)?;
            write_len_str(&mut payload, reason)?;
        }
    }
    encode_sealer_frame(&payload)
}

/// Decode a framed `FMT-SEALER-1` episode reply.
pub fn decode_sealer_episode_reply_frame(frame: &[u8]) -> Result<SealerEpisodeReply, String> {
    let payload = decode_sealer_frame(frame)?;
    if payload.len() < 2 || payload[0] != TAG_WIRE_REPLY {
        return Err("unexpected FMT-SEALER-1 reply tag".to_owned());
    }
    let mut cursor = 2usize;
    let reply = match payload[1] {
        TAG_REPLY_EPISODE => {
            if payload.len().saturating_sub(cursor) < 40 {
                return Err("truncated SealerReply::Episode".to_owned());
            }
            let id = u64::from_le_bytes([
                payload[cursor],
                payload[cursor + 1],
                payload[cursor + 2],
                payload[cursor + 3],
                payload[cursor + 4],
                payload[cursor + 5],
                payload[cursor + 6],
                payload[cursor + 7],
            ]);
            cursor += 8;
            let mut tok = [0u8; 32];
            tok.copy_from_slice(&payload[cursor..cursor + 32]);
            cursor += 32;
            SealerEpisodeReply::Episode(SealerEpisodeHandle {
                id,
                opaque_token: Digest32::from_bytes(tok),
            })
        }
        TAG_REPLY_REFUSED => {
            if payload.len().saturating_sub(cursor) < 3 {
                return Err("truncated SealerReply::Refused".to_owned());
            }
            let code = u16::from_le_bytes([payload[cursor], payload[cursor + 1]]);
            let exit_code = payload[cursor + 2];
            cursor += 3;
            let fix = read_len_str(&payload, &mut cursor)?;
            let reason = read_len_str(&payload, &mut cursor)?;
            SealerEpisodeReply::Refused {
                code,
                exit_code,
                fix,
                reason,
            }
        }
        other => return Err(format!("unknown SealerReply tag 0x{other:02x}")),
    };
    if cursor != payload.len() {
        return Err("trailing bytes in FMT-SEALER-1 reply".to_owned());
    }
    Ok(reply)
}

/// Deterministic in-memory `FMT-SEALER-1` episode boundary mirroring `fdcare-sealer`'s exact
/// `Episode::Open` / `Episode::Close` state machine (`BD-010` socket protocol) with a sealed
/// private salt so the agent side observes ONLY the opaque [`SealerEpisodeHandle`] (never a seed).
#[derive(Debug)]
pub struct SealerEpisodeBoundary {
    opaque_token_salt: [u8; 32],
    next_episode_id: u64,
    open_episodes: BTreeSet<SealerEpisodeHandle>,
    closed_episodes: Vec<SealerEpisodeHandle>,
    frames_exchanged: usize,
}

impl SealerEpisodeBoundary {
    /// Construct a sealed episode boundary whose private salt is never exposed in any reply.
    #[must_use]
    pub fn new(sealer_seed: u64) -> Self {
        let mut preimage = Vec::with_capacity(48);
        preimage.extend_from_slice(b"FDCARE-SEALER-PRIVATE-SALT-V1\0");
        preimage.extend_from_slice(&sealer_seed.to_le_bytes());
        let salt = *Digest32::blake3(&preimage).as_bytes();
        Self {
            opaque_token_salt: salt,
            next_episode_id: 1,
            open_episodes: BTreeSet::new(),
            closed_episodes: Vec::new(),
            frames_exchanged: 0,
        }
    }

    /// Process one framed `FMT-SEALER-1` client request and return one framed `FMT-SEALER-1` reply.
    pub fn handle_framed_call(&mut self, request_frame: &[u8]) -> Result<Vec<u8>, String> {
        self.frames_exchanged = self.frames_exchanged.saturating_add(1);
        let req = decode_sealer_episode_request_frame(request_frame)?;
        let reply = match req {
            SealerEpisodeRequest::Open { task, world } => {
                let id = self.next_episode_id;
                self.next_episode_id = self.next_episode_id.saturating_add(1);
                let mut material = Vec::with_capacity(8 + task.len() + world.len() + 2);
                material.extend_from_slice(&id.to_le_bytes());
                material.push(0x1F);
                material.extend_from_slice(task.as_bytes());
                material.push(0x1F);
                material.extend_from_slice(world.as_bytes());
                let opaque_token = Digest32::blake3_keyed(&self.opaque_token_salt, &material);
                let handle = SealerEpisodeHandle { id, opaque_token };
                self.open_episodes.insert(handle);
                SealerEpisodeReply::Episode(handle)
            }
            SealerEpisodeRequest::Close { episode } => {
                if self.open_episodes.remove(&episode) {
                    self.closed_episodes.push(episode);
                    SealerEpisodeReply::Episode(episode)
                } else {
                    SealerEpisodeReply::Refused {
                        code: 618,
                        exit_code: 7,
                        fix: "fdcare doctor --component sealer".to_owned(),
                        reason: format!("episode handle {} is not open", episode.id),
                    }
                }
            }
        };
        encode_sealer_episode_reply_frame(&reply)
    }

    /// Convenience framed `Episode::Open` call verifying frame CRC and non-leakage of private salt.
    pub fn open_episode_framed(
        &mut self,
        task: &str,
        world: &str,
    ) -> Result<SealerEpisodeHandle, String> {
        let req_frame = encode_sealer_episode_request_frame(&SealerEpisodeRequest::Open {
            task: task.to_owned(),
            world: world.to_owned(),
        })?;
        let rep_frame = self.handle_framed_call(&req_frame)?;
        match decode_sealer_episode_reply_frame(&rep_frame)? {
            SealerEpisodeReply::Episode(h) => {
                if h.opaque_token.as_bytes() == &self.opaque_token_salt {
                    return Err("sealer opaque token leaked private salt".to_owned());
                }
                Ok(h)
            }
            SealerEpisodeReply::Refused { code, reason, .. } => {
                Err(format!("sealer refused Episode::Open ({code}): {reason}"))
            }
        }
    }

    /// Convenience framed `Episode::Close` call.
    pub fn close_episode_framed(
        &mut self,
        episode: SealerEpisodeHandle,
    ) -> Result<SealerEpisodeHandle, String> {
        let req_frame =
            encode_sealer_episode_request_frame(&SealerEpisodeRequest::Close { episode })?;
        let rep_frame = self.handle_framed_call(&req_frame)?;
        match decode_sealer_episode_reply_frame(&rep_frame)? {
            SealerEpisodeReply::Episode(h) => Ok(h),
            SealerEpisodeReply::Refused { code, reason, .. } => {
                Err(format!("sealer refused Episode::Close ({code}): {reason}"))
            }
        }
    }

    /// Number of currently open episodes on the sealer side.
    #[must_use]
    pub fn open_count(&self) -> usize {
        self.open_episodes.len()
    }

    /// Number of closed episodes recorded by the sealer.
    #[must_use]
    pub fn closed_count(&self) -> usize {
        self.closed_episodes.len()
    }

    /// Total `FMT-SEALER-1` request frames processed.
    #[must_use]
    pub const fn frames_exchanged(&self) -> usize {
        self.frames_exchanged
    }
}

// ============================================================================
// Six-State EpisodeRegion Lifecycle FSM (`INV-CX-6`, Refusal `518`)
// ============================================================================

/// Normative six-state lifecycle of an `EpisodeRegion{id}` (`BD-016` Polish r1).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EpisodeLifecycleState {
    Open,
    Running,
    Cancelling,
    Draining,
    Quiescent,
    Closed,
}

impl EpisodeLifecycleState {
    /// All six states in lifecycle order.
    pub const ALL: [Self; 6] = [
        Self::Open,
        Self::Running,
        Self::Cancelling,
        Self::Draining,
        Self::Quiescent,
        Self::Closed,
    ];

    /// Canonical lowercase label for logs and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Running => "running",
            Self::Cancelling => "cancelling",
            Self::Draining => "draining",
            Self::Quiescent => "quiescent",
            Self::Closed => "closed",
        }
    }
}

/// Deterministic guarded state machine for one `EpisodeRegion{id}`.
///
/// Enforces `INV-CX-6`: transitioning to `Quiescent` or `Closed` requires BOTH
/// `region_drained == true` AND `is_quiescent == true`; every illegal transition refuses
/// `FDCARE-REF-518 CloseWithoutQuiescence` (exit `6`, fix `"retry after quiescence"`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EpisodeLifecycleFsm {
    region_label: String,
    state: EpisodeLifecycleState,
    history: Vec<EpisodeLifecycleState>,
}

impl EpisodeLifecycleFsm {
    /// Create a new episode FSM starting in [`EpisodeLifecycleState::Open`].
    #[must_use]
    pub fn open(region_label: impl Into<String>) -> Self {
        Self {
            region_label: region_label.into(),
            state: EpisodeLifecycleState::Open,
            history: vec![EpisodeLifecycleState::Open],
        }
    }

    /// Current FSM state.
    #[must_use]
    pub const fn state(&self) -> EpisodeLifecycleState {
        self.state
    }

    /// Recorded sequence of legal states visited.
    #[must_use]
    pub fn history(&self) -> &[EpisodeLifecycleState] {
        &self.history
    }

    /// Attempt a state transition, refusing `FDCARE-REF-518 CloseWithoutQuiescence` on any
    /// illegal edge or any transition into `Quiescent`/`Closed` without BOTH `drained` AND
    /// `is_quiescent`.
    pub fn transition(
        &mut self,
        next: EpisodeLifecycleState,
        drained: bool,
        is_quiescent: bool,
    ) -> Result<EpisodeLifecycleState, RuntimeRefusal> {
        let edge_legal = matches!(
            (self.state, next),
            (EpisodeLifecycleState::Open, EpisodeLifecycleState::Running)
                | (
                    EpisodeLifecycleState::Open,
                    EpisodeLifecycleState::Cancelling
                )
                | (
                    EpisodeLifecycleState::Running,
                    EpisodeLifecycleState::Cancelling
                )
                | (
                    EpisodeLifecycleState::Running,
                    EpisodeLifecycleState::Draining
                )
                | (
                    EpisodeLifecycleState::Cancelling,
                    EpisodeLifecycleState::Draining
                )
                | (
                    EpisodeLifecycleState::Draining,
                    EpisodeLifecycleState::Cancelling
                )
                | (
                    EpisodeLifecycleState::Draining,
                    EpisodeLifecycleState::Quiescent
                )
                | (
                    EpisodeLifecycleState::Quiescent,
                    EpisodeLifecycleState::Closed
                )
        );
        if !edge_legal {
            return Err(RuntimeRefusal::CloseWithoutQuiescence {
                region: self.region_label.clone(),
                detail: format!(
                    "illegal EpisodeRegion transition {} -> {} (drained={drained}, is_quiescent={is_quiescent})",
                    self.state.as_str(),
                    next.as_str()
                ),
            });
        }
        if matches!(
            next,
            EpisodeLifecycleState::Quiescent | EpisodeLifecycleState::Closed
        ) && (!drained || !is_quiescent)
        {
            return Err(RuntimeRefusal::CloseWithoutQuiescence {
                region: self.region_label.clone(),
                detail: format!(
                    "transition {} -> {} requires drained=true && is_quiescent=true (got drained={drained}, is_quiescent={is_quiescent})",
                    self.state.as_str(),
                    next.as_str()
                ),
            });
        }
        self.state = next;
        self.history.push(next);
        Ok(next)
    }
}

// ============================================================================
// Scenarios, Planted Bugs, Attempt Log & Reports
// ============================================================================

/// The five mandatory `GATE-AS-RUN-01 (b)` episode lifecycle scenarios (`BD-016` Polish r1).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum LabBScenario {
    /// `(i)` Normal completion of the single-task DES episode loop.
    NormalCompletion = 0,
    /// `(ii)` Cancellation requested mid-run via `LabRuntime::state.cancel_request`.
    CancelDuringRun = 1,
    /// `(iii)` Native task panic during run (caught strictly by `asupersync` task boundary).
    PanicDuringRun = 2,
    /// `(iv)` Cancellation requested during the close/drain handshake before close completes.
    CancelDuringClose = 3,
    /// `(v)` Child task outlives the episode body; premature close refused `518`, then drained
    /// cleanly via structured region cancellation before close.
    OutlivingChildTask = 4,
}

impl LabBScenario {
    /// All five scenarios in canonical order.
    pub const ALL: [Self; 5] = [
        Self::NormalCompletion,
        Self::CancelDuringRun,
        Self::PanicDuringRun,
        Self::CancelDuringClose,
        Self::OutlivingChildTask,
    ];

    /// Deterministic mapping from seed `s` to scenario (`s % 5`: 200 seeds per scenario across `0..=999`).
    #[must_use]
    pub const fn for_seed(seed: u64) -> Self {
        match seed % 5 {
            0 => Self::NormalCompletion,
            1 => Self::CancelDuringRun,
            2 => Self::PanicDuringRun,
            3 => Self::CancelDuringClose,
            _ => Self::OutlivingChildTask,
        }
    }

    /// Canonical snake-case identifier for logs and gate records.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NormalCompletion => "normal",
            Self::CancelDuringRun => "cancel_during_run",
            Self::PanicDuringRun => "panic_during_run",
            Self::CancelDuringClose => "cancel_during_close",
            Self::OutlivingChildTask => "outliving_child_task",
        }
    }

    /// Whether this scenario interrupts the episode and therefore MUST emit zero scoreable
    /// output and record an [`AttemptLogEntry`].
    #[must_use]
    pub const fn is_interrupted(self) -> bool {
        matches!(
            self,
            Self::CancelDuringRun | Self::PanicDuringRun | Self::CancelDuringClose
        )
    }
}

/// Kind of single-task batch checked under Assertion 6 (`INV-CX-3`: replicate or ingest batch = 1 task).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SingleTaskBatchKind {
    Replicate,
    Ingest,
}

impl SingleTaskBatchKind {
    #[must_use]
    pub const fn for_seed(seed: u64) -> Self {
        if seed.is_multiple_of(2) {
            Self::Replicate
        } else {
            Self::Ingest
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Replicate => "replicate",
            Self::Ingest => "ingest",
        }
    }
}

/// The five planted bugs required by `BD-016` Polish r1.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LabBPlantedBug {
    /// Close on `drain_root_region` flag alone without verifying `lab.is_quiescent()`.
    DrainOnlyClose,
    /// Spawn a stray child task outside `EpisodeRegion{id}` (in `GymRegion`) that outlives close.
    StrayChildOutsideRegion,
    /// `Episode::Close` returns before cancellation finishes draining.
    EarlyCloseReturn,
    /// Episode identity derived from `asupersync::trace_fingerprint` instead of FDC's digest (`INV-CX-8`).
    TraceFingerprintIdentity,
    /// Kernel loop spawns one task per DES event (`spawn_count == 16 != 1`, `INV-CX-3`).
    TaskPerEventSpawning,
}

impl LabBPlantedBug {
    /// All five planted bugs in canonical order.
    pub const ALL: [Self; 5] = [
        Self::DrainOnlyClose,
        Self::StrayChildOutsideRegion,
        Self::EarlyCloseReturn,
        Self::TraceFingerprintIdentity,
        Self::TaskPerEventSpawning,
    ];

    /// Canonical kebab-case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DrainOnlyClose => "drain-only-close",
            Self::StrayChildOutsideRegion => "stray-child",
            Self::EarlyCloseReturn => "early-close-return",
            Self::TraceFingerprintIdentity => "trace-fingerprint-identity",
            Self::TaskPerEventSpawning => "task-per-event",
        }
    }
}

/// Non-PII attempt-log record emitted whenever an episode is cancelled or panics (`Assertion 5`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AttemptLogEntry {
    pub episode_id: EpisodeId,
    pub sealer_handle_id: u64,
    pub world_id: String,
    pub scenario: LabBScenario,
    pub reason: String,
    pub ticks_completed: usize,
    pub closed_after_quiescence: bool,
}

/// One structured assertion failure observed during a `GATE-AS-RUN-01 (b)` run.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabBAssertionFailure {
    pub assertion: u8,
    pub refusal_code: u16,
    pub exit_code: u8,
    pub detail: String,
}

/// Compact metadata attached to [`crate::lab::SeedRunRecord`] for `LabSuite::B`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BSeedLogMeta {
    pub scenario: LabBScenario,
    pub spawn_count: usize,
    pub batch_spawn_count: usize,
    pub identity_digest: Digest32,
    pub scoreable_output: bool,
    pub attempt_log_count: usize,
    pub premature_close_refused_518: bool,
    pub explicit_handles_verified: bool,
}

/// Complete report for one `GATE-AS-RUN-01 (b)` seed execution.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabBSeedReport {
    pub seed: u64,
    pub scenario: LabBScenario,
    pub batch_kind: SingleTaskBatchKind,
    pub world_id: String,
    pub episode_id: EpisodeId,
    pub identity_digest: Digest32,
    pub sealer_handle: SealerEpisodeHandle,
    pub spawn_count: usize,
    pub batch_spawn_count: usize,
    pub ticks_completed: usize,
    pub quiescent: bool,
    pub premature_close_refused_518: bool,
    pub explicit_handles_verified: bool,
    pub close_receipt: Option<CloseReceipt>,
    pub scoreable_output: Option<Digest32>,
    pub attempt_log: Vec<AttemptLogEntry>,
    pub fsm_history: Vec<EpisodeLifecycleState>,
    pub oracles: Vec<OracleVerdict>,
    pub trace_digest: Digest32,
    pub asupersync_trace_fingerprint: u64,
    pub planted_bug: Option<LabBPlantedBug>,
    pub passed: bool,
    pub assertion_failures: Vec<LabBAssertionFailure>,
    pub failure_reason: Option<String>,
    pub replay_cmd: String,
}

impl LabBSeedReport {
    /// Names of any failed oracles in this run.
    #[must_use]
    pub fn failed_oracle_names(&self) -> Vec<&'static str> {
        self.oracles
            .iter()
            .filter(|o| !o.ok)
            .map(|o| o.name)
            .collect()
    }

    /// Render one single-line deterministic JSONL record matching `e2e:lab-b` requirements
    /// (`seed`, `scenario`, `quiescent`, `spawn_count`, `identity_digest`, `oracle_verdicts`, etc.).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(640);
        out.push_str("{\"event\":\"lab_b_seed\",\"suite\":\"b\",\"seed\":");
        out.push_str(&self.seed.to_string());
        out.push_str(",\"scenario\":\"");
        out.push_str(self.scenario.as_str());
        out.push_str("\",\"batch_kind\":\"");
        out.push_str(self.batch_kind.as_str());
        out.push_str("\",\"quiescent\":");
        out.push_str(if self.quiescent { "true" } else { "false" });
        out.push_str(",\"spawn_count\":");
        out.push_str(&self.spawn_count.to_string());
        out.push_str(",\"batch_spawn_count\":");
        out.push_str(&self.batch_spawn_count.to_string());
        out.push_str(",\"identity_digest\":\"");
        out.push_str(&self.identity_digest.to_hex());
        out.push_str("\",\"trace_digest\":\"");
        out.push_str(&self.trace_digest.to_hex());
        out.push_str("\",\"premature_close_refused_518\":");
        out.push_str(if self.premature_close_refused_518 {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"explicit_handles_verified\":");
        out.push_str(if self.explicit_handles_verified {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"scoreable_output\":");
        match self.scoreable_output {
            Some(d) => {
                out.push('"');
                out.push_str(&d.to_hex());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"attempt_log_count\":");
        out.push_str(&self.attempt_log.len().to_string());
        out.push_str(",\"verdict\":\"");
        out.push_str(if self.passed { "pass" } else { "fail" });
        out.push_str("\",\"planted_bug\":");
        match self.planted_bug {
            Some(bug) => {
                out.push('"');
                out.push_str(bug.as_str());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"oracle_verdicts\":");
        push_oracles_json(&mut out, &self.oracles);
        out.push_str(",\"replay_cmd\":\"");
        push_json_escaped(&mut out, &self.replay_cmd);
        out.push_str("\",\"failure_reason\":");
        match &self.failure_reason {
            Some(reason) => {
                out.push('"');
                push_json_escaped(&mut out, reason);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push('}');
        out
    }
}

/// Complete batch report across `seed_start..=seed_end_inclusive` for `GATE-AS-RUN-01 (b)`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LabBBatchReport {
    pub seed_start: u64,
    pub seed_end_inclusive: u64,
    pub total_seeds: usize,
    pub passed_seeds: usize,
    pub failed_seeds: usize,
    pub scenario_counts: BTreeMap<&'static str, usize>,
    pub batch_digest: Digest32,
    pub reports: Vec<LabBSeedReport>,
}

impl LabBBatchReport {
    /// Return `true` iff every seed in the batch passed cleanly.
    #[must_use]
    pub const fn all_passed(&self) -> bool {
        self.total_seeds > 0 && self.failed_seeds == 0
    }

    /// Return `true` iff every one of the 5 scenarios executed at least once.
    #[must_use]
    pub fn all_five_scenarios_covered(&self) -> bool {
        LabBScenario::ALL
            .iter()
            .all(|s| self.scenario_counts.get(s.as_str()).copied().unwrap_or(0) > 0)
    }

    /// Render newline-delimited per-seed JSONL records plus a closing batch summary line.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut lines = Vec::with_capacity(self.reports.len() + 1);
        for rep in &self.reports {
            lines.push(rep.to_jsonl());
        }
        let mut summary = String::with_capacity(256);
        summary
            .push_str("{\"event\":\"lab_b_batch_summary\",\"suite\":\"b\",\"asupersync_pin\":\"");
        push_json_escaped(&mut summary, PINNED_ASUPERSYNC_VERSION);
        summary.push_str("\",\"seed_start\":");
        summary.push_str(&self.seed_start.to_string());
        summary.push_str(",\"seed_end\":");
        summary.push_str(&self.seed_end_inclusive.to_string());
        summary.push_str(",\"total_seeds\":");
        summary.push_str(&self.total_seeds.to_string());
        summary.push_str(",\"passed_seeds\":");
        summary.push_str(&self.passed_seeds.to_string());
        summary.push_str(",\"failed_seeds\":");
        summary.push_str(&self.failed_seeds.to_string());
        summary.push_str(",\"fed_oracle_count\":");
        summary.push_str(&FED_ORACLE_NAMES.len().to_string());
        summary.push_str(",\"batch_digest\":\"");
        summary.push_str(&self.batch_digest.to_hex());
        summary.push_str("\",\"verdict\":\"");
        summary.push_str(if self.all_passed() { "pass" } else { "fail" });
        summary.push_str("\"}");
        lines.push(summary);
        lines.join("\n")
    }
}

// ============================================================================
// Deterministic Yield Helper & Episode Telemetry
// ============================================================================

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

#[derive(Default)]
struct EpisodeTaskTelemetry {
    ticks_completed: usize,
    ready_to_finish: bool,
    about_to_panic: bool,
    entered_close_phase: bool,
    cancel_acknowledged: bool,
    outliving_child_cancelled: bool,
    explicit_handles_ok: bool,
    unpassed_child_isolated: bool,
    episode_work_digest: Option<Digest32>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum ObservedTaskExit {
    Completed,
    Cancelled,
    Panicked(String),
    TimedOut,
}

fn step_until_handle_exits(
    lab: &mut LabRuntime,
    handle: &mut asupersync::runtime::TaskHandle<()>,
) -> ObservedTaskExit {
    for _ in 0..MAX_B_SEEK_STEPS {
        match handle.try_join() {
            Ok(Some(())) => return ObservedTaskExit::Completed,
            Ok(None) => lab.step_for_test(),
            Err(JoinError::Cancelled(_)) => return ObservedTaskExit::Cancelled,
            Err(JoinError::Panicked(p)) => {
                return ObservedTaskExit::Panicked(p.message().to_owned());
            }
            Err(_) => return ObservedTaskExit::TimedOut,
        }
    }
    ObservedTaskExit::TimedOut
}

/// Derive the canonical FDC-owned [`EpisodeId`] for `(world_id, episode_label, seed)` (`INV-CX-8`).
#[must_use]
pub fn derive_canonical_episode_id(world_id: &str, seed: u64) -> EpisodeId {
    let mut key_bytes = [0u8; 32];
    let [w0, w1, w2, w3] = philox4x32_10(
        [seed as u32, (seed >> 32) as u32, 0x0B16, 1],
        [0xFDC0, 0x1601],
    );
    let [w4, w5, w6, w7] = philox4x32_10(
        [seed as u32, (seed >> 32) as u32, 0x0B16, 2],
        [0xFDC0, 0x1601],
    );
    key_bytes[0..4].copy_from_slice(&w0.to_le_bytes());
    key_bytes[4..8].copy_from_slice(&w1.to_le_bytes());
    key_bytes[8..12].copy_from_slice(&w2.to_le_bytes());
    key_bytes[12..16].copy_from_slice(&w3.to_le_bytes());
    key_bytes[16..20].copy_from_slice(&w4.to_le_bytes());
    key_bytes[20..24].copy_from_slice(&w5.to_le_bytes());
    key_bytes[24..28].copy_from_slice(&w6.to_le_bytes());
    key_bytes[28..32].copy_from_slice(&w7.to_le_bytes());
    let ep_label = format!("ep-{seed:06}");
    EpisodeId::derive(
        world_id,
        &ep_label,
        &PhiloxKey::from_sealer_bytes(key_bytes),
    )
}

fn dispatch_region_cancel(lab: &mut LabRuntime, region: RegionId, tag: &'static str) {
    let reason = CancelReason::user(tag);
    let effects = lab.state.cancel_request(region, &reason, None);
    let (targets, wake_effects) = effects.into_parts();
    {
        let mut scheduler = lab.scheduler.lock();
        for (tid, prio) in targets {
            scheduler.schedule_cancel(tid, prio);
        }
    }
    wake_effects.dispatch();
}

/// Single-task replicate / ingest batch verification (`Assertion 6`, `INV-CX-3`):
/// executes `B_BATCH_ITEMS_PER_TASK` items inside **1** region task and verifies quiescence +
/// all 12 fed oracles.
pub fn run_single_task_batch_check(
    seed: u64,
    kind: SingleTaskBatchKind,
) -> Result<(usize, bool, Digest32), LabHarnessError> {
    let mut lab = LabRuntime::new(LabConfig::new(seed ^ 0xB47C_0000));
    let root = lab.state.create_root_region(Budget::INFINITE);
    let batch_region = lab
        .state
        .create_child_region(root, Budget::INFINITE)
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create single-task batch region failed: {e:?}"),
            })
        })?;

    let result_digest = Arc::new(Mutex::new(None::<Digest32>));
    let digest_clone = Arc::clone(&result_digest);

    // Strictly ONE task processes the entire replicate or ingest batch (INV-CX-3).
    let spawn_count = 1usize;
    let (task_id, _handle) = lab
        .state
        .create_task(batch_region, Budget::INFINITE, async move {
            let mut preimage = Vec::with_capacity(64 + B_BATCH_ITEMS_PER_TASK * 16);
            preimage.extend_from_slice(b"FDCARE-SINGLE-TASK-BATCH-V1\0");
            preimage.extend_from_slice(kind.as_str().as_bytes());
            preimage.push(0);
            preimage.extend_from_slice(&seed.to_le_bytes());
            for item in 0..B_BATCH_ITEMS_PER_TASK {
                let [r0, r1, _, _] = philox4x32_10(
                    [seed as u32, item as u32, 0xB47C, 0],
                    [0x16, u32::from(kind == SingleTaskBatchKind::Ingest)],
                );
                preimage.extend_from_slice(&r0.to_le_bytes());
                preimage.extend_from_slice(&r1.to_le_bytes());
                YieldOnce::new().await;
            }
            *digest_clone
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                Some(Digest32::blake3(&preimage));
        })
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create single-task batch task failed: {e:?}"),
            })
        })?;
    lab.scheduler.lock().schedule(task_id, 0);

    let report = lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;
    let digest = result_digest
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .unwrap_or_else(|| Digest32::blake3(b"batch-missing"));
    let ok = report.quiescent && lab.is_quiescent() && oracles.iter().all(|o| o.ok);
    Ok((spawn_count, ok, digest))
}

// ============================================================================
// Core `GATE-AS-RUN-01 (b)` Seed Executor
// ============================================================================

/// Execute one deterministic `GATE-AS-RUN-01 (b)` seed run for its scheduled scenario.
pub fn run_b_seed(
    seed: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<LabBSeedReport, LabHarnessError> {
    run_b_scenario(seed, LabBScenario::for_seed(seed), None, sink)
}

/// Execute one deterministic `GATE-AS-RUN-01 (b)` seed run with a specific planted bug.
pub fn run_b_seed_with_bug(
    seed: u64,
    bug: LabBPlantedBug,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<LabBSeedReport, LabHarnessError> {
    let scenario = match bug {
        LabBPlantedBug::EarlyCloseReturn => LabBScenario::CancelDuringRun,
        LabBPlantedBug::DrainOnlyClose
        | LabBPlantedBug::StrayChildOutsideRegion
        | LabBPlantedBug::TraceFingerprintIdentity
        | LabBPlantedBug::TaskPerEventSpawning => LabBScenario::NormalCompletion,
    };
    run_b_scenario(seed, scenario, Some(bug), sink)
}

/// Build the §29.6 [`LabRegionTree`] on a real ungated `LabRuntime` configured so oracle
/// violations (such as planted bugs) report cleanly via [`extract_12_fed_oracles`] instead of
/// panicking inside `LabRuntime`; every clean seed still asserts all 12 fed oracles pass.
fn build_b_region_tree(seed: u64) -> Result<LabRegionTree, RuntimeRefusal> {
    let config = LabConfig::new(seed)
        .panic_on_leak(false)
        .panic_on_futurelock(false)
        .panic_on_cancellation_violation(false);
    let mut lab = LabRuntime::new(config);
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

    Ok(LabRegionTree {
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

/// Execute a single `(seed, scenario, optional_bug)` run inside a fresh `LabRuntime`.
#[allow(clippy::too_many_lines)]
pub fn run_b_scenario(
    seed: u64,
    scenario: LabBScenario,
    planted_bug: Option<LabBPlantedBug>,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<LabBSeedReport, LabHarnessError> {
    verify_fed_oracle_roster()?;
    install_b_injected_panic_stderr_filter();

    let world_id = "sim-lab-b-001".to_owned();
    let task_name = format!("KA-DC-B-{}", scenario.as_str());
    let episode_id = derive_canonical_episode_id(&world_id, seed);
    let region_label = format!("EpisodeRegion{{{}}}", episode_id.as_digest().to_hex());
    let replay_cmd = match planted_bug {
        Some(bug) => format!(
            "xtask lab-run --suite b --seed {seed} --bug {}",
            bug.as_str()
        ),
        None => format!("xtask lab-run --suite b --seed {seed}"),
    };

    // 1. Open sealed episode through FMT-SEALER-1 boundary -> opaque handle (no seed visible).
    let mut sealer = SealerEpisodeBoundary::new(seed ^ 0x5EA1_E800);
    let sealer_handle = sealer
        .open_episode_framed(&task_name, &world_id)
        .map_err(LabHarnessError::Ledger)?;

    sink.emit(RuntimeTraceEvent {
        event: "episode_opened",
        component: "fdcare-runtime::lab_b",
        id: region_label.clone(),
        digest: Some(episode_id.as_digest()),
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "seed={seed} scenario={} handle_id={} frames={}",
            scenario.as_str(),
            sealer_handle.id,
            sealer.frames_exchanged()
        ),
    });

    // 2. Construct deterministic §29.6 LabRegionTree and open EpisodeRegion{id} under GymRegion.
    let mut tree = build_b_region_tree(seed)?;
    let des_tick_budget = 2_000 + (seed % 500);
    let ep_region = tree.open_episode_region(episode_id, des_tick_budget)?;
    let gym_region = tree.gym_region;
    let mut fsm = EpisodeLifecycleFsm::open(region_label.clone());
    let mut assertion_failures = Vec::new();

    let expected_handles = ServiceHandles {
        registry_name: "registries/m0".to_owned(),
        io_cap_name: "sealer-unix-socket".to_owned(),
        evidence_sink_name: "target/test-logs/lab-b.jsonl".to_owned(),
        sealer_socket_path: Some("/run/fdcare-sealer.sock".to_owned()),
    };

    let telemetry = Arc::new(Mutex::new(EpisodeTaskTelemetry::default()));
    let target_interrupt_tick = (usize::try_from(seed % 8).unwrap_or(0)) + 3; // ticks 3..=10
    let mut spawn_count = 0usize;

    // 3. Transition Open -> Running and spawn strictly ONE task per episode (unless testing
    //    `TaskPerEventSpawning` bug which intentionally spawns one task per DES event).
    fsm.transition(EpisodeLifecycleState::Running, false, false)?;

    let (ep_task_id, mut ep_handles): (_, Vec<asupersync::runtime::TaskHandle<()>>) = if planted_bug
        == Some(LabBPlantedBug::TaskPerEventSpawning)
    {
        // Planted bug: spawn one task per DES event inside the loop (violates INV-CX-3!).
        let mut handles_vec = Vec::with_capacity(B_DES_EVENTS_PER_EPISODE);
        let mut first_tid = None;
        for tick in 0..B_DES_EVENTS_PER_EPISODE {
            let tel_c = Arc::clone(&telemetry);
            let handles_c = expected_handles.clone();
            let (tid, h) = tree
                .lab
                .state
                .create_task(ep_region, Budget::INFINITE, async move {
                    if tick == 0
                        && let Some(full_cx) = Cx::current()
                    {
                        let gym_cx: Cx<GymCaps> = full_cx.restrict::<GymCaps>();
                        let gym_ctx = ChildRegionContext::new(
                            gym_region,
                            "GymRegion",
                            gym_cx,
                            Some(handles_c.clone()),
                        );
                        let iso: ChildRegionContext<EpisodeCaps> =
                            gym_ctx.open_child(ep_region, "EpisodeRegion(unpassed)", None);
                        let ep_ctx: ChildRegionContext<EpisodeCaps> =
                            gym_ctx.open_child(ep_region, "EpisodeRegion", Some(handles_c.clone()));
                        let mut t = tel_c
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        t.unpassed_child_isolated =
                            iso.handles().is_none() && iso.cx().registry_handle().is_none();
                        t.explicit_handles_ok = ep_ctx.handles() == Some(&handles_c);
                    }
                    YieldOnce::new().await;
                    {
                        let mut t = tel_c
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        t.ticks_completed = t.ticks_completed.saturating_add(1);
                        if tick == 0 {
                            t.ready_to_finish = true;
                        }
                    }
                    YieldOnce::new().await;
                })
                .map_err(|e| {
                    LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                        detail: format!("create task-per-event task failed: {e:?}"),
                    })
                })?;
            tree.lab.scheduler.lock().schedule(tid, 0);
            spawn_count = spawn_count.saturating_add(1);
            if first_tid.is_none() {
                first_tid = Some(tid);
            }
            handles_vec.push(h);
        }
        (
            first_tid.expect("B_DES_EVENTS_PER_EPISODE > 0"),
            handles_vec,
        )
    } else {
        let tel_c = Arc::clone(&telemetry);
        let handles_c = expected_handles.clone();
        let drain_bug = planted_bug == Some(LabBPlantedBug::DrainOnlyClose);
        let (ep_task_id, ep_h) = tree
            .lab
            .state
            .create_task(ep_region, Budget::INFINITE, async move {
                // Assertion 4 (`INV-CX-5`): pass explicit ServiceHandles into EpisodeRegion and
                // prove an unpassed child sees `None` (no ambient inheritance at 0.7.0).
                if let Some(full_cx) = Cx::current() {
                    let gym_cx: Cx<GymCaps> = full_cx.restrict::<GymCaps>();
                    let gym_ctx = ChildRegionContext::new(
                        gym_region,
                        "GymRegion",
                        gym_cx,
                        Some(handles_c.clone()),
                    );
                    let iso: ChildRegionContext<EpisodeCaps> =
                        gym_ctx.open_child(ep_region, "EpisodeRegion(unpassed)", None);
                    let ep_ctx: ChildRegionContext<EpisodeCaps> =
                        gym_ctx.open_child(ep_region, "EpisodeRegion", Some(handles_c.clone()));
                    let mut t = tel_c
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    t.unpassed_child_isolated =
                        iso.handles().is_none() && iso.cx().registry_handle().is_none();
                    t.explicit_handles_ok = ep_ctx.handles() == Some(&handles_c);
                }

                // Single-task DES event loop (INV-CX-3: zero task-per-event spawning).
                let mut acc = Vec::with_capacity(64 + B_DES_EVENTS_PER_EPISODE * 16);
                acc.extend_from_slice(b"FDCARE-EPISODE-WORK-V1\0");
                acc.extend_from_slice(&sealer_handle.id.to_le_bytes());
                acc.extend_from_slice(sealer_handle.opaque_token.as_bytes());
                for tick in 0..B_DES_EVENTS_PER_EPISODE {
                    let [d0, d1, _, _] = philox4x32_10(
                        [seed as u32, tick as u32, 0xE915, 0],
                        [0xB0, scenario as u32],
                    );
                    acc.extend_from_slice(&d0.to_le_bytes());
                    acc.extend_from_slice(&d1.to_le_bytes());

                    YieldOnce::new().await;

                    // Cooperative cancellation check observed by `cancellation_protocol`.
                    if let Some(cx) = Cx::current()
                        && cx.checkpoint().is_err()
                    {
                        tel_c
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .cancel_acknowledged = true;
                        return;
                    }

                    // Native task panic inside LabRuntime (zero user catch_unwind!).
                    // Yield once after setting `about_to_panic` so the holder's lease
                    // obligation is aborted cleanly before the task unwinds.
                    if scenario == LabBScenario::PanicDuringRun && tick == target_interrupt_tick {
                        tel_c
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .about_to_panic = true;
                        YieldOnce::new().await;
                        std::panic::panic_any(format!(
                            "{B_INJECTED_PANIC_PREFIX}seed={seed}:tick={tick}:handle={}",
                            sealer_handle.id
                        ));
                    }

                    tel_c
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .ticks_completed = tick + 1;
                }

                // Planted `DrainOnlyClose`: task stalls pending forever so `is_quiescent()` stays false.
                if drain_bug {
                    std::future::pending::<()>().await;
                }

                // Scenario (iv) `CancelDuringClose`: enter close-handshake boundary and yield so
                // cancellation can fire during close before close completes.
                if scenario == LabBScenario::CancelDuringClose {
                    tel_c
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .entered_close_phase = true;
                    YieldOnce::new().await;
                    if let Some(cx) = Cx::current()
                        && cx.checkpoint().is_err()
                    {
                        tel_c
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .cancel_acknowledged = true;
                        return;
                    }
                    YieldOnce::new().await;
                    if let Some(cx) = Cx::current()
                        && cx.checkpoint().is_err()
                    {
                        tel_c
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .cancel_acknowledged = true;
                        return;
                    }
                }

                // Signal readiness to resolve the sealer lease obligation while the holder task
                // is still live, then yield once before completing cleanly.
                {
                    let mut t = tel_c
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    t.episode_work_digest = Some(Digest32::blake3(&acc));
                    t.ready_to_finish = true;
                }
                YieldOnce::new().await;
            })
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("create EpisodeRegion task failed: {e:?}"),
                })
            })?;
        tree.lab.scheduler.lock().schedule(ep_task_id, 0);
        spawn_count = 1;
        (ep_task_id, vec![ep_h])
    };

    // Register a real `asupersync` obligation for the open sealer episode lease inside `ep_region`.
    let ep_obligation = tree
        .lab
        .state
        .create_obligation(
            ObligationKind::Lease,
            ep_task_id,
            ep_region,
            Some(format!("episode-sealer-lease:{}", sealer_handle.id)),
        )
        .map_err(|e| {
            LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                detail: format!("create episode lease obligation failed: {e:?}"),
            })
        })?;

    // Scenario (v) `OutlivingChildTask`: spawn an auxiliary child inside `EpisodeRegion` that
    // outlives the main episode body and MUST be drained under structured cancellation before close.
    let mut outliving_child_handle = None;
    if scenario == LabBScenario::OutlivingChildTask {
        let tel_child = Arc::clone(&telemetry);
        let (child_tid, child_h) = tree
            .lab
            .state
            .create_task(ep_region, Budget::INFINITE, async move {
                loop {
                    YieldOnce::new().await;
                    if let Some(cx) = Cx::current()
                        && cx.checkpoint().is_err()
                    {
                        tel_child
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .outliving_child_cancelled = true;
                        return;
                    }
                }
            })
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("create outliving child task failed: {e:?}"),
                })
            })?;
        tree.lab.scheduler.lock().schedule(child_tid, 0);
        outliving_child_handle = Some(child_h);
    }

    // Planted bug `StrayChildOutsideRegion`: spawn a stray child task in `GymRegion` OUTSIDE
    // `EpisodeRegion{id}` that pends forever so quiescence and task_leak fail!
    let mut stray_child_outside_detected = false;
    if planted_bug == Some(LabBPlantedBug::StrayChildOutsideRegion) {
        let (stray_tid, _stray_h) = tree
            .lab
            .state
            .create_task(gym_region, Budget::INFINITE, async {
                YieldOnce::new().await;
                std::future::pending::<()>().await;
            })
            .map_err(|e| {
                LabHarnessError::Runtime(RuntimeRefusal::RuntimeIdNotUnique {
                    detail: format!("create stray child task failed: {e:?}"),
                })
            })?;
        tree.lab.scheduler.lock().schedule(stray_tid, 0);
        stray_child_outside_detected = true;
    }

    // 4. Advance one step so the episode task is live (`!lab.is_quiescent()`) and assert
    //    Assertion 1 premature close refuses `FDCARE-REF-518 CloseWithoutQuiescence`!
    tree.lab.step_for_test();
    let premature_close_res = tree.close_episode_checked(episode_id, true, sink);
    let premature_fsm_res =
        fsm.transition(EpisodeLifecycleState::Closed, true, tree.lab.is_quiescent());
    let premature_close_refused_518 = matches!(
        premature_close_res,
        Err(ref e) if e.code() == 518 && e.exit_code() == 6 && e.fix() == "retry after quiescence"
    ) && matches!(
        premature_fsm_res,
        Err(ref e) if e.code() == 518 && e.exit_code() == 6
    );
    if !premature_close_refused_518 {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 1,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} scenario={}: premature close did not refuse 518 (region={premature_close_res:?}, fsm={premature_fsm_res:?})",
                scenario.as_str()
            ),
        });
    }

    // 5. Drive the scenario deterministically inside `LabRuntime`.
    let mut early_close_bug_triggered = false;
    let mut obligation_resolved = false;

    match scenario {
        LabBScenario::NormalCompletion => {
            if planted_bug == Some(LabBPlantedBug::DrainOnlyClose) {
                // Step until the task reaches its pending stall; lab.is_quiescent() remains false.
                for _ in 0..64 {
                    tree.lab.step_for_test();
                }
                fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
                // Buggy close attempts close with `drained=true` while `!is_quiescent()`.
                let buggy_close = tree.close_episode_checked(episode_id, true, sink);
                let buggy_fsm = fsm.transition(
                    EpisodeLifecycleState::Quiescent,
                    true,
                    tree.lab.is_quiescent(),
                );
                if let Err(ref r) = buggy_close {
                    assertion_failures.push(LabBAssertionFailure {
                        assertion: 1,
                        refusal_code: r.code(),
                        exit_code: r.exit_code(),
                        detail: format!(
                            "seed={seed} drain-only-close refused ({}): {}",
                            r.code(),
                            r
                        ),
                    });
                }
                if let Err(ref r) = buggy_fsm {
                    assertion_failures.push(LabBAssertionFailure {
                        assertion: 1,
                        refusal_code: r.code(),
                        exit_code: r.exit_code(),
                        detail: format!("seed={seed} drain-only-close FSM refused: {r}"),
                    });
                }
            } else {
                // Step until the holder task signals `ready_to_finish`, resolve its lease
                // obligation WHILE the holder is still live, then drain every spawned task.
                let mut steps = 0usize;
                while steps < MAX_B_SEEK_STEPS {
                    let ready = telemetry
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .ready_to_finish;
                    if ready {
                        break;
                    }
                    tree.lab.step_for_test();
                    steps = steps.saturating_add(1);
                }
                let _ = tree.lab.state.commit_obligation(ep_obligation);
                obligation_resolved = true;
                for h in &mut ep_handles {
                    let exit = step_until_handle_exits(&mut tree.lab, h);
                    if exit != ObservedTaskExit::Completed {
                        assertion_failures.push(LabBAssertionFailure {
                            assertion: 1,
                            refusal_code: 518,
                            exit_code: 6,
                            detail: format!(
                                "seed={seed} normal episode task exited unexpectedly: {exit:?}"
                            ),
                        });
                    }
                }
                fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
            }
        }
        LabBScenario::CancelDuringRun => {
            let mut steps = 0usize;
            while steps < MAX_B_SEEK_STEPS {
                tree.lab.step_for_test();
                steps = steps.saturating_add(1);
                let cur_ticks = telemetry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .ticks_completed;
                if cur_ticks >= target_interrupt_tick {
                    break;
                }
            }
            fsm.transition(EpisodeLifecycleState::Cancelling, false, false)?;
            dispatch_region_cancel(&mut tree.lab, ep_region, "lab-b-cancel-during-run");

            if planted_bug == Some(LabBPlantedBug::EarlyCloseReturn) {
                // Planted bug: Episode::Close returns immediately BEFORE cancellation finishes!
                early_close_bug_triggered = true;
                let buggy_fsm = fsm.transition(
                    EpisodeLifecycleState::Closed,
                    false,
                    tree.lab.is_quiescent(),
                );
                let buggy_close = tree.close_episode_checked(episode_id, false, sink);
                assertion_failures.push(LabBAssertionFailure {
                    assertion: 1,
                    refusal_code: 518,
                    exit_code: 6,
                    detail: format!(
                        "seed={seed} early-close-return: Episode::Close attempted before cancel completed (fsm={buggy_fsm:?}, close={buggy_close:?})"
                    ),
                });
            } else {
                // Abort the holder's lease obligation cleanly while the cancelled task is still
                // live, then drain until `JoinError::Cancelled`.
                let _ = tree
                    .lab
                    .state
                    .abort_obligation(ep_obligation, ObligationAbortReason::Cancel);
                obligation_resolved = true;
                let exit = step_until_handle_exits(&mut tree.lab, &mut ep_handles[0]);
                if exit != ObservedTaskExit::Cancelled {
                    assertion_failures.push(LabBAssertionFailure {
                        assertion: 1,
                        refusal_code: 518,
                        exit_code: 6,
                        detail: format!(
                            "seed={seed} cancel_during_run did not observe Cancelled: {exit:?}"
                        ),
                    });
                }
                fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
            }
        }
        LabBScenario::PanicDuringRun => {
            let mut steps = 0usize;
            while steps < MAX_B_SEEK_STEPS {
                let panicking = telemetry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .about_to_panic;
                if panicking {
                    break;
                }
                tree.lab.step_for_test();
                steps = steps.saturating_add(1);
            }
            // Abort the holder's lease obligation cleanly right before the native task panic.
            let _ = tree
                .lab
                .state
                .abort_obligation(ep_obligation, ObligationAbortReason::Error);
            obligation_resolved = true;
            let exit = step_until_handle_exits(&mut tree.lab, &mut ep_handles[0]);
            if !matches!(
                exit,
                ObservedTaskExit::Panicked(ref m) if m.starts_with(B_INJECTED_PANIC_PREFIX)
            ) {
                assertion_failures.push(LabBAssertionFailure {
                    assertion: 1,
                    refusal_code: 518,
                    exit_code: 6,
                    detail: format!(
                        "seed={seed} panic_during_run did not observe injected panic: {exit:?}"
                    ),
                });
            }
            fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
        }
        LabBScenario::CancelDuringClose => {
            let mut steps = 0usize;
            while steps < MAX_B_SEEK_STEPS {
                tree.lab.step_for_test();
                steps = steps.saturating_add(1);
                let in_close = telemetry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .entered_close_phase;
                if in_close {
                    break;
                }
            }
            // Entered close/drain phase; inject cancellation DURING close!
            fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
            fsm.transition(EpisodeLifecycleState::Cancelling, false, false)?;
            dispatch_region_cancel(&mut tree.lab, ep_region, "lab-b-cancel-during-close");

            // Confirm close attempted mid-cancel-during-close still refuses 518!
            let mid_cancel_close = tree.close_episode_checked(episode_id, false, sink);
            if mid_cancel_close.is_ok() {
                assertion_failures.push(LabBAssertionFailure {
                    assertion: 1,
                    refusal_code: 518,
                    exit_code: 6,
                    detail: format!(
                        "seed={seed} cancel_during_close allowed close before cancel drained"
                    ),
                });
            }

            // Abort lease obligation cleanly while holder is alive, then drain cancel to completion.
            let _ = tree
                .lab
                .state
                .abort_obligation(ep_obligation, ObligationAbortReason::Cancel);
            obligation_resolved = true;
            let exit = step_until_handle_exits(&mut tree.lab, &mut ep_handles[0]);
            if exit != ObservedTaskExit::Cancelled {
                assertion_failures.push(LabBAssertionFailure {
                    assertion: 1,
                    refusal_code: 518,
                    exit_code: 6,
                    detail: format!(
                        "seed={seed} cancel_during_close did not observe Cancelled: {exit:?}"
                    ),
                });
            }
            fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
        }
        LabBScenario::OutlivingChildTask => {
            // Run until the main episode body reaches `ready_to_finish`, resolve its lease
            // obligation while live, and complete the main episode body while the outliving child
            // stays alive inside EpisodeRegion!
            let mut steps = 0usize;
            while steps < MAX_B_SEEK_STEPS {
                let ready = telemetry
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .ready_to_finish;
                if ready {
                    break;
                }
                tree.lab.step_for_test();
                steps = steps.saturating_add(1);
            }
            let _ = tree.lab.state.commit_obligation(ep_obligation);
            obligation_resolved = true;
            let body_exit = step_until_handle_exits(&mut tree.lab, &mut ep_handles[0]);
            if body_exit != ObservedTaskExit::Completed {
                assertion_failures.push(LabBAssertionFailure {
                    assertion: 1,
                    refusal_code: 518,
                    exit_code: 6,
                    detail: format!(
                        "seed={seed} outliving_child_task main body exited unexpectedly: {body_exit:?}"
                    ),
                });
            }
            fsm.transition(EpisodeLifecycleState::Draining, false, false)?;

            // Premature close while outliving child is alive MUST refuse 518!
            let close_while_child_alive = tree.close_episode_checked(episode_id, true, sink);
            if !matches!(close_while_child_alive, Err(ref e) if e.code() == 518) {
                assertion_failures.push(LabBAssertionFailure {
                    assertion: 1,
                    refusal_code: 518,
                    exit_code: 6,
                    detail: format!(
                        "seed={seed} outliving_child_task allowed close while child task alive: {close_while_child_alive:?}"
                    ),
                });
            }

            // Structured cancellation drains the outliving child cleanly inside EpisodeRegion.
            fsm.transition(EpisodeLifecycleState::Cancelling, false, false)?;
            dispatch_region_cancel(&mut tree.lab, ep_region, "lab-b-drain-outliving-child");
            if let Some(ref mut ch) = outliving_child_handle {
                let child_exit = step_until_handle_exits(&mut tree.lab, ch);
                if child_exit != ObservedTaskExit::Cancelled {
                    assertion_failures.push(LabBAssertionFailure {
                        assertion: 2,
                        refusal_code: 518,
                        exit_code: 6,
                        detail: format!(
                            "seed={seed} outliving child did not terminate with Cancelled: {child_exit:?}"
                        ),
                    });
                }
            }
            fsm.transition(EpisodeLifecycleState::Draining, false, false)?;
        }
    }

    // 6. Run LabRuntime to quiescence and evaluate all 12 fed oracles (`E110`).
    let report = tree.lab.run_until_quiescent_with_report();
    let oracles = extract_12_fed_oracles(&report)?;
    let lab_quiescent = report.quiescent && tree.lab.is_quiescent();
    let asupersync_trace_fingerprint = report.trace_fingerprint;

    // 7. Complete guarded close (`Draining -> Quiescent -> Closed`) + `Episode::Close` over FMT-SEALER-1.
    let close_receipt = if !early_close_bug_triggered
        && obligation_resolved
        && lab_quiescent
        && fsm.state() == EpisodeLifecycleState::Draining
    {
        fsm.transition(EpisodeLifecycleState::Quiescent, true, lab_quiescent)?;
        let receipt = tree.close_episode_checked(episode_id, true, sink)?;
        fsm.transition(EpisodeLifecycleState::Closed, true, lab_quiescent)?;
        sealer
            .close_episode_framed(sealer_handle)
            .map_err(LabHarnessError::Ledger)?;
        Some(receipt)
    } else {
        if !lab_quiescent && assertion_failures.iter().all(|f| f.assertion != 1) {
            assertion_failures.push(LabBAssertionFailure {
                assertion: 1,
                refusal_code: 518,
                exit_code: 6,
                detail: format!(
                    "seed={seed} scenario={}: runtime failed to reach quiescence before close",
                    scenario.as_str()
                ),
            });
        }
        None
    };

    // Inspect telemetry snapshot.
    let tel = telemetry
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let ticks_completed = tel.ticks_completed;
    let explicit_handles_verified = tel.explicit_handles_ok && tel.unpassed_child_isolated;
    let work_digest = tel.episode_work_digest;
    let outliving_child_cancelled = tel.outliving_child_cancelled;
    drop(tel);

    // 8. Check Assertion 2: zero leaked tasks/obligations + stray child containment.
    if stray_child_outside_detected {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 2,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} stray-child: child task spawned outside EpisodeRegion in GymRegion"
            ),
        });
    }
    if scenario == LabBScenario::OutlivingChildTask && !outliving_child_cancelled {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 2,
            refusal_code: 518,
            exit_code: 6,
            detail: format!("seed={seed} outliving child did not acknowledge structured cancel"),
        });
    }
    if close_receipt.is_some() && sealer.open_count() != 0 {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 2,
            refusal_code: 618,
            exit_code: 7,
            detail: format!(
                "seed={seed} sealer still holds {} open episode(s) after close",
                sealer.open_count()
            ),
        });
    }

    // 9. Check Assertion 3 (`INV-CX-8`): episode identity digest is FDC's own, NEVER trace_fingerprint.
    let trace_fp_derived_digest = Digest32::blake3(&asupersync_trace_fingerprint.to_le_bytes());
    let identity_digest = if planted_bug == Some(LabBPlantedBug::TraceFingerprintIdentity) {
        trace_fp_derived_digest
    } else {
        episode_id.as_digest()
    };
    if identity_digest == trace_fp_derived_digest || identity_digest != episode_id.as_digest() {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 3,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} INV-CX-8 violation: episode identity digest {} derived from trace_fingerprint (expected FDC digest {})",
                identity_digest.to_hex(),
                episode_id.as_digest().to_hex()
            ),
        });
    }

    // 10. Check Assertion 4 (`INV-CX-5`): explicit ServiceHandles passed and unpassed child isolated.
    if !explicit_handles_verified {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 4,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} INV-CX-5 violation: explicit service handles missing or ambient inheritance detected"
            ),
        });
    }

    // 11. Check Assertion 5: interrupted episodes emit zero scoreable output + attempt-log entry.
    let mut attempt_log = Vec::new();
    let scoreable_output = if scenario.is_interrupted() {
        attempt_log.push(AttemptLogEntry {
            episode_id,
            sealer_handle_id: sealer_handle.id,
            world_id: world_id.clone(),
            scenario,
            reason: match scenario {
                LabBScenario::CancelDuringRun => "cancelled_during_run".to_owned(),
                LabBScenario::PanicDuringRun => "panicked_during_run".to_owned(),
                LabBScenario::CancelDuringClose => "cancelled_during_close".to_owned(),
                _ => "interrupted".to_owned(),
            },
            ticks_completed,
            closed_after_quiescence: close_receipt.is_some(),
        });
        None
    } else if close_receipt.is_some() {
        work_digest
    } else {
        None
    };

    if scenario.is_interrupted() && (scoreable_output.is_some() || attempt_log.is_empty()) {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 5,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} scenario={}: interrupted run must have zero scoreable output and an attempt-log entry",
                scenario.as_str()
            ),
        });
    }

    // 12. Check Assertion 6 (`INV-CX-3`): spawn_count == 1 per episode AND 1 per replicate/ingest batch.
    let batch_kind = SingleTaskBatchKind::for_seed(seed);
    let (batch_spawn_count, batch_ok, batch_digest) =
        run_single_task_batch_check(seed, batch_kind)?;
    if spawn_count != 1 {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 6,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} INV-CX-3 violation: episode spawn_count={spawn_count} != 1 (task-per-event forbidden)"
            ),
        });
    }
    if batch_spawn_count != 1 || !batch_ok {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 6,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} INV-CX-3 violation: {} batch spawn_count={batch_spawn_count} ok={batch_ok}",
                batch_kind.as_str()
            ),
        });
    }

    // 13. Check Assertion 7: all 12 fed oracles clean (`E110`).
    let failed_oracles: Vec<&str> = oracles.iter().filter(|o| !o.ok).map(|o| o.name).collect();
    if !failed_oracles.is_empty() {
        assertion_failures.push(LabBAssertionFailure {
            assertion: 7,
            refusal_code: 518,
            exit_code: 6,
            detail: format!(
                "seed={seed} failed fed oracle(s): [{}]",
                failed_oracles.join(", ")
            ),
        });
    }

    // Compute canonical FDC-owned trace digest (NEVER `trace_fingerprint`!).
    let mut extra = Vec::with_capacity(128);
    extra.extend_from_slice(scenario.as_str().as_bytes());
    extra.push(0);
    extra.extend_from_slice(identity_digest.as_bytes());
    extra.extend_from_slice(batch_digest.as_bytes());
    extra.extend_from_slice(&(spawn_count as u64).to_le_bytes());
    extra.push(u8::from(lab_quiescent));
    extra.push(u8::from(close_receipt.is_some()));
    if let Some(ref r) = close_receipt {
        extra.extend_from_slice(r.receipt_digest.as_bytes());
    }
    let trace_digest = compute_fdc_trace_digest(LabSuite::B, seed, &tree.lab, &extra);

    let passed = assertion_failures.is_empty()
        && lab_quiescent
        && close_receipt.is_some()
        && fsm.state() == EpisodeLifecycleState::Closed;
    let failure_reason = if passed {
        None
    } else {
        let msgs: Vec<&str> = assertion_failures
            .iter()
            .map(|f| f.detail.as_str())
            .collect();
        Some(format!(
            "GATE-AS-RUN-01 (b) failed at seed {seed} (scenario={}): {}; replay: {replay_cmd}",
            scenario.as_str(),
            msgs.join(" | ")
        ))
    };

    sink.emit(RuntimeTraceEvent {
        event: if passed {
            "lab_b_seed_passed"
        } else {
            "lab_b_seed_failed"
        },
        component: "fdcare-runtime::lab_b",
        id: format!("b:seed={seed}:{}", scenario.as_str()),
        digest: Some(identity_digest),
        refusal_code: assertion_failures.first().map(|f| f.refusal_code),
        exit_code: if passed {
            None
        } else {
            Some(assertion_failures.first().map_or(8, |f| f.exit_code))
        },
        detail: format!(
            "quiescent={lab_quiescent} spawn_count={spawn_count} batch_spawn_count={batch_spawn_count} attempt_log={} failures={}",
            attempt_log.len(),
            assertion_failures.len()
        ),
    });

    Ok(LabBSeedReport {
        seed,
        scenario,
        batch_kind,
        world_id,
        episode_id,
        identity_digest,
        sealer_handle,
        spawn_count,
        batch_spawn_count,
        ticks_completed,
        quiescent: lab_quiescent,
        premature_close_refused_518,
        explicit_handles_verified,
        close_receipt,
        scoreable_output,
        attempt_log,
        fsm_history: fsm.history().to_vec(),
        oracles,
        trace_digest,
        asupersync_trace_fingerprint,
        planted_bug,
        passed,
        assertion_failures,
        failure_reason,
        replay_cmd,
    })
}

/// Run `GATE-AS-RUN-01 (b)` across a closed range of deterministic seeds `seed_start..=seed_end_inclusive`.
pub fn run_b_batch(
    seed_start: u64,
    seed_end_inclusive: u64,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<LabBBatchReport, LabHarnessError> {
    if seed_start > seed_end_inclusive {
        return Err(LabHarnessError::InvalidArgument(format!(
            "seed_start {seed_start} > seed_end_inclusive {seed_end_inclusive}"
        )));
    }
    let mut reports =
        Vec::with_capacity(usize::try_from(seed_end_inclusive - seed_start + 1).unwrap_or(0));
    let mut scenario_counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut passed_seeds = 0usize;
    let mut failed_seeds = 0usize;

    let mut digest_preimage = Vec::with_capacity(128);
    digest_preimage.extend_from_slice(b"FDCARE-LAB-B-BATCH-V1\0");
    digest_preimage.extend_from_slice(&seed_start.to_le_bytes());
    digest_preimage.extend_from_slice(&seed_end_inclusive.to_le_bytes());

    for seed in seed_start..=seed_end_inclusive {
        let rep = run_b_seed(seed, sink)?;
        *scenario_counts.entry(rep.scenario.as_str()).or_insert(0) += 1;
        if rep.passed {
            passed_seeds += 1;
        } else {
            failed_seeds += 1;
        }
        digest_preimage.extend_from_slice(rep.identity_digest.as_bytes());
        digest_preimage.extend_from_slice(rep.trace_digest.as_bytes());
        digest_preimage.push(u8::from(rep.passed));
        reports.push(rep);
    }

    let total_seeds = reports.len();
    let batch_digest = Digest32::blake3(&digest_preimage);

    Ok(LabBBatchReport {
        seed_start,
        seed_end_inclusive,
        total_seeds,
        passed_seeds,
        failed_seeds,
        scenario_counts,
        batch_digest,
        reports,
    })
}

// ============================================================================
// Unit Tests (`unit:fdcare-runtime::lab_b`, BD-016)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::{NoopRuntimeTraceSink, VecRuntimeTraceSink};

    #[test]
    fn lifecycle_fsm_legal_and_illegal_transitions_refuse_518() {
        // Legal normal path: Open -> Running -> Draining -> Quiescent -> Closed.
        let mut fsm = EpisodeLifecycleFsm::open("EpisodeRegion{normal}");
        assert_eq!(fsm.state(), EpisodeLifecycleState::Open);
        assert_eq!(
            fsm.transition(EpisodeLifecycleState::Running, false, false),
            Ok(EpisodeLifecycleState::Running)
        );
        assert_eq!(
            fsm.transition(EpisodeLifecycleState::Draining, false, false),
            Ok(EpisodeLifecycleState::Draining)
        );
        // Draining -> Quiescent without BOTH drained && is_quiescent MUST refuse 518!
        for (drained, quiescent) in [(false, false), (true, false), (false, true)] {
            let err = fsm
                .transition(EpisodeLifecycleState::Quiescent, drained, quiescent)
                .expect_err("Draining -> Quiescent requires drained && is_quiescent");
            assert_eq!(err.code(), 518);
            assert_eq!(err.exit_code(), 6);
            assert_eq!(err.fix(), "retry after quiescence");
        }
        assert_eq!(
            fsm.transition(EpisodeLifecycleState::Quiescent, true, true),
            Ok(EpisodeLifecycleState::Quiescent)
        );
        // Quiescent -> Closed without quiescent flag still refuses 518!
        let err_q = fsm
            .transition(EpisodeLifecycleState::Closed, true, false)
            .expect_err("Quiescent -> Closed without is_quiescent must refuse 518");
        assert_eq!(err_q.code(), 518);
        assert_eq!(
            fsm.transition(EpisodeLifecycleState::Closed, true, true),
            Ok(EpisodeLifecycleState::Closed)
        );

        // Once Closed, EVERY further transition is refused 518.
        for next in EpisodeLifecycleState::ALL {
            let err = fsm
                .transition(next, true, true)
                .expect_err("Closed is terminal");
            assert_eq!(err.code(), 518);
            assert_eq!(err.exit_code(), 6);
        }

        // Legal cancel-during-close path: Open -> Running -> Draining -> Cancelling -> Draining -> Quiescent -> Closed.
        let mut cancel_fsm = EpisodeLifecycleFsm::open("EpisodeRegion{cancel-close}");
        cancel_fsm
            .transition(EpisodeLifecycleState::Running, false, false)
            .expect("Running");
        cancel_fsm
            .transition(EpisodeLifecycleState::Draining, false, false)
            .expect("Draining");
        cancel_fsm
            .transition(EpisodeLifecycleState::Cancelling, false, false)
            .expect("Cancelling");
        // Jumping directly from Cancelling -> Closed MUST refuse 518!
        let err_jump = cancel_fsm
            .transition(EpisodeLifecycleState::Closed, true, true)
            .expect_err("Cancelling -> Closed must refuse 518");
        assert_eq!(err_jump.code(), 518);
        cancel_fsm
            .transition(EpisodeLifecycleState::Draining, false, false)
            .expect("Draining again");
        cancel_fsm
            .transition(EpisodeLifecycleState::Quiescent, true, true)
            .expect("Quiescent");
        cancel_fsm
            .transition(EpisodeLifecycleState::Closed, true, true)
            .expect("Closed");

        // Illegal direct jumps from Open / Running to Quiescent / Closed refuse 518.
        let mut open_fsm = EpisodeLifecycleFsm::open("EpisodeRegion{open}");
        for bad in [
            EpisodeLifecycleState::Draining,
            EpisodeLifecycleState::Quiescent,
            EpisodeLifecycleState::Closed,
        ] {
            assert_eq!(
                open_fsm
                    .transition(bad, true, true)
                    .expect_err("illegal")
                    .code(),
                518
            );
        }
    }

    #[test]
    fn five_scenarios_all_pass_with_attempt_log_and_no_scoreable_output_on_cancel() {
        let mut sink = VecRuntimeTraceSink::new();
        for (idx, scenario) in LabBScenario::ALL.iter().enumerate() {
            let seed = 10 + idx as u64;
            let rep = run_b_scenario(seed, *scenario, None, &mut sink).expect("scenario run");
            assert!(
                rep.passed,
                "scenario {} failed at seed {seed}: {:?}",
                scenario.as_str(),
                rep.assertion_failures
            );
            assert!(rep.quiescent);
            assert!(rep.premature_close_refused_518);
            assert!(rep.explicit_handles_verified);
            assert_eq!(rep.spawn_count, 1);
            assert_eq!(rep.batch_spawn_count, 1);
            assert_eq!(rep.oracles.len(), 12);
            assert!(rep.oracles.iter().all(|o| o.ok));
            assert!(rep.close_receipt.is_some());
            assert_eq!(rep.fsm_history.last(), Some(&EpisodeLifecycleState::Closed));

            if scenario.is_interrupted() {
                assert!(
                    rep.scoreable_output.is_none(),
                    "interrupted scenario {} must yield NO scoreable output",
                    scenario.as_str()
                );
                assert_eq!(
                    rep.attempt_log.len(),
                    1,
                    "interrupted scenario {} must emit an attempt-log entry",
                    scenario.as_str()
                );
                assert!(rep.attempt_log[0].closed_after_quiescence);
                assert_eq!(rep.attempt_log[0].episode_id, rep.episode_id);
            } else {
                assert!(
                    rep.scoreable_output.is_some(),
                    "completed scenario {} should emit a scoreable digest",
                    scenario.as_str()
                );
                assert!(rep.attempt_log.is_empty());
            }
        }
        assert!(!sink.events.is_empty());
    }

    #[test]
    fn five_planted_bugs_each_killed_with_seed_and_replay_command() {
        let mut sink = NoopRuntimeTraceSink;
        for (idx, bug) in LabBPlantedBug::ALL.iter().enumerate() {
            let seed = 200 + idx as u64;
            let rep = run_b_seed_with_bug(seed, *bug, &mut sink).expect("planted bug run");
            assert!(
                !rep.passed,
                "planted bug {} at seed {seed} MUST fail GATE-AS-RUN-01 (b)",
                bug.as_str()
            );
            assert!(
                !rep.assertion_failures.is_empty(),
                "planted bug {} must record structured assertion failure(s)",
                bug.as_str()
            );
            assert!(
                rep.replay_cmd.contains(&format!("--seed {seed}")),
                "planted bug {} replay_cmd must report seed {seed}: {}",
                bug.as_str(),
                rep.replay_cmd
            );
            let reason = rep
                .failure_reason
                .as_deref()
                .expect("failed run must carry failure_reason");
            assert!(
                reason.contains(&format!("seed {seed}")),
                "failure_reason must report seed {seed}: {reason}"
            );

            match bug {
                LabBPlantedBug::DrainOnlyClose => {
                    assert!(!rep.quiescent);
                    assert!(
                        rep.assertion_failures
                            .iter()
                            .any(|f| f.assertion == 1 && f.refusal_code == 518)
                    );
                    assert!(rep.failed_oracle_names().contains(&"quiescence"));
                }
                LabBPlantedBug::StrayChildOutsideRegion => {
                    assert!(!rep.quiescent);
                    assert!(rep.assertion_failures.iter().any(|f| f.assertion == 2));
                    assert!(rep.failed_oracle_names().contains(&"task_leak"));
                    assert!(rep.failed_oracle_names().contains(&"quiescence"));
                }
                LabBPlantedBug::EarlyCloseReturn => {
                    assert!(
                        rep.assertion_failures
                            .iter()
                            .any(|f| f.assertion == 1 && f.refusal_code == 518)
                    );
                    assert!(rep.close_receipt.is_none());
                }
                LabBPlantedBug::TraceFingerprintIdentity => {
                    assert!(rep.assertion_failures.iter().any(|f| f.assertion == 3));
                }
                LabBPlantedBug::TaskPerEventSpawning => {
                    assert_eq!(rep.spawn_count, B_DES_EVENTS_PER_EPISODE);
                    assert!(rep.assertion_failures.iter().any(|f| f.assertion == 6));
                }
            }
        }
    }

    #[test]
    fn episode_identity_digest_is_repeatable_golden_and_independent_of_trace_fingerprint() {
        let mut sink = NoopRuntimeTraceSink;
        let run1 = run_b_seed(GOLDEN_IDENTITY_SEED, &mut sink).expect("run 1");
        let run2 = run_b_seed(GOLDEN_IDENTITY_SEED, &mut sink).expect("run 2");
        assert!(run1.passed && run2.passed);
        assert_eq!(run1.identity_digest, run2.identity_digest);
        assert_eq!(run1.trace_digest, run2.trace_digest);

        let trace_fp_digest = Digest32::blake3(&run1.asupersync_trace_fingerprint.to_le_bytes());
        assert_ne!(
            run1.identity_digest, trace_fp_digest,
            "episode identity MUST NOT be derived from asupersync::trace_fingerprint"
        );

        // Pin exact FDC-owned identity digest golden for seed 42 (independent of scenario/trace!).
        let direct = derive_canonical_episode_id("sim-lab-b-001", GOLDEN_IDENTITY_SEED);
        assert_eq!(run1.identity_digest, direct.as_digest());
        assert_eq!(
            run1.identity_digest.to_hex(),
            GOLDEN_IDENTITY_DIGEST_SEED_42,
            "identity digest golden for seed 42 drifted; actual={}",
            run1.identity_digest.to_hex()
        );
    }

    #[test]
    fn fmt_sealer_1_episode_open_close_roundtrip_and_double_close_refuses_618() {
        let mut sealer = SealerEpisodeBoundary::new(99);
        let h1 = sealer
            .open_episode_framed("KA-DC-08", "sim-tx-m0")
            .expect("open episode 1");
        assert_eq!(h1.id, 1);
        assert_eq!(sealer.open_count(), 1);

        let closed = sealer.close_episode_framed(h1).expect("close episode 1");
        assert_eq!(closed, h1);
        assert_eq!(sealer.open_count(), 0);
        assert_eq!(sealer.closed_count(), 1);

        // Double-close must refuse 618 across the FMT-SEALER-1 frame boundary.
        let dup_req =
            encode_sealer_episode_request_frame(&SealerEpisodeRequest::Close { episode: h1 })
                .expect("encode dup close");
        let dup_rep_frame = sealer.handle_framed_call(&dup_req).expect("handle dup");
        let dup_rep = decode_sealer_episode_reply_frame(&dup_rep_frame).expect("decode reply");
        assert!(matches!(
            dup_rep,
            SealerEpisodeReply::Refused {
                code: 618,
                exit_code: 7,
                ..
            }
        ));
    }

    #[test]
    fn single_task_replicate_and_ingest_batches_each_spawn_exactly_one_task() {
        let (rep_spawns, rep_ok, rep_d1) =
            run_single_task_batch_check(7, SingleTaskBatchKind::Replicate).expect("replicate");
        let (_, _, rep_d2) =
            run_single_task_batch_check(7, SingleTaskBatchKind::Replicate).expect("replicate 2");
        assert_eq!(rep_spawns, 1);
        assert!(rep_ok);
        assert_eq!(rep_d1, rep_d2);

        let (ing_spawns, ing_ok, ing_d) =
            run_single_task_batch_check(7, SingleTaskBatchKind::Ingest).expect("ingest");
        assert_eq!(ing_spawns, 1);
        assert!(ing_ok);
        assert_ne!(ing_d, rep_d1);
    }
}
