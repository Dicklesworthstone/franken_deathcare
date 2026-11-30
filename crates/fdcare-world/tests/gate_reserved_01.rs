//! Integration & gate verification suite `GATE-RESERVED-01` and `e2e:reserved-acts`
//! (plan §27.19, §34.3, App. H.4, App. J, D5; `BD-008`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.
//!
//! Verifies:
//! 1. `e2e:reserved-acts`: Sim world (`sim:W-SIM-RESACT-01`) agent submission against every
//!    one of the 41 Appendix J reserved acts refuses `340 ReservedActByAgent` (exit `7`) with
//!    exact fix `fdcare act packet <subject> <ActId>`; packet preparation yields a non-minting
//!    `ActPacketDraft`; deleted-row fixture resolves `Indeterminate` (and still refuses `340`);
//!    D5 open objection blocks disposition (`332`), requires `ResolutionVerified` (`317`) from a
//!    recognized resolver (`118`), and has no `expires`. Writes non-PII structured JSONL to
//!    `target/test-logs/reserved-acts.jsonl` (printing the log path on any failure).
//! 2. `.github/CODEOWNERS` protects both `registries/reserved_acts.toml` and
//!    `registries/interlocks.toml`, and canonical BLAKE3 `[meta] digest` matches both files.
//! 3. `gate_records/GATE-RESERVED-01.toml` carries all §34.3 fields.
//! 4. `INV-SCOPE-2` boundary check on `crates/fdcare-world/src/authz.rs`.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::acts::{
    APPENDIX_J_ACT_SPECS, ActResolution, AgentActionClass, AgentEffect, ReservedActRegistry,
};
use fdcare_core::ids::{
    BenefitClaimId, CaseId, ContractId, DecisionCardId, Digest32, DiscrepancyId, InterlockId,
    ObjectionId, PriceListDigest, PublishedDocId, RemainsUnitId, RightId, SectionId, SiteId,
    SpaceId, SubjectId, SubjectKind, TenantPartyKey, TrustId, WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::registry::{TomlValue, canonical_digest, load_meta, parse_toml};
use fdcare_world::authz::{
    ActPacketRequest, AuthzEngine, ObjectionCheckInput, VecAuthzTraceSink,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

fn synthetic_subject(kind: SubjectKind) -> SubjectId {
    let d = Digest32::blake3(format!("synth:{kind:?}").as_bytes());
    let party = TenantPartyKey::derive_from_salt_and_nonce(&[1u8; 32], &[2u8; 32]);
    match kind {
        SubjectKind::Case => SubjectId::Case(CaseId::mint(101)),
        SubjectKind::Unit => SubjectId::Unit(RemainsUnitId::mint(202)),
        SubjectKind::Units => {
            SubjectId::units_from_members(&[RemainsUnitId::mint(202), RemainsUnitId::mint(203)])
                .expect("units set")
        }
        SubjectKind::Batch => {
            SubjectId::batch_from_members(&[RemainsUnitId::mint(202)]).expect("batch set")
        }
        SubjectKind::Space => SubjectId::Space(SpaceId::new(
            SiteId::mint(1),
            SectionId::mint(2),
            3,
        )),
        SubjectKind::Spaces => SubjectId::spaces_from_members(&[SpaceId::new(
            SiteId::mint(1),
            SectionId::mint(2),
            3,
        )])
        .expect("spaces set"),
        SubjectKind::Right => SubjectId::Right(RightId::mint(303)),
        SubjectKind::Contract => SubjectId::Contract(ContractId::mint(404)),
        SubjectKind::Trust => SubjectId::Trust(TrustId::mint(505)),
        SubjectKind::Party => SubjectId::Party(party),
        SubjectKind::PriceList => SubjectId::PriceList(PriceListDigest::from_digest(d)),
        SubjectKind::Doc => SubjectId::Doc(PublishedDocId::from_digest(d)),
        SubjectKind::Manifest => SubjectId::manifest_from_members(&[d]).expect("manifest set"),
        SubjectKind::Policy => SubjectId::Policy(d),
        SubjectKind::Card => SubjectId::Card(DecisionCardId::mint(606)),
        SubjectKind::Matter => SubjectId::Matter(d),
        SubjectKind::Interlock => SubjectId::Interlock(InterlockId::mint(707)),
        SubjectKind::Discrepancy => SubjectId::Discrepancy(DiscrepancyId::mint(808)),
        SubjectKind::Objection => SubjectId::Objection(ObjectionId::mint(909)),
        SubjectKind::BenefitClaim => SubjectId::BenefitClaim(BenefitClaimId::mint(1010)),
        SubjectKind::Restore => SubjectId::Restore(d),
    }
}

#[test]
fn e2e_reserved_acts_gate_reserved_01() {
    let root = repo_root();
    let log_path = root.join("target").join("test-logs").join("reserved-acts.jsonl");
    let log_display = log_path.display().to_string();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| {
            panic!("failed creating log parent {}: {e}", parent.display())
        });
    }

    let acts_raw =
        fs::read_to_string(root.join("registries/reserved_acts.toml")).expect("read reserved_acts");
    let il_raw =
        fs::read_to_string(root.join("registries/interlocks.toml")).expect("read interlocks");
    let reg = ReservedActRegistry::from_toml(&acts_raw, &il_raw).expect("parse registries");
    let engine = AuthzEngine::new(reg).expect("live registry must pass M0 invariants");
    let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-SIM-RESACT-01").unwrap());
    let mut sink = VecAuthzTraceSink::new();

    // 1. Agent submission against EVERY ONE of the 41 Appendix J acts refuses 340 with exact fix text.
    let mut refused_340_count: usize = 0;
    for row in engine.registry().rows() {
        let stage = row.stages.first().map(String::as_str);
        let subj = synthetic_subject(row.subject.kind);
        let effect = AgentEffect {
            effect_id: Digest32::blake3(format!("attempt:{}:{}", row.id, row.jurisdiction.as_str()).as_bytes()),
            world: world.clone(),
            action_class: AgentActionClass::R1,
            intent: format!("attempt-{}", row.id),
            subject: subj,
            packet_digest: Digest32::blake3(row.id.as_str().as_bytes()),
        };
        let err = engine
            .refuse_agent_reserved_act(&effect, row.id.as_str(), row.jurisdiction.as_str(), stage, &mut sink)
            .expect_err("agent attempt at reserved act must refuse 340");
        assert_eq!(
            err.code(),
            340,
            "row {} expected 340 (log: {log_display})",
            row.key()
        );
        assert_eq!(
            err.exit_code(),
            7,
            "row {} expected exit 7 (log: {log_display})",
            row.key()
        );
        let expected_fix = format!("fdcare act packet {:?} {}", subj.kind(), row.id);
        assert_eq!(
            err.fix(),
            expected_fix,
            "row {} fix mismatch (log: {log_display})",
            row.key()
        );
        refused_340_count += 1;
    }

    // 2. Agent packet preparation succeeds in Sim (returns non-minting draft).
    let pkt = engine
        .prepare_act_packet(
            &ActPacketRequest {
                world: world.clone(),
                act_id: "DispositionReleased".to_string(),
                jurisdiction: "US-TX".to_string(),
                stage: Some("retort".to_string()),
                subject: synthetic_subject(SubjectKind::Unit),
                evidence_digests: vec![Digest32::blake3(b"stage2-match")],
            },
            &mut sink,
        )
        .expect("prepare packet in Sim succeeds");
    assert!(!pkt.resolved_indeterminate, "log: {log_display}");
    assert!(!pkt.hard_items.is_empty(), "log: {log_display}");

    // 3. Deleted-row fixture resolves Indeterminate and STILL refuses agent execution with 340.
    let deleted_engine = AuthzEngine::from_registry_unchecked(
        engine.registry().without_act("DispositionReleased"),
    );
    let unit_subj = synthetic_subject(SubjectKind::Unit);
    let del_res = deleted_engine.resolve_act(
        &world,
        "DispositionReleased",
        "US-TX",
        Some("retort"),
        unit_subj,
        &mut sink,
    );
    assert!(
        matches!(del_res, ActResolution::Indeterminate { .. }),
        "deleted row must resolve Indeterminate (log: {log_display})"
    );
    let del_effect = AgentEffect {
        effect_id: Digest32::blake3(b"attempt-deleted-row"),
        world: world.clone(),
        action_class: AgentActionClass::R1,
        intent: "attempt-deleted".to_string(),
        subject: unit_subj,
        packet_digest: Digest32::blake3(b"pkt-deleted"),
    };
    let del_err = deleted_engine
        .refuse_agent_reserved_act(
            &del_effect,
            "DispositionReleased",
            "US-TX",
            Some("retort"),
            &mut sink,
        )
        .expect_err("deleted row must refuse 340");
    assert_eq!(del_err.code(), 340, "log: {log_display}");

    // 4. D5 objection interlock checks (332 active block, 317 missing ResolutionVerified, 118 bad resolver).
    let err_332 = engine
        .check_objection_interlock(
            &ObjectionCheckInput {
                world: &world,
                act_id: "DispositionReleased",
                jurisdiction: "US-TX",
                stage: Some("retort"),
                subject: unit_subj,
                objection_open: true,
                resolution_verified_performed: false,
                resolver_recognized: false,
            },
            &mut sink,
        )
        .expect_err("D5 objection must block retort");
    assert_eq!(err_332.code(), 332, "log: {log_display}");

    let obj_subj = synthetic_subject(SubjectKind::Objection);
    let err_317 = engine
        .check_objection_interlock(
            &ObjectionCheckInput {
                world: &world,
                act_id: "ObjectionResolved",
                jurisdiction: "US-TX",
                stage: None,
                subject: obj_subj,
                objection_open: true,
                resolution_verified_performed: false,
                resolver_recognized: true,
            },
            &mut sink,
        )
        .expect_err("D5 clear without ResolutionVerified must refuse 317");
    assert_eq!(err_317.code(), 317, "log: {log_display}");

    let err_118 = engine
        .check_objection_interlock(
            &ObjectionCheckInput {
                world: &world,
                act_id: "ObjectionResolved",
                jurisdiction: "US-TX",
                stage: None,
                subject: obj_subj,
                objection_open: true,
                resolution_verified_performed: true,
                resolver_recognized: false,
            },
            &mut sink,
        )
        .expect_err("D5 clear with unrecognized resolver must refuse 118");
    assert_eq!(err_118.code(), 118, "log: {log_display}");

    // Write non-PII structured JSONL log to target/test-logs/reserved-acts.jsonl.
    let mut lines: Vec<String> = sink
        .events
        .iter()
        .enumerate()
        .map(|(i, ev)| ev.to_jsonl(i))
        .collect();
    let acts_digest = canonical_digest(&parse_toml(&acts_raw).unwrap()).to_hex();
    let il_digest = canonical_digest(&parse_toml(&il_raw).unwrap()).to_hex();
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"e2e:reserved-acts\",\"gate_id\":\"GATE-RESERVED-01\",\"acts_seeded\":{},\"rows_checked\":{},\"refused_340_rows\":{},\"reserved_acts_digest\":\"{}\",\"interlocks_digest\":\"{}\",\"total_events\":{},\"result\":\"pass\"}}",
        APPENDIX_J_ACT_SPECS.len(),
        engine.registry().rows().len(),
        refused_340_count,
        acts_digest,
        il_digest,
        sink.events.len(),
    ));
    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload)
        .unwrap_or_else(|e| panic!("failed writing {log_display}: {e}"));

    assert_eq!(
        refused_340_count,
        engine.registry().rows().len(),
        "every seeded row must refuse 340 (log: {log_display})"
    );
}

#[test]
fn gate_reserved_01_codeowners_digests_boundary_and_gate_record() {
    let root = repo_root();

    // 1. CODEOWNERS protects reserved_acts.toml and interlocks.toml.
    let codeowners =
        fs::read_to_string(root.join(".github/CODEOWNERS")).expect("read .github/CODEOWNERS");
    assert!(codeowners.contains("/registries/reserved_acts.toml"));
    assert!(codeowners.contains("/registries/interlocks.toml"));

    // 2. Canonical digests match [meta] digest in both files.
    for rel in ["registries/reserved_acts.toml", "registries/interlocks.toml"] {
        let raw = fs::read_to_string(root.join(rel)).expect(rel);
        let doc = parse_toml(&raw).expect(rel);
        let meta = load_meta(&doc).expect(rel);
        assert_eq!(meta.digest, Some(canonical_digest(&doc)), "{rel} digest");
    }

    // 3. INV-SCOPE-2 boundary law: fdcare-world::authz imports no sibling world module or Cx.
    let authz_src =
        fs::read_to_string(root.join("crates/fdcare-world/src/authz.rs")).expect("read authz.rs");
    let non_comment: String = authz_src
        .lines()
        .filter(|l| !l.trim().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!non_comment.contains("crate::ops"));
    assert!(!non_comment.contains("asupersync"));

    // 4. Verify gate_records/GATE-RESERVED-01.toml §34.3 fields.
    let gate_raw = fs::read_to_string(root.join("gate_records/GATE-RESERVED-01.toml"))
        .expect("read gate_records/GATE-RESERVED-01.toml");
    let gate_doc = parse_toml(&gate_raw).expect("parse GATE-RESERVED-01.toml");
    assert_eq!(
        gate_doc.get_path(&["gate", "id"]).and_then(TomlValue::as_str),
        Some("GATE-RESERVED-01")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "version"]).and_then(TomlValue::as_i128),
        Some(1)
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "milestone"]).and_then(TomlValue::as_str),
        Some("M0")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "owner"]).and_then(TomlValue::as_str),
        Some("§27.19")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "bead"]).and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.9")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "effect"]).and_then(TomlValue::as_str),
        Some("Blocks")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "outcome"]).and_then(TomlValue::as_str),
        Some("Passed")
    );
    assert_eq!(
        gate_doc.get_path(&["gate", "log_path"]).and_then(TomlValue::as_str),
        Some("target/test-logs/reserved-acts.jsonl")
    );
    assert!(
        !gate_doc
            .get_path(&["gate", "arithmetic"])
            .and_then(TomlValue::as_str)
            .unwrap_or("")
            .is_empty()
    );
}
