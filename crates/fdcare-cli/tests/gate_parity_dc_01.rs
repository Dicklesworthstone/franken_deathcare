//! Integration acceptance suite for `BD-055` / `GATE-PARITY-DC-01` (`FMT-VERBS-1`, §28.4–§28.7,
//! §28.11, §28.13, App. H.2, `fuzz:fmt-verbs-1`).
//!
//! Verifies:
//! - Single source of truth (`registries/verbs.toml`): CLI leaves, bash/zsh/fish completions,
//!   all 12 `robot-docs` topics, root & per-verb `--help`, and `mcp_projection.json` regenerate
//!   deterministically with zero drift against checked-in goldens.
//! - Zero `fdcare-mcp` crate at M0 (`GATE-SCOPE-01`); `VerbRow.mcp` caps and exclusions enforced.
//! - Every `fdcare` verb `--json` invocation emits a real sealed `FMT-ENV-1` envelope.
//! - All planted negatives fail loudly naming the offending verb/topic/path.
//! - Real compiled `fdcare` binary enforces `346` edit-distance-1 / `id_discovery`, `524` above
//!   M0 allowlist, alias stderr canonical notice, `< 80`-line help/guide + 4-line footer, and
//!   non-TTY / env hygiene (never exits `1`).
//! - Structured non-PII JSONL audit trace written to `target/test-logs/gate-parity-dc-01.jsonl`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_claim::envelope::{Envelope, MAX_ENVELOPE_BYTES, VerifyOptions};
use fdcare_claim::noclaim::NoClaimFlags;
use fdcare_cli::robot_docs::{
    ROBOT_DOCS_TOPICS, RobotDocsQuery, RobotDocsSources, RobotDocsTopic, render_topic,
};
use fdcare_cli::verbs::{
    McpProjection, PINNED_RESERVED_ACTS_TOML, VerbLoadOptions, VerbRegistry,
    build_minimal_fmt_verbs_1_toml, extract_active_refusal_codes, extract_reserved_act_ids,
    run_fmt_verbs_1_decoder_fuzz, verify_help_budget_and_footer,
};
use fdcare_core::ids::Digest32;
use fdcare_core::refusal::{PINNED_REFUSALS_TOML, RefusalCatalog};
use fdcare_core::registry::{Milestone, canonical_digest, parse_toml};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("fdcare-cli lives under crates/fdcare-cli")
        .to_path_buf()
}

fn log_path() -> PathBuf {
    repo_root().join("target/test-logs/gate-parity-dc-01.jsonl")
}

fn append_log(event: &str, artifact: &str, outcome: &str, digest: &str) {
    let p = log_path();
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(
            f,
            "{{\"schema_version\":1,\"gate\":\"GATE-PARITY-DC-01\",\"event\":\"{event}\",\"artifact\":\"{artifact}\",\"outcome\":\"{outcome}\",\"digest\":\"{digest}\"}}"
        );
    }
}

fn fdcare_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fdcare"))
}

fn parity_goldens_dir(root: &Path) -> PathBuf {
    root.join("crates/fdcare-cli/tests/goldens/cli_parity")
}

/// Generate the complete canonical map of parity golden filename -> exact bytes from `verbs` and
/// `catalog` (zero hand-kept verb list).
fn generate_all_parity_artifacts(
    verbs: &VerbRegistry,
    catalog: &RefusalCatalog,
    sources: &RobotDocsSources,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    out.insert(
        "completions.bash".to_owned(),
        verbs.render_completions_bash(),
    );
    out.insert("completions.zsh".to_owned(), verbs.render_completions_zsh());
    out.insert(
        "completions.fish".to_owned(),
        verbs.render_completions_fish(),
    );
    out.insert(
        "mcp_projection.json".to_owned(),
        verbs.render_mcp_projection_json(),
    );
    out.insert("root_help.txt".to_owned(), verbs.render_root_help());

    for topic_str in ROBOT_DOCS_TOPICS {
        let topic = RobotDocsTopic::parse(topic_str).expect("valid topic");
        let rendered = render_topic(topic, &RobotDocsQuery::default(), verbs, catalog, sources)
            .unwrap_or_else(|e| panic!("render topic {topic_str} failed: {}", e.detail));
        let fname = format!("robot_docs_{}.txt", topic_str.replace('-', "_"));
        out.insert(fname, rendered.text);
    }
    out
}

/// Extract every wired `"verb-*"` dispatch binding arm from `crates/fdcare-cli/src/main.rs`.
fn extract_wired_verb_ids_from_main_rs(src: &str) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let Some(start) = src.find("fn dispatch_active_verb(") else {
        return ids;
    };
    let tail = &src[start..];
    let body_end = tail.find("\n}\n").unwrap_or(tail.len());
    let body = &tail[..body_end];
    let mut rest = body;
    while let Some(pos) = rest.find("\"verb-") {
        let after = &rest[pos + 1..];
        if let Some(end_q) = after.find('"') {
            let id = &after[..end_q];
            if id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                ids.insert(id.to_owned());
            }
            rest = &after[end_q + 1..];
        } else {
            break;
        }
    }
    ids
}

fn verify_sealed_envelope(raw: &str, catalog: &RefusalCatalog) -> Envelope {
    assert!(
        raw.trim().len() <= MAX_ENVELOPE_BYTES,
        "envelope exceeded 32,768 B: {} B",
        raw.trim().len()
    );
    let env = Envelope::decode_and_verify(
        raw.trim(),
        &VerifyOptions {
            catalog: Some(catalog),
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap_or_else(|e| panic!("FMT-ENV-1 verification failed: {e}\nraw={raw}"));
    assert_eq!(env.flags(), NoClaimFlags::ALL_FALSE);
    env
}

fn check_artifacts_against_dir(
    expected: &BTreeMap<String, String>,
    dir: &Path,
) -> Result<(), Vec<String>> {
    let mut diffs = Vec::new();
    for (fname, want) in expected {
        let path = dir.join(fname);
        match fs::read_to_string(&path) {
            Ok(got) if got == *want => {}
            Ok(got) => diffs.push(format!(
                "drift in {}: expected {} bytes (b3={}), got {} bytes (b3={})",
                path.display(),
                want.len(),
                Digest32::blake3(want.as_bytes()).to_hex(),
                got.len(),
                Digest32::blake3(got.as_bytes()).to_hex(),
            )),
            Err(e) => diffs.push(format!("missing golden {}: {e}", path.display())),
        }
    }
    if diffs.is_empty() { Ok(()) } else { Err(diffs) }
}

#[test]
fn bash_completion_matches_every_active_verb_and_alias() {
    let verbs = VerbRegistry::embedded_m0();
    let script = parity_goldens_dir(&repo_root()).join("completions.bash");
    assert_eq!(
        fs::read_to_string(&script).unwrap(),
        verbs.render_completions_bash()
    );
    let mut expected = BTreeMap::new();
    for row in verbs.active_rows() {
        for path in std::iter::once(&row.name).chain(&row.aliases) {
            expected.insert(format!("{path} -"), row.all_valid_flags());
        }
    }
    for (query, word) in [
        ("ops capacity sh", "show"),
        ("case show C-1-2 --prot", "--protected-after"),
        (
            "ops capacity show --class cooler-bay --prot",
            "--protected-after",
        ),
        ("robot-docs gui", "guide"),
        ("completions ba", "bash"),
    ] {
        expected.insert(query.to_owned(), BTreeSet::from([word.to_owned()]));
    }
    expected.insert("ops snapshotter --prot".to_owned(), BTreeSet::new());
    // Exercise the generated patterns in Bash. A string search also accepts unreachable
    // cases such as a three-word command dispatched on just its first two words.
    let output = Command::new("bash")
        .env_clear()
        .args([
            "--noprofile",
            "--norc",
            "-c",
            r#"
            source "$1" || exit 1
            shift
            for query in "$@"; do
                read -r -a COMP_WORDS <<< "fdcare $query"
                COMP_CWORD=$((${#COMP_WORDS[@]} - 1))
                _fdcare_completions || exit 2
                printf '%s\n' "${COMPREPLY[*]}"
            done
        "#,
            "fdcare-completion-test",
        ])
        .arg(&script)
        .args(expected.keys())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), expected.len());
    for ((query, words), line) in expected.iter().zip(stdout.lines()) {
        let actual: BTreeSet<_> = line.split_whitespace().map(str::to_owned).collect();
        assert_eq!(&actual, words, "fdcare {query}");
    }
}

#[test]
fn gate_parity_dc_01_goldens_bijection_determinism_and_no_mcp_crate_at_m0() {
    let root = repo_root();
    let lp = log_path();
    let verbs = VerbRegistry::embedded_m0();
    let catalog = RefusalCatalog::embedded_m0();
    let sources = RobotDocsSources::embedded();

    // 1. Zero `fdcare-mcp` crate at M0 (`GATE-SCOPE-01`).
    assert!(
        !root.join("crates/fdcare-mcp").exists(),
        "crates/fdcare-mcp MUST NOT exist at M0 (log: {})",
        lp.display()
    );
    let root_cargo = fs::read_to_string(root.join("Cargo.toml")).expect("read Cargo.toml");
    assert!(
        !root_cargo.contains("fdcare-mcp"),
        "workspace Cargo.toml MUST NOT reference fdcare-mcp at M0 (log: {})",
        lp.display()
    );

    // 2. Regenerate twice -> 100% byte-identical across every single artifact.
    let gen_a = generate_all_parity_artifacts(verbs, catalog, &sources);
    let gen_b = generate_all_parity_artifacts(verbs, catalog, &sources);
    assert_eq!(
        gen_a,
        gen_b,
        "regenerating parity artifacts twice diverged (log: {})",
        lp.display()
    );
    assert_eq!(
        gen_a.len(),
        17,
        "expected 3 completions + 1 MCP projection + 1 root help + 12 robot-docs = 17 goldens"
    );

    // 3. Checked-in goldens match generated artifacts with 0 drift.
    let gdir = parity_goldens_dir(&root);
    if let Err(diffs) = check_artifacts_against_dir(&gen_a, &gdir) {
        panic!(
            "GATE-PARITY-DC-01 golden drift detected (log: {}):\n{}",
            lp.display(),
            diffs.join("\n")
        );
    }
    for (fname, content) in &gen_a {
        append_log(
            "golden_verified",
            fname,
            "ok",
            &Digest32::blake3(content.as_bytes()).to_hex(),
        );
    }

    // 4. Bidirectional bijection: every wired CLI leaf in main.rs exists as active M0 in verbs.toml,
    //    AND every active M0 verb in verbs.toml appears in help, completions, robot-docs, & MCP.
    let main_src =
        fs::read_to_string(root.join("crates/fdcare-cli/src/main.rs")).expect("read main.rs");
    let wired_ids = extract_wired_verb_ids_from_main_rs(&main_src);
    assert!(
        wired_ids.len() >= 4,
        "expected >= 4 wired verb handler arms in main.rs, found {wired_ids:?}"
    );
    let active_ids: BTreeSet<String> = verbs.active_rows().iter().map(|r| r.id.clone()).collect();
    for wid in &wired_ids {
        assert!(
            active_ids.contains(wid),
            "CLI leaf '{wid}' in main.rs has no active M0 row in registries/verbs.toml (log: {})",
            lp.display()
        );
    }
    for aid in &active_ids {
        assert!(
            wired_ids.contains(aid),
            "active M0 verb '{aid}' in registries/verbs.toml has no wired handler in main.rs (log: {})",
            lp.display()
        );
    }

    let bash = &gen_a["completions.bash"];
    let zsh = &gen_a["completions.zsh"];
    let fish = &gen_a["completions.fish"];
    let mcp = &gen_a["mcp_projection.json"];
    let root_help = &gen_a["root_help.txt"];
    let guide = &gen_a["robot_docs_guide.txt"];
    let examples = &gen_a["robot_docs_examples.txt"];

    verify_help_budget_and_footer("root --help", root_help).expect("root help <80 + footer");
    verify_help_budget_and_footer("robot-docs guide", guide).expect("guide <80 + footer");

    for row in verbs.active_rows() {
        assert!(
            root_help.contains(&row.name),
            "root help missing {}",
            row.name
        );
        assert!(guide.contains(&row.name), "guide missing {}", row.name);
        assert!(
            examples.contains(&row.name),
            "examples missing {}",
            row.name
        );
        let first_tok = row.name_tokens()[0];
        assert!(
            bash.contains(first_tok),
            "bash completion missing {}",
            row.name
        );
        assert!(
            zsh.contains(&row.name),
            "zsh completion missing {}",
            row.name
        );
        assert!(
            fish.contains(first_tok),
            "fish completion missing {}",
            row.name
        );
        assert!(
            mcp.contains(&format!("\"verb\":\"{}\"", row.name)),
            "MCP projection missing {}",
            row.name
        );

        let vhelp = verbs.render_verb_help(row);
        verify_help_budget_and_footer(&format!("{} --help", row.name), &vhelp)
            .unwrap_or_else(|e| panic!("{e} (log: {})", lp.display()));
    }

    // 5. `reserved-acts` lists ALL 41 rows from `registries/reserved_acts.toml` as
    //    "agent prepares, human performs" with roles named.
    let res_acts_txt = &gen_a["robot_docs_reserved_acts.txt"];
    let all_41 = extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML).expect("41 reserved acts");
    assert_eq!(all_41.len(), 41, "expected 41 unique reserved acts");
    for act_id in &all_41 {
        assert!(
            res_acts_txt.contains(&format!("{act_id} — agent prepares, human performs")),
            "robot-docs reserved-acts missing '{act_id}' rule line (log: {})",
            lp.display()
        );
    }

    // 6. Every `fdcare ...` `fix_cmd` in `registries/refusals.toml` parses against `verbs.toml`.
    for entry in catalog.active_entries().values() {
        for fc in entry
            .live_fix_cmd
            .iter()
            .chain(entry.planned_fix_cmd.iter())
        {
            if fc.program == "fdcare" {
                let rendered = fdcare_cli::verbs::format_command_template(fc);
                verbs.parse_fix_cmd(&rendered).unwrap_or_else(|e| {
                    panic!(
                        "refusal {} fix_cmd '{rendered}' failed to parse against verbs.toml: {e} (log: {})",
                        entry.id,
                        lp.display()
                    )
                });
            }
        }
    }

    append_log("gate_pass", "GATE-PARITY-DC-01", "passed", verbs.digest());
}

#[test]
fn gate_parity_dc_01_planted_negatives_all_fail_with_exact_diagnostics() {
    let root = repo_root();
    let verbs = VerbRegistry::embedded_m0();
    let catalog = RefusalCatalog::embedded_m0();
    let sources = RobotDocsSources::embedded();
    let active_codes = extract_active_refusal_codes(PINNED_REFUSALS_TOML).expect("codes");
    let reserved_acts = extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML).expect("acts");

    // Planted negative 1: CLI leaf present in code without active `verbs.toml` row.
    let planted_main = "fn dispatch_active_verb() { match row.id.as_str() { \"verb-why\" => {} \"verb-unregistered-ghost\" => {} _ => {} } }\n";
    let planted_ids = extract_wired_verb_ids_from_main_rs(planted_main);
    let active_ids: BTreeSet<String> = verbs.active_rows().iter().map(|r| r.id.clone()).collect();
    let unbacked: Vec<_> = planted_ids.difference(&active_ids).cloned().collect();
    assert_eq!(
        unbacked,
        vec!["verb-unregistered-ghost".to_owned()],
        "planted CLI leaf without verbs.toml row must be caught"
    );

    // Planted negative 2: Hand-edited completion, robot-docs, and MCP projection manifest files
    // each fail parity check naming the exact drifted file path.
    let sb = root
        .join("target/test-tmp")
        .join(format!("parity-planted-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sb);
    fs::create_dir_all(&sb).expect("create planted sandbox");
    let expected = generate_all_parity_artifacts(verbs, catalog, &sources);
    for (fname, content) in &expected {
        fs::write(sb.join(fname), content).expect("seed sandbox golden");
    }

    for target_file in [
        "completions.bash",
        "robot_docs_guide.txt",
        "mcp_projection.json",
    ] {
        let p = sb.join(target_file);
        let orig = fs::read_to_string(&p).expect("read orig");
        fs::write(&p, format!("{orig}# hand-edited-drift\n")).expect("write tampered");
        let errs = check_artifacts_against_dir(&expected, &sb)
            .expect_err("hand-edited artifact must fail GATE-PARITY-DC-01");
        assert!(
            errs.iter().any(|e| e.contains(target_file)),
            "drift error must name '{target_file}', got {errs:?}"
        );
        fs::write(&p, orig).expect("restore orig");
    }
    let _ = fs::remove_dir_all(&sb);

    // Planted negative 3: `--help` or `guide` >= 80 lines OR missing 4-line footer fails.
    let over_80 = (0..82)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        verify_help_budget_and_footer("planted-over-80", &over_80).is_err(),
        ">= 80 lines must fail help budget check"
    );
    let no_footer = "fdcare help\nmissing footer\n";
    assert!(
        verify_help_budget_and_footer("planted-no-footer", no_footer).is_err(),
        "missing 4-line AGENT/AUTOMATION footer must fail"
    );

    // Planted negative 4: `VerbRegistry` rejects MCP exposure of `admin`/`attest`/override,
    // > 7 tools per cluster, `worlds` containing `real`, reserved act as `action_class`,
    // `exits = [9]` without `occurrence_key`, and tampered digest.
    let minimal = build_minimal_fmt_verbs_1_toml(false);
    let no_digest_opts = VerbLoadOptions {
        active_milestone: Milestone::M0,
        verify_digest: false,
        allow_n_minus_1: false,
    };

    let admin_in_mcp = minimal.replace("kind = \"read\"", "kind = \"admin\"");
    assert_eq!(
        VerbRegistry::from_toml(
            &admin_in_mcp,
            Some(&reserved_acts),
            Some(&active_codes),
            no_digest_opts
        )
        .expect_err("admin in MCP must fail")
        .rule,
        "fmt-verbs-1.mcp_exclusion"
    );

    let real_world = minimal.replace("worlds = [\"sim\"]", "worlds = [\"real\"]");
    assert_eq!(
        VerbRegistry::from_toml(
            &real_world,
            Some(&reserved_acts),
            Some(&active_codes),
            no_digest_opts
        )
        .expect_err("real world must fail")
        .refusal_code,
        325
    );

    let reserved_ac = minimal.replace(
        "action_class = \"ac.ops.read\"",
        "action_class = \"DispositionReleased\"",
    );
    assert_eq!(
        VerbRegistry::from_toml(
            &reserved_ac,
            Some(&reserved_acts),
            Some(&active_codes),
            no_digest_opts
        )
        .expect_err("reserved act as action_class must fail")
        .refusal_code,
        340
    );

    let exit9_no_key = minimal.replace("exits = [0]", "exits = [0, 9]");
    assert_eq!(
        VerbRegistry::from_toml(
            &exit9_no_key,
            Some(&reserved_acts),
            Some(&active_codes),
            no_digest_opts
        )
        .expect_err("exit 9 without occurrence_key must fail")
        .rule,
        "fmt-verbs-1.exit_9_key"
    );

    // > 7 default-profile MCP tools in one cluster -> rejected!
    let mut eight_in_cluster = minimal.clone();
    for idx in 1..=7 {
        eight_in_cluster.push_str(&format!(
            "\n[[verb]]\n\
             id = \"verb-cap-{idx}\"\n\
             name = \"cap {idx}\"\n\
             aliases = []\n\
             cluster = \"ops\"\n\
             milestone = \"M0\"\n\
             kind = \"read\"\n\
             action_class = \"ac.ops.read\"\n\
             worlds = [\"sim\"]\n\
             input_schema = \"fdcare.in.cap_{idx}/1\"\n\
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
             summary = \"Cap test {idx}.\"\n\
             examples = [\"fdcare cap {idx} --json\"]\n\
             mistakes = []\n\
             dont = []\n\
             mcp = {{ cluster = \"ops\", profile = \"default\" }}\n\
             bead = \"BD-055\"\n\
             status = \"active\"\n"
        ));
    }
    assert_eq!(
        VerbRegistry::from_toml(
            &eight_in_cluster,
            Some(&reserved_acts),
            Some(&active_codes),
            no_digest_opts
        )
        .expect_err(">7 tools in one cluster must fail")
        .rule,
        "fmt-verbs-1.mcp_cluster_cap"
    );

    // Planted negative 5: tampered `[meta].digest` fails when `verify_digest = true`.
    let doc = parse_toml(&minimal).expect("parse minimal");
    let good_hex = canonical_digest(&doc).to_hex();
    let bad_hex = if let Some(rest) = good_hex.strip_prefix('a') {
        format!("b{rest}")
    } else {
        format!("a{}", &good_hex[1..])
    };
    let bad_digest_toml = minimal.replacen(&good_hex, &bad_hex, 1);
    assert_eq!(
        VerbRegistry::from_toml(
            &bad_digest_toml,
            Some(&reserved_acts),
            Some(&active_codes),
            VerbLoadOptions::default()
        )
        .expect_err("tampered digest must fail")
        .refusal_code,
        235
    );

    // Verify zero `admin`/`attest`/`commit` rows are projected into MCP in live `verbs.toml`.
    for row in verbs.all_rows() {
        if row.kind.is_mcp_forbidden() {
            assert!(
                matches!(row.mcp, McpProjection::Excluded { .. }),
                "verb '{}' ({}) must be MCP-excluded",
                row.name,
                row.kind.as_str()
            );
        }
    }
}

#[test]
fn real_fdcare_binary_enforces_envelopes_refusals_aliases_hygiene_and_pagination() {
    let bin = fdcare_bin();
    let catalog = RefusalCatalog::embedded_m0();

    let run_cli = |args: &[&str], extra_env: &[(&str, &str)]| {
        let mut cmd = Command::new(&bin);
        cmd.args(args)
            .env_remove("FDCARE_WORLD")
            .env_remove("FDCARE_WORLD_ID")
            .env_remove("FDCARE_WORLD_CATALOG")
            .env_remove("FDCARE_SESSION")
            .env("NO_COLOR", "1")
            .env("CI", "1")
            .env("TERM", "dumb")
            .env("LC_ALL", "C");
        for &(k, v) in extra_env {
            cmd.env(k, v);
        }
        let out = cmd.output().expect("spawn fdcare");
        let code = out.status.code().unwrap_or(1);
        assert_ne!(code, 1, "fdcare MUST NEVER exit 1 (args={args:?})");
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            !stdout.contains('\x1b') && !stderr.contains('\x1b'),
            "ANSI escape codes forbidden in non-TTY output (args={args:?})"
        );
        (code, stdout, stderr)
    };

    // 1. All 12 robot-docs topics emit valid sealed FMT-ENV-1 envelopes.
    for topic in ROBOT_DOCS_TOPICS {
        let (code, stdout, stderr) = run_cli(&["robot-docs", topic, "--json"], &[]);
        assert_eq!(code, 0, "robot-docs {topic} failed: {stderr}");
        let env = verify_sealed_envelope(&stdout, catalog);
        assert_eq!(env.verb(), "robot-docs");
        assert!(env.world().is_none(), "{topic}");
        assert!(!env.next_actions().is_empty(), "{topic}");
        for action in env.next_actions() {
            assert_eq!(action.command.program, "fdcare");
            assert_eq!(
                action
                    .command
                    .argv
                    .iter()
                    .filter(|arg| *arg == "--json")
                    .count(),
                1
            );
        }
    }

    // 2. Paginate through ALL 360 active refusals via `robot-docs refusals --cursor ... --json`.
    let mut cursor: Option<String> = Some("0".to_owned());
    let mut seen_pages = 0usize;
    let mut args = [
        "robot-docs",
        "refusals",
        "--cursor",
        "0",
        "--limit",
        "40",
        "--json",
    ]
    .map(String::from)
    .to_vec();
    let mut expected = catalog.active_entries().values();
    while let Some(cur) = cursor {
        let argv: Vec<_> = args.iter().map(String::as_str).collect();
        let (code, stdout, stderr) = run_cli(&argv, &[]);
        assert_eq!(code, 0, "refusals page cursor={cur} failed: {stderr}");
        let env = verify_sealed_envelope(&stdout, catalog);
        let page = env
            .page()
            .and_then(|p| p.list.as_ref())
            .expect("refusal page");
        assert_eq!(page.cursor.as_deref(), Some(cur.as_str()));
        assert_eq!(page.limit, 40);
        let body = env.data().get("robot_docs").unwrap().as_object().unwrap();
        let items = body.get("items").unwrap().as_array().unwrap();
        assert_eq!(items.len(), 40);
        for item in items {
            let row = expected.next().expect("unexpected extra refusal");
            let id = item.as_object().unwrap().get("id").unwrap().as_str();
            assert_eq!(id, Some(row.id.as_str()));
        }
        seen_pages += 1;
        cursor = page.next_cursor.clone();
        assert_eq!(page.truncated, cursor.is_some());
        if let Some(next) = &cursor {
            let cmd = &env.next_actions().first().expect("continuation").command;
            assert_eq!(cmd.program, "fdcare");
            assert_eq!(cmd.verb, "robot-docs");
            assert_eq!(
                cmd.argv,
                ["refusals", "--cursor", next, "--limit", "40", "--json"]
            );
            args = std::iter::once(cmd.verb.clone())
                .chain(cmd.argv.iter().cloned())
                .collect();
        }
        assert!(seen_pages <= 15, "pagination runaway");
    }
    assert_eq!(seen_pages, 9, "360 / 40 = 9 exact pages");
    assert!(expected.next().is_none(), "catalog ended early");

    // 3. `robot-docs schema FMT-VERBS-1 --json` and `robot-docs schema why --json` work;
    //    unknown schema target refuses 346 with edit-distance-1 suggestion.
    let (sc_code, sc_out, _) = run_cli(&["robot-docs", "schema", "FMT-VERBS-1", "--json"], &[]);
    assert_eq!(sc_code, 0);
    verify_sealed_envelope(&sc_out, catalog);
    assert!(sc_out.contains("\"id\":\"FMT-VERBS-1\""));

    let (sb_code, sb_out, _) = run_cli(&["robot-docs", "schema", "FMT-VERBS-2", "--json"], &[]);
    assert_eq!(sb_code, 2);
    let sb_env = verify_sealed_envelope(&sb_out, catalog);
    assert_eq!(
        sb_env
            .refusal()
            .and_then(|r| r.fix_cmd.as_ref())
            .map(|c| c.argv.clone()),
        Some(vec!["schema".to_owned(), "FMT-VERBS-1".to_owned()])
    );

    // 4. Completions for bash, zsh, fish emit both raw scripts and sealed FMT-ENV-1 envelopes;
    //    unknown shell `zhs` refuses 346 with `zsh` suggestion.
    for shell in ["bash", "zsh", "fish"] {
        let (c_code, c_out, _) = run_cli(&["completions", shell, "--json"], &[]);
        assert_eq!(c_code, 0);
        verify_sealed_envelope(&c_out, catalog);
    }
    let (bs_code, bs_out, _) = run_cli(&["completions", "zhs", "--json"], &[]);
    assert_eq!(bs_code, 2);
    let bs_env = verify_sealed_envelope(&bs_out, catalog);
    assert_eq!(
        bs_env
            .refusal()
            .and_then(|r| r.fix_cmd.as_ref())
            .map(|c| c.argv.clone()),
        Some(vec!["zsh".to_owned()])
    );

    // 5. Aliases (`explain`, `refusal explain`) run `why` and write canonical verb to stderr.
    let (w_code, w_out, w_err) = run_cli(&["why", "340", "--json"], &[]);
    let (a_code, a_out, a_err) = run_cli(&["explain", "340", "--json"], &[]);
    let (r_code, r_out, r_err) = run_cli(&["refusal", "explain", "340", "--json"], &[]);
    assert_eq!((w_code, a_code, r_code), (0, 0, 0));
    assert_eq!(w_out, a_out);
    assert_eq!(w_out, r_out);
    assert!(w_err.is_empty());
    assert!(a_err.contains("canonical verb 'why'"));
    assert!(r_err.contains("canonical verb 'why'"));

    // 6. Unknown flag `--jsno` -> 346 with `--json`; unknown verb `whz` -> 346 with `why`;
    //    above-M0 verb `gym status` -> 524 exit 8.
    let (f_code, f_out, _) = run_cli(&["why", "340", "--jsno", "--json"], &[]);
    assert_eq!(f_code, 2);
    let f_env = verify_sealed_envelope(&f_out, catalog);
    assert_eq!(
        f_env
            .refusal()
            .and_then(|r| r.fix_cmd.as_ref())
            .map(|c| c.argv.clone()),
        Some(vec!["340".to_owned(), "--json".to_owned()])
    );

    let (v_code, v_out, _) = run_cli(&["whz", "--json"], &[]);
    assert_eq!(v_code, 2);
    let v_env = verify_sealed_envelope(&v_out, catalog);
    assert_eq!(
        v_env
            .refusal()
            .and_then(|r| r.fix_cmd.as_ref())
            .map(|c| c.verb.as_str()),
        Some("why")
    );

    let (m_code, m_out, _) = run_cli(&["gym", "status", "--json"], &[]);
    assert_eq!(m_code, 8);
    verify_sealed_envelope(&m_out, catalog);
    assert!(m_out.contains("\"code\":\"FDCARE-REF-524\""));

    // 7. `SOURCE_DATE_EPOCH` produces deterministic anchor timestamp.
    let (e_code, e_out, _) = run_cli(
        &["why", "340", "--json"],
        &[("SOURCE_DATE_EPOCH", "1700000000")],
    );
    assert_eq!(e_code, 0);
    assert!(e_out.contains("\"as_of\":\"2023-11-14T22:13:20Z\""));

    // 8. `fuzz:fmt-verbs-1` bounded fuzzer passes with 0 panics & 0 cap breaches.
    let fuzz = run_fmt_verbs_1_decoder_fuzz(0xBD55_0001, 200);
    assert_eq!(fuzz.target, "fuzz:fmt-verbs-1");
    assert_eq!(fuzz.panics, 0);
    assert_eq!(fuzz.cap_breaches, 0);
    assert!(fuzz.valid_roundtrips >= 3);
    assert!(fuzz.rejected_malformed >= 20);
}

/// Opt-in exporter for drifted `cli_parity` golden candidates (prints to stdout for remote-build
/// workflows; never mutates checked-in files).
#[test]
#[ignore = "opt-in native export of drifted GATE-PARITY-DC-01 golden candidates"]
fn export_parity_golden_candidates() {
    assert_eq!(
        std::env::var("FDCARE_PARITY_EXPORT_GOLDENS").as_deref(),
        Ok("1"),
        "set FDCARE_PARITY_EXPORT_GOLDENS=1 for explicit candidate export"
    );
    let root = repo_root();
    let verbs = VerbRegistry::embedded_m0();
    let catalog = RefusalCatalog::embedded_m0();
    let sources = RobotDocsSources::embedded();
    let generated = generate_all_parity_artifacts(verbs, catalog, &sources);
    let gdir = parity_goldens_dir(&root);
    for (fname, want) in &generated {
        let current = fs::read_to_string(gdir.join(fname)).ok();
        if current.as_deref() != Some(want.as_str()) {
            println!("PARITY_GOLDEN_BEGIN {fname}");
            print!("{want}");
            if !want.ends_with('\n') {
                println!();
            }
            println!("PARITY_GOLDEN_END {fname}");
        }
    }
}
