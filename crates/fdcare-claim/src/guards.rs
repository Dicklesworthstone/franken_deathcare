//! Claim guards (`G-UU`, `G-EXEC`, `G-ABS`, `G-AOA`, `G-MEAS`, `G-WORLD`, `G-REQ`, `G-ASSERT`,
//! `G-CAT`, `G-EFFECT`, `G-SCEN`), `INV-CLAIM-5` consumer sink barrier, `NL-16` bound straddle
//! evaluation, and `NL-18` register-state transition guard (plan §7.5–§7.6).

use fdcare_core::acts::HumanActRef;
use fdcare_core::ids::{ClaimId, WorldRef};
use fdcare_core::time::DcInstant;
use fdcare_core::units::{
    BoundEval, BoundIndeterminate, ExactRational, TempScale, TemperatureReading,
};

use crate::claim::{CalibrationFlag, Claim, ClaimView};
use crate::lift::epistemic::{AoaStatus, EvidenceClass, KnowledgeState};
use crate::lift::refclass::RefClassRegistry;
use crate::measurand::{
    FamilyKind, IndetReason, MeasurandFamily, RegisteredRenderer, Representation, Tri,
};
use crate::refusal::{ClaimRefusal, ClaimRefusalCode};
use crate::uu::UuTerm;

/// Rendering sink classification (`INV-CLAIM-5`: claims NEVER render to a consumer sink).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenderSink {
    StaffConsole,
    OwnerReport,
    AgentEnvelope,
    /// Forbidden sink for claims (`INV-CLAIM-5`, `INV-P9`): consumer bytes come only from §17 kernel.
    ConsumerFacing,
}

/// `INV-CLAIM-5`: a claim never renders to a consumer sink.
pub fn guard_consumer_sink_forbidden(sink: RenderSink) -> Result<(), ClaimRefusal> {
    if sink == RenderSink::ConsumerFacing {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::NoClaimWording,
            "INV-CLAIM-5: Claim cannot render to a consumer sink; consumer bytes come only from the template/price kernel",
        ));
    }
    Ok(())
}

/// G-UU (491, exit 7). The default is FlipMargin only. An isolated
/// decision registry is an explicit Sim control, never a browsing catalog.
pub fn guard_uu(claim: &Claim, registry: Option<&RefClassRegistry>) -> Result<(), ClaimRefusal> {
    let permitted = registry.filter(|_| claim.world().kind() == fdcare_core::ids::WorldKind::Sim);
    UuTerm::check_decision_facing(claim.uu(), permitted)
}

/// `G-EXEC` (refusal `493`, exit `7`; `201` if `NotObservable` when a number is demanded):
/// outside `Known` and `Estimated`, renderers must display the knowledge state, never a number.
pub fn guard_exec_numeric_render(claim: &Claim) -> Result<(), ClaimRefusal> {
    if claim.repr().is_refused() {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::IndeterminateRenderedAsNumber,
            "G-EXEC: Refused claim cannot render as a number",
        ));
    }
    match claim.state() {
        KnowledgeState::Known | KnowledgeState::Estimated => {
            if matches!(claim.repr(), Representation::Category(_)) {
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::CategoryAsNumber,
                    "G-CAT: Category claim cannot render as a number",
                ));
            }
            if matches!(claim.repr(), Representation::Requirement(_)) {
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::RequirementAsNumber,
                    "G-REQ (NL-15): Requirement claim cannot render as a number",
                ));
            }
            Ok(())
        }
        KnowledgeState::NotObservable => Err(ClaimRefusal::new(
            ClaimRefusalCode::NotObservable,
            "G-EXEC: NotObservable claim cannot render as a number",
        )),
        KnowledgeState::Redacted => Err(ClaimRefusal::new(
            ClaimRefusalCode::RedactedInput,
            "G-EXEC: Redacted claim cannot render as a number",
        )),
        KnowledgeState::Conflicted => Err(ClaimRefusal::new(
            ClaimRefusalCode::ConflictedSources,
            "G-EXEC: Conflicted claim requires reconciliation, never a number",
        )),
        other => Err(ClaimRefusal::new(
            ClaimRefusalCode::IndeterminateRenderedAsNumber,
            format!("G-EXEC: claim in state {other:?} must render its state, never a number"),
        )),
    }
}

/// `G-ABS` (`209 AbsenceNotEvidence`, exit `3`): check lawful negative likelihood update at `now`.
pub fn guard_absence_negative_update(claim: &Claim, now: DcInstant) -> Result<u16, ClaimRefusal> {
    let Some(abs) = claim.absence() else {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::AbsenceNotEvidence,
            "claim carries no AbsenceClass for negative update",
        ));
    };
    abs.check_negative_likelihood_update(now)
}

/// `G-AOA` (`203 OutsideAoa`, exit `3`): a transferred absolute probability outside its area of
/// applicability is refused.
pub fn guard_aoa(claim: &Claim) -> Result<(), ClaimRefusal> {
    if let EvidenceClass::Transferred { aoa } = claim.evidence()
        && aoa != AoaStatus::Inside
    {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::OutsideAoa,
            format!("G-AOA: transferred claim has AoaStatus::{aoa:?} (must be Inside)"),
        ));
    }
    if claim.validity().aoa == AoaStatus::Outside {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::OutsideAoa,
            "G-AOA: claim validity AOA is Outside",
        ));
    }
    Ok(())
}

/// `G-MEAS` (`207 MeasurandFamilyMix`, exit `3`): family transition requires a matching registered renderer.
pub fn guard_measurand_family_transition(
    from: FamilyKind,
    to: FamilyKind,
    renderer: Option<&RegisteredRenderer>,
) -> Result<(), ClaimRefusal> {
    if from == to {
        return Ok(());
    }
    match renderer {
        Some(r) if r.from_kind() == from && r.to_kind() == to => Ok(()),
        _ => Err(ClaimRefusal::new(
            ClaimRefusalCode::MeasurandFamilyMix,
            format!(
                "G-MEAS (NL-9): mixing {} into {} requires a registered renderer",
                from.as_str(),
                to.as_str()
            ),
        )),
    }
}

/// `G-WORLD` (`208 ClaimWorldMismatch` / `244 CrossWorldMerge`, exit `3`).
pub fn guard_world_match(claim: &Claim, expected_world: &WorldRef) -> Result<(), ClaimRefusal> {
    if claim.world().kind() != expected_world.kind() {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::CrossWorldMerge,
            format!(
                "G-WORLD (NL-10): claim world kind {:?} != expected {:?}",
                claim.world().kind(),
                expected_world.kind()
            ),
        ));
    }
    if claim.world().instance() != expected_world.instance() {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::ClaimWorldMismatch,
            format!(
                "G-WORLD: claim world instance '{}' != expected '{}'",
                claim.world().instance().as_str(),
                expected_world.instance().as_str()
            ),
        ));
    }
    Ok(())
}

/// `G-REQ` (`497 RequirementAsNumber`, exit `7`; `NL-15`): Requirement outcome can never be
/// extracted as a number, price, probability, or score term.
pub fn guard_requirement_not_number(claim: &Claim) -> Result<(), ClaimRefusal> {
    if matches!(claim.family(), MeasurandFamily::Requirement { .. })
        || matches!(claim.repr(), Representation::Requirement(_))
    {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::RequirementAsNumber,
            "G-REQ (NL-15): Requirement outcome can never become a number, price, probability, or score",
        ));
    }
    Ok(())
}

/// `G-CAT` (`495 CategoryAsNumber`, exit `7`; `INV-CLAIM-3`): Category cannot map to a number.
pub fn guard_category_not_number(claim: &Claim) -> Result<(), ClaimRefusal> {
    if matches!(claim.repr(), Representation::Category(_)) {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::CategoryAsNumber,
            "G-CAT: Category value cannot map to a number or score",
        ));
    }
    Ok(())
}

/// `G-SCEN` (`207 MeasurandFamilyMix`, exit `3`; `NL-20`): Scenario claim can NEVER write to a
/// factual field, register, or factual knowledge state.
pub fn guard_scenario_not_factual(claim: &Claim) -> Result<(), ClaimRefusal> {
    if claim.family().is_scenario() {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::MeasurandFamilyMix,
            "G-SCEN (NL-20): Scenario claim can never be written into a factual claim or register",
        ));
    }
    Ok(())
}

/// `G-CALIB` (`204 CalibrationRequired`, exit `3`; `NL-4`, `NL-8`, `NL-12`): verify a `ClaimView`
/// carries `CalibrationFlag::Calibrated` from the forecast ledger.
pub fn guard_calibration_required(view: &ClaimView<'_>) -> Result<(), ClaimRefusal> {
    match view.calibration() {
        CalibrationFlag::Calibrated { .. } => Ok(()),
        other => Err(ClaimRefusal::new(
            ClaimRefusalCode::CalibrationRequired,
            format!("G-CALIB (NL-8): calibrated forecast record required, got {other:?}"),
        )),
    }
}

/// `G-CLAIM` (`494 NakedNumber`, exit `7`; `INV-P2`): refuse any untyped raw float crossing a
/// boundary without a `Claim` envelope.
pub fn guard_no_naked_number(context: &str) -> Result<(), ClaimRefusal> {
    Err(ClaimRefusal::new(
        ClaimRefusalCode::NakedNumber,
        format!("INV-P2: naked number refused at boundary '{context}'; wrap in a Claim"),
    ))
}

/// `G-CLAIM` (`200 NoClaimInDomain`, exit `3`): check query instant `at` lies inside `claim.validity()`.
pub fn guard_in_validity_domain(claim: &Claim, at: DcInstant) -> Result<(), ClaimRefusal> {
    if !claim.validity().contains(at) {
        return Err(ClaimRefusal::new(
            ClaimRefusalCode::NoClaimInDomain,
            format!(
                "query instant {} outside validity [{}..={}] for domain '{}'",
                at,
                claim.validity().valid_from,
                claim.validity().valid_to,
                claim.validity().domain_tag
            ),
        ));
    }
    Ok(())
}

/// Evidence offered to move a register state under **NL-18** (`G-ASSERT`, `205`).
///
/// Notice matching signatures or label strings on an `Assertion` NEVER corroborate it!
#[derive(Clone, Debug)]
pub enum RegisterUpdateEvidence<'a> {
    /// Attempting to update a register directly from a claim (refuses `205` if `Assertion`
    /// or `Scenario`!).
    Claim {
        claim: &'a Claim,
        /// Even if caller presents matching signatures or identical label strings, an
        /// `Assertion` STILL refuses `205` (`GATE-CLAIM-01`)!
        matching_signature_or_label: Option<&'a str>,
    },
    /// Completed human phase record (`HumanActRef`) named by the kernel rule (NL-18).
    CompletedPhaseRecord { act: HumanActRef },
    /// Newly validated independent non-Assertion factual evidence (e.g. authenticated operating
    /// log reviewed through provenance, superseding an unknown factual claim; `GATE-CLAIM-01`).
    IndependentValidatedEvidence {
        claim: &'a Claim,
        reviewer_act: HumanActRef,
    },
}

/// `G-ASSERT` (`205 AssertionCannotChangeState`, exit `3`; `NL-18`, `ADR-CLAIM-05`):
/// verify whether `evidence` is admissible to transition a register state.
///
/// - Any `EvidenceClass::Assertion` ALWAYS refuses **`205`** — even when paired with matching
///   signatures or identical label strings (`GATE-CLAIM-01`).
/// - Any `MeasurandFamily::Scenario` refuses **`207`** (`NL-20`).
/// - A completed `HumanActRef` phase record or newly validated independent non-Assertion factual
///   evidence (`Measured` / `Derived` backed by review provenance) succeeds!
pub fn guard_register_state_transition(
    evidence: RegisterUpdateEvidence<'_>,
) -> Result<(), ClaimRefusal> {
    match evidence {
        RegisterUpdateEvidence::Claim {
            claim,
            matching_signature_or_label,
        } => {
            guard_scenario_not_factual(claim)?;
            if matches!(claim.evidence(), EvidenceClass::Assertion { .. }) {
                let extra = matching_signature_or_label
                    .map(|s| {
                        format!(" (matching signature/label '{s}' never corroborates an Assertion)")
                    })
                    .unwrap_or_default();
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::AssertionCannotChangeState,
                    format!("G-ASSERT (NL-18): Assertion cannot move register state{extra}"),
                ));
            }
            if !matches!(
                claim.evidence(),
                EvidenceClass::Measured | EvidenceClass::Derived
            ) {
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::AssertionCannotChangeState,
                    format!(
                        "G-ASSERT (NL-18): evidence class {:?} cannot move register state without independent Measured/Derived evidence or HumanActRef",
                        claim.evidence()
                    ),
                ));
            }
            if !matches!(
                claim.state(),
                KnowledgeState::Known | KnowledgeState::Estimated
            ) {
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::AssertionCannotChangeState,
                    format!(
                        "G-ASSERT (NL-18): non-concrete state {:?} cannot move register state",
                        claim.state()
                    ),
                ));
            }
            Ok(())
        }
        RegisterUpdateEvidence::CompletedPhaseRecord { .. } => Ok(()),
        RegisterUpdateEvidence::IndependentValidatedEvidence { claim, .. } => {
            guard_scenario_not_factual(claim)?;
            if matches!(claim.evidence(), EvidenceClass::Assertion { .. }) {
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::AssertionCannotChangeState,
                    "G-ASSERT (NL-18): Assertion cannot masquerade as independent validated evidence",
                ));
            }
            if !matches!(
                claim.evidence(),
                EvidenceClass::Measured | EvidenceClass::Derived
            ) {
                return Err(ClaimRefusal::new(
                    ClaimRefusalCode::AssertionCannotChangeState,
                    format!(
                        "G-ASSERT (NL-18): independent register update requires Measured or Derived evidence, got {:?}",
                        claim.evidence()
                    ),
                ));
            }
            Ok(())
        }
    }
}

/// **NL-16:** Evaluate a measured [`TemperatureReading`] interval against an exact legal max bound
/// in the edition's scale (`TempScale`), returning `Tri::Met` ONLY if the entire interval satisfies
/// the bound, `Tri::NotMet` if the entire interval violates it, and
/// `Tri::Indeterminate(IndetReason::BoundStraddled)` on any straddle (e.g. `4.4 °C` vs `40 °F`).
pub fn evaluate_temperature_bound_nl16(
    reading: &TemperatureReading,
    max_bound: ExactRational,
    bound_scale: TempScale,
    evidence_claim_id: ClaimId,
) -> Result<Tri, ClaimRefusal> {
    let eval = reading
        .evaluate_max_bound(max_bound, bound_scale)
        .map_err(|e| ClaimRefusal::new(ClaimRefusalCode::NonCanonicalScalar, e.to_string()))?;
    Ok(match eval {
        BoundEval::Satisfied => Tri::Met {
            evidence: vec![evidence_claim_id],
        },
        BoundEval::Violated => Tri::NotMet {
            evidence: vec![evidence_claim_id],
        },
        BoundEval::Indeterminate(BoundIndeterminate::BoundStraddled { .. }) => {
            Tri::Indeterminate(IndetReason::BoundStraddled)
        }
        BoundEval::Indeterminate(BoundIndeterminate::MissingEvidence) => {
            Tri::Indeterminate(IndetReason::Missing)
        }
    })
}
