//! `GATE-PARITY-DC-01` single-source-of-truth parity verifier (`xtask check-parity`, layer `T`;
//! plan §28.4–§28.7, §28.11, §28.13, App. H.2; `BD-055`).
//!
//! Enforces zero drift across `registries/verbs.toml`, wired CLI leaves in `fdcare-cli/src/main.rs`,
//! live `fdcare` binary output (root & per-verb `--help`, `bash`/`zsh`/`fish` completions, all 12
//! §28.5 `robot-docs` topics in both text and sealed `FMT-ENV-1` JSON envelope modes), the
//! deterministic `mcp_projection.json` manifest (with zero `fdcare-mcp` crate at M0 per
//! `GATE-SCOPE-01`), topic references across registries and plan parts, and `< 80`-line help/guide
//! budgets ending with the exact 4-line `AGENT/AUTOMATION` footer.
//!
//! Layer law (§30.5): `xtask` NEVER depends on `fdcare-cli` or `asupersync`; it validates parity
//! by parsing `registries/verbs.toml` & workspace files directly and driving the real compiled
//! `fdcare` binary via `resolve_or_build_fdcare_bin`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{
    Milestone, RowStatus, TomlValue, canonical_digest, load_meta, parse_toml, row_is_compiled,
};

use crate::refusals::resolve_or_build_fdcare_bin;

mod robot_docs;

/// Relative directory holding the checked-in `GATE-PARITY-DC-01` golden artifacts.
pub const PARITY_GOLDENS_RELDIR: &str = "crates/fdcare-cli/tests/goldens/cli_parity";

/// Default JSONL audit log path for `xtask check-parity` / `e2e:cli-parity`.
pub const DEFAULT_PARITY_LOG_RELPATH: &str = "target/test-logs/cli-parity.jsonl";

/// Canonical 12 §28.5 `robot-docs` topics.
pub const ROBOT_DOCS_TOPICS: [&str; 12] = [
    "guide",
    "schema",
    "exit-codes",
    "refusals",
    "lexicon",
    "interlocks",
    "flags",
    "autonomy",
    "reserved-acts",
    "worlds",
    "degraded",
    "examples",
];

/// Exact 4-line `AGENT/AUTOMATION` footer required on root `--help`, per-verb `--help`, and
/// `robot-docs guide`.
pub const AGENT_AUTOMATION_FOOTER_LINES: [&str; 4] = [
    "AGENT/AUTOMATION:",
    "  Always pass --json for sealed FMT-ENV-1 output (no TTY prompts, paging, or ANSI).",
    "  Check exit code (0 ok, 2 usage, 3..9 refusal families; never 1) & refusal.fix_cmd.",
    "  Discover surface via `fdcare robot-docs guide` and `fdcare why <code>`.",
];

/// Strict line budget (`< 80` lines) for `guide` and every `--help`.
pub const HELP_MAX_LINES: usize = 79;

/// MCP default-profile caps (ADR-SURF-02, §28.4, App. H.2).
pub const MCP_MAX_TOOLS_PER_CLUSTER: usize = 7;
pub const MCP_MAX_DEFAULT_PROFILE_TOOLS: usize = 40;

/// Supported isolated negative cases for `xtask check-parity --planted <case>`.
pub const NEG_PARITY_CASES: &[&str] = &[
    "cli-leaf-without-verb-row",
    "verb-row-without-cli-leaf",
    "hand-edited-completion",
    "hand-edited-robot-docs",
    "hand-edited-mcp-manifest",
    "unknown-robot-docs-topic",
    "help-over-80-lines",
];

static SB_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Structured failure finding produced by `GATE-PARITY-DC-01`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ParityFinding {
    pub rule: &'static str,
    pub path: String,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub detail: String,
}

impl fmt::Display for ParityFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] path={} (exit {}): {} [fix: {}]",
            self.refusal_code, self.rule, self.path, self.exit_code, self.detail, self.fix
        )
    }
}

/// Deterministic pass report returned by [`check_gate_parity_dc_01`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateParityReport {
    pub verbs_digest: String,
    pub total_verb_rows: usize,
    pub active_m0_verbs: usize,
    pub proposed_verbs: usize,
    pub wired_cli_leaves: usize,
    pub goldens_checked: usize,
    pub robot_docs_topics_checked: usize,
    pub refusal_pages_checked: usize,
    pub active_refusals_checked: usize,
    pub reserved_acts_listed: usize,
    pub mcp_default_tools: usize,
    pub mcp_max_cluster_tools: usize,
    pub fdcare_mcp_crate_present: bool,
    pub help_pages_checked: usize,
    pub topic_refs_checked: usize,
    pub dual_run_byte_identical: bool,
    pub drift_count: usize,
    pub artifacts_manifest_digest: String,
}

impl GateParityReport {
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"gate\":\"GATE-PARITY-DC-01\",\"verbs_digest\":\"{}\",\"total_verb_rows\":{},\"active_m0_verbs\":{},\"proposed_verbs\":{},\"wired_cli_leaves\":{},\"goldens_checked\":{},\"robot_docs_topics_checked\":{},\"refusal_pages_checked\":{},\"active_refusals_checked\":{},\"reserved_acts_listed\":{},\"mcp_default_tools\":{},\"mcp_max_cluster_tools\":{},\"fdcare_mcp_crate_present\":{},\"help_pages_checked\":{},\"topic_refs_checked\":{},\"dual_run_byte_identical\":{},\"drift_count\":{},\"artifacts_manifest_digest\":\"{}\"}}",
            json_escape(&self.verbs_digest),
            self.total_verb_rows,
            self.active_m0_verbs,
            self.proposed_verbs,
            self.wired_cli_leaves,
            self.goldens_checked,
            self.robot_docs_topics_checked,
            self.refusal_pages_checked,
            self.active_refusals_checked,
            self.reserved_acts_listed,
            self.mcp_default_tools,
            self.mcp_max_cluster_tools,
            self.fdcare_mcp_crate_present,
            self.help_pages_checked,
            self.topic_refs_checked,
            self.dual_run_byte_identical,
            self.drift_count,
            json_escape(&self.artifacts_manifest_digest),
        )
    }
}

#[derive(Clone, Debug)]
struct ParsedVerbRow {
    id: String,
    name: String,
    aliases: Vec<String>,
    cluster: String,
    milestone: Milestone,
    kind: String,
    input_schema: String,
    output_schema: String,
    flags: Vec<String>,
    summary: String,
    status: RowStatus,
    mcp_cluster: Option<String>,
    mcp_profile: Option<String>,
    mcp_excluded: Option<String>,
}

/// Run the full `GATE-PARITY-DC-01` verification against `repo_root`.
pub fn check_gate_parity_dc_01(
    repo_root: &Path,
    fdcare_bin_override: Option<&Path>,
    log_path: Option<&Path>,
) -> Result<GateParityReport, Vec<ParityFinding>> {
    let mut findings = Vec::new();
    let mut log_lines: Vec<String> = Vec::new();

    // 1. Zero `fdcare-mcp` crate at M0 (`GATE-SCOPE-01`).
    let mcp_crate_dir = repo_root.join("crates/fdcare-mcp");
    let cargo_raw = fs::read_to_string(repo_root.join("Cargo.toml")).unwrap_or_default();
    let mcp_crate_present = mcp_crate_dir.exists() || cargo_raw.contains("fdcare-mcp");
    if mcp_crate_present {
        findings.push(ParityFinding {
            rule: "parity.no_mcp_crate_m0",
            path: "crates/fdcare-mcp".to_owned(),
            refusal_code: "FDCARE-REF-524",
            exit_code: 8,
            fix: "wait, or draft an amendment",
            detail: "fdcare-mcp crate is forbidden at M0 (M2 unlock only per GATE-SCOPE-01)"
                .to_owned(),
        });
    }

    // 2. Parse and validate `registries/verbs.toml` (digest + rows + MCP rules).
    let verbs_path = repo_root.join("registries/verbs.toml");
    let verbs_raw = match fs::read_to_string(&verbs_path) {
        Ok(s) => s,
        Err(e) => {
            return Err(vec![ParityFinding {
                rule: "parity.verbs.read",
                path: "registries/verbs.toml".to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure registries/verbs.toml exists and is valid UTF-8",
                detail: format!("failed to read registries/verbs.toml: {e}"),
            }]);
        }
    };
    let (verbs_digest, rows) = match parse_verbs_registry(&verbs_raw) {
        Ok(v) => v,
        Err(mut errs) => {
            findings.append(&mut errs);
            return Err(findings);
        }
    };

    let active_rows: Vec<&ParsedVerbRow> = rows
        .iter()
        .filter(|r| row_is_compiled(r.status, r.milestone, Milestone::M0))
        .collect();
    let proposed_count = rows
        .iter()
        .filter(|r| r.status == RowStatus::Proposed)
        .count();

    // 3. Scan `crates/fdcare-cli/src/main.rs` wired CLI leaves vs active `verbs.toml` rows.
    let main_rel = "crates/fdcare-cli/src/main.rs";
    let main_src = fs::read_to_string(repo_root.join(main_rel)).unwrap_or_default();
    let wired_ids = extract_wired_verb_ids_from_main_rs(&main_src);
    let active_ids: BTreeSet<&str> = active_rows.iter().map(|r| r.id.as_str()).collect();

    if wired_ids.is_empty() {
        findings.push(ParityFinding {
            rule: "parity.cli_leaves.empty",
            path: main_rel.to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "dispatch active verbs via VerbRegistry in crates/fdcare-cli/src/main.rs",
            detail: "no wired verb handler arms found in dispatch_active_verb".to_owned(),
        });
    }
    for wid in &wired_ids {
        if !active_ids.contains(wid.as_str()) {
            findings.push(ParityFinding {
                rule: "parity.cli_leaf_without_verb_row",
                path: main_rel.to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "declare an active M0 row in registries/verbs.toml or remove the unbacked CLI leaf",
                detail: format!(
                    "CLI leaf '{wid}' in {main_rel} has no active M0 row in registries/verbs.toml"
                ),
            });
        }
    }
    for aid in &active_ids {
        if !wired_ids.contains(*aid) {
            findings.push(ParityFinding {
                rule: "parity.verb_row_without_cli_leaf",
                path: main_rel.to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "wire a real handler in dispatch_active_verb in crates/fdcare-cli/src/main.rs or keep the verb row proposed",
                detail: format!(
                    "active M0 verb row '{aid}' in registries/verbs.toml has no wired CLI handler in {main_rel}"
                ),
            });
        }
    }

    // 4. Compute deterministic MCP projection manifest from `registries/verbs.toml` and verify caps.
    let (mcp_manifest, mcp_default_tools, mcp_max_cluster) =
        build_mcp_projection_manifest(&verbs_digest, &active_rows, &mut findings);

    // 4b. Verify every `robot-docs <topic>` / `robot-docs#<topic>` reference in registries and
    //     plan parts resolves to one of the 12 §28.5 topics (`346` otherwise). Run before golden
    //     diffs so an invalid topic reference reports `FDCARE-REF-346` (exit 2) directly as the
    //     root cause rather than being masked by downstream golden drift.
    let topic_refs_checked = verify_all_robot_docs_topic_references(repo_root, &mut findings);

    if !findings.is_empty() {
        if let Some(lp) = log_path {
            write_log_lines(lp, &log_lines);
        }
        return Err(findings);
    }

    // 5. Resolve compiled `fdcare` binary and regenerate every surface artifact with
    //    `FDCARE_REGISTRIES_DIR` pointed at `<repo_root>/registries`.
    let fdcare_bin = match resolve_fdcare_bin(repo_root, fdcare_bin_override) {
        Ok(b) => b,
        Err(e) => {
            findings.push(ParityFinding {
                rule: "parity.fdcare_bin",
                path: "crates/fdcare-cli".to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure fdcare binary builds cleanly via rch",
                detail: e,
            });
            return Err(findings);
        }
    };

    let reg_dir = repo_root.join("registries");
    let (gen_a, help_pages_checked) = regenerate_all_via_fdcare(
        &fdcare_bin,
        &reg_dir,
        &active_rows,
        &mcp_manifest,
        true,
        &mut findings,
    );

    // 6. Diff every generated artifact against checked-in goldens (`0` drift required).
    let goldens_dir = repo_root.join(PARITY_GOLDENS_RELDIR);
    let mut drift_count = 0usize;
    let mut manifest_buf = Vec::new();
    manifest_buf.extend_from_slice(b"fdcare:parity-goldens:v1\0");

    for (fname, generated) in &gen_a {
        let rel = format!("{PARITY_GOLDENS_RELDIR}/{fname}");
        let full = goldens_dir.join(fname);
        let gen_b3 = Digest32::blake3(generated.as_bytes()).to_hex();
        manifest_buf.extend_from_slice(fname.as_bytes());
        manifest_buf.push(b':');
        manifest_buf.extend_from_slice(gen_b3.as_bytes());
        manifest_buf.push(b'\n');

        match fs::read_to_string(&full) {
            Ok(on_disk) if on_disk == *generated => {
                log_lines.push(format!(
                    "{{\"schema_version\":1,\"gate\":\"GATE-PARITY-DC-01\",\"event\":\"artifact_diff\",\"artifact\":\"{}\",\"drift_bytes\":0,\"blake3\":\"{}\",\"outcome\":\"pass\"}}",
                    json_escape(&rel),
                    gen_b3
                ));
            }
            Ok(on_disk) => {
                drift_count += 1;
                let disk_b3 = Digest32::blake3(on_disk.as_bytes()).to_hex();
                log_lines.push(format!(
                    "{{\"schema_version\":1,\"gate\":\"GATE-PARITY-DC-01\",\"event\":\"artifact_diff\",\"artifact\":\"{}\",\"drift_bytes\":{},\"expected_blake3\":\"{}\",\"actual_blake3\":\"{}\",\"outcome\":\"fail\"}}",
                    json_escape(&rel),
                    generated.len().abs_diff(on_disk.len()).max(1),
                    gen_b3,
                    disk_b3
                ));
                findings.push(ParityFinding {
                    rule: "parity.golden_drift",
                    path: rel,
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "regenerate checked-in parity goldens from registries/verbs.toml without hand edits",
                    detail: format!(
                        "artifact '{}' drifted from generated output (generated_b3={gen_b3}, disk_b3={disk_b3})",
                        fname
                    ),
                });
            }
            Err(e) => {
                drift_count += 1;
                findings.push(ParityFinding {
                    rule: "parity.golden_missing",
                    path: rel,
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "generate and check in all GATE-PARITY-DC-01 goldens",
                    detail: format!("missing checked-in parity golden '{fname}': {e}"),
                });
            }
        }
    }

    // Also verify active-verb presence across generated completions, help, robot-docs, and MCP.
    verify_active_verbs_in_generated(&active_rows, &gen_a, &mut findings);

    // 7. Verify all 41 reserved acts appear in `robot-docs reserved-acts` as
    //    "agent prepares, human performs".
    let reserved_acts_listed = verify_reserved_acts_topic(repo_root, &gen_a, &mut findings);

    // 8. Dual-run byte-identity check & all 12 `robot-docs <topic> --json` sealed `FMT-ENV-1`
    //    envelope verification (always runs in full on every passing repo; skipped only after a
    //    deterministic drift/budget finding is already recorded).
    let mut dual_run_byte_identical = true;
    let mut refusal_coverage = (0, 0);
    if findings.is_empty() {
        let (gen_b, _) = regenerate_all_via_fdcare(
            &fdcare_bin,
            &reg_dir,
            &active_rows,
            &mcp_manifest,
            false,
            &mut findings,
        );
        dual_run_byte_identical = gen_a == gen_b;
        if !dual_run_byte_identical {
            findings.push(ParityFinding {
                rule: "parity.nondeterministic",
                path: PARITY_GOLDENS_RELDIR.to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "eliminate nondeterminism in CLI, completions, robot-docs, or MCP generation",
                detail: "regenerating parity artifacts twice produced differing bytes".to_owned(),
            });
        }

        match crate::refusals::load_repo_catalog(repo_root) {
            Ok(catalog) => {
                let active_names = active_rows.iter().map(|row| row.name.clone()).collect();
                for topic in ROBOT_DOCS_TOPICS {
                    match robot_docs::check_topic(
                        &fdcare_bin, &reg_dir, topic, &catalog, &active_rows, &active_names,
                    ) {
                        Ok(counts) if topic == "refusals" => refusal_coverage = counts,
                        Ok(_) => {}
                        Err(detail) => findings.push(ParityFinding {
                            rule: "parity.robot_docs_json",
                            path: format!("robot-docs/{topic}"),
                            refusal_code: "FDCARE-REF-526",
                            exit_code: 8,
                            fix: "emit the requested sealed topic and complete registry-backed pages",
                            detail,
                        }),
                    }
                }
            }
            Err(e) => findings.push(ParityFinding {
                rule: "parity.catalog",
                path: e.source,
                refusal_code: e.refusal_code,
                exit_code: e.exit_code,
                fix: e.fix,
                detail: e.detail,
            }),
        }
    }

    if let Some(lp) = log_path {
        write_log_lines(lp, &log_lines);
    }

    let artifacts_manifest_digest = Digest32::blake3(&manifest_buf).to_hex();
    if findings.is_empty() {
        Ok(GateParityReport {
            verbs_digest,
            total_verb_rows: rows.len(),
            active_m0_verbs: active_rows.len(),
            proposed_verbs: proposed_count,
            wired_cli_leaves: wired_ids.len(),
            goldens_checked: gen_a.len(),
            robot_docs_topics_checked: ROBOT_DOCS_TOPICS.len(),
            refusal_pages_checked: refusal_coverage.0,
            active_refusals_checked: refusal_coverage.1,
            reserved_acts_listed,
            mcp_default_tools,
            mcp_max_cluster_tools: mcp_max_cluster,
            fdcare_mcp_crate_present: mcp_crate_present,
            help_pages_checked,
            topic_refs_checked,
            dual_run_byte_identical,
            drift_count,
            artifacts_manifest_digest,
        })
    } else {
        Err(findings)
    }
}

/// Regenerate and write all 17 checked-in `GATE-PARITY-DC-01` golden artifacts from live `fdcare`
/// and `registries/verbs.toml`.
pub fn emit_parity_goldens(
    repo_root: &Path,
    fdcare_bin_override: Option<&Path>,
) -> Result<BTreeMap<String, String>, String> {
    let verbs_raw = fs::read_to_string(repo_root.join("registries/verbs.toml"))
        .map_err(|e| format!("read verbs.toml: {e}"))?;
    let (verbs_digest, rows) = parse_verbs_registry(&verbs_raw).map_err(|errs| {
        errs.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let active_rows: Vec<&ParsedVerbRow> = rows
        .iter()
        .filter(|r| row_is_compiled(r.status, r.milestone, Milestone::M0))
        .collect();
    let mut findings = Vec::new();
    let (mcp_manifest, _, _) =
        build_mcp_projection_manifest(&verbs_digest, &active_rows, &mut findings);
    if !findings.is_empty() {
        return Err(findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "));
    }
    let fdcare_bin = resolve_fdcare_bin(repo_root, fdcare_bin_override)?;
    let reg_dir = repo_root.join("registries");
    let (artifacts, _) = regenerate_all_via_fdcare(
        &fdcare_bin,
        &reg_dir,
        &active_rows,
        &mcp_manifest,
        true,
        &mut findings,
    );
    if !findings.is_empty() {
        return Err(findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "));
    }

    let out_dir = repo_root.join(PARITY_GOLDENS_RELDIR);
    fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;
    for (fname, content) in &artifacts {
        fs::write(out_dir.join(fname), content).map_err(|e| format!("write {fname}: {e}"))?;
    }
    Ok(artifacts)
}

/// CLI entrypoint for `xtask check-parity [--planted <case>] [--emit-goldens] [--json] [--log <path>]`.
#[must_use]
pub fn execute_check_parity_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    execute_check_parity_subcommand_with_bin(args, repo_root, None)
}

/// CLI entrypoint allowing the e2e harness to pass an already-resolved `fdcare` binary path.
#[must_use]
pub fn execute_check_parity_subcommand_with_bin(
    args: &[String],
    repo_root: &Path,
    fdcare_bin_override: Option<&Path>,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut emit_goldens = false;
    let mut neg_case: Option<String> = None;
    let mut log_path: Option<PathBuf> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--emit-goldens" => {
                emit_goldens = true;
                i += 1;
            }
            "--planted" => {
                if i + 1 >= args.len() {
                    return (
                        2,
                        String::new(),
                        "FDCARE-REF-346: --planted requires a case name\n".to_owned(),
                    );
                }
                neg_case = Some(args[i + 1].clone());
                i += 2;
            }
            "--log" => {
                if i + 1 >= args.len() {
                    return (
                        2,
                        String::new(),
                        "FDCARE-REF-346: --log requires a file path\n".to_owned(),
                    );
                }
                log_path = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "-h" | "--help" => {
                return (
                    0,
                    "Usage: xtask check-parity [--planted <case>] [--emit-goldens] [--log <path>] [--json]\n"
                        .to_owned(),
                    String::new(),
                );
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("FDCARE-REF-346: unknown flag '{other}' for `xtask check-parity`\n"),
                );
            }
        }
    }

    if emit_goldens {
        return match emit_parity_goldens(repo_root, fdcare_bin_override) {
            Ok(map) => {
                let out = if json_mode {
                    format!(
                        "{{\"ok\":true,\"emitted\":{},\"dir\":\"{}\"}}\n",
                        map.len(),
                        PARITY_GOLDENS_RELDIR
                    )
                } else {
                    format!(
                        "emitted {} parity goldens into {PARITY_GOLDENS_RELDIR}\n",
                        map.len()
                    )
                };
                (0, out, String::new())
            }
            Err(e) => (8, String::new(), format!("FDCARE-REF-526: {e}\n")),
        };
    }

    if let Some(case_name) = neg_case {
        return run_neg_parity_case(repo_root, &case_name, json_mode, fdcare_bin_override);
    }

    match check_gate_parity_dc_01(repo_root, fdcare_bin_override, log_path.as_deref()) {
        Ok(report) => {
            let stdout = if json_mode {
                format!("{}\n", report.to_json())
            } else {
                format!(
                    "ok: GATE-PARITY-DC-01 (active_m0_verbs={}, total_rows={}, wired_leaves={}, goldens={}, topics={}, reserved_acts={}, mcp_default={}, drift=0, verbs_digest={})\n",
                    report.active_m0_verbs,
                    report.total_verb_rows,
                    report.wired_cli_leaves,
                    report.goldens_checked,
                    report.robot_docs_topics_checked,
                    report.reserved_acts_listed,
                    report.mcp_default_tools,
                    report.verbs_digest,
                )
            };
            (0, stdout, String::new())
        }
        Err(findings) => {
            let exit = findings.first().map_or(8, |f| f.exit_code);
            let stderr = findings
                .iter()
                .map(|f| format!("{f}\n"))
                .collect::<String>();
            let stdout = if json_mode {
                let first = findings.first();
                format!(
                    "{{\"ok\":false,\"gate\":\"GATE-PARITY-DC-01\",\"findings\":{},\"refusal_code\":\"{}\",\"refusal_fix\":\"{}\",\"rule\":\"{}\",\"path\":\"{}\",\"detail\":\"{}\"}}\n",
                    findings.len(),
                    first.map_or("FDCARE-REF-526", |f| f.refusal_code),
                    json_escape(first.map_or("fix CLI parity drift against registries/verbs.toml", |f| f.fix)),
                    first.map_or("parity.unknown", |f| f.rule),
                    json_escape(first.map_or("", |f| f.path.as_str())),
                    json_escape(first.map_or("", |f| f.detail.as_str())),
                )
            } else {
                String::new()
            };
            (exit, stdout, stderr)
        }
    }
}

// ============================================================================
// Isolated Temp-Copy Negative Self-Tests (Zero `planted`/`plant_` fn names!)
// ============================================================================

struct ParitySandbox {
    root: PathBuf,
}

impl ParitySandbox {
    fn clone_from(repo_root: &Path, label: &str) -> Result<Self, String> {
        let seq = SB_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = repo_root
            .join("target/test-tmp")
            .join(format!("parity-sb-{label}-{}-{seq}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("registries")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("crates/fdcare-cli/src")).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join(PARITY_GOLDENS_RELDIR)).map_err(|e| e.to_string())?;
        fs::create_dir_all(root.join("planning/plan_parts")).map_err(|e| e.to_string())?;

        fs::copy(repo_root.join("Cargo.toml"), root.join("Cargo.toml"))
            .map_err(|e| e.to_string())?;
        fs::copy(
            repo_root.join("crates/fdcare-cli/src/main.rs"),
            root.join("crates/fdcare-cli/src/main.rs"),
        )
        .map_err(|e| e.to_string())?;

        for reg in [
            "verbs.toml",
            "refusals.toml",
            "refusal_families.toml",
            "no_claim_words.toml",
            "interlocks.toml",
            "reserved_acts.toml",
            "allowlist.toml",
            "formats.toml",
        ] {
            fs::copy(
                repo_root.join("registries").join(reg),
                root.join("registries").join(reg),
            )
            .map_err(|e| format!("copy {reg}: {e}"))?;
        }

        let src_gold = repo_root.join(PARITY_GOLDENS_RELDIR);
        if src_gold.is_dir() {
            for entry in fs::read_dir(&src_gold)
                .map_err(|e| e.to_string())?
                .flatten()
            {
                let p = entry.path();
                if p.is_file()
                    && let Some(nm) = p.file_name()
                {
                    fs::copy(&p, root.join(PARITY_GOLDENS_RELDIR).join(nm))
                        .map_err(|e| e.to_string())?;
                }
            }
        }

        for entry in fs::read_dir(repo_root.join("planning/plan_parts"))
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let p = entry.path();
            if p.is_file()
                && p.extension().and_then(|s| s.to_str()) == Some("md")
                && let Some(nm) = p.file_name()
            {
                fs::copy(&p, root.join("planning/plan_parts").join(nm))
                    .map_err(|e| e.to_string())?;
            }
        }

        Ok(Self { root })
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for ParitySandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn apply_neg_parity_defect(sb_root: &Path, case_name: &str) -> Result<(), String> {
    match case_name {
        "cli-leaf-without-verb-row" => {
            let p = sb_root.join("crates/fdcare-cli/src/main.rs");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen(
                "\"verb-why\" =>",
                "\"verb-ghost-unregistered\" => unreachable!(),\n        \"verb-why\" =>",
                1,
            );
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "verb-row-without-cli-leaf" => {
            let p = sb_root.join("registries/verbs.toml");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push_str(
                "\n[[verb]]\n\
                 id = \"verb-extra-unwired\"\n\
                 name = \"extra-unwired\"\n\
                 aliases = []\n\
                 cluster = \"ops\"\n\
                 milestone = \"M0\"\n\
                 kind = \"read\"\n\
                 action_class = \"ac.ops.read\"\n\
                 worlds = [\"sim\"]\n\
                 input_schema = \"fdcare.in.extra_unwired/1\"\n\
                 output_schema = \"FMT-ENV-1\"\n\
                 id_discovery = []\n\
                 latency = \"instant\"\n\
                 default_timeout_s = 5\n\
                 pagination = false\n\
                 batch_stdin = false\n\
                 refusals = [325, 346, 524]\n\
                 exits = [0]\n\
                 idempotency = \"naturally_idempotent\"\n\
                 dry_run = \"none\"\n\
                 confirm_digest = false\n\
                 grant_flags = []\n\
                 args = []\n\
                 flags = [\"--json\", \"--world\"]\n\
                 summary = \"Extra active row added without regenerating goldens.\"\n\
                 examples = [\"fdcare extra-unwired --json\"]\n\
                 mistakes = []\n\
                 dont = []\n\
                 mcp = { cluster = \"ops\", profile = \"extended\" }\n\
                 bead = \"BD-055\"\n\
                 status = \"active\"\n",
            );
            let doc = parse_toml(&s).map_err(|e| e.to_string())?;
            let new_digest = canonical_digest(&doc).to_hex();
            let stamped = stamp_meta_digest_line(&s, &new_digest)?;
            fs::write(&p, stamped).map_err(|e| e.to_string())
        }
        "hand-edited-completion" => {
            let p = sb_root.join(PARITY_GOLDENS_RELDIR).join("completions.bash");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push_str("# hand-edited-completion-drift\n");
            fs::write(&p, s).map_err(|e| e.to_string())
        }
        "hand-edited-robot-docs" => {
            let p = sb_root
                .join(PARITY_GOLDENS_RELDIR)
                .join("robot_docs_guide.txt");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push_str("# hand-edited-robot-docs-drift\n");
            fs::write(&p, s).map_err(|e| e.to_string())
        }
        "hand-edited-mcp-manifest" => {
            let p = sb_root
                .join(PARITY_GOLDENS_RELDIR)
                .join("mcp_projection.json");
            let mut s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            s.push(' ');
            fs::write(&p, s).map_err(|e| e.to_string())
        }
        "unknown-robot-docs-topic" => {
            let p = sb_root.join("registries/refusals.toml");
            let s = fs::read_to_string(&p).map_err(|e| e.to_string())?;
            let m = s.replacen(
                "`fdcare robot-docs lexicon`",
                "`fdcare robot-docs nonexistent-topic`",
                1,
            );
            fs::write(&p, m).map_err(|e| e.to_string())
        }
        "help-over-80-lines" => {
            let p = sb_root.join(PARITY_GOLDENS_RELDIR).join("root_help.txt");
            let over = (0..82)
                .map(|i| format!("synthetic overflow line {i}"))
                .collect::<Vec<_>>()
                .join("\n");
            fs::write(&p, format!("{over}\n")).map_err(|e| e.to_string())
        }
        other => Err(format!(
            "unknown negative parity case '{other}'; expected one of {:?}",
            NEG_PARITY_CASES
        )),
    }
}

fn run_neg_parity_case(
    repo_root: &Path,
    case_name: &str,
    json_mode: bool,
    fdcare_bin_override: Option<&Path>,
) -> (i32, String, String) {
    let fdcare_bin = match resolve_fdcare_bin(repo_root, fdcare_bin_override) {
        Ok(b) => b,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("FDCARE-REF-526: failed to resolve fdcare binary: {e}\n"),
            );
        }
    };
    let sb = match ParitySandbox::clone_from(repo_root, case_name) {
        Ok(s) => s,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("FDCARE-REF-526: failed to build parity sandbox: {e}\n"),
            );
        }
    };
    if let Err(e) = apply_neg_parity_defect(sb.path(), case_name) {
        return (2, String::new(), format!("FDCARE-REF-346: {e}\n"));
    }

    match check_gate_parity_dc_01(sb.path(), Some(&fdcare_bin), None) {
        Ok(_) => {
            let out = if json_mode {
                format!(
                    "{{\"ok\":true,\"planted\":\"{}\",\"unexpected_pass\":true}}\n",
                    json_escape(case_name)
                )
            } else {
                format!("unexpected pass for negative case '{case_name}'\n")
            };
            (0, out, String::new())
        }
        Err(findings) => {
            let first = findings.first();
            let exit = first.map_or(8, |f| f.exit_code);
            let out = if json_mode {
                format!(
                    "{{\"ok\":false,\"gate\":\"GATE-PARITY-DC-01\",\"planted\":\"{}\",\"refusal_code\":\"{}\",\"refusal_fix\":\"{}\",\"rule\":\"{}\",\"path\":\"{}\",\"findings\":{},\"detail\":\"{}\"}}\n",
                    json_escape(case_name),
                    first.map_or("FDCARE-REF-526", |f| f.refusal_code),
                    json_escape(first.map_or("fix CLI parity drift against registries/verbs.toml", |f| f.fix)),
                    first.map_or("parity.unknown", |f| f.rule),
                    json_escape(first.map_or("", |f| f.path.as_str())),
                    findings.len(),
                    json_escape(first.map_or("", |f| f.detail.as_str())),
                )
            } else {
                String::new()
            };
            let stderr = findings
                .iter()
                .map(|f| format!("{f}\n"))
                .collect::<String>();
            (exit, out, stderr)
        }
    }
}

// ============================================================================
// Internal Parsers, Live CLI Drivers & Validators
// ============================================================================

fn resolve_fdcare_bin(repo_root: &Path, override_bin: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = override_bin
        && p.is_file()
    {
        return Ok(p.to_path_buf());
    }
    if let Some(env_p) = std::env::var_os("FDCARE_BIN") {
        let p = PathBuf::from(env_p);
        if p.is_file() {
            return Ok(p);
        }
    }
    resolve_or_build_fdcare_bin(repo_root)
}

fn run_fdcare(fdcare_bin: &Path, reg_dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = crate::refusals::fdcare_command(fdcare_bin)
        .args(args)
        .env("FDCARE_REGISTRIES_DIR", reg_dir)
        .env("NO_COLOR", "1")
        .env("CI", "1")
        .env("TERM", "dumb")
        .env("LC_ALL", "C")
        .output()
        .expect("spawn fdcare binary");
    (
        out.status.code().unwrap_or(1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn regenerate_all_via_fdcare(
    fdcare_bin: &Path,
    reg_dir: &Path,
    active_rows: &[&ParsedVerbRow],
    mcp_manifest: &str,
    check_per_verb_helps: bool,
    findings: &mut Vec<ParityFinding>,
) -> (BTreeMap<String, String>, usize) {
    let mut artifacts = BTreeMap::new();
    let mut help_checked = 0usize;

    for (shell, fname) in [
        ("bash", "completions.bash"),
        ("zsh", "completions.zsh"),
        ("fish", "completions.fish"),
    ] {
        let (code, stdout, stderr) = run_fdcare(fdcare_bin, reg_dir, &["completions", shell]);
        if code != 0 {
            findings.push(ParityFinding {
                rule: "parity.completions.exec",
                path: format!("{PARITY_GOLDENS_RELDIR}/{fname}"),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure `fdcare completions <shell>` exits 0",
                detail: format!("`fdcare completions {shell}` exited {code}: {stderr}"),
            });
        } else {
            artifacts.insert(fname.to_owned(), stdout);
        }
    }

    artifacts.insert("mcp_projection.json".to_owned(), mcp_manifest.to_owned());

    // Root `--help` (< 80 lines + exact 4-line footer).
    let (h_code, h_out, h_err) = run_fdcare(fdcare_bin, reg_dir, &["--help"]);
    if h_code != 0 {
        findings.push(ParityFinding {
            rule: "parity.help.exec",
            path: format!("{PARITY_GOLDENS_RELDIR}/root_help.txt"),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "ensure `fdcare --help` exits 0",
            detail: format!("`fdcare --help` exited {h_code}: {h_err}"),
        });
    } else {
        check_help_budget_and_footer("root --help", &h_out, findings);
        help_checked += 1;
        artifacts.insert("root_help.txt".to_owned(), h_out);
    }

    // Also verify on-disk `root_help.txt` line budget directly (catches help-over-80-lines tamper).
    if let Some(root_parent) = reg_dir.parent() {
        let disk_help_path = root_parent
            .join(PARITY_GOLDENS_RELDIR)
            .join("root_help.txt");
        if let Ok(disk_help) = fs::read_to_string(&disk_help_path) {
            check_help_budget_and_footer("checked-in root_help.txt", &disk_help, findings);
        }
    }

    // Per-verb `--help` for every active M0 verb (< 80 lines + exact 4-line footer).
    if check_per_verb_helps {
        for row in active_rows {
            let mut argv: Vec<&str> = row.name.split_whitespace().collect();
            argv.push("--help");
            let (vc, vo, ve) = run_fdcare(fdcare_bin, reg_dir, &argv);
            if vc != 0 {
                findings.push(ParityFinding {
                    rule: "parity.verb_help.exec",
                    path: format!("verb/{}", row.name),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "ensure every active verb supports `--help`",
                    detail: format!("`fdcare {} --help` exited {vc}: {ve}", row.name),
                });
            } else {
                check_help_budget_and_footer(&format!("{} --help", row.name), &vo, findings);
                help_checked += 1;
            }
        }
    }

    // All 12 `robot-docs` topics in plain text mode.
    for topic in ROBOT_DOCS_TOPICS {
        let fname = format!("robot_docs_{}.txt", topic.replace('-', "_"));
        let (tc, to, te) = run_fdcare(fdcare_bin, reg_dir, &["robot-docs", topic]);
        if tc != 0 {
            findings.push(ParityFinding {
                rule: "parity.robot_docs.exec",
                path: format!("{PARITY_GOLDENS_RELDIR}/{fname}"),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "ensure every §28.5 robot-docs topic renders cleanly",
                detail: format!("`fdcare robot-docs {topic}` exited {tc}: {te}"),
            });
        } else {
            if topic == "guide" {
                check_help_budget_and_footer("robot-docs guide", &to, findings);
            }
            artifacts.insert(fname, to);
        }
    }

    (artifacts, help_checked)
}

fn check_help_budget_and_footer(label: &str, text: &str, findings: &mut Vec<ParityFinding>) {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > HELP_MAX_LINES {
        findings.push(ParityFinding {
            rule: "parity.help.line_budget",
            path: label.to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "keep robot-docs guide and every --help strictly under 80 lines",
            detail: format!("{label} has {} lines (max {HELP_MAX_LINES})", lines.len()),
        });
        return;
    }
    if lines.len() < AGENT_AUTOMATION_FOOTER_LINES.len()
        || lines[lines.len() - AGENT_AUTOMATION_FOOTER_LINES.len()..]
            != AGENT_AUTOMATION_FOOTER_LINES
    {
        findings.push(ParityFinding {
            rule: "parity.help.footer",
            path: label.to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "append the exact 4-line AGENT/AUTOMATION footer to guide and every --help",
            detail: format!("{label} is missing the required 4-line AGENT/AUTOMATION footer"),
        });
    }
}

fn verify_active_verbs_in_generated(
    active_rows: &[&ParsedVerbRow],
    artifacts: &BTreeMap<String, String>,
    findings: &mut Vec<ParityFinding>,
) {
    let bash = artifacts.get("completions.bash").map_or("", String::as_str);
    let zsh = artifacts.get("completions.zsh").map_or("", String::as_str);
    let fish = artifacts.get("completions.fish").map_or("", String::as_str);
    let mcp = artifacts
        .get("mcp_projection.json")
        .map_or("", String::as_str);
    let root_help = artifacts.get("root_help.txt").map_or("", String::as_str);
    let guide = artifacts
        .get("robot_docs_guide.txt")
        .map_or("", String::as_str);

    for row in active_rows {
        let first_tok = row.name.split_whitespace().next().unwrap_or(&row.name);
        let checks = [
            ("root_help.txt", root_help.contains(&row.name)),
            ("robot_docs_guide.txt", guide.contains(&row.name)),
            ("completions.bash", bash.contains(first_tok)),
            ("completions.zsh", zsh.contains(&row.name)),
            ("completions.fish", fish.contains(first_tok)),
            (
                "mcp_projection.json",
                mcp.contains(&format!("\"verb\":\"{}\"", row.name)),
            ),
        ];
        for (artifact, ok) in checks {
            if !ok {
                findings.push(ParityFinding {
                    rule: "parity.active_verb_missing",
                    path: format!("{PARITY_GOLDENS_RELDIR}/{artifact}"),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "regenerate all surface artifacts directly from registries/verbs.toml",
                    detail: format!(
                        "active M0 verb '{}' missing from generated {artifact}",
                        row.name
                    ),
                });
            }
        }
        for alias in &row.aliases {
            if !zsh.contains(alias) || !root_help.contains(alias) {
                findings.push(ParityFinding {
                    rule: "parity.active_alias_missing",
                    path: format!("{PARITY_GOLDENS_RELDIR}/completions.zsh"),
                    refusal_code: "FDCARE-REF-526",
                    exit_code: 8,
                    fix: "regenerate completions and help directly from registries/verbs.toml",
                    detail: format!(
                        "alias '{alias}' for active M0 verb '{}' missing from completions or root help",
                        row.name
                    ),
                });
            }
        }
    }
}

fn verify_reserved_acts_topic(
    repo_root: &Path,
    artifacts: &BTreeMap<String, String>,
    findings: &mut Vec<ParityFinding>,
) -> usize {
    let Ok(raw) = fs::read_to_string(repo_root.join("registries/reserved_acts.toml")) else {
        findings.push(ParityFinding {
            rule: "parity.reserved_acts.read",
            path: "registries/reserved_acts.toml".to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "ensure registries/reserved_acts.toml exists",
            detail: "failed to read registries/reserved_acts.toml".to_owned(),
        });
        return 0;
    };
    let Ok(doc) = parse_toml(&raw) else {
        return 0;
    };
    let mut act_ids = BTreeSet::new();
    if let Some(arr) = doc.get("act").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(id) = item
                .as_table()
                .and_then(|t| t.get("id"))
                .and_then(TomlValue::as_str)
            {
                act_ids.insert(id.to_owned());
            }
        }
    }
    let rendered = artifacts
        .get("robot_docs_reserved_acts.txt")
        .map_or("", String::as_str);
    let mut found = 0usize;
    for id in &act_ids {
        if rendered.contains(&format!("{id} — agent prepares, human performs")) {
            found += 1;
        } else {
            findings.push(ParityFinding {
                rule: "parity.reserved_acts.missing",
                path: format!("{PARITY_GOLDENS_RELDIR}/robot_docs_reserved_acts.txt"),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "list every reserved act from registries/reserved_acts.toml as `agent prepares, human performs`",
                detail: format!("reserved act '{id}' missing from robot-docs reserved-acts"),
            });
        }
    }
    found
}

fn verify_all_robot_docs_topic_references(
    repo_root: &Path,
    findings: &mut Vec<ParityFinding>,
) -> usize {
    let valid_topics: BTreeSet<&str> = ROBOT_DOCS_TOPICS.into_iter().collect();
    let mut checked = 0usize;

    let mut files_to_scan: Vec<(String, PathBuf)> = vec![
        (
            "registries/refusals.toml".to_owned(),
            repo_root.join("registries/refusals.toml"),
        ),
        (
            "registries/verbs.toml".to_owned(),
            repo_root.join("registries/verbs.toml"),
        ),
    ];
    if let Ok(entries) = fs::read_dir(repo_root.join("planning/plan_parts")) {
        let mut plan_files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md"))
            .collect();
        plan_files.sort();
        for pf in plan_files {
            if let Some(nm) = pf.file_name().and_then(|s| s.to_str()) {
                files_to_scan.push((format!("planning/plan_parts/{nm}"), pf));
            }
        }
    }

    for (rel, full) in files_to_scan {
        let Ok(content) = fs::read_to_string(&full) else {
            continue;
        };
        for topic in extract_robot_docs_topic_refs(&content) {
            checked += 1;
            if !valid_topics.contains(topic.as_str()) {
                findings.push(ParityFinding {
                    rule: "parity.topic_unknown",
                    path: rel.clone(),
                    refusal_code: "FDCARE-REF-346",
                    exit_code: 2,
                    fix: "reference one of the 12 §28.5 robot-docs topics",
                    detail: format!(
                        "unknown robot-docs topic '{topic}' referenced in {rel} (valid: {})",
                        ROBOT_DOCS_TOPICS.join(", ")
                    ),
                });
            }
        }
    }
    checked
}

/// Extract explicit `fdcare robot-docs <topic>` and `robot-docs#<topic>` references.
fn extract_robot_docs_topic_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for needle in ["fdcare robot-docs ", "robot-docs#"] {
        let mut rest = text;
        while let Some(pos) = rest.find(needle) {
            let after = &rest[pos + needle.len()..];
            let tok: String = after
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
                .collect();
            if !tok.is_empty() && tok != "topic" {
                out.push(tok);
            }
            rest = after;
        }
    }
    out
}

fn parse_verbs_registry(raw: &str) -> Result<(String, Vec<ParsedVerbRow>), Vec<ParityFinding>> {
    let doc = parse_toml(raw).map_err(|e| {
        vec![ParityFinding {
            rule: "parity.verbs.parse",
            path: "registries/verbs.toml".to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "fix TOML syntax in registries/verbs.toml",
            detail: e.to_string(),
        }]
    })?;
    let meta = load_meta(&doc).map_err(|e| {
        vec![ParityFinding {
            rule: "parity.verbs.meta",
            path: "registries/verbs.toml".to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "supply valid [meta] header in registries/verbs.toml",
            detail: e.to_string(),
        }]
    })?;
    let computed = canonical_digest(&doc).to_hex();
    let recorded = meta.digest.map(|d| d.to_hex());
    if recorded.as_deref() != Some(computed.as_str()) {
        return Err(vec![ParityFinding {
            rule: "parity.verbs.digest",
            path: "registries/verbs.toml".to_owned(),
            refusal_code: "FDCARE-REF-235",
            exit_code: 8,
            fix: "recompute [meta].digest in registries/verbs.toml",
            detail: format!("digest mismatch: recorded={recorded:?} computed={computed}"),
        }]);
    }
    let arr = doc
        .get("verb")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| {
            vec![ParityFinding {
                rule: "parity.verbs.rows",
                path: "registries/verbs.toml".to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "populate [[verb]] rows in registries/verbs.toml",
                detail: "missing [[verb]] array".to_owned(),
            }]
        })?;

    let mut rows = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let invalid = |field: &str| {
            vec![ParityFinding {
                rule: "parity.verbs.row_fields",
                path: format!("registries/verbs.toml#verb[{idx}]"),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "supply explicit verb identity, status and milestone",
                detail: format!("verb[{idx}] missing or invalid {field}"),
            }]
        };
        let t = item.as_table().ok_or_else(|| invalid("table"))?;
        let get_s = |k: &str| {
            t.get(k)
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned()
        };
        let get_list = |k: &str| -> Vec<String> {
            t.get(k)
                .and_then(TomlValue::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(TomlValue::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        };
        let status = RowStatus::parse(&get_s("status")).ok_or_else(|| invalid("status"))?;
        let milestone =
            Milestone::parse(&get_s("milestone")).ok_or_else(|| invalid("milestone"))?;
        let mcp_tbl = t.get("mcp").and_then(TomlValue::as_table);
        let mcp_cluster = mcp_tbl
            .and_then(|m| m.get("cluster"))
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let mcp_profile = mcp_tbl
            .and_then(|m| m.get("profile"))
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let mcp_excluded = mcp_tbl
            .and_then(|m| m.get("excluded"))
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let id = get_s("id");
        let name = get_s("name");
        if id.is_empty() || name.is_empty() {
            return Err(invalid("id or name"));
        }
        rows.push(ParsedVerbRow {
            id,
            name,
            aliases: get_list("aliases"),
            cluster: get_s("cluster"),
            milestone,
            kind: get_s("kind"),
            input_schema: get_s("input_schema"),
            output_schema: get_s("output_schema"),
            flags: get_list("flags"),
            summary: get_s("summary"),
            status,
            mcp_cluster,
            mcp_profile,
            mcp_excluded,
        });
    }
    Ok((computed, rows))
}

fn build_mcp_projection_manifest(
    verbs_digest: &str,
    active_rows: &[&ParsedVerbRow],
    findings: &mut Vec<ParityFinding>,
) -> (String, usize, usize) {
    let mut sorted: Vec<&ParsedVerbRow> = active_rows.to_vec();
    sorted.sort_by(|a, b| a.cluster.cmp(&b.cluster).then_with(|| a.name.cmp(&b.name)));

    let mut cluster_counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut projected: Vec<(&ParsedVerbRow, &str, &str)> = Vec::new();
    let mut excluded: Vec<(&ParsedVerbRow, &str)> = Vec::new();

    for row in sorted {
        let forbidden_kind = matches!(row.kind.as_str(), "admin" | "attest" | "commit");
        let lower = row.name.to_ascii_lowercase();
        let forbidden_name = lower.contains("override")
            || lower.contains("licence")
            || lower.contains("license")
            || lower.contains("issuer");

        if let Some(reason) = row.mcp_excluded.as_deref() {
            excluded.push((row, reason));
        } else if let (Some(c), Some(p)) = (row.mcp_cluster.as_deref(), row.mcp_profile.as_deref())
        {
            if forbidden_kind || forbidden_name {
                findings.push(ParityFinding {
                    rule: "parity.mcp.forbidden_verb",
                    path: "registries/verbs.toml".to_owned(),
                    refusal_code: "FDCARE-REF-546",
                    exit_code: 7,
                    fix: "exclude admin/attest/commit/override/licence/issuer verbs from MCP",
                    detail: format!(
                        "verb '{}' (kind={}) must be MCP-excluded",
                        row.name, row.kind
                    ),
                });
            }
            if p == "default" {
                *cluster_counts.entry(c).or_insert(0) += 1;
            }
            projected.push((row, c, p));
        } else {
            findings.push(ParityFinding {
                rule: "parity.mcp.missing",
                path: "registries/verbs.toml".to_owned(),
                refusal_code: "FDCARE-REF-526",
                exit_code: 8,
                fix: "declare `mcp` projection or exclusion on every [[verb]] row",
                detail: format!("verb '{}' missing valid `mcp` table", row.name),
            });
        }
    }
    excluded.sort_by(|a, b| a.0.name.cmp(&b.0.name));

    let default_total: usize = cluster_counts.values().sum();
    let max_cluster = cluster_counts.values().copied().max().unwrap_or(0);
    if max_cluster > MCP_MAX_TOOLS_PER_CLUSTER {
        findings.push(ParityFinding {
            rule: "parity.mcp.cluster_cap",
            path: "registries/verbs.toml".to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "keep <= 7 default-profile MCP tools per cluster",
            detail: format!("max cluster count {max_cluster} > {MCP_MAX_TOOLS_PER_CLUSTER}"),
        });
    }
    if default_total > MCP_MAX_DEFAULT_PROFILE_TOOLS {
        findings.push(ParityFinding {
            rule: "parity.mcp.default_cap",
            path: "registries/verbs.toml".to_owned(),
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "keep <= 40 default-profile MCP tools total",
            detail: format!(
                "default profile count {default_total} > {MCP_MAX_DEFAULT_PROFILE_TOOLS}"
            ),
        });
    }

    let clusters_json = cluster_counts
        .iter()
        .map(|(c, n)| format!("\"{}\":{n}", json_escape(c)))
        .collect::<Vec<_>>()
        .join(",");

    let tools_json = projected
        .iter()
        .map(|(row, cluster, profile)| {
            let tool = format!("fdcare.{}", row.name.replace([' ', '-'], "_"));
            let flags_arr = row
                .flags
                .iter()
                .map(|f| format!("\"{}\"", json_escape(f)))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"tool\":\"{}\",\"verb\":\"{}\",\"id\":\"{}\",\"cluster\":\"{}\",\"profile\":\"{}\",\"kind\":\"{}\",\"input_schema\":\"{}\",\"output_schema\":\"{}\",\"flags\":[{}],\"summary\":\"{}\"}}",
                json_escape(&tool),
                json_escape(&row.name),
                json_escape(&row.id),
                json_escape(cluster),
                json_escape(profile),
                json_escape(&row.kind),
                json_escape(&row.input_schema),
                json_escape(&row.output_schema),
                flags_arr,
                json_escape(&row.summary),
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    let excluded_json = excluded
        .iter()
        .map(|(row, reason)| {
            format!(
                "{{\"verb\":\"{}\",\"id\":\"{}\",\"kind\":\"{}\",\"reason\":\"{}\"}}",
                json_escape(&row.name),
                json_escape(&row.id),
                json_escape(&row.kind),
                json_escape(reason),
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    let body = format!(
        "\"schema\":\"fdcare.mcp_projection/1\",\"milestone\":\"M0\",\"fdcare_mcp_crate_present\":false,\"verbs_digest\":\"{}\",\"max_tools_per_cluster\":{},\"max_default_profile_tools\":{},\"default_profile_count\":{},\"max_cluster_observed\":{},\"cluster_counts\":{{{}}},\"tools\":[{}],\"excluded\":[{}]",
        json_escape(verbs_digest),
        MCP_MAX_TOOLS_PER_CLUSTER,
        MCP_MAX_DEFAULT_PROFILE_TOOLS,
        default_total,
        max_cluster,
        clusters_json,
        tools_json,
        excluded_json,
    );
    let proj_digest = Digest32::blake3(body.as_bytes()).to_hex();
    (
        format!("{{{body},\"projection_digest\":\"{proj_digest}\"}}\n"),
        default_total,
        max_cluster,
    )
}

/// The verb ids `dispatch_active_verb` hands to a handler: a quoted id in an arm's pattern, alone or
/// joined by `|`, whose arm does not answer `None`. Comments are removed first, and an id passed as
/// an argument is not in a pattern, so neither counts as wiring.
fn extract_wired_verb_ids_from_main_rs(src: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let Some(start) = src.find("fn dispatch_active_verb(") else {
        return ids;
    };
    let tail = &src[start..];
    let body = without_comments(&tail[..tail.find("\n}\n").unwrap_or(tail.len())]);
    let mut pattern = Vec::new();
    let mut rest = body.as_str();
    while let Some(pos) = rest.find("\"verb-") {
        let after = &rest[pos + 1..];
        let Some(end_q) = after.find('"') else {
            break;
        };
        let id = &after[..end_q];
        rest = &after[end_q + 1..];
        let next = rest.trim_start();
        if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            pattern.clear();
            continue;
        }
        pattern.push(id.to_owned());
        if next.starts_with('|') && !next.starts_with("||") {
            continue;
        }
        if let Some(arm) = next.strip_prefix("=>")
            && !arm.trim_start().starts_with("None")
        {
            ids.extend(pattern.drain(..));
        }
        pattern.clear();
    }
    ids
}

/// Rust source with its `//` and `/* */` comments blanked out, string and char literals kept.
fn without_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if c == '\\' {
                out.extend(chars.next());
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('\'', Some('"' | '\\')) => {
                out.push(c);
                if chars.next_if_eq(&'\\').is_some() {
                    out.push('\\');
                }
                out.extend(chars.next());
            }
            ('/', Some('/')) => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut last = ' ';
                for skipped in chars.by_ref() {
                    if last == '*' && skipped == '/' {
                        break;
                    }
                    last = skipped;
                }
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}

fn stamp_meta_digest_line(raw: &str, new_digest: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut replaced = false;
    for line in raw.lines() {
        if !replaced && line.trim_start().starts_with("digest = \"") {
            out.push_str(&format!("digest = \"{new_digest}\"\n"));
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if replaced {
        Ok(out)
    } else {
        Err("missing [meta].digest line".to_owned())
    }
}

fn write_log_lines(path: &Path, lines: &[String]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
    {
        for line in lines {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn json_escape(s: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives directly under repo root")
            .to_path_buf()
    }

    /// A commented-out arm, an arm that answers `None` and an id passed to a call are not wiring.
    #[test]
    fn only_a_live_dispatch_arm_wires_a_verb() {
        let src = concat!(
            "fn dispatch_active_verb(row: &VerbRow) -> Option<VerbHandler> {\n",
            "    match row.id.as_str() {\n",
            "        \"verb-a\" => Some(handle_a),\n",
            "        \"verb-b\"\n",
            "        | \"verb-c\" => Some(handle_bc),\n",
            "        // \"verb-d\" => Some(handle_d),\n",
            "        /* \"verb-e\" => Some(handle_e), */\n",
            "        \"verb-f\" | \"verb-g\" => None,\n",
            "        \"verb-h\" => Some(|row, rest| lookup(\"verb-i\", '\"', \"a // b\", row, rest)),\n",
            "        _ => None,\n",
            "    }\n",
            "}\n",
        );
        let wired: Vec<_> = extract_wired_verb_ids_from_main_rs(src).into_iter().collect();
        assert_eq!(wired, ["verb-a", "verb-b", "verb-c", "verb-h"]);
        let real = fs::read_to_string(repo_root().join("crates/fdcare-cli/src/main.rs")).unwrap();
        let body = &real[real.find("fn dispatch_active_verb(").unwrap()..];
        let arms = body[..body.find("\n}\n").unwrap()].matches(" => Some(").count();
        assert!(extract_wired_verb_ids_from_main_rs(&real).len() >= arms);
    }

    #[test]
    fn extract_robot_docs_topic_refs_finds_valid_and_invalid_topics() {
        let sample = "see `fdcare robot-docs lexicon` and robot-docs#interlocks and fdcare robot-docs bogus-topic";
        assert_eq!(
            extract_robot_docs_topic_refs(sample),
            vec![
                "lexicon".to_owned(),
                "bogus-topic".to_owned(),
                "interlocks".to_owned()
            ]
        );
    }

    #[test]
    fn rehashed_bad_status_and_milestone_cannot_change_the_active_denominator() {
        let raw = include_str!("../../registries/verbs.toml");
        let (meta, rows) = raw.split_once("[[verb]]").unwrap();
        for (key, value) in [("status", "active"), ("milestone", "M0")] {
            let line = format!("{key} = \"{value}\"");
            assert!(rows.contains(&line));
            for replacement in [String::new(), format!("{key} = \"bad\"")] {
                let changed = format!("{meta}[[verb]]{}", rows.replacen(&line, &replacement, 1));
                let digest = canonical_digest(&parse_toml(&changed).unwrap()).to_hex();
                let stamped = stamp_meta_digest_line(&changed, &digest).unwrap();
                let errors = parse_verbs_registry(&stamped).unwrap_err();
                assert!(
                    errors
                        .iter()
                        .any(|e| e.rule == "parity.verbs.row_fields" && e.detail.contains(key))
                );
            }
        }
    }

    #[test]
    fn check_gate_parity_dc_01_passes_and_all_seven_negative_cases_fail() {
        let root = repo_root();
        let report = check_gate_parity_dc_01(&root, None, None)
            .unwrap_or_else(|errs| panic!("GATE-PARITY-DC-01 failed on live repo: {errs:#?}"));
        assert_eq!(report.drift_count, 0);
        assert!(report.dual_run_byte_identical);
        assert!(!report.fdcare_mcp_crate_present);
        assert_eq!(report.goldens_checked, 17);
        assert_eq!(report.robot_docs_topics_checked, 12);
        assert_eq!(report.refusal_pages_checked, 12);
        assert_eq!(report.active_refusals_checked, 360);
        assert_eq!(report.reserved_acts_listed, 41);
        assert!(report.active_m0_verbs >= 12);
        assert!(report.mcp_max_cluster_tools <= MCP_MAX_TOOLS_PER_CLUSTER);
        assert!(report.mcp_default_tools <= MCP_MAX_DEFAULT_PROFILE_TOOLS);

        for &case in NEG_PARITY_CASES {
            let (code, stdout, stderr) = run_neg_parity_case(&root, case, true, None);
            assert_ne!(
                code, 0,
                "negative parity case '{case}' unexpectedly passed: stdout={stdout} stderr={stderr}"
            );
            assert!(
                stdout.contains("\"ok\":false"),
                "negative parity case '{case}' must emit ok:false JSON: {stdout}"
            );
        }
    }
}
