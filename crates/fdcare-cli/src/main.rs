//! Primary operator and agent CLI binary `fdcare` (U layer, plan §11.5, §28, §30.5; BD-028, BD-032).
//!
//! # Active M0 Surface (BD-028, BD-032; full M0 verb surface completes in BD-055)
//!
//! Every admitted verb matches a row in `registries/verbs.toml` at M0:
//! - `fdcare why <code> [--json]` (and registered alias `fdcare refusal explain <code> [--json]`)
//! - `fdcare robot-docs refusals [--json]`
//! - `fdcare robot-docs exit-codes [--json]`
//! - `fdcare doctor --component anchor [--remote <url-or-path>] [--json]`
//!
//! # Hard program rules
//!
//! - `#![forbid(unsafe_code)]`, zero network, zero reserved human-act execution paths.
//! - Real deployment lane (`--world real*` / `prod*`) is closed (`FDCARE-REF-325`, exit `7`).
//! - Unknown or post-M0 verbs refuse with `FDCARE-REF-524` (`NotOnAllowlist`, exit `8`).
//! - Unknown or malformed refusal codes refuse with `FDCARE-REF-346` (`AUTH-USAGE`, exit `2`)
//!   naming the nearest valid codes from `registries/refusals.toml`.
//! - Every explanation prints real text from the authoritative refusal catalog — never canned
//!   strings.
//! - `doctor --component anchor` fails closed with `FDCARE-REF-239` (exit `8`) whenever the
//!   agent account holds write permissions or push credentials for the anchor remote (threat T9).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::ExitCode as ProcessExitCode;

use fdcare_core::refusal::{
    Locator, RaiseContext, RefusalBasis, RefusalCatalog, RefusalCode, UnknownCodeRefusal,
    WhyExplanation,
};
use fdcare_core::registry::Milestone;

/// Environment variables checked by `fdcare doctor --component anchor` for agent push credentials.
const ANCHOR_CREDENTIAL_ENV_VARS: &[&str] = &[
    "FDCARE_ANCHOR_PUSH_KEY",
    "FDCARE_ANCHOR_CREDENTIAL",
    "FDCARE_ANCHOR_TOKEN",
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_SSH_COMMAND",
    "GIT_SSH",
    "GH_TOKEN",
    "GITHUB_TOKEN",
];

/// Structured CLI execution output used by both `main()` and unit tests.
#[derive(Clone, PartialEq, Eq, Debug)]
struct CliResult {
    exit_code: u8,
    stdout: String,
    stderr: String,
    trace_event: String,
}

/// Snapshot of environment variables inspected by `doctor --component anchor` (injectable for tests).
#[derive(Clone, Default, Debug)]
struct DoctorEnv {
    vars: BTreeMap<String, String>,
}

impl DoctorEnv {
    fn from_process_env() -> Self {
        let mut vars = BTreeMap::new();
        for key in ANCHOR_CREDENTIAL_ENV_VARS.iter().copied().chain([
            "FDCARE_ANCHOR_REMOTE",
            "SSH_AUTH_SOCK",
            "USER",
        ]) {
            if let Ok(val) = env::var(key)
                && !val.trim().is_empty()
            {
                vars.insert(key.to_owned(), val);
            }
        }
        Self { vars }
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }
}

fn main() -> ProcessExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let catalog = load_catalog_or_embedded();
    let doctor_env = DoctorEnv::from_process_env();
    let result = dispatch_with_env(&args, &catalog, &doctor_env);

    if let Ok(trace_path) = env::var("FDCARE_TRACE_LOG")
        && !trace_path.trim().is_empty()
    {
        let _ = append_trace_line(Path::new(&trace_path), &result.trace_event);
    }

    if !result.stdout.is_empty() {
        print!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }
    ProcessExitCode::from(result.exit_code)
}

fn load_catalog_or_embedded() -> RefusalCatalog {
    if let Ok(reg_dir) = env::var("FDCARE_REGISTRIES_DIR")
        && !reg_dir.trim().is_empty()
    {
        let dir = Path::new(&reg_dir);
        if let (Ok(r), Ok(f), Ok(v)) = (
            fs::read_to_string(dir.join("refusals.toml")),
            fs::read_to_string(dir.join("refusal_families.toml")),
            fs::read_to_string(dir.join("verbs.toml")),
        ) && let Ok(cat) = RefusalCatalog::from_toml(&r, &f, &v, Milestone::M0)
        {
            return cat;
        }
    }
    RefusalCatalog::embedded_m0().clone()
}

fn append_trace_line(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

#[cfg(test)]
fn dispatch(args: &[String], catalog: &RefusalCatalog) -> CliResult {
    dispatch_with_env(args, catalog, &DoctorEnv::default())
}

fn dispatch_with_env(
    args: &[String],
    catalog: &RefusalCatalog,
    doctor_env: &DoctorEnv,
) -> CliResult {
    let mut json_mode = false;
    let mut world_id = env::var("FDCARE_WORLD_ID").unwrap_or_else(|_| "sim-default-001".to_owned());
    let mut component: Option<String> = None;
    let mut remote: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--world" => {
                if i + 1 >= args.len() {
                    return refuse_usage(
                        catalog,
                        "fdcare",
                        &world_id,
                        "--world requires a Sim/Replay/Shadow world identifier",
                        json_mode,
                    );
                }
                world_id = args[i + 1].clone();
                i += 2;
            }
            "--component" => {
                if i + 1 >= args.len() {
                    return refuse_usage(
                        catalog,
                        "doctor",
                        &world_id,
                        "--component requires a component name (e.g. `anchor`)",
                        json_mode,
                    );
                }
                component = Some(args[i + 1].clone());
                i += 2;
            }
            "--remote" => {
                if i + 1 >= args.len() {
                    return refuse_usage(
                        catalog,
                        "doctor",
                        &world_id,
                        "--remote requires an anchor remote URL or local bare-repo path",
                        json_mode,
                    );
                }
                remote = Some(args[i + 1].clone());
                i += 2;
            }
            "-h" | "--help" | "help" => {
                let text = render_help(catalog);
                let trace =
                    format_trace("help", 0, None, None, &world_id, catalog.refusals_digest());
                return CliResult {
                    exit_code: 0,
                    stdout: text,
                    stderr: String::new(),
                    trace_event: trace,
                };
            }
            other if other.starts_with('-') => {
                return refuse_usage(
                    catalog,
                    "fdcare",
                    &world_id,
                    &format!("unknown flag '{other}'"),
                    json_mode,
                );
            }
            other => {
                positional.push(other.to_owned());
                i += 1;
            }
        }
    }

    // INV-P3 / ODR-02: Real deployment lane is closed through M4 (`FDCARE-REF-325`, exit 7).
    if is_real_world(&world_id) {
        let refusal = catalog
            .raise(
                RefusalCode::new(325).expect("325 valid"),
                RaiseContext::new(
                    format!("world '{world_id}' targets Real lane, which is closed through M4"),
                    Locator::resource("world", world_id.clone()),
                    RefusalBasis::EthicalPolicy,
                ),
            )
            .expect("325 is active");
        let trace = format_trace(
            "world-guard",
            refusal.exit().as_u8(),
            Some("FDCARE-REF-325"),
            Some(refusal.family()),
            &world_id,
            catalog.refusals_digest(),
        );
        let stdout = if json_mode {
            format!("{}\n", refusal.to_envelope_json("world-guard", &world_id))
        } else {
            String::new()
        };
        let stderr = format!("{refusal}\n");
        return CliResult {
            exit_code: refusal.exit().as_u8(),
            stdout,
            stderr,
            trace_event: trace,
        };
    }

    if positional.is_empty() {
        let text = render_help(catalog);
        let trace = format_trace("help", 0, None, None, &world_id, catalog.refusals_digest());
        return CliResult {
            exit_code: 0,
            stdout: text,
            stderr: String::new(),
            trace_event: trace,
        };
    }

    let words: Vec<&str> = positional.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["why", code_arg] => handle_why(catalog, "why", code_arg, &world_id, json_mode),
        ["refusal", "explain", code_arg] => {
            handle_why(catalog, "refusal explain", code_arg, &world_id, json_mode)
        }
        ["why"] | ["refusal", "explain"] => refuse_usage(
            catalog,
            "why",
            &world_id,
            "missing refusal code argument; usage: `fdcare why <code>`",
            json_mode,
        ),
        ["why", ..] | ["refusal", "explain", ..] => refuse_usage(
            catalog,
            "why",
            &world_id,
            "unexpected extra arguments; usage: `fdcare why <code> [--json]`",
            json_mode,
        ),
        ["robot-docs", "refusals"] => {
            let body = format!("{}\n", catalog.render_robot_docs_refusals_json());
            let trace = format_trace(
                "robot-docs refusals",
                0,
                None,
                None,
                &world_id,
                catalog.refusals_digest(),
            );
            CliResult {
                exit_code: 0,
                stdout: body,
                stderr: String::new(),
                trace_event: trace,
            }
        }
        ["robot-docs", "exit-codes"] => {
            let body = format!("{}\n", catalog.render_robot_docs_exit_codes_json());
            let trace = format_trace(
                "robot-docs exit-codes",
                0,
                None,
                None,
                &world_id,
                catalog.families_digest(),
            );
            CliResult {
                exit_code: 0,
                stdout: body,
                stderr: String::new(),
                trace_event: trace,
            }
        }
        ["robot-docs", topic] => refuse_not_on_allowlist(
            catalog,
            "robot-docs",
            &world_id,
            &format!(
                "robot-docs topic '{topic}' unlocks in BD-055; M0 BD-028 exposes `refusals` and `exit-codes`"
            ),
            json_mode,
        ),
        ["robot-docs"] => refuse_usage(
            catalog,
            "robot-docs",
            &world_id,
            "missing topic; supported M0 topics: `refusals`, `exit-codes`",
            json_mode,
        ),
        ["doctor"] => handle_doctor(
            catalog,
            component.as_deref(),
            remote.as_deref(),
            &world_id,
            json_mode,
            doctor_env,
        ),
        ["doctor", ..] => refuse_usage(
            catalog,
            "doctor",
            &world_id,
            "unexpected positional argument; usage: `fdcare doctor --component anchor [--remote <url-or-path>] [--json]`",
            json_mode,
        ),
        other => {
            let verb_str = other.join(" ");
            refuse_not_on_allowlist(
                catalog,
                &verb_str,
                &world_id,
                &format!("verb '{verb_str}' is not yet admitted on the M0 CLI dispatch surface"),
                json_mode,
            )
        }
    }
}

fn handle_doctor(
    catalog: &RefusalCatalog,
    component: Option<&str>,
    remote_arg: Option<&str>,
    world_id: &str,
    json_mode: bool,
    doctor_env: &DoctorEnv,
) -> CliResult {
    let Some(comp) = component else {
        return refuse_usage(
            catalog,
            "doctor",
            world_id,
            "missing `--component <name>`; usage: `fdcare doctor --component anchor [--remote <url-or-path>] [--json]`",
            json_mode,
        );
    };

    if comp != "anchor" {
        return refuse_not_on_allowlist(
            catalog,
            "doctor",
            world_id,
            &format!(
                "doctor component '{comp}' is not yet active on the M0 CLI surface (BD-032 implements `--component anchor`)"
            ),
            json_mode,
        );
    }

    let remote_str = remote_arg
        .or_else(|| doctor_env.get("FDCARE_ANCHOR_REMOTE"))
        .unwrap_or("https://anchors.example.invalid/franken-deathcare/anchors.git");

    let mut failures: Vec<String> = Vec::new();
    let mut remote_writable = false;
    let mut env_leaks: Vec<&'static str> = Vec::new();

    // 1. Embedded credentials in URL (e.g. `https://token@host/...`, `https://user:pass@host/...`).
    if url_has_embedded_credentials(remote_str) {
        failures.push("anchor remote URL contains embedded credentials".to_owned());
    }

    // 2. Push/git credential environment variables exposed to the agent account.
    for &var in ANCHOR_CREDENTIAL_ENV_VARS {
        if doctor_env.get(var).is_some() {
            env_leaks.push(var);
        }
    }
    if !env_leaks.is_empty() {
        failures.push(format!(
            "agent environment exposes push credential variable(s): {}",
            env_leaks.join(", ")
        ));
    }

    // 3. SSH agent socket accessible when the anchor remote uses SSH transport.
    if is_ssh_remote(remote_str) && doctor_env.get("SSH_AUTH_SOCK").is_some() {
        failures.push(
            "SSH_AUTH_SOCK is accessible in the agent environment for an SSH anchor remote"
                .to_owned(),
        );
    }

    // 4. Local filesystem bare-repo path writability (agent must have zero write bits).
    if let Some(local_path) = resolve_local_remote_path(remote_str)
        && path_is_agent_writable(&local_path)
    {
        remote_writable = true;
        failures.push(format!(
            "agent account has write permission to local anchor remote '{}'",
            local_path.display()
        ));
    }

    if !failures.is_empty() {
        let detail = failures.join("; ");
        let refusal = catalog
            .raise(
                RefusalCode::new(239).expect("239 valid"),
                RaiseContext::new(
                    detail,
                    Locator::resource("anchor_remote", remote_str.to_owned()),
                    RefusalBasis::EpistemicRule {
                        rule: "threat-t9-anchor-separation".to_owned(),
                    },
                )
                .with_detail_hint(
                    "remove agent write permission and push credentials; only the operator account runs `xtask anchor push`",
                ),
            )
            .expect("239 is active");
        let trace = format_trace(
            "doctor",
            refusal.exit().as_u8(),
            Some("FDCARE-REF-239"),
            Some(refusal.family()),
            world_id,
            catalog.refusals_digest(),
        );
        let stdout = if json_mode {
            format!("{}\n", refusal.to_envelope_json("doctor", world_id))
        } else {
            String::new()
        };
        let stderr = format!("{refusal}\n");
        return CliResult {
            exit_code: refusal.exit().as_u8(),
            stdout,
            stderr,
            trace_event: trace,
        };
    }

    let stdout = if json_mode {
        format!(
            "{{\"ok\":true,\"component\":\"anchor\",\"world_id\":\"{}\",\"remote\":\"{}\",\"agent_has_write_credential\":false,\"remote_writable\":{},\"checks_passed\":4,\"refusal\":null,\"no_claims\":{{\"execution_authorized\":false,\"regulatory_compliance_claim\":false,\"identity_verification_claim\":false,\"custody_attestation_claim\":false,\"disposition_authorization_claim\":false,\"remains_release_claim\":false,\"trust_funding_claim\":false,\"care_fund_adequacy_claim\":false,\"consumer_disclosure_claim\":false,\"legal_requirement_statement\":false,\"inventory_saleability_claim\":false,\"financial_statement_claim\":false}}}}\n",
            escape_json(world_id),
            escape_json(remote_str),
            remote_writable,
        )
    } else {
        format!(
            "doctor component=anchor status=ok world={world_id}\n\
             remote: {remote_str}\n\
             agent_has_write_credential: false\n\
             remote_writable: {remote_writable}\n\
             checks_passed: 4\n"
        )
    };
    let trace = format_trace("doctor", 0, None, None, world_id, catalog.refusals_digest());
    CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: trace,
    }
}

fn url_has_embedded_credentials(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(scheme_pos) = trimmed.find("://") else {
        return false;
    };
    let scheme = &trimmed[..scheme_pos];
    let after_scheme = &trimmed[scheme_pos + 3..];
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(after_scheme);
    let Some(at_pos) = authority.rfind('@') else {
        return false;
    };
    let userinfo = &authority[..at_pos];
    if userinfo.is_empty() {
        return false;
    }
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        return true;
    }
    userinfo.contains(':')
}

fn is_ssh_remote(remote: &str) -> bool {
    let trimmed = remote.trim();
    trimmed.starts_with("ssh://")
        || (!trimmed.contains("://")
            && !trimmed.starts_with('/')
            && !trimmed.starts_with('.')
            && trimmed.contains('@')
            && trimmed.contains(':'))
}

fn resolve_local_remote_path(remote: &str) -> Option<std::path::PathBuf> {
    let trimmed = remote.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        return Some(std::path::PathBuf::from(rest));
    }
    if trimmed.contains("://") || is_ssh_remote(trimmed) {
        return None;
    }
    Some(std::path::PathBuf::from(trimmed))
}

fn path_is_agent_writable(root: &Path) -> bool {
    let candidates = [root.to_path_buf(), root.join("objects"), root.join("refs")];
    for p in candidates {
        let Ok(meta) = fs::metadata(&p) else {
            continue;
        };
        #[cfg(unix)]
        {
            if (meta.permissions().mode() & 0o222) != 0 {
                return true;
            }
        }
        #[cfg(not(unix))]
        {
            if !meta.permissions().readonly() {
                return true;
            }
        }
    }
    false
}

fn handle_why(
    catalog: &RefusalCatalog,
    verb: &str,
    code_arg: &str,
    world_id: &str,
    json_mode: bool,
) -> CliResult {
    match catalog.explain(code_arg) {
        Ok(expl) => render_why_ok(catalog, verb, &expl, world_id, json_mode),
        Err(unk) => render_unknown_code(catalog, verb, &unk, world_id, json_mode),
    }
}

fn render_why_ok(
    catalog: &RefusalCatalog,
    verb: &str,
    expl: &WhyExplanation,
    world_id: &str,
    json_mode: bool,
) -> CliResult {
    let stdout = if json_mode {
        format!("{}\n", expl.to_json())
    } else {
        expl.render_text()
    };
    let trace = format_trace(
        verb,
        0,
        Some(&expl.id),
        expl.family.as_deref(),
        world_id,
        catalog.refusals_digest(),
    );
    CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: trace,
    }
}

fn render_unknown_code(
    catalog: &RefusalCatalog,
    verb: &str,
    unk: &UnknownCodeRefusal,
    world_id: &str,
    json_mode: bool,
) -> CliResult {
    let trace = format_trace(
        verb,
        unk.refusal.exit().as_u8(),
        Some("FDCARE-REF-346"),
        Some(unk.refusal.family()),
        world_id,
        catalog.refusals_digest(),
    );
    let stdout = if json_mode {
        format!("{}\n", unk.refusal.to_envelope_json(verb, world_id))
    } else {
        String::new()
    };
    let mut stderr = format!("{}\n", unk.refusal);
    stderr.push_str("nearest valid codes:\n");
    for n in &unk.nearest {
        stderr.push_str(&format!(
            "  {} {} [{} exit={}]\n",
            n.code,
            n.name,
            n.family,
            n.exit.as_u8()
        ));
    }
    CliResult {
        exit_code: unk.refusal.exit().as_u8(),
        stdout,
        stderr,
        trace_event: trace,
    }
}

fn refuse_usage(
    catalog: &RefusalCatalog,
    verb: &str,
    world_id: &str,
    detail: &str,
    json_mode: bool,
) -> CliResult {
    let refusal = catalog
        .raise(
            RefusalCode::new(346).expect("346 valid"),
            RaiseContext::new(
                detail.to_owned(),
                Locator::resource("cli", verb),
                RefusalBasis::EpistemicRule {
                    rule: "cli-usage".to_owned(),
                },
            )
            .with_detail_hint("run `fdcare --help` or `fdcare why 340`"),
        )
        .expect("346 is active");
    let trace = format_trace(
        verb,
        refusal.exit().as_u8(),
        Some("FDCARE-REF-346"),
        Some(refusal.family()),
        world_id,
        catalog.refusals_digest(),
    );
    let stdout = if json_mode {
        format!("{}\n", refusal.to_envelope_json(verb, world_id))
    } else {
        String::new()
    };
    CliResult {
        exit_code: refusal.exit().as_u8(),
        stdout,
        stderr: format!("{refusal}\n"),
        trace_event: trace,
    }
}

fn refuse_not_on_allowlist(
    catalog: &RefusalCatalog,
    verb: &str,
    world_id: &str,
    detail: &str,
    json_mode: bool,
) -> CliResult {
    let refusal = catalog
        .raise(
            RefusalCode::new(524).expect("524 valid"),
            RaiseContext::new(
                detail.to_owned(),
                Locator::resource("verb", verb),
                RefusalBasis::EpistemicRule {
                    rule: "allowlist-m0".to_owned(),
                },
            ),
        )
        .expect("524 is active");
    let trace = format_trace(
        verb,
        refusal.exit().as_u8(),
        Some("FDCARE-REF-524"),
        Some(refusal.family()),
        world_id,
        catalog.refusals_digest(),
    );
    let stdout = if json_mode {
        format!("{}\n", refusal.to_envelope_json(verb, world_id))
    } else {
        String::new()
    };
    CliResult {
        exit_code: refusal.exit().as_u8(),
        stdout,
        stderr: format!("{refusal}\n"),
        trace_event: trace,
    }
}

fn is_real_world(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    lower == "real"
        || lower.starts_with("real-")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod-")
        || lower.starts_with("prod_")
}

fn render_help(catalog: &RefusalCatalog) -> String {
    format!(
        "fdcare (M0 CLI surface; refusals_digest={})\n\n\
         USAGE:\n  \
           fdcare why <code> [--json]\n  \
           fdcare refusal explain <code> [--json]\n  \
           fdcare robot-docs refusals [--json]\n  \
           fdcare robot-docs exit-codes [--json]\n  \
           fdcare doctor --component anchor [--remote <url-or-path>] [--json]\n\n\
         OPTIONS:\n  \
           --json            Emit deterministic JSON output\n  \
           --world <id>      Target Sim/Replay/Shadow world (Real refused with FDCARE-REF-325)\n  \
           --component <c>   Component for `doctor` (`anchor`)\n  \
           --remote <url>    Anchor remote URL or local bare-repo path for `doctor --component anchor`\n  \
           -h, --help        Show this help\n",
        catalog.refusals_digest()
    )
}

fn format_trace(
    verb: &str,
    exit_code: u8,
    code: Option<&str>,
    family: Option<&str>,
    world_id: &str,
    registry_digest: &str,
) -> String {
    let code_json = match code {
        Some(c) => format!("\"{}\"", escape_json(c)),
        None => "null".to_owned(),
    };
    let fam_json = match family {
        Some(f) => format!("\"{}\"", escape_json(f)),
        None => "null".to_owned(),
    };
    format!(
        "{{\"event\":\"cli_dispatch\",\"verb\":\"{}\",\"exit\":{},\"code\":{},\"family\":{},\"world_id\":\"{}\",\"registry_digest\":\"{}\"}}",
        escape_json(verb),
        exit_code,
        code_json,
        fam_json,
        escape_json(world_id),
        escape_json(registry_digest),
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> CliResult {
        let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        dispatch(&owned, RefusalCatalog::embedded_m0())
    }

    #[test]
    fn why_and_refusal_explain_alias_match_registry_byte_for_byte() {
        let a = run(&["why", "340"]);
        let b = run(&["refusal", "explain", "FDCARE-REF-340"]);
        assert_eq!(a.exit_code, 0);
        assert_eq!(b.exit_code, 0);
        assert_eq!(a.stdout, b.stdout);
        assert!(a.stdout.contains("FDCARE-REF-340 — ReservedActByAgent"));
        assert!(a.stdout.contains("family: AUTH-SAFE"));
        assert!(a.stdout.contains("exit: 7"));
        assert!(a.stdout.contains("recovery: RequestHumanAct"));
        assert!(
            a.stdout
                .contains("fix_hint: `fdcare act packet <subject> <ActId>`")
        );

        let aj = run(&["why", "340", "--json"]);
        let bj = run(&["refusal", "explain", "340", "--json"]);
        assert_eq!(aj.exit_code, 0);
        assert_eq!(aj.stdout, bj.stdout);
        assert!(aj.stdout.contains("\"id\":\"FDCARE-REF-340\""));
        assert!(aj.stdout.contains("\"family\":\"AUTH-SAFE\""));
        assert!(aj.stdout.contains("\"exit\":7"));
    }

    #[test]
    fn why_golden_30_codes_across_all_exit_families_2_through_9() {
        // 30 active codes spanning all 8 refusal exit classes (2..=9) and major sub-families.
        let golden_30: [u16; 30] = [
            // exit 2
            322, 345, 346, // exit 3
            100, 109, 110, 128, 152, 200, 220, 241, 248, 262, 503, 700, // exit 4
            182, 502, // exit 5
            509, 515, // exit 6
            231, 233, 513, // exit 7
            215, 257, 325, 332, 340, 490, // exit 8
            524, // exit 9
            506,
        ];
        // Also verify 516 (second exit-9 code) and 235 (VERIFY exit 8).
        let catalog = RefusalCatalog::embedded_m0();
        let mut covered_exits = std::collections::BTreeSet::new();
        for code in golden_30.into_iter().chain([235, 516]) {
            let res = run(&["why", &code.to_string(), "--json"]);
            assert_eq!(res.exit_code, 0, "why {code} failed: {}", res.stderr);
            let expected = catalog.explain(&code.to_string()).expect("active code");
            assert_eq!(res.stdout, format!("{}\n", expected.to_json()));
            covered_exits.insert(expected.exit.unwrap().as_u8());
        }
        assert_eq!(
            covered_exits.into_iter().collect::<Vec<_>>(),
            vec![2, 3, 4, 5, 6, 7, 8, 9]
        );
    }

    #[test]
    fn tombstones_unknown_codes_real_world_and_off_allowlist_verbs() {
        // Tombstone 181 -> superseded_by 533
        let t = run(&["why", "181", "--json"]);
        assert_eq!(t.exit_code, 0);
        assert!(t.stdout.contains("\"status\":\"tombstoned\""));
        assert!(t.stdout.contains("\"superseded_by\":\"FDCARE-REF-533\""));

        // Unknown code -> FDCARE-REF-346 exit 2 with nearest valid codes
        let u = run(&["why", "999", "--json"]);
        assert_eq!(u.exit_code, 2);
        assert!(u.stdout.contains("\"code\":\"FDCARE-REF-346\""));
        assert!(u.stdout.contains("FDCARE-REF-772"));
        assert!(u.stderr.contains("nearest valid codes:"));

        // Real world -> FDCARE-REF-325 exit 7
        let rw = run(&["--world", "real-prod-001", "why", "340", "--json"]);
        assert_eq!(rw.exit_code, 7);
        assert!(rw.stdout.contains("\"code\":\"FDCARE-REF-325\""));
        assert!(
            rw.stdout
                .contains("\"fix_cmd\":{\"verb\":\"world list\",\"argv\":[]}")
        );

        // Off-allowlist verb -> FDCARE-REF-524 exit 8
        let bad = run(&["mint-human-act", "--json"]);
        assert_eq!(bad.exit_code, 8);
        assert!(bad.stdout.contains("\"code\":\"FDCARE-REF-524\""));

        // robot-docs hooks
        let rd_ref = run(&["robot-docs", "refusals", "--json"]);
        assert_eq!(rd_ref.exit_code, 0);
        assert!(rd_ref.stdout.contains("\"active_count\":360"));
        assert!(rd_ref.stdout.contains("\"tombstoned_count\":4"));

        let rd_ex = run(&["robot-docs", "exit-codes", "--json"]);
        assert_eq!(rd_ex.exit_code, 0);
        assert!(rd_ex.stdout.contains("\"family_count\":71"));
    }

    #[test]
    fn doctor_component_anchor_enforces_no_agent_write_credentials_and_read_only_remote() {
        let catalog = RefusalCatalog::embedded_m0();
        let run_env = |args: &[&str], env: &DoctorEnv| {
            let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
            dispatch_with_env(&owned, catalog, env)
        };

        // 1. Clean HTTPS remote with zero credentials in agent env -> exit 0.
        let clean_env = DoctorEnv::default();
        let ok = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "https://anchors.example.invalid/org/anchors.git",
                "--json",
            ],
            &clean_env,
        );
        assert_eq!(ok.exit_code, 0, "stderr: {}", ok.stderr);
        assert!(ok.stdout.contains("\"ok\":true"));
        assert!(ok.stdout.contains("\"component\":\"anchor\""));
        assert!(ok.stdout.contains("\"agent_has_write_credential\":false"));
        assert!(ok.stdout.contains("\"execution_authorized\":false"));

        // 2. Embedded token in HTTPS URL -> FDCARE-REF-239 (exit 8).
        let cred_url = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "https://tok_secret@anchors.example.invalid/org/anchors.git",
                "--json",
            ],
            &clean_env,
        );
        assert_eq!(cred_url.exit_code, 8);
        assert!(cred_url.stdout.contains("\"code\":\"FDCARE-REF-239\""));

        // 3. Push credential env var leaked to agent -> FDCARE-REF-239 (exit 8).
        let mut leak_env = DoctorEnv::default();
        leak_env.vars.insert(
            "FDCARE_ANCHOR_PUSH_KEY".to_owned(),
            "/etc/keys/operator.key".to_owned(),
        );
        let env_fail = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "https://anchors.example.invalid/org/anchors.git",
                "--json",
            ],
            &leak_env,
        );
        assert_eq!(env_fail.exit_code, 8);
        assert!(env_fail.stdout.contains("\"code\":\"FDCARE-REF-239\""));

        // 4. SSH remote with SSH_AUTH_SOCK exposed -> FDCARE-REF-239 (exit 8).
        let mut ssh_env = DoctorEnv::default();
        ssh_env.vars.insert(
            "SSH_AUTH_SOCK".to_owned(),
            "/var/run/ssh-agent.sock".to_owned(),
        );
        let ssh_fail = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "git@anchors.example.invalid:org/anchors.git",
                "--json",
            ],
            &ssh_env,
        );
        assert_eq!(ssh_fail.exit_code, 8);
        assert!(ssh_fail.stdout.contains("\"code\":\"FDCARE-REF-239\""));

        // 5. Local bare-repo path writability: writable dir refuses 239; read-only (0555) passes 0.
        #[cfg(unix)]
        {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("target")
                .join("test-tmp")
                .join(format!("doctor-anchor-{}", std::process::id()));
            fs::create_dir_all(&dir).expect("create test dir");
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("chmod 0755");
            let dir_str = dir.to_string_lossy().into_owned();

            let writable_res = run_env(
                &[
                    "doctor",
                    "--component",
                    "anchor",
                    "--remote",
                    &dir_str,
                    "--json",
                ],
                &clean_env,
            );
            assert_eq!(writable_res.exit_code, 8);
            assert!(writable_res.stdout.contains("\"code\":\"FDCARE-REF-239\""));

            fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).expect("chmod 0555");
            let ro_res = run_env(
                &[
                    "doctor",
                    "--component",
                    "anchor",
                    "--remote",
                    &dir_str,
                    "--json",
                ],
                &clean_env,
            );
            assert_eq!(ro_res.exit_code, 0, "stderr: {}", ro_res.stderr);
            assert!(ro_res.stdout.contains("\"remote_writable\":false"));
            // Restore 0755 so future test runs under target/ can reuse it cleanly.
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o755));
        }

        // 6. Missing --component -> 346 (exit 2); unknown component -> 524 (exit 8); Real -> 325 (exit 7).
        assert_eq!(run_env(&["doctor", "--json"], &clean_env).exit_code, 2);
        assert_eq!(
            run_env(
                &["doctor", "--component", "unknown-future", "--json"],
                &clean_env,
            )
            .exit_code,
            8
        );
        assert_eq!(
            run_env(
                &[
                    "--world",
                    "real-prod-001",
                    "doctor",
                    "--component",
                    "anchor",
                    "--json",
                ],
                &clean_env,
            )
            .exit_code,
            7
        );
    }
}
