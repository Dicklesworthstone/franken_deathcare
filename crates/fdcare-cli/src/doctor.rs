//! `fdcare doctor [--component C]`: the twelve §28.5 components (BD-056).
//!
//! Every component is observed by a [`ComponentProbe`]. A probe reports `healthy` only for a
//! check it performed in this process; an absent, unconfigured, not-admitted or unwired component
//! reports `degraded` or `unhealthy` with the owning registry row, bead or milestone, and the
//! §28.10 fallback in force. Any non-healthy component makes the read exit 4 (ADR-SURF-06).
//! `--component anchor` keeps BD-032's threat-T9 refusal contract (handled in `main`).

use super::*;
use fdcare_ledger::ledger::{CellId, NoopTraceSink};
use fdcare_ledger::tape::{Section10Lane, StalenessMonitor, TapeRegistry};
use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::fs::FileTypeExt as _;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// The §28.5 doctor components, in report order.
pub(super) const COMPONENTS: [&str; 12] = [
    "sealer",
    "separation",
    "authd",
    "fa_bridge",
    "mcp_sidecar",
    "mirrors",
    "pins",
    "registries",
    "law_pack",
    "edrs",
    "clock_anchor",
    "substrate",
];

/// The workspace lock the main closure was built from: the resolved stack this binary embeds.
const BUILT_CARGO_LOCK: &str = include_str!("../../../Cargo.lock");
/// The toolchain file the main closure was built with (row `FD-RUST-00`).
const BUILT_TOOLCHAIN: &str = include_str!("../../../rust-toolchain.toml");

/// Component health, ordered by severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Health {
    Healthy,
    Degraded,
    Unhealthy,
}

impl Health {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Unhealthy => "unhealthy",
        }
    }
}

/// One component's observed state.
#[derive(Clone, Debug)]
pub(super) struct ComponentReport {
    pub(super) component: &'static str,
    pub(super) health: Health,
    /// Short machine state, e.g. `separated`, `absent`, `not_admitted`.
    pub(super) state: String,
    pub(super) detail: String,
    /// Owning registry row, bead or milestone for an absent or unwired component.
    pub(super) owner: Option<String>,
    /// §28.10 fallback in force while the component is not healthy.
    pub(super) fallback: Option<String>,
    /// Refusal code an agent meets because of this state.
    pub(super) refusal_hint: Option<u16>,
    /// What an operator or agent does next.
    pub(super) action: Option<String>,
    /// A read-only `fdcare` command for that next step.
    pub(super) command: Option<CommandTemplate>,
    /// Extra fields shown by `--component C`.
    pub(super) facts: Vec<(&'static str, JsonValue)>,
}

impl ComponentReport {
    fn new(
        component: &'static str,
        health: Health,
        state: &str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            component,
            health,
            state: state.to_owned(),
            detail: detail.into(),
            owner: None,
            fallback: None,
            refusal_hint: None,
            action: None,
            command: None,
            facts: Vec::new(),
        }
    }

    fn owner(mut self, owner: impl Into<String>) -> Self {
        self.owner = Some(owner.into());
        self
    }

    fn fallback(mut self, fallback: &str) -> Self {
        self.fallback = Some(fallback.to_owned());
        self
    }

    fn hint(mut self, code: u16) -> Self {
        self.refusal_hint = Some(code);
        self
    }

    fn action(mut self, action: impl Into<String>, command: Option<CommandTemplate>) -> Self {
        self.action = Some(action.into());
        self.command = command;
        self
    }

    fn fact(mut self, key: &'static str, value: JsonValue) -> Self {
        self.facts.push((key, value));
        self
    }

    /// The summary object listed for every component.
    pub(super) fn summary(&self) -> JsonObject {
        let mut o = JsonObject::new();
        o.insert("component", JsonValue::Str(self.component.to_owned()));
        o.insert("status", JsonValue::Str(self.health.as_str().to_owned()));
        o.insert("state", JsonValue::Str(self.state.clone()));
        o.insert("detail", JsonValue::Str(self.detail.clone()));
        let opt = |v: &Option<String>| v.clone().map_or(JsonValue::Null, JsonValue::Str);
        o.insert("owner", opt(&self.owner));
        o.insert("fallback", opt(&self.fallback));
        o.insert(
            "refusal_hint",
            self.refusal_hint.map_or(JsonValue::Null, |c| {
                JsonValue::Str(format!("FDCARE-REF-{c:03}"))
            }),
        );
        o.insert("action", opt(&self.action));
        o.insert(
            "command",
            self.command
                .as_ref()
                .map_or(JsonValue::Null, |c| JsonValue::Str(c.render_display())),
        );
        o
    }

    /// The summary plus every fact (`--component C`).
    pub(super) fn full(&self) -> JsonObject {
        let mut o = self.summary();
        let mut facts = JsonObject::new();
        for (k, v) in &self.facts {
            facts.insert(*k, v.clone());
        }
        o.insert("facts", JsonValue::Object(facts));
        o
    }
}

/// What a probe may read: the loaded registries, the context-only environment and the parsed
/// invocation (bound world, `--remote`). Probes never write.
pub(super) struct ProbeContext<'a> {
    pub(super) regs: &'a CliRegistries,
    pub(super) env: &'a CliEnv,
    pub(super) parsed: &'a ParsedArgs,
}

/// One §28.5 component observer.
pub(super) trait ComponentProbe {
    /// The component name (one of [`COMPONENTS`]).
    fn component(&self) -> &'static str;
    /// Observe the component now.
    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport;
}

/// The probes this binary carries, in [`COMPONENTS`] order. The live law-pack probe checks
/// verification, exact known answers and persisted coverage. The detailed law-pack component
/// composes those facts with the existing source/history diagnostic.
pub(super) fn default_probes() -> Vec<Box<dyn ComponentProbe>> {
    vec![
        Box::new(SealerProbe),
        Box::new(SeparationProbe),
        Box::new(AdmissionProbe::AUTHD),
        Box::new(AdmissionProbe::FA_BRIDGE),
        Box::new(AdmissionProbe::MCP_SIDECAR),
        Box::new(MirrorsProbe),
        Box::new(PinsProbe),
        Box::new(RegistriesProbe),
        Box::new(LawPackProbe),
        Box::new(EdrsProbe),
        Box::new(ClockAnchorProbe),
        Box::new(SubstrateProbe),
    ]
}

/// Run the named probes (all of them when `only` is `None`) in [`COMPONENTS`] order.
pub(super) fn run_probes(
    probes: &[Box<dyn ComponentProbe>],
    ctx: &ProbeContext<'_>,
    only: Option<&[&str]>,
) -> Vec<ComponentReport> {
    probes
        .iter()
        .filter(|p| only.is_none_or(|names| names.contains(&p.component())))
        .map(|p| p.probe(ctx))
        .collect()
}

// ============================================================================
// sealer: FMT-SEALER-1 Health over the client socket (G-SEAL peer-uid check)
// ============================================================================

const SEALER_FALLBACK: &str =
    "discovery only; a sealer-backed confirmation refuses 618 (section 28.10, exit 7)";

/// Probe the sealer's client socket named by `FDCARE_SEALER_SOCKET`.
struct SealerProbe;

/// The sealer's answer to a Health call.
#[derive(Debug, PartialEq, Eq)]
enum SealerAnswer {
    Health { version: u16 },
    Refused { code: u16, exit: u8 },
}

/// Castagnoli CRC-32C (reflected `0x82F6_3B78`), as FMT-SEALER-1 frames it.
fn crc32c(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0x82F6_3B78
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// `len u32 LE || "FDCR" || 1u16 LE || payload || crc32c(body) u32 LE` (FMT-SEALER-1 v1).
fn sealer_frame(payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(6 + payload.len());
    body.extend_from_slice(b"FDCR");
    body.extend_from_slice(&1_u16.to_le_bytes());
    body.extend_from_slice(payload);
    let len = u32::try_from(body.len()).expect("health frame is a few bytes");
    let mut out = len.to_le_bytes().to_vec();
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32c(&body).to_le_bytes());
    out
}

/// The client Health call: wire tag `ClientCall` (0x01), call tag `Health` (0x08).
fn sealer_health_request() -> Vec<u8> {
    sealer_frame(&[0x01, 0x08])
}

/// Decode one framed reply body (`"FDCR" || ver || payload`) into a Health or Refused answer.
fn decode_sealer_reply(body: &[u8], crc: u32) -> Result<SealerAnswer, &'static str> {
    if body.len() < 8 || &body[..4] != b"FDCR" {
        return Err("reply frame lacks the FDCR header");
    }
    if body[4..6] != 1_u16.to_le_bytes() {
        return Err("reply frame has an unsupported protocol version");
    }
    if crc32c(body) != crc {
        return Err("reply frame fails its CRC-32C");
    }
    let payload = &body[6..];
    match payload {
        [0x03, 0x08, lo, hi] => Ok(SealerAnswer::Health {
            version: u16::from_le_bytes([*lo, *hi]),
        }),
        [0x03, 0x0A, lo, hi, exit, ..] => Ok(SealerAnswer::Refused {
            code: u16::from_le_bytes([*lo, *hi]),
            exit: *exit,
        }),
        _ => Err("reply is neither Health nor Refused"),
    }
}

#[cfg(unix)]
fn ask_sealer_health(path: &Path) -> Result<SealerAnswer, (&'static str, String)> {
    use std::io::Write as _;
    let io_err = |e: std::io::Error| {
        (
            "unreachable",
            format!("client socket did not answer: {}", e.kind()),
        )
    };
    let mut stream = UnixStream::connect(path).map_err(io_err)?;
    // Orientation slices return within one second (section 28.5).
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    // G-SEAL may refuse before reading the request; its reply is still framed.
    let _ = stream.write_all(&sealer_health_request());
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut len = [0_u8; 4];
    stream.read_exact(&mut len).map_err(io_err)?;
    let len = u32::from_le_bytes(len) as usize;
    if !(8..=64 * 1024).contains(&len) {
        return Err((
            "protocol_error",
            "reply frame length is out of bounds".to_owned(),
        ));
    }
    let mut body = vec![0_u8; len];
    stream.read_exact(&mut body).map_err(io_err)?;
    let mut crc = [0_u8; 4];
    stream.read_exact(&mut crc).map_err(io_err)?;
    decode_sealer_reply(&body, u32::from_le_bytes(crc))
        .map_err(|e| ("protocol_error", e.to_owned()))
}

#[cfg(not(unix))]
fn ask_sealer_health(_path: &Path) -> Result<SealerAnswer, (&'static str, String)> {
    Err((
        "unreachable",
        "FMT-SEALER-1 needs a Unix domain socket".to_owned(),
    ))
}

impl ComponentProbe for SealerProbe {
    fn component(&self) -> &'static str {
        "sealer"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        let recheck = Some(fdcare_cmd(
            "doctor",
            vec!["--component".to_owned(), "sealer".to_owned()],
        ));
        let start = "run `fdcare-sealer serve` as its own OS user and set FDCARE_SEALER_SOCKET to its client socket";
        let unhealthy = |state: &str, detail: String| {
            ComponentReport::new("sealer", Health::Unhealthy, state, detail)
                .owner("fdcare-sealer (allowlist row allow-M0; FMT-SEALER-1)")
                .fallback(SEALER_FALLBACK)
                .hint(618)
                .action(start, recheck.clone())
        };
        let Some(raw) = ctx.env.get("FDCARE_SEALER_SOCKET") else {
            return unhealthy(
                "absent",
                "no sealer client socket is configured (FDCARE_SEALER_SOCKET is unset), so separation is unproven"
                    .to_owned(),
            )
            .fact("socket_configured", JsonValue::Bool(false));
        };
        let path = Path::new(raw);
        let configured = |r: ComponentReport| r.fact("socket_configured", JsonValue::Bool(true));
        let Ok(meta) = fs::metadata(path) else {
            return configured(unhealthy(
                "unreachable",
                "the configured sealer client socket does not exist or cannot be read".to_owned(),
            ));
        };
        #[cfg(unix)]
        let is_socket = meta.file_type().is_socket();
        #[cfg(not(unix))]
        let is_socket = !meta.is_dir();
        if !is_socket {
            return configured(unhealthy(
                "not_a_socket",
                "FDCARE_SEALER_SOCKET does not name a Unix domain socket".to_owned(),
            ));
        }
        match ask_sealer_health(path) {
            Ok(SealerAnswer::Health { version }) => configured(
                ComponentReport::new(
                    "sealer",
                    Health::Healthy,
                    "separated",
                    "the client socket answered an FMT-SEALER-1 Health call; G-SEAL admitted this process, whose uid is not the sealer's",
                )
                .fact("protocol_version", JsonValue::Str(version.to_string())),
            ),
            Ok(SealerAnswer::Refused { code, exit }) => {
                let state = if code == 618 { "separation_absent" } else { "refused" };
                let mut r = unhealthy(
                    state,
                    format!(
                        "the sealer refused the Health call with FDCARE-REF-{code:03} (exit {exit}); this process may share the sealer's uid"
                    ),
                );
                r.refusal_hint = Some(code);
                configured(r)
            }
            Err((state, detail)) => configured(unhealthy(state, detail)),
        }
    }
}

// ============================================================================
// separation: agent account vs anchor remote (threat T9, BD-032)
// ============================================================================

struct SeparationProbe;

impl ComponentProbe for SeparationProbe {
    fn component(&self) -> &'static str {
        "separation"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        let remote = ctx
            .parsed
            .remote
            .as_deref()
            .or_else(|| ctx.env.get("FDCARE_ANCHOR_REMOTE"));
        let check_cmd = |remote_given: bool| {
            remote_given.then(|| {
                fdcare_cmd(
                    "doctor",
                    vec!["--component".to_owned(), "anchor".to_owned()],
                )
            })
        };
        let leaks = anchor_credential_leaks(ctx.env);
        let failures = match remote {
            Some(r) => anchor_separation_failures(r, ctx.env).0,
            None if !leaks.is_empty() => vec![format!(
                "agent environment exposes push credential variable(s): {}",
                leaks.join(", ")
            )],
            None => Vec::new(),
        };
        if !failures.is_empty() {
            return ComponentReport::new(
                "separation",
                Health::Unhealthy,
                "agent_write_path",
                failures.join("; "),
            )
            .fallback("anchor witnesses from this account are invalid (239); only the operator account runs `xtask anchor push`")
            .hint(239)
            .action(
                "remove agent write permission and push credentials for the anchor remote",
                check_cmd(remote.is_some()),
            )
            .fact("remote_configured", JsonValue::Bool(remote.is_some()));
        }
        match remote {
            Some(_) => ComponentReport::new(
                "separation",
                Health::Healthy,
                "separated",
                "no push credential, embedded URL credential, SSH agent for an SSH remote, or writable local remote is visible to this account",
            )
            .fact("remote_configured", JsonValue::Bool(true))
            .fact("checks_passed", JsonValue::Str("4".to_owned())),
            None => ComponentReport::new(
                "separation",
                Health::Degraded,
                "remote_unconfigured",
                "no push credential variable is visible, but no anchor remote is configured (FDCARE_ANCHOR_REMOTE or --remote), so remote write permission was not checked",
            )
            .fallback("anchor separation unverified; only the operator account runs `xtask anchor push`")
            .action(
                "set FDCARE_ANCHOR_REMOTE (or pass --remote) and re-run the anchor check",
                Some(fdcare_cmd(
                    "doctor",
                    vec!["--component".to_owned(), "anchor".to_owned()],
                )),
            )
            .fact("remote_configured", JsonValue::Bool(false))
            .fact("checks_passed", JsonValue::Str("1".to_owned())),
        }
    }
}

// ============================================================================
// authd, fa_bridge, mcp_sidecar: admission read live from the allowlist and formats registries
// ============================================================================

/// A component whose crate has no handler in this binary; its admission is read from the
/// allowlist rows and its wire format from `formats.toml`.
struct AdmissionProbe {
    component: &'static str,
    crate_name: &'static str,
    format_id: &'static str,
    /// The plan's unlock for the component (used only when no allowlist row names the crate).
    plan_unlock: &'static str,
    fallback: &'static str,
}

impl AdmissionProbe {
    const AUTHD: Self = Self {
        component: "authd",
        crate_name: "fdcare-authd",
        format_id: "FMT-RESACT-1",
        plan_unlock: "M2 (section 27: authd runs as its own OS user)",
        fallback: "HumanAct requests queue; the agent prepares packets (section 28.10, exit 4)",
    };
    const FA_BRIDGE: Self = Self {
        component: "fa_bridge",
        crate_name: "fdcare-bridge",
        format_id: "FMT-FAOUTBOX-1",
        plan_unlock: "M1 (section 28.10)",
        fallback: "FA intents queue and uncertain sends are kept apart; the agent may read (section 28.10, exit 4)",
    };
    const MCP_SIDECAR: Self = Self {
        component: "mcp_sidecar",
        crate_name: "fdcare-mcp",
        format_id: "FMT-MCPCALL-1",
        plan_unlock: "M2 (section 28: closures/mcp satellite)",
        fallback: "the CLI is the only agent surface; GATE-MCP-01 disables the MCP satellite, never the CLI (section 28.13)",
    };
}

/// `(row id, milestone, status, admits)` for every `[[milestone]]` allowlist row.
fn allowlist_rows(allowlist_toml: &str) -> Vec<(String, String, String, Vec<String>)> {
    let Ok(doc) = parse_toml(allowlist_toml) else {
        return Vec::new();
    };
    let field = |row: &TomlValue, k: &str| {
        row.get(k)
            .and_then(TomlValue::as_str)
            .unwrap_or("?")
            .to_owned()
    };
    doc.get("milestone")
        .and_then(TomlValue::as_array)
        .unwrap_or_default()
        .iter()
        .map(|row| {
            let crates = ["main", "ingest"]
                .into_iter()
                .filter_map(|k| row.get_path(&["crates", k]).and_then(TomlValue::as_array))
                .flatten()
                .filter_map(|c| c.as_str().map(str::to_owned))
                .collect();
            (
                field(row, "id"),
                field(row, "milestone"),
                field(row, "status"),
                crates,
            )
        })
        .collect()
}

/// `owning_bead`, `milestone` and `status` of a `formats.toml` row.
fn format_row(formats_toml: &str, id: &str) -> Option<(String, String, String)> {
    let doc = parse_toml(formats_toml).ok()?;
    let row = doc
        .get("format")?
        .as_array()?
        .iter()
        .find(|r| r.get("id").and_then(TomlValue::as_str) == Some(id))?;
    let field = |k: &str| {
        row.get(k)
            .and_then(TomlValue::as_str)
            .unwrap_or("?")
            .to_owned()
    };
    Some((field("owning_bead"), field("milestone"), field("status")))
}

impl ComponentProbe for AdmissionProbe {
    fn component(&self) -> &'static str {
        self.component
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        let sources = &ctx.regs.docs_sources;
        let rows = allowlist_rows(&sources.allowlist_toml);
        let active = rows
            .iter()
            .find(|(_, _, status, _)| status == "active")
            .map(|(id, ..)| id.clone())
            .unwrap_or_else(|| "none".to_owned());
        let naming = rows
            .iter()
            .find(|(.., crates)| crates.iter().any(|c| c == self.crate_name));
        let format = format_row(&sources.formats_toml, self.format_id).map_or_else(
            || format!("{} (not in formats.toml)", self.format_id),
            |(bead, ms, status)| format!("{} ({bead}, {ms}, {status})", self.format_id),
        );
        let report = match naming {
            Some((id, _, status, _)) if status == "active" => ComponentReport::new(
                self.component,
                Health::Degraded,
                "admitted_unprobed",
                format!(
                    "allowlist row {id} admits {} but this fdcare binary has no probe for it",
                    self.crate_name
                ),
            )
            .owner(format!("{id}; {format}")),
            Some((id, ms, status, _)) => ComponentReport::new(
                self.component,
                Health::Degraded,
                "not_admitted",
                format!(
                    "{} first appears in allowlist row {id} (milestone {ms}, status {status}); the active row {active} does not admit it",
                    self.crate_name
                ),
            )
            .owner(format!("{id} ({ms}, {status}); {format}")),
            None => ComponentReport::new(
                self.component,
                Health::Degraded,
                "not_admitted",
                format!(
                    "no allowlist row names {}; the active row {active} does not admit it",
                    self.crate_name
                ),
            )
            .owner(format!("plan unlock {}; {format}", self.plan_unlock)),
        };
        report
            .fallback(self.fallback)
            .hint(524)
            .action(
                "wait for the allowlist row that admits it, or draft an amendment",
                Some(fdcare_cmd("scope status", Vec::new())),
            )
            .fact("crate", JsonValue::Str(self.crate_name.to_owned()))
            .fact("active_row", JsonValue::Str(active))
    }
}

// ============================================================================
// mirrors: freshness of the seven section-10.4 vintage tape lanes in the bound world
// ============================================================================

const MIRROR_FALLBACK: &str = "stale parents are shown; no Shadow or Real writes; the agent may read and use Sim (section 28.10, exit 4)";

struct MirrorsProbe;

impl MirrorsProbe {
    fn unobservable(detail: impl Into<String>, command: CommandTemplate) -> ComponentReport {
        ComponentReport::new("mirrors", Health::Degraded, "unobservable", detail)
            .fallback(MIRROR_FALLBACK)
            .action(
                "bind a world with a provisioned CELL-TAPE to read lane freshness",
                Some(command),
            )
    }
}

impl ComponentProbe for MirrorsProbe {
    fn component(&self) -> &'static str {
        "mirrors"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        let Some(bound) = ctx.parsed.bound_world.as_ref() else {
            return Self::unobservable(
                "no world is bound; lane freshness is read from a bound world's CELL-TAPE",
                fdcare_cmd("world list", Vec::new()),
            );
        };
        let tape_status = fdcare_cmd("tape status", Vec::new());
        if ["FDCARE_STORE_ROOT", "FDCARE_STORE_KEYS", "FDCARE_TENANT"]
            .iter()
            .any(|k| ctx.env.get(k).is_none())
        {
            return Self::unobservable(
                "no ledger store is configured (FDCARE_STORE_ROOT, FDCARE_STORE_KEYS and FDCARE_TENANT)",
                tape_status,
            );
        }
        let opened = store_read::clock(ctx.env).and_then(|(now, _)| {
            store_read::read_store(ctx.env, bound.world()).map(|(store, cells)| (now, store, cells))
        });
        let (now, mut store, cells) = match opened {
            Ok(x) => x,
            Err(store_read::ReadError(code, _)) => {
                return Self::unobservable(
                    format!("the ledger store did not open read-only (FDCARE-REF-{code:03})"),
                    tape_status,
                )
                .hint(code);
            }
        };
        if !cells.contains(&CellId::Tape) {
            return Self::unobservable(
                "CELL-TAPE is not provisioned in this partition",
                tape_status,
            );
        }
        let tape = match TapeRegistry::open(&mut store, bound.world().kind(), &mut NoopTraceSink) {
            Ok(t) => t,
            Err(e) => {
                return Self::unobservable(
                    format!(
                        "the vintage tape did not authenticate (FDCARE-REF-{:03})",
                        e.code()
                    ),
                    tape_status,
                )
                .hint(e.code());
            }
        };
        let mut stale = Vec::new();
        for lane in Section10Lane::ALL {
            let monitor = StalenessMonitor {
                max_age: lane.default_max_age(),
            };
            let view = tape.tape_status(&lane.lane_id(), now, monitor, &mut NoopTraceSink);
            if view.state.label() != "Live" {
                stale.push(JsonValue::Str(format!(
                    "{}:{}",
                    lane.slug(),
                    view.state.label()
                )));
            }
        }
        let lanes = Section10Lane::ALL.len();
        if stale.is_empty() {
            ComponentReport::new(
                "mirrors",
                Health::Healthy,
                "live",
                format!("all {lanes} vintage tape lanes are live in the bound world"),
            )
            .fact("lanes", json_count(lanes))
        } else {
            ComponentReport::new(
                "mirrors",
                Health::Degraded,
                "stale",
                format!("{} of {lanes} vintage tape lanes are not live", stale.len()),
            )
            .fallback(MIRROR_FALLBACK)
            .action("inspect lane freshness", Some(tape_status))
            .fact("lanes", json_count(lanes))
            .fact("not_live", JsonValue::Array(stale))
        }
    }
}

// ============================================================================
// pins and substrate: the embedded stack lock against the lock the binary was built from
// ============================================================================

/// `(version, checksum)` of every `[[package]]` named `name` in a Cargo lockfile.
fn locked_packages(lock: &str, name: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for block in lock.split("[[package]]").skip(1) {
        let value = |key: &str| {
            block.lines().find_map(|l| {
                l.trim()
                    .strip_prefix(key)
                    .and_then(|r| r.trim_start().strip_prefix('='))
                    .map(|v| v.trim().trim_matches('"').to_owned())
            })
        };
        if value("name").as_deref() == Some(name) {
            out.push((
                value("version").unwrap_or_default(),
                value("checksum").unwrap_or_default(),
            ));
        }
    }
    out
}

/// `(crate, version, checksum, confined_to)` of every admitted `Consume` row in the stack lock.
fn admitted_consume_rows(lock: &str) -> Vec<(String, String, String, String, String)> {
    let Ok(doc) = parse_toml(lock) else {
        return Vec::new();
    };
    doc.get("row")
        .and_then(TomlValue::as_array)
        .unwrap_or_default()
        .iter()
        .filter(|r| {
            r.get("posture").and_then(TomlValue::as_str) == Some("Consume")
                && r.get("status").and_then(TomlValue::as_str) == Some("admitted")
        })
        .map(|r| {
            let f = |k: &str| {
                r.get(k)
                    .and_then(TomlValue::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            (
                f("id"),
                f("crate"),
                f("version").trim_start_matches('=').to_owned(),
                f("checksum"),
                f("confined_to"),
            )
        })
        .collect()
}

struct PinsProbe;

impl ComponentProbe for PinsProbe {
    fn component(&self) -> &'static str {
        "pins"
    }

    fn probe(&self, _ctx: &ProbeContext<'_>) -> ComponentReport {
        let drift = |detail: String| {
            ComponentReport::new("pins", Health::Unhealthy, "drift", detail)
                .owner("BD-020 (franken-stack.lock, xtask stack drift)")
                .hint(513)
                .action(
                    "run `xtask stack drift` and rebuild at the locked pins",
                    Some(fdcare_cmd("stack show", Vec::new())),
                )
        };
        let (rows, digest) = match stack_show(PINNED_STACK_LOCK) {
            Ok(x) => x,
            Err(e) => return drift(e.detail().to_owned()),
        };
        let mut verified = Vec::new();
        let mut outside = Vec::new();
        for (id, krate, version, checksum, confined) in admitted_consume_rows(PINNED_STACK_LOCK) {
            let locked = locked_packages(BUILT_CARGO_LOCK, &krate);
            if locked.is_empty() && confined == "fdcare-ingest" {
                // The ingest satellite has its own closure lock; fdcare does not embed it.
                outside.push(JsonValue::Str(format!(
                    "{id} ({krate}, confined to {confined})"
                )));
                continue;
            }
            if locked != [(version.clone(), checksum.clone())] {
                return drift(format!(
                    "row {id} pins {krate} ={version} with its checksum, but the lock this binary was built from resolves {} matching entries",
                    locked
                        .iter()
                        .filter(|(v, c)| *v == version && *c == checksum)
                        .count()
                ));
            }
            verified.push(JsonValue::Str(format!("{id} ({krate} ={version})")));
        }
        let admitted = rows.iter().filter(|r| r.status == "admitted").count();
        ComponentReport::new(
            "pins",
            Health::Healthy,
            "pinned",
            format!(
                "franken-stack.lock parses with exact pins and {} admitted Consume row(s) match the Cargo.lock this binary was built from; working-tree drift is checked by `xtask stack drift`",
                verified.len()
            ),
        )
        .fact("lock_digest", JsonValue::Str(digest))
        .fact("rows", json_count(rows.len()))
        .fact("admitted_rows", json_count(admitted))
        .fact("verified_consume_rows", JsonValue::Array(verified))
        .fact("outside_main_closure", JsonValue::Array(outside))
    }
}

struct SubstrateProbe;

impl ComponentProbe for SubstrateProbe {
    fn component(&self) -> &'static str {
        "substrate"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        let rows = match stack_show(PINNED_STACK_LOCK) {
            Ok((rows, _)) => rows,
            Err(e) => {
                return ComponentReport::new(
                    "substrate",
                    Health::Unhealthy,
                    "stack_lock_invalid",
                    e.detail(),
                )
                .hint(513)
                .action(
                    "run `xtask stack drift`",
                    Some(fdcare_cmd("stack show", Vec::new())),
                );
            }
        };
        let row = |id: &str| rows.iter().find(|r| r.id == id);
        let unhealthy = |state: &str, code: u16, detail: String| {
            ComponentReport::new("substrate", Health::Unhealthy, state, detail)
                .owner("BD-020 (franken-stack.lock, xtask stack drift)")
                .hint(code)
                .action(
                    "rebuild at the locked pins; run `xtask stack drift`",
                    Some(fdcare_cmd("stack show", Vec::new())),
                )
        };
        // Toolchain: rust-toolchain.toml must name the FD-RUST-00 pin.
        let toolchain = row("FD-RUST-00").map(|r| r.pin.clone()).unwrap_or_default();
        let channel = BUILT_TOOLCHAIN
            .lines()
            .find_map(|l| {
                l.trim()
                    .strip_prefix("channel")
                    .and_then(|r| r.trim_start().strip_prefix('='))
            })
            .map(|v| v.trim().trim_matches('"').to_owned())
            .unwrap_or_default();
        if toolchain.is_empty() || channel != toolchain {
            return unhealthy(
                "toolchain_drift",
                513,
                format!("rust-toolchain.toml names '{channel}', row FD-RUST-00 pins '{toolchain}'"),
            );
        }
        // Runtime: exactly one asupersync id, at the FD-AS-00 version and checksum (510, 513).
        let consume = admitted_consume_rows(PINNED_STACK_LOCK);
        let Some((_, runtime, version, checksum, _)) = consume.iter().find(|r| r.0 == "FD-AS-00")
        else {
            return unhealthy(
                "runtime_unpinned",
                513,
                "row FD-AS-00 is not an admitted Consume row".to_owned(),
            );
        };
        let locked = locked_packages(BUILT_CARGO_LOCK, runtime);
        if locked.len() != 1 {
            return unhealthy(
                "runtime_id_not_unique",
                510,
                format!(
                    "the main closure resolves {} {runtime} ids, not exactly one",
                    locked.len()
                ),
            );
        }
        if locked[0] != (version.clone(), checksum.clone()) {
            return unhealthy(
                "runtime_checksum_drift",
                513,
                format!(
                    "{runtime} resolves at {} with another checksum than row FD-AS-00",
                    locked[0].0
                ),
            );
        }
        let lifts: Vec<JsonValue> = rows
            .iter()
            .filter(|r| r.posture == "Lift")
            .map(|r| JsonValue::Str(format!("{} @{}", r.id, r.pin)))
            .collect();
        let mut rider = JsonObject::new();
        rider.insert(
            "1a",
            JsonValue::Str("closed by ODR-08: the owner is the licensor; agents build, run and test rider-licensed code from M0".to_owned()),
        );
        rider.insert(
            "1b",
            JsonValue::Str(
                "closed by ODR-07: internal use only through M4; an external release refuses 259"
                    .to_owned(),
            ),
        );
        // The ClosureReceipt (FMT-CLOSURE-1) is the part this binary cannot show yet.
        let receipt = format_row(&ctx.regs.docs_sources.formats_toml, "FMT-CLOSURE-1");
        let receipt_state = receipt.as_ref().map_or_else(
            || "FMT-CLOSURE-1 is not registered in formats.toml".to_owned(),
            |(bead, ms, status)| format!("FMT-CLOSURE-1 is {status} ({ms}, owning bead {bead}); this binary embeds no ClosureReceipt"),
        );
        ComponentReport::new(
            "substrate",
            Health::Degraded,
            "closure_receipt_absent",
            format!(
                "toolchain {toolchain} and one {runtime} ={version} id at the FD-AS-00 checksum verified against the build lock; {receipt_state}"
            ),
        )
        .owner(receipt.map_or_else(|| "FMT-CLOSURE-1".to_owned(), |(bead, ..)| format!("FMT-CLOSURE-1 ({bead})")))
        .fallback("closure reproducibility is checked by `xtask check-closure` and working-tree drift by `xtask stack drift`, not by this binary")
        .action("run `xtask stack drift` and `xtask check-closure` in the workspace", Some(fdcare_cmd("stack show", Vec::new())))
        .fact("toolchain", JsonValue::Str(toolchain.clone()))
        .fact("runtime", JsonValue::Str(format!("{runtime} ={version}")))
        .fact("runtime_checksum", JsonValue::Str(checksum.clone()))
        .fact("runtime_ids", json_count(locked.len()))
        .fact("lifts", JsonValue::Array(lifts))
        .fact("rider", JsonValue::Object(rider))
        .fact("real", JsonValue::Str("closed".to_owned()))
        .fact("stack_drift", JsonValue::Str("not checked by this binary; `xtask stack drift`".to_owned()))
    }
}

// ============================================================================
// registries: every loaded registry's [meta].digest against its canonical digest
// ============================================================================

struct RegistriesProbe;

impl ComponentProbe for RegistriesProbe {
    fn component(&self) -> &'static str {
        "registries"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        use fdcare_cli::verbs::{
            PINNED_ALLOWLIST_TOML, PINNED_FORMATS_TOML, PINNED_INTERLOCKS_TOML,
            PINNED_NO_CLAIM_WORDS_TOML, PINNED_RESERVED_ACTS_TOML, PINNED_VERBS_TOML,
        };
        use fdcare_core::refusal::{PINNED_REFUSAL_FAMILIES_TOML, PINNED_REFUSALS_TOML};
        use fdcare_core::registry::{canonical_digest, load_meta};
        let files: [(&str, &str); 8] = [
            ("verbs.toml", PINNED_VERBS_TOML),
            ("refusals.toml", PINNED_REFUSALS_TOML),
            ("refusal_families.toml", PINNED_REFUSAL_FAMILIES_TOML),
            ("reserved_acts.toml", PINNED_RESERVED_ACTS_TOML),
            ("interlocks.toml", PINNED_INTERLOCKS_TOML),
            ("no_claim_words.toml", PINNED_NO_CLAIM_WORDS_TOML),
            ("allowlist.toml", PINNED_ALLOWLIST_TOML),
            ("formats.toml", PINNED_FORMATS_TOML),
        ];
        let dir = ctx.env.get("FDCARE_REGISTRIES_DIR").map(Path::new);
        let mut fallbacks = Vec::new();
        let mut bad = Vec::new();
        let mut digests = JsonObject::new();
        for (file, pinned) in files {
            let text = match dir.map(|d| fs::read_to_string(d.join(file))) {
                Some(Ok(t)) => t,
                Some(Err(_)) => {
                    fallbacks.push(JsonValue::Str(file.to_owned()));
                    pinned.to_owned()
                }
                None => pinned.to_owned(),
            };
            let verdict = parse_toml(&text).ok().and_then(|doc| {
                let recorded = load_meta(&doc).ok()?.digest_raw?;
                Some((
                    recorded.clone(),
                    canonical_digest(&doc).to_hex() == recorded,
                ))
            });
            match verdict {
                Some((recorded, true)) => digests.insert(file, JsonValue::Str(recorded)),
                _ => bad.push(file.to_owned()),
            }
        }
        let source = if dir.is_some() {
            "FDCARE_REGISTRIES_DIR"
        } else {
            "embedded"
        };
        // A file can be intact and still be refused by its loader, which then answers from the
        // embedded copy. What counts is the digest the program is using.
        let mut refused = Vec::new();
        for (file, in_use) in [
            ("verbs.toml", ctx.regs.verbs.digest()),
            ("refusals.toml", ctx.regs.catalog.refusals_digest()),
        ] {
            let held = digests.get(file).cloned();
            if held.is_none() || held == Some(JsonValue::Str(in_use.to_owned())) {
                continue;
            }
            let reason = dir.and_then(|dir| match file {
                "verbs.toml" => VerbRegistry::from_dir(dir).err().map(|e| e.to_string()),
                _ => catalog_from_dir(dir).err(),
            });
            refused.push(match reason {
                Some(reason) => format!("{file} ({reason})"),
                None => file.to_owned(),
            });
            digests.insert(file, JsonValue::Str(in_use.to_owned()));
            fallbacks.push(JsonValue::Str(file.to_owned()));
        }
        let report = if !bad.is_empty() {
            let also = if refused.is_empty() {
                String::new()
            } else {
                format!("; also not in use: {}", refused.join(", "))
            };
            ComponentReport::new(
                "registries",
                Health::Unhealthy,
                "digest_mismatch",
                format!(
                    "[meta].digest does not match the canonical digest of: {}{also}",
                    bad.join(", ")
                ),
            )
            .action(
                "restore the reviewed registries and run `xtask registries check`",
                None,
            )
        } else if !refused.is_empty() {
            ComponentReport::new(
                "registries",
                Health::Unhealthy,
                "refused",
                format!(
                    "FDCARE_REGISTRIES_DIR holds registries that are not in use: {}",
                    refused.join(", ")
                ),
            )
            .fallback("the embedded registries answer for the refused files")
            .action(
                "restore the reviewed registries and run `xtask registries check`",
                None,
            )
        } else if !fallbacks.is_empty() {
            ComponentReport::new(
                "registries",
                Health::Degraded,
                "partial_dir",
                format!(
                    "{} of {} registries were missing from FDCARE_REGISTRIES_DIR and fell back to the embedded copy",
                    fallbacks.len(),
                    files.len()
                ),
            )
            .fallback("the embedded registries answer for the missing files")
            .action("provide every registry in FDCARE_REGISTRIES_DIR or unset it", None)
        } else {
            ComponentReport::new(
                "registries",
                Health::Healthy,
                "verified",
                format!(
                    "all {} registries carry a [meta].digest equal to their canonical digest ({source})",
                    files.len()
                ),
            )
        };
        report
            .owner("BD-007/BD-019 (registries, xtask registries check)")
            .fact("source", JsonValue::Str(source.to_owned()))
            .fact(
                "verbs_digest",
                JsonValue::Str(ctx.regs.verbs.digest().to_owned()),
            )
            .fact("digests", JsonValue::Object(digests))
            .fact("embedded_fallbacks", JsonValue::Array(fallbacks))
    }
}

// ============================================================================
// law_pack (injectable), edrs and clock_anchor
// ============================================================================

/// Live law-pack verification, exact known answers and persisted coverage completeness.
pub(super) struct LawPackProbe;

impl ComponentProbe for LawPackProbe {
    fn component(&self) -> &'static str {
        "law_pack"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        law_pack_report(ctx)
    }
}

/// This report is shared by the twelve-component summary and the detailed source diagnostic.
/// A passing KAT validates arithmetic only; Synthetic/Assumed editions remain unverified.
pub(super) fn law_pack_report(ctx: &ProbeContext<'_>) -> ComponentReport {
    let action = || Some(fdcare_cmd(
        "doctor", vec!["--component".into(), "law_pack".into()],
    ));
    let failed = |state: &str, code: u16, detail: &str| {
        ComponentReport::new("law_pack", Health::Unhealthy, state, detail)
            .owner("BD-308 law reads and section 24.7 verification")
            .fallback("requirements with missing or invalid law evidence remain Indeterminate")
            .hint(code)
            .action("inspect the persisted law registries and re-run the diagnostic", action())
    };
    let admitted = scope_status(&ctx.regs.docs_sources.allowlist_toml)
        .is_ok_and(|scope| scope.admits_crate("fdcare-law"));
    if !admitted {
        return failed("not_admitted", 524, "fdcare-law is not admitted by the loaded allowlist")
            .fact("fdcare_law_admitted", JsonValue::Bool(false));
    }
    let (now, _) = match super::store_read::invocation_clock(ctx.env) {
        Ok(clock) => clock,
        Err(super::store_read::ReadError(code, _)) => {
            return failed("clock_unavailable", code, "law verification has no usable UTC clock");
        }
    };
    let date = match fdcare_core::time::CivilDate::from_unix_days(
        now.as_micros().div_euclid(86_400_000_000),
    ) {
        Ok(date) => date,
        Err(_) => return failed("clock_unavailable", 248, "law verification date is outside its supported range"),
    };
    let catalog = match super::rules_read::load_catalog(ctx.env) {
        Ok(catalog) => catalog,
        Err(super::store_read::ReadError(code, _)) => {
            return failed("registry_invalid", code, "persisted law registries are missing, inconsistent or unverifiable")
                .fact("fdcare_law_admitted", JsonValue::Bool(true));
        }
    };
    let editions = catalog.editions.editions();
    let verified = editions.iter().filter(|edition| edition.verification.is_verified()).count();
    let synthetic = editions.iter().filter(|edition| matches!(edition.verification, fdcare_law::VerificationState::Synthetic)).count();
    let assumed = editions.iter().filter(|edition| matches!(edition.verification, fdcare_law::VerificationState::Assumed)).count();
    let unverified = editions.len() - verified - synthetic - assumed;
    let stale = editions.iter().filter(|edition| edition.check_date_admissible(date).is_err()).count();
    let indeterminate = editions.iter().flat_map(|edition| edition.aspects.values())
        .filter(|aspect| matches!(aspect, fdcare_law::RuleAspect::Indeterminate { .. })).count();
    let (expected, persisted) = catalog.coverage_completeness();
    let missing = expected.saturating_sub(persisted);
    let mut kat_expected = 0;
    let mut kat_passed = 0;
    let mut kat_failed_editions = 0;
    let mut unsupported_kernels = 0;
    let mut details = Vec::new();
    for edition in editions {
        let Some(kernel_id) = &edition.kernel else { continue; };
        if kernel_id.as_str() != fdcare_law::TX_PRENEED_KERNEL_ID {
            unsupported_kernels += 1;
            continue;
        }
        kat_expected += edition.kats.len();
        let ids: std::collections::BTreeSet<_> = edition.kats.iter().map(|kat| kat.kat_id.as_str()).collect();
        if !ids.contains("KAT-DC-08") || !ids.contains("KAT-DC-09") || ids.len() != edition.kats.len() {
            kat_failed_editions += 1;
            continue;
        }
        let registered = match catalog.kernels.lookup(kernel_id.as_str()) {
            Ok(kernel) => kernel,
            Err(_) => { kat_failed_editions += 1; continue; }
        };
        let mut trace = fdcare_law::VecLawTraceSink::new();
        let result = fdcare_runtime::regions::run_exact_read(registered, now, 64, |ctl| {
            fdcare_law::verify_tx_preneed_kats(edition, date, ctl, &mut trace)
        });
        match result {
            Ok(Ok(verified_kats)) => {
                kat_passed += verified_kats.len();
                for (id, computation) in verified_kats {
                    if details.len() < 8 {
                        let mut item = JsonObject::new();
                        item.insert("kat", JsonValue::Str(id));
                        item.insert("edition", JsonValue::Str(edition.id.as_str().to_owned()));
                        item.insert("verification", JsonValue::Str(edition.verification.label().to_owned()));
                        item.insert("output_digest", JsonValue::Str(computation.output_digest.to_hex()));
                        item.insert("status", JsonValue::Str("PassedExact".to_owned()));
                        details.push(JsonValue::Object(item));
                    }
                }
            }
            _ => kat_failed_editions += 1,
        }
    }
    let health = if kat_failed_editions > 0 {
        Health::Unhealthy
    } else if verified != editions.len() || missing > 0 || stale > 0 || indeterminate > 0 || unsupported_kernels > 0 {
        Health::Degraded
    } else {
        Health::Healthy
    };
    let state = if kat_failed_editions > 0 { "kat_failed" }
        else if missing > 0 { "coverage_incomplete" }
        else if stale > 0 { "edition_stale" }
        else if verified != editions.len() { "unverified_editions" }
        else if indeterminate > 0 { "coverage_indeterminate" }
        else if unsupported_kernels > 0 { "kernel_probe_unavailable" }
        else { "verified_pack" };
    let mut report = ComponentReport::new(
        "law_pack", health, state,
        format!("observed {} editions ({} independently verified), {kat_passed}/{kat_expected} exact known answers, and {persisted}/{expected} persisted coverage rows; source/history checks are reported separately",
            editions.len(), verified),
    )
    .fact("fdcare_law_admitted", JsonValue::Bool(true))
    .fact("as_of_date", JsonValue::Str(date.to_string()))
    .fact("coverage_digest", JsonValue::Str(catalog.coverage.digest().to_hex()))
    .fact("reserved_registry_digest", JsonValue::Str(catalog.reserved.digest().to_hex()))
    .fact("coverage_complete", JsonValue::Bool(missing == 0))
    .fact("independent_verification_supplied", JsonValue::Bool(false))
    .fact("kat_results", JsonValue::Array(details))
    .fact("kat_details_truncated", JsonValue::Bool(kat_passed > 8));
    for (key, count) in [
        ("editions", editions.len()), ("verified_editions", verified), ("synthetic_editions", synthetic),
        ("assumed_editions", assumed), ("unverified_editions", unverified), ("stale_editions", stale),
        ("indeterminate_aspects", indeterminate), ("coverage_expected_rows", expected),
        ("coverage_persisted_rows", persisted), ("coverage_missing_rows", missing),
        ("reserved_acts", catalog.reserved.rows().len()), ("kats_expected", kat_expected),
        ("kats_passed", kat_passed), ("kat_failed_editions", kat_failed_editions),
        ("unsupported_kernels", unsupported_kernels),
    ] {
        report = report.fact(key, JsonValue::Str(count.to_string()));
    }
    if health != Health::Healthy {
        report = report.owner("section 24.7 law-pack verification")
            .fallback("Synthetic and Assumed arithmetic is Sim-only; missing law evidence remains Indeterminate")
            .action("inspect rules coverage and route unverified editions for distinct human verification", action());
    }
    report
}

struct EdrsProbe;

impl ComponentProbe for EdrsProbe {
    fn component(&self) -> &'static str {
        "edrs"
    }

    fn probe(&self, _ctx: &ProbeContext<'_>) -> ComponentReport {
        ComponentReport::new(
            "edrs",
            Health::Degraded,
            "no_interface",
            "no EDRS interface is built at M0; Sim worlds carry no EDRS feed",
        )
        .owner("section 28.10 field interfaces (no allowlist row or format row names an EDRS interface)")
        .fallback("filings carry original and received times; dispositions stay interlocked; the agent prepares filings (section 28.10, exit 4)")
    }
}

struct ClockAnchorProbe;

impl ComponentProbe for ClockAnchorProbe {
    fn component(&self) -> &'static str {
        "clock_anchor"
    }

    fn probe(&self, ctx: &ProbeContext<'_>) -> ComponentReport {
        let (state, detail) = if ctx.env.get("SOURCE_DATE_EPOCH").is_some() {
            (
                "fixed_epoch",
                "invocation time is fixed by SOURCE_DATE_EPOCH; no independent clock anchor is configured",
            )
        } else {
            (
                "host_clock_only",
                "invocation time comes from the host UTC clock; no independent clock anchor is configured",
            )
        };
        ComponentReport::new("clock_anchor", Health::Degraded, state, detail)
            .fallback(MIRROR_FALLBACK)
            .fact("as_of", JsonValue::Str(ctx.env.as_of_timestamp()))
    }
}

// ============================================================================
// The doctor verb
// ============================================================================

/// The most severe non-healthy component, first in report order on a tie.
fn recommended(reports: &[ComponentReport]) -> Option<&ComponentReport> {
    let worst = reports.iter().map(|r| r.health).max()?;
    (worst != Health::Healthy)
        .then(|| reports.iter().find(|r| r.health == worst))
        .flatten()
}

fn fallbacks_active(reports: &[ComponentReport]) -> JsonValue {
    JsonValue::Array(
        reports
            .iter()
            .filter(|r| r.health != Health::Healthy)
            .filter_map(|r| {
                let fallback = r.fallback.as_ref()?;
                let mut o = JsonObject::new();
                o.insert("component", JsonValue::Str(r.component.to_owned()));
                o.insert("fallback", JsonValue::Str(fallback.clone()));
                Some(JsonValue::Object(o))
            })
            .collect(),
    )
}

fn recommended_json(r: Option<&ComponentReport>) -> JsonValue {
    r.map_or(JsonValue::Null, |r| {
        let mut o = JsonObject::new();
        o.insert("component", JsonValue::Str(r.component.to_owned()));
        o.insert(
            "action",
            r.action.clone().map_or(JsonValue::Null, JsonValue::Str),
        );
        o.insert(
            "command",
            r.command
                .as_ref()
                .map_or(JsonValue::Null, |c| JsonValue::Str(c.render_display())),
        );
        JsonValue::Object(o)
    })
}

/// The `data.doctor` object: every component's summary (or one component in full).
pub(super) fn doctor_data(reports: &[ComponentReport], full: bool) -> JsonObject {
    let overall = reports
        .iter()
        .map(|r| r.health)
        .max()
        .unwrap_or(Health::Healthy);
    let count = |h: Health| json_count(reports.iter().filter(|r| r.health == h).count());
    let mut counts = JsonObject::new();
    counts.insert("healthy", count(Health::Healthy));
    counts.insert("degraded", count(Health::Degraded));
    counts.insert("unhealthy", count(Health::Unhealthy));
    let mut o = JsonObject::new();
    o.insert("overall", JsonValue::Str(overall.as_str().to_owned()));
    if full && let [one] = reports {
        o.insert("component", JsonValue::Object(one.full()));
    } else {
        o.insert(
            "components",
            JsonValue::Array(
                reports
                    .iter()
                    .map(|r| JsonValue::Object(r.summary()))
                    .collect(),
            ),
        );
    }
    o.insert("counts", JsonValue::Object(counts));
    o.insert("fallbacks_active", fallbacks_active(reports));
    o.insert("recommended_action", recommended_json(recommended(reports)));
    o
}

/// One non-PII trace line per probed component (ids, states and digests only).
pub(super) fn probe_trace(
    reports: &[ComponentReport],
    verb: &str,
    registry_digest: &str,
) -> String {
    reports
        .iter()
        .map(|r| {
            format!(
                "{{\"event\":\"doctor_probe\",\"verb\":\"{}\",\"component\":\"{}\",\"status\":\"{}\",\"state\":\"{}\",\"refusal_hint\":{},\"registry_digest\":\"{}\"}}",
                escape_json(verb),
                r.component,
                r.health.as_str(),
                escape_json(&r.state),
                r.refusal_hint.map_or_else(|| "null".to_owned(), |c| format!("\"FDCARE-REF-{c:03}\"")),
                escape_json(registry_digest),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `world list` / `world open` when the shell is unbound (section 28.5 orientation).
pub(super) fn unbound_world_actions(parsed: &ParsedArgs, milestone: Milestone) -> Vec<NextAction> {
    if parsed.bound_world.is_some() {
        return Vec::new();
    }
    let first = parsed
        .world_catalog
        .available(milestone)
        .first()
        .map(|d| d.selector().to_string());
    vec![
        NextAction {
            command: fdcare_cmd("world list", Vec::new()),
            why: "no world is bound; list the cataloged worlds".to_owned(),
            requires: "none".to_owned(),
        },
        NextAction {
            command: fdcare_cmd(
                "world open",
                vec![first.clone().unwrap_or_else(|| "<world_id>".to_owned())],
            ),
            why: "bind a world for this invocation or an explicit session file".to_owned(),
            requires: if first.is_some() {
                "none".to_owned()
            } else {
                "a world id from `fdcare world list` (FDCARE_WORLD_CATALOG)".to_owned()
            },
        },
    ]
}

pub(super) fn handle(
    row: &VerbRow,
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    handle_with(row, parsed, regs, env, as_of, &default_probes())
}

pub(super) fn handle_with(
    row: &VerbRow,
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
    probes: &[Box<dyn ComponentProbe>],
) -> CliResult {
    let selected = parsed.component.as_deref();
    if let Some(name) = selected
        && !COMPONENTS.contains(&name)
    {
        let near = COMPONENTS
            .iter()
            .chain(std::iter::once(&"anchor"))
            .find(|c| fdcare_cli::verbs::damerau_levenshtein(c, name) == 1);
        let (fix, detail) = match near {
            Some(c) => (
                fdcare_cmd("doctor", vec!["--component".to_owned(), (*c).to_owned()]),
                format!("unknown doctor component '{name}'; did you mean `{c}`?"),
            ),
            None => (
                fdcare_cmd("doctor", Vec::new()),
                format!(
                    "unknown doctor component '{name}'; components: {}, anchor",
                    COMPONENTS.join(", ")
                ),
            ),
        };
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            &detail,
            Some(fix),
            "run `fdcare doctor` to list every component",
            parsed.json_mode,
        );
    }
    let ctx = ProbeContext { regs, env, parsed };
    let only = selected.map(|c| [c]);
    let reports = run_probes(probes, &ctx, only.as_ref().map(<[&str; 1]>::as_slice));
    let degraded = reports.iter().any(|r| r.health != Health::Healthy);
    let exit = if degraded { 4 } else { 0 };
    let data = doctor_data(&reports, selected.is_some());

    let mut actions: Vec<NextAction> = recommended(&reports)
        .and_then(|r| {
            r.command.clone().map(|command| NextAction {
                command,
                why: r.action.clone().unwrap_or_default(),
                requires: "none".to_owned(),
            })
        })
        .into_iter()
        .collect();
    actions.extend(unbound_world_actions(parsed, regs.verbs.active_milestone()));
    if selected.is_some() {
        actions.push(NextAction {
            command: fdcare_cmd("doctor", Vec::new()),
            why: "report all twelve components".to_owned(),
            requires: "none".to_owned(),
        });
    }
    let warnings = reports
        .iter()
        .filter(|r| r.health != Health::Healthy)
        .map(|r| {
            (
                format!("COMPONENT_{}", r.health.as_str().to_ascii_uppercase()),
                format!("{}: {}", r.component, r.state),
            )
        })
        .collect();

    let mut trace = format_trace(
        &row.name,
        exit,
        None,
        None,
        &parsed.world_id,
        regs.verbs.digest(),
    );
    trace.push('\n');
    trace.push_str(&probe_trace(&reports, &row.name, regs.verbs.digest()));

    let stdout = if parsed.json_mode {
        match build_read_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            regs.verbs.digest(),
            degraded,
            vec![("doctor", JsonValue::Object(data))],
            warnings,
            actions,
        ) {
            Ok(env) => format!("{}\n", env.to_canonical_json()),
            Err(e) => {
                return refuse_envelope_error(
                    regs,
                    &row.name,
                    &parsed.world_id,
                    as_of,
                    &e,
                    parsed.json_mode,
                );
            }
        }
    } else {
        let overall = reports
            .iter()
            .map(|r| r.health)
            .max()
            .unwrap_or(Health::Healthy);
        let mut text = format!(
            "doctor world={} overall={} components={}\n",
            parsed.world_id,
            overall.as_str(),
            reports.len()
        );
        for r in &reports {
            text.push_str(&format!(
                "  {:<13} {:<9} {:<22} {}\n",
                r.component,
                r.health.as_str(),
                r.state,
                r.detail
            ));
            if selected.is_some() {
                for (k, v) in &r.facts {
                    text.push_str(&format!("    {k}: {}\n", v.to_canonical_json()));
                }
            }
        }
        if let Some(r) = recommended(&reports) {
            text.push_str(&format!(
                "recommended ({}): {}\n",
                r.component,
                r.action.as_deref().unwrap_or("-")
            ));
        }
        text
    };
    CliResult {
        exit_code: exit,
        stdout,
        stderr: String::new(),
        trace_event: trace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_parts() -> (CliRegistries, CliEnv, ParsedArgs) {
        (
            CliRegistries::embedded(),
            CliEnv::default(),
            parse_raw_args(&[]),
        )
    }

    /// A fixture probe used only to test report injection and rendering.
    struct FixtureLawPack(Health);

    impl ComponentProbe for FixtureLawPack {
        fn component(&self) -> &'static str {
            "law_pack"
        }
        fn probe(&self, _ctx: &ProbeContext<'_>) -> ComponentReport {
            ComponentReport::new("law_pack", self.0, "fixture", "fixture law pack")
                .fact("kats_passed", JsonValue::Str("12".to_owned()))
        }
    }

    #[test]
    fn probes_cover_the_twelve_components_in_order() {
        let names: Vec<_> = default_probes().iter().map(|p| p.component()).collect();
        assert_eq!(names, COMPONENTS);
    }

    #[test]
    fn law_pack_probe_checks_live_kats_without_promoting_unverified_editions() {
        let (regs, mut env, parsed) = ctx_parts();
        env.vars.insert("SOURCE_DATE_EPOCH".into(), "1796083200".into());
        let ctx = ProbeContext {
            regs: &regs,
            env: &env,
            parsed: &parsed,
        };
        let observed = LawPackProbe.probe(&ctx);
        assert_eq!(observed.health, Health::Degraded);
        assert_eq!(observed.state, "unverified_editions");
        assert!(observed.fallback.as_deref().unwrap().contains("Indeterminate"));
        let command = observed.command.as_ref().expect("law-source diagnostic command");
        assert_eq!(command.verb, "doctor");
        assert_eq!(command.argv, ["--component", "law_pack"]);
        let facts = observed.full();
        let facts = facts.get("facts").and_then(JsonValue::as_object).unwrap();
        assert_eq!(facts.get("verified_editions").and_then(JsonValue::as_str), Some("0"));
        assert_eq!(facts.get("kats_passed").and_then(JsonValue::as_str), Some("3"));
        assert_eq!(facts.get("coverage_complete"), Some(&JsonValue::Bool(true)));

        let mut probes = default_probes();
        let slot = probes
            .iter()
            .position(|p| p.component() == "law_pack")
            .unwrap();
        probes[slot] = Box::new(FixtureLawPack(Health::Healthy));
        let reports = run_probes(&probes, &ctx, Some(&["law_pack"]));
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].health, Health::Healthy);
        let data = doctor_data(&reports, true);
        let one = data
            .get("component")
            .and_then(JsonValue::as_object)
            .unwrap();
        assert_eq!(
            one.get("state").and_then(JsonValue::as_str),
            Some("fixture")
        );
        let facts = one.get("facts").and_then(JsonValue::as_object).unwrap();
        assert_eq!(
            facts.get("kats_passed").and_then(JsonValue::as_str),
            Some("12")
        );
        assert_eq!(data.get("recommended_action"), Some(&JsonValue::Null));
    }

    #[test]
    fn absent_and_inactive_components_are_never_healthy() {
        let (regs, env, parsed) = ctx_parts();
        let ctx = ProbeContext {
            regs: &regs,
            env: &env,
            parsed: &parsed,
        };
        let reports = run_probes(&default_probes(), &ctx, None);
        let by = |n: &str| reports.iter().find(|r| r.component == n).unwrap();
        let sealer = by("sealer");
        assert_eq!(
            (sealer.health, sealer.state.as_str()),
            (Health::Unhealthy, "absent")
        );
        assert_eq!(sealer.refusal_hint, Some(618));
        for (name, owner_fragment) in [
            ("authd", "plan unlock M2"),
            ("fa_bridge", "allow-M1"),
            ("mcp_sidecar", "FMT-MCPCALL-1"),
        ] {
            let r = by(name);
            assert_eq!(
                (r.health, r.state.as_str()),
                (Health::Degraded, "not_admitted"),
                "{name}"
            );
            assert!(
                r.owner.as_deref().unwrap().contains(owner_fragment),
                "{name}: {:?}",
                r.owner
            );
        }
        for name in [
            "mirrors",
            "law_pack",
            "edrs",
            "clock_anchor",
            "substrate",
            "separation",
        ] {
            assert_ne!(by(name).health, Health::Healthy, "{name}");
        }
        assert_eq!(
            by("pins").health,
            Health::Healthy,
            "{:?}",
            by("pins").detail
        );
        assert_eq!(
            by("registries").health,
            Health::Healthy,
            "{:?}",
            by("registries").detail
        );
        let data = doctor_data(&reports, false);
        assert_eq!(
            data.get("overall").and_then(JsonValue::as_str),
            Some("unhealthy")
        );
        let rec = data
            .get("recommended_action")
            .and_then(JsonValue::as_object)
            .unwrap();
        assert_eq!(
            rec.get("component").and_then(JsonValue::as_str),
            Some("sealer")
        );
        let fallbacks = data
            .get("fallbacks_active")
            .and_then(JsonValue::as_array)
            .unwrap();
        assert!(fallbacks.len() >= 9, "{fallbacks:?}");
    }

    #[test]
    fn substrate_checks_the_build_lock_runtime_id_and_toolchain() {
        let one = locked_packages(BUILT_CARGO_LOCK, "asupersync");
        assert_eq!(one.len(), 1);
        let doubled = format!(
            "{BUILT_CARGO_LOCK}\n[[package]]\nname = \"asupersync\"\nversion = \"0.6.0\"\nchecksum = \"00\"\n"
        );
        assert_eq!(locked_packages(&doubled, "asupersync").len(), 2);
        let (regs, env, parsed) = ctx_parts();
        let ctx = ProbeContext {
            regs: &regs,
            env: &env,
            parsed: &parsed,
        };
        let r = SubstrateProbe.probe(&ctx);
        assert_eq!(r.health, Health::Degraded, "{}", r.detail);
        assert_eq!(r.state, "closure_receipt_absent");
        assert!(r.owner.as_deref().unwrap().contains("BD-225"));
        assert!(
            r.facts
                .iter()
                .any(|(k, v)| *k == "real" && v.as_str() == Some("closed"))
        );
    }

    #[test]
    fn sealer_frames_match_fmt_sealer_1() {
        // RFC 3720 check value, as the sealer's own codec asserts.
        assert_eq!(crc32c(b"123456789"), 0xE306_9283);
        let req = sealer_health_request();
        assert_eq!(&req[..4], &8_u32.to_le_bytes());
        assert_eq!(&req[4..12], b"FDCR\x01\x00\x01\x08");
        assert_eq!(&req[12..], &crc32c(&req[4..12]).to_le_bytes());

        let reply = sealer_frame(&[0x03, 0x08, 0x01, 0x00]);
        let body = &reply[4..reply.len() - 4];
        let crc = u32::from_le_bytes(reply[reply.len() - 4..].try_into().unwrap());
        assert_eq!(
            decode_sealer_reply(body, crc),
            Ok(SealerAnswer::Health { version: 1 })
        );
        let mut refused = vec![0x03, 0x0A];
        refused.extend_from_slice(&618_u16.to_le_bytes());
        refused.push(7);
        refused.extend_from_slice(&0_u32.to_le_bytes());
        refused.extend_from_slice(&0_u32.to_le_bytes());
        let reply = sealer_frame(&refused);
        let body = &reply[4..reply.len() - 4];
        let crc = u32::from_le_bytes(reply[reply.len() - 4..].try_into().unwrap());
        assert_eq!(
            decode_sealer_reply(body, crc),
            Ok(SealerAnswer::Refused { code: 618, exit: 7 })
        );
        assert!(decode_sealer_reply(body, crc ^ 1).is_err());
    }

    #[test]
    fn a_configured_path_that_is_not_a_socket_is_unhealthy() {
        let (regs, mut env, parsed) = ctx_parts();
        env.vars.insert(
            "FDCARE_SEALER_SOCKET".to_owned(),
            concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml").to_owned(),
        );
        let ctx = ProbeContext {
            regs: &regs,
            env: &env,
            parsed: &parsed,
        };
        let r = SealerProbe.probe(&ctx);
        assert_eq!(
            (r.health, r.state.as_str()),
            (Health::Unhealthy, "not_a_socket")
        );
        env.vars.insert(
            "FDCARE_SEALER_SOCKET".to_owned(),
            "/nonexistent/fdcare-sealer/client.sock".to_owned(),
        );
        let ctx = ProbeContext {
            regs: &regs,
            env: &env,
            parsed: &parsed,
        };
        assert_eq!(SealerProbe.probe(&ctx).state, "unreachable");
    }
}
