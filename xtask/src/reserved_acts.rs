//! `GATE-RESERVED-01` M0 linter and `unit:xtask::reserved_acts` test suite
//! (plan §27.19, App. H.4, App. J, D5; `BD-008`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use fdcare_core::acts::{ActsRefusal, ReservedActRegistry};
use fdcare_core::registry::{TomlDocument, canonical_digest, load_meta, parse_toml};

use crate::registries::{RegistryLintFinding, check_registry_owners};

/// Lint parsed `registries/reserved_acts.toml` and `registries/interlocks.toml` ASTs
/// against all `GATE-RESERVED-01` M0, Appendix J.2, C128, and D5 invariants.
pub fn lint_reserved_acts_docs(
    acts_doc: &TomlDocument,
    interlocks_doc: &TomlDocument,
    findings: &mut Vec<RegistryLintFinding>,
) {
    let reg = match ReservedActRegistry::from_documents(acts_doc, interlocks_doc) {
        Ok(r) => r,
        Err(err) => {
            findings.push(refusal_to_finding(&err));
            return;
        }
    };
    if let Err(errs) = reg.validate_m0() {
        for err in errs {
            findings.push(refusal_to_finding(&err));
        }
    }
}

/// Full repository check for `registries/reserved_acts.toml`, `registries/interlocks.toml`,
/// canonical digests, and `.github/CODEOWNERS` human protection.
pub fn check_reserved_acts_repo(repo_root: &Path) -> Result<usize, Vec<RegistryLintFinding>> {
    let mut findings = Vec::new();

    if let Err(mut owner_errs) = check_registry_owners(repo_root) {
        findings.append(&mut owner_errs);
    }

    let acts_path = repo_root.join("registries/reserved_acts.toml");
    let il_path = repo_root.join("registries/interlocks.toml");

    let acts_raw = match fs::read_to_string(&acts_path) {
        Ok(s) => s,
        Err(e) => {
            findings.push(RegistryLintFinding {
                file: "registries/reserved_acts.toml".to_owned(),
                row_id: "-".to_owned(),
                rule: "h4.file.read",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "restore registries/reserved_acts.toml",
                detail: format!("failed to read reserved_acts.toml: {e}"),
            });
            return Err(findings);
        }
    };
    let il_raw = match fs::read_to_string(&il_path) {
        Ok(s) => s,
        Err(e) => {
            findings.push(RegistryLintFinding {
                file: "registries/interlocks.toml".to_owned(),
                row_id: "-".to_owned(),
                rule: "h28.file.read",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "restore registries/interlocks.toml",
                detail: format!("failed to read interlocks.toml: {e}"),
            });
            return Err(findings);
        }
    };

    let acts_doc = parse_toml(&acts_raw).map_err(|e| {
        vec![RegistryLintFinding {
            file: "registries/reserved_acts.toml".to_owned(),
            row_id: "-".to_owned(),
            rule: "h4.toml.parse",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix TOML syntax in registries/reserved_acts.toml",
            detail: e.to_string(),
        }]
    })?;
    let il_doc = parse_toml(&il_raw).map_err(|e| {
        vec![RegistryLintFinding {
            file: "registries/interlocks.toml".to_owned(),
            row_id: "-".to_owned(),
            rule: "h28.toml.parse",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix TOML syntax in registries/interlocks.toml",
            detail: e.to_string(),
        }]
    })?;

    for (file, doc) in [
        ("registries/reserved_acts.toml", &acts_doc),
        ("registries/interlocks.toml", &il_doc),
    ] {
        let computed = canonical_digest(doc);
        match load_meta(doc) {
            Ok(meta) if meta.digest == Some(computed) => {}
            Ok(meta) => findings.push(RegistryLintFinding {
                file: file.to_owned(),
                row_id: "[meta]".to_owned(),
                rule: "h1.meta.digest",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "recompute [meta] digest with `xtask registries digest`",
                detail: format!(
                    "digest mismatch in {file}: recorded {:?}, computed {}",
                    meta.digest.map(|d| d.to_hex()),
                    computed.to_hex()
                ),
            }),
            Err(e) => findings.push(RegistryLintFinding {
                file: file.to_owned(),
                row_id: "[meta]".to_owned(),
                rule: "h1.meta.invalid",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "fix [meta] header",
                detail: e.to_string(),
            }),
        }
    }

    lint_reserved_acts_docs(&acts_doc, &il_doc, &mut findings);

    if findings.is_empty() {
        let count = acts_doc
            .get("act")
            .and_then(|v| v.as_array())
            .map_or(0, <[fdcare_core::registry::TomlValue]>::len);
        Ok(count)
    } else {
        Err(findings)
    }
}

fn refusal_to_finding(err: &ActsRefusal) -> RegistryLintFinding {
    match err {
        ActsRefusal::MissingPersonaAdapter { act_id, detail } => RegistryLintFinding {
            file: "registries/reserved_acts.toml".to_owned(),
            row_id: act_id.clone(),
            rule: "h4.persona.required",
            refusal_code: "FDCARE-REF-636",
            exit_code: 3,
            fix: "declare a non-empty persona class on every reserved-act row",
            detail: detail.clone(),
        },
        ActsRefusal::RegistryIntegrity {
            rule,
            row_key,
            detail,
        } => RegistryLintFinding {
            file: if rule.starts_with("d5.objection") || rule.starts_with("h28.") {
                "registries/interlocks.toml".to_owned()
            } else {
                "registries/reserved_acts.toml".to_owned()
            },
            row_id: row_key.clone(),
            rule,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "repair registries/reserved_acts.toml or registries/interlocks.toml per App. H.4 / J.2",
            detail: detail.clone(),
        },
        other => RegistryLintFinding {
            file: "registries/reserved_acts.toml".to_owned(),
            row_id: "-".to_owned(),
            rule: "h4.validation",
            refusal_code: "FDCARE-REF-526",
            exit_code: i32::from(other.exit_code()),
            fix: "repair reserved-act violation",
            detail: other.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use fdcare_core::acts::{APPENDIX_J_ACT_SPECS, ActResolution, HumanId, RoleSlot};
    use fdcare_core::ids::WorldKind;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .to_path_buf()
    }

    fn read_live_pair() -> (String, String) {
        let root = repo_root();
        let acts = fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read reserved_acts.toml");
        let il = fs::read_to_string(root.join("registries/interlocks.toml"))
            .expect("read interlocks.toml");
        (acts, il)
    }

    #[test]
    fn every_row_parses_41_acts_present_with_doctest_basis_persona_and_sim_ceiling() {
        let root = repo_root();
        let row_count = check_reserved_acts_repo(&root).expect("live repo passes GATE-RESERVED-01");
        assert!(row_count >= 41);

        let (acts_raw, il_raw) = read_live_pair();
        let reg = ReservedActRegistry::from_toml(&acts_raw, &il_raw).expect("parse reg");
        assert_eq!(APPENDIX_J_ACT_SPECS.len(), 41);

        // Verify fdcare-core/src/acts.rs defines a compile-fail doctest marker for every single one of the 41 acts.
        let acts_rs = fs::read_to_string(root.join("crates/fdcare-core/src/acts.rs"))
            .expect("read crates/fdcare-core/src/acts.rs");
        for spec in APPENDIX_J_ACT_SPECS {
            let marker_decl = format!("define_reserved_act_marker!({},", spec.act_id);
            assert!(
                acts_rs.contains(&marker_decl),
                "missing compile-fail doctest marker for Appendix J act '{}'",
                spec.act_id
            );
        }
        assert!(acts_rs.contains("```compile_fail"));

        for row in reg.rows() {
            assert_eq!(row.world_ceiling, WorldKind::Sim);
            assert!(!row.persona.as_str().is_empty());
        }
    }

    #[test]
    fn delete_row_in_temp_copy_resolves_indeterminate() {
        let (acts_raw, il_raw) = read_live_pair();
        // Remove the RestoreReconciled block in an isolated copy.
        let cut = acts_raw
            .find("# Row 41: RestoreReconciled")
            .expect("row 41 header");
        let trimmed = &acts_raw[..cut];
        let reg = ReservedActRegistry::from_toml(trimmed, &il_raw).expect("parse trimmed copy");
        let res = reg.resolve("RestoreReconciled", "US-TX", None);
        assert!(res.is_indeterminate());
        assert!(res.is_reserved());

        let errs = reg.validate_m0().expect_err("deleted row fails completeness");
        assert!(errs.iter().any(|e| matches!(
            e,
            ActsRefusal::RegistryIntegrity {
                rule: "j2.act.missing",
                ..
            }
        )));
    }

    #[test]
    fn uncl_row_citing_legal_cited_rejected_c128() {
        let (acts_raw, il_raw) = read_live_pair();
        let mutated = acts_raw.replacen(
            "jurisdiction = \"CA-ON\"\nstages = []\nsubject = { kind = \"Party\", cardinality = \"One\", scope = \"Tenant\", binding = { authorization = \"SubjectAndPacket\", performance = \"SubjectAndPacket\", observation = \"SubjectOnly\" } }\ndistinct_person_groups = []\nbasis = { kind = \"ConsentMissing\" }",
            "jurisdiction = \"CA-ON\"\nstages = []\nsubject = { kind = \"Party\", cardinality = \"One\", scope = \"Tenant\", binding = { authorization = \"SubjectAndPacket\", performance = \"SubjectAndPacket\", observation = \"SubjectOnly\" } }\ndistinct_person_groups = []\nbasis = { kind = \"LegalCited\", edition = \"CA-ON-UNCL\" }",
            1,
        );
        let acts_doc = parse_toml(&mutated).unwrap();
        let il_doc = parse_toml(&il_raw).unwrap();
        let mut findings = Vec::new();
        lint_reserved_acts_docs(&acts_doc, &il_doc, &mut findings);
        assert!(
            findings.iter().any(|f| f.rule == "c128.uncl_no_legal_cited"),
            "expected c128.uncl_no_legal_cited, got {findings:?}"
        );
    }

    #[test]
    fn missing_persona_refuses_636() {
        let (acts_raw, il_raw) = read_live_pair();
        let mutated = acts_raw.replacen("persona = \"prompt-careful\"", "persona = \"\"", 1);
        let acts_doc = parse_toml(&mutated).unwrap();
        let il_doc = parse_toml(&il_raw).unwrap();
        let mut findings = Vec::new();
        lint_reserved_acts_docs(&acts_doc, &il_doc, &mut findings);
        assert!(
            findings
                .iter()
                .any(|f| f.refusal_code == "FDCARE-REF-636" && f.exit_code == 3),
            "expected FDCARE-REF-636 exit 3, got {findings:?}"
        );
    }

    #[test]
    fn subject_spec_and_distinct_person_groups_agree_with_j2() {
        let (acts_raw, il_raw) = read_live_pair();
        let bad_subj = acts_raw.replacen(
            "id = \"PublishPriceList\"\nrow_number = 10\njurisdiction = \"US-CA\"\nstages = []\nsubject = { kind = \"PriceList\"",
            "id = \"PublishPriceList\"\nrow_number = 10\njurisdiction = \"US-CA\"\nstages = []\nsubject = { kind = \"Case\"",
            1,
        );
        let mut findings = Vec::new();
        lint_reserved_acts_docs(
            &parse_toml(&bad_subj).unwrap(),
            &parse_toml(&il_raw).unwrap(),
            &mut findings,
        );
        assert!(findings.iter().any(|f| f.rule == "j2.subject.kind"));

        let reg = ReservedActRegistry::from_toml(&acts_raw, &il_raw).unwrap();
        let ActResolution::Reserved(transfer) = reg.resolve("CustodyTransfer", "US-TX", Some("give"))
        else {
            panic!("CustodyTransfer row missing");
        };
        let same = BTreeMap::from([
            (RoleSlot::Performer, HumanId::mint(1)),
            (RoleSlot::Countersigner, HumanId::mint(1)),
        ]);
        assert_eq!(
            transfer.check_separation_of_duties(&same).unwrap_err().code(),
            318
        );
    }

    #[test]
    fn objection_interlock_has_no_expires_and_irreversible_rows_list_objection_and_g_irrev() {
        let (acts_raw, il_raw) = read_live_pair();
        let reg = ReservedActRegistry::from_toml(&acts_raw, &il_raw).unwrap();
        let obj = reg
            .objection_interlock()
            .expect("D5 objection interlock present");
        assert!(obj.expires.is_none());
        assert!(!obj.overridable);
        assert_eq!(obj.guard, "G-OBJECTION");

        let with_exp = il_raw.replacen(
            "id = \"objection\"\nguard = \"G-OBJECTION\"",
            "id = \"objection\"\nguard = \"G-OBJECTION\"\nexpires = \"48h\"",
            1,
        );
        let mut findings = Vec::new();
        lint_reserved_acts_docs(
            &parse_toml(&acts_raw).unwrap(),
            &parse_toml(&with_exp).unwrap(),
            &mut findings,
        );
        assert!(findings.iter().any(|f| f.rule == "d5.objection.no_expiry"));

        for row in reg.rows().iter().filter(|r| r.irreversible) {
            assert!(
                row.interlocks.iter().any(|i| i == "objection"),
                "irreversible row {} missing objection",
                row.id
            );
            assert!(
                row.interlocks.iter().any(|i| i == "G-IRREV"),
                "irreversible row {} missing G-IRREV",
                row.id
            );
        }
    }

    #[test]
    fn duplicate_composite_key_rejected_and_codeowners_protected() {
        let (acts_raw, il_raw) = read_live_pair();
        let start = acts_raw.find("# Row 41: RestoreReconciled").unwrap();
        let dup = format!("{acts_raw}\n{}", &acts_raw[start..]);
        let mut findings = Vec::new();
        lint_reserved_acts_docs(
            &parse_toml(&dup).unwrap(),
            &parse_toml(&il_raw).unwrap(),
            &mut findings,
        );
        assert!(findings.iter().any(|f| f.rule == "h4.key.unique"));

        let co = fs::read_to_string(repo_root().join(".github/CODEOWNERS"))
            .expect("read CODEOWNERS");
        assert!(co.contains("/registries/reserved_acts.toml"));
        assert!(co.contains("/registries/interlocks.toml"));
    }
}
