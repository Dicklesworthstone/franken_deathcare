//! Security-boundary sealer binary (`fdcare-sealer`), running under its own OS user
//! (plan §26.3–§26.4, §30.4–§30.5).
//!
//! Layer `B`: std-only, depends only on S0 (`fdcare-core`); nothing depends on it.

#![forbid(unsafe_code)]

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use fdcare_sealer::protocol::{
    EXIT_SEALER_SEPARATION_ABSENT, SealerClientCall, SealerReply,
};
use fdcare_sealer::socket::{
    SealerServer, SeparationConfig, inspect_doctor_report, process_credentials, send_client_call,
};

fn usage() -> &'static str {
    "fdcare-sealer (FMT-SEALER-1 v1)\n\
     Usage:\n\
       fdcare-sealer serve --state-dir <DIR> --client-socket <PATH> --admin-socket <PATH> [--client-gid <GID>] [--max-requests <N>]\n\
       fdcare-sealer doctor --state-dir <DIR> --client-socket <PATH> --admin-socket <PATH> [--sealer-uid <UID>] [--client-gid <GID>]\n\
       fdcare-sealer health --client-socket <PATH>\n"
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print!("{}", usage());
        return ExitCode::SUCCESS;
    };

    match cmd {
        "--help" | "-h" | "help" => {
            print!("{}", usage());
            ExitCode::SUCCESS
        }
        "serve" => run_serve(&args[1..]),
        "doctor" => run_doctor(&args[1..]),
        "health" => run_health(&args[1..]),
        other => {
            eprintln!("unknown subcommand '{other}'\n{}", usage());
            ExitCode::from(2)
        }
    }
}

fn run_serve(args: &[String]) -> ExitCode {
    let Some(state_dir) = parse_flag_value(args, "--state-dir").map(PathBuf::from) else {
        eprintln!("missing --state-dir");
        return ExitCode::from(2);
    };
    let Some(client_socket_path) = parse_flag_value(args, "--client-socket").map(PathBuf::from)
    else {
        eprintln!("missing --client-socket");
        return ExitCode::from(2);
    };
    let Some(admin_socket_path) = parse_flag_value(args, "--admin-socket").map(PathBuf::from)
    else {
        eprintln!("missing --admin-socket");
        return ExitCode::from(2);
    };
    let expected_client_gid = parse_flag_value(args, "--client-gid").and_then(|s| s.parse().ok());
    let max_requests = parse_flag_value(args, "--max-requests").and_then(|s| s.parse().ok());

    let cred = match process_credentials() {
        Ok(c) => c,
        Err(refusal) => {
            eprintln!("{refusal}");
            return ExitCode::from(refusal.exit_code);
        }
    };
    let config = SeparationConfig {
        sealer_uid: cred.uid,
        expected_client_gid,
        client_socket_path,
        admin_socket_path,
        state_dir,
    };
    let mut server = match SealerServer::bind(config) {
        Ok(s) => s,
        Err(refusal) => {
            eprintln!("{refusal}");
            return ExitCode::from(refusal.exit_code);
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    let _ = server.serve_loop(&stop, max_requests);
    ExitCode::SUCCESS
}

fn run_doctor(args: &[String]) -> ExitCode {
    let Some(state_dir) = parse_flag_value(args, "--state-dir").map(PathBuf::from) else {
        eprintln!("missing --state-dir");
        return ExitCode::from(2);
    };
    let Some(client_socket_path) = parse_flag_value(args, "--client-socket").map(PathBuf::from)
    else {
        eprintln!("missing --client-socket");
        return ExitCode::from(2);
    };
    let Some(admin_socket_path) = parse_flag_value(args, "--admin-socket").map(PathBuf::from)
    else {
        eprintln!("missing --admin-socket");
        return ExitCode::from(2);
    };
    let observer = match process_credentials() {
        Ok(c) => c,
        Err(refusal) => {
            eprintln!("{refusal}");
            return ExitCode::from(refusal.exit_code);
        }
    };
    let sealer_uid = parse_flag_value(args, "--sealer-uid")
        .and_then(|s| s.parse().ok())
        .unwrap_or(observer.uid);
    let expected_client_gid = parse_flag_value(args, "--client-gid").and_then(|s| s.parse().ok());

    let config = SeparationConfig {
        sealer_uid,
        expected_client_gid,
        client_socket_path,
        admin_socket_path,
        state_dir,
    };
    let report = inspect_doctor_report(&config, observer);
    println!("{}", report.to_json_line());
    if report.separation_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(EXIT_SEALER_SEPARATION_ABSENT)
    }
}

fn run_health(args: &[String]) -> ExitCode {
    let Some(client_socket_path) = parse_flag_value(args, "--client-socket").map(PathBuf::from)
    else {
        eprintln!("missing --client-socket");
        return ExitCode::from(2);
    };
    match send_client_call(&client_socket_path, SealerClientCall::Health) {
        Ok(SealerReply::Health { version }) => {
            println!("{{\"status\":\"ok\",\"protocol_version\":{version}}}");
            ExitCode::SUCCESS
        }
        Ok(SealerReply::Refused(refusal)) => {
            eprintln!("{refusal}");
            ExitCode::from(refusal.exit_code)
        }
        Ok(other) => {
            eprintln!("unexpected health reply: {other:?}");
            ExitCode::from(EXIT_SEALER_SEPARATION_ABSENT)
        }
        Err(refusal) => {
            eprintln!("{refusal}");
            ExitCode::from(refusal.exit_code)
        }
    }
}
