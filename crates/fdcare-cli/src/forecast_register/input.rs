//! Untrusted submission bytes supply only a predictive distribution. The Sim operator
//! provisions immutable, content-addressed slot templates inside the world/tenant partition.
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use fdcare_claim::envelope::{JsonValue, parse_json_bounded};
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_ledger::forecast::{
    CutoffRule, ForecastDistribution, ForecastPurpose, ForecastRecord, PrincipalKind,
    RegistrationRule,
};
use fdcare_ledger::source_resolver::SourceResolverBinding;
use fdcare_ledger::tape::Section10Lane;

use crate::{ParsedArgs, store_read::ReadError};

const MAX_FILE: usize = 128 * 1024;

fn read_file(path: &Path) -> Result<Vec<u8>, ReadError> {
    let invalid =
        || ReadError::usage("forecast input must be an available regular file of at most 128 KiB");
    let meta = fs::symlink_metadata(path).map_err(|_| invalid())?;
    if !meta.is_file() || meta.len() > MAX_FILE as u64 {
        return Err(invalid());
    }
    let file = File::open(path).map_err(|_| invalid())?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() > MAX_FILE {
        return Err(invalid());
    }
    Ok(bytes)
}

/// Generic forecast configurations need not name a source resolver. If the operator
/// has provisioned one, validate it before publication and bind baseline selection
/// to that exact policy. Resolution still performs its separate credential checks.
pub(super) fn validate_source_binding(
    partition: &Path,
    record: &ForecastRecord,
) -> Result<bool, ReadError> {
    let path = partition
        .join("forecast-resolvers")
        .join(format!("{}.json", record.config_digest.to_hex()));
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(_) => {
            return Err(ReadError::usage(
                "the provisioned source resolver binding is unreadable",
            ));
        }
        Ok(_) => {}
    }
    let binding = SourceResolverBinding::decode_canonical(&read_file(&path)?)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    binding
        .validate_forecast(record)
        .map_err(|error| ReadError(error.code(), error.to_string()))?;
    Ok(true)
}

fn distribution(path: &Path) -> Result<ForecastDistribution, ReadError> {
    let invalid = || {
        ReadError::usage(
            "expected a distribution JSON object with integer probs_ppm, pairs, interval, or normal fields",
        )
    };
    let bytes = read_file(path)?;
    let json = parse_json_bounded(
        std::str::from_utf8(&bytes).map_err(|_| invalid())?,
        MAX_FILE,
    )
    .map_err(|_| invalid())?;
    let obj = json.as_object().ok_or_else(invalid)?;
    let value = |key| obj.get(key).and_then(JsonValue::as_i64).ok_or_else(invalid);
    let dist = if let Some(probs) = obj.get("probs_ppm").filter(|_| obj.len() == 1) {
        let vector = probs
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|v| {
                v.as_i64()
                    .and_then(|i| u32::try_from(i).ok())
                    .ok_or_else(invalid)
            })
            .collect::<Result<_, _>>()?;
        ForecastDistribution::Categorical { probs_ppm: vector }
    } else if let Some(pairs) = obj.get("pairs").filter(|_| obj.len() == 1) {
        let pairs = pairs
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .map(|pair| {
                let [level, val] = pair.as_array().ok_or_else(invalid)? else {
                    return Err(invalid());
                };
                let level = level
                    .as_i64()
                    .and_then(|n| u16::try_from(n).ok())
                    .ok_or_else(invalid)?;
                Ok((level, val.as_i64().ok_or_else(invalid)?))
            })
            .collect::<Result<_, _>>()?;
        ForecastDistribution::Quantiles { pairs }
    } else if obj.len() == 3 && obj.get("level_bps").is_some() {
        ForecastDistribution::Interval {
            lo_ppm: value("lo_ppm")?,
            hi_ppm: value("hi_ppm")?,
            level_bps: u16::try_from(value("level_bps")?).map_err(|_| invalid())?,
        }
    } else if obj.len() == 2 && obj.get("mean_ppm").is_some() {
        ForecastDistribution::Normal {
            mean_ppm: value("mean_ppm")?,
            std_dev_ppm: obj
                .get("std_dev_ppm")
                .and_then(JsonValue::as_u64)
                .ok_or_else(invalid)?,
        }
    } else {
        return Err(invalid());
    };
    dist.validate()
        .map_err(|e| ReadError(e.code(), "forecast distribution failed validation".into()))?;
    Ok(dist)
}

pub(super) fn load(partition: &Path, parsed: &ParsedArgs) -> Result<ForecastRecord, ReadError> {
    let required = |name| {
        parsed
            .forecast_arg(name)
            .ok_or_else(|| ReadError(346, format!("forecast register requires {name}")))
    };
    let expected = Digest32::from_hex(required("--template")?).map_err(|_| {
        ReadError::usage(
            "--template requires the digest of an operator-provisioned FMT-FCST-1 slot template",
        )
    })?;
    let directory = partition.join("forecast-templates");
    if !fs::symlink_metadata(&directory).is_ok_and(|m| m.is_dir()) {
        return Err(ReadError::usage(
            "no forecast-templates directory provisioned for this world/tenant",
        ));
    }
    let bytes = read_file(&directory.join(format!("{}.fdfc", expected.to_hex())))?;
    if Digest32::blake3(&bytes) != expected {
        return Err(ReadError(
            235,
            "forecast slot template digest mismatch".into(),
        ));
    }
    let mut record = ForecastRecord::decode_canonical(&bytes)
        .map_err(|e| ReadError(e.code(), "invalid canonical forecast slot template".into()))?;
    if record.world != WorldKind::Sim || record.question.as_str() != required("--question")? {
        return Err(ReadError::usage(
            "question or world disagrees with the provisioned slot",
        ));
    }
    if Section10Lane::from_slug(record.lane.as_str()).is_none() {
        return Err(ReadError::usage(
            "template must select a registered M0 forecast lane",
        ));
    }
    match (
        required("--rule")?,
        record.registration_rule,
        record.cutoff_rule,
    ) {
        ("strict", RegistrationRule::Strict, CutoffRule::StrictValidStart(_))
        | (
            "availability",
            RegistrationRule::Availability,
            CutoffRule::AvailabilityLowerBound { .. },
        ) => {}
        _ => {
            return Err(ReadError::usage(
                "selected rule must match both registration and cutoff rules in the slot template",
            ));
        }
    }
    let dist = distribution(Path::new(required("--dist")?))?;
    match (&record.purpose, record.author.kind) {
        (ForecastPurpose::Baseline { baseline_name }, PrincipalKind::Baseline) => {
            if parsed
                .forecast_arg("--baseline")
                .is_some_and(|arg| arg != baseline_name)
                || dist != record.distribution
            {
                return Err(ReadError::usage(
                    "a baseline submission must match the name and prediction in its provisioned template",
                ));
            }
        }
        (
            ForecastPurpose::ProspectivePrimary | ForecastPurpose::ProspectiveSecondaryView,
            PrincipalKind::Agent,
        ) => {
            let mut declared: Vec<&str> = record
                .required_baselines
                .iter()
                .map(String::as_str)
                .collect();
            declared.sort();
            let mut submitted: Vec<&str> = parsed
                .forecast_arg("--baseline")
                .unwrap_or("")
                .split(',')
                .collect();
            submitted.sort();
            if declared.is_empty() || submitted != declared {
                return Err(ReadError(
                    222,
                    "supply exactly the required baseline names for the provisioned slot".into(),
                ));
            }
        }
        _ => {
            return Err(ReadError::usage(
                "slot must admit an agent primary, an explicit secondary view, or a precomputed reference baseline",
            ));
        }
    }
    record.distribution = dist;
    record.validate().map_err(|e| {
        ReadError(
            e.code(),
            "forecast submission violates the admitted slot contract".into(),
        )
    })?;
    Ok(record)
}
