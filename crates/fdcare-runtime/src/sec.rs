//! `GATE-AS-SEC-01` (R5 `INT-AS-SEC-001` (a)–(f)) capability, macaroon, plaintext-ATP,
//! I/O-denial, and `0.7.0` child-region service-inheritance assertions (plan §29.9, §35.2,
//! §39.2; `BD-023`).
//!
//! All six assertions run directly against the pinned `asupersync =0.7.0` runtime (zero
//! mocks or stubs). Service-token caveat helpers here govern runtime capability delegation
//! only; legal authority (authorizing agent, right of disposition, reserved acts) is NEVER
//! modeled as a runtime macaroon (plan §27, R5).
//!
//! # Assertion (a): `Cx<cap::None>` cannot reach gated APIs through `open_child_region`
//!
//! Verbatim copy of the `asupersync =0.7.0` (`src/cx/cx.rs`) `compile_fail` doctest
//! proving that opening a child region from `Cx<cap::None>` preserves the restricted
//! capability type and cannot escalate to spawn-gated APIs:
//!
//! ```compile_fail
//! use asupersync::{
//!     Cx,
//!     cx::{ChildRegionSpec, cap},
//! };
//!
//! async fn escalate(cx: &Cx<cap::None>) {
//!     let child = cx
//!         .open_child_region(ChildRegionSpec::inherit())
//!         .await
//!         .unwrap();
//!     let _ = child.cx().blocking_pool_handle();
//! }
//! ```
//!
//! Positive control for Assertion (a): the exact same call compiles when the opener
//! carries `SPAWN` (e.g., `ProcessCaps`, which has `<1,1,0,1,0>` — zero `RANDOM`):
//!
//! ```no_run
//! use asupersync::{Cx, cx::ChildRegionSpec};
//! use fdcare_runtime::regions::ProcessCaps;
//!
//! async fn permitted_open_child(cx: &Cx<ProcessCaps>) {
//!     let child = cx
//!         .open_child_region(ChildRegionSpec::inherit())
//!         .await
//!         .unwrap();
//!     let _ = child.cx().blocking_pool_handle();
//! }
//! ```
//!
//! # Extra r1 compile-time monotonicity guard: child `CapSet` cannot widen parent
//!
//! ```compile_fail
//! use asupersync::cx::Cx;
//! use fdcare_runtime::regions::{ComputeCaps, ProcessCaps};
//!
//! fn try_widen_compute_to_process(cx: &Cx<ComputeCaps>) -> Cx<ProcessCaps> {
//!     cx.restrict::<ProcessCaps>()
//! }
//! ```

use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use asupersync::atp::cache::trust::TrustPolicy;
use asupersync::atp::cache::{AtpCache, CacheConfig, CacheError, CacheKey};
use asupersync::cx::cap::CapSet;
use asupersync::cx::macaroon::{Caveat, MacaroonSignature};
use asupersync::cx::{
    CaveatPredicate, ChildRegionError, ChildRegionSpec, Cx, IoCapabilityDenied, MacaroonKeyRing,
    MacaroonToken, VerificationContext, VerificationError,
};
use asupersync::evidence_sink::CollectorSink;
use asupersync::fs::File;
use asupersync::net::TcpStream;
use asupersync::net::atp::protocol::AtpError;
use asupersync::net::atp::sdk::bonded::BondedTransfer;
use asupersync::security::{AUTH_KEY_SIZE, AuthKey};
use asupersync::types::{Outcome, RegionId, SystemPressure};

use fdcare_core::ids::Digest32;

use crate::guards::{
    PINNED_ASUPERSYNC_VERSION, RuntimeRefusal, RuntimeTraceEvent, RuntimeTraceSink,
    push_json_escaped,
};
use crate::regions::{
    ChildRegionContext, ComputeCaps, NoRandomCap, OperationsCaps, ProcessCaps, RegionNodeSpec,
    RegionTreeSpec, ServiceHandles, assert_valid_region_cap, build_in_process_runtime,
    close_runtime_root_checked,
};

// ============================================================================
// Constants & Capability Types
// ============================================================================

/// Expected child-region service inheritance at `asupersync =0.7.0` (`INV-CX-5`, `UA-AS-1`).
///
/// At `0.7.0` (`d6364ac47`), `Cx::open_child_region` retains only `RemoteCap` and the
/// blocking pool while silently dropping scoped registry, `IoCap`, evidence sink, macaroon,
/// shared HTTP client, and pressure override. Upstream commit `bafdd9972` (2026-11-23,
/// unreleased at `0.7.0`) changes this behavior.
///
/// `GATE-AS-SEC-01(f)` asserts inheritance is **ABSENT** (`false`) at `0.7.0` and fails
/// loudly if inheritance appears, forcing a deliberate update during `GATE-PIN-BUMP`.
pub const EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN: bool = false;

/// Upstream commit that introduces child-region service inheritance (not in `0.7.0`).
pub const CHILD_INHERITANCE_FLIP_COMMIT: &str = "bafdd9972";

/// Scoring region capability set (`<0,1,0,0,0>`: virtual `TIME` only; zero `IO`, zero `RANDOM`).
///
/// Gym scoring regions never possess `IO`, so disk and network exfiltration attempts
/// through `File::open` and `TcpStream::connect` refuse with `IoCapabilityDenied` `[ASUP-E009]`.
pub type ScoringCaps = CapSet<false, true, false, false, false>;

// Static compile-time proof that ScoringCaps is a monotone subset of ProcessCaps with zero RANDOM.
const _: () = {
    assert_valid_region_cap::<ScoringCaps>();
};

/// Fixed probe payload and its SHA-256 hex digest for `asupersync::atp::cache::AtpCache`
/// shared-cache plaintext-refusal verification (no `sha2` dependency required in `fdcare-runtime`).
const ATP_CACHE_PROBE_BYTES: &[u8] = b"fdcare-atp-plaintext-probe";
const ATP_CACHE_PROBE_SHA256: &str =
    "df93cf66800d0d5e652f514d515e95e637fb74b35c5d92ae6b7b13945d95f541";

const DEFAULT_DRAIN_BOUND: Duration = Duration::from_secs(5);

// ============================================================================
// Assertion Identifiers & Verdict / Receipt Types
// ============================================================================

/// The six normative R5 `INT-AS-SEC-001` assertions defining `GATE-AS-SEC-01`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SecAssertionId {
    /// `(a)` `Cx<cap::None>` cannot reach gated APIs through `open_child_region` (`compile_fail` + runtime).
    A,
    /// `(b)` Macaroon zero-signature regression (`MacaroonKeyRing` + `MacaroonToken`).
    B,
    /// `(c)` Mint & verification refuse legacy third-party caveats (`FDCARE-REF-519`, exit `7`, `INV-CX-7`).
    C,
    /// `(d)` Plaintext ATP refused off loopback (+ ATP SDK auth fail-closed & shared-cache plaintext refusal).
    D,
    /// `(e)` Kernel (`ComputeRegion`) and scoring (`ScoringCaps`) regions get `IoCapabilityDenied` `[ASUP-E009]`
    /// on `File::open` and `TcpStream::connect`.
    E,
    /// `(f)` Child-region service inheritance asserted ABSENT at `asupersync =0.7.0` (`INV-CX-5`, `UA-AS-1`).
    F,
}

impl SecAssertionId {
    /// All six assertions in canonical `(a)`–`(f)` order.
    pub const ALL: [Self; 6] = [Self::A, Self::B, Self::C, Self::D, Self::E, Self::F];

    /// Canonical R5 identifier (`INT-AS-SEC-001(a)` .. `INT-AS-SEC-001(f)`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::A => "INT-AS-SEC-001(a)",
            Self::B => "INT-AS-SEC-001(b)",
            Self::C => "INT-AS-SEC-001(c)",
            Self::D => "INT-AS-SEC-001(d)",
            Self::E => "INT-AS-SEC-001(e)",
            Self::F => "INT-AS-SEC-001(f)",
        }
    }

    /// Short letter code (`"a"` .. `"f"`).
    #[must_use]
    pub const fn short_code(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::C => "c",
            Self::D => "d",
            Self::E => "e",
            Self::F => "f",
        }
    }

    /// Human-readable assertion title matching R5 `INT-AS-SEC-001`.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::A => "Cx<cap::None> open_child_region capability confinement",
            Self::B => "Macaroon zero-signature regression",
            Self::C => "Legacy third-party caveat refused at mint (519)",
            Self::D => "Plaintext ATP refused off loopback",
            Self::E => "IoCapabilityDenied [ASUP-E009] in kernel and scoring regions",
            Self::F => "No child-region service inheritance at asupersync 0.7.0",
        }
    }
}

/// Deterministic, non-PII verdict for one `GATE-AS-SEC-01` assertion.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SecAssertionVerdict {
    pub assertion: SecAssertionId,
    pub passed: bool,
    pub positive_control_ok: bool,
    pub negative_control_ok: bool,
    pub region_ids: Vec<String>,
    pub refusal_code: Option<u16>,
    pub digest: Digest32,
    pub detail: String,
}

impl SecAssertionVerdict {
    fn build(
        assertion: SecAssertionId,
        positive_control_ok: bool,
        negative_control_ok: bool,
        region_ids: Vec<String>,
        refusal_code: Option<u16>,
        detail: String,
    ) -> Self {
        let passed = positive_control_ok && negative_control_ok;
        let mut preimage = Vec::with_capacity(128 + detail.len());
        preimage.extend_from_slice(b"GATE-AS-SEC-01-VERDICT-V1\0");
        preimage.extend_from_slice(PINNED_ASUPERSYNC_VERSION.as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(assertion.as_str().as_bytes());
        preimage.push(0);
        preimage.push(u8::from(passed));
        preimage.push(u8::from(positive_control_ok));
        preimage.push(u8::from(negative_control_ok));
        if let Some(code) = refusal_code {
            preimage.extend_from_slice(&code.to_le_bytes());
        }
        for rid in &region_ids {
            preimage.push(0);
            preimage.extend_from_slice(rid.as_bytes());
        }
        preimage.push(0);
        preimage.extend_from_slice(detail.as_bytes());
        let digest = Digest32::blake3(&preimage);

        Self {
            assertion,
            passed,
            positive_control_ok,
            negative_control_ok,
            region_ids,
            refusal_code,
            digest,
            detail,
        }
    }

    /// Render as one deterministic JSONL line (zero personal data).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(320);
        out.push_str("{\"event\":\"sec_assertion_verdict\",\"gate_id\":\"GATE-AS-SEC-01\",\"assertion\":\"");
        push_json_escaped(&mut out, self.assertion.as_str());
        out.push_str("\",\"short\":\"");
        push_json_escaped(&mut out, self.assertion.short_code());
        out.push_str("\",\"title\":\"");
        push_json_escaped(&mut out, self.assertion.title());
        out.push_str("\",\"passed\":");
        out.push_str(if self.passed { "true" } else { "false" });
        out.push_str(",\"positive_control_ok\":");
        out.push_str(if self.positive_control_ok {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"negative_control_ok\":");
        out.push_str(if self.negative_control_ok {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"region_ids\":[");
        for (i, rid) in self.region_ids.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push('"');
            push_json_escaped(&mut out, rid);
            out.push('"');
        }
        out.push_str("],\"refusal_code\":");
        match self.refusal_code {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"digest\":\"");
        out.push_str(&self.digest.to_hex());
        out.push_str("\",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Machine-checkable receipt for `GATE-AS-SEC-01` (`e2e:as-sec`, `GATE-PIN-BUMP`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateAsSec01Receipt {
    pub gate_id: &'static str,
    pub version: u32,
    pub asupersync_pin: &'static str,
    pub expected_child_service_inheritance: bool,
    pub effect_class: &'static str,
    pub outcome: &'static str,
    pub command: String,
    pub arithmetic: String,
    pub verdicts: Vec<SecAssertionVerdict>,
    pub receipt_digest: Digest32,
}

impl GateAsSec01Receipt {
    /// Render all trace events, per-assertion verdicts, and the closing gate summary as JSONL.
    #[must_use]
    pub fn to_jsonl(&self, trace_events: &[RuntimeTraceEvent]) -> String {
        let mut lines = Vec::with_capacity(trace_events.len() + self.verdicts.len() + 1);
        for ev in trace_events {
            lines.push(ev.to_jsonl());
        }
        for verdict in &self.verdicts {
            lines.push(verdict.to_jsonl());
        }
        let mut summary = String::with_capacity(384);
        summary.push_str("{\"event\":\"gate_receipt\",\"gate_id\":\"");
        push_json_escaped(&mut summary, self.gate_id);
        summary.push_str("\",\"version\":");
        summary.push_str(&self.version.to_string());
        summary.push_str(",\"asupersync_pin\":\"");
        push_json_escaped(&mut summary, self.asupersync_pin);
        summary.push_str("\",\"expected_child_service_inheritance\":");
        summary.push_str(if self.expected_child_service_inheritance {
            "true"
        } else {
            "false"
        });
        summary.push_str(",\"effect_class\":\"");
        push_json_escaped(&mut summary, self.effect_class);
        summary.push_str("\",\"outcome\":\"");
        push_json_escaped(&mut summary, self.outcome);
        summary.push_str("\",\"command\":\"");
        push_json_escaped(&mut summary, &self.command);
        summary.push_str("\",\"arithmetic\":\"");
        push_json_escaped(&mut summary, &self.arithmetic);
        summary.push_str("\",\"receipt_digest\":\"");
        summary.push_str(&self.receipt_digest.to_hex());
        summary.push_str("\"}");
        lines.push(summary);
        lines.join("\n")
    }
}

// ============================================================================
// Service-Token Caveat Minting & Verification (INV-CX-7, FDCARE-REF-519)
// ============================================================================

/// Caveat specification for FDC runtime service macaroons.
///
/// Runtime macaroons authorize internal service capabilities only — legal authority
/// (authorizing agent, right of disposition, reserved acts) is NEVER modeled as a
/// macaroon (`INV-P8`, plan §27, R5).
#[derive(Clone, Debug)]
pub enum ServiceCaveatSpec {
    /// First-party predicate caveat (always permitted).
    FirstParty(CaveatPredicate),
    /// Native XChaCha20-Poly1305 authenticated third-party caveat (`asupersync >= 0.6.0`).
    ProtectedThirdParty {
        location: String,
        identifier: String,
        caveat_key: AuthKey,
        nonce: [u8; 24],
    },
    /// Legacy XOR-encrypted third-party caveat (vulnerable to prefix-signature recovery
    /// and stripping by the third party) — **ALWAYS REFUSED** with `FDCARE-REF-519`
    /// (`LegacyCaveatRefused`, exit `7`, `INV-CX-7`).
    LegacyThirdParty {
        location: String,
        identifier: String,
    },
}

/// Outcome error for [`verify_service_macaroon`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MacaroonCheckError {
    /// Runtime security policy refusal (e.g., `FDCARE-REF-519 LegacyCaveatRefused`).
    Refusal(RuntimeRefusal),
    /// Cryptographic or predicate verification failure from `asupersync`.
    Verification(VerificationError),
}

impl fmt::Display for MacaroonCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refusal(r) => write!(f, "{r}"),
            Self::Verification(v) => write!(f, "macaroon verification failed: {v}"),
        }
    }
}

impl std::error::Error for MacaroonCheckError {}

/// Mint a runtime service macaroon applying only permitted caveats (`INV-CX-7`).
///
/// Permits [`ServiceCaveatSpec::FirstParty`] and [`ServiceCaveatSpec::ProtectedThirdParty`]
/// (XChaCha20-Poly1305 native profile). Refuses [`ServiceCaveatSpec::LegacyThirdParty`] at
/// mint with `FDCARE-REF-519` (`LegacyCaveatRefused`, exit `7`, fix `"protected delegation"`).
pub fn mint_service_macaroon(
    root_key: &AuthKey,
    identifier: &str,
    location: &str,
    caveats: &[ServiceCaveatSpec],
    sink: &mut dyn RuntimeTraceSink,
) -> Result<MacaroonToken, RuntimeRefusal> {
    let mut token = MacaroonToken::mint(root_key, identifier, location);

    for (idx, caveat) in caveats.iter().enumerate() {
        match caveat {
            ServiceCaveatSpec::FirstParty(pred) => {
                token = token.try_add_caveat(pred.clone()).map_err(|err| {
                    RuntimeRefusal::LegacyCaveatRefused {
                        detail: format!("first-party caveat[{idx}] wire check failed: {err}"),
                    }
                })?;
            }
            ServiceCaveatSpec::ProtectedThirdParty {
                location: tp_loc,
                identifier: tp_id,
                caveat_key,
                nonce,
            } => {
                token = token
                    .add_protected_third_party_caveat(tp_loc, tp_id, caveat_key, *nonce)
                    .map_err(|err| RuntimeRefusal::LegacyCaveatRefused {
                        detail: format!("protected third-party caveat[{idx}] failed: {err}"),
                    })?;
            }
            ServiceCaveatSpec::LegacyThirdParty {
                location: tp_loc,
                identifier: tp_id,
            } => {
                let err = RuntimeRefusal::LegacyCaveatRefused {
                    detail: format!(
                        "legacy XOR third-party caveat[{idx}] (location='{tp_loc}', id='{tp_id}') refused at mint (INV-CX-7)"
                    ),
                };
                sink.emit(RuntimeTraceEvent {
                    event: "macaroon_mint_refused",
                    component: "fdcare-runtime::sec",
                    id: identifier.to_owned(),
                    digest: None,
                    refusal_code: Some(err.code()),
                    exit_code: Some(err.exit_code()),
                    detail: err.to_string(),
                });
                return Err(err);
            }
        }
    }

    let token_digest = Digest32::blake3(&token.replay_key());
    sink.emit(RuntimeTraceEvent {
        event: "macaroon_minted",
        component: "fdcare-runtime::sec",
        id: identifier.to_owned(),
        digest: Some(token_digest),
        refusal_code: None,
        exit_code: None,
        detail: format!("caveats={}", token.caveat_count()),
    });
    Ok(token)
}

/// Fixed byte length of a legacy XOR-padded third-party caveat VID.
const LEGACY_XOR_VID_LEN: usize = AUTH_KEY_SIZE;

/// Returns `true` if `token` (or any discharge in `discharges`) carries a legacy 32-byte
/// XOR third-party caveat VID (instead of the native protected XChaCha20-Poly1305 envelope).
#[must_use]
pub fn has_legacy_third_party_caveat(token: &MacaroonToken, discharges: &[MacaroonToken]) -> bool {
    let token_has_legacy = |tok: &MacaroonToken| {
        tok.caveats().iter().any(|c| match c {
            Caveat::FirstParty { .. } => false,
            Caveat::ThirdParty { vid, .. } => matches!(vid.len(), LEGACY_XOR_VID_LEN),
        })
    };
    token_has_legacy(token) || discharges.iter().any(token_has_legacy)
}

/// Verify a runtime service macaroon under the strict native protected profile (`INV-CX-7`).
///
/// Rejects:
/// 1. Any legacy XOR third-party caveat with `FDCARE-REF-519` (`LegacyCaveatRefused`, exit `7`).
/// 2. Any zero-signature, tampered, unbound, or unsatisfied token via `asupersync`'s
///    [`MacaroonToken::verify_with_protected_discharges_for_identifier`].
pub fn verify_service_macaroon(
    token: &MacaroonToken,
    root_key: &AuthKey,
    expected_identifier: &str,
    context: &VerificationContext,
    discharges: &[MacaroonToken],
    sink: &mut dyn RuntimeTraceSink,
) -> Result<(), MacaroonCheckError> {
    if has_legacy_third_party_caveat(token, discharges) {
        let err = RuntimeRefusal::LegacyCaveatRefused {
            detail: format!(
                "token '{expected_identifier}' or discharge carries a legacy 32-byte XOR third-party caveat (INV-CX-7)"
            ),
        };
        sink.emit(RuntimeTraceEvent {
            event: "macaroon_verify_refused",
            component: "fdcare-runtime::sec",
            id: expected_identifier.to_owned(),
            digest: Some(Digest32::blake3(&token.replay_key())),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(MacaroonCheckError::Refusal(err));
    }

    token
        .verify_with_protected_discharges_for_identifier(
            root_key,
            expected_identifier,
            context,
            discharges,
        )
        .map_err(|verr| {
            sink.emit(RuntimeTraceEvent {
                event: "macaroon_verify_failed",
                component: "fdcare-runtime::sec",
                id: expected_identifier.to_owned(),
                digest: Some(Digest32::blake3(&token.replay_key())),
                refusal_code: None,
                exit_code: None,
                detail: verr.to_string(),
            });
            MacaroonCheckError::Verification(verr)
        })
}

// ============================================================================
// Plaintext ATP Off-Loopback Transport Guard (Assertion (d))
// ============================================================================

/// Direction of an ATP transport endpoint check.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AtpDirection {
    Send,
    Serve,
}

impl AtpDirection {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Send => "send",
            Self::Serve => "serve",
        }
    }
}

/// Transport security posture for an ATP transfer request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AtpTransportSecurity {
    /// Plaintext, unauthenticated ATP-over-TCP (permitted strictly on loopback only).
    PlaintextTcp,
    /// Authenticated and encrypted transport (e.g., QUIC/TLS 1.3 or symbol-authenticated).
    AuthenticatedEncrypted,
}

/// Refusal returned when plaintext ATP is attempted off loopback.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AtpPolicyError {
    PlaintextOffLoopbackRefused {
        direction: AtpDirection,
        addr: SocketAddr,
        detail: String,
    },
}

impl fmt::Display for AtpPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlaintextOffLoopbackRefused {
                direction,
                addr,
                detail,
            } => write!(
                f,
                "atp_plaintext_refused ({} {addr}): {detail}",
                direction.as_str()
            ),
        }
    }
}

impl std::error::Error for AtpPolicyError {}

/// Returns `true` iff `ip` is strictly a loopback address (including IPv4-mapped IPv6
/// loopback `::ffff:127.0.0.0/104`, while rejecting unspecified `0.0.0.0` / `::` and
/// every routable or RFC-1918/RFC-5737 address).
#[must_use]
pub const fn is_strict_loopback_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback(),
        IpAddr::V6(v6) => {
            if v6.is_loopback() {
                true
            } else if let Some(mapped) = v6.to_ipv4_mapped() {
                mapped.is_loopback()
            } else {
                false
            }
        }
    }
}

/// Enforce the `asupersync >= 0.6.0` ATP plaintext-off-loopback refusal invariant in FDC.
///
/// Mirrors `asupersync`'s `atp_plaintext_refused` gate (`!addr.ip().is_loopback()`) with
/// zero `--allow-plaintext` escape hatch in FDC runtime paths.
pub fn check_atp_transport_policy(
    direction: AtpDirection,
    addr: SocketAddr,
    security: AtpTransportSecurity,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<(), AtpPolicyError> {
    if security == AtpTransportSecurity::PlaintextTcp && !is_strict_loopback_ip(addr.ip()) {
        let err = AtpPolicyError::PlaintextOffLoopbackRefused {
            direction,
            addr,
            detail: "ATP refuses plaintext, unauthenticated transfer off loopback".to_owned(),
        };
        sink.emit(RuntimeTraceEvent {
            event: "atp_plaintext_refused",
            component: "fdcare-runtime::sec",
            id: format!("atp:{}:{addr}", direction.as_str()),
            digest: Some(Digest32::blake3(
                format!("atp-refused:{}:{addr}", direction.as_str()).as_bytes(),
            )),
            refusal_code: None,
            exit_code: None,
            detail: err.to_string(),
        });
        return Err(err);
    }

    sink.emit(RuntimeTraceEvent {
        event: "atp_transport_admitted",
        component: "fdcare-runtime::sec",
        id: format!("atp:{}:{addr}", direction.as_str()),
        digest: Some(Digest32::blake3(
            format!("atp-admitted:{}:{addr}:{security:?}", direction.as_str()).as_bytes(),
        )),
        refusal_code: None,
        exit_code: None,
        detail: format!("security={security:?} loopback={}", is_strict_loopback_ip(addr.ip())),
    });
    Ok(())
}

// ============================================================================
// I/O Capability Denial Inspector (`IoCapabilityDenied` `[ASUP-E009]`)
// ============================================================================

/// Returns the inner `asupersync::cx::IoCapabilityDenied` when `err` is an `[ASUP-E009]`
/// `PermissionDenied` refusal from the ambient I/O capability gate.
#[must_use]
pub fn extract_io_capability_denied(err: &io::Error) -> Option<&IoCapabilityDenied> {
    if err.kind() != io::ErrorKind::PermissionDenied {
        return None;
    }
    let denied = err.get_ref()?.downcast_ref::<IoCapabilityDenied>()?;
    if !denied.to_string().contains("[ASUP-E009]") {
        return None;
    }
    Some(denied)
}

// ============================================================================
// Six Normative Assertions: INT-AS-SEC-001 (a)–(f)
// ============================================================================

/// Assertion `(a)`: `Cx<cap::None>` cannot reach gated APIs through `open_child_region`.
///
/// The compile-time proof lives in this module's `compile_fail` doctest (executed by
/// `cargo test -p fdcare-runtime --doc`). This function executes the live runtime
/// positive control (`ProcessCaps` opens and closes a child region and reaches
/// `blocking_pool_handle`) and runtime negative control (a `CapMask::none()` context
/// calling `open_child_region` fails closed with `ChildRegionError::RuntimeUnavailable`).
pub fn assert_sec_a(sink: &mut dyn RuntimeTraceSink) -> Result<SecAssertionVerdict, RuntimeRefusal> {
    let runtime = build_in_process_runtime()?;
    let (pos_ok, neg_ok, region_ids, detail) = runtime.block_on(async {
        let root_cx = Cx::current().expect("runtime root Cx must be installed in block_on");
        let root_rid = format!("{:?}", root_cx.region_id());

        // Positive control: ProcessCaps (<1,1,0,1,0>) opens a real child region and reaches
        // the spawn-gated `blocking_pool_handle` API cleanly.
        let proc_cx: Cx<ProcessCaps> = root_cx.restrict::<ProcessCaps>();
        let child = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("ProcessCaps open_child_region positive control must succeed");
        let child_rid = format!("{:?}", child.region_id());
        let _pool_handle = child.cx().blocking_pool_handle();
        let pos_ok = child.region_id() != root_cx.region_id();
        child
            .close()
            .await
            .expect("positive-control child region must close to quiescence");

        // Negative control (runtime complement to the compile_fail doctest):
        // Under a Cx restricted to `cap::None` (CapMask::none()), `open_child_region`
        // fails closed with `ChildRegionError::RuntimeUnavailable`.
        let none_cx: Cx<asupersync::cx::cap::None> = root_cx.restrict::<asupersync::cx::cap::None>();
        let neg_result = none_cx
            .with_ambient(async {
                let ambient = Cx::current().expect("restricted ambient Cx installed");
                ambient.open_child_region(ChildRegionSpec::inherit()).await
            })
            .await;
        let neg_ok = matches!(neg_result, Err(ChildRegionError::RuntimeUnavailable));

        let detail = format!(
            "compile_fail_doctest=present, positive_open_child={pos_ok}, negative_none_refused={neg_ok}"
        );
        (pos_ok, neg_ok, vec![root_rid, child_rid], detail)
    });

    close_runtime_root_checked(&runtime, DEFAULT_DRAIN_BOUND, "sec_a_root", sink)?;
    let verdict = SecAssertionVerdict::build(
        SecAssertionId::A,
        pos_ok,
        neg_ok,
        region_ids,
        None,
        detail,
    );
    emit_verdict_trace(sink, &verdict);
    Ok(verdict)
}

/// Assertion `(b)`: Macaroon zero-signature regression (`43aca3a0d` + token forgery).
///
/// Exercises both real `asupersync 0.7.0` surfaces:
/// 1. `MacaroonKeyRing` with `retired == None` (both initial and post-`retire()`) accepts
///    the active signature (positive control) and rejects `[0u8; 32]` (negative control).
/// 2. `MacaroonToken` validly minted/attenuated passes `verify_signature` and
///    `verify_for_identifier` (positive control), while overwriting its trailing 32-byte
///    signature with `[0u8; 32]` and deserializing via `from_binary` fails both checks
///    with `VerificationError::InvalidSignature` (negative control).
pub fn assert_sec_b(sink: &mut dyn RuntimeTraceSink) -> SecAssertionVerdict {
    let root_key = AuthKey::from_seed(0xFDC0_23B0_0001);
    let expected_id = "svc:fdcare-runtime:sec-b";
    let token = MacaroonToken::mint(&root_key, expected_id, "fdcare://runtime")
        .add_caveat(CaveatPredicate::RegionScope(42))
        .add_caveat(CaveatPredicate::TimeBefore(10_000));
    let ctx = VerificationContext::new().with_region(42).with_time(5_000);

    // Positive controls: valid token & active keyring signature verify.
    let valid_sig_ok = token.verify_signature(&root_key);
    let valid_full_ok = token
        .verify_for_identifier(&root_key, expected_id, &ctx)
        .is_ok();
    let mut ring = MacaroonKeyRing::new(*token.signature());
    let ring_active_ok = ring.verify(token.signature());
    let pos_ok = valid_sig_ok && valid_full_ok && ring_active_ok;

    // Negative control 1 (commit 43aca3a0d): zero signature against KeyRing with no retired key.
    let zero_sig = MacaroonSignature::from_bytes([0u8; AUTH_KEY_SIZE]);
    let ring_rejects_zero_initial = !ring.verify(&zero_sig);
    let next_token = MacaroonToken::mint(&root_key, "svc:fdcare-runtime:sec-b:v2", "fdcare://runtime");
    ring.rotate(*next_token.signature());
    ring.retire();
    let ring_rejects_zero_after_retire = !ring.verify(&zero_sig);

    // Negative control 2: deserialized MacaroonToken carrying an all-zero 32-byte signature.
    let mut raw = token.to_binary();
    let sig_start = raw.len().saturating_sub(AUTH_KEY_SIZE);
    for b in &mut raw[sig_start..] {
        *b = 0;
    }
    let forged = MacaroonToken::from_binary(&raw)
        .expect("binary macaroon with zeroed signature must deserialize to test verifier");
    let forged_or_fold = forged
        .signature()
        .as_bytes()
        .iter()
        .fold(0u8, |acc, &b| acc | b);
    let forged_is_all_zero = forged_or_fold == 0;
    let forged_sig_rejected = !forged.verify_signature(&root_key);
    let forged_full_rejected = matches!(
        forged.verify_for_identifier(&root_key, expected_id, &ctx),
        Err(VerificationError::InvalidSignature)
    );
    let neg_ok = ring_rejects_zero_initial
        && ring_rejects_zero_after_retire
        && forged_is_all_zero
        && forged_sig_rejected
        && forged_full_rejected;

    let detail = format!(
        "valid_token={valid_full_ok}, ring_active={ring_active_ok}, ring_zero_initial_rejected={ring_rejects_zero_initial}, ring_zero_post_retire_rejected={ring_rejects_zero_after_retire}, forged_zero_token_rejected={forged_full_rejected}"
    );
    let verdict = SecAssertionVerdict::build(
        SecAssertionId::B,
        pos_ok,
        neg_ok,
        vec!["MacaroonKeyRing".to_owned(), "RegionScope(42)".to_owned()],
        None,
        detail,
    );
    emit_verdict_trace(sink, &verdict);
    verdict
}

/// Assertion `(c)`: Mint & verification refuse legacy third-party caveats (`FDCARE-REF-519`,
/// exit `7`, `INV-CX-7`); first-party caveats and native protected third-party caveats pass.
pub fn assert_sec_c(sink: &mut dyn RuntimeTraceSink) -> SecAssertionVerdict {
    let root_key = AuthKey::from_seed(0xFDC0_23C0_0001);
    let tp_key = AuthKey::from_seed(0xFDC0_23C0_0002);
    let id_fp = "svc:fdcare-runtime:sec-c:first-party";
    let id_prot = "svc:fdcare-runtime:sec-c:protected";
    let id_legacy = "svc:fdcare-runtime:sec-c:legacy";
    let ctx = VerificationContext::new().with_region(7).with_time(1_000);

    // Positive control 1: first-party caveats only.
    let fp_res = mint_service_macaroon(
        &root_key,
        id_fp,
        "fdcare://runtime",
        &[
            ServiceCaveatSpec::FirstParty(CaveatPredicate::RegionScope(7)),
            ServiceCaveatSpec::FirstParty(CaveatPredicate::TimeBefore(2_000)),
        ],
        sink,
    );
    let fp_ok = fp_res
        .as_ref()
        .is_ok_and(|tok| verify_service_macaroon(tok, &root_key, id_fp, &ctx, &[], sink).is_ok());

    // Positive control 2: native protected third-party caveat (XChaCha20-Poly1305) + bound discharge.
    let nonce = [0xA5u8; 24];
    let prot_res = mint_service_macaroon(
        &root_key,
        id_prot,
        "fdcare://runtime",
        &[
            ServiceCaveatSpec::FirstParty(CaveatPredicate::RegionScope(7)),
            ServiceCaveatSpec::ProtectedThirdParty {
                location: "fdcare://discharge".to_owned(),
                identifier: "discharge:sec-c-prot".to_owned(),
                caveat_key: tp_key.clone(),
                nonce,
            },
        ],
        sink,
    );
    let prot_ok = prot_res.as_ref().is_ok_and(|tok| {
        let discharge = MacaroonToken::mint(&tp_key, "discharge:sec-c-prot", "fdcare://discharge");
        let Ok(bound) = tok.bind_for_request(&discharge) else {
            return false;
        };
        verify_service_macaroon(tok, &root_key, id_prot, &ctx, &[bound], sink).is_ok()
    });
    let pos_ok = fp_ok && prot_ok;

    // Negative control 1: minting a legacy third-party caveat refuses 519 (exit 7).
    let legacy_mint_err = mint_service_macaroon(
        &root_key,
        id_legacy,
        "fdcare://runtime",
        &[ServiceCaveatSpec::LegacyThirdParty {
            location: "fdcare://legacy-tp".to_owned(),
            identifier: "discharge:legacy-xor".to_owned(),
        }],
        sink,
    )
    .err();
    let mint_refused_519 = legacy_mint_err.as_ref().is_some_and(|e| {
        e.code() == 519 && e.exit_code() == 7 && e.fix() == "protected delegation"
    });

    // Negative control 2: direct bypass using `add_third_party_caveat` is ALSO refused by BOTH
    // FDC's verifier (519) AND asupersync's `verify_with_protected_discharges_for_identifier`.
    let raw_legacy = MacaroonToken::mint(&root_key, id_legacy, "fdcare://runtime")
        .add_third_party_caveat("fdcare://legacy-tp", "discharge:legacy-xor", &tp_key);
    let raw_discharge = MacaroonToken::mint(&tp_key, "discharge:legacy-xor", "fdcare://legacy-tp");
    let raw_bound = raw_legacy
        .bind_for_request(&raw_discharge)
        .expect("binding fresh discharge succeeds");
    let fdc_verify_refused_519 = matches!(
        verify_service_macaroon(
            &raw_legacy,
            &root_key,
            id_legacy,
            &ctx,
            std::slice::from_ref(&raw_bound),
            sink,
        ),
        Err(MacaroonCheckError::Refusal(ref r)) if r.code() == 519 && r.exit_code() == 7
    );
    let asup_protected_refused = matches!(
        raw_legacy.verify_with_protected_discharges_for_identifier(
            &root_key,
            id_legacy,
            &ctx,
            &[raw_bound],
        ),
        Err(VerificationError::InvalidSignature)
    );
    let neg_ok = mint_refused_519 && fdc_verify_refused_519 && asup_protected_refused;

    let detail = format!(
        "first_party_ok={fp_ok}, protected_tp_ok={prot_ok}, mint_legacy_519={mint_refused_519}, verify_legacy_519={fdc_verify_refused_519}, asupersync_protected_profile_refused={asup_protected_refused}"
    );
    let verdict = SecAssertionVerdict::build(
        SecAssertionId::C,
        pos_ok,
        neg_ok,
        vec!["RegionScope(7)".to_owned()],
        Some(519),
        detail,
    );
    emit_verdict_trace(sink, &verdict);
    verdict
}

/// Assertion `(d)`: Plaintext ATP is refused off loopback.
///
/// Exercises three real layers:
/// 1. FDC runtime ATP endpoint gate (`check_atp_transport_policy`): refuses `PlaintextTcp`
///    for `Send` and `Serve` on non-loopback IPv4, IPv6, unspecified, and IPv4-mapped
///    addresses; admits loopback (`127.0.0.1`, `[::1]`) and `AuthenticatedEncrypted`.
/// 2. Real `asupersync::net::atp::sdk::bonded::BondedTransfer`: an unauthenticated
///    off-loopback `donate` fails closed with `Outcome::Err(AtpError::Auth(_))`.
/// 3. Real `asupersync::atp::cache::AtpCache`: `CacheConfig::default().allow_plaintext_shared`
///    is `false`, `TrustPolicy::shared()` refuses plaintext `put` (`CacheError::TrustViolation`),
///    and `TrustPolicy::local()` admits local loopback/private content (positive control).
pub fn assert_sec_d(sink: &mut dyn RuntimeTraceSink) -> Result<SecAssertionVerdict, RuntimeRefusal> {
    // 1. Transport policy negative controls (non-loopback plaintext refused).
    let non_loopback_addrs = [
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 10)), 9443),
        SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 9443),
        SocketAddr::new(IpAddr::V6(Ipv6Addr::new(0x2001, 0x0db8, 0, 0, 0, 0, 0, 1)), 9443),
        SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 9443),
        SocketAddr::new(
            IpAddr::V6(Ipv4Addr::new(198, 51, 100, 10).to_ipv6_mapped()),
            9443,
        ),
    ];
    let policy_neg_ok = non_loopback_addrs.iter().all(|&addr| {
        check_atp_transport_policy(AtpDirection::Send, addr, AtpTransportSecurity::PlaintextTcp, sink)
            .is_err()
            && check_atp_transport_policy(
                AtpDirection::Serve,
                addr,
                AtpTransportSecurity::PlaintextTcp,
                sink,
            )
            .is_err()
    });

    // Transport policy positive controls (loopback OR authenticated/encrypted admitted).
    let loopback_v4 = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 9443);
    let loopback_v6 = SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 9443);
    let remote_v4 = non_loopback_addrs[0];
    let policy_pos_ok = check_atp_transport_policy(
        AtpDirection::Send,
        loopback_v4,
        AtpTransportSecurity::PlaintextTcp,
        sink,
    )
    .is_ok()
        && check_atp_transport_policy(
            AtpDirection::Serve,
            loopback_v6,
            AtpTransportSecurity::PlaintextTcp,
            sink,
        )
        .is_ok()
        && check_atp_transport_policy(
            AtpDirection::Send,
            remote_v4,
            AtpTransportSecurity::AuthenticatedEncrypted,
            sink,
        )
        .is_ok();

    // 2. Real asupersync 0.7.0 BondedTransfer fail-closed auth check on non-loopback target.
    let runtime = build_in_process_runtime()?;
    let (sdk_auth_refused, root_rid) = runtime.block_on(async {
        let cx = Cx::current().expect("runtime root Cx installed");
        let rid = format!("{:?}", cx.region_id());
        let outcome = BondedTransfer::donate(PathBuf::from("nonexistent-probe"), remote_v4)
            .run(&cx)
            .await;
        let refused = matches!(outcome, Outcome::Err(AtpError::Auth(_)));
        (refused, rid)
    });
    close_runtime_root_checked(&runtime, DEFAULT_DRAIN_BOUND, "sec_d_root", sink)?;

    // 3. Real asupersync 0.7.0 AtpCache shared-cache plaintext refusal vs local positive control.
    let default_cfg = CacheConfig::default();
    let default_denies_shared_plaintext = !default_cfg.allow_plaintext_shared;

    let mut shared_policy = TrustPolicy::shared();
    shared_policy.add_authorized_scope("team:ops".to_owned());
    let mut shared_cache = AtpCache::with_trust_policy(default_cfg.clone(), shared_policy)
        .expect("shared TrustPolicy must validate");
    let shared_key = CacheKey::new(
        "manifest-sec-d".to_owned(),
        ATP_CACHE_PROBE_SHA256.to_owned(),
        Some("team:ops".to_owned()),
    );
    let shared_plaintext_refused = matches!(
        shared_cache.put(shared_key, ATP_CACHE_PROBE_BYTES),
        Err(CacheError::TrustViolation(_))
    );

    let mut local_cache = AtpCache::with_trust_policy(default_cfg, TrustPolicy::local())
        .expect("local TrustPolicy must validate");
    let local_key = CacheKey::new(
        "manifest-sec-d-local".to_owned(),
        ATP_CACHE_PROBE_SHA256.to_owned(),
        None,
    );
    let local_cache_ok = local_cache.put(local_key, ATP_CACHE_PROBE_BYTES).is_ok();

    let pos_ok = policy_pos_ok && local_cache_ok;
    let neg_ok =
        policy_neg_ok && sdk_auth_refused && default_denies_shared_plaintext && shared_plaintext_refused;

    let detail = format!(
        "policy_non_loopback_refused={policy_neg_ok}, policy_loopback_or_encrypted_ok={policy_pos_ok}, asupersync_bonded_unauth_refused={sdk_auth_refused}, cache_default_no_plaintext={default_denies_shared_plaintext}, shared_cache_plaintext_refused={shared_plaintext_refused}, local_cache_ok={local_cache_ok}"
    );
    let verdict = SecAssertionVerdict::build(
        SecAssertionId::D,
        pos_ok,
        neg_ok,
        vec![root_rid],
        None,
        detail,
    );
    emit_verdict_trace(sink, &verdict);
    Ok(verdict)
}

/// Assertion `(e)`: Kernel (`ComputeRegion`, `ComputeCaps`) and scoring (`ScoringCaps`)
/// regions receive `IoCapabilityDenied` (`[ASUP-E009]`) on `asupersync::fs::File::open`
/// and `asupersync::net::TcpStream::connect`; an `IO`-capable region succeeds (positive control).
pub fn assert_sec_e(
    probe_file: Option<&Path>,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<SecAssertionVerdict, RuntimeRefusal> {
    let default_probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let probe_path: PathBuf = probe_file
        .map(Path::to_path_buf)
        .unwrap_or_else(|| {
            if default_probe.is_file() {
                default_probe
            } else {
                PathBuf::from("/dev/null")
            }
        });

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| {
        RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!("failed to bind ephemeral loopback TcpListener for sec(e): {e}"),
        }
    })?;
    let loopback_addr = listener.local_addr().map_err(|e| {
        RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!("failed to read loopback TcpListener local_addr: {e}"),
        }
    })?;

    let runtime = build_in_process_runtime()?;
    let (pos_ok, neg_ok, region_ids, detail) = runtime.block_on(async {
        let root_cx = Cx::current().expect("runtime root Cx installed");
        let root_rid = format!("{:?}", root_cx.region_id());

        // Open real child regions for ComputeRegion, ScoringRegion, and OperationsRegion.
        let proc_cx: Cx<ProcessCaps> = root_cx.restrict::<ProcessCaps>();
        let compute_region = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("ComputeRegion child open must succeed");
        let compute_rid = format!("{:?}", compute_region.region_id());

        let scoring_region = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("ScoringRegion child open must succeed");
        let scoring_rid = format!("{:?}", scoring_region.region_id());

        let ops_region = proc_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("OperationsRegion child open must succeed");
        let ops_rid = format!("{:?}", ops_region.region_id());

        // Negative control 1: ComputeRegion (ComputeCaps = <0,0,0,0,0>, no IO).
        let compute_cx: Cx<ComputeCaps> = compute_region.cx().restrict::<ComputeCaps>();
        let compute_file_err = compute_cx
            .with_ambient(File::open(probe_path.clone()))
            .await
            .err();
        let compute_file_denied = compute_file_err
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();
        let compute_tcp_err = compute_cx
            .with_ambient(TcpStream::connect(loopback_addr))
            .await
            .err();
        let compute_tcp_denied = compute_tcp_err
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();

        // Negative control 2: ScoringRegion (ScoringCaps = <0,1,0,0,0>, TIME only, no IO).
        let scoring_cx: Cx<ScoringCaps> = scoring_region.cx().restrict::<ScoringCaps>();
        let scoring_file_err = scoring_cx
            .with_ambient(File::open(probe_path.clone()))
            .await
            .err();
        let scoring_file_denied = scoring_file_err
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();
        let scoring_tcp_err = scoring_cx
            .with_ambient(TcpStream::connect(loopback_addr))
            .await
            .err();
        let scoring_tcp_denied = scoring_tcp_err
            .as_ref()
            .and_then(extract_io_capability_denied)
            .is_some();

        // Positive control: OperationsRegion (OperationsCaps = <1,1,0,1,0>, holds IO).
        let ops_cx: Cx<OperationsCaps> = ops_region.cx().restrict::<OperationsCaps>();
        let ops_file_ok = ops_cx
            .with_ambient(File::open(probe_path.clone()))
            .await
            .is_ok();
        let ops_tcp_ok = ops_cx
            .with_ambient(TcpStream::connect(loopback_addr))
            .await
            .is_ok();

        compute_region
            .close()
            .await
            .expect("ComputeRegion close to quiescence");
        scoring_region
            .close()
            .await
            .expect("ScoringRegion close to quiescence");
        ops_region
            .close()
            .await
            .expect("OperationsRegion close to quiescence");

        let pos_ok = ops_file_ok && ops_tcp_ok;
        let neg_ok =
            compute_file_denied && compute_tcp_denied && scoring_file_denied && scoring_tcp_denied;
        let detail = format!(
            "compute_file_e009={compute_file_denied}, compute_tcp_e009={compute_tcp_denied}, scoring_file_e009={scoring_file_denied}, scoring_tcp_e009={scoring_tcp_denied}, ops_file_ok={ops_file_ok}, ops_tcp_ok={ops_tcp_ok}"
        );
        (
            pos_ok,
            neg_ok,
            vec![root_rid, compute_rid, scoring_rid, ops_rid],
            detail,
        )
    });

    drop(listener);
    close_runtime_root_checked(&runtime, DEFAULT_DRAIN_BOUND, "sec_e_root", sink)?;
    let verdict = SecAssertionVerdict::build(
        SecAssertionId::E,
        pos_ok,
        neg_ok,
        region_ids,
        None,
        detail,
    );
    emit_verdict_trace(sink, &verdict);
    Ok(verdict)
}

/// Assertion `(f)`: Child-region service inheritance is asserted **ABSENT** at
/// `asupersync =0.7.0` (`INV-CX-5`, `UA-AS-1`), failing **loudly** if inheritance appears.
///
/// Attaches a real `MacaroonToken`, `SystemPressure`, and `CollectorSink` (`EvidenceSink`)
/// to a parent `Cx<ProcessCaps>`, opens a real owned child region via
/// `open_child_region(ChildRegionSpec::inherit())`, and verifies:
/// - **Parent positive check:** parent holds macaroon, pressure, and records cancel evidence
///   into `CollectorSink`.
/// - **Child 0.7.0 absence check:** `child.cx()` has `macaroon() == None`, `pressure() == None`,
///   `registry_handle() == None`, and emits zero entries to parent's `CollectorSink`.
/// - **Explicit handle passing (`INV-CX-5`):** `ChildRegionContext::open_child` carries
///   `ServiceHandles` strictly when passed explicitly (`None` stays `None`).
///
/// If a future `asupersync` bump containing commit `bafdd9972` enables inheritance,
/// `verdict.passed` becomes `false` with an explicit diagnostic instructing the operator
/// to update [`EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN`] deliberately.
pub fn assert_sec_f(sink: &mut dyn RuntimeTraceSink) -> Result<SecAssertionVerdict, RuntimeRefusal> {
    let runtime = build_in_process_runtime()?;
    let (
        parent_services_attached,
        observed_child_inheritance,
        explicit_handles_ok,
        region_ids,
        sub_detail,
    ) = runtime.block_on(async {
        let root_cx = Cx::current().expect("runtime root Cx installed");
        let root_rid = format!("{:?}", root_cx.region_id());

        let root_key = AuthKey::from_seed(0xFDC0_23F0_0001);
        let parent_token =
            MacaroonToken::mint(&root_key, "svc:fdcare-runtime:sec-f-parent", "fdcare://runtime");
        let pressure = Arc::new(SystemPressure::with_headroom(0.5));
        let collector = Arc::new(CollectorSink::new());

        let parent_cx: Cx<ProcessCaps> = root_cx
            .restrict::<ProcessCaps>()
            .with_macaroon(parent_token)
            .with_pressure(pressure)
            .with_evidence_sink(Some(collector.clone()));

        let parent_has_macaroon = parent_cx.macaroon().is_some();
        let parent_has_pressure = parent_cx.pressure().is_some();

        // Open a real owned child region under `asupersync =0.7.0`.
        let child = parent_cx
            .open_child_region(ChildRegionSpec::inherit())
            .await
            .expect("open_child_region for sec(f) must succeed");
        let child_region_id: RegionId = child.region_id();
        let child_rid = format!("{child_region_id:?}");

        let child_inherited_macaroon = child.cx().macaroon().is_some();
        let child_inherited_pressure = child.cx().pressure().is_some();
        let child_inherited_registry = child.cx().registry_handle().is_some();

        // Trigger a cancel checkpoint on the child's own principal Cx (separate CxInner)
        // and verify parent's CollectorSink stays empty (evidence_sink was NOT inherited).
        let before_child_cp = collector.len();
        child.cx().set_cancel_requested(true);
        let _ = child.cx().checkpoint();
        let child_inherited_evidence_sink = collector.len() > before_child_cp;

        // Verify FDC explicit service-handle passing (`INV-CX-5`, `UA-AS-1`).
        let explicit_svc = ServiceHandles {
            registry_name: "fdcare-registry-sec-f".to_owned(),
            io_cap_name: "fdcare-io-sec-f".to_owned(),
            evidence_sink_name: "fdcare-evidence-sec-f".to_owned(),
            sealer_socket_path: None,
        };
        let parent_ctx = ChildRegionContext::new(
            root_cx.region_id(),
            "ProcessRegion(sec-f)",
            parent_cx.clone(),
            Some(explicit_svc.clone()),
        );
        let child_without_handles =
            parent_ctx.open_child::<ComputeCaps>(child_region_id, "ComputeRegion(no-handles)", None);
        let child_with_handles = parent_ctx.open_child::<OperationsCaps>(
            child_region_id,
            "OperationsRegion(explicit-handles)",
            Some(explicit_svc.clone()),
        );
        let explicit_handles_ok = child_without_handles.handles().is_none()
            && child_with_handles.handles() == Some(&explicit_svc);

        child
            .close()
            .await
            .expect("sec(f) child region must close to quiescence");

        // Positive proof on parent: parent's attached CollectorSink actually emits on cancel
        // checkpoint (run AFTER child.close() so parent stays uncancelled while closing child).
        let before_parent_cp = collector.len();
        parent_cx.set_cancel_requested(true);
        let _ = parent_cx.checkpoint();
        let parent_evidence_emitted = collector.len() > before_parent_cp;

        let parent_attached = parent_has_macaroon && parent_has_pressure && parent_evidence_emitted;
        let observed_inheritance = child_inherited_macaroon
            || child_inherited_pressure
            || child_inherited_registry
            || child_inherited_evidence_sink;

        let sub_detail = format!(
            "pin={}, expected_inheritance={}, observed_inheritance={}, child_macaroon={}, child_pressure={}, child_registry={}, child_evidence_sink={}, parent_attached={}, explicit_handles_ok={}",
            PINNED_ASUPERSYNC_VERSION,
            EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN,
            observed_inheritance,
            child_inherited_macaroon,
            child_inherited_pressure,
            child_inherited_registry,
            child_inherited_evidence_sink,
            parent_attached,
            explicit_handles_ok
        );
        (
            parent_attached,
            observed_inheritance,
            explicit_handles_ok,
            vec![root_rid, child_rid],
            sub_detail,
        )
    });

    close_runtime_root_checked(&runtime, DEFAULT_DRAIN_BOUND, "sec_f_root", sink)?;

    let matches_pin_expectation =
        observed_child_inheritance == EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN;
    let detail = if matches_pin_expectation {
        sub_detail
    } else {
        format!(
            "LOUD FLIP DETECTED: asupersync child-region service inheritance changed (expected={}, observed={}; check upstream commit `{CHILD_INHERITANCE_FLIP_COMMIT}` during GATE-PIN-BUMP) | {sub_detail}",
            EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN, observed_child_inheritance
        )
    };

    let pos_ok = parent_services_attached && explicit_handles_ok;
    let neg_ok = matches_pin_expectation;
    let verdict = SecAssertionVerdict::build(
        SecAssertionId::F,
        pos_ok,
        neg_ok,
        region_ids,
        None,
        detail,
    );
    emit_verdict_trace(sink, &verdict);
    Ok(verdict)
}

/// Run the complete `GATE-AS-SEC-01` suite (`INT-AS-SEC-001` `(a)`–`(f)`) at `asupersync =0.7.0`.
///
/// Designed as the shared suite entrypoint called by `gate_as_sec_01` (`e2e:as-sec`),
/// `xtask lab-run --suite sec` (BD-013), and `GATE-PIN-BUMP` (BD-020).
pub fn run_gate_as_sec_01_suite(
    probe_file: Option<&Path>,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<GateAsSec01Receipt, RuntimeRefusal> {
    let verdicts = vec![
        assert_sec_a(sink)?,
        assert_sec_b(sink),
        assert_sec_c(sink),
        assert_sec_d(sink)?,
        assert_sec_e(probe_file, sink)?,
        assert_sec_f(sink)?,
    ];

    let passed_count = verdicts.iter().filter(|v| v.passed).count();
    let total_count = verdicts.len();
    let all_passed = passed_count == total_count;
    let outcome = if all_passed { "Passed" } else { "Failed" };

    let arithmetic = format!(
        "asupersync_pin={PINNED_ASUPERSYNC_VERSION}, assertions_passed={passed_count}/{total_count} (a={}, b={}, c={}, d={}, e={}, f={}), expected_child_service_inheritance={EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN}, legacy_caveat_refusal=519, io_denied_code=ASUP-E009",
        verdicts[0].passed,
        verdicts[1].passed,
        verdicts[2].passed,
        verdicts[3].passed,
        verdicts[4].passed,
        verdicts[5].passed,
    );

    let mut preimage = Vec::with_capacity(256 + arithmetic.len());
    preimage.extend_from_slice(b"GATE-AS-SEC-01-RECEIPT-V1\0");
    preimage.extend_from_slice(PINNED_ASUPERSYNC_VERSION.as_bytes());
    preimage.push(0);
    for v in &verdicts {
        preimage.extend_from_slice(v.digest.as_bytes());
    }
    preimage.extend_from_slice(arithmetic.as_bytes());
    let receipt_digest = Digest32::blake3(&preimage);

    sink.emit(RuntimeTraceEvent {
        event: if all_passed {
            "gate_passed"
        } else {
            "gate_failed"
        },
        component: "GATE-AS-SEC-01",
        id: "GATE-AS-SEC-01".to_owned(),
        digest: Some(receipt_digest),
        refusal_code: None,
        exit_code: None,
        detail: arithmetic.clone(),
    });

    Ok(GateAsSec01Receipt {
        gate_id: "GATE-AS-SEC-01",
        version: 1,
        asupersync_pin: PINNED_ASUPERSYNC_VERSION,
        expected_child_service_inheritance: EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN,
        effect_class: "Blocks",
        outcome,
        command: "cargo test -p fdcare-runtime --test gate_as_sec_01".to_owned(),
        arithmetic,
        verdicts,
        receipt_digest,
    })
}

/// Verify that every parent -> child edge in `tree` has a monotone `CapSet`
/// (child never widens parent) and zero `RANDOM` capabilities (`INV-CX-2`).
#[must_use]
pub fn verify_region_tree_cap_monotonicity(tree: &RegionTreeSpec) -> bool {
    fn tuple_bits(c: crate::regions::CapTuple) -> u8 {
        (u8::from(c.spawn))
            | (u8::from(c.time) << 1)
            | (u8::from(c.random) << 2)
            | (u8::from(c.io) << 3)
            | (u8::from(c.remote) << 4)
    }

    fn walk(node: &RegionNodeSpec) -> bool {
        if node.caps.random {
            return false;
        }
        let parent_bits = tuple_bits(node.caps);
        node.children.iter().all(|child| {
            let child_bits = tuple_bits(child.caps);
            (child_bits & !parent_bits) == 0 && walk(child)
        })
    }

    walk(&tree.root)
}

/// Compile-time helper verifying `Child` has zero `RANDOM` and does not widen `Parent`.
pub const fn assert_monotone_child_cap<Parent, Child>()
where
    Parent: NoRandomCap,
    Child: asupersync::cx::cap::SubsetOf<Parent> + NoRandomCap,
{
}

fn emit_verdict_trace(sink: &mut dyn RuntimeTraceSink, verdict: &SecAssertionVerdict) {
    sink.emit(RuntimeTraceEvent {
        event: if verdict.passed {
            "sec_assertion_passed"
        } else {
            "sec_assertion_failed"
        },
        component: "fdcare-runtime::sec",
        id: verdict.assertion.as_str().to_owned(),
        digest: Some(verdict.digest),
        refusal_code: verdict.refusal_code,
        exit_code: verdict.refusal_code.map(|c| if c == 519 { 7 } else { 8 }),
        detail: verdict.detail.clone(),
    });
}

// ============================================================================
// Unit tests (`unit:fdcare-runtime::sec`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guards::VecRuntimeTraceSink;
    use crate::regions::{
        AuthorityCaps, BridgeCaps, EpisodeCaps, GymCaps, LedgerWriterCaps, ObjectStoreCaps,
    };

    #[test]
    fn sec_a_none_caps_cannot_escalate_and_process_caps_succeeds() {
        let mut sink = VecRuntimeTraceSink::new();
        let v = assert_sec_a(&mut sink).expect("assert_sec_a runtime execution");
        assert_eq!(v.assertion, SecAssertionId::A);
        assert!(v.positive_control_ok, "sec(a) positive control failed: {}", v.detail);
        assert!(v.negative_control_ok, "sec(a) negative control failed: {}", v.detail);
        assert!(v.passed, "sec(a) failed: {}", v.detail);
        assert_eq!(v.region_ids.len(), 2);
    }

    #[test]
    fn sec_b_macaroon_zero_signature_regression() {
        let mut sink = VecRuntimeTraceSink::new();
        let v = assert_sec_b(&mut sink);
        assert_eq!(v.assertion, SecAssertionId::B);
        assert!(v.positive_control_ok, "sec(b) positive control failed: {}", v.detail);
        assert!(v.negative_control_ok, "sec(b) negative control failed: {}", v.detail);
        assert!(v.passed, "sec(b) failed: {}", v.detail);
    }

    #[test]
    fn sec_c_legacy_third_party_caveat_refused_519_and_protected_allowed() {
        let mut sink = VecRuntimeTraceSink::new();
        let v = assert_sec_c(&mut sink);
        assert_eq!(v.assertion, SecAssertionId::C);
        assert_eq!(v.refusal_code, Some(519));
        assert!(v.positive_control_ok, "sec(c) positive control failed: {}", v.detail);
        assert!(v.negative_control_ok, "sec(c) negative control failed: {}", v.detail);
        assert!(v.passed, "sec(c) failed: {}", v.detail);
        assert!(
            sink.events
                .iter()
                .any(|e| e.event == "macaroon_mint_refused" && e.refusal_code == Some(519) && e.exit_code == Some(7)),
            "expected structured trace event for 519 refusal"
        );
    }

    #[test]
    fn sec_d_plaintext_atp_refused_off_loopback_and_loopback_or_encrypted_allowed() {
        let mut sink = VecRuntimeTraceSink::new();
        let v = assert_sec_d(&mut sink).expect("assert_sec_d execution");
        assert_eq!(v.assertion, SecAssertionId::D);
        assert!(v.positive_control_ok, "sec(d) positive control failed: {}", v.detail);
        assert!(v.negative_control_ok, "sec(d) negative control failed: {}", v.detail);
        assert!(v.passed, "sec(d) failed: {}", v.detail);
    }

    #[test]
    fn sec_e_kernel_and_scoring_regions_get_io_capability_denied_asup_e009() {
        let mut sink = VecRuntimeTraceSink::new();
        let v = assert_sec_e(None, &mut sink).expect("assert_sec_e execution");
        assert_eq!(v.assertion, SecAssertionId::E);
        assert!(v.positive_control_ok, "sec(e) positive control failed: {}", v.detail);
        assert!(v.negative_control_ok, "sec(e) negative control failed: {}", v.detail);
        assert!(v.passed, "sec(e) failed: {}", v.detail);
        assert_eq!(v.region_ids.len(), 4);
    }

    #[test]
    fn sec_f_child_region_service_inheritance_absent_at_0_7_0_fails_loudly_on_flip() {
        const { assert!(!EXPECTED_CHILD_SERVICE_INHERITANCE_AT_PIN) };
        let mut sink = VecRuntimeTraceSink::new();
        let v = assert_sec_f(&mut sink).expect("assert_sec_f execution");
        assert_eq!(v.assertion, SecAssertionId::F);
        assert!(v.positive_control_ok, "sec(f) positive control failed: {}", v.detail);
        assert!(
            v.negative_control_ok,
            "sec(f) LOUD FAILURE — inheritance behavior diverged from 0.7.0 expectation: {}",
            v.detail
        );
        assert!(v.passed, "sec(f) failed: {}", v.detail);
    }

    #[test]
    fn extra_r1_child_capset_never_wider_than_parent_and_zero_random() {
        // Compile-time monotone parent -> child checks across every §29.6 region edge.
        assert_monotone_child_cap::<ProcessCaps, AuthorityCaps>();
        assert_monotone_child_cap::<AuthorityCaps, LedgerWriterCaps>();
        assert_monotone_child_cap::<AuthorityCaps, ObjectStoreCaps>();
        assert_monotone_child_cap::<ProcessCaps, ComputeCaps>();
        assert_monotone_child_cap::<ProcessCaps, GymCaps>();
        assert_monotone_child_cap::<GymCaps, EpisodeCaps>();
        assert_monotone_child_cap::<ProcessCaps, ScoringCaps>();
        assert_monotone_child_cap::<ProcessCaps, BridgeCaps>();
        assert_monotone_child_cap::<ProcessCaps, OperationsCaps>();

        // Verify CapSet bit ordering: SPAWN(0), TIME(1), RANDOM(2), IO(3), REMOTE(4).
        use asupersync::cx::cap::CapSetRuntimeMask;
        assert_eq!(<CapSet<true, false, false, false, false> as CapSetRuntimeMask>::MASK.bits(), 1 << 0);
        assert_eq!(<CapSet<false, true, false, false, false> as CapSetRuntimeMask>::MASK.bits(), 1 << 1);
        assert_eq!(<CapSet<false, false, true, false, false> as CapSetRuntimeMask>::MASK.bits(), 1 << 2);
        assert_eq!(<CapSet<false, false, false, true, false> as CapSetRuntimeMask>::MASK.bits(), 1 << 3);
        assert_eq!(<CapSet<false, false, false, false, true> as CapSetRuntimeMask>::MASK.bits(), 1 << 4);

        let tree = RegionTreeSpec::m0_default();
        assert!(tree.has_zero_random_caps());
        assert!(verify_region_tree_cap_monotonicity(&tree));
    }

    #[test]
    fn extra_r1_cancellation_does_not_bypass_capability_checks() {
        let mut sink = VecRuntimeTraceSink::new();
        let runtime = build_in_process_runtime().expect("build runtime");
        let probe_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind loopback");
        let loopback_addr = listener.local_addr().expect("local addr");

        let (file_denied, tcp_denied, open_child_refused, legacy_refused_519) =
            runtime.block_on(async {
                let root_cx = Cx::current().expect("root Cx");
                let child = root_cx
                    .restrict::<ProcessCaps>()
                    .open_child_region(ChildRegionSpec::inherit())
                    .await
                    .expect("open child region");

                // Request cancellation on the child region's principal Cx BEFORE capability checks.
                let compute_cx: Cx<ComputeCaps> = child.cx().restrict::<ComputeCaps>();
                compute_cx.set_cancel_requested(true);
                assert!(compute_cx.is_cancel_requested());

                // 1. IO gate on File::open still enforces IoCapabilityDenied [ASUP-E009] under cancel.
                let file_err = compute_cx
                    .with_ambient(File::open(probe_path.clone()))
                    .await
                    .expect_err("cancelled ComputeCaps must still be refused File::open");
                let file_denied = extract_io_capability_denied(&file_err).is_some();

                // 2. IO gate on TcpStream::connect still enforces IoCapabilityDenied [ASUP-E009] under cancel.
                let tcp_err = compute_cx
                    .with_ambient(TcpStream::connect(loopback_addr))
                    .await
                    .expect_err("cancelled ComputeCaps must still be refused TcpStream::connect");
                let tcp_denied = extract_io_capability_denied(&tcp_err).is_some();

                // 3. open_child_region under CapMask::none() still refuses under cancel.
                let open_res = compute_cx
                    .with_ambient(async {
                        let ambient = Cx::current().expect("ambient restricted Cx");
                        ambient.open_child_region(ChildRegionSpec::inherit()).await
                    })
                    .await;
                let open_child_refused = matches!(open_res, Err(ChildRegionError::RuntimeUnavailable));

                // 4. Legacy third-party caveat mint still refuses 519 under cancel.
                let root_key = AuthKey::from_seed(0xFDC0_23CA_0001);
                let mut local_sink = VecRuntimeTraceSink::new();
                let legacy_err = mint_service_macaroon(
                    &root_key,
                    "svc:cancelled-check",
                    "fdcare://runtime",
                    &[ServiceCaveatSpec::LegacyThirdParty {
                        location: "fdcare://legacy".to_owned(),
                        identifier: "discharge:cancelled".to_owned(),
                    }],
                    &mut local_sink,
                )
                .expect_err("legacy caveat must still refuse 519 under cancel");
                let legacy_refused_519 =
                    legacy_err.code() == 519 && legacy_err.exit_code() == 7;

                child.close().await.expect("close cancelled child region");
                (file_denied, tcp_denied, open_child_refused, legacy_refused_519)
            });

        drop(listener);
        close_runtime_root_checked(&runtime, DEFAULT_DRAIN_BOUND, "cancel_cap_root", &mut sink)
            .expect("root runtime must reach quiescence");

        assert!(file_denied, "File::open must still return IoCapabilityDenied [ASUP-E009] under cancel");
        assert!(tcp_denied, "TcpStream::connect must still return IoCapabilityDenied [ASUP-E009] under cancel");
        assert!(open_child_refused, "open_child_region under CapMask::none() must still refuse under cancel");
        assert!(legacy_refused_519, "legacy caveat must still refuse 519 under cancel");
    }
}
