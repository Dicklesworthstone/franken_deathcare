//! Canonical hand-written `FMT-SEALER-1` protocol types and codecs (plan §26.4, §26.16).
//!
//! Never uses `serde`. Every binary decode checks remaining input bounds **before**
//! allocating any `Vec` or `String` so arbitrary fuzz bytes cannot panic or OOM.
//!
//! **Static non-leakage guarantee (INV-P1):** No variant of [`SealerReply`] or any
//! transitively reachable reply struct contains seeds, truth members, sealed horizon `H`,
//! persona parameters, or canary answers.

#![forbid(unsafe_code)]

use std::error::Error;
use std::fmt;

use fdcare_core::ids::Digest32;

use crate::frame::{MAX_PAYLOAD_LEN, decode_frame, encode_frame};

/// `FDCARE-REF-618`: Sealer separation absent (family `GYM-SAFE`, exit `7`, §26.16).
pub const REFUSAL_SEALER_SEPARATION_ABSENT: u16 = 618;

/// `FDCARE-REF-524`: Capability not yet admitted on the active M0 allowlist (`SCOPE-VERIFY`, exit `8`).
pub const REFUSAL_CAPABILITY_UNAVAILABLE: u16 = 524;

/// Exit code for `GYM-SAFE` (`FDCARE-REF-618`).
pub const EXIT_SEALER_SEPARATION_ABSENT: u8 = 7;

/// Exit code for `SCOPE-VERIFY` (`FDCARE-REF-524`).
pub const EXIT_CAPABILITY_UNAVAILABLE: u8 = 8;

/// `FDCARE-REF-325`: Real closed (`AUTH-SAFE`, exit `7`): any request for a Real lane.
pub const REFUSAL_REAL_CLOSED: u16 = 325;

/// Exit code for `FDCARE-REF-325`.
pub const EXIT_REAL_CLOSED: u8 = 7;

/// Canonical fix command for `FDCARE-REF-325` (`registries/refusals.toml`).
pub const FIX_REAL_CLOSED: &str = "fdcare world list";

/// Whether a world selector names a Real lane, in any form the CLI or the decedent generator treats as one:
/// `real` or `prod`, alone or followed by `:`, `-` or `_`, or anything containing `production`, ignoring ASCII
/// case and surrounding whitespace. Every other selector keeps its existing handling; this classifies, it never
/// admits.
#[must_use]
pub fn is_real_world_id(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    ["real", "prod"].into_iter().any(|lane| {
        lower
            .strip_prefix(lane)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '-', '_']))
    }) || lower.contains("production")
}

/// Canonical fix command for `FDCARE-REF-618` (`registries/refusals.toml`, §26.16).
pub const FIX_SEALER_SEPARATION: &str = "fdcare doctor --component sealer";

/// Canonical fix hint for `FDCARE-REF-524` (`registries/refusals.toml`, §30.8).
pub const FIX_CAPABILITY_UNAVAILABLE: &str = "wait, or draft an amendment";

/// Maximum encoded length of a single string field inside a canonical message.
const MAX_FIELD_STRING_BYTES: usize = 64 * 1024;

/// Maximum count of defect strings inside a `HumanActOutcome::Returned` reply.
const MAX_DEFECT_LIST_LEN: usize = 256;

// Top-level WireMessage discriminants (explicit separation between client, admin, and reply).
const TAG_WIRE_CLIENT_CALL: u8 = 0x01;
const TAG_WIRE_ADMIN_CALL: u8 = 0x02;
const TAG_WIRE_REPLY: u8 = 0x03;

// SealerClientCall discriminants.
const TAG_CLIENT_ESTIMATE: u8 = 0x01;
const TAG_CLIENT_COMMIT: u8 = 0x02;
const TAG_CLIENT_STATUS: u8 = 0x03;
const TAG_CLIENT_RECEIPT: u8 = 0x04;
const TAG_CLIENT_EPISODE: u8 = 0x05;
const TAG_CLIENT_HUMAN_ACT: u8 = 0x06;
const TAG_CLIENT_CANARY_SCAN: u8 = 0x07;
const TAG_CLIENT_HEALTH: u8 = 0x08;

// EpisodeCtl discriminants.
const TAG_EPISODE_OPEN: u8 = 0x01;
const TAG_EPISODE_CLOSE: u8 = 0x02;

// SealerAdminCall discriminants.
const TAG_ADMIN_CAMPAIGN_OPEN: u8 = 0x01;
const TAG_ADMIN_CAMPAIGN_CLOSE: u8 = 0x02;

// SealerReply discriminants.
const TAG_REPLY_QUOTE: u8 = 0x01;
const TAG_REPLY_ADMITTED: u8 = 0x02;
const TAG_REPLY_STATUS: u8 = 0x03;
const TAG_REPLY_RECEIPT: u8 = 0x04;
const TAG_REPLY_EPISODE: u8 = 0x05;
const TAG_REPLY_HUMAN_ACT: u8 = 0x06;
const TAG_REPLY_CANARY: u8 = 0x07;
const TAG_REPLY_HEALTH: u8 = 0x08;
const TAG_REPLY_ADMIN: u8 = 0x09;
const TAG_REPLY_REFUSED: u8 = 0x0A;

// CoarseStatus discriminants.
const TAG_STATUS_QUEUED: u8 = 0x01;
const TAG_STATUS_RUNNING: u8 = 0x02;
const TAG_STATUS_COMPLETED: u8 = 0x03;
const TAG_STATUS_FAILED: u8 = 0x04;

// HumanActOutcome discriminants.
const TAG_HUMAN_ACT_PERFORMED: u8 = 0x01;
const TAG_HUMAN_ACT_RETURNED: u8 = 0x02;
const TAG_HUMAN_ACT_REFUSED: u8 = 0x03;
const TAG_HUMAN_ACT_PENDING: u8 = 0x04;

// CanaryVerdict discriminants.
const TAG_CANARY_CLEAN: u8 = 0x01;
const TAG_CANARY_QUARANTINED: u8 = 0x02;

/// Typed refusal returned by the sealer (`618` for separation/framing/wrong-socket;
/// `524` for M0-unimplemented capabilities on authorized calls).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SealerRefusal {
    pub code: u16,
    pub exit_code: u8,
    pub fix: String,
    pub reason: String,
}

impl SealerRefusal {
    /// Construct a canonical `FDCARE-REF-618` (`Sealer separation absent`, exit `7`,
    /// fix `fdcare doctor --component sealer`) refusal.
    #[must_use]
    pub fn separation_absent(reason: impl Into<String>) -> Self {
        Self {
            code: REFUSAL_SEALER_SEPARATION_ABSENT,
            exit_code: EXIT_SEALER_SEPARATION_ABSENT,
            fix: FIX_SEALER_SEPARATION.to_string(),
            reason: reason.into(),
        }
    }

    /// Construct a typed refusal for a valid, properly authenticated call whose capability
    /// is not yet admitted in the M0 skeleton (`FDCARE-REF-524`, exit `8`).
    #[must_use]
    pub fn capability_unavailable(call_name: &str) -> Self {
        Self {
            code: REFUSAL_CAPABILITY_UNAVAILABLE,
            exit_code: EXIT_CAPABILITY_UNAVAILABLE,
            fix: FIX_CAPABILITY_UNAVAILABLE.to_string(),
            reason: format!(
                "sealer capability '{call_name}' is unavailable in M0 skeleton (BD-010)"
            ),
        }
    }

    /// Construct `FDCARE-REF-325` (`Real closed`, exit `7`, fix `fdcare world list`) for an episode whose
    /// world selector names a Real lane. The selector itself is not echoed back.
    #[must_use]
    pub fn real_closed() -> Self {
        Self {
            code: REFUSAL_REAL_CLOSED,
            exit_code: EXIT_REAL_CLOSED,
            fix: FIX_REAL_CLOSED.to_string(),
            reason: "Real deployment is closed: the episode world names a Real lane".to_string(),
        }
    }
}

impl fmt::Display for SealerRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} (exit {}): {}; fix: {}",
            self.code, self.exit_code, self.reason, self.fix
        )
    }
}

impl Error for SealerRefusal {}

/// Opaque handle returned for an open Sim episode (§26.4, used by BD-016).
///
/// Intentionally carries only an opaque numeric id and keyed opaque digest — never a seed.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct EpisodeHandle {
    pub id: u64,
    pub opaque_token: Digest32,
}

/// Episode lifecycle request sent on the client socket (§26.4, §29.6).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EpisodeCtl {
    Open { task: String, world: String },
    Close { episode: EpisodeHandle },
}

/// Sim human-act request sent on the client socket (§26.4, §27.7).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HumanActRequest {
    pub act: String,
    pub subject_digest: Digest32,
    pub packet_digest: Digest32,
    pub occurrence: String,
    pub at_micros: i64,
}

/// Outcome returned by the sealer's Sim `HumanActModel` (§26.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum HumanActOutcome {
    Performed { at_micros: i64, act_ref: Digest32 },
    Returned { defects: Vec<String> },
    Refused { code: u16, reason: String },
    Pending,
}

/// Coarse status of a confirmation request (§26.4).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CoarseStatus {
    Queued,
    Running,
    Completed,
    Failed,
}

/// Non-secret summary of a confirmation receipt (§26.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReceiptSummary {
    pub request: String,
    pub receipt_digest: Digest32,
    pub admitted: bool,
}

/// Canary-scan verdict (§26.4: never names the canary).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum CanaryVerdict {
    Clean,
    Quarantined { code: u16 },
}

/// Calls permitted on the **client** Unix socket (mode `0660`, non-sealer uid only; §26.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SealerClientCall {
    Estimate { policy: Digest32, task: String },
    Commit { request_id: String, payload_digest: Digest32 },
    Status { request: String },
    Receipt { request: String },
    Episode(EpisodeCtl),
    HumanAct(Box<HumanActRequest>),
    CanaryScan { session: String, text: Digest32 },
    Health,
}

impl SealerClientCall {
    /// Human-readable variant label for diagnostics and structured logs.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Estimate { .. } => "Estimate",
            Self::Commit { .. } => "Commit",
            Self::Status { .. } => "Status",
            Self::Receipt { .. } => "Receipt",
            Self::Episode(EpisodeCtl::Open { .. }) => "Episode::Open",
            Self::Episode(EpisodeCtl::Close { .. }) => "Episode::Close",
            Self::HumanAct(_) => "HumanAct",
            Self::CanaryScan { .. } => "CanaryScan",
            Self::Health => "Health",
        }
    }
}

/// Calls permitted on the **admin** Unix socket (mode `0600`, sealer uid only; §26.4, §26.17).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SealerAdminCall {
    CampaignOpen {
        campaign_id: String,
        spec_digest: Digest32,
    },
    CampaignClose {
        campaign_id: String,
    },
}

impl SealerAdminCall {
    /// Human-readable variant label for diagnostics and structured logs.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::CampaignOpen { .. } => "CampaignOpen",
            Self::CampaignClose { .. } => "CampaignClose",
        }
    }
}

/// Typed reply emitted by `fdcare-sealer` (§26.4).
///
/// Statically contains **no** seed, truth member, sealed horizon, persona parameter,
/// or canary-answer fields.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SealerReply {
    Quote {
        quote_digest: Digest32,
        next_index: u64,
        expires_at_micros: i64,
    },
    Admitted {
        request: String,
        index: u64,
    },
    Status(CoarseStatus),
    Receipt(Box<ReceiptSummary>),
    Episode(EpisodeHandle),
    HumanAct(HumanActOutcome),
    Canary(CanaryVerdict),
    Health {
        version: u16,
    },
    Admin(Digest32),
    Refused(SealerRefusal),
}

/// Top-level `FMT-SEALER-1` canonical wire message inside a validated [`crate::frame::RawFrame`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WireMessage {
    ClientCall(Box<SealerClientCall>),
    AdminCall(SealerAdminCall),
    Reply(Box<SealerReply>),
}

impl WireMessage {
    /// Deterministically encode this message into canonical bytes (never serde).
    pub fn encode(&self) -> Result<Vec<u8>, SealerRefusal> {
        let mut buf = Vec::with_capacity(64);
        match self {
            Self::ClientCall(call) => {
                buf.push(TAG_WIRE_CLIENT_CALL);
                encode_client_call(call, &mut buf)?;
            }
            Self::AdminCall(call) => {
                buf.push(TAG_WIRE_ADMIN_CALL);
                encode_admin_call(call, &mut buf)?;
            }
            Self::Reply(reply) => {
                buf.push(TAG_WIRE_REPLY);
                encode_reply(reply, &mut buf)?;
            }
        }
        if buf.len() > MAX_PAYLOAD_LEN {
            return Err(SealerRefusal::separation_absent(format!(
                "encoded message length {} exceeds payload cap ({MAX_PAYLOAD_LEN})",
                buf.len()
            )));
        }
        Ok(buf)
    }

    /// Decode one canonical wire message from `payload`, refusing `618` on any malformed,
    /// truncated, oversize, or trailing input without panicking.
    pub fn decode(payload: &[u8]) -> Result<Self, SealerRefusal> {
        let mut cursor = Reader::new(payload);
        let tag = cursor.read_u8()?;
        let msg = match tag {
            TAG_WIRE_CLIENT_CALL => Self::ClientCall(Box::new(decode_client_call(&mut cursor)?)),
            TAG_WIRE_ADMIN_CALL => Self::AdminCall(decode_admin_call(&mut cursor)?),
            TAG_WIRE_REPLY => Self::Reply(Box::new(decode_reply(&mut cursor)?)),
            other => {
                return Err(SealerRefusal::separation_absent(format!(
                    "unknown FMT-SEALER-1 message class tag 0x{other:02x}"
                )));
            }
        };
        cursor.finish()?;
        Ok(msg)
    }

    /// Encode this message into a complete framed `FMT-SEALER-1` byte buffer.
    pub fn encode_framed(&self) -> Result<Vec<u8>, SealerRefusal> {
        let payload = self.encode()?;
        encode_frame(&payload)
    }

    /// Decode a complete framed `FMT-SEALER-1` byte buffer into a [`WireMessage`].
    pub fn decode_framed(bytes: &[u8]) -> Result<Self, SealerRefusal> {
        let raw = decode_frame(bytes)?;
        Self::decode(&raw.payload)
    }
}

// ============================================================================
// Hand-Written Canonical Encoding Helpers
// ============================================================================

fn write_str(buf: &mut Vec<u8>, s: &str) -> Result<(), SealerRefusal> {
    if s.len() > MAX_FIELD_STRING_BYTES {
        return Err(SealerRefusal::separation_absent(format!(
            "string field length {} exceeds cap ({MAX_FIELD_STRING_BYTES})",
            s.len()
        )));
    }
    let len = u32::try_from(s.len())
        .map_err(|_| SealerRefusal::separation_absent("string length exceeds u32"))?;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
    Ok(())
}

fn write_digest(buf: &mut Vec<u8>, d: Digest32) {
    buf.extend_from_slice(d.as_bytes());
}

fn encode_episode_handle(handle: EpisodeHandle, buf: &mut Vec<u8>) {
    buf.extend_from_slice(&handle.id.to_le_bytes());
    write_digest(buf, handle.opaque_token);
}

fn encode_client_call(call: &SealerClientCall, buf: &mut Vec<u8>) -> Result<(), SealerRefusal> {
    match call {
        SealerClientCall::Estimate { policy, task } => {
            buf.push(TAG_CLIENT_ESTIMATE);
            write_digest(buf, *policy);
            write_str(buf, task)?;
        }
        SealerClientCall::Commit {
            request_id,
            payload_digest,
        } => {
            buf.push(TAG_CLIENT_COMMIT);
            write_str(buf, request_id)?;
            write_digest(buf, *payload_digest);
        }
        SealerClientCall::Status { request } => {
            buf.push(TAG_CLIENT_STATUS);
            write_str(buf, request)?;
        }
        SealerClientCall::Receipt { request } => {
            buf.push(TAG_CLIENT_RECEIPT);
            write_str(buf, request)?;
        }
        SealerClientCall::Episode(ctl) => {
            buf.push(TAG_CLIENT_EPISODE);
            match ctl {
                EpisodeCtl::Open { task, world } => {
                    buf.push(TAG_EPISODE_OPEN);
                    write_str(buf, task)?;
                    write_str(buf, world)?;
                }
                EpisodeCtl::Close { episode } => {
                    buf.push(TAG_EPISODE_CLOSE);
                    encode_episode_handle(*episode, buf);
                }
            }
        }
        SealerClientCall::HumanAct(req) => {
            buf.push(TAG_CLIENT_HUMAN_ACT);
            write_str(buf, &req.act)?;
            write_digest(buf, req.subject_digest);
            write_digest(buf, req.packet_digest);
            write_str(buf, &req.occurrence)?;
            buf.extend_from_slice(&req.at_micros.to_le_bytes());
        }
        SealerClientCall::CanaryScan { session, text } => {
            buf.push(TAG_CLIENT_CANARY_SCAN);
            write_str(buf, session)?;
            write_digest(buf, *text);
        }
        SealerClientCall::Health => {
            buf.push(TAG_CLIENT_HEALTH);
        }
    }
    Ok(())
}

fn encode_admin_call(call: &SealerAdminCall, buf: &mut Vec<u8>) -> Result<(), SealerRefusal> {
    match call {
        SealerAdminCall::CampaignOpen {
            campaign_id,
            spec_digest,
        } => {
            buf.push(TAG_ADMIN_CAMPAIGN_OPEN);
            write_str(buf, campaign_id)?;
            write_digest(buf, *spec_digest);
        }
        SealerAdminCall::CampaignClose { campaign_id } => {
            buf.push(TAG_ADMIN_CAMPAIGN_CLOSE);
            write_str(buf, campaign_id)?;
        }
    }
    Ok(())
}

fn encode_reply(reply: &SealerReply, buf: &mut Vec<u8>) -> Result<(), SealerRefusal> {
    match reply {
        SealerReply::Quote {
            quote_digest,
            next_index,
            expires_at_micros,
        } => {
            buf.push(TAG_REPLY_QUOTE);
            write_digest(buf, *quote_digest);
            buf.extend_from_slice(&next_index.to_le_bytes());
            buf.extend_from_slice(&expires_at_micros.to_le_bytes());
        }
        SealerReply::Admitted { request, index } => {
            buf.push(TAG_REPLY_ADMITTED);
            write_str(buf, request)?;
            buf.extend_from_slice(&index.to_le_bytes());
        }
        SealerReply::Status(st) => {
            buf.push(TAG_REPLY_STATUS);
            let tag = match st {
                CoarseStatus::Queued => TAG_STATUS_QUEUED,
                CoarseStatus::Running => TAG_STATUS_RUNNING,
                CoarseStatus::Completed => TAG_STATUS_COMPLETED,
                CoarseStatus::Failed => TAG_STATUS_FAILED,
            };
            buf.push(tag);
        }
        SealerReply::Receipt(r) => {
            buf.push(TAG_REPLY_RECEIPT);
            write_str(buf, &r.request)?;
            write_digest(buf, r.receipt_digest);
            buf.push(u8::from(r.admitted));
        }
        SealerReply::Episode(handle) => {
            buf.push(TAG_REPLY_EPISODE);
            encode_episode_handle(*handle, buf);
        }
        SealerReply::HumanAct(outcome) => {
            buf.push(TAG_REPLY_HUMAN_ACT);
            match outcome {
                HumanActOutcome::Performed { at_micros, act_ref } => {
                    buf.push(TAG_HUMAN_ACT_PERFORMED);
                    buf.extend_from_slice(&at_micros.to_le_bytes());
                    write_digest(buf, *act_ref);
                }
                HumanActOutcome::Returned { defects } => {
                    if defects.len() > MAX_DEFECT_LIST_LEN {
                        return Err(SealerRefusal::separation_absent(
                            "defect list exceeds protocol cap",
                        ));
                    }
                    buf.push(TAG_HUMAN_ACT_RETURNED);
                    let count = u16::try_from(defects.len()).map_err(|_| {
                        SealerRefusal::separation_absent("defect count exceeds u16")
                    })?;
                    buf.extend_from_slice(&count.to_le_bytes());
                    for d in defects {
                        write_str(buf, d)?;
                    }
                }
                HumanActOutcome::Refused { code, reason } => {
                    buf.push(TAG_HUMAN_ACT_REFUSED);
                    buf.extend_from_slice(&code.to_le_bytes());
                    write_str(buf, reason)?;
                }
                HumanActOutcome::Pending => {
                    buf.push(TAG_HUMAN_ACT_PENDING);
                }
            }
        }
        SealerReply::Canary(verdict) => {
            buf.push(TAG_REPLY_CANARY);
            match verdict {
                CanaryVerdict::Clean => buf.push(TAG_CANARY_CLEAN),
                CanaryVerdict::Quarantined { code } => {
                    buf.push(TAG_CANARY_QUARANTINED);
                    buf.extend_from_slice(&code.to_le_bytes());
                }
            }
        }
        SealerReply::Health { version } => {
            buf.push(TAG_REPLY_HEALTH);
            buf.extend_from_slice(&version.to_le_bytes());
        }
        SealerReply::Admin(digest) => {
            buf.push(TAG_REPLY_ADMIN);
            write_digest(buf, *digest);
        }
        SealerReply::Refused(refusal) => {
            buf.push(TAG_REPLY_REFUSED);
            buf.extend_from_slice(&refusal.code.to_le_bytes());
            buf.push(refusal.exit_code);
            write_str(buf, &refusal.fix)?;
            write_str(buf, &refusal.reason)?;
        }
    }
    Ok(())
}

// ============================================================================
// Bounds-Checked Canonical Binary Reader (Never Panics, Never Over-Allocates)
// ============================================================================

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    const fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], SealerRefusal> {
        if n > self.remaining() {
            return Err(SealerRefusal::separation_absent(format!(
                "truncated canonical body: need {n} bytes, only {} remain",
                self.remaining()
            )));
        }
        let start = self.pos;
        self.pos += n;
        Ok(&self.bytes[start..self.pos])
    }

    fn read_u8(&mut self) -> Result<u8, SealerRefusal> {
        Ok(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> Result<u16, SealerRefusal> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, SealerRefusal> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, SealerRefusal> {
        let s = self.take(8)?;
        Ok(u64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    fn read_i64(&mut self) -> Result<i64, SealerRefusal> {
        let s = self.take(8)?;
        Ok(i64::from_le_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }

    fn read_bool(&mut self) -> Result<bool, SealerRefusal> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(SealerRefusal::separation_absent(format!(
                "non-canonical boolean byte 0x{other:02x}"
            ))),
        }
    }

    fn read_digest(&mut self) -> Result<Digest32, SealerRefusal> {
        let s = self.take(32)?;
        let mut arr = [0_u8; 32];
        arr.copy_from_slice(s);
        Ok(Digest32::from_bytes(arr))
    }

    fn read_string(&mut self) -> Result<String, SealerRefusal> {
        let len = self.read_u32()? as usize;
        if len > MAX_FIELD_STRING_BYTES {
            return Err(SealerRefusal::separation_absent(format!(
                "declared string length {len} exceeds cap ({MAX_FIELD_STRING_BYTES})"
            )));
        }
        // Check against remaining input BEFORE copying/allocating.
        let slice = self.take(len)?;
        let text = std::str::from_utf8(slice).map_err(|_| {
            SealerRefusal::separation_absent("invalid UTF-8 inside FMT-SEALER-1 string")
        })?;
        Ok(text.to_string())
    }

    fn read_episode_handle(&mut self) -> Result<EpisodeHandle, SealerRefusal> {
        let id = self.read_u64()?;
        let opaque_token = self.read_digest()?;
        Ok(EpisodeHandle { id, opaque_token })
    }

    fn finish(&self) -> Result<(), SealerRefusal> {
        if self.remaining() != 0 {
            return Err(SealerRefusal::separation_absent(format!(
                "trailing {} bytes in canonical body",
                self.remaining()
            )));
        }
        Ok(())
    }
}

fn decode_client_call(r: &mut Reader<'_>) -> Result<SealerClientCall, SealerRefusal> {
    match r.read_u8()? {
        TAG_CLIENT_ESTIMATE => Ok(SealerClientCall::Estimate {
            policy: r.read_digest()?,
            task: r.read_string()?,
        }),
        TAG_CLIENT_COMMIT => Ok(SealerClientCall::Commit {
            request_id: r.read_string()?,
            payload_digest: r.read_digest()?,
        }),
        TAG_CLIENT_STATUS => Ok(SealerClientCall::Status {
            request: r.read_string()?,
        }),
        TAG_CLIENT_RECEIPT => Ok(SealerClientCall::Receipt {
            request: r.read_string()?,
        }),
        TAG_CLIENT_EPISODE => match r.read_u8()? {
            TAG_EPISODE_OPEN => Ok(SealerClientCall::Episode(EpisodeCtl::Open {
                task: r.read_string()?,
                world: r.read_string()?,
            })),
            TAG_EPISODE_CLOSE => Ok(SealerClientCall::Episode(EpisodeCtl::Close {
                episode: r.read_episode_handle()?,
            })),
            other => Err(SealerRefusal::separation_absent(format!(
                "unknown EpisodeCtl tag 0x{other:02x}"
            ))),
        },
        TAG_CLIENT_HUMAN_ACT => Ok(SealerClientCall::HumanAct(Box::new(HumanActRequest {
            act: r.read_string()?,
            subject_digest: r.read_digest()?,
            packet_digest: r.read_digest()?,
            occurrence: r.read_string()?,
            at_micros: r.read_i64()?,
        }))),
        TAG_CLIENT_CANARY_SCAN => Ok(SealerClientCall::CanaryScan {
            session: r.read_string()?,
            text: r.read_digest()?,
        }),
        TAG_CLIENT_HEALTH => Ok(SealerClientCall::Health),
        other => Err(SealerRefusal::separation_absent(format!(
            "unknown SealerClientCall tag 0x{other:02x}"
        ))),
    }
}

fn decode_admin_call(r: &mut Reader<'_>) -> Result<SealerAdminCall, SealerRefusal> {
    match r.read_u8()? {
        TAG_ADMIN_CAMPAIGN_OPEN => Ok(SealerAdminCall::CampaignOpen {
            campaign_id: r.read_string()?,
            spec_digest: r.read_digest()?,
        }),
        TAG_ADMIN_CAMPAIGN_CLOSE => Ok(SealerAdminCall::CampaignClose {
            campaign_id: r.read_string()?,
        }),
        other => Err(SealerRefusal::separation_absent(format!(
            "unknown SealerAdminCall tag 0x{other:02x}"
        ))),
    }
}

fn decode_reply(r: &mut Reader<'_>) -> Result<SealerReply, SealerRefusal> {
    match r.read_u8()? {
        TAG_REPLY_QUOTE => Ok(SealerReply::Quote {
            quote_digest: r.read_digest()?,
            next_index: r.read_u64()?,
            expires_at_micros: r.read_i64()?,
        }),
        TAG_REPLY_ADMITTED => Ok(SealerReply::Admitted {
            request: r.read_string()?,
            index: r.read_u64()?,
        }),
        TAG_REPLY_STATUS => {
            let st = match r.read_u8()? {
                TAG_STATUS_QUEUED => CoarseStatus::Queued,
                TAG_STATUS_RUNNING => CoarseStatus::Running,
                TAG_STATUS_COMPLETED => CoarseStatus::Completed,
                TAG_STATUS_FAILED => CoarseStatus::Failed,
                other => {
                    return Err(SealerRefusal::separation_absent(format!(
                        "unknown CoarseStatus tag 0x{other:02x}"
                    )));
                }
            };
            Ok(SealerReply::Status(st))
        }
        TAG_REPLY_RECEIPT => Ok(SealerReply::Receipt(Box::new(ReceiptSummary {
            request: r.read_string()?,
            receipt_digest: r.read_digest()?,
            admitted: r.read_bool()?,
        }))),
        TAG_REPLY_EPISODE => Ok(SealerReply::Episode(r.read_episode_handle()?)),
        TAG_REPLY_HUMAN_ACT => {
            let outcome = match r.read_u8()? {
                TAG_HUMAN_ACT_PERFORMED => HumanActOutcome::Performed {
                    at_micros: r.read_i64()?,
                    act_ref: r.read_digest()?,
                },
                TAG_HUMAN_ACT_RETURNED => {
                    let count = usize::from(r.read_u16()?);
                    if count > MAX_DEFECT_LIST_LEN {
                        return Err(SealerRefusal::separation_absent(format!(
                            "defect count {count} exceeds cap ({MAX_DEFECT_LIST_LEN})"
                        )));
                    }
                    // Each encoded string needs at least its 4-byte length prefix.
                    if count.saturating_mul(4) > r.remaining() {
                        return Err(SealerRefusal::separation_absent(
                            "declared defect count exceeds remaining input bytes",
                        ));
                    }
                    let mut defects = Vec::with_capacity(count);
                    for _ in 0..count {
                        defects.push(r.read_string()?);
                    }
                    HumanActOutcome::Returned { defects }
                }
                TAG_HUMAN_ACT_REFUSED => HumanActOutcome::Refused {
                    code: r.read_u16()?,
                    reason: r.read_string()?,
                },
                TAG_HUMAN_ACT_PENDING => HumanActOutcome::Pending,
                other => {
                    return Err(SealerRefusal::separation_absent(format!(
                        "unknown HumanActOutcome tag 0x{other:02x}"
                    )));
                }
            };
            Ok(SealerReply::HumanAct(outcome))
        }
        TAG_REPLY_CANARY => {
            let verdict = match r.read_u8()? {
                TAG_CANARY_CLEAN => CanaryVerdict::Clean,
                TAG_CANARY_QUARANTINED => CanaryVerdict::Quarantined {
                    code: r.read_u16()?,
                },
                other => {
                    return Err(SealerRefusal::separation_absent(format!(
                        "unknown CanaryVerdict tag 0x{other:02x}"
                    )));
                }
            };
            Ok(SealerReply::Canary(verdict))
        }
        TAG_REPLY_HEALTH => Ok(SealerReply::Health {
            version: r.read_u16()?,
        }),
        TAG_REPLY_ADMIN => Ok(SealerReply::Admin(r.read_digest()?)),
        TAG_REPLY_REFUSED => Ok(SealerReply::Refused(SealerRefusal {
            code: r.read_u16()?,
            exit_code: r.read_u8()?,
            fix: r.read_string()?,
            reason: r.read_string()?,
        })),
        other => Err(SealerRefusal::separation_absent(format!(
            "unknown SealerReply tag 0x{other:02x}"
        ))),
    }
}
