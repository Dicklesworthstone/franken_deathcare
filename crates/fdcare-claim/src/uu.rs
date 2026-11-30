//! Unknown-unknowns (UU) terms and `G-UU` guard (`ADR-CLAIM-04`, `INV-CLAIM-2`, refusal `491`;
//! plan §7.3–§7.5, E020).
//!
//! - Every decision-facing [`Claim`] MUST carry exactly one admissible [`UuTerm`].
//! - Every `ReferenceClass` ε term MUST cite a registered `REFCLASS-...` record from lifted
//!   `crate::lift::refclass::RefClassRegistry`.
//! - **No UU form carries money** (`ADR-CLAIM-04`, re-patterned from mining's priced `UuTerm`).

use crate::lift::refclass::{RefClassId, RefClassRegistry};
use crate::refusal::{ClaimRefusal, ClaimRefusalCode};
use crate::support::encode_str;

/// Uncertainty / unknown-unknowns attachment on a [`Claim`] (`ADR-CLAIM-04`, zero money fields).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UuTerm {
    /// Huber ε-contamination citing a registered `REFCLASS-...` record (`INV-CLAIM-2`).
    ReferenceClass {
        refclass: RefClassId,
        /// Contamination weight in basis points (`1..=10_000`).
        epsilon_bps: u16,
    },
    /// Catch-all residual branch `h_0` bounded below by `floor_bps`.
    CatchAll { h0_bps: u16, floor_bps: u16 },
    /// Decision flip margin with probability structurally `NotStated` (never priced).
    FlipMargin { margin_description: String },
    /// Explicitly non-decision-relevant claim with non-empty justification (inadmissible on
    /// decision-facing claims under `G-UU`).
    NotDecisionRelevant { justification: String },
}

impl UuTerm {
    /// Validate internal well-formedness of this UU term (and refclass registration if
    /// `registry` is supplied). Refuses `491 UnbudgetedUnknowns` (exit `7`) on any violation.
    pub fn validate(&self, registry: Option<&RefClassRegistry>) -> Result<(), ClaimRefusal> {
        match self {
            Self::ReferenceClass {
                refclass,
                epsilon_bps,
            } => {
                if *epsilon_bps == 0 || *epsilon_bps > 10_000 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::UnbudgetedUnknowns,
                        "uu.epsilon_bps",
                        format!("ReferenceClass epsilon_bps={epsilon_bps} must be in 1..=10_000"),
                    ));
                }
                if let Some(reg) = registry
                    && reg.get(refclass).is_none()
                {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::UnbudgetedUnknowns,
                        "uu.refclass",
                        format!(
                            "RefClassId '{}' not found in registered RefClassRegistry (INV-CLAIM-2)",
                            refclass.as_str()
                        ),
                    ));
                }
                Ok(())
            }
            Self::CatchAll { h0_bps, floor_bps } => {
                if *floor_bps == 0 || *h0_bps < *floor_bps || *h0_bps > 10_000 {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::UnbudgetedUnknowns,
                        "uu.h0_bps",
                        format!(
                            "CatchAll h0_bps={h0_bps} must satisfy 0 < floor_bps ({floor_bps}) <= h0_bps <= 10_000"
                        ),
                    ));
                }
                Ok(())
            }
            Self::FlipMargin { margin_description } => {
                if margin_description.trim().is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::UnbudgetedUnknowns,
                        "uu.margin_description",
                        "FlipMargin requires a non-empty margin description (probability is NotStated)",
                    ));
                }
                Ok(())
            }
            Self::NotDecisionRelevant { justification } => {
                if justification.trim().is_empty() {
                    return Err(ClaimRefusal::with_field(
                        ClaimRefusalCode::UnbudgetedUnknowns,
                        "uu.justification",
                        "NotDecisionRelevant requires a non-empty justification",
                    ));
                }
                Ok(())
            }
        }
    }

    /// `G-UU` guard (`INV-CLAIM-2`, refusal `491`, exit `7`): validate that a decision-facing
    /// claim carries one admissible UU term (rejects `None`, rejects `NotDecisionRelevant`, and
    /// verifies every `ReferenceClass` cites a registered `RefClassId`).
    pub fn check_decision_facing(
        uu: Option<&Self>,
        registry: Option<&RefClassRegistry>,
    ) -> Result<(), ClaimRefusal> {
        let Some(term) = uu else {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::UnbudgetedUnknowns,
                "uu",
                "decision-facing claim missing mandatory UuTerm (INV-CLAIM-2)",
            ));
        };
        if matches!(term, Self::NotDecisionRelevant { .. }) {
            return Err(ClaimRefusal::with_field(
                ClaimRefusalCode::UnbudgetedUnknowns,
                "uu",
                "NotDecisionRelevant is inadmissible on a decision-facing claim (INV-CLAIM-2)",
            ));
        }
        term.validate(registry)
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::ReferenceClass {
                refclass,
                epsilon_bps,
            } => {
                out.push(0);
                encode_str(refclass.as_str(), out);
                out.extend_from_slice(&epsilon_bps.to_le_bytes());
            }
            Self::CatchAll { h0_bps, floor_bps } => {
                out.push(1);
                out.extend_from_slice(&h0_bps.to_le_bytes());
                out.extend_from_slice(&floor_bps.to_le_bytes());
            }
            Self::FlipMargin { margin_description } => {
                out.push(2);
                encode_str(margin_description, out);
            }
            Self::NotDecisionRelevant { justification } => {
                out.push(3);
                encode_str(justification, out);
            }
        }
    }
}
