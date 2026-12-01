//! `xtask verify-firewall` — GATE-DATA-01 arm A (BD-036; plan §32.9, App. H.9).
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

use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::refusal::Locator;
use fdcare_core::registry::{
    DataEncoding, DataPath, LaneClass, LaneSinkKey, LaneSinkMatrix, Milestone, SinkKind,
    load_distribution_targets, load_lane_sink_matrix, parse_toml,
};
use fdcare_core::rights::firewall::{
    ArmAOutcome, ArmASummary, DistributionPolicy, FirewallVerdict, evaluate_arm_a,
    observe_arm_a_cell, push_json_str,
};

/// Arm-A log path relative to the repository root.
pub const ARM_A_LOG_RELPATH: &str = "target/test-logs/firewall-arm-a.jsonl";
/// Arm-A log file name inside an e2e sandbox world directory.
pub const ARM_A_LOG_FILENAME: &str = "firewall-arm-a.jsonl";

const USAGE: &str = "Usage: xtask verify-firewall --matrix arm-a [--log <path>]\n       \
                     xtask verify-firewall --cell <class> <sink> <encoding> <path>\n";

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
    match args.first().map(String::as_str) {
        Some("--matrix") => match args.get(1).map(String::as_str) {
            Some("arm-a") => {
                let log_flag = args.windows(2).find_map(|w| {
                    if w[0] == "--log" {
                        Some(w[1].as_str())
                    } else {
                        None
                    }
                });
                run_arm_a(repo_root, world_dir, log_flag)
            }
            other => (
                2,
                String::new(),
                format!(
                    "verify-firewall: unsupported matrix '{}' (arm A is the 224-cell lane x sink matrix)\n{USAGE}",
                    other.unwrap_or("")
                ),
            ),
        },
        Some("--cell") if args.len() == 5 => run_cell(repo_root, &args[1..5]),
        _ => (2, String::new(), USAGE.to_owned()),
    }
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

    let (log_path, log_display) = match (log_flag, world_dir) {
        (Some(p), _) => {
            let path = PathBuf::from(p);
            let full = if path.is_absolute() {
                path
            } else {
                repo_root.join(path)
            };
            (full, p.to_owned())
        }
        (None, Some(world)) => (
            world.join(ARM_A_LOG_FILENAME),
            ARM_A_LOG_FILENAME.to_owned(),
        ),
        (None, None) => (
            repo_root.join(ARM_A_LOG_RELPATH),
            ARM_A_LOG_RELPATH.to_owned(),
        ),
    };
    if let Some(parent) = log_path.parent()
        && let Err(e) = fs::create_dir_all(parent)
    {
        return (
            5,
            String::new(),
            format!(
                "verify-firewall runner error: mkdir {}: {e}\n",
                parent.display()
            ),
        );
    }
    if let Err(e) = fs::write(&log_path, report.to_jsonl()) {
        return (
            5,
            String::new(),
            format!(
                "verify-firewall runner error: write {}: {e}\n",
                log_path.display()
            ),
        );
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
    }
}
