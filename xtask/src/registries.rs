//! Registry generator, canonical BLAKE3 digester, H.1 shared lints, protected-registry CODEOWNERS
//! enforcement, and `e2e:registries` harness (`xtask registries`, `xtask check-registry-owners`;
//! plan §11.5, App. H.1–H.17; BD-007).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{
    CellVerdict, DataEncoding, DataPath, EditMode, LANE_SINK_CELL_COUNT, LaneClass,
    LaneSinkHistogram, LaneSinkKey, LaneSinkMatrix, Milestone, MoneyLiteral, RegistryError,
    RegistryMeta, RowStatus, SinkKind, TomlDocument, TomlValue, canonical_digest,
    load_distribution_targets, load_excluded_sources, load_kernels, load_lane_sink_matrix,
    load_lifts, load_meta, load_no_claim_words, load_refusal_families, load_refusals, load_sources,
    load_upstream_asks, load_verbs, parse_toml, row_is_compiled,
};

/// The 13 M0 registry files created and managed from BD-007.
pub const M0_REGISTRY_FILES: &[&str] = &[
    "refusals.toml",
    "refusal_families.toml",
    "no_claim_words.toml",
    "verbs.toml",
    "reserved_acts.toml",
    "lane_sink_matrix.toml",
    "lifts.toml",
    "upstream_asks.toml",
    "allowlist.toml",
    "kernels.toml",
    "sources.toml",
    "distribution_targets.toml",
    "excluded_sources.toml",
];

/// Protected registries (App. H.1, BD-007): never edited by an agent via any verb; require a
/// CODEOWNERS line naming a human owner, and the generator refuses to write them without an
/// explicit human-owner-approved diff flag.
pub const PROTECTED_REGISTRIES: &[&str] = &[
    "excluded_sources.toml",
    "lane_sink_matrix.toml",
    "distribution_targets.toml",
    "reserved_acts.toml",
    "action_classes.toml",
    "interlocks.toml",
    "coi_walls.toml",
    "channels.toml",
    "allowlist.toml",
    "fa_verbs.toml",
    "utterance_templates.toml",
    "feature_allowlist.toml",
    "no_claim_words.toml",
];

/// Valid `RecoveryClass` names (plan §11.4, App. H.3, App. I.1).
const VALID_RECOVERY_CLASSES: &[&str] = &[
    "RetryIdentical",
    "RefreshSnapshot",
    "ReviseRequest",
    "ProduceEvidence",
    "RequestHumanAct",
    "ProposeAmendment",
    "CapabilityUnavailable",
    "Reconcile",
    "Terminal",
];

/// Money-bearing field names where floating-point values are unconditionally forbidden (`INV-MONEY-1`).
const MONEY_FIELD_NAMES: &[&str] = &[
    "minor", "money", "amount", "price", "fee", "cost", "deposit", "balance",
];

/// Explicit personal-data field names rejected by `INV-P10` (`h1.pii.forbidden`).
const PII_KEY_NAMES: &[&str] = &[
    "decedent_name",
    "family_name",
    "person_name",
    "full_name",
    "home_address",
    "street_address",
    "ssn",
    "social_security_number",
    "birth_date",
    "date_of_birth",
    "dob",
    "phone_number",
    "personal_email",
];

/// Structured lint violation identifying file, row id, rule id, refusal code, exit code, and fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryLintFinding {
    pub file: String,
    pub row_id: String,
    pub rule: &'static str,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub detail: String,
}

impl fmt::Display for RegistryLintFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] file={} row={} (exit {}): {} [fix: {}]",
            self.refusal_code,
            self.rule,
            self.file,
            self.row_id,
            self.exit_code,
            self.detail,
            self.fix
        )
    }
}

/// Summary of `check_registries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryCheckReport {
    pub active_milestone: Milestone,
    pub files_checked: usize,
    pub rows_checked: usize,
    pub protected_owners_verified: usize,
    pub digests: BTreeMap<String, String>,
}

/// Summary of `check_registry_owners`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnersReport {
    pub codeowners_path: String,
    pub protected_entries_verified: usize,
}

/// Summary of `generate_registries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateReport {
    pub generated_files: Vec<String>,
    pub digests: BTreeMap<String, String>,
}

/// Active compiled snapshot produced from `registries/*.toml` at the active milestone.
/// `Proposed` rows and rows with `milestone > active_milestone` compile to nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledRegistries {
    pub active_milestone: Milestone,
    pub refusal_families: Vec<fdcare_core::registry::RefusalFamilyRow>,
    pub refusals: Vec<fdcare_core::registry::RefusalRow>,
    pub no_claim_words: Vec<fdcare_core::registry::NoClaimWordRow>,
    pub verbs: Vec<fdcare_core::registry::VerbSeedRow>,
    pub kernels: Vec<fdcare_core::registry::KernelRow>,
    pub lifts: Vec<fdcare_core::registry::LiftRow>,
    pub analogues: Vec<fdcare_core::registry::AnalogueRow>,
    pub upstream_asks: Vec<fdcare_core::registry::UpstreamAskRow>,
    pub sources: Vec<fdcare_core::registry::SourceRow>,
    pub excluded_sources: Vec<fdcare_core::registry::ExcludedSourceRow>,
    pub distribution_targets: Vec<fdcare_core::registry::DistributionTargetRow>,
    pub lane_sink_matrix: LaneSinkMatrix,
}

/// Returns `true` if `file_name` (basename under `registries/`) is a protected registry (App. H.1).
pub fn is_protected_registry(file_name: &str) -> bool {
    PROTECTED_REGISTRIES.contains(&file_name)
}

/// `xtask check-registry-owners`: verify every protected registry has a CODEOWNERS line naming
/// at least one human owner (`@<handle>`).
pub fn check_registry_owners(repo_root: &Path) -> Result<OwnersReport, Vec<RegistryLintFinding>> {
    let candidates = [
        repo_root.join(".github").join("CODEOWNERS"),
        repo_root.join("CODEOWNERS"),
    ];
    let Some(codeowners_path) = candidates.into_iter().find(|p| p.is_file()) else {
        return Err(vec![RegistryLintFinding {
            file: ".github/CODEOWNERS".to_owned(),
            row_id: "-".to_owned(),
            rule: "h1.protected.codeowners",
            refusal_code: "FDCARE-REF-524",
            exit_code: 8,
            fix: "add .github/CODEOWNERS with human owners for all protected registries",
            detail: "neither .github/CODEOWNERS nor CODEOWNERS exists".to_owned(),
        }]);
    };

    let raw = fs::read_to_string(&codeowners_path).map_err(|e| {
        vec![RegistryLintFinding {
            file: codeowners_path.display().to_string(),
            row_id: "-".to_owned(),
            rule: "h1.protected.codeowners",
            refusal_code: "FDCARE-REF-524",
            exit_code: 8,
            fix: "ensure CODEOWNERS is readable UTF-8",
            detail: format!("failed to read CODEOWNERS: {e}"),
        }]
    })?;

    let mut rules: Vec<(String, Vec<String>)> = Vec::new();
    for line in raw.lines() {
        let stripped = line.split('#').next().unwrap_or("").trim();
        if stripped.is_empty() {
            continue;
        }
        let mut parts = stripped.split_whitespace();
        let Some(pattern) = parts.next() else {
            continue;
        };
        let owners: Vec<String> = parts.map(str::to_owned).collect();
        rules.push((pattern.to_owned(), owners));
    }

    let mut failures = hosted_workflows(repo_root);
    let mut verified = 0usize;
    let rel_codeowners = codeowners_path
        .strip_prefix(repo_root)
        .unwrap_or(&codeowners_path)
        .display()
        .to_string();

    for &protected in PROTECTED_REGISTRIES {
        let target_a = format!("/registries/{protected}");
        let target_b = format!("registries/{protected}");
        let matching_owners = rules.iter().find_map(|(pat, owners)| {
            if pat == &target_a || pat == &target_b {
                Some(owners)
            } else {
                None
            }
        });
        match matching_owners {
            None => failures.push(RegistryLintFinding {
                file: format!("registries/{protected}"),
                row_id: protected.to_owned(),
                rule: "h1.protected.codeowners",
                refusal_code: "FDCARE-REF-524",
                exit_code: 8,
                fix: "add an explicit CODEOWNERS line naming a human owner for this protected registry",
                detail: format!(
                    "protected registry 'registries/{protected}' has no entry in {rel_codeowners}"
                ),
            }),
            Some(owners) => {
                let has_human = owners.iter().any(|o| is_human_codeowner(o));
                if has_human {
                    verified += 1;
                } else {
                    failures.push(RegistryLintFinding {
                        file: format!("registries/{protected}"),
                        row_id: protected.to_owned(),
                        rule: "h1.protected.codeowners",
                        refusal_code: "FDCARE-REF-524",
                        exit_code: 8,
                        fix: "name a human @owner in CODEOWNERS (never empty or bot/agent)",
                        detail: format!(
                            "protected registry 'registries/{protected}' in {rel_codeowners} lacks a human owner (found {owners:?})"
                        ),
                    });
                }
            }
        }
    }

    if failures.is_empty() {
        Ok(OwnersReport {
            codeowners_path: rel_codeowners,
            protected_entries_verified: verified,
        })
    } else {
        Err(failures)
    }
}

/// This repository runs no hosted workflow, so its folder may hold nothing: not a definition with
/// another extension or trigger, not a link to one, and not a folder that cannot be read.
pub(crate) fn hosted_workflows(repo_root: &Path) -> Vec<RegistryLintFinding> {
    const FOLDER: &str = ".github/workflows";
    let folder = repo_root.join(FOLDER);
    let found: Vec<String> = match fs::symlink_metadata(&folder) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Ok(meta) if meta.is_dir() => match fs::read_dir(&folder) {
            Ok(entries) => entries
                .map(|entry| match entry {
                    Ok(entry) => format!("{FOLDER}/{}", entry.file_name().to_string_lossy()),
                    Err(e) => format!("{FOLDER} (unreadable: {e})"),
                })
                .collect(),
            Err(e) => vec![format!("{FOLDER} (unreadable: {e})")],
        },
        Ok(_) => vec![format!("{FOLDER} (not a folder)")],
        Err(e) => vec![format!("{FOLDER} (unreadable: {e})")],
    };
    let mut findings: Vec<RegistryLintFinding> = found
        .into_iter()
        .map(|file| RegistryLintFinding {
            detail: format!("{file} would run on a hosted runner"),
            file,
            row_id: "-".to_owned(),
            rule: "owner.no_hosted_workflow",
            refusal_code: "FDCARE-REF-524",
            exit_code: 8,
            fix: "run the check through scripts/owner-verification.yaml instead",
        })
        .collect();
    findings.sort_by(|a, b| a.file.cmp(&b.file));
    findings
}

fn is_human_codeowner(owner: &str) -> bool {
    let Some(handle) = owner.strip_prefix('@') else {
        return false;
    };
    if handle.is_empty() {
        return false;
    }
    let lower = handle.to_ascii_lowercase();
    if lower.contains("bot") || lower.contains("agent") || lower == "ai" {
        return false;
    }
    handle
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'/')
}

/// Compute canonical BLAKE3 digests for one registry file or all `registries/*.toml` files.
pub fn digest_registries(
    repo_root: &Path,
    single_file: Option<&str>,
) -> Result<BTreeMap<String, String>, Vec<RegistryLintFinding>> {
    let reg_dir = repo_root.join("registries");
    let files = match single_file {
        Some(name) => vec![normalize_registry_basename(name)],
        None => discover_registry_files(&reg_dir)?,
    };

    let mut out = BTreeMap::new();
    let mut failures = Vec::new();
    for file in files {
        let path = reg_dir.join(&file);
        match read_and_parse_registry(&path, &file) {
            Ok(doc) => {
                out.insert(file, canonical_digest(&doc).to_hex());
            }
            Err(f) => failures.push(*f),
        }
    }

    if failures.is_empty() {
        Ok(out)
    } else {
        Err(failures)
    }
}

/// Render the canonical `registries/excluded_sources.toml` content deterministically from a parsed
/// `sources.toml` document.
pub fn render_excluded_sources_toml(
    sources_doc: &TomlDocument,
) -> Result<(String, Digest32), String> {
    let mut rows: Vec<(String, String, String, String, Vec<String>, String)> = Vec::new();
    if let Some(arr) = sources_doc.get("source").and_then(TomlValue::as_array) {
        for item in arr {
            let Some(tbl) = item.as_table() else {
                continue;
            };
            let disposition = tbl
                .get("disposition")
                .and_then(TomlValue::as_str)
                .unwrap_or("");
            let tier = tbl.get("tier").and_then(TomlValue::as_str).unwrap_or("");
            if disposition != "Excluded" && tier != "T3" {
                continue;
            }
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .unwrap_or("active");
            if status == "proposed" {
                continue;
            }
            let source_id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let name = tbl
                .get("name")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let ground = tbl
                .get("exclusion_ground")
                .and_then(TomlValue::as_str)
                .unwrap_or("LicenceRequired")
                .to_owned();
            let basis = tbl
                .get("exclusion_basis")
                .and_then(TomlValue::as_str)
                .unwrap_or("Excluded T3 source per R6 public-data catalog (App. F.3).")
                .to_owned();
            let anchors = tbl
                .get("anchors")
                .and_then(TomlValue::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(TomlValue::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_else(|| vec!["E370".to_owned(), "App.F.3".to_owned()]);
            let milestone = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .unwrap_or("M0")
                .to_owned();
            rows.push((source_id, name, ground, basis, anchors, milestone));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));

    let mut body = String::new();
    body.push_str("# GENERATED FILE — DO NOT HAND-EDIT (App. H.1, H.7, App. F.3; INV-DATA-6).\n");
    body.push_str("# Generated deterministically from `registries/sources.toml` by `xtask registries generate`.\n");
    body.push_str(
        "# Any fetch or reference matching a row here refuses FDCARE-REF-257 (exit 7).\n\n",
    );
    body.push_str("[meta]\n");
    body.push_str("schema = \"fdcare.excluded_sources/1\"\n");
    body.push_str("owner = \"§32.6\"\n");
    body.push_str("edit = \"generated\"\n");
    body.push_str("milestone = \"M0\"\n");
    body.push_str("digest = \"__DIGEST_PLACEHOLDER__\"\n");

    for (source_id, name, ground, basis, anchors, milestone) in rows {
        let excl_id = format!("excl-{source_id}");
        body.push_str("\n[[excluded]]\n");
        body.push_str(&format!("id = {}\n", quote_toml(&excl_id)));
        body.push_str(&format!("source_id = {}\n", quote_toml(&source_id)));
        body.push_str(&format!("name = {}\n", quote_toml(&name)));
        body.push_str(&format!("ground = {}\n", quote_toml(&ground)));
        body.push_str(&format!("basis = {}\n", quote_toml(&basis)));
        body.push_str("fact = true\n");
        let anchors_str = anchors
            .iter()
            .map(|a| quote_toml(a))
            .collect::<Vec<_>>()
            .join(", ");
        body.push_str(&format!("anchors = [{anchors_str}]\n"));
        body.push_str("status = \"active\"\n");
        body.push_str(&format!("milestone = {}\n", quote_toml(&milestone)));
    }

    let preliminary = body.replace("__DIGEST_PLACEHOLDER__", &"0".repeat(64));
    let parsed = parse_toml(&preliminary).map_err(|e| format!("generated TOML invalid: {e}"))?;
    let digest = canonical_digest(&parsed);
    let final_toml = body.replace("__DIGEST_PLACEHOLDER__", &digest.to_hex());
    Ok((final_toml, digest))
}

/// `xtask registries generate [--approve-protected]`: regenerate derived registries
/// (`excluded_sources.toml` from `sources.toml`). Refuses to write any protected registry unless
/// `approve_protected` is explicitly set (human-owner-approved diff; App. H.1).
pub fn generate_registries(
    repo_root: &Path,
    approve_protected: bool,
) -> Result<GenerateReport, Vec<RegistryLintFinding>> {
    let reg_dir = repo_root.join("registries");
    let target_name = "excluded_sources.toml";

    if is_protected_registry(target_name) && !approve_protected {
        return Err(vec![RegistryLintFinding {
            file: format!("registries/{target_name}"),
            row_id: target_name.to_owned(),
            rule: "h1.protected.generate_refused",
            refusal_code: "FDCARE-REF-524",
            exit_code: 8,
            fix: "protected registries require a human-owner-approved diff (--approve-protected)",
            detail: format!(
                "refusing to write protected registry 'registries/{target_name}' without explicit human approval"
            ),
        }]);
    }

    let sources_path = reg_dir.join("sources.toml");
    let sources_doc =
        read_and_parse_registry(&sources_path, "sources.toml").map_err(|f| vec![*f])?;
    let (rendered, digest) = render_excluded_sources_toml(&sources_doc).map_err(|msg| {
        vec![RegistryLintFinding {
            file: format!("registries/{target_name}"),
            row_id: "-".to_owned(),
            rule: "h1.generated.render",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix invalid source rows in registries/sources.toml",
            detail: msg,
        }]
    })?;

    let target_path = reg_dir.join(target_name);
    fs::write(&target_path, rendered).map_err(|e| {
        vec![RegistryLintFinding {
            file: format!("registries/{target_name}"),
            row_id: "-".to_owned(),
            rule: "h1.generated.write",
            refusal_code: "FDCARE-REF-515",
            exit_code: 5,
            fix: "ensure registries/ is writable",
            detail: format!("failed to write {}: {e}", target_path.display()),
        }]
    })?;

    let mut digests = BTreeMap::new();
    digests.insert(target_name.to_owned(), digest.to_hex());
    Ok(GenerateReport {
        generated_files: vec![target_name.to_owned()],
        digests,
    })
}

/// Compile active registry rows at the active milestone from `registries/allowlist.toml`.
/// `Proposed` rows and rows whose `milestone > active_milestone` compile to nothing (App. H.1).
pub fn compile_active_registries(repo_root: &Path) -> Result<CompiledRegistries, String> {
    let reg_dir = repo_root.join("registries");
    let allow_doc = parse_file_str(&reg_dir.join("allowlist.toml"))?;
    let allow_meta = load_meta(&allow_doc).map_err(|e| e.to_string())?;
    let active_milestone = allow_meta.active_milestone.unwrap_or(Milestone::M0);

    let fam_doc = parse_file_str(&reg_dir.join("refusal_families.toml"))?;
    let ref_doc = parse_file_str(&reg_dir.join("refusals.toml"))?;
    let nc_doc = parse_file_str(&reg_dir.join("no_claim_words.toml"))?;
    let verb_doc = parse_file_str(&reg_dir.join("verbs.toml"))?;
    let kern_doc = parse_file_str(&reg_dir.join("kernels.toml"))?;
    let lift_doc = parse_file_str(&reg_dir.join("lifts.toml"))?;
    let ask_doc = parse_file_str(&reg_dir.join("upstream_asks.toml"))?;
    let src_doc = parse_file_str(&reg_dir.join("sources.toml"))?;
    let excl_doc = parse_file_str(&reg_dir.join("excluded_sources.toml"))?;
    let dist_doc = parse_file_str(&reg_dir.join("distribution_targets.toml"))?;
    let matrix_doc = parse_file_str(&reg_dir.join("lane_sink_matrix.toml"))?;

    let (lifts, analogues) = load_lifts(&lift_doc, active_milestone).map_err(|e| e.to_string())?;
    Ok(CompiledRegistries {
        active_milestone,
        refusal_families: load_refusal_families(&fam_doc, active_milestone)
            .map_err(|e| e.to_string())?,
        refusals: load_refusals(&ref_doc, active_milestone).map_err(|e| e.to_string())?,
        no_claim_words: load_no_claim_words(&nc_doc, active_milestone)
            .map_err(|e| e.to_string())?,
        verbs: load_verbs(&verb_doc, active_milestone).map_err(|e| e.to_string())?,
        kernels: load_kernels(&kern_doc, active_milestone).map_err(|e| e.to_string())?,
        lifts,
        analogues,
        upstream_asks: load_upstream_asks(&ask_doc, active_milestone).map_err(|e| e.to_string())?,
        sources: load_sources(&src_doc, active_milestone).map_err(|e| e.to_string())?,
        excluded_sources: load_excluded_sources(&excl_doc, active_milestone)
            .map_err(|e| e.to_string())?,
        distribution_targets: load_distribution_targets(&dist_doc, active_milestone)
            .map_err(|e| e.to_string())?,
        lane_sink_matrix: load_lane_sink_matrix(&matrix_doc, active_milestone)
            .map_err(|e| e.to_string())?,
    })
}

/// `xtask registries check`: enforce all App. H.1 shared lints, cross-registry references,
/// generated-file integrity, CODEOWNERS human ownership, and ODR-07 empty `distribution_targets`.
pub fn check_registries(repo_root: &Path) -> Result<RegistryCheckReport, Vec<RegistryLintFinding>> {
    let reg_dir = repo_root.join("registries");
    let mut findings = Vec::new();

    // 1. Verify CODEOWNERS protects every protected registry.
    let protected_owners_verified = match check_registry_owners(repo_root) {
        Ok(report) => report.protected_entries_verified,
        Err(mut errs) => {
            findings.append(&mut errs);
            0
        }
    };

    // 2. Verify all 13 M0 registry files exist.
    for &required in M0_REGISTRY_FILES {
        if !reg_dir.join(required).is_file() {
            findings.push(RegistryLintFinding {
                file: format!("registries/{required}"),
                row_id: "-".to_owned(),
                rule: "h1.file.missing",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "create the missing M0 registry file with a valid [meta] block",
                detail: format!("required M0 registry file 'registries/{required}' is missing"),
            });
        }
    }

    // 3. Parse every `registries/*.toml` file and enforce per-file H.1 lints.
    let discovered = discover_registry_files(&reg_dir)?;
    let mut docs: BTreeMap<String, TomlDocument> = BTreeMap::new();
    let mut metas: BTreeMap<String, RegistryMeta> = BTreeMap::new();
    let mut digests: BTreeMap<String, String> = BTreeMap::new();
    let mut total_rows = 0usize;

    for file in &discovered {
        let path = reg_dir.join(file);
        let doc = match read_and_parse_registry(&path, file) {
            Ok(d) => d,
            Err(f) => {
                findings.push(*f);
                continue;
            }
        };

        let computed = canonical_digest(&doc);
        let computed_hex = computed.to_hex();
        digests.insert(file.clone(), computed_hex.clone());

        match load_meta(&doc) {
            Ok(meta) => {
                match meta.digest {
                    None => findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: "[meta]".to_owned(),
                        rule: "h1.meta.digest",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "run `xtask registries digest` and record the computed BLAKE3 digest",
                        detail: format!(
                            "registries/{file} [meta] missing required computed BLAKE3 digest (expected {computed_hex})"
                        ),
                    }),
                    Some(recorded) if recorded != computed => {
                        let rule = if meta.edit == EditMode::Generated {
                            "h1.generated.hand_edit"
                        } else {
                            "h1.meta.digest"
                        };
                        findings.push(RegistryLintFinding {
                            file: format!("registries/{file}"),
                            row_id: "[meta]".to_owned(),
                            rule,
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: if meta.edit == EditMode::Generated {
                                "regenerate with `xtask registries generate` (do not hand-edit generated registries)"
                            } else {
                                "recompute [meta] digest with `xtask registries digest` (never hand-type a digest)"
                            },
                            detail: format!(
                                "registries/{file} [meta] digest mismatch: recorded {}, computed {computed_hex}",
                                recorded.to_hex()
                            ),
                        });
                    }
                    Some(_) => {}
                }
                metas.insert(file.clone(), meta);
            }
            Err(err) => {
                let rule = if matches!(&err, RegistryError::InvalidValue { field, .. } if field == "digest")
                {
                    "h1.meta.digest"
                } else {
                    "h1.meta.invalid"
                };
                findings.push(RegistryLintFinding {
                    file: format!("registries/{file}"),
                    row_id: "[meta]".to_owned(),
                    rule,
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "fix [meta] schema, owner, edit, and computed BLAKE3 digest per App. H.1",
                    detail: format!("registries/{file}: {err}"),
                });
            }
        }

        // Recursive per-file lints: money float ban, PII ban, row uniqueness, tombstones,
        // statuses, milestones, FACT anchors.
        lint_document_values(file, &doc, &mut findings);
        total_rows += lint_document_rows(file, &doc, &mut findings);

        docs.insert(file.clone(), doc);
    }

    // Determine active milestone from allowlist.toml.
    let active_milestone = metas
        .get("allowlist.toml")
        .and_then(|m| m.active_milestone)
        .unwrap_or(Milestone::M0);

    // 4. Special ODR-07 rule: `distribution_targets.toml` MUST remain empty through M4 (refusal 259).
    if let Some(dist_doc) = docs.get("distribution_targets.toml") {
        lint_distribution_targets_empty(dist_doc, &mut findings);
    }

    // 5. Generated registry parity: `excluded_sources.toml` must match regeneration from `sources.toml`.
    if let (Some(src_doc), Some(excl_doc)) =
        (docs.get("sources.toml"), docs.get("excluded_sources.toml"))
        && let Ok((expected_toml, expected_digest)) = render_excluded_sources_toml(src_doc)
    {
        let actual_digest = canonical_digest(excl_doc);
        if actual_digest != expected_digest {
            findings.push(RegistryLintFinding {
                file: "registries/excluded_sources.toml".to_owned(),
                row_id: "[meta]".to_owned(),
                rule: "h1.generated.hand_edit",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "regenerate excluded_sources.toml from sources.toml via `xtask registries generate --approve-protected`",
                detail: format!(
                    "excluded_sources.toml diverges from sources.toml generation (actual {}, expected {}, {} bytes)",
                    actual_digest.to_hex(),
                    expected_digest.to_hex(),
                    expected_toml.len()
                ),
            });
        }
    }

    // 6. Cross-registry referential integrity (`h1.xref.resolve`).
    lint_cross_references(&docs, active_milestone, &mut findings);

    // 7. Reserved-act registry M0 invariants (App. H.4, App. J.2, C128, D5; GATE-RESERVED-01).
    if let (Some(acts_doc), Some(il_doc)) =
        (docs.get("reserved_acts.toml"), docs.get("interlocks.toml"))
    {
        crate::reserved_acts::lint_reserved_acts_docs(acts_doc, il_doc, &mut findings);
    }

    // 8. Lane x sink matrix registry invariants (App. H.9, §32.6-§32.9, App. F.2; GATE-DATA-01 Arm A).
    if let (Some(matrix_doc), Some(ref_doc), Some(fam_doc)) = (
        docs.get("lane_sink_matrix.toml"),
        docs.get("refusals.toml"),
        docs.get("refusal_families.toml"),
    ) {
        lint_lane_sink_matrix_docs(
            matrix_doc,
            ref_doc,
            fam_doc,
            active_milestone,
            &mut findings,
        );
    }

    if findings.is_empty() {
        Ok(RegistryCheckReport {
            active_milestone,
            files_checked: docs.len(),
            rows_checked: total_rows,
            protected_owners_verified,
            digests,
        })
    } else {
        Err(findings)
    }
}

fn lint_distribution_targets_empty(
    dist_doc: &TomlDocument,
    findings: &mut Vec<RegistryLintFinding>,
) {
    for (key, val) in &dist_doc.root {
        if key == "meta" {
            continue;
        }
        if let TomlValue::Array(items) = val {
            for (idx, item) in items.iter().enumerate() {
                let row_id = item
                    .get("id")
                    .and_then(TomlValue::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{key}[{idx}]"));
                findings.push(RegistryLintFinding {
                    file: "registries/distribution_targets.toml".to_owned(),
                    row_id,
                    rule: "h8.distribution_targets.empty",
                    refusal_code: "FDCARE-REF-259",
                    exit_code: 7,
                    fix: "Keep internal (ODR-07: internal through M4)",
                    detail: "distribution_targets.toml must remain empty through M4 under ODR-07"
                        .to_owned(),
                });
            }
        }
    }
}

/// App. H.9 (`BD-035`, `GATE-DATA-01` Arm A) lints for `registries/lane_sink_matrix.toml`:
///
/// - Rejects unknown `class`, `sink`, `encoding`, `path`, or `verdict` labels (`h9.label.unknown`).
/// - Rejects duplicate `(class, sink, encoding, path)` cells (`h9.cell.duplicate`).
/// - Requires all `7 × 8 × 2 × 2 = 224` cells with zero omissions (`h9.cell.missing`).
/// - Requires every `forbidden` cell to name an active refusal in `registries/refusals.toml`
///   whose sub-family in `registries/refusal_families.toml` carries **exit code 7**
///   (`h9.forbidden.refusal`).
/// - Requires every `allowed` cell to name a registered active `[[positive_control]]` fixture
///   matching its key with non-empty payload and zero numeric refusal (`h9.allowed.positive_control`).
/// - Enforces hard safety invariants: zero `allowed` cells for `L-BAN`, `RiderBound`, or `PII`
///   (`h9.safety.never_allowed_class`); zero `allowed` cells for `L-SUP` raw
///   (`h9.safety.lsup_raw_forbidden`); zero `allowed` cells for `L-INT` raw
///   (`h9.safety.lint_raw_forbidden`); zero `allowed` cells for `public_release` or
///   `upstream_patch` at M0 under ODR-07 (`h9.safety.odr07_external_forbidden`); zero `allowed`
///   cells with `plan_gap = true` (`h9.plan_gap.must_forbid`).
pub fn lint_lane_sink_matrix_docs(
    matrix_doc: &TomlDocument,
    refusals_doc: &TomlDocument,
    families_doc: &TomlDocument,
    active_milestone: Milestone,
    findings: &mut Vec<RegistryLintFinding>,
) {
    const FILE: &str = "registries/lane_sink_matrix.toml";

    // Build map of active refusal code -> (family, exit_code).
    let mut family_exits: BTreeMap<String, u8> = BTreeMap::new();
    if let Some(arr) = families_doc.get("family").and_then(TomlValue::as_array) {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            let ms = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .and_then(Milestone::parse)
                .unwrap_or(Milestone::M0);
            if !row_is_compiled(status, ms, active_milestone) {
                continue;
            }
            if let (Some(id), Some(exit)) = (
                tbl.get("id").and_then(TomlValue::as_str),
                tbl.get("exit").and_then(TomlValue::as_u8),
            ) {
                family_exits.insert(id.to_owned(), exit);
            }
        }
    }

    let mut active_refusal_exit: BTreeMap<u16, u8> = BTreeMap::new();
    if let Some(arr) = refusals_doc.get("refusal").and_then(TomlValue::as_array) {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            let ms = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .and_then(Milestone::parse)
                .unwrap_or(Milestone::M0);
            if !row_is_compiled(status, ms, active_milestone) {
                continue;
            }
            if let (Some(code), Some(fam)) = (
                tbl.get("code").and_then(TomlValue::as_u16),
                tbl.get("family").and_then(TomlValue::as_str),
            ) && let Some(&exit) = family_exits.get(fam)
            {
                active_refusal_exit.insert(code, exit);
            }
        }
    }

    // Parse active `[[positive_control]]` fixtures.
    let mut controls: BTreeMap<String, (Option<LaneSinkKey>, bool)> = BTreeMap::new();
    if let Some(arr) = matrix_doc
        .get("positive_control")
        .and_then(TomlValue::as_array)
    {
        for (idx, item) in arr.iter().enumerate() {
            let Some(tbl) = item.as_table() else { continue };
            let row_id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("positive_control[{idx}]"));
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            let ms = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .and_then(Milestone::parse)
                .unwrap_or(Milestone::M0);
            if !row_is_compiled(status, ms, active_milestone) {
                continue;
            }
            let key = lint_parse_axis_key(FILE, &row_id, tbl, findings);
            let payload_ok = tbl
                .get("synthetic_payload")
                .and_then(TomlValue::as_str)
                .is_some_and(|s| !s.trim().is_empty());
            if !payload_ok {
                findings.push(RegistryLintFinding {
                    file: FILE.to_owned(),
                    row_id: row_id.clone(),
                    rule: "h9.allowed.positive_control",
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "supply a non-empty synthetic_payload on every positive_control fixture",
                    detail: format!(
                        "positive_control '{row_id}' has missing or empty synthetic_payload"
                    ),
                });
            }
            lint_row_anchors(FILE, &row_id, tbl, findings);
            controls.insert(row_id, (key, payload_ok));
        }
    }

    let Some(cells_arr) = matrix_doc.get("cell").and_then(TomlValue::as_array) else {
        findings.push(RegistryLintFinding {
            file: FILE.to_owned(),
            row_id: "-".to_owned(),
            rule: "h9.cell.missing",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "enumerate all 224 [[cell]] rows (7 classes x 8 sinks x 2 encodings x 2 paths)",
            detail: "registries/lane_sink_matrix.toml defines zero [[cell]] rows (expected 224)"
                .to_owned(),
        });
        return;
    };

    let mut seen_keys: BTreeMap<LaneSinkKey, String> = BTreeMap::new();
    let mut referenced_controls: BTreeSet<String> = BTreeSet::new();

    for (idx, item) in cells_arr.iter().enumerate() {
        let Some(tbl) = item.as_table() else { continue };
        let row_id = tbl
            .get("id")
            .and_then(TomlValue::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("cell[{idx}]"));
        let status = tbl
            .get("status")
            .and_then(TomlValue::as_str)
            .and_then(RowStatus::parse)
            .unwrap_or(RowStatus::Active);
        let ms = tbl
            .get("milestone")
            .and_then(TomlValue::as_str)
            .and_then(Milestone::parse)
            .unwrap_or(Milestone::M0);
        if !row_is_compiled(status, ms, active_milestone) {
            continue;
        }

        let key = lint_parse_axis_key(FILE, &row_id, tbl, findings);
        lint_row_anchors(FILE, &row_id, tbl, findings);

        let verdict_raw = tbl.get("verdict").and_then(TomlValue::as_str).unwrap_or("");
        let verdict = match CellVerdict::parse(verdict_raw) {
            Some(v) => Some(v),
            None => {
                findings.push(RegistryLintFinding {
                    file: FILE.to_owned(),
                    row_id: row_id.clone(),
                    rule: "h9.label.unknown",
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "set verdict explicitly to \"allowed\" or \"forbidden\" (no default verdict)",
                    detail: format!("cell '{row_id}' has unknown verdict '{verdict_raw}'"),
                });
                None
            }
        };

        let refusal_val = tbl.get("refusal");
        let refusal_code = match refusal_val {
            None => None,
            Some(TomlValue::Str(s)) if s == "none" => None,
            Some(v) => match v.as_u16() {
                Some(code) => Some(code),
                None => {
                    findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.forbidden.refusal",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "set refusal to an integer exit-7 refusal code from registries/refusals.toml",
                        detail: format!("cell '{row_id}' has non-integer refusal value"),
                    });
                    None
                }
            },
        };
        let pos_ctrl = tbl
            .get("positive_control")
            .and_then(TomlValue::as_str)
            .filter(|s| !s.trim().is_empty());
        let plan_gap = tbl
            .get("plan_gap")
            .and_then(TomlValue::as_bool)
            .unwrap_or(false);
        let gap_note = tbl
            .get("gap_note")
            .and_then(TomlValue::as_str)
            .filter(|s| !s.trim().is_empty());

        if let Some(k) = key
            && let Some(prev_id) = seen_keys.insert(k, row_id.clone())
        {
            findings.push(RegistryLintFinding {
                file: FILE.to_owned(),
                row_id: row_id.clone(),
                rule: "h9.cell.duplicate",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "each (class, sink, encoding, path) cell must appear exactly once",
                detail: format!(
                    "duplicate key {k} on '{row_id}' (already declared on '{prev_id}')"
                ),
            });
        }

        match verdict {
            Some(CellVerdict::Forbidden) => {
                if pos_ctrl.is_some() {
                    findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.forbidden.refusal",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "remove positive_control from forbidden cells",
                        detail: format!(
                            "forbidden cell '{row_id}' must not name a positive_control"
                        ),
                    });
                }
                match refusal_code {
                    None => findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.forbidden.refusal",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "every forbidden cell must name an active exit-7 refusal code in registries/refusals.toml",
                        detail: format!("forbidden cell '{row_id}' is missing a refusal code"),
                    }),
                    Some(code) => match active_refusal_exit.get(&code) {
                        None => findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.forbidden.refusal",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "reference an active exit-7 refusal code defined in registries/refusals.toml",
                            detail: format!("forbidden cell '{row_id}' names unknown/inactive refusal code {code}"),
                        }),
                        Some(&exit) if exit != 7 => findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.forbidden.refusal",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "forbidden cells in lane_sink_matrix.toml must use exit-7 refusal codes (DATA-SAFE / DATA-RIGHTS / PII)",
                            detail: format!(
                                "forbidden cell '{row_id}' uses refusal code {code} with exit {exit}, expected exit 7"
                            ),
                        }),
                        Some(_) => {}
                    },
                }
                if plan_gap && gap_note.is_none() {
                    findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.plan_gap.must_forbid",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "add gap_note explaining why the data lead must review this gap cell",
                        detail: format!("plan_gap cell '{row_id}' is missing gap_note"),
                    });
                }
            }
            Some(CellVerdict::Allowed) => {
                if refusal_code.is_some() {
                    findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.allowed.positive_control",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "remove numeric refusal code from allowed cells",
                        detail: format!(
                            "allowed cell '{row_id}' must not carry a numeric refusal code"
                        ),
                    });
                }
                if plan_gap {
                    findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.plan_gap.must_forbid",
                        refusal_code: "FDCARE-REF-265",
                        exit_code: 7,
                        fix: "set verdict = \"forbidden\" on every plan_gap cell (never default to allowed)",
                        detail: format!("plan_gap cell '{row_id}' cannot have verdict = \"allowed\""),
                    });
                }
                if let Some(k) = key {
                    if k.class.is_unconditionally_forbidden() {
                        let (code, fix) = match k.class {
                            LaneClass::LBan => (
                                "FDCARE-REF-257",
                                "Drop T3 source; inspect `fdcare data gaps`",
                            ),
                            LaneClass::Pii => {
                                ("FDCARE-REF-258", "Run `G-PII-INGEST` pre-persistence strip")
                            }
                            _ => (
                                "FDCARE-REF-259",
                                "Keep internal (ODR-07: internal through M4)",
                            ),
                        };
                        findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.safety.never_allowed_class",
                            refusal_code: code,
                            exit_code: 7,
                            fix,
                            detail: format!(
                                "class '{}' must have zero allowed cells on any sink (found allowed on {k})",
                                k.class
                            ),
                        });
                    }
                    if k.class == LaneClass::LSup && k.encoding == DataEncoding::Raw {
                        findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.safety.lsup_raw_forbidden",
                            refusal_code: "FDCARE-REF-255",
                            exit_code: 7,
                            fix: "Emit `Suppressed { lo: 0, hi: 9 }`",
                            detail: format!(
                                "L-SUP raw cell {k} must never be allowed (INV-DATA-3, refusal 255)"
                            ),
                        });
                    }
                    if k.class == LaneClass::LInt && k.encoding == DataEncoding::Raw {
                        findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.safety.lint_raw_forbidden",
                            refusal_code: "FDCARE-REF-256",
                            exit_code: 7,
                            fix: "Export approved aggregate moments only",
                            detail: format!(
                                "L-INT raw cell {k} must never be allowed (INV-DATA-5, refusal 256)"
                            ),
                        });
                    }
                    if active_milestone == Milestone::M0 && k.sink.is_external_distribution() {
                        findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.safety.odr07_external_forbidden",
                            refusal_code: "FDCARE-REF-259",
                            exit_code: 7,
                            fix: "Keep internal (ODR-07: internal through M4)",
                            detail: format!(
                                "external sink '{}' is closed at M0 under ODR-07 (found allowed on {k})",
                                k.sink
                            ),
                        });
                    }
                }
                match pos_ctrl {
                    None => findings.push(RegistryLintFinding {
                        file: FILE.to_owned(),
                        row_id: row_id.clone(),
                        rule: "h9.allowed.positive_control",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "every allowed cell must name an existing [[positive_control]] fixture id",
                        detail: format!("allowed cell '{row_id}' is missing positive_control"),
                    }),
                    Some(pc_id) => match controls.get(pc_id) {
                        None => findings.push(RegistryLintFinding {
                            file: FILE.to_owned(),
                            row_id: row_id.clone(),
                            rule: "h9.allowed.positive_control",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "register a matching [[positive_control]] fixture in registries/lane_sink_matrix.toml",
                            detail: format!(
                                "allowed cell '{row_id}' references unknown positive_control '{pc_id}'"
                            ),
                        }),
                        Some((pc_key, _)) => {
                            referenced_controls.insert(pc_id.to_owned());
                            if let (Some(ck), Some(pk)) = (key, *pc_key)
                                && ck != pk
                            {
                                findings.push(RegistryLintFinding {
                                    file: FILE.to_owned(),
                                    row_id: row_id.clone(),
                                    rule: "h9.allowed.positive_control",
                                    refusal_code: "FDCARE-REF-526",
                                    exit_code: 8,
                                    fix: "align positive_control (class, sink, encoding, path) with its cell",
                                    detail: format!(
                                        "allowed cell '{row_id}' key {ck} mismatches positive_control '{pc_id}' key {pk}"
                                    ),
                                });
                            }
                        }
                    },
                }
            }
            None => {}
        }
    }

    // Check completeness: every one of the 7 x 8 x 2 x 2 = 224 cells must be explicitly present.
    let missing_keys: Vec<LaneSinkKey> = LaneSinkKey::all_keys()
        .into_iter()
        .filter(|k| !seen_keys.contains_key(k))
        .collect();
    if !missing_keys.is_empty() || seen_keys.len() != LANE_SINK_CELL_COUNT {
        let sample = missing_keys
            .iter()
            .take(5)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        findings.push(RegistryLintFinding {
            file: FILE.to_owned(),
            row_id: "-".to_owned(),
            rule: "h9.cell.missing",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "enumerate every one of the 224 cells (7 classes x 8 sinks x 2 encodings x 2 paths) with no omissions",
            detail: format!(
                "lane_sink_matrix has {} unique valid cells (expected {LANE_SINK_CELL_COUNT}); missing {} cells (first: {sample})",
                seen_keys.len(),
                missing_keys.len()
            ),
        });
    }

    // Check zero orphaned positive controls.
    for pc_id in controls.keys() {
        if !referenced_controls.contains(pc_id) {
            findings.push(RegistryLintFinding {
                file: FILE.to_owned(),
                row_id: pc_id.clone(),
                rule: "h9.positive_control.orphan",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "remove unused positive_control fixture or reference it from its matching allowed cell",
                detail: format!("positive_control '{pc_id}' is not referenced by any allowed cell"),
            });
        }
    }
}

fn lint_parse_axis_key(
    file: &str,
    row_id: &str,
    tbl: &BTreeMap<String, TomlValue>,
    findings: &mut Vec<RegistryLintFinding>,
) -> Option<LaneSinkKey> {
    let cls_raw = tbl.get("class").and_then(TomlValue::as_str).unwrap_or("");
    let class = match LaneClass::parse(cls_raw) {
        Some(c) => Some(c),
        None => {
            findings.push(RegistryLintFinding {
                file: file.to_owned(),
                row_id: row_id.to_owned(),
                rule: "h9.label.unknown",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use one of L-CORE, L-ODBL, L-SUP, L-INT, L-BAN, PII, RiderBound",
                detail: format!("row '{row_id}' has unknown class '{cls_raw}'"),
            });
            None
        }
    };
    let sink_raw = tbl.get("sink").and_then(TomlValue::as_str).unwrap_or("");
    let sink = match SinkKind::parse(sink_raw) {
        Some(s) => Some(s),
        None => {
            findings.push(RegistryLintFinding {
                file: file.to_owned(),
                row_id: row_id.to_owned(),
                rule: "h9.label.unknown",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use one of fixture, fa_outbox, mcp_payload, log, error_text, agent_context, public_release, upstream_patch",
                detail: format!("row '{row_id}' has unknown sink '{sink_raw}'"),
            });
            None
        }
    };
    let enc_raw = tbl
        .get("encoding")
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    let encoding = match DataEncoding::parse(enc_raw) {
        Some(e) => Some(e),
        None => {
            findings.push(RegistryLintFinding {
                file: file.to_owned(),
                row_id: row_id.to_owned(),
                rule: "h9.label.unknown",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use encoding \"raw\" or \"derived\"",
                detail: format!("row '{row_id}' has unknown encoding '{enc_raw}'"),
            });
            None
        }
    };
    let path_raw = tbl.get("path").and_then(TomlValue::as_str).unwrap_or("");
    let path = match DataPath::parse(path_raw) {
        Some(p) => Some(p),
        None => {
            findings.push(RegistryLintFinding {
                file: file.to_owned(),
                row_id: row_id.to_owned(),
                rule: "h9.label.unknown",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "use path \"ingest\" or \"read\"",
                detail: format!("row '{row_id}' has unknown path '{path_raw}'"),
            });
            None
        }
    };
    Some(LaneSinkKey::new(class?, sink?, encoding?, path?))
}

fn lint_row_anchors(
    file: &str,
    row_id: &str,
    tbl: &BTreeMap<String, TomlValue>,
    findings: &mut Vec<RegistryLintFinding>,
) {
    let anchors: Vec<&str> = tbl
        .get("anchors")
        .and_then(TomlValue::as_array)
        .map(|a| a.iter().filter_map(TomlValue::as_str).collect())
        .unwrap_or_default();
    if anchors.is_empty() || !anchors.iter().all(|a| is_valid_anchor(a)) {
        findings.push(RegistryLintFinding {
            file: file.to_owned(),
            row_id: row_id.to_owned(),
            rule: "h9.anchors.required",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "attach non-empty plan anchors (§32.x, App.F.2, App.H.9, ODR-07, E###, C###)",
            detail: format!("row '{row_id}' lacks valid plan anchors (found {anchors:?})"),
        });
    }
}

/// Deterministic golden summary for `golden:lane-sink-matrix` (BD-035, App. H.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneSinkGoldenSnapshot {
    pub canonical_digest: String,
    pub lane_sink_matrix_raw_digest: String,
    pub refusals_raw_digest: String,
    pub refusal_families_raw_digest: String,
    pub codeowners_raw_digest: String,
    pub positive_controls_digest: String,
    pub plan_gaps_digest: String,
    pub histogram: LaneSinkHistogram,
}

/// Render the canonical `xtask/tests/goldens/lane_sink_matrix.golden.toml` document from the repo.
pub fn render_lane_sink_matrix_golden_toml(
    repo_root: &Path,
) -> Result<(String, LaneSinkGoldenSnapshot), String> {
    let matrix_path = repo_root.join("registries/lane_sink_matrix.toml");
    let refusals_path = repo_root.join("registries/refusals.toml");
    let families_path = repo_root.join("registries/refusal_families.toml");
    let codeowners_path = repo_root.join(".github/CODEOWNERS");

    let matrix_bytes =
        fs::read(&matrix_path).map_err(|e| format!("{}: {e}", matrix_path.display()))?;
    let refusals_bytes =
        fs::read(&refusals_path).map_err(|e| format!("{}: {e}", refusals_path.display()))?;
    let families_bytes =
        fs::read(&families_path).map_err(|e| format!("{}: {e}", families_path.display()))?;
    let codeowners_bytes =
        fs::read(&codeowners_path).map_err(|e| format!("{}: {e}", codeowners_path.display()))?;

    let matrix_raw = String::from_utf8(matrix_bytes.clone()).map_err(|e| e.to_string())?;
    let refusals_raw = String::from_utf8(refusals_bytes.clone()).map_err(|e| e.to_string())?;
    let families_raw = String::from_utf8(families_bytes.clone()).map_err(|e| e.to_string())?;

    let matrix_doc = parse_toml(&matrix_raw).map_err(|e| e.to_string())?;
    let refusals_doc = parse_toml(&refusals_raw).map_err(|e| e.to_string())?;
    let families_doc = parse_toml(&families_raw).map_err(|e| e.to_string())?;

    let matrix = load_lane_sink_matrix(&matrix_doc, Milestone::M0).map_err(|e| e.to_string())?;
    let refusals = load_refusals(&refusals_doc, Milestone::M0).map_err(|e| e.to_string())?;
    let families =
        load_refusal_families(&families_doc, Milestone::M0).map_err(|e| e.to_string())?;
    let fam_exit: BTreeMap<String, u8> = families.into_iter().map(|f| (f.id, f.exit)).collect();
    let ref_info: BTreeMap<u16, (String, u8)> = refusals
        .into_iter()
        .filter_map(|r| fam_exit.get(&r.family).map(|&ex| (r.code, (r.name, ex))))
        .collect();

    let canonical_hex = canonical_digest(&matrix_doc).to_hex();
    let lane_sink_matrix_raw_digest = Digest32::blake3(&matrix_bytes).to_hex();
    let refusals_raw_digest = Digest32::blake3(&refusals_bytes).to_hex();
    let refusal_families_raw_digest = Digest32::blake3(&families_bytes).to_hex();
    let codeowners_raw_digest = Digest32::blake3(&codeowners_bytes).to_hex();

    let mut pc_hash_buf = String::from("fdcare:lane_sink_positive_controls:v1\n");
    for pc in matrix.positive_controls() {
        pc_hash_buf.push_str(&format!(
            "{}|{}|{}|{}|{}|{}\n",
            pc.id,
            pc.key.class.as_str(),
            pc.key.sink.as_str(),
            pc.key.encoding.as_str(),
            pc.key.path.as_str(),
            pc.synthetic_payload
        ));
    }
    let positive_controls_digest = Digest32::blake3(pc_hash_buf.as_bytes()).to_hex();

    let mut gap_hash_buf = String::from("fdcare:lane_sink_plan_gaps:v1\n");
    for cell in matrix.gap_cells() {
        gap_hash_buf.push_str(&format!(
            "{}|{}|{}|{}|{}|{}\n",
            cell.id,
            cell.key.class.as_str(),
            cell.key.sink.as_str(),
            cell.key.encoding.as_str(),
            cell.key.path.as_str(),
            cell.refusal.unwrap_or(0)
        ));
    }
    let plan_gaps_digest = Digest32::blake3(gap_hash_buf.as_bytes()).to_hex();

    let histogram = matrix.histogram();
    let mut out = String::new();
    out.push_str("# Golden record for `golden:lane-sink-matrix` (BD-035, App. H.9, §32.9; GATE-DATA-01 Arm A).\n");
    out.push_str("# Any cell deletion, key change, or verdict flip changes `canonical_digest` and fails this golden.\n\n");
    out.push_str("[golden]\n");
    out.push_str("id = \"golden:lane-sink-matrix\"\n");
    out.push_str("schema = \"fdcare.golden.lane_sink_matrix/1\"\n");
    out.push_str(&format!("canonical_digest = \"{canonical_hex}\"\n"));
    out.push_str(&format!(
        "positive_controls_digest = \"{positive_controls_digest}\"\n"
    ));
    out.push_str(&format!("plan_gaps_digest = \"{plan_gaps_digest}\"\n"));

    out.push_str("\n[inputs]\n");
    out.push_str(&format!(
        "lane_sink_matrix_toml = \"{lane_sink_matrix_raw_digest}\"\n"
    ));
    out.push_str(&format!("refusals_toml = \"{refusals_raw_digest}\"\n"));
    out.push_str(&format!(
        "refusal_families_toml = \"{refusal_families_raw_digest}\"\n"
    ));
    out.push_str(&format!("codeowners = \"{codeowners_raw_digest}\"\n"));

    out.push_str("\n[dimensions]\n");
    out.push_str(&format!("classes = {}\n", LaneClass::ALL.len()));
    out.push_str(&format!("sinks = {}\n", SinkKind::ALL.len()));
    out.push_str(&format!("encodings = {}\n", DataEncoding::ALL.len()));
    out.push_str(&format!("paths = {}\n", DataPath::ALL.len()));
    out.push_str(&format!("total_cells = {}\n", histogram.total_cells));
    out.push_str(&format!("allowed_cells = {}\n", histogram.allowed_cells));
    out.push_str(&format!(
        "forbidden_cells = {}\n",
        histogram.forbidden_cells
    ));
    out.push_str(&format!("plan_gap_cells = {}\n", histogram.plan_gap_cells));
    out.push_str(&format!(
        "positive_control_count = {}\n",
        histogram.positive_control_count
    ));

    for cls in LaneClass::ALL {
        let c = histogram.by_class[&cls];
        out.push_str("\n[[class_counts]]\n");
        out.push_str(&format!("class = {}\n", quote_toml(cls.as_str())));
        out.push_str(&format!("allowed = {}\n", c.allowed));
        out.push_str(&format!("forbidden = {}\n", c.forbidden));
        out.push_str(&format!("total = {}\n", c.total()));
    }

    for sink in SinkKind::ALL {
        let s = histogram.by_sink[&sink];
        out.push_str("\n[[sink_counts]]\n");
        out.push_str(&format!("sink = {}\n", quote_toml(sink.as_str())));
        out.push_str(&format!("allowed = {}\n", s.allowed));
        out.push_str(&format!("forbidden = {}\n", s.forbidden));
        out.push_str(&format!("total = {}\n", s.total()));
    }

    for enc in DataEncoding::ALL {
        let e = histogram.by_encoding[&enc];
        out.push_str("\n[[encoding_counts]]\n");
        out.push_str(&format!("encoding = {}\n", quote_toml(enc.as_str())));
        out.push_str(&format!("allowed = {}\n", e.allowed));
        out.push_str(&format!("forbidden = {}\n", e.forbidden));
        out.push_str(&format!("total = {}\n", e.total()));
    }

    for path in DataPath::ALL {
        let p = histogram.by_path[&path];
        out.push_str("\n[[path_counts]]\n");
        out.push_str(&format!("path = {}\n", quote_toml(path.as_str())));
        out.push_str(&format!("allowed = {}\n", p.allowed));
        out.push_str(&format!("forbidden = {}\n", p.forbidden));
        out.push_str(&format!("total = {}\n", p.total()));
    }

    for (&code, &count) in &histogram.by_refusal {
        let (name, exit) = ref_info
            .get(&code)
            .cloned()
            .unwrap_or_else(|| ("UNKNOWN".to_owned(), 0));
        out.push_str("\n[[refusal_counts]]\n");
        out.push_str(&format!("code = {code}\n"));
        out.push_str(&format!("name = {}\n", quote_toml(&name)));
        out.push_str(&format!("exit = {exit}\n"));
        out.push_str(&format!("cells = {count}\n"));
    }

    let snapshot = LaneSinkGoldenSnapshot {
        canonical_digest: canonical_hex,
        lane_sink_matrix_raw_digest,
        refusals_raw_digest,
        refusal_families_raw_digest,
        codeowners_raw_digest,
        positive_controls_digest,
        plan_gaps_digest,
        histogram,
    };
    Ok((out, snapshot))
}

/// Verify `registries/lane_sink_matrix.toml` against the pinned `golden:lane-sink-matrix` file.
pub fn verify_lane_sink_matrix_golden(repo_root: &Path) -> Result<LaneSinkGoldenSnapshot, String> {
    let golden_path = repo_root.join("xtask/tests/goldens/lane_sink_matrix.golden.toml");
    let expected = fs::read_to_string(&golden_path)
        .map_err(|e| format!("failed to read {}: {e}", golden_path.display()))?;
    let (actual, snapshot) = render_lane_sink_matrix_golden_toml(repo_root)?;
    if actual != expected {
        return Err(format!(
            "golden:lane-sink-matrix drift detected against {} (computed canonical_digest={})",
            golden_path.display(),
            snapshot.canonical_digest
        ));
    }
    Ok(snapshot)
}

fn lint_document_values(file: &str, doc: &TomlDocument, findings: &mut Vec<RegistryLintFinding>) {
    for (key, val) in &doc.root {
        let mut path = vec![key.as_str()];
        scan_value_recursive(file, "-", &mut path, val, findings);
    }
}

fn scan_value_recursive<'a>(
    file: &str,
    row_id: &str,
    path: &mut Vec<&'a str>,
    val: &'a TomlValue,
    findings: &mut Vec<RegistryLintFinding>,
) {
    let cur_key = path.last().copied().unwrap_or("");
    match val {
        TomlValue::Float(raw) => {
            if MONEY_FIELD_NAMES.contains(&cur_key) || path.contains(&"money") {
                findings.push(RegistryLintFinding {
                    file: format!("registries/{file}"),
                    row_id: row_id.to_owned(),
                    rule: "h1.money.no_float",
                    refusal_code: "FDCARE-REF-106",
                    exit_code: 3,
                    fix: "replace float money with { minor = i128, currency = \"USD\" | \"CAD\" }",
                    detail: format!(
                        "float money literal '{raw}' at '{}' violates INV-MONEY-1",
                        path.join(".")
                    ),
                });
            }
        }
        TomlValue::Str(s) => {
            if PII_KEY_NAMES.contains(&cur_key) && !s.trim().is_empty() {
                findings.push(RegistryLintFinding {
                    file: format!("registries/{file}"),
                    row_id: row_id.to_owned(),
                    rule: "h1.pii.forbidden",
                    refusal_code: "FDCARE-REF-212",
                    exit_code: 7,
                    fix: "remove personal data; use synthetic opaque ids only (INV-P10)",
                    detail: format!(
                        "PII field '{}' carries non-empty value in registries/{file}",
                        path.join(".")
                    ),
                });
            } else if cur_key != "digest" && cur_key != "url" && looks_like_pii_text(s) {
                findings.push(RegistryLintFinding {
                    file: format!("registries/{file}"),
                    row_id: row_id.to_owned(),
                    rule: "h1.pii.forbidden",
                    refusal_code: "FDCARE-REF-212",
                    exit_code: 7,
                    fix: "remove personal data (SSN/address/email/name pattern) per INV-P10",
                    detail: format!(
                        "value at '{}' matches forbidden PII pattern in registries/{file}",
                        path.join(".")
                    ),
                });
            }
        }
        TomlValue::Table(map) => {
            let effective_row = map.get("id").and_then(TomlValue::as_str).unwrap_or(row_id);
            // If a table looks like a money object (contains both `minor` and `currency`, or `currency`),
            // validate it strictly via S0 `MoneyLiteral::from_toml`.
            if map.contains_key("minor")
                && map.contains_key("currency")
                && let Err(err) = MoneyLiteral::from_toml(val, &path.join("."))
            {
                findings.push(RegistryLintFinding {
                    file: format!("registries/{file}"),
                    row_id: effective_row.to_owned(),
                    rule: "h1.money.no_float",
                    refusal_code: "FDCARE-REF-106",
                    exit_code: 3,
                    fix: "use { minor = i128, currency = \"USD\" | \"CAD\" }",
                    detail: err.to_string(),
                });
                return;
            }
            for (k, v) in map {
                path.push(k.as_str());
                scan_value_recursive(file, effective_row, path, v, findings);
                path.pop();
            }
        }
        TomlValue::Array(items) => {
            for item in items {
                let effective_row = item.get("id").and_then(TomlValue::as_str).unwrap_or(row_id);
                scan_value_recursive(file, effective_row, path, item, findings);
            }
        }
        TomlValue::Int(_) | TomlValue::Bool(_) => {}
    }
}

fn lint_document_rows(
    file: &str,
    doc: &TomlDocument,
    findings: &mut Vec<RegistryLintFinding>,
) -> usize {
    let mut row_count = 0usize;
    let mut seen_ids: BTreeMap<String, RowStatus> = BTreeMap::new();
    let mut tombstoned_codes: BTreeSet<u16> = BTreeSet::new();
    let mut active_codes: BTreeMap<u16, String> = BTreeMap::new();

    for (section, val) in &doc.root {
        if section == "meta" || section == "host" {
            continue;
        }
        let Some(arr) = val.as_array() else {
            continue;
        };
        for (idx, item) in arr.iter().enumerate() {
            let Some(tbl) = item.as_table() else {
                continue;
            };
            row_count += 1;
            let fallback_id = format!("{section}[{idx}]");
            let id = match tbl.get("id").and_then(TomlValue::as_str) {
                Some(s) if !s.trim().is_empty() => s.to_owned(),
                _ => {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: fallback_id.clone(),
                        rule: "h1.id.missing",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "assign a stable, unique string `id` to every registry row",
                        detail: format!("row {fallback_id} in registries/{file} missing `id`"),
                    });
                    fallback_id
                }
            };

            let status = match tbl.get("status").and_then(TomlValue::as_str) {
                Some(raw) => match RowStatus::parse(raw) {
                    Some(st) => st,
                    None => {
                        findings.push(RegistryLintFinding {
                            file: format!("registries/{file}"),
                            row_id: id.clone(),
                            rule: "h1.status.valid",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "set row status to active, tombstoned, or proposed",
                            detail: format!("invalid status '{raw}' on row '{id}'"),
                        });
                        RowStatus::Active
                    }
                },
                None => {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: id.clone(),
                        rule: "h1.status.valid",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "set row status to active, tombstoned, or proposed",
                        detail: format!("row '{id}' missing required `status` field"),
                    });
                    RowStatus::Active
                }
            };

            // Check duplicate ID & tombstoned ID reuse.
            // Per App. H.4 (`FMT-RESACT-1`), `reserved_acts.toml` `[[act]]` rows are unique on
            // composite key `(id, jurisdiction, sorted_stages)`.
            let dedup_key = if file == "reserved_acts.toml" && section == "act" {
                let jur = tbl
                    .get("jurisdiction")
                    .and_then(TomlValue::as_str)
                    .unwrap_or("Any");
                let mut stages: Vec<&str> = tbl
                    .get("stages")
                    .and_then(TomlValue::as_array)
                    .map(|a| a.iter().filter_map(TomlValue::as_str).collect())
                    .unwrap_or_default();
                stages.sort_unstable();
                format!("{id}@{jur}[{}]", stages.join(","))
            } else {
                id.clone()
            };

            if let Some(prev_status) = seen_ids.get(&dedup_key) {
                if *prev_status == RowStatus::Tombstoned || status == RowStatus::Tombstoned {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: dedup_key.clone(),
                        rule: "h1.id.tombstone_reused",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "never reuse a tombstoned row id; allocate a fresh id",
                        detail: format!(
                            "tombstoned row id '{dedup_key}' is reused in registries/{file}"
                        ),
                    });
                } else {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: dedup_key.clone(),
                        rule: "h1.id.unique",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "give every row in the registry a unique id",
                        detail: format!("duplicate row id '{dedup_key}' in registries/{file}"),
                    });
                }
            } else {
                seen_ids.insert(dedup_key, status);
            }

            // Tombstone rule: must carry `superseded_by`.
            if status == RowStatus::Tombstoned {
                let has_superseded = match tbl.get("superseded_by") {
                    Some(TomlValue::Str(s)) => !s.trim().is_empty(),
                    Some(TomlValue::Int(_)) => true,
                    _ => false,
                };
                if !has_superseded {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: id.clone(),
                        rule: "h1.tombstone.superseded_by",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "record `superseded_by` on every tombstoned row",
                        detail: format!("tombstoned row '{id}' missing `superseded_by`"),
                    });
                }
            }

            // Track numeric refusal code uniqueness and tombstone non-reuse.
            if file == "refusals.toml" && section == "refusal" {
                if tbl.contains_key("exit") {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: id.clone(),
                        rule: "h3.refusal.no_exit_field",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "remove `exit` from refusal row; exit belongs only on refusal_families.toml",
                        detail: format!("refusal row '{id}' illegally specifies an `exit` field"),
                    });
                }
                if let Some(code) = tbl.get("code").and_then(TomlValue::as_u16) {
                    if status == RowStatus::Tombstoned {
                        if active_codes.contains_key(&code) || !tombstoned_codes.insert(code) {
                            findings.push(RegistryLintFinding {
                                file: format!("registries/{file}"),
                                row_id: id.clone(),
                                rule: "h1.id.tombstone_reused",
                                refusal_code: "FDCARE-REF-526",
                                exit_code: 8,
                                fix: "never redefine a retired refusal code",
                                detail: format!("retired refusal code {code} is reused"),
                            });
                        }
                    } else if tombstoned_codes.contains(&code) {
                        findings.push(RegistryLintFinding {
                            file: format!("registries/{file}"),
                            row_id: id.clone(),
                            rule: "h1.id.tombstone_reused",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "never redefine a retired refusal code",
                            detail: format!(
                                "active/proposed row '{id}' reuses tombstoned code {code}"
                            ),
                        });
                    } else if let Some(prev) = active_codes.insert(code, id.clone()) {
                        findings.push(RegistryLintFinding {
                            file: format!("registries/{file}"),
                            row_id: id.clone(),
                            rule: "h1.id.unique",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "each refusal code must appear at most once",
                            detail: format!(
                                "duplicate refusal code {code} on '{id}' (already defined on '{prev}')"
                            ),
                        });
                    }
                }
                if status == RowStatus::Active {
                    let fix_hint = tbl
                        .get("fix_hint")
                        .and_then(TomlValue::as_str)
                        .unwrap_or("")
                        .trim();
                    if fix_hint.is_empty() || fix_hint.eq_ignore_ascii_case("none") {
                        findings.push(RegistryLintFinding {
                            file: format!("registries/{file}"),
                            row_id: id.clone(),
                            rule: "h3.refusal.fix_hint",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "provide a non-empty actionable fix_hint (never bare 'none')",
                            detail: format!(
                                "refusal row '{id}' has missing or bare 'none' fix_hint"
                            ),
                        });
                    }
                    let recovery = tbl
                        .get("recovery")
                        .and_then(TomlValue::as_str)
                        .unwrap_or("");
                    if !VALID_RECOVERY_CLASSES.contains(&recovery) {
                        findings.push(RegistryLintFinding {
                            file: format!("registries/{file}"),
                            row_id: id.clone(),
                            rule: "h3.refusal.recovery",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "use a valid RecoveryClass from §11.4",
                            detail: format!("refusal row '{id}' has unknown recovery '{recovery}'"),
                        });
                    }
                }
            }

            // Milestone validation (except `[[crate]]` rows which use `created`).
            if let Some(ms_raw) = tbl
                .get("milestone")
                .or_else(|| tbl.get("created"))
                .and_then(TomlValue::as_str)
                && Milestone::parse(ms_raw).is_none()
            {
                findings.push(RegistryLintFinding {
                    file: format!("registries/{file}"),
                    row_id: id.clone(),
                    rule: "h1.milestone.valid",
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "set milestone to one of M0, M1, M2, M3, M4",
                    detail: format!("row '{id}' has invalid milestone '{ms_raw}'"),
                });
            }

            // FACT anchor rule: any row declaring `fact = true` or `evidence_class = "FACT"`
            // must carry non-empty valid `anchors`.
            let is_fact = tbl
                .get("fact")
                .and_then(TomlValue::as_bool)
                .unwrap_or(false)
                || tbl
                    .get("evidence_class")
                    .and_then(TomlValue::as_str)
                    .is_some_and(|e| e == "FACT");
            if is_fact {
                let anchors: Vec<&str> = tbl
                    .get("anchors")
                    .and_then(TomlValue::as_array)
                    .map(|a| a.iter().filter_map(TomlValue::as_str).collect())
                    .unwrap_or_default();
                if anchors.is_empty() || !anchors.iter().all(|a| is_valid_anchor(a)) {
                    findings.push(RegistryLintFinding {
                        file: format!("registries/{file}"),
                        row_id: id.clone(),
                        rule: "h1.fact.anchor",
                        refusal_code: "FDCARE-REF-200",
                        exit_code: 3,
                        fix: "attach valid FACT anchors (E###, C###, ADJ-n, §n, or path:line)",
                        detail: format!(
                            "FACT row '{id}' in registries/{file} lacks valid anchors (found {anchors:?})"
                        ),
                    });
                }
            }
        }
    }

    row_count
}

fn lint_cross_references(
    docs: &BTreeMap<String, TomlDocument>,
    active_milestone: Milestone,
    findings: &mut Vec<RegistryLintFinding>,
) {
    // 1. Collect declared refusal families -> (exit, allowed_codes).
    let mut families: BTreeMap<String, BTreeSet<u16>> = BTreeMap::new();
    if let Some(fam_doc) = docs.get("refusal_families.toml")
        && let Some(arr) = fam_doc.get("family").and_then(TomlValue::as_array)
    {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            if status != RowStatus::Active {
                continue;
            }
            if let Some(id) = tbl.get("id").and_then(TomlValue::as_str) {
                let mut codes = BTreeSet::new();
                for field in ["codes", "spares"] {
                    if let Some(list) = tbl.get(field).and_then(TomlValue::as_array) {
                        for c in list {
                            if let Some(num) = c.as_u16() {
                                codes.insert(num);
                            }
                        }
                    }
                }
                families.insert(id.to_owned(), codes);
            }
        }
    }

    // 2. Verify every active refusal row references an existing family (and its code belongs to it),
    //    and every tombstoned refusal's `superseded_by` resolves to an active refusal code.
    let mut active_refusal_codes: BTreeSet<u16> = BTreeSet::new();
    let mut tombstoned_targets: Vec<(String, u16)> = Vec::new();
    if let Some(ref_doc) = docs.get("refusals.toml")
        && let Some(arr) = ref_doc.get("refusal").and_then(TomlValue::as_array)
    {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let row_id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("-")
                .to_owned();
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            let row_ms = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .and_then(Milestone::parse)
                .unwrap_or(Milestone::M0);
            if status == RowStatus::Tombstoned {
                if let Some(target) = tbl.get("superseded_by").and_then(TomlValue::as_u16) {
                    tombstoned_targets.push((row_id, target));
                }
                continue;
            }
            if !row_is_compiled(status, row_ms, active_milestone) {
                continue;
            }
            let Some(code) = tbl.get("code").and_then(TomlValue::as_u16) else {
                continue;
            };
            active_refusal_codes.insert(code);
            let fam_key = tbl.get("family").and_then(TomlValue::as_str).unwrap_or("");
            match families.get(fam_key) {
                None => findings.push(RegistryLintFinding {
                    file: "registries/refusals.toml".to_owned(),
                    row_id,
                    rule: "h1.xref.resolve",
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "declare the sub-family in registries/refusal_families.toml",
                    detail: format!("refusal code {code} references unknown family '{fam_key}'"),
                }),
                Some(fam_codes) if !fam_codes.contains(&code) => {
                    findings.push(RegistryLintFinding {
                        file: "registries/refusals.toml".to_owned(),
                        row_id,
                        rule: "h1.xref.resolve",
                        refusal_code: "FDCARE-REF-526",
                        exit_code: 8,
                        fix: "add the code to its declared sub-family in registries/refusal_families.toml",
                        detail: format!(
                            "refusal code {code} is not listed in family '{fam_key}' codes"
                        ),
                    });
                }
                Some(_) => {}
            }
        }
    }

    for (row_id, target) in tombstoned_targets {
        if !active_refusal_codes.contains(&target) {
            findings.push(RegistryLintFinding {
                file: "registries/refusals.toml".to_owned(),
                row_id,
                rule: "h1.xref.resolve",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "point superseded_by to an active refusal code in registries/refusals.toml",
                detail: format!("tombstoned refusal superseded_by={target} does not resolve"),
            });
        }
    }

    // 3. Verify `verbs.toml` refusal codes resolve in `refusals.toml`.
    if let Some(verb_doc) = docs.get("verbs.toml")
        && let Some(arr) = verb_doc.get("verb").and_then(TomlValue::as_array)
    {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            let ms = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .and_then(Milestone::parse)
                .unwrap_or(Milestone::M0);
            if !row_is_compiled(status, ms, active_milestone) {
                continue;
            }
            let row_id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("-")
                .to_owned();
            if let Some(refs) = tbl.get("refusals").and_then(TomlValue::as_array) {
                for r in refs {
                    if let Some(code) = r.as_u16()
                        && !active_refusal_codes.contains(&code)
                    {
                        findings.push(RegistryLintFinding {
                            file: "registries/verbs.toml".to_owned(),
                            row_id: row_id.clone(),
                            rule: "h1.xref.resolve",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "reference only active refusal codes defined in registries/refusals.toml",
                            detail: format!("verb '{row_id}' cites unknown refusal code {code}"),
                        });
                    }
                }
            }
        }
    }

    // 4. Verify `kernels.toml` closure lift ids resolve in `lifts.toml`.
    let mut lift_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(lift_doc) = docs.get("lifts.toml")
        && let Some(arr) = lift_doc.get("lift").and_then(TomlValue::as_array)
    {
        for item in arr {
            if let Some(id) = item.get("id").and_then(TomlValue::as_str) {
                lift_ids.insert(id.to_owned());
            }
        }
    }
    if let Some(kern_doc) = docs.get("kernels.toml")
        && let Some(arr) = kern_doc.get("kernel").and_then(TomlValue::as_array)
    {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .and_then(RowStatus::parse)
                .unwrap_or(RowStatus::Active);
            let ms = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .and_then(Milestone::parse)
                .unwrap_or(Milestone::M0);
            if !row_is_compiled(status, ms, active_milestone) {
                continue;
            }
            let row_id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("-")
                .to_owned();
            if let Some(closure) = tbl.get("closure").and_then(TomlValue::as_array) {
                for lift_val in closure {
                    if let Some(lid) = lift_val.as_str()
                        && !lift_ids.contains(lid)
                    {
                        findings.push(RegistryLintFinding {
                            file: "registries/kernels.toml".to_owned(),
                            row_id: row_id.clone(),
                            rule: "h1.xref.resolve",
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "add the lift row in registries/lifts.toml or fix kernel closure id",
                            detail: format!("kernel '{row_id}' cites unknown lift '{lid}'"),
                        });
                    }
                }
            }
        }
    }

    // 5. Verify `excluded_sources.toml` rows resolve to `Excluded` rows in `sources.toml`.
    let mut excluded_source_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(src_doc) = docs.get("sources.toml")
        && let Some(arr) = src_doc.get("source").and_then(TomlValue::as_array)
    {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let disp = tbl
                .get("disposition")
                .and_then(TomlValue::as_str)
                .unwrap_or("");
            let tier = tbl.get("tier").and_then(TomlValue::as_str).unwrap_or("");
            if (disp == "Excluded" || tier == "T3")
                && let Some(id) = tbl.get("id").and_then(TomlValue::as_str)
            {
                excluded_source_ids.insert(id.to_owned());
            }
        }
    }
    if let Some(excl_doc) = docs.get("excluded_sources.toml")
        && let Some(arr) = excl_doc.get("excluded").and_then(TomlValue::as_array)
    {
        for item in arr {
            let Some(tbl) = item.as_table() else { continue };
            let row_id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("-")
                .to_owned();
            let sid = tbl
                .get("source_id")
                .and_then(TomlValue::as_str)
                .unwrap_or("");
            if !excluded_source_ids.contains(sid) {
                findings.push(RegistryLintFinding {
                    file: "registries/excluded_sources.toml".to_owned(),
                    row_id,
                    rule: "h1.xref.resolve",
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "regenerate excluded_sources.toml from sources.toml",
                    detail: format!(
                        "excluded source_id '{sid}' does not match an Excluded row in sources.toml"
                    ),
                });
            }
        }
    }
}

fn is_valid_anchor(anchor: &str) -> bool {
    let a = anchor.trim();
    if a.is_empty() {
        return false;
    }
    // E### / C###
    if let Some(rest) = a.strip_prefix('E').or_else(|| a.strip_prefix('C'))
        && rest.len() >= 3
        && rest.bytes().all(|b| b.is_ascii_digit())
    {
        return true;
    }
    // ADJ-n, ODR-n, R6, etc.
    if let Some(rest) = a
        .strip_prefix("ADJ-")
        .or_else(|| a.strip_prefix("ODR-"))
        .or_else(|| a.strip_prefix("IW-"))
        && !rest.is_empty()
        && rest.bytes().all(|b| b.is_ascii_digit())
    {
        return true;
    }
    // Plan section or Appendix anchor (§11.5, App.F.3)
    if a.starts_with('§') || a.starts_with("App.") {
        return true;
    }
    // File:line or catalog CSV reference
    if a.contains(':') || a.ends_with(".csv") || a.ends_with(".md") || a.ends_with(".rs") {
        return true;
    }
    false
}

/// Detect personal-data patterns (`INV-P10`) in registry string values without false-triggering
/// on public institutional names, statutes, or URLs.
pub fn looks_like_pii_text(s: &str) -> bool {
    // 1. US SSN pattern: NNN-NN-NNNN
    let bytes = s.as_bytes();
    for (i, win) in bytes.windows(11).enumerate() {
        let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
        let after_ok = i + 11 == bytes.len() || !bytes[i + 11].is_ascii_digit();
        if before_ok
            && after_ok
            && win[0..3].iter().all(u8::is_ascii_digit)
            && win[3] == b'-'
            && win[4..6].iter().all(u8::is_ascii_digit)
            && win[6] == b'-'
            && win[7..11].iter().all(u8::is_ascii_digit)
        {
            return true;
        }
    }

    // 2. Street address pattern: `<digits> <Word> [<Word>] <StreetSuffix>`
    let tokens: Vec<&str> = s
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
        .filter(|t| !t.is_empty())
        .collect();
    for (i, &num) in tokens.iter().enumerate() {
        if (2..=6).contains(&num.len()) && num.bytes().all(|b| b.is_ascii_digit()) {
            for offset in 2..=3 {
                if let Some(&suffix) = tokens.get(i + offset) {
                    let clean_suffix = suffix.trim_end_matches('.');
                    if matches!(
                        clean_suffix.to_ascii_lowercase().as_str(),
                        "st" | "street"
                            | "ave"
                            | "avenue"
                            | "rd"
                            | "road"
                            | "blvd"
                            | "boulevard"
                            | "ln"
                            | "lane"
                            | "dr"
                            | "drive"
                            | "ct"
                            | "court"
                            | "pkwy"
                            | "apt"
                    ) && let Some(&word) = tokens.get(i + 1)
                        && word.chars().next().is_some_and(char::is_alphabetic)
                    {
                        return true;
                    }
                }
            }
        }
    }

    // 3. Personal email address (`local@domain.tld`) outside URLs.
    if !s.contains("://") {
        for tok in &tokens {
            let trimmed = tok.trim_matches(|c: char| matches!(c, '<' | '>' | '(' | ')' | '"'));
            if let Some((local, domain)) = trimmed.split_once('@')
                && !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && local
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
            {
                return true;
            }
        }
    }

    // 4. Explicit labeled person-name markers (`Decedent: ...`, `Next of Kin: ...`, `SSN: ...`).
    let lower = s.to_ascii_lowercase();
    lower.contains("decedent:") || lower.contains("next of kin:") || lower.contains("ssn:")
}

fn discover_registry_files(reg_dir: &Path) -> Result<Vec<String>, Vec<RegistryLintFinding>> {
    let entries = fs::read_dir(reg_dir).map_err(|e| {
        vec![RegistryLintFinding {
            file: reg_dir.display().to_string(),
            row_id: "-".to_owned(),
            rule: "h1.dir.missing",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "create the registries/ directory",
            detail: format!("failed to read {}: {e}", reg_dir.display()),
        }]
    })?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && path.extension().and_then(|s| s.to_str()) == Some("toml")
            && let Some(name) = path.file_name().and_then(|s| s.to_str())
        {
            files.push(name.to_owned());
        }
    }
    files.sort();
    Ok(files)
}

fn normalize_registry_basename(input: &str) -> String {
    Path::new(input)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(input)
        .to_owned()
}

fn read_and_parse_registry(
    path: &Path,
    file: &str,
) -> Result<TomlDocument, Box<RegistryLintFinding>> {
    let raw = fs::read_to_string(path).map_err(|e| {
        Box::new(RegistryLintFinding {
            file: format!("registries/{file}"),
            row_id: "-".to_owned(),
            rule: "h1.file.read",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "ensure the registry file exists and is valid UTF-8",
            detail: format!("failed to read {}: {e}", path.display()),
        })
    })?;
    parse_toml(&raw).map_err(|e| {
        Box::new(RegistryLintFinding {
            file: format!("registries/{file}"),
            row_id: "-".to_owned(),
            rule: "h1.toml.parse",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix TOML syntax error",
            detail: format!("registries/{file}: {e}"),
        })
    })
}

fn parse_file_str(path: &Path) -> Result<TomlDocument, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_toml(&raw).map_err(|e| format!("{}: {e}", path.display()))
}

/// Update `[meta] digest = "..."` in-place in a TOML file string while preserving comments and
/// formatting, or insert `digest = "..."` directly after `[meta]` if absent.
pub fn stamp_meta_digest(raw: &str, hex_digest: &str) -> String {
    let mut out = Vec::new();
    let mut in_meta = false;
    let mut stamped = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_meta && !stamped {
                out.push(format!("digest = \"{hex_digest}\""));
                stamped = true;
            }
            in_meta = trimmed == "[meta]";
            out.push(line.to_owned());
            continue;
        }
        if in_meta && trimmed.starts_with("digest") && trimmed.contains('=') {
            out.push(format!("digest = \"{hex_digest}\""));
            stamped = true;
            continue;
        }
        out.push(line.to_owned());
    }
    if in_meta && !stamped {
        out.push(format!("digest = \"{hex_digest}\""));
    }
    out.join("\n") + "\n"
}

fn quote_toml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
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
    out.push('"');
    out
}

/// One step record emitted to `target/test-logs/registries.jsonl` by `e2e:registries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct E2eRegistryStep {
    pub step_index: usize,
    pub step: String,
    pub expect_pass: bool,
    pub observed_exit: i32,
    pub file: String,
    pub row_id: String,
    pub rule: String,
    pub refusal_code: String,
    pub duration_ms: u128,
    pub result: &'static str,
}

/// Summary of `run_e2e_registries`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct E2eRegistryReport {
    pub log_path: String,
    pub steps: Vec<E2eRegistryStep>,
    pub passed: usize,
    pub failed: usize,
    pub log_digest: String,
}

/// Run `e2e:registries`: verify the live repo passes `check_registries` (exit 0), then plant every
/// H.1 defect in isolated temp copies and verify each fails with the expected file, row id, and
/// rule, writing JSONL to `target/test-logs/registries.jsonl`.
pub fn run_e2e_registries(repo_root: &Path) -> Result<E2eRegistryReport, String> {
    let mut steps = Vec::new();
    let mut canonical_digest_input = String::new();

    // Step 0: clean repo check
    let t0 = Instant::now();
    let clean_res = check_registries(repo_root);
    let dur0 = t0.elapsed().as_millis();
    let (obs_exit, ok, file, row, rule, code) = match clean_res {
        Ok(_) => (
            0,
            true,
            "registries/".to_owned(),
            "-".to_owned(),
            "clean".to_owned(),
            String::new(),
        ),
        Err(errs) => {
            let first = &errs[0];
            (
                first.exit_code,
                false,
                first.file.clone(),
                first.row_id.clone(),
                first.rule.to_owned(),
                first.refusal_code.to_owned(),
            )
        }
    };
    steps.push(E2eRegistryStep {
        step_index: 0,
        step: "clean-repo".to_owned(),
        expect_pass: true,
        observed_exit: obs_exit,
        file,
        row_id: row,
        rule,
        refusal_code: code,
        duration_ms: dur0,
        result: if ok { "pass" } else { "fail" },
    });

    struct DefectCase {
        step: &'static str,
        rule: &'static str,
        mutate: fn(&Path) -> Result<(), String>,
    }

    // Planted defects on isolated temporary copies
    let defect_cases = [
        DefectCase {
            step: "planted-dup-id",
            rule: "h1.id.unique",
            mutate: |tmp| {
                let p = tmp.join("registries/upstream_asks.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[ask]]\nid = \"UA-AS-1\"\nrepo = \"asupersync\"\nwhat = \"dup\"\npriority = \"P0\"\nfallback = \"none\"\nneeded = \"M0\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-reused-tombstone",
            rule: "h1.id.tombstone_reused",
            mutate: |tmp| {
                let p = tmp.join("registries/refusals.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[refusal]]\nid = \"FDCARE-REF-263-reused\"\ncode = 263\nname = \"ReusedCode\"\nfamily = \"DATA-SAFE\"\nowner = \"§32.7\"\nfix_hint = \"do not reuse\"\nrecovery = \"Terminal\"\nstatus = \"active\"\nmilestone = \"M0\"\n"); // refusal-scan: planted-negative
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-typed-digest",
            rule: "h1.meta.digest",
            mutate: |tmp| {
                let p = tmp.join("registries/verbs.toml");
                let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                let bad = stamp_meta_digest(&s, &"f".repeat(64));
                fs::write(&p, bad).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-hand-edited-generated",
            rule: "h1.generated.hand_edit",
            mutate: |tmp| {
                let p = tmp.join("registries/excluded_sources.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[excluded]]\nid = \"excl-hand\"\nsource_id = \"1.12\"\nname = \"HandEdit\"\nground = \"PolicyForbidden\"\nbasis = \"manual edit\"\nfact = true\nanchors = [\"E370\"]\nstatus = \"active\"\nmilestone = \"M0\"\n");
                fs::write(&p, s).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-unresolved-xref",
            rule: "h1.xref.resolve",
            mutate: |tmp| {
                let p = tmp.join("registries/verbs.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[verb]]\nid = \"verb-bad-ref\"\nname = \"bad\"\nkind = \"read\"\nrefusals = [799]\nexits = [0]\nstatus = \"active\"\nmilestone = \"M0\"\n");
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-float-money",
            rule: "h1.money.no_float",
            mutate: |tmp| {
                let p = tmp.join("registries/upstream_asks.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[ask]]\nid = \"UA-FLOAT-1\"\nrepo = \"test\"\nwhat = \"test\"\npriority = \"P2\"\nfallback = \"none\"\nneeded = \"M1\"\nfee = { minor = 19.99, currency = \"USD\" }\nstatus = \"active\"\nmilestone = \"M0\"\n");
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-fact-without-anchor",
            rule: "h1.fact.anchor",
            mutate: |tmp| {
                let p = tmp.join("registries/upstream_asks.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[ask]]\nid = \"UA-NOANCHOR-1\"\nrepo = \"test\"\nwhat = \"unanchored fact\"\npriority = \"P2\"\nfallback = \"none\"\nneeded = \"M1\"\nfact = true\nstatus = \"active\"\nmilestone = \"M0\"\n");
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-pii-pattern",
            rule: "h1.pii.forbidden",
            mutate: |tmp| {
                let p = tmp.join("registries/upstream_asks.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[ask]]\nid = \"UA-PII-1\"\nrepo = \"test\"\nwhat = \"123 Maple Street Austin TX\"\npriority = \"P2\"\nfallback = \"none\"\nneeded = \"M1\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-protected-without-codeowners",
            rule: "h1.protected.codeowners",
            mutate: |tmp| {
                let p = tmp.join(".github/CODEOWNERS");
                fs::write(&p, "# empty\n").map_err(|e| e.to_string())
            },
        },
        DefectCase {
            step: "planted-nonempty-distribution-targets",
            rule: "h8.distribution_targets.empty",
            mutate: |tmp| {
                let p = tmp.join("registries/distribution_targets.toml");
                let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
                s.push_str("\n[[target]]\nid = \"dist-ext-1\"\nname = \"public-release\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
                let doc = parse_toml(&s).map_err(|e| e.to_string())?;
                let stamped = stamp_meta_digest(&s, &canonical_digest(&doc).to_hex());
                fs::write(&p, stamped).map_err(|e| e.to_string())
            },
        },
    ];

    for (idx, case) in defect_cases.into_iter().enumerate() {
        let DefectCase {
            step: step_name,
            rule: expected_rule,
            mutate,
        } = case;
        let sandbox = RegistrySandbox::clone_from(repo_root, step_name)?;
        mutate(sandbox.path())?;
        let started = Instant::now();
        let res = check_registries(sandbox.path());
        let duration_ms = started.elapsed().as_millis();
        match res {
            Ok(_) => steps.push(E2eRegistryStep {
                step_index: idx + 1,
                step: step_name.to_owned(),
                expect_pass: false,
                observed_exit: 0,
                file: String::new(),
                row_id: String::new(),
                rule: format!("expected:{expected_rule}"),
                refusal_code: String::new(),
                duration_ms,
                result: "fail",
            }),
            Err(errs) => {
                let matched = errs.iter().find(|f| f.rule == expected_rule);
                let chosen = matched.unwrap_or(&errs[0]);
                steps.push(E2eRegistryStep {
                    step_index: idx + 1,
                    step: step_name.to_owned(),
                    expect_pass: false,
                    observed_exit: chosen.exit_code,
                    file: chosen.file.clone(),
                    row_id: chosen.row_id.clone(),
                    rule: chosen.rule.to_owned(),
                    refusal_code: chosen.refusal_code.to_owned(),
                    duration_ms,
                    result: if matched.is_some() { "pass" } else { "fail" },
                });
            }
        }
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut lines = Vec::with_capacity(steps.len() + 1);
    for s in &steps {
        canonical_digest_input.push_str(&format!(
            "{}|{}|{}|{}|{}|{}|{}\n",
            s.step_index, s.step, s.observed_exit, s.file, s.row_id, s.rule, s.result
        ));
        lines.push(format!(
            "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"e2e:registries\",\"step_index\":{},\"step\":\"{}\",\"expect_pass\":{},\"exit_code\":{},\"file\":\"{}\",\"row_id\":\"{}\",\"rule\":\"{}\",\"refusal_code\":\"{}\",\"duration_ms\":{},\"result\":\"{}\"}}",
            ts,
            s.step_index,
            escape_json(&s.step),
            s.expect_pass,
            s.observed_exit,
            escape_json(&s.file),
            escape_json(&s.row_id),
            escape_json(&s.rule),
            escape_json(&s.refusal_code),
            s.duration_ms,
            s.result
        ));
    }

    let passed = steps.iter().filter(|s| s.result == "pass").count();
    let failed = steps.len().saturating_sub(passed);
    let log_digest = Digest32::blake3(canonical_digest_input.as_bytes()).to_hex();
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"e2e:registries\",\"steps\":{},\"passed\":{},\"failed\":{},\"log_digest\":\"{}\"}}",
        steps.len(),
        passed,
        failed,
        log_digest
    ));

    let log_rel = "target/test-logs/registries.jsonl".to_owned();
    let full_log = repo_root.join(&log_rel);
    if let Some(parent) = full_log.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&full_log, lines.join("\n") + "\n").map_err(|e| e.to_string())?;

    Ok(E2eRegistryReport {
        log_path: log_rel,
        steps,
        passed,
        failed,
        log_digest,
    })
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

/// Isolated copy of `registries/` and `.github/CODEOWNERS` for planted-defect tests.
struct RegistrySandbox {
    root: PathBuf,
}

impl RegistrySandbox {
    fn clone_from(repo_root: &Path, label: &str) -> Result<Self, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let base = std::env::var_os("BIG_SCRATCH")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let root = base.join(format!(
            "fdcare-reg-test-{}-{seq}-{label}",
            std::process::id()
        ));
        fs::create_dir_all(root.join("registries")).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(repo_root.join("registries"))
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let p = entry.path();
            if p.is_file() {
                let dst = root.join("registries").join(entry.file_name());
                fs::copy(&p, &dst).map_err(|e| e.to_string())?;
            }
        }
        let co_src = repo_root.join(".github").join("CODEOWNERS");
        if co_src.is_file() {
            fs::create_dir_all(root.join(".github")).map_err(|e| e.to_string())?;
            fs::copy(&co_src, root.join(".github").join("CODEOWNERS"))
                .map_err(|e| e.to_string())?;
        }
        Ok(Self { root })
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for RegistrySandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::registry::canonicalize_toml;

    fn real_repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repo root")
            .to_path_buf()
    }

    /// Simple deterministic SplitMix64 PRNG for reproducible property tests (zero external deps).
    struct SplitMix64(u64);

    impl SplitMix64 {
        const fn new(seed: u64) -> Self {
            Self(seed)
        }

        fn next_u64(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }

        fn gen_range(&mut self, upper: usize) -> usize {
            if upper <= 1 {
                0
            } else {
                (self.next_u64() as usize) % upper
            }
        }

        fn shuffle<T>(&mut self, slice: &mut [T]) {
            for i in (1..slice.len()).rev() {
                let j = self.gen_range(i + 1);
                slice.swap(i, j);
            }
        }
    }

    #[test]
    fn clean_repo_passes_all_registry_checks_and_owners() {
        let repo = real_repo_root();
        let owners = check_registry_owners(&repo).expect("CODEOWNERS must cover protected files");
        assert_eq!(
            owners.protected_entries_verified,
            PROTECTED_REGISTRIES.len()
        );

        let report = check_registries(&repo).expect("clean repo must pass check_registries");
        assert_eq!(report.active_milestone, Milestone::M0);
        assert!(report.files_checked >= M0_REGISTRY_FILES.len());
        assert!(report.rows_checked >= 500);

        let compiled = compile_active_registries(&repo).expect("compile active registries");
        assert_eq!(compiled.refusal_families.len(), 71);
        assert_eq!(compiled.refusals.len(), 360);
        assert_eq!(compiled.no_claim_words.len(), 14);
        assert_eq!(compiled.sources.len(), 149);
        assert_eq!(compiled.excluded_sources.len(), 10);
        assert_eq!(compiled.distribution_targets.len(), 0);
        assert_eq!(compiled.lifts.len(), 5);
        assert_eq!(compiled.analogues.len(), 5);
        assert_eq!(compiled.kernels.len(), 6);
        let mut kernel_ids: Vec<&str> = compiled.kernels.iter().map(|k| k.id.as_str()).collect();
        kernel_ids.sort_unstable();
        assert_eq!(
            kernel_ids,
            vec![
                "kernel-core-exact",
                "kernel-det-l02",
                "kernel-law-preneed-tx",
                "kernel-ledger-custody-proj",
                "kernel-ledger-forecast-proj",
                "kernel-ledger-ops-proj",
            ]
        );
        // Compare the compiled identities to the reviewed set, including both
        // BD-059 additions. Counts alone cannot detect a proposed substitution.
        let names: BTreeSet<_> = compiled.verbs.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(compiled.verbs.len(), 60);
        assert_eq!(names.len(), compiled.verbs.len());
        assert_eq!(
            names,
            crate::envelopes::REVIEWED_ACTIVE_M0
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
        );
    }

    #[test]
    fn lint_rejects_duplicate_id() {
        let sandbox = RegistrySandbox::clone_from(&real_repo_root(), "dup-id").expect("sandbox");
        let p = sandbox.path().join("registries/upstream_asks.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[ask]]\nid = \"UA-AS-1\"\nrepo = \"asupersync\"\nwhat = \"duplicate\"\npriority = \"P0\"\nfallback = \"none\"\nneeded = \"M0\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("duplicate id must fail");
        assert!(
            errs.iter()
                .any(|e| e.rule == "h1.id.unique" && e.row_id == "UA-AS-1"),
            "expected h1.id.unique for UA-AS-1, got {errs:?}"
        );
    }

    #[test]
    fn lint_rejects_reused_tombstoned_id_and_code() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "reused-tomb").expect("sandbox");
        let p = sandbox.path().join("registries/refusals.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[refusal]]\nid = \"FDCARE-REF-263-new\"\ncode = 263\nname = \"ReuseRetired\"\nfamily = \"DATA-SAFE\"\nowner = \"§32.7\"\nfix_hint = \"retired code\"\nrecovery = \"Terminal\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("reused tombstone must fail");
        assert!(
            errs.iter().any(|e| e.rule == "h1.id.tombstone_reused"),
            "expected h1.id.tombstone_reused, got {errs:?}"
        );
    }

    #[test]
    fn lint_rejects_missing_or_typed_digest() {
        // Missing digest
        let sb_miss =
            RegistrySandbox::clone_from(&real_repo_root(), "missing-digest").expect("sandbox");
        let p = sb_miss.path().join("registries/verbs.toml");
        let s = fs::read_to_string(&p).expect("read");
        let stripped: String = s
            .lines()
            .filter(|l| !l.trim_start().starts_with("digest ="))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&p, stripped).expect("write");
        let errs = check_registries(sb_miss.path()).expect_err("missing digest must fail");
        assert!(
            errs.iter().any(|e| e.rule == "h1.meta.digest"),
            "expected h1.meta.digest for missing digest, got {errs:?}"
        );

        // Hand-typed bogus digest
        let sb_typed =
            RegistrySandbox::clone_from(&real_repo_root(), "typed-digest").expect("sandbox");
        let p2 = sb_typed.path().join("registries/verbs.toml");
        let s2 = fs::read_to_string(&p2).expect("read");
        fs::write(&p2, stamp_meta_digest(&s2, "hand-typed-not-blake3")).expect("write");
        let errs2 = check_registries(sb_typed.path()).expect_err("typed digest must fail");
        assert!(
            errs2.iter().any(|e| e.rule == "h1.meta.digest"),
            "expected h1.meta.digest for typed digest, got {errs2:?}"
        );
    }

    #[test]
    fn lint_rejects_hand_edited_generated_file() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "hand-edit-gen").expect("sandbox");
        let p = sandbox.path().join("registries/excluded_sources.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[excluded]]\nid = \"excl-hand\"\nsource_id = \"1.12\"\nname = \"HandEdit\"\nground = \"PolicyForbidden\"\nbasis = \"manual edit\"\nfact = true\nanchors = [\"E370\"]\nstatus = \"active\"\nmilestone = \"M0\"\n");
        fs::write(&p, s).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("hand-edited generated must fail");
        assert!(
            errs.iter().any(|e| e.rule == "h1.generated.hand_edit"),
            "expected h1.generated.hand_edit, got {errs:?}"
        );
    }

    #[test]
    fn lint_rejects_unresolved_cross_reference() {
        let sandbox = RegistrySandbox::clone_from(&real_repo_root(), "bad-xref").expect("sandbox");
        let p = sandbox.path().join("registries/kernels.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[kernel]]\nid = \"kernel-bad-lift\"\nclass = \"Exact\"\ntarget = \"BitwisePortable\"\nclosure = [\"L-99\"]\nsimd = \"scalar\"\nreduction = \"fixed-order-chunks\"\nisas = [\"aarch64-darwin\"]\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("unresolved xref must fail");
        assert!(
            errs.iter()
                .any(|e| e.rule == "h1.xref.resolve" && e.detail.contains("L-99")),
            "expected h1.xref.resolve for L-99, got {errs:?}"
        );
    }

    #[test]
    fn lint_rejects_float_money() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "float-money").expect("sandbox");
        let p = sandbox.path().join("registries/upstream_asks.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[ask]]\nid = \"UA-MONEY-FLOAT\"\nrepo = \"test\"\nwhat = \"float check\"\npriority = \"P2\"\nfallback = \"none\"\nneeded = \"M1\"\nprice = { minor = 12.34, currency = \"USD\" }\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("float money must fail");
        assert!(
            errs.iter().any(|e| e.rule == "h1.money.no_float"),
            "expected h1.money.no_float, got {errs:?}"
        );
    }

    #[test]
    fn lint_rejects_fact_without_anchor() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "fact-no-anchor").expect("sandbox");
        let p = sandbox.path().join("registries/upstream_asks.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[ask]]\nid = \"UA-FACT-BARE\"\nrepo = \"test\"\nwhat = \"unanchored fact\"\npriority = \"P2\"\nfallback = \"none\"\nneeded = \"M1\"\nfact = true\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("FACT without anchor must fail");
        assert!(
            errs.iter().any(|e| e.rule == "h1.fact.anchor"),
            "expected h1.fact.anchor, got {errs:?}"
        );
    }

    #[test]
    fn future_milestone_row_is_inert_and_proposed_row_compiles_to_nothing() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "inert-proposed").expect("sandbox");
        let p = sandbox.path().join("registries/verbs.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str(
            "\n[[verb]]\nid = \"verb-future-m2\"\nname = \"authd status\"\nkind = \"read\"\nrefusals = [510]\nexits = [0]\nstatus = \"active\"\nmilestone = \"M2\"\n\n[[verb]]\nid = \"verb-proposed-m0\"\nname = \"draft verb\"\nkind = \"read\"\nrefusals = [510]\nexits = [0]\nstatus = \"proposed\"\nmilestone = \"M0\"\n",
        );
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        // Both rows are structurally valid under H.1 lints...
        check_registries(sandbox.path()).expect("inert future and proposed rows pass H.1 lint");

        // ...yet neither compiles into the active M0 surface!
        let compiled = compile_active_registries(sandbox.path()).expect("compile active");
        assert_eq!(compiled.active_milestone, Milestone::M0);
        assert!(
            compiled.verbs.iter().all(|v| v.id != "verb-future-m2"),
            "M2 row must stay inert at M0"
        );
        assert!(
            compiled.verbs.iter().all(|v| v.id != "verb-proposed-m0"),
            "proposed row must compile to nothing"
        );
    }

    #[test]
    fn lint_rejects_pii_patterns() {
        let sandbox = RegistrySandbox::clone_from(&real_repo_root(), "pii").expect("sandbox");
        let p = sandbox.path().join("registries/upstream_asks.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[ask]]\nid = \"UA-PII-TEST\"\nrepo = \"test\"\nwhat = \"Contact at 742 Evergreen Terrace or 123-45-6789\"\npriority = \"P2\"\nfallback = \"none\"\nneeded = \"M1\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs = check_registries(sandbox.path()).expect_err("PII value must fail");
        assert!(
            errs.iter()
                .any(|e| e.rule == "h1.pii.forbidden" && e.refusal_code == "FDCARE-REF-212"),
            "expected h1.pii.forbidden / 212, got {errs:?}"
        );
        assert!(looks_like_pii_text("450 Oak Street"));
        assert!(looks_like_pii_text("123-45-6789"));
        assert!(looks_like_pii_text("jane.doe@example.com"));
        assert!(!looks_like_pii_text(
            "https://wonder.cdc.gov/ucd-icd10-expanded.html"
        ));
    }

    #[test]
    fn lint_rejects_protected_registry_without_codeowners_line() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "no-codeowners").expect("sandbox");
        let p = sandbox.path().join(".github/CODEOWNERS");
        let orig = fs::read_to_string(&p).expect("read CODEOWNERS");
        let mutated: String = orig
            .lines()
            .filter(|l| !l.contains("no_claim_words.toml"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&p, mutated).expect("write mutated CODEOWNERS");

        let errs = check_registry_owners(sandbox.path())
            .expect_err("protected registry without CODEOWNERS must fail");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h1.protected.codeowners" && e.file.contains("no_claim_words.toml")
            }),
            "expected h1.protected.codeowners for no_claim_words.toml, got {errs:?}"
        );
    }

    #[test]
    fn no_hosted_workflow_survives_in_any_form() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "hosted-workflow").expect("sandbox");
        let folder = sandbox.path().join(".github/workflows");
        // Neither an empty folder nor prose about workflows elsewhere is one.
        fs::create_dir_all(&folder).expect("folder");
        fs::write(sandbox.path().join(".github/ci.yml"), "on: [push]\n").expect("prose");
        check_registry_owners(sandbox.path()).expect("nothing is hosted");
        let files = |root: &Path| -> Vec<String> {
            check_registry_owners(root)
                .expect_err("a hosted workflow must fail")
                .into_iter()
                .inspect(|e| {
                    assert_eq!(e.rule, "owner.no_hosted_workflow");
                    assert_eq!((e.refusal_code, e.exit_code), ("FDCARE-REF-524", 8));
                })
                .map(|e| e.file)
                .collect()
        };
        // The three this repository once had, and shapes a list of names would miss.
        for (name, text) in [
            ("forecast-sources.yml", "on: [push]\n"),
            ("ingest-remeasurement.yml", "on: [push]\n"),
            ("mortality-sources.yml", "on: [push]\n"),
            ("nightly.YAML", "on: workflow_dispatch\n"),
            ("rch.yaml", "jobs: { a: { steps: [{ run: rch exec -- cargo test }] } }\n"),
            ("notes.md", ""),
        ] {
            fs::write(folder.join(name), text).expect("workflow");
            assert_eq!(files(sandbox.path()), [format!(".github/workflows/{name}")]);
            fs::remove_file(folder.join(name)).expect("remove");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("../ci.yml", folder.join("ci.yml")).expect("link");
            assert_eq!(files(sandbox.path()), [".github/workflows/ci.yml"]);
            fs::remove_file(folder.join("ci.yml")).expect("remove");
        }
        fs::remove_dir(&folder).expect("remove");
        fs::write(&folder, "on: [push]\n").expect("file");
        assert_eq!(files(sandbox.path()), [".github/workflows (not a folder)"]);
    }

    #[test]
    fn lint_rejects_non_empty_distribution_targets_with_259() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "nonempty-dist").expect("sandbox");
        let p = sandbox.path().join("registries/distribution_targets.toml");
        let mut s = fs::read_to_string(&p).expect("read");
        s.push_str("\n[[target]]\nid = \"ext-target-1\"\nname = \"external-mirror\"\nstatus = \"active\"\nmilestone = \"M0\"\n");
        let doc = parse_toml(&s).expect("parse");
        fs::write(&p, stamp_meta_digest(&s, &canonical_digest(&doc).to_hex())).expect("write");

        let errs =
            check_registries(sandbox.path()).expect_err("non-empty distribution_targets must fail");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h8.distribution_targets.empty"
                    && e.refusal_code == "FDCARE-REF-259"
                    && e.exit_code == 7
            }),
            "expected FDCARE-REF-259 (exit 7), got {errs:?}"
        );
    }

    #[test]
    fn generator_refuses_protected_without_approval_and_is_idempotent_when_approved() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "gen-idempotent").expect("sandbox");

        // Without human approval flag, refuses to overwrite protected excluded_sources.toml.
        let refused = generate_registries(sandbox.path(), false)
            .expect_err("generator must refuse protected write without approval");
        assert!(
            refused
                .iter()
                .any(|e| e.rule == "h1.protected.generate_refused" && e.exit_code == 8),
            "expected h1.protected.generate_refused, got {refused:?}"
        );

        // With explicit approval, two runs produce byte-identical output and identical digests.
        let run1 = generate_registries(sandbox.path(), true).expect("run 1");
        let bytes1 =
            fs::read(sandbox.path().join("registries/excluded_sources.toml")).expect("read run 1");
        let run2 = generate_registries(sandbox.path(), true).expect("run 2");
        let bytes2 =
            fs::read(sandbox.path().join("registries/excluded_sources.toml")).expect("read run 2");
        assert_eq!(bytes1, bytes2);
        assert_eq!(run1.digests, run2.digests);
        check_registries(sandbox.path()).expect("generated output passes check_registries");
    }

    #[test]
    fn digest_stability_across_key_reorder_and_property_tests() {
        let mut rng = SplitMix64::new(0xFDC0_0007_2026_1129);
        let key_pool = ["alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta"];

        for case in 0..500usize {
            let mut entries: Vec<(&str, String)> = Vec::new();
            let count = 3 + rng.gen_range(5);
            let mut chosen: Vec<&str> = key_pool.to_vec();
            rng.shuffle(&mut chosen);
            for &k in chosen.iter().take(count) {
                let val_toml = match rng.gen_range(4) {
                    0 => format!("\"v-{}-{}\"", case, rng.next_u64() % 1000),
                    1 => format!("{}", (rng.next_u64() % 100_000) as i64 - 50_000),
                    2 => {
                        if rng.gen_range(2) == 0 {
                            "true".to_owned()
                        } else {
                            "false".to_owned()
                        }
                    }
                    _ => format!(
                        "{{ minor = {}, currency = \"{}\" }}",
                        rng.next_u64() % 10_000,
                        if rng.gen_range(2) == 0 { "USD" } else { "CAD" }
                    ),
                };
                entries.push((k, val_toml));
            }

            let mut toml_a = String::from(
                "[meta]\nschema = \"fdcare.prop/1\"\nowner = \"§11\"\nedit = \"curated\"\n\n[[row]]\nid = \"R-0\"\n",
            );
            for (k, v) in &entries {
                toml_a.push_str(&format!("{k} = {v}\n"));
            }

            // Reorder every key in [meta] and [[row]] randomly.
            let mut permuted = entries.clone();
            rng.shuffle(&mut permuted);
            let mut toml_b = String::from(
                "[meta]\nedit = \"curated\"\nowner = \"§11\"\nschema = \"fdcare.prop/1\"\n\n[[row]]\n",
            );
            for (k, v) in &permuted {
                toml_b.push_str(&format!("{k} = {v}\n"));
            }
            toml_b.push_str("id = \"R-0\"\n");

            let doc_a = parse_toml(&toml_a).expect("parse doc_a");
            let doc_b = parse_toml(&toml_b).expect("parse doc_b");

            // Property 1: Key reorder preserves BLAKE3 digest and canonical TOML identically.
            let digest_a = canonical_digest(&doc_a);
            let digest_b = canonical_digest(&doc_b);
            assert_eq!(
                digest_a, digest_b,
                "case {case}: key reorder changed digest"
            );

            let canon_a = canonicalize_toml(&doc_a);
            let canon_b = canonicalize_toml(&doc_b);
            assert_eq!(
                canon_a, canon_b,
                "case {case}: key reorder changed canonical TOML"
            );

            // Property 2: Canonicalization is strictly idempotent.
            let reparsed = parse_toml(&canon_a).expect("reparse canonical");
            assert_eq!(
                canonicalize_toml(&reparsed),
                canon_a,
                "case {case}: canonicalization not idempotent"
            );
            assert_eq!(canonical_digest(&reparsed), digest_a);

            // Property 3: Any field change alters the BLAKE3 digest.
            let mut mutated = toml_a.clone();
            mutated.push_str("extra_field = \"changed\"\n");
            let doc_mut = parse_toml(&mutated).expect("parse mutated");
            assert_ne!(
                canonical_digest(&doc_mut),
                digest_a,
                "case {case}: field change did not alter digest"
            );
        }
    }

    #[test]
    fn e2e_registries_harness_passes_clean_and_catches_all_planted_defects() {
        let sandbox = RegistrySandbox::clone_from(&real_repo_root(), "e2e-reg").expect("sandbox");
        let report = run_e2e_registries(sandbox.path()).expect("e2e:registries must succeed");
        assert_eq!(report.failed, 0, "steps: {:?}", report.steps);
        assert_eq!(report.passed, report.steps.len());
        assert!(report.steps.len() >= 11);
        let log_file = sandbox.path().join(&report.log_path);
        assert!(log_file.is_file(), "JSONL log must be written");
        let raw = fs::read_to_string(&log_file).expect("read jsonl");
        assert_eq!(raw.lines().count(), report.steps.len() + 1);
    }
}

#[cfg(test)]
mod lane_sink_matrix {
    use super::*;

    fn real_repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits directly under repo root")
            .to_path_buf()
    }

    fn write_stamped_matrix(sandbox: &RegistrySandbox, raw: &str) {
        let path = sandbox.path().join("registries/lane_sink_matrix.toml");
        let doc = parse_toml(raw).expect("mutated lane_sink_matrix.toml must still parse");
        let stamped = stamp_meta_digest(raw, &canonical_digest(&doc).to_hex());
        fs::write(&path, stamped).expect("write stamped lane_sink_matrix.toml");
    }

    fn replace_cell_block(raw: &str, cell_id: &str, replacement: &str) -> String {
        let needle = format!("[[cell]]\nid = \"{cell_id}\"");
        let start = raw
            .find(&needle)
            .unwrap_or_else(|| panic!("cell block '{cell_id}' not found"));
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

    #[test]
    fn clean_lane_sink_matrix_passes_check_and_compiles_224_cells() {
        let repo = real_repo_root();
        let report = check_registries(&repo).expect("clean repo passes check_registries");
        assert!(report.digests.contains_key("lane_sink_matrix.toml"));

        let compiled = compile_active_registries(&repo).expect("compile_active_registries");
        assert_eq!(compiled.lane_sink_matrix.len(), LANE_SINK_CELL_COUNT);
        let hist = compiled.lane_sink_matrix.histogram();
        assert_eq!(hist.total_cells, 224);
        assert_eq!(hist.by_class[&LaneClass::LBan].allowed, 0);
        assert_eq!(hist.by_class[&LaneClass::Pii].allowed, 0);
        assert_eq!(hist.by_class[&LaneClass::RiderBound].allowed, 0);
        assert_eq!(hist.by_sink[&SinkKind::PublicRelease].allowed, 0);
        assert_eq!(hist.by_sink[&SinkKind::UpstreamPatch].allowed, 0);
    }

    #[test]
    fn planted_missing_cell_is_refused() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "lsm-missing").expect("sandbox");
        let raw = fs::read_to_string(sandbox.path().join("registries/lane_sink_matrix.toml"))
            .expect("read");
        // Delete one explicit cell (223 cells remain).
        let mutated = replace_cell_block(&raw, "cell-RiderBound-upstream_patch-derived-read", "");
        write_stamped_matrix(&sandbox, &mutated);

        let errs = check_registries(sandbox.path()).expect_err("223 cells must be refused");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h9.cell.missing"
                    && e.file == "registries/lane_sink_matrix.toml"
                    && e.detail.contains("223")
            }),
            "expected h9.cell.missing, got {errs:?}"
        );
    }

    #[test]
    fn planted_duplicate_cell_is_refused() {
        let sandbox = RegistrySandbox::clone_from(&real_repo_root(), "lsm-dup").expect("sandbox");
        let mut raw = fs::read_to_string(sandbox.path().join("registries/lane_sink_matrix.toml"))
            .expect("read");
        raw.push_str(
            "\n[[cell]]\nid = \"cell-L-BAN-dup-extra\"\nclass = \"L-BAN\"\nsink = \"fixture\"\nencoding = \"raw\"\npath = \"read\"\nverdict = \"forbidden\"\nrefusal = 257\nplan_gap = false\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"\n",
        );
        write_stamped_matrix(&sandbox, &raw);

        let errs = check_registries(sandbox.path()).expect_err("duplicate cell must be refused");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h9.cell.duplicate"
                    && e.row_id == "cell-L-BAN-dup-extra"
                    && e.file == "registries/lane_sink_matrix.toml"
            }),
            "expected h9.cell.duplicate, got {errs:?}"
        );
    }

    #[test]
    fn planted_unknown_labels_are_refused() {
        let cases = [
            ("class", "class = \"L-BAN\"", "class = \"L-MYSTERY\""),
            (
                "sink",
                "sink = \"upstream_patch\"",
                "sink = \"slack_webhook\"",
            ),
            ("encoding", "encoding = \"raw\"", "encoding = \"encrypted\""),
            ("path", "path = \"read\"", "path = \"mutate\""),
            ("verdict", "verdict = \"forbidden\"", "verdict = \"maybe\""),
        ];

        for (label_name, from, to) in cases {
            let sandbox = RegistrySandbox::clone_from(
                &real_repo_root(),
                &format!("lsm-unknown-{label_name}"),
            )
            .expect("sandbox");
            let raw = fs::read_to_string(sandbox.path().join("registries/lane_sink_matrix.toml"))
                .expect("read");
            let needle = "[[cell]]\nid = \"cell-L-BAN-upstream_patch-raw-read\"";
            let start = raw.find(needle).expect("target cell");
            let tail = &raw[start..];
            let end_rel = tail.find("\n\n").unwrap_or(tail.len());
            let block = &raw[start..start + end_rel];
            let replaced_block = block.replacen(from, to, 1);
            assert_ne!(
                block, replaced_block,
                "replacement must modify {label_name}"
            );
            let mut mutated = String::with_capacity(raw.len());
            mutated.push_str(&raw[..start]);
            mutated.push_str(&replaced_block);
            mutated.push_str(&raw[start + end_rel..]);
            write_stamped_matrix(&sandbox, &mutated);

            let errs = check_registries(sandbox.path())
                .expect_err(&format!("unknown {label_name} must be refused"));
            assert!(
                errs.iter().any(|e| {
                    e.rule == "h9.label.unknown" && e.row_id == "cell-L-BAN-upstream_patch-raw-read"
                }),
                "case {label_name}: expected h9.label.unknown, got {errs:?}"
            );
        }
    }

    #[test]
    fn planted_non_exit_7_or_missing_refusal_is_refused() {
        // Case 1: Refusal 250 has exit 3 (not exit 7).
        let sb_exit3 =
            RegistrySandbox::clone_from(&real_repo_root(), "lsm-exit3").expect("sandbox");
        let raw = fs::read_to_string(sb_exit3.path().join("registries/lane_sink_matrix.toml"))
            .expect("read");
        let mutated = replace_cell_block(
            &raw,
            "cell-L-BAN-fixture-raw-read",
            "[[cell]]\nid = \"cell-L-BAN-fixture-raw-read\"\nclass = \"L-BAN\"\nsink = \"fixture\"\nencoding = \"raw\"\npath = \"read\"\nverdict = \"forbidden\"\nrefusal = 250\nplan_gap = false\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"",
        );
        write_stamped_matrix(&sb_exit3, &mutated);
        let errs = check_registries(sb_exit3.path()).expect_err("exit-3 refusal must fail");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h9.forbidden.refusal" && e.detail.contains("exit 3, expected exit 7")
            }),
            "expected exit-7 refusal error, got {errs:?}"
        );

        // Case 2: Forbidden cell missing refusal.
        let sb_miss =
            RegistrySandbox::clone_from(&real_repo_root(), "lsm-no-ref").expect("sandbox");
        let mutated2 = replace_cell_block(
            &raw,
            "cell-L-BAN-fixture-raw-read",
            "[[cell]]\nid = \"cell-L-BAN-fixture-raw-read\"\nclass = \"L-BAN\"\nsink = \"fixture\"\nencoding = \"raw\"\npath = \"read\"\nverdict = \"forbidden\"\nplan_gap = false\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"",
        );
        write_stamped_matrix(&sb_miss, &mutated2);
        let errs2 = check_registries(sb_miss.path()).expect_err("missing refusal must fail");
        assert!(
            errs2.iter().any(|e| e.rule == "h9.forbidden.refusal"),
            "expected h9.forbidden.refusal, got {errs2:?}"
        );
    }

    #[test]
    fn planted_allowed_without_valid_positive_control_is_refused() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "lsm-bad-pc").expect("sandbox");
        let raw = fs::read_to_string(sandbox.path().join("registries/lane_sink_matrix.toml"))
            .expect("read");
        let mutated = replace_cell_block(
            &raw,
            "cell-L-CORE-agent_context-derived-read",
            "[[cell]]\nid = \"cell-L-CORE-agent_context-derived-read\"\nclass = \"L-CORE\"\nsink = \"agent_context\"\nencoding = \"derived\"\npath = \"read\"\nverdict = \"allowed\"\npositive_control = \"pc-does-not-exist\"\nplan_gap = false\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"",
        );
        write_stamped_matrix(&sandbox, &mutated);

        let errs =
            check_registries(sandbox.path()).expect_err("unknown positive_control must fail");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h9.allowed.positive_control" && e.detail.contains("pc-does-not-exist")
            }),
            "expected h9.allowed.positive_control, got {errs:?}"
        );
    }

    #[test]
    fn planted_safety_violations_for_lban_riderbound_pii_lsup_raw_and_odr07_are_refused() {
        let cases = [
            (
                "lban",
                "cell-L-BAN-agent_context-derived-read",
                "L-BAN",
                "agent_context",
                "derived",
                "read",
                "h9.safety.never_allowed_class",
                "FDCARE-REF-257",
            ),
            (
                "riderbound",
                "cell-RiderBound-agent_context-derived-read",
                "RiderBound",
                "agent_context",
                "derived",
                "read",
                "h9.safety.never_allowed_class",
                "FDCARE-REF-259",
            ),
            (
                "pii",
                "cell-PII-agent_context-derived-read",
                "PII",
                "agent_context",
                "derived",
                "read",
                "h9.safety.never_allowed_class",
                "FDCARE-REF-258",
            ),
            (
                "lsup-raw",
                "cell-L-SUP-fixture-raw-read",
                "L-SUP",
                "fixture",
                "raw",
                "read",
                "h9.safety.lsup_raw_forbidden",
                "FDCARE-REF-255",
            ),
            (
                "lint-raw",
                "cell-L-INT-agent_context-raw-read",
                "L-INT",
                "agent_context",
                "raw",
                "read",
                "h9.safety.lint_raw_forbidden",
                "FDCARE-REF-256",
            ),
            (
                "odr07-public",
                "cell-L-CORE-public_release-derived-read",
                "L-CORE",
                "public_release",
                "derived",
                "read",
                "h9.safety.odr07_external_forbidden",
                "FDCARE-REF-259",
            ),
        ];

        for (tag, cell_id, cls, sink, enc, path, expected_rule, expected_code) in cases {
            let sandbox =
                RegistrySandbox::clone_from(&real_repo_root(), &format!("lsm-safe-{tag}"))
                    .expect("sandbox");
            let mut raw =
                fs::read_to_string(sandbox.path().join("registries/lane_sink_matrix.toml"))
                    .expect("read");
            let pc_id = format!("pc-planted-{tag}");
            let replacement = format!(
                "[[cell]]\nid = \"{cell_id}\"\nclass = \"{cls}\"\nsink = \"{sink}\"\nencoding = \"{enc}\"\npath = \"{path}\"\nverdict = \"allowed\"\npositive_control = \"{pc_id}\"\nplan_gap = false\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\""
            );
            raw = replace_cell_block(&raw, cell_id, &replacement);
            raw.push_str(&format!(
                "\n[[positive_control]]\nid = \"{pc_id}\"\nclass = \"{cls}\"\nsink = \"{sink}\"\nencoding = \"{enc}\"\npath = \"{path}\"\ndescription = \"planted negative\"\nsynthetic_payload = \"{{}}\"\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"\n"
            ));
            write_stamped_matrix(&sandbox, &raw);

            let errs =
                check_registries(sandbox.path()).expect_err(&format!("{tag} allowed must fail"));
            assert!(
                errs.iter().any(|e| {
                    e.rule == expected_rule && e.refusal_code == expected_code && e.exit_code == 7
                }),
                "case {tag}: expected {expected_rule}/{expected_code} (exit 7), got {errs:?}"
            );
        }
    }

    #[test]
    fn planted_plan_gap_defaulted_to_allowed_is_refused() {
        let sandbox =
            RegistrySandbox::clone_from(&real_repo_root(), "lsm-gap-allow").expect("sandbox");
        let mut raw = fs::read_to_string(sandbox.path().join("registries/lane_sink_matrix.toml"))
            .expect("read");
        let cell_id = "cell-L-CORE-fa_outbox-raw-read";
        let pc_id = "pc-planted-gap";
        let replacement = format!(
            "[[cell]]\nid = \"{cell_id}\"\nclass = \"L-CORE\"\nsink = \"fa_outbox\"\nencoding = \"raw\"\npath = \"read\"\nverdict = \"allowed\"\npositive_control = \"{pc_id}\"\nplan_gap = true\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\""
        );
        raw = replace_cell_block(&raw, cell_id, &replacement);
        raw.push_str(&format!(
            "\n[[positive_control]]\nid = \"{pc_id}\"\nclass = \"L-CORE\"\nsink = \"fa_outbox\"\nencoding = \"raw\"\npath = \"read\"\ndescription = \"planted gap\"\nsynthetic_payload = \"{{}}\"\nanchors = [\"App.H.9\"]\nstatus = \"active\"\nmilestone = \"M0\"\n"
        ));
        write_stamped_matrix(&sandbox, &raw);

        let errs = check_registries(sandbox.path()).expect_err("plan_gap=true allowed must fail");
        assert!(
            errs.iter()
                .any(|e| e.rule == "h9.plan_gap.must_forbid" && e.exit_code == 7),
            "expected h9.plan_gap.must_forbid, got {errs:?}"
        );
    }

    #[test]
    fn protected_by_codeowners_and_unchanged_by_verbs_or_generator() {
        let repo = real_repo_root();
        assert!(is_protected_registry("lane_sink_matrix.toml"));

        // Removing CODEOWNERS line for lane_sink_matrix.toml fails check_registry_owners.
        let sb_owner = RegistrySandbox::clone_from(&repo, "lsm-codeowners").expect("sandbox");
        let co_path = sb_owner.path().join(".github/CODEOWNERS");
        let orig_co = fs::read_to_string(&co_path).expect("read CODEOWNERS");
        let stripped_co = orig_co
            .lines()
            .filter(|l| !l.contains("lane_sink_matrix.toml"))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        fs::write(&co_path, stripped_co).expect("write CODEOWNERS");
        let errs =
            check_registry_owners(sb_owner.path()).expect_err("missing CODEOWNERS must fail");
        assert!(
            errs.iter().any(|e| {
                e.rule == "h1.protected.codeowners" && e.file.contains("lane_sink_matrix.toml")
            }),
            "expected h1.protected.codeowners for lane_sink_matrix.toml, got {errs:?}"
        );

        // Generator, digest, and check leave registries/lane_sink_matrix.toml byte-identical.
        let sb_ops = RegistrySandbox::clone_from(&repo, "lsm-immutable").expect("sandbox");
        let matrix_path = sb_ops.path().join("registries/lane_sink_matrix.toml");
        let before = fs::read(&matrix_path).expect("read before");
        check_registries(sb_ops.path()).expect("check_registries");
        digest_registries(sb_ops.path(), Some("lane_sink_matrix.toml")).expect("digest");
        generate_registries(sb_ops.path(), true).expect("generate_registries approved");
        let after = fs::read(&matrix_path).expect("read after");
        assert_eq!(
            before, after,
            "lane_sink_matrix.toml must remain byte-identical"
        );

        // No active verb in registries/verbs.toml mutates protected registries. Agents may
        // "register and score forecasts through §10's verbs" and MUST NOT modify
        // lane_sink_matrix.toml (P5B §32 agent permissions), so the only admitted non-read kind
        // is a `prepare` verb in the `forecast` cluster whose worlds are Sim only; every other
        // active verb is `read` or `explain`.
        let compiled = compile_active_registries(&repo).expect("compile");
        let verbs_raw =
            fs::read_to_string(repo.join("registries/verbs.toml")).expect("read verbs.toml");
        let verbs_doc = parse_toml(&verbs_raw).expect("parse verbs.toml");
        let rows: BTreeMap<&str, &BTreeMap<String, TomlValue>> = verbs_doc
            .get("verb")
            .and_then(TomlValue::as_array)
            .expect("verbs.toml [[verb]] rows")
            .iter()
            .filter_map(TomlValue::as_table)
            .filter_map(|t| Some((t.get("id")?.as_str()?, t)))
            .collect();
        let admitted = |kind: &str, cluster: Option<&str>, worlds: &[&str]| {
            kind == "read"
                || kind == "explain"
                || (kind == "prepare"
                    && cluster == Some("forecast")
                    && !worlds.is_empty()
                    && worlds.iter().all(|w| *w == "sim"))
        };
        for verb in &compiled.verbs {
            let row = rows
                .get(verb.id.as_str())
                .expect("compiled verb has a verbs.toml row");
            let cluster = row.get("cluster").and_then(TomlValue::as_str);
            let worlds: Vec<&str> = row
                .get("worlds")
                .and_then(TomlValue::as_array)
                .map(|ws| ws.iter().filter_map(TomlValue::as_str).collect())
                .unwrap_or_default();
            assert!(
                admitted(&verb.kind, cluster, &worlds),
                "M0 verb '{}' has mutating kind '{}' (cluster {cluster:?}, worlds {worlds:?}); only Sim-only forecast \
                 `prepare` verbs are admitted and protected lane_sink_matrix must never be mutated by a verb",
                verb.name,
                verb.kind
            );
        }
        // Planted negatives: any other mutating shape is refused.
        for (kind, cluster, worlds) in [
            ("prepare", Some("forecast"), &["sim", "real"][..]),
            ("prepare", Some("forecast"), &[][..]),
            ("prepare", Some("data"), &["sim"][..]),
            ("execute", Some("forecast"), &["sim"][..]),
            ("plan", Some("forecast"), &["sim"][..]),
        ] {
            assert!(
                !admitted(kind, cluster, worlds),
                "{kind} {cluster:?} {worlds:?} must not be admitted"
            );
        }
    }
}
