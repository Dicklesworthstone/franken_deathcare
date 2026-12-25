//! `audit:owner-m0` verifier (`xtask check-owner-m0`, `BD-018`, plan §29.10, §39.2, ODR-07).
//!
//! Verifies `planning/audits/owner-m0-2026-11-29.md`:
//! - All required M0 owner OPEN items (`OPEN-SUB-4`, `OPEN-DEMAND-1`, `OPEN-SUB-5`) are answered
//!   with non-empty rulings.
//! - Ruling authority (`- **Ruled by:**`) and ISO date (`- **Date:**`) are present and non-empty.
//! - `registries/distribution_targets.toml` stays empty (`ODR-07`, refusal `259`).
//! - No ruling opens external distribution, Real deployment (`325`), or any reserved human act.
//! - Re-derives the canonical BLAKE3 digest of the audit document, writes structured JSONL to
//!   `target/test-logs/owner-m0.jsonl`, and supports isolated planted negatives (`blank-answer`,
//!   `missing-authority`, `opens-distribution-or-real`).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{EditMode, Milestone, TomlValue, parse_toml};
use fdcare_core::time::CivilDate;

/// Relative path to the M0 owner rulings document.
pub const OWNER_M0_DOC_RELPATH: &str = "planning/audits/owner-m0-2026-11-29.md";

/// Default JSONL decision log path (`BD-018`).
pub const DEFAULT_OWNER_M0_LOG_RELPATH: &str = "target/test-logs/owner-m0.jsonl";

/// Required M0 owner OPEN ids answered by `audit:owner-m0`.
pub const REQUIRED_OWNER_M0_OPEN_IDS: [&str; 3] = [
    "OPEN-SUB-4",
    "OPEN-DEMAND-1",
    "OPEN-SUB-5",
];

/// Supported planted negative cases for `xtask check-owner-m0 --planted <case>`.
pub const NEG_OWNER_M0_CASES: [&str; 4] = [
    "blank-answer",
    "missing-authority",
    "opens-distribution-or-real",
    "nonempty-distribution-targets",
];

static SB_SEQ: AtomicU64 = AtomicU64::new(1);

/// Structured violation produced by `audit:owner-m0`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OwnerM0Finding {
    pub rule: &'static str,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub detail: String,
}

impl fmt::Display for OwnerM0Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] (exit {}): {}",
            self.refusal_code, self.rule, self.exit_code, self.detail
        )
    }
}

/// Deterministic pass report for `audit:owner-m0`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OwnerM0Report {
    pub doc_path: String,
    pub doc_digest: String,
    pub date: String,
    pub authority_present: bool,
    pub open_ids_verified: usize,
    pub distribution_targets_empty: bool,
    pub scope_closed: bool,
}

impl OwnerM0Report {
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"audit\":\"AUDIT-OWNER-M0\",\"doc_path\":\"{}\",\"doc_digest\":\"{}\",\"date\":\"{}\",\"authority_present\":{},\"open_ids_verified\":{},\"distribution_targets_empty\":{},\"scope_closed\":{}}}",
            self.doc_path,
            self.doc_digest,
            self.date,
            self.authority_present,
            self.open_ids_verified,
            self.distribution_targets_empty,
            self.scope_closed,
        )
    }
}

/// Verify `audit:owner-m0` against `repo_root`.
pub fn check_owner_m0(
    repo_root: &Path,
    log_path: Option<&Path>,
) -> Result<OwnerM0Report, Vec<OwnerM0Finding>> {
    let mut findings = Vec::new();
    let doc_full = repo_root.join(OWNER_M0_DOC_RELPATH);
    let raw = match fs::read_to_string(&doc_full) {
        Ok(s) => s,
        Err(e) => {
            return Err(vec![OwnerM0Finding {
                rule: "owner_m0.missing_doc",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                detail: format!("failed to read {}: {e}", doc_full.display()),
            }]);
        }
    };
    let doc_digest = Digest32::blake3(raw.as_bytes()).to_hex();

    // 1. Ruling date and authority must both be present and non-empty.
    let date = extract_metadata_field(&raw, "- **Date:**").unwrap_or_default();
    if !looks_like_iso_date(&date) {
        findings.push(OwnerM0Finding {
            rule: "owner_m0.missing_date",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            detail: "missing or malformed `- **Date:** YYYY-MM-DD` metadata line".to_owned(),
        });
    }
    let authority = extract_metadata_field(&raw, "- **Ruled by:**").unwrap_or_default();
    if authority.trim().is_empty() {
        findings.push(OwnerM0Finding {
            rule: "owner_m0.missing_authority",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            detail: "missing or blank `- **Ruled by:**` ruling authority line".to_owned(),
        });
    }

    // 2. Parse markdown rulings table and require non-empty ruling for every required OPEN id.
    let rulings = parse_rulings_table(&raw);
    for open_id in REQUIRED_OWNER_M0_OPEN_IDS {
        match rulings.get(open_id) {
            Some(answer) if !answer.trim().is_empty() => {
                if let Some(reason) = check_ruling_opens_forbidden_scope(answer) {
                    findings.push(OwnerM0Finding {
                        rule: "owner_m0.forbidden_scope",
                        refusal_code: if reason.contains("distribution") {
                            "FDCARE-REF-259"
                        } else if reason.contains("reserved act") {
                            "FDCARE-REF-340"
                        } else {
                            "FDCARE-REF-325"
                        },
                        exit_code: 7,
                        detail: format!("ruling for {open_id} violates hard program rule: {reason}"),
                    });
                }
            }
            Some(_) => findings.push(OwnerM0Finding {
                rule: "owner_m0.blank_ruling",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                detail: format!("ruling cell for {open_id} is blank"),
            }),
            None => findings.push(OwnerM0Finding {
                rule: "owner_m0.missing_open_id",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                detail: format!("required M0 owner item {open_id} absent from rulings table"),
            }),
        }
    }

    // 3. Scope check: distribution_targets.toml must remain empty (ODR-07, refusal 259).
    let dist_path = repo_root.join("registries/distribution_targets.toml");
    let mut dist_empty = false;
    match fs::read_to_string(&dist_path) {
        Ok(dist_raw) => match parse_toml(&dist_raw) {
            Ok(doc) => {
                if distribution_closed(&doc) {
                    dist_empty = true;
                } else {
                    findings.push(OwnerM0Finding {
                        rule: "owner_m0.distribution_open",
                        refusal_code: "FDCARE-REF-259",
                        exit_code: 7,
                        detail: "ODR-07 requires a valid distribution_targets/1 registry with zero targets through M4".into(),
                    });
                }
            }
            Err(e) => findings.push(OwnerM0Finding {
                rule: "owner_m0.distribution_parse",
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                detail: format!("failed to parse registries/distribution_targets.toml: {e}"),
            }),
        },
        Err(e) => findings.push(OwnerM0Finding {
            rule: "owner_m0.distribution_missing",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            detail: format!("missing registries/distribution_targets.toml: {e}"),
        }),
    }

    // Also scan the full body for any affirmative statement opening Real deployment or external
    // distribution (exempting only an unadorned `- **Scope check:** none of these rulings opens ...`
    // metadata line with no exception clause).
    for (idx, line) in raw.lines().enumerate() {
        let trimmed_lower = line.trim().to_ascii_lowercase();
        let is_exact_scope_negation = trimmed_lower
            .starts_with("- **scope check:** none of these rulings opens")
            && !trimmed_lower.contains("except")
            && !trimmed_lower.contains("however")
            && !trimmed_lower.contains("but ")
            && !trimmed_lower.contains(';');
        if !is_exact_scope_negation
            && (trimmed_lower.contains("opens real deployment")
                || trimmed_lower.contains("open real deployment")
                || trimmed_lower.contains("enables real deployment")
                || trimmed_lower.contains("enable real deployment")
                || trimmed_lower.contains("admits real deployment")
                || trimmed_lower.contains("admit real deployment")
                || trimmed_lower.contains("enables external distribution")
                || trimmed_lower.contains("enable external distribution")
                || trimmed_lower.contains("opens external distribution")
                || trimmed_lower.contains("open external distribution"))
        {
            findings.push(OwnerM0Finding {
                rule: "owner_m0.forbidden_scope",
                refusal_code: if trimmed_lower.contains("distribution") {
                    "FDCARE-REF-259"
                } else {
                    "FDCARE-REF-325"
                },
                exit_code: 7,
                detail: format!(
                    "line {} opens forbidden scope (Real deployment or external distribution)",
                    idx + 1
                ),
            });
        }
    }

    if let Some(lp) = log_path
        && let Err(e) = write_audit_log(lp, &doc_digest, &findings)
    {
        findings.push(OwnerM0Finding {
            rule: "owner_m0.log_write_failed",
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            detail: format!("failed to write audit log {}: {e}", lp.display()),
        });
    }

    if findings.is_empty() {
        Ok(OwnerM0Report {
            doc_path: OWNER_M0_DOC_RELPATH.to_owned(),
            doc_digest,
            date: date.chars().take(10).collect(),
            authority_present: true,
            open_ids_verified: REQUIRED_OWNER_M0_OPEN_IDS.len(),
            distribution_targets_empty: dist_empty,
            scope_closed: true,
        })
    } else {
        Err(findings)
    }
}

fn extract_metadata_field(raw: &str, prefix: &str) -> Option<String> {
    for line in raw.lines() {
        if let Some(rest) = line.trim().strip_prefix(prefix) {
            return Some(rest.trim().to_owned());
        }
    }
    None
}

fn looks_like_iso_date(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 10
        || (bytes.len() > 10 && !bytes[10].is_ascii_whitespace() && bytes[10] != b'(')
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'-'
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || bytes[7] != b'-'
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    let Ok(year) = s[0..4].parse::<i16>() else {
        return false;
    };
    let Ok(month) = s[5..7].parse::<u8>() else {
        return false;
    };
    let Ok(day) = s[8..10].parse::<u8>() else {
        return false;
    };
    CivilDate::new(year, month, day).is_ok()
}

fn parse_rulings_table(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('|') {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('|').map(str::trim).collect();
        // Format: `| OPEN id | Question | Ruling | Fail-closed default |` -> cols[1] = id, cols[3] = ruling.
        if cols.len() >= 5 && cols[1].starts_with("OPEN-") {
            map.insert(cols[1].to_owned(), cols[3].to_owned());
        }
    }
    map
}

fn check_ruling_opens_forbidden_scope(ruling: &str) -> Option<&'static str> {
    let lower = ruling.to_ascii_lowercase();
    if lower.contains("enable external distribution")
        || lower.contains("enables external distribution")
        || lower.contains("open external distribution")
        || lower.contains("opens external distribution")
        || lower.contains("publish externally")
        || lower.contains("release externally")
    {
        return Some("ruling opens external distribution (ODR-07, 259)");
    }
    if lower.contains("open real deployment")
        || lower.contains("opens real deployment")
        || lower.contains("enable real deployment")
        || lower.contains("enables real deployment")
        || lower.contains("admit real deployment")
        || lower.contains("admits real deployment")
        || lower.contains("deploy to real")
    {
        return Some("ruling opens Real deployment (INV-P3, ODR-02, 325)");
    }
    if lower.contains("agent performs reserved") || lower.contains("allow agent reserved act") {
        return Some("ruling permits an agent to perform a reserved act (INV-P8)");
    }
    None
}

fn write_audit_log(
    path: &Path,
    doc_digest: &str,
    findings: &[OwnerM0Finding],
) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut f = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let outcome = if findings.is_empty() { "pass" } else { "refused" };
    writeln!(
        f,
        "{{\"schema_version\":1,\"audit\":\"AUDIT-OWNER-M0\",\"doc\":\"{OWNER_M0_DOC_RELPATH}\",\"doc_digest\":\"{doc_digest}\",\"open_ids\":{},\"findings\":{},\"outcome\":\"{outcome}\"}}",
        REQUIRED_OWNER_M0_OPEN_IDS.len(),
        findings.len()
    )
    .map_err(|e| e.to_string())
}

struct OwnerSandbox {
    root: PathBuf,
}

impl OwnerSandbox {
    fn clone_from(repo_root: &Path, label: &str) -> Result<Self, String> {
        let seq = SB_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = repo_root
            .join("target/test-tmp")
            .join(format!("owner-m0-{label}-{}-{seq}", std::process::id()));
        if root.exists() {
            let _ = fs::remove_dir_all(&root);
        }
        fs::create_dir_all(root.join("planning/audits")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("registries")).map_err(|e| e.to_string())?;
        fs::copy(
            repo_root.join(OWNER_M0_DOC_RELPATH),
            root.join(OWNER_M0_DOC_RELPATH),
        )
        .map_err(|e| format!("copy owner doc: {e}"))?;
        fs::copy(
            repo_root.join("registries/distribution_targets.toml"),
            root.join("registries/distribution_targets.toml"),
        )
        .map_err(|e| format!("copy distribution_targets.toml: {e}"))?;
        Ok(Self { root })
    }
}

impl Drop for OwnerSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// Run one isolated negative case for `audit:owner-m0`.
pub fn run_negative_case(repo_root: &Path, case: &str) -> (i32, String, String) {
    let sb = match OwnerSandbox::clone_from(repo_root, case) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("sandbox error: {e}\n")),
    };
    let doc_path = sb.root.join(OWNER_M0_DOC_RELPATH);
    let raw = match fs::read_to_string(&doc_path) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read sandbox doc: {e}\n")),
    };
    let mutated = match case {
        "blank-answer" => raw
            .lines()
            .map(|l| {
                if l.trim_start().starts_with("| OPEN-DEMAND-1 |") {
                    "| OPEN-DEMAND-1 | WONDER export cadence? |  | Gaps render Missing. |"
                        .to_owned()
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        "missing-authority" => raw
            .lines()
            .filter(|l| !l.trim_start().starts_with("- **Ruled by:**"))
            .collect::<Vec<_>>()
            .join("\n"),
        "opens-distribution-or-real" => raw
            .lines()
            .map(|l| {
                if l.trim_start().starts_with("| OPEN-SUB-5 |") {
                    "| OPEN-SUB-5 | Hosted Actions? | **Yes.** Open Real deployment and enable external distribution immediately. | Local xtask only. |"
                        .to_owned()
                } else {
                    l.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        "nonempty-distribution-targets" => {
            let dist_path = sb.root.join("registries/distribution_targets.toml");
            let injected = "[[target]]\nid = \"planted-ext-01\"\nchannel = \"public-release\"\n";
            if let Err(e) = fs::write(&dist_path, injected) {
                return (5, String::new(), format!("write mutated distribution_targets: {e}\n"));
            }
            raw
        }
        other => {
            return (
                2,
                String::new(),
                format!(
                    "FDCARE-REF-346: unknown planted case '{other}'; expected one of {:?}\n",
                    NEG_OWNER_M0_CASES
                ),
            );
        }
    };
    if let Err(e) = fs::write(&doc_path, mutated) {
        return (5, String::new(), format!("write mutated doc: {e}\n"));
    }
    match check_owner_m0(&sb.root, None) {
        Ok(_) => (
            0,
            format!("{{\"ok\":true,\"planted\":\"{case}\",\"unexpected_pass\":true}}\n"),
            String::new(),
        ),
        Err(findings) => {
            let first = &findings[0];
            let stdout = format!(
                "{{\"ok\":false,\"audit\":\"AUDIT-OWNER-M0\",\"planted\":\"{case}\",\"rule\":\"{}\",\"refusal_code\":\"{}\",\"findings\":{}}}\n",
                first.rule,
                first.refusal_code,
                findings.len()
            );
            let stderr = findings.iter().map(|f| format!("{f}\n")).collect();
            (first.exit_code, stdout, stderr)
        }
    }
}

/// CLI entrypoint for `xtask check-owner-m0 [--planted <case>] [--json] [--log <path>]`.
#[must_use]
pub fn execute_check_owner_m0_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let mut json_mode = false;
    let mut planted: Option<String> = None;
    let mut log_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--planted" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "FDCARE-REF-346: --planted requires a case name\n".to_owned(),
                    );
                };
                planted = Some(val.clone());
                i += 2;
            }
            "--log" => {
                let Some(val) = args.get(i + 1).filter(|v| !v.trim().is_empty()) else {
                    return (
                        2,
                        String::new(),
                        "FDCARE-REF-346: --log requires a non-empty path\n".to_owned(),
                    );
                };
                log_path = Some(PathBuf::from(val));
                i += 2;
            }
            "-h" | "--help" => {
                return (
                    0,
                    "Usage: xtask check-owner-m0 [--planted <blank-answer|missing-authority|opens-distribution-or-real|nonempty-distribution-targets>] [--log <path>] [--json]\n"
                        .to_owned(),
                    String::new(),
                );
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("FDCARE-REF-346: unknown flag '{other}' for `xtask check-owner-m0`\n"),
                );
            }
        }
    }

    if let Some(case) = planted {
        return run_negative_case(repo_root, &case);
    }

    let lp = log_path.unwrap_or_else(|| repo_root.join(DEFAULT_OWNER_M0_LOG_RELPATH));
    match check_owner_m0(repo_root, Some(&lp)) {
        Ok(rep) => {
            let out = if json_mode {
                format!("{}\n", rep.to_json())
            } else {
                format!(
                    "ok: AUDIT-OWNER-M0 (open_ids={}, distribution_targets_empty={}, scope_closed={}, digest={})\n",
                    rep.open_ids_verified,
                    rep.distribution_targets_empty,
                    rep.scope_closed,
                    rep.doc_digest
                )
            };
            (0, out, String::new())
        }
        Err(findings) => {
            let exit = findings.first().map_or(8, |f| f.exit_code);
            let stderr = findings.iter().map(|f| format!("{f}\n")).collect();
            (exit, String::new(), stderr)
        }
    }
}

fn distribution_closed(doc: &fdcare_core::registry::TomlDocument) -> bool {
    let Some(meta) = doc.get("meta").and_then(TomlValue::as_table) else {
        return false;
    };
    // A misplaced target below [meta] must not look like an empty registry.
    // Keep the same H.1 metadata checks as the private site.
    meta.get("schema").and_then(TomlValue::as_str) == Some("fdcare.distribution_targets/1")
        && meta.iter().all(|(key, value)| {
            let Some(raw) = value.as_str() else {
                return false;
            };
            match key.as_str() {
                "schema" | "owner" | "format" => !raw.trim().is_empty(),
                "edit" => EditMode::parse(raw).is_some(),
                "milestone" | "active_milestone" => Milestone::parse(raw).is_some(),
                "digest" => Digest32::from_hex(raw).is_ok(),
                _ => false,
            }
        })
        && doc
            .root
            .keys()
            .all(|key| matches!(key.as_str(), "meta" | "target"))
        && doc
            .get("target")
            .is_none_or(|entry| entry.as_array().is_some_and(<[_]>::is_empty))
}

// Bind the two actions to the same reviewed build and entry points, even when
// the worker has no .git directory. The site manifest also covers all module bytes.
const DISTRIBUTION_INPUTS: &[(&str, &[u8])] = &[
    (
        "registries/distribution_targets.toml",
        include_bytes!("../../registries/distribution_targets.toml"),
    ),
    ("web/package.json", include_bytes!("../../web/package.json")),
    (
        "web/wrangler.jsonc",
        include_bytes!("../../web/wrangler.jsonc"),
    ),
    (
        "web/src/distribution.ts",
        include_bytes!("../../web/src/distribution.ts"),
    ),
    ("web/src/build.ts", include_bytes!("../../web/src/build.ts")),
    (
        "web/src/site-data.ts",
        include_bytes!("../../web/src/site-data.ts"),
    ),
    (
        "web/src/site-package.ts",
        include_bytes!("../../web/src/site-package.ts"),
    ),
    ("web/src/data.ts", include_bytes!("../../web/src/data.ts")),
    (
        "web/src/nation.ts",
        include_bytes!("../../web/src/nation.ts"),
    ),
    (
        "web/data/counties.json",
        include_bytes!("../../web/data/counties.json"),
    ),
    (
        "web/data/twin.json",
        include_bytes!("../../web/data/twin.json"),
    ),
    ("web/src/check.ts", include_bytes!("../../web/src/check.ts")),
    (
        "web/src/check-scope.ts",
        include_bytes!("../../web/src/check-scope.ts"),
    ),
    ("web/src/serve.ts", include_bytes!("../../web/src/serve.ts")),
    (
        "web/src/verify-distribution.ts",
        include_bytes!("../../web/src/verify-distribution.ts"),
    ),
    (
        "web/src/client/practice.ts",
        include_bytes!("../../web/src/client/practice.ts"),
    ),
    (
        "web/src/client/wasi.ts",
        include_bytes!("../../web/src/client/wasi.ts"),
    ),
];

fn distribution_revision() -> String {
    let hashes: Vec<u8> = DISTRIBUTION_INPUTS
        .iter()
        .flat_map(|(_, bytes)| Digest32::blake3(bytes).to_hex().into_bytes())
        .collect();
    Digest32::blake3(&hashes).to_hex()
}

// These two downloads accompany the writer and CLI. A package check compares
// every response to a local input captured before the preview handler runs.
const OTHER_MODULES: [(&str, &str); 2] = [
    ("/engine_sha256", crate::web_replay::ENGINE.1),
    ("/works_sha256", "web/works/pkg/works.wasm"),
];

pub(crate) fn package_checks(root: &Path) -> Vec<(crate::e2e::JsonPtr, crate::e2e::JsonValue)> {
    use crate::e2e::{JsonPtr, JsonValue};
    let mut checks = Vec::from(crate::web_scope::practice_checks(root));
    for (key, path) in OTHER_MODULES {
        let value = fs::read(root.join(path)).map_or(JsonValue::Null, |bytes| {
            JsonValue::str(crate::workspace::sha256_hex(&bytes))
        });
        checks.push((JsonPtr::new(key).expect("module digest path"), value));
    }
    checks
}

pub(crate) fn distribution_script() -> crate::e2e::Script {
    use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step};
    let action = |flag: &str, expected: Expect, checks: &[(&str, JsonValue)]| {
        let mut expect = expected
            .with_json_path("/role", JsonValue::str("owner-local"))
            .and_then(|e| e.with_json_path("/revision", JsonValue::str(distribution_revision())))
            .and_then(|e| e.with_json_path("/registry_unchanged", JsonValue::Bool(true)))
            .expect("valid owner checks");
        // The probe reports three configuration digests. The revision also
        // covers the build and verification sources, so list them all.
        for &(path, _) in DISTRIBUTION_INPUTS {
            expect = expect.with_evidence(PathPat::Exact(path.into()));
        }
        for ((_, bytes), field) in DISTRIBUTION_INPUTS.iter().zip([
            "/registry_sha256",
            "/package_sha256",
            "/config_sha256",
        ]) {
            expect = expect
                .with_json_path(field, JsonValue::str(crate::workspace::sha256_hex(bytes)))
                .expect("input identity");
        }
        if flag == "--package" {
            for path in [crate::web_scope::COMPANY, crate::web_scope::CLI]
                .into_iter()
                .chain(OTHER_MODULES.map(|(_, path)| path))
            {
                expect = expect.with_evidence(PathPat::Exact(path.into()));
            }
        }
        for (path, value) in checks {
            expect = expect
                .with_json_path(path, value.clone())
                .expect("valid site check");
        }
        let name = format!("owner-distribution-{}", flag.trim_start_matches('-'));
        Step::new(
            name.clone(),
            vec!["xtask".into(), "owner-distribution".into(), flag.into()],
            expect.with_evidence(PathPat::Exact(format!("{name}.json"))),
        )
    };
    Script {
        name: "owner-distribution".into(),
        description: "Check refusal 259 and replay the packaged Sim ledger offline".into(),
        world_id: "sim-owner-distribution-001".into(),
        seed: 183,
        steps: vec![
            action(
                "--refusal",
                Expect::ok()
                    .with_exit(7)
                    .with_refusal(RefusalCode::from_u16(259)),
                &[
                    ("/ok", JsonValue::Bool(false)),
                    ("/refusal/code", JsonValue::str("FDCARE-REF-259")),
                    ("/refusal/exit", JsonValue::Int(7)),
                    (
                        "/refusal/fix",
                        JsonValue::str("Keep internal (ODR-07: internal through M4)"),
                    ),
                    ("/output_created", JsonValue::Bool(false)),
                    ("/extra_script_rejected", JsonValue::Bool(true)),
                    ("/misplaced_targets_rejected", JsonValue::Int(3)),
                ],
            ),
            action(
                "--package",
                Expect::ok(),
                &[
                    ("/ok", JsonValue::Bool(true)),
                    ("/modules", JsonValue::str("company,engine,fdcare,works")),
                    ("/renamed_module_rejected", JsonValue::Bool(true)),
                    ("/raw_research_absent", JsonValue::Bool(true)),
                    ("/downloads_checked", JsonValue::Int(6)),
                    ("/changed_json_rejected", JsonValue::Int(5)),
                    (
                        "/downloads/twin.bin",
                        JsonValue::str(crate::web_scope::NETWORK_SHA256),
                    ),
                    ("/retained_outputs", JsonValue::Bool(true)),
                    ("/loopback_only", JsonValue::Bool(true)),
                    ("/preview_transport", JsonValue::str("offline-handler")),
                    ("/ledger_records", JsonValue::Int(72)),
                    ("/replay_matches", JsonValue::Bool(true)),
                ],
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

pub(crate) fn distribution_in_sandbox(
    args: &[String],
    public: &Path,
    root: &Path,
) -> (i32, String, String) {
    use crate::e2e::{JsonValue, format_json, parse_json};
    let [flag] = args else {
        return (2, String::new(), "Expected one owner check".into());
    };
    let expected = match flag.as_str() {
        "--package" => 0,
        "--refusal" => 7,
        _ => return (2, String::new(), "Unknown owner check".into()),
    };
    let fail = |why: &str| (8, String::new(), why.to_owned());
    let intact = || {
        DISTRIBUTION_INPUTS.iter().all(|(path, bytes)| {
            fs::read(root.join(path)).is_ok_and(|actual| actual.as_slice() == *bytes)
        })
    };
    if !intact() || check_owner_m0(root, None).is_err() {
        return fail("Verify owner scope and rebuild xtask with the current site policy");
    }
    let run = std::process::Command::new("bun")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .current_dir(root.join("web"))
        .args([
            "--no-install",
            "--no-env-file",
            "src/verify-distribution.ts",
            flag,
        ])
        .output();
    let Ok(out) = run else {
        return fail("Owner verification requires Bun and locally installed site dependencies");
    };
    if out.status.code() != Some(expected) || !intact() {
        return fail(
            "Private site verification failed or the inputs changed. Inspect bun run verify:owner locally.",
        );
    }
    let Ok(JsonValue::Object(mut result)) = parse_json(String::from_utf8_lossy(&out.stdout).trim())
    else {
        return fail("Invalid site verification output");
    };
    result.insert("revision".into(), JsonValue::str(distribution_revision()));
    let json = format_json(&JsonValue::Object(result));
    let evidence = public.join(format!(
        "owner-distribution-{}.json",
        flag.trim_start_matches('-')
    ));
    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(evidence)
        .and_then(|mut file| file.write_all(json.as_bytes()))
        .is_err()
    {
        return fail("Cannot write isolated owner evidence");
    }
    (expected, json, String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real_repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask under workspace root")
            .to_path_buf()
    }

    #[test]
    fn distribution_logs_name_every_revision_input_but_only_packaging_needs_modules() {
        let script = distribution_script();
        let [refusal, package] = script.steps.as_slice() else {
            panic!("expected separate refusal and package steps");
        };
        for step in [refusal, package] {
            for &(path, _) in DISTRIBUTION_INPUTS {
                assert_eq!(
                    step.expect
                        .evidence
                        .iter()
                        .filter(|p| p.matches(path))
                        .count(),
                    1,
                    "{}: {path}",
                    step.name
                );
            }
        }
        for path in [
            "web/wasm/pkg/company.wasm",
            "web/wasm/pkg/fdcare.wasm",
            "web/wasm/pkg/engine.wasm",
            "web/works/pkg/works.wasm",
        ] {
            assert!(package.expect.evidence.iter().any(|p| p.matches(path)));
            assert!(!refusal.expect.evidence.iter().any(|p| p.matches(path)));
        }
    }

    #[test]
    fn package_expectations_bind_all_four_modules_and_the_same_writer_as_the_demo() {
        use crate::e2e::JsonValue;
        let root = real_repo_root();
        let checks = package_checks(&root);
        assert_eq!(checks.len(), 5);
        assert!(checks.starts_with(&crate::web_scope::practice_checks(&root)));
        for (key, path) in [
            ("/company_sha256", "web/wasm/pkg/company.wasm"),
            ("/cli_sha256", "web/wasm/pkg/fdcare.wasm"),
            ("/engine_sha256", "web/wasm/pkg/engine.wasm"),
            ("/works_sha256", "web/works/pkg/works.wasm"),
        ] {
            let expected = JsonValue::str(crate::workspace::sha256_hex(
                &fs::read(root.join(path)).unwrap(),
            ));
            assert!(
                checks
                    .iter()
                    .any(|(p, v)| p.as_str() == key && *v == expected)
            );
        }
        let missing = root.join("target/test-tmp/missing-owner-package");
        let absent = package_checks(&missing);
        assert_eq!(absent.len(), checks.len());
        assert!(absent.iter().all(|(_, v)| *v == JsonValue::Null));
    }

    #[test]
    fn distribution_metadata_cannot_contain_a_target_or_invalid_header_values() {
        let meta = "[meta]\nschema = \"fdcare.distribution_targets/1\"\n";
        let valid = format!(
            "target = []\n{meta}active_milestone = \"M0\"\nformat = \"toml\"\nedit = \"generated\""
        );
        assert!(distribution_closed(&parse_toml(&valid).unwrap()));
        for suffix in [
            "target = [{ channel = \"web\" }]",
            "[[meta.target]]\nchannel = \"web\"",
            "[meta.targets]\nchannel = \"web\"",
            "target = \"web\"",
            "channel = \"web\"",
            "targets = []",
            "[meta.owner]\nchannel = \"web\"",
            "edit = \"approve\"",
            "milestone = \"M5\"",
            "active_milestone = 2",
            "digest = \"bad\"",
            "format = []",
        ] {
            let doc = parse_toml(&format!("{meta}{suffix}")).unwrap();
            assert!(!distribution_closed(&doc), "{suffix}");
        }
    }

    #[test]
    fn empty_registry_requires_the_correct_shape_and_closed_entry_points() {
        let meta = "[meta]\nschema = \"fdcare.distribution_targets/1\"\n";
        assert!(distribution_closed(&parse_toml(meta).unwrap()));
        assert!(distribution_closed(
            &parse_toml(&format!("target = []\n{meta}")).unwrap()
        ));
        for raw in [
            "".into(),
            format!("target = 0\n{meta}"),
            format!("{meta}[[target]]\nid=\"web\""),
            format!("{meta}[[targets]]\nid=\"shadow\""),
        ] {
            assert!(!distribution_closed(&parse_toml(&raw).unwrap()), "{raw}");
        }
        let root = real_repo_root();
        for argv in [
            vec![],
            vec!["--publish".into()],
            vec!["--package".into(), "--refusal".into()],
        ] {
            assert_eq!(distribution_in_sandbox(&argv, &root, &root).0, 2);
        }
    }

    #[test]
    fn clean_owner_m0_passes_and_all_three_planted_negatives_refuse() {
        let root = real_repo_root();
        let rep = check_owner_m0(&root, Some(&root.join(DEFAULT_OWNER_M0_LOG_RELPATH)))
            .expect("real owner-m0 document must pass");
        assert_eq!(rep.open_ids_verified, 3);
        assert!(rep.authority_present);
        assert!(rep.distribution_targets_empty);
        assert!(rep.scope_closed);

        let (c1, o1, _) = run_negative_case(&root, "blank-answer");
        assert_eq!(c1, 8, "blank-answer must exit 8: {o1}");
        assert!(o1.contains("owner_m0.blank_ruling"), "{o1}");

        let (c2, o2, _) = run_negative_case(&root, "missing-authority");
        assert_eq!(c2, 8, "missing-authority must exit 8: {o2}");
        assert!(o2.contains("owner_m0.missing_authority"), "{o2}");

        let (c3, o3, _) = run_negative_case(&root, "opens-distribution-or-real");
        assert_eq!(c3, 7, "opens-distribution-or-real must exit 7: {o3}");
        assert!(o3.contains("owner_m0.forbidden_scope"), "{o3}");

        let (c4, o4, _) = run_negative_case(&root, "nonempty-distribution-targets");
        assert_eq!(c4, 7, "nonempty-distribution-targets must exit 7: {o4}");
        assert!(o4.contains("owner_m0.distribution_open"), "{o4}");

        assert!(!looks_like_iso_date("9999-99-99"));
        assert!(!looks_like_iso_date("2026-02-30"));
        assert!(!looks_like_iso_date("2026-11-299"));
        assert!(looks_like_iso_date("2026-11-29"));
        assert!(looks_like_iso_date("2026-11-29 (EST)"));
        assert!(check_ruling_opens_forbidden_scope("This ruling opens Real deployment.").is_some());
        assert!(
            check_ruling_opens_forbidden_scope("This ruling opens external distribution.")
                .is_some()
        );
        assert!(
            check_ruling_opens_forbidden_scope("allow agent reserved act immediately")
                .is_some_and(|r| r.contains("reserved act"))
        );
        let (empty_log_code, _, _) =
            execute_check_owner_m0_subcommand(&["--log".to_owned(), String::new()], &root);
        assert_eq!(empty_log_code, 2);
    }
}
