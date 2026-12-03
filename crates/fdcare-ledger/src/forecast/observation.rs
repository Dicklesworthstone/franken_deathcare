//! Typed, versioned scoring observations linked to authenticated tape resolutions.
//!
//! FDCO v1 categorical bytes keep their original identities. FDCO v2 explicitly
//! tags signed numeric microunits; a numeric value can never be read as a category.

use super::{ForecastRecord, ForecastRefusal};

const CATEGORY_V1: &[u8; 6] = b"FDCO\x01\x00";
const NUMERIC_V2: &[u8; 7] = b"FDCO\x02\x00\x01";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ForecastObservation {
    Category(usize),
    NumericMicrounits(i64),
}

impl ForecastObservation {
    pub(crate) fn score(self, record: &ForecastRecord) -> Result<i64, ForecastRefusal> {
        match self {
            Self::Category(index) => record
                .distribution
                .score_categorical_outcome(index, &record.scoring_rule),
            Self::NumericMicrounits(value) => record
                .distribution
                .score_numeric_outcome(value, &record.scoring_rule),
        }
    }

    pub(crate) fn to_canonical_bytes(self) -> Result<Vec<u8>, ForecastRefusal> {
        let (header, value) = match self {
            Self::Category(index) => (
                CATEGORY_V1.as_slice(),
                u64::try_from(index)
                    .map_err(|_| ForecastRefusal::ScoreOutsideLossSpan {
                        field: "outcome_category_index".into(),
                        detail: "category does not fit the storage format".into(),
                    })?
                    .to_le_bytes(),
            ),
            Self::NumericMicrounits(value) => (NUMERIC_V2.as_slice(), value.to_le_bytes()),
        };
        let mut bytes = header.to_vec();
        bytes.extend_from_slice(&value);
        Ok(bytes)
    }

    pub(crate) fn decode_canonical(bytes: &[u8]) -> Option<Self> {
        if let Some(value) = bytes.strip_prefix(CATEGORY_V1) {
            let index = u64::from_le_bytes(value.try_into().ok()?);
            return usize::try_from(index).ok().map(Self::Category);
        }
        let value = bytes.strip_prefix(NUMERIC_V2)?;
        Some(Self::NumericMicrounits(i64::from_le_bytes(
            value.try_into().ok()?,
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorical_v1_bytes_keep_their_original_identity() {
        let bytes = b"FDCO\x01\x00\x02\x00\x00\x00\x00\x00\x00\x00";
        assert_eq!(
            ForecastObservation::Category(2)
                .to_canonical_bytes()
                .unwrap(),
            bytes
        );
        assert_eq!(
            ForecastObservation::decode_canonical(bytes),
            Some(ForecastObservation::Category(2))
        );
    }

    #[test]
    fn numeric_v2_preserves_signed_boundaries_and_rejects_malformed_encodings() {
        for value in [i64::MIN, -1, 0, 1, i64::MAX] {
            let observation = ForecastObservation::NumericMicrounits(value);
            let bytes = observation.to_canonical_bytes().unwrap();
            assert!(bytes.starts_with(NUMERIC_V2));
            assert_eq!(
                ForecastObservation::decode_canonical(&bytes),
                Some(observation)
            );
            for len in 0..bytes.len() {
                assert_eq!(ForecastObservation::decode_canonical(&bytes[..len]), None);
            }
            let mut trailing = bytes.clone();
            trailing.push(0);
            assert_eq!(ForecastObservation::decode_canonical(&trailing), None);
            let mut unknown_tag = bytes;
            unknown_tag[6] = 2;
            assert_eq!(ForecastObservation::decode_canonical(&unknown_tag), None);
        }
    }
}
