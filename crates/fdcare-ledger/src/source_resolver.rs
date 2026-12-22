//! Resolve a frozen categorical or numeric forecast from an operator's immutable public-data capture.
//!
//! The resolver policy is committed by `ForecastRecord::config_digest`. Measurements,
//! terms and the source manifest are supplied only by the ingest boundary, persisted on
//! CELL-TAPE, and checked again when the resulting forecast history is reopened.

use std::collections::BTreeMap;
use std::fmt;

use fdcare_claim::envelope::{JsonObject, JsonValue, parse_json_bounded};
use fdcare_core::ids::{ClaimId, Digest32, ForecastId, Sha256, SourceId, VintageRef, WorldKind};
use fdcare_core::rights::vintage::{
    FreshnessState, MAX_CONTENT_BYTES, MAX_MANIFEST_BYTES, MAX_TERMS_BYTES, ObservationValue,
    SourceManifest, SourceObservation, VintageError, source_policy, valid_identifier,
};
use fdcare_core::time::{DcInstant, Duration};

use crate::cas::{
    BoundedCasReadError, BoundedCasReader, MAX_CAS_OBJECT_BYTES, MetadataContract,
    read_cas_verified, read_cas_verified_bounded, scan_for_direct_identifiers,
    validate_metadata_contract,
};
use crate::forecast::{
    CommittedForecast, DescriptiveReason, Eligibility, ForecastDistribution, ForecastObservation,
    ForecastOutcomeRecord, ForecastPurpose, ForecastRecord, ForecastRefusal, ForecastRegistry,
    PrincipalKind, evaluate_eligibility,
};
use crate::ledger::{
    AppendRequest, CellId, LedgerReader, LedgerRefusal, LedgerWriter, RecordKind, RecordTime,
    Store, TraceSink,
};
use crate::tape::{
    CommittedTapeEntry, LaneId, LaneState, OutcomeVintageRule, Resolution, ResolutionKind,
    SnapshotId, StalenessMonitor, TapeEntry, TapeEntryId, TapeRefusal, TapeRegistry, VoidReason,
};

const BINDING_FORMAT: &str = "fdcare-source-resolver-v1";
const NUMERIC_BINDING_FORMAT: &str = "fdcare-source-resolver-v2";
pub const MAX_BINDING_BYTES: usize = 128 * 1024;
const ADAPTER: &str = "aggregate-measurements-v1";
pub(crate) const SOURCE_EVIDENCE_MAGIC: &[u8] = b"FDCARE-SOURCE-OBSERVATION-V1\0";

/// A stable refusal reason safe to expose without copying private source identifiers.
#[derive(Debug)]
pub struct SourceResolutionRefusal {
    code: u16,
    message: &'static str,
}

impl SourceResolutionRefusal {
    fn new(code: u16, message: &'static str) -> Self {
        Self { code, message }
    }

    #[must_use]
    pub const fn code(&self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self.code {
            230..=234 => 6,
            215 | 216 | 253..=260 | 265..=270 | 325 | 329 | 618 => 7,
            235..=239 | 251 => 8,
            _ => 3,
        }
    }
}

impl fmt::Display for SourceResolutionRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message)
    }
}

impl std::error::Error for SourceResolutionRefusal {}

impl From<LedgerRefusal> for SourceResolutionRefusal {
    fn from(value: LedgerRefusal) -> Self {
        Self::new(
            value.code(),
            "could not authenticate or commit source evidence",
        )
    }
}

impl From<TapeRefusal> for SourceResolutionRefusal {
    fn from(value: TapeRefusal) -> Self {
        Self::new(
            value.code(),
            "source capture violates the immutable vintage tape",
        )
    }
}

impl From<ForecastRefusal> for SourceResolutionRefusal {
    fn from(value: ForecastRefusal) -> Self {
        Self::new(
            value.code(),
            "forecast is not eligible for source resolution",
        )
    }
}

impl From<VintageError> for SourceResolutionRefusal {
    fn from(value: VintageError) -> Self {
        Self::new(
            value.code(),
            "source manifest or public measurements failed verification",
        )
    }
}

fn invalid_binding() -> SourceResolutionRefusal {
    SourceResolutionRefusal::new(248, "invalid canonical source resolver binding")
}

fn mismatch() -> SourceResolutionRefusal {
    SourceResolutionRefusal::new(
        234,
        "source evidence disagrees with the frozen resolver binding",
    )
}

/// How a frozen source measurement becomes a scoring observation.
/// Numeric observations retain the source's exact signed microunits. Categorical
/// observations apply the ordered, pre-registered cutpoints without rounding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceOutcomeDomain {
    /// Category `i` contains values at least the first `i` cutpoints and below the next one.
    Categorical { cutpoints_microunits: Vec<i64> },
    /// An interval or quantile forecast scored against the unbinned measurement.
    NumericMicrounits,
}

/// The public measurement selector and outcome domain frozen before registration.
/// Categorical bindings retain their v1 encoding; numeric bindings require v2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceResolverBinding {
    pub source_id: String,
    pub lane: String,
    pub data_vintage: String,
    pub population_vintage: Option<String>,
    pub adapter: String,
    pub terms_sha256: Sha256,
    pub question: String,
    pub slot: String,
    pub measurand: String,
    pub region: String,
    pub horizon_days: u32,
    pub outcome: SourceOutcomeDomain,
}

impl SourceResolverBinding {
    fn validate(&self) -> Result<(), SourceResolutionRefusal> {
        let strings = [
            &self.source_id,
            &self.lane,
            &self.data_vintage,
            &self.question,
            &self.slot,
            &self.measurand,
            &self.region,
        ];
        if strings.into_iter().any(|s| !valid_identifier(s))
            || self
                .population_vintage
                .as_ref()
                .is_some_and(|s| !valid_identifier(s))
            || self.adapter != ADAPTER
            || self.horizon_days == 0
            || self.terms_sha256 == Sha256::from_bytes([0; 32])
        {
            return Err(invalid_binding());
        }
        if let SourceOutcomeDomain::Categorical {
            cutpoints_microunits,
        } = &self.outcome
            && (cutpoints_microunits.is_empty()
                || cutpoints_microunits.len() > 1023
                || cutpoints_microunits
                    .windows(2)
                    .any(|pair| pair[0] >= pair[1]))
        {
            return Err(invalid_binding());
        }
        let policy = source_policy(&self.source_id, &self.lane)?;
        if policy.population_required && self.population_vintage.is_none() {
            return Err(invalid_binding());
        }
        Ok(())
    }

    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, SourceResolutionRefusal> {
        self.validate()?;
        let mut object = JsonObject::new();
        let format = match &self.outcome {
            SourceOutcomeDomain::Categorical { .. } => BINDING_FORMAT,
            SourceOutcomeDomain::NumericMicrounits => NUMERIC_BINDING_FORMAT,
        };
        object.insert("format", JsonValue::Str(format.into()));
        object.insert("source_id", JsonValue::Str(self.source_id.clone()));
        object.insert("lane", JsonValue::Str(self.lane.clone()));
        object.insert("data_vintage", JsonValue::Str(self.data_vintage.clone()));
        object.insert(
            "population_vintage",
            self.population_vintage
                .clone()
                .map_or(JsonValue::Null, JsonValue::Str),
        );
        object.insert("adapter", JsonValue::Str(self.adapter.clone()));
        object.insert("terms_sha256", JsonValue::Str(self.terms_sha256.to_hex()));
        object.insert("question", JsonValue::Str(self.question.clone()));
        object.insert("slot", JsonValue::Str(self.slot.clone()));
        object.insert("measurand", JsonValue::Str(self.measurand.clone()));
        object.insert("region", JsonValue::Str(self.region.clone()));
        object.insert("horizon_days", JsonValue::Int(i64::from(self.horizon_days)));
        match &self.outcome {
            SourceOutcomeDomain::Categorical {
                cutpoints_microunits,
            } => {
                object.insert(
                    "cutpoints_microunits",
                    JsonValue::Array(
                        cutpoints_microunits
                            .iter()
                            .copied()
                            .map(JsonValue::Int)
                            .collect(),
                    ),
                );
            }
            SourceOutcomeDomain::NumericMicrounits => {
                object.insert("outcome_kind", JsonValue::Str("numeric_microunits".into()));
            }
        }
        Ok(format!("{}\n", JsonValue::Object(object).to_canonical_json()).into_bytes())
    }

    pub fn decode_canonical(bytes: &[u8]) -> Result<Self, SourceResolutionRefusal> {
        let json = parse_json_bounded(
            std::str::from_utf8(bytes).map_err(|_| invalid_binding())?,
            MAX_BINDING_BYTES,
        )
        .map_err(|_| invalid_binding())?;
        let object = json.as_object().ok_or_else(invalid_binding)?;
        let string = |key| {
            object
                .get(key)
                .and_then(JsonValue::as_str)
                .map(str::to_owned)
                .ok_or_else(invalid_binding)
        };
        let outcome = match string("format")?.as_str() {
            BINDING_FORMAT => SourceOutcomeDomain::Categorical {
                cutpoints_microunits: object
                    .get("cutpoints_microunits")
                    .and_then(JsonValue::as_array)
                    .ok_or_else(invalid_binding)?
                    .iter()
                    .map(|v| v.as_i64().ok_or_else(invalid_binding))
                    .collect::<Result<_, _>>()?,
            },
            NUMERIC_BINDING_FORMAT if string("outcome_kind")? == "numeric_microunits" => {
                SourceOutcomeDomain::NumericMicrounits
            }
            _ => return Err(invalid_binding()),
        };
        let binding = Self {
            source_id: string("source_id")?,
            lane: string("lane")?,
            data_vintage: string("data_vintage")?,
            population_vintage: match object.get("population_vintage") {
                Some(JsonValue::Null) => None,
                Some(JsonValue::Str(value)) => Some(value.clone()),
                _ => return Err(invalid_binding()),
            },
            adapter: string("adapter")?,
            terms_sha256: Sha256::from_hex(&string("terms_sha256")?)
                .map_err(|_| invalid_binding())?,
            question: string("question")?,
            slot: string("slot")?,
            measurand: string("measurand")?,
            region: string("region")?,
            horizon_days: object
                .get("horizon_days")
                .and_then(JsonValue::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(invalid_binding)?,
            outcome,
        };
        if binding.to_canonical_bytes()? != bytes {
            return Err(invalid_binding());
        }
        Ok(binding)
    }

    pub fn digest(&self) -> Result<Digest32, SourceResolutionRefusal> {
        Ok(Digest32::blake3(&self.to_canonical_bytes()?))
    }

    pub fn validate_forecast(
        &self,
        record: &ForecastRecord,
    ) -> Result<(), SourceResolutionRefusal> {
        self.validate()?;
        match (&self.outcome, &record.distribution) {
            (
                SourceOutcomeDomain::Categorical {
                    cutpoints_microunits,
                },
                ForecastDistribution::Categorical { probs_ppm },
            ) => {
                if probs_ppm.len() != cutpoints_microunits.len() + 1 {
                    return Err(mismatch());
                }
            }
            (
                SourceOutcomeDomain::NumericMicrounits,
                ForecastDistribution::Interval { .. } | ForecastDistribution::Quantiles { .. },
            ) => {}
            _ => {
                return Err(SourceResolutionRefusal::new(
                    228,
                    "source outcome domain does not match the registered forecast representation",
                ));
            }
        }
        record
            .distribution
            .validate_against_scoring_rule(&record.scoring_rule)?;
        if self.digest()? != record.config_digest
            || self.question != record.question.as_str()
            || self.slot != record.slot.as_str()
            || self.lane != record.lane.as_str()
            || self.measurand != record.measurand.as_str()
            || self.region != record.segment.region
            || self.horizon_days != record.segment.horizon_days
        {
            return Err(mismatch());
        }
        if let OutcomeVintageRule::ReleaseBatch { source } = &record.outcome_rule {
            let policy = source_policy(&self.source_id, &self.lane)?;
            if source.as_str() != policy.source_slug {
                return Err(mismatch());
            }
        }
        Ok(())
    }
}

/// Bytes read from the ingest operator's immutable first-capture marker.
/// The application boundary authenticates the directory and its source/vintage selection.
pub struct SourceSnapshot<'a> {
    pub manifest: &'a [u8],
    pub content: &'a [u8],
    pub terms: &'a [u8],
}

/// Reopened aggregate capture with authenticated original documents and interpreted rows.
/// This verifies held evidence, not its freshness or suitability for a particular forecast.
#[derive(Clone, Debug)]
pub struct VerifiedSourceCapture {
    pub entry: CommittedTapeEntry,
    pub manifest: SourceManifest,
    /// Exact held bytes, retained for downstream replay through the shared importer.
    pub manifest_bytes: Vec<u8>,
    pub content: Vec<u8>,
    pub terms: Vec<u8>,
    pub observations: Vec<SourceObservation>,
    /// Total original manifest, content and terms bytes charged to the caller's budget.
    pub verified_bytes: usize,
}

/// Read one source capture from an already authenticated tape view, without writes.
///
/// The caller must hold the same store/world/tenant snapshot used to open `tape`.
/// A dependency-closed historical view is supported; captures beyond that view remain
/// unavailable. Metadata-only tape entries are insufficient: the manifest, content and
/// terms must have their committed source-document dependencies in that authenticated cut.
/// All original bytes, source policy, canonical manifest fields and tape bindings are
/// checked again. A source reference in an arbitrary claim body establishes no evidence.
///
/// Each document is bounded before allocation, also by the remaining `max_bytes` budget.
/// Missing/unbacked documents or resource limits refuse 235; tape/manifest disagreement
/// refuses 234; shared source-policy/codec refusals retain their codes. Real refuses 325.
pub fn read_source_capture<S: BoundedCasReader>(
    store: &S,
    tape: &TapeRegistry,
    id: TapeEntryId,
    max_bytes: usize,
) -> Result<VerifiedSourceCapture, SourceResolutionRefusal> {
    if tape.world() == WorldKind::Real {
        return Err(SourceResolutionRefusal::new(325, "Real source reads are closed"));
    }
    let entry = tape.get_entry(id).ok_or_else(|| {
        SourceResolutionRefusal::new(235, "source capture is absent from the authenticated tape")
    })?;
    if !tape.has_source_documents(id) {
        return Err(SourceResolutionRefusal::new(
            235,
            "source capture lacks authenticated manifest, payload and terms dependencies",
        ));
    }
    let manifest_bytes = read_capture_document(
        store, tape.world(), entry.entry.manifest_digest, MAX_MANIFEST_BYTES.min(max_bytes),
    )?;
    let manifest = SourceManifest::decode_canonical(&manifest_bytes)?;
    if tape_entry_for_manifest(&manifest)? != entry.entry {
        return Err(mismatch());
    }
    let remaining = max_bytes.checked_sub(manifest_bytes.len()).ok_or_else(capture_limit)?;
    let content = read_capture_document(
        store, tape.world(), manifest.content_digest, MAX_CONTENT_BYTES.min(remaining),
    )?;
    let remaining = remaining.checked_sub(content.len()).ok_or_else(capture_limit)?;
    let terms = read_capture_document(
        store, tape.world(), manifest.terms_digest, MAX_TERMS_BYTES.min(remaining),
    )?;
    let observations = manifest.verify_content(&content, &terms)?;
    let verified_bytes = manifest_bytes.len().checked_add(content.len())
        .and_then(|bytes| bytes.checked_add(terms.len())).ok_or_else(capture_limit)?;
    Ok(VerifiedSourceCapture {
        entry: entry.clone(), manifest, manifest_bytes, content, terms, observations, verified_bytes,
    })
}

fn capture_limit() -> SourceResolutionRefusal {
    SourceResolutionRefusal::new(235, "source capture exceeds its bounded read budget")
}

fn read_capture_document<S: BoundedCasReader>(
    store: &S,
    world: WorldKind,
    digest: Digest32,
    limit: usize,
) -> Result<Vec<u8>, SourceResolutionRefusal> {
    if limit == 0 {
        return Err(capture_limit());
    }
    read_cas_verified_bounded(store, world, CellId::Tape, digest, limit, 64)
        .map_err(|error| match error {
            BoundedCasReadError::LimitExceeded => capture_limit(),
            BoundedCasReadError::Ledger(error) => error.into(),
        })
}

pub(crate) struct SourceAssessment {
    pub(crate) binding: SourceResolverBinding,
    manifest: SourceManifest,
    pub(crate) observation: Option<ForecastObservation>,
    pub(crate) kind: ResolutionKind,
    pub(crate) outcome: ClaimId,
}

impl SourceAssessment {
    fn derive(
        binding: SourceResolverBinding,
        snapshot: &SourceSnapshot<'_>,
    ) -> Result<Self, SourceResolutionRefusal> {
        let manifest = SourceManifest::decode_canonical(snapshot.manifest)?;
        let observations = manifest.verify_content(snapshot.content, snapshot.terms)?;
        if binding.source_id != manifest.source_id
            || binding.lane != manifest.resolver_lane
            || binding.data_vintage != manifest.data_vintage
            || binding.population_vintage != manifest.pop_vintage
            || binding.adapter != manifest.adapter
        {
            return Err(mismatch());
        }
        if binding.terms_sha256 != manifest.terms_sha256 {
            return Err(SourceResolutionRefusal::new(
                260,
                "source terms differ from the terms frozen at registration",
            ));
        }
        let mut matching = observations
            .iter()
            .filter(|row| row.question == binding.question && row.slot == binding.slot);
        let row = matching.next().ok_or_else(|| {
            SourceResolutionRefusal::new(
                250,
                "the admitted source capture has no measurement for the frozen slot",
            )
        })?;
        if matching.next().is_some()
            || row.measurand != binding.measurand
            || row.region != binding.region
            || row.horizon_days != binding.horizon_days
        {
            return Err(mismatch());
        }
        let (observation, kind) = match row.value {
            ObservationValue::Observed(value) => {
                let observation = match &binding.outcome {
                    SourceOutcomeDomain::Categorical {
                        cutpoints_microunits,
                    } => ForecastObservation::Category(
                        cutpoints_microunits.partition_point(|cut| *cut <= value),
                    ),
                    SourceOutcomeDomain::NumericMicrounits => {
                        ForecastObservation::NumericMicrounits(value)
                    }
                };
                (Some(observation), ResolutionKind::First)
            }
            ObservationValue::Suppressed => (None, ResolutionKind::Void(VoidReason::Suppressed)),
            ObservationValue::Withdrawn => (None, ResolutionKind::Void(VoidReason::Withdrawn)),
            ObservationValue::SourceGone => (None, ResolutionKind::Void(VoidReason::SourceGone)),
        };
        let proof = source_evidence_bytes(binding.digest()?, manifest.digest()?);
        Ok(Self {
            binding,
            manifest,
            observation,
            kind,
            outcome: ClaimId::from_digest(Digest32::blake3(&proof)),
        })
    }

    /// Whether this capture may settle the forecast: registered before the release, and the
    /// release no earlier than the forecast's vintage rule allows. A void waits like a count.
    pub(crate) fn validate_registration(
        &self,
        record: &CommittedForecast,
    ) -> Result<(), SourceResolutionRefusal> {
        self.binding.validate_forecast(&record.record)?;
        let upper = record
            .witness
            .as_ref()
            .map_or(record.recorded_upper, |w| {
                record.recorded_upper.max(w.accepted_hi)
            })
            .max(record.record.registered_at);
        if upper >= self.manifest.release_available_lo {
            return Err(SourceResolutionRefusal::new(
                221,
                "registration did not precede the actual source availability bound",
            ));
        }
        if record
            .record
            .outcome_release_lo()
            .is_some_and(|earliest| self.manifest.release_available_lo < earliest)
        {
            return Err(SourceResolutionRefusal::new(
                234,
                "the source was released before the forecast's outcome vintage rule allows",
            ));
        }
        Ok(())
    }

    pub(crate) fn tape_entry(&self) -> Result<TapeEntry, SourceResolutionRefusal> {
        tape_entry_for_manifest(&self.manifest)
    }
}

fn tape_entry_for_manifest(manifest: &SourceManifest) -> Result<TapeEntry, SourceResolutionRefusal> {
    let manifest_digest = manifest.digest()?;
    Ok(TapeEntry {
        source: SourceId::mint(manifest.source_slug()?).map_err(|_| mismatch())?,
        lane: LaneId::parse(&manifest.resolver_lane)?,
        vintage: VintageRef::mint(&format!("{}:{}", manifest.source_id, manifest.data_vintage))
            .map_err(|_| mismatch())?,
        population_vintage: manifest
            .pop_vintage
            .as_deref()
            .map(VintageRef::mint)
            .transpose()
            .map_err(|_| mismatch())?,
        snapshot: SnapshotId::parse(format!("source-{}", manifest_digest.to_hex()))?,
        manifest_digest,
        content_digest: manifest.content_digest,
        terms_digest: manifest.terms_digest,
        captured: manifest.fetched,
        release_available_lo: manifest.release_available_lo,
        endpoint_url: manifest.endpoint_url.clone(),
        lane_state: match manifest.freshness {
            FreshnessState::Current => LaneState::Live,
            _ => LaneState::Stale {
                since: manifest.fetched,
            },
        },
    })
}

pub(crate) fn source_evidence_bytes(binding: Digest32, manifest: Digest32) -> Vec<u8> {
    let mut bytes = SOURCE_EVIDENCE_MAGIC.to_vec();
    bytes.extend_from_slice(binding.as_bytes());
    bytes.extend_from_slice(manifest.as_bytes());
    bytes
}

/// Recompute the observation when reopening a forecast resolution. Tape dependencies
/// authenticate both documents before this function is reached.
pub(crate) fn reopen_source_assessment<S: Store>(
    store: &S,
    world: WorldKind,
    binding_digest: Digest32,
    manifest_digest: Digest32,
) -> Result<SourceAssessment, SourceResolutionRefusal> {
    let binding_bytes = read_cas_verified(store, world, CellId::Tape, binding_digest)?;
    let binding = SourceResolverBinding::decode_canonical(&binding_bytes)?;
    let manifest_bytes = read_cas_verified(store, world, CellId::Tape, manifest_digest)?;
    let manifest = SourceManifest::decode_canonical(&manifest_bytes)?;
    let content = read_cas_verified(store, world, CellId::Tape, manifest.content_digest)?;
    let terms = read_cas_verified(store, world, CellId::Tape, manifest.terms_digest)?;
    SourceAssessment::derive(
        binding,
        &SourceSnapshot {
            manifest: &manifest_bytes,
            content: &content,
            terms: &terms,
        },
    )
}

fn require_eligible(record: &CommittedForecast) -> Result<(), SourceResolutionRefusal> {
    match evaluate_eligibility(
        record.record.world,
        &record.record.purpose,
        record.record.cutoff_rule,
        record.record.registered_at,
        record.recorded_upper,
        record.witness.as_ref(),
    ) {
        Eligibility::Eligible => Ok(()),
        Eligibility::Descriptive(
            DescriptiveReason::AfterCutoff | DescriptiveReason::OverlappingTimeBounds,
        ) => Err(SourceResolutionRefusal::new(
            221,
            "forecast registration overlaps its outcome cutoff",
        )),
        Eligibility::Descriptive(DescriptiveReason::HindcastOnly { .. }) => {
            Err(SourceResolutionRefusal::new(
                224,
                "a hindcast cannot be resolved as a prospective forecast",
            ))
        }
        _ => Err(SourceResolutionRefusal::new(
            225,
            "forecast registration is descriptive at the resolution cut",
        )),
    }
}

pub(crate) fn validate_baselines(
    registry: &ForecastRegistry,
    committed: &CommittedForecast,
    assessment: &SourceAssessment,
) -> Result<(), SourceResolutionRefusal> {
    let record = &committed.record;
    if !matches!(record.purpose, ForecastPurpose::ProspectivePrimary) {
        return Ok(());
    }
    let history = registry.ledger_records();
    if record.required_baselines.is_empty() || record.required_baselines.iter().any(|required| {
        !history.iter().any(|prior| {
            let baseline = &prior.record;
            matches!(&baseline.purpose, ForecastPurpose::Baseline { baseline_name } if baseline_name == required)
                && baseline.author.kind == PrincipalKind::Baseline
                && prior.reg_seq < committed.reg_seq
                && baseline.cutoff_rule == record.cutoff_rule
                && baseline.registration_rule == record.registration_rule
                && baseline.outcome_rule == record.outcome_rule
                && baseline.scoring_rule == record.scoring_rule
                && baseline.test_regime == record.test_regime
                && baseline.segment.estimand == record.segment.estimand
                && assessment.validate_registration(prior).is_ok()
                && require_eligible(prior).is_ok()
        })
    }) {
        return Err(SourceResolutionRefusal::new(222, "a required prior baseline does not share the frozen source resolver"));
    }
    Ok(())
}

type DocumentIndex = BTreeMap<(Digest32, Vec<(CellId, u64)>), u64>;

fn check_document(bytes: &[u8]) -> Result<(), SourceResolutionRefusal> {
    if bytes.len() > MAX_CAS_OBJECT_BYTES {
        return Err(SourceResolutionRefusal::new(
            248,
            "source document exceeds the supported capture size",
        ));
    }
    if scan_for_direct_identifiers(bytes).is_some() {
        return Err(SourceResolutionRefusal::new(
            215,
            "source evidence contains a direct identifier",
        ));
    }
    validate_metadata_contract(&MetadataContract::non_personal(), bytes).map_err(|_| {
        SourceResolutionRefusal::new(216, "source evidence requires protected metadata")
    })
}

#[allow(clippy::too_many_arguments)]
fn append_document<S: Store>(
    store: &mut S,
    writer: &mut LedgerWriter,
    index: &mut DocumentIndex,
    bytes: &[u8],
    deps: Vec<(CellId, u64)>,
    recorded: &RecordTime,
    sink: &mut dyn TraceSink,
) -> Result<u64, SourceResolutionRefusal> {
    let key = (Digest32::blake3(bytes), deps);
    if let Some(&seq) = index.get(&key) {
        return Ok(seq);
    }
    let committed = writer.append(
        store,
        AppendRequest {
            world: writer.world(),
            kind: RecordKind::ClaimCommit,
            body_bytes: bytes.to_vec(),
            deps: key.1.clone(),
            recorded: recorded.clone(),
            metadata: MetadataContract::non_personal(),
            expected_seq: None,
        },
        sink,
    )?;
    index.insert(key, committed.record.seq);
    Ok(committed.record.seq)
}

/// Import an authenticated operator capture and resolve the forecast from its fixed
/// measurement selector. The caller supplies no outcome, category or void status.
/// Both writers must hold their cell leases in the same Sim store. All predictable
/// refusals precede publication. Interrupted publication resumes from committed evidence.
#[allow(clippy::too_many_arguments)]
pub fn resolve_source_snapshot<S: Store>(
    store: &mut S,
    forecast_writer: &mut LedgerWriter,
    tape_writer: &mut LedgerWriter,
    forecast_id: &ForecastId,
    binding: &SourceResolverBinding,
    snapshot: SourceSnapshot<'_>,
    now: DcInstant,
    recorded: RecordTime,
    sink: &mut dyn TraceSink,
) -> Result<ForecastOutcomeRecord, SourceResolutionRefusal> {
    if forecast_writer.world() != WorldKind::Sim || tape_writer.world() != WorldKind::Sim {
        return Err(SourceResolutionRefusal::new(
            329,
            "source resolution requires a Sim world",
        ));
    }
    if forecast_writer.cell() != CellId::Forecast || tape_writer.cell() != CellId::Tape {
        return Err(SourceResolutionRefusal::new(
            248,
            "source resolution requires forecast and tape writers",
        ));
    }
    forecast_writer.check_write_authority(store, sink)?;
    tape_writer.check_write_authority(store, sink)?;
    let mut forecasts = ForecastRegistry::open(store, WorldKind::Sim, sink)?;
    let mut tape = TapeRegistry::open(store, WorldKind::Sim, sink)?;
    if forecasts.head() != forecast_writer.committed_head().map(|h| (h.seq, h.digest))
        || tape.head() != tape_writer.committed_head().map(|h| (h.seq, h.digest))
    {
        return Err(SourceResolutionRefusal::new(
            231,
            "reopen source resolution writers at the committed heads",
        ));
    }
    let committed = forecasts
        .get(forecast_id)
        .cloned()
        .ok_or_else(|| SourceResolutionRefusal::new(220, "forecast is not registered"))?;
    binding.validate_forecast(&committed.record)?;
    let assessment = SourceAssessment::derive(binding.clone(), &snapshot)?;
    let entry = assessment.tape_entry()?;
    let entry_id = entry.entry_id()?;
    let binding_digest = binding.digest()?;
    if let Some(existing) = forecasts.outcome(forecast_id) {
        if existing.tape_entry_id != entry_id
            || existing.kind != assessment.kind
            || existing.outcome_claim != assessment.outcome
            || tape.source_evidence(existing.tape_resolution_seq)
                != Some((binding_digest, entry.manifest_digest))
        {
            return Err(SourceResolutionRefusal::new(
                230,
                "forecast already has a different immutable source outcome",
            ));
        }
        return Ok(existing.clone());
    }

    assessment.validate_registration(&committed)?;
    require_eligible(&committed)?;
    validate_baselines(&forecasts, &committed, &assessment)?;
    if recorded.instant_us != now.as_micros() || now < entry.captured {
        return Err(SourceResolutionRefusal::new(
            221,
            "capture time lies beyond the resolution clock",
        ));
    }
    if let Some(observation) = assessment.observation {
        observation.score(&committed.record)?;
    }
    if let Some(first) = tape.first_capture_entry(&entry.lane, &entry.vintage)
        && (first.entry_id != entry_id || !tape.has_source_documents(entry_id))
    {
        return Err(mismatch());
    }
    let policy = source_policy(&binding.source_id, &binding.lane)?;
    let max_age_seconds = assessment
        .manifest
        .max_age_seconds
        .min(policy.max_age_seconds);
    let max_age =
        Duration::from_secs(i64::try_from(max_age_seconds).map_err(|_| invalid_binding())?)
            .map_err(|_| invalid_binding())?;
    let monitor = StalenessMonitor::new(max_age)?;
    if tape.get_entry(entry_id).is_some() {
        tape.verify_first_capture_for_resolution(
            &entry.lane,
            &entry.vintage,
            &committed.record.outcome_rule,
            entry_id,
            now,
            monitor,
            sink,
        )?;
    } else if monitor
        .evaluate_for_lane(&entry.lane, entry.captured, &entry.lane_state, now)
        .is_stale()
    {
        return Err(SourceResolutionRefusal::new(
            234,
            "source capture is stale at the resolution clock",
        ));
    }
    let mut resume = false;
    for prior in tape.resolutions_for_question(&committed.record.question) {
        if tape
            .source_slot(prior.seq)
            .is_some_and(|slot| slot != binding.slot)
        {
            continue;
        }
        if prior.resolution.entry != entry_id
            || prior.resolution.outcome != assessment.outcome
            || prior.resolution.kind != assessment.kind
            || tape.source_evidence(prior.seq) != Some((binding_digest, entry.manifest_digest))
        {
            return Err(SourceResolutionRefusal::new(
                230,
                "slot already has a different frozen source outcome",
            ));
        }
        resume = true;
    }
    let binding_bytes = binding.to_canonical_bytes()?;
    let proof = source_evidence_bytes(binding_digest, entry.manifest_digest);
    for bytes in [
        snapshot.manifest,
        snapshot.content,
        snapshot.terms,
        binding_bytes.as_slice(),
        proof.as_slice(),
    ] {
        check_document(bytes)?;
    }

    // Every referenced CAS document is also an authenticated ledger body. GC and
    // cross-epoch replay retain the complete derivation, including the original terms.
    let records =
        LedgerReader::new(WorldKind::Sim).read_committed_records(store, CellId::Tape, sink)?;
    let mut documents = DocumentIndex::new();
    for record in records
        .into_iter()
        .filter(|r| r.kind == RecordKind::ClaimCommit)
    {
        documents
            .entry((record.body, record.deps))
            .or_insert(record.seq);
    }
    let content_seq = append_document(
        store,
        tape_writer,
        &mut documents,
        snapshot.content,
        Vec::new(),
        &recorded,
        sink,
    )?;
    let terms_seq = append_document(
        store,
        tape_writer,
        &mut documents,
        snapshot.terms,
        Vec::new(),
        &recorded,
        sink,
    )?;
    let manifest_seq = append_document(
        store,
        tape_writer,
        &mut documents,
        snapshot.manifest,
        vec![(CellId::Tape, content_seq), (CellId::Tape, terms_seq)],
        &recorded,
        sink,
    )?;
    let capture = tape.append_entry_with_dependencies(
        store,
        tape_writer,
        entry.clone(),
        vec![(CellId::Tape, manifest_seq)],
        recorded.clone(),
        sink,
    )?;
    let binding_seq = append_document(
        store,
        tape_writer,
        &mut documents,
        &binding_bytes,
        Vec::new(),
        &recorded,
        sink,
    )?;
    let proof_seq = append_document(
        store,
        tape_writer,
        &mut documents,
        &proof,
        vec![(CellId::Tape, binding_seq), (CellId::Tape, manifest_seq)],
        &recorded,
        sink,
    )?;
    if !resume {
        tape.record_resolution_with_evidence(
            store,
            tape_writer,
            Resolution {
                question: committed.record.question.clone(),
                entry: capture.entry_id,
                outcome: assessment.outcome,
                kind: assessment.kind,
                recorded_at: now,
            },
            &entry.lane,
            &entry.vintage,
            &committed.record.outcome_rule,
            now,
            monitor,
            recorded.clone(),
            Some((proof_seq, binding_digest, entry.manifest_digest)),
            sink,
        )?;
    }
    forecasts
        .resolve_observed_from_tape(
            store,
            forecast_writer,
            tape_writer,
            &mut tape,
            forecast_id,
            &entry.vintage,
            capture.entry_id,
            assessment.outcome,
            assessment.observation,
            assessment.kind,
            now,
            monitor,
            recorded,
            sink,
        )
        .map_err(Into::into)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod capture_read_tests;
