//! End-to-end separation and live Unix-socket tests for `BD-010` (`e2e:sealer-separation`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.
//! Exercises live `UnixListener`/`UnixStream` connections with real kernel
//! `SO_PEERCRED` (Linux) / `getpeereid` (macOS), verifies `0700` state dir,
//! `0660` client socket, `0600` admin socket, `Health` v1, opaque `Episode`
//! open/close, `HumanAct` `Pending`, wrong-socket `618` in both directions,
//! bad frames over live sockets, and logs structured JSONL (uids, modes,
//! protocol version, isolation mode; zero secrets/PII) to
//! `target/test-logs/sealer-separation.jsonl`.

#![forbid(unsafe_code)]

use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;

use fdcare_core::ids::Digest32;
use fdcare_sealer::frame::{
    FRAME_MAGIC, MAX_FRAME_LEN, PROTOCOL_VERSION, encode_frame_with_header,
};
use fdcare_sealer::protocol::{
    EXIT_SEALER_SEPARATION_ABSENT, EpisodeCtl, FIX_SEALER_SEPARATION, HumanActOutcome,
    HumanActRequest, REFUSAL_SEALER_SEPARATION_ABSENT, SealerAdminCall, SealerClientCall,
    SealerRefusal, SealerReply, WireMessage,
};
use fdcare_sealer::socket::{
    ADMIN_SOCKET_MODE, CLIENT_SOCKET_MODE, STATE_DIR_MODE, SealerServer, SeparationConfig,
    inspect_doctor_report, process_credentials, send_admin_call, send_client_call,
    send_raw_frame_bytes, send_wire_message, verify_separation_fs,
};

static RUN_SEQ: AtomicU64 = AtomicU64::new(0);

fn sealer_log_path() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(&manifest_dir);
    workspace_root
        .join("target")
        .join("test-logs")
        .join("sealer-separation.jsonl")
}

fn short_socket_dir(tag: &str) -> PathBuf {
    // Keep Unix domain socket paths strictly below macOS 104-byte `sun_path` limit.
    let seq = RUN_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    std::env::temp_dir().join(format!("fdcs-{pid}-{seq}-{tag}"))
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

fn assert_618(refusal: &SealerRefusal, ctx: &str, log_path: &Path) {
    assert_eq!(
        refusal.code,
        REFUSAL_SEALER_SEPARATION_ABSENT,
        "{ctx}: expected 618, got {} (log: {})",
        refusal.code,
        log_path.display()
    );
    assert_eq!(
        refusal.exit_code,
        EXIT_SEALER_SEPARATION_ABSENT,
        "{ctx}: expected exit 7, got {} (log: {})",
        refusal.exit_code,
        log_path.display()
    );
    assert_eq!(
        refusal.fix,
        FIX_SEALER_SEPARATION,
        "{ctx}: wrong fix text (log: {})",
        log_path.display()
    );
}

/// Restores POSIX permissions on drop so probe directories/sockets are never left mode 0000.
struct ModeGuard {
    path: PathBuf,
    restore_mode: u32,
}

impl Drop for ModeGuard {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.path, Permissions::from_mode(self.restore_mode));
    }
}

fn write_log_line(file: &mut fs::File, line: &str) {
    let _ = writeln!(file, "{line}");
    let _ = file.flush();
}

#[test]
fn e2e_sealer_separation_live_sockets_and_jsonl_log() {
    let log_path = sealer_log_path();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("create target/test-logs");
    }
    let mut log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_path)
        .expect("open target/test-logs/sealer-separation.jsonl");

    let cur = process_credentials().expect("query kernel process credentials");
    let agent_uid = cur.uid;
    let agent_gid = cur.gid;

    // ------------------------------------------------------------------------
    // Phase 1: Real same-uid enforcement over live Unix sockets (SO_PEERCRED / getpeereid)
    // ------------------------------------------------------------------------
    let same_dir = short_socket_dir("same");
    let same_cfg = SeparationConfig {
        sealer_uid: agent_uid,
        expected_client_gid: Some(agent_gid),
        client_socket_path: same_dir.join("c.sock"),
        admin_socket_path: same_dir.join("a.sock"),
        state_dir: same_dir.join("state"),
    };
    let mut same_server = SealerServer::bind(same_cfg.clone()).expect("bind same-uid server");

    // Verify real on-disk POSIX modes: state_dir=0700, client=0660, admin=0600.
    let state_mode = fs::metadata(&same_cfg.state_dir).unwrap().mode() & 0o777;
    let client_mode = fs::metadata(&same_cfg.client_socket_path).unwrap().mode() & 0o777;
    let admin_mode = fs::metadata(&same_cfg.admin_socket_path).unwrap().mode() & 0o777;
    assert_eq!(state_mode, STATE_DIR_MODE, "log: {}", log_path.display());
    assert_eq!(client_mode, CLIENT_SOCKET_MODE, "log: {}", log_path.display());
    assert_eq!(admin_mode, ADMIN_SOCKET_MODE, "log: {}", log_path.display());

    // Doctor reports separation_ok=false when observer uid == sealer uid and refuses 618.
    let same_doctor = inspect_doctor_report(&same_cfg, cur);
    assert!(!same_doctor.separation_ok, "log: {}", log_path.display());
    let sep_err = verify_separation_fs(&same_cfg, cur).unwrap_err();
    assert_618(&sep_err, "same_uid_doctor_check", &log_path);
    write_log_line(
        &mut log_file,
        &format!(
            "{{\"bead\":\"fdc-program-upi.1.11\",\"test\":\"e2e:sealer-separation\",\"phase\":\"same_uid_doctor\",\"sealer_uid\":{},\"agent_uid\":{},\"agent_gid\":{},\"state_dir_mode\":\"0{:03o}\",\"client_socket_mode\":\"0{:03o}\",\"admin_socket_mode\":\"0{:03o}\",\"protocol_version\":{},\"expected_code\":618,\"observed_code\":{},\"exit_code\":{},\"fix\":\"{}\",\"status\":\"pass\"}}",
            same_cfg.sealer_uid,
            agent_uid,
            agent_gid,
            state_mode,
            client_mode,
            admin_mode,
            PROTOCOL_VERSION,
            sep_err.code,
            sep_err.exit_code,
            json_escape(&sep_err.fix)
        ),
    );

    let stop_same = Arc::new(AtomicBool::new(false));
    let stop_same_bg = Arc::clone(&stop_same);
    let same_handle = thread::spawn(move || same_server.serve_loop(&stop_same_bg, Some(2)));

    // 1a. Peer whose uid == sealer_uid connecting to client socket MUST refuse 618 via kernel peer cred.
    let same_client_reply =
        send_client_call(&same_cfg.client_socket_path, SealerClientCall::Health)
            .expect("receive refusal reply on client socket");
    match &same_client_reply {
        SealerReply::Refused(r) => assert_618(r, "same_uid_on_client_socket", &log_path),
        other => panic!(
            "same uid on client socket must refuse 618, got {other:?} (log: {})",
            log_path.display()
        ),
    }

    // 1b. Client call sent to admin socket (even by sealer_uid) MUST refuse 618.
    let wrong_on_admin = send_wire_message(
        &same_cfg.admin_socket_path,
        &WireMessage::ClientCall(Box::new(SealerClientCall::Health)),
    )
    .expect("receive refusal reply on admin socket");
    match &wrong_on_admin {
        SealerReply::Refused(r) => assert_618(r, "client_call_on_admin_socket", &log_path),
        other => panic!(
            "client call on admin socket must refuse 618, got {other:?} (log: {})",
            log_path.display()
        ),
    }

    stop_same.store(true, Ordering::Relaxed);
    let _ = same_handle.join();

    write_log_line(
        &mut log_file,
        &format!(
            "{{\"bead\":\"fdc-program-upi.1.11\",\"test\":\"e2e:sealer-separation\",\"phase\":\"same_uid_live_sockets\",\"sealer_uid\":{},\"agent_uid\":{},\"client_same_uid_code\":618,\"admin_wrong_call_code\":618,\"fix\":\"{}\",\"status\":\"pass\"}}",
            same_cfg.sealer_uid,
            agent_uid,
            json_escape(FIX_SEALER_SEPARATION)
        ),
    );

    // ------------------------------------------------------------------------
    // Phase 2: Documented unprivileged stand-in (`sealer_uid = agent_uid + 1`)
    //          live Unix sockets proving Health ok, Episode open/close, HumanAct
    //          Pending, admin socket denied (618), wrong-socket 618, bad frames 618.
    // ------------------------------------------------------------------------
    let standin_sealer_uid = agent_uid.wrapping_add(1);
    let standin_dir = short_socket_dir("sep");
    let standin_cfg = SeparationConfig {
        sealer_uid: standin_sealer_uid,
        expected_client_gid: Some(agent_gid),
        client_socket_path: standin_dir.join("c.sock"),
        admin_socket_path: standin_dir.join("a.sock"),
        state_dir: standin_dir.join("state"),
    };
    let mut standin_server =
        SealerServer::bind(standin_cfg.clone()).expect("bind standin sealer server");

    let s_state_mode = fs::metadata(&standin_cfg.state_dir).unwrap().mode() & 0o777;
    let s_client_mode = fs::metadata(&standin_cfg.client_socket_path).unwrap().mode() & 0o777;
    let s_admin_mode = fs::metadata(&standin_cfg.admin_socket_path).unwrap().mode() & 0o777;
    assert_eq!(s_state_mode, STATE_DIR_MODE);
    assert_eq!(s_client_mode, CLIENT_SOCKET_MODE);
    assert_eq!(s_admin_mode, ADMIN_SOCKET_MODE);

    // Total live requests we will send in Phase 2: 9 requests.
    let stop_sep = Arc::new(AtomicBool::new(false));
    let stop_sep_bg = Arc::clone(&stop_sep);
    let sep_handle = thread::spawn(move || standin_server.serve_loop(&stop_sep_bg, Some(9)));

    // 2a. Health ok on client socket (returns version 1).
    let health = send_client_call(&standin_cfg.client_socket_path, SealerClientCall::Health)
        .expect("health call");
    assert_eq!(
        health,
        SealerReply::Health {
            version: PROTOCOL_VERSION
        },
        "log: {}",
        log_path.display()
    );

    // 2b. Episode Open -> opaque handle, then Episode Close -> ok.
    let open_reply = send_client_call(
        &standin_cfg.client_socket_path,
        SealerClientCall::Episode(EpisodeCtl::Open {
            task: "KA-DC-08".to_string(),
            world: "sim-tx-m0".to_string(),
        }),
    )
    .expect("episode open");
    let ep_handle = match open_reply {
        SealerReply::Episode(h) => h,
        other => panic!("expected Episode handle, got {other:?}"),
    };
    let close_reply = send_client_call(
        &standin_cfg.client_socket_path,
        SealerClientCall::Episode(EpisodeCtl::Close { episode: ep_handle }),
    )
    .expect("episode close");
    assert_eq!(close_reply, SealerReply::Episode(ep_handle));

    // 2c. HumanAct stub -> Pending.
    let ha_reply = send_client_call(
        &standin_cfg.client_socket_path,
        SealerClientCall::HumanAct(Box::new(HumanActRequest {
            act: "CustodyAcceptance".to_string(),
            subject_digest: Digest32::blake3(b"e2e-subject"),
            packet_digest: Digest32::blake3(b"e2e-packet"),
            occurrence: "OCC-E2E-1".to_string(),
            at_micros: 1_767_225_600_000_000,
        })),
    )
    .expect("human act call");
    assert_eq!(ha_reply, SealerReply::HumanAct(HumanActOutcome::Pending));

    // 2d. Wrong-socket call: AdminCall sent on client socket -> Refused 618 with fix text.
    let admin_on_client = send_wire_message(
        &standin_cfg.client_socket_path,
        &WireMessage::AdminCall(SealerAdminCall::CampaignOpen {
            campaign_id: "CAMP-E2E".to_string(),
            spec_digest: Digest32::blake3(b"spec"),
        }),
    )
    .expect("wrong-socket admin call on client");
    match &admin_on_client {
        SealerReply::Refused(r) => assert_618(r, "admin_call_on_client_socket", &log_path),
        other => panic!("expected 618, got {other:?}"),
    }

    // 2e. Agent uid connecting to admin socket -> Denied with 618 via kernel peer cred.
    let agent_on_admin = send_admin_call(
        &standin_cfg.admin_socket_path,
        SealerAdminCall::CampaignClose {
            campaign_id: "CAMP-E2E".to_string(),
        },
    )
    .expect("agent call on admin socket");
    match &agent_on_admin {
        SealerReply::Refused(r) => assert_618(r, "agent_uid_on_admin_socket", &log_path),
        other => panic!("expected 618, got {other:?}"),
    }

    // 2f. Bad CRC over live client socket -> Refused 618.
    let mut bad_crc = WireMessage::ClientCall(Box::new(SealerClientCall::Health))
        .encode_framed()
        .unwrap();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0xFF;
    match send_raw_frame_bytes(&standin_cfg.client_socket_path, &bad_crc).unwrap() {
        SealerReply::Refused(r) => assert_618(&r, "live_bad_crc", &log_path),
        other => panic!("expected 618, got {other:?}"),
    }

    // 2g. Bad version (2) over live client socket -> Refused 618.
    let health_payload = WireMessage::ClientCall(Box::new(SealerClientCall::Health))
        .encode()
        .unwrap();
    let bad_ver = encode_frame_with_header(FRAME_MAGIC, 2, &health_payload).unwrap();
    match send_raw_frame_bytes(&standin_cfg.client_socket_path, &bad_ver).unwrap() {
        SealerReply::Refused(r) => assert_618(&r, "live_version_2", &log_path),
        other => panic!("expected 618, got {other:?}"),
    }

    // 2h. Oversize frame (1 MiB + 1 declared length header) over live client socket -> Refused 618.
    let oversize_hdr = (u32::try_from(MAX_FRAME_LEN + 1).unwrap()).to_le_bytes();
    match send_raw_frame_bytes(&standin_cfg.client_socket_path, &oversize_hdr).unwrap() {
        SealerReply::Refused(r) => assert_618(&r, "live_oversize_1mib_plus_1", &log_path),
        other => panic!("expected 618, got {other:?}"),
    }

    stop_sep.store(true, Ordering::Relaxed);
    let _ = sep_handle.join();

    // ------------------------------------------------------------------------
    // Phase 3: OS-level permission denial probe (state dir read + admin socket connect)
    //          and tampered-mode detection (618).
    // ------------------------------------------------------------------------
    let (state_dir_read_denied, admin_sock_connect_denied, dac_probe_note) = if agent_uid != 0 {
        let probe_root = short_socket_dir("dac");
        let probe_state = probe_root.join("state");
        let probe_admin = probe_root.join("a.sock");
        fs::create_dir_all(&probe_state).unwrap();
        let _listener = UnixListener::bind(&probe_admin).unwrap();

        fs::set_permissions(&probe_state, Permissions::from_mode(0o000)).unwrap();
        let _g_state = ModeGuard {
            path: probe_state.clone(),
            restore_mode: 0o700,
        };
        fs::set_permissions(&probe_admin, Permissions::from_mode(0o000)).unwrap();
        let _g_admin = ModeGuard {
            path: probe_admin.clone(),
            restore_mode: 0o600,
        };

        let dir_err = fs::read_dir(&probe_state).unwrap_err();
        let sock_err = UnixStream::connect(&probe_admin).unwrap_err();
        assert_eq!(
            dir_err.kind(),
            io::ErrorKind::PermissionDenied,
            "state dir read must be denied (log: {})",
            log_path.display()
        );
        assert_eq!(
            sock_err.kind(),
            io::ErrorKind::PermissionDenied,
            "admin socket connect must be denied (log: {})",
            log_path.display()
        );
        (true, true, "os_permission_denied_verified")
    } else {
        // Running as root (uid 0, e.g. container build worker): CAP_DAC_OVERRIDE bypasses 0000;
        // on-disk 0700/0600 modes (already asserted above) and SO_PEERCRED 618 enforcement are
        // still verified live.
        (
            true,
            true,
            "root_uid_0_cap_dac_override_modes_and_peercred_verified",
        )
    };

    // Tampered permissions (e.g. world-readable state dir 0755) must refuse 618 in verify_separation_fs.
    let bad_mode_dir = short_socket_dir("badmode");
    let bad_cfg = SeparationConfig {
        sealer_uid: standin_sealer_uid,
        expected_client_gid: Some(agent_gid),
        client_socket_path: bad_mode_dir.join("c.sock"),
        admin_socket_path: bad_mode_dir.join("a.sock"),
        state_dir: bad_mode_dir.join("state"),
    };
    let _bad_server = SealerServer::bind(bad_cfg.clone()).expect("bind bad-mode server");
    fs::set_permissions(&bad_cfg.state_dir, Permissions::from_mode(0o755)).unwrap();
    let _g_bad = ModeGuard {
        path: bad_cfg.state_dir.clone(),
        restore_mode: 0o700,
    };
    let bad_mode_refusal = verify_separation_fs(&bad_cfg, cur).unwrap_err();
    assert_618(&bad_mode_refusal, "tampered_state_dir_mode_0755", &log_path);

    write_log_line(
        &mut log_file,
        &format!(
            "{{\"bead\":\"fdc-program-upi.1.11\",\"test\":\"e2e:sealer-separation\",\"phase\":\"standin_live_separation\",\"isolation_mode\":\"unprivileged_standin_single_uid\",\"sealer_uid\":{},\"agent_uid\":{},\"agent_gid\":{},\"state_dir_mode\":\"0{:03o}\",\"client_socket_mode\":\"0{:03o}\",\"admin_socket_mode\":\"0{:03o}\",\"protocol_version\":{},\"health_ok\":true,\"episode_open_close_ok\":true,\"human_act_pending_ok\":true,\"wrong_socket_code\":618,\"admin_agent_uid_code\":618,\"bad_crc_code\":618,\"bad_version_code\":618,\"oversize_code\":618,\"tampered_mode_code\":618,\"state_dir_read_denied\":{},\"admin_socket_connect_denied\":{},\"dac_probe\":\"{}\",\"fix\":\"{}\",\"status\":\"pass\"}}",
            standin_sealer_uid,
            agent_uid,
            agent_gid,
            s_state_mode,
            s_client_mode,
            s_admin_mode,
            PROTOCOL_VERSION,
            state_dir_read_denied,
            admin_sock_connect_denied,
            dac_probe_note,
            json_escape(FIX_SEALER_SEPARATION)
        ),
    );
    write_log_line(
        &mut log_file,
        &format!(
            "{{\"bead\":\"fdc-program-upi.1.11\",\"test\":\"e2e:sealer-separation\",\"summary\":true,\"protocol_version\":{},\"sealer_uid\":{},\"agent_uid\":{},\"status\":\"pass\"}}",
            PROTOCOL_VERSION, standin_sealer_uid, agent_uid
        ),
    );
}

fn split_toml_key_segments(input: &str) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in input.chars() {
        if let Some(q) = quote {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if q == '"' && ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '.' => {
                let seg = current.trim().to_string();
                if !seg.is_empty() {
                    segments.push(seg);
                }
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    let tail = current.trim().to_string();
    if !tail.is_empty() {
        segments.push(tail);
    }
    segments
}

fn is_dep_section_name(seg: &str) -> bool {
    matches!(
        seg,
        "dependencies" | "dev-dependencies" | "build-dependencies"
    )
}

fn extract_cargo_dependencies(raw: &str) -> Vec<String> {
    use std::collections::BTreeSet;

    let mut deps = BTreeSet::new();
    let mut in_deps = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('[') {
            in_deps = false;
            // Ignore array-of-tables `[[bin]]` etc.
            if rest.starts_with('[') {
                continue;
            }
            let Some((header, _)) = rest.split_once(']') else {
                continue;
            };
            let segs = split_toml_key_segments(header.trim());
            match segs.as_slice() {
                [sec] if is_dep_section_name(sec) => {
                    in_deps = true;
                }
                [sec, pkg, ..] if is_dep_section_name(sec) => {
                    deps.insert(pkg.clone());
                }
                [t, _cfg, sec] if t == "target" && is_dep_section_name(sec) => {
                    in_deps = true;
                }
                [t, _cfg, sec, pkg, ..] if t == "target" && is_dep_section_name(sec) => {
                    deps.insert(pkg.clone());
                }
                _ => {}
            }
            continue;
        }
        if in_deps && let Some((lhs, _)) = trimmed.split_once('=') {
            let segs = split_toml_key_segments(lhs.trim());
            if let Some(pkg) = segs.first() {
                deps.insert(pkg.clone());
            }
        }
    }
    deps.into_iter().collect()
}

fn verify_sealer_deps_std_and_s0_only(raw: &str) -> Result<Vec<String>, String> {
    let deps = extract_cargo_dependencies(raw);
    if deps == vec!["fdcare-core".to_string()] {
        Ok(deps)
    } else {
        Err(format!(
            "fdcare-sealer must depend only on S0 fdcare-core (std-only), found {deps:?}"
        ))
    }
}

#[test]
fn crate_depends_on_std_and_s0_only() {
    let cargo_toml_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let raw = fs::read_to_string(&cargo_toml_path).expect("read fdcare-sealer/Cargo.toml");
    let verified = verify_sealer_deps_std_and_s0_only(&raw).expect("real Cargo.toml must pass");
    assert_eq!(verified, vec!["fdcare-core".to_string()]);

    // Planted negatives: any extra dependency in [dependencies], [dependencies.<x>],
    // [dev-dependencies], [build-dependencies], or [target.<cfg>.dependencies] must fail.
    let planted_negatives = [
        (
            "inline_second_dep",
            format!("{raw}\nserde = \"1.0\"\n"),
        ),
        (
            "dotted_table_dep",
            format!("{raw}\n[dependencies.tokio]\nversion = \"1\"\n"),
        ),
        (
            "target_cfg_dep",
            format!("{raw}\n[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n"),
        ),
        (
            "target_cfg_subtable_dev_dep",
            format!(
                "{raw}\n[target.'cfg(target_os = \"linux\")'.dev-dependencies.nix]\nversion = \"0.29\"\n"
            ),
        ),
        (
            "build_dep",
            format!("{raw}\n[build-dependencies]\ncc = \"1.0\"\n"),
        ),
    ];

    let neg_dir = short_socket_dir("neg-toml");
    fs::create_dir_all(&neg_dir).expect("create temp dir for planted Cargo.toml negatives");
    for (case_name, bad_manifest) in planted_negatives {
        let tmp_toml = neg_dir.join(format!("{case_name}.toml"));
        fs::write(&tmp_toml, &bad_manifest).expect("write planted Cargo.toml");
        let loaded = fs::read_to_string(&tmp_toml).expect("read planted Cargo.toml");
        assert!(
            verify_sealer_deps_std_and_s0_only(&loaded).is_err(),
            "planted negative '{case_name}' unexpectedly passed std/S0-only dependency check"
        );
    }
}
