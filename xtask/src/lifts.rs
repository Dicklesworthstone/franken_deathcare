//! Lift verification, origin archive, P-9 source-availability receipt, and `GATE-LIFT-01`
//! (`xtask check-lifts`, `unit:xtask::lifts`; plan §29.5 P-8/P-9, §30.7–§30.9, BD-022).
//!
//! Std-only (`#![forbid(unsafe_code)]`; uses `fdcare-core::ids::Digest32`,
//! `fdcare-core::lift::golden_vectors`, `crate::toml_lite`, and `crate::stack`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::lift::golden_vectors::{
    evaluate_l01_vectors, evaluate_l02_det_10k, evaluate_l03_philox_10k_x16,
    evaluate_l04_eproc_paths,
};

use crate::stack::{StackLock, StackTraceEvent};
use crate::toml_lite::{self, Document, Value};

/// Authoritative P-9 receipt schema identifier.
pub const LIFT_RECEIPT_SCHEMA: &str = "fdcare.lift_origin_receipt/1";

/// Valid `replica_status` values in a P-9 source-availability receipt.
pub const VALID_REPLICA_STATUSES: &[&str] = &["LocalOnlyPendingReplica", "Replicated"];

/// Structured refusal emitted by `xtask check-lifts` (`GATE-LIFT-01`, §30.8, §29.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftFailure {
    pub code: &'static str,
    pub name: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub lift_id: Option<String>,
    pub detail: String,
}

impl LiftFailure {
    /// `FDCARE-REF-527` (`LiftDrift`, exit `8`, fix `"a new lift row or analogue"`).
    #[must_use]
    pub fn lift_drift(lift_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-527",
            name: "LiftDrift",
            exit_code: 8,
            fix: "a new lift row or analogue",
            lift_id,
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-513` (`StackLockDrift`, exit `6`, fix `"xtask stack drift"`).
    #[must_use]
    pub fn stack_lock_drift(lift_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-513",
            name: "StackLockDrift",
            exit_code: 6,
            fix: "xtask stack drift",
            lift_id,
            detail: detail.into(),
        }
    }

    /// Render a refusal as deterministic single-line robot JSON for `xtask` CLI / e2e harness.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(224);
        out.push_str("{\"ok\":false,\"refusal_code\":\"");
        push_json_escaped(&mut out, self.code);
        out.push_str("\",\"refusal_name\":\"");
        push_json_escaped(&mut out, self.name);
        out.push_str("\",\"exit_code\":");
        out.push_str(&self.exit_code.to_string());
        out.push_str(",\"refusal_fix\":\"");
        push_json_escaped(&mut out, self.fix);
        out.push_str("\",\"lift_id\":");
        match self.lift_id.as_deref() {
            Some(id) => {
                out.push('"');
                push_json_escaped(&mut out, id);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

impl fmt::Display for LiftFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.lift_id {
            Some(id) => write!(
                f,
                "{} {} (exit {}, lift={id}): {} [fix: {}]",
                self.code, self.name, self.exit_code, self.detail, self.fix
            ),
            None => write!(
                f,
                "{} {} (exit {}): {} [fix: {}]",
                self.code, self.name, self.exit_code, self.detail, self.fix
            ),
        }
    }
}

impl std::error::Error for LiftFailure {}

/// Parsed P-9 source-availability receipt (`origin_archive/receipts/<STACK_ROW>.toml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftOriginReceipt {
    pub schema: String,
    pub stack_row: String,
    pub origin: String,
    pub rev: String,
    pub retrieval_method: String,
    pub retrieval_path: String,
    pub retrieved_by: String,
    pub retrieved_at: String,
    pub remote_fetchable: bool,
    pub replica_status: String,
    pub cas_root: String,
    pub tree_archive_blake3: String,
    pub tree_archive_bytes: usize,
    pub origin_license_blob: String,
    pub origin_license_blake3: String,
    pub files: Vec<ReceiptFileEntry>,
    pub goldens: Vec<ReceiptGoldenEntry>,
}

/// One `[[file]]` entry in a P-9 lift origin receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptFileEntry {
    pub lift_id: String,
    pub origin_path: String,
    pub target_path: String,
    pub git_blob_sha1: String,
    pub origin_blake3: String,
    pub lifted_blake3: String,
    pub lines: usize,
    pub adaptation: String,
}

/// One `[[golden]]` entry in a P-9 lift origin receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptGoldenEntry {
    pub lift_id: String,
    pub golden_id: String,
    pub path: String,
    pub blake3: String,
}

/// Summary report returned when `xtask check-lifts` (`GATE-LIFT-01`) passes cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftCheckReport {
    pub verified_lifts: Vec<String>,
    pub verified_files: usize,
    pub verified_goldens: usize,
    pub verified_origin_git: bool,
    pub receipt_path: String,
    pub replica_status: String,
    pub remote_fetchable: bool,
    pub tree_archive_blake3: String,
    pub trace: Vec<StackTraceEvent>,
}

impl LiftCheckReport {
    /// Deterministic single-line robot JSON summary.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(320);
        out.push_str("{\"ok\":true,\"gate\":\"GATE-LIFT-01\",\"verified_lifts\":");
        out.push_str(&self.verified_lifts.len().to_string());
        out.push_str(",\"verified_files\":");
        out.push_str(&self.verified_files.to_string());
        out.push_str(",\"verified_goldens\":");
        out.push_str(&self.verified_goldens.to_string());
        out.push_str(",\"replica_status\":\"");
        push_json_escaped(&mut out, &self.replica_status);
        out.push_str("\",\"remote_fetchable\":");
        out.push_str(if self.remote_fetchable {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"tree_archive_blake3\":\"");
        push_json_escaped(&mut out, &self.tree_archive_blake3);
        out.push_str("\"}");
        out
    }
}

/// Options for `check_lifts`.
#[derive(Debug, Clone, Default)]
pub struct LiftCheckOptions {
    /// Optional local path to the origin git repository (`frankensim`) for live `git show` parity.
    /// When `None`, `check_lifts` verifies against the committed BLAKE3-keyed origin archive +
    /// git blob SHA-1s (allowing offline verification on CI workers without sibling repos).
    pub origin_repo: Option<PathBuf>,
    /// Optional alternate stack lock file path (defaults to `<repo_root>/franken-stack.lock`).
    pub stack_lock_override: Option<PathBuf>,
}

// ============================================================================
// Pure-Rust SHA-1 for exact Git blob SHA-1 computation (`"blob <len>\0" || data`)
// ============================================================================

/// Compute the exact 40-character lowercase hex Git blob SHA-1 for `content`
/// (`SHA-1("blob <len>\0" || content)`).
#[must_use]
pub fn git_blob_sha1_hex(content: &[u8]) -> String {
    let header = format!("blob {}\0", content.len());
    let mut input = Vec::with_capacity(header.len() + content.len());
    input.extend_from_slice(header.as_bytes());
    input.extend_from_slice(content);
    sha1_hex(&input)
}

/// Pure-Rust FIPS 180-4 SHA-1 implementation (used strictly for Git object-id verification).
#[must_use]
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0x00);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 80];
    for chunk in padded.as_chunks::<64>().0 {
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let off = i * 4;
            *word =
                u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }

        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }

        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

// ============================================================================
// Receipt Parsing & Audited Mechanical Adaptation Verification
// ============================================================================

/// Parse and validate a P-9 lift origin receipt TOML file.
pub fn parse_origin_receipt(raw: &str) -> Result<LiftOriginReceipt, LiftFailure> {
    let doc = toml_lite::parse(raw)
        .map_err(|e| LiftFailure::lift_drift(None, format!("failed to parse P-9 receipt: {e}")))?;
    let r = doc
        .get("receipt")
        .and_then(Value::as_table)
        .ok_or_else(|| LiftFailure::lift_drift(None, "P-9 receipt missing [receipt] table"))?;

    let schema = req_str(r, "schema", None)?;
    if schema != LIFT_RECEIPT_SCHEMA {
        return Err(LiftFailure::lift_drift(
            None,
            format!("P-9 receipt schema '{schema}' != expected '{LIFT_RECEIPT_SCHEMA}'"),
        ));
    }
    let stack_row = req_str(r, "stack_row", None)?;
    let origin = req_str(r, "origin", None)?;
    let rev = req_str(r, "rev", None)?;
    if !is_hex_len(&rev, 40) {
        return Err(LiftFailure::stack_lock_drift(
            Some(stack_row),
            format!("P-9 receipt rev '{rev}' violates P-9 (must be 40-char lowercase hex)"),
        ));
    }
    let retrieval_method = req_str(r, "retrieval_method", None)?;
    let retrieval_path = req_str(r, "retrieval_path", None)?;
    let retrieved_by = req_str(r, "retrieved_by", None)?;
    let retrieved_at = req_str(r, "retrieved_at", None)?;
    let remote_fetchable = r
        .get("remote_fetchable")
        .and_then(Value::as_bool)
        .ok_or_else(|| {
            LiftFailure::lift_drift(None, "P-9 receipt missing boolean 'remote_fetchable'")
        })?;
    let replica_status = req_str(r, "replica_status", None)?;
    if !VALID_REPLICA_STATUSES.contains(&replica_status.as_str()) {
        return Err(LiftFailure::lift_drift(
            None,
            format!(
                "P-9 receipt invalid replica_status '{replica_status}' (expected one of {VALID_REPLICA_STATUSES:?})"
            ),
        ));
    }
    if replica_status == "LocalOnlyPendingReplica" && remote_fetchable {
        return Err(LiftFailure::lift_drift(
            None,
            "P-9 receipt contradictory: LocalOnlyPendingReplica must have remote_fetchable = false",
        ));
    }
    let cas_root = req_str(r, "cas_root", None)?;
    let tree_archive_blake3 = req_str(r, "tree_archive_blake3", None)?;
    if !is_hex_len(&tree_archive_blake3, 64) {
        return Err(LiftFailure::lift_drift(
            None,
            format!("P-9 receipt tree_archive_blake3 '{tree_archive_blake3}' must be 64-char hex"),
        ));
    }
    let tree_archive_bytes = r
        .get("tree_archive_bytes")
        .and_then(Value::as_int)
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n > 0)
        .ok_or_else(|| {
            LiftFailure::lift_drift(None, "P-9 receipt missing positive 'tree_archive_bytes'")
        })?;
    let origin_license_blob = req_str(r, "origin_license_blob", None)?;
    let origin_license_blake3 = req_str(r, "origin_license_blake3", None)?;
    if !is_hex_len(&origin_license_blob, 40) || !is_hex_len(&origin_license_blake3, 64) {
        return Err(LiftFailure::lift_drift(
            None,
            "P-9 receipt origin_license_blob/blake3 have invalid hex length",
        ));
    }

    let raw_files = doc
        .get("file")
        .and_then(Value::as_array)
        .ok_or_else(|| LiftFailure::lift_drift(None, "P-9 receipt missing [[file]] entries"))?;
    let mut files = Vec::with_capacity(raw_files.len());
    for item in raw_files {
        let tbl = item
            .as_table()
            .ok_or_else(|| LiftFailure::lift_drift(None, "P-9 receipt [[file]] entry not table"))?;
        let lift_id = req_str(tbl, "lift_id", None)?;
        let origin_path = req_str(tbl, "origin_path", Some(&lift_id))?;
        let target_path = req_str(tbl, "target_path", Some(&lift_id))?;
        let git_blob_sha1 = req_str(tbl, "git_blob_sha1", Some(&lift_id))?;
        let origin_blake3 = req_str(tbl, "origin_blake3", Some(&lift_id))?;
        let lifted_blake3 = req_str(tbl, "lifted_blake3", Some(&lift_id))?;
        let adaptation = req_str(tbl, "adaptation", Some(&lift_id))?;
        let lines = tbl
            .get("lines")
            .and_then(Value::as_int)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n > 0)
            .ok_or_else(|| {
                LiftFailure::lift_drift(
                    Some(lift_id.clone()),
                    format!("P-9 receipt file '{origin_path}' missing positive 'lines'"),
                )
            })?;
        if !is_hex_len(&git_blob_sha1, 40)
            || !is_hex_len(&origin_blake3, 64)
            || !is_hex_len(&lifted_blake3, 64)
        {
            return Err(LiftFailure::lift_drift(
                Some(lift_id),
                format!("P-9 receipt file '{origin_path}' has invalid blob/blake3 hex digest"),
            ));
        }
        files.push(ReceiptFileEntry {
            lift_id,
            origin_path,
            target_path,
            git_blob_sha1,
            origin_blake3,
            lifted_blake3,
            lines,
            adaptation,
        });
    }

    let raw_goldens = doc
        .get("golden")
        .and_then(Value::as_array)
        .ok_or_else(|| LiftFailure::lift_drift(None, "P-9 receipt missing [[golden]] entries"))?;
    let mut goldens = Vec::with_capacity(raw_goldens.len());
    for item in raw_goldens {
        let tbl = item.as_table().ok_or_else(|| {
            LiftFailure::lift_drift(None, "P-9 receipt [[golden]] entry not table")
        })?;
        let lift_id = req_str(tbl, "lift_id", None)?;
        let golden_id = req_str(tbl, "golden_id", Some(&lift_id))?;
        let path = req_str(tbl, "path", Some(&lift_id))?;
        let blake3 = req_str(tbl, "blake3", Some(&lift_id))?;
        if !is_hex_len(&blake3, 64) {
            return Err(LiftFailure::lift_drift(
                Some(lift_id),
                format!("P-9 receipt golden '{golden_id}' blake3 must be 64-char hex"),
            ));
        }
        goldens.push(ReceiptGoldenEntry {
            lift_id,
            golden_id,
            path,
            blake3,
        });
    }

    Ok(LiftOriginReceipt {
        schema,
        stack_row,
        origin,
        rev,
        retrieval_method,
        retrieval_path,
        retrieved_by,
        retrieved_at,
        remote_fetchable,
        replica_status,
        cas_root,
        tree_archive_blake3,
        tree_archive_bytes,
        origin_license_blob,
        origin_license_blake3,
        files,
        goldens,
    })
}

/// Strip the 6-line E028 provenance header (`//! Provenance: ...` through the closing `//!` line)
/// and return `(header, body)` for strict origin-blob comparison.
pub fn split_e028_provenance_header(raw: &str) -> Result<(&str, &str), &'static str> {
    let mut offset = 0usize;
    let mut line_count = 0usize;
    for line in raw.split_inclusive('\n') {
        line_count += 1;
        offset += line.len();
        if line_count == 1 && !line.starts_with("//! Provenance: ") {
            return Err("file does not start with E028 `//! Provenance: ` header");
        }
        if line_count == 6 {
            if line.trim() != "//!" {
                return Err("E028 provenance header line 6 must be closing `//!` separator");
            }
            return Ok((&raw[..offset], &raw[offset..]));
        }
    }
    Err("file too short to contain 6-line E028 provenance header")
}

/// Apply the exact audited mechanical adaptation rule to verbatim archived origin bytes so the
/// resulting expected body can be compared byte-for-byte against the lifted file on disk.
fn apply_audited_adaptation(
    adaptation: &str,
    origin_text: &str,
    lift_id: &str,
) -> Result<String, LiftFailure> {
    match adaptation {
        "verbatim" => Ok(origin_text.to_owned()),
        "l01_comment_identity" => {
            if !origin_text.contains("\npub mod identity;\n") {
                return Err(LiftFailure::lift_drift(
                    Some(lift_id.to_owned()),
                    "L-01 origin blob missing expected `pub mod identity;` line",
                ));
            }
            Ok(origin_text.replacen(
                "\npub mod identity;\n",
                "\n// pub mod identity; // Left out by L-01 (plan §30.7): identity.rs (6,498 lines) not lifted.\n",
                1,
            ))
        }
        "l04_eproc_lib" => {
            let lines: Vec<&str> = origin_text.split_inclusive('\n').collect();
            if lines.len() < 507
                || lines[26] != "#[cfg(feature = \"conformal-hardening\")]\n"
                || lines[31] != "use fs_math::det;\n"
                || lines[505] != "#[cfg(test)]\n"
                || lines[506] != "mod tests {\n"
            {
                return Err(LiftFailure::lift_drift(
                    Some(lift_id.to_owned()),
                    "L-04 eproc/lib.rs origin blob does not match audited adaptation anchors",
                ));
            }
            let mut out = String::with_capacity(origin_text.len());
            for (idx, line) in lines.iter().take(505).enumerate() {
                let lineno = idx + 1;
                if lineno == 27 {
                    out.push_str(
                        "// #[cfg(feature = \"conformal-hardening\")] // L-04: always compiled in fdcare-core S0.\n",
                    );
                } else if lineno == 32 {
                    out.push_str("use crate::lift::det;\n");
                } else {
                    out.push_str(line);
                }
            }
            while out.ends_with("\n\n") {
                out.pop();
            }
            Ok(out)
        }
        "l04_eproc_bernoulli" => {
            if !origin_text.contains("\nuse fs_math::det;\n") {
                return Err(LiftFailure::lift_drift(
                    Some(lift_id.to_owned()),
                    "L-04 bernoulli.rs origin blob missing expected `use fs_math::det;`",
                ));
            }
            Ok(origin_text.replacen("\nuse fs_math::det;\n", "\nuse crate::lift::det;\n", 1))
        }
        "l04_eproc_hardening" => {
            let old_use = "use crate::{BettingEProcess, assert_valid_alpha, combine_average, e_benjamini_hochberg};";
            let new_use = "use super::{BettingEProcess, assert_valid_alpha, combine_average, e_benjamini_hochberg};";
            if !origin_text.contains(old_use)
                || !origin_text.contains("fs_math::det::ln(self.alpha)")
            {
                return Err(LiftFailure::lift_drift(
                    Some(lift_id.to_owned()),
                    "L-04 hardening.rs origin blob missing expected import anchors",
                ));
            }
            let step1 = origin_text.replacen(old_use, new_use, 1);
            Ok(step1.replacen(
                "fs_math::det::ln(self.alpha)",
                "crate::lift::det::ln(self.alpha)",
                1,
            ))
        }
        "l05_label" => apply_exact_replacements(
            origin_text,
            lift_id,
            "l05_label",
            &[
                (
                    "//! let _ = fmine_claim::Confidentiality::public() < fmine_claim::Confidentiality::internal();\n",
                    "//! let _ = fdcare_claim::lift::label::Confidentiality::public() < fdcare_claim::lift::label::Confidentiality::internal();\n",
                ),
                (
                    "use fmine_core::codec::Encoder;\n",
                    "use crate::lift::bridge::fmine_core::codec::Encoder;\n",
                ),
                (
                    "use fmine_evidence::RefusalCode;\n",
                    "use crate::lift::bridge::fmine_evidence::RefusalCode;\n",
                ),
            ],
        ),
        "l05_refclass" => {
            let marker = "\n#[cfg(test)]\nmod tests {\n";
            let Some((head, _)) = origin_text.split_once(marker) else {
                return Err(LiftFailure::lift_drift(
                    Some(lift_id.to_owned()),
                    "L-05 refclass.rs origin blob missing #[cfg(test)] mod tests anchor",
                ));
            };
            let trimmed = format!("{}\n", head.trim_end_matches('\n'));
            apply_exact_replacements(
                &trimmed,
                lift_id,
                "l05_refclass",
                &[
                    (
                        "use fmine_core::det::{hypot, sqrt};\n",
                        "use crate::lift::bridge::fmine_core::det::{hypot, sqrt};\n",
                    ),
                    (
                        "use fmine_evidence::{Refusal, RefusalCode};\n",
                        "use crate::lift::bridge::fmine_evidence::{Refusal, RefusalCode};\n",
                    ),
                    (
                        "/// let _forged = fmine_claim::refclass::EpsilonContamination {\n",
                        "/// let _forged = fdcare_claim::lift::refclass::EpsilonContamination {\n",
                    ),
                ],
            )
        }
        "l05_repr" => apply_exact_replacements(
            origin_text,
            lift_id,
            "l05_repr",
            &[
                (
                    "use fmine_core::codec::{CodecError, Decoder, Encoder};\n",
                    "use crate::lift::bridge::fmine_core::codec::{CodecError, Decoder, Encoder};\n",
                ),
                (
                    "use fmine_core::det::{exp, ln, norm_cdf, norm_ppf, sqrt};\n",
                    "use crate::lift::bridge::fmine_core::det::{exp, ln, norm_cdf, norm_ppf, sqrt};\n",
                ),
                (
                    "use fmine_core::hash::Digest32;\n",
                    "use crate::lift::bridge::fmine_core::hash::Digest32;\n",
                ),
                (
                    "use fmine_core::id::{ObjectId, PrefixKind};\n",
                    "use crate::lift::bridge::fmine_core::id::{ObjectId, PrefixKind};\n",
                ),
                (
                    "use fmine_evidence::{Refusal, RefusalCode};\n",
                    "use crate::lift::bridge::fmine_evidence::{Refusal, RefusalCode};\n",
                ),
                (
                    "use crate::{ClaimId, Representation};\n",
                    "use crate::lift::bridge::{MiningClaimId as ClaimId, MiningRepresentation as Representation};\n",
                ),
                (
                    "    use fmine_core::hash::sha256;\n",
                    "    use crate::lift::bridge::fmine_core::hash::sha256;\n",
                ),
            ],
        ),
        "l05_cone" => apply_exact_replacements(
            origin_text,
            lift_id,
            "l05_cone",
            &[
                (
                    "use fmine_core::{Encoder, blake3_hash, hash::Digest32, id::ObjectId};\n",
                    "use crate::lift::bridge::fmine_core::{Encoder, blake3_hash, hash::Digest32, id::ObjectId};\n",
                ),
                (
                    "use fmine_evidence::{Refusal, RefusalCode};\n",
                    "use crate::lift::bridge::fmine_evidence::{Refusal, RefusalCode};\n",
                ),
                (
                    "use fmine_time::{Anchor, RecordTime, TimeEvidence};\n",
                    "use crate::lift::bridge::fmine_time::{Anchor, RecordTime, TimeEvidence};\n",
                ),
                (
                    "use crate::Claim;\n",
                    "use crate::lift::bridge::MiningClaim as Claim;\n",
                ),
                (
                    "#[cfg(test)]\nmod tests;\n",
                    "// #[cfg(test)] mod tests; // Left out by L-05 (plan §30.7, registries/lifts.toml): dag/tests.rs not lifted.\n",
                ),
            ],
        ),
        "l05_cone_replay" => apply_exact_replacements(
            origin_text,
            lift_id,
            "l05_cone_replay",
            &[
                (
                    "use fmine_core::codec::Encoder;\n",
                    "use crate::lift::bridge::fmine_core::codec::Encoder;\n",
                ),
                (
                    "use fmine_core::hash::{Digest32, blake3_hash};\n",
                    "use crate::lift::bridge::fmine_core::hash::{Digest32, blake3_hash};\n",
                ),
                (
                    "use fmine_core::id::ObjectId;\n",
                    "use crate::lift::bridge::fmine_core::id::ObjectId;\n",
                ),
                (
                    "use fmine_evidence::{Refusal, RefusalCode};\n",
                    "use crate::lift::bridge::fmine_evidence::{Refusal, RefusalCode};\n",
                ),
                (
                    "    use fmine_core::id::PrefixKind;\n",
                    "    use crate::lift::bridge::fmine_core::id::PrefixKind;\n",
                ),
                (
                    "    use fmine_time::{Anchor, RecordTime, TimeEvidence};\n",
                    "    use crate::lift::bridge::fmine_time::{Anchor, RecordTime, TimeEvidence};\n",
                ),
                (
                    "    use crate::dag::{Availability, NodeKind, TemporalNode};\n",
                    "    use crate::lift::cone::{Availability, NodeKind, TemporalNode};\n",
                ),
            ],
        ),
        "l05_evidence_origin" => apply_exact_replacements(
            origin_text,
            lift_id,
            "l05_evidence_origin",
            &[
                (
                    "use fmine_core::codec::Encoder;\n",
                    "use crate::lift::bridge::fmine_core::codec::Encoder;\n",
                ),
                (
                    "use fmine_core::det::{norm_ppf, sqrt};\n",
                    "use crate::lift::bridge::fmine_core::det::{norm_ppf, sqrt};\n",
                ),
                (
                    "use fmine_core::hash::{Digest32, blake3_hash};\n",
                    "use crate::lift::bridge::fmine_core::hash::{Digest32, blake3_hash};\n",
                ),
                (
                    "use fmine_evidence::{KnowledgeState, Refusal, RefusalCode};\n",
                    "use crate::lift::bridge::fmine_evidence::{KnowledgeState, Refusal, RefusalCode};\n",
                ),
            ],
        ),
        "l05_epistemic" => apply_exact_replacements(
            origin_text,
            lift_id,
            "l05_epistemic",
            &[
                (
                    "use fmine_core::id::ObjectId;\n",
                    "use crate::lift::bridge::fmine_core::id::ObjectId;\n",
                ),
                (
                    "    use fmine_core::id::PrefixKind;\n",
                    "    use crate::lift::bridge::fmine_core::id::PrefixKind;\n",
                ),
                (
                    "    use fmine_core::rand::{PhiloxStream, RngKey};\n",
                    "    use crate::lift::bridge::fmine_core::rand::{PhiloxStream, RngKey};\n",
                ),
            ],
        ),
        other => Err(LiftFailure::lift_drift(
            Some(lift_id.to_owned()),
            format!("unknown lift adaptation rule '{other}'"),
        )),
    }
}

fn apply_exact_replacements(
    origin_text: &str,
    lift_id: &str,
    rule_name: &str,
    pairs: &[(&str, &str)],
) -> Result<String, LiftFailure> {
    let mut out = origin_text.to_owned();
    for &(old, new) in pairs {
        if !out.contains(old) {
            return Err(LiftFailure::lift_drift(
                Some(lift_id.to_owned()),
                format!("{rule_name}: origin blob missing expected adaptation anchor"),
            ));
        }
        out = out.replacen(old, new, 1);
    }
    Ok(out)
}

// ============================================================================
// `xtask check-lifts` (`GATE-LIFT-01`)
// ============================================================================

/// Execute `GATE-LIFT-01` verification across `L-01..L-05` (`FD-FSIM-LIFT` and `FD-MINE-00`):
/// 1. Validates `registries/lifts.toml` pins (full 40-char rev, matching `franken-stack.lock` -> `513`).
/// 2. Validates every referenced P-9 source-availability receipt and local BLAKE3-keyed origin archive
///    (all 17 verbatim origin blobs + origin `LICENSE` + deterministic `git archive` trees -> `527`).
/// 3. Verifies every lifted file's E028 provenance header, exact git blob SHA-1, exact origin body
///    (+ audited adaptation), and full lifted BLAKE3 (any 1-byte edit -> `527`).
/// 4. Optionally cross-checks archived origin blobs against `git -C <origin_repo> show <rev>:<path>`.
/// 5. Verifies `L-04` omits `fs_obs`/`fs_surrogate` (`X2 §3.7`) and `L-05` omits `dag/tests.rs`,
///    `reliance.rs`, and `inspection.rs`.
/// 6. Verifies all 5 origin-generated goldens (`L-01..L-04` live recomputation + `L-05` pinned
///    component & global BLAKE3; stale golden -> `527`).
pub fn check_lifts(
    repo_root: &Path,
    opts: &LiftCheckOptions,
) -> Result<LiftCheckReport, Vec<LiftFailure>> {
    let mut failures = Vec::new();
    let mut trace = Vec::new();

    // 1. Parse `franken-stack.lock` (or fixture override) and check all admitted M0 Lift pins.
    let lock_path = opts
        .stack_lock_override
        .clone()
        .unwrap_or_else(|| repo_root.join("franken-stack.lock"));
    let lock_raw = fs::read_to_string(&lock_path).map_err(|e| {
        vec![LiftFailure::stack_lock_drift(
            Some("FD-FSIM-LIFT".to_owned()),
            format!("cannot read stack lock {}: {e}", lock_path.display()),
        )]
    })?;
    let stack_lock = StackLock::parse(&lock_raw).map_err(|e| {
        vec![LiftFailure::stack_lock_drift(
            e.row_id,
            format!("stack lock invalid: {}", e.detail),
        )]
    })?;

    for required_stack_row in ["FD-FSIM-LIFT", "FD-MINE-00"] {
        let Some(row) = stack_lock.row(required_stack_row) else {
            return Err(vec![LiftFailure::stack_lock_drift(
                Some(required_stack_row.to_owned()),
                format!("franken-stack.lock missing {required_stack_row} row"),
            )]);
        };
        if !is_hex_len(&row.pin, 40) {
            return Err(vec![LiftFailure::stack_lock_drift(
                Some(required_stack_row.to_owned()),
                format!(
                    "{required_stack_row} pin '{}' violates P-9 (must be 40 hex chars)",
                    row.pin
                ),
            )]);
        }
    }

    // 2. Parse `registries/lifts.toml` and check L-01..L-05 rows.
    let lifts_path = repo_root.join("registries/lifts.toml");
    let lifts_raw = fs::read_to_string(&lifts_path).map_err(|e| {
        vec![LiftFailure::lift_drift(
            None,
            format!("cannot read registries/lifts.toml: {e}"),
        )]
    })?;
    let lifts_doc = toml_lite::parse(&lifts_raw).map_err(|e| {
        vec![LiftFailure::lift_drift(
            None,
            format!("invalid TOML in registries/lifts.toml: {e}"),
        )]
    })?;
    let raw_lifts = lifts_doc
        .get("lift")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            vec![LiftFailure::lift_drift(
                None,
                "registries/lifts.toml missing [[lift]] rows",
            )]
        })?;

    let mut reg_rows: BTreeMap<String, &BTreeMap<String, Value>> = BTreeMap::new();
    for item in raw_lifts {
        if let Some(tbl) = item.as_table()
            && let Some(id) = tbl.get("id").and_then(Value::as_str)
        {
            reg_rows.insert(id.to_owned(), tbl);
        }
    }

    let required_lifts = ["L-01", "L-02", "L-03", "L-04", "L-05"];
    let mut receipt_rel_by_lift: BTreeMap<String, String> = BTreeMap::new();
    let mut unique_receipt_paths: Vec<String> = Vec::new();

    for &lid in &required_lifts {
        let Some(tbl) = reg_rows.get(lid) else {
            failures.push(LiftFailure::lift_drift(
                Some(lid.to_owned()),
                format!("registries/lifts.toml missing required M0 lift row '{lid}'"),
            ));
            continue;
        };
        let pin_row_id = tbl.get("pin").and_then(Value::as_str).unwrap_or("");
        let Some(stack_row) = stack_lock.row(pin_row_id) else {
            failures.push(LiftFailure::stack_lock_drift(
                Some(lid.to_owned()),
                format!(
                    "registries/lifts.toml row '{lid}' references unknown stack lock pin '{pin_row_id}'"
                ),
            ));
            continue;
        };
        let rev = tbl.get("rev").and_then(Value::as_str).unwrap_or("");
        if !is_hex_len(rev, 40) {
            failures.push(LiftFailure::stack_lock_drift(
                Some(lid.to_owned()),
                format!(
                    "registries/lifts.toml row '{lid}' rev '{rev}' violates P-9 (must be 40-char git id)"
                ),
            ));
        } else if rev != stack_row.pin {
            failures.push(LiftFailure::stack_lock_drift(
                Some(lid.to_owned()),
                format!(
                    "registries/lifts.toml row '{lid}' rev '{rev}' != franken-stack.lock {pin_row_id} pin '{}'",
                    stack_row.pin
                ),
            ));
        }
        let paths = str_array(tbl.get("paths"));
        let blobs = str_array(tbl.get("blob_ids"));
        let targets = str_array(tbl.get("target_files"));
        if paths.is_empty() || paths.len() != blobs.len() || paths.len() != targets.len() {
            failures.push(LiftFailure::lift_drift(
                Some(lid.to_owned()),
                format!(
                    "row '{lid}' must declare matching non-empty paths ({}), blob_ids ({}), and target_files ({})",
                    paths.len(),
                    blobs.len(),
                    targets.len()
                ),
            ));
        }
        for b in &blobs {
            if !is_hex_len(b, 40) {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!("row '{lid}' has non-40-char blob id '{b}'"),
                ));
            }
        }
        match tbl.get("receipt").and_then(Value::as_str) {
            Some(rp) if !rp.trim().is_empty() => {
                receipt_rel_by_lift.insert(lid.to_owned(), rp.to_owned());
                if !unique_receipt_paths.iter().any(|p| p == rp) {
                    unique_receipt_paths.push(rp.to_owned());
                }
            }
            _ => failures.push(LiftFailure::lift_drift(
                Some(lid.to_owned()),
                format!("row '{lid}' missing P-9 source-availability 'receipt' path"),
            )),
        }
    }

    if !failures.is_empty() {
        return Err(failures);
    }

    // 3. Load and verify every referenced P-9 source-availability receipt + tree archive + LICENSE.
    let mut receipts_by_path: BTreeMap<String, LiftOriginReceipt> = BTreeMap::new();
    for receipt_rel in &unique_receipt_paths {
        let receipt_full = repo_root.join(receipt_rel);
        let receipt_raw = fs::read_to_string(&receipt_full).map_err(|e| {
            vec![LiftFailure::lift_drift(
                Some(receipt_rel.clone()),
                format!("missing P-9 source-availability receipt '{receipt_rel}': {e}"),
            )]
        })?;
        let receipt = parse_origin_receipt(&receipt_raw).map_err(|e| vec![e])?;
        let Some(stack_row) = stack_lock.row(&receipt.stack_row) else {
            failures.push(LiftFailure::stack_lock_drift(
                Some(receipt.stack_row.clone()),
                format!(
                    "P-9 receipt '{receipt_rel}' references unknown stack_row '{}'",
                    receipt.stack_row
                ),
            ));
            continue;
        };
        if receipt.rev != stack_row.pin {
            failures.push(LiftFailure::stack_lock_drift(
                Some(receipt.stack_row.clone()),
                format!(
                    "P-9 receipt rev '{}' != franken-stack.lock {} pin '{}'",
                    receipt.rev, receipt.stack_row, stack_row.pin
                ),
            ));
        }
        let cas_root = repo_root.join(&receipt.cas_root);
        verify_cas_blob(
            &cas_root,
            &receipt.stack_row,
            &receipt.tree_archive_blake3,
            Some(receipt.tree_archive_bytes),
            None,
            "git-archive-tree",
            &mut failures,
        );
        verify_cas_blob(
            &cas_root,
            &receipt.stack_row,
            &receipt.origin_license_blake3,
            None,
            Some(&receipt.origin_license_blob),
            "origin-LICENSE",
            &mut failures,
        );
        receipts_by_path.insert(receipt_rel.clone(), receipt);
    }

    // 4. Verify every lifted file across L-01..L-05 against origin archive, registry, and disk.
    let mut verified_files = 0usize;
    let mut verified_origin_git = false;
    let fsim_origin_opt = opts.origin_repo.clone().or_else(|| {
        std::env::var_os("FDCARE_FRANKENSIM_REPO")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    });
    let fmine_origin_opt = std::env::var_os("FDCARE_FRANKEN_MINING_REPO")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);

    for &lid in &required_lifts {
        let Some(tbl) = reg_rows.get(lid) else {
            continue;
        };
        let Some(receipt_rel) = receipt_rel_by_lift.get(lid) else {
            continue;
        };
        let Some(receipt) = receipts_by_path.get(receipt_rel) else {
            continue;
        };
        let cas_root = repo_root.join(&receipt.cas_root);
        let receipt_files_by_key: BTreeMap<(&str, &str), &ReceiptFileEntry> = receipt
            .files
            .iter()
            .map(|f| ((f.lift_id.as_str(), f.origin_path.as_str()), f))
            .collect();
        let origin_repo_opt = if receipt.origin == "franken_mining" {
            &fmine_origin_opt
        } else {
            &fsim_origin_opt
        };

        let paths = str_array(tbl.get("paths"));
        let blobs = str_array(tbl.get("blob_ids"));
        let targets = str_array(tbl.get("target_files"));
        let mut line_sum = 0usize;

        for idx in 0..paths.len() {
            let origin_path = &paths[idx];
            let reg_blob = &blobs[idx];
            let target_rel = &targets[idx];

            let Some(rf) = receipt_files_by_key.get(&(lid, origin_path.as_str())) else {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!("P-9 receipt missing [[file]] entry for '{origin_path}'"),
                ));
                continue;
            };
            if rf.git_blob_sha1 != *reg_blob {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!(
                        "blob id mismatch for '{origin_path}': registry='{reg_blob}' != receipt='{}'",
                        rf.git_blob_sha1
                    ),
                ));
            }
            if rf.target_path != *target_rel {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!(
                        "target path mismatch for '{origin_path}': registry='{target_rel}' != receipt='{}'",
                        rf.target_path
                    ),
                ));
            }

            // Read verbatim origin blob from local BLAKE3-keyed origin archive.
            let cas_blob_path = cas_root
                .join(&rf.origin_blake3[..2])
                .join(&rf.origin_blake3);
            let origin_bytes = match fs::read(&cas_blob_path) {
                Ok(b) => b,
                Err(e) => {
                    failures.push(LiftFailure::lift_drift(
                        Some(lid.to_owned()),
                        format!(
                            "missing archived origin blob for '{origin_path}' at '{}': {e}",
                            cas_blob_path.display()
                        ),
                    ));
                    continue;
                }
            };
            let actual_origin_b3 = Digest32::blake3(&origin_bytes).to_hex();
            if actual_origin_b3 != rf.origin_blake3 {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!(
                        "origin archive BLAKE3 corruption for '{origin_path}': got '{actual_origin_b3}', expected '{}'",
                        rf.origin_blake3
                    ),
                ));
                continue;
            }
            let actual_blob_sha1 = git_blob_sha1_hex(&origin_bytes);
            if actual_blob_sha1 != *reg_blob {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!(
                        "origin blob SHA-1 drift for '{origin_path}': computed '{actual_blob_sha1}' != registry '{reg_blob}'"
                    ),
                ));
                continue;
            }
            let actual_lines = origin_bytes.iter().filter(|&&b| b == b'\n').count();
            if actual_lines != rf.lines {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!(
                        "origin line count drift for '{origin_path}': got {actual_lines}, receipt says {}",
                        rf.lines
                    ),
                ));
            }
            line_sum += actual_lines;

            // Optional live `git show <rev>:<origin_path>` cross-check when origin repo is configured.
            if let Some(origin_repo) = origin_repo_opt {
                let spec = format!("{}:{origin_path}", receipt.rev);
                match Command::new("git")
                    .args(["-C"])
                    .arg(origin_repo)
                    .args(["show", &spec])
                    .output()
                {
                    Ok(out) if out.status.success() => {
                        if out.stdout != origin_bytes {
                            failures.push(LiftFailure::lift_drift(
                                Some(lid.to_owned()),
                                format!(
                                    "live `git show {spec}` bytes differ from archived origin blob"
                                ),
                            ));
                        } else {
                            verified_origin_git = true;
                        }
                    }
                    Ok(out) => {
                        failures.push(LiftFailure::lift_drift(
                            Some(lid.to_owned()),
                            format!(
                                "live `git show {spec}` failed (exit {:?})",
                                out.status.code()
                            ),
                        ));
                    }
                    Err(e) => {
                        failures.push(LiftFailure::lift_drift(
                            Some(lid.to_owned()),
                            format!("failed to invoke git for live origin check: {e}"),
                        ));
                    }
                }
            }

            // Read lifted file on disk and verify E028 provenance header + exact body + full BLAKE3.
            let target_full = repo_root.join(target_rel);
            let lifted_bytes = match fs::read(&target_full) {
                Ok(b) => b,
                Err(e) => {
                    failures.push(LiftFailure::lift_drift(
                        Some(lid.to_owned()),
                        format!("missing lifted file '{target_rel}': {e}"),
                    ));
                    continue;
                }
            };
            let actual_lifted_b3 = Digest32::blake3(&lifted_bytes).to_hex();
            if actual_lifted_b3 != rf.lifted_blake3 {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!(
                        "lifted file '{target_rel}' BLAKE3 drift (edited in place?): got '{actual_lifted_b3}', expected '{}'",
                        rf.lifted_blake3
                    ),
                ));
            }
            let Ok(lifted_text) = std::str::from_utf8(&lifted_bytes) else {
                failures.push(LiftFailure::lift_drift(
                    Some(lid.to_owned()),
                    format!("lifted file '{target_rel}' is not valid UTF-8"),
                ));
                continue;
            };
            let (header, body) = match split_e028_provenance_header(lifted_text) {
                Ok(pair) => pair,
                Err(msg) => {
                    failures.push(LiftFailure::lift_drift(
                        Some(lid.to_owned()),
                        format!("lifted file '{target_rel}' E028 provenance error: {msg}"),
                    ));
                    continue;
                }
            };
            for required_tok in [
                origin_path.as_str(),
                receipt.rev.as_str(),
                reg_blob.as_str(),
                receipt.stack_row.as_str(),
                lid,
                "MIT-with-OpenAI-Anthropic-Rider",
            ] {
                if !header.contains(required_tok) {
                    failures.push(LiftFailure::lift_drift(
                        Some(lid.to_owned()),
                        format!(
                            "lifted file '{target_rel}' provenance header missing '{required_tok}'"
                        ),
                    ));
                }
            }

            let origin_text = String::from_utf8_lossy(&origin_bytes);
            match apply_audited_adaptation(&rf.adaptation, &origin_text, lid) {
                Ok(expected_body) => {
                    if body != expected_body {
                        failures.push(LiftFailure::lift_drift(
                            Some(lid.to_owned()),
                            format!(
                                "lifted file '{target_rel}' body differs from origin blob '{reg_blob}' (+ adaptation '{}')",
                                rf.adaptation
                            ),
                        ));
                    }
                }
                Err(f) => failures.push(f),
            }

            // L-04 specific exclusion guard (X2 §3.7): no fs_obs or fs_surrogate in body.
            if lid == "L-04" && (body.contains("fs_obs") || body.contains("fs_surrogate")) {
                failures.push(LiftFailure::lift_drift(
                    Some("L-04".to_owned()),
                    format!(
                        "lifted file '{target_rel}' contains excluded fs_obs/fs_surrogate reference (X2 §3.7)"
                    ),
                ));
            }

            verified_files += 1;
            trace.push(StackTraceEvent {
                event: "lift_file_verified",
                row_id: Some(lid.to_owned()),
                closure: Some(target_rel.clone()),
                digest: Some(actual_lifted_b3),
                refusal_code: None,
                exit_code: None,
                detail: format!(
                    "blob={reg_blob} adaptation={} lines={actual_lines}",
                    rf.adaptation
                ),
            });
        }

        // Verify total line count on the `registries/lifts.toml` row matches sum of origin files.
        let reg_lines = tbl
            .get("lines")
            .and_then(Value::as_int)
            .and_then(|n| usize::try_from(n).ok())
            .unwrap_or(0);
        if line_sum != reg_lines {
            failures.push(LiftFailure::lift_drift(
                Some(lid.to_owned()),
                format!(
                    "row '{lid}' recorded lines={reg_lines}, but archived origin files sum to {line_sum}"
                ),
            ));
        }
    }

    // 5. Verify exclusion guards (`L-04` fs-obs/fs-surrogate; `L-05` reliance/inspection/dag/tests).
    if let Ok(core_toml) = fs::read_to_string(repo_root.join("crates/fdcare-core/Cargo.toml"))
        && (core_toml.contains("fs-obs") || core_toml.contains("fs-surrogate"))
    {
        failures.push(LiftFailure::lift_drift(
            Some("L-04".to_owned()),
            "crates/fdcare-core/Cargo.toml must not declare excluded fs-obs/fs-surrogate dev-deps",
        ));
    }
    for forbidden_l05 in [
        "crates/fdcare-claim/src/lift/reliance.rs",
        "crates/fdcare-claim/src/lift/inspection.rs",
        "crates/fdcare-claim/src/lift/cone/tests.rs",
    ] {
        if repo_root.join(forbidden_l05).exists() {
            failures.push(LiftFailure::lift_drift(
                Some("L-05".to_owned()),
                format!("excluded L-05 file must not exist: '{forbidden_l05}'"),
            ));
        }
    }

    // 6. Verify origin-generated goldens across all receipts (pinned BLAKE3 + live/digest check).
    let mut verified_goldens = 0usize;
    let mut seen_golden_lifts = BTreeSet::new();
    for receipt_rel in &unique_receipt_paths {
        let Some(receipt) = receipts_by_path.get(receipt_rel) else {
            continue;
        };
        for g in &receipt.goldens {
            seen_golden_lifts.insert(g.lift_id.clone());
            verify_single_golden(repo_root, g, &mut failures, &mut trace);
            verified_goldens += 1;
        }
    }
    for &lid in &required_lifts {
        if !seen_golden_lifts.contains(lid) {
            failures.push(LiftFailure::lift_drift(
                Some(lid.to_owned()),
                format!("P-9 receipt missing [[golden]] entry for lift '{lid}'"),
            ));
        }
    }

    let primary_receipt_rel = unique_receipt_paths
        .first()
        .cloned()
        .unwrap_or_else(|| "origin_archive/receipts/FD-FSIM-LIFT.toml".to_owned());
    let primary_receipt = receipts_by_path.get(&primary_receipt_rel);

    if failures.is_empty() {
        Ok(LiftCheckReport {
            verified_lifts: required_lifts.iter().map(|s| (*s).to_owned()).collect(),
            verified_files,
            verified_goldens,
            verified_origin_git,
            receipt_path: unique_receipt_paths.join(","),
            replica_status: primary_receipt
                .map(|r| r.replica_status.clone())
                .unwrap_or_else(|| "LocalOnlyPendingReplica".to_owned()),
            remote_fetchable: receipts_by_path.values().all(|r| r.remote_fetchable),
            tree_archive_blake3: primary_receipt
                .map(|r| r.tree_archive_blake3.clone())
                .unwrap_or_default(),
            trace,
        })
    } else {
        Err(failures)
    }
}

fn verify_cas_blob(
    cas_root: &Path,
    stack_row: &str,
    expected_blake3: &str,
    expected_bytes: Option<usize>,
    expected_git_blob: Option<&str>,
    label: &str,
    failures: &mut Vec<LiftFailure>,
) {
    let p = cas_root.join(&expected_blake3[..2]).join(expected_blake3);
    let bytes = match fs::read(&p) {
        Ok(b) => b,
        Err(e) => {
            failures.push(LiftFailure::lift_drift(
                Some(stack_row.to_owned()),
                format!("missing archived {label} blob at '{}': {e}", p.display()),
            ));
            return;
        }
    };
    let got_b3 = Digest32::blake3(&bytes).to_hex();
    if got_b3 != expected_blake3 {
        failures.push(LiftFailure::lift_drift(
            Some(stack_row.to_owned()),
            format!("archived {label} BLAKE3 drift: got '{got_b3}', expected '{expected_blake3}'"),
        ));
    }
    if let Some(exp_len) = expected_bytes
        && bytes.len() != exp_len
    {
        failures.push(LiftFailure::lift_drift(
            Some(stack_row.to_owned()),
            format!(
                "archived {label} size drift: got {}, expected {exp_len}",
                bytes.len()
            ),
        ));
    }
    if let Some(exp_sha1) = expected_git_blob {
        let got_sha1 = git_blob_sha1_hex(&bytes);
        if got_sha1 != exp_sha1 {
            failures.push(LiftFailure::lift_drift(
                Some(stack_row.to_owned()),
                format!(
                    "archived {label} git blob SHA-1 drift: got '{got_sha1}', expected '{exp_sha1}'"
                ),
            ));
        }
    }
}

fn verify_single_golden(
    repo_root: &Path,
    entry: &ReceiptGoldenEntry,
    failures: &mut Vec<LiftFailure>,
    trace: &mut Vec<StackTraceEvent>,
) {
    let full = repo_root.join(&entry.path);
    let raw_bytes = match fs::read(&full) {
        Ok(b) => b,
        Err(e) => {
            failures.push(LiftFailure::lift_drift(
                Some(entry.lift_id.clone()),
                format!("missing golden file '{}': {e}", entry.path),
            ));
            return;
        }
    };
    let got_file_b3 = Digest32::blake3(&raw_bytes).to_hex();
    if got_file_b3 != entry.blake3 {
        failures.push(LiftFailure::lift_drift(
            Some(entry.lift_id.clone()),
            format!(
                "stale or modified golden file '{}': BLAKE3 '{}' != receipt '{}'",
                entry.path, got_file_b3, entry.blake3
            ),
        ));
    }
    let Ok(raw_str) = std::str::from_utf8(&raw_bytes) else {
        failures.push(LiftFailure::lift_drift(
            Some(entry.lift_id.clone()),
            format!("golden file '{}' is not valid UTF-8", entry.path),
        ));
        return;
    };
    let doc = match toml_lite::parse(raw_str) {
        Ok(d) => d,
        Err(e) => {
            failures.push(LiftFailure::lift_drift(
                Some(entry.lift_id.clone()),
                format!("invalid TOML in golden file '{}': {e}", entry.path),
            ));
            return;
        }
    };

    let before_errs = failures.len();
    match entry.lift_id.as_str() {
        "L-01" => verify_l01_golden_doc(&doc, failures),
        "L-02" => verify_l02_golden_doc(&doc, failures),
        "L-03" => verify_l03_golden_doc(&doc, failures),
        "L-04" => verify_l04_golden_doc(&doc, failures),
        "L-05" => verify_l05_golden_doc(&doc, failures),
        other => failures.push(LiftFailure::lift_drift(
            Some(other.to_owned()),
            format!("no golden verifier registered for lift '{other}'"),
        )),
    }

    if failures.len() == before_errs {
        trace.push(StackTraceEvent {
            event: "lift_golden_verified",
            row_id: Some(entry.lift_id.clone()),
            closure: Some(entry.golden_id.clone()),
            digest: Some(got_file_b3),
            refusal_code: None,
            exit_code: None,
            detail: format!("bit-exact golden '{}' matched", entry.path),
        });
    }
}

fn verify_l01_golden_doc(doc: &Document, failures: &mut Vec<LiftFailure>) {
    let live = evaluate_l01_vectors();
    let Some(rows) = doc.get("vector").and_then(Value::as_array) else {
        failures.push(LiftFailure::lift_drift(
            Some("L-01".to_owned()),
            "l01_blake3.toml missing [[vector]] rows",
        ));
        return;
    };
    if rows.len() != live.len() {
        failures.push(LiftFailure::lift_drift(
            Some("L-01".to_owned()),
            format!(
                "L-01 golden row count {} != live {}",
                rows.len(),
                live.len()
            ),
        ));
        return;
    }
    for (row, (len, hash_hex, dk_hex)) in rows.iter().zip(live.iter()) {
        let g_hash = row.get("hash").and_then(Value::as_str).unwrap_or("");
        let g_dk = row.get("derive_key").and_then(Value::as_str).unwrap_or("");
        if g_hash != hash_hex || g_dk != dk_hex {
            failures.push(LiftFailure::lift_drift(
                Some("L-01".to_owned()),
                format!("L-01 golden vector mismatch at len={len}"),
            ));
        }
    }
}

fn verify_l02_golden_doc(doc: &Document, failures: &mut Vec<LiftFailure>) {
    let live = evaluate_l02_det_10k();
    let expected_global = doc
        .get_path(&["meta", "global_digest"])
        .and_then(Value::as_str)
        .unwrap_or("");
    if expected_global != live.global_digest {
        failures.push(LiftFailure::lift_drift(
            Some("L-02".to_owned()),
            format!(
                "L-02 10k det golden global_digest mismatch: live '{}' != golden '{expected_global}'",
                live.global_digest
            ),
        ));
    }
    if let Some(rows) = doc.get("function").and_then(Value::as_array) {
        for (row, (name, got_hex)) in rows.iter().zip(live.functions.iter()) {
            let exp_hex = row.get("blake3").and_then(Value::as_str).unwrap_or("");
            if exp_hex != got_hex {
                failures.push(LiftFailure::lift_drift(
                    Some("L-02".to_owned()),
                    format!(
                        "L-02 det::{name} golden mismatch: live '{got_hex}' != golden '{exp_hex}'"
                    ),
                ));
            }
        }
    } else {
        failures.push(LiftFailure::lift_drift(
            Some("L-02".to_owned()),
            "l02_det_10k.toml missing [[function]] rows",
        ));
    }
}

fn verify_l03_golden_doc(doc: &Document, failures: &mut Vec<LiftFailure>) {
    let live = evaluate_l03_philox_10k_x16();
    let expected_global = doc
        .get_path(&["meta", "global_digest"])
        .and_then(Value::as_str)
        .unwrap_or("");
    if expected_global != live.global_digest {
        failures.push(LiftFailure::lift_drift(
            Some("L-03".to_owned()),
            format!(
                "L-03 Philox 10k x 16 golden global_digest mismatch: live '{}' != golden '{expected_global}'",
                live.global_digest
            ),
        ));
    }
    if let Some(rows) = doc.get("key").and_then(Value::as_array) {
        for (row, (idx, _, got_hex)) in rows.iter().zip(live.per_key_digests.iter()) {
            let exp_hex = row.get("blake3").and_then(Value::as_str).unwrap_or("");
            if exp_hex != got_hex {
                failures.push(LiftFailure::lift_drift(
                    Some("L-03".to_owned()),
                    format!("L-03 Philox key[{idx}] golden mismatch: live '{got_hex}' != golden '{exp_hex}'"),
                ));
            }
        }
    } else {
        failures.push(LiftFailure::lift_drift(
            Some("L-03".to_owned()),
            "l03_philox_10k_x16.toml missing [[key]] rows",
        ));
    }
}

fn verify_l04_golden_doc(doc: &Document, failures: &mut Vec<LiftFailure>) {
    let live = evaluate_l04_eproc_paths();
    let expected_global = doc
        .get_path(&["meta", "global_digest"])
        .and_then(Value::as_str)
        .unwrap_or("");
    if expected_global != live.global_digest {
        failures.push(LiftFailure::lift_drift(
            Some("L-04".to_owned()),
            format!(
                "L-04 eproc paths golden global_digest mismatch: live '{}' != golden '{expected_global}'",
                live.global_digest
            ),
        ));
    }
    if let Some(rows) = doc.get("path").and_then(Value::as_array) {
        for (row, (name, got_hex)) in rows.iter().zip(live.paths.iter()) {
            let exp_hex = row.get("blake3").and_then(Value::as_str).unwrap_or("");
            if exp_hex != got_hex {
                failures.push(LiftFailure::lift_drift(
                    Some("L-04".to_owned()),
                    format!("L-04 eproc path '{name}' golden mismatch: live '{got_hex}' != golden '{exp_hex}'"),
                ));
            }
        }
    } else {
        failures.push(LiftFailure::lift_drift(
            Some("L-04".to_owned()),
            "l04_eproc_paths.toml missing [[path]] rows",
        ));
    }
}

fn verify_l05_golden_doc(doc: &Document, failures: &mut Vec<LiftFailure>) {
    let expected_rev = "0647adfd258ee9e36b2fdb3eae538a5edd8bbd53";
    let lift_id = doc
        .get_path(&["meta", "lift_id"])
        .and_then(Value::as_str)
        .unwrap_or("");
    let rev = doc
        .get_path(&["meta", "rev"])
        .and_then(Value::as_str)
        .unwrap_or("");
    let expected_global = doc
        .get_path(&["meta", "global_digest"])
        .and_then(Value::as_str)
        .unwrap_or("");
    if lift_id != "L-05" || rev != expected_rev {
        failures.push(LiftFailure::lift_drift(
            Some("L-05".to_owned()),
            format!(
                "l05_claim_algebra.toml [meta] mismatch: lift_id='{lift_id}', rev='{rev}' (expected L-05 @ {expected_rev})"
            ),
        ));
    }
    let Some(rows) = doc.get("component").and_then(Value::as_array) else {
        failures.push(LiftFailure::lift_drift(
            Some("L-05".to_owned()),
            "l05_claim_algebra.toml missing [[component]] rows",
        ));
        return;
    };
    let required_names = [
        "epistemic_meet_64_and_state_81",
        "label_join_semilattice_closure",
        "refclass_gb32_blending_and_validation",
        "repr_canonical_wire_codec_and_quantiles",
        "evidence_origin_reprint_and_gls_variance",
        "cone_temporal_dag_and_replay_certificate",
    ];
    if rows.len() != required_names.len() {
        failures.push(LiftFailure::lift_drift(
            Some("L-05".to_owned()),
            format!(
                "l05_claim_algebra.toml expected {} [[component]] rows, got {}",
                required_names.len(),
                rows.len()
            ),
        ));
        return;
    }
    let mut global_in = Vec::new();
    global_in.extend_from_slice(b"fdcare:golden:l05:v1\0");
    for (row, &req_name) in rows.iter().zip(required_names.iter()) {
        let name = row.get("name").and_then(Value::as_str).unwrap_or("");
        let b3 = row.get("blake3").and_then(Value::as_str).unwrap_or("");
        if name != req_name || !is_hex_len(b3, 64) {
            failures.push(LiftFailure::lift_drift(
                Some("L-05".to_owned()),
                format!(
                    "l05_claim_algebra.toml invalid component row name='{name}' (expected '{req_name}'), blake3='{b3}'"
                ),
            ));
        }
        global_in.extend_from_slice(name.as_bytes());
        global_in.push(b'=');
        global_in.extend_from_slice(b3.as_bytes());
        global_in.push(b'\n');
    }
    let recomputed_global = Digest32::blake3(&global_in).to_hex();
    if recomputed_global != expected_global {
        failures.push(LiftFailure::lift_drift(
            Some("L-05".to_owned()),
            format!(
                "l05_claim_algebra.toml global_digest mismatch: recomputed '{recomputed_global}' != golden '{expected_global}'"
            ),
        ));
    }
}

// ============================================================================
// Planted-defect runner & CLI Entry Points (`xtask check-lifts`)
// ============================================================================

/// Execute `xtask check-lifts --planted <kind>` on an isolated temporary workspace copy.
///
/// Supported kinds: `"one-byte-edit"`, `"one-byte-edit-philox"`, `"one-byte-edit-eproc"`,
/// `"stale-golden"`, `"missing-receipt"`, `"missing-archive-blob"`, `"short-git-id"`,
/// `"lock-pin-drift"`.
pub fn run_planted_lift_check(
    repo_root: &Path,
    kind: &str,
) -> Result<LiftCheckReport, Vec<LiftFailure>> {
    let tmp = TempLiftWorkspace::clone_from(repo_root, kind);
    match kind {
        "one-byte-edit" => {
            flip_one_byte(&tmp.path().join("crates/fdcare-core/src/lift/det.rs"));
        }
        "one-byte-edit-philox" => {
            flip_one_byte(&tmp.path().join("crates/fdcare-core/src/lift/philox.rs"));
        }
        "one-byte-edit-eproc" => {
            flip_one_byte(&tmp.path().join("crates/fdcare-core/src/lift/eproc.rs"));
        }
        "one-byte-edit-l05" => {
            flip_one_byte(&tmp.path().join("crates/fdcare-claim/src/lift/epistemic.rs"));
        }
        "stale-golden" => {
            let p = tmp.path().join("origin_archive/goldens/l02_det_10k.toml");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen(
                "359031ce15f08cf51fd26c805155b6c7ab3a4656e6ef962e387321faf1ee7874",
                "0000000000000000000000000000000000000000000000000000000000000000",
                1,
            );
            let _ = fs::write(&p, bad);
        }
        "stale-golden-l05" => {
            let p = tmp
                .path()
                .join("origin_archive/goldens/l05_claim_algebra.toml");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen(
                "35fe4bffc1aed55fbdce281ba80a7fc55f0df702f98d6a03e776caab149ea069",
                "0000000000000000000000000000000000000000000000000000000000000000",
                1,
            );
            let _ = fs::write(&p, bad);
        }
        "missing-receipt" => {
            let _ = fs::remove_file(tmp.path().join("origin_archive/receipts/FD-FSIM-LIFT.toml"));
        }
        "missing-receipt-l05" => {
            let _ = fs::remove_file(tmp.path().join("origin_archive/receipts/FD-MINE-00.toml"));
        }
        "missing-archive-blob" => {
            let _ = fs::remove_file(
                tmp.path()
                    .join("origin_archive/cas/blake3/78/782718d9648e2b944f0b7f8e7808ead5cffe69da61664e71e349178709959ce8"),
            );
        }
        "short-git-id" => {
            let p = tmp.path().join("registries/lifts.toml");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen("09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23", "09fa00f3ff", 1);
            let _ = fs::write(&p, bad);
        }
        "lock-pin-drift" => {
            let p = tmp.path().join("franken-stack.lock");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen(
                "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23",
                "1111111111111111111111111111111111111111",
                1,
            );
            let _ = fs::write(&p, bad);
        }
        other => {
            return Err(vec![LiftFailure::lift_drift(
                None,
                format!("unknown --planted lift-check kind '{other}'"),
            )]);
        }
    }
    check_lifts(tmp.path(), &LiftCheckOptions::default())
}

fn flip_one_byte(path: &Path) {
    if let Ok(mut bytes) = fs::read(path)
        && let Some(last) = bytes.iter_mut().rev().find(|b| b.is_ascii_alphabetic())
    {
        *last = if *last == b'a' { b'b' } else { b'a' };
        let _ = fs::write(path, bytes);
    }
}

/// Captured execution of `xtask check-lifts [--origin-repo <path>] [--planted <kind>]`.
pub fn execute_check_lifts_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let planted = args.windows(2).find_map(|w| {
        if w[0] == "--planted" {
            Some(w[1].as_str())
        } else {
            None
        }
    });
    let origin_repo = args.windows(2).find_map(|w| {
        if w[0] == "--origin-repo" {
            Some(PathBuf::from(&w[1]))
        } else {
            None
        }
    });

    let res = match planted {
        Some(kind) => run_planted_lift_check(repo_root, kind),
        None => check_lifts(
            repo_root,
            &LiftCheckOptions {
                origin_repo,
                stack_lock_override: None,
            },
        ),
    };

    match res {
        Ok(rep) => (0, format!("{}\n", rep.to_json()), String::new()),
        Err(errs) => {
            let code = errs.iter().map(|e| e.exit_code).max().unwrap_or(8);
            let json = errs[0].to_json() + "\n";
            let diag = errs
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            (code, json, diag)
        }
    }
}

// ============================================================================
// Helpers & Isolated Temp Workspace
// ============================================================================

fn req_str(
    tbl: &BTreeMap<String, Value>,
    field: &str,
    lift_id: Option<&str>,
) -> Result<String, LiftFailure> {
    tbl.get(field)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            LiftFailure::lift_drift(
                lift_id.map(str::to_owned),
                format!("P-9 receipt missing non-empty '{field}'"),
            )
        })
}

fn str_array(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn is_hex_len(s: &str, expected: usize) -> bool {
    s.len() == expected
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn push_json_escaped(out: &mut String, s: &str) {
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
}

struct TempLiftWorkspace {
    root: PathBuf,
}

impl TempLiftWorkspace {
    fn clone_from(src_root: &Path, label: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var_os("BIG_SCRATCH").filter(|v| !v.is_empty()))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let root = base.join(format!("fdcare-lift-tmp-{pid}-{n}-{label}"));
        let _ = fs::create_dir_all(&root);

        for rel in [
            "franken-stack.lock",
            "registries/lifts.toml",
            "crates/fdcare-core/Cargo.toml",
            "crates/fdcare-core/src/lift.rs",
        ] {
            let src = src_root.join(rel);
            if src.is_file() {
                let dst = root.join(rel);
                if let Some(parent) = dst.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::copy(&src, &dst);
            }
        }
        copy_tree(
            &src_root.join("crates/fdcare-core/src/lift"),
            &root.join("crates/fdcare-core/src/lift"),
        );
        copy_tree(
            &src_root.join("crates/fdcare-claim/src/lift"),
            &root.join("crates/fdcare-claim/src/lift"),
        );
        copy_tree(
            &src_root.join("origin_archive"),
            &root.join("origin_archive"),
        );
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempLiftWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn copy_tree(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let target = dst.join(entry.file_name());
        if p.is_dir() {
            copy_tree(&p, &target);
        } else if p.is_file() {
            let _ = fs::copy(&p, &target);
        }
    }
}

// ============================================================================
// Unit Tests (`unit:xtask::lifts`, BD-022)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives under repo root")
            .to_path_buf()
    }

    #[test]
    fn sha1_kat_and_git_blob_sha1_match_known_vectors() {
        // FIPS 180-4 SHA-1 KAT ("abc")
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        // Empty git blob ("blob 0\0") = e69de29bb2d1d6434b8b29ae775ad8c2e48c5391
        assert_eq!(
            git_blob_sha1_hex(b""),
            "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391"
        );
    }

    #[test]
    fn live_repo_passes_gate_lift_01_blobs_provenance_receipt_and_goldens() {
        let root = repo_root();
        let rep = check_lifts(&root, &LiftCheckOptions::default())
            .expect("live repo must pass GATE-LIFT-01");
        assert_eq!(
            rep.verified_lifts,
            vec!["L-01", "L-02", "L-03", "L-04", "L-05"]
        );
        assert_eq!(rep.verified_files, 17);
        assert_eq!(rep.verified_goldens, 5);
        assert_eq!(rep.replica_status, "LocalOnlyPendingReplica");
        assert!(!rep.remote_fetchable);
        assert_eq!(rep.tree_archive_blake3.len(), 64);
    }

    #[test]
    fn one_byte_edit_to_any_lifted_file_refuses_527_with_exit_8_and_fix() {
        let root = repo_root();
        for kind in [
            "one-byte-edit",
            "one-byte-edit-philox",
            "one-byte-edit-eproc",
            "one-byte-edit-l05",
        ] {
            let errs = run_planted_lift_check(&root, kind)
                .expect_err("one-byte edit to lifted file must refuse 527");
            assert!(
                errs.iter().any(|e| {
                    e.code == "FDCARE-REF-527"
                        && e.exit_code == 8
                        && e.fix == "a new lift row or analogue"
                }),
                "kind={kind} expected 527 LiftDrift exit 8, got {errs:?}"
            );
        }
    }

    #[test]
    fn stale_golden_and_missing_receipt_or_archive_refuse_527() {
        let root = repo_root();
        for kind in [
            "stale-golden",
            "stale-golden-l05",
            "missing-receipt",
            "missing-receipt-l05",
            "missing-archive-blob",
        ] {
            let errs = run_planted_lift_check(&root, kind)
                .expect_err("stale golden or missing receipt/archive must refuse 527");
            assert!(
                errs.iter().any(|e| {
                    e.code == "FDCARE-REF-527"
                        && e.exit_code == 8
                        && e.fix == "a new lift row or analogue"
                }),
                "kind={kind} expected 527 LiftDrift exit 8, got {errs:?}"
            );
        }
    }

    #[test]
    fn short_git_id_and_lock_pin_mismatch_refuse_513_with_exit_6() {
        let root = repo_root();
        for kind in ["short-git-id", "lock-pin-drift"] {
            let errs = run_planted_lift_check(&root, kind)
                .expect_err("short git id or lock pin drift must refuse 513");
            assert!(
                errs.iter().any(|e| {
                    e.code == "FDCARE-REF-513" && e.exit_code == 6 && e.fix == "xtask stack drift"
                }),
                "kind={kind} expected 513 StackLockDrift exit 6, got {errs:?}"
            );
        }
    }

    #[test]
    fn contradictory_local_only_receipt_is_rejected() {
        let raw = fs::read_to_string(repo_root().join("origin_archive/receipts/FD-FSIM-LIFT.toml"))
            .expect("read receipt");
        let fabricated = raw.replace("remote_fetchable = false", "remote_fetchable = true");
        let err = parse_origin_receipt(&fabricated).expect_err(
            "contradictory LocalOnlyPendingReplica with remote_fetchable=true must fail",
        );
        assert_eq!(err.code, "FDCARE-REF-527");
        assert_eq!(err.exit_code, 8);
    }
}
