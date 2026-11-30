//! Entry point for FrankenDeathcare `xtask` governance binary (layer T; BD-002).

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let repo_root = xtask::default_repo_root();
    let code = xtask::run_cli(&args, &repo_root);
    ExitCode::from(u8::try_from(code).unwrap_or(8))
}
