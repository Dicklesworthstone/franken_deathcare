//! `xtask check-envelopes` — `GATE-ENV-DC-01` (`BD-054`, plan §11.4–§11.5, §28.6–§28.7, §28.13).
//!
//! Validates every `active` M0 row in `registries/verbs.toml` against `FMT-ENV-1` (exact 21
//! `INV-ENV-3` top-level keys, real computed `EpistemicSummary` matching body claims/outcomes,
//! constant-false §S12 `flags`, `G-NAKED` bare-number rejection, `certificate.digest` tamper
//! checks, `refusal.recovery` registry parity, typed `CommandTemplate` validation against
//! `registries/verbs.toml`), verifies BD-034 `FMT-ENV-1` freeze vectors & N−1 (`"0.9"`) reader
//! digests in `registries/formats.toml`, exercises all `R3-M22` stream/cap fixtures, runs bounded
//! `fuzz:fmt-env-1`, and proves 9 negative defect detections on isolated sandbox copies.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::envelope::{
    AnchorFreshness, AnchorHead, BATCH_EXIT_PRECEDENCE, BatchExecutor, BatchInputItem, BatchStream,
    DeadlineItem, DeadlineState, EffectState, Envelope, EnvelopeAnchor, EnvelopeBuilder,
    EnvelopeError, EnvelopeStatus, EnvelopeTraceEvent, EnvelopeVersion, EnvelopeWorld,
    FMT_ENV_1_TOP_LEVEL_KEYS, HoldItem, HoldKind, MAX_ENVELOPE_BYTES, MAX_PROTECTED_ITEMS_PER_LIST,
    ProtectedPager, VerifyOptions, combine_stream_exit, exit_severity_rank, parse_json_bounded,
    run_fmt_env_1_decoder_fuzz,
};
use fdcare_claim::noclaim::NoClaimFlags;
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::refusal::{Locator, RaiseContext, RefusalBasis, RefusalCatalog, RefusalCode};
use fdcare_core::registry::{Milestone, TomlValue, load_verbs, parse_toml};
use fdcare_core::time::DcInstant;

static SANDBOX_SEQ: AtomicU64 = AtomicU64::new(1);

/// Relative path from repository root to committed `FMT-ENV-1` golden JSON files.
pub const ENVELOPE_GOLDENS_RELDIR: &str = "crates/fdcare-cli/tests/goldens/envelopes";

/// Required BD-034 format-freeze vectors for `FMT-ENV-1`.
pub const FMT_ENV_1_FREEZE_FILES: &[&str] = &[
    "fmt_env_1_minimal.golden.json",
    "fmt_env_1_typical_claims.golden.json",
    "fmt_env_1_boundary_protected_page.golden.json",
    "fmt_env_1_refusal_active_fix.golden.json",
    "fmt_env_1_stream_item.golden.json",
    "fmt_env_1_stream_summary.golden.json",
    "fmt_env_1_legacy_v0_9.golden.json",
];

/// Negative defect self-test scenarios for `xtask check-envelopes --planted <case>`.
pub const NEGATIVE_ENVELOPE_CASES: &[&str] = &[
    "missing-active-verb-golden",
    "naked-number",
    "flag-true",
    "tampered-envelope",
    "epistemic-mismatch",
    "wrong-key-order",
    "untrusted-escape",
    "bad-fix-cmd",
    "recovery-mismatch",
];

/// Expected refusal code and process exit code for each negative case in [`NEGATIVE_ENVELOPE_CASES`].
#[must_use]
pub fn expected_negative_code_and_exit(case: &str) -> Option<(u16, u8)> {
    match case {
        "missing-active-verb-golden" => Some((526, 8)),
        "naked-number" => Some((494, 7)),
        "flag-true" => Some((237, 8)),
        "tampered-envelope" => Some((235, 8)),
        "epistemic-mismatch" => Some((238, 8)),
        "wrong-key-order" => Some((526, 8)),
        "untrusted-escape" => Some((526, 8)),
        "bad-fix-cmd" => Some((526, 8)),
        "recovery-mismatch" => Some((526, 8)),
        _ => None,
    }
}

/// Deterministic report produced by [`check_envelopes`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EnvelopesCheckReport {
    pub active_m0_verbs_checked: usize,
    pub freeze_vectors_checked: usize,
    pub n_minus_1_verified: bool,
    pub formats_toml_verified: bool,
    pub exit_precedence_pairs_verified: usize,
    pub r3_m22_interrupted_resumed: bool,
    pub r3_m22_mixed_unknown_exit_9: bool,
    pub r3_m22_32kib_pages: usize,
    pub r3_m22_recovered_holds: usize,
    pub r3_m22_recovered_deadlines: usize,
    pub fuzz_cases: usize,
    pub fuzz_valid_roundtrips: usize,
    pub fuzz_rejected_malformed: usize,
    pub fuzz_cap_breaches: usize,
    pub fuzz_untrusted_escapes: usize,
    pub goldens_manifest_digest: String,
    pub receipt_digest: String,
    pub trace: Vec<EnvelopeTraceEvent>,
}

impl EnvelopesCheckReport {
    /// Deterministic single-line JSON receipt (ids and digests only; zero PII).
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(1024);
        out.push_str("{\"ok\":true,\"gate\":\"GATE-ENV-DC-01\",\"format\":\"FMT-ENV-1\",\"version\":\"1.0\",\"n_minus_1_version\":\"0.9\"");
        out.push_str(&format!(
            ",\"active_m0_verbs_checked\":{},\"freeze_vectors_checked\":{},\"n_minus_1_verified\":{},\"formats_toml_verified\":{}",
            self.active_m0_verbs_checked,
            self.freeze_vectors_checked,
            self.n_minus_1_verified,
            self.formats_toml_verified
        ));
        out.push_str(&format!(
            ",\"exit_precedence_pairs_verified\":{},\"r3_m22_interrupted_resumed\":{},\"r3_m22_mixed_unknown_exit_9\":{},\"r3_m22_32kib_pages\":{},\"r3_m22_recovered_holds\":{},\"r3_m22_recovered_deadlines\":{}",
            self.exit_precedence_pairs_verified,
            self.r3_m22_interrupted_resumed,
            self.r3_m22_mixed_unknown_exit_9,
            self.r3_m22_32kib_pages,
            self.r3_m22_recovered_holds,
            self.r3_m22_recovered_deadlines
        ));
        out.push_str(&format!(
            ",\"fuzz_target\":\"fuzz:fmt-env-1\",\"fuzz_cases\":{},\"fuzz_valid_roundtrips\":{},\"fuzz_rejected_malformed\":{},\"fuzz_cap_breaches\":{},\"fuzz_untrusted_escapes\":{}",
            self.fuzz_cases,
            self.fuzz_valid_roundtrips,
            self.fuzz_rejected_malformed,
            self.fuzz_cap_breaches,
            self.fuzz_untrusted_escapes
        ));
        out.push_str(&format!(
            ",\"goldens_manifest_digest\":\"{}\",\"receipt_digest\":\"{}\",\"trace_events\":{}}}",
            self.goldens_manifest_digest,
            self.receipt_digest,
            self.trace.len()
        ));
        out
    }
}

#[must_use]
fn verb_golden_filename(verb: &str) -> String {
    format!("{}.golden.json", verb.trim().replace([' ', '-'], "_"))
}

/// Run the full `GATE-ENV-DC-01` envelope check against `repo_root`.
pub fn check_envelopes(repo_root: &Path) -> Result<EnvelopesCheckReport, EnvelopeError> {
    check_envelopes_with_options(repo_root, true, &[])
}

fn check_envelopes_with_options(
    repo_root: &Path,
    run_r3_and_fuzz: bool,
    extra_canaries: &[String],
) -> Result<EnvelopesCheckReport, EnvelopeError> {
    let reg_dir = repo_root.join("registries");
    let verbs_raw = fs::read_to_string(reg_dir.join("verbs.toml")).map_err(|e| {
        EnvelopeError::contract_violation("registries/verbs.toml", format!("read failed: {e}"))
    })?;
    let refusals_raw = fs::read_to_string(reg_dir.join("refusals.toml")).map_err(|e| {
        EnvelopeError::contract_violation("registries/refusals.toml", format!("read failed: {e}"))
    })?;
    let families_raw = fs::read_to_string(reg_dir.join("refusal_families.toml")).map_err(|e| {
        EnvelopeError::contract_violation(
            "registries/refusal_families.toml",
            format!("read failed: {e}"),
        )
    })?;
    let formats_raw = fs::read_to_string(reg_dir.join("formats.toml")).map_err(|e| {
        EnvelopeError::contract_violation("registries/formats.toml", format!("read failed: {e}"))
    })?;

    let catalog =
        RefusalCatalog::from_toml(&refusals_raw, &families_raw, &verbs_raw, Milestone::M0)
            .map_err(|e| EnvelopeError::contract_violation("registries", e.to_string()))?;

    let verbs_doc = parse_toml(&verbs_raw).map_err(|e| {
        EnvelopeError::contract_violation("registries/verbs.toml", format!("parse failed: {e}"))
    })?;
    let active_rows = load_verbs(&verbs_doc, Milestone::M0).map_err(|e| {
        EnvelopeError::contract_violation("registries/verbs.toml", format!("load failed: {e}"))
    })?;
    if active_rows.is_empty() {
        return Err(EnvelopeError::contract_violation(
            "registries/verbs.toml",
            "expected >= 1 active M0 verb row",
        ));
    }

    let mut known_verbs = BTreeSet::new();
    if let Some(arr) = verbs_doc.get("verb").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(tbl) = item.as_table() {
                if let Some(name) = tbl.get("name").and_then(TomlValue::as_str) {
                    known_verbs.insert(name.to_owned());
                }
                if let Some(aliases) = tbl.get("aliases").and_then(TomlValue::as_array) {
                    for a in aliases {
                        if let Some(al) = a.as_str() {
                            known_verbs.insert(al.to_owned());
                        }
                    }
                }
            }
        }
    }

    let goldens_dir = repo_root.join(ENVELOPE_GOLDENS_RELDIR);
    let expected_flags_json = NoClaimFlags::ALL_FALSE.to_canonical_json();
    let opts = VerifyOptions {
        catalog: Some(&catalog),
        known_verbs: Some(&known_verbs),
        untrusted_canaries: extra_canaries.to_vec(),
        require_certificate: false,
    };

    let mut trace = Vec::new();
    let mut verified_digests: BTreeMap<String, String> = BTreeMap::new();

    // 1. Iterate EVERY active M0 verb row in registries/verbs.toml and verify its golden.
    for row in &active_rows {
        let filename = verb_golden_filename(&row.name);
        let path = goldens_dir.join(&filename);
        let raw_bytes = fs::read(&path).map_err(|e| {
            EnvelopeError::contract_violation(
                format!("{ENVELOPE_GOLDENS_RELDIR}/{filename}"),
                format!(
                    "active M0 verb '{}' lacks envelope golden '{ENVELOPE_GOLDENS_RELDIR}/{filename}': {e}",
                    row.name,
                ),
            )
        })?;
        let raw = String::from_utf8(raw_bytes.clone()).map_err(|e| {
            EnvelopeError::contract_violation(
                format!("{ENVELOPE_GOLDENS_RELDIR}/{filename}"),
                format!("non-UTF8 golden: {e}"),
            )
        })?;
        let trimmed = raw.trim();

        let decoded = Envelope::decode_and_verify_with_trace(trimmed, &opts, &mut trace)?;
        if decoded.verb() != row.name {
            return Err(EnvelopeError::contract_violation(
                format!("{filename}.verb"),
                format!(
                    "golden '{filename}' has verb '{}', expected '{}'",
                    decoded.verb(),
                    row.name
                ),
            ));
        }

        // Exact 21 top-level keys (INV-ENV-3) and constant flags across every verb.
        let ast = parse_json_bounded(trimmed, MAX_ENVELOPE_BYTES)?;
        let root_obj = ast.as_object().ok_or_else(|| {
            EnvelopeError::contract_violation(&filename, "golden must be a JSON object")
        })?;
        if root_obj.keys().as_slice() != FMT_ENV_1_TOP_LEVEL_KEYS {
            return Err(EnvelopeError::contract_violation(
                &filename,
                format!("INV-ENV-3 top-level key order mismatch on '{filename}'"),
            ));
        }
        let flags_json = root_obj
            .get("flags")
            .ok_or_else(|| EnvelopeError::flag_violation(&filename, "missing flags"))?
            .to_canonical_json();
        if flags_json != expected_flags_json {
            return Err(EnvelopeError::flag_violation(
                &filename,
                "flags differ from constant-false §S12 vector",
            ));
        }
        if decoded.to_canonical_json() != trimmed {
            return Err(EnvelopeError::contract_violation(
                &filename,
                format!("golden '{filename}' is not canonically encoded"),
            ));
        }

        verified_digests.insert(filename, Digest32::blake3(&raw_bytes).to_hex());
    }

    // 2. Verify all 7 BD-034 FMT-ENV-1 freeze vectors including N-1 ("0.9") reader.
    let mut n_minus_1_verified = false;
    for &filename in FMT_ENV_1_FREEZE_FILES {
        let path = goldens_dir.join(filename);
        let raw_bytes = fs::read(&path).map_err(|e| {
            EnvelopeError::contract_violation(
                format!("{ENVELOPE_GOLDENS_RELDIR}/{filename}"),
                format!("missing BD-034 freeze vector '{filename}': {e}"),
            )
        })?;
        let raw = String::from_utf8(raw_bytes.clone()).map_err(|e| {
            EnvelopeError::contract_violation(
                format!("{ENVELOPE_GOLDENS_RELDIR}/{filename}"),
                format!("non-UTF8 freeze vector: {e}"),
            )
        })?;
        let trimmed = raw.trim();
        let decoded = Envelope::decode_and_verify_with_trace(trimmed, &opts, &mut trace)?;
        if filename.contains("legacy_v0_9") {
            if decoded.source_version() != EnvelopeVersion::V0_9 || decoded.v() != "1.0" {
                return Err(EnvelopeError::contract_violation(
                    filename,
                    "legacy_v0_9 freeze vector did not decode via N-1 reader into v1.0",
                ));
            }
            n_minus_1_verified = true;
        } else if decoded.to_canonical_json() != trimmed {
            return Err(EnvelopeError::contract_violation(
                filename,
                format!("freeze vector '{filename}' is not canonically encoded"),
            ));
        }
        verified_digests.insert(filename.to_owned(), Digest32::blake3(&raw_bytes).to_hex());
    }

    // 3. Cross-check registries/formats.toml registration for FMT-ENV-1 + fuzz:fmt-env-1.
    let formats_doc = parse_toml(&formats_raw).map_err(|e| {
        EnvelopeError::contract_violation("registries/formats.toml", format!("parse failed: {e}"))
    })?;
    let formats_arr = formats_doc
        .get("format")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| {
            EnvelopeError::contract_violation(
                "registries/formats.toml",
                "missing [[format]] entries",
            )
        })?;
    let fmt_row = formats_arr
        .iter()
        .filter_map(TomlValue::as_table)
        .find(|t| t.get("id").and_then(TomlValue::as_str) == Some("FMT-ENV-1"))
        .ok_or_else(|| {
            EnvelopeError::contract_violation(
                "registries/formats.toml",
                "missing FMT-ENV-1 registration row",
            )
        })?;
    if fmt_row.get("fuzz_target").and_then(TomlValue::as_str) != Some("fuzz:fmt-env-1") {
        return Err(EnvelopeError::contract_violation(
            "registries/formats.toml",
            "FMT-ENV-1 row must register fuzz_target = \"fuzz:fmt-env-1\"",
        ));
    }
    let recorded_digests = fmt_row
        .get("golden_digests")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| {
            EnvelopeError::contract_violation(
                "registries/formats.toml",
                "FMT-ENV-1 row missing golden_digests array",
            )
        })?;
    let mut recorded_map = BTreeMap::new();
    for entry in recorded_digests {
        let s = entry.as_str().ok_or_else(|| {
            EnvelopeError::contract_violation(
                "registries/formats.toml",
                "golden_digests entries must be strings",
            )
        })?;
        let (fname, hex) = s.split_once(':').ok_or_else(|| {
            EnvelopeError::contract_violation(
                "registries/formats.toml",
                format!("malformed golden_digests entry '{s}'"),
            )
        })?;
        recorded_map.insert(fname.to_owned(), hex.to_owned());
    }
    for (fname, computed_hex) in &verified_digests {
        let Some(rec_hex) = recorded_map.get(fname) else {
            return Err(EnvelopeError::contract_violation(
                "registries/formats.toml",
                format!("FMT-ENV-1 golden '{fname}' is missing from registries/formats.toml"),
            ));
        };
        if rec_hex != computed_hex {
            return Err(EnvelopeError::digest_mismatch(
                format!("registries/formats.toml#{fname}"),
                format!(
                    "FMT-ENV-1 golden digest drift on '{fname}': recorded={rec_hex} computed={computed_hex}"
                ),
            ));
        }
    }

    let mut manifest_buf = Vec::new();
    manifest_buf.extend_from_slice(b"fdcare:fmt-env-1:goldens-manifest:v1\0");
    for (fname, hex) in &verified_digests {
        manifest_buf.extend_from_slice(fname.as_bytes());
        manifest_buf.push(b':');
        manifest_buf.extend_from_slice(hex.as_bytes());
        manifest_buf.push(b'\n');
    }
    let goldens_manifest_digest = Digest32::blake3(&manifest_buf).to_hex();

    // 4. R3-M22 stream & protected-continuation verification + bounded fuzz:fmt-env-1.
    let (
        exit_precedence_pairs_verified,
        r3_m22_interrupted_resumed,
        r3_m22_mixed_unknown_exit_9,
        r3_m22_32kib_pages,
        r3_m22_recovered_holds,
        r3_m22_recovered_deadlines,
        fuzz_cases,
        fuzz_valid_roundtrips,
        fuzz_rejected_malformed,
        fuzz_cap_breaches,
        fuzz_untrusted_escapes,
    ) = if run_r3_and_fuzz {
        let r3 = verify_r3_m22_stream_and_cap_fixtures(&catalog, &known_verbs)?;
        let fuzz = run_fmt_env_1_decoder_fuzz(1_000, 0x0054_E2E0_0054);
        if !fuzz.passed() {
            return Err(EnvelopeError::contract_violation(
                "fuzz:fmt-env-1",
                format!("fuzz:fmt-env-1 failed: {fuzz:?}"),
            ));
        }
        (
            r3.0,
            r3.1,
            r3.2,
            r3.3,
            r3.4,
            r3.5,
            fuzz.cases,
            fuzz.valid_roundtrips,
            fuzz.rejected_malformed,
            fuzz.cap_breaches,
            fuzz.untrusted_escapes,
        )
    } else {
        (0, false, false, 0, 0, 0, 0, 0, 0, 0, 0)
    };

    let receipt_digest = Digest32::blake3(
        format!(
            "fdcare:gate-env-dc-01:v1:{}:{}:{}:{}:{}",
            active_rows.len(),
            FMT_ENV_1_FREEZE_FILES.len(),
            goldens_manifest_digest,
            r3_m22_32kib_pages,
            fuzz_cases
        )
        .as_bytes(),
    )
    .to_hex();

    Ok(EnvelopesCheckReport {
        active_m0_verbs_checked: active_rows.len(),
        freeze_vectors_checked: FMT_ENV_1_FREEZE_FILES.len(),
        n_minus_1_verified,
        formats_toml_verified: true,
        exit_precedence_pairs_verified,
        r3_m22_interrupted_resumed,
        r3_m22_mixed_unknown_exit_9,
        r3_m22_32kib_pages,
        r3_m22_recovered_holds,
        r3_m22_recovered_deadlines,
        fuzz_cases,
        fuzz_valid_roundtrips,
        fuzz_rejected_malformed,
        fuzz_cap_breaches,
        fuzz_untrusted_escapes,
        goldens_manifest_digest,
        receipt_digest,
        trace,
    })
}

fn verify_r3_m22_stream_and_cap_fixtures(
    catalog: &RefusalCatalog,
    known_verbs: &BTreeSet<String>,
) -> Result<(usize, bool, bool, usize, usize, usize), EnvelopeError> {
    // 1. All 81 pairs of shell exit precedence: 9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0.
    let mut pairs = 0usize;
    for (i, &a) in BATCH_EXIT_PRECEDENCE.iter().enumerate() {
        for (j, &b) in BATCH_EXIT_PRECEDENCE.iter().enumerate() {
            let got = combine_stream_exit(a, b)?;
            let expected = if i <= j { a } else { b };
            if got != expected {
                return Err(EnvelopeError::contract_violation(
                    "stream.exit_precedence",
                    format!("combine({a}, {b}) = {got}, expected {expected}"),
                ));
            }
            pairs += 1;
        }
    }
    if exit_severity_rank(1).is_ok() {
        return Err(EnvelopeError::contract_violation(
            "exit",
            "exit 1 must never be permitted",
        ));
    }

    // 2. Interrupted batch + idempotent resume + mixed Unknown/hard refusal exiting 9.
    let sim = EnvelopeWorld::new(WorldKind::Sim, "W-SIM-XTASK-ENV", None)?;
    let anchor = EnvelopeAnchor {
        heads: vec![AnchorHead {
            cell: "CELL-EFFECT".to_owned(),
            seq: 54,
            digest: Digest32::blake3(b"xtask-env-anchor").to_hex(),
        }],
        as_of: Some("2026-11-30T00:00:00Z".to_owned()),
        freshness: AnchorFreshness::Current,
    };
    let ref_325 = catalog
        .raise(
            RefusalCode::new(325).expect("325"),
            RaiseContext::new(
                "Real lane closed",
                Locator::resource("world", "real-01"),
                RefusalBasis::EthicalPolicy,
            ),
        )
        .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;
    let ref_237 = catalog
        .raise(
            RefusalCode::new(237).expect("237"),
            RaiseContext::new(
                "adapter emitted non-false flag",
                Locator::resource("adapter", "ADAPT-01"),
                RefusalBasis::EpistemicRule {
                    rule: "G-ENV-1".to_owned(),
                },
            ),
        )
        .map_err(|e| EnvelopeError::contract_violation("refusal", e.to_string()))?;

    let inputs = vec![
        BatchInputItem {
            seq: 1,
            occurrence: "OCC-XT-01".to_owned(),
            builder: EnvelopeBuilder::new("doctor", EnvelopeStatus::Ok, 0)
                .world(sim.clone())
                .anchor(anchor.clone())
                .seal(DeterminismClass::Exact),
        },
        BatchInputItem {
            seq: 2,
            occurrence: "OCC-XT-02".to_owned(),
            builder: EnvelopeBuilder::new("world open", EnvelopeStatus::Refused, 7)
                .world(sim.clone())
                .anchor(anchor.clone())
                .core_refusal(&ref_325)
                .seal(DeterminismClass::Exact),
        },
        BatchInputItem {
            seq: 3,
            occurrence: "OCC-XT-03".to_owned(),
            builder: EnvelopeBuilder::new("doctor", EnvelopeStatus::Refused, 8)
                .world(sim.clone())
                .anchor(anchor.clone())
                .core_refusal(&ref_237)
                .seal(DeterminismClass::Exact),
        },
        BatchInputItem {
            seq: 4,
            occurrence: "OCC-XT-04".to_owned(),
            builder: EnvelopeBuilder::new("doctor", EnvelopeStatus::Unknown, 9)
                .world(sim.clone())
                .anchor(anchor.clone())
                .effect_state(EffectState::Unknown)
                .seal(DeterminismClass::Exact),
        },
    ];

    let mut exec = BatchExecutor::new("STR-XTASK-054");
    let partial = exec.run(&inputs, None, Some(2))?;
    if partial.is_complete() || partial.last_durable_seq() != Some(2) {
        return Err(EnvelopeError::contract_violation(
            "stream.interrupted",
            "interrupted stream must report incomplete with resume_after = Some(2)",
        ));
    }
    let resumed = exec.run(&inputs, Some(2), None)?;
    if !resumed.is_complete() || exec.total_admitted() != 4 {
        return Err(EnvelopeError::contract_violation(
            "stream.resume",
            "resumed stream must complete with exact 4 unique admissions",
        ));
    }
    for occ in ["OCC-XT-01", "OCC-XT-02", "OCC-XT-03", "OCC-XT-04"] {
        if exec.admission_count(occ) != 1 {
            return Err(EnvelopeError::contract_violation(
                "stream.idempotency",
                format!(
                    "occurrence '{occ}' admitted {} times (expected 1)",
                    exec.admission_count(occ)
                ),
            ));
        }
    }

    let full = exec.run(&inputs, None, None)?;
    let ndjson = full.to_ndjson(
        "doctor",
        Some(sim.clone()),
        anchor.clone(),
        Some(DeterminismClass::Exact),
    )?;
    let opts = VerifyOptions {
        catalog: Some(catalog),
        known_verbs: Some(known_verbs),
        require_certificate: true,
        ..VerifyOptions::default()
    };
    let decoded = BatchStream::decode_ndjson(&ndjson, &opts)?;
    let sum = decoded.summary.ok_or_else(|| {
        EnvelopeError::contract_violation("stream.summary", "complete stream missing summary")
    })?;
    let mixed_ok = sum.complete
        && sum.exit == 9
        && sum.unknown_outcomes == 1
        && sum.integrity_failures == 1
        && sum.max_refusal_exit == Some(8)
        && sum.by_status.ok == 1
        && sum.by_status.refused == 2
        && sum.by_status.unknown == 1;
    if !mixed_ok {
        return Err(EnvelopeError::contract_violation(
            "stream.summary",
            format!("mixed Unknown + hard refusal summary mismatch: {sum:?}"),
        ));
    }

    // 3. > 32 KiB holds & deadlines yields valid <= 32,768 B envelopes & fetches every omitted item.
    let mut holds = Vec::new();
    for i in 0..96usize {
        holds.push(HoldItem {
            kind: match i % 3 {
                0 => HoldKind::CustodyUnknown,
                1 => HoldKind::Objection,
                _ => HoldKind::PermitMissing,
            },
            id: format!("IL-XT-{i:04}"),
            predicate: format!("interlock_predicate_xtask_{i:04}_protected_payload"),
            clears_on: "ObjectionResolved".to_owned(),
        });
    }
    let mut deadlines = Vec::new();
    for i in 0..120usize {
        deadlines.push(DeadlineItem {
            subject: format!("C-XT-{i:04}"),
            kind: "EmbalmOrRefrigerateBy".to_owned(),
            due: DcInstant::from_secs(1_796_000_000 + ((120 - i) as i64) * 1800).expect("due"),
            rule: format!("TX-HSC-651-{i:04}"),
            state: DeadlineState::Known,
        });
    }
    let pager = ProtectedPager::new(
        EnvelopeBuilder::new("doctor", EnvelopeStatus::Refused, 7)
            .world(sim)
            .anchor(anchor)
            .core_refusal(&ref_325)
            .effect_state(EffectState::Prepared)
            .holds(holds.clone())
            .deadlines(deadlines.clone())
            .seal(DeterminismClass::Exact),
    );
    let mut seen_holds = Vec::new();
    let mut seen_deadlines = Vec::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0usize;
    loop {
        pages += 1;
        if pages > 24 {
            return Err(EnvelopeError::contract_violation(
                "page.protected",
                "protected continuation exceeded 24 pages",
            ));
        }
        let env = pager.fetch_page(cursor.as_deref())?;
        let wire = env.to_canonical_json();
        if wire.len() > MAX_ENVELOPE_BYTES {
            return Err(EnvelopeError::contract_violation(
                "page.protected",
                format!("page {pages} exceeded 32,768 B ({} B)", wire.len()),
            ));
        }
        let dec = Envelope::decode_and_verify(&wire, &opts)?;
        if dec.holds().len() > MAX_PROTECTED_ITEMS_PER_LIST
            || dec.deadlines().len() > MAX_PROTECTED_ITEMS_PER_LIST
            || dec.refusal().is_none()
            || dec.effect_state() != Some(EffectState::Prepared)
        {
            return Err(EnvelopeError::contract_violation(
                "page.protected",
                "protected page violated cap or cut refusal/effect_state",
            ));
        }
        seen_holds.extend(dec.holds().iter().cloned());
        seen_deadlines.extend(dec.deadlines().iter().cloned());
        if let Some(prot) = dec.page().and_then(|p| p.protected.as_ref()) {
            if dec.next_actions().first().map(|a| &a.command) != Some(&prot.continuation)
                || !dec
                    .epistemic()
                    .non_decision_reasons
                    .contains(&"protected_items_omitted".to_owned())
            {
                return Err(EnvelopeError::contract_violation(
                    "page.protected",
                    "missing next_actions[0] continuation or protected_items_omitted reason",
                ));
            }
            cursor = ProtectedPager::extract_next_cursor(&dec).map(str::to_owned);
        } else {
            break;
        }
    }
    let mut exp_holds = holds;
    exp_holds.sort_by(HoldItem::urgency_cmp);
    let mut exp_deadlines = deadlines;
    exp_deadlines.sort_by(DeadlineItem::urgency_cmp);
    if seen_holds != exp_holds || seen_deadlines != exp_deadlines {
        return Err(EnvelopeError::contract_violation(
            "page.protected",
            "protected continuation failed to recover 100% of omitted items",
        ));
    }

    Ok((
        pairs,
        true,
        mixed_ok,
        pages,
        seen_holds.len(),
        seen_deadlines.len(),
    ))
}

fn copy_envelope_sandbox(repo_root: &Path, dst_root: &Path) -> Result<(), String> {
    let reg_dst = dst_root.join("registries");
    let gold_dst = dst_root.join(ENVELOPE_GOLDENS_RELDIR);
    fs::create_dir_all(&reg_dst).map_err(|e| format!("mkdir registries: {e}"))?;
    fs::create_dir_all(&gold_dst).map_err(|e| format!("mkdir goldens: {e}"))?;

    for file in [
        "verbs.toml",
        "refusals.toml",
        "refusal_families.toml",
        "formats.toml",
    ] {
        fs::copy(repo_root.join("registries").join(file), reg_dst.join(file))
            .map_err(|e| format!("copy registries/{file}: {e}"))?;
    }

    let src_gold = repo_root.join(ENVELOPE_GOLDENS_RELDIR);
    let entries = fs::read_dir(&src_gold).map_err(|e| format!("read goldens dir: {e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read dir entry: {e}"))?;
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name()
        {
            fs::copy(&path, gold_dst.join(name))
                .map_err(|e| format!("copy golden {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

/// Apply one negative defect scenario to an isolated sandbox copy of `repo_root` and execute
/// `check_envelopes_with_options`, returning the resulting [`EnvelopeError`] (or an error if the
/// defect escaped detection!).
pub fn run_negative_envelope_case(
    repo_root: &Path,
    sandbox_parent: &Path,
    case: &str,
) -> Result<EnvelopeError, String> {
    let Some((exp_code, exp_exit)) = expected_negative_code_and_exit(case) else {
        return Err(format!(
            "unknown --planted case '{case}' (valid: {})",
            NEGATIVE_ENVELOPE_CASES.join(", ")
        ));
    };

    let seq = SANDBOX_SEQ.fetch_add(1, Ordering::Relaxed);
    let sb_root = sandbox_parent.join(format!("env-neg-{case}-{}-{seq}", std::process::id()));
    copy_envelope_sandbox(repo_root, &sb_root)?;

    let gold_dir = sb_root.join(ENVELOPE_GOLDENS_RELDIR);
    let mut extra_canaries = Vec::new();

    match case {
        "missing-active-verb-golden" => {
            let vp = sb_root.join("registries/verbs.toml");
            let mut content = fs::read_to_string(&vp).map_err(|e| format!("read verbs: {e}"))?;
            content.push_str(
                "\n[[verb]]\n\
                 id = \"verb-ghost-probe\"\n\
                 name = \"ghost probe\"\n\
                 aliases = []\n\
                 cluster = \"ops\"\n\
                 kind = \"read\"\n\
                 worlds = [\"sim\"]\n\
                 refusals = [524]\n\
                 exits = [0]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
            fs::write(&vp, content).map_err(|e| format!("write verbs: {e}"))?;
        }
        "naked-number" => {
            let p = gold_dir.join("why.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read why golden: {e}"))?;
            let mutated = raw.replacen("\"data\":{", "\"data\":{\"metric\":{\"raw_val\":42.5},", 1);
            fs::write(&p, mutated).map_err(|e| format!("write why golden: {e}"))?;
        }
        "flag-true" => {
            let p = gold_dir.join("why.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read why golden: {e}"))?;
            let mutated = raw.replacen(
                "\"regulatory_compliance_claim\":false",
                "\"regulatory_compliance_claim\":true",
                1,
            );
            fs::write(&p, mutated).map_err(|e| format!("write why golden: {e}"))?;
        }
        "tampered-envelope" => {
            let p = gold_dir.join("why.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read why golden: {e}"))?;
            let mutated = raw.replacen("AUTH-SAFE", "AUTH-FAKE", 1);
            fs::write(&p, mutated).map_err(|e| format!("write why golden: {e}"))?;
        }
        "epistemic-mismatch" => {
            let p = gold_dir.join("doctor.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read doctor golden: {e}"))?;
            // Strip certificate to null so epistemic recomputation (238) is tested directly!
            let cert_start = raw
                .find("\"certificate\":{")
                .ok_or_else(|| "doctor golden missing certificate".to_owned())?;
            let cert_end = raw[cert_start..]
                .find("},\"data\":")
                .ok_or_else(|| "doctor golden missing data boundary".to_owned())?
                + cert_start
                + 1;
            let mut mutated = String::with_capacity(raw.len());
            mutated.push_str(&raw[..cert_start]);
            mutated.push_str("\"certificate\":null");
            mutated.push_str(&raw[cert_end..]);
            mutated = mutated
                .replacen("\"decision_grade\":false", "\"decision_grade\":true", 1)
                .replacen("\"indeterminate\":1", "\"indeterminate\":0", 1);
            fs::write(&p, mutated).map_err(|e| format!("write doctor golden: {e}"))?;
        }
        "wrong-key-order" => {
            let p = gold_dir.join("why.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read why golden: {e}"))?;
            let mutated = raw.replacen(
                "{\"v\":\"1.0\",\"verb\":\"why\",",
                "{\"verb\":\"why\",\"v\":\"1.0\",",
                1,
            );
            fs::write(&p, mutated).map_err(|e| format!("write why golden: {e}"))?;
        }
        "untrusted-escape" => {
            let canary = "UNTRUSTED-CANARY-ESCAPE-054";
            extra_canaries.push(canary.to_owned());
            let p = gold_dir.join("key_show.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read key_show golden: {e}"))?;
            // Strip certificate and inject canary into `data.key.label` (outside x-fdcare-untrusted).
            let cert_start = raw
                .find("\"certificate\":{")
                .ok_or_else(|| "key_show golden missing certificate".to_owned())?;
            let cert_end = raw[cert_start..]
                .find("},\"data\":")
                .ok_or_else(|| "key_show golden missing data boundary".to_owned())?
                + cert_start
                + 1;
            let mut mutated = String::with_capacity(raw.len() + 64);
            mutated.push_str(&raw[..cert_start]);
            mutated.push_str("\"certificate\":null");
            mutated.push_str(&raw[cert_end..]);
            mutated = mutated.replacen("protected-pseudonymous", canary, 1);
            fs::write(&p, mutated).map_err(|e| format!("write key_show golden: {e}"))?;
        }
        "bad-fix-cmd" => {
            let p = gold_dir.join("world_open.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read world_open golden: {e}"))?;
            let mutated = raw.replacen(
                "\"fix_cmd\":{\"verb\":\"world list\",\"argv\":[]}",
                "\"fix_cmd\":\"fdcare world list | cat\"",
                1,
            );
            fs::write(&p, mutated).map_err(|e| format!("write world_open golden: {e}"))?;
        }
        "recovery-mismatch" => {
            let p = gold_dir.join("world_open.golden.json");
            let raw = fs::read_to_string(&p).map_err(|e| format!("read world_open golden: {e}"))?;
            let mutated = raw.replacen(
                "\"recovery\":{\"class\":\"Terminal\"",
                "\"recovery\":{\"class\":\"ReviseRequest\"",
                1,
            );
            fs::write(&p, mutated).map_err(|e| format!("write world_open golden: {e}"))?;
        }
        _ => unreachable!(),
    }

    match check_envelopes_with_options(&sb_root, false, &extra_canaries) {
        Ok(_) => Err(format!(
            "negative case '{case}' unexpectedly PASSED (expected FDCARE-REF-{exp_code} exit {exp_exit})"
        )),
        Err(err) => {
            if err.code() != exp_code || err.exit_code() != exp_exit {
                return Err(format!(
                    "negative case '{case}' returned FDCARE-REF-{} (exit {}), expected FDCARE-REF-{exp_code} (exit {exp_exit}): {err}",
                    err.code(),
                    err.exit_code()
                ));
            }
            Ok(err)
        }
    }
}

/// Execute `xtask check-envelopes [--json] [--planted <case>]` standalone.
#[must_use]
pub fn execute_check_envelopes_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let sb = repo_root.join("target/test-tmp");
    let _ = fs::create_dir_all(&sb);
    execute_check_envelopes_subcommand_in_sandbox(args, repo_root, &sb)
}

/// Execute `xtask check-envelopes [--json] [--planted <case>]` using `sandbox_parent` for
/// isolated negative copies (called by `xtask e2e check-envelopes`).
#[must_use]
pub fn execute_check_envelopes_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    sandbox_parent: &Path,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut neg_case: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--planted" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        format!(
                            "FDCARE-REF-346: --planted requires one of: {}\n",
                            NEGATIVE_ENVELOPE_CASES.join(", ")
                        ),
                    );
                };
                neg_case = Some(val.clone());
                i += 2;
            }
            "-h" | "--help" => {
                return (
                    0,
                    format!(
                        "Usage: xtask check-envelopes [--json] [--planted <{}>]\n",
                        NEGATIVE_ENVELOPE_CASES.join("|")
                    ),
                    String::new(),
                );
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("FDCARE-REF-346: unknown flag '{other}' for `xtask check-envelopes`\n"),
                );
            }
        }
    }

    if let Some(case) = neg_case {
        return match run_negative_envelope_case(repo_root, sandbox_parent, &case) {
            Ok(err) => {
                let out = if json_mode {
                    format!(
                        "{{\"ok\":false,\"gate\":\"GATE-ENV-DC-01\",\"planted\":\"{}\",\"refusal_code\":\"{}\",\"code\":{},\"name\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\",\"field\":\"{}\",\"detail\":\"{}\"}}\n",
                        escape_json(&case),
                        escape_json(&err.refusal_id()),
                        err.code(),
                        escape_json(err.name()),
                        err.exit_code(),
                        escape_json(err.fix_hint()),
                        escape_json(err.field()),
                        escape_json(err.detail()),
                    )
                } else {
                    format!("{err}\n")
                };
                (i32::from(err.exit_code()), out, String::new())
            }
            Err(msg) => (
                8,
                String::new(),
                format!("GATE-ENV-DC-01 negative runner error: {msg}\n"),
            ),
        };
    }

    match check_envelopes(repo_root) {
        Ok(report) => {
            let out = if json_mode {
                format!("{}\n", report.to_json())
            } else {
                format!(
                    "ok: check-envelopes (verbs={}, freeze_vectors={}, n_minus_1={}, r3_m22_pages={}, fuzz_cases={}, receipt={})\n",
                    report.active_m0_verbs_checked,
                    report.freeze_vectors_checked,
                    report.n_minus_1_verified,
                    report.r3_m22_32kib_pages,
                    report.fuzz_cases,
                    report.receipt_digest
                )
            };
            (0, out, String::new())
        }
        Err(err) => {
            let out = if json_mode {
                format!("{}\n", err.to_json())
            } else {
                String::new()
            };
            (i32::from(err.exit_code()), out, format!("{err}\n"))
        }
    }
}

fn escape_json(s: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::refusal::CommandTemplate;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives directly under workspace root")
            .to_path_buf()
    }

    #[test]
    fn check_envelopes_live_repo_and_all_nine_negative_cases() {
        let root = repo_root();
        let report = check_envelopes(&root)
            .unwrap_or_else(|e| panic!("live repo check-envelopes failed: {e}"));
        assert!(report.active_m0_verbs_checked >= 11);
        assert_eq!(report.freeze_vectors_checked, 7);
        assert!(report.n_minus_1_verified);
        assert!(report.formats_toml_verified);
        assert_eq!(report.exit_precedence_pairs_verified, 81);
        assert!(report.r3_m22_interrupted_resumed);
        assert!(report.r3_m22_mixed_unknown_exit_9);
        assert!(report.r3_m22_32kib_pages >= 4);
        assert_eq!(report.r3_m22_recovered_holds, 96);
        assert_eq!(report.r3_m22_recovered_deadlines, 120);
        assert_eq!(report.fuzz_cap_breaches, 0);
        assert_eq!(report.fuzz_untrusted_escapes, 0);

        let sb = root.join("target/test-tmp");
        let _ = fs::create_dir_all(&sb);
        for &case in NEGATIVE_ENVELOPE_CASES {
            let (exp_code, exp_exit) = expected_negative_code_and_exit(case).expect("case");
            let err = run_negative_envelope_case(&root, &sb, case)
                .unwrap_or_else(|msg| panic!("negative case '{case}' failed: {msg}"));
            assert_eq!(err.code(), exp_code, "case {case}");
            assert_eq!(err.exit_code(), exp_exit, "case {case}");
        }

        // Verify CommandTemplate import and structure cleanly.
        let sample_cmd = CommandTemplate {
            program: "fdcare".to_owned(),
            verb: "why".to_owned(),
            argv: vec!["340".to_owned()],
        };
        assert_eq!(sample_cmd.verb, "why");
    }
}
