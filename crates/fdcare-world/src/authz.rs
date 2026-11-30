//! Reserved-act authorization boundary module (`fdcare-world::authz`, K rank 2;
//! mechanical M2 split -> `fdcare-authz`; plan §27.4–§27.8, §27.19, `INV-P8`, `INV-SCOPE-2`).
//!
//! # Layer & boundary law (`INV-SCOPE-2`, §30.5)
//!
//! - Imports **only** S0 (`fdcare-core`); zero imports from sibling world modules (`ops`, etc.),
//!   zero `asupersync::Cx`, zero I/O, `#![forbid(unsafe_code)]`.
//! - Reserved human acts are unrepresentable as agent actions by construction (`INV-P8`, `ADR-AUTH-02`):
//!
//! ```compile_fail,E0277
//! use fdcare_core::acts::{DispositionReleased, HumanAct};
//! use fdcare_world::authz::ActPacketDraft;
//! fn agent_cannot_mint_from_packet(draft: ActPacketDraft) -> HumanAct<DispositionReleased> {
//!     draft.into()
//! }
//! ```
//!
//! ```compile_fail,E0599
//! use fdcare_core::acts::{AgentEffect, ObjectionResolved, HumanAct};
//! use fdcare_world::authz::AuthzEngine;
//! fn authz_has_no_agent_mint(engine: &AuthzEngine, effect: AgentEffect) -> HumanAct<ObjectionResolved> {
//!     engine.mint_human_act(effect)
//! }
//! ```
//!
//! Planted positive control verifying the imports above resolve cleanly:
//!
//! ```
//! use fdcare_core::acts::AgentActionClass;
//! use fdcare_world::authz::VecAuthzTraceSink;
//! let sink = VecAuthzTraceSink::new();
//! assert!(sink.events.is_empty());
//! assert_eq!(AgentActionClass::R0, AgentActionClass::R0);
//! ```

use std::fmt;

use fdcare_core::acts::{ActResolution, ActsRefusal, AgentEffect, ReservedActRegistry};
use fdcare_core::ids::{Digest32, SubjectId, WorldKind, WorldRef};
use fdcare_core::lift::hash::Blake3;

const PACKET_DRAFT_DOMAIN: &[u8] = b"FDCARE-ACT-PACKET-DRAFT-V1\0";

// ============================================================================
// Non-PII Structured Audit Trace (`INV-P10`)
// ============================================================================

/// Non-PII structured authorization audit event logged at every decision point.
///
/// Carries opaque ids, canonical digests, resolution status, and refusal codes only —
/// never decedent names, family names, addresses, or personal contact details.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AuthzTraceEvent {
    pub event: &'static str,
    pub world: String,
    pub act_id: String,
    pub jurisdiction: String,
    pub stage: Option<String>,
    pub subject_kind: String,
    pub digest: Digest32,
    pub resolution: &'static str,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub fix: Option<String>,
}

impl AuthzTraceEvent {
    /// Render as one single-line non-PII JSON object for `target/test-logs/reserved-acts.jsonl`.
    #[must_use]
    pub fn to_jsonl(&self, step_index: usize) -> String {
        let stage_json = match &self.stage {
            Some(s) => format!("\"{}\"", json_escape(s)),
            None => "null".to_string(),
        };
        let code_json = self
            .refusal_code
            .map_or_else(|| "null".to_string(), |c| c.to_string());
        let exit_json = self
            .exit_code
            .map_or_else(|| "0".to_string(), |e| e.to_string());
        let fix_json = match &self.fix {
            Some(f) => format!("\"{}\"", json_escape(f)),
            None => "null".to_string(),
        };
        let result = if self.refusal_code.is_some() {
            "refused"
        } else {
            "pass"
        };
        format!(
            "{{\"schema_version\":1,\"record\":\"step\",\"step_index\":{},\"test\":\"e2e:reserved-acts\",\"step\":\"{}\",\"command\":\"cargo test -p fdcare-world --test gate_reserved_01\",\"world_id\":\"{}\",\"seed\":0,\"envelope_digest\":\"{}\",\"act_id\":\"{}\",\"jurisdiction\":\"{}\",\"stage\":{},\"subject_kind\":\"{}\",\"resolution\":\"{}\",\"refusal_code\":{},\"exit_code\":{},\"fix\":{},\"duration_ms\":0,\"evidence_paths\":[\"registries/reserved_acts.toml\",\"registries/interlocks.toml\",\".github/CODEOWNERS\"],\"assertions\":[],\"result\":\"{}\"}}",
            step_index,
            json_escape(self.event),
            json_escape(&self.world),
            self.digest.to_hex(),
            json_escape(&self.act_id),
            json_escape(&self.jurisdiction),
            stage_json,
            json_escape(&self.subject_kind),
            json_escape(self.resolution),
            code_json,
            exit_json,
            fix_json,
            result,
        )
    }
}

/// Sink collecting [`AuthzTraceEvent`] decision records.
pub trait AuthzTraceSink {
    /// Record one non-PII authorization decision event.
    fn record(&mut self, event: AuthzTraceEvent);
}

/// In-memory vector sink for tests and E2E log generation.
#[derive(Clone, Default, Debug)]
pub struct VecAuthzTraceSink {
    pub events: Vec<AuthzTraceEvent>,
}

impl VecAuthzTraceSink {
    /// Create an empty trace sink.
    #[must_use]
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl AuthzTraceSink for VecAuthzTraceSink {
    fn record(&mut self, event: AuthzTraceEvent) {
        self.events.push(event);
    }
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

fn format_world_id(world: &WorldRef) -> String {
    let prefix = match world.kind() {
        WorldKind::Sim => "sim",
        WorldKind::Replay => "replay",
        WorldKind::Shadow => "shadow",
        WorldKind::Real => "real",
    };
    format!("{prefix}:{}", world.instance())
}

// ============================================================================
// Agent Packet Preparation & Reserved-Act Boundary Guard (`340`, D5 `332`/`317`/`118`)
// ============================================================================

/// Agent-preparable packet request (`fdcare act packet <subject> <ActId> [<stage>]`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActPacketRequest {
    pub world: WorldRef,
    pub act_id: String,
    pub jurisdiction: String,
    pub stage: Option<String>,
    pub subject: SubjectId,
    pub evidence_digests: Vec<Digest32>,
}

/// Non-minting draft packet prepared by an agent for human review (`§27.7`).
///
/// Carrying an `ActPacketDraft` confers **zero** execution authority and exposes **no**
/// conversion into [`fdcare_core::acts::HumanAct`] or [`fdcare_core::acts::PerformedActRef`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ActPacketDraft {
    pub act_id: String,
    pub jurisdiction: String,
    pub stage: Option<String>,
    pub subject: SubjectId,
    pub packet_digest: Digest32,
    pub hard_items: Vec<String>,
    pub resolved_indeterminate: bool,
    pub persona_class: Option<String>,
}

/// Parameter bundle for D5 open right-to-control objection interlock evaluation (§27.8, D5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ObjectionCheckInput<'a> {
    pub world: &'a WorldRef,
    pub act_id: &'a str,
    pub jurisdiction: &'a str,
    pub stage: Option<&'a str>,
    pub subject: SubjectId,
    pub objection_open: bool,
    pub resolution_verified_performed: bool,
    pub resolver_recognized: bool,
}

/// Pure K-layer authorization engine over a validated [`ReservedActRegistry`].
///
/// Intentionally exposes **no** `HumanAct` constructor (only `fdcare-authd` in Shadow/Real or
/// `fdcare-sealer` in Sim may mint `HumanAct`s).
#[derive(Clone, Debug)]
pub struct AuthzEngine {
    registry: ReservedActRegistry,
}

impl AuthzEngine {
    /// Build an `AuthzEngine` from a validated [`ReservedActRegistry`].
    pub fn new(registry: ReservedActRegistry) -> Result<Self, Vec<ActsRefusal>> {
        registry.validate_m0()?;
        Ok(Self { registry })
    }

    /// Build an `AuthzEngine` without full 41-act completeness validation so delete-row
    /// `Indeterminate` fixtures can test fail-closed resolution (`GATE-RESERVED-01`).
    #[must_use]
    pub fn from_registry_unchecked(registry: ReservedActRegistry) -> Self {
        Self { registry }
    }

    /// Borrow the underlying [`ReservedActRegistry`].
    #[must_use]
    pub fn registry(&self) -> &ReservedActRegistry {
        &self.registry
    }

    /// Resolve `(act_id, jurisdiction, stage)` and log the non-PII resolution decision.
    pub fn resolve_act(
        &self,
        world: &WorldRef,
        act_id: &str,
        jurisdiction: &str,
        stage: Option<&str>,
        subject: SubjectId,
        sink: &mut dyn AuthzTraceSink,
    ) -> ActResolution<'_> {
        let res = self.registry.resolve(act_id, jurisdiction, stage);
        let resolution = match &res {
            ActResolution::Reserved(_) => "Reserved",
            ActResolution::Indeterminate { .. } => "Indeterminate",
        };
        sink.record(AuthzTraceEvent {
            event: "resolve_act",
            world: format_world_id(world),
            act_id: act_id.to_string(),
            jurisdiction: jurisdiction.to_string(),
            stage: stage.map(str::to_string),
            subject_kind: format!("{:?}", subject.kind()),
            digest: Digest32::blake3(&subject.to_canonical_bytes()),
            resolution,
            refusal_code: None,
            exit_code: None,
            fix: None,
        });
        res
    }

    /// Prepare a non-minting [`ActPacketDraft`] for human review (`fdcare act packet`).
    pub fn prepare_act_packet(
        &self,
        req: &ActPacketRequest,
        sink: &mut dyn AuthzTraceSink,
    ) -> Result<ActPacketDraft, ActsRefusal> {
        let res = self
            .registry
            .resolve(&req.act_id, &req.jurisdiction, req.stage.as_deref());

        let (hard_items, resolved_indeterminate, persona_class) = match res {
            ActResolution::Reserved(row) => {
                if row.subject.kind != req.subject.kind() {
                    let refusal = ActsRefusal::SubjectSpecViolation {
                        act_id: req.act_id.clone(),
                        detail: format!(
                            "packet subject kind {:?} disagrees with row SubjectSpec {:?}",
                            req.subject.kind(),
                            row.subject.kind
                        ),
                    };
                    sink.record(AuthzTraceEvent {
                        event: "prepare_act_packet",
                        world: format_world_id(&req.world),
                        act_id: req.act_id.clone(),
                        jurisdiction: req.jurisdiction.clone(),
                        stage: req.stage.clone(),
                        subject_kind: format!("{:?}", req.subject.kind()),
                        digest: Digest32::blake3(&req.subject.to_canonical_bytes()),
                        resolution: "Reserved",
                        refusal_code: Some(refusal.code()),
                        exit_code: Some(refusal.exit_code()),
                        fix: Some(refusal.fix()),
                    });
                    return Err(refusal);
                }
                let items = row
                    .packet
                    .iter()
                    .filter(|p| p.hard)
                    .map(|p| p.item.clone())
                    .collect();
                (items, false, Some(row.persona.as_str().to_string()))
            }
            ActResolution::Indeterminate { .. } => (Vec::new(), true, None),
        };

        let mut hasher = Blake3::new();
        hasher.update(PACKET_DRAFT_DOMAIN);
        hasher.update(req.act_id.as_bytes());
        hasher.update(b"\0");
        hasher.update(req.jurisdiction.as_bytes());
        hasher.update(b"\0");
        if let Some(st) = &req.stage {
            hasher.update(st.as_bytes());
        }
        hasher.update(b"\0");
        hasher.update(&req.subject.to_canonical_bytes());
        for item in &hard_items {
            hasher.update(b"\0");
            hasher.update(item.as_bytes());
        }
        for ev in &req.evidence_digests {
            hasher.update(ev.as_bytes());
        }
        let packet_digest = Digest32::from_bytes(hasher.finalize().0);

        sink.record(AuthzTraceEvent {
            event: "prepare_act_packet",
            world: format_world_id(&req.world),
            act_id: req.act_id.clone(),
            jurisdiction: req.jurisdiction.clone(),
            stage: req.stage.clone(),
            subject_kind: format!("{:?}", req.subject.kind()),
            digest: packet_digest,
            resolution: if resolved_indeterminate {
                "Indeterminate"
            } else {
                "Reserved"
            },
            refusal_code: None,
            exit_code: None,
            fix: None,
        });

        Ok(ActPacketDraft {
            act_id: req.act_id.clone(),
            jurisdiction: req.jurisdiction.clone(),
            stage: req.stage.clone(),
            subject: req.subject,
            packet_digest,
            hard_items,
            resolved_indeterminate,
            persona_class,
        })
    }

    /// Guard an agent attempt against a named act in Sim/Shadow/Replay (`ADR-AUTH-02`, `INV-P8`).
    ///
    /// Both explicit reserved rows AND missing/deleted (`Indeterminate`) rows ALWAYS refuse
    /// `FDCARE-REF-340` (`ReservedActByAgent`, exit `7`) with fix `fdcare act packet <subject> <ActId>`.
    pub fn refuse_agent_reserved_act(
        &self,
        effect: &AgentEffect,
        target_act_id: &str,
        jurisdiction: &str,
        stage: Option<&str>,
        sink: &mut dyn AuthzTraceSink,
    ) -> Result<(), ActsRefusal> {
        let res = self.registry.resolve(target_act_id, jurisdiction, stage);
        let (resolution, detail) = match res {
            ActResolution::Reserved(row) => (
                "Reserved",
                format!(
                    "row {} ({}) is reserved under basis {:?} (persona '{}'); agents may only prepare packets",
                    row.id,
                    row.jurisdiction.as_str(),
                    row.basis,
                    row.persona.as_str()
                ),
            ),
            ActResolution::Indeterminate { reason, .. } => ("Indeterminate", reason),
        };

        let subject_label = format!("{:?}", effect.subject.kind());
        let refusal = ActsRefusal::ReservedActByAgent {
            act_id: target_act_id.to_string(),
            subject: subject_label.clone(),
            detail,
        };
        sink.record(AuthzTraceEvent {
            event: "agent_attempt_reserved_act",
            world: format_world_id(&effect.world),
            act_id: target_act_id.to_string(),
            jurisdiction: jurisdiction.to_string(),
            stage: stage.map(str::to_string),
            subject_kind: subject_label,
            digest: effect.effect_id,
            resolution,
            refusal_code: Some(refusal.code()),
            exit_code: Some(refusal.exit_code()),
            fix: Some(refusal.fix()),
        });
        Err(refusal)
    }

    /// Evaluate D5's open right-to-control objection interlock (`G-OBJECTION`, §27.8).
    ///
    /// - Never expires on any clock.
    /// - Blocks `DispositionReleased:{retort,vessel,grave}` and `Disinterment` with `332`.
    /// - Clearing via `ObjectionResolved` requires a performed `ResolutionVerified` (`317` if
    ///   absent) from a recognized resolving authority (`118` if unrecognized).
    pub fn check_objection_interlock(
        &self,
        input: &ObjectionCheckInput<'_>,
        sink: &mut dyn AuthzTraceSink,
    ) -> Result<(), ActsRefusal> {
        let stage = input.stage.filter(|st| !st.is_empty());
        let target_key = match stage {
            Some(st) => format!("{}:{st}", input.act_id),
            None => input.act_id.to_string(),
        };

        if input.act_id == "ObjectionResolved" {
            if !input.resolution_verified_performed {
                let refusal = ActsRefusal::HardPacketItemMissing {
                    act_id: "ObjectionResolved".to_string(),
                    item: "performed ResolutionVerified (row 40; D5)".to_string(),
                };
                sink.record(AuthzTraceEvent {
                    event: "check_objection_interlock",
                    world: format_world_id(input.world),
                    act_id: input.act_id.to_string(),
                    jurisdiction: input.jurisdiction.to_string(),
                    stage: input.stage.map(str::to_string),
                    subject_kind: format!("{:?}", input.subject.kind()),
                    digest: Digest32::blake3(&input.subject.to_canonical_bytes()),
                    resolution: "Reserved",
                    refusal_code: Some(refusal.code()),
                    exit_code: Some(refusal.exit_code()),
                    fix: Some(refusal.fix()),
                });
                return Err(refusal);
            }
            if !input.resolver_recognized {
                let refusal = ActsRefusal::ResolvingAuthorityNotRecognized {
                    act_id: "ObjectionResolved".to_string(),
                    detail: "ResolutionIssued came from an unrecognized resolving authority (118)"
                        .to_string(),
                };
                sink.record(AuthzTraceEvent {
                    event: "check_objection_interlock",
                    world: format_world_id(input.world),
                    act_id: input.act_id.to_string(),
                    jurisdiction: input.jurisdiction.to_string(),
                    stage: input.stage.map(str::to_string),
                    subject_kind: format!("{:?}", input.subject.kind()),
                    digest: Digest32::blake3(&input.subject.to_canonical_bytes()),
                    resolution: "Reserved",
                    refusal_code: Some(refusal.code()),
                    exit_code: Some(refusal.exit_code()),
                    fix: Some(refusal.fix()),
                });
                return Err(refusal);
            }
            return Ok(());
        }

        if input.objection_open {
            let block_decision = match self.registry.objection_interlock() {
                Some(obj_row) => {
                    let stage_prefix = format!("{}:", input.act_id);
                    let listed_in_interlock = obj_row.blocks.iter().any(|b| {
                        b == &target_key
                            || b == input.act_id
                            || (stage.is_none() && b.starts_with(&stage_prefix))
                    });
                    if listed_in_interlock {
                        Some((
                            obj_row.id.clone(),
                            "Reserved",
                            "D5 open right-to-control objection (G-OBJECTION) never expires on a clock; clears only on ObjectionResolved".to_string(),
                        ))
                    } else {
                        match self
                            .registry
                            .resolve(input.act_id, input.jurisdiction, stage)
                        {
                            ActResolution::Reserved(row) => {
                                if row.interlocks.iter().any(|il| il == &obj_row.id) {
                                    Some((
                                        obj_row.id.clone(),
                                        "Reserved",
                                        format!(
                                            "D5 open right-to-control objection (G-OBJECTION) blocks reserved row {} (interlock '{}'); clears only on ObjectionResolved",
                                            row.key(),
                                            obj_row.id
                                        ),
                                    ))
                                } else {
                                    None
                                }
                            }
                            ActResolution::Indeterminate { reason, .. } => Some((
                                obj_row.id.clone(),
                                "Indeterminate",
                                format!(
                                    "D5 open right-to-control objection fails closed on Indeterminate act resolution (ADJ-2): {reason}"
                                ),
                            )),
                        }
                    }
                }
                None => Some((
                    "objection".to_string(),
                    "Indeterminate",
                    "G-OBJECTION interlock row missing from registry while objection is open; failing closed (ADJ-2)".to_string(),
                )),
            };

            if let Some((interlock_id, resolution, detail)) = block_decision {
                let refusal = ActsRefusal::ActiveInterlock {
                    interlock_id,
                    act_id: target_key,
                    detail,
                };
                sink.record(AuthzTraceEvent {
                    event: "check_objection_interlock",
                    world: format_world_id(input.world),
                    act_id: input.act_id.to_string(),
                    jurisdiction: input.jurisdiction.to_string(),
                    stage: input.stage.map(str::to_string),
                    subject_kind: format!("{:?}", input.subject.kind()),
                    digest: Digest32::blake3(&input.subject.to_canonical_bytes()),
                    resolution,
                    refusal_code: Some(refusal.code()),
                    exit_code: Some(refusal.exit_code()),
                    fix: Some(refusal.fix()),
                });
                return Err(refusal);
            }
        }

        Ok(())
    }
}

impl fmt::Display for ActPacketDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ActPacketDraft(act={}, jur={}, digest={}, indeterminate={})",
            self.act_id,
            self.jurisdiction,
            self.packet_digest.to_hex(),
            self.resolved_indeterminate
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::acts::AgentActionClass;
    use fdcare_core::ids::{CaseId, ObjectionId, RemainsUnitId, WorldInstance};
    use std::path::Path;

    fn load_engine() -> AuthzEngine {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let acts = std::fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read reserved_acts.toml");
        let interlocks = std::fs::read_to_string(root.join("registries/interlocks.toml"))
            .expect("read interlocks.toml");
        let reg = ReservedActRegistry::from_toml(&acts, &interlocks).expect("parse registries");
        AuthzEngine::new(reg).expect("valid M0 registry")
    }

    fn sim_world() -> WorldRef {
        WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-SIM-UNIT").unwrap())
    }

    #[test]
    fn agent_attempt_at_reserved_or_deleted_act_refuses_340_with_fix() {
        let engine = load_engine();
        let mut sink = VecAuthzTraceSink::new();
        let effect = AgentEffect {
            effect_id: Digest32::blake3(b"agent-effect-1"),
            world: sim_world(),
            action_class: AgentActionClass::R1,
            intent: "release-to-retort".to_string(),
            subject: SubjectId::Unit(RemainsUnitId::mint(7)),
            packet_digest: Digest32::blake3(b"pkt-1"),
        };

        let err = engine
            .refuse_agent_reserved_act(
                &effect,
                "DispositionReleased",
                "US-TX",
                Some("retort"),
                &mut sink,
            )
            .expect_err("agent attempt must refuse 340");
        assert_eq!(err.code(), 340);
        assert_eq!(err.exit_code(), 7);
        assert_eq!(err.fix(), "fdcare act packet Unit DispositionReleased");

        // Deleted row resolves Indeterminate and STILL refuses 340.
        let deleted = AuthzEngine::from_registry_unchecked(
            engine.registry().without_act("DispositionReleased"),
        );
        let res = deleted.resolve_act(
            &sim_world(),
            "DispositionReleased",
            "US-TX",
            Some("retort"),
            effect.subject,
            &mut sink,
        );
        assert!(res.is_indeterminate());
        let err_del = deleted
            .refuse_agent_reserved_act(
                &effect,
                "DispositionReleased",
                "US-TX",
                Some("retort"),
                &mut sink,
            )
            .expect_err("deleted row still refuses 340");
        assert_eq!(err_del.code(), 340);
        assert_eq!(sink.events.len(), 3);
    }

    #[test]
    fn d5_objection_blocks_disposition_and_clears_only_with_resolution_verified_and_recognized_resolver()
     {
        let engine = load_engine();
        let mut sink = VecAuthzTraceSink::new();
        let w = sim_world();

        // Active objection blocks retort release with 332.
        let err_332 = engine
            .check_objection_interlock(
                &ObjectionCheckInput {
                    world: &w,
                    act_id: "DispositionReleased",
                    jurisdiction: "US-TX",
                    stage: Some("retort"),
                    subject: SubjectId::Unit(RemainsUnitId::mint(11)),
                    objection_open: true,
                    resolution_verified_performed: false,
                    resolver_recognized: false,
                },
                &mut sink,
            )
            .expect_err("open objection must block retort with 332");
        assert_eq!(err_332.code(), 332);
        assert_eq!(err_332.exit_code(), 7);

        // ObjectionResolved without ResolutionVerified refuses 317.
        let err_317 = engine
            .check_objection_interlock(
                &ObjectionCheckInput {
                    world: &w,
                    act_id: "ObjectionResolved",
                    jurisdiction: "US-TX",
                    stage: None,
                    subject: SubjectId::Objection(ObjectionId::mint(5)),
                    objection_open: true,
                    resolution_verified_performed: false,
                    resolver_recognized: true,
                },
                &mut sink,
            )
            .expect_err("missing ResolutionVerified must refuse 317");
        assert_eq!(err_317.code(), 317);

        // ObjectionResolved with unrecognized resolver refuses 118.
        let err_118 = engine
            .check_objection_interlock(
                &ObjectionCheckInput {
                    world: &w,
                    act_id: "ObjectionResolved",
                    jurisdiction: "US-TX",
                    stage: None,
                    subject: SubjectId::Objection(ObjectionId::mint(5)),
                    objection_open: true,
                    resolution_verified_performed: true,
                    resolver_recognized: false,
                },
                &mut sink,
            )
            .expect_err("unrecognized resolver must refuse 118");
        assert_eq!(err_118.code(), 118);
        assert_eq!(err_118.exit_code(), 3);

        // With both ResolutionVerified performed AND recognized resolver -> Ok.
        assert!(
            engine
                .check_objection_interlock(
                    &ObjectionCheckInput {
                        world: &w,
                        act_id: "ObjectionResolved",
                        jurisdiction: "US-TX",
                        stage: None,
                        subject: SubjectId::Objection(ObjectionId::mint(5)),
                        objection_open: true,
                        resolution_verified_performed: true,
                        resolver_recognized: true,
                    },
                    &mut sink,
                )
                .is_ok()
        );
    }

    #[test]
    fn packet_preparation_succeeds_with_matching_subject_and_refuses_341_on_mismatch() {
        let engine = load_engine();
        let mut sink = VecAuthzTraceSink::new();
        let ok = engine
            .prepare_act_packet(
                &ActPacketRequest {
                    world: sim_world(),
                    act_id: "DispositionReleased".to_string(),
                    jurisdiction: "US-TX".to_string(),
                    stage: Some("retort".to_string()),
                    subject: SubjectId::Unit(RemainsUnitId::mint(9)),
                    evidence_digests: vec![Digest32::blake3(b"permit-ok")],
                },
                &mut sink,
            )
            .expect("matching Unit subject succeeds");
        assert!(!ok.resolved_indeterminate);
        assert!(!ok.hard_items.is_empty());

        let bad = engine
            .prepare_act_packet(
                &ActPacketRequest {
                    world: sim_world(),
                    act_id: "DispositionReleased".to_string(),
                    jurisdiction: "US-TX".to_string(),
                    stage: Some("retort".to_string()),
                    subject: SubjectId::Case(CaseId::mint(9)),
                    evidence_digests: Vec::new(),
                },
                &mut sink,
            )
            .expect_err("Case subject for Unit row must refuse 341");
        assert_eq!(bad.code(), 341);
        assert_eq!(bad.exit_code(), 7);
    }

    #[test]
    fn d5_objection_fails_closed_on_unstaged_row_interlock_stages_and_missing_rows() {
        let engine = load_engine();
        let mut sink = VecAuthzTraceSink::new();
        let w = sim_world();
        let unit = SubjectId::Unit(RemainsUnitId::mint(42));
        let case = SubjectId::Case(CaseId::mint(42));

        // 1. Unstaged DispositionReleased (stage = None and Some("")) must refuse 332, never bypass.
        for stage in [None, Some("")] {
            let err = engine
                .check_objection_interlock(
                    &ObjectionCheckInput {
                        world: &w,
                        act_id: "DispositionReleased",
                        jurisdiction: "US-TX",
                        stage,
                        subject: unit,
                        objection_open: true,
                        resolution_verified_performed: false,
                        resolver_recognized: false,
                    },
                    &mut sink,
                )
                .expect_err("unstaged DispositionReleased under open objection must refuse 332");
            assert_eq!(err.code(), 332);
            assert_eq!(err.exit_code(), 7);
        }

        // 2. Stages declared with `interlocks = [..., "objection"]` in reserved_acts.toml
        //    (crypt, niche, scattering) and EmbalmingPerformed/CremainsReleased must refuse 332.
        for (act_id, stage) in [
            ("DispositionReleased", Some("crypt")),
            ("DispositionReleased", Some("niche")),
            ("DispositionReleased", Some("scattering")),
            ("EmbalmingPerformed", None),
            ("CremainsReleased", None),
        ] {
            let err = engine
                .check_objection_interlock(
                    &ObjectionCheckInput {
                        world: &w,
                        act_id,
                        jurisdiction: "US-TX",
                        stage,
                        subject: unit,
                        objection_open: true,
                        resolution_verified_performed: false,
                        resolver_recognized: false,
                    },
                    &mut sink,
                )
                .expect_err("act declaring objection interlock must refuse 332");
            assert_eq!(err.code(), 332, "expected 332 for {act_id}:{stage:?}");
            assert_eq!(err.exit_code(), 7);
        }

        // 3. Valid reserved act that does NOT carry the objection interlock (CaseAccepted)
        //    is still allowed while an objection is open.
        assert!(
            engine
                .check_objection_interlock(
                    &ObjectionCheckInput {
                        world: &w,
                        act_id: "CaseAccepted",
                        jurisdiction: "US-TX",
                        stage: None,
                        subject: case,
                        objection_open: true,
                        resolution_verified_performed: false,
                        resolver_recognized: false,
                    },
                    &mut sink,
                )
                .is_ok()
        );

        // 4. Missing G-OBJECTION interlock row in an unchecked registry must fail closed (332),
        //    and deleted/unknown acts resolving Indeterminate must also fail closed (332).
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let acts = std::fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read reserved_acts.toml");
        let interlocks_without_obj =
            std::fs::read_to_string(root.join("registries/interlocks.toml"))
                .expect("read interlocks.toml")
                .replace("id = \"objection\"", "id = \"objection-removed\"");
        let reg_no_obj = ReservedActRegistry::from_toml(&acts, &interlocks_without_obj)
            .expect("parse registry without objection interlock");
        assert!(reg_no_obj.objection_interlock().is_none());
        let engine_no_obj = AuthzEngine::from_registry_unchecked(reg_no_obj);

        let err_missing_il = engine_no_obj
            .check_objection_interlock(
                &ObjectionCheckInput {
                    world: &w,
                    act_id: "DispositionReleased",
                    jurisdiction: "US-TX",
                    stage: Some("retort"),
                    subject: unit,
                    objection_open: true,
                    resolution_verified_performed: false,
                    resolver_recognized: false,
                },
                &mut sink,
            )
            .expect_err("missing G-OBJECTION interlock row must fail closed with 332");
        assert_eq!(err_missing_il.code(), 332);
        assert_eq!(err_missing_il.exit_code(), 7);

        let err_indet = engine
            .check_objection_interlock(
                &ObjectionCheckInput {
                    world: &w,
                    act_id: "DispositionReleased",
                    jurisdiction: "US-TX",
                    stage: Some("unrecognized_stage"),
                    subject: unit,
                    objection_open: true,
                    resolution_verified_performed: false,
                    resolver_recognized: false,
                },
                &mut sink,
            )
            .expect_err("Indeterminate stage under open objection must fail closed with 332");
        assert_eq!(err_indet.code(), 332);
    }
}
