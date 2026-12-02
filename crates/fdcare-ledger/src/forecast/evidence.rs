//! Separate measured evidence from unavailable metrics (`ADR-FCST-09`).
//! Zero is a possible measurement and never a stand-in for missing evidence.
use super::{
    ForecastRefusal, decode_i64_le, decode_u8_le, decode_u16_le, decode_u32_le, map_tape_decode,
};

fn invalid(field: &str, tag: u8) -> ForecastRefusal {
    ForecastRefusal::NonCanonicalScalar {
        field: field.into(),
        detail: format!("invalid optional-evidence or boolean tag {tag}"),
    }
}

fn encode_u16(value: Option<u16>, out: &mut Vec<u8>) {
    out.push(u8::from(value.is_some()));
    if let Some(value) = value {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn encode_i64(value: Option<i64>, out: &mut Vec<u8>) {
    out.push(u8::from(value.is_some()));
    if let Some(value) = value {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn optional_u16<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(Option<u16>, &'a [u8]), ForecastRefusal> {
    let (tag, rest) = decode_u8_le(input, field).map_err(map_tape_decode)?;
    match tag {
        0 => Ok((None, rest)),
        1 => {
            let (value, rest) = decode_u16_le(rest, field).map_err(map_tape_decode)?;
            Ok((Some(value), rest))
        }
        _ => Err(invalid(field, tag)),
    }
}

fn optional_i64<'a>(
    input: &'a [u8],
    field: &'static str,
) -> Result<(Option<i64>, &'a [u8]), ForecastRefusal> {
    let (tag, rest) = decode_u8_le(input, field).map_err(map_tape_decode)?;
    match tag {
        0 => Ok((None, rest)),
        1 => {
            let (value, rest) = decode_i64_le(rest, field).map_err(map_tape_decode)?;
            Ok((Some(value), rest))
        }
        _ => Err(invalid(field, tag)),
    }
}

fn boolean<'a>(input: &'a [u8], field: &'static str) -> Result<(bool, &'a [u8]), ForecastRefusal> {
    let (tag, rest) = decode_u8_le(input, field).map_err(map_tape_decode)?;
    match tag {
        0 => Ok((false, rest)),
        1 => Ok((true, rest)),
        _ => Err(invalid(field, tag)),
    }
}

/// Five separately available calibration measurements. No field implies another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CalibrationAssessment {
    pub marginal_coverage_bps: Option<u16>,
    pub conditional_pit_deviation_bps: Option<u16>,
    pub sharpness_width_ppm: Option<i64>,
    pub skill_vs_baseline_ppm: Option<i64>,
    pub decision_value_ppm: Option<i64>,
}

impl CalibrationAssessment {
    /// No calibration study has supplied any of the five measurements.
    #[must_use]
    pub const fn initial() -> Self {
        Self {
            marginal_coverage_bps: None,
            conditional_pit_deviation_bps: None,
            sharpness_width_ppm: None,
            skill_vs_baseline_ppm: None,
            decision_value_ppm: None,
        }
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_u16(self.marginal_coverage_bps, out);
        encode_u16(self.conditional_pit_deviation_bps, out);
        encode_i64(self.sharpness_width_ppm, out);
        encode_i64(self.skill_vs_baseline_ppm, out);
        encode_i64(self.decision_value_ppm, out);
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (marginal_coverage_bps, rest) = optional_u16(input, "calib.marginal")?;
        let (conditional_pit_deviation_bps, rest) = optional_u16(rest, "calib.conditional")?;
        let (sharpness_width_ppm, rest) = optional_i64(rest, "calib.sharpness")?;
        let (skill_vs_baseline_ppm, rest) = optional_i64(rest, "calib.skill")?;
        let (decision_value_ppm, rest) = optional_i64(rest, "calib.decision_value")?;
        Ok((
            Self {
                marginal_coverage_bps,
                conditional_pit_deviation_bps,
                sharpness_width_ppm,
                skill_vs_baseline_ppm,
                decision_value_ppm,
            },
            rest,
        ))
    }

    fn decode_legacy(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (marginal, rest) = decode_u16_le(input, "calib.marginal").map_err(map_tape_decode)?;
        let (conditional, rest) =
            decode_u16_le(rest, "calib.conditional").map_err(map_tape_decode)?;
        let (sharpness, rest) = decode_i64_le(rest, "calib.sharpness").map_err(map_tape_decode)?;
        let (skill, rest) = decode_i64_le(rest, "calib.skill").map_err(map_tape_decode)?;
        let (decision, rest) =
            decode_i64_le(rest, "calib.decision_value").map_err(map_tape_decode)?;
        // Legacy zeroes were ambiguous. Preserve them as claims to be checked, never
        // silently erase them or treat them as proven absence of an effect.
        Ok((
            Self {
                marginal_coverage_bps: Some(marginal),
                conditional_pit_deviation_bps: Some(conditional),
                sharpness_width_ppm: Some(sharpness),
                skill_vs_baseline_ppm: Some(skill),
                decision_value_ppm: Some(decision),
            },
            rest,
        ))
    }
}

/// Distinct power, information, inference, precision-policy and calibration states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LaneEvidence {
    /// Requires a registered power plan; a resolved-count policy is not a power calculation.
    pub expected_power_bps: Option<u16>,
    pub information_resolved_epochs: u32,
    /// Requires an executable, fully bound sequential study; proper loss alone does not supply it.
    pub sequential_log_e_value_ppm: Option<i64>,
    /// Only the registered count/cluster policy, never statistical validity or calibration.
    pub precision_met: bool,
    pub calibration: CalibrationAssessment,
}

impl LaneEvidence {
    /// Describe actual information and its count policy without inventing a statistical study.
    #[must_use]
    pub const fn descriptive(resolved_epochs: u32, precision_met: bool) -> Self {
        Self {
            expected_power_bps: None,
            information_resolved_epochs: resolved_epochs,
            sequential_log_e_value_ppm: None,
            precision_met,
            calibration: CalibrationAssessment::initial(),
        }
    }

    /// Explain which additional evidence is absent, independently of sample-count policies.
    #[must_use]
    pub fn unavailable_evidence(&self) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if self.expected_power_bps.is_none() {
            reasons.push("no registered power calculation is attached");
        }
        if self.sequential_log_e_value_ppm.is_none() {
            reasons.push("no executable loss transform, frozen release cohort and void schedule are bound to a sequential study");
        }
        if self.calibration.marginal_coverage_bps.is_none() {
            reasons.push("marginal coverage has not been assessed");
        }
        if self.calibration.conditional_pit_deviation_bps.is_none() {
            reasons.push("conditional calibration has not been assessed on registered cells");
        }
        if self.calibration.sharpness_width_ppm.is_none() {
            reasons.push("predictive sharpness has not been assessed");
        }
        if self.calibration.skill_vs_baseline_ppm.is_none() {
            reasons.push("paired skill against the registered baseline has not been assessed");
        }
        if self.calibration.decision_value_ppm.is_none() {
            reasons.push("decision value has not been assessed");
        }
        reasons
    }

    pub fn encode_canonical(&self, out: &mut Vec<u8>) {
        encode_u16(self.expected_power_bps, out);
        out.extend_from_slice(&self.information_resolved_epochs.to_le_bytes());
        encode_i64(self.sequential_log_e_value_ppm, out);
        out.push(u8::from(self.precision_met));
        self.calibration.encode_canonical(out);
    }

    pub fn decode_canonical(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (expected_power_bps, rest) = optional_u16(input, "lane_evidence.power")?;
        let (information_resolved_epochs, rest) =
            decode_u32_le(rest, "lane_evidence.info").map_err(map_tape_decode)?;
        let (sequential_log_e_value_ppm, rest) = optional_i64(rest, "lane_evidence.log_e")?;
        let (precision_met, rest) = boolean(rest, "lane_evidence.precision_met")?;
        let (calibration, rest) = CalibrationAssessment::decode_canonical(rest)?;
        Ok((
            Self {
                expected_power_bps,
                information_resolved_epochs,
                sequential_log_e_value_ppm,
                precision_met,
                calibration,
            },
            rest,
        ))
    }

    pub(super) fn decode_legacy(input: &[u8]) -> Result<(Self, &[u8]), ForecastRefusal> {
        let (power, rest) = decode_u16_le(input, "lane_evidence.power").map_err(map_tape_decode)?;
        let (information_resolved_epochs, rest) =
            decode_u32_le(rest, "lane_evidence.info").map_err(map_tape_decode)?;
        let (log_e, rest) = decode_i64_le(rest, "lane_evidence.log_e").map_err(map_tape_decode)?;
        let (precision_met, rest) = boolean(rest, "lane_evidence.precision_met")?;
        let (calibration, rest) = CalibrationAssessment::decode_legacy(rest)?;
        Ok((
            Self {
                expected_power_bps: Some(power),
                information_resolved_epochs,
                sequential_log_e_value_ppm: Some(log_e),
                precision_met,
                calibration,
            },
            rest,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_evidence_round_trips_and_zero_is_not_absence() {
        let absent = LaneEvidence::descriptive(3, true);
        assert_eq!(absent.unavailable_evidence().len(), 7);
        let measured = LaneEvidence {
            expected_power_bps: Some(0),
            information_resolved_epochs: 3,
            sequential_log_e_value_ppm: Some(0),
            precision_met: true,
            calibration: CalibrationAssessment {
                marginal_coverage_bps: Some(0),
                conditional_pit_deviation_bps: Some(0),
                sharpness_width_ppm: Some(0),
                skill_vs_baseline_ppm: Some(-7),
                decision_value_ppm: Some(0),
            },
        };
        assert!(measured.unavailable_evidence().is_empty());
        for evidence in [absent, measured] {
            let mut bytes = Vec::new();
            evidence.encode_canonical(&mut bytes);
            let (decoded, rest) = LaneEvidence::decode_canonical(&bytes).unwrap();
            assert_eq!(decoded, evidence);
            assert!(rest.is_empty());
            for end in 0..bytes.len() {
                assert!(LaneEvidence::decode_canonical(&bytes[..end]).is_err());
            }
            bytes[0] = 2;
            assert_eq!(
                LaneEvidence::decode_canonical(&bytes).unwrap_err().code(),
                248
            );
        }
        assert_ne!(absent, measured);
    }
}
