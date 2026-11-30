//! End-to-end verification suite `e2e:edition-tx` for `BD-046` (`fdc-program-upi.1.48`,
//! plan §24.4–§24.8, App. D.4, App. H.11).
//!
//! Pure `std` + `fdcare-core` + `fdcare-law`, `#![forbid(unsafe_code)]`, zero floating point.
//!
//! Verifies:
//! 1. `registries/kernels.toml` canonical BLAKE3 digest matches `[meta].digest` and registers
//!    `kernel-law-preneed-tx` (`Exact`).
//! 2. Archived primary statute CAS blob `data/law/tx/cas/cf7e28fd...bin` (BD-005) hashes to
//!    `TX_FI_154_CAS_BLAKE3`.
//! 3. `registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml` matches the live output of
//!    `encode_fmt_edition_1(&build_tx_synthetic_preneed_edition(&mut ctl))` byte-for-byte
//!    (generated from the real kernel, never hand-written bytes) and round-trips byte-identically.
//! 4. `rules show --jur US-TX --topic preneed` summary reports `Synthetic`, primary citation,
//!    kernel id, and KATs.
//! 5. `Sim` world evaluation computes `KAT-DC-08` (`$9,300.00` exact, `$9,000.00` deposited,
//!    `$1,000.00` retained), `KAT-DC-09` (`$1,800.00` exact, `$500/$250/$250` installments,
//!    `$800.00` seller-funded), and `KAT-DC-34` (`$10,600.00` exact) reproducibly across two runs.
//! 6. Non-`Sim` (`Shadow` and `Replay`) queries render `Indeterminate` with `Synthetic` label
//!    and verifier-route fix text; `Real` refuses `325`; stale date refuses `114` (exit `6`).
//! 7. Emits non-PII `schema_version = 1` JSONL log to `target/test-logs/edition-tx.jsonl`,
//!    printing the log path on any failure.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, WorldInstance, WorldKind, WorldRef};
use fdcare_core::kernelctl::{
    DeterminismClass, KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey, WorkBudget,
};
use fdcare_core::registry::{Milestone, canonical_digest, load_meta, parse_toml};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    CoverageGap, EditionSet, Jurisdiction, LawTopic, TX_FI_154_CAS_BLAKE3, TX_PRENEED_KERNEL_ID,
    TX_SYNTHETIC_EDITION_ID, TxPreneedEvaluation, VERIFIER_ROUTE_FIX_TEXT, VecLawTraceSink,
    build_tx_synthetic_preneed_edition, decode_fmt_edition_1, edition_canonical_digest,
    encode_fmt_edition_1, evaluate_tx_preneed, kat_dc_08_query, kat_dc_09_query, kat_dc_34_query,
    verify_tx_preneed_kats,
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
fn e2e_edition_tx() {
    let root = repo_root();
    let log_path = root
        .join("target")
        .join("test-logs")
        .join("edition-tx.jsonl");
    let log_display = log_path.display().to_string();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("failed creating {}: {e}", parent.display()));
    }

    // 1. Verify registries/kernels.toml canonical BLAKE3 digest & TX preneed Exact kernel row.
    let kernels_raw =
        fs::read_to_string(root.join("registries/kernels.toml")).expect("read kernels.toml");
    let lifts_raw =
        fs::read_to_string(root.join("registries/lifts.toml")).expect("read lifts.toml");
    let kernels_doc = parse_toml(&kernels_raw).expect("parse kernels.toml");
    let kernels_meta = load_meta(&kernels_doc).expect("load kernels [meta]");
    let computed_kernels_digest = canonical_digest(&kernels_doc);

    let reg = KernelRegistry::from_toml(&kernels_raw, &lifts_raw, Milestone::M0)
        .expect("load M0 KernelRegistry");
    let registered = reg
        .lookup(TX_PRENEED_KERNEL_ID)
        .expect("kernel-law-preneed-tx must be registered in registries/kernels.toml");
    assert_eq!(
        registered.determinism(),
        DeterminismClass::Exact,
        "TX preneed kernel must be Exact (log: {log_display})"
    );

    // Unregistered kernel refuses 242.
    let unreg = reg
        .lookup("kernel-law-not-registered")
        .expect_err("unregistered kernel must refuse 242");
    assert_eq!(unreg.refusal_code(), Some(242), "log: {log_display}");

    // 2. Verify BD-005 primary statute CAS blob matches TX_FI_154_CAS_BLAKE3.
    let cas_path = root
        .join("data/law/tx/cas")
        .join(format!("{TX_FI_154_CAS_BLAKE3}.bin"));
    let cas_bytes = fs::read(&cas_path).unwrap_or_else(|e| {
        panic!(
            "missing BD-005 CAS blob {}: {e} (log: {log_display})",
            cas_path.display()
        )
    });
    assert_eq!(
        Digest32::blake3(&cas_bytes).to_hex(),
        TX_FI_154_CAS_BLAKE3,
        "BD-005 Tex. Fin. Code ch. 154 CAS digest mismatch (log: {log_display})"
    );

    // 3. Generate TX Synthetic edition from the REAL kernel and assert byte-for-byte parity
    //    with registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml + round-trip parity.
    let probe = NeverCancelProbe;
    let mut ctl = KernelCtl::new(
        registered,
        PhiloxKey::from_sealer_bytes([0x46; 32]),
        DcInstant::from_micros(0),
        WorkBudget::new(10_000),
        &probe,
    );

    let generated_ed =
        build_tx_synthetic_preneed_edition(&mut ctl).expect("build TX Synthetic edition");
    let generated_toml =
        encode_fmt_edition_1(&generated_ed).expect("encode FMT-EDITION-1 TX Synthetic");

    let edition_path = root.join("registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml");
    let disk_toml = fs::read_to_string(&edition_path).unwrap_or_else(|_| String::new());
    assert!(
        disk_toml == generated_toml && kernels_meta.digest == Some(computed_kernels_digest),
        "generated artifact parity mismatch.\nKERNELS_DIGEST={}\n--- GENERATED_TOML_BEGIN ---\n{generated_toml}--- GENERATED_TOML_END ---\n(log: {log_display})",
        computed_kernels_digest.to_hex()
    );

    // Round-trip: decode disk file -> re-encode -> byte-identical!
    let decoded_ed = decode_fmt_edition_1(&disk_toml).expect("decode TX Synthetic FMT-EDITION-1");
    assert_eq!(
        decoded_ed, generated_ed,
        "decoded edition must match generated (log: {log_display})"
    );
    let re_encoded = encode_fmt_edition_1(&decoded_ed).expect("re-encode TX Synthetic");
    assert_eq!(
        re_encoded, disk_toml,
        "round-trip encode(decode(disk)) must be byte-identical (log: {log_display})"
    );

    // 4. Simulated `fdcare rules show --jur US-TX --topic preneed` on EditionSet.
    let set = EditionSet::from_editions(vec![decoded_ed]).expect("build EditionSet");
    let tx = Jurisdiction::parse("US-TX").unwrap();
    let topic = LawTopic::parse("preneed").unwrap();
    let as_of = d(2026, 6, 15);
    let active_ed = set.resolve(&tx, &topic, as_of).expect("resolve TX preneed");
    let show_card = active_ed.show_summary().expect("render show summary");
    assert_eq!(show_card.edition_id, TX_SYNTHETIC_EDITION_ID);
    assert_eq!(show_card.verification, "Synthetic");
    assert_eq!(show_card.jurisdiction, "US-TX");
    assert_eq!(show_card.topic, "preneed");
    assert_eq!(show_card.kernel.as_deref(), Some(TX_PRENEED_KERNEL_ID));
    assert!(show_card.kat_ids.contains(&"KAT-DC-08".to_owned()));
    assert!(show_card.kat_ids.contains(&"KAT-DC-09".to_owned()));
    assert!(show_card.kat_ids.contains(&"KAT-DC-34".to_owned()));

    let mut sink = VecLawTraceSink::new();
    let sim = WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("W-SIM-EDITION-TX-01").unwrap(),
    );
    let shadow = WorldRef::new(
        WorldKind::Shadow,
        WorldInstance::mint("W-SHD-EDITION-TX-01").unwrap(),
    );
    let replay = WorldRef::new(
        WorldKind::Replay,
        WorldInstance::mint("W-REP-EDITION-TX-01").unwrap(),
    );
    let real = WorldRef::new(
        WorldKind::Real,
        WorldInstance::mint("W-REAL-EDITION-TX-01").unwrap(),
    );

    // 5. Run KAT-DC-08 ($9,300), KAT-DC-09 ($1,800), and KAT-DC-34 ($10,600) in Sim twice
    //    to prove exact cent values AND bitwise digest reproducibility.
    let run_sim =
        |query, ctl: &mut KernelCtl<'_>, sink: &mut VecLawTraceSink| match evaluate_tx_preneed(
            active_ed, &sim, &query, ctl, sink,
        )
        .expect("Sim eval succeeds")
        {
            TxPreneedEvaluation::Computed(c) => c,
            other => panic!("expected Computed in Sim, got {other:?} (log: {log_display})"),
        };

    let kat08_a = run_sim(kat_dc_08_query(as_of), &mut ctl, &mut sink);
    let kat08_b = run_sim(kat_dc_08_query(as_of), &mut ctl, &mut sink);
    assert_eq!(
        kat08_a.output_digest, kat08_b.output_digest,
        "log: {log_display}"
    );
    assert_eq!(
        kat08_a.verification_label, "Synthetic",
        "log: {log_display}"
    );
    assert_eq!(
        kat08_a.total_deposited.mantissa(),
        900_000,
        "log: {log_display}"
    );
    assert_eq!(
        kat08_a.total_retained.mantissa(),
        100_000,
        "log: {log_display}"
    );
    assert_eq!(
        kat08_a.refund.mantissa(),
        930_000,
        "KAT-DC-08 must be $9,300.00 (log: {log_display})"
    );
    assert_eq!(kat08_a.refund.to_decimal_string(), "9300.00");

    let kat09_a = run_sim(kat_dc_09_query(as_of), &mut ctl, &mut sink);
    let kat09_b = run_sim(kat_dc_09_query(as_of), &mut ctl, &mut sink);
    assert_eq!(
        kat09_a.output_digest, kat09_b.output_digest,
        "log: {log_display}"
    );
    assert_eq!(
        kat09_a.verification_label, "Synthetic",
        "log: {log_display}"
    );
    assert_eq!(kat09_a.schedule[0].retained.mantissa(), 50_000);
    assert_eq!(kat09_a.schedule[1].retained.mantissa(), 25_000);
    assert_eq!(kat09_a.schedule[2].retained.mantissa(), 25_000);
    assert_eq!(
        kat09_a.refund.mantissa(),
        180_000,
        "KAT-DC-09 must be $1,800.00 (log: {log_display})"
    );
    assert_eq!(kat09_a.refund.to_decimal_string(), "1800.00");
    assert_eq!(kat09_a.seller_funded.mantissa(), 80_000);

    let kat34 = run_sim(kat_dc_34_query(as_of), &mut ctl, &mut sink);
    assert_eq!(
        kat34.refund.mantissa(),
        1_060_000,
        "KAT-DC-34 must be $10,600.00 (log: {log_display})"
    );

    // Verify all embedded KAT receipts in the disk edition.
    let kat_check = verify_tx_preneed_kats(active_ed, as_of, &mut ctl, &mut sink)
        .expect("embedded KAT receipts must verify bit-exact");
    assert_eq!(kat_check.len(), 3, "log: {log_display}");

    // 6. Non-Sim queries: Shadow and Replay render Indeterminate with verifier-route fix text;
    //    Real refuses 325; date outside verified_to refuses 114 (exit 6).
    let shadow_eval = evaluate_tx_preneed(
        active_ed,
        &shadow,
        &kat_dc_08_query(as_of),
        &mut ctl,
        &mut sink,
    )
    .expect("Shadow query on Synthetic renders Indeterminate");
    let (shadow_label, shadow_fix) = match shadow_eval {
        TxPreneedEvaluation::Indeterminate {
            verification_label,
            reason,
            fix,
            ..
        } => {
            assert_eq!(verification_label, "Synthetic", "log: {log_display}");
            assert!(
                matches!(
                    reason,
                    CoverageGap::WorldNotAdmitted {
                        world: WorldKind::Shadow,
                        ..
                    }
                ),
                "log: {log_display}"
            );
            assert!(
                fix.contains(VERIFIER_ROUTE_FIX_TEXT),
                "Shadow Indeterminate must carry verifier-route fix text (log: {log_display})"
            );
            (verification_label, fix)
        }
        TxPreneedEvaluation::Computed(c) => {
            panic!("Shadow must never compute Synthetic edition, got {c:?} (log: {log_display})")
        }
    };

    let replay_eval = evaluate_tx_preneed(
        active_ed,
        &replay,
        &kat_dc_08_query(as_of),
        &mut ctl,
        &mut sink,
    )
    .expect("Replay query on Synthetic renders Indeterminate");
    assert!(matches!(
        replay_eval,
        TxPreneedEvaluation::Indeterminate { .. }
    ));

    let real_err = evaluate_tx_preneed(
        active_ed,
        &real,
        &kat_dc_08_query(as_of),
        &mut ctl,
        &mut sink,
    )
    .expect_err("Real world must refuse 325");
    assert_eq!(real_err.code(), 325, "log: {log_display}");
    assert_eq!(real_err.exit_code(), 7, "log: {log_display}");

    let stale_err = evaluate_tx_preneed(
        active_ed,
        &sim,
        &kat_dc_08_query(d(2027, 2, 1)),
        &mut ctl,
        &mut sink,
    )
    .expect_err("date outside verified_to must refuse 114");
    assert_eq!(stale_err.code(), 114, "log: {log_display}");
    assert_eq!(stale_err.exit_code(), 6, "log: {log_display}");

    // 7. Write structured non-PII `schema_version = 1` JSONL to target/test-logs/edition-tx.jsonl.
    let mut lines: Vec<String> = sink
        .events
        .iter()
        .enumerate()
        .map(|(i, ev)| {
            ev.to_jsonl(
                i,
                "e2e:edition-tx",
                "cargo test -p fdcare-law --test edition_tx_e2e",
            )
        })
        .collect();
    let ed_digest = edition_canonical_digest(active_ed).unwrap().to_hex();
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"e2e:edition-tx\",\"bead\":\"fdc-program-upi.1.48\",\"edition_id\":\"{}\",\"edition_digest\":\"{}\",\"verification\":\"{}\",\"kernel_id\":\"{}\",\"kat_dc_08_cents\":{},\"kat_dc_08_usd\":\"{}\",\"kat_dc_08_digest\":\"{}\",\"kat_dc_09_cents\":{},\"kat_dc_09_usd\":\"{}\",\"kat_dc_09_digest\":\"{}\",\"kat_dc_34_cents\":{},\"shadow_outcome\":\"Indeterminate\",\"shadow_verification\":\"{}\",\"shadow_fix\":\"{}\",\"total_events\":{},\"result\":\"pass\"}}",
        show_card.edition_id,
        ed_digest,
        show_card.verification,
        TX_PRENEED_KERNEL_ID,
        kat08_a.refund.mantissa(),
        kat08_a.refund.to_decimal_string(),
        kat08_a.output_digest.to_hex(),
        kat09_a.refund.mantissa(),
        kat09_a.refund.to_decimal_string(),
        kat09_a.output_digest.to_hex(),
        kat34.refund.mantissa(),
        shadow_label,
        shadow_fix.replace('"', "\\\""),
        sink.events.len(),
    ));
    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload).unwrap_or_else(|e| panic!("failed writing {log_display}: {e}"));

    assert!(payload.contains("\"verification\":\"Synthetic\""));
    assert!(payload.contains("\"kat_dc_08_usd\":\"9300.00\""));
    assert!(payload.contains("\"kat_dc_09_usd\":\"1800.00\""));
    assert!(payload.contains("\"shadow_outcome\":\"Indeterminate\""));
    assert!(payload.contains(VERIFIER_ROUTE_FIX_TEXT));
}
