//! End-to-end audit suite `audit:tx-rows` for `BD-063` (`fdc-program-upi.1.65`, plan §24.4–§24.8,
//! §39.2, `ODR-06`, `OPEN-LAW-1`, `OPEN-PN-8`, `OPEN-TIME-2`, `KAT-DC-08`, `KAT-DC-09`, `KAT-DC-34`).
//!
//! Pure `std` + `fdcare-core` + `fdcare-law`, `#![forbid(unsafe_code)]`, zero floating point.
//!
//! Verifies:
//! 1. All 10 archived BD-005 primary-source / TAC-proof CAS blobs under `data/law/tx/cas/` hash to
//!    their exact BLAKE3 digests, and all 16 BD-005 provisions from `data/law/tx/provisions.json`
//!    (13 `Read` + 3 `Unread`) are accounted for across the four M0 `US-TX` editions.
//! 2. All four `FMT-EDITION-1` files under `registries/editions/US-TX/` (`preneed`, `holding`,
//!    `waiting`, `signers`) match programmatic `encode_fmt_edition_1(&build_all_tx_m0_editions(..))`
//!    byte-for-byte, round-trip byte-identically, and form a conflict-free `EditionSet`.
//! 3. `audit_m0_edition_rows(..., forbid_verified = true, ...)` proves every entered TX row carries
//!    a non-`Verified` label (`Synthetic` or `Assumed`, NEVER `Verified`), primary source citation
//!    and CAS BLAKE3 digest (or explicit `Indeterminate(SourceUnread)` for unread TAC rules),
//!    effective interval, and `verified_to` horizon.
//! 4. `KAT-DC-08` (`$9,300.00` exact), `KAT-DC-09` (`$1,800.00` exact), and `KAT-DC-34`
//!    (`$10,600.00` exact) re-run bit-exact AFTER the TX rows enter the edition.
//! 5. Planted negatives: `Synthetic`/`Assumed` never admitted to `Shadow`, `Real` refuses `325`,
//!    `DistinctReview::from_role_keys` refuses same `HumanId` across different `HumanRoleKey`s
//!    (`318`), uncited row stays `Indeterminate(SourceUnread)`, and planted `Verified` edition at
//!    M0 is refused.
//! 6. `registries/coverage.toml`, `gate_records/GATE-LAW-VERIFIER-00.toml`,
//!    `gate_records/AUDIT-TX-ROWS.toml`, and `planning/audits/tx-rows-2026-11-30.md` match the
//!    live computed digests.
//! 7. Emits structured non-PII `schema_version = 1` JSONL log to `target/test-logs/tx-rows.jsonl`,
//!    printing the log path on any failure.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::acts::{HumanId, HumanRoleKey};
use fdcare_core::ids::{Digest32, RoleId, TenantId, WorldInstance, WorldKind, WorldRef};
use fdcare_core::kernelctl::{
    KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey, WorkBudget,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::registry::{Milestone, TomlValue, parse_toml};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    CoiDeclarationRef, CoverageGap, CoverageMap, DistinctReview, EditionSet, EvidenceRef,
    InputGrain, Jurisdiction, LawTopic, NullLawTraceSink, ReservedLawRegistry, RowCitationInput,
    RuleAspect, TX_FI_154_CAS_BLAKE3, TX_FI_154_SOURCE_URL, TX_HOLDING_EDITION_ID,
    TX_HS_193_CAS_BLAKE3, TX_HS_711_CAS_BLAKE3, TX_HS_716_CAS_BLAKE3, TX_OC_154_CAS_BLAKE3,
    TX_OC_651_CAS_BLAKE3, TX_PRENEED_KERNEL_ID, TX_SIGNERS_EDITION_ID,
    TX_STATUTE_CURRENCY_CAS_BLAKE3, TX_SYNTHETIC_EDITION_ID, TX_TAC_7_25_UNREAD_CAS_BLAKE3,
    TX_TAC_22_201_203_UNREAD_CAS_BLAKE3, TX_TAC_25_181_4_UNREAD_CAS_BLAKE3, TX_WAITING_EDITION_ID,
    TxPreneedEvaluation, VERIFIER_ROUTE_FIX_TEXT, VecLawTraceSink, VerificationState,
    VerifierBasis, WorldAdmission, audit_m0_edition_rows, build_all_tx_m0_editions,
    decode_fmt_edition_1, edition_canonical_digest, encode_fmt_edition_1, evaluate_tx_preneed,
    kat_dc_08_query, kat_dc_09_query, kat_dc_34_query, verify_tx_preneed_kats,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

fn d(y: i16, m: u8, day: u8) -> CivilDate {
    CivilDate::new(y, m, day).expect("valid date")
}

#[test]
fn audit_tx_rows_end_to_end() {
    let root = repo_root();
    let log_dir = root.join("target").join("test-logs");
    fs::create_dir_all(&log_dir)
        .unwrap_or_else(|e| panic!("failed creating {}: {e}", log_dir.display()));
    let log_path = log_dir.join("tx-rows.jsonl");
    let log_display = log_path.display().to_string();

    // 1. Verify all 10 BD-005 CAS blobs on disk and compute deterministic inputs_digest.
    let cas_expected: &[(&str, &str)] = &[
        ("tx-statute-fi-154", TX_FI_154_CAS_BLAKE3),
        ("tx-statute-oc-154", TX_OC_154_CAS_BLAKE3),
        ("tx-statute-hs-716", TX_HS_716_CAS_BLAKE3),
        ("tx-statute-oc-651", TX_OC_651_CAS_BLAKE3),
        ("tx-statute-hs-193", TX_HS_193_CAS_BLAKE3),
        ("tx-statute-hs-711", TX_HS_711_CAS_BLAKE3),
        ("tx-statute-currency", TX_STATUTE_CURRENCY_CAS_BLAKE3),
        ("tx-tac-25-181-4-unread", TX_TAC_25_181_4_UNREAD_CAS_BLAKE3),
        ("tx-tac-22-201-203-unread", TX_TAC_22_201_203_UNREAD_CAS_BLAKE3),
        ("tx-tac-7-25-unread", TX_TAC_7_25_UNREAD_CAS_BLAKE3),
    ];

    let mut inputs_hasher = Blake3::new();
    inputs_hasher.update(b"fdcare.audit.tx-rows.inputs/1\n");

    let provisions_raw = fs::read_to_string(root.join("data/law/tx/provisions.json"))
        .unwrap_or_else(|e| panic!("read data/law/tx/provisions.json (log={log_display}): {e}"));
    let provisions_digest = Digest32::blake3(provisions_raw.as_bytes());
    inputs_hasher.update(format!("provisions.json={}\n", provisions_digest.to_hex()).as_bytes());

    let fetch_audit_raw = fs::read_to_string(root.join("planning/audits/tx-fetch-2026-11-29.md"))
        .unwrap_or_else(|e| {
            panic!("read planning/audits/tx-fetch-2026-11-29.md (log={log_display}): {e}")
        });
    let fetch_audit_digest = Digest32::blake3(fetch_audit_raw.as_bytes());
    inputs_hasher.update(format!("tx-fetch-audit={}\n", fetch_audit_digest.to_hex()).as_bytes());

    for (label, expected_hex) in cas_expected {
        let cas_path = root
            .join("data/law/tx/cas")
            .join(format!("{expected_hex}.bin"));
        let bytes = fs::read(&cas_path).unwrap_or_else(|e| {
            panic!(
                "missing CAS blob {label} at {} (log={log_display}): {e}",
                cas_path.display()
            )
        });
        let actual_hex = Digest32::blake3(&bytes).to_hex();
        assert_eq!(
            actual_hex, *expected_hex,
            "CAS BLAKE3 mismatch for {label} (log={log_display})"
        );
        inputs_hasher.update(format!("cas:{label}={actual_hex}\n").as_bytes());
    }

    // Confirm all 16 BD-005 provision IDs exist in data/law/tx/provisions.json.
    let expected_provision_ids: &[&str] = &[
        "tx-holding-hs-716-0035",
        "tx-holding-oc-651-456",
        "tx-holding-oc-651-457",
        "tx-holding-hs-193-scan",
        "tx-holding-25-tac-181-4",
        "tx-holding-22-tac-201-203",
        "tx-waiting-hs-716-004",
        "tx-signers-hs-711-002",
        "tx-signers-hs-716-auth",
        "tx-signers-oc-651-auth",
        "tx-ch154-fi-154-2021",
        "tx-ch154-fi-154-155",
        "tx-ch154-fi-154-trust",
        "tx-ch154-fi-154-per-item-audit",
        "tx-ch154-oc-154-disambiguation",
        "tx-ch154-7-tac-25",
    ];
    for pid in expected_provision_ids {
        assert!(
            provisions_raw.contains(&format!("\"id\": \"{pid}\"")),
            "provisions.json missing expected BD-005 provision '{pid}' (log={log_display})"
        );
    }
    let inputs_digest = Digest32::from_bytes(inputs_hasher.finalize().0);

    // 2. Build all 4 canonical TX M0 editions programmatically through the real KernelCtl.
    let kernels_raw =
        fs::read_to_string(root.join("registries/kernels.toml")).expect("read kernels.toml");
    let lifts_raw =
        fs::read_to_string(root.join("registries/lifts.toml")).expect("read lifts.toml");
    let reg = KernelRegistry::from_toml(&kernels_raw, &lifts_raw, Milestone::M0)
        .expect("load M0 KernelRegistry");
    let registered = reg
        .lookup(TX_PRENEED_KERNEL_ID)
        .expect("kernel-law-preneed-tx registered");
    let probe = NeverCancelProbe;
    let mut ctl = KernelCtl::new(
        registered,
        PhiloxKey::from_sealer_bytes([0x46; 32]),
        DcInstant::from_micros(0),
        WorkBudget::new(20_000),
        &probe,
    );

    let generated_editions =
        build_all_tx_m0_editions(&mut ctl).expect("build all 4 TX M0 editions");
    assert_eq!(generated_editions.len(), 4, "log={log_display}");

    let edition_files: &[(&str, &str)] = &[
        (
            TX_SYNTHETIC_EDITION_ID,
            "registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml",
        ),
        (
            TX_HOLDING_EDITION_ID,
            "registries/editions/US-TX/holding/tx-holding-2026-assumed.toml",
        ),
        (
            TX_WAITING_EDITION_ID,
            "registries/editions/US-TX/waiting/tx-waiting-2026-synth.toml",
        ),
        (
            TX_SIGNERS_EDITION_ID,
            "registries/editions/US-TX/signers/tx-signers-2026-synth.toml",
        ),
    ];

    let mut editions_hasher = Blake3::new();
    editions_hasher.update(b"fdcare.audit.tx-rows.editions/1\n");
    let mut mismatches = Vec::new();
    let mut encoded_pairs = Vec::with_capacity(4);

    for (ed, (expected_id, rel_path)) in generated_editions.iter().zip(edition_files.iter()) {
        assert_eq!(ed.id.as_str(), *expected_id, "log={log_display}");
        let generated_toml = encode_fmt_edition_1(ed).expect("encode FMT-EDITION-1");
        let ed_digest = edition_canonical_digest(ed).expect("edition digest");
        editions_hasher.update(
            format!("{}|{}|{}\n", rel_path, ed.id.as_str(), ed_digest.to_hex()).as_bytes(),
        );
        let disk_toml = fs::read_to_string(root.join(rel_path)).unwrap_or_default();
        if disk_toml != generated_toml {
            mismatches.push((
                (*rel_path).to_owned(),
                ed.id.as_str().to_owned(),
                ed_digest.to_hex(),
                generated_toml.clone(),
            ));
        }
        encoded_pairs.push((*rel_path, generated_toml, ed_digest));
    }
    let editions_digest = Digest32::from_bytes(editions_hasher.finalize().0);

    // Also compute expected CoverageMap from generated editions + reserved_acts.toml for diagnostics.
    let acts_raw = fs::read_to_string(root.join("registries/reserved_acts.toml"))
        .expect("read reserved_acts.toml");
    let il_raw = fs::read_to_string(root.join("registries/interlocks.toml"))
        .expect("read interlocks.toml");
    let reserved =
        ReservedLawRegistry::from_toml(&acts_raw, &il_raw).expect("load ReservedLawRegistry");
    let gen_set = EditionSet::from_editions(generated_editions.clone()).expect("EditionSet");
    let mut null_sink = NullLawTraceSink;
    let gen_cov = CoverageMap::build_from_registries(&gen_set, &reserved, &mut null_sink)
        .expect("build CoverageMap");

    let mut audit_sink = VecLawTraceSink::new();
    let audit_report = audit_m0_edition_rows(&generated_editions, true, &mut audit_sink)
        .expect("M0 TX row audit succeeds on generated editions");

    if !mismatches.is_empty() {
        let mut msg = format!(
            "TX edition files on disk do not match canonical programmatic generation (log={log_display}).\n\
             INPUTS_DIGEST={}\n\
             PROVISIONS_DIGEST={}\n\
             FETCH_AUDIT_DIGEST={}\n\
             EDITIONS_DIGEST={}\n\
             AUDIT_DIGEST={}\n\
             COVERAGE_ROWS={}\n\
             COVERAGE_DIGEST={}\n",
            inputs_digest.to_hex(),
            provisions_digest.to_hex(),
            fetch_audit_digest.to_hex(),
            editions_digest.to_hex(),
            audit_report.audit_digest.to_hex(),
            gen_cov.len(),
            gen_cov.digest().to_hex(),
        );
        for (rel, id, dig, body) in &mismatches {
            msg.push_str(&format!(
                "\n=== EDITION_BEGIN path={rel} id={id} digest={dig} ===\n{body}=== EDITION_END path={rel} ===\n"
            ));
        }
        for k in &generated_editions[0].kats {
            msg.push_str(&format!(
                "KAT {} minor={} digest={}\n",
                k.kat_id,
                k.expected_minor_units,
                k.expected_digest.to_hex()
            ));
        }
        let cov_toml = gen_cov.to_canonical_toml();
        msg.push_str(&format!(
            "\n=== COVERAGE_TOML_BEGIN ===\n{cov_toml}=== COVERAGE_TOML_END ===\n"
        ));
        panic!("{msg}");
    }

    // 3. Decode all 4 disk editions, verify byte-identical round-trip & conflict-free EditionSet.
    let mut disk_editions = Vec::with_capacity(4);
    for (idx, (rel_path, expected_toml, _)) in encoded_pairs.iter().enumerate() {
        let disk_raw = fs::read_to_string(root.join(rel_path)).expect("read disk edition");
        assert_eq!(
            &disk_raw, expected_toml,
            "disk edition {rel_path} mismatch (log={log_display})"
        );
        let decoded = decode_fmt_edition_1(&disk_raw)
            .unwrap_or_else(|e| panic!("decode {rel_path} failed (log={log_display}): {e}"));
        assert_eq!(decoded, generated_editions[idx], "log={log_display}");
        assert_eq!(
            encode_fmt_edition_1(&decoded).unwrap(),
            disk_raw,
            "round-trip mismatch on {rel_path} (log={log_display})"
        );
        disk_editions.push(decoded);
    }
    let set = EditionSet::from_editions(disk_editions.clone()).expect("build live EditionSet");
    assert_eq!(set.len(), 4, "log={log_display}");

    // 4. Audit every row across all 4 live disk editions under M0 forbid_verified=true.
    let mut trace = VecLawTraceSink::new();
    let live_audit = audit_m0_edition_rows(&disk_editions, true, &mut trace)
        .unwrap_or_else(|e| panic!("audit:tx-rows failed (log={log_display}): {e}"));
    assert_eq!(live_audit.editions_checked, 4, "log={log_display}");
    assert_eq!(live_audit.verified_editions_count, 0, "log={log_display}");
    assert_eq!(live_audit.aspect_rows, 15, "log={log_display}");
    assert_eq!(live_audit.param_rows, 15, "log={log_display}");
    assert_eq!(live_audit.total_rows, 30, "log={log_display}");
    assert_eq!(live_audit.audit_digest, audit_report.audit_digest);

    for row in &live_audit.rows {
        assert!(
            matches!(row.verification_label, "Synthetic" | "Assumed"),
            "row {} has forbidden label '{}' at M0 (log={log_display})",
            row.row_name,
            row.verification_label
        );
        assert!(!row.source_citation.trim().is_empty(), "log={log_display}");
        assert!(!row.source_url.trim().is_empty(), "log={log_display}");
        assert_eq!(row.effective_from, d(2026, 1, 1), "log={log_display}");
        assert_eq!(row.verified_to, d(2026, 12, 31), "log={log_display}");
        if row.aspect_classification != "Indeterminate(SourceUnread)" {
            assert!(
                row.source_hash.is_some(),
                "cited row {} must carry CAS BLAKE3 digest (log={log_display})",
                row.row_name
            );
        }
    }

    // Verify the 3 unread TAC provisions stay Indeterminate(SourceUnread) and waiting clock stays ClockSemanticsUnread.
    let tx = Jurisdiction::parse("US-TX").unwrap();
    let as_of = d(2026, 6, 15);
    let preneed_ed = set
        .resolve(&tx, &LawTopic::parse("preneed").unwrap(), as_of)
        .expect("resolve TX preneed");
    let holding_ed = set
        .resolve(&tx, &LawTopic::parse("holding").unwrap(), as_of)
        .expect("resolve TX holding");
    let waiting_ed = set
        .resolve(&tx, &LawTopic::parse("waiting").unwrap(), as_of)
        .expect("resolve TX waiting");
    let signers_ed = set
        .resolve(&tx, &LawTopic::parse("signers").unwrap(), as_of)
        .expect("resolve TX signers");

    assert_eq!(
        preneed_ed.aspects.get("tac_7_ch25_implementing_rules"),
        Some(&RuleAspect::Indeterminate {
            reason: CoverageGap::SourceUnread
        })
    );
    assert_eq!(
        holding_ed.aspects.get("holding_clock_25_tac_181_4"),
        Some(&RuleAspect::Indeterminate {
            reason: CoverageGap::SourceUnread
        })
    );
    assert_eq!(
        holding_ed.aspects.get("tfsc_custody_rules_22_tac_201_203"),
        Some(&RuleAspect::Indeterminate {
            reason: CoverageGap::SourceUnread
        })
    );
    assert_eq!(
        waiting_ed.aspects.get("waiting_period_clock_cutoff"),
        Some(&RuleAspect::Indeterminate {
            reason: CoverageGap::ClockSemanticsUnread
        })
    );
    assert_eq!(signers_ed.verification, VerificationState::Synthetic);
    assert_eq!(holding_ed.verification, VerificationState::Assumed);

    // 5. Re-run KAT-DC-08 ($9,300.00), KAT-DC-09 ($1,800.00), and KAT-DC-34 ($10,600.00)
    //    bit-exact against the live disk edition AFTER the TX rows entered.
    let sim = WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("W-SIM-TX-ROWS-01").unwrap(),
    );
    let shadow = WorldRef::new(
        WorldKind::Shadow,
        WorldInstance::mint("W-SHD-TX-ROWS-01").unwrap(),
    );
    let real = WorldRef::new(
        WorldKind::Real,
        WorldInstance::mint("W-REAL-TX-ROWS-01").unwrap(),
    );

    let run_sim = |q, ctl: &mut KernelCtl<'_>, sink: &mut VecLawTraceSink| match evaluate_tx_preneed(
        preneed_ed, &sim, &q, ctl, sink,
    )
    .expect("Sim eval succeeds")
    {
        TxPreneedEvaluation::Computed(c) => c,
        other => panic!("expected Computed in Sim, got {other:?} (log={log_display})"),
    };

    let kat08_a = run_sim(kat_dc_08_query(as_of), &mut ctl, &mut trace);
    let kat08_b = run_sim(kat_dc_08_query(as_of), &mut ctl, &mut trace);
    assert_eq!(kat08_a.output_digest, kat08_b.output_digest);
    assert_eq!(kat08_a.verification_label, "Synthetic");
    assert_eq!(kat08_a.total_retained.mantissa(), 100_000);
    assert_eq!(kat08_a.total_deposited.mantissa(), 900_000);
    assert_eq!(
        kat08_a.refund.mantissa(),
        930_000,
        "KAT-DC-08 must be $9,300.00 exact (log={log_display})"
    );
    assert_eq!(kat08_a.refund.to_decimal_string(), "9300.00");

    let kat09_a = run_sim(kat_dc_09_query(as_of), &mut ctl, &mut trace);
    let kat09_b = run_sim(kat_dc_09_query(as_of), &mut ctl, &mut trace);
    assert_eq!(kat09_a.output_digest, kat09_b.output_digest);
    assert_eq!(kat09_a.verification_label, "Synthetic");
    assert_eq!(kat09_a.schedule[0].retained.mantissa(), 50_000);
    assert_eq!(kat09_a.schedule[1].retained.mantissa(), 25_000);
    assert_eq!(kat09_a.schedule[2].retained.mantissa(), 25_000);
    assert_eq!(
        kat09_a.refund.mantissa(),
        180_000,
        "KAT-DC-09 must be $1,800.00 exact (log={log_display})"
    );
    assert_eq!(kat09_a.refund.to_decimal_string(), "1800.00");

    let kat34 = run_sim(kat_dc_34_query(as_of), &mut ctl, &mut trace);
    assert_eq!(kat34.refund.mantissa(), 1_060_000);
    assert_eq!(kat34.refund.to_decimal_string(), "10600.00");

    let verified_kats = verify_tx_preneed_kats(preneed_ed, as_of, &mut ctl, &mut trace)
        .expect("embedded KAT receipts verify bit-exact");
    assert_eq!(verified_kats.len(), 3, "log={log_display}");

    // 6. Planted negatives across all 4 editions:
    //    (a) Synthetic/Assumed NEVER admitted to Shadow; Real refuses 325.
    for ed in &disk_editions {
        let adm = ed
            .check_world_admission(&shadow, &mut trace)
            .expect("Shadow yields Indeterminate");
        assert!(
            matches!(
                adm,
                WorldAdmission::Indeterminate {
                    reason: CoverageGap::WorldNotAdmitted {
                        world: WorldKind::Shadow,
                        ..
                    },
                    ref fix
                } if fix.contains(VERIFIER_ROUTE_FIX_TEXT)
            ),
            "edition {} must never be admitted in Shadow (log={log_display})",
            ed.id.as_str()
        );
        let real_err = ed
            .check_world_admission(&real, &mut trace)
            .expect_err("Real is closed");
        assert_eq!(real_err.code(), 325, "log={log_display}");
    }
    assert!(matches!(
        evaluate_tx_preneed(preneed_ed, &shadow, &kat_dc_08_query(as_of), &mut ctl, &mut trace)
            .expect("Shadow preneed yields Indeterminate"),
        TxPreneedEvaluation::Indeterminate { .. }
    ));

    //    (b) DistinctReview::from_role_keys compares HumanId (NOT HumanRoleKey) -> 318.
    let k1 = HumanRoleKey {
        human: HumanId::mint(501),
        role: RoleId::mint("law-curator").unwrap(),
        tenant: TenantId::mint("T-TX-A").unwrap(),
    };
    let k2 = HumanRoleKey {
        human: HumanId::mint(501),
        role: RoleId::mint("law-verifier").unwrap(),
        tenant: TenantId::mint("T-TX-B").unwrap(),
    };
    assert_ne!(k1, k2);
    let sod_err = DistinctReview::from_role_keys(
        &k1,
        &k2,
        VerifierBasis::Counsel,
        CoiDeclarationRef::parse("COI-E2E-01").unwrap(),
        Digest32::from_hex(TX_FI_154_CAS_BLAKE3).unwrap(),
        DcInstant::from_micros(1_800_000_000_000_000),
    )
    .expect_err("same HumanId across distinct HumanRoleKeys must refuse 318");
    assert_eq!(sod_err.code(), 318, "log={log_display}");
    assert_eq!(sod_err.exit_code(), 7, "log={log_display}");

    //    (c) Row without a cited source stays Indeterminate(SourceUnread), never Met/default.
    let uncited = RowCitationInput {
        row_id: "planted-uncited-tx-row".to_owned(),
        citation: None,
        source_url: Some(TX_FI_154_SOURCE_URL.to_owned()),
        source_hash: Some(Digest32::from_hex(TX_FI_154_CAS_BLAKE3).unwrap()),
        source_read: true,
    };
    let declared = RuleAspect::Computable {
        kernel: preneed_ed.kernel.clone().unwrap(),
        inputs: InputGrain::Contract,
    };
    let ev = EvidenceRef::new(Digest32::blake3(b"e2e-tx-rows-evidence")).unwrap();
    let uncited_outcome = preneed_ed
        .evaluate_cited_row(
            &sim,
            as_of,
            &uncited,
            &declared,
            Some(true),
            Some(ev),
            &mut trace,
        )
        .expect("uncited row evaluates Indeterminate");
    assert!(
        uncited_outcome.is_indeterminate()
            && uncited_outcome.coverage_gap() == Some(&CoverageGap::SourceUnread),
        "uncited row must stay Indeterminate(SourceUnread) (log={log_display})"
    );

    //    (d) Planted Verified edition at M0 is refused by audit_m0_edition_rows.
    let mut planted_ver = waiting_ed.clone();
    planted_ver.verification = VerificationState::Verified(
        DistinctReview::new(
            HumanId::mint(1),
            HumanId::mint(2),
            VerifierBasis::Counsel,
            CoiDeclarationRef::parse("COI-E2E-02").unwrap(),
            Digest32::from_hex(TX_HS_716_CAS_BLAKE3).unwrap(),
            DcInstant::from_micros(1_800_000_000_000_000),
        )
        .unwrap(),
    );
    assert!(
        audit_m0_edition_rows(&[planted_ver], true, &mut trace).is_err(),
        "planted Verified edition at M0 must be refused (log={log_display})"
    );

    // 7. Write deterministic non-PII JSONL log to `target/test-logs/tx-rows.jsonl`.
    let mut lines = Vec::with_capacity(trace.events.len() + 1);
    let mut log_hasher = Blake3::new();
    for (idx, event) in trace.events.iter().enumerate() {
        let line = event.to_jsonl(idx, "audit:tx-rows", "fdcare-law::edition");
        log_hasher.update(line.as_bytes());
        log_hasher.update(b"\n");
        lines.push(line);
    }
    let log_digest = Digest32::from_bytes(log_hasher.finalize().0).to_hex();
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"audit:tx-rows\",\"gate_id\":\"AUDIT-TX-ROWS\",\"editions_checked\":{},\"total_rows\":{},\"aspect_rows\":{},\"param_rows\":{},\"verified_editions\":0,\"provisions_covered\":16,\"cas_blobs_verified\":10,\"inputs_digest\":\"{}\",\"editions_digest\":\"{}\",\"audit_digest\":\"{}\",\"kat_dc_08_refund\":\"{}\",\"kat_dc_08_digest\":\"{}\",\"kat_dc_09_refund\":\"{}\",\"kat_dc_09_digest\":\"{}\",\"kat_dc_34_refund\":\"{}\",\"kat_dc_34_digest\":\"{}\",\"total_events\":{},\"log_digest\":\"{}\",\"result\":\"pass\"}}",
        live_audit.editions_checked,
        live_audit.total_rows,
        live_audit.aspect_rows,
        live_audit.param_rows,
        inputs_digest.to_hex(),
        editions_digest.to_hex(),
        live_audit.audit_digest.to_hex(),
        kat08_a.refund.to_decimal_string(),
        kat08_a.output_digest.to_hex(),
        kat09_a.refund.to_decimal_string(),
        kat09_a.output_digest.to_hex(),
        kat34.refund.to_decimal_string(),
        kat34.output_digest.to_hex(),
        trace.events.len(),
        log_digest,
    ));
    fs::write(&log_path, format!("{}\n", lines.join("\n")))
        .unwrap_or_else(|e| panic!("write {log_display}: {e}"));

    // 8. Verify published registries/coverage.toml, GATE-LAW-VERIFIER-00.toml, AUDIT-TX-ROWS.toml,
    //    and planning/audits/tx-rows-2026-11-30.md match live digests.
    let on_disk_cov =
        fs::read_to_string(root.join("registries/coverage.toml")).expect("read coverage.toml");
    assert_eq!(
        on_disk_cov,
        gen_cov.to_canonical_toml(),
        "registries/coverage.toml diverges from 4 TX editions + reserved_acts.toml (COVERAGE_ROWS={} COVERAGE_DIGEST={} log={log_display})",
        gen_cov.len(),
        gen_cov.digest().to_hex()
    );

    let gate_ver_raw = fs::read_to_string(root.join("gate_records/GATE-LAW-VERIFIER-00.toml"))
        .expect("read GATE-LAW-VERIFIER-00.toml");
    for (ed_id, _) in edition_files {
        assert!(
            gate_ver_raw.contains(&format!("edition_id = \"{ed_id}\"")),
            "GATE-LAW-VERIFIER-00.toml missing pack '{ed_id}' (log={log_display})"
        );
    }

    let audit_gate_raw = fs::read_to_string(root.join("gate_records/AUDIT-TX-ROWS.toml"))
        .unwrap_or_else(|e| {
            panic!(
                "missing gate_records/AUDIT-TX-ROWS.toml (INPUTS_DIGEST={} EDITIONS_DIGEST={} AUDIT_DIGEST={} KAT08_DIGEST={} KAT09_DIGEST={} KAT34_DIGEST={} COVERAGE_DIGEST={} log={log_display}): {e}",
                inputs_digest.to_hex(),
                editions_digest.to_hex(),
                live_audit.audit_digest.to_hex(),
                kat08_a.output_digest.to_hex(),
                kat09_a.output_digest.to_hex(),
                kat34.output_digest.to_hex(),
                gen_cov.digest().to_hex(),
            )
        });
    let audit_doc = parse_toml(&audit_gate_raw).expect("parse AUDIT-TX-ROWS.toml");
    assert_eq!(
        audit_doc.get_path(&["gate", "id"]).and_then(TomlValue::as_str),
        Some("AUDIT-TX-ROWS"),
        "log={log_display}"
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "outcome"])
            .and_then(TomlValue::as_str),
        Some("Passed"),
        "log={log_display}"
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "log_path"])
            .and_then(TomlValue::as_str),
        Some("target/test-logs/tx-rows.jsonl"),
        "log={log_display}"
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "inputs_digest"])
            .and_then(TomlValue::as_str),
        Some(inputs_digest.to_hex().as_str()),
        "AUDIT-TX-ROWS.toml inputs_digest mismatch (expected={} log={log_display})",
        inputs_digest.to_hex()
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "editions_digest"])
            .and_then(TomlValue::as_str),
        Some(editions_digest.to_hex().as_str()),
        "AUDIT-TX-ROWS.toml editions_digest mismatch (expected={} log={log_display})",
        editions_digest.to_hex()
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "audit_digest"])
            .and_then(TomlValue::as_str),
        Some(live_audit.audit_digest.to_hex().as_str()),
        "AUDIT-TX-ROWS.toml audit_digest mismatch (expected={} log={log_display})",
        live_audit.audit_digest.to_hex()
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "kat_dc_08_refund"])
            .and_then(TomlValue::as_str),
        Some("9300.00"),
        "log={log_display}"
    );
    assert_eq!(
        audit_doc
            .get_path(&["gate", "kat_dc_09_refund"])
            .and_then(TomlValue::as_str),
        Some("1800.00"),
        "log={log_display}"
    );

    let audit_md = fs::read_to_string(root.join("planning/audits/tx-rows-2026-11-30.md"))
        .unwrap_or_else(|e| panic!("missing planning/audits/tx-rows-2026-11-30.md (log={log_display}): {e}"));
    for (ed_id, _) in edition_files {
        assert!(
            audit_md.contains(ed_id),
            "tx-rows-2026-11-30.md missing edition '{ed_id}' (log={log_display})"
        );
    }
    for (_, cas_hex) in cas_expected {
        assert!(
            audit_md.contains(cas_hex),
            "tx-rows-2026-11-30.md missing CAS digest '{cas_hex}' (log={log_display})"
        );
    }
}
