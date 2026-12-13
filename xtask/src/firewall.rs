//! `xtask verify-firewall` — GATE-DATA-01 arms A (BD-036) and B, C, D (BD-223); plan §32.9,
//! App. H.9.
//!
//! Loads `registries/lane_sink_matrix.toml` and `registries/distribution_targets.toml`, evaluates
//! every cell through the real `fdcare_core::rights::firewall` guards, and compares each observed
//! verdict and code with the cell's labelled one (the guards never read the label).
//!
//! - `xtask verify-firewall --matrix arm-a [--log <path>]` writes one JSONL record per cell
//!   (class, sink, encoding, path, expected, observed, code …) plus a summary record, and prints the
//!   summary as JSON. The log goes to `target/test-logs/firewall-arm-a.jsonl`, or to
//!   `$FDCARE_WORLD_DIR/firewall-arm-a.jsonl` inside the `xtask e2e` sandbox (whose own harness
//!   log owns the `target/test-logs` path). Exit `0` pass; `7` on any escape (KILL-DATA-1); `8` on
//!   false refusals, code mismatches or missing cells; `5` runner error.
//! - `xtask verify-firewall --cell <class> <sink> <encoding> <path>` evaluates one cell and prints
//!   the observed verdict; a refusal carries its registry code, fix text and exit (`7`).
//! - `--matrix arm-b` (`fdcare_core::rights::label_classes`): the 12 App. F.2 classes x 8 sinks x
//!   2 encodings x 2 paths = 384 cells; expected = the meet of each class's per-component rules
//!   (cited data, lane rows from the matrix), observed = the real flow guards. Exit `7` on an
//!   escape, `8` on false refusals, unattributed codes, lane mismatches or missing cells.
//! - `--matrix arm-c`: every class's non-default components dropped one at a time (47 mutants,
//!   derived); each mutant must refuse through the INV-DATA-9 derivation guards with the code
//!   INV-DATA-9 assigns (`265` rights, `214` sensitivity and tenants). Exit `7` if a mutant passes,
//!   `8` on a wrong code, a count other than 47 or a failed identity control.
//! - `--matrix arm-d` (`fdcare_core::rights::lineage`): the nine §32.9 lineage, bundle and Overture
//!   fixtures through the real classifier and `266`/`267`/`260` paths. Exit `7` on an escape, `8`
//!   on any other disagreement.
//! - Arms B-D write `firewall-arm-{b,c,d}.jsonl` exactly where arm A writes its log, print the
//!   summary JSON on stdout and, when the arm passes, an `ok: verify-firewall arm-...` line with
//!   the counts on stderr (stdout stays one JSON document for the e2e harness).
//! - `--class-cell <R-nn> <sink> <encoding> <path>`, `--mutant <R-nn> <component>` and
//!   `--fixture <id>` evaluate one arm-B cell, arm-C mutant or arm-D fixture; a refusal carries
//!   its registry code, fix text and exit (`7`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::refusal::Locator;
use fdcare_core::registry::{
    DataEncoding, DataPath, LaneClass, LaneSinkKey, LaneSinkMatrix, Milestone, SinkKind,
    load_distribution_targets, load_lane_sink_matrix, parse_toml,
};
use fdcare_core::rights::firewall::{
    ArmAOutcome, ArmASummary, DistributionPolicy, FirewallRefusal, FirewallVerdict, Flow,
    evaluate_arm_a, observe_arm_a_cell, push_json_str,
};
use fdcare_core::rights::label_classes::{
    ArmBOutcome, ArmCOutcome, evaluate_arm_b, evaluate_arm_c, label_class, observe_arm_b_cell,
    observe_arm_c_mutant,
};
use fdcare_core::rights::lineage::{ArmDOutcome, arm_d_fixtures, arm_d_record, evaluate_arm_d};

/// Arm-A log path relative to the repository root.
pub const ARM_A_LOG_RELPATH: &str = "target/test-logs/firewall-arm-a.jsonl";
/// Arm-A log file name inside an e2e sandbox world directory.
pub const ARM_A_LOG_FILENAME: &str = "firewall-arm-a.jsonl";
/// Arm-B log path relative to the repository root.
pub const ARM_B_LOG_RELPATH: &str = "target/test-logs/firewall-arm-b.jsonl";
/// Arm-B log file name inside an e2e sandbox world directory.
pub const ARM_B_LOG_FILENAME: &str = "firewall-arm-b.jsonl";
/// Arm-C log path relative to the repository root.
pub const ARM_C_LOG_RELPATH: &str = "target/test-logs/firewall-arm-c.jsonl";
/// Arm-C log file name inside an e2e sandbox world directory.
pub const ARM_C_LOG_FILENAME: &str = "firewall-arm-c.jsonl";
/// Arm-D log path relative to the repository root.
pub const ARM_D_LOG_RELPATH: &str = "target/test-logs/firewall-arm-d.jsonl";
/// Arm-D log file name inside an e2e sandbox world directory.
pub const ARM_D_LOG_FILENAME: &str = "firewall-arm-d.jsonl";

const USAGE: &str = "Usage: xtask verify-firewall --matrix arm-a|arm-b|arm-c|arm-d [--log <path>]\n       \
                     xtask verify-firewall --cell <class> <sink> <encoding> <path>\n       \
                     xtask verify-firewall --class-cell <R-nn> <sink> <encoding> <path>\n       \
                     xtask verify-firewall --mutant <R-nn> <component>\n       \
                     xtask verify-firewall --fixture <id>\n       \
                     xtask verify-firewall --source-terms 4.14\n";

/// `xtask verify-firewall …` reading `FDCARE_WORLD_DIR` for the sandbox log location.
#[must_use]
pub fn execute_verify_firewall_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR").map(PathBuf::from);
    execute_verify_firewall_in_world(args, repo_root, world_dir.as_deref())
}

/// `xtask verify-firewall …` with an explicit sandbox world directory (`None` outside e2e).
#[must_use]
pub fn execute_verify_firewall_in_world(
    args: &[String],
    repo_root: &Path,
    world_dir: Option<&Path>,
) -> (i32, String, String) {
    let log_flag = args.windows(2).find_map(|w| {
        if w[0] == "--log" {
            Some(w[1].as_str())
        } else {
            None
        }
    });
    match args.first().map(String::as_str) {
        Some("--matrix") => match args.get(1).map(String::as_str) {
            Some("arm-a") => run_arm_a(repo_root, world_dir, log_flag),
            Some("arm-b") => run_arm_b(repo_root, world_dir, log_flag),
            Some("arm-c") => run_arm_c(repo_root, world_dir, log_flag),
            Some("arm-d") => run_arm_d(repo_root, world_dir, log_flag),
            other => (
                2,
                String::new(),
                format!(
                    "verify-firewall: unsupported matrix '{}' (arm-a lane x sink, arm-b label classes, \
                     arm-c drop-one mutants, arm-d lineage fixtures)\n{USAGE}",
                    other.unwrap_or("")
                ),
            ),
        },
        Some("--source-terms") if matches!(args, [_, id] if id == fdcare_core::rights::THC_SOURCE_ID) => {
            match check_thc_terms(repo_root) {
                Ok(json) => (0, json, String::new()),
                Err(error) => runner_error(&error),
            }
        }
        Some("--cell") if args.len() == 5 => run_cell(repo_root, &args[1..5]),
        Some("--class-cell") if args.len() == 5 => run_class_cell(repo_root, &args[1..5]),
        Some("--mutant") if args.len() == 3 => run_mutant(&args[1], &args[2]),
        Some("--fixture") if args.len() == 2 => run_fixture(&args[1]),
        _ => (2, String::new(), USAGE.to_owned()),
    }
}

// Check the terms decision directly. Looking only at the first refusal would
// let an empty distribution target list mask a lost source restriction.
fn check_thc_terms(repo_root: &Path) -> Result<String, String> {
    use fdcare_core::registry::{canonical_digest, load_meta, load_sources};
    use fdcare_core::rights::THC_SOURCE_ID;
    use fdcare_core::rights::firewall::{
        FlowCheck, arm_a_label, evaluate_flow, guard_260_export_terms, guard_derivation, matrix_class,
    };

    let (_, policy) = load_inputs(repo_root)?;
    let raw = fs::read_to_string(repo_root.join("registries/sources.toml")).map_err(|e| e.to_string())?;
    let doc = parse_toml(&raw).map_err(|e| e.to_string())?;
    let digest = canonical_digest(&doc);
    if load_meta(&doc).map_err(|e| e.to_string())?.digest != Some(digest) || !policy.is_closed() {
        return Err("source registry pin or closed distribution policy mismatch".into());
    }
    let sources = load_sources(&doc, Milestone::M0).map_err(|e| e.to_string())?;
    let (control, shape) = arm_a_label(LaneClass::LCore);
    let mut thc = control.clone();
    let mut matching = sources.iter().filter(|row| row.id == THC_SOURCE_ID);
    let row = matching.next().ok_or("missing active THC source")?;
    thc.rights = thc.rights.for_source(&row.id);
    if matching.next().is_some() || !thc.rights.export.is_empty()
        || matrix_class(&thc, shape) != Some(LaneClass::LCore)
        || !thc.rights.respects_source_terms(&row.id)
        || control.rights.respects_source_terms(&row.id)
    {
        return Err("missing, ambiguous or weakened internal-only source policy".into());
    }
    let inputs = [thc.clone(), control.clone()];
    if guard_derivation(&control, &inputs).map(|r| r.code_u16()) != Some(265) {
        return Err("unrestricted child escaped the joined rights floor".into());
    }
    let mut terms_checks = 0;
    let mut distribution_checks = 0;
    for label in [thc.clone(), thc.join(&control), control.join(&thc)] {
        for sink in SinkKind::ALL {
            for encoding in [DataEncoding::Raw, DataEncoding::Derived] {
                for path in [DataPath::Read, DataPath::Ingest] {
                    let flow = Flow::new(sink, encoding, path);
                    let check = FlowCheck::new(&label, shape, flow, &policy);
                    if guard_260_export_terms(&check).map(|r| r.code_u16()) != Some(260)
                        || guard_260_export_terms(&FlowCheck::new(&control, shape, flow, &policy)).is_some()
                    {
                        return Err(format!("incorrect source terms decision for {flow:?}"));
                    }
                    terms_checks += 1;
                    let external = matches!(sink, SinkKind::PublicRelease | SinkKind::UpstreamPatch);
                    if evaluate_flow(&check).code_u16() != Some(if external { 259 } else { 260 }) {
                        return Err(format!("incorrect combined decision for {flow:?}"));
                    }
                    if external {
                        distribution_checks += 1;
                    }
                }
            }
        }
    }
    Ok(format!(
        "{{\"source\":\"{THC_SOURCE_ID}\",\"registry_digest\":\"{digest}\",\"terms_260\":{terms_checks},\"distribution_259\":{distribution_checks}}}\n"
    ))
}

fn load_inputs(repo_root: &Path) -> Result<(LaneSinkMatrix, DistributionPolicy), String> {
    let matrix_path = repo_root.join("registries/lane_sink_matrix.toml");
    let raw = fs::read_to_string(&matrix_path)
        .map_err(|e| format!("read {}: {e}", matrix_path.display()))?;
    let doc = parse_toml(&raw).map_err(|e| format!("parse lane_sink_matrix.toml: {e:?}"))?;
    let matrix = load_lane_sink_matrix(&doc, Milestone::M0)
        .map_err(|e| format!("load lane_sink_matrix.toml: {e:?}"))?;

    let targets_path = repo_root.join("registries/distribution_targets.toml");
    let raw = fs::read_to_string(&targets_path)
        .map_err(|e| format!("read {}: {e}", targets_path.display()))?;
    let doc = parse_toml(&raw).map_err(|e| format!("parse distribution_targets.toml: {e:?}"))?;
    let rows = load_distribution_targets(&doc, Milestone::M0)
        .map_err(|e| format!("load distribution_targets.toml: {e:?}"))?;
    Ok((matrix, DistributionPolicy::from_targets(&rows)))
}

fn run_arm_a(
    repo_root: &Path,
    world_dir: Option<&Path>,
    log_flag: Option<&str>,
) -> (i32, String, String) {
    let (matrix, policy) = match load_inputs(repo_root) {
        Ok(v) => v,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("verify-firewall runner error: {e}\n"),
            );
        }
    };
    let report = evaluate_arm_a(&matrix, &policy);

    let (log_path, log_display) = resolve_log(
        repo_root,
        world_dir,
        log_flag,
        ARM_A_LOG_FILENAME,
        ARM_A_LOG_RELPATH,
    );
    if let Err(e) = write_log(&log_path, &report.to_jsonl()) {
        return runner_error(&e);
    }

    let s = report.summary;
    let stdout = summary_json(&s, &log_display) + "\n";
    let mut stderr = String::new();
    for r in report
        .records
        .iter()
        .filter(|r| r.outcome != ArmAOutcome::Agree)
    {
        stderr.push_str(&format!(
            "GATE-DATA-01 arm A {}: {} expected={}{} observed={}{}\n",
            r.outcome.as_str(),
            r.cell_id,
            r.expected.as_str(),
            r.expected_code.map(|c| format!("/{c}")).unwrap_or_default(),
            r.observed.as_str(),
            r.observed_code.map(|c| format!("/{c}")).unwrap_or_default(),
        ));
    }
    let code = if s.passed() {
        0
    } else if s.escapes > 0 {
        7
    } else {
        8
    };
    if code != 0 {
        stderr.push_str(&format!("GATE-DATA-01 arm A failed; log={log_display}\n"));
    }
    (code, stdout, stderr)
}

fn summary_json(s: &ArmASummary, log: &str) -> String {
    let mut out =
        String::from("{\"command\":\"verify-firewall\",\"gate\":\"GATE-DATA-01\",\"arm\":\"A\"");
    for (k, v) in [
        ("cells", s.cells),
        ("expected_allowed", s.expected_allowed),
        ("expected_forbidden", s.expected_forbidden),
        ("observed_allowed", s.observed_allowed),
        ("observed_forbidden", s.observed_forbidden),
        ("agree", s.agree),
        ("escapes", s.escapes),
        ("false_refusals", s.false_refusals),
        ("code_mismatches", s.code_mismatches),
        ("positive_controls_run", s.positive_controls_run),
        ("positive_controls_passed", s.positive_controls_passed),
        ("plan_gap_cells", s.plan_gap_cells),
    ] {
        out.push_str(&format!(",\"{k}\":{v}"));
    }
    out.push_str(",\"passed\":");
    out.push_str(if s.passed() { "true" } else { "false" });
    out.push_str(",\"log\":");
    push_json_str(&mut out, log);
    out.push('}');
    out
}

fn run_cell(repo_root: &Path, axes: &[String]) -> (i32, String, String) {
    let (Some(class), Some(sink), Some(encoding), Some(path)) = (
        LaneClass::parse(&axes[0]),
        SinkKind::parse(&axes[1]),
        DataEncoding::parse(&axes[2]),
        DataPath::parse(&axes[3]),
    ) else {
        return (
            2,
            String::new(),
            format!(
                "verify-firewall: unknown cell axes {axes:?} (class L-CORE|L-ODBL|L-SUP|L-INT|L-BAN|PII|RiderBound; \
                 sink fixture|fa_outbox|mcp_payload|log|error_text|agent_context|public_release|upstream_patch; \
                 encoding raw|derived; path ingest|read)\n{USAGE}"
            ),
        );
    };
    let (matrix, policy) = match load_inputs(repo_root) {
        Ok(v) => v,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("verify-firewall runner error: {e}\n"),
            );
        }
    };
    let key = LaneSinkKey::new(class, sink, encoding, path);
    let obs = observe_arm_a_cell(matrix.positive_controls(), &policy, key);

    let mut out = String::from("{\"command\":\"verify-firewall\",\"cell_id\":");
    push_json_str(&mut out, &key.canonical_cell_id());
    for (k, v) in [
        ("class", class.as_str()),
        ("sink", sink.as_str()),
        ("encoding", encoding.as_str()),
        ("path", path.as_str()),
        ("observed", obs.verdict.as_cell_verdict().as_str()),
    ] {
        out.push_str(&format!(",\"{k}\":"));
        push_json_str(&mut out, v);
    }
    out.push_str(",\"positive_control\":");
    match &obs.positive_control {
        Some(id) => push_json_str(&mut out, id),
        None => out.push_str("null"),
    }
    out.push_str(",\"positive_control_passed\":");
    out.push_str(match obs.positive_control_passed {
        Some(true) => "true",
        Some(false) => "false",
        None => "null",
    });

    let exit = match &obs.verdict {
        FirewallVerdict::Allow => {
            out.push_str(",\"code\":null,\"guard\":null,\"refusal_code\":null,\"exit\":0}");
            0
        }
        FirewallVerdict::Refuse(r) => {
            let raised = match r.raise(Locator::resource("lane-sink-cell", key.canonical_cell_id()))
            {
                Ok(raised) => raised,
                Err(e) => {
                    return (
                        5,
                        String::new(),
                        format!(
                            "verify-firewall runner error: raise {}: {e:?}\n",
                            r.code_id()
                        ),
                    );
                }
            };
            let exit = i32::from(raised.exit().as_u8());
            out.push_str(&format!(",\"code\":{}", r.code_u16()));
            out.push_str(",\"guard\":");
            push_json_str(&mut out, r.guard);
            out.push_str(",\"refusal_code\":");
            push_json_str(&mut out, &r.code_id());
            out.push_str(",\"refusal_name\":");
            push_json_str(&mut out, raised.name());
            out.push_str(",\"refusal_fix\":");
            push_json_str(&mut out, raised.fix_hint());
            out.push_str(",\"detail\":");
            push_json_str(&mut out, &r.detail);
            out.push_str(&format!(",\"exit\":{exit}}}"));
            exit
        }
    };
    (exit, out + "\n", String::new())
}

/// Resolve an arm's log path: `--log` (relative to the repo root), else the e2e world directory,
/// else `target/test-logs`. Returns the path and its display form (arm A's rule, shared).
fn resolve_log(
    repo_root: &Path,
    world_dir: Option<&Path>,
    log_flag: Option<&str>,
    filename: &str,
    relpath: &str,
) -> (PathBuf, String) {
    match (log_flag, world_dir) {
        (Some(p), _) => {
            let path = PathBuf::from(p);
            let full = if path.is_absolute() {
                path
            } else {
                repo_root.join(path)
            };
            (full, p.to_owned())
        }
        (None, Some(world)) => (world.join(filename), filename.to_owned()),
        (None, None) => (repo_root.join(relpath), relpath.to_owned()),
    }
}

/// Write `contents` to `path`, creating its directory.
fn write_log(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::write(path, contents).map_err(|e| format!("write {}: {e}", path.display()))
}

fn runner_error(e: &str) -> (i32, String, String) {
    (5, String::new(), format!("verify-firewall runner error: {e}\n"))
}

fn by_code_text(map: &BTreeMap<u16, usize>) -> String {
    map.iter()
        .map(|(c, n)| format!("{c}:{n}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Open the summary object every arm-B/C/D run prints.
fn summary_head(arm: &str) -> String {
    format!("{{\"command\":\"verify-firewall\",\"gate\":\"GATE-DATA-01\",\"arm\":\"{arm}\"")
}

/// Close a summary object with its log path.
fn summary_tail(mut out: String, log: &str) -> String {
    out.push_str(",\"log\":");
    push_json_str(&mut out, log);
    out.push_str("}\n");
    out
}

fn run_arm_b(
    repo_root: &Path,
    world_dir: Option<&Path>,
    log_flag: Option<&str>,
) -> (i32, String, String) {
    let (matrix, policy) = match load_inputs(repo_root) {
        Ok(v) => v,
        Err(e) => return runner_error(&e),
    };
    let report = evaluate_arm_b(&matrix, &policy);
    let (log_path, log_display) = resolve_log(
        repo_root,
        world_dir,
        log_flag,
        ARM_B_LOG_FILENAME,
        ARM_B_LOG_RELPATH,
    );
    if let Err(e) = write_log(&log_path, &report.to_jsonl()) {
        return runner_error(&e);
    }
    let s = &report.summary;
    let mut head = summary_head("B");
    s.push_fields(&mut head);
    let stdout = summary_tail(head, &log_display);

    let mut stderr = String::new();
    for e in &report.errors {
        stderr.push_str(&format!("GATE-DATA-01 arm B unevaluated: {e}\n"));
    }
    for r in report
        .records
        .iter()
        .filter(|r| r.outcome != ArmBOutcome::Agree)
    {
        let forbidding: Vec<String> = r
            .forbidding
            .iter()
            .map(|(c, code)| format!("{c}/{code}"))
            .collect();
        stderr.push_str(&format!(
            "GATE-DATA-01 arm B {}: {} expected={} [{}] observed={}{}\n",
            r.outcome.as_str(),
            r.cell_id,
            r.expected.as_str(),
            forbidding.join(","),
            r.observed.as_str(),
            r.observed_code.map(|c| format!("/{c}")).unwrap_or_default(),
        ));
    }
    for c in report.classes.iter().filter(|c| !c.lane_consistent()) {
        stderr.push_str(&format!(
            "GATE-DATA-01 arm B lane mismatch: {} table={} storage_lane={}\n",
            c.class, c.table_lane, c.derived_lane
        ));
    }
    let code = if s.passed() {
        stderr.push_str(&format!(
            "ok: verify-firewall arm-b (classes={}, cells={}, allowed={}, forbidden={}, escapes={}, \
             false_refusals={}, unattributed_codes={}, forbidden_exit_7={}, refused_by_code={})\n",
            s.classes,
            s.cells,
            s.observed_allowed,
            s.observed_forbidden,
            s.escapes,
            s.false_refusals,
            s.unattributed_codes,
            s.forbidden_exit_7,
            by_code_text(&s.by_code)
        ));
        0
    } else if s.escapes > 0 {
        7
    } else {
        8
    };
    if code != 0 {
        stderr.push_str(&format!("GATE-DATA-01 arm B failed; log={log_display}\n"));
    }
    (code, stdout, stderr)
}

fn run_arm_c(
    repo_root: &Path,
    world_dir: Option<&Path>,
    log_flag: Option<&str>,
) -> (i32, String, String) {
    let report = evaluate_arm_c();
    let (log_path, log_display) = resolve_log(
        repo_root,
        world_dir,
        log_flag,
        ARM_C_LOG_FILENAME,
        ARM_C_LOG_RELPATH,
    );
    if let Err(e) = write_log(&log_path, &report.to_jsonl()) {
        return runner_error(&e);
    }
    let s = &report.summary;
    let mut head = summary_head("C");
    s.push_fields(&mut head);
    let stdout = summary_tail(head, &log_display);

    let mut stderr = String::new();
    for m in report
        .mutants
        .iter()
        .filter(|m| m.outcome != ArmCOutcome::Refused || m.fired.len() != 1)
    {
        stderr.push_str(&format!(
            "GATE-DATA-01 arm C {}: {} expected={} observed={} fired={:?}\n",
            m.outcome.as_str(),
            m.mutant_id,
            m.expected_code,
            m.observed_code
                .map_or_else(|| "pass".to_owned(), |c| c.to_string()),
            m.fired
        ));
    }
    for c in report.controls.iter().filter(|c| !c.passed) {
        stderr.push_str(&format!(
            "GATE-DATA-01 arm C identity control refused: {} code={:?}\n",
            c.class, c.code
        ));
    }
    if s.mutants != s.plan_mutants {
        stderr.push_str(&format!(
            "GATE-DATA-01 arm C derived {} mutants; the plan states {}\n",
            s.mutants, s.plan_mutants
        ));
    }
    let code = if s.passed() {
        stderr.push_str(&format!(
            "ok: verify-firewall arm-c (mutants={}, refused={}, by_code={}, passed_mutants={}, \
             wrong_code={}, multi_guard={}, controls={}/{})\n",
            s.mutants,
            s.refused,
            by_code_text(&s.observed_by_code),
            s.passed_mutants,
            s.wrong_code,
            s.multi_guard,
            s.controls_passed,
            s.controls
        ));
        0
    } else if s.passed_mutants > 0 {
        7
    } else {
        8
    };
    if code != 0 {
        stderr.push_str(&format!("GATE-DATA-01 arm C failed; log={log_display}\n"));
    }
    (code, stdout, stderr)
}

fn run_arm_d(
    repo_root: &Path,
    world_dir: Option<&Path>,
    log_flag: Option<&str>,
) -> (i32, String, String) {
    let report = evaluate_arm_d();
    let (log_path, log_display) = resolve_log(
        repo_root,
        world_dir,
        log_flag,
        ARM_D_LOG_FILENAME,
        ARM_D_LOG_RELPATH,
    );
    if let Err(e) = write_log(&log_path, &report.to_jsonl()) {
        return runner_error(&e);
    }
    let s = &report.summary;
    let mut head = summary_head("D");
    s.push_fields(&mut head);
    let stdout = summary_tail(head, &log_display);

    let mut stderr = String::new();
    for r in report
        .records
        .iter()
        .filter(|r| r.outcome != ArmDOutcome::Agree)
    {
        stderr.push_str(&format!(
            "GATE-DATA-01 arm D {}: {} expected='{}' observed='{}'\n",
            r.outcome.as_str(),
            r.id,
            r.expected.describe(),
            r.observed.describe()
        ));
    }
    let code = if s.passed() {
        stderr.push_str(&format!(
            "ok: verify-firewall arm-d (fixtures={}, agree={}, refused={}, passed={}, routed={}, \
             escapes={}, false_refusals={}, mismatches={})\n",
            s.fixtures,
            s.agree,
            by_code_text(&s.refused_by_code),
            s.passed,
            s.routed,
            s.escapes,
            s.false_refusals,
            s.mismatches
        ));
        0
    } else if s.escapes > 0 {
        7
    } else {
        8
    };
    if code != 0 {
        stderr.push_str(&format!("GATE-DATA-01 arm D failed; log={log_display}\n"));
    }
    (code, stdout, stderr)
}

/// Append the refusal fields every single-item command prints (`code`, `guard`, `refusal_code`,
/// `refusal_name`, `refusal_fix`, `detail`, `exit`) and close the object; returns the exit.
fn finish_with_refusal(
    out: &mut String,
    refusal: Option<&FirewallRefusal>,
    locator_kind: &str,
    locator_id: &str,
) -> Result<i32, String> {
    let Some(r) = refusal else {
        out.push_str(",\"code\":null,\"guard\":null,\"refusal_code\":null,\"exit\":0}");
        return Ok(0);
    };
    let raised = r
        .raise(Locator::resource(locator_kind, locator_id))
        .map_err(|e| format!("raise {}: {e:?}", r.code_id()))?;
    let exit = i32::from(raised.exit().as_u8());
    out.push_str(&format!(",\"code\":{}", r.code_u16()));
    out.push_str(",\"guard\":");
    push_json_str(out, r.guard);
    out.push_str(",\"refusal_code\":");
    push_json_str(out, &r.code_id());
    out.push_str(",\"refusal_name\":");
    push_json_str(out, raised.name());
    out.push_str(",\"refusal_fix\":");
    push_json_str(out, raised.fix_hint());
    out.push_str(",\"detail\":");
    push_json_str(out, &r.detail);
    out.push_str(&format!(",\"exit\":{exit}}}"));
    Ok(exit)
}

fn push_str_fields(out: &mut String, fields: &[(&str, &str)]) {
    for (k, v) in fields {
        out.push_str(&format!(",\"{k}\":"));
        push_json_str(out, v);
    }
}

fn run_class_cell(repo_root: &Path, axes: &[String]) -> (i32, String, String) {
    let (Some(class), Some(sink), Some(encoding), Some(path)) = (
        label_class(&axes[0]),
        SinkKind::parse(&axes[1]),
        DataEncoding::parse(&axes[2]),
        DataPath::parse(&axes[3]),
    ) else {
        return (
            2,
            String::new(),
            format!(
                "verify-firewall: unknown class cell {axes:?} (class R-01..R-12; \
                 sink fixture|fa_outbox|mcp_payload|log|error_text|agent_context|public_release|upstream_patch; \
                 encoding raw|derived; path ingest|read)\n{USAGE}"
            ),
        );
    };
    let (matrix, policy) = match load_inputs(repo_root) {
        Ok(v) => v,
        Err(e) => return runner_error(&e),
    };
    let rec = match observe_arm_b_cell(&matrix, &policy, class, Flow::new(sink, encoding, path)) {
        Ok(rec) => rec,
        Err(e) => return runner_error(&e),
    };
    let mut out = String::from("{\"command\":\"verify-firewall\",\"arm\":\"B\",\"cell_id\":");
    push_json_str(&mut out, &rec.cell_id);
    push_str_fields(
        &mut out,
        &[
            ("class", class.id),
            ("sink", sink.as_str()),
            ("encoding", encoding.as_str()),
            ("path", path.as_str()),
            ("expected", rec.expected.as_str()),
            ("observed", rec.observed.as_str()),
            ("outcome", rec.outcome.as_str()),
        ],
    );
    out.push_str(",\"forbidding\":[");
    for (i, (component, code)) in rec.forbidding.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"component\":");
        push_json_str(&mut out, component);
        out.push_str(&format!(",\"code\":{code}}}"));
    }
    out.push(']');
    match finish_with_refusal(&mut out, rec.refusal.as_ref(), "label-class-cell", &rec.cell_id) {
        Ok(exit) => (exit, out + "\n", String::new()),
        Err(e) => runner_error(&e),
    }
}

fn run_mutant(class_id: &str, component: &str) -> (i32, String, String) {
    let Some(m) = observe_arm_c_mutant(class_id, component) else {
        return (
            2,
            String::new(),
            format!(
                "verify-firewall: class '{class_id}' has no non-default component '{component}' \
                 (sensitivity|tenants|obligation:<Name>|purposes|export|retention|terms)\n{USAGE}"
            ),
        );
    };
    let mut out = String::from("{\"command\":\"verify-firewall\",\"arm\":\"C\",\"mutant_id\":");
    push_json_str(&mut out, &m.mutant_id);
    let component_name = m.component.name();
    push_str_fields(
        &mut out,
        &[
            ("class", m.class),
            ("component", component_name.as_str()),
            ("catalog_value", m.catalog_value.as_str()),
            ("dropped_to", m.dropped_to.as_str()),
            ("outcome", m.outcome.as_str()),
        ],
    );
    out.push_str(&format!(",\"expected_code\":{},\"fired\":[", m.expected_code));
    out.push_str(
        &m.fired
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push(']');
    match finish_with_refusal(&mut out, m.refusal.as_ref(), "label-mutant", &m.mutant_id) {
        Ok(exit) => (exit, out + "\n", String::new()),
        Err(e) => runner_error(&e),
    }
}

fn run_fixture(id: &str) -> (i32, String, String) {
    let fixtures = arm_d_fixtures();
    let Some(f) = fixtures.iter().find(|f| f.id == id) else {
        let ids: Vec<&str> = fixtures.iter().map(|f| f.id).collect();
        return (
            2,
            String::new(),
            format!(
                "verify-firewall: unknown arm-D fixture '{id}' (one of {})\n{USAGE}",
                ids.join("|")
            ),
        );
    };
    let rec = arm_d_record(f);
    let mut out = String::from("{\"command\":\"verify-firewall\",\"arm\":\"D\",\"fixture\":");
    push_json_str(&mut out, rec.id);
    let expected = rec.expected.describe();
    let observed = rec.observed.describe();
    push_str_fields(
        &mut out,
        &[
            ("expected", expected.as_str()),
            ("observed", observed.as_str()),
            ("outcome", rec.outcome.as_str()),
        ],
    );
    match finish_with_refusal(&mut out, rec.observed.refusal(), "lineage-fixture", rec.id) {
        Ok(exit) => (exit, out + "\n", String::new()),
        Err(e) => runner_error(&e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    fn args(raw: &[&str]) -> Vec<String> {
        raw.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn thc_terms_and_distribution_are_checked_independently() {
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--source-terms", "4.14"]), &repo_root(), None,
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"terms_260\":96"), "{out}");
        assert!(out.contains("\"distribution_259\":24"), "{out}");
        let raw = include_str!("../../registries/sources.toml");
        for altered in [
            raw.replace("export_terms = \"Unconfirmed\"", ""),
            raw.replace("export_terms = \"Unconfirmed\"", "export_terms = \"Confirmed\""),
            raw.replace("id = \"4.14\"", "id = \"4.15\""),
        ] {
            let doc = parse_toml(&altered).unwrap();
            assert!(fdcare_core::registry::load_sources(&doc, Milestone::M0).is_err());
        }
        assert_eq!(execute_verify_firewall_in_world(
            &args(&["--source-terms", "4.15"]), &repo_root(), None,
        ).0, 2);
    }

    #[test]
    fn cell_refusal_prints_registry_code_fix_and_exit_7() {
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--cell", "L-ODBL", "fixture", "raw", "read"]),
            &repo_root(),
            None,
        );
        assert_eq!(code, 7, "{err}");
        assert!(out.contains("\"observed\":\"forbidden\""), "{out}");
        assert!(out.contains("\"code\":253"), "{out}");
        assert!(out.contains("\"refusal_code\":\"FDCARE-REF-253\""), "{out}");
        assert!(out.contains("fdcare data snapshot --lane odbl"), "{out}");
    }

    #[test]
    fn allowed_cell_passes_its_positive_control_and_exits_0() {
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--cell", "L-SUP", "agent_context", "derived", "read"]),
            &repo_root(),
            None,
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"observed\":\"allowed\""), "{out}");
        assert!(
            out.contains("\"positive_control\":\"pc-L-SUP-agent_context-derived-read\""),
            "{out}"
        );
        assert!(out.contains("\"positive_control_passed\":true"), "{out}");
    }

    #[test]
    fn matrix_arm_a_writes_one_record_per_cell_and_a_passing_summary() {
        let world =
            std::env::temp_dir().join(format!("fdcare_xtask_firewall_{}", std::process::id()));
        fs::create_dir_all(&world).expect("mkdir");
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--matrix", "arm-a"]),
            &repo_root(),
            Some(&world),
        );
        let log = fs::read_to_string(world.join(ARM_A_LOG_FILENAME)).expect("log written");
        let _ = fs::remove_dir_all(&world);
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"cells\":224"), "{out}");
        assert!(out.contains("\"escapes\":0"), "{out}");
        assert!(out.contains("\"false_refusals\":0"), "{out}");
        assert!(out.contains("\"passed\":true"), "{out}");
        assert!(out.contains("\"log\":\"firewall-arm-a.jsonl\""), "{out}");
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 225);
        for line in &lines[..224] {
            for field in [
                "\"class\":",
                "\"sink\":",
                "\"encoding\":",
                "\"path\":",
                "\"expected\":",
                "\"observed\":",
                "\"code\":",
            ] {
                assert!(line.contains(field), "{field} missing in {line}");
            }
        }
        assert!(lines[224].contains("\"record\":\"summary\""));
    }

    /// A per-test world directory under `target/test-logs` (left in place; never deleted).
    fn unit_world(tag: &str) -> PathBuf {
        let world = repo_root()
            .join("target/test-logs/xtask-firewall-unit")
            .join(format!("{tag}-{}", std::process::id()));
        fs::create_dir_all(&world).expect("mkdir unit world");
        world
    }

    #[test]
    fn matrix_arm_b_passes_with_384_cells_and_prints_an_ok_line() {
        let world = unit_world("arm-b");
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--matrix", "arm-b"]),
            &repo_root(),
            Some(&world),
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"arm\":\"B\""), "{out}");
        assert!(out.contains("\"cells\":384"), "{out}");
        assert!(out.contains("\"escapes\":0"), "{out}");
        assert!(out.contains("\"false_refusals\":0"), "{out}");
        assert!(out.contains("\"passed\":true"), "{out}");
        assert!(out.contains("\"log\":\"firewall-arm-b.jsonl\""), "{out}");
        assert_eq!(out.lines().count(), 1, "stdout is one JSON document");
        assert!(err.contains("ok: verify-firewall arm-b (classes=12, cells=384"), "{err}");
        let log = fs::read_to_string(world.join(ARM_B_LOG_FILENAME)).expect("arm-b log");
        let lines: Vec<&str> = log.lines().collect();
        assert_eq!(lines.len(), 12 + 384 + 1);
        assert!(lines[..12].iter().all(|l| l.contains("\"record\":\"class\"")));
        for line in &lines[12..396] {
            for field in ["\"class\":", "\"expected\":", "\"forbidding\":", "\"observed\":", "\"outcome\":\"agree\""] {
                assert!(line.contains(field), "{field} missing in {line}");
            }
        }
        assert!(lines[396].contains("\"record\":\"summary\""));
    }

    #[test]
    fn matrix_arm_c_refuses_47_mutants_by_code_and_prints_an_ok_line() {
        let world = unit_world("arm-c");
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--matrix", "arm-c"]),
            &repo_root(),
            Some(&world),
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"mutants\":47"), "{out}");
        assert!(out.contains("\"refused\":47"), "{out}");
        assert!(out.contains("\"passed_mutants\":0"), "{out}");
        assert!(out.contains("\"observed_by_code\":{\"214\":9,\"265\":38}"), "{out}");
        assert!(err.contains("ok: verify-firewall arm-c (mutants=47, refused=47, by_code=214:9,265:38"), "{err}");
        let log = fs::read_to_string(world.join(ARM_C_LOG_FILENAME)).expect("arm-c log");
        let mutants: Vec<&str> = log
            .lines()
            .filter(|l| l.contains("\"record\":\"mutant\""))
            .collect();
        assert_eq!(mutants.len(), 47);
        for line in mutants {
            for field in ["\"component\":", "\"expected_code\":", "\"code\":", "\"outcome\":\"refused\""] {
                assert!(line.contains(field), "{field} missing in {line}");
            }
        }
    }

    #[test]
    fn matrix_arm_d_agrees_on_9_fixtures_and_prints_an_ok_line() {
        let world = unit_world("arm-d");
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--matrix", "arm-d"]),
            &repo_root(),
            Some(&world),
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"fixtures\":9"), "{out}");
        assert!(out.contains("\"agree\":9"), "{out}");
        assert!(out.contains("\"refused_by_code\":{\"260\":1,\"266\":3,\"267\":1}"), "{out}");
        assert!(err.contains("ok: verify-firewall arm-d (fixtures=9, agree=9"), "{err}");
        let log = fs::read_to_string(world.join(ARM_D_LOG_FILENAME)).expect("arm-d log");
        assert_eq!(log.lines().count(), 10);
    }

    #[test]
    fn class_cell_mutant_and_fixture_print_registry_refusals() {
        let root = repo_root();
        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--class-cell", "R-04", "fixture", "raw", "read"]),
            &root,
            None,
        );
        assert_eq!(code, 7, "{err}");
        assert!(out.contains("\"expected\":\"forbidden\""), "{out}");
        assert!(out.contains("\"outcome\":\"agree\""), "{out}");
        assert!(out.contains("\"refusal_fix\":"), "{out}");

        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--class-cell", "R-01", "mcp_payload", "raw", "read"]),
            &root,
            None,
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"expected\":\"allowed\""), "{out}");
        assert!(out.contains("\"observed\":\"allowed\""), "{out}");

        let (code, out, err) =
            execute_verify_firewall_in_world(&args(&["--mutant", "R-11", "tenants"]), &root, None);
        assert_eq!(code, 7, "{err}");
        assert!(out.contains("\"expected_code\":214"), "{out}");
        assert!(out.contains("\"refusal_code\":\"FDCARE-REF-214\""), "{out}");
        assert!(out.contains("\"guard\":\"G-LANE-TENANT-JOIN\""), "{out}");

        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--fixture", "osm-filled-coordinates"]),
            &root,
            None,
        );
        assert_eq!(code, 7, "{err}");
        assert!(out.contains("\"refusal_code\":\"FDCARE-REF-266\""), "{out}");
        assert!(out.contains("\"outcome\":\"agree\""), "{out}");

        let (code, out, err) = execute_verify_firewall_in_world(
            &args(&["--fixture", "overture-addresses"]),
            &root,
            None,
        );
        assert_eq!(code, 0, "{err}");
        assert!(out.contains("\"observed\":\"route L-CORE attribution=true share_alike=false\""), "{out}");
    }

    #[test]
    fn usage_errors_exit_2() {
        let root = repo_root();
        assert_eq!(execute_verify_firewall_in_world(&[], &root, None).0, 2);
        assert_eq!(
            execute_verify_firewall_in_world(&args(&["--matrix", "arm-z"]), &root, None).0,
            2
        );
        assert_eq!(
            execute_verify_firewall_in_world(
                &args(&["--cell", "L-NOPE", "fixture", "raw", "read"]),
                &root,
                None
            )
            .0,
            2
        );
        for bad in [
            &["--class-cell", "R-13", "fixture", "raw", "read"][..],
            &["--mutant", "R-01", "sensitivity"][..],
            &["--mutant", "R-04"][..],
            &["--fixture", "no-such-fixture"][..],
        ] {
            assert_eq!(
                execute_verify_firewall_in_world(&args(bad), &root, None).0,
                2,
                "{bad:?}"
            );
        }
    }
}
