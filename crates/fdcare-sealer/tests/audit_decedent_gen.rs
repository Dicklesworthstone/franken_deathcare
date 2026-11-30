//! Integration audit suite for `BD-052` (`audit:decedent-gen`, plan §26.6–§26.7, `OPEN-GYM-9`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero `serde`, zero `asupersync`.
//! Runs `audit:decedent-gen` over `N = 1,000` seeds (`4,000` synthetic decedents) via lifted
//! `L-03` Philox4x32-10 and `L-01` BLAKE3, verifies `0` emitted name, date, T3, relationship,
//! unallowlisted, free-text, or sealed-key fields, verifies byte-identical replay for identical
//! seeds, verifies zero id collisions across seeds, verifies planted negative mutations fail
//! with exact catalogue refusal codes (`215`, `257`, `472`, `618`), and writes structured
//! non-PII JSONL trace records to `target/test-logs/decedent-gen.jsonl`.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use fdcare_core::count::CountCell;
use fdcare_core::ids::{AnchorRef, Digest32, OriginId, SiteId};
use fdcare_sealer::decedent_gen::{
    ALLOWLISTED_FIELD_SPECS, AllowedFieldKind, AuditDecedentGenParams, DecedentGenConfig,
    DecedentGenRefusal, DecedentGenTraceEvent, DecedentGenTraceSink, FieldValue,
    NoopDecedentTraceSink, SyntheticDecedentGenerator, SyntheticDecedentRecord, audit_record,
    derive_seed_bytes, run_audit_decedent_gen,
};

fn decedent_gen_log_path() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(&manifest_dir);
    workspace_root
        .join("target")
        .join("test-logs")
        .join("decedent-gen.jsonl")
}

struct JsonlFileSink {
    file: File,
    line_count: usize,
}

impl JsonlFileSink {
    fn create(path: &PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create target/test-logs directory");
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            .expect("open target/test-logs/decedent-gen.jsonl");
        Self {
            file,
            line_count: 0,
        }
    }
}

impl DecedentGenTraceSink for JsonlFileSink {
    fn emit(&mut self, event: DecedentGenTraceEvent) {
        let line = event.to_jsonl();
        writeln!(self.file, "{line}").expect("write JSONL event");
        self.file.flush().expect("flush JSONL event");
        self.line_count += 1;
    }
}

#[test]
fn audit_decedent_gen_over_1000_seeds_zero_pii_and_byte_identical() {
    let log_path = decedent_gen_log_path();
    let mut sink = JsonlFileSink::create(&log_path);
    let params = AuditDecedentGenParams::default_m0();

    let report = run_audit_decedent_gen(&params, &mut sink).unwrap_or_else(|e| {
        panic!(
            "audit:decedent-gen returned unexpected error: {e} (log: {})",
            log_path.display()
        )
    });

    assert!(
        report.passed(),
        "audit:decedent-gen failed report={report:?} (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.seeds_audited,
        1_000,
        "expected N >= 1,000 seeds audited (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.records_audited,
        4_000,
        "expected 4,000 synthetic decedent records audited (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.name_fields_emitted,
        0,
        "expected 0 name fields (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.date_fields_emitted,
        0,
        "expected 0 date fields (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.t3_fields_emitted,
        0,
        "expected 0 T3 fields (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.relationship_fields_emitted,
        0,
        "expected 0 relationship fields (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.unallowlisted_fields_emitted,
        0,
        "expected 0 unallowlisted fields (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.free_text_fields_emitted,
        0,
        "expected 0 free-text fields (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.sealed_key_leaks,
        0,
        "expected 0 sealed WorldDecedentKey leaks (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.id_collisions,
        0,
        "expected 0 id collisions across 1,000 seeds (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.byte_identical_replays_passed,
        1_000,
        "expected 1,000/1,000 byte-identical replays (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.planted_negatives_killed,
        report.planted_negatives_total,
        "expected all planted negatives killed (log: {})",
        log_path.display()
    );
    assert_eq!(
        report.planted_negatives_total,
        9,
        "expected 9 planted negatives in sweep (log: {})",
        log_path.display()
    );

    // Second independent run over identical inputs MUST reproduce the exact same report and digests.
    let mut quiet = NoopDecedentTraceSink;
    let report_replay = run_audit_decedent_gen(&params, &mut quiet).unwrap_or_else(|e| {
        panic!(
            "replay audit:decedent-gen failed: {e} (log: {})",
            log_path.display()
        )
    });
    assert_eq!(
        report,
        report_replay,
        "second audit run over identical seeds must yield identical report & corpus digest (log: {})",
        log_path.display()
    );

    // Verify structured non-PII JSONL log file exists, parses line-by-line, records inputs and
    // source digests, and contains zero leaked personal data strings from planted negatives.
    assert!(
        sink.line_count >= 15,
        "expected >= 15 JSONL trace events, got {} (log: {})",
        sink.line_count,
        log_path.display()
    );
    let log_text = fs::read_to_string(&log_path)
        .unwrap_or_else(|e| panic!("failed to read audit log {}: {e}", log_path.display()));
    let lines: Vec<&str> = log_text.lines().collect();
    assert_eq!(
        lines.len(),
        sink.line_count,
        "JSONL line count mismatch (log: {})",
        log_path.display()
    );
    for (idx, line) in lines.iter().enumerate() {
        assert!(
            line.starts_with('{') && line.ends_with('}'),
            "line {idx} is not a JSON object (log: {})",
            log_path.display()
        );
    }

    assert!(
        log_text.contains("\"event\":\"audit_decedent_gen_start\""),
        "missing start event (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains("\"event\":\"audit_seed_checkpoint\""),
        "missing seed checkpoint event (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains("\"event\":\"audit_planted_negative_killed\""),
        "missing planted negative killed event (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains("\"event\":\"audit_decedent_gen_complete\""),
        "missing complete event (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains(&report.inputs_digest.to_hex()),
        "log missing inputs_digest (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains(&report.corpus_output_digest.to_hex()),
        "log missing corpus_output_digest (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains(&report.source_digests.decedent_gen_rs_blake3.to_hex()),
        "log missing decedent_gen.rs source digest (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains(&report.source_digests.l01_hash_rs_blake3.to_hex()),
        "log missing L-01 hash.rs source digest (log: {})",
        log_path.display()
    );
    assert!(
        log_text.contains(&report.source_digests.l03_philox_rs_blake3.to_hex()),
        "log missing L-03 philox.rs source digest (log: {})",
        log_path.display()
    );

    for forbidden_leak in [
        "Jane Synthetic Doe",
        "Public",
        "1945",
        "2026-10-15",
        "t3:obituary-scrape",
        "non-id free text",
    ] {
        assert!(
            !log_text.contains(forbidden_leak),
            "forbidden planted value '{forbidden_leak}' leaked into JSONL log (log: {})",
            log_path.display()
        );
    }

    eprintln!(
        "AUDIT-DECEDENT-GEN_DIGESTS inputs_digest={} corpus_output_digest={} decedent_gen_rs_blake3={} l01_hash_rs_blake3={} l03_philox_rs_blake3={} seeds={} records={} planted_killed={}/{}",
        report.inputs_digest.to_hex(),
        report.corpus_output_digest.to_hex(),
        report.source_digests.decedent_gen_rs_blake3.to_hex(),
        report.source_digests.l01_hash_rs_blake3.to_hex(),
        report.source_digests.l03_philox_rs_blake3.to_hex(),
        report.seeds_audited,
        report.records_audited,
        report.planted_negatives_killed,
        report.planted_negatives_total
    );
}

#[test]
fn planted_negatives_refused_with_exact_catalogue_codes() {
    let log_path = decedent_gen_log_path();
    let cfg = DecedentGenConfig {
        world_seed: derive_seed_bytes(b"E2E-PLANT-WORLD-SEED\0", 77),
        tenant_salt: derive_seed_bytes(b"E2E-PLANT-TENANT-SALT\0", 77),
        world_secret: derive_seed_bytes(b"E2E-PLANT-WORLD-SECRET\0", 77),
        replicate: 1,
        world_anchor: AnchorRef::from_canonical_anchor_bytes(b"FDAN-PLANT-TEST-V1"),
        site_pool: vec![SiteId::mint(10), SiteId::mint(20)],
        origin_pool: vec![OriginId::mint(100), OriginId::mint(200)],
        max_units_per_decedent: 2,
    };
    let mut sink = NoopDecedentTraceSink;
    let generator = SyntheticDecedentGenerator::new(cfg).expect("generator");
    let rec = generator
        .generate_one(0, &mut sink)
        .expect("generate one")
        .into_agent_record();
    let clean = rec.to_auditable_record();

    assert!(
        audit_record(&clean).is_ok(),
        "clean record must pass audit (log: {})",
        log_path.display()
    );

    // Name-like / direct PII fields -> 215 (exit 7)
    for (field, value) in [
        (
            "decedent_name",
            FieldValue::FreeText("Alex Example".to_string()),
        ),
        (
            "full_name",
            FieldValue::FreeText("Jordan Sample".to_string()),
        ),
        ("given_name", FieldValue::FreeText("Taylor".to_string())),
        ("surname", FieldValue::FreeText("Nobody".to_string())),
        ("ssn", FieldValue::FreeText("000-00-0000".to_string())),
        ("sin", FieldValue::FreeText("000-000-000".to_string())),
        (
            "home_address",
            FieldValue::FreeText("123 Main St".to_string()),
        ),
    ] {
        let mut mutated = clean.clone();
        mutated.fields.insert(field.to_string(), value);
        let err = audit_record(&mutated).expect_err("name/PII field must be refused");
        assert_eq!(
            err.code(),
            215,
            "field '{field}' must refuse 215 (log: {})",
            log_path.display()
        );
        assert_eq!(err.exit_code(), 7);
        assert!(
            matches!(err, DecedentGenRefusal::NameOrPiiFieldForbidden { .. }),
            "field '{field}' got wrong variant {err:?}"
        );
    }

    // Calendar date / DOB / DOD fields -> 215 (exit 7)
    for (field, value) in [
        (
            "date_of_birth",
            FieldValue::CalendarDate {
                year: 1951,
                month: 2,
                day: 14,
            },
        ),
        ("dob", FieldValue::FreeText("1951-02-14".to_string())),
        (
            "date_of_death",
            FieldValue::CalendarDate {
                year: 2026,
                month: 9,
                day: 3,
            },
        ),
        (
            "opaque_slot_with_calendar_value",
            FieldValue::CalendarDate {
                year: 1960,
                month: 1,
                day: 1,
            },
        ),
    ] {
        let mut mutated = clean.clone();
        mutated.fields.insert(field.to_string(), value);
        let err = audit_record(&mutated).expect_err("date field must be refused");
        assert_eq!(err.code(), 215);
        assert_eq!(err.exit_code(), 7);
        assert!(matches!(err, DecedentGenRefusal::DateFieldForbidden { .. }));
    }

    // T3-sourced attributes -> 257 (exit 7)
    for (field, value) in [
        (
            "t3_findagrave_id",
            FieldValue::T3Sourced("findagrave:999".to_string()),
        ),
        (
            "obituary_url",
            FieldValue::FreeText("https://legacy.example/obit".to_string()),
        ),
        ("scraped_memorial_tag", FieldValue::OpaqueU64Id(42)),
    ] {
        let mut mutated = clean.clone();
        mutated.fields.insert(field.to_string(), value);
        let err = audit_record(&mutated).expect_err("T3 field must be refused");
        assert_eq!(err.code(), 257);
        assert_eq!(err.exit_code(), 7);
        assert!(matches!(
            err,
            DecedentGenRefusal::ExcludedT3FieldForbidden { .. }
        ));
    }

    // Relationship-to-interred attributes -> 472 (exit 7)
    for field in ["relationship_to_interred", "next_of_kin", "kinship_role"] {
        let mut mutated = clean.clone();
        mutated.fields.insert(
            field.to_string(),
            FieldValue::FreeText("sibling".to_string()),
        );
        let err = audit_record(&mutated).expect_err("relationship field must be refused");
        assert_eq!(err.code(), 472);
        assert_eq!(err.exit_code(), 7);
        assert!(matches!(
            err,
            DecedentGenRefusal::RelationshipToInterredForbidden { .. }
        ));
    }

    // Arbitrary non-allowlisted fields (including words containing "sin" like "single_flag")
    // MUST be classified cleanly as UnallowlistedField (215, exit 7).
    for (field, value) in [
        ("single_flag", FieldValue::OpaqueU64Id(1)),
        ("grief_stage", FieldValue::OpaqueU64Id(3)),
        ("custom_note", FieldValue::FreeText("hello".to_string())),
    ] {
        let mut mutated = clean.clone();
        mutated.fields.insert(field.to_string(), value);
        let err = audit_record(&mutated).expect_err("unallowlisted field must be refused");
        assert_eq!(err.code(), 215);
        assert_eq!(err.exit_code(), 7);
        assert!(
            matches!(err, DecedentGenRefusal::UnallowlistedField { .. }),
            "field '{field}' should be UnallowlistedField, got {err:?}"
        );
    }

    // Sealed WorldDecedentKey / seed secret leakage -> 618 (exit 7)
    for field in ["world_decedent_key", "world_seed", "sealer_secret"] {
        let mut mutated = clean.clone();
        mutated.fields.insert(
            field.to_string(),
            FieldValue::OpaqueDigest32(Digest32::blake3(b"sealed")),
        );
        let err = audit_record(&mutated).expect_err("sealed secret leak must refuse 618");
        assert_eq!(err.code(), 618);
        assert_eq!(err.exit_code(), 7);
        assert!(matches!(err, DecedentGenRefusal::SealedKeyLeaked { .. }));
    }

    // Free text substituted into allowlisted id / AnchorRef slots -> 215 (exit 7)
    for slot in ["record_anchor", "decedent_key", "case_id", "site_id"] {
        let mut mutated = clean.clone();
        mutated.fields.insert(
            slot.to_string(),
            FieldValue::FreeText("free-text-not-id".to_string()),
        );
        let err = audit_record(&mutated).expect_err("free text in id slot must fail");
        assert_eq!(err.code(), 215);
        assert!(matches!(
            err,
            DecedentGenRefusal::FreeTextOrTypeMismatch { .. }
        ));
    }

    // Missing required allowlisted field -> 215 (exit 7)
    let mut missing = clean.clone();
    missing.fields.remove("record_anchor");
    let err_missing = audit_record(&missing).expect_err("missing record_anchor must fail");
    assert_eq!(err_missing.code(), 215);
    assert!(matches!(
        err_missing,
        DecedentGenRefusal::FreeTextOrTypeMismatch { .. }
    ));

    // Unsuppressed WONDER cohort count Observed(7) -> refused (INV-SUP-2)
    let mut unsuppressed = clean;
    unsuppressed.fields.insert(
        "cohort_cell_count".to_string(),
        FieldValue::Count(CountCell::observed(7)),
    );
    let err_wonder =
        audit_record(&unsuppressed).expect_err("unsuppressed WONDER cell Observed(7) must fail");
    assert_eq!(err_wonder.code(), 248);
}

#[test]
fn determinism_l03_philox_and_distinct_id_spaces() {
    let log_path = decedent_gen_log_path();

    // Schema allowlist itself contains strictly typed ids, AnchorRef, and CountCell kinds.
    assert_eq!(ALLOWLISTED_FIELD_SPECS.len(), 11);
    for &(name, kind) in ALLOWLISTED_FIELD_SPECS {
        assert!(
            matches!(
                kind,
                AllowedFieldKind::OpaqueDigest32
                    | AllowedFieldKind::AnchorRef
                    | AllowedFieldKind::OpaqueU64Id
                    | AllowedFieldKind::Count
            ),
            "unexpected allowlist kind for '{name}' (log: {})",
            log_path.display()
        );
    }

    let base_cfg = DecedentGenConfig {
        world_seed: derive_seed_bytes(b"DET-WORLD-SEED\0", 2026),
        tenant_salt: derive_seed_bytes(b"DET-TENANT-SALT\0", 2026),
        world_secret: derive_seed_bytes(b"DET-WORLD-SECRET\0", 2026),
        replicate: 3,
        world_anchor: AnchorRef::from_canonical_anchor_bytes(b"FDAN-DET-CHECK-V1"),
        site_pool: (1..=6).map(SiteId::mint).collect(),
        origin_pool: (50..=70).map(OriginId::mint).collect(),
        max_units_per_decedent: 4,
    };

    let mut sink = NoopDecedentTraceSink;
    let gen_a = SyntheticDecedentGenerator::new(base_cfg.clone()).expect("gen_a");
    let gen_b = SyntheticDecedentGenerator::new(base_cfg.clone()).expect("gen_b");

    let batch_a = gen_a.generate_batch(64, &mut sink).expect("batch_a");
    let batch_b = gen_b.generate_batch(64, &mut sink).expect("batch_b");

    let mut anchors = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for (a, b) in batch_a.iter().zip(batch_b.iter()) {
        let bytes_a = a.record.to_canonical_bytes().expect("encode a");
        let bytes_b = b.record.to_canonical_bytes().expect("encode b");
        assert_eq!(
            bytes_a,
            bytes_b,
            "same seed must yield byte-identical FMT-SYNDEC-1 bytes (log: {})",
            log_path.display()
        );
        let decoded = SyntheticDecedentRecord::decode_canonical(&bytes_a).expect("decode a");
        assert_eq!(decoded, a.record);
        assert!(anchors.insert(a.record.record_anchor));
        assert!(keys.insert(a.record.decedent_key));
    }
    assert_eq!(anchors.len(), 64);
    assert_eq!(keys.len(), 64);

    // Perturbing world_seed, tenant_salt, replicate, or world_anchor changes wire bytes.
    let base_bytes = batch_a[0].record.to_canonical_bytes().expect("base_bytes");

    let mut diff_seed = base_cfg.clone();
    diff_seed.world_seed[0] ^= 0x01;
    let bytes_diff_seed = SyntheticDecedentGenerator::new(diff_seed)
        .expect("diff_seed")
        .generate_one(0, &mut sink)
        .expect("gen diff_seed")
        .into_agent_record()
        .to_canonical_bytes()
        .expect("encode diff_seed");
    assert_ne!(base_bytes, bytes_diff_seed);

    let mut diff_salt = base_cfg.clone();
    diff_salt.tenant_salt[0] ^= 0x01;
    let bytes_diff_salt = SyntheticDecedentGenerator::new(diff_salt)
        .expect("diff_salt")
        .generate_one(0, &mut sink)
        .expect("gen diff_salt")
        .into_agent_record()
        .to_canonical_bytes()
        .expect("encode diff_salt");
    assert_ne!(base_bytes, bytes_diff_salt);

    let mut diff_rep = base_cfg.clone();
    diff_rep.replicate += 1;
    let bytes_diff_rep = SyntheticDecedentGenerator::new(diff_rep)
        .expect("diff_rep")
        .generate_one(0, &mut sink)
        .expect("gen diff_rep")
        .into_agent_record()
        .to_canonical_bytes()
        .expect("encode diff_rep");
    assert_ne!(base_bytes, bytes_diff_rep);

    let mut diff_anchor = base_cfg;
    diff_anchor.world_anchor =
        AnchorRef::from_canonical_anchor_bytes(b"FDAN-DET-CHECK-V2-DIFFERENT");
    let bytes_diff_anchor = SyntheticDecedentGenerator::new(diff_anchor)
        .expect("diff_anchor")
        .generate_one(0, &mut sink)
        .expect("gen diff_anchor")
        .into_agent_record()
        .to_canonical_bytes()
        .expect("encode diff_anchor");
    assert_ne!(base_bytes, bytes_diff_anchor);

    // Wire decoder rejects bad magic, unsupported version, truncated payload, and trailing bytes.
    let mut bad_magic = base_bytes.clone();
    bad_magic[0] ^= 0xFF;
    assert_eq!(
        SyntheticDecedentRecord::decode_canonical(&bad_magic)
            .expect_err("bad magic")
            .code(),
        248
    );

    let mut bad_ver = base_bytes.clone();
    bad_ver[4] = 2;
    bad_ver[5] = 0;
    assert_eq!(
        SyntheticDecedentRecord::decode_canonical(&bad_ver)
            .expect_err("bad version")
            .code(),
        248
    );

    assert_eq!(
        SyntheticDecedentRecord::decode_canonical(&base_bytes[..base_bytes.len() - 5])
            .expect_err("truncated")
            .code(),
        248
    );

    let mut trailing = base_bytes;
    trailing.push(0xAA);
    assert_eq!(
        SyntheticDecedentRecord::decode_canonical(&trailing)
            .expect_err("trailing")
            .code(),
        248
    );
}
