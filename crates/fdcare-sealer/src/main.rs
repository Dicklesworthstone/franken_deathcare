//! Security-boundary sealer binary (`fdcare-sealer`), running under its own OS user
//! (plan §26.3–§26.4, §30.4–§30.5).
//!
//! Layer `B`: std-only, depends only on S0 (`fdcare-core`); nothing depends on it.

#![forbid(unsafe_code)]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use fdcare_core::count::CountCell;
use fdcare_core::ids::{AnchorRef, Digest32, OriginId, SiteId};
use fdcare_sealer::decedent_gen::{
    DecedentGenConfig, FieldValue, NoopDecedentTraceSink, SyntheticDecedentGenerator, audit_record,
    derive_seed_bytes,
};
use fdcare_sealer::protocol::{EXIT_SEALER_SEPARATION_ABSENT, SealerClientCall, SealerReply};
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
       fdcare-sealer decedent-gen --world-id <SIM-ID> --seed <U64> --count <N> [--out <PATH>] [--planted-name]\n"
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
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
        "serve" => run_serve(&args[1..]),
        "doctor" => run_doctor(&args[1..]),
        "health" => run_health(&args[1..]),
        "decedent-gen" => run_decedent_gen(&args[1..]),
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

fn is_real_world_id(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    lower == "real"
        || lower.starts_with("real-")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod-")
        || lower.contains("production")
}

fn run_decedent_gen(args: &[String]) -> ExitCode {
    let world_id = parse_flag_value(args, "--world-id")
        .or_else(|| env::var("FDCARE_WORLD_ID").ok())
        .unwrap_or_default();
    if world_id.trim().is_empty() {
        eprintln!("missing --world-id");
        return ExitCode::from(2);
    }
    if is_real_world_id(&world_id) {
        let fix = "fdcare world list";
        println!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-325\",\"refusal_name\":\"Real closed\",\"exit_code\":7,\"refusal_fix\":\"{}\",\"world_id\":\"{}\"}}",
            json_escape(fix),
            json_escape(&world_id)
        );
        eprintln!("FDCARE-REF-325 Real closed (exit 7): Real deployment is closed [fix: {fix}]");
        return ExitCode::from(7);
    }
    let seed = match parse_flag_value(args, "--seed").or_else(|| env::var("FDCARE_SEED").ok()) {
        Some(raw) => match raw.parse::<u64>() {
            Ok(v) => v,
            Err(_) => {
                eprintln!("invalid --seed '{raw}'");
                return ExitCode::from(2);
            }
        },
        None => 0,
    };
    let count = match parse_flag_value(args, "--count") {
        Some(raw) => match raw.parse::<u64>() {
            Ok(v) if (1..=10_000).contains(&v) => v,
            _ => {
                eprintln!("invalid --count '{raw}' (expected 1..=10000)");
                return ExitCode::from(2);
            }
        },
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
            return ExitCode::from(refusal.exit_code());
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
            return ExitCode::from(refusal.exit_code());
        }
    };

    // Strip sealed WorldDecedentKey before any output leaves fdcare-sealer (INV-P1).
    let records: Vec<_> = sealed_batch
        .into_iter()
        .map(|s| s.into_agent_record())
        .collect();

    if has_flag(args, "--planted-name") {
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
                return ExitCode::from(refusal.exit_code());
            }
            Ok(()) => {
                eprintln!("planted negative unexpectedly passed audit_record");
                return ExitCode::from(8);
            }
        }
    }

    let mut batch_bytes = Vec::with_capacity(10 + records.len() * 230);
    batch_bytes.extend_from_slice(&FMT_SYNDEC_BATCH_MAGIC);
    batch_bytes.extend_from_slice(&FMT_SYNDEC_BATCH_VERSION.to_le_bytes());
    let Ok(count_u32) = u32::try_from(records.len()) else {
        eprintln!("record count exceeds u32");
        return ExitCode::from(3);
    };
    batch_bytes.extend_from_slice(&count_u32.to_le_bytes());

    let mut total_remains_units: u64 = 0;
    for rec in &records {
        if let Err(refusal) = audit_record(&rec.to_auditable_record()) {
            eprintln!("{refusal}");
            return ExitCode::from(refusal.exit_code());
        }
        let wire = match rec.to_canonical_bytes() {
            Ok(w) => w,
            Err(refusal) => {
                eprintln!("{refusal}");
                return ExitCode::from(refusal.exit_code());
            }
        };
        let Ok(wlen) = u32::try_from(wire.len()) else {
            eprintln!("record wire bytes overflow u32");
            return ExitCode::from(3);
        };
        batch_bytes.extend_from_slice(&wlen.to_le_bytes());
        batch_bytes.extend_from_slice(&wire);
        if let CountCell::Observed(n) = rec.remains_unit_count {
            total_remains_units = total_remains_units.saturating_add(n);
        }
    }

    if let Some(out_raw) = parse_flag_value(args, "--out") {
        let out_path = PathBuf::from(&out_raw);
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(e) = fs::create_dir_all(parent)
        {
            eprintln!("failed to create output directory: {e}");
            return ExitCode::from(5);
        }
        if let Err(e) = fs::write(&out_path, &batch_bytes) {
            eprintln!("failed to write FMT-SYNDEC-BATCH-1 output: {e}");
            return ExitCode::from(5);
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
    ExitCode::SUCCESS
}
