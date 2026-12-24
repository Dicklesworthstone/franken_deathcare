//! Never-shipped deterministic `LabRuntime` harness binary (`fdcare-lab`, plan §29.9; `BD-013`).
//!
//! Invoked by `xtask lab-run [--suite a1|a2|b|sec|all] [--seeds 0..999 | --seed N | --nightly]`.
//! Built with `fdcare-runtime`'s exact `ADR-SUB-02` `asupersync =0.7.0` feature set
//! (`default-features = false`, `["slim-runtime-profile", "process"]`); never shipped,
//! never installed, never uses `#[lab_test]`.
//!
//! `--m0-reads-seed <dir> <registries>` provisions the Sim partition `e2e:m0-reads-core` reads
//! (`BD-058`), because `xtask` never links `fdcare-runtime`.
//!
//! `--m0-reads-custody-seed <dir>` provisions the Sim partition `e2e:m0-reads-custody` reads
//! (`BD-307`): the §15.2 `S0` schedule in the case and custody register cells.
//!
//! `--forecast-register-seed <dir>`, `--statcan-stale-seed <dir>`, and `--statcan-stale-release <dir>`
//! provision Sim forecast/tape partitions for `e2e:forecast-register` (`BD-061`) and `e2e:statcan-stale`
//! (`BD-039`).
//!
//! `--skeleton-m0-run <dir> <registries>` provisions and runs the Walking Skeleton v0 trace
//! (`e2e:skeleton-m0`, `BD-226`, plan §39.1) across all eight stages in a sealed Sim world.
//!
//! `--atlas-seed <dir> <registries> <sites|places>` and
//! `--atlas-renders <dir> <registries> <count> <seed>` provision the synthetic national skeleton, or
//! seven sites written out by hand, and record real renders of it (`GATE-ATLAS-00`, `BD-043`, `BD-044`).
//!
//! `--linked-reads-seed <dir>` commits the captures and forecasts planned in each store's `plan.tsv`
//! (`e2e:m0-linked-reads`).

#![forbid(unsafe_code)]

mod atlas;
mod forecast_register;
mod linked_reads;
mod m0_reads;
mod m0_reads_custody;
mod register_restart;
mod register_retry;
mod skeleton_m0;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--register-restart-m0") {
        std::process::exit(register_restart::run(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--register-operation-retry") {
        std::process::exit(register_retry::run(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--m0-reads-seed") {
        std::process::exit(m0_reads::run(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--m0-reads-custody-seed") {
        std::process::exit(m0_reads_custody::run(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--forecast-register-seed") {
        std::process::exit(forecast_register::run_forecast_register_seed(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--statcan-stale-seed") {
        std::process::exit(forecast_register::run_statcan_stale_seed(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--statcan-stale-release") {
        std::process::exit(forecast_register::run_statcan_stale_release(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--atlas-seed") {
        std::process::exit(atlas::run_seed(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--atlas-renders") {
        std::process::exit(atlas::run_renders(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--linked-reads-seed") {
        std::process::exit(linked_reads::run(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--skeleton-m0-run") {
        std::process::exit(skeleton_m0::run(&args[1..]));
    }
    let code = fdcare_runtime::lab::run_lab_cli(&args);
    std::process::exit(code);
}
