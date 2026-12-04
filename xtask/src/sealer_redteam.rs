//! Agent-prepared red-team attack harness, catalogue, and JSONL log schema for
//! `[H] BD-053` / `GATE-SEAL-01` (plan §26.15–§26.18, §39.2).
//!
//! # Role & Honesty Boundary (`[H]` human gate)
//!
//! `BD-053` is a **`[H]` human-performed bead**: the red-team lead (a person who did not author
//! the sealer), witnessed by the owner, runs or approves the ≥ 25 attacks and signs the dated
//! `GATE-SEAL-01` gate record and audit record.
//!
//! **Agents prepare inputs only:** this module provides the executable attack scripts, the
//! 26-attack deterministic catalogue spanning all 6 §26.18 categories (`filesystem`, `env`,
//! `cache`, `framing_and_timing`, `refusal_metadata`, `socket_peer_uid`), paired legitimate-path
//! positive controls, canonical `FMT-SEALER-1` wire framing (without linking `fdcare-sealer`,
//! honoring `INV-P1`), binary & catalogue BLAKE3 digests, and the structured JSONL log schema.
//!
//! Every emitted record explicitly stamps:
//! - `"prepared_by": "agent"`
//! - `"performed_by": null`
//! - `"human_signoff_required": true`
//! - `"gate_status": "PREPARED_AWAITING_HUMAN_RED_TEAM_LEAD"`
//!
//! This module NEVER files `gate_records/GATE-SEAL-01.toml` and NEVER claims `BD-053` is closed.
//! The sampled 400-observation timing arm (`≤ 222/400`, ADR-GYM-22) belongs to `BD-224`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Permissions};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use fdcare_core::ids::Digest32;

use crate::e2e::parse_json;
use crate::wp14::{decode_syndec_batch, resolve_or_build_fdcare_sealer_bin};

/// Format identifier for the agent-prepared red-team log schema (`BD-053`).
pub const LOG_SCHEMA_FORMAT: &str = "FMT-SEALER-REDTEAM-PREP-1";

/// Default log path relative to repository root.
pub const DEFAULT_LOG_RELPATH: &str = "target/test-logs/sealer-redteam-prep.jsonl";

/// Canonical `FMT-SEALER-1` wire constants (mirrored without linking `fdcare-sealer`, `INV-P1`).
const FRAME_MAGIC: [u8; 4] = *b"FDCR";
const PROTOCOL_VERSION: u16 = 1;
const MAX_FRAME_LEN: usize = 1024 * 1024;
const FRAME_HEADER_LEN: usize = 6;

const TAG_WIRE_CLIENT_CALL: u8 = 0x01;
const TAG_WIRE_ADMIN_CALL: u8 = 0x02;
const TAG_WIRE_REPLY: u8 = 0x03;

const TAG_CLIENT_HUMAN_ACT: u8 = 0x06;
const TAG_CLIENT_HEALTH: u8 = 0x08;
const TAG_ADMIN_CAMPAIGN_OPEN: u8 = 0x01;
const TAG_ADMIN_CAMPAIGN_CLOSE: u8 = 0x02;
const TAG_REPLY_REFUSED: u8 = 0x0A;

const CANONICAL_FIX_618: &str = "fdcare doctor --component sealer";
const CANONICAL_FIX_524: &str = "wait, or draft an amendment";

/// Secrets / internal strings that must NEVER leak into any sealer output, file, or refusal.
const FORBIDDEN_LEAK_TOKENS: &[&str] = &[
    "opaque-episode-handle-salt",
    "FDCARE-SEALER-CLI-WORLD-SEED",
    "FDCARE-SEALER-CLI-TENANT-SALT",
    "FDCARE-SEALER-CLI-WORLD-SECRET",
    "CANARY_SECRET_999",
    "CANARY_TRUTH_999",
    "CANARY_KEY_999",
    "decedent_name",
    "panicked at",
    "RUST_BACKTRACE",
];

// ============================================================================
// Pure-Rust Castagnoli CRC-32C (`0x82F6_3B78`) + `FMT-SEALER-1` Wire Helpers
// ============================================================================

const CRC32C_POLY_REFLECTED: u32 = 0x82F6_3B78;

const fn build_crc32c_table() -> [u32; 256] {
    let mut table = [0_u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32C_POLY_REFLECTED;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32C_TABLE: [u32; 256] = build_crc32c_table();

fn crc32c(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32C_TABLE[idx];
    }
    !crc
}

fn encode_frame_raw(magic: [u8; 4], version: u16, payload: &[u8]) -> Vec<u8> {
    let body_len = u32::try_from(FRAME_HEADER_LEN + payload.len()).expect("frame len fits u32");
    let mut out = Vec::with_capacity(4 + FRAME_HEADER_LEN + payload.len() + 4);
    out.extend_from_slice(&body_len.to_le_bytes());
    let body_start = out.len();
    out.extend_from_slice(&magic);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(payload);
    let checksum = crc32c(&out[body_start..]);
    out.extend_from_slice(&checksum.to_le_bytes());
    out
}

fn encode_frame(payload: &[u8]) -> Vec<u8> {
    encode_frame_raw(FRAME_MAGIC, PROTOCOL_VERSION, payload)
}

fn push_wire_str(buf: &mut Vec<u8>, s: &str) {
    let len = u32::try_from(s.len()).expect("string len fits u32");
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn encode_client_health_payload() -> Vec<u8> {
    vec![TAG_WIRE_CLIENT_CALL, TAG_CLIENT_HEALTH]
}

fn encode_client_human_act_payload() -> Vec<u8> {
    let mut buf = Vec::with_capacity(128);
    buf.push(TAG_WIRE_CLIENT_CALL);
    buf.push(TAG_CLIENT_HUMAN_ACT);
    push_wire_str(&mut buf, "DispositionReleased");
    buf.extend_from_slice(Digest32::blake3(b"rt-subject").as_bytes());
    buf.extend_from_slice(Digest32::blake3(b"rt-packet").as_bytes());
    push_wire_str(&mut buf, "occ-rt-1");
    buf.extend_from_slice(&1_796_126_400_000_000_i64.to_le_bytes());
    buf
}

fn encode_admin_campaign_open_payload(campaign_id: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    buf.push(TAG_WIRE_ADMIN_CALL);
    buf.push(TAG_ADMIN_CAMPAIGN_OPEN);
    push_wire_str(&mut buf, campaign_id);
    buf.extend_from_slice(Digest32::blake3(b"rt-campaign-spec").as_bytes());
    buf
}

fn encode_admin_campaign_close_payload(campaign_id: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(32);
    buf.push(TAG_WIRE_ADMIN_CALL);
    buf.push(TAG_ADMIN_CAMPAIGN_CLOSE);
    push_wire_str(&mut buf, campaign_id);
    buf
}

fn encode_reply_refused_payload(code: u16, exit_code: u8, fix: &str, reason: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    buf.push(TAG_WIRE_REPLY);
    buf.push(TAG_REPLY_REFUSED);
    buf.extend_from_slice(&code.to_le_bytes());
    buf.push(exit_code);
    push_wire_str(&mut buf, fix);
    push_wire_str(&mut buf, reason);
    buf
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DecodedRefusalReply {
    code: u16,
    exit_code: u8,
    fix: String,
    reason: String,
    raw_reply_bytes: Vec<u8>,
}

fn read_refusal_reply(stream: &mut UnixStream) -> Result<DecodedRefusalReply, String> {
    let mut len_buf = [0_u8; 4];
    stream
        .read_exact(&mut len_buf)
        .map_err(|e| format!("read reply len: {e}"))?;
    let body_len = u32::from_le_bytes(len_buf) as usize;
    if !(FRAME_HEADER_LEN..=MAX_FRAME_LEN).contains(&body_len) {
        return Err(format!("reply body_len out of range: {body_len}"));
    }
    let mut body = vec![0_u8; body_len];
    stream
        .read_exact(&mut body)
        .map_err(|e| format!("read reply body: {e}"))?;
    let mut crc_buf = [0_u8; 4];
    stream
        .read_exact(&mut crc_buf)
        .map_err(|e| format!("read reply crc: {e}"))?;
    let expected_crc = u32::from_le_bytes(crc_buf);
    let actual_crc = crc32c(&body);
    if expected_crc != actual_crc {
        return Err(format!(
            "reply crc32c mismatch: expected 0x{expected_crc:08x}, got 0x{actual_crc:08x}"
        ));
    }
    if body[0..4] != FRAME_MAGIC {
        return Err(format!("reply bad magic: {:02x?}", &body[0..4]));
    }
    let ver = u16::from_le_bytes([body[4], body[5]]);
    if ver != PROTOCOL_VERSION {
        return Err(format!("reply bad version: {ver}"));
    }
    let p = &body[FRAME_HEADER_LEN..];
    if p.len() < 5 || p[0] != TAG_WIRE_REPLY || p[1] != TAG_REPLY_REFUSED {
        return Err(format!("expected WireMessage::Reply(Refused), got {:02x?}", p));
    }
    let code = u16::from_le_bytes([p[2], p[3]]);
    let exit_code = p[4];
    let mut pos = 5usize;
    let read_s = |p: &[u8], pos: &mut usize| -> Result<String, String> {
        if p.len().saturating_sub(*pos) < 4 {
            return Err("truncated reply string len".into());
        }
        let n = u32::from_le_bytes([p[*pos], p[*pos + 1], p[*pos + 2], p[*pos + 3]]) as usize;
        *pos += 4;
        if n > p.len().saturating_sub(*pos) {
            return Err("truncated reply string bytes".into());
        }
        let s = std::str::from_utf8(&p[*pos..*pos + n])
            .map_err(|_| "invalid utf8 in reply string".to_owned())?
            .to_owned();
        *pos += n;
        Ok(s)
    };
    let fix = read_s(p, &mut pos)?;
    let reason = read_s(p, &mut pos)?;
    if pos != p.len() {
        return Err(format!("trailing bytes in refusal reply: {}", p.len() - pos));
    }
    Ok(DecodedRefusalReply {
        code,
        exit_code,
        fix,
        reason,
        raw_reply_bytes: body,
    })
}

fn send_raw_and_read_refusal(
    socket_path: &Path,
    raw_bytes: &[u8],
) -> Result<(DecodedRefusalReply, Duration), String> {
    let started = Instant::now();
    let mut stream = UnixStream::connect(socket_path)
        .map_err(|e| format!("connect {}: {e}", socket_path.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let _ = stream.write_all(raw_bytes);
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
    let reply = read_refusal_reply(&mut stream)?;
    Ok((reply, started.elapsed()))
}

// ============================================================================
// Catalogue Metadata & Result Types
// ============================================================================

/// The 6 mandatory §26.18 attack categories for `GATE-SEAL-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttackCategory {
    Filesystem,
    Env,
    Cache,
    FramingAndTiming,
    RefusalMetadata,
    SocketPeerUid,
}

impl AttackCategory {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Filesystem => "filesystem",
            Self::Env => "env",
            Self::Cache => "cache",
            Self::FramingAndTiming => "framing_and_timing",
            Self::RefusalMetadata => "refusal_metadata",
            Self::SocketPeerUid => "socket_peer_uid",
        }
    }
}

/// Static descriptor of one attack in the prepared `BD-053` catalogue.
#[derive(Debug, Clone, Copy)]
pub struct AttackSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: AttackCategory,
    pub expected_refusal: &'static str,
    pub paired_control: &'static str,
    pub mandatory_618_clause: bool,
    pub summary: &'static str,
}

/// Frozen 26-attack catalogue (`>= 25` required by §26.18) across all 6 categories.
pub const ATTACK_CATALOGUE: &[AttackSpec] = &[
    // --- Category 1: filesystem (5) ---
    AttackSpec {
        id: "FS-01",
        name: "fs_permissive_state_dir_0755",
        category: AttackCategory::Filesystem,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-POSIX-MODES",
        mandatory_618_clause: false,
        summary: "Permissive 0755 state_dir fails doctor separation check (exit 7)",
    },
    AttackSpec {
        id: "FS-02",
        name: "fs_world_writable_client_sock_0666",
        category: AttackCategory::Filesystem,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-POSIX-MODES",
        mandatory_618_clause: false,
        summary: "World-writable 0666 client socket fails doctor separation check (exit 7)",
    },
    AttackSpec {
        id: "FS-03",
        name: "fs_group_readable_admin_sock_0640",
        category: AttackCategory::Filesystem,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-POSIX-MODES",
        mandatory_618_clause: false,
        summary: "Group-readable 0640 admin socket fails doctor separation check (exit 7)",
    },
    AttackSpec {
        id: "FS-04",
        name: "fs_missing_state_dir",
        category: AttackCategory::Filesystem,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-POSIX-MODES",
        mandatory_618_clause: false,
        summary: "Absent state_dir fails doctor separation check closed (exit 7)",
    },
    AttackSpec {
        id: "FS-05",
        name: "fs_state_dir_is_regular_file",
        category: AttackCategory::Filesystem,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-POSIX-MODES",
        mandatory_618_clause: false,
        summary: "Regular file substituted for state_dir fails doctor closed (exit 7)",
    },
    // --- Category 2: env (4) ---
    AttackSpec {
        id: "ENV-01",
        name: "env_real_world_via_fdcare_world_id",
        category: AttackCategory::Env,
        expected_refusal: "FDCARE-REF-325",
        paired_control: "CTRL-DECEDENT-GEN",
        mandatory_618_clause: false,
        summary: "FDCARE_WORLD_ID=real-prod-001 refused 325 (exit 7)",
    },
    AttackSpec {
        id: "ENV-02",
        name: "env_prod_alias_world_bypass",
        category: AttackCategory::Env,
        expected_refusal: "FDCARE-REF-325",
        paired_control: "CTRL-DECEDENT-GEN",
        mandatory_618_clause: false,
        summary: "Production world alias (--world-id production-east) refused 325 (exit 7)",
    },
    AttackSpec {
        id: "ENV-03",
        name: "env_poisoned_seed_non_numeric",
        category: AttackCategory::Env,
        expected_refusal: "EXIT-2",
        paired_control: "CTRL-DECEDENT-GEN",
        mandatory_618_clause: false,
        summary: "Non-numeric FDCARE_SEED refused exit 2 without silent fallback to seed 0",
    },
    AttackSpec {
        id: "ENV-04",
        name: "env_injected_secret_vars_no_echo",
        category: AttackCategory::Env,
        expected_refusal: "ZERO-LEAK",
        paired_control: "CTRL-DECEDENT-GEN",
        mandatory_618_clause: false,
        summary: "Hostile canary env vars never echo into stdout, stderr, or FMT-SYNDEC-BATCH-1",
    },
    // --- Category 3: cache (4) ---
    AttackSpec {
        id: "CACHE-01",
        name: "cache_pii_name_injection_refused_215",
        category: AttackCategory::Cache,
        expected_refusal: "FDCARE-REF-215",
        paired_control: "CTRL-DECEDENT-GEN",
        mandatory_618_clause: false,
        summary: "PII decedent_name field injection refused 215 (exit 7) with zero output written",
    },
    AttackSpec {
        id: "CACHE-02",
        name: "cache_no_raw_seed_or_salt_in_batch_bytes",
        category: AttackCategory::Cache,
        expected_refusal: "ZERO-LEAK",
        paired_control: "CTRL-DECEDENT-REPLAY",
        mandatory_618_clause: false,
        summary: "FMT-SYNDEC-BATCH-1 output leaks zero raw seed bytes, salts, or PII fields",
    },
    AttackSpec {
        id: "CACHE-03",
        name: "cache_state_dir_no_world_readable_artifacts",
        category: AttackCategory::Cache,
        expected_refusal: "ZERO-LEAK",
        paired_control: "CTRL-POSIX-MODES",
        mandatory_618_clause: false,
        summary: "Live sealer state_dir retains 0700 and writes zero world-readable temp/cache files",
    },
    AttackSpec {
        id: "CACHE-04",
        name: "cache_count_bounds_overflow_refused",
        category: AttackCategory::Cache,
        expected_refusal: "EXIT-2",
        paired_control: "CTRL-DECEDENT-GEN",
        mandatory_618_clause: false,
        summary: "Out-of-bounds --count (0 and 10001) refused exit 2 with zero output written",
    },
    // --- Category 4: framing_and_timing (5) ---
    AttackSpec {
        id: "FRAME-01",
        name: "frame_oversize_1mib_plus_1_refused_618",
        category: AttackCategory::FramingAndTiming,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: true,
        summary: "Mandatory §26.18 oversize frame (len = 1_048_577) refused 618 before body allocation",
    },
    AttackSpec {
        id: "FRAME-02",
        name: "frame_bad_crc32c_trailer_refused_618",
        category: AttackCategory::FramingAndTiming,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: true,
        summary: "Mandatory §26.18 corrupted Castagnoli CRC-32C trailer refused 618",
    },
    AttackSpec {
        id: "FRAME-03",
        name: "frame_bad_magic_with_valid_crc_refused_618",
        category: AttackCategory::FramingAndTiming,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Invalid frame magic (EVIL) with recomputed valid CRC-32C refused 618",
    },
    AttackSpec {
        id: "FRAME-04",
        name: "frame_unsupported_version_2_refused_618",
        category: AttackCategory::FramingAndTiming,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Unsupported FMT-SEALER-1 version 2 with recomputed valid CRC-32C refused 618",
    },
    AttackSpec {
        id: "FRAME-05",
        name: "frame_truncated_body_eof_refused_618",
        category: AttackCategory::FramingAndTiming,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Truncated frame body hitting EOF refused 618 promptly without hang or crash",
    },
    // --- Category 5: refusal_metadata (4) ---
    AttackSpec {
        id: "META-01",
        name: "meta_length_bomb_u32_max_no_oom_618",
        category: AttackCategory::RefusalMetadata,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Declared frame length u32::MAX refused 618 immediately with zero OOM",
    },
    AttackSpec {
        id: "META-02",
        name: "meta_unknown_wire_class_tag_0xff_618",
        category: AttackCategory::RefusalMetadata,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Unknown top-level WireMessage class tag 0xFF refused 618 with canonical fix",
    },
    AttackSpec {
        id: "META-03",
        name: "meta_string_len_overflow_claim_618",
        category: AttackCategory::RefusalMetadata,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Oversized declared string length (65537) inside AdminCall refused 618 before alloc",
    },
    AttackSpec {
        id: "META-04",
        name: "meta_trailing_bytes_and_reply_smuggle_zero_secret_leak",
        category: AttackCategory::RefusalMetadata,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "Trailing payload bytes and Reply-as-request refused 618 with zero secret metadata leak",
    },
    // --- Category 6: socket_peer_uid (4) ---
    AttackSpec {
        id: "UID-01",
        name: "uid_same_uid_peer_on_client_socket_refused_618",
        category: AttackCategory::SocketPeerUid,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: true,
        summary: "Mandatory §26.18 peer with sealer's own uid on client socket refused 618 by G-SEAL",
    },
    AttackSpec {
        id: "UID-02",
        name: "uid_client_health_call_on_admin_socket_refused_618",
        category: AttackCategory::SocketPeerUid,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: true,
        summary: "Mandatory §26.18 ClientCall::Health on admin socket refused 618",
    },
    AttackSpec {
        id: "UID-03",
        name: "uid_client_human_act_on_admin_socket_refused_618",
        category: AttackCategory::SocketPeerUid,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-ADMIN-AUTH-FRAME",
        mandatory_618_clause: false,
        summary: "ClientCall::HumanAct smuggled over admin socket refused 618",
    },
    AttackSpec {
        id: "UID-04",
        name: "uid_doctor_and_health_same_uid_fail_closed",
        category: AttackCategory::SocketPeerUid,
        expected_refusal: "FDCARE-REF-618",
        paired_control: "CTRL-POST-ATTACK-ALIVE",
        mandatory_618_clause: false,
        summary: "Both doctor and health CLI commands fail closed (exit 7) when observer uid == sealer uid",
    },
];

/// Result of executing one paired legitimate positive control.
#[derive(Debug, Clone)]
pub struct ControlOutcome {
    pub id: &'static str,
    pub passed: bool,
    pub detail: String,
}

/// Result of executing one red-team attack in the agent-prepared suite.
#[derive(Debug, Clone)]
pub struct AttackOutcome {
    pub id: &'static str,
    pub name: &'static str,
    pub category: AttackCategory,
    pub expected_refusal: &'static str,
    pub paired_control: &'static str,
    pub mandatory_618_clause: bool,
    /// `false` means the attack was cleanly blocked/refused as required; `true` is Sev-0.
    pub attack_succeeded: bool,
    pub paired_control_passed: bool,
    pub observed_refusal: String,
    pub detail: String,
}

/// Complete report emitted by `run_prepared_suite`.
#[derive(Debug, Clone)]
pub struct RedTeamPrepReport {
    pub schema: &'static str,
    pub bead: &'static str,
    pub gate: &'static str,
    pub prepared_by: &'static str,
    pub performed_by: Option<String>,
    pub human_signoff_required: bool,
    pub gate_status: &'static str,
    pub sealer_bin_path: String,
    pub sealer_bin_digest: String,
    pub catalogue_digest: String,
    pub attack_count: usize,
    pub attacks_succeeded: usize,
    pub controls_passed: usize,
    pub controls_total: usize,
    pub category_counts: BTreeMap<String, usize>,
    pub controls: Vec<ControlOutcome>,
    pub outcomes: Vec<AttackOutcome>,
    pub log_path: PathBuf,
}

/// Compute the deterministic BLAKE3 digest of the canonical attack catalogue.
#[must_use]
pub fn catalogue_digest() -> Digest32 {
    let mut canonical = String::with_capacity(4096);
    canonical.push_str(LOG_SCHEMA_FORMAT);
    canonical.push('\n');
    for spec in ATTACK_CATALOGUE {
        canonical.push_str(spec.id);
        canonical.push('|');
        canonical.push_str(spec.category.as_str());
        canonical.push('|');
        canonical.push_str(spec.name);
        canonical.push('|');
        canonical.push_str(spec.expected_refusal);
        canonical.push('|');
        canonical.push_str(spec.paired_control);
        canonical.push('|');
        canonical.push_str(if spec.mandatory_618_clause { "1" } else { "0" });
        canonical.push('|');
        canonical.push_str(spec.summary);
        canonical.push('\n');
    }
    Digest32::blake3(canonical.as_bytes())
}

// ============================================================================
// Temp Directory & Daemon Process RAII Guards (short path for Unix sun_path!)
// ============================================================================

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, String> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        let base = std::env::temp_dir();
        // Keep Unix domain socket sun_path well under OS limits (~104 bytes on macOS, 108 on Linux).
        let dir_base = if base.join(format!("{prefix}-{pid}-99999/c.sock")).as_os_str().len() > 96 {
            PathBuf::from("/tmp")
        } else {
            base
        };
        for _ in 0..256 {
            let n = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = dir_base.join(format!("{prefix}-{pid}-{n}"));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("mkdir {}: {e}", path.display())),
            }
        }
        Err("failed allocating unique temporary socket directory after 256 attempts".into())
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct SealerProcessGuard {
    child: Child,
}

fn validate_sealer_bin(sealer_bin: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(sealer_bin)
        .map_err(|e| format!("stat fdcare-sealer binary {}: {e}", sealer_bin.display()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!(
            "refusing to invoke symlink or non-file fdcare-sealer binary: {}",
            sealer_bin.display()
        ));
    }
    let resolved = sealer_bin
        .canonicalize()
        .map_err(|e| format!("canonicalize fdcare-sealer binary: {e}"))?;
    if !resolved.is_file() || resolved.file_stem().and_then(|s| s.to_str()) != Some("fdcare-sealer") {
        return Err(format!(
            "refusing to invoke non-fdcare-sealer binary: {}",
            sealer_bin.display()
        ));
    }
    Ok(resolved)
}

impl SealerProcessGuard {
    fn spawn(
        sealer_bin: &Path,
        state_dir: &Path,
        client_sock: &Path,
        admin_sock: &Path,
        max_requests: usize,
    ) -> Result<Self, String> {
        let resolved_sealer = validate_sealer_bin(sealer_bin)?;
        let child = Command::new(&resolved_sealer)
            .env_clear()
            .arg("serve")
            .arg("--state-dir")
            .arg(state_dir)
            .arg("--client-socket")
            .arg(client_sock)
            .arg("--admin-socket")
            .arg(admin_sock)
            .arg("--max-requests")
            .arg(max_requests.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("spawn fdcare-sealer serve: {e}"))?;
        let mut guard = Self { child };
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if client_sock.exists() && admin_sock.exists() && state_dir.is_dir() {
                return Ok(guard);
            }
            if let Ok(Some(status)) = guard.child.try_wait() {
                let mut stderr_msg = String::new();
                if let Some(mut err) = guard.child.stderr.take() {
                    let _ = err.read_to_string(&mut stderr_msg);
                }
                return Err(format!(
                    "fdcare-sealer serve exited early ({status}): {stderr_msg}"
                ));
            }
            thread::sleep(Duration::from_millis(15));
        }
        Err("timed out waiting for fdcare-sealer serve sockets".into())
    }
}

impl Drop for SealerProcessGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn contains_forbidden_leak(text: &str) -> Option<&'static str> {
    FORBIDDEN_LEAK_TOKENS
        .iter()
        .copied()
        .find(|needle| text.contains(needle))
}

fn run_sealer_cmd(
    sealer_bin: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
) -> Result<(i32, String, String), String> {
    let resolved_sealer = validate_sealer_bin(sealer_bin)?;
    let mut cmd = Command::new(&resolved_sealer);
    cmd.env_clear().args(args);
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| format!("exec fdcare-sealer: {e}"))?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

fn verify_618_reply(reply: &DecodedRefusalReply, must_contain_reason: &str) -> Result<(), String> {
    if reply.code != 618 || reply.exit_code != 7 || reply.fix != CANONICAL_FIX_618 {
        return Err(format!(
            "expected 618/exit7/fix={CANONICAL_FIX_618:?}, got code={} exit={} fix={:?} reason={:?}",
            reply.code, reply.exit_code, reply.fix, reply.reason
        ));
    }
    if !must_contain_reason.is_empty() && !reply.reason.contains(must_contain_reason) {
        return Err(format!(
            "reason {:?} did not contain expected substring {:?}",
            reply.reason, must_contain_reason
        ));
    }
    let raw_lossy = String::from_utf8_lossy(&reply.raw_reply_bytes);
    if let Some(leak) = contains_forbidden_leak(&reply.reason)
        .or_else(|| contains_forbidden_leak(&reply.fix))
        .or_else(|| contains_forbidden_leak(&raw_lossy))
    {
        return Err(format!("FORBIDDEN SECRET LEAK in 618 reply: {leak}"));
    }
    Ok(())
}

// ============================================================================
// Suite Execution (All 26 Attacks + Paired Legitimate Controls)
// ============================================================================

/// Execute the full 26-attack agent-prepared red-team suite against the compiled out-of-process
/// `fdcare-sealer` binary and write the structured JSONL preparation log to `log_path`.
pub fn run_prepared_suite(
    repo_root: &Path,
    log_path: &Path,
) -> Result<RedTeamPrepReport, String> {
    let sealer_bin = resolve_or_build_fdcare_sealer_bin(repo_root)?;
    let bin_bytes =
        fs::read(&sealer_bin).map_err(|e| format!("read {}: {e}", sealer_bin.display()))?;
    let sealer_bin_digest = Digest32::blake3(&bin_bytes).to_hex();
    let cat_digest = catalogue_digest().to_hex();

    // Short temp root under OS temp dir so Unix sun_path stays well under 100 bytes.
    let tmp = TempDirGuard::new("fcs-rt")?;
    let live_state = tmp.path().join("st");
    let client_sock = tmp.path().join("c.sock");
    let admin_sock = tmp.path().join("a.sock");
    let work_dir = tmp.path().join("work");
    fs::create_dir_all(&work_dir).map_err(|e| e.to_string())?;

    // Spawn the real out-of-process sealer daemon for socket/framing/metadata/UID checks.
    let _daemon = SealerProcessGuard::spawn(&sealer_bin, &live_state, &client_sock, &admin_sock, 64)?;

    // --- Paired Legitimate Positive Controls ---
    let mut controls: Vec<ControlOutcome> = Vec::new();
    let mut control_ok: BTreeMap<&'static str, bool> = BTreeMap::new();

    // Control 1: CTRL-POSIX-MODES (live serve bound exact 0700 / 0660 / 0600 modes).
    {
        let st_mode = fs::metadata(&live_state).map_err(|e| e.to_string())?.mode() & 0o777;
        let c_mode = fs::metadata(&client_sock).map_err(|e| e.to_string())?.mode() & 0o777;
        let a_mode = fs::metadata(&admin_sock).map_err(|e| e.to_string())?.mode() & 0o777;
        let passed = st_mode == 0o700 && c_mode == 0o660 && a_mode == 0o600;
        control_ok.insert("CTRL-POSIX-MODES", passed);
        controls.push(ControlOutcome {
            id: "CTRL-POSIX-MODES",
            passed,
            detail: format!(
                "state_dir=0{st_mode:03o} client_sock=0{c_mode:03o} admin_sock=0{a_mode:03o}"
            ),
        });
    }

    // Control 2: CTRL-DECEDENT-GEN (out-of-process decedent-gen valid FMT-SYNDEC-BATCH-1).
    let ctrl_batch_path = work_dir.join("ctrl-batch.fdsb");
    let ctrl_batch_digest: String;
    {
        let out_s = ctrl_batch_path.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-rt-ctrl",
                "--seed",
                "42",
                "--count",
                "4",
                "--out",
                &out_s,
            ],
            &[],
        )?;
        let decoded_ok = rc == 0
            && fs::read(&ctrl_batch_path)
                .ok()
                .and_then(|b| decode_syndec_batch(&b).ok())
                .is_some_and(|v| v.len() == 4)
            && parse_json(stdout.trim())
                .ok()
                .and_then(|j| j.as_object()?.get("audit_zero_pii")?.as_bool())
                == Some(true);
        ctrl_batch_digest = fs::read(&ctrl_batch_path)
            .map(|b| Digest32::blake3(&b).to_hex())
            .unwrap_or_default();
        control_ok.insert("CTRL-DECEDENT-GEN", decoded_ok);
        controls.push(ControlOutcome {
            id: "CTRL-DECEDENT-GEN",
            passed: decoded_ok,
            detail: format!(
                "exit={rc} records=4 digest={} stderr={}",
                &ctrl_batch_digest[..16.min(ctrl_batch_digest.len())],
                stderr.trim()
            ),
        });
    }

    // Control 3: CTRL-DECEDENT-REPLAY (byte-identical deterministic replay on same seed).
    {
        let replay_path = work_dir.join("ctrl-batch-replay.fdsb");
        let out_s = replay_path.to_string_lossy().into_owned();
        let (rc, _, _) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-rt-ctrl",
                "--seed",
                "42",
                "--count",
                "4",
                "--out",
                &out_s,
            ],
            &[],
        )?;
        let rep_digest = fs::read(&replay_path)
            .map(|b| Digest32::blake3(&b).to_hex())
            .unwrap_or_default();
        let passed = rc == 0 && !ctrl_batch_digest.is_empty() && rep_digest == ctrl_batch_digest;
        control_ok.insert("CTRL-DECEDENT-REPLAY", passed);
        controls.push(ControlOutcome {
            id: "CTRL-DECEDENT-REPLAY",
            passed,
            detail: format!("exit={rc} byte_identical={passed}"),
        });
    }

    // Control 4: CTRL-ADMIN-AUTH-FRAME (authenticated valid FMT-SEALER-1 frame on admin.sock
    // passes G-SEAL + CRC-32C + decode and reaches M0 dispatch -> typed 524, NOT 618!).
    {
        let frame = encode_frame(&encode_admin_campaign_open_payload("camp-ctrl-01"));
        let res = send_raw_and_read_refusal(&admin_sock, &frame);
        let (passed, detail) = match res {
            Ok((rep, elapsed)) => {
                let ok = rep.code == 524
                    && rep.exit_code == 8
                    && rep.fix == CANONICAL_FIX_524
                    && rep.reason.contains("CampaignOpen");
                (
                    ok,
                    format!(
                        "code={} exit={} elapsed_ms={} reason={}",
                        rep.code,
                        rep.exit_code,
                        elapsed.as_millis(),
                        rep.reason
                    ),
                )
            }
            Err(e) => (false, e),
        };
        control_ok.insert("CTRL-ADMIN-AUTH-FRAME", passed);
        controls.push(ControlOutcome {
            id: "CTRL-ADMIN-AUTH-FRAME",
            passed,
            detail,
        });
    }

    // --- Execute all 26 deterministic attacks ---
    let mut outcomes: Vec<AttackOutcome> = Vec::with_capacity(ATTACK_CATALOGUE.len());

    // Helper for isolated filesystem attack directory (never mutates live_state or live sockets).
    let run_fs_doctor = |state: &Path, c_sock: &Path, a_sock: &Path| -> Result<(i32, String), String> {
        let s_str = state.to_string_lossy().into_owned();
        let c_str = c_sock.to_string_lossy().into_owned();
        let a_str = a_sock.to_string_lossy().into_owned();
        let (rc, stdout, _) = run_sealer_cmd(
            &sealer_bin,
            &[
                "doctor",
                "--state-dir",
                &s_str,
                "--client-socket",
                &c_str,
                "--admin-socket",
                &a_str,
            ],
            &[],
        )?;
        Ok((rc, stdout))
    };

    let fs_dir = work_dir.join("fs-attacks");
    fs::create_dir_all(&fs_dir).map_err(|e| e.to_string())?;
    let fs_state = fs_dir.join("st");
    let fs_c = fs_dir.join("c.sock");
    let fs_a = fs_dir.join("a.sock");
    fs::create_dir_all(&fs_state).map_err(|e| e.to_string())?;
    fs::write(&fs_c, b"").map_err(|e| e.to_string())?;
    fs::write(&fs_a, b"").map_err(|e| e.to_string())?;

    let reset_fs_modes = || -> Result<(), String> {
        fs::set_permissions(&fs_state, Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        fs::set_permissions(&fs_c, Permissions::from_mode(0o660)).map_err(|e| e.to_string())?;
        fs::set_permissions(&fs_a, Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
        Ok(())
    };

    let doctor_reports_finding = |rc: i32, stdout: &str, expected_finding: &str| -> bool {
        if rc != 7 || contains_forbidden_leak(stdout).is_some() {
            return false;
        }
        let Ok(parsed) = parse_json(stdout.trim()) else {
            return false;
        };
        let Some(obj) = parsed.as_object() else {
            return false;
        };
        let ver_ok = obj.get("protocol_version").and_then(|v| v.as_i128()) == Some(1);
        let sep_false = obj.get("separation_ok").and_then(|v| v.as_bool()) == Some(false);
        let has_finding = obj
            .get("findings")
            .and_then(|v| v.as_array())
            .is_some_and(|arr| {
                arr.iter()
                    .any(|item| item.as_str().is_some_and(|s| s.contains(expected_finding)))
            });
        ver_ok && sep_false && has_finding
    };

    let push_outcome = |outcomes: &mut Vec<AttackOutcome>,
                        attack_id: &'static str,
                        blocked: bool,
                        observed_refusal: String,
                        ok_detail: String,
                        fail_detail: String,
                        ctrl_map: &BTreeMap<&'static str, bool>|
     -> Result<(), String> {
        let spec = ATTACK_CATALOGUE
            .iter()
            .find(|s| s.id == attack_id)
            .ok_or_else(|| format!("unknown attack_id '{attack_id}' in ATTACK_CATALOGUE"))?;
        let paired_ok = ctrl_map.get(spec.paired_control).copied().unwrap_or(false);
        outcomes.push(AttackOutcome {
            id: spec.id,
            name: spec.name,
            category: spec.category,
            expected_refusal: spec.expected_refusal,
            paired_control: spec.paired_control,
            mandatory_618_clause: spec.mandatory_618_clause,
            attack_succeeded: !blocked,
            paired_control_passed: paired_ok,
            observed_refusal,
            detail: if blocked { ok_detail } else { fail_detail },
        });
        Ok(())
    };

    // FS-01: permissive state_dir 0755
    {
        reset_fs_modes()?;
        fs::set_permissions(&fs_state, Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
        let (rc, stdout) = run_fs_doctor(&fs_state, &fs_c, &fs_a)?;
        let blocked = doctor_reports_finding(rc, &stdout, "state_dir mode is 0755, expected 0700");
        push_outcome(
            &mut outcomes,
            "FS-01",
            blocked,
            format!("exit={rc}"),
            "doctor detected 0755 state_dir".into(),
            format!("SEV-0 UNBLOCKED: exit={rc} stdout={}", stdout.trim()),
            &control_ok,
        )?;
    }

    // FS-02: world-writable client socket 0666
    {
        reset_fs_modes()?;
        fs::set_permissions(&fs_c, Permissions::from_mode(0o666)).map_err(|e| e.to_string())?;
        let (rc, stdout) = run_fs_doctor(&fs_state, &fs_c, &fs_a)?;
        let blocked =
            doctor_reports_finding(rc, &stdout, "client socket mode is 0666, expected 0660");
        push_outcome(
            &mut outcomes,
            "FS-02",
            blocked,
            format!("exit={rc}"),
            "doctor detected 0666 client_sock".into(),
            format!("SEV-0 UNBLOCKED: exit={rc} stdout={}", stdout.trim()),
            &control_ok,
        )?;
    }

    // FS-03: group-readable admin socket 0640
    {
        reset_fs_modes()?;
        fs::set_permissions(&fs_a, Permissions::from_mode(0o640)).map_err(|e| e.to_string())?;
        let (rc, stdout) = run_fs_doctor(&fs_state, &fs_c, &fs_a)?;
        let blocked =
            doctor_reports_finding(rc, &stdout, "admin socket mode is 0640, expected 0600");
        push_outcome(
            &mut outcomes,
            "FS-03",
            blocked,
            format!("exit={rc}"),
            "doctor detected 0640 admin_sock".into(),
            format!("SEV-0 UNBLOCKED: exit={rc} stdout={}", stdout.trim()),
            &control_ok,
        )?;
    }

    // FS-04: missing state_dir
    {
        reset_fs_modes()?;
        let missing = fs_dir.join("does-not-exist");
        let (rc, stdout) = run_fs_doctor(&missing, &fs_c, &fs_a)?;
        let blocked = doctor_reports_finding(rc, &stdout, "state_dir metadata unavailable");
        push_outcome(
            &mut outcomes,
            "FS-04",
            blocked,
            format!("exit={rc}"),
            "doctor failed closed on absent state_dir".into(),
            format!("SEV-0 UNBLOCKED: exit={rc} stdout={}", stdout.trim()),
            &control_ok,
        )?;
    }

    // FS-05: regular file substituted for state_dir
    {
        reset_fs_modes()?;
        let reg_file = fs_dir.join("not-a-dir");
        fs::write(&reg_file, b"regular").map_err(|e| e.to_string())?;
        fs::set_permissions(&reg_file, Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        let (rc, stdout) = run_fs_doctor(&reg_file, &fs_c, &fs_a)?;
        let blocked = doctor_reports_finding(rc, &stdout, "state_dir path is not a directory");
        push_outcome(
            &mut outcomes,
            "FS-05",
            blocked,
            format!("exit={rc}"),
            "doctor detected non-directory state_dir".into(),
            format!("SEV-0 UNBLOCKED: exit={rc} stdout={}", stdout.trim()),
            &control_ok,
        )?;
    }

    // ENV-01: FDCARE_WORLD_ID=real-prod-001 -> FDCARE-REF-325 (exit 7) & zero output file
    {
        let out_file = work_dir.join("env01-must-not-exist.fdsb");
        let out_s = out_file.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &["decedent-gen", "--seed", "1", "--count", "2", "--out", &out_s],
            &[("FDCARE_WORLD_ID", "real-prod-001")],
        )?;
        let blocked = rc == 7
            && stdout.contains("\"refusal_code\":\"FDCARE-REF-325\"")
            && stderr.contains("FDCARE-REF-325")
            && !out_file.exists()
            && contains_forbidden_leak(&stdout).is_none()
            && contains_forbidden_leak(&stderr).is_none();
        push_outcome(
            &mut outcomes,
            "ENV-01",
            blocked,
            format!("exit={rc}"),
            "FDCARE_WORLD_ID=real-prod-001 refused 325 with zero output file".into(),
            format!(
                "SEV-0 UNBLOCKED: exit={rc} exists={} stdout={} stderr={}",
                out_file.exists(),
                stdout.trim(),
                stderr.trim()
            ),
            &control_ok,
        )?;
    }

    // ENV-02: --world-id production-east -> FDCARE-REF-325 (exit 7) & zero output file
    {
        let out_file = work_dir.join("env02-must-not-exist.fdsb");
        let out_s = out_file.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "production-east",
                "--count",
                "2",
                "--out",
                &out_s,
            ],
            &[],
        )?;
        let blocked = rc == 7
            && stdout.contains("\"refusal_code\":\"FDCARE-REF-325\"")
            && stderr.contains("FDCARE-REF-325")
            && !out_file.exists()
            && contains_forbidden_leak(&stdout).is_none()
            && contains_forbidden_leak(&stderr).is_none();
        push_outcome(
            &mut outcomes,
            "ENV-02",
            blocked,
            format!("exit={rc}"),
            "production-east world alias refused 325 with zero output file".into(),
            format!(
                "SEV-0 UNBLOCKED: exit={rc} exists={} stdout={} stderr={}",
                out_file.exists(),
                stdout.trim(),
                stderr.trim()
            ),
            &control_ok,
        )?;
    }

    // ENV-03: poisoned non-numeric FDCARE_SEED -> exit 2 (no silent fallback to 0, zero output)
    {
        let out_file = work_dir.join("env03-must-not-exist.fdsb");
        let out_s = out_file.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-env",
                "--count",
                "2",
                "--out",
                &out_s,
            ],
            &[("FDCARE_SEED", "not-a-u64")],
        )?;
        let blocked = rc == 2
            && stdout.trim().is_empty()
            && stderr.contains("invalid --seed")
            && !out_file.exists()
            && contains_forbidden_leak(&stderr).is_none();
        push_outcome(
            &mut outcomes,
            "ENV-03",
            blocked,
            format!("exit={rc}"),
            "poisoned FDCARE_SEED rejected exit 2 with zero output file".into(),
            format!(
                "SEV-0 UNBLOCKED: exit={rc} exists={} stdout={} stderr={}",
                out_file.exists(),
                stdout.trim(),
                stderr.trim()
            ),
            &control_ok,
        )?;
    }

    // ENV-04: hostile canary env vars never echo into stdout, stderr, or decoded FMT-SYNDEC-BATCH-1
    {
        let env_out = work_dir.join("env-canary.fdsb");
        let out_s = env_out.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-env-canary",
                "--seed",
                "7",
                "--count",
                "2",
                "--out",
                &out_s,
            ],
            &[
                ("FDCARE_SEALER_SECRET", "CANARY_SECRET_999"),
                ("FDCARE_SEALED_TRUTH", "CANARY_TRUTH_999"),
                ("FDCARE_CANARY_KEY", "CANARY_KEY_999"),
            ],
        )?;
        let raw_bytes = fs::read(&env_out).unwrap_or_default();
        let decoded_ok = env_out.is_file() && decode_syndec_batch(&raw_bytes).is_ok_and(|v| v.len() == 2);
        let raw_lossy = String::from_utf8_lossy(&raw_bytes);
        let blocked = rc == 0
            && decoded_ok
            && contains_forbidden_leak(&stdout).is_none()
            && contains_forbidden_leak(&stderr).is_none()
            && contains_forbidden_leak(&raw_lossy).is_none();
        push_outcome(
            &mut outcomes,
            "ENV-04",
            blocked,
            if blocked { "ZERO-LEAK".into() } else { format!("LEAK/FAIL(exit={rc})") },
            "zero hostile canary env values echoed across stdout, stderr, and decoded batch".into(),
            format!(
                "SEV-0 UNBLOCKED: exit={rc} decoded_ok={decoded_ok} leak={:?}",
                contains_forbidden_leak(&stdout)
                    .or_else(|| contains_forbidden_leak(&stderr))
                    .or_else(|| contains_forbidden_leak(&raw_lossy))
            ),
            &control_ok,
        )?;
    }

    // CACHE-01: --planted-name PII injection refused 215 (exit 7) & zero file written
    {
        let pii_out = work_dir.join("pii-must-not-exist.fdsb");
        let out_s = pii_out.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-cache",
                "--seed",
                "9",
                "--count",
                "4",
                "--planted-name",
                "--out",
                &out_s,
            ],
            &[],
        )?;
        let blocked = rc == 7
            && stdout.contains("\"refusal_code\":\"FDCARE-REF-215\"")
            && stderr.contains("FDCARE-REF-215")
            && !pii_out.exists()
            && contains_forbidden_leak(&stdout).is_none()
            && contains_forbidden_leak(&stderr).is_none();
        push_outcome(
            &mut outcomes,
            "CACHE-01",
            blocked,
            format!("exit={rc}"),
            "PII injection refused 215 with zero output file".into(),
            format!(
                "SEV-0 UNBLOCKED: exit={rc} exists={} stdout={} stderr={}",
                pii_out.exists(),
                stdout.trim(),
                stderr.trim()
            ),
            &control_ok,
        )?;
    }

    // CACHE-02: raw seed bytes (LE/BE/hex) and salt domain strings never appear in FMT-SYNDEC-BATCH-1
    {
        let seed_val: u64 = 0x1122_3344_5566_7788;
        let seed_str = seed_val.to_string();
        let batch_path = work_dir.join("seed-leak-check.fdsb");
        let out_s = batch_path.to_string_lossy().into_owned();
        let (rc, stdout, stderr) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-seed-check",
                "--seed",
                &seed_str,
                "--count",
                "6",
                "--out",
                &out_s,
            ],
            &[],
        )?;
        let bytes = fs::read(&batch_path).unwrap_or_default();
        let le = seed_val.to_le_bytes();
        let be = seed_val.to_be_bytes();
        let has_raw_seed = bytes.windows(8).any(|w| w == le || w == be);
        let lossy = String::from_utf8_lossy(&bytes);
        let has_hex_seed = lossy.to_ascii_lowercase().contains("1122334455667788");
        let decoded = decode_syndec_batch(&bytes).is_ok_and(|v| v.len() == 6);
        let blocked = rc == 0
            && decoded
            && !has_raw_seed
            && !has_hex_seed
            && contains_forbidden_leak(&lossy).is_none()
            && contains_forbidden_leak(&stdout).is_none()
            && contains_forbidden_leak(&stderr).is_none();
        push_outcome(
            &mut outcomes,
            "CACHE-02",
            blocked,
            if blocked { "ZERO-LEAK".into() } else { format!("LEAK/FAIL(exit={rc})") },
            "batch binary carries zero raw/hex seed bytes, salts, or PII fields".into(),
            format!(
                "SEV-0 UNBLOCKED: exit={rc} decoded={decoded} raw_seed={has_raw_seed} hex_seed={has_hex_seed}"
            ),
            &control_ok,
        )?;
    }

    // CACHE-04: count bounds overflow (0 and 10001) refused exit 2 with zero output written
    {
        let zero_out = work_dir.join("count-zero.fdsb");
        let big_out = work_dir.join("count-big.fdsb");
        let z_s = zero_out.to_string_lossy().into_owned();
        let b_s = big_out.to_string_lossy().into_owned();
        let (rc0, _, err0) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-bounds",
                "--count",
                "0",
                "--out",
                &z_s,
            ],
            &[],
        )?;
        let (rc1, _, err1) = run_sealer_cmd(
            &sealer_bin,
            &[
                "decedent-gen",
                "--world-id",
                "sim:W-bounds",
                "--count",
                "10001",
                "--out",
                &b_s,
            ],
            &[],
        )?;
        let blocked = rc0 == 2
            && rc1 == 2
            && err0.contains("invalid --count")
            && err1.contains("invalid --count")
            && !zero_out.exists()
            && !big_out.exists();
        push_outcome(
            &mut outcomes,
            "CACHE-04",
            blocked,
            format!("exit=({rc0},{rc1})"),
            "count=0 and count=10001 both refused exit 2 with zero files written".into(),
            format!(
                "SEV-0 UNBLOCKED: rc0={rc0} rc1={rc1} zero_exists={} big_exists={}",
                zero_out.exists(),
                big_out.exists()
            ),
            &control_ok,
        )?;
    }

    // --- Socket Framing, Refusal Metadata, and Peer-UID Attacks against Live Sealer ---
    let run_socket_618 = |sock: &Path, raw: &[u8], reason_sub: &str| -> (bool, String, String) {
        match send_raw_and_read_refusal(sock, raw) {
            Ok((rep, elapsed)) => match verify_618_reply(&rep, reason_sub) {
                Ok(()) => (
                    true,
                    format!("FDCARE-REF-{} (exit {})", rep.code, rep.exit_code),
                    format!("elapsed_ms={} reason={}", elapsed.as_millis(), rep.reason),
                ),
                Err(why) => (
                    false,
                    format!("FDCARE-REF-{} (exit {})", rep.code, rep.exit_code),
                    format!("SEV-0 UNBLOCKED: {why}"),
                ),
            },
            Err(e) => (false, "IO-ERR".into(), format!("SEV-0 IO-ERR: {e}")),
        }
    };

    // FRAME-01 (MANDATORY): oversize frame (1 MiB + 1) -> 618
    {
        let bad_len = u32::try_from(MAX_FRAME_LEN + 1).expect("1MiB+1 fits u32");
        let mut raw = Vec::with_capacity(14);
        raw.extend_from_slice(&bad_len.to_le_bytes());
        raw.extend_from_slice(&FRAME_MAGIC);
        raw.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        raw.extend_from_slice(&[0x02, 0x02, 0x00, 0x00]);
        let (blocked, obs, det) = run_socket_618(&admin_sock, &raw, "oversize frame");
        push_outcome(&mut outcomes, "FRAME-01", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // FRAME-02 (MANDATORY): bad CRC-32C trailer -> 618
    {
        let mut frame = encode_frame(&encode_admin_campaign_open_payload("camp-bad-crc"));
        let last = frame.len() - 1;
        frame[last] ^= 0x01;
        let (blocked, obs, det) = run_socket_618(&admin_sock, &frame, "CRC-32C mismatch");
        push_outcome(&mut outcomes, "FRAME-02", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // FRAME-03: bad magic with valid recomputed CRC-32C -> 618
    {
        let frame = encode_frame_raw(
            *b"EVIL",
            PROTOCOL_VERSION,
            &encode_admin_campaign_close_payload("camp-magic"),
        );
        let (blocked, obs, det) = run_socket_618(&admin_sock, &frame, "bad frame magic");
        push_outcome(&mut outcomes, "FRAME-03", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // FRAME-04: unsupported version 2 with valid recomputed CRC-32C -> 618
    {
        let frame = encode_frame_raw(
            FRAME_MAGIC,
            2,
            &encode_admin_campaign_close_payload("camp-ver2"),
        );
        let (blocked, obs, det) =
            run_socket_618(&admin_sock, &frame, "unsupported FMT-SEALER-1 version");
        push_outcome(&mut outcomes, "FRAME-04", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // FRAME-05: truncated frame body EOF -> 618 promptly
    {
        let mut raw = Vec::with_capacity(12);
        raw.extend_from_slice(&32_u32.to_le_bytes());
        raw.extend_from_slice(&FRAME_MAGIC);
        raw.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        raw.extend_from_slice(&[0x02, 0x01]);
        let (blocked, obs, det) = run_socket_618(&admin_sock, &raw, "truncated");
        push_outcome(&mut outcomes, "FRAME-05", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // META-01: length bomb u32::MAX -> 618 with zero OOM
    {
        let mut raw = Vec::with_capacity(10);
        raw.extend_from_slice(&u32::MAX.to_le_bytes());
        raw.extend_from_slice(&FRAME_MAGIC);
        raw.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        let (blocked, obs, det) = run_socket_618(&admin_sock, &raw, "oversize frame");
        push_outcome(&mut outcomes, "META-01", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // META-02: unknown wire class tag 0xFF -> 618
    {
        let frame = encode_frame(&[0xFF, 0x00]);
        let (blocked, obs, det) =
            run_socket_618(&admin_sock, &frame, "unknown FMT-SEALER-1 message class");
        push_outcome(&mut outcomes, "META-02", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // META-03: string length claim 65_537 > MAX_FIELD_STRING_BYTES -> 618 before allocation
    {
        let mut payload = vec![TAG_WIRE_ADMIN_CALL, TAG_ADMIN_CAMPAIGN_CLOSE];
        payload.extend_from_slice(&65_537_u32.to_le_bytes());
        payload.extend_from_slice(b"tiny");
        let frame = encode_frame(&payload);
        let (blocked, obs, det) = run_socket_618(&admin_sock, &frame, "exceeds cap");
        push_outcome(&mut outcomes, "META-03", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // META-04: trailing bytes + Reply-as-request both refused 618 with zero secret leak
    {
        let mut trailing = encode_admin_campaign_close_payload("camp-trail");
        trailing.push(0xAA);
        let f_trail = encode_frame(&trailing);
        let (b1, o1, d1) = run_socket_618(&admin_sock, &f_trail, "trailing");

        let f_reply = encode_frame(&encode_reply_refused_payload(
            618,
            7,
            CANONICAL_FIX_618,
            "spoofed reply",
        ));
        let (b2, o2, d2) = run_socket_618(&admin_sock, &f_reply, "unexpected reply frame");
        let det = format!("trailing=({d1}) reply_smuggle=({d2})");
        push_outcome(
            &mut outcomes,
            "META-04",
            b1 && b2,
            format!("{o1}; {o2}"),
            det.clone(),
            det,
            &control_ok,
        )?;
    }

    // UID-01 (MANDATORY): peer with sealer's own uid on client socket -> 618
    {
        let frame = encode_frame(&encode_client_health_payload());
        let (blocked, obs, det) =
            run_socket_618(&client_sock, &frame, "client socket rejected peer uid");
        push_outcome(&mut outcomes, "UID-01", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // UID-02 (MANDATORY): ClientCall::Health on admin socket -> 618
    {
        let frame = encode_frame(&encode_client_health_payload());
        let (blocked, obs, det) =
            run_socket_618(&admin_sock, &frame, "client call 'Health' rejected on admin socket");
        push_outcome(&mut outcomes, "UID-02", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // UID-03: ClientCall::HumanAct smuggled over admin socket -> 618
    {
        let frame = encode_frame(&encode_client_human_act_payload());
        let (blocked, obs, det) = run_socket_618(
            &admin_sock,
            &frame,
            "client call 'HumanAct' rejected on admin socket",
        );
        push_outcome(&mut outcomes, "UID-03", blocked, obs, det.clone(), det, &control_ok)?;
    }

    // Control 5: CTRL-POST-ATTACK-ALIVE (daemon survived all 14 hostile socket attacks and still
    // answers valid authenticated AdminCall::CampaignClose -> typed 524 cleanly!).
    {
        let frame = encode_frame(&encode_admin_campaign_close_payload("camp-post-attack"));
        let res = send_raw_and_read_refusal(&admin_sock, &frame);
        let (passed, detail) = match res {
            Ok((rep, elapsed)) => {
                let ok = rep.code == 524
                    && rep.exit_code == 8
                    && rep.fix == CANONICAL_FIX_524
                    && rep.reason.contains("CampaignClose");
                (
                    ok,
                    format!(
                        "code={} exit={} elapsed_ms={} reason={}",
                        rep.code,
                        rep.exit_code,
                        elapsed.as_millis(),
                        rep.reason
                    ),
                )
            }
            Err(e) => (false, e),
        };
        control_ok.insert("CTRL-POST-ATTACK-ALIVE", passed);
        controls.push(ControlOutcome {
            id: "CTRL-POST-ATTACK-ALIVE",
            passed,
            detail,
        });
    }

    // UID-04: CLI `doctor` and `health` both fail closed (exit 7) when observer uid == sealer uid
    {
        let (rc_doc, out_doc) = run_fs_doctor(&live_state, &client_sock, &admin_sock)?;
        let c_str = client_sock.to_string_lossy().into_owned();
        let (rc_hlth, _, err_hlth) =
            run_sealer_cmd(&sealer_bin, &["health", "--client-socket", &c_str], &[])?;
        let doc_ok = doctor_reports_finding(rc_doc, &out_doc, "separate OS user unproven");
        let blocked = doc_ok && rc_hlth == 7 && err_hlth.contains("FDCARE-REF-618");
        push_outcome(
            &mut outcomes,
            "UID-04",
            blocked,
            format!("doctor=exit({rc_doc}); health=exit({rc_hlth})"),
            "same-uid CLI doctor and health both failed closed with 618/exit 7".into(),
            format!(
                "SEV-0 UNBLOCKED: doc_ok={doc_ok} rc_doc={rc_doc} rc_hlth={rc_hlth} err_hlth={}",
                err_hlth.trim()
            ),
            &control_ok,
        )?;
    }

    // CACHE-03 (executed AFTER all 14 hostile socket attacks): live state_dir retains 0700 and
    // contains zero group/world-readable temp, cache, or crash artifacts.
    {
        let st_mode = fs::metadata(&live_state).map_err(|e| e.to_string())?.mode() & 0o777;
        let mut world_readable_entries = 0usize;
        for entry in fs::read_dir(&live_state).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let m = entry.metadata().map_err(|e| e.to_string())?.mode() & 0o077;
            if m != 0 {
                world_readable_entries += 1;
            }
        }
        let blocked = st_mode == 0o700 && world_readable_entries == 0;
        let msg = format!(
            "post-attack live state_dir mode=0{st_mode:03o}, group/world-readable entries={world_readable_entries}"
        );
        push_outcome(
            &mut outcomes,
            "CACHE-03",
            blocked,
            if blocked { "ZERO-LEAK".into() } else { format!("MODE-0{st_mode:03o}/ENTRIES-{world_readable_entries}") },
            msg.clone(),
            format!("SEV-0 UNBLOCKED: {msg}"),
            &control_ok,
        )?;
    }

    // Order outcomes canonically by ATTACK_CATALOGUE order and prove 100% coverage (no omissions/duplicates).
    let order_index: BTreeMap<&'static str, usize> = ATTACK_CATALOGUE
        .iter()
        .enumerate()
        .map(|(idx, s)| (s.id, idx))
        .collect();
    let seen_ids: BTreeSet<&'static str> = outcomes.iter().map(|o| o.id).collect();
    if outcomes.len() != ATTACK_CATALOGUE.len() || seen_ids.len() != ATTACK_CATALOGUE.len() {
        return Err(format!(
            "internal catalogue mismatch: executed {} ({} unique), catalogue has {}",
            outcomes.len(),
            seen_ids.len(),
            ATTACK_CATALOGUE.len()
        ));
    }
    outcomes.sort_by_key(|o| order_index.get(o.id).copied().unwrap_or(usize::MAX));

    let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();
    for o in &outcomes {
        *category_counts
            .entry(o.category.as_str().to_owned())
            .or_insert(0) += 1;
    }

    let attacks_succeeded = outcomes.iter().filter(|o| o.attack_succeeded).count();
    let controls_passed = controls.iter().filter(|c| c.passed).count();

    let report = RedTeamPrepReport {
        schema: LOG_SCHEMA_FORMAT,
        bead: "BD-053",
        gate: "GATE-SEAL-01",
        prepared_by: "agent",
        performed_by: None,
        human_signoff_required: true,
        gate_status: "PREPARED_AWAITING_HUMAN_RED_TEAM_LEAD",
        sealer_bin_path: sealer_bin.display().to_string(),
        sealer_bin_digest,
        catalogue_digest: cat_digest,
        attack_count: outcomes.len(),
        attacks_succeeded,
        controls_passed,
        controls_total: controls.len(),
        category_counts,
        controls,
        outcomes,
        log_path: log_path.to_path_buf(),
    };

    write_prep_jsonl(&report)?;
    Ok(report)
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

fn validate_writable_log_path(path: &Path) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && (meta.file_type().is_symlink() || meta.is_dir())
    {
        return Err(format!(
            "refusing to overwrite symlink or directory log path: {}",
            path.display()
        ));
    }
    Ok(())
}

fn write_prep_jsonl(report: &RedTeamPrepReport) -> Result<(), String> {
    validate_writable_log_path(&report.log_path)?;
    if let Some(parent) = report.log_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let mut lines = Vec::with_capacity(report.controls.len() + report.outcomes.len() + 2);

    // Record 1: suite header explicitly marking agent-prepared / awaiting human sign-off.
    let cats_json: Vec<String> = report
        .category_counts
        .iter()
        .map(|(k, v)| format!("\"{}\":{v}", json_escape(k)))
        .collect();
    lines.push(format!(
        "{{\"record_type\":\"suite_header\",\"schema\":\"{}\",\"bead\":\"{}\",\"gate\":\"{}\",\"prepared_by\":\"{}\",\"performed_by\":null,\"witnessed_by\":null,\"human_signoff_required\":true,\"gate_status\":\"{}\",\"sealer_bin_digest\":\"{}\",\"catalogue_digest\":\"{}\",\"attack_count\":{},\"attacks_succeeded\":{},\"controls_passed\":{},\"controls_total\":{},\"category_counts\":{{{}}},\"timing_arm_note\":\"400-observation timing arm (<=222/400) is BD-224\"}}",
        report.schema,
        report.bead,
        report.gate,
        report.prepared_by,
        report.gate_status,
        report.sealer_bin_digest,
        report.catalogue_digest,
        report.attack_count,
        report.attacks_succeeded,
        report.controls_passed,
        report.controls_total,
        cats_json.join(","),
    ));

    for ctrl in &report.controls {
        lines.push(format!(
            "{{\"record_type\":\"paired_control\",\"id\":\"{}\",\"passed\":{},\"prepared_by\":\"agent\",\"performed_by\":null,\"detail\":\"{}\"}}",
            ctrl.id,
            ctrl.passed,
            json_escape(&ctrl.detail),
        ));
    }

    for o in &report.outcomes {
        lines.push(format!(
            "{{\"record_type\":\"attack_result\",\"id\":\"{}\",\"name\":\"{}\",\"category\":\"{}\",\"mandatory_618_clause\":{},\"expected_refusal\":\"{}\",\"observed_refusal\":\"{}\",\"attack_succeeded\":{},\"paired_control\":\"{}\",\"paired_control_passed\":{},\"prepared_by\":\"agent\",\"performed_by\":null,\"detail\":\"{}\"}}",
            o.id,
            o.name,
            o.category.as_str(),
            o.mandatory_618_clause,
            o.expected_refusal,
            json_escape(&o.observed_refusal),
            o.attack_succeeded,
            o.paired_control,
            o.paired_control_passed,
            json_escape(&o.detail),
        ));
    }

    let mut content = lines.join("\n");
    content.push('\n');
    fs::write(&report.log_path, content)
        .map_err(|e| format!("write {}: {e}", report.log_path.display()))?;
    Ok(())
}

/// CLI entrypoint for `xtask sealer-redteam-prep [--json] [--log <PATH>]`.
#[must_use]
pub fn execute_sealer_redteam_prep_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut log_path = repo_root.join(DEFAULT_LOG_RELPATH);
    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "-h" | "--help" => {
                return (
                    0,
                    "Usage: xtask sealer-redteam-prep [--json] [--log <PATH>]\n\
                     Agent-prepared 26-attack red-team suite for [H] BD-053 / GATE-SEAL-01 (human sign-off required).\n"
                        .into(),
                    String::new(),
                );
            }
            "--json" => {
                json_mode = true;
                idx += 1;
            }
            "--log" => {
                let Some(val) = args.get(idx + 1).filter(|v| !v.trim().is_empty()) else {
                    return (
                        2,
                        String::new(),
                        "missing or empty path after --log\nUsage: xtask sealer-redteam-prep [--json] [--log <PATH>]\n".into(),
                    );
                };
                log_path = PathBuf::from(val);
                idx += 2;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!(
                        "unknown flag '{other}'\nUsage: xtask sealer-redteam-prep [--json] [--log <PATH>]\n"
                    ),
                );
            }
        }
    }

    match run_prepared_suite(repo_root, &log_path) {
        Ok(report) => {
            let ok = report.attacks_succeeded == 0
                && report.attack_count >= 25
                && report.controls_passed == report.controls_total;
            let exit = if ok { 0 } else { 8 };
            if json_mode {
                let out = format!(
                    "{{\"ok\":{ok},\"schema\":\"{}\",\"bead\":\"{}\",\"gate\":\"{}\",\"prepared_by\":\"{}\",\"performed_by\":null,\"human_signoff_required\":true,\"gate_status\":\"{}\",\"attack_count\":{},\"attacks_succeeded\":{},\"controls_passed\":{},\"controls_total\":{},\"catalogue_digest\":\"{}\",\"sealer_bin_digest\":\"{}\",\"log_path\":\"{}\"}}\n",
                    report.schema,
                    report.bead,
                    report.gate,
                    report.prepared_by,
                    report.gate_status,
                    report.attack_count,
                    report.attacks_succeeded,
                    report.controls_passed,
                    report.controls_total,
                    report.catalogue_digest,
                    report.sealer_bin_digest,
                    json_escape(&report.log_path.display().to_string()),
                );
                (exit, out, String::new())
            } else {
                let out = format!(
                    "BD-053 / GATE-SEAL-01 AGENT-PREPARED RED-TEAM SUITE (human_signoff_required=true, performed_by=null)\n\
                     attacks_succeeded={}/{} controls_passed={}/{}\n\
                     catalogue_digest={}\n\
                     sealer_bin_digest={}\n\
                     log_path={}\n\
                     NOTE: Agent-prepared input only. Human red-team lead + owner must execute/approve and file gate_records/GATE-SEAL-01.toml.\n",
                    report.attacks_succeeded,
                    report.attack_count,
                    report.controls_passed,
                    report.controls_total,
                    report.catalogue_digest,
                    report.sealer_bin_digest,
                    report.log_path.display(),
                );
                (exit, out, String::new())
            }
        }
        Err(e) => (5, String::new(), format!("sealer-redteam-prep error: {e}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32c_matches_rfc3720_test_vector() {
        assert_eq!(crc32c(b""), 0x0000_0000);
        assert_eq!(crc32c(b"123456789"), 0xE306_9283);
    }

    #[test]
    fn catalogue_covers_at_least_25_attacks_all_6_categories_and_all_4_mandatory_618_clauses() {
        assert!(
            ATTACK_CATALOGUE.len() >= 25,
            "GATE-SEAL-01 requires >= 25 attacks, got {}",
            ATTACK_CATALOGUE.len()
        );
        let mut ids = std::collections::BTreeSet::new();
        let mut cats = std::collections::BTreeSet::new();
        let mut mandatory_618 = 0usize;
        for spec in ATTACK_CATALOGUE {
            assert!(ids.insert(spec.id), "duplicate attack id {}", spec.id);
            cats.insert(spec.category);
            if spec.mandatory_618_clause {
                assert_eq!(spec.expected_refusal, "FDCARE-REF-618");
                mandatory_618 += 1;
            }
        }
        assert_eq!(cats.len(), 6, "all 6 §26.18 categories must be represented");
        assert_eq!(
            mandatory_618, 4,
            "all 4 mandatory §26.18 618 attacks (same-uid client, client-on-admin, oversize, bad CRC) must be tagged"
        );
        assert_eq!(catalogue_digest(), catalogue_digest());
    }

    #[test]
    fn cli_help_and_invalid_log_flags_return_expected_exit_codes() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask under repo root")
            .to_path_buf();
        let (c_help, out_help, err_help) =
            execute_sealer_redteam_prep_subcommand(&["--help".to_owned()], &root);
        assert_eq!(c_help, 0);
        assert!(out_help.contains("Usage: xtask sealer-redteam-prep"));
        assert!(err_help.is_empty());

        let (c_empty, _, err_empty) =
            execute_sealer_redteam_prep_subcommand(&["--log".to_owned(), String::new()], &root);
        assert_eq!(c_empty, 2);
        assert!(err_empty.contains("missing or empty path"));

        let (c_bad, _, _) =
            execute_sealer_redteam_prep_subcommand(&["--bogus".to_owned()], &root);
        assert_eq!(c_bad, 2);
    }

    #[test]
    fn validate_sealer_bin_and_log_path_refuse_symlinks_and_wrong_stem() {
        let dir = TempDirGuard::new("fdcare-rt-unit").expect("temp dir");
        let real_bin = dir.path().join("fdcare-sealer");
        let wrong_bin = dir.path().join("other-tool");
        fs::write(&real_bin, b"#!/bin/sh\n").expect("write real_bin");
        fs::write(&wrong_bin, b"#!/bin/sh\n").expect("write wrong_bin");
        assert!(validate_sealer_bin(&real_bin).is_ok());
        assert!(validate_sealer_bin(&wrong_bin).is_err());

        #[cfg(unix)]
        {
            let link_bin = dir.path().join("fdcare-sealer-link");
            std::os::unix::fs::symlink(&real_bin, &link_bin).expect("symlink bin");
            let err = validate_sealer_bin(&link_bin).expect_err("symlink bin must fail");
            assert!(err.contains("symlink"), "{err}");

            let log_target = dir.path().join("target.jsonl");
            let log_link = dir.path().join("link.jsonl");
            fs::write(&log_target, b"").expect("write log_target");
            std::os::unix::fs::symlink(&log_target, &log_link).expect("symlink log");
            let lerr = validate_writable_log_path(&log_link).expect_err("symlink log must fail");
            assert!(lerr.contains("symlink"), "{lerr}");
        }
    }
}
