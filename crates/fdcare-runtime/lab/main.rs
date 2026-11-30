//! Never-shipped deterministic `LabRuntime` harness binary (`fdcare-lab`, plan §29.9; `BD-013`).
//!
//! Invoked by `xtask lab-run [--suite a1|a2|b|sec|all] [--seeds 0..999 | --seed N | --nightly]`.
//! Built with `fdcare-runtime`'s exact `ADR-SUB-02` `asupersync =0.7.0` feature set
//! (`default-features = false`, `["slim-runtime-profile", "process"]`); never shipped,
//! never installed, never uses `#[lab_test]`.

#![forbid(unsafe_code)]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = fdcare_runtime::lab::run_lab_cli(&args);
    std::process::exit(code);
}
