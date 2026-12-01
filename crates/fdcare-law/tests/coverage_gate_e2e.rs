//! Real-registry E2E & gate verification suite for BD-048 (`L3 coverage map; no row => Indeterminate`,
//! `GATE-RESERVED-01` M0 clause, `e2e:law-coverage` -> `target/test-logs/law-coverage.jsonl`).

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use fdcare_core::acts::HumanId;
use fdcare_core::ids::{Digest32, WorldInstance, WorldKind, WorldRef};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    CoverageGap, CoverageKey, CoverageMap, EditionSet, EvidenceRef, Jurisdiction, LawTopic,
    NullLawTraceSink, RESERVED_ACTS_TOPIC, RegistryDiffSignature, ReqOutcome, ReservedLawRegistry,
    ReservedRegistryDiff, SignoffRole, VecLawTraceSink, approve_registry_diff,
    audit_basis_and_persona_rows, audit_uncl_not_legal_cited, decode_fmt_edition_1,
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("crates/fdcare-law lives two levels under repo root")
        .to_path_buf()
}

#[test]
fn e2e_law_coverage_and_gate_reserved_01_live_registries_and_planted_negatives() {
    let root = repo_root();
    let log_dir = root.join("target").join("test-logs");
    fs::create_dir_all(&log_dir).expect("create target/test-logs");
    let log_path = log_dir.join("law-coverage.jsonl");

    let tx_paths = [
        "registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml",
        "registries/editions/US-TX/holding/tx-holding-2026-assumed.toml",
        "registries/editions/US-TX/waiting/tx-waiting-2026-synth.toml",
        "registries/editions/US-TX/signers/tx-signers-2026-synth.toml",
    ];
    let mut tx_editions = Vec::with_capacity(tx_paths.len());
    for rel in tx_paths {
        let raw = fs::read_to_string(root.join(rel))
            .unwrap_or_else(|e| panic!("read live TX edition {rel}: {e}"));
        let ed = decode_fmt_edition_1(&raw)
            .unwrap_or_else(|e| panic!("decode live TX edition {rel}: {e}"));
        tx_editions.push(ed);
    }
    let acts_raw = fs::read_to_string(root.join("registries/reserved_acts.toml"))
        .expect("read live registries/reserved_acts.toml");
    let il_raw = fs::read_to_string(root.join("registries/interlocks.toml"))
        .expect("read live registries/interlocks.toml");

    let editions = EditionSet::from_editions(tx_editions).expect("EditionSet");

    let mut trace = VecLawTraceSink::new();
    let audit = ReservedLawRegistry::validate_m0_gate(&acts_raw, &il_raw, &mut trace)
        .unwrap_or_else(|errs| {
            panic!(
                "GATE-RESERVED-01 M0 audit failed (log={}): {errs:#?}",
                log_path.display()
            )
        });
    assert_eq!(audit.appendix_j_acts_covered, 41);
    assert_eq!(audit.total_rows, 50);
    assert_eq!(audit.rows_with_valid_basis, 50);
    assert_eq!(audit.rows_with_valid_persona, 50);
    assert_eq!(audit.uncl_legal_cited_violations, 0);

    let reserved =
        ReservedLawRegistry::from_toml(&acts_raw, &il_raw).expect("load ReservedLawRegistry");
    let map = CoverageMap::build_from_registries(&editions, &reserved, &mut trace)
        .expect("build live CoverageMap from registries");
    assert_eq!(map.len(), 65);

    // 1. Published `registries/coverage.toml` must match deterministic generation byte-for-byte.
    let cov_path = root.join("registries/coverage.toml");
    let on_disk_cov = fs::read_to_string(&cov_path).unwrap_or_else(|e| {
        panic!(
            "missing published registries/coverage.toml (log={}): {e}",
            log_path.display()
        )
    });
    let parsed_cov = CoverageMap::from_toml(&on_disk_cov).unwrap_or_else(|e| {
        panic!(
            "failed to parse published registries/coverage.toml (log={}): {e}",
            log_path.display()
        )
    });
    assert_eq!(
        parsed_cov.digest(),
        map.digest(),
        "published registries/coverage.toml digest diverges from live registries (log={})",
        log_path.display()
    );
    assert_eq!(
        on_disk_cov,
        map.to_canonical_toml(),
        "published registries/coverage.toml must match canonical generation byte-for-byte (log={})",
        log_path.display()
    );

    let tx = Jurisdiction::parse("US-TX").unwrap();
    let preneed = LawTopic::parse("preneed").unwrap();
    let res_topic = LawTopic::parse(RESERVED_ACTS_TOPIC).unwrap();
    let sim = WorldRef::new(WorldKind::Sim, WorldInstance::mint("sim-cov-e2e").unwrap());
    let shadow = WorldRef::new(
        WorldKind::Shadow,
        WorldInstance::mint("shadow-cov-e2e").unwrap(),
    );
    let real = WorldRef::new(
        WorldKind::Real,
        WorldInstance::mint("real-cov-e2e").unwrap(),
    );
    let date = CivilDate::new(2026, 6, 15).unwrap();
    let ev = EvidenceRef::new(Digest32::blake3(b"bd-048-e2e-evidence")).unwrap();

    // 2. Planted missing row -> Indeterminate (never Met / NotMet).
    let comp_key = CoverageKey::new(
        tx.clone(),
        preneed.clone(),
        "preneed_retention_deposit_cancellation",
    )
    .unwrap();
    let pruned_comp = map.without_row(&comp_key);
    let del_comp_out = pruned_comp
        .evaluate_requirement(
            &tx,
            &preneed,
            "preneed_retention_deposit_cancellation",
            date,
            &sim,
            Some(true),
            Some(ev),
            &mut trace,
        )
        .expect("deleted computable row resolves Indeterminate");
    assert!(del_comp_out.is_indeterminate());

    // 3. Planted deleted reserved row -> transitions from Reserved to IndeterminateReserved.
    let present_res_lookup =
        reserved.resolve_for_law("DispositionReleased", &tx, Some("retort"), &mut trace);
    assert!(present_res_lookup.is_reserved());
    assert!(!present_res_lookup.is_indeterminate());
    let pruned_res = reserved.without_act("DispositionReleased");
    let del_res_lookup =
        pruned_res.resolve_for_law("DispositionReleased", &tx, Some("retort"), &mut trace);
    assert!(del_res_lookup.is_reserved());
    assert!(del_res_lookup.is_indeterminate());

    // 4. 2,000-trial Philox4x32-10 random subset deletion property over the real coverage map.
    let all_keys = map.keys();
    let key_pair = [0x4644_4334u32, 0x0048_00E2u32];
    let mut null_sink = NullLawTraceSink;
    let mut total_deleted_checks = 0usize;
    for trial in 0u32..2_000u32 {
        let mut deleted = BTreeSet::new();
        let mode = trial % 4;
        if mode == 0 {
            let pick = (philox4x32_10([trial, 0, 0, 0], key_pair)[0] as usize) % all_keys.len();
            deleted.insert(all_keys[pick].clone());
        } else {
            let threshold = match mode {
                1 => u32::MAX / 4,
                2 => u32::MAX / 2,
                _ => (u32::MAX / 4) * 3,
            };
            for (idx, k) in all_keys.iter().enumerate() {
                let block = philox4x32_10([trial, (idx / 4) as u32, mode, 0], key_pair);
                if block[idx % 4] < threshold {
                    deleted.insert(k.clone());
                }
            }
            if deleted.is_empty() {
                deleted.insert(all_keys[(trial as usize) % all_keys.len()].clone());
            }
        }
        let pruned = map.without_rows(&deleted);
        for k in &deleted {
            let out = pruned
                .evaluate_requirement(
                    &k.jurisdiction,
                    &k.topic,
                    &k.aspect,
                    date,
                    &sim,
                    Some(true),
                    Some(ev),
                    &mut null_sink,
                )
                .expect("deleted key evaluates to Indeterminate");
            assert!(
                out.is_indeterminate() && !out.is_met() && !out.is_not_met(),
                "deleted key {} in trial {trial} must never yield Met/NotMet (log={})",
                k.canonical_row_id(),
                log_path.display()
            );
            total_deleted_checks += 1;
        }
    }

    // 5. Unknown jurisdiction -> Indeterminate with reason & 113 on effect guard.
    let wy = Jurisdiction::parse("US-WY").unwrap();
    let wy_res = map
        .resolve_aspect(
            &wy,
            &preneed,
            "preneed_retention_deposit_cancellation",
            date,
            &sim,
            &mut trace,
        )
        .expect("unknown jur resolves Indeterminate");
    assert_eq!(
        wy_res.coverage_gap(),
        Some(&CoverageGap::JurisdictionUnsupported)
    );
    assert!(
        wy_res
            .fix
            .as_deref()
            .is_some_and(|f| f.contains("coverage map"))
    );
    assert_eq!(
        map.require_supported_jurisdiction(&wy, &mut trace)
            .unwrap_err()
            .code(),
        113
    );

    // 6. ReqOutcome::Met requires non-zero EvidenceRef (205 otherwise).
    assert_eq!(ReqOutcome::met(None).unwrap_err().code(), 205);
    assert_eq!(
        ReqOutcome::met(Some(EvidenceRef(Digest32::from_bytes([0u8; 32]))))
            .unwrap_err()
            .code(),
        205
    );
    assert_eq!(
        map.evaluate_requirement(
            &tx,
            &preneed,
            "preneed_retention_deposit_cancellation",
            date,
            &sim,
            Some(true),
            None,
            &mut trace,
        )
        .unwrap_err()
        .code(),
        205
    );

    // 7. UNCL + LegalCited -> 526; missing basis -> 526; missing persona -> 636.
    let planted_uncl = acts_raw
        .replacen(
            "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }",
            "basis = { kind = \"LegalCited\", edition = \"US-TX-PRENEED-2026-SYNTH\" }",
            1,
        )
        .replacen(
            "legal_status = \"Indeterminate\"",
            "legal_status = \"Uncl\"",
            1,
        );
    assert_eq!(
        audit_uncl_not_legal_cited(&planted_uncl).unwrap_err()[0].code(),
        526
    );
    let no_basis = acts_raw.replacen(
        "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }\n",
        "",
        1,
    );
    assert_eq!(
        audit_basis_and_persona_rows(&no_basis).unwrap_err()[0].code(),
        526
    );
    let no_persona = acts_raw.replacen("persona = \"prompt-careful\"\n", "", 1);
    assert_eq!(
        audit_basis_and_persona_rows(&no_persona).unwrap_err()[0].code(),
        636
    );

    // 8. Registry diff requires distinct §24 law lead + §27 owner (317 single / 318 SoD / ok dual).
    let modified_acts = acts_raw.replacen(
        "persona = \"prompt-careful\"",
        "persona = \"deliberate-careful\"",
        1,
    );
    let diff = ReservedRegistryDiff::compute(&acts_raw, &modified_acts).expect("compute diff");
    let ts = DcInstant::from_micros(1_767_225_600_000_000);
    let lead_sig = RegistryDiffSignature {
        signer: HumanId::mint(24),
        role: SignoffRole::LawLead,
        diff_digest: diff.diff_digest,
        signed_at: ts,
    };
    let owner_sig = RegistryDiffSignature {
        signer: HumanId::mint(27),
        role: SignoffRole::ReservedActOwner,
        diff_digest: diff.diff_digest,
        signed_at: ts,
    };
    assert_eq!(
        approve_registry_diff(
            diff.clone(),
            &modified_acts,
            &il_raw,
            std::slice::from_ref(&lead_sig),
            &mut trace
        )
        .unwrap_err()
        .code(),
        317
    );
    assert_eq!(
        approve_registry_diff(
            diff.clone(),
            &modified_acts,
            &il_raw,
            &[
                lead_sig.clone(),
                RegistryDiffSignature {
                    signer: HumanId::mint(24),
                    role: SignoffRole::ReservedActOwner,
                    diff_digest: diff.diff_digest,
                    signed_at: ts,
                }
            ],
            &mut trace
        )
        .unwrap_err()
        .code(),
        318
    );
    approve_registry_diff(
        diff,
        &modified_acts,
        &il_raw,
        &[lead_sig, owner_sig],
        &mut trace,
    )
    .expect("distinct §24 law lead + §27 owner approved");

    // 9. Shadow degrades Synthetic to Indeterminate; Real refuses 325; reserved row never Met.
    let shadow_out = map
        .evaluate_requirement(
            &tx,
            &preneed,
            "preneed_retention_deposit_cancellation",
            date,
            &shadow,
            Some(true),
            Some(ev),
            &mut trace,
        )
        .expect("Shadow Synthetic Indeterminate");
    assert!(shadow_out.is_indeterminate());
    assert_eq!(
        map.resolve_aspect(
            &tx,
            &preneed,
            "preneed_retention_deposit_cancellation",
            date,
            &real,
            &mut trace
        )
        .unwrap_err()
        .code(),
        325
    );
    let res_out = map
        .evaluate_requirement(
            &tx,
            &res_topic,
            "RefundApproved",
            date,
            &sim,
            Some(true),
            Some(ev),
            &mut trace,
        )
        .expect("Reserved row Indeterminate(ReservedActRequired)");
    assert!(matches!(
        res_out.coverage_gap(),
        Some(CoverageGap::ReservedActRequired { act_id }) if act_id == "RefundApproved"
    ));

    // 10. Write deterministic JSONL log to `target/test-logs/law-coverage.jsonl`.
    let mut lines = Vec::with_capacity(trace.events.len() + 1);
    let mut log_hasher = Blake3::new();
    for (idx, ev_rec) in trace.events.iter().enumerate() {
        let line = ev_rec.to_jsonl(idx, "e2e:law-coverage", "fdcare-law::coverage");
        log_hasher.update(line.as_bytes());
        log_hasher.update(b"\n");
        lines.push(line);
    }
    let log_digest = Digest32::from_bytes(log_hasher.finalize().0).to_hex();
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"e2e:law-coverage\",\"gate_id\":\"GATE-RESERVED-01\",\"coverage_rows\":{},\"reserved_acts\":{},\"proptest_trials\":2000,\"deleted_checks\":{},\"coverage_digest\":\"{}\",\"reserved_digest\":\"{}\",\"total_events\":{},\"log_digest\":\"{}\",\"result\":\"pass\"}}",
        map.len(),
        audit.appendix_j_acts_covered,
        total_deleted_checks,
        map.digest().to_hex(),
        audit.registry_digest.to_hex(),
        trace.events.len(),
        log_digest,
    ));
    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload).expect("write target/test-logs/law-coverage.jsonl");

    // 11. Verify `gate_records/GATE-RESERVED-01.toml` records BD-048 `[coverage]` alongside BD-008 `[gate]`.
    let gate_raw = fs::read_to_string(root.join("gate_records/GATE-RESERVED-01.toml"))
        .expect("read gate_records/GATE-RESERVED-01.toml");
    let gate_doc = parse_toml(&gate_raw).expect("parse GATE-RESERVED-01.toml");
    assert_eq!(
        gate_doc
            .get_path(&["gate", "id"])
            .and_then(TomlValue::as_str),
        Some("GATE-RESERVED-01")
    );
    assert_eq!(
        gate_doc
            .get_path(&["coverage", "bead"])
            .and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.50")
    );
    assert_eq!(
        gate_doc
            .get_path(&["coverage", "outcome"])
            .and_then(TomlValue::as_str),
        Some("Passed")
    );
    assert_eq!(
        gate_doc
            .get_path(&["coverage", "log_path"])
            .and_then(TomlValue::as_str),
        Some("target/test-logs/law-coverage.jsonl")
    );
    assert_eq!(
        gate_doc
            .get_path(&["coverage", "coverage_digest"])
            .and_then(TomlValue::as_str),
        Some(map.digest().to_hex().as_str()),
        "GATE-RESERVED-01.toml [coverage].coverage_digest must match live registries/coverage.toml (log={})",
        log_path.display()
    );
}
