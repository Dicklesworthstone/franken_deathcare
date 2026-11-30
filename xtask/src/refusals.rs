//! `GATE-REG-01` both-ways refusal verification, Appendix I & plan-table (`refusal_catalog.py`)
//! comparison library, workspace `Refusal` / code-constant / exit-family scanner, planted
//! negative self-tests, and `fdcare` sub-build helper (plan §11.4–§11.5, App. H.3, App. I,
//! ADR-GUARD-01, ADR-GUARD-02, ADR-GUARD-05, ADJ-14; BD-028).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::refusal::{CommandTemplate, RefusalCatalog, STAGE_PAIRS};
use fdcare_core::registry::{Milestone, TomlValue, parse_toml};

use crate::e2e::log::{JsonValue, parse_json};

const FDCARE_BIN_NAME: &str = "fdcare";
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Sample of 30 active refusal codes spanning all eight refusal exit classes (`2..=9`)
/// used by `e2e:why` (`target/test-logs/why.jsonl`) and golden parity verification.
pub const WHY_GOLDEN_30_CODES: [u16; 30] = [
    // exit 2 (AUTH-USAGE)
    322, 345, 346,
    // exit 3 (UNITS, LAW-DOMAIN, CUSTODY, OPS, EVIDENCE, FCST, LEDGER, DATA-DOMAIN, FA-DOMAIN, ATLAS)
    100, 109, 110, 128, 152, 200, 220, 241, 248, 262, 503, 700,
    // exit 4 (ASSET-DEGRADED, FA-DEGRADED)
    182, 502, // exit 5 (FA-IO, SUB-IO)
    509, 515, // exit 6 (STALE, SUB-STALE)
    231, 233, 513, // exit 7 (PII, DATA-SAFE, AUTH-SAFE, GUARD)
    215, 257, 325, 332, 340, 490, // exit 8 (SCOPE-VERIFY)
    524, // exit 9 (FA-UNKNOWN)
    506,
];

/// Structured `GATE-REG-01` or workspace-scanner finding.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateRegFinding {
    pub rule: &'static str,
    pub source: String,
    pub code: Option<u16>,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub detail: String,
}

impl fmt::Display for GateRegFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(c) => write!(
                f,
                "{} [{}] source={} code={} (exit {}): {} [fix: {}]",
                self.refusal_code, self.rule, self.source, c, self.exit_code, self.detail, self.fix
            ),
            None => write!(
                f,
                "{} [{}] source={} (exit {}): {} [fix: {}]",
                self.refusal_code, self.rule, self.source, self.exit_code, self.detail, self.fix
            ),
        }
    }
}

/// Complete verified summary returned when `GATE-REG-01` passes with zero mismatches.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateReg01Report {
    pub active_codes: usize,
    pub tombstoned_codes: usize,
    pub families: usize,
    pub robot_docs_refusals_checked: usize,
    pub robot_docs_families_checked: usize,
    pub appendix_i_rows_checked: usize,
    pub appendix_i_retired_checked: usize,
    pub appendix_i_stage_pairs_checked: usize,
    pub plan_table_codes_checked: usize,
    pub plan_table_occurrences_checked: usize,
    pub workspace_files_scanned: usize,
    pub workspace_code_literals_checked: usize,
    pub workspace_constants_checked: usize,
    pub workspace_enum_variants_checked: usize,
    pub skipped_planted_lines: usize,
    pub skipped_planted_fns: usize,
    pub refusals_digest: String,
    pub families_digest: String,
    pub verbs_digest: String,
}

impl GateReg01Report {
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"gate\":\"GATE-REG-01\",\"active_codes\":{},\"tombstoned_codes\":{},\"families\":{},\"robot_docs_refusals_checked\":{},\"robot_docs_families_checked\":{},\"appendix_i_rows_checked\":{},\"appendix_i_retired_checked\":{},\"appendix_i_stage_pairs_checked\":{},\"plan_table_codes_checked\":{},\"plan_table_occurrences_checked\":{},\"workspace_files_scanned\":{},\"workspace_code_literals_checked\":{},\"workspace_constants_checked\":{},\"workspace_enum_variants_checked\":{},\"skipped_planted_lines\":{},\"skipped_planted_fns\":{},\"mismatches\":0,\"refusals_digest\":\"{}\",\"families_digest\":\"{}\",\"verbs_digest\":\"{}\"}}",
            self.active_codes,
            self.tombstoned_codes,
            self.families,
            self.robot_docs_refusals_checked,
            self.robot_docs_families_checked,
            self.appendix_i_rows_checked,
            self.appendix_i_retired_checked,
            self.appendix_i_stage_pairs_checked,
            self.plan_table_codes_checked,
            self.plan_table_occurrences_checked,
            self.workspace_files_scanned,
            self.workspace_code_literals_checked,
            self.workspace_constants_checked,
            self.workspace_enum_variants_checked,
            self.skipped_planted_lines,
            self.skipped_planted_fns,
            self.refusals_digest,
            self.families_digest,
            self.verbs_digest,
        )
    }
}

/// Summary of the workspace source scan for refusal literals, constants, and enum impls.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WorkspaceScanStats {
    pub files_scanned: usize,
    pub code_literals_checked: usize,
    pub constants_checked: usize,
    pub enum_variants_checked: usize,
    pub skipped_planted_lines: usize,
    pub skipped_planted_fns: usize,
}

/// One row parsed from Appendix I (`PA_appendices_HIJ.md` `<!-- GEN:catalog -->`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AppendixICatalogRow {
    pub code: u16,
    pub name: String,
    pub exit: u8,
    pub family: String,
    pub recovery_full: String,
    pub section: String,
    pub fix: String,
}

/// One retired row parsed from Appendix I (`<!-- GEN:retired -->`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AppendixIRetiredRow {
    pub code: u16,
    pub former_name: String,
    pub superseded_by: u16,
}

/// One stage-pair row parsed from Appendix I (`<!-- GEN:stages -->`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AppendixIStageRow {
    pub code: u16,
    pub exit: u8,
    pub other_stage: u16,
}

/// Summary of the plan-tables comparison via `planning/plan_parts/tools/refusal_catalog.py`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlanTablesComparison {
    pub codes_checked: usize,
    pub occurrences_checked: usize,
}

// ============================================================================
// Top-Level `GATE-REG-01` Both-Ways Gate Runner
// ============================================================================

/// Run the complete `GATE-REG-01` both-ways check across:
/// 1. `registries/{refusals,refusal_families,verbs}.toml` (`RefusalCatalog` invariants)
/// 2. Generated `robot-docs refusals` & `robot-docs exit-codes` JSON
/// 3. Appendix I (`planning/plan_parts/PA_appendices_HIJ.md`: catalog, retired, stages)
/// 4. Plan tables via `planning/plan_parts/tools/refusal_catalog.py` (`--json` & `--checks`)
/// 5. Workspace Rust source scanner across `crates/`, `xtask/src/`, `closures/ingest/src/`
pub fn check_gate_reg_01(repo_root: &Path) -> Result<GateReg01Report, Vec<GateRegFinding>> {
    let mut findings = Vec::new();

    // 1. Load and validate authoritative registries via `RefusalCatalog`.
    let catalog = load_repo_catalog(repo_root).map_err(|f| vec![f])?;

    // 2. Compare generated `robot-docs` both ways against the catalog.
    let (rd_ref_count, rd_fam_count) = compare_robot_docs_both_ways(&catalog, &mut findings);

    // 3. Compare Appendix I (`PA_appendices_HIJ.md`) both ways against the catalog.
    let (app_i_rows, app_i_retired, app_i_stages) =
        compare_appendix_i_both_ways(repo_root, &catalog, &mut findings);

    // 4. Compare plan tables via `planning/plan_parts/tools/refusal_catalog.py` both ways.
    let plan_cmp = compare_plan_tables_both_ways(repo_root, &catalog, &mut findings);

    // 5. Scan every production Rust file in the workspace for refusal codes and exit families.
    let scan_stats = scan_workspace_refusals(repo_root, &catalog, &mut findings);

    // 6. Verify every `fdcare ...` `fix_cmd` declared in `registries/refusals.toml` parses
    //    against `registries/verbs.toml` (GATE-REG-01 / §11.5 / BD-055).
    check_fix_cmds_against_verbs_toml(repo_root, &mut findings);

    if findings.is_empty() {
        Ok(GateReg01Report {
            active_codes: catalog.active_entries().len(),
            tombstoned_codes: catalog.tombstoned_entries().len(),
            families: catalog.families().len(),
            robot_docs_refusals_checked: rd_ref_count,
            robot_docs_families_checked: rd_fam_count,
            appendix_i_rows_checked: app_i_rows,
            appendix_i_retired_checked: app_i_retired,
            appendix_i_stage_pairs_checked: app_i_stages,
            plan_table_codes_checked: plan_cmp.codes_checked,
            plan_table_occurrences_checked: plan_cmp.occurrences_checked,
            workspace_files_scanned: scan_stats.files_scanned,
            workspace_code_literals_checked: scan_stats.code_literals_checked,
            workspace_constants_checked: scan_stats.constants_checked,
            workspace_enum_variants_checked: scan_stats.enum_variants_checked,
            skipped_planted_lines: scan_stats.skipped_planted_lines,
            skipped_planted_fns: scan_stats.skipped_planted_fns,
            refusals_digest: catalog.refusals_digest().to_owned(),
            families_digest: catalog.families_digest().to_owned(),
            verbs_digest: catalog.verbs_digest().to_owned(),
        })
    } else {
        Err(findings)
    }
}

/// Verify that every `fdcare ...` `fix_cmd` declared in `registries/refusals.toml` parses against
/// a declared verb name or alias in `registries/verbs.toml` (`GATE-REG-01`, §11.5, BD-055).
fn check_fix_cmds_against_verbs_toml(repo_root: &Path, findings: &mut Vec<GateRegFinding>) {
    let Ok(verbs_raw) = fs::read_to_string(repo_root.join("registries/verbs.toml")) else {
        findings.push(GateRegFinding {
            rule: "gate-reg-01.fix_cmd.verbs_read",
            source: "registries/verbs.toml".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "ensure registries/verbs.toml exists and is readable UTF-8",
            detail: "failed to read registries/verbs.toml for fix_cmd validation".to_owned(),
        });
        return;
    };
    let Ok(verbs_doc) = parse_toml(&verbs_raw) else {
        findings.push(GateRegFinding {
            rule: "gate-reg-01.fix_cmd.verbs_parse",
            source: "registries/verbs.toml".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix TOML syntax in registries/verbs.toml",
            detail: "failed to parse registries/verbs.toml for fix_cmd validation".to_owned(),
        });
        return;
    };

    let mut verb_token_seqs: Vec<Vec<String>> = Vec::new();
    if let Some(arr) = verbs_doc.get("verb").and_then(TomlValue::as_array) {
        for item in arr {
            let Some(t) = item.as_table() else { continue };
            if let Some(name) = t.get("name").and_then(TomlValue::as_str) {
                let toks: Vec<String> = name.split_whitespace().map(str::to_owned).collect();
                if !toks.is_empty() {
                    verb_token_seqs.push(toks);
                }
            }
            if let Some(aliases) = t.get("aliases").and_then(TomlValue::as_array) {
                for a in aliases {
                    if let Some(alias) = a.as_str() {
                        let toks: Vec<String> =
                            alias.split_whitespace().map(str::to_owned).collect();
                        if !toks.is_empty() {
                            verb_token_seqs.push(toks);
                        }
                    }
                }
            }
        }
    }
    verb_token_seqs.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

    let Ok(ref_raw) = fs::read_to_string(repo_root.join("registries/refusals.toml")) else {
        return;
    };
    let Ok(ref_doc) = parse_toml(&ref_raw) else {
        return;
    };
    let Some(ref_arr) = ref_doc.get("refusal").and_then(TomlValue::as_array) else {
        return;
    };

    for item in ref_arr {
        let Some(t) = item.as_table() else { continue };
        let status = t.get("status").and_then(TomlValue::as_str).unwrap_or("active");
        if status != "active" {
            continue;
        }
        let code = t.get("code").and_then(TomlValue::as_u16);
        let Some(fix_cmd) = t.get("fix_cmd").and_then(TomlValue::as_str) else {
            continue;
        };
        let tokens: Vec<&str> = fix_cmd.split_whitespace().collect();
        if tokens.first().copied() != Some("fdcare") {
            continue;
        }
        let positional: Vec<&str> = tokens[1..]
            .iter()
            .copied()
            .filter(|tok| !tok.starts_with('-'))
            .collect();
        let matched = verb_token_seqs.iter().any(|seq| {
            positional.len() >= seq.len()
                && positional[..seq.len()]
                    .iter()
                    .zip(seq.iter())
                    .all(|(a, b)| *a == b.as_str())
        });
        if !matched {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.fix_cmd_not_in_verbs",
                source: "registries/refusals.toml".to_owned(),
                code,
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure every offered `fdcare` fix_cmd parses against registries/verbs.toml",
                detail: format!(
                    "refusal {:?} fix_cmd '{}' does not match any verb or alias in registries/verbs.toml",
                    code, fix_cmd
                ),
            });
        }
    }
}

/// Load `RefusalCatalog` from `<repo_root>/registries/{refusals,refusal_families,verbs}.toml`.
pub fn load_repo_catalog(repo_root: &Path) -> Result<RefusalCatalog, GateRegFinding> {
    let read = |rel: &str| -> Result<String, GateRegFinding> {
        let p = repo_root.join(rel);
        fs::read_to_string(&p).map_err(|e| GateRegFinding {
            rule: "gate-reg-01.read",
            source: rel.to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "ensure registries/{refusals,refusal_families,verbs}.toml exist and are UTF-8",
            detail: format!("failed to read {}: {e}", p.display()),
        })
    };
    let refusals_raw = read("registries/refusals.toml")?;
    let families_raw = read("registries/refusal_families.toml")?;
    let verbs_raw = read("registries/verbs.toml")?;

    RefusalCatalog::from_toml(&refusals_raw, &families_raw, &verbs_raw, Milestone::M0).map_err(
        |err| GateRegFinding {
            rule: "gate-reg-01.catalog",
            source: "registries/refusals.toml".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix refusal registry invariant violation per §11.5 / App. H.3 / ADJ-14",
            detail: err.to_string(),
        },
    )
}

// ============================================================================
// 2. Robot-Docs Both-Ways Comparison
// ============================================================================

/// Compare generated `robot-docs refusals` and `robot-docs exit-codes` JSON both ways against
/// the authoritative [`RefusalCatalog`].
pub fn compare_robot_docs_both_ways(
    catalog: &RefusalCatalog,
    findings: &mut Vec<GateRegFinding>,
) -> (usize, usize) {
    let refusals_json = catalog.render_robot_docs_refusals_json();
    let exits_json = catalog.render_robot_docs_exit_codes_json();

    let mut rd_refusals_checked = 0usize;
    let mut rd_families_checked = 0usize;

    match parse_json(&refusals_json) {
        Err(e) => findings.push(GateRegFinding {
            rule: "gate-reg-01.robot_docs.parse",
            source: "robot-docs refusals".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix robot-docs refusals JSON serialization",
            detail: format!("invalid JSON: {e}"),
        }),
        Ok(root) => {
            let mut seen_codes: BTreeSet<u16> = BTreeSet::new();
            if let Some(arr) = json_field(&root, "refusals").and_then(JsonValue::as_array) {
                for item in arr {
                    let code = json_field(item, "code")
                        .and_then(JsonValue::as_i128)
                        .and_then(|v| u16::try_from(v).ok());
                    let name = json_field(item, "name").and_then(JsonValue::as_str);
                    let fam = json_field(item, "family").and_then(JsonValue::as_str);
                    let exit = json_field(item, "exit")
                        .and_then(JsonValue::as_i128)
                        .and_then(|v| u8::try_from(v).ok());
                    let rec = json_field(item, "recovery").and_then(JsonValue::as_str);
                    let hint = json_field(item, "fix_hint").and_then(JsonValue::as_str);

                    let (Some(c), Some(n), Some(f), Some(ex), Some(r), Some(h)) =
                        (code, name, fam, exit, rec, hint)
                    else {
                        findings.push(GateRegFinding {
                            rule: "gate-reg-01.robot_docs.schema",
                            source: "robot-docs refusals".to_owned(),
                            code,
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "emit code, name, family, exit, recovery, fix_hint on every robot-docs row",
                            detail: format!("incomplete robot-docs refusal object: {}", item.to_canonical_json()),
                        });
                        continue;
                    };

                    rd_refusals_checked += 1;
                    seen_codes.insert(c);
                    match catalog.get_active(c) {
                        None => findings.push(GateRegFinding {
                            rule: "gate-reg-01.robot_docs.extra",
                            source: "robot-docs refusals".to_owned(),
                            code: Some(c),
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "regenerate robot-docs from registries/refusals.toml",
                            detail: format!(
                                "robot-docs lists code {c} absent from active refusals.toml"
                            ),
                        }),
                        Some(entry) => {
                            if entry.name != n
                                || entry.family != f
                                || entry.exit.as_u8() != ex
                                || entry.recovery.kind_name() != r
                                || entry.fix_hint != h
                            {
                                findings.push(GateRegFinding {
                                    rule: "gate-reg-01.robot_docs.mismatch",
                                    source: "robot-docs refusals".to_owned(),
                                    code: Some(c),
                                    refusal_code: "FDCARE-REF-526",
                                    exit_code: 8,
                                    fix: "align robot-docs refusals generation with registries/refusals.toml",
                                    detail: format!(
                                        "robot-docs mismatch for {c}: got ({n}, {f}, {ex}, {r}), expected ({}, {}, {}, {})",
                                        entry.name,
                                        entry.family,
                                        entry.exit.as_u8(),
                                        entry.recovery.kind_name()
                                    ),
                                });
                            }
                        }
                    }
                }
            }
            for &c in catalog.active_entries().keys() {
                if !seen_codes.contains(&c) {
                    findings.push(GateRegFinding {
                        rule: "gate-reg-01.robot_docs.missing",
                        source: "robot-docs refusals".to_owned(),
                        code: Some(c),
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "include every active refusal code in robot-docs refusals",
                        detail: format!("active code {c} missing from robot-docs refusals"),
                    });
                }
            }
        }
    }

    match parse_json(&exits_json) {
        Err(e) => findings.push(GateRegFinding {
            rule: "gate-reg-01.robot_docs.parse",
            source: "robot-docs exit-codes".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix robot-docs exit-codes JSON serialization",
            detail: format!("invalid JSON: {e}"),
        }),
        Ok(root) => {
            let mut seen_fams: BTreeSet<String> = BTreeSet::new();
            if let Some(arr) = json_field(&root, "families").and_then(JsonValue::as_array) {
                for item in arr {
                    let id = json_field(item, "id").and_then(JsonValue::as_str);
                    let exit = json_field(item, "exit")
                        .and_then(JsonValue::as_i128)
                        .and_then(|v| u8::try_from(v).ok());
                    if let (Some(fid), Some(ex)) = (id, exit) {
                        rd_families_checked += 1;
                        seen_fams.insert(fid.to_owned());
                        match catalog.families().get(fid) {
                            None => findings.push(GateRegFinding {
                                rule: "gate-reg-01.robot_docs.extra_family",
                                source: "robot-docs exit-codes".to_owned(),
                                code: None,
                                refusal_code: "FDCARE-REF-526",
                                exit_code: 8,
                                fix: "regenerate robot-docs exit-codes from registries/refusal_families.toml",
                                detail: format!("family '{fid}' absent from refusal_families.toml"),
                            }),
                            Some(row) if row.exit != ex => findings.push(GateRegFinding {
                                rule: "gate-reg-01.robot_docs.family_exit_mismatch",
                                source: "robot-docs exit-codes".to_owned(),
                                code: None,
                                refusal_code: "FDCARE-REF-526",
                                exit_code: 8,
                                fix: "align family exit in robot-docs exit-codes",
                                detail: format!(
                                    "family '{fid}' exit {ex} != registry exit {}",
                                    row.exit
                                ),
                            }),
                            Some(_) => {}
                        }
                    }
                }
            }
            for fid in catalog.families().keys() {
                if !seen_fams.contains(fid) {
                    findings.push(GateRegFinding {
                        rule: "gate-reg-01.robot_docs.missing_family",
                        source: "robot-docs exit-codes".to_owned(),
                        code: None,
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "include every family in robot-docs exit-codes",
                        detail: format!("family '{fid}' missing from robot-docs exit-codes"),
                    });
                }
            }
        }
    }

    (rd_refusals_checked, rd_families_checked)
}

// ============================================================================
// 3. Appendix I (`PA_appendices_HIJ.md`) Both-Ways Comparison
// ============================================================================

/// Parse `<!-- GEN:catalog -->`, `<!-- GEN:retired -->`, and `<!-- GEN:stages -->` in
/// `planning/plan_parts/PA_appendices_HIJ.md` and compare both ways against [`RefusalCatalog`].
pub fn compare_appendix_i_both_ways(
    repo_root: &Path,
    catalog: &RefusalCatalog,
    findings: &mut Vec<GateRegFinding>,
) -> (usize, usize, usize) {
    let rel = "planning/plan_parts/PA_appendices_HIJ.md";
    let path = repo_root.join(rel);
    let raw = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.read",
                source: rel.to_owned(),
                code: None,
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure planning/plan_parts/PA_appendices_HIJ.md is present",
                detail: format!("failed to read {}: {e}", path.display()),
            });
            return (0, 0, 0);
        }
    };

    let catalog_rows = parse_appendix_i_catalog(&raw, findings);
    let retired_rows = parse_appendix_i_retired(&raw, findings);
    let stage_rows = parse_appendix_i_stages(&raw, findings);

    // Compare catalog rows both ways on (code, name, exit, family, recovery, non-empty fix).
    let mut app_map: BTreeMap<u16, &AppendixICatalogRow> = BTreeMap::new();
    for row in &catalog_rows {
        if app_map.insert(row.code, row).is_some() {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.duplicate",
                source: rel.to_owned(),
                code: Some(row.code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "deduplicate code in Appendix I.5 catalog",
                detail: format!("duplicate code {} in Appendix I.5", row.code),
            });
        }
        let stripped_fix = row
            .fix
            .trim()
            .trim_matches(|c| c == '`' || c == '"' || c == '\'' || c == '.' || c == '-' || c == '—')
            .trim();
        if stripped_fix.is_empty() || stripped_fix.eq_ignore_ascii_case("none") {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.empty_fix",
                source: rel.to_owned(),
                code: Some(row.code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "replace empty or bare-none fix cell in Appendix I.5",
                detail: format!(
                    "Appendix I.5 code {} has empty/none fix '{}'",
                    row.code, row.fix
                ),
            });
        }
        match catalog.get_active(row.code) {
            None => findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.only_appendix",
                source: rel.to_owned(),
                code: Some(row.code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "reconcile Appendix I.5 and registries/refusals.toml so both match 0 mismatches",
                detail: format!("code {} appears in Appendix I.5 but not in active refusals.toml", row.code),
            }),
            Some(entry) => {
                if entry.name != row.name
                    || entry.exit.as_u8() != row.exit
                    || entry.family != row.family
                    || entry.recovery.kind_name() != row.recovery_full
                {
                    findings.push(GateRegFinding {
                        rule: "gate-reg-01.appendix_i.mismatch",
                        source: rel.to_owned(),
                        code: Some(row.code),
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "synchronize Appendix I.5 and registries/refusals.toml",
                        detail: format!(
                            "code {} mismatch: Appendix I=({}, exit={}, fam={}, rec={}) vs registry=({}, exit={}, fam={}, rec={})",
                            row.code,
                            row.name,
                            row.exit,
                            row.family,
                            row.recovery_full,
                            entry.name,
                            entry.exit.as_u8(),
                            entry.family,
                            entry.recovery.kind_name()
                        ),
                    });
                }
            }
        }
    }

    for (&code, entry) in catalog.active_entries() {
        if !app_map.contains_key(&code) {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.only_registry",
                source: rel.to_owned(),
                code: Some(code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "regenerate Appendix I.5 so every active registry row appears",
                detail: format!(
                    "active code {} ({}) in refusals.toml is missing from Appendix I.5",
                    code, entry.name
                ),
            });
        }
    }

    // Compare retired codes both ways.
    let mut retired_map: BTreeMap<u16, u16> = BTreeMap::new();
    for r in &retired_rows {
        retired_map.insert(r.code, r.superseded_by);
        match catalog.get_tombstone(r.code) {
            None => findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.retired_missing_tombstone",
                source: rel.to_owned(),
                code: Some(r.code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "keep tombstone row in registries/refusals.toml for every Appendix I retired code",
                detail: format!("Appendix I retired code {} has no tombstone in refusals.toml", r.code),
            }),
            Some(tomb) if tomb.superseded_by.as_u16() != r.superseded_by => {
                findings.push(GateRegFinding {
                    rule: "gate-reg-01.appendix_i.retired_superseded_mismatch",
                    source: rel.to_owned(),
                    code: Some(r.code),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "align superseded_by between Appendix I.3 and registries/refusals.toml",
                    detail: format!(
                        "retired code {} superseded_by {} in Appendix I vs {} in refusals.toml",
                        r.code,
                        r.superseded_by,
                        tomb.superseded_by.as_u16()
                    ),
                });
            }
            Some(_) => {}
        }
    }
    for &code in catalog.tombstoned_entries().keys() {
        if !retired_map.contains_key(&code) {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.tombstone_missing_appendix",
                source: rel.to_owned(),
                code: Some(code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "list every tombstoned code in Appendix I.3 GEN:retired table",
                detail: format!("tombstoned code {code} missing from Appendix I.3"),
            });
        }
    }

    // Compare stage pairs (128 <-> 332 and 262 <-> 700) in Appendix I.3 GEN:stages.
    let stage_map: BTreeMap<u16, (u8, u16)> = stage_rows
        .iter()
        .map(|s| (s.code, (s.exit, s.other_stage)))
        .collect();
    for &(left, right, _) in STAGE_PAIRS {
        let l_ok = stage_map.get(&left).is_some_and(|&(ex, other)| {
            other == right && catalog.exit_for_code(left).map(|e| e.as_u8()) == Some(ex)
        });
        let r_ok = stage_map.get(&right).is_some_and(|&(ex, other)| {
            other == left && catalog.exit_for_code(right).map(|e| e.as_u8()) == Some(ex)
        });
        if !(l_ok && r_ok) {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.stage_pair",
                source: rel.to_owned(),
                code: Some(left),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "keep stage pairs 128/332 and 262/700 mutual in Appendix I.3 GEN:stages",
                detail: format!("stage pair {left}/{right} not mutual in Appendix I.3"),
            });
        }
    }

    (catalog_rows.len(), retired_rows.len(), stage_rows.len())
}

fn extract_marked_block<'a>(raw: &'a str, marker: &str) -> Option<&'a str> {
    let start_tag = format!("<!-- {marker} -->");
    let end_tag = format!("<!-- /{marker} -->");
    let start = raw.find(&start_tag)? + start_tag.len();
    let tail = &raw[start..];
    let end = tail.find(&end_tag)?;
    Some(&tail[..end])
}

fn expand_appendix_i_recovery(short: &str) -> Option<&'static str> {
    match short.trim().trim_end_matches('*') {
        "Retry" => Some("RetryIdentical"),
        "Refresh" => Some("RefreshSnapshot"),
        "Revise" => Some("ReviseRequest"),
        "Evidence" => Some("ProduceEvidence"),
        "HumanAct" => Some("RequestHumanAct"),
        "Amend" | "Amendment" => Some("ProposeAmendment"),
        "Capability" => Some("CapabilityUnavailable"),
        "Reconcile" => Some("Reconcile"),
        "Terminal" => Some("Terminal"),
        _ => None,
    }
}

fn parse_appendix_i_catalog(
    raw: &str,
    findings: &mut Vec<GateRegFinding>,
) -> Vec<AppendixICatalogRow> {
    let Some(block) = extract_marked_block(raw, "GEN:catalog") else {
        findings.push(GateRegFinding {
            rule: "gate-reg-01.appendix_i.marker",
            source: "planning/plan_parts/PA_appendices_HIJ.md".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "restore <!-- GEN:catalog --> block in PA_appendices_HIJ.md",
            detail: "missing <!-- GEN:catalog --> marker".to_owned(),
        });
        return Vec::new();
    };
    let mut rows = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') || trimmed.starts_with("| Code") || trimmed.starts_with("|---")
        {
            continue;
        }
        let cols: Vec<&str> = trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cols.len() < 7 {
            continue;
        }
        let Ok(code) = cols[0].parse::<u16>() else {
            continue;
        };
        let Ok(exit) = cols[2].parse::<u8>() else {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.parse",
                source: "planning/plan_parts/PA_appendices_HIJ.md".to_owned(),
                code: Some(code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use numeric exit 2..=9 in Appendix I.5",
                detail: format!("non-numeric exit '{}' on code {code}", cols[2]),
            });
            continue;
        };
        let Some(rec_full) = expand_appendix_i_recovery(cols[4]) else {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.appendix_i.recovery",
                source: "planning/plan_parts/PA_appendices_HIJ.md".to_owned(),
                code: Some(code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use a declared RecoveryClass short form in Appendix I.5",
                detail: format!("unknown recovery short form '{}' on code {code}", cols[4]),
            });
            continue;
        };
        rows.push(AppendixICatalogRow {
            code,
            name: cols[1].to_owned(),
            exit,
            family: cols[3].to_owned(),
            recovery_full: rec_full.to_owned(),
            section: cols[5].to_owned(),
            fix: cols[6].to_owned(),
        });
    }
    rows
}

fn parse_appendix_i_retired(
    raw: &str,
    findings: &mut Vec<GateRegFinding>,
) -> Vec<AppendixIRetiredRow> {
    let Some(block) = extract_marked_block(raw, "GEN:retired") else {
        findings.push(GateRegFinding {
            rule: "gate-reg-01.appendix_i.marker",
            source: "planning/plan_parts/PA_appendices_HIJ.md".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "restore <!-- GEN:retired --> block in PA_appendices_HIJ.md",
            detail: "missing <!-- GEN:retired --> marker".to_owned(),
        });
        return Vec::new();
    };
    let mut rows = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|')
            || trimmed.starts_with("| Retired")
            || trimmed.starts_with("|---")
        {
            continue;
        }
        let cols: Vec<&str> = trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cols.len() < 3 {
            continue;
        }
        let Ok(code) = cols[0].parse::<u16>() else {
            continue;
        };
        let sup_num = cols[2]
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u16>().ok());
        if let Some(superseded_by) = sup_num {
            rows.push(AppendixIRetiredRow {
                code,
                former_name: cols[1].to_owned(),
                superseded_by,
            });
        }
    }
    rows
}

fn parse_appendix_i_stages(
    raw: &str,
    findings: &mut Vec<GateRegFinding>,
) -> Vec<AppendixIStageRow> {
    let Some(block) = extract_marked_block(raw, "GEN:stages") else {
        findings.push(GateRegFinding {
            rule: "gate-reg-01.appendix_i.marker",
            source: "planning/plan_parts/PA_appendices_HIJ.md".to_owned(),
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "restore <!-- GEN:stages --> block in PA_appendices_HIJ.md",
            detail: "missing <!-- GEN:stages --> marker".to_owned(),
        });
        return Vec::new();
    };
    let mut rows = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') || trimmed.starts_with("| Code") || trimmed.starts_with("|---")
        {
            continue;
        }
        let cols: Vec<&str> = trimmed
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cols.len() < 5 {
            continue;
        }
        if let (Ok(code), Ok(exit), Ok(other_stage)) = (
            cols[0].parse::<u16>(),
            cols[2].parse::<u8>(),
            cols[4].parse::<u16>(),
        ) {
            rows.push(AppendixIStageRow {
                code,
                exit,
                other_stage,
            });
        }
    }
    rows
}

// ============================================================================
// 4. Plan-Tables Interface (`planning/plan_parts/tools/refusal_catalog.py`)
// ============================================================================

/// Invoke `python3 -I planning/plan_parts/tools/refusal_catalog.py --json` and `--checks`
/// and compare plan tables both ways against [`RefusalCatalog`].
pub fn compare_plan_tables_both_ways(
    repo_root: &Path,
    catalog: &RefusalCatalog,
    findings: &mut Vec<GateRegFinding>,
) -> PlanTablesComparison {
    let script = repo_root.join("planning/plan_parts/tools/refusal_catalog.py");
    let source = "planning/plan_parts/tools/refusal_catalog.py".to_owned();
    if !script.is_file() {
        findings.push(GateRegFinding {
            rule: "gate-reg-01.plan_tables.missing_tool",
            source,
            code: None,
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "restore planning/plan_parts/tools/refusal_catalog.py",
            detail: format!("tool not found at {}", script.display()),
        });
        return PlanTablesComparison {
            codes_checked: 0,
            occurrences_checked: 0,
        };
    }

    // 4a. Run `--json` to get all plan-table refusal occurrences.
    let json_out = match Command::new("python3")
        .arg("-I")
        .arg(&script)
        .arg("--json")
        .current_dir(repo_root)
        .output()
    {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        Ok(out) => {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.plan_tables.exec",
                source,
                code: None,
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure python3 -I planning/plan_parts/tools/refusal_catalog.py --json succeeds",
                detail: format!(
                    "refusal_catalog.py --json failed (status {}): {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
            });
            return PlanTablesComparison {
                codes_checked: 0,
                occurrences_checked: 0,
            };
        }
        Err(e) => {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.plan_tables.exec",
                source,
                code: None,
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "install python3 on PATH for plan-table comparison",
                detail: format!("failed to spawn python3: {e}"),
            });
            return PlanTablesComparison {
                codes_checked: 0,
                occurrences_checked: 0,
            };
        }
    };

    let parsed = match parse_json(&json_out) {
        Ok(v) => v,
        Err(e) => {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.plan_tables.parse",
                source,
                code: None,
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "fix refusal_catalog.py --json output format",
                detail: format!("invalid JSON from refusal_catalog.py: {e}"),
            });
            return PlanTablesComparison {
                codes_checked: 0,
                occurrences_checked: 0,
            };
        }
    };

    let mut plan_codes: BTreeSet<u16> = BTreeSet::new();
    let mut occurrences_checked = 0usize;

    if let Some(obj) = parsed.as_object() {
        for (code_str, occs_val) in obj {
            let Ok(code) = code_str.parse::<u16>() else {
                continue;
            };
            plan_codes.insert(code);
            let active_entry = catalog.get_active(code);
            if active_entry.is_none() {
                findings.push(GateRegFinding {
                    rule: "gate-reg-01.plan_tables.only_plan",
                    source: source.clone(),
                    code: Some(code),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "add active row to registries/refusals.toml or retire code in plan tables",
                    detail: format!(
                        "plan tables define code {code} which is absent from active registries/refusals.toml"
                    ),
                });
            }
            if let Some(occs) = occs_val.as_array() {
                for occ in occs {
                    occurrences_checked += 1;
                    let part = json_field(occ, "part")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("?");
                    let line = json_field(occ, "line")
                        .and_then(JsonValue::as_i128)
                        .unwrap_or(0);
                    if let (Some(entry), Some(plan_exit)) = (
                        active_entry,
                        json_field(occ, "exit")
                            .and_then(JsonValue::as_i128)
                            .and_then(|v| u8::try_from(v).ok()),
                    ) && entry.exit.as_u8() != plan_exit
                    {
                        findings.push(GateRegFinding {
                            rule: "gate-reg-01.plan_tables.exit_mismatch",
                            source: format!("planning/plan_parts/{part}:{line}"),
                            code: Some(code),
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "align plan table exit code with registries/refusal_families.toml",
                            detail: format!(
                                "plan table code {code} declares exit {plan_exit}, registry family '{}' declares exit {}",
                                entry.family,
                                entry.exit.as_u8()
                            ),
                        });
                    }
                    if let Some(fix) = json_field(occ, "fix").and_then(JsonValue::as_str) {
                        let stripped = fix
                            .trim()
                            .trim_matches(|c| {
                                c == '`'
                                    || c == '"'
                                    || c == '\''
                                    || c == '.'
                                    || c == '-'
                                    || c == '—'
                            })
                            .trim();
                        if stripped.is_empty() || stripped.eq_ignore_ascii_case("none") {
                            findings.push(GateRegFinding {
                                rule: "gate-reg-01.plan_tables.bare_none_fix",
                                source: format!("planning/plan_parts/{part}:{line}"),
                                code: Some(code),
                                refusal_code: "FDCARE-REF-526",
                                exit_code: 8,
                                fix: "replace empty or bare `none` fix in plan table (App. I.3)",
                                detail: format!(
                                    "plan table row for code {code} has empty/bare-none fix '{fix}'"
                                ),
                            });
                        }
                    }
                }
            }
        }
    }

    for (&code, entry) in catalog.active_entries() {
        if !plan_codes.contains(&code) {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.plan_tables.only_registry",
                source: source.clone(),
                code: Some(code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "document code in its owning plan section table or retire it",
                detail: format!(
                    "active registry code {} ({}) is missing from plan tables",
                    code, entry.name
                ),
            });
        }
    }

    // 4b. Run `--checks` and ensure zero non-informational violation findings.
    if let Ok(chk_out) = Command::new("python3")
        .arg("-I")
        .arg(&script)
        .arg("--checks")
        .current_dir(repo_root)
        .output()
    {
        if !chk_out.status.success() {
            findings.push(GateRegFinding {
                rule: "gate-reg-01.plan_tables.checks_failed",
                source: source.clone(),
                code: None,
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "fix refusal_catalog.py --checks violations",
                detail: format!(
                    "refusal_catalog.py --checks exited {}: {}",
                    chk_out.status,
                    String::from_utf8_lossy(&chk_out.stderr).trim()
                ),
            });
        } else {
            let stdout = String::from_utf8_lossy(&chk_out.stdout);
            for line in stdout.lines().skip(1) {
                let trimmed = line.trim();
                if trimmed.is_empty()
                    || trimmed.starts_with("E022-LEGACY ")
                    || trimmed.starts_with("EXIT-SEMANTIC-REVIEWED ")
                    || trimmed.starts_with("FAMILY-SPARE ")
                {
                    continue;
                }
                findings.push(GateRegFinding {
                    rule: "gate-reg-01.plan_tables.violation",
                    source: source.clone(),
                    code: None,
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "resolve refusal_catalog.py --checks violation",
                    detail: format!("plan catalog violation: {trimmed}"),
                });
            }
        }
    }

    PlanTablesComparison {
        codes_checked: plan_codes.len(),
        occurrences_checked,
    }
}

// ============================================================================
// 5. Workspace `Refusal` / Code-Constant / Exit-Family Scanner
// ============================================================================

/// Scan every production Rust source file in `crates/`, `xtask/src/`, and `closures/ingest/src/`
/// and fail on:
/// - Any `FDCARE-REF-nnn` code literal absent from active `registries/refusals.toml` (including
///   tombstoned codes) or paired with a wrong `exit_code`/`exit` literal in the same struct.
/// - Any `const REFUSAL_*` numeric code constant absent from active `registries/refusals.toml`
///   or paired with a mismatched `const EXIT_*` constant.
/// - Any `*RefusalCode` enum discriminant absent from active `registries/refusals.toml` or with
///   a mismatched `exit_code()` arm.
/// - Any `*Refusal` type implementing both `code()`/`refusal_code()` and `exit_code()` where
///   any variant's code is unregistered/tombstoned or its exit code mismatches its family's exit
///   in `registries/refusal_families.toml`.
pub fn scan_workspace_refusals(
    repo_root: &Path,
    catalog: &RefusalCatalog,
    findings: &mut Vec<GateRegFinding>,
) -> WorkspaceScanStats {
    let mut stats = WorkspaceScanStats::default();
    let mut rs_files = Vec::new();
    for rel_dir in ["crates", "xtask/src", "closures/ingest/src"] {
        let dir = repo_root.join(rel_dir);
        if dir.is_dir() {
            collect_rs_files(&dir, &mut rs_files);
        }
    }
    rs_files.sort();

    for path in rs_files {
        let rel = path
            .strip_prefix(repo_root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace('\\', "/");
        // Skip verbatim upstream lifted files (`INV-SCOPE-3` / `GATE-LIFT-01`), which carry
        // upstream `franken_mining` / `frankensim` types and are bridged at crate boundaries.
        if rel.contains("/src/lift/") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        stats.files_scanned += 1;
        let is_xtask = rel.starts_with("xtask/src/");
        let prod = extract_production_code(&raw, is_xtask, &mut stats);

        scan_file_refusal_literals(&rel, &prod, catalog, &mut stats, findings);
        let (const_map, exit_const_map) =
            scan_file_refusal_constants(&rel, &prod, catalog, &mut stats, findings);
        scan_file_refusal_enums_and_impls(
            &rel,
            &prod,
            &const_map,
            &exit_const_map,
            catalog,
            &mut stats,
            findings,
        );
    }

    stats
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name == "tests" || name == "target" || name == "benches" || name == "examples" {
                continue;
            }
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Remove `#[cfg(test)]` modules (and planted-negative mutation builders in `xtask/src/` only)
/// and strip `//` comments so only real production code is scanned.
fn extract_production_code(raw: &str, is_xtask: bool, stats: &mut WorkspaceScanStats) -> String {
    // 1. Remove `#[cfg(test)]` modules when `#[cfg(test)]` is a real attribute line (never comments).
    let without_tests = strip_cfg_test_blocks(raw);

    // 2. For `xtask/src/` only, exclude planted-negative fixture builder functions
    //    (`apply_planted_*`, `run_planted_*`, `plant_*`) and explicit marker lines, recording
    //    every exemption in `stats` so zero exemptions are ever silent.
    let without_planted = if is_xtask {
        filter_xtask_exemptions(&without_tests, stats)
    } else {
        without_tests
    };

    // 3. Strip `//` line comments outside string literals.
    strip_line_comments(&without_planted)
}

fn strip_cfg_test_blocks(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let lines: Vec<&str> = raw.lines().collect();
    let mut idx = 0usize;
    while idx < lines.len() {
        if lines[idx].trim() == "#[cfg(test)]" {
            // Skip the attribute and the entire following item (module or fn).
            let mut offset = 0usize;
            for line in &lines[..=idx] {
                offset += line.len() + 1;
            }
            if offset >= raw.len() {
                break;
            }
            if let Some(skip_bytes) = find_following_item_end(&raw[offset..]) {
                let end_byte = offset + skip_bytes;
                let mut cur = offset;
                idx += 1;
                while idx < lines.len() && cur < end_byte {
                    cur += lines[idx].len() + 1;
                    idx += 1;
                }
                continue;
            }
            break;
        }
        out.push_str(lines[idx]);
        out.push('\n');
        idx += 1;
    }
    out
}

fn extract_fn_ident(trimmed: &str) -> Option<&str> {
    let after_vis = if let Some(s) = trimmed.strip_prefix("pub ") {
        s
    } else if let Some(s) = trimmed.strip_prefix("pub(") {
        s.split_once(") ")?.1
    } else {
        trimmed
    };
    let after_fn = after_vis.strip_prefix("fn ")?;
    let end = after_fn
        .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(after_fn.len());
    if end == 0 {
        None
    } else {
        Some(&after_fn[..end])
    }
}

const PLANTED_LINE_MARKER: &str = concat!("// ", "refusal-scan: planted-negative");

fn filter_xtask_exemptions(raw: &str, stats: &mut WorkspaceScanStats) -> String {
    let mut out = String::with_capacity(raw.len());
    let lines: Vec<&str> = raw.lines().collect();
    let mut idx = 0usize;
    while idx < lines.len() {
        let trimmed = lines[idx].trim();
        // Explicit single-line trailing comment marker (honored strictly inside xtask/src/).
        if !trimmed.starts_with("//") && trimmed.contains(PLANTED_LINE_MARKER) {
            stats.skipped_planted_lines += 1;
            idx += 1;
            continue;
        }
        let is_planted_fn = extract_fn_ident(trimmed)
            .is_some_and(|name| name.contains("planted") || name.contains("plant_"));
        if is_planted_fn {
            stats.skipped_planted_fns += 1;
            // Skip until matching closing brace of this function body.
            let mut depth: i32 = 0;
            let mut saw_open = false;
            while idx < lines.len() {
                for b in lines[idx].bytes() {
                    if b == b'{' {
                        depth += 1;
                        saw_open = true;
                    } else if b == b'}' {
                        depth -= 1;
                    }
                }
                idx += 1;
                if saw_open && depth <= 0 {
                    break;
                }
            }
            continue;
        }
        out.push_str(lines[idx]);
        out.push('\n');
        idx += 1;
    }
    out
}

fn find_following_item_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut depth: i32 = 0;
    let mut saw_brace = false;
    let mut in_str = false;
    let mut escaped = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
        } else if b == b'{' {
            depth += 1;
            saw_brace = true;
        } else if b == b'}' {
            depth -= 1;
            if saw_brace && depth == 0 {
                return Some(i + 1);
            }
        } else if b == b';' && !saw_brace {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn strip_line_comments(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let bytes = line.as_bytes();
        let mut in_str = false;
        let mut escaped = false;
        let mut cut = bytes.len();
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if in_str {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_str = false;
                }
            } else if b == b'"' {
                in_str = true;
            } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                cut = i;
                break;
            }
            i += 1;
        }
        out.push_str(&line[..cut]);
        out.push('\n');
    }
    out
}

fn scan_file_refusal_literals(
    rel: &str,
    prod: &str,
    catalog: &RefusalCatalog,
    stats: &mut WorkspaceScanStats,
    findings: &mut Vec<GateRegFinding>,
) {
    let needle = "FDCARE-REF-";
    let mut search_from = 0usize;
    while let Some(pos) = prod[search_from..].find(needle) {
        let abs = search_from + pos;
        let after = &prod[abs + needle.len()..];
        let digit_len = after.bytes().take_while(u8::is_ascii_digit).count();
        search_from = abs + needle.len() + digit_len;
        if digit_len == 0 {
            continue;
        }
        let Ok(code) = after[..digit_len].parse::<u16>() else {
            continue;
        };
        stats.code_literals_checked += 1;

        let Some(entry) = catalog.get_active(code) else {
            let reason = if let Some(tomb) = catalog.get_tombstone(code) {
                format!(
                    "production code cites tombstoned FDCARE-REF-{code:03} (superseded_by {})",
                    tomb.superseded_by
                )
            } else {
                format!("production code cites unregistered FDCARE-REF-{code:03}")
            };
            findings.push(GateRegFinding {
                rule: "workspace.refusal.unregistered_literal",
                source: rel.to_owned(),
                code: Some(code),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use only active refusal codes declared in registries/refusals.toml",
                detail: reason,
            });
            continue;
        };

        // If this literal appears inside a struct literal assigning `refusal_code:` or `code:`
        // followed closely by `exit_code: <n>` before `}`, verify exact family exit parity.
        let prefix = &prod[abs.saturating_sub(32)..abs];
        let is_field_val = prefix.contains("refusal_code:") || prefix.contains("code:");
        if is_field_val {
            let tail = &prod[search_from..prod.len().min(search_from + 140)];
            let block_tail = tail.split('}').next().unwrap_or(tail);
            if let Some(found_exit) = extract_field_u8(block_tail, "exit_code")
                && found_exit != entry.exit.as_u8()
            {
                findings.push(GateRegFinding {
                    rule: "workspace.refusal.exit_mismatch",
                    source: rel.to_owned(),
                    code: Some(code),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "align exit_code with registries/refusal_families.toml",
                    detail: format!(
                        "FDCARE-REF-{code:03} ({}) uses exit_code={found_exit} in {rel}, but family '{}' requires exit {}",
                        entry.name,
                        entry.family,
                        entry.exit.as_u8()
                    ),
                });
            }
        }
    }
}

fn extract_field_u8(s: &str, field: &str) -> Option<u8> {
    let pat = format!("{field}:");
    let pos = s.find(&pat)?;
    let rest = s[pos + pat.len()..].trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u8>().ok()
}

fn scan_file_refusal_constants(
    rel: &str,
    prod: &str,
    catalog: &RefusalCatalog,
    stats: &mut WorkspaceScanStats,
    findings: &mut Vec<GateRegFinding>,
) -> (BTreeMap<String, u16>, BTreeMap<String, u8>) {
    let mut refusal_consts: BTreeMap<String, u16> = BTreeMap::new();
    let mut exit_consts: BTreeMap<String, u8> = BTreeMap::new();

    for line in prod.lines() {
        let trimmed = line.trim();
        let after_const = if let Some(s) = trimmed.strip_prefix("pub const ") {
            s
        } else if let Some(s) = trimmed.strip_prefix("const ") {
            s
        } else {
            continue;
        };
        let Some((name_and_ty, rhs)) = after_const.split_once('=') else {
            continue;
        };
        let Some((name, ty)) = name_and_ty.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let ty = ty.trim();
        let rhs_clean = rhs.trim().trim_end_matches(';').trim().replace('_', "");
        if name.starts_with("EXIT_") || name.starts_with("REFUSAL_EXIT_") {
            if let Ok(ex) = rhs_clean.parse::<u8>() {
                exit_consts.insert(name.to_owned(), ex);
            }
        } else if (name.starts_with("REFUSAL_CODE_") || name.starts_with("REFUSAL_"))
            && ty == "u16"
            && let Ok(code) = rhs_clean.parse::<u16>()
        {
            stats.constants_checked += 1;
            refusal_consts.insert(name.to_owned(), code);
            if catalog.get_active(code).is_none() {
                findings.push(GateRegFinding {
                    rule: "workspace.refusal.unregistered_const",
                    source: rel.to_owned(),
                    code: Some(code),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "define REFUSAL_* constants only for active codes in registries/refusals.toml",
                    detail: format!("const {name} = {code} is not an active refusal code"),
                });
            }
        }
    }

    // Check matched `REFUSAL_[CODE_]<SUFFIX>` / `[REFUSAL_]EXIT_<SUFFIX>` constant pairs.
    for (ref_name, &code) in &refusal_consts {
        let suffix = ref_name
            .strip_prefix("REFUSAL_CODE_")
            .or_else(|| ref_name.strip_prefix("REFUSAL_"));
        let Some(suffix) = suffix else {
            continue;
        };
        for exit_name in [format!("EXIT_{suffix}"), format!("REFUSAL_EXIT_{suffix}")] {
            if let (Some(&declared_exit), Some(entry)) =
                (exit_consts.get(&exit_name), catalog.get_active(code))
                && declared_exit != entry.exit.as_u8()
            {
                findings.push(GateRegFinding {
                    rule: "workspace.refusal.const_exit_mismatch",
                    source: rel.to_owned(),
                    code: Some(code),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "align EXIT_* constant with registries/refusal_families.toml",
                    detail: format!(
                        "{exit_name} = {declared_exit} mismatches {ref_name} = {code} (family '{}' requires exit {})",
                        entry.family,
                        entry.exit.as_u8()
                    ),
                });
            }
        }
    }

    (refusal_consts, exit_consts)
}

fn scan_file_refusal_enums_and_impls(
    rel: &str,
    prod: &str,
    const_map: &BTreeMap<String, u16>,
    exit_const_map: &BTreeMap<String, u8>,
    catalog: &RefusalCatalog,
    stats: &mut WorkspaceScanStats,
    findings: &mut Vec<GateRegFinding>,
) {
    // 1. Collect C-style `enum *RefusalCode { Variant = NNN, ... }` discriminants.
    let mut enum_discriminants: BTreeMap<String, BTreeMap<String, u16>> = BTreeMap::new();
    for (type_name, body) in extract_named_blocks(prod, "enum ") {
        if !type_name.contains("Refusal") {
            continue;
        }
        let mut variants = BTreeMap::new();
        for item in body.split(',') {
            let cleaned = item.trim();
            if let Some((lhs, rhs)) = cleaned.split_once('=') {
                let var_name = lhs.split_whitespace().last().unwrap_or("").trim();
                let rhs_digits = rhs.trim().replace('_', "");
                if !var_name.is_empty()
                    && let Ok(code) = rhs_digits.parse::<u16>()
                {
                    variants.insert(var_name.to_owned(), code);
                    stats.enum_variants_checked += 1;
                    if catalog.get_active(code).is_none() {
                        findings.push(GateRegFinding {
                            rule: "workspace.refusal.unregistered_enum_variant",
                            source: rel.to_owned(),
                            code: Some(code),
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "map enum refusal variants strictly to active codes in registries/refusals.toml",
                            detail: format!(
                                "{type_name}::{var_name} = {code} is not an active refusal code"
                            ),
                        });
                    }
                }
            }
        }
        if !variants.is_empty() {
            enum_discriminants.insert(type_name, variants);
        }
    }

    // 2. Inspect `impl <TypeName>` blocks where `TypeName` contains `Refusal`.
    for (type_name, impl_body) in extract_impl_blocks(prod) {
        if !type_name.contains("Refusal") {
            continue;
        }
        // Build variant -> code map either from C-style enum discriminants or from `fn code` / `fn refusal_code`.
        let mut variant_codes: BTreeMap<String, u16> = enum_discriminants
            .get(&type_name)
            .cloned()
            .unwrap_or_default();

        if let Some(code_fn_body) = extract_fn_body(&impl_body, "code")
            .or_else(|| extract_fn_body(&impl_body, "refusal_code"))
        {
            for (var, code) in parse_match_variant_u16(&code_fn_body, const_map) {
                stats.enum_variants_checked += 1;
                if catalog.get_active(code).is_none() {
                    findings.push(GateRegFinding {
                        rule: "workspace.refusal.unregistered_impl_code",
                        source: rel.to_owned(),
                        code: Some(code),
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "return only active refusal codes declared in registries/refusals.toml",
                        detail: format!(
                            "{type_name}::{var} returns code {code}, which is not active in registries/refusals.toml"
                        ),
                    });
                }
                variant_codes.insert(var, code);
            }
        }

        // Parse `fn exit_code(&self)` and verify every variant's exit matches its family's exit!
        if !variant_codes.is_empty()
            && let Some(exit_fn_body) = extract_fn_body(&impl_body, "exit_code")
        {
            let trimmed_body = exit_fn_body.trim();
            if let Ok(const_exit) = trimmed_body.parse::<u8>() {
                for (var, &code) in &variant_codes {
                    if let Some(entry) = catalog.get_active(code)
                        && entry.exit.as_u8() != const_exit
                    {
                        findings.push(GateRegFinding {
                            rule: "workspace.refusal.impl_exit_mismatch",
                            source: rel.to_owned(),
                            code: Some(code),
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "align exit_code() with registries/refusal_families.toml",
                            detail: format!(
                                "{type_name}::{var} (code {code}, family '{}') returns constant exit {const_exit}, expected {}",
                                entry.family,
                                entry.exit.as_u8()
                            ),
                        });
                    }
                }
            } else {
                let variant_exits = parse_match_variant_u8(&exit_fn_body, exit_const_map);
                for (var, &code) in &variant_codes {
                    if let (Some(&declared_exit), Some(entry)) =
                        (variant_exits.get(var), catalog.get_active(code))
                        && declared_exit != entry.exit.as_u8()
                    {
                        findings.push(GateRegFinding {
                            rule: "workspace.refusal.impl_exit_mismatch",
                            source: rel.to_owned(),
                            code: Some(code),
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "align exit_code() arm with registries/refusal_families.toml",
                            detail: format!(
                                "{type_name}::{var} (code {code}, family '{}') returns exit {declared_exit}, expected {}",
                                entry.family,
                                entry.exit.as_u8()
                            ),
                        });
                    }
                }
            }
        }
    }
}

fn extract_named_blocks(src: &str, keyword: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel_idx) = src[pos..].find(keyword) {
        let start = pos + rel_idx + keyword.len();
        let rest = &src[start..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() {
            pos = start;
            continue;
        }
        let after_name = &rest[name.len()..];
        if let Some(open_rel) = after_name.find('{') {
            // Ensure no `;` before `{` (e.g., extern/type alias).
            if after_name[..open_rel].contains(';') {
                pos = start + name.len();
                continue;
            }
            let body_start = start + name.len() + open_rel;
            if let Some(body_end) = matching_brace_end(src, body_start) {
                out.push((name, src[body_start + 1..body_end - 1].to_owned()));
                pos = body_end;
                continue;
            }
        }
        pos = start + name.len();
    }
    out
}

fn extract_impl_blocks(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel_idx) = src[pos..].find("impl ") {
        let abs = pos + rel_idx;
        // Must start on token boundary.
        if abs > 0 {
            let prev = src.as_bytes()[abs - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' {
                pos = abs + 5;
                continue;
            }
        }
        let rest = &src[abs + 5..];
        let Some(open_rel) = rest.find('{') else {
            break;
        };
        let header = rest[..open_rel].trim();
        if header.contains(" for ") || header.contains(';') {
            pos = abs + 5 + open_rel;
            continue;
        }
        let type_name = header
            .split('<')
            .next()
            .unwrap_or(header)
            .split_whitespace()
            .last()
            .unwrap_or("")
            .to_owned();
        let body_start = abs + 5 + open_rel;
        if let Some(body_end) = matching_brace_end(src, body_start) {
            if !type_name.is_empty() {
                out.push((type_name, src[body_start + 1..body_end - 1].to_owned()));
            }
            pos = body_end;
        } else {
            break;
        }
    }
    out
}

fn extract_fn_body(impl_body: &str, fn_name: &str) -> Option<String> {
    let needle = format!("fn {fn_name}(");
    let abs = impl_body.find(&needle)?;
    let rest = &impl_body[abs + needle.len()..];
    let open_rel = rest.find('{')?;
    let body_start = abs + needle.len() + open_rel;
    let body_end = matching_brace_end(impl_body, body_start)?;
    Some(impl_body[body_start + 1..body_end - 1].to_owned())
}

fn matching_brace_end(src: &str, open_idx: usize) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut depth: i32 = 0;
    let mut in_str = false;
    let mut escaped = false;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

fn parse_match_variant_u16(
    fn_body: &str,
    const_map: &BTreeMap<String, u16>,
) -> BTreeMap<String, u16> {
    let mut out = BTreeMap::new();
    let Some(match_open) = fn_body
        .find("match ")
        .and_then(|m| fn_body[m..].find('{').map(|o| m + o))
    else {
        return out;
    };
    let Some(match_end) = matching_brace_end(fn_body, match_open) else {
        return out;
    };
    let body = &fn_body[match_open + 1..match_end - 1];
    for arm in split_top_level_commas(body) {
        let Some((lhs, rhs)) = arm.split_once("=>") else {
            continue;
        };
        let rhs_trim = rhs.trim();
        let value = parse_u16_expr(rhs_trim, const_map);
        let Some(code) = value else {
            continue;
        };
        for pat in lhs.split('|') {
            if let Some(var) = extract_self_variant_name(pat) {
                out.insert(var, code);
            }
        }
    }
    out
}

fn parse_match_variant_u8(
    fn_body: &str,
    exit_const_map: &BTreeMap<String, u8>,
) -> BTreeMap<String, u8> {
    let mut out = BTreeMap::new();
    let Some(match_open) = fn_body
        .find("match ")
        .and_then(|m| fn_body[m..].find('{').map(|o| m + o))
    else {
        return out;
    };
    let Some(match_end) = matching_brace_end(fn_body, match_open) else {
        return out;
    };
    let body = &fn_body[match_open + 1..match_end - 1];
    for arm in split_top_level_commas(body) {
        let Some((lhs, rhs)) = arm.split_once("=>") else {
            continue;
        };
        let rhs_trim = rhs.trim();
        let inner = rhs_trim
            .strip_prefix("Some(")
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(rhs_trim)
            .trim();
        let Some(ex) = inner
            .parse::<u8>()
            .ok()
            .or_else(|| exit_const_map.get(inner).copied())
        else {
            continue;
        };
        for pat in lhs.split('|') {
            if let Some(var) = extract_self_variant_name(pat) {
                out.insert(var, ex);
            }
        }
    }
    out
}

fn parse_u16_expr(expr: &str, const_map: &BTreeMap<String, u16>) -> Option<u16> {
    let inner = expr
        .strip_prefix("Some(")
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(expr)
        .trim();
    if let Ok(v) = inner.replace('_', "").parse::<u16>() {
        return Some(v);
    }
    const_map.get(inner).copied()
}

fn extract_self_variant_name(pat: &str) -> Option<String> {
    let idx = pat.find("Self::")?;
    let tail = &pat[idx + "Self::".len()..];
    let name: String = tail
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if name.is_empty() { None } else { Some(name) }
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let bytes = s.as_bytes();
    let mut depth_brace = 0i32;
    let mut depth_paren = 0i32;
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'{' => depth_brace += 1,
            b'}' => depth_brace -= 1,
            b'(' => depth_paren += 1,
            b')' => depth_paren -= 1,
            b',' if depth_brace == 0 && depth_paren == 0 => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < s.len() {
        parts.push(&s[start..]);
    }
    parts
}

// ============================================================================
// CLI Subcommand: `xtask check-refusals [--planted <case>] [--json]`
// ============================================================================

/// All planted-negative scenarios accepted by `xtask check-refusals --planted <case>`.
pub const PLANTED_CASES: &[&str] = &[
    "row-with-exit",
    "bare-none-hint",
    "terminal-rule-change",
    "unknown-effect-non-reconcile",
    "tombstone-redefined",
    "broken-stage-pair",
    "appendix-i-drift",
    "unregistered-code",
    "wrong-exit-enum",
    "wrong-exit-struct",
    "fix-cmd-not-in-verbs",
];

/// Execute `xtask check-refusals [--planted <case>] [--json]`, returning `(exit, stdout, stderr)`.
pub fn execute_check_refusals_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let mut planted: Option<String> = None;
    let mut json_mode = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--planted" => {
                if i + 1 >= args.len() {
                    return (
                        2,
                        String::new(),
                        format!(
                            "FDCARE-REF-346: --planted requires a case name ({PLANTED_CASES:?}) [fix: pass one of {PLANTED_CASES:?}]\n"
                        ),
                    );
                }
                planted = Some(args[i + 1].clone());
                i += 2;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!(
                        "FDCARE-REF-346: unknown check-refusals flag '{other}' [fix: use `xtask check-refusals [--planted <case>] [--json]`]\n"
                    ),
                );
            }
        }
    }

    if let Some(case_name) = planted {
        return run_planted_check_refusals(repo_root, &case_name, json_mode);
    }

    match check_gate_reg_01(repo_root) {
        Ok(report) => {
            let stdout = if json_mode {
                format!("{}\n", report.to_json())
            } else {
                format!(
                    "GATE-REG-01 PASS: active={} tombstones={} families={} app_i={} plan_codes={} workspace_files={} literals={} consts={} variants={} skipped_planted_lines={} skipped_planted_fns={} mismatches=0\n",
                    report.active_codes,
                    report.tombstoned_codes,
                    report.families,
                    report.appendix_i_rows_checked,
                    report.plan_table_codes_checked,
                    report.workspace_files_scanned,
                    report.workspace_code_literals_checked,
                    report.workspace_constants_checked,
                    report.workspace_enum_variants_checked,
                    report.skipped_planted_lines,
                    report.skipped_planted_fns,
                )
            };
            (0, stdout, String::new())
        }
        Err(findings) => {
            let exit = findings.first().map_or(8, |f| f.exit_code);
            let code = findings
                .first()
                .map_or("FDCARE-REF-526", |f| f.refusal_code);
            let fix = findings
                .first()
                .map_or("fix refusal registry / workspace mismatch", |f| f.fix);
            let stdout = if json_mode {
                format!(
                    "{{\"ok\":false,\"gate\":\"GATE-REG-01\",\"refusal_code\":\"{code}\",\"refusal_fix\":\"{}\",\"finding_count\":{}}}\n",
                    escape_json_str(fix),
                    findings.len()
                )
            } else {
                String::new()
            };
            let stderr = findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            (exit, stdout, stderr)
        }
    }
}

/// Isolated temp copy of the minimal files needed to test planted `GATE-REG-01` and
/// workspace-scanner negatives without ever mutating the real repo.
struct RefusalSandbox {
    root: PathBuf,
}

impl RefusalSandbox {
    fn clone_minimal(repo_root: &Path, label: &str) -> Result<Self, String> {
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let root = std::env::temp_dir().join(format!("fdcare-refusal-sb-{label}-{pid}-{seq}"));
        fs::create_dir_all(root.join("registries")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("planning/plan_parts/tools")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("crates/fdcare-sample/src")).map_err(|e| e.to_string())?;

        for rel in [
            "registries/refusals.toml",
            "registries/refusal_families.toml",
            "registries/verbs.toml",
        ] {
            fs::copy(repo_root.join(rel), root.join(rel)).map_err(|e| format!("{rel}: {e}"))?;
        }

        // Copy plan parts and refusal_catalog.py so plan-table comparison runs natively on the copy.
        let plan_dir = repo_root.join("planning/plan_parts");
        for entry in fs::read_dir(&plan_dir)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let p = entry.path();
            if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md") {
                fs::copy(&p, root.join("planning/plan_parts").join(entry.file_name()))
                    .map_err(|e| e.to_string())?;
            }
        }
        fs::copy(
            repo_root.join("planning/plan_parts/tools/refusal_catalog.py"),
            root.join("planning/plan_parts/tools/refusal_catalog.py"),
        )
        .map_err(|e| e.to_string())?;

        // Seed one clean sample crate file matching active registry code 340 (exit 7).
        fs::write(
            root.join("crates/fdcare-sample/src/lib.rs"),
            "pub const REFUSAL_SAMPLE_ACT: u16 = 340;\npub const EXIT_SAMPLE_ACT: u8 = 7;\npub enum SampleRefusal { ActBlocked }\nimpl SampleRefusal {\n    pub const fn code(&self) -> u16 { match self { Self::ActBlocked => 340 } }\n    pub const fn exit_code(&self) -> u8 { match self { Self::ActBlocked => 7 } }\n}\n",
        )
        .map_err(|e| e.to_string())?;

        Ok(Self { root })
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for RefusalSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn apply_planted_refusal_case(sandbox_root: &Path, case_name: &str) -> Result<(), String> {
    match case_name {
        "row-with-exit" => {
            let p = sandbox_root.join("registries/refusals.toml");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen("code = 100\n", "code = 100\nexit = 3\n", 1);
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "bare-none-hint" => {
            let p = sandbox_root.join("registries/refusals.toml");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen("fix_hint = \"names the field\"", "fix_hint = \"none\"", 1);
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "terminal-rule-change" => {
            let p = sandbox_root.join("registries/refusals.toml");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen(
                "fix_cmd = \"fdcare world list\"",
                "fix_cmd = \"fdcare rules override --force\"",
                1,
            );
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "unknown-effect-non-reconcile" => {
            let p = sandbox_root.join("registries/refusals.toml");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen(
                "code = 506\nname = \"FaOutcomeUnknown\"\nfamily = \"FA-UNKNOWN\"\nowner = \"§33.8\"\nfix_cmd = \"fdcare fa reconcile --key\"\nfix_hint = \"`fdcare fa reconcile --key`\"\nrecovery = \"Reconcile\"",
                "code = 506\nname = \"FaOutcomeUnknown\"\nfamily = \"FA-UNKNOWN\"\nowner = \"§33.8\"\nfix_cmd = \"fdcare fa retry --key\"\nfix_hint = \"`fdcare fa retry --key`\"\nrecovery = \"RetryIdentical\"",
                1,
            );
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "tombstone-redefined" => {
            let p = sandbox_root.join("registries/refusals.toml");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push_str("\n[[refusal]]\nid = \"FDCARE-REF-181-reused\"\ncode = 181\nname = \"Resurrected\"\nfamily = \"UNITS\"\nowner = \"§8.6\"\nfix_hint = \"never reuse\"\nrecovery = \"ReviseRequest\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
            fs::write(&p, s).map_err(|e| e.to_string())
        }
        "broken-stage-pair" => {
            let p_ref = sandbox_root.join("registries/refusals.toml");
            let raw = fs::read_to_string(&p_ref).map_err(|e| e.to_string())?;
            let mut filtered = String::new();
            let mut skip = false;
            for line in raw.lines() {
                if line.trim() == "[[refusal]]" {
                    skip = false;
                }
                if line.trim() == "id = \"FDCARE-REF-700\"" {
                    if let Some(pos) = filtered.rfind("[[refusal]]") {
                        filtered.truncate(pos);
                    }
                    skip = true;
                    continue;
                }
                if !skip {
                    filtered.push_str(line);
                    filtered.push('\n');
                }
            }
            fs::write(&p_ref, filtered).map_err(|e| e.to_string())?;
            let p_fam = sandbox_root.join("registries/refusal_families.toml");
            let fraw = fs::read_to_string(&p_fam).map_err(|e| e.to_string())?;
            let fmut = fraw.replacen(
                "codes = [700, 701, 703, 704, 705, 706, 707, 708, 709]",
                "codes = [701, 703, 704, 705, 706, 707, 708, 709]",
                1,
            );
            fs::write(&p_fam, fmut).map_err(|e| e.to_string())
        }
        "appendix-i-drift" => {
            let p = sandbox_root.join("planning/plan_parts/PA_appendices_HIJ.md");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen(
                "| 100 | UnregisteredUnit | 3 | UNITS |",
                "| 100 | UnregisteredUnit | 7 | UNITS |",
                1,
            );
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "unregistered-code" => {
            let p = sandbox_root.join("crates/fdcare-sample/src/lib.rs");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push_str("\npub const REFUSAL_BOGUS: u16 = 998;\npub const MSG: &str = \"FDCARE-REF-998\";\n");
            fs::write(&p, s).map_err(|e| e.to_string())
        }
        "wrong-exit-enum" => {
            let p = sandbox_root.join("crates/fdcare-sample/src/lib.rs");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen("Self::ActBlocked => 7", "Self::ActBlocked => 3", 1);
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "wrong-exit-struct" => {
            let p = sandbox_root.join("crates/fdcare-sample/src/lib.rs");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push_str("\npub struct Finding { refusal_code: &'static str, exit_code: i32 }\npub fn bad() -> Finding { Finding { refusal_code: \"FDCARE-REF-524\", exit_code: 7 } }\n");
            fs::write(&p, s).map_err(|e| e.to_string())
        }
        "fix-cmd-not-in-verbs" => {
            let p = sandbox_root.join("registries/refusals.toml");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen(
                "fix_cmd = \"fdcare world list\"",
                "fix_cmd = \"fdcare nonexistent-verb --flag\"",
                1,
            );
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        other => Err(format!(
            "unknown planted case '{other}'; expected one of {:?}",
            PLANTED_CASES
        )),
    }
}

fn run_planted_check_refusals(
    repo_root: &Path,
    case_name: &str,
    json_mode: bool,
) -> (i32, String, String) {
    let sb = match RefusalSandbox::clone_minimal(repo_root, case_name) {
        Ok(s) => s,
        Err(e) => {
            return (
                8,
                String::new(),
                format!(
                    "FDCARE-REF-526: failed to build refusal sandbox: {e} [fix: verify repo layout]\n"
                ),
            );
        }
    };
    if let Err(e) = apply_planted_refusal_case(sb.path(), case_name) {
        return (
            2,
            String::new(),
            format!("FDCARE-REF-346: {e} [fix: use a valid --planted case name]\n"),
        );
    }

    match check_gate_reg_01(sb.path()) {
        Ok(_) => {
            let stdout = if json_mode {
                format!(
                    "{{\"ok\":true,\"planted\":\"{}\",\"unexpected_pass\":true}}\n",
                    escape_json_str(case_name)
                )
            } else {
                String::new()
            };
            let stderr = format!(
                "FDCARE-REF-526: planted negative '{case_name}' unexpectedly passed GATE-REG-01 [fix: tighten refusal validator]\n"
            );
            (0, stdout, stderr)
        }
        Err(findings) => {
            let exit = findings.first().map_or(8, |f| f.exit_code);
            let code = findings
                .first()
                .map_or("FDCARE-REF-526", |f| f.refusal_code);
            let fix = findings
                .first()
                .map_or("fix refusal registry invariant", |f| f.fix);
            let rule = findings.first().map_or("gate-reg-01", |f| f.rule);
            let stdout = if json_mode {
                format!(
                    "{{\"ok\":false,\"planted\":\"{}\",\"rule\":\"{rule}\",\"refusal_code\":\"{code}\",\"refusal_fix\":\"{}\",\"finding_count\":{}}}\n",
                    escape_json_str(case_name),
                    escape_json_str(fix),
                    findings.len()
                )
            } else {
                String::new()
            };
            let stderr = findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            (exit, stdout, stderr)
        }
    }
}

fn json_field<'a>(val: &'a JsonValue, key: &str) -> Option<&'a JsonValue> {
    val.as_object().and_then(|o| o.get(key))
}

// ============================================================================
// Disjoint Sub-Build Helper for `fdcare` CLI Binary (never deadlocks .cargo-lock)
// ============================================================================

/// Resolve or compile the workspace `fdcare` binary in a disjoint `*-fdcare-subbuild` target
/// directory so invoking it from inside `cargo test -p xtask` never deadlocks on the outer
/// `cargo test`'s `.cargo-lock`.
pub fn resolve_or_build_fdcare_bin(repo_root: &Path) -> Result<PathBuf, String> {
    for key in ["CARGO_BIN_EXE_fdcare", "FDCARE_BIN"] {
        if let Some(raw) = std::env::var_os(key) {
            let p = PathBuf::from(raw);
            if p.is_file() {
                return Ok(p);
            }
        }
    }

    let candidates = candidate_fdcare_bin_paths(repo_root);
    let existing = candidates.iter().find(|p| p.is_file()).cloned();
    if let Some(ref found) = existing
        && fdcare_binary_is_fresh(found, repo_root)
    {
        return Ok(found.clone());
    }

    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");
    let build_res = build_fdcare_bin(repo_root, true).or_else(|offline_err| {
        if net_denied {
            Err(offline_err)
        } else {
            build_fdcare_bin(repo_root, false)
                .map_err(|online_err| format!("{offline_err}; online retry failed: {online_err}"))
        }
    });

    match build_res {
        Ok(()) => {
            let refreshed = candidate_fdcare_bin_paths(repo_root);
            refreshed
                .iter()
                .find(|p| p.is_file())
                .cloned()
                .ok_or_else(|| {
                    format!(
                        "cargo build succeeded for `{FDCARE_BIN_NAME}`, but binary was not found in {refreshed:?}"
                    )
                })
        }
        Err(build_err) => {
            if let Some(found) = existing
                && net_denied
            {
                return Ok(found);
            }
            Err(build_err)
        }
    }
}

fn inferred_target_dir_from_current_exe() -> Option<PathBuf> {
    if std::env::var_os("CARGO_TARGET_DIR").is_some() {
        return None;
    }
    let cur = std::env::current_exe().ok()?;
    for ancestor in cur.ancestors().skip(1) {
        if let Some(name) = ancestor.file_name().and_then(|s| s.to_str())
            && (name == "debug" || name == "release")
            && let Some(target_dir) = ancestor.parent()
            && (target_dir.join("CACHEDIR.TAG").is_file()
                || target_dir.join(".rustc_info.json").is_file())
        {
            return Some(target_dir.to_path_buf());
        }
    }
    None
}

fn fdcare_subbuild_target_dir(repo_root: &Path) -> PathBuf {
    if let Some(raw) = std::env::var_os("CARGO_TARGET_DIR")
        && !raw.is_empty()
    {
        let p = PathBuf::from(raw);
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("target");
        return p.with_file_name(format!("{name}-fdcare-subbuild"));
    }
    if let Some(td) = inferred_target_dir_from_current_exe() {
        let name = td.file_name().and_then(|s| s.to_str()).unwrap_or("target");
        return td.with_file_name(format!("{name}-fdcare-subbuild"));
    }
    repo_root.join("target").join("bd028-fdcare-subbuild")
}

fn build_fdcare_bin(repo_root: &Path, offline: bool) -> Result<(), String> {
    let subbuild_dir = fdcare_subbuild_target_dir(repo_root);
    let mut cmd = Command::new("cargo");
    cmd.env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .arg("build");
    if offline {
        cmd.arg("--offline");
    }
    cmd.arg("--target-dir").arg(&subbuild_dir);
    cmd.args([
        "--locked",
        "-j",
        "1",
        "-p",
        "fdcare-cli",
        "--bin",
        FDCARE_BIN_NAME,
    ])
    .current_dir(repo_root);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke `cargo build` for `{FDCARE_BIN_NAME}`: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        Err(format!(
            "`cargo build` (offline={offline}) exited with {}: {tail}",
            out.status
        ))
    }
}

fn candidate_fdcare_bin_paths(repo_root: &Path) -> Vec<PathBuf> {
    let exe_name = if cfg!(windows) {
        format!("{FDCARE_BIN_NAME}.exe")
    } else {
        FDCARE_BIN_NAME.to_owned()
    };
    let mut out = Vec::new();
    let sub = fdcare_subbuild_target_dir(repo_root);
    out.push(sub.join("debug").join(&exe_name));
    out.push(sub.join("release").join(&exe_name));
    if let Some(raw) = std::env::var_os("CARGO_TARGET_DIR")
        && !raw.is_empty()
    {
        let p = PathBuf::from(raw);
        out.push(p.join("debug").join(&exe_name));
        out.push(p.join("release").join(&exe_name));
    }
    if let Some(td) = inferred_target_dir_from_current_exe() {
        out.push(td.join("debug").join(&exe_name));
        out.push(td.join("release").join(&exe_name));
    }
    out.push(repo_root.join("target").join("debug").join(&exe_name));
    out.push(repo_root.join("target").join("release").join(&exe_name));
    out
}

fn fdcare_binary_is_fresh(bin: &Path, repo_root: &Path) -> bool {
    let Ok(bin_mtime) = fs::metadata(bin).and_then(|m| m.modified()) else {
        return false;
    };
    let inputs = [
        repo_root.join("crates/fdcare-cli/src/main.rs"),
        repo_root.join("crates/fdcare-cli/src/lib.rs"),
        repo_root.join("crates/fdcare-cli/src/verbs.rs"),
        repo_root.join("crates/fdcare-cli/src/robot_docs.rs"),
        repo_root.join("crates/fdcare-cli/src/envelope.rs"),
        repo_root.join("crates/fdcare-cli/Cargo.toml"),
        repo_root.join("crates/fdcare-core/src/refusal.rs"),
        repo_root.join("registries/refusals.toml"),
        repo_root.join("registries/refusal_families.toml"),
        repo_root.join("registries/verbs.toml"),
        repo_root.join("registries/no_claim_words.toml"),
        repo_root.join("registries/interlocks.toml"),
        repo_root.join("registries/reserved_acts.toml"),
        repo_root.join("registries/allowlist.toml"),
        repo_root.join("registries/formats.toml"),
    ];
    for p in inputs {
        if let Ok(mtime) = fs::metadata(&p).and_then(|m| m.modified())
            && mtime > bin_mtime
        {
            return false;
        }
    }
    true
}

fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// Validate `CommandTemplate` syntax on every active row in `registries/refusals.toml`.
pub fn verify_all_fix_commands_parse(catalog: &RefusalCatalog) -> Result<usize, Vec<String>> {
    let mut count = 0usize;
    let mut errs = Vec::new();
    for entry in catalog.active_entries().values() {
        if let Some(cmd) = &entry.planned_fix_cmd {
            count += 1;
            let rendered = cmd.render_display();
            if let Err(e) = CommandTemplate::parse(&rendered) {
                errs.push(format!("code {}: {e}", entry.code));
            }
        }
    }
    if errs.is_empty() {
        Ok(count)
    } else {
        Err(errs)
    }
}

// ============================================================================
// Unit Tests (`unit:xtask::refusals`)
// ============================================================================

#[cfg(test)]
mod tests {
    use fdcare_core::refusal::KNOWN_TOMBSTONED_CODES;

    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives directly under workspace root")
            .to_path_buf()
    }

    #[test]
    fn gate_reg_01_passes_both_ways_with_zero_mismatches_on_live_repo() {
        let root = repo_root();
        let report = check_gate_reg_01(&root)
            .unwrap_or_else(|errs| panic!("GATE-REG-01 failed on live repo: {errs:#?}"));
        assert_eq!(report.active_codes, 360);
        assert_eq!(report.tombstoned_codes, 4);
        assert_eq!(report.families, 71);
        assert_eq!(report.robot_docs_refusals_checked, 360);
        assert_eq!(report.robot_docs_families_checked, 71);
        assert_eq!(report.appendix_i_rows_checked, 360);
        assert_eq!(report.appendix_i_retired_checked, 4);
        assert_eq!(report.appendix_i_stage_pairs_checked, 4);
        assert_eq!(report.plan_table_codes_checked, 360);
        assert!(report.plan_table_occurrences_checked >= 650);
        assert!(report.workspace_files_scanned >= 20);
        assert!(report.workspace_code_literals_checked >= 50);
        assert!(report.workspace_enum_variants_checked >= 40);
        assert_eq!(report.skipped_planted_lines, 2);
        assert_eq!(report.skipped_planted_fns, 14);
    }

    #[test]
    fn scanner_reports_exact_exemption_counts_in_text_and_json() {
        let root = repo_root();
        let (code_txt, out_txt, err_txt) = execute_check_refusals_subcommand(&[], &root);
        assert_eq!(
            code_txt, 0,
            "check-refusals text failed: out={out_txt} err={err_txt}"
        );
        assert!(
            out_txt.contains("skipped_planted_lines=2 skipped_planted_fns=14"),
            "check-refusals text output must print exact exemption counts; got: {out_txt}"
        );

        let (code_json, out_json, err_json) =
            execute_check_refusals_subcommand(&["--json".to_owned()], &root);
        assert_eq!(
            code_json, 0,
            "check-refusals --json failed: out={out_json} err={err_json}"
        );
        let parsed = parse_json(out_json.trim()).expect("parse check-refusals json");
        assert_eq!(
            json_field(&parsed, "skipped_planted_lines").and_then(JsonValue::as_i128),
            Some(2)
        );
        assert_eq!(
            json_field(&parsed, "skipped_planted_fns").and_then(JsonValue::as_i128),
            Some(14)
        );
    }

    #[test]
    fn all_ten_planted_negatives_are_rejected_by_gate_reg_01_and_workspace_scanner() {
        let root = repo_root();
        // Baseline minimal sandbox passes cleanly before any planted mutation.
        let clean = RefusalSandbox::clone_minimal(&root, "clean-baseline").expect("sandbox");
        check_gate_reg_01(clean.path())
            .unwrap_or_else(|errs| panic!("clean minimal sandbox must pass: {errs:#?}"));

        for &case in PLANTED_CASES {
            let sb = RefusalSandbox::clone_minimal(&root, case).expect("sandbox");
            apply_planted_refusal_case(sb.path(), case).expect("apply planted case");
            let errs = check_gate_reg_01(sb.path())
                .expect_err(&format!("planted negative '{case}' MUST fail GATE-REG-01"));
            assert!(
                !errs.is_empty(),
                "planted negative '{case}' produced empty findings"
            );
            assert!(
                errs.iter()
                    .all(|e| e.exit_code == 8 && e.refusal_code == "FDCARE-REF-526"),
                "planted negative '{case}' unexpected finding metadata: {errs:?}"
            );
        }
    }

    #[test]
    fn golden_30_codes_cover_every_exit_2_through_9_and_tombstones_never_live() {
        let root = repo_root();
        let cat = load_repo_catalog(&root).expect("load repo catalog");
        assert_eq!(WHY_GOLDEN_30_CODES.len(), 30);
        let mut exits = BTreeSet::new();
        for code in WHY_GOLDEN_30_CODES {
            let entry = cat
                .get_active(code)
                .unwrap_or_else(|| panic!("WHY_GOLDEN_30_CODES contains inactive code {code}"));
            exits.insert(entry.exit.as_u8());
        }
        assert_eq!(
            exits.into_iter().collect::<Vec<_>>(),
            vec![2, 3, 4, 5, 6, 7, 8, 9]
        );

        for &t in KNOWN_TOMBSTONED_CODES {
            assert!(cat.get_tombstone(t).is_some());
            assert!(cat.get_active(t).is_none());
        }

        let cmd_count = verify_all_fix_commands_parse(&cat).expect("all fix_cmds parse");
        assert!(cmd_count >= 170);
    }
}
