//! Primary operator and agent CLI binary `fdcare` (U layer, plan §11.5, §28, §30.5; BD-028).
//!
//! # Active M0 Surface (BD-028; full M0 verb surface completes in BD-055)
//!
//! Every admitted verb matches a row in `registries/verbs.toml` at M0:
//! - `fdcare why <code> [--json]` (and registered alias `fdcare refusal explain <code> [--json]`)
//! - `fdcare robot-docs refusals [--json]`
//! - `fdcare robot-docs exit-codes [--json]`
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

#![forbid(unsafe_code)]

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode as ProcessExitCode;

use fdcare_core::refusal::{
    Locator, RaiseContext, RefusalBasis, RefusalCatalog, RefusalCode, UnknownCodeRefusal,
    WhyExplanation,
};
use fdcare_core::registry::Milestone;

/// Structured CLI execution output used by both `main()` and unit tests.
#[derive(Clone, PartialEq, Eq, Debug)]
struct CliResult {
    exit_code: u8,
    stdout: String,
    stderr: String,
    trace_event: String,
}

fn main() -> ProcessExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let catalog = load_catalog_or_embedded();
    let result = dispatch(&args, &catalog);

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

fn dispatch(args: &[String], catalog: &RefusalCatalog) -> CliResult {
    let mut json_mode = false;
    let mut world_id = env::var("FDCARE_WORLD_ID").unwrap_or_else(|_| "sim-default-001".to_owned());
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
        "fdcare (M0 refusal & robot-docs surface; refusals_digest={})\n\n\
         USAGE:\n  \
           fdcare why <code> [--json]\n  \
           fdcare refusal explain <code> [--json]\n  \
           fdcare robot-docs refusals [--json]\n  \
           fdcare robot-docs exit-codes [--json]\n\n\
         OPTIONS:\n  \
           --json            Emit deterministic JSON output\n  \
           --world <id>      Target Sim/Replay/Shadow world (Real refused with FDCARE-REF-325)\n  \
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
}
