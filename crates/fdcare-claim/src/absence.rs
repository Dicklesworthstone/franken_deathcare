//! Absence classes A0–A4 and A2 decay law (`ADR-CLAIM-03`, `NL-11`, `G-ABS` refusal `209`;
//! plan §7.4–§7.5, `OPEN-CLAIM-1`).
//!
//! - **A0 (Not looked)** and **A1 (Insensitive)**: yield `KnowledgeState::NotObservable`,
//!   NEVER become "absent", and refuse `209 AbsenceNotEvidence` on any negative update.
//! - **A2 (Sensitive, none found)**: decays to A1 at the next register event in the subject
//!   or after `decay_days` (`OPEN-CLAIM-1` fail-closed default: 90 days), and refuses `209`
//!   outside extent, below `q_min_bps`, or past decay.
//! - **A3 (Sub-threshold)**: positive bounded mark (`KnowledgeState::Known`).
//! - **A4 (Unrecorded effort)**: Manski bounds (`KnowledgeState::Unknown`); refuses `209` on
//!   likelihood update.

use fdcare_core::time::{DcInstant, MICROS_PER_DAY};
use fdcare_core::units::ExactRational;

use crate::lift::epistemic::KnowledgeState;
use crate::refusal::{ClaimRefusal, ClaimRefusalCode};

/// Default A2 decay horizon (`OPEN-CLAIM-1`, §7.6): 90 days.
pub const DEFAULT_A2_DECAY_DAYS: u16 = 90;

/// Absence class carried on negative / none-found statements (`ADR-CLAIM-03`, §7.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AbsenceClass {
    /// A0: Never looked / unprobed section or no public list. Enters likelihood as nothing.
    A0NotLooked,
    /// A1: Insensitive channel (e.g. complaint-only custody monitoring). Enters likelihood as nothing.
    A1Insensitive { hazard_logged: bool },
    /// A2: Sensitive probe with none found; decays with register events or elapsed days.
    A2SensitiveNoneFound {
        /// Detection sensitivity in basis points (`0..=10_000`).
        q_bps: u16,
        /// Minimum admissible sensitivity in basis points (`0..=10_000`).
        q_min_bps: u16,
        /// Instant of the probe / reconciliation.
        observed_at: DcInstant,
        /// Decay window in calendar days (`OPEN-CLAIM-1` default: 90 days).
        decay_days: u16,
        /// Number of subsequent register events affecting the subject since `observed_at`.
        register_events_since: u32,
        /// Whether the query falls inside the probe's spatial/entity extent.
        within_extent: bool,
    },
    /// A3: Positive, bounded measurement below threshold (e.g. `39.5 F <= 40 F`).
    A3SubThreshold { bound_margin: ExactRational },
    /// A4: Unrecorded effort ("reconciled in 2019", no worksheet); Manski bounds only.
    A4UnrecordedEffort,
}

impl AbsenceClass {
    /// Return `true` iff an `A2SensitiveNoneFound` probe has decayed into `A1` (`OPEN-CLAIM-1`:
    /// next register event in the subject or elapsed time `> decay_days`).
    #[must_use]
    pub fn is_a2_decayed(&self, now: DcInstant) -> bool {
        match *self {
            Self::A2SensitiveNoneFound {
                observed_at,
                decay_days,
                register_events_since,
                ..
            } => {
                if register_events_since > 0 {
                    return true;
                }
                let elapsed = now.as_micros().saturating_sub(observed_at.as_micros());
                let max_us = i64::from(decay_days).saturating_mul(MICROS_PER_DAY);
                elapsed < 0 || elapsed > max_us
            }
            _ => false,
        }
    }

    /// Derive the effective [`AbsenceClass`] at `now` after applying the `A2 -> A1` decay rule (NL-11).
    #[must_use]
    pub fn effective_at(&self, now: DcInstant) -> Self {
        if self.is_a2_decayed(now) {
            Self::A1Insensitive {
                hazard_logged: true,
            }
        } else {
            self.clone()
        }
    }

    /// Derive the normative [`KnowledgeState`] from this absence class at `now` (plan §7.4 table, NL-11).
    ///
    /// - `A0` / `A1` -> `NotObservable` (NEVER `Known` / "absent")
    /// - `A2` (active, in extent, `q_bps >= q_min_bps`) -> `Estimated`; past decay -> `Stale`;
    ///   below `q_min_bps` or out of extent -> `NotObservable`
    /// - `A3` -> `Known`
    /// - `A4` -> `Unknown`
    #[must_use]
    pub fn derived_knowledge_state(&self, now: DcInstant) -> KnowledgeState {
        match *self {
            Self::A0NotLooked | Self::A1Insensitive { .. } => KnowledgeState::NotObservable,
            Self::A2SensitiveNoneFound {
                q_bps,
                q_min_bps,
                within_extent,
                ..
            } => {
                if self.is_a2_decayed(now) {
                    KnowledgeState::Stale
                } else if !within_extent || q_bps < q_min_bps {
                    KnowledgeState::NotObservable
                } else {
                    KnowledgeState::Estimated
                }
            }
            Self::A3SubThreshold { .. } => KnowledgeState::Known,
            Self::A4UnrecordedEffort => KnowledgeState::Unknown,
        }
    }

    /// `G-ABS` guard (`209 AbsenceNotEvidence`, exit `3`): check whether a negative likelihood
    /// update is lawful at `now`.
    ///
    /// Returns `Ok(q_bps)` ONLY for an active, in-extent, non-decayed `A2` with `q_bps >= q_min_bps`.
    /// Refuses `209` for `A0`, `A1`, `A4`, out-of-extent `A2`, below-threshold `q_bps`, or decayed `A2`.
    pub fn check_negative_likelihood_update(&self, now: DcInstant) -> Result<u16, ClaimRefusal> {
        match *self {
            Self::A0NotLooked => Err(ClaimRefusal::new(
                ClaimRefusalCode::AbsenceNotEvidence,
                "A0 (not looked) never enters likelihood or implies absence (NL-11)",
            )),
            Self::A1Insensitive { .. } => Err(ClaimRefusal::new(
                ClaimRefusalCode::AbsenceNotEvidence,
                "A1 (insensitive channel) never enters likelihood or implies absence (NL-11)",
            )),
            Self::A4UnrecordedEffort => Err(ClaimRefusal::new(
                ClaimRefusalCode::AbsenceNotEvidence,
                "A4 (unrecorded effort) carries Manski bounds only, never a negative likelihood update",
            )),
            Self::A3SubThreshold { .. } => Err(ClaimRefusal::new(
                ClaimRefusalCode::AbsenceNotEvidence,
                "A3 is a positive sub-threshold measurement, not a negative absence update",
            )),
            Self::A2SensitiveNoneFound {
                q_bps,
                q_min_bps,
                within_extent,
                register_events_since,
                decay_days,
                ..
            } => {
                if !within_extent {
                    return Err(ClaimRefusal::new(
                        ClaimRefusalCode::AbsenceNotEvidence,
                        "A2 negative update outside probe extent",
                    ));
                }
                if q_bps < q_min_bps || q_bps > 10_000 {
                    return Err(ClaimRefusal::new(
                        ClaimRefusalCode::AbsenceNotEvidence,
                        format!("A2 sensitivity q_bps={q_bps} below q_min_bps={q_min_bps}"),
                    ));
                }
                if self.is_a2_decayed(now) {
                    return Err(ClaimRefusal::new(
                        ClaimRefusalCode::AbsenceNotEvidence,
                        format!(
                            "A2 decayed to A1 (register_events_since={register_events_since}, decay_days={decay_days})"
                        ),
                    ));
                }
                Ok(q_bps)
            }
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        match self {
            Self::A0NotLooked => out.push(0),
            Self::A1Insensitive { hazard_logged } => {
                out.push(1);
                out.push(u8::from(*hazard_logged));
            }
            Self::A2SensitiveNoneFound {
                q_bps,
                q_min_bps,
                observed_at,
                decay_days,
                register_events_since,
                within_extent,
            } => {
                out.push(2);
                out.extend_from_slice(&q_bps.to_le_bytes());
                out.extend_from_slice(&q_min_bps.to_le_bytes());
                out.extend_from_slice(&observed_at.as_micros().to_le_bytes());
                out.extend_from_slice(&decay_days.to_le_bytes());
                out.extend_from_slice(&register_events_since.to_le_bytes());
                out.push(u8::from(*within_extent));
            }
            Self::A3SubThreshold { bound_margin } => {
                out.push(3);
                out.extend_from_slice(&bound_margin.num().to_le_bytes());
                out.extend_from_slice(&bound_margin.den().to_le_bytes());
            }
            Self::A4UnrecordedEffort => out.push(4),
        }
    }
}
