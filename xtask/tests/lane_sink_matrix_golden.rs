//! `golden:lane-sink-matrix` integration test suite (BD-035, App. H.9, §32.6–§32.9; GATE-DATA-01 Arm A).
//!
//! Verifies:
//! - `registries/lane_sink_matrix.toml` contains all `7 × 8 × 2 × 2 = 224` explicitly labelled cells
//!   with zero missing/duplicate keys and matches `xtask/tests/goldens/lane_sink_matrix.golden.toml`.
//! - Deleting any row or flipping any verdict changes the canonical BLAKE3 digest and fails the golden.
//! - Every named refusal code (`253, 254, 255, 256, 257, 258, 259, 260, 265` plus `212, 213`)
//!   triggers directly from the matrix with exact exit code `7` and verbatim `fix_hint` from
//!   `registries/refusals.toml`.
//! - Every `plan_gap = true` cell defaults to `forbidden` and is written to
//!   `target/test-logs/lane-sink-matrix.jsonl` for the data lead, with zero personal data.
//! - `registries/lane_sink_matrix.toml` is protected by `.github/CODEOWNERS` and unchanged by any
//!   `xtask` / `fdcare` verb.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{
    CellVerdict, DataEncoding, DataPath, LANE_SINK_CELL_COUNT, LaneClass, LaneSinkDecision,
    LaneSinkKey, SinkKind, canonical_digest, parse_toml,
};
use xtask::registries::{
    check_registries, check_registry_owners, compile_active_registries, is_protected_registry,
    looks_like_pii_text, stamp_meta_digest, verify_lane_sink_matrix_golden,
};
use xtask::workspace::close_reason_lint;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits directly under repo root")
        .to_path_buf()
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

struct GoldenSandbox {
    root: PathBuf,
}

impl GoldenSandbox {
    fn clone_from(repo: &Path, label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let base = std::env::var_os("BIG_SCRATCH")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = base.join(format!(
            "fdcare-lsm-golden-{}-{seq}-{label}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("registries")).expect("mkdir registries");
        for entry in fs::read_dir(repo.join("registries"))
            .expect("read_dir registries")
            .flatten()
        {
            let p = entry.path();
            if p.is_file() {
                fs::copy(&p, root.join("registries").join(entry.file_name()))
                    .expect("copy registry");
            }
        }
        fs::create_dir_all(root.join(".github")).expect("mkdir .github");
        fs::copy(
            repo.join(".github/CODEOWNERS"),
            root.join(".github/CODEOWNERS"),
        )
        .expect("copy CODEOWNERS");
        fs::create_dir_all(root.join("xtask/tests/goldens")).expect("mkdir goldens");
        fs::copy(
            repo.join("xtask/tests/goldens/lane_sink_matrix.golden.toml"),
            root.join("xtask/tests/goldens/lane_sink_matrix.golden.toml"),
        )
        .expect("copy golden");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for GoldenSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn replace_block(raw: &str, needle: &str, replacement: &str) -> String {
    let start = raw
        .find(needle)
        .unwrap_or_else(|| panic!("block '{needle}' not found"));
    let tail = &raw[start + needle.len()..];
    let end_rel = tail
        .find("\n\n")
        .map(|i| start + needle.len() + i)
        .unwrap_or(raw.len());
    let mut out = String::with_capacity(raw.len() + replacement.len());
    out.push_str(&raw[..start]);
    out.push_str(replacement);
    out.push_str(&raw[end_rel..]);
    out
}

/// Named refusal codes required by BD-035 plus PII §11 codes (`212, 213`).
struct RefusalCase {
    code: u16,
    name: &'static str,
    expected_exit: u8,
    expected_fix: &'static str,
    class: LaneClass,
    sink: SinkKind,
    encoding: DataEncoding,
    path: DataPath,
}

const REQUIRED_REFUSAL_CASES: &[RefusalCase] = &[
    RefusalCase {
        code: 212,
        name: "PiiInSharedFixture",
        expected_exit: 7,
        expected_fix: "replace the value with a synthetic id; personal data never enter a fixture",
        class: LaneClass::Pii,
        sink: SinkKind::Fixture,
        encoding: DataEncoding::Raw,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 213,
        name: "PiiToFa",
        expected_exit: 7,
        expected_fix: "the manifest carries institutions and digests only; personal data stay in the vault",
        class: LaneClass::Pii,
        sink: SinkKind::FaOutbox,
        encoding: DataEncoding::Derived,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 253,
        name: "OdblCrossLayerTaint",
        expected_exit: 7,
        expected_fix: "`fdcare data snapshot --lane odbl --source <id>`",
        class: LaneClass::LOdbl,
        sink: SinkKind::Fixture,
        encoding: DataEncoding::Raw,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 254,
        name: "OdblJoinKeyViolation",
        expected_exit: 7,
        expected_fix: "Remap via opaque `SiteId`/`OriginId`",
        class: LaneClass::LOdbl,
        sink: SinkKind::AgentContext,
        encoding: DataEncoding::Raw,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 255,
        name: "WonderSuppressionViolation",
        expected_exit: 7,
        expected_fix: "Emit `Suppressed { lo: 0, hi: 9 }`",
        class: LaneClass::LSup,
        sink: SinkKind::Fixture,
        encoding: DataEncoding::Raw,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 256,
        name: "InternalT2ExportBlocked",
        expected_exit: 7,
        expected_fix: "Export approved aggregate moments only",
        class: LaneClass::LInt,
        sink: SinkKind::AgentContext,
        encoding: DataEncoding::Raw,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 257,
        name: "ExcludedT3SourceBlocked",
        expected_exit: 7,
        expected_fix: "Drop T3 source; inspect `fdcare data gaps`",
        class: LaneClass::LBan,
        sink: SinkKind::Fixture,
        encoding: DataEncoding::Raw,
        path: DataPath::Ingest,
    },
    RefusalCase {
        code: 258,
        name: "PiiDetectedAtIngest",
        expected_exit: 7,
        expected_fix: "Run `G-PII-INGEST` pre-persistence strip",
        class: LaneClass::Pii,
        sink: SinkKind::AgentContext,
        encoding: DataEncoding::Raw,
        path: DataPath::Ingest,
    },
    RefusalCase {
        code: 259,
        name: "DistributionRiderBlocked",
        expected_exit: 7,
        expected_fix: "Keep internal (ODR-07: internal through M4)",
        class: LaneClass::RiderBound,
        sink: SinkKind::PublicRelease,
        encoding: DataEncoding::Derived,
        path: DataPath::Read,
    },
    RefusalCase {
        code: 260,
        name: "UnlicensedSourceQuarantined",
        expected_exit: 7,
        expected_fix: "Confirm or re-read terms",
        class: LaneClass::LCore,
        sink: SinkKind::Fixture,
        encoding: DataEncoding::Raw,
        path: DataPath::Ingest,
    },
    RefusalCase {
        code: 265,
        name: "RightsLabelWeakened",
        expected_exit: 7,
        expected_fix: "`fdcare data rights show --artifact <digest>`",
        class: LaneClass::LSup,
        sink: SinkKind::FaOutbox,
        encoding: DataEncoding::Derived,
        path: DataPath::Read,
    },
];

#[test]
fn golden_lane_sink_matrix_matches_pinned_digest_and_emits_log() {
    let repo = repo_root();
    let log_rel = "target/test-logs/lane-sink-matrix.jsonl";
    let log_path = repo.join(log_rel);

    let owners = check_registry_owners(&repo).unwrap_or_else(|e| {
        panic!("CODEOWNERS check failed (log: {log_rel}): {e:?}");
    });
    assert!(owners.protected_entries_verified > 0);

    let reg_report = check_registries(&repo).unwrap_or_else(|e| {
        panic!("check_registries failed (log: {log_rel}): {e:?}");
    });
    assert!(reg_report.digests.contains_key("lane_sink_matrix.toml"));

    let snapshot = verify_lane_sink_matrix_golden(&repo).unwrap_or_else(|e| {
        panic!("golden:lane-sink-matrix failed (log: {log_rel}): {e}");
    });
    assert_eq!(snapshot.histogram.total_cells, LANE_SINK_CELL_COUNT);
    assert_eq!(snapshot.histogram.by_class.len(), 7);
    assert_eq!(snapshot.histogram.by_sink.len(), 8);
    assert_eq!(snapshot.histogram.by_encoding.len(), 2);
    assert_eq!(snapshot.histogram.by_path.len(), 2);

    let compiled = compile_active_registries(&repo).expect("compile active registries");
    let matrix = &compiled.lane_sink_matrix;

    // Build active refusal lookup: code -> (name, family, exit, fix_hint).
    let fam_exit: BTreeMap<&str, u8> = compiled
        .refusal_families
        .iter()
        .map(|f| (f.id.as_str(), f.exit))
        .collect();
    let ref_lookup: BTreeMap<u16, (&str, &str, u8, &str)> = compiled
        .refusals
        .iter()
        .filter_map(|r| {
            fam_exit.get(r.family.as_str()).map(|&ex| {
                (
                    r.code,
                    (r.name.as_str(), r.family.as_str(), ex, r.fix_hint.as_str()),
                )
            })
        })
        .collect();

    let ts_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut lines: Vec<String> = Vec::new();
    let mut digest_input = String::new();

    // 1. Golden header & input source digests record.
    lines.push(format!(
        "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"golden:lane-sink-matrix\",\"record\":\"golden_verification\",\"canonical_digest\":\"{}\",\"positive_controls_digest\":\"{}\",\"plan_gaps_digest\":\"{}\",\"inputs\":{{\"lane_sink_matrix_toml\":\"{}\",\"refusals_toml\":\"{}\",\"refusal_families_toml\":\"{}\",\"codeowners\":\"{}\"}},\"total_cells\":{},\"allowed_cells\":{},\"forbidden_cells\":{},\"plan_gap_cells\":{},\"result\":\"pass\"}}",
        ts_unix,
        snapshot.canonical_digest,
        snapshot.positive_controls_digest,
        snapshot.plan_gaps_digest,
        snapshot.lane_sink_matrix_raw_digest,
        snapshot.refusals_raw_digest,
        snapshot.refusal_families_raw_digest,
        snapshot.codeowners_raw_digest,
        snapshot.histogram.total_cells,
        snapshot.histogram.allowed_cells,
        snapshot.histogram.forbidden_cells,
        snapshot.histogram.plan_gap_cells,
    ));
    digest_input.push_str(&format!(
        "golden|{}|{}|{}|{}\n",
        snapshot.canonical_digest,
        snapshot.histogram.total_cells,
        snapshot.histogram.allowed_cells,
        snapshot.histogram.plan_gap_cells
    ));

    // 2. Verify every positive-control fixture passes and log each decision.
    for pc in matrix.positive_controls() {
        let decision = matrix.evaluate(pc.key.class, pc.key.sink, pc.key.encoding, pc.key.path);
        assert_eq!(
            decision,
            LaneSinkDecision::Allowed {
                cell_id: pc.key.canonical_cell_id(),
                positive_control: pc.id.clone(),
            },
            "positive control '{}' must evaluate to Allowed (log: {log_rel})",
            pc.id
        );
        let payload_digest = Digest32::blake3(pc.synthetic_payload.as_bytes()).to_hex();
        lines.push(format!(
            "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"golden:lane-sink-matrix\",\"record\":\"positive_control\",\"cell_id\":\"{}\",\"positive_control\":\"{}\",\"class\":\"{}\",\"sink\":\"{}\",\"encoding\":\"{}\",\"path\":\"{}\",\"payload_digest\":\"{}\",\"verdict\":\"allowed\",\"result\":\"pass\"}}",
            ts_unix,
            escape_json(&pc.key.canonical_cell_id()),
            escape_json(&pc.id),
            pc.key.class.as_str(),
            pc.key.sink.as_str(),
            pc.key.encoding.as_str(),
            pc.key.path.as_str(),
            payload_digest,
        ));
        digest_input.push_str(&format!("pc|{}|{}\n", pc.id, payload_digest));
    }

    // 3. Trigger every named refusal code and record decision + exit + fix_hint.
    for case in REQUIRED_REFUSAL_CASES {
        let decision = matrix.evaluate(case.class, case.sink, case.encoding, case.path);
        let (cell_id, got_code) = match decision {
            LaneSinkDecision::Forbidden {
                cell_id,
                refusal_code,
                ..
            } => (cell_id, refusal_code),
            LaneSinkDecision::Allowed { cell_id, .. } => {
                panic!(
                    "cell '{cell_id}' unexpectedly allowed for refusal {} (log: {log_rel})",
                    case.code
                );
            }
        };
        assert_eq!(
            got_code, case.code,
            "expected refusal {} on {cell_id}, got {got_code} (log: {log_rel})",
            case.code
        );
        let &(name, family, exit, fix_hint) = ref_lookup.get(&got_code).unwrap_or_else(|| {
            panic!("refusal {got_code} missing from compiled refusals.toml (log: {log_rel})")
        });
        assert_eq!(name, case.name);
        assert_eq!(exit, case.expected_exit);
        assert_eq!(fix_hint, case.expected_fix);

        lines.push(format!(
            "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"golden:lane-sink-matrix\",\"record\":\"refusal_check\",\"cell_id\":\"{}\",\"class\":\"{}\",\"sink\":\"{}\",\"encoding\":\"{}\",\"path\":\"{}\",\"refusal_code\":{},\"refusal_name\":\"{}\",\"family\":\"{}\",\"exit_code\":{},\"fix_hint\":\"{}\",\"result\":\"pass\"}}",
            ts_unix,
            escape_json(&cell_id),
            case.class.as_str(),
            case.sink.as_str(),
            case.encoding.as_str(),
            case.path.as_str(),
            got_code,
            escape_json(name),
            escape_json(family),
            exit,
            escape_json(fix_hint),
        ));
        digest_input.push_str(&format!("ref|{got_code}|{exit}|{cell_id}\n"));
    }

    // 4. Record EVERY plan gap (where plan did not fix a cell's verdict; defaulted to forbidden)
    //    for the data lead in target/test-logs/lane-sink-matrix.jsonl.
    let gaps = matrix.gap_cells();
    assert!(
        !gaps.is_empty(),
        "expected explicit plan_gap cells logged for data lead (log: {log_rel})"
    );
    for cell in &gaps {
        assert_eq!(
            cell.verdict,
            CellVerdict::Forbidden,
            "gap cell '{}' must default to forbidden (log: {log_rel})",
            cell.id
        );
        let refusal_code = cell.refusal.expect("gap cell must have refusal");
        let gap_note = cell
            .gap_note
            .as_deref()
            .expect("gap cell must have gap_note");
        let anchors_json = cell
            .anchors
            .iter()
            .map(|a| format!("\"{}\"", escape_json(a)))
            .collect::<Vec<_>>()
            .join(",");
        lines.push(format!(
            "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"golden:lane-sink-matrix\",\"record\":\"plan_gap\",\"cell_id\":\"{}\",\"class\":\"{}\",\"sink\":\"{}\",\"encoding\":\"{}\",\"path\":\"{}\",\"verdict\":\"forbidden\",\"refusal_code\":{},\"gap_note\":\"{}\",\"anchors\":[{}]}}",
            ts_unix,
            escape_json(&cell.id),
            cell.key.class.as_str(),
            cell.key.sink.as_str(),
            cell.key.encoding.as_str(),
            cell.key.path.as_str(),
            refusal_code,
            escape_json(gap_note),
            anchors_json,
        ));
        digest_input.push_str(&format!("gap|{}|{refusal_code}\n", cell.id));
    }

    let log_digest = Digest32::blake3(digest_input.as_bytes()).to_hex();
    lines.push(format!(
        "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"golden:lane-sink-matrix\",\"record\":\"summary\",\"total_cells\":{},\"positive_controls_verified\":{},\"refusal_codes_verified\":{},\"plan_gaps_logged\":{},\"log_digest\":\"{}\",\"result\":\"pass\"}}",
        ts_unix,
        snapshot.histogram.total_cells,
        snapshot.histogram.positive_control_count,
        REQUIRED_REFUSAL_CASES.len(),
        gaps.len(),
        log_digest,
    ));

    // Verify zero personal data in the structured JSONL log.
    for (idx, line) in lines.iter().enumerate() {
        assert!(
            !looks_like_pii_text(line),
            "JSONL log line {idx} matched forbidden PII pattern (log: {log_rel})"
        );
    }

    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs");
    }
    fs::write(&log_path, lines.join("\n") + "\n")
        .expect("write target/test-logs/lane-sink-matrix.jsonl");
    assert!(log_path.is_file(), "log must exist at {log_rel}");
}

#[test]
fn golden_lane_sink_matrix_detects_row_deletion_and_verdict_flip() {
    let repo = repo_root();
    let baseline = verify_lane_sink_matrix_golden(&repo).expect("baseline golden must pass");

    // 1. Row deletion alters canonical digest and fails golden verification.
    let sb_del = GoldenSandbox::clone_from(&repo, "row-delete");
    let p_del = sb_del.path().join("registries/lane_sink_matrix.toml");
    let raw = fs::read_to_string(&p_del).expect("read");
    let deleted = replace_block(
        &raw,
        "[[cell]]\nid = \"cell-RiderBound-upstream_patch-derived-read\"",
        "",
    );
    let doc_del = parse_toml(&deleted).expect("parse deleted");
    let digest_del = canonical_digest(&doc_del).to_hex();
    assert_ne!(
        digest_del, baseline.canonical_digest,
        "deleting a row must alter the canonical digest"
    );
    fs::write(&p_del, stamp_meta_digest(&deleted, &digest_del)).expect("write deleted");
    let err_del = verify_lane_sink_matrix_golden(sb_del.path())
        .expect_err("row deletion must fail golden:lane-sink-matrix");
    assert!(
        err_del.contains("expected exactly 224") || err_del.contains("drift"),
        "unexpected error: {err_del}"
    );

    // 2. Verdict flip (L-CORE agent_context derived read: allowed -> forbidden with refusal 265)
    //    stays a structurally valid 224-cell matrix yet alters canonical digest and fails golden!
    let sb_flip = GoldenSandbox::clone_from(&repo, "verdict-flip");
    let p_flip = sb_flip.path().join("registries/lane_sink_matrix.toml");
    let flipped_cell = replace_block(
        &raw,
        "[[cell]]\nid = \"cell-L-CORE-agent_context-derived-read\"",
        "[[cell]]\nid = \"cell-L-CORE-agent_context-derived-read\"\nclass = \"L-CORE\"\nsink = \"agent_context\"\nencoding = \"derived\"\npath = \"read\"\nverdict = \"forbidden\"\nrefusal = 265\nplan_gap = false\nanchors = [\"§32.8\", \"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"",
    );
    let flipped = replace_block(
        &flipped_cell,
        "[[positive_control]]\nid = \"pc-L-CORE-agent_context-derived-read\"",
        "",
    );
    let doc_flip = parse_toml(&flipped).expect("parse flipped");
    let digest_flip = canonical_digest(&doc_flip).to_hex();
    assert_ne!(
        digest_flip, baseline.canonical_digest,
        "flipping a verdict must alter the canonical digest"
    );
    fs::write(&p_flip, stamp_meta_digest(&flipped, &digest_flip)).expect("write flipped");
    // Structurally valid under check_registries...
    check_registries(sb_flip.path()).expect("flipped matrix is structurally valid");
    // ...yet strictly caught by golden:lane-sink-matrix!
    let err_flip = verify_lane_sink_matrix_golden(sb_flip.path())
        .expect_err("verdict flip must fail golden:lane-sink-matrix");
    assert!(
        err_flip.contains("golden:lane-sink-matrix drift"),
        "expected golden drift error, got: {err_flip}"
    );
}

#[test]
fn every_named_refusal_code_triggers_with_exit_7_and_exact_fix_text() {
    let repo = repo_root();
    let compiled = compile_active_registries(&repo).expect("compile active registries");
    let matrix = &compiled.lane_sink_matrix;

    // Verify all 224 cells resolve explicitly and no L-BAN/RiderBound/PII/L-SUP-raw cell passes.
    for key in LaneSinkKey::all_keys() {
        let decision = matrix.evaluate(key.class, key.sink, key.encoding, key.path);
        if key.class.is_unconditionally_forbidden()
            || (key.class == LaneClass::LSup && key.encoding == DataEncoding::Raw)
            || (key.class == LaneClass::LInt && key.encoding == DataEncoding::Raw)
            || key.sink.is_external_distribution()
        {
            assert!(
                matches!(decision, LaneSinkDecision::Forbidden { .. }),
                "cell {key} must refuse"
            );
        }
    }

    let fam_exit: BTreeMap<&str, u8> = compiled
        .refusal_families
        .iter()
        .map(|f| (f.id.as_str(), f.exit))
        .collect();
    let refusals_by_code: BTreeMap<u16, &fdcare_core::registry::RefusalRow> =
        compiled.refusals.iter().map(|r| (r.code, r)).collect();

    // Explicitly check all 9 required BD-035 codes (253..=260, 265) + §11 PII codes (212, 213).
    let expected_required: &[u16] = &[253, 254, 255, 256, 257, 258, 259, 260, 265];
    for &req in expected_required {
        assert!(
            REQUIRED_REFUSAL_CASES.iter().any(|c| c.code == req),
            "missing test case for required refusal {req}"
        );
    }

    for case in REQUIRED_REFUSAL_CASES {
        let decision = matrix.evaluate(case.class, case.sink, case.encoding, case.path);
        match decision {
            LaneSinkDecision::Forbidden { refusal_code, .. } => {
                assert_eq!(refusal_code, case.code);
            }
            LaneSinkDecision::Allowed { cell_id, .. } => {
                panic!(
                    "refusal {} test cell '{cell_id}' unexpectedly allowed",
                    case.code
                );
            }
        }
        let row = refusals_by_code.get(&case.code).unwrap_or_else(|| {
            panic!("refusal {} absent from registries/refusals.toml", case.code)
        });
        let &exit = fam_exit
            .get(row.family.as_str())
            .unwrap_or_else(|| panic!("family '{}' absent for refusal {}", row.family, case.code));
        assert_eq!(row.name, case.name, "refusal {} name mismatch", case.code);
        assert_eq!(
            exit, case.expected_exit,
            "refusal {} exit mismatch",
            case.code
        );
        assert_eq!(
            row.fix_hint, case.expected_fix,
            "refusal {} fix_hint mismatch",
            case.code
        );
    }
}

#[test]
fn lane_sink_matrix_codeowners_and_cli_immutability() {
    let repo = repo_root();
    assert!(is_protected_registry("lane_sink_matrix.toml"));

    let matrix_path = repo.join("registries/lane_sink_matrix.toml");
    let before = fs::read(&matrix_path).expect("read lane_sink_matrix.toml before");

    assert_eq!(
        xtask::run_cli(&["check-registry-owners".to_owned()], &repo),
        0
    );
    assert_eq!(
        xtask::run_cli(&["registries".to_owned(), "check".to_owned()], &repo),
        0
    );
    assert_eq!(
        xtask::run_cli(
            &[
                "registries".to_owned(),
                "digest".to_owned(),
                "lane_sink_matrix.toml".to_owned(),
            ],
            &repo
        ),
        0
    );

    let after = fs::read(&matrix_path).expect("read lane_sink_matrix.toml after");
    assert_eq!(
        before, after,
        "xtask verbs must never mutate registries/lane_sink_matrix.toml"
    );

    close_reason_lint(
        "golden:lane-sink-matrix passed (224 cells); log: target/test-logs/lane-sink-matrix.jsonl",
    )
    .expect("close-reason lint must accept lane-sink-matrix test-log citation");
}
