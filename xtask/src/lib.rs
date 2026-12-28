//! Repository governance and verification tasks for FrankenDeathcare (`xtask`, layer T).
//!
//! Std-only at BD-002 with `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub mod airlock;
pub mod airlock_artifact;
pub mod anchor;
pub mod asks;
pub mod atlas;
mod audit_cli;
pub mod cdc_editions;
pub mod cli_reads;
pub mod crossings;
pub mod day1_manifest;
pub mod demand;
pub mod docschema;
pub mod doctor_law;
pub mod e2e;
pub mod envelopes;
pub mod evidence;
pub mod features;
pub mod firewall;
pub mod forecast_register;
pub mod formats;
pub mod lab;
pub mod lifts;
pub mod linked_reads;
pub mod m0_reads;
pub mod m0_reads_claims;
pub mod m0_reads_custody;
pub mod m0_reads_law;
pub mod m0_reads_ref;
pub mod owner_m0;
pub mod parity;
pub mod pool_read;
pub mod reads_access;
pub mod reads_atlas;
pub mod refusals;
pub mod registries;
pub mod reserved_acts;
pub mod scalar;
pub mod sci;
pub mod scope;
pub mod sealer_lanes;
pub mod sealer_redteam;
pub mod skeleton_m0;
pub mod stack;
pub mod statcan_stale;
pub mod tape;
pub mod tape_faults;
pub mod toml_lite;
pub mod trust_base;
pub mod verb_behavior;
pub mod verifier_route;
mod web_replay;
mod web_scope;
mod web_vintage;
pub mod wonder_lane;
pub mod workspace;
pub mod world_binding;
pub mod wp02;
pub mod wp03;
pub mod wp04;
pub mod wp05;
pub mod wp06;
pub mod wp07;
pub mod wp09;
pub mod wp11;
pub mod wp13;
pub mod wp14;
pub mod wp37;
pub mod wp38;

use std::path::{Path, PathBuf};

use crate::anchor::execute_anchor_subcommand;
use crate::asks::execute_asks_subcommand;
use crate::e2e::{run_e2e_cli, run_e2e_probe};
use crate::envelopes::execute_check_envelopes_subcommand;
use crate::features::execute_check_features_subcommand;
use crate::formats::{execute_formats_subcommand, execute_freeze_formats_subcommand};
use crate::lab::execute_lab_run_subcommand;
use crate::lifts::execute_check_lifts_subcommand;
use crate::parity::execute_check_parity_subcommand;
use crate::refusals::execute_check_refusals_subcommand;
use crate::registries::{
    RegistryLintFinding, check_registries, check_registry_owners, digest_registries,
    generate_registries, run_e2e_registries,
};
use crate::scalar::execute_check_scalar_subcommand;
use crate::scope::{
    execute_check_allowlist_subcommand, execute_check_contracts_subcommand,
    execute_check_layers_subcommand, execute_check_seals_subcommand,
};
use crate::stack::{execute_check_closure_subcommand, execute_check_cx_subcommand, run_stack_cli};
use crate::tape::execute_tape_register_subcommand;
use crate::tape_faults::execute_tape_faults_subcommand;
use crate::workspace::{
    CheckFailure, check_deps, check_toolchain, check_workspace, close_reason_lint,
    execute_toolchain_01_subcommand,
};
use crate::wp02::execute_wp02_subcommand;
use crate::wp03::execute_wp03_subcommand;
use crate::wp04::execute_wp04_subcommand;
use crate::wp05::execute_wp05_subcommand;
use crate::wp06::execute_wp06_subcommand;
use crate::wp11::execute_wp11_subcommand;
use crate::wp13::execute_wp13_subcommand;
use crate::wp14::execute_wp14_subcommand;
use crate::wp37::execute_wp37_subcommand;
use crate::wp38::execute_wp38_subcommand;

/// Execute an `xtask` CLI invocation and return its process exit code (never 1; plan §S10).
pub fn run_cli(args: &[String], repo_root: &Path) -> i32 {
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return 2;
    };

    match cmd {
        "check-workspace" => report_result(
            check_workspace(repo_root).map(|s| {
                println!(
                    "ok: check-workspace (milestone={}, main={}, ingest={}, contracts={}, core_deps={}, toolchain={})",
                    s.allowlist.active_milestone,
                    s.allowlist.main_crates.len(),
                    s.allowlist.ingest_crates.len(),
                    s.contracts.checked_crates.len(),
                    s.layers.core_dependency_count,
                    s.toolchain.root_channel
                );
            }),
        ),
        "prepare-exit" => run_captured_subcommand(scope::admission::prepare(repo_root)),
        "admission-fixture" => run_captured_subcommand(scope::transition::execute_subcommand(
            &args[1..],
            repo_root,
        )),
        "check-allowlist" => {
            run_captured_subcommand(execute_check_allowlist_subcommand(&args[1..], repo_root))
        }
        "check-contracts" => {
            run_captured_subcommand(execute_check_contracts_subcommand(&args[1..], repo_root))
        }
        "check-layers" => {
            run_captured_subcommand(execute_check_layers_subcommand(&args[1..], repo_root))
        }
        "check-seals" => {
            run_captured_subcommand(execute_check_seals_subcommand(&args[1..], repo_root))
        }
        "check-deps" => report_result(check_deps(repo_root).map(|r| {
            println!(
                "ok: check-deps (manifests={}, deny_bans_verified={})",
                r.checked_manifests, r.deny_bans_verified
            );
        })),
        "check-cx" => run_captured_subcommand(execute_check_cx_subcommand(&args[1..], repo_root)),
        "check-closure" => {
            run_captured_subcommand(execute_check_closure_subcommand(&args[1..], repo_root))
        }
        "check-features" => {
            run_captured_subcommand(execute_check_features_subcommand(&args[1..], repo_root))
        }
        "check-trust-base" | "check-profile" => {
            run_captured_subcommand(trust_base::execute_subcommand(&args[0], &args[1..], repo_root))
        }
        "check-airlock" => run_captured_subcommand(
            airlock::execute_check_airlock_subcommand(&args[1..], repo_root),
        ),
        "verify-ingest-artifact" => run_captured_subcommand(
            airlock_artifact::execute_verify_ingest_artifact_subcommand(&args[1..], repo_root),
        ),
        "check-crossings" => {
            run_captured_subcommand(crossings::execute_subcommand(&args[1..], repo_root))
        }
        "check-envelopes" => {
            run_captured_subcommand(execute_check_envelopes_subcommand(&args[1..], repo_root))
        }
        "check-parity" => {
            run_captured_subcommand(execute_check_parity_subcommand(&args[1..], repo_root))
        }
        "freeze-formats" => {
            run_captured_subcommand(execute_freeze_formats_subcommand(&args[1..], repo_root))
        }
        "formats" => run_captured_subcommand(execute_formats_subcommand(&args[1..], repo_root)),
        "check-lifts" => {
            run_captured_subcommand(execute_check_lifts_subcommand(&args[1..], repo_root))
        }
        "check-refusals" => {
            run_captured_subcommand(execute_check_refusals_subcommand(&args[1..], repo_root))
        }
        "check-scalar" => {
            run_captured_subcommand(execute_check_scalar_subcommand(&args[1..], repo_root))
        }
        "anchor" => run_captured_subcommand(execute_anchor_subcommand(&args[1..], repo_root)),
        "asks" => run_captured_subcommand(execute_asks_subcommand(&args[1..], repo_root)),
        "doctor-law-fixture" => run_captured_subcommand(doctor_law::execute_subcommand(&args[1..], repo_root)),
        "m0-reads-fixture" => run_captured_subcommand(m0_reads::execute_subcommand(&args[1..], repo_root)),
        "m0-reads-custody-fixture" => {
            run_captured_subcommand(m0_reads_custody::execute_subcommand(&args[1..], repo_root))
        }
        "m0-reads-law-fixture" => {
            run_captured_subcommand(m0_reads_law::execute_subcommand(&args[1..], repo_root))
        }
        "skeleton-m0-fixture" => {
            run_captured_subcommand(skeleton_m0::execute_subcommand(&args[1..], repo_root))
        }
        "world-binding-fixture" => {
            run_captured_subcommand(world_binding::execute_subcommand(&args[1..], repo_root))
        }
        "sealer-lanes-fixture" => {
            run_captured_subcommand(sealer_lanes::execute_subcommand(&args[1..], repo_root))
        }
        "forecast-register-fixture" => {
            run_captured_subcommand(forecast_register::execute_subcommand(&args[1..], repo_root))
        }
        "statcan-stale-fixture" => {
            run_captured_subcommand(statcan_stale::execute_subcommand(&args[1..], repo_root))
        }
        "atlas-fixture" => run_captured_subcommand(atlas::execute_subcommand(&args[1..], repo_root)),
        "demand-fixture" => {
            run_captured_subcommand(demand::execute_subcommand(&args[1..], repo_root))
        }
        "cdc-editions-fixture" => {
            run_captured_subcommand(cdc_editions::execute_subcommand(&args[1..], repo_root))
        }
        "crossings-fixture" => {
            run_captured_subcommand(crossings::bench::execute_subcommand(&args[1..], repo_root))
        }
        "sci-fixture" => run_captured_subcommand(sci::execute_subcommand(&args[1..], repo_root)),
        "public-fixture" => {
            run_captured_subcommand(sci::public::execute_subcommand(&args[1..], repo_root))
        }
        "decide-pub-01" => {
            run_captured_subcommand(sci::blind::execute_subcommand(&args[1..], repo_root))
        }
        "kpi-register" => run_captured_subcommand(sci::kpi::execute_subcommand(&args[1..])),
        "cli-reads-fixture" => {
            run_captured_subcommand(cli_reads::execute_subcommand(&args[1..], repo_root))
        }
        "linked-reads-fixture" => {
            run_captured_subcommand(linked_reads::execute_subcommand(&args[1..], repo_root))
        }
        "reads-access-fixture" => {
            run_captured_subcommand(reads_access::execute_subcommand(&args[1..], repo_root))
        }
        "reads-atlas-fixture" => {
            run_captured_subcommand(reads_atlas::execute_subcommand(&args[1..], repo_root))
        }
        "wp07-fixture" => run_captured_subcommand(wp07::execute_subcommand(&args[1..], repo_root)),
        "wp09-fixture" => run_captured_subcommand(wp09::execute_subcommand(&args[1..], repo_root)),
        "m0-verb-behavior" => {
            run_captured_subcommand(verb_behavior::execute_subcommand(&args[1..], repo_root))
        }
        "wonder-lane-fixture" => {
            run_captured_subcommand(wonder_lane::execute_subcommand(&args[1..], repo_root))
        }
        "owner-distribution" | "web-demo-scope" | "web-vintage-replay" => {
            if std::env::var("FDCARE_WORLD_KIND").as_deref() != Ok("Sim")
                || std::env::var("FDCARE_E2E_NET_DENIED").as_deref() != Ok("1")
            {
                eprintln!("Use xtask e2e {cmd} in the sealed Sim sandbox");
                return 2;
            }
            let Some(dir) = std::env::var_os("FDCARE_WORLD_DIR").filter(|dir| !dir.is_empty()) else {
                eprintln!("Use xtask e2e {cmd} in the sealed Sim sandbox");
                return 2;
            };
            let run = match cmd {
                "web-demo-scope" => web_scope::execute_in_sandbox,
                "web-vintage-replay" => web_vintage::execute_in_sandbox,
                _ => owner_m0::distribution_in_sandbox,
            };
            run_captured_subcommand(run(&args[1..], Path::new(&dir), repo_root))
        }
        "check-owner-m0" => {
            run_captured_subcommand(owner_m0::execute_check_owner_m0_subcommand(&args[1..], repo_root))
        }
        "check-day1-manifest" => run_captured_subcommand(
            day1_manifest::execute_check_day1_manifest_subcommand(&args[1..], repo_root),
        ),
        "check-pool-read" => run_captured_subcommand(
            pool_read::execute_check_pool_read_subcommand(&args[1..], repo_root),
        ),
        "evidence-m0" => run_captured_subcommand(evidence::execute_evidence_subcommand(&args[1..], repo_root)),
        "docschema" => run_captured_subcommand(docschema::execute_docschema_subcommand(&args[1..], repo_root)),
        "check-verifier-route" => run_captured_subcommand(
            verifier_route::execute_check_verifier_route_subcommand(&args[1..], repo_root),
        ),
        "verify-firewall" => run_captured_subcommand(
            firewall::execute_verify_firewall_subcommand(&args[1..], repo_root),
        ),
        "lab-run" => run_captured_subcommand(execute_lab_run_subcommand(&args[1..], repo_root)),
        "wp02-m0" => run_captured_subcommand(execute_wp02_subcommand(&args[1..], repo_root)),
        "wp03-m0" => run_captured_subcommand(execute_wp03_subcommand(&args[1..], repo_root)),
        "wp04-m0" => run_captured_subcommand(execute_wp04_subcommand(&args[1..], repo_root)),
        "wp05-m0" => run_captured_subcommand(execute_wp05_subcommand(&args[1..], repo_root)),
        "wp06-m0" => run_captured_subcommand(execute_wp06_subcommand(&args[1..], repo_root)),
        "wp11-m0" => run_captured_subcommand(execute_wp11_subcommand(&args[1..], repo_root)),
        "wp13-m0" => run_captured_subcommand(execute_wp13_subcommand(&args[1..], repo_root)),
        "wp14-m0" => run_captured_subcommand(execute_wp14_subcommand(&args[1..], repo_root)),
        "wp37-m0" => run_captured_subcommand(execute_wp37_subcommand(&args[1..], repo_root)),
        "wp38-m0" => run_captured_subcommand(execute_wp38_subcommand(&args[1..], repo_root)),
        "sealer-redteam-prep" => run_captured_subcommand(
            sealer_redteam::execute_sealer_redteam_prep_subcommand(&args[1..], repo_root),
        ),
        "tape-register" => {
            run_captured_subcommand(execute_tape_register_subcommand(&args[1..], repo_root))
        }
        "tape-faults" => {
            run_captured_subcommand(execute_tape_faults_subcommand(&args[1..], repo_root))
        }
        "stack" => run_stack_cli(&args[1..], repo_root),
        "check-toolchain" => report_result(check_toolchain(repo_root).map(|r| {
            println!(
                "ok: check-toolchain (root={}, ingest={})",
                r.root_channel, r.ingest_channel
            );
        })),
        "close-reason-lint" => {
            let reason = args[1..].join(" ");
            match close_reason_lint(&reason) {
                Ok(()) => {
                    println!("ok: close-reason-lint");
                    0
                }
                Err(f) => {
                    eprintln!("{f}");
                    f.exit_code
                }
            }
        }
        "toolchain-01" => {
            run_captured_subcommand(execute_toolchain_01_subcommand(&args[1..], repo_root))
        }
        "check-registry-owners" => report_registry_result(check_registry_owners(repo_root).map(|r| {
            println!(
                "ok: check-registry-owners (codeowners={}, protected_verified={})",
                r.codeowners_path, r.protected_entries_verified
            );
        })),
        "registries" => run_registries_cli(&args[1..], repo_root),
        "e2e" => run_e2e_cli(&args[1..], repo_root),
        "e2e-probe" => run_e2e_probe(&args[1..]),
        "-h" | "--help" | "help" => {
            print_usage();
            0
        }
        other => {
            eprintln!("unknown xtask subcommand '{other}'");
            print_usage();
            2
        }
    }
}

/// Resolve the repository root from `CARGO_MANIFEST_DIR` or current working directory.
pub fn default_repo_root() -> PathBuf {
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let p = PathBuf::from(manifest_dir);
        if p.file_name().and_then(|s| s.to_str()) == Some("xtask")
            && let Some(parent) = p.parent()
        {
            return parent.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn run_registries_cli(args: &[String], repo_root: &Path) -> i32 {
    let Some(sub) = args.first().map(String::as_str) else {
        eprintln!(
            "Usage: xtask registries <check|generate [--approve-protected]|digest [file]|e2e>"
        );
        return 2;
    };
    match sub {
        "check" => report_registry_result(check_registries(repo_root).map(|r| {
            println!(
                "ok: registries check (milestone={}, files={}, rows={}, protected_owners={})",
                r.active_milestone.as_str(),
                r.files_checked,
                r.rows_checked,
                r.protected_owners_verified
            );
        })),
        "generate" => {
            let approve_protected = args[1..].iter().any(|a| a == "--approve-protected");
            report_registry_result(generate_registries(repo_root, approve_protected).map(|r| {
                for f in &r.generated_files {
                    let digest = r.digests.get(f).map(String::as_str).unwrap_or("");
                    println!("generated: registries/{f} digest={digest}");
                }
            }))
        }
        "digest" => {
            let single = args.get(1).map(String::as_str);
            report_registry_result(digest_registries(repo_root, single).map(|map| {
                for (file, digest) in map {
                    println!("{digest}  registries/{file}");
                }
            }))
        }
        "e2e" => match run_e2e_registries(repo_root) {
            Ok(report) => {
                println!(
                    "e2e:registries passed={}/{} log={} digest={}",
                    report.passed,
                    report.steps.len(),
                    report.log_path,
                    report.log_digest
                );
                if report.failed == 0 { 0 } else { 8 }
            }
            Err(err) => {
                eprintln!("e2e:registries runner error: {err}");
                5
            }
        },
        other => {
            eprintln!("unknown `xtask registries` subcommand '{other}'");
            2
        }
    }
}

fn report_registry_result(res: Result<(), Vec<RegistryLintFinding>>) -> i32 {
    match res {
        Ok(()) => 0,
        Err(findings) => {
            for f in &findings {
                eprintln!("{f}");
            }
            findings.iter().map(|f| f.exit_code).max().unwrap_or(8)
        }
    }
}

fn report_result(res: Result<(), Vec<CheckFailure>>) -> i32 {
    match res {
        Ok(()) => 0,
        Err(failures) => {
            for f in &failures {
                eprintln!("{f}");
            }
            failures.iter().map(|f| f.exit_code).max().unwrap_or(8)
        }
    }
}

fn run_captured_subcommand((code, stdout, stderr): (i32, String, String)) -> i32 {
    if !stdout.is_empty() {
        print!("{stdout}");
    }
    if !stderr.is_empty() {
        eprint!("{stderr}");
    }
    code
}

fn print_usage() {
    eprintln!(
        "Usage: xtask <subcommand>\n\
         Subcommands:\n\
           check-workspace        Run allowlist, contract, layer, deps, cx, and toolchain checks\n\
           check-allowlist        GATE-SCOPE-01: verify members, crates/*, bins, verbs, <=12 main (524)\n\
           check-contracts        GATE-CONTRACT-01: verify 9-heading CONTRACT.md & refusal citations (526)\n\
           check-layers           GATE-LAYER-01: verify per-module §30.5 layers, ADJ-5, INV-SCOPE-2 & seals (525)\n\
           check-seals            GATE-LAYER-01: verify utter::seal call sites against registries/seals.toml (525)\n\
           check-deps             GATE-SUB-01: verify deny.toml and zero banned/rider crates\n\
           check-cx               GATE-SUB-01: verify no stray asupersync or foreign Cx types (511)\n\
           check-closure          GATE-SUB-01 / FMT-CLOSURE-1: verify closures or --verify-receipt <FILE> (510/511/512/513/514/529)\n\
           check-features         GATE-AS-RUN-01: verify asupersync feature parity across prod/lab/test (512)\n\
           check-trust-base [--write|--print|--planted]  ADR-SUB-12: native, unsafe, clock, entropy, thread and lifetime boundaries of each closure (512/513/526)\n\
           check-profile [--planted]  ADR-SUB-12: lab and shipped builds share features, panic, opt-level, target and allocator (512)\n\
           verify-ingest-artifact --binary ABS_PATH --manifest PATH --store PATH [--sources PATH] [--closure-receipt PATH [--allow-n-minus-1]] [--json]\n\
                                  Verify an exact pinned ingest executable, crossing/CAS, and optional FMT-CLOSURE-1 receipt\n\
           check-crossings --store DIR [--crossing FILE] [--atlas DIR --catalog FILE...] [--closure-receipt FILE] [--json]\n\
                                  INV-SUB-1: open what fdcare-ingest wrote, as main, against the airlock row (235/250/251/253/254/514/517)\n\
           check-airlock --inputs-only [--verify-receipt <FILE>]  Check current ingest inputs without building\n\
           check-airlock [--json [--stable]] [--planted <case>] [--measure [--alt-target [--verify-control | --emit-closure-receipt <FILE>]]]\n\
                                  BD-225 audit:ingest-airlock: fdcare-ingest airlock row, digests, ResourceBudget (514/524/529)\n\
           check-envelopes        GATE-ENV-DC-01: verify FMT-ENV-1 verb goldens, epistemic fold, R3-M22 & fuzz\n\
           check-parity           GATE-PARITY-DC-01: verify CLI, completions, robot-docs & MCP parity (0 drift)\n\
           freeze-formats --check BD-034 ADR-LEDGER-03: verify golden:formats-m0, fuzzers, N/N-1 & dep lints\n\
           formats                Print Appendix K.2 format freeze registry summary table\n\
           check-lifts            GATE-LIFT-01: verify L-01..L-04 blobs, P-9 receipt, and goldens (527/513)\n\
           check-refusals         GATE-REG-01: verify refusals.toml, robot-docs, App I, plan tables & workspace\n\
           check-scalar           GATE-SCALAR-01: verify FMT-SCALAR-1 two-ISA goldens, nan_bound & bounded fuzz\n\
           tape-register          GATE-TAPE-01: exercise forecast registry, vintage tape & ledger replay\n\
           tape-faults [--json|--control|--fault <id>|--combo <ids>] [--scratch <dir>]\n\
                                  GATE-TAPE-01 (f): 12 planted snapshot faults, control, order\n\
           anchor <push|e2e-fixture>\n\
                                  BD-032 GATE-ANCHOR-01 local bare-repo anchor push and witness fixtures\n\
           asks [check|list]      FMT-ASK-1: check/list upstream asks, --needed-by Mk, and --planted checks\n\
           check-verifier-route   GATE-LAW-VERIFIER-00: M0 evidence route vs registries/editions (ODR-06)\n\
           doctor-law-fixture <phase> BD-047 offline statute-change composition fixture\n\
           m0-reads-fixture <phase> BD-058 offline ledger-read fixture (fdcare-lab seeds, fdcare reads)\n\
           m0-reads-custody-fixture <phase> BD-307 offline case/custody/ops-read fixture (S0 registers)\n\
           m0-reads-law-fixture <phase> BD-308 offline law/rules-read fixture (TX Synthetic + coverage + reserved acts)\n\
           skeleton-m0-fixture <phase> BD-226 offline Walking Skeleton v0 fixture (8 stages + replay + negatives)\n\
           world-binding-fixture <phase> BD-057 offline world binding & refusal probe fixture\n\
           sealer-lanes-fixture same-account | generate <STEP> <WORLD-ID>  A real fdcare-sealer serve probed by this account, or decedent-gen for one world (fdc-program-upi.1.179)\n\
           forecast-register-fixture <phase> BD-061 offline forecast register/resolve/score & tape fixture\n\
           atlas-fixture <phase> GATE-ATLAS-00 synthetic skeleton, render and census phases (BD-043, BD-044)\n\
           demand-fixture <phase> GATE-DEMAND-00 vintage import, chain-ladder, export and stale phases (BD-045)\n\
           prepare-exit           Print the active milestone's exit record for the owner to decide on (BD-064)\n\
           admission-fixture <phase> The M0 to M1 transition with and without an owner's exit record (GATE-SCOPE-01)\n\
           cdc-editions-fixture <phase> GATE-DATA-02 provisional exports read under their own editions (BD-222)\n\
           crossings-fixture <phase> Sound and altered ingest crossings for check-crossings (INV-SUB-1)\n\
           sci-fixture <phase>  KAT-DC-19 roll-forward and GATE-PUB-01's clauses through the fdcare-ingest binary (BD-006, BD-040)\n\
           public-fixture <phase> SCI's published identities through `fdcare public reproduce` (BD-059)\n\
           decide-pub-01 freeze|check|score  The blind test of the filing reader on SCI's fourth quarter of 2026 (BD-041)\n\
           kpi-register freeze|outcome  Forecasts of an operator's next quarter as `fdcare forecast register` takes them, and their outcome (BD-042)\n\
           cli-reads-fixture <phase> `ask list` and `data verify-firewall` through the fdcare binary (BD-059, BD-060)\n\
           linked-reads-fixture <phase> Status, histories, captures and forecasts read by following printed commands (WP-23)\n\
           reads-access-fixture <phase> Rights and recorded lineage of the atlas artifacts a census counted (BD-228)\n\
           reads-atlas-fixture <phase> 10,000 drawn atlas and demand values, audited from the recorded envelopes (BD-306)\n\
           wp07-fixture <phase> The forecast ledger, its witness, its tape and its scores over one store (WP-07)\n\
           wp09-fixture <phase> What the filed atlas census and the demand archives say of the same places (WP-09)\n\
           m0-verb-behavior       Which active verbs answered in the command scenarios, from fdcare's own trace; --timing adds speed and size (BD-055)\n\
           statcan-stale-fixture <phase> BD-039 offline StatCan 13-10-0768 stale/resume fixture\n\
           wonder-lane-fixture <phase> BD-038 offline WONDER county x month TSV lane fixture\n\
           check-owner-m0         BD-229 verify owner M0 rulings & open-items registry\n\
           verify-firewall --matrix arm-a | --cell <class> <sink> <encoding> <path>\n\
                                  GATE-DATA-01 arm A: 224 lane x sink cells through the real guards\n\
           verify-firewall --matrix arm-b|arm-c|arm-d | --class-cell <R-nn> <sink> <enc> <path>\n\
                           | --mutant <R-nn> <component> | --fixture <id>\n\
                                  GATE-DATA-01 arms B-D: 384 label-class cells, 47 drop-one mutants,\n\
                                  9 lineage/terms fixtures through the real guards\n\
           docschema [--write]    GATE-DOCSCHEMA-01: generated plan snippets, tables, examples equal source\n\
           evidence-m0 [--check|--write|--golden|--inspect|--local-logs|--bounds|--due [case]]\n\
                                  audit:evidence-bundle-m0: M0 evidence bundle and claim map (FMT-EVIDBUNDLE-1)\n\
           lab-run [flags]        Run never-shipped LabRuntime harness (fdcare-lab) with 12 fed oracles\n\
           wp02-m0 <step>         WP-02 M0 composed driver (workspace/toolchain -> scope gates & stack lock -> scope/stack verbs & ingest airlock row)\n\
           wp03-m0 <step>         WP-03 M0 composed driver (BD-022 lifts/P-9 receipt -> BD-024 FMT-ASK-1)\n\
           wp04-m0 <step>         WP-04 M0 composed driver (single Cx -> features -> sec -> lab/a1/a2/b)\n\
           wp05-m0 <step>         WP-05 M0 composed driver (registries -> refusals/fdcare why -> no-claim lexicon)\n\
           wp06-m0 <step>         WP-06 M0 composed driver (ids/count -> units/money -> constants/MMWR -> time -> claims/L-05)\n\
           wp11-m0 <step>         WP-11 M0 composed driver (BD-008 reserved acts -> BD-057 world binding & refusal probes)\n\
           wp13-m0 <step>         WP-13 M0 composed driver (5 register cells -> two-leg custody, clocks & interlocks)\n\
           wp14-m0 <step>         WP-14 M0 composed driver (sealer -> ops -> authz -> ledger cold replay)\n\
           wp37-m0 <step>         WP-37 M0 composed driver (docschema regions -> evidence bundle -> fdcare verify)\n\
           wp38-m0 <step>         WP-38 M0 composed driver (BD-226 Walking Skeleton v0 -> gate record & fdcare verify)\n\
           sealer-redteam-prep    [H] BD-053 / GATE-SEAL-01 agent-prepared 26-attack sealer red-team harness (human sign-off required)\n\
           check-day1-manifest    [H] BD-003 audit:day1-manifest validator & 7 negatives (7/7 §10.4 lanes, CAS SHA-256/BLAKE3; human sign-off required)\n\
           check-pool-read        [H] BD-017 audit:pool-read validator & 7 negatives (ON §53(2), FL 497, TX 712; 0 Verified; human sign-off required)\n\
           stack <drift|show|pin-bump-dry-run>\n\
                                  FMT-STACK-1 lock inspection, drift check (513), and GATE-PIN-BUMP dry run\n\
           check-toolchain        Verify FD-RUST-00 channel pin in root and ingest closures\n\
           check-registry-owners  Verify CODEOWNERS human owners for all protected registries\n\
           registries <subcmd>    Registry generator and H.1 lints (check|generate|digest|e2e)\n\
           e2e <name|--all|--replay <name>|--list>\n\
                                  Shared deterministic e2e harness (writes target/test-logs/<name>.jsonl)\n\
           close-reason-lint      Lint a bead close reason for a gate record or test-log path\n\
           toolchain-01           Run GATE-TOOLCHAIN-01 checks [--jobs N] [--json] -> target/test-logs/toolchain-01.jsonl"
    );
}
