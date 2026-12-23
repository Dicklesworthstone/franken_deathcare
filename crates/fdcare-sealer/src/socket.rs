//! Dual Unix-socket `FMT-SEALER-1` server, `G-SEAL` peer-uid guard (`618`),
//! separation doctor checks, and `unit:fdcare-sealer::socket` (plan §26.4, §26.15–§26.16).
//!
//! Pure `std`-only synchronous I/O (no `asupersync`, `tokio`, or `serde`) and
//! `#![forbid(unsafe_code)]`; all OS peer-credential FFI stays isolated in [`crate::peer_cred`].

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use fdcare_core::ids::Digest32;

use crate::frame::{PROTOCOL_VERSION, read_frame, write_frame};
use crate::peer_cred::{PeerCred, current_credentials, peer_credentials};
use crate::protocol::{
    EpisodeCtl, EpisodeHandle, HumanActOutcome, SealerAdminCall, SealerClientCall, SealerRefusal,
    SealerReply, WireMessage, is_real_world_id,
};

/// Required POSIX mode for the client Unix socket (`0660`, group `fdcare`; §26.4).
pub const CLIENT_SOCKET_MODE: u32 = 0o660;

/// Required POSIX mode for the admin Unix socket (`0600`, sealer uid only; §26.4).
pub const ADMIN_SOCKET_MODE: u32 = 0o600;

/// Required POSIX mode for the sealer state directory (`0700`, sealer uid only; §26.4).
pub const STATE_DIR_MODE: u32 = 0o700;

/// Which of the two `FMT-SEALER-1` Unix sockets received a connection.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SocketKind {
    /// Client socket (`0660`, group `fdcare`): refuses peer uid equal to the sealer's (`618`).
    Client,
    /// Admin socket (`0600`): accepts **only** the sealer's own uid (`618` otherwise).
    Admin,
}

impl SocketKind {
    /// Short name for diagnostics and structured logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Admin => "admin",
        }
    }
}

/// Configuration for `fdcare-sealer` separation boundaries and Unix sockets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SeparationConfig {
    pub sealer_uid: u32,
    pub expected_client_gid: Option<u32>,
    pub client_socket_path: PathBuf,
    pub admin_socket_path: PathBuf,
    pub state_dir: PathBuf,
}

/// Non-secret diagnostic report emitted by `fdcare doctor --component sealer`.
///
/// Reports uids, socket modes, group, state-dir mode, and protocol version — never secrets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DoctorReport {
    pub sealer_uid: u32,
    pub observer_uid: u32,
    pub observer_gid: u32,
    pub client_socket_mode: Option<u32>,
    pub client_socket_gid: Option<u32>,
    pub admin_socket_mode: Option<u32>,
    pub admin_socket_uid: Option<u32>,
    pub state_dir_mode: Option<u32>,
    pub state_dir_uid: Option<u32>,
    pub protocol_version: u16,
    pub separation_ok: bool,
    pub findings: Vec<String>,
}

impl DoctorReport {
    /// Render as a deterministic single-line JSON object containing zero secrets or PII.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let fmt_oct = |v: Option<u32>| match v {
            Some(m) => format!("\"0{m:03o}\""),
            None => "null".to_string(),
        };
        let fmt_u32 = |v: Option<u32>| match v {
            Some(x) => x.to_string(),
            None => "null".to_string(),
        };
        let findings_json: Vec<String> = self
            .findings
            .iter()
            .map(|f| format!("\"{}\"", json_escape(f)))
            .collect();
        format!(
            "{{\"component\":\"sealer\",\"protocol_version\":{},\"sealer_uid\":{},\"observer_uid\":{},\"observer_gid\":{},\"client_socket_mode\":{},\"client_socket_gid\":{},\"admin_socket_mode\":{},\"admin_socket_uid\":{},\"state_dir_mode\":{},\"state_dir_uid\":{},\"separation_ok\":{},\"findings\":[{}]}}",
            self.protocol_version,
            self.sealer_uid,
            self.observer_uid,
            self.observer_gid,
            fmt_oct(self.client_socket_mode),
            fmt_u32(self.client_socket_gid),
            fmt_oct(self.admin_socket_mode),
            fmt_u32(self.admin_socket_uid),
            fmt_oct(self.state_dir_mode),
            fmt_u32(self.state_dir_uid),
            self.separation_ok,
            findings_json.join(","),
        )
    }
}

/// `G-SEAL` peer-uid guard invoked on every `FMT-SEALER-1` socket connection (§26.15).
///
/// - On [`SocketKind::Client`]: any peer whose uid equals `sealer_uid` refuses `618`.
/// - On [`SocketKind::Admin`]: any peer whose uid does **not** equal `sealer_uid` refuses `618`.
pub fn verify_peer_for_socket(
    socket: SocketKind,
    sealer_uid: u32,
    peer: PeerCred,
) -> Result<(), SealerRefusal> {
    verify_peer_for_socket_with_gid(socket, sealer_uid, None, peer)
}

/// `G-SEAL` peer-uid and optional client-group (`--client-gid`) guard invoked on every
/// `FMT-SEALER-1` socket connection (§26.4, §26.15).
pub fn verify_peer_for_socket_with_gid(
    socket: SocketKind,
    sealer_uid: u32,
    expected_client_gid: Option<u32>,
    peer: PeerCred,
) -> Result<(), SealerRefusal> {
    match socket {
        SocketKind::Client => {
            if peer.uid == sealer_uid {
                return Err(SealerRefusal::separation_absent(format!(
                    "client socket rejected peer uid {} matching sealer uid {sealer_uid}",
                    peer.uid
                )));
            }
            if let Some(req_gid) = expected_client_gid
                && peer.gid != req_gid
            {
                return Err(SealerRefusal::separation_absent(format!(
                    "client socket rejected peer gid {} (requires fdcare group gid {req_gid})",
                    peer.gid
                )));
            }
            Ok(())
        }
        SocketKind::Admin => {
            if peer.uid != sealer_uid {
                return Err(SealerRefusal::separation_absent(format!(
                    "admin socket rejected peer uid {} (requires sealer uid {sealer_uid})",
                    peer.uid
                )));
            }
            Ok(())
        }
    }
}

fn is_macos_os_root_symlink(path: &Path) -> bool {
    cfg!(target_os = "macos") && matches!(path.to_str(), Some("/tmp" | "/var" | "/etc"))
}

fn reject_symlink_or_parent_traversal(path: &Path, label: &str) -> Result<(), SealerRefusal> {
    if path.as_os_str().is_empty() {
        return Err(SealerRefusal::separation_absent(format!(
            "{label} path must not be empty"
        )));
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(SealerRefusal::separation_absent(format!(
            "{label} path '{}' must not contain '..'",
            path.display()
        )));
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
                    return Err(SealerRefusal::separation_absent(format!(
                        "{label} refuses symlink component '{}'",
                        current.display()
                    )));
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(SealerRefusal::separation_absent(format!(
                    "{label} cannot inspect '{}': {err}",
                    current.display()
                )));
            }
        }
    }
    Ok(())
}

/// Inspect OS separation properties for `fdcare doctor --component sealer` without
/// ever reading or logging secrets.
#[must_use]
pub fn inspect_doctor_report(config: &SeparationConfig, observer: PeerCred) -> DoctorReport {
    let mut findings = Vec::new();

    if observer.uid == config.sealer_uid {
        findings.push(format!(
            "observer uid {} equals sealer uid {} (separate OS user unproven)",
            observer.uid, config.sealer_uid
        ));
    }

    let (state_dir_mode, state_dir_uid) = match fs::symlink_metadata(&config.state_dir) {
        Ok(meta) => {
            let mode = meta.mode() & 0o777;
            let uid = meta.uid();
            if meta.file_type().is_symlink() {
                findings.push("state_dir path must not be a symlink".to_string());
            } else if !meta.is_dir() {
                findings.push("state_dir path is not a directory".to_string());
            }
            if mode != STATE_DIR_MODE {
                findings.push(format!(
                    "state_dir mode is 0{mode:03o}, expected 0{STATE_DIR_MODE:03o}"
                ));
            }
            if uid != config.sealer_uid {
                findings.push(format!(
                    "state_dir owner uid is {uid}, expected sealer uid {}",
                    config.sealer_uid
                ));
            }
            (Some(mode), Some(uid))
        }
        Err(err) => {
            if err.kind() == io::ErrorKind::PermissionDenied {
                // PermissionDenied when observer != sealer_uid is consistent with separation;
                // report mode/uid as inaccessible to the agent rather than a failure.
                if observer.uid == config.sealer_uid {
                    findings.push(format!("state_dir inaccessible to sealer uid: {err}"));
                }
            } else {
                findings.push(format!("state_dir metadata unavailable: {err}"));
            }
            (None, None)
        }
    };

    let (client_socket_mode, client_socket_gid) =
        match fs::symlink_metadata(&config.client_socket_path) {
            Ok(meta) => {
                let mode = meta.mode() & 0o777;
                let gid = meta.gid();
                if meta.file_type().is_symlink() {
                    findings.push("client socket path must not be a symlink".to_string());
                } else if !meta.file_type().is_socket() {
                    findings.push("client socket path is not a Unix domain socket".to_string());
                }
                if mode != CLIENT_SOCKET_MODE {
                    findings.push(format!(
                        "client socket mode is 0{mode:03o}, expected 0{CLIENT_SOCKET_MODE:03o}"
                    ));
                }
                if let Some(expected_gid) = config.expected_client_gid
                    && gid != expected_gid
                {
                    findings.push(format!(
                        "client socket gid is {gid}, expected fdcare group gid {expected_gid}"
                    ));
                }
                (Some(mode), Some(gid))
            }
            Err(err) => {
                findings.push(format!("client socket metadata unavailable: {err}"));
                (None, None)
            }
        };

    let (admin_socket_mode, admin_socket_uid) =
        match fs::symlink_metadata(&config.admin_socket_path) {
            Ok(meta) => {
                let mode = meta.mode() & 0o777;
                let uid = meta.uid();
                if meta.file_type().is_symlink() {
                    findings.push("admin socket path must not be a symlink".to_string());
                } else if !meta.file_type().is_socket() {
                    findings.push("admin socket path is not a Unix domain socket".to_string());
                }
                if mode != ADMIN_SOCKET_MODE {
                    findings.push(format!(
                        "admin socket mode is 0{mode:03o}, expected 0{ADMIN_SOCKET_MODE:03o}"
                    ));
                }
                if uid != config.sealer_uid {
                    findings.push(format!(
                        "admin socket owner uid is {uid}, expected sealer uid {}",
                        config.sealer_uid
                    ));
                }
                (Some(mode), Some(uid))
            }
            Err(err) => {
                if err.kind() != io::ErrorKind::PermissionDenied
                    || observer.uid == config.sealer_uid
                {
                    findings.push(format!("admin socket metadata unavailable: {err}"));
                }
                (None, None)
            }
        };

    let separation_ok = findings.is_empty();
    DoctorReport {
        sealer_uid: config.sealer_uid,
        observer_uid: observer.uid,
        observer_gid: observer.gid,
        client_socket_mode,
        client_socket_gid,
        admin_socket_mode,
        admin_socket_uid,
        state_dir_mode,
        state_dir_uid,
        protocol_version: PROTOCOL_VERSION,
        separation_ok,
        findings,
    }
}

/// Enforce `G-SEAL` separation checks against filesystem metadata and observer uid;
/// returns `Err(FDCARE-REF-618)` if separation cannot be proven.
pub fn verify_separation_fs(
    config: &SeparationConfig,
    observer: PeerCred,
) -> Result<DoctorReport, SealerRefusal> {
    let report = inspect_doctor_report(config, observer);
    if !report.separation_ok {
        return Err(SealerRefusal::separation_absent(report.findings.join("; ")));
    }
    Ok(report)
}

/// Pure in-process state machine for the M0 `fdcare-sealer` skeleton.
///
/// Holds only opaque episode handles and an internal token derivation salt that is
/// **never** serialized onto any reply or diagnostic surface.
#[derive(Debug)]
pub struct SealerState {
    next_episode_id: u64,
    open_episodes: BTreeSet<EpisodeHandle>,
    opaque_token_salt: [u8; 32],
}

impl Default for SealerState {
    fn default() -> Self {
        Self::new()
    }
}

impl SealerState {
    /// Initialize an empty M0 sealer state.
    #[must_use]
    pub fn new() -> Self {
        let salt = Digest32::blake3(b"fdcare-sealer:m0:opaque-episode-handle-salt:v1");
        Self {
            next_episode_id: 1,
            open_episodes: BTreeSet::new(),
            opaque_token_salt: *salt.as_bytes(),
        }
    }

    /// Number of currently open Sim episodes.
    #[must_use]
    pub fn open_episode_count(&self) -> usize {
        self.open_episodes.len()
    }

    /// Authenticate `peer` for `socket`, decode one framed `FMT-SEALER-1` request,
    /// enforce socket-direction isolation, and dispatch the M0 skeleton handler.
    #[must_use]
    pub fn handle_framed_request(
        &mut self,
        socket: SocketKind,
        sealer_uid: u32,
        peer: PeerCred,
        frame_bytes: &[u8],
    ) -> SealerReply {
        if let Err(refusal) = verify_peer_for_socket(socket, sealer_uid, peer) {
            return SealerReply::Refused(refusal);
        }
        let msg = match WireMessage::decode_framed(frame_bytes) {
            Ok(msg) => msg,
            Err(refusal) => return SealerReply::Refused(refusal),
        };
        self.dispatch_authenticated(socket, msg)
    }

    /// Dispatch a decoded [`WireMessage`] after peer credentials have already passed `G-SEAL`.
    #[must_use]
    pub fn dispatch_authenticated(&mut self, socket: SocketKind, msg: WireMessage) -> SealerReply {
        match (socket, msg) {
            (SocketKind::Client, WireMessage::ClientCall(call)) => self.handle_client_call(*call),
            (SocketKind::Admin, WireMessage::AdminCall(call)) => self.handle_admin_call(call),
            (SocketKind::Client, WireMessage::AdminCall(call)) => {
                SealerReply::Refused(SealerRefusal::separation_absent(format!(
                    "admin call '{}' rejected on client socket",
                    call.name()
                )))
            }
            (SocketKind::Admin, WireMessage::ClientCall(call)) => {
                SealerReply::Refused(SealerRefusal::separation_absent(format!(
                    "client call '{}' rejected on admin socket",
                    call.name()
                )))
            }
            (_, WireMessage::Reply(_)) => SealerReply::Refused(SealerRefusal::separation_absent(
                "unexpected reply frame submitted as request",
            )),
        }
    }

    fn handle_client_call(&mut self, call: SealerClientCall) -> SealerReply {
        match call {
            SealerClientCall::Health => SealerReply::Health {
                version: PROTOCOL_VERSION,
            },
            SealerClientCall::Episode(EpisodeCtl::Open { task, world }) => {
                // Peer and frame are already authenticated; classify the lane before any state changes, so
                // a Real open neither takes an episode id nor joins the open set.
                if is_real_world_id(&world) {
                    return SealerReply::Refused(SealerRefusal::real_closed());
                }
                let id = self.next_episode_id;
                self.next_episode_id = self.next_episode_id.saturating_add(1);
                let mut material = Vec::with_capacity(8 + task.len() + world.len() + 2);
                material.extend_from_slice(&id.to_le_bytes());
                material.push(0x1F);
                material.extend_from_slice(task.as_bytes());
                material.push(0x1F);
                material.extend_from_slice(world.as_bytes());
                let opaque_token = Digest32::blake3_keyed(&self.opaque_token_salt, &material);
                let handle = EpisodeHandle { id, opaque_token };
                self.open_episodes.insert(handle);
                SealerReply::Episode(handle)
            }
            SealerClientCall::Episode(EpisodeCtl::Close { episode }) => {
                if self.open_episodes.remove(&episode) {
                    SealerReply::Episode(episode)
                } else {
                    SealerReply::Refused(SealerRefusal::separation_absent(format!(
                        "episode handle {} is not open",
                        episode.id
                    )))
                }
            }
            SealerClientCall::HumanAct(_) => SealerReply::HumanAct(HumanActOutcome::Pending),
            other => SealerReply::Refused(SealerRefusal::capability_unavailable(other.name())),
        }
    }

    fn handle_admin_call(&mut self, call: SealerAdminCall) -> SealerReply {
        SealerReply::Refused(SealerRefusal::capability_unavailable(call.name()))
    }

    /// Serve one synchronous `FMT-SEALER-1` request/reply exchange on a connected Unix stream.
    ///
    /// Queries kernel peer credentials via [`peer_credentials`] (`SO_PEERCRED` / `getpeereid`),
    /// enforces `G-SEAL`, reads one bounded frame (`<= 1 MiB`), dispatches, and writes one
    /// framed [`SealerReply`].
    pub fn handle_unix_stream(
        &mut self,
        socket: SocketKind,
        sealer_uid: u32,
        stream: &mut UnixStream,
    ) -> Result<SealerReply, SealerRefusal> {
        self.handle_unix_stream_with_gid(socket, sealer_uid, None, stream)
    }

    /// As [`Self::handle_unix_stream`], additionally enforcing `expected_client_gid` on
    /// [`SocketKind::Client`] connections when configured.
    pub fn handle_unix_stream_with_gid(
        &mut self,
        socket: SocketKind,
        sealer_uid: u32,
        expected_client_gid: Option<u32>,
        stream: &mut UnixStream,
    ) -> Result<SealerReply, SealerRefusal> {
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

        let reply = match peer_credentials(stream) {
            Err(err) => SealerReply::Refused(SealerRefusal::separation_absent(format!(
                "kernel peer credential query failed on {} socket: {err}",
                socket.as_str()
            ))),
            Ok(peer) => match verify_peer_for_socket_with_gid(
                socket,
                sealer_uid,
                expected_client_gid,
                peer,
            ) {
                Err(refusal) => SealerReply::Refused(refusal),
                Ok(()) => match read_frame(stream) {
                    Err(refusal) => SealerReply::Refused(refusal),
                    Ok(raw) => match WireMessage::decode(&raw.payload) {
                        Err(refusal) => SealerReply::Refused(refusal),
                        Ok(msg) => self.dispatch_authenticated(socket, msg),
                    },
                },
            },
        };

        let encoded_reply = WireMessage::Reply(Box::new(reply.clone())).encode()?;
        write_frame(stream, &encoded_reply)?;
        Ok(reply)
    }
}

/// Synchronous dual-socket `fdcare-sealer` server binding client (`0660`) and admin (`0600`)
/// Unix domain sockets and enforcing `0700` on its state directory.
pub struct SealerServer {
    config: SeparationConfig,
    client_listener: UnixListener,
    admin_listener: UnixListener,
    state: SealerState,
}

impl SealerServer {
    /// Prepare the `0700` state directory and bind both the client (`0660`) and admin (`0600`)
    /// Unix sockets.
    pub fn bind(config: SeparationConfig) -> Result<Self, SealerRefusal> {
        if config.client_socket_path == config.admin_socket_path {
            return Err(SealerRefusal::separation_absent(
                "client_socket_path and admin_socket_path must be distinct",
            ));
        }
        reject_symlink_or_parent_traversal(&config.state_dir, "state_dir")?;
        reject_symlink_or_parent_traversal(&config.client_socket_path, "client_socket")?;
        reject_symlink_or_parent_traversal(&config.admin_socket_path, "admin_socket")?;

        fs::create_dir_all(&config.state_dir).map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed creating sealer state_dir {}: {err}",
                config.state_dir.display()
            ))
        })?;
        let state_meta = fs::symlink_metadata(&config.state_dir).map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed inspecting sealer state_dir {}: {err}",
                config.state_dir.display()
            ))
        })?;
        if state_meta.file_type().is_symlink() || !state_meta.is_dir() {
            return Err(SealerRefusal::separation_absent(format!(
                "state_dir {} must be an ordinary directory (no symlinks)",
                config.state_dir.display()
            )));
        }
        fs::set_permissions(&config.state_dir, Permissions::from_mode(STATE_DIR_MODE)).map_err(
            |err| {
                SealerRefusal::separation_absent(format!(
                    "failed setting 0700 on state_dir {}: {err}",
                    config.state_dir.display()
                ))
            },
        )?;

        if let Some(parent) = config.client_socket_path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                SealerRefusal::separation_absent(format!(
                    "failed creating client socket parent dir: {err}"
                ))
            })?;
        }
        if let Some(parent) = config.admin_socket_path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                SealerRefusal::separation_absent(format!(
                    "failed creating admin socket parent dir: {err}"
                ))
            })?;
        }

        let client_listener = UnixListener::bind(&config.client_socket_path).map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed binding client socket {}: {err}",
                config.client_socket_path.display()
            ))
        })?;
        fs::set_permissions(
            &config.client_socket_path,
            Permissions::from_mode(CLIENT_SOCKET_MODE),
        )
        .map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed setting 0660 on client socket {}: {err}",
                config.client_socket_path.display()
            ))
        })?;

        let admin_listener = UnixListener::bind(&config.admin_socket_path).map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed binding admin socket {}: {err}",
                config.admin_socket_path.display()
            ))
        })?;
        fs::set_permissions(
            &config.admin_socket_path,
            Permissions::from_mode(ADMIN_SOCKET_MODE),
        )
        .map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed setting 0600 on admin socket {}: {err}",
                config.admin_socket_path.display()
            ))
        })?;

        client_listener.set_nonblocking(true).map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed setting nonblocking on client listener: {err}"
            ))
        })?;
        admin_listener.set_nonblocking(true).map_err(|err| {
            SealerRefusal::separation_absent(format!(
                "failed setting nonblocking on admin listener: {err}"
            ))
        })?;

        Ok(Self {
            config,
            client_listener,
            admin_listener,
            state: SealerState::new(),
        })
    }

    /// Borrow the active separation configuration.
    #[must_use]
    pub fn config(&self) -> &SeparationConfig {
        &self.config
    }

    /// Serve requests on both sockets synchronously until `stop` becomes `true` or
    /// `max_requests` (if `Some`) connections have been handled.
    pub fn serve_loop(&mut self, stop: &Arc<AtomicBool>, max_requests: Option<usize>) -> usize {
        let mut handled = 0_usize;
        while !stop.load(Ordering::Relaxed) {
            if let Some(limit) = max_requests
                && handled >= limit
            {
                break;
            }
            let mut progressed = false;
            match self.client_listener.accept() {
                Ok((mut stream, _addr)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = self.state.handle_unix_stream_with_gid(
                        SocketKind::Client,
                        self.config.sealer_uid,
                        self.config.expected_client_gid,
                        &mut stream,
                    );
                    handled += 1;
                    progressed = true;
                }
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => {}
            }
            match self.admin_listener.accept() {
                Ok((mut stream, _addr)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = self.state.handle_unix_stream_with_gid(
                        SocketKind::Admin,
                        self.config.sealer_uid,
                        None,
                        &mut stream,
                    );
                    handled += 1;
                    progressed = true;
                }
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => {}
            }
            if !progressed {
                thread::sleep(Duration::from_millis(2));
            }
        }
        handled
    }
}

/// Send one typed [`SealerClientCall`] over a Unix socket and decode the framed [`SealerReply`].
pub fn send_client_call(
    socket_path: &Path,
    call: SealerClientCall,
) -> Result<SealerReply, SealerRefusal> {
    send_wire_message(socket_path, &WireMessage::ClientCall(Box::new(call)))
}

/// Send one typed [`SealerAdminCall`] over a Unix socket and decode the framed [`SealerReply`].
pub fn send_admin_call(
    socket_path: &Path,
    call: SealerAdminCall,
) -> Result<SealerReply, SealerRefusal> {
    send_wire_message(socket_path, &WireMessage::AdminCall(call))
}

/// Send any canonical [`WireMessage`] over a Unix socket (including wrong-socket tests)
/// and decode the framed [`SealerReply`].
pub fn send_wire_message(
    socket_path: &Path,
    msg: &WireMessage,
) -> Result<SealerReply, SealerRefusal> {
    let framed = msg.encode_framed()?;
    send_raw_frame_bytes(socket_path, &framed)
}

/// Send arbitrary raw frame bytes over a Unix socket and decode the server's framed [`SealerReply`].
pub fn send_raw_frame_bytes(
    socket_path: &Path,
    raw_bytes: &[u8],
) -> Result<SealerReply, SealerRefusal> {
    use std::io::Write as _;

    let mut stream = UnixStream::connect(socket_path).map_err(|err| {
        SealerRefusal::separation_absent(format!(
            "connect to sealer socket {} failed: {err}",
            socket_path.display()
        ))
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    // Write the raw bytes (ignore BrokenPipe if the server immediately refused on peer uid).
    let _ = stream.write_all(raw_bytes);
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);

    let reply_frame = read_frame(&mut stream)?;
    match WireMessage::decode(&reply_frame.payload)? {
        WireMessage::Reply(reply) => Ok(*reply),
        _ => Err(SealerRefusal::separation_absent(
            "sealer returned non-reply frame",
        )),
    }
}

/// Convenience helper returning the current process's kernel-verified credentials.
pub fn process_credentials() -> Result<PeerCred, SealerRefusal> {
    current_credentials().map_err(|err| {
        SealerRefusal::separation_absent(format!("failed querying process credentials: {err}"))
    })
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

// ============================================================================
// Unit Tests (`unit:fdcare-sealer::socket` and `fuzz:sealer-frame`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{
        FRAME_MAGIC, MAX_FRAME_LEN, MAX_PAYLOAD_LEN, decode_frame, encode_frame,
        encode_frame_with_header,
    };
    use crate::protocol::{
        CanaryVerdict, CoarseStatus, EXIT_CAPABILITY_UNAVAILABLE, EXIT_REAL_CLOSED,
        EXIT_SEALER_SEPARATION_ABSENT, FIX_REAL_CLOSED, FIX_SEALER_SEPARATION, HumanActRequest,
        REFUSAL_CAPABILITY_UNAVAILABLE, REFUSAL_REAL_CLOSED, REFUSAL_SEALER_SEPARATION_ABSENT,
        ReceiptSummary,
    };

    fn digest(tag: &[u8]) -> Digest32 {
        Digest32::blake3(tag)
    }

    fn assert_refusal_618(refusal: &SealerRefusal) {
        assert_eq!(refusal.code, REFUSAL_SEALER_SEPARATION_ABSENT);
        assert_eq!(refusal.exit_code, EXIT_SEALER_SEPARATION_ABSENT);
        assert_eq!(refusal.fix, FIX_SEALER_SEPARATION);
        assert!(!refusal.reason.is_empty());
    }

    #[test]
    fn frame_round_trip_all_client_admin_and_reply_variants() {
        let ep = EpisodeHandle {
            id: 7,
            opaque_token: digest(b"ep-7"),
        };
        let messages = vec![
            WireMessage::ClientCall(Box::new(SealerClientCall::Estimate {
                policy: digest(b"pol"),
                task: "KA-DC-08".to_string(),
            })),
            WireMessage::ClientCall(Box::new(SealerClientCall::Commit {
                request_id: "REQ-001".to_string(),
                payload_digest: digest(b"req-payload"),
            })),
            WireMessage::ClientCall(Box::new(SealerClientCall::Status {
                request: "REQ-001".to_string(),
            })),
            WireMessage::ClientCall(Box::new(SealerClientCall::Receipt {
                request: "REQ-001".to_string(),
            })),
            WireMessage::ClientCall(Box::new(SealerClientCall::Episode(EpisodeCtl::Open {
                task: "KA-DC-08".to_string(),
                world: "sim-tx-m0".to_string(),
            }))),
            WireMessage::ClientCall(Box::new(SealerClientCall::Episode(EpisodeCtl::Close {
                episode: ep,
            }))),
            WireMessage::ClientCall(Box::new(SealerClientCall::HumanAct(Box::new(
                HumanActRequest {
                    act: "CustodyAcceptance".to_string(),
                    subject_digest: digest(b"subj"),
                    packet_digest: digest(b"pkt"),
                    occurrence: "OCC-01".to_string(),
                    at_micros: 1_767_225_600_000_000,
                },
            )))),
            WireMessage::ClientCall(Box::new(SealerClientCall::CanaryScan {
                session: "SES-01".to_string(),
                text: digest(b"out-blob"),
            })),
            WireMessage::ClientCall(Box::new(SealerClientCall::Health)),
            WireMessage::AdminCall(SealerAdminCall::CampaignOpen {
                campaign_id: "CAMP-01".to_string(),
                spec_digest: digest(b"camp-spec"),
            }),
            WireMessage::AdminCall(SealerAdminCall::CampaignClose {
                campaign_id: "CAMP-01".to_string(),
            }),
            WireMessage::Reply(Box::new(SealerReply::Quote {
                quote_digest: digest(b"quote"),
                next_index: 42,
                expires_at_micros: 1_767_312_000_000_000,
            })),
            WireMessage::Reply(Box::new(SealerReply::Admitted {
                request: "REQ-001".to_string(),
                index: 1,
            })),
            WireMessage::Reply(Box::new(SealerReply::Status(CoarseStatus::Running))),
            WireMessage::Reply(Box::new(SealerReply::Receipt(Box::new(ReceiptSummary {
                request: "REQ-001".to_string(),
                receipt_digest: digest(b"rcpt"),
                admitted: true,
            })))),
            WireMessage::Reply(Box::new(SealerReply::Episode(ep))),
            WireMessage::Reply(Box::new(SealerReply::HumanAct(HumanActOutcome::Pending))),
            WireMessage::Reply(Box::new(SealerReply::HumanAct(
                HumanActOutcome::Performed {
                    at_micros: 1234,
                    act_ref: digest(b"ha-1"),
                },
            ))),
            WireMessage::Reply(Box::new(SealerReply::HumanAct(HumanActOutcome::Returned {
                defects: vec!["DEF-01".to_string(), "DEF-02".to_string()],
            }))),
            WireMessage::Reply(Box::new(SealerReply::HumanAct(HumanActOutcome::Refused {
                code: 340,
                reason: "missing witness".to_string(),
            }))),
            WireMessage::Reply(Box::new(SealerReply::Canary(CanaryVerdict::Clean))),
            WireMessage::Reply(Box::new(SealerReply::Canary(CanaryVerdict::Quarantined {
                code: 348,
            }))),
            WireMessage::Reply(Box::new(SealerReply::Health {
                version: PROTOCOL_VERSION,
            })),
            WireMessage::Reply(Box::new(SealerReply::Admin(digest(b"slate-frozen")))),
            WireMessage::Reply(Box::new(SealerReply::Refused(
                SealerRefusal::separation_absent("test refusal"),
            ))),
        ];

        for msg in &messages {
            let bytes_a = msg.encode_framed().expect("encode A");
            let bytes_b = msg.encode_framed().expect("encode B");
            // Canonical encoding is deterministic byte-for-byte.
            assert_eq!(bytes_a, bytes_b);
            let decoded = WireMessage::decode_framed(&bytes_a).expect("decode framed");
            assert_eq!(&decoded, msg);
        }
    }

    #[test]
    fn frame_size_boundary_1_mib_accepted_and_1_mib_plus_1_refused_618() {
        // Exact 1 MiB body (6-byte header + MAX_PAYLOAD_LEN bytes = 1_048_576 bytes): ACCEPTED.
        let exact_payload = vec![0xA5_u8; MAX_PAYLOAD_LEN];
        let encoded = encode_frame(&exact_payload).expect("exact 1 MiB frame must encode");
        assert_eq!(encoded.len(), 4 + MAX_FRAME_LEN + 4);
        let decoded = decode_frame(&encoded).expect("exact 1 MiB frame must decode");
        assert_eq!(decoded.version, PROTOCOL_VERSION);
        assert_eq!(decoded.payload.len(), MAX_PAYLOAD_LEN);

        // Also verify streaming `read_frame` accepts exact 1 MiB.
        let mut cursor = io::Cursor::new(&encoded);
        let streamed = read_frame(&mut cursor).expect("read_frame exact 1 MiB");
        assert_eq!(streamed.payload.len(), MAX_PAYLOAD_LEN);

        // 1 MiB + 1 byte on encode: REFUSED 618.
        let oversize_payload = vec![0xA5_u8; MAX_PAYLOAD_LEN + 1];
        let enc_err = encode_frame(&oversize_payload).unwrap_err();
        assert_refusal_618(&enc_err);

        // 1 MiB + 1 byte declared in length header on decode AND read_frame (without allocating 1 MiB!):
        let oversize_len = u32::try_from(MAX_FRAME_LEN + 1).expect("fits u32");
        let mut bad_hdr = Vec::from(oversize_len.to_le_bytes());
        bad_hdr.extend_from_slice(b"FDCR\x01\x00");
        assert_refusal_618(&decode_frame(&bad_hdr).unwrap_err());
        let mut cur = io::Cursor::new(&bad_hdr);
        assert_refusal_618(&read_frame(&mut cur).unwrap_err());

        // Hostile u32::MAX length header must refuse 618 immediately with zero huge allocation.
        let hostile = u32::MAX.to_le_bytes();
        assert_refusal_618(&decode_frame(&hostile).unwrap_err());
        let mut hostile_cur = io::Cursor::new(&hostile);
        assert_refusal_618(&read_frame(&mut hostile_cur).unwrap_err());
    }

    #[test]
    fn frame_truncated_crc_flip_bad_magic_and_versions_0_and_2_refused_618() {
        let valid = WireMessage::ClientCall(Box::new(SealerClientCall::Health))
            .encode_framed()
            .expect("encode health");

        // Truncated at every prefix length.
        for cut in 0..valid.len() {
            let err = decode_frame(&valid[..cut]).unwrap_err();
            assert_refusal_618(&err);
            let mut cur = io::Cursor::new(&valid[..cut]);
            assert_refusal_618(&read_frame(&mut cur).unwrap_err());
        }

        // Trailing extra byte refused 618.
        let mut with_trailer = valid.clone();
        with_trailer.push(0x00);
        assert_refusal_618(&decode_frame(&with_trailer).unwrap_err());

        // Single-bit CRC flip in body AND in trailer refused 618.
        for flip_idx in [4_usize, 5, 6, valid.len() - 1] {
            let mut flipped = valid.clone();
            flipped[flip_idx] ^= 0x01;
            assert_refusal_618(&decode_frame(&flipped).unwrap_err());
        }

        // Bad magic with valid CRC refused 618.
        let payload = WireMessage::ClientCall(Box::new(SealerClientCall::Health))
            .encode()
            .unwrap();
        let bad_magic = encode_frame_with_header(*b"XXXX", PROTOCOL_VERSION, &payload).unwrap();
        assert_refusal_618(&decode_frame(&bad_magic).unwrap_err());

        // Protocol version 0 and version 2 with valid magic and valid CRC refused 618.
        for bad_ver in [0_u16, 2, 99, u16::MAX] {
            let bad_v_frame = encode_frame_with_header(FRAME_MAGIC, bad_ver, &payload).unwrap();
            assert_refusal_618(&decode_frame(&bad_v_frame).unwrap_err());
        }
    }

    #[test]
    fn wrong_socket_calls_both_directions_refused_618() {
        let mut state = SealerState::new();
        let sealer_uid = 2000;
        let agent_peer = PeerCred {
            uid: 1000,
            gid: 1000,
            pid: Some(42),
        };
        let sealer_peer = PeerCred {
            uid: sealer_uid,
            gid: sealer_uid,
            pid: Some(99),
        };

        // Every SealerAdminCall sent on Client socket -> 618.
        let admin_calls = [
            SealerAdminCall::CampaignOpen {
                campaign_id: "C-1".to_string(),
                spec_digest: digest(b"spec"),
            },
            SealerAdminCall::CampaignClose {
                campaign_id: "C-1".to_string(),
            },
        ];
        for call in admin_calls {
            let frame = WireMessage::AdminCall(call).encode_framed().unwrap();
            let reply = state.handle_framed_request(
                SocketKind::Client,
                sealer_uid,
                agent_peer,
                &frame,
            );
            match reply {
                SealerReply::Refused(r) => assert_refusal_618(&r),
                other => panic!("admin call on client socket must refuse 618, got {other:?}"),
            }
        }

        // Every SealerClientCall sent on Admin socket -> 618.
        let client_calls = vec![
            SealerClientCall::Estimate {
                policy: digest(b"p"),
                task: "T1".to_string(),
            },
            SealerClientCall::Commit {
                request_id: "R1".to_string(),
                payload_digest: digest(b"d"),
            },
            SealerClientCall::Status {
                request: "R1".to_string(),
            },
            SealerClientCall::Receipt {
                request: "R1".to_string(),
            },
            SealerClientCall::Episode(EpisodeCtl::Open {
                task: "T1".to_string(),
                world: "W1".to_string(),
            }),
            SealerClientCall::Episode(EpisodeCtl::Close {
                episode: EpisodeHandle {
                    id: 1,
                    opaque_token: digest(b"e"),
                },
            }),
            SealerClientCall::HumanAct(Box::new(HumanActRequest {
                act: "ReleaseToRetort".to_string(),
                subject_digest: digest(b"s"),
                packet_digest: digest(b"p"),
                occurrence: "O1".to_string(),
                at_micros: 0,
            })),
            SealerClientCall::CanaryScan {
                session: "S1".to_string(),
                text: digest(b"t"),
            },
            SealerClientCall::Health,
        ];
        for call in client_calls {
            let frame = WireMessage::ClientCall(Box::new(call))
                .encode_framed()
                .unwrap();
            let reply = state.handle_framed_request(
                SocketKind::Admin,
                sealer_uid,
                sealer_peer,
                &frame,
            );
            match reply {
                SealerReply::Refused(r) => assert_refusal_618(&r),
                other => panic!("client call on admin socket must refuse 618, got {other:?}"),
            }
        }
    }

    #[test]
    fn sealer_uid_on_client_socket_and_non_sealer_on_admin_socket_refused_618() {
        let mut state = SealerState::new();
        let sealer_uid = 2000;
        let sealer_peer = PeerCred {
            uid: sealer_uid,
            gid: sealer_uid,
            pid: Some(10),
        };
        let agent_peer = PeerCred {
            uid: 1000,
            gid: 1000,
            pid: Some(11),
        };

        // Sealer uid connecting to client socket -> 618 even for Health.
        let health_frame = WireMessage::ClientCall(Box::new(SealerClientCall::Health))
            .encode_framed()
            .unwrap();
        match state.handle_framed_request(
            SocketKind::Client,
            sealer_uid,
            sealer_peer,
            &health_frame,
        ) {
            SealerReply::Refused(r) => assert_refusal_618(&r),
            other => panic!("sealer uid on client socket must refuse 618, got {other:?}"),
        }

        // Non-sealer uid connecting to admin socket -> 618.
        let admin_frame = WireMessage::AdminCall(SealerAdminCall::CampaignClose {
            campaign_id: "C-1".to_string(),
        })
        .encode_framed()
        .unwrap();
        match state.handle_framed_request(
            SocketKind::Admin,
            sealer_uid,
            agent_peer,
            &admin_frame,
        ) {
            SealerReply::Refused(r) => assert_refusal_618(&r),
            other => panic!("agent uid on admin socket must refuse 618, got {other:?}"),
        }
    }

    /// The Real forms the CLI (`fdcare-cli` `is_real_world`) and the decedent generator refuse, with case and
    /// whitespace variants.
    const REAL_FORMS: [&str; 15] = [
        "real",
        "REAL",
        "real:W-night",
        "Real:W-night",
        " real:W-night ",
        "\treal:W-night\n",
        "\u{a0}REAL:W-night",
        "real-prod-001",
        "real_01",
        "prod",
        "PROD:W-01",
        "prod-01",
        "prod_01",
        "us-production-01",
        "Real",
    ];

    fn open(task: &str, world: &str) -> WireMessage {
        WireMessage::ClientCall(Box::new(SealerClientCall::Episode(EpisodeCtl::Open {
            task: task.to_string(),
            world: world.to_string(),
        })))
    }

    fn assert_real_closed(reply: &SealerReply, world: &str) {
        match reply {
            SealerReply::Refused(r) => {
                assert_eq!(
                    (r.code, r.exit_code, r.fix.as_str()),
                    (REFUSAL_REAL_CLOSED, EXIT_REAL_CLOSED, FIX_REAL_CLOSED),
                    "{world:?}"
                );
                assert_eq!(
                    r.reason,
                    SealerRefusal::real_closed().reason,
                    "the selector is not echoed"
                );
            }
            other => panic!("{world:?} must refuse 325, got {other:?}"),
        }
    }

    #[test]
    fn a_real_world_open_refuses_325_before_the_sealer_allocates_an_episode() {
        let sealer_uid = 2000;
        let agent = PeerCred {
            uid: 1000,
            gid: 1000,
            pid: Some(50),
        };
        let mut state = SealerState::new();
        for world in REAL_FORMS {
            let reply = state.dispatch_authenticated(SocketKind::Client, open("KA-DC-08", world));
            assert_real_closed(&reply, world);
            let frame = open("KA-DC-08", world).encode_framed().unwrap();
            let reply = state.handle_framed_request(SocketKind::Client, sealer_uid, agent, &frame);
            assert_real_closed(&reply, world);
            assert_eq!(
                (state.next_episode_id, state.open_episode_count()),
                (1, 0),
                "{world:?}"
            );
        }

        // Sim selectors, including ones that only contain the letters of a Real prefix, still open.
        for (n, world) in [
            "sim:W-night",
            "sim-tx-m0",
            "W1",
            "sim:real-estate",
            "reality-check",
        ]
        .into_iter()
        .enumerate()
        {
            match state.dispatch_authenticated(SocketKind::Client, open("KA-DC-08", world)) {
                SealerReply::Episode(handle) => assert_eq!(handle.id, n as u64 + 1, "{world:?}"),
                other => panic!("{world:?} is a Sim selector and must open, got {other:?}"),
            }
        }
        assert_eq!(state.open_episode_count(), 5);

        // Socket, peer and frame checks still come first and still answer 618.
        let before = (state.next_episode_id, state.open_episodes.clone());
        let on_admin =
            state.dispatch_authenticated(SocketKind::Admin, open("KA-DC-08", "real:W-night"));
        let frame = open("KA-DC-08", "real:W-night").encode_framed().unwrap();
        let as_sealer = PeerCred {
            uid: sealer_uid,
            ..agent
        };
        let same_uid =
            state.handle_framed_request(SocketKind::Client, sealer_uid, as_sealer, &frame);
        let truncated = state.handle_framed_request(
            SocketKind::Client,
            sealer_uid,
            agent,
            &frame[..frame.len() - 1],
        );
        let mut flipped = frame.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 0x01;
        let bad_crc = state.handle_framed_request(SocketKind::Client, sealer_uid, agent, &flipped);
        for (name, reply) in [
            ("admin socket", on_admin),
            ("sealer uid as client", same_uid),
            ("truncated frame", truncated),
            ("bad crc", bad_crc),
        ] {
            match reply {
                SealerReply::Refused(r) => assert_refusal_618(&r),
                other => panic!("{name}: expected 618, got {other:?}"),
            }
        }
        assert_eq!((state.next_episode_id, state.open_episodes.clone()), before);
    }

    #[test]
    fn refused_real_opens_leave_the_handle_sequence_and_open_set_unchanged() {
        let mut plain = SealerState::new();
        let mut interleaved = SealerState::new();
        let mut handles = Vec::new();
        for (n, world) in ["sim:W-night", "sim-tx-m0"].into_iter().enumerate() {
            for real in REAL_FORMS.iter().skip(n * 7).take(7) {
                let reply =
                    interleaved.dispatch_authenticated(SocketKind::Client, open("T1", real));
                assert_real_closed(&reply, real);
            }
            let a = plain.dispatch_authenticated(SocketKind::Client, open("T1", world));
            let b = interleaved.dispatch_authenticated(SocketKind::Client, open("T1", world));
            assert_eq!(a, b, "{world}: the same handle, id and opaque token");
            match b {
                SealerReply::Episode(handle) => handles.push(handle),
                other => panic!("{world} must open, got {other:?}"),
            }
        }
        assert_eq!(plain.next_episode_id, interleaved.next_episode_id);
        assert_eq!(plain.open_episodes, interleaved.open_episodes);

        // Close the first valid handle once; a second close and an unknown handle refuse 618.
        let close = |episode| {
            WireMessage::ClientCall(Box::new(SealerClientCall::Episode(EpisodeCtl::Close {
                episode,
            })))
        };
        assert_eq!(
            interleaved.dispatch_authenticated(SocketKind::Client, close(handles[0])),
            SealerReply::Episode(handles[0])
        );
        let unknown = EpisodeHandle {
            id: 999,
            opaque_token: digest(b"never issued"),
        };
        for episode in [handles[0], unknown] {
            match interleaved.dispatch_authenticated(SocketKind::Client, close(episode)) {
                SealerReply::Refused(r) => assert_refusal_618(&r),
                other => panic!(
                    "closing {} again must refuse 618, got {other:?}",
                    episode.id
                ),
            }
        }
        assert_eq!(
            interleaved
                .open_episodes
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            [handles[1]]
        );

        // Health, a post-M0 capability and HumanAct keep their M0 answers.
        let call = |c: SealerClientCall| WireMessage::ClientCall(Box::new(c));
        assert_eq!(
            interleaved.dispatch_authenticated(SocketKind::Client, call(SealerClientCall::Health)),
            SealerReply::Health {
                version: PROTOCOL_VERSION
            }
        );
        let estimate = SealerClientCall::Estimate {
            policy: digest(b"pol"),
            task: "T1".to_string(),
        };
        match interleaved.dispatch_authenticated(SocketKind::Client, call(estimate)) {
            SealerReply::Refused(r) => assert_eq!(
                (r.code, r.exit_code),
                (REFUSAL_CAPABILITY_UNAVAILABLE, EXIT_CAPABILITY_UNAVAILABLE)
            ),
            other => panic!("Estimate is post-M0 and must refuse 524, got {other:?}"),
        }
        let act = SealerClientCall::HumanAct(Box::new(HumanActRequest {
            act: "CustodyAcceptance".to_string(),
            subject_digest: digest(b"s"),
            packet_digest: digest(b"p"),
            occurrence: "OCC-1".to_string(),
            at_micros: 100,
        }));
        assert_eq!(
            interleaved.dispatch_authenticated(SocketKind::Client, call(act)),
            SealerReply::HumanAct(HumanActOutcome::Pending)
        );
    }

    #[test]
    fn m0_skeleton_health_episode_human_act_and_capability_unavailable() {
        let mut state = SealerState::new();
        let sealer_uid = 2000;
        let agent_peer = PeerCred {
            uid: 1000,
            gid: 1000,
            pid: Some(50),
        };
        let sealer_peer = PeerCred {
            uid: sealer_uid,
            gid: sealer_uid,
            pid: Some(51),
        };

        // Health returns version 1.
        let health_frame = WireMessage::ClientCall(Box::new(SealerClientCall::Health))
            .encode_framed()
            .unwrap();
        assert_eq!(
            state.handle_framed_request(SocketKind::Client, sealer_uid, agent_peer, &health_frame),
            SealerReply::Health { version: 1 }
        );

        // Episode Open returns opaque handle; Close succeeds once and refuses 618 on double-close.
        let open_frame = WireMessage::ClientCall(Box::new(SealerClientCall::Episode(
            EpisodeCtl::Open {
                task: "KA-DC-08".to_string(),
                world: "sim-tx".to_string(),
            },
        )))
        .encode_framed()
        .unwrap();
        let handle = match state.handle_framed_request(
            SocketKind::Client,
            sealer_uid,
            agent_peer,
            &open_frame,
        ) {
            SealerReply::Episode(h) => h,
            other => panic!("expected Episode handle, got {other:?}"),
        };
        assert_eq!(state.open_episode_count(), 1);
        // Opaque token must never expose internal salt.
        assert_ne!(handle.opaque_token.as_bytes(), &state.opaque_token_salt);

        let close_frame = WireMessage::ClientCall(Box::new(SealerClientCall::Episode(
            EpisodeCtl::Close { episode: handle },
        )))
        .encode_framed()
        .unwrap();
        assert_eq!(
            state.handle_framed_request(SocketKind::Client, sealer_uid, agent_peer, &close_frame),
            SealerReply::Episode(handle)
        );
        assert_eq!(state.open_episode_count(), 0);
        match state.handle_framed_request(SocketKind::Client, sealer_uid, agent_peer, &close_frame)
        {
            SealerReply::Refused(r) => assert_refusal_618(&r),
            other => panic!("double close must refuse 618, got {other:?}"),
        }

        // HumanAct returns Pending at M0.
        let ha_frame = WireMessage::ClientCall(Box::new(SealerClientCall::HumanAct(Box::new(
            HumanActRequest {
                act: "CustodyAcceptance".to_string(),
                subject_digest: digest(b"s"),
                packet_digest: digest(b"p"),
                occurrence: "OCC-1".to_string(),
                at_micros: 100,
            },
        ))))
        .encode_framed()
        .unwrap();
        assert_eq!(
            state.handle_framed_request(SocketKind::Client, sealer_uid, agent_peer, &ha_frame),
            SealerReply::HumanAct(HumanActOutcome::Pending)
        );

        // Authorized M0-unimplemented client & admin calls return typed capability_unavailable (524).
        let est_frame = WireMessage::ClientCall(Box::new(SealerClientCall::Estimate {
            policy: digest(b"pol"),
            task: "T1".to_string(),
        }))
        .encode_framed()
        .unwrap();
        match state.handle_framed_request(SocketKind::Client, sealer_uid, agent_peer, &est_frame) {
            SealerReply::Refused(r) => {
                assert_eq!(r.code, REFUSAL_CAPABILITY_UNAVAILABLE);
                assert_eq!(r.exit_code, EXIT_CAPABILITY_UNAVAILABLE);
            }
            other => panic!("expected typed capability unavailable, got {other:?}"),
        }

        let camp_frame = WireMessage::AdminCall(SealerAdminCall::CampaignOpen {
            campaign_id: "C1".to_string(),
            spec_digest: digest(b"spec"),
        })
        .encode_framed()
        .unwrap();
        match state.handle_framed_request(SocketKind::Admin, sealer_uid, sealer_peer, &camp_frame) {
            SealerReply::Refused(r) => {
                assert_eq!(r.code, REFUSAL_CAPABILITY_UNAVAILABLE);
                assert_eq!(r.exit_code, EXIT_CAPABILITY_UNAVAILABLE);
            }
            other => panic!("expected typed capability unavailable, got {other:?}"),
        }
    }

    #[test]
    fn reply_types_statically_contain_no_seed_truth_persona_or_canary_fields() {
        // Exhaustive compile-time destructuring of EVERY field of SealerReply and its nested
        // structs. Adding any seed, truth, sealed-H, persona, or canary-answer field fails to
        // compile right here!
        let audit_reply = |reply: SealerReply| -> &'static str {
            match reply {
                SealerReply::Quote {
                    quote_digest: _,
                    next_index: _,
                    expires_at_micros: _,
                } => "Quote(quote_digest,next_index,expires_at_micros)",
                SealerReply::Admitted {
                    request: _,
                    index: _,
                } => "Admitted(request,index)",
                SealerReply::Status(st) => match st {
                    CoarseStatus::Queued
                    | CoarseStatus::Running
                    | CoarseStatus::Completed
                    | CoarseStatus::Failed => "Status(CoarseStatus)",
                },
                SealerReply::Receipt(r) => {
                    let ReceiptSummary {
                        request: _,
                        receipt_digest: _,
                        admitted: _,
                    } = *r;
                    "Receipt(request,receipt_digest,admitted)"
                }
                SealerReply::Episode(EpisodeHandle {
                    id: _,
                    opaque_token: _,
                }) => "Episode(id,opaque_token)",
                SealerReply::HumanAct(outcome) => match outcome {
                    HumanActOutcome::Performed {
                        at_micros: _,
                        act_ref: _,
                    } => "HumanAct::Performed(at_micros,act_ref)",
                    HumanActOutcome::Returned { defects: _ } => "HumanAct::Returned(defects)",
                    HumanActOutcome::Refused { code: _, reason: _ } => {
                        "HumanAct::Refused(code,reason)"
                    }
                    HumanActOutcome::Pending => "HumanAct::Pending",
                },
                SealerReply::Canary(v) => match v {
                    CanaryVerdict::Clean => "Canary::Clean",
                    CanaryVerdict::Quarantined { code: _ } => "Canary::Quarantined(code)",
                },
                SealerReply::Health { version: _ } => "Health(version)",
                SealerReply::Admin(_digest) => "Admin(digest)",
                SealerReply::Refused(SealerRefusal {
                    code: _,
                    exit_code: _,
                    fix: _,
                    reason: _,
                }) => "Refused(code,exit_code,fix,reason)",
            }
        };

        let audited = [
            audit_reply(SealerReply::Health { version: 1 }),
            audit_reply(SealerReply::Canary(CanaryVerdict::Quarantined { code: 348 })),
            audit_reply(SealerReply::Episode(EpisodeHandle {
                id: 1,
                opaque_token: digest(b"ok"),
            })),
        ];
        for desc in audited {
            let lower = desc.to_ascii_lowercase();
            for forbidden in ["seed", "truth", "persona", "sealed_h", "canary_answer"] {
                assert!(!lower.contains(forbidden));
            }
        }
    }

    #[test]
    fn fuzz_sealer_frame_decoder_no_panic_bounded_allocation() {
        // Deterministic SplitMix64 corpus covering arbitrary bytes, crafted headers with valid
        // CRCs and hostile inner lengths (u32::MAX strings, u16::MAX lists), and mutated frames.
        let mut state: u64 = 0xBD10_5EA1_E120_0001;
        let mut next_u64 = || -> u64 {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };

        // 1. 2,500 purely random byte buffers (0..256 bytes) -> must never panic; all invalid -> 618.
        for _ in 0..2_500 {
            let len = (next_u64() % 257) as usize;
            let mut buf = Vec::with_capacity(len);
            for _ in 0..len {
                buf.push((next_u64() & 0xFF) as u8);
            }
            if let Err(r) = WireMessage::decode_framed(&buf) {
                assert_refusal_618(&r);
            }
            let mut cur = io::Cursor::new(&buf);
            if let Err(r) = read_frame(&mut cur) {
                assert_refusal_618(&r);
            }
        }

        // 2. 2,500 valid-CRC v1 frames with hostile/random canonical payloads (including huge
        //    string lengths & huge defect counts) -> zero panic, zero OOM!
        for i in 0..2_500 {
            let len = (next_u64() % 128) as usize;
            let mut payload = Vec::with_capacity(len + 8);
            if i % 5 == 0 {
                // Hostile string length u32::MAX inside Status request.
                payload.extend_from_slice(&[0x01, 0x03, 0xFF, 0xFF, 0xFF, 0xFF]);
            } else if i % 5 == 1 {
                // Hostile defect list count 256 with zero bytes remaining.
                payload.extend_from_slice(&[0x03, 0x06, 0x02, 0x00, 0x01]);
            } else {
                for _ in 0..len {
                    payload.push((next_u64() & 0xFF) as u8);
                }
            }
            let framed = encode_frame(&payload).expect("encode fuzz frame");
            if let Err(r) = WireMessage::decode_framed(&framed) {
                assert_refusal_618(&r);
            }
        }
    }

    #[test]
    fn g_seal_enforces_client_gid_socket_type_and_symlink_defenses() {
        let sealer_uid = 2000;
        let agent_peer = PeerCred {
            uid: 1000,
            gid: 4200,
            pid: Some(77),
        };
        assert!(
            verify_peer_for_socket_with_gid(SocketKind::Client, sealer_uid, Some(4200), agent_peer)
                .is_ok()
        );
        let bad_gid = verify_peer_for_socket_with_gid(
            SocketKind::Client,
            sealer_uid,
            Some(9999),
            agent_peer,
        )
        .expect_err("wrong client gid must refuse 618");
        assert_refusal_618(&bad_gid);

        let same_uid_good_gid = PeerCred {
            uid: sealer_uid,
            gid: 4200,
            pid: Some(78),
        };
        let bad_uid = verify_peer_for_socket_with_gid(
            SocketKind::Client,
            sealer_uid,
            Some(4200),
            same_uid_good_gid,
        )
        .expect_err("sealer uid must still refuse 618 even when gid matches");
        assert_refusal_618(&bad_uid);

        struct CleanDir(PathBuf);
        impl Drop for CleanDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        // A long TMPDIR (a build worker's per-project one) would push the socket paths past `sun_path`.
        let name = format!("fd-seal-hard-{}", std::process::id());
        let tmp = std::env::temp_dir();
        let root = if tmp.as_os_str().len() + name.len() + "/lc.sock/".len() < 100 {
            tmp
        } else {
            std::path::PathBuf::from("/tmp")
        };
        let dir = CleanDir(root.join(name));
        let _ = fs::remove_dir_all(&dir.0);
        fs::create_dir_all(&dir.0).expect("mkdir");

        // Regular files with 0660 / 0600 modes must NEVER pass inspect_doctor_report as sockets.
        let state = dir.0.join("state");
        fs::create_dir_all(&state).expect("mkdir state");
        fs::set_permissions(&state, Permissions::from_mode(STATE_DIR_MODE)).expect("chmod state");
        let fake_client = dir.0.join("fake-client.sock");
        let fake_admin = dir.0.join("fake-admin.sock");
        fs::write(&fake_client, b"").expect("write fake client");
        fs::write(&fake_admin, b"").expect("write fake admin");
        fs::set_permissions(&fake_client, Permissions::from_mode(CLIENT_SOCKET_MODE))
            .expect("chmod fake client");
        fs::set_permissions(&fake_admin, Permissions::from_mode(ADMIN_SOCKET_MODE))
            .expect("chmod fake admin");
        let cur = process_credentials().expect("cur creds");
        let fake_cfg = SeparationConfig {
            sealer_uid: cur.uid,
            expected_client_gid: Some(cur.gid),
            client_socket_path: fake_client.clone(),
            admin_socket_path: fake_admin.clone(),
            state_dir: state.clone(),
        };
        let observer = PeerCred {
            uid: cur.uid.wrapping_add(1),
            gid: cur.gid,
            pid: Some(99),
        };
        let rep = inspect_doctor_report(&fake_cfg, observer);
        assert!(!rep.separation_ok, "{:?}", rep.findings);
        assert!(
            rep.findings
                .iter()
                .any(|f| f.contains("client socket path is not a Unix domain socket")),
            "{:?}",
            rep.findings
        );
        assert!(
            rep.findings
                .iter()
                .any(|f| f.contains("admin socket path is not a Unix domain socket")),
            "{:?}",
            rep.findings
        );

        // Symlinked state_dir must be refused by both SealerServer::bind and inspect_doctor_report.
        let link_state = dir.0.join("state-link");
        std::os::unix::fs::symlink(&state, &link_state).expect("symlink state");
        let sym_cfg = SeparationConfig {
            sealer_uid: cur.uid,
            expected_client_gid: None,
            client_socket_path: dir.0.join("sc.sock"),
            admin_socket_path: dir.0.join("sa.sock"),
            state_dir: link_state.clone(),
        };
        let bind_sym_err = SealerServer::bind(sym_cfg.clone())
            .err()
            .expect("symlinked state_dir must refuse bind");
        assert_refusal_618(&bind_sym_err);
        let sym_rep = inspect_doctor_report(&sym_cfg, observer);
        assert!(
            sym_rep
                .findings
                .iter()
                .any(|f| f.contains("state_dir path must not be a symlink")),
            "{:?}",
            sym_rep.findings
        );

        // Identical client & admin socket paths must be refused by SealerServer::bind.
        let same_sock_err = SealerServer::bind(SeparationConfig {
            sealer_uid: cur.uid,
            expected_client_gid: None,
            client_socket_path: dir.0.join("dup.sock"),
            admin_socket_path: dir.0.join("dup.sock"),
            state_dir: dir.0.join("s2"),
        })
        .err()
        .expect("identical client/admin sockets must refuse bind");
        assert_refusal_618(&same_sock_err);

        // Live server enforces expected_client_gid over real Unix socket connection.
        let live_cfg = SeparationConfig {
            sealer_uid: cur.uid.wrapping_add(1),
            expected_client_gid: Some(cur.gid.wrapping_add(1)),
            client_socket_path: dir.0.join("lc.sock"),
            admin_socket_path: dir.0.join("la.sock"),
            state_dir: dir.0.join("ls"),
        };
        let mut srv = SealerServer::bind(live_cfg.clone()).expect("bind live gid server");
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = Arc::clone(&stop);
        let handle = thread::spawn(move || srv.serve_loop(&stop_bg, Some(1)));
        let reply = send_client_call(&live_cfg.client_socket_path, SealerClientCall::Health)
            .expect("recv refusal reply");
        stop.store(true, Ordering::Relaxed);
        let _ = handle.join();
        match reply {
            SealerReply::Refused(r) => {
                assert_refusal_618(&r);
                assert!(r.reason.contains("gid"), "{}", r.reason);
            }
            other => panic!("expected 618 gid refusal, got {other:?}"),
        }
    }
}
