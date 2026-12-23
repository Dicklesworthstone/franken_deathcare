//! Unknown-unknowns (UU) terms and `G-UU` guard (`ADR-CLAIM-04`, `INV-CLAIM-2`, refusal `491`;
//! plan §7.3–§7.5, E020).
//!
//! - Every decision-facing [`Claim`] MUST carry exactly one admissible [`UuTerm`].
//! - Every `ReferenceClass` ε term MUST cite a registered `REFCLASS-...` record from lifted
//!   `crate::lift::refclass::RefClassRegistry`.
//! - **No UU form carries money** (`ADR-CLAIM-04`, re-patterned from mining's priced `UuTerm`).

use crate::lift::refclass::{RefClassId, RefClassRegistry, RefClassStatus};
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
    /// Structural check for historical terms. An optional registry can also
    /// check the spelling against its entries. Use [Self::check_decision_facing]
    /// for G-UU. Decoding a historical term never establishes admission.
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

    /// G-UU (491, exit 7). OPEN-CLAIM-2 defaults to a flip margin. Only
    /// an explicitly supplied decision registry can authorize a reference
    /// weight for an isolated control. Never pass an inspection catalog.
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
        term.validate(registry)?;
        let refuse = |field, detail: &str| {
            ClaimRefusal::with_field(ClaimRefusalCode::UnbudgetedUnknowns, field, detail)
        };
        match term {
            Self::FlipMargin { .. } => Ok(()),
            Self::NotDecisionRelevant { .. } => Err(refuse(
                "uu",
                "NotDecisionRelevant cannot support a decision (INV-CLAIM-2)",
            )),
            Self::CatchAll { .. } => Err(refuse(
                "uu",
                "OPEN-CLAIM-2 has no admitted catch-all policy",
            )),
            Self::ReferenceClass {
                refclass,
                epsilon_bps,
            } => {
                let row = registry.and_then(|set| set.get(refclass)).ok_or_else(|| {
                    refuse(
                        "uu.refclass",
                        "a reference weight requires a decision registry",
                    )
                })?;
                if row.status != RefClassStatus::Verified {
                    return Err(refuse(
                        "uu.refclass",
                        "unreviewed evidence is for inspection only",
                    ));
                }
                if row.epsilon_bps != *epsilon_bps {
                    return Err(refuse(
                        "uu.epsilon_bps",
                        "weight differs from the authorized class",
                    ));
                }
                Ok(())
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL: &str = r#"
schema_version = 1
[[refclass]]
id = "REFCLASS-CONTROL"
domain = "sim"
population = "isolated"
n = 1
period = "control"
inclusion_rule = "single case"
similarity_justification = "same simulated case"
status = "verified"
epsilon_bps = 500
ref_mean_multiplier_bps = 10000
ref_std_multiplier_bps = 0
source_document = "uu.rs"
source_e_ids = "CONTROL"
"#;

    fn rejected(term: Option<&UuTerm>, registry: Option<&RefClassRegistry>) {
        let err = UuTerm::check_decision_facing(term, registry).unwrap_err();
        assert_eq!((err.code(), err.exit_code(), err.guard()), (491, 7, "G-UU"));
        assert_eq!(err.fix(), ClaimRefusalCode::UnbudgetedUnknowns.fix());
        assert!(!err.fix().is_empty());
    }

    #[test]
    fn structural_terms_are_inspectable_but_only_a_margin_passes_by_default() {
        rejected(None, None);
        for term in [
            UuTerm::NotDecisionRelevant {
                justification: "context only".into(),
            },
            UuTerm::CatchAll {
                h0_bps: 20,
                floor_bps: 10,
            },
        ] {
            term.validate(None).unwrap();
            rejected(Some(&term), None);
            rejected(
                Some(&term),
                Some(&RefClassRegistry::parse(CONTROL).unwrap()),
            );
        }
        rejected(
            Some(&UuTerm::FlipMargin {
                margin_description: "  ".into(),
            }),
            None,
        );
        let margin = UuTerm::FlipMargin {
            margin_description: "flips at two extra calls".into(),
        };
        UuTerm::check_decision_facing(Some(&margin), None).unwrap();
    }

    #[test]
    fn a_reference_weight_requires_the_exact_admitted_row() {
        let allowed = RefClassRegistry::parse(CONTROL).unwrap();
        let inspection =
            RefClassRegistry::parse(&CONTROL.replace("verified", "unverified")).unwrap();
        let reference = |id, epsilon_bps| UuTerm::ReferenceClass {
            refclass: RefClassId::parse(id).unwrap(),
            epsilon_bps,
        };
        let term = reference("REFCLASS-CONTROL", 500);
        term.validate(None).unwrap();
        term.validate(Some(&inspection)).unwrap();
        UuTerm::check_decision_facing(Some(&term), Some(&allowed)).unwrap();
        rejected(Some(&term), None);
        rejected(Some(&term), Some(&RefClassRegistry::default()));
        rejected(Some(&term), Some(&inspection));
        rejected(Some(&reference("REFCLASS-OTHER", 500)), Some(&allowed));
        for epsilon in [0, 499, 501, 10_001, u16::MAX] {
            rejected(
                Some(&reference("REFCLASS-CONTROL", epsilon)),
                Some(&allowed),
            );
        }
    }
}
