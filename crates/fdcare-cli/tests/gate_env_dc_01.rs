//! Integration acceptance suite for `BD-054` / `GATE-ENV-DC-01` (`FMT-ENV-1`, `INV-ENV-1..4`,
//! `R3-M22`, `ADR-GUARD-06`, `ADR-LEDGER-03`, `fuzz:fmt-env-1`; plan §11.4–§11.5, §28.6–§28.7,
//! §28.13).
//!
//! Writes structured non-PII JSONL audit traces to `target/test-logs/gate-env-dc-01.jsonl` and
//! prints the exact log path on any failure.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use fdcare_claim::claim::{CalibrationFlag, Color};
use fdcare_claim::lift::epistemic::{EvidenceClass, KnowledgeState};
use fdcare_claim::measurand::IndetReason;
use fdcare_claim::noclaim::{NO_CLAIM_FLAG_KEYS, NoClaimFlags};
use fdcare_cli::envelope::{
    AnchorFreshness, AnchorHead, BATCH_EXIT_PRECEDENCE, BatchExecutor, BatchInputItem, BatchStream,
    DeadlineItem, DeadlineState, EffectState, Envelope, EnvelopeAnchor, EnvelopeBuilder,
    EnvelopeClaim, EnvelopeClaimProvenance, EnvelopeRequirementOutcome, EnvelopeStatus,
    EnvelopeTraceEvent, EnvelopeVersion, EnvelopeWorld, FMT_ENV_1_TOP_LEVEL_KEYS, HoldItem,
    HoldKind, MAX_ENVELOPE_BYTES, MAX_PROTECTED_ITEMS_PER_LIST, ProtectedPager, VerifyOptions,
    build_fmt_env_1_freeze_vectors, build_m0_seed_verb_envelopes, combine_stream_exit,
    exit_severity_rank, load_active_m0_verbs_from_toml, load_known_verb_names_from_toml,
    parse_json_bounded, run_fmt_env_1_decoder_fuzz, verb_golden_filename,
};
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::refusal::{Locator, RaiseContext, RefusalBasis, RefusalCatalog, RefusalCode};
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::time::DcInstant;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("fdcare-cli lives under crates/fdcare-cli")
        .to_path_buf()
}

fn log_path() -> PathBuf {
    repo_root().join("target/test-logs/gate-env-dc-01.jsonl")
}

fn append_trace_events(events: &[EnvelopeTraceEvent]) -> PathBuf {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        for ev in events {
            let _ = writeln!(file, "{}", ev.to_json());
        }
    }
    path
}

fn load_catalog_and_verbs(root: &Path) -> (RefusalCatalog, Vec<String>, BTreeSet<String>) {
    let refusals_raw =
        fs::read_to_string(root.join("registries/refusals.toml")).expect("read refusals.toml");
    let families_raw = fs::read_to_string(root.join("registries/refusal_families.toml"))
        .expect("read refusal_families.toml");
    let verbs_raw =
        fs::read_to_string(root.join("registries/verbs.toml")).expect("read verbs.toml");

    let catalog = RefusalCatalog::from_toml(
        &refusals_raw,
        &families_raw,
        &verbs_raw,
        fdcare_core::registry::Milestone::M0,
    )
    .expect("compile M0 RefusalCatalog");
    let active_rows = load_active_m0_verbs_from_toml(&verbs_raw).expect("load active M0 verbs");
    let active_names: Vec<String> = active_rows.into_iter().map(|r| r.name).collect();
    let known_names = load_known_verb_names_from_toml(&verbs_raw).expect("load known verb names");
    (catalog, active_names, known_names)
}

#[test]
fn gate_env_dc_01_all_active_m0_verbs_validate_and_match_goldens() {
    let root = repo_root();
    let lp = log_path();
    let (catalog, active_verbs, known_verbs) = load_catalog_and_verbs(&root);
    assert!(
        active_verbs.len() >= 11,
        "expected >= 11 active M0 seed verbs (log: {})",
        lp.display()
    );

    let generated = build_m0_seed_verb_envelopes(&catalog).expect("build M0 seed verb envelopes");
    let goldens_dir = root.join("crates/fdcare-cli/tests/goldens/envelopes");
    let mut trace = Vec::new();
    let opts = VerifyOptions {
        catalog: Some(&catalog),
        known_verbs: Some(&known_verbs),
        require_certificate: true,
        ..VerifyOptions::default()
    };

    let expected_flags_json = NoClaimFlags::ALL_FALSE.to_canonical_json();
    let mut checked = 0usize;

    for verb in &active_verbs {
        let filename = verb_golden_filename(verb);
        let path = goldens_dir.join(&filename);
        let disk_raw = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "missing golden '{}' for active M0 verb '{verb}': {e} (log: {})",
                path.display(),
                lp.display()
            )
        });
        let trimmed = disk_raw.trim();

        // Exact 21 INV-ENV-3 top-level keys in §11.4 order.
        let ast = parse_json_bounded(trimmed, MAX_ENVELOPE_BYTES).unwrap_or_else(|e| {
            panic!(
                "golden {filename} JSON parse failed: {e} (log: {})",
                lp.display()
            )
        });
        let root_obj = ast.as_object().expect("envelope object");
        assert_eq!(
            root_obj.keys(),
            FMT_ENV_1_TOP_LEVEL_KEYS.to_vec(),
            "INV-ENV-3 top-level key order drift on {filename} (log: {})",
            lp.display()
        );

        // Constant §S12 flags across all verbs.
        assert_eq!(
            root_obj.get("flags").expect("flags").to_canonical_json(),
            expected_flags_json,
            "flags drift on {filename} (log: {})",
            lp.display()
        );

        // Full FMT-ENV-1 verification (epistemic recomputation, certificate digest, G-NAKED,
        // G-ENV-1, refusal recovery parity, CommandTemplate parse against verbs.toml).
        let decoded = Envelope::decode_and_verify_with_trace(trimmed, &opts, &mut trace)
            .unwrap_or_else(|e| {
                append_trace_events(&trace);
                panic!(
                    "FMT-ENV-1 verification failed on {filename}: {e} (log: {})",
                    lp.display()
                )
            });
        assert_eq!(
            decoded.verb(),
            verb.as_str(),
            "golden {filename} verb mismatch (log: {})",
            lp.display()
        );
        assert_eq!(
            decoded.to_canonical_json(),
            trimmed,
            "golden {filename} not canonical (log: {})",
            lp.display()
        );

        // Match deterministic builder output byte-for-byte if seed verb is present.
        if let Some(expected_env) = generated.get(verb) {
            assert_eq!(
                trimmed,
                expected_env.to_canonical_json(),
                "golden {filename} drifted from deterministic builder (log: {})",
                lp.display()
            );
        }

        checked += 1;
    }

    append_trace_events(&trace);
    assert_eq!(
        checked,
        active_verbs.len(),
        "must verify 100% of active M0 verbs (log: {})",
        lp.display()
    );
}

#[test]
fn gate_env_dc_01_freeze_vectors_and_n_minus_1_reader_match_formats_registry() {
    let root = repo_root();
    let lp = log_path();
    let (catalog, _, known_verbs) = load_catalog_and_verbs(&root);
    let expected_vectors =
        build_fmt_env_1_freeze_vectors(&catalog).expect("build FMT-ENV-1 freeze vectors");
    let goldens_dir = root.join("crates/fdcare-cli/tests/goldens/envelopes");

    let opts = VerifyOptions {
        catalog: Some(&catalog),
        known_verbs: Some(&known_verbs),
        require_certificate: true,
        ..VerifyOptions::default()
    };
    let mut trace = Vec::new();

    for (filename, expected_json) in &expected_vectors {
        let path = goldens_dir.join(filename);
        let disk_raw = fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "missing freeze vector '{}': {e} (log: {})",
                path.display(),
                lp.display()
            )
        });
        let trimmed = disk_raw.trim();
        assert_eq!(
            trimmed,
            expected_json.as_str(),
            "freeze vector {filename} drifted (log: {})",
            lp.display()
        );

        let decoded = Envelope::decode_and_verify_with_trace(trimmed, &opts, &mut trace)
            .unwrap_or_else(|e| {
                append_trace_events(&trace);
                panic!(
                    "freeze vector {filename} failed verify: {e} (log: {})",
                    lp.display()
                )
            });

        if filename.contains("legacy_v0_9") {
            assert_eq!(decoded.source_version(), EnvelopeVersion::V0_9);
            assert_eq!(decoded.v(), "1.0");
        } else {
            assert_eq!(decoded.source_version(), EnvelopeVersion::V1_0);
            assert_eq!(decoded.to_canonical_json(), trimmed);
        }
    }

    // Verify registries/formats.toml registers FMT-ENV-1 + fuzz:fmt-env-1 + exact golden digests!
    let formats_raw = fs::read_to_string(root.join("registries/formats.toml"))
        .expect("read registries/formats.toml");
    let doc = parse_toml(&formats_raw).expect("parse registries/formats.toml");
    let formats = doc
        .get("format")
        .and_then(TomlValue::as_array)
        .expect("[[format]] rows");
    let fmt_env = formats
        .iter()
        .filter_map(TomlValue::as_table)
        .find(|t| t.get("id").and_then(TomlValue::as_str) == Some("FMT-ENV-1"))
        .unwrap_or_else(|| {
            panic!(
                "registries/formats.toml missing FMT-ENV-1 row (log: {})",
                lp.display()
            )
        });
    assert_eq!(
        fmt_env.get("fuzz_target").and_then(TomlValue::as_str),
        Some("fuzz:fmt-env-1")
    );
    assert_eq!(
        fmt_env.get("version").and_then(TomlValue::as_str),
        Some("1.0")
    );
    assert_eq!(
        fmt_env.get("n_minus_1_version").and_then(TomlValue::as_str),
        Some("0.9")
    );

    let recorded = fmt_env
        .get("golden_digests")
        .and_then(TomlValue::as_array)
        .expect("golden_digests array");
    assert!(
        recorded.len() >= 18,
        "expected >= 18 FMT-ENV-1 goldens (11 verbs + 7 freeze vectors), got {}",
        recorded.len()
    );
    for entry in recorded {
        let pair = entry.as_str().expect("golden_digests string");
        let (name, hex) = pair
            .split_once(':')
            .expect("golden_digests format <file>:<hex64>");
        let bytes = fs::read(goldens_dir.join(name))
            .unwrap_or_else(|e| panic!("missing golden {name} listed in formats.toml: {e}"));
        let computed = Digest32::blake3(&bytes).to_hex();
        assert_eq!(
            hex,
            computed,
            "registries/formats.toml digest mismatch for {name} (log: {})",
            lp.display()
        );
    }

    append_trace_events(&trace);
}

#[test]
fn gate_env_dc_01_planted_negatives_all_refused() {
    let root = repo_root();
    let lp = log_path();
    let (catalog, _, known_verbs) = load_catalog_and_verbs(&root);
    let opts = VerifyOptions {
        catalog: Some(&catalog),
        known_verbs: Some(&known_verbs),
        ..VerifyOptions::default()
    };

    let seed = build_m0_seed_verb_envelopes(&catalog).expect("seed");
    let doctor_wire = seed.get("doctor").expect("doctor").to_canonical_json();
    let world_open_wire = seed
        .get("world open")
        .expect("world open")
        .to_canonical_json();

    // 1. Tampered envelope body -> 235 DigestMismatch (exit 8).
    let tampered = doctor_wire.replacen("\"verb\":\"doctor\"", "\"verb\":\"why\"", 1);
    let e_tamper = Envelope::decode_and_verify(&tampered, &opts)
        .expect_err("tampered envelope must refuse 235");
    assert_eq!(e_tamper.code(), 235, "log: {}", lp.display());
    assert_eq!(e_tamper.exit_code(), 8);

    // 2. Epistemic summary disagrees with body (even when certificate is null) -> 238 ForgedComputedField (exit 8).
    let unsealed = EnvelopeBuilder::new("doctor", EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld::new(WorldKind::Sim, "W-SIM-NEG", None).expect("sim"))
        .anchor(EnvelopeAnchor::empty(
            AnchorFreshness::Current,
            Some("2026-11-30T00:00:00Z"),
        ))
        .add_claim(EnvelopeClaim::new_requirement(
            "C-NEG-REQ-1",
            "requirement",
            "case:C-NEG",
            "2026-11-30T00:00:00Z",
            EvidenceClass::Assumed,
            Color::Black,
            KnowledgeState::Indeterminate,
            CalibrationFlag::Uncalibrated,
            EnvelopeRequirementOutcome::SimIndeterminate {
                reason: IndetReason::Missing,
            },
            EnvelopeClaimProvenance::synthetic(vec![], None, vec![]),
        ))
        .build()
        .expect("unsealed");
    let unsealed_wire = unsealed.to_canonical_json();
    let forged_epistemic = unsealed_wire
        .replacen("\"decision_grade\":false", "\"decision_grade\":true", 1)
        .replacen("\"indeterminate\":1", "\"indeterminate\":0", 1);
    let e_forged = Envelope::decode_and_verify(&forged_epistemic, &opts)
        .expect_err("epistemic-body disagreement must refuse 238");
    assert_eq!(e_forged.code(), 238, "log: {}", lp.display());
    assert_eq!(e_forged.exit_code(), 8);

    // 3. Non-false §S12 flag -> 237 EnvelopeFlagViolation (exit 8).
    for &flag in NO_CLAIM_FLAG_KEYS.iter() {
        let bad_flag =
            unsealed_wire.replacen(&format!("\"{flag}\":false"), &format!("\"{flag}\":true"), 1);
        let e = Envelope::decode_and_verify(&bad_flag, &opts)
            .expect_err("non-false flag must refuse 237");
        assert_eq!(e.code(), 237, "flag {flag}");
        assert_eq!(e.exit_code(), 8, "flag {flag}");
    }

    // 4. Bare domain number in `data` -> 494 NakedNumber (exit 7).
    let naked = unsealed_wire.replacen("\"data\":{", "\"data\":{\"custody\":{\"temp_f\":41.2},", 1);
    let e_naked = Envelope::decode_and_verify(&naked, &opts)
        .expect_err("bare number in data must refuse 494");
    assert_eq!(e_naked.code(), 494, "log: {}", lp.display());
    assert_eq!(e_naked.exit_code(), 7);

    // 5. Swapped INV-ENV-3 top-level keys (`"verb"` before `"v"`) -> 526 (exit 8).
    let swapped = unsealed_wire.replacen(
        "{\"v\":\"1.0\",\"verb\":\"doctor\",",
        "{\"verb\":\"doctor\",\"v\":\"1.0\",",
        1,
    );
    let e_swap = Envelope::decode_and_verify(&swapped, &opts)
        .expect_err("swapped top-level keys must fail INV-ENV-3");
    assert_eq!(e_swap.code(), 526);

    // 6. Refusal recovery class disagrees with registries/refusals.toml -> 526 (exit 8).
    let bad_recovery = world_open_wire.replacen(
        "\"recovery\":{\"class\":\"Terminal\"",
        "\"recovery\":{\"class\":\"ReviseRequest\"",
        1,
    );
    let e_rec = Envelope::decode_and_verify(&bad_recovery, &opts)
        .expect_err("recovery class mismatch must fail");
    assert_eq!(e_rec.code(), 526);

    // 7. Unparseable shell string / unknown verb in fix_cmd -> 526 (exit 8).
    let shell_fix = world_open_wire.replacen(
        "\"fix_cmd\":{\"verb\":\"world list\",\"argv\":[]}",
        "\"fix_cmd\":\"fdcare world list | grep sim\"",
        1,
    );
    let e_shell =
        Envelope::decode_and_verify(&shell_fix, &opts).expect_err("shell string fix_cmd must fail");
    assert_eq!(e_shell.code(), 526);

    let unknown_verb_fix = world_open_wire.replacen(
        "\"fix_cmd\":{\"verb\":\"world list\",\"argv\":[]}",
        "\"fix_cmd\":{\"verb\":\"mint human act\",\"argv\":[]}",
        1,
    );
    let e_unk_verb = Envelope::decode_and_verify(&unknown_verb_fix, &opts)
        .expect_err("unknown verb in fix_cmd must fail");
    assert_eq!(e_unk_verb.code(), 526);

    // 8. Real deployment lane rejected -> 325 (exit 7).
    let real_err = EnvelopeWorld::new(WorldKind::Real, "W-REAL-01", None)
        .expect_err("Real lane must refuse 325");
    assert_eq!(real_err.code(), 325);
    assert_eq!(real_err.exit_code(), 7);
}

#[test]
fn gate_env_dc_01_r3_m22_streams_exit_precedence_and_32kib_protected_continuation() {
    let root = repo_root();
    let lp = log_path();
    let (catalog, _, known_verbs) = load_catalog_and_verbs(&root);
    let sim = EnvelopeWorld::new(WorldKind::Sim, "W-SIM-R3M22", None).expect("sim");
    let anchor = EnvelopeAnchor {
        heads: vec![AnchorHead {
            cell: "CELL-EFFECT".to_owned(),
            seq: 42,
            digest: Digest32::blake3(b"r3m22-anchor").to_hex(),
        }],
        as_of: Some("2026-11-30T00:00:00Z".to_owned()),
        freshness: AnchorFreshness::Current,
    };

    // A. Exhaustive 9x9 BatchStream shell exit precedence: 9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0.
    for (i, &a) in BATCH_EXIT_PRECEDENCE.iter().enumerate() {
        for (j, &b) in BATCH_EXIT_PRECEDENCE.iter().enumerate() {
            let expected = if i <= j { a } else { b };
            assert_eq!(
                combine_stream_exit(a, b).expect("valid"),
                expected,
                "precedence({a},{b}) (log: {})",
                lp.display()
            );
        }
    }
    assert!(exit_severity_rank(1).is_err());

    // B. Interrupted batch + idempotent resume without double admission + mixed Unknown & hard refusal -> exit 9.
    let ref_325 = catalog
        .raise(
            RefusalCode::new(325).expect("325"),
            RaiseContext::new(
                "real lane closed",
                Locator::resource("world", "real-01"),
                RefusalBasis::EthicalPolicy,
            ),
        )
        .expect("325");
    let inputs = vec![
        BatchInputItem {
            seq: 1,
            occurrence: "OCC-R3-001".to_owned(),
            builder: EnvelopeBuilder::new("world open", EnvelopeStatus::Ok, 0)
                .world(sim.clone())
                .anchor(anchor.clone())
                .seal(DeterminismClass::Exact),
        },
        BatchInputItem {
            seq: 2,
            occurrence: "OCC-R3-002".to_owned(),
            builder: EnvelopeBuilder::new("world open", EnvelopeStatus::Refused, 7)
                .world(sim.clone())
                .anchor(anchor.clone())
                .core_refusal(&ref_325)
                .seal(DeterminismClass::Exact),
        },
        BatchInputItem {
            seq: 3,
            occurrence: "OCC-R3-003".to_owned(),
            builder: EnvelopeBuilder::new("world open", EnvelopeStatus::Unknown, 9)
                .world(sim.clone())
                .anchor(anchor.clone())
                .effect_state(EffectState::Unknown)
                .seal(DeterminismClass::Exact),
        },
    ];

    let mut exec = BatchExecutor::new("STR-R3M22-E2E");
    let interrupted = exec.run(&inputs, None, Some(1)).expect("interrupted");
    assert!(!interrupted.is_complete());
    assert_eq!(interrupted.last_durable_seq(), Some(1));
    let eff = interrupted.effective_summary().expect("eff");
    assert!(!eff.complete);
    assert_eq!(eff.resume_after, Some(1));
    assert_ne!(eff.exit, 0);

    let resumed = exec.run(&inputs, Some(1), None).expect("resumed");
    assert!(resumed.is_complete());
    assert_eq!(exec.total_admitted(), 3);
    for occ in ["OCC-R3-001", "OCC-R3-002", "OCC-R3-003"] {
        assert_eq!(exec.admission_count(occ), 1);
    }

    let full = exec.run(&inputs, None, None).expect("full");
    let ndjson = full
        .to_ndjson(
            "world open",
            Some(sim.clone()),
            anchor.clone(),
            Some(DeterminismClass::Exact),
        )
        .expect("ndjson");
    let opts = VerifyOptions {
        catalog: Some(&catalog),
        known_verbs: Some(&known_verbs),
        require_certificate: true,
        ..VerifyOptions::default()
    };
    let decoded_stream = BatchStream::decode_ndjson(&ndjson, &opts).expect("decode stream");
    let sum = decoded_stream.summary.expect("summary");
    assert!(sum.complete);
    assert_eq!(sum.by_status.ok, 1);
    assert_eq!(sum.by_status.refused, 1);
    assert_eq!(sum.by_status.unknown, 1);
    assert_eq!(sum.max_refusal_exit, Some(7));
    assert_eq!(sum.unknown_outcomes, 1);
    assert_eq!(sum.exit, 9);

    // C. > 32 KiB holds & deadlines yields valid <= 32,768 B envelopes & fetches every omitted item.
    let mut holds = Vec::new();
    for i in 0..96usize {
        holds.push(HoldItem {
            kind: match i % 3 {
                0 => HoldKind::CustodyUnknown,
                1 => HoldKind::Objection,
                _ => HoldKind::PermitMissing,
            },
            id: format!("IL-CAP-{i:04}"),
            predicate: format!("interlock_predicate_case_{i:04}_protected_payload"),
            clears_on: "ObjectionResolved".to_owned(),
        });
    }
    let mut deadlines = Vec::new();
    for i in 0..120usize {
        deadlines.push(DeadlineItem {
            subject: format!("C-CAP-{i:04}"),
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
    let mut page_count = 0usize;
    loop {
        page_count += 1;
        let env = pager.fetch_page(cursor.as_deref()).expect("fetch page");
        let wire = env.to_canonical_json();
        assert!(wire.len() <= MAX_ENVELOPE_BYTES);
        let dec = Envelope::decode_and_verify(&wire, &opts).expect("verify page");
        assert!(dec.holds().len() <= MAX_PROTECTED_ITEMS_PER_LIST);
        assert!(dec.deadlines().len() <= MAX_PROTECTED_ITEMS_PER_LIST);
        assert!(dec.refusal().is_some());
        assert_eq!(dec.effect_state(), Some(EffectState::Prepared));
        seen_holds.extend(dec.holds().iter().cloned());
        seen_deadlines.extend(dec.deadlines().iter().cloned());
        if let Some(prot) = dec.page().and_then(|p| p.protected.as_ref()) {
            assert_eq!(dec.next_actions()[0].command, prot.continuation);
            assert!(
                dec.epistemic()
                    .non_decision_reasons
                    .contains(&"protected_items_omitted".to_owned())
            );
            cursor = ProtectedPager::extract_next_cursor(&dec).map(str::to_owned);
        } else {
            break;
        }
    }
    assert!(page_count >= 4);
    let mut exp_holds = holds;
    exp_holds.sort_by(HoldItem::urgency_cmp);
    let mut exp_deadlines = deadlines;
    exp_deadlines.sort_by(DeadlineItem::urgency_cmp);
    assert_eq!(seen_holds, exp_holds);
    assert_eq!(seen_deadlines, exp_deadlines);
}

#[test]
fn fuzz_fmt_env_1_property_untrusted_fence_and_bounded_decoder() {
    let report = run_fmt_env_1_decoder_fuzz(2_500, 0x0054_2026_0054);
    assert!(
        report.passed(),
        "fuzz:fmt-env-1 failed: {report:?} (log: {})",
        log_path().display()
    );
    assert!(report.valid_roundtrips >= 1_000);
    assert!(report.rejected_malformed >= 1_000);
}

/// Print every seeded envelope whose golden is missing or different, for remote builds. Nothing is
/// written.
#[test]
#[ignore = "opt-in native export of changed GATE-ENV-DC-01 golden candidates"]
fn export_seed_envelope_candidates() {
    let root = repo_root();
    let (catalog, active_verbs, _) = load_catalog_and_verbs(&root);
    let dir = root.join("crates/fdcare-cli/tests/goldens/envelopes");
    for (verb, envelope) in build_m0_seed_verb_envelopes(&catalog).expect("seed") {
        let name = verb_golden_filename(&verb);
        let want = envelope.to_canonical_json();
        let filed = fs::read_to_string(dir.join(&name)).unwrap_or_default();
        if active_verbs.contains(&verb) && filed.trim() != want {
            println!("ENVELOPE_GOLDEN_BEGIN {name}\n{want}\nENVELOPE_GOLDEN_END {name}");
        }
    }
}
