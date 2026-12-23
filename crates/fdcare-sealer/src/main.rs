//! Security-boundary sealer binary (`fdcare-sealer`), running under its own OS user
//! (plan §26.3–§26.4, §30.4–§30.5).
//!
//! Layer `B`: std-only, depends only on S0 (`fdcare-core`); nothing depends on it.

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use fdcare_core::count::CountCell;
use fdcare_core::ids::{AnchorRef, Digest32, OriginId, SiteId};
use fdcare_sealer::decedent_gen::{
    DecedentGenConfig, FieldValue, NoopDecedentTraceSink, SyntheticDecedentGenerator, audit_record,
    derive_seed_bytes,
};
use fdcare_sealer::protocol::{
    EXIT_SEALER_SEPARATION_ABSENT, EpisodeCtl, SealerClientCall, SealerRefusal, SealerReply,
    is_real_world_id,
};
use fdcare_sealer::socket::{
    SealerServer, SeparationConfig, inspect_doctor_report, process_credentials, send_client_call,
};

const FMT_SYNDEC_BATCH_MAGIC: [u8; 4] = *b"FDSB";
const FMT_SYNDEC_BATCH_VERSION: u16 = 1;

fn usage() -> &'static str {
    "fdcare-sealer (FMT-SEALER-1 v1)\n\
     Usage:\n\
       fdcare-sealer serve --state-dir <DIR> --client-socket <PATH> --admin-socket <PATH> [--client-gid <GID>] [--max-requests <N>]\n\
       fdcare-sealer doctor --state-dir <DIR> --client-socket <PATH> --admin-socket <PATH> [--sealer-uid <UID>] [--client-gid <GID>]\n\
       fdcare-sealer health --client-socket <PATH>\n\
       fdcare-sealer episode --client-socket <PATH> --task <TASK> --world <WORLD-ID>\n\
       fdcare-sealer decedent-gen --world-id <SIM-ID> --seed <U64> --count <N> [--out <PATH>] [--planted-name]\n"
}

fn is_macos_os_root_symlink(path: &Path) -> bool {
    cfg!(target_os = "macos") && matches!(path.to_str(), Some("/tmp" | "/var" | "/etc"))
}

fn validate_writable_out_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("--out path must not be empty".to_owned());
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(format!("--out path '{}' must not contain '..'", path.display()));
    }
    let mut current = PathBuf::new();
    let total = path.components().count();
    for (idx, part) in path.components().enumerate() {
        current.push(part.as_os_str());
        if matches!(
            part,
            Component::RootDir | Component::Prefix(_) | Component::CurDir
        ) {
            continue;
        }
        let is_leaf = idx + 1 == total;
        if !is_leaf && is_macos_os_root_symlink(&current) {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "refusing to write --out through symlink '{}'",
                        current.display()
                    ));
                }
                if is_leaf && meta.is_dir() {
                    return Err(format!(
                        "refusing to overwrite directory '{}'",
                        current.display()
                    ));
                }
                if !is_leaf && !meta.is_dir() {
                    return Err(format!(
                        "non-directory parent component '{}'",
                        current.display()
                    ));
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(format!(
                    "cannot inspect --out component '{}': {err}",
                    current.display()
                ));
            }
        }
    }
    Ok(())
}

fn next_flag_value<'a>(args: &'a [String], i: usize, flag: &str) -> Result<&'a str, String> {
    args.get(i + 1)
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
        .ok_or_else(|| format!("missing value after {flag}"))
}

fn parse_u32_flag(raw: &str, flag: &str) -> Result<u32, String> {
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid integer '{raw}' for {flag}"));
    }
    raw.parse::<u32>()
        .map_err(|_| format!("invalid integer '{raw}' for {flag}"))
}

fn parse_usize_flag(raw: &str, flag: &str) -> Result<usize, String> {
    if !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid integer '{raw}' for {flag}"));
    }
    raw.parse::<usize>()
        .map_err(|_| format!("invalid integer '{raw}' for {flag}"))
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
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
        "serve" => ExitCode::from(run_serve(&args[1..])),
        "doctor" => ExitCode::from(run_doctor(&args[1..])),
        "health" => ExitCode::from(run_health(&args[1..])),
        "episode" => ExitCode::from(run_episode(&args[1..])),
        "decedent-gen" => ExitCode::from(run_decedent_gen(&args[1..])),
        other => {
            eprintln!("unknown subcommand '{other}'\n{}", usage());
            ExitCode::from(2)
        }
    }
}

fn run_serve(args: &[String]) -> u8 {
    let mut state_dir: Option<PathBuf> = None;
    let mut client_socket_path: Option<PathBuf> = None;
    let mut admin_socket_path: Option<PathBuf> = None;
    let mut expected_client_gid: Option<u32> = None;
    let mut max_requests: Option<usize> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                print!("{}", usage());
                return 0;
            }
            "--state-dir" => {
                if state_dir.is_some() {
                    eprintln!("duplicate --state-dir");
                    return 2;
                }
                match next_flag_value(args, i, "--state-dir") {
                    Ok(v) => state_dir = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--client-socket" => {
                if client_socket_path.is_some() {
                    eprintln!("duplicate --client-socket");
                    return 2;
                }
                match next_flag_value(args, i, "--client-socket") {
                    Ok(v) => client_socket_path = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--admin-socket" => {
                if admin_socket_path.is_some() {
                    eprintln!("duplicate --admin-socket");
                    return 2;
                }
                match next_flag_value(args, i, "--admin-socket") {
                    Ok(v) => admin_socket_path = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--client-gid" => {
                if expected_client_gid.is_some() {
                    eprintln!("duplicate --client-gid");
                    return 2;
                }
                match next_flag_value(args, i, "--client-gid")
                    .and_then(|v| parse_u32_flag(v, "--client-gid"))
                {
                    Ok(v) => expected_client_gid = Some(v),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--max-requests" => {
                if max_requests.is_some() {
                    eprintln!("duplicate --max-requests");
                    return 2;
                }
                match next_flag_value(args, i, "--max-requests")
                    .and_then(|v| parse_usize_flag(v, "--max-requests"))
                {
                    Ok(v) => max_requests = Some(v),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            other => {
                eprintln!("unknown flag '{other}' for `fdcare-sealer serve`");
                return 2;
            }
        }
    }
    let Some(state_dir) = state_dir else {
        eprintln!("missing --state-dir");
        return 2;
    };
    let Some(client_socket_path) = client_socket_path else {
        eprintln!("missing --client-socket");
        return 2;
    };
    let Some(admin_socket_path) = admin_socket_path else {
        eprintln!("missing --admin-socket");
        return 2;
    };

    let cred = match process_credentials() {
        Ok(c) => c,
        Err(refusal) => {
            eprintln!("{refusal}");
            return refusal.exit_code;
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
            return refusal.exit_code;
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    let _ = server.serve_loop(&stop, max_requests);
    0
}

fn run_doctor(args: &[String]) -> u8 {
    let mut state_dir: Option<PathBuf> = None;
    let mut client_socket_path: Option<PathBuf> = None;
    let mut admin_socket_path: Option<PathBuf> = None;
    let mut sealer_uid_opt: Option<u32> = None;
    let mut expected_client_gid: Option<u32> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                print!("{}", usage());
                return 0;
            }
            "--state-dir" => {
                if state_dir.is_some() {
                    eprintln!("duplicate --state-dir");
                    return 2;
                }
                match next_flag_value(args, i, "--state-dir") {
                    Ok(v) => state_dir = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--client-socket" => {
                if client_socket_path.is_some() {
                    eprintln!("duplicate --client-socket");
                    return 2;
                }
                match next_flag_value(args, i, "--client-socket") {
                    Ok(v) => client_socket_path = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--admin-socket" => {
                if admin_socket_path.is_some() {
                    eprintln!("duplicate --admin-socket");
                    return 2;
                }
                match next_flag_value(args, i, "--admin-socket") {
                    Ok(v) => admin_socket_path = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--sealer-uid" => {
                if sealer_uid_opt.is_some() {
                    eprintln!("duplicate --sealer-uid");
                    return 2;
                }
                match next_flag_value(args, i, "--sealer-uid")
                    .and_then(|v| parse_u32_flag(v, "--sealer-uid"))
                {
                    Ok(v) => sealer_uid_opt = Some(v),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--client-gid" => {
                if expected_client_gid.is_some() {
                    eprintln!("duplicate --client-gid");
                    return 2;
                }
                match next_flag_value(args, i, "--client-gid")
                    .and_then(|v| parse_u32_flag(v, "--client-gid"))
                {
                    Ok(v) => expected_client_gid = Some(v),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            other => {
                eprintln!("unknown flag '{other}' for `fdcare-sealer doctor`");
                return 2;
            }
        }
    }
    let Some(state_dir) = state_dir else {
        eprintln!("missing --state-dir");
        return 2;
    };
    let Some(client_socket_path) = client_socket_path else {
        eprintln!("missing --client-socket");
        return 2;
    };
    let Some(admin_socket_path) = admin_socket_path else {
        eprintln!("missing --admin-socket");
        return 2;
    };
    let observer = match process_credentials() {
        Ok(c) => c,
        Err(refusal) => {
            eprintln!("{refusal}");
            return refusal.exit_code;
        }
    };
    let sealer_uid = sealer_uid_opt.unwrap_or(observer.uid);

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
        0
    } else {
        EXIT_SEALER_SEPARATION_ABSENT
    }
}

fn run_health(args: &[String]) -> u8 {
    let mut client_socket_path: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                print!("{}", usage());
                return 0;
            }
            "--client-socket" => {
                if client_socket_path.is_some() {
                    eprintln!("duplicate --client-socket");
                    return 2;
                }
                match next_flag_value(args, i, "--client-socket") {
                    Ok(v) => client_socket_path = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            other => {
                eprintln!("unknown flag '{other}' for `fdcare-sealer health`");
                return 2;
            }
        }
    }
    let Some(client_socket_path) = client_socket_path else {
        eprintln!("missing --client-socket");
        return 2;
    };
    match send_client_call(&client_socket_path, SealerClientCall::Health) {
        Ok(SealerReply::Health { version }) => {
            println!("{{\"status\":\"ok\",\"protocol_version\":{version}}}");
            0
        }
        Ok(SealerReply::Refused(refusal)) => {
            eprintln!("{refusal}");
            refusal.exit_code
        }
        Ok(other) => {
            eprintln!("unexpected health reply: {other:?}");
            EXIT_SEALER_SEPARATION_ABSENT
        }
        Err(refusal) => {
            eprintln!("{refusal}");
            refusal.exit_code
        }
    }
}

/// One local socket probe of the episode boundary: Health, then `EpisodeCtl::Open`, then `Close` for any handle
/// received, so the probe leaves no episode open. Prints one JSON line with the observed protocol version, the
/// stage and either the episode id or the refusal's code, exit and fix; never the opaque token, and the refusal
/// reason (which can name uids) only on stderr. Exits with the refusal's exit code.
fn run_episode(args: &[String]) -> u8 {
    let mut client_socket_path: Option<PathBuf> = None;
    let mut task: Option<String> = None;
    let mut world: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let slot = match args[i].as_str() {
            "-h" | "--help" | "help" => {
                print!("{}", usage());
                return 0;
            }
            "--client-socket" => None,
            "--task" => Some(&mut task),
            "--world" => Some(&mut world),
            other => {
                eprintln!("unknown flag '{other}' for `fdcare-sealer episode`");
                return 2;
            }
        };
        let flag = args[i].as_str();
        let value = match next_flag_value(args, i, flag) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{e}");
                return 2;
            }
        };
        let duplicate = match slot {
            Some(slot) => slot.replace(value.to_owned()).is_some(),
            None => client_socket_path.replace(PathBuf::from(value)).is_some(),
        };
        if duplicate {
            eprintln!("duplicate {flag}");
            return 2;
        }
        i += 2;
    }
    let (Some(client_socket_path), Some(task), Some(world)) = (client_socket_path, task, world)
    else {
        eprintln!("`fdcare-sealer episode` needs --client-socket, --task and --world");
        return 2;
    };

    let refused = |stage: &str, version: Option<u16>, refusal: &SealerRefusal| -> u8 {
        let version = version.map_or_else(|| "null".to_owned(), |v| v.to_string());
        println!(
            "{{\"ok\":false,\"stage\":\"{stage}\",\"protocol_version\":{version},\"refusal_code\":\"FDCARE-REF-{:03}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}",
            refusal.code,
            refusal.exit_code,
            json_escape(&refusal.fix)
        );
        eprintln!("{refusal}");
        refusal.exit_code
    };
    let unexpected = |stage: &str, reply: &SealerReply| -> u8 {
        eprintln!("unexpected {stage} reply: {reply:?}");
        EXIT_SEALER_SEPARATION_ABSENT
    };

    let version = match send_client_call(&client_socket_path, SealerClientCall::Health) {
        Ok(SealerReply::Health { version }) => version,
        Ok(SealerReply::Refused(refusal)) | Err(refusal) => {
            return refused("health", None, &refusal);
        }
        Ok(other) => return unexpected("health", &other),
    };
    let open = SealerClientCall::Episode(EpisodeCtl::Open { task, world });
    let handle = match send_client_call(&client_socket_path, open) {
        Ok(SealerReply::Episode(handle)) => handle,
        Ok(SealerReply::Refused(refusal)) | Err(refusal) => {
            return refused("open", Some(version), &refusal);
        }
        Ok(other) => return unexpected("open", &other),
    };
    let close = SealerClientCall::Episode(EpisodeCtl::Close { episode: handle });
    match send_client_call(&client_socket_path, close) {
        Ok(SealerReply::Episode(closed)) if closed == handle => {
            println!(
                "{{\"ok\":true,\"protocol_version\":{version},\"episode_id\":{},\"closed\":true}}",
                handle.id
            );
            0
        }
        Ok(SealerReply::Refused(refusal)) | Err(refusal) => {
            refused("close", Some(version), &refusal)
        }
        Ok(other) => unexpected("close", &other),
    }
}

fn run_decedent_gen(args: &[String]) -> u8 {
    let mut world_id_flag: Option<String> = None;
    let mut seed_flag: Option<String> = None;
    let mut count_flag: Option<String> = None;
    let mut out_flag: Option<PathBuf> = None;
    let mut planted_name = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                print!("{}", usage());
                return 0;
            }
            "--world-id" => {
                if world_id_flag.is_some() {
                    eprintln!("duplicate --world-id");
                    return 2;
                }
                match next_flag_value(args, i, "--world-id") {
                    Ok(v) => world_id_flag = Some(v.to_owned()),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--seed" => {
                if seed_flag.is_some() {
                    eprintln!("duplicate --seed");
                    return 2;
                }
                match next_flag_value(args, i, "--seed") {
                    Ok(v) => seed_flag = Some(v.to_owned()),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--count" => {
                if count_flag.is_some() {
                    eprintln!("duplicate --count");
                    return 2;
                }
                match next_flag_value(args, i, "--count") {
                    Ok(v) => count_flag = Some(v.to_owned()),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--out" => {
                if out_flag.is_some() {
                    eprintln!("duplicate --out");
                    return 2;
                }
                match next_flag_value(args, i, "--out") {
                    Ok(v) => out_flag = Some(PathBuf::from(v)),
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 2;
            }
            "--planted-name" => {
                if planted_name {
                    eprintln!("duplicate --planted-name");
                    return 2;
                }
                planted_name = true;
                i += 1;
            }
            other => {
                eprintln!("unknown flag '{other}' for `fdcare-sealer decedent-gen`");
                return 2;
            }
        }
    }

    let world_id = world_id_flag
        .or_else(|| env::var("FDCARE_WORLD_ID").ok())
        .unwrap_or_default();
    if world_id.trim().is_empty() {
        eprintln!("missing --world-id");
        return 2;
    }
    if is_real_world_id(&world_id) {
        let fix = "fdcare world list";
        println!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-325\",\"refusal_name\":\"Real closed\",\"exit_code\":7,\"refusal_fix\":\"{}\",\"world_id\":\"{}\"}}",
            json_escape(fix),
            json_escape(&world_id)
        );
        eprintln!("FDCARE-REF-325 Real closed (exit 7): Real deployment is closed [fix: {fix}]");
        return 7;
    }
    let seed = match seed_flag.or_else(|| env::var("FDCARE_SEED").ok()) {
        Some(raw) => {
            if !raw.bytes().all(|b| b.is_ascii_digit()) {
                eprintln!("invalid --seed '{raw}'");
                return 2;
            }
            match raw.parse::<u64>() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("invalid --seed '{raw}'");
                    return 2;
                }
            }
        }
        None => 0,
    };
    let count = match count_flag {
        Some(raw) => {
            if !raw.bytes().all(|b| b.is_ascii_digit()) {
                eprintln!("invalid --count '{raw}' (expected 1..=10000)");
                return 2;
            }
            match raw.parse::<u64>() {
                Ok(v) if (1..=10_000).contains(&v) => v,
                _ => {
                    eprintln!("invalid --count '{raw}' (expected 1..=10000)");
                    return 2;
                }
            }
        }
        None => 4,
    };

    let anchor_seed_bytes = format!("FDAN-SEALER-WORLD-V1:{world_id}");
    let world_anchor = AnchorRef::from_canonical_anchor_bytes(anchor_seed_bytes.as_bytes());
    let cfg = DecedentGenConfig {
        world_seed: derive_seed_bytes(b"FDCARE-SEALER-CLI-WORLD-SEED\0", seed),
        tenant_salt: derive_seed_bytes(b"FDCARE-SEALER-CLI-TENANT-SALT\0", seed),
        world_secret: derive_seed_bytes(b"FDCARE-SEALER-CLI-WORLD-SECRET\0", seed),
        replicate: 0,
        world_anchor,
        site_pool: (1u64..=8).map(SiteId::mint).collect(),
        origin_pool: (101u64..=132).map(OriginId::mint).collect(),
        max_units_per_decedent: 3,
    };

    let generator = match SyntheticDecedentGenerator::new(cfg) {
        Ok(g) => g,
        Err(refusal) => {
            println!(
                "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{}\",\"refusal_name\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}",
                refusal.code(),
                json_escape(refusal.name()),
                refusal.exit_code(),
                json_escape(refusal.fix())
            );
            eprintln!("{refusal}");
            return refusal.exit_code();
        }
    };

    let mut sink = NoopDecedentTraceSink;
    let sealed_batch = match generator.generate_batch(count, &mut sink) {
        Ok(b) => b,
        Err(refusal) => {
            println!(
                "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{}\",\"refusal_name\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\"}}",
                refusal.code(),
                json_escape(refusal.name()),
                refusal.exit_code(),
                json_escape(refusal.fix())
            );
            eprintln!("{refusal}");
            return refusal.exit_code();
        }
    };

    // Strip sealed WorldDecedentKey before any output leaves fdcare-sealer (INV-P1).
    let records: Vec<_> = sealed_batch
        .into_iter()
        .map(|s| s.into_agent_record())
        .collect();

    if planted_name {
        let mut mutated = records[0].to_auditable_record();
        mutated.fields.insert(
            "decedent_name".to_owned(),
            FieldValue::FreeText("planted-negative-person-token".to_owned()),
        );
        match audit_record(&mutated) {
            Err(refusal) => {
                println!(
                    "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{}\",\"refusal_name\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\",\"planted\":\"name_field\"}}",
                    refusal.code(),
                    json_escape(refusal.name()),
                    refusal.exit_code(),
                    json_escape(refusal.fix())
                );
                eprintln!(
                    "FDCARE-REF-{} {} (exit {}): planted name field refused [fix: {}]",
                    refusal.code(),
                    refusal.name(),
                    refusal.exit_code(),
                    refusal.fix()
                );
                return refusal.exit_code();
            }
            Ok(()) => {
                eprintln!("planted negative unexpectedly passed audit_record");
                return 8;
            }
        }
    }

    let mut batch_bytes = Vec::with_capacity(10 + records.len() * 230);
    batch_bytes.extend_from_slice(&FMT_SYNDEC_BATCH_MAGIC);
    batch_bytes.extend_from_slice(&FMT_SYNDEC_BATCH_VERSION.to_le_bytes());
    let Ok(count_u32) = u32::try_from(records.len()) else {
        eprintln!("record count exceeds u32");
        return 3;
    };
    batch_bytes.extend_from_slice(&count_u32.to_le_bytes());

    let mut total_remains_units: u64 = 0;
    for rec in &records {
        if let Err(refusal) = audit_record(&rec.to_auditable_record()) {
            eprintln!("{refusal}");
            return refusal.exit_code();
        }
        let wire = match rec.to_canonical_bytes() {
            Ok(w) => w,
            Err(refusal) => {
                eprintln!("{refusal}");
                return refusal.exit_code();
            }
        };
        let Ok(wlen) = u32::try_from(wire.len()) else {
            eprintln!("record wire bytes overflow u32");
            return 3;
        };
        batch_bytes.extend_from_slice(&wlen.to_le_bytes());
        batch_bytes.extend_from_slice(&wire);
        if let CountCell::Observed(n) = rec.remains_unit_count {
            total_remains_units = total_remains_units.saturating_add(n);
        }
    }

    if let Some(out_path) = out_flag {
        if let Err(e) = validate_writable_out_path(&out_path) {
            eprintln!("{e}");
            return 2;
        }
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = fs::create_dir_all(parent)
        {
            eprintln!("failed to create output directory: {e}");
            return 5;
        }
        if let Err(e) = fs::write(&out_path, &batch_bytes) {
            eprintln!("failed to write FMT-SYNDEC-BATCH-1 output: {e}");
            return 5;
        }
    }

    let records_digest = Digest32::blake3(&batch_bytes).to_hex();
    let first = &records[0];
    println!(
        "{{\"ok\":true,\"sealer_boundary\":\"out_of_process\",\"format\":\"FMT-SYNDEC-BATCH-1\",\"world_id\":\"{}\",\"seed\":{},\"count\":{},\"total_remains_units\":{},\"records_digest\":\"{}\",\"first_decedent_key\":\"{}\",\"first_anchor_ref\":\"{}\",\"first_case_id\":{},\"first_primary_unit_id\":{},\"audit_zero_pii\":true}}",
        json_escape(&world_id),
        seed,
        records.len(),
        total_remains_units,
        records_digest,
        first.decedent_key.as_digest().to_hex(),
        first.record_anchor.as_digest().to_hex(),
        first.case_id.as_u64(),
        first.primary_unit_id.as_u64()
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_world_id_rejects_canonical_colon_and_dash_prefixes() {
        for forbidden in [
            "real",
            "REAL",
            "real:W-01",
            "Real:TX-prod",
            "real-prod-001",
            "real_01",
            "prod",
            "prod:W-01",
            "prod-01",
            "prod_01",
            "us-production-01",
        ] {
            assert!(
                is_real_world_id(forbidden),
                "must refuse real/prod world id '{forbidden}'"
            );
        }
        for allowed in ["sim:W-01", "sim-tx-m0", "shadow:W-01", "replay:W-01"] {
            assert!(
                !is_real_world_id(allowed),
                "non-real world id '{allowed}' should not match is_real_world_id"
            );
        }
    }

    #[test]
    fn cli_parsers_reject_invalid_integers_duplicates_unknown_flags_and_symlinks() {
        assert!(parse_u32_flag("1000", "--client-gid").is_ok());
        assert!(parse_u32_flag("+1000", "--client-gid").is_err());
        assert!(parse_u32_flag("abc", "--client-gid").is_err());
        assert!(parse_usize_flag("10", "--max-requests").is_ok());
        assert!(parse_usize_flag("-1", "--max-requests").is_err());

        // Strict serve/doctor/health/decedent-gen flag validation.
        assert_eq!(
            run_serve(&[
                "--state-dir".into(),
                "s".into(),
                "--client-socket".into(),
                "c".into(),
                "--admin-socket".into(),
                "a".into(),
                "--client-gid".into(),
                "not-a-gid".into(),
            ]),
            2
        );
        assert_eq!(run_doctor(&["--bogus".into()]), 2);
        assert_eq!(
            run_health(&[
                "--client-socket".into(),
                "a".into(),
                "--client-socket".into(),
                "b".into(),
            ]),
            2
        );
        assert_eq!(
            run_decedent_gen(&["--world-id".into(), "real:W-01".into()]),
            7
        );
        assert_eq!(
            run_decedent_gen(&["--world-id".into(), "sim:W-01".into(), "--bogus".into()]),
            2
        );
        assert_eq!(
            run_decedent_gen(&[
                "--world-id".into(),
                "sim:W-01".into(),
                "--seed".into(),
                "+5".into(),
            ]),
            2
        );

        #[cfg(unix)]
        {
            let dir = std::env::temp_dir().join(format!("fd-seal-main-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("mkdir");
            let target = dir.join("target.bin");
            let link = dir.join("link.bin");
            fs::write(&target, b"keep").expect("write target");
            std::os::unix::fs::symlink(&target, &link).expect("symlink");
            assert!(validate_writable_out_path(&link).is_err());
            assert!(validate_writable_out_path(&dir).is_err());
            assert!(validate_writable_out_path(Path::new("../escape.bin")).is_err());
            let _ = fs::remove_dir_all(&dir);
        }
    }
}
