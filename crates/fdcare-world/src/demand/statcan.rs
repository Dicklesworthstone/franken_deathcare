//! Authenticated replay of native Statistics Canada mortality captures.
//!
//! The shared S0 parser is the ingest parser. Original CSV, WDS metadata, terms
//! and captured admission bytes reconstruct the producer's unchanged four-input
//! lineage and complete manifest. Native source support is retained without an
//! inferred residence/occurrence basis, rate exposure or public-release authority.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::{Milestone, SourceRow, load_sources, parse_toml};
use fdcare_core::rights::firewall::detect_personal_data;
use fdcare_core::rights::native_statcan::{
    MAX_CSV_BYTES, MAX_METADATA_BYTES, StatCanBatch, StatCanChange, StatCanComparison,
    StatCanMetadata, StatCanObservation, StatCanValue,
};
use fdcare_core::rights::source_manifest::{
    CaptureStatus, ManifestVersion, SnapshotRefusal, SourceManifest,
};
use fdcare_core::rights::{
    AccessState, InputRole, LicenceLane, LicenceObligation, LineageNode, OdblClass, SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};

use super::chain_ladder::{
    ChainLadder, MAX_CHAIN_LADDER_CELLS, TriangleRow, fit_additions_baseline,
};
use super::revision::{RevisionBaseline, fit_revision_baseline as fit_net_revision_baseline};
use super::{DemandError, MissingReason};

const MAX_MANIFEST_BYTES: usize = 16 * 1024;
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_TERMS_BYTES: usize = 1024 * 1024;
const MAX_VINTAGES: usize = 1024;
const MAX_ARCHIVE_CELLS: usize = 250_000;
const MAX_INPUT_BYTES: usize = 128 * 1024 * 1024;
const MAX_LAGS: usize = 1024;
const MAX_MODEL_ROWS: usize = 1024;
const MAX_MODEL_CELLS: usize = 65_536;
const SOURCE: &str = "1.22";
const PROFILE: &str = "ca-native-mortality-observation";

fn invalid() -> DemandError {
    DemandError::new(251, "invalid or inconsistent native StatCan capture")
}

fn source_error(error: SnapshotRefusal) -> DemandError {
    DemandError::new(error.code_num, "native StatCan source validation failed")
}

/// Exact original inputs retained by statcan-snapshot, plus the pinned manifest.
/// No replacement interpretation or caller-supplied capture clock is accepted.
#[derive(Clone, Copy, Debug)]
pub struct NativeStatCanInput<'a> {
    pub manifest: &'a [u8],
    pub data: &'a [u8],
    pub metadata: &'a [u8],
    pub terms: &'a [u8],
    pub source_registry: &'a [u8],
}

impl NativeStatCanInput<'_> {
    fn parts(&self) -> [&[u8]; 4] {
        [self.data, self.metadata, self.terms, self.source_registry]
    }

    fn bounded_size(&self) -> Result<usize, DemandError> {
        let inputs = [self.manifest, self.data, self.metadata, self.terms, self.source_registry];
        let limits = [MAX_MANIFEST_BYTES, MAX_CSV_BYTES, MAX_METADATA_BYTES, MAX_TERMS_BYTES, MAX_REGISTRY_BYTES];
        inputs.into_iter().zip(limits).try_fold(0_usize, |sum, (bytes, limit)| {
            if bytes.is_empty() || bytes.len() > limit { return Err(invalid()); }
            sum.checked_add(bytes.len()).ok_or_else(invalid)
        })
    }
}

/// Source-native support for one vector and reference week. The population
/// vintage remains the producer's declaration, not a numeric exposure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeStatCanSeries {
    pub vector: String,
    pub reference_date: CivilDate,
    pub geography: String,
    pub dguid: String,
    pub age_group: String,
    pub sex: String,
    pub coordinate: String,
    pub population_vintage: String,
}

impl NativeStatCanSeries {
    fn from_observation(observation: &StatCanObservation, population_vintage: &str) -> Self {
        Self {
            vector: observation.vector.clone(), reference_date: observation.reference_date,
            geography: observation.geography.clone(), dguid: observation.dguid.clone(),
            age_group: observation.age_group.clone(), sex: observation.sex.clone(),
            coordinate: observation.coordinate.clone(), population_vintage: population_vintage.into(),
        }
    }

    fn validate(&self) -> Result<(), DemandError> {
        for value in [&self.geography, &self.age_group, &self.sex, &self.coordinate] {
            if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
                return Err(invalid());
            }
        }
        let digits = self.vector.strip_prefix('v').ok_or_else(invalid)?;
        if digits.is_empty() || digits.len() > 10 || !digits.bytes().all(|byte| byte.is_ascii_digit())
            || !(10..=20).contains(&self.dguid.len())
            || !self.dguid.bytes().all(|byte| byte.is_ascii_alphanumeric())
            || self.population_vintage.trim().is_empty()
            || self.population_vintage.len() > 128
            || self.population_vintage.chars().any(char::is_control)
        { return Err(invalid()); }
        Ok(())
    }

    fn same_support(&self, observation: &StatCanObservation) -> bool {
        self.vector == observation.vector
            && self.geography == observation.geography && self.dguid == observation.dguid
            && self.age_group == observation.age_group && self.sex == observation.sex
            && self.coordinate == observation.coordinate
    }

    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:native-statcan-series:v1\0".to_vec();
        for value in [&self.vector, &self.reference_date.to_string(), &self.geography, &self.dguid,
            &self.age_group, &self.sex, &self.coordinate, &self.population_vintage]
        { put_text(&mut bytes, value); }
        Digest32::blake3(&bytes)
    }
}

/// One immutable, fully reconstructed native capture.
#[derive(Clone, Debug)]
pub struct NativeStatCanSnapshot {
    digest: Digest32,
    manifest: SourceManifest,
    batch: StatCanBatch,
}

impl NativeStatCanSnapshot {
    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }

    #[must_use]
    pub const fn manifest(&self) -> &SourceManifest { &self.manifest }

    #[must_use]
    pub const fn batch(&self) -> &StatCanBatch { &self.batch }

    #[must_use]
    pub fn normalized_digest(&self) -> Digest32 { self.batch.canonical_digest() }

    pub fn series(&self, vector: &str, reference_date: CivilDate) -> Result<NativeStatCanSeries, DemandError> {
        let observation = self.batch.observation(vector, reference_date)
            .ok_or_else(|| DemandError::new(723, "native StatCan series is absent from this capture"))?;
        let population = self.manifest.pop_vintage.as_deref()
            .ok_or_else(|| DemandError::new(726, "native StatCan exposure declaration is absent"))?;
        Ok(NativeStatCanSeries::from_observation(observation, population))
    }
}

/// A caller-declared reporting-lag slot pins an exact capture, including when
/// that capture was missed. Recaptures of one release are never interchangeable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatCanExpectedVintage {
    pub manifest: Digest32,
    pub report_lag: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeStatCanTimelineEntry {
    pub manifest: Digest32,
    pub report_lag: u16,
    pub data_vintage: Option<String>,
    pub fetched: Option<DcInstant>,
    pub release_at: Option<DcInstant>,
    pub cube_end: Option<CivilDate>,
    pub value: Option<StatCanValue>,
    pub source_state: Option<&'static str>,
    pub quality: Option<String>,
    pub symbol: Option<String>,
    pub terminated: Option<bool>,
    pub missing: Option<MissingReason>,
    /// Derived whole-history protection, separate from the original source state.
    pub protected: bool,
}

#[derive(Clone, Debug)]
pub struct NativeStatCanTimeline {
    series: NativeStatCanSeries,
    entries: Vec<NativeStatCanTimelineEntry>,
    rights: Option<SourceRights>,
    protected_inputs: Vec<Digest32>,
}

impl NativeStatCanTimeline {
    #[must_use]
    pub const fn series(&self) -> &NativeStatCanSeries { &self.series }

    #[must_use]
    pub fn entries(&self) -> &[NativeStatCanTimelineEntry] { &self.entries }

    #[must_use]
    pub const fn rights(&self) -> Option<&SourceRights> { self.rights.as_ref() }

    #[must_use]
    pub fn protected_inputs(&self) -> &[Digest32] { &self.protected_inputs }

    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:native-statcan-timeline:v1\0".to_vec();
        bytes.extend_from_slice(self.series.digest().as_bytes());
        for entry in &self.entries {
            bytes.extend_from_slice(entry.manifest.as_bytes());
            bytes.extend_from_slice(&entry.report_lag.to_le_bytes());
            bytes.push(u8::from(entry.fetched.is_some()));
        }
        for input in &self.protected_inputs { bytes.extend_from_slice(input.as_bytes()); }
        Digest32::blake3(&bytes)
    }

    /// Project only exact, eligible source observations onto their explicitly
    /// declared lag positions. This does not authorize publishing model values.
    ///
    /// A missed capture or absent observation leaves a hole. A latest explicit
    /// missing, rounded-zero, confidential, unreliable or terminated observation
    /// blocks fallback to an older number. Confidentiality anywhere in retained
    /// history protects the whole cohort, even if that capture was not selected.
    /// The same protection applies to a retained exact source count in 1..=9;
    /// observed zero remains distinct. No Canadian suppression interval or
    /// shutdown state is invented.
    #[must_use]
    pub fn chain_ladder_row(&self) -> TriangleRow {
        let width = self.entries.last().map_or(0, |entry| usize::from(entry.report_lag) + 1);
        let mut counts = vec![None; width];
        let latest = self.entries.iter().rev().find(|entry| entry.value.is_some());
        let eligible = self.protected_inputs.is_empty() && latest.is_some_and(|entry|
            matches!(entry.value, Some(StatCanValue::Observed(_)))
                && entry.terminated != Some(true));
        if eligible {
            for entry in &self.entries {
                if !entry.protected && entry.terminated != Some(true)
                    && let Some(StatCanValue::Observed(count)) = entry.value
                {
                    counts[usize::from(entry.report_lag)] =
                        Some(fdcare_core::count::CountCell::Observed(count));
                }
            }
        }
        TriangleRow { cell: self.series.digest().to_hex(), counts }
    }
}

/// One reference-week cohort at caller-declared registration-lag positions.
/// Lags are explicit slots, not inferred from the capture date or CSV frequency.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeStatCanSeriesRequest {
    pub series: NativeStatCanSeries,
    pub vintages: Vec<StatCanExpectedVintage>,
}

/// An exact internal additions baseline from authenticated native captures.
///
/// Original source states, selection identities and joined rights remain with
/// the inputs. Estimates are model quantities; they provide no source-rate,
/// calibration, publication, witnessing or forecast-registration claim.
#[derive(Clone, Debug)]
pub struct NativeStatCanImportedChainLadder {
    inputs: Vec<NativeStatCanTimeline>,
    model: ChainLadder,
    rights: Option<SourceRights>,
    digest: Digest32,
}

impl NativeStatCanImportedChainLadder {
    #[must_use]
    pub fn inputs(&self) -> &[NativeStatCanTimeline] { &self.inputs }

    #[must_use]
    pub const fn model(&self) -> &ChainLadder { &self.model }

    #[must_use]
    pub const fn rights(&self) -> Option<&SourceRights> { self.rights.as_ref() }

    /// Binds the versioned algorithm, admission registry and complete selected
    /// timelines, including protection from captures outside the lag schedule.
    /// This is a computation identity, not independent output verification.
    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }
}

/// An authenticated, uncalibrated baseline for positive and negative net
/// revisions. Original source states and protection remain in `inputs`; model
/// quantities are neither observed counts nor permission to publish them.
#[derive(Debug)]
pub struct NativeStatCanImportedRevisionBaseline {
    inputs: Vec<NativeStatCanTimeline>,
    model: RevisionBaseline,
    rights: Option<SourceRights>,
    digest: Digest32,
}

impl NativeStatCanImportedRevisionBaseline {
    #[must_use]
    pub fn inputs(&self) -> &[NativeStatCanTimeline] { &self.inputs }

    #[must_use]
    pub const fn model(&self) -> &RevisionBaseline { &self.model }

    #[must_use]
    pub const fn rights(&self) -> Option<&SourceRights> { self.rights.as_ref() }

    /// Binds the fixed net-revision algorithm and its output, complete canonical
    /// input timelines, and joined rights. Protection outside the selected lag
    /// schedule is retained; this is not independent numerical validation.
    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }
}

/// Exact revisions are internal source comparisons. Protected source endpoints
/// are kept valueless, including when protection occurs outside the selected pair.
#[derive(Clone, Debug)]
pub struct NativeStatCanRevisionReport {
    pub from: Digest32,
    pub to: Digest32,
    pub comparison: StatCanComparison,
    rights: SourceRights,
    protected_inputs: Vec<Digest32>,
    digest: Digest32,
}

impl NativeStatCanRevisionReport {
    #[must_use]
    pub const fn rights(&self) -> &SourceRights { &self.rights }

    #[must_use]
    pub fn protected_inputs(&self) -> &[Digest32] { &self.protected_inputs }

    #[must_use]
    pub const fn digest(&self) -> Digest32 { self.digest }
}

/// Append-only bounded replay; all original-input checks precede mutation.
/// Ordering is original release, capture instant, then immutable manifest ID.
pub struct NativeStatCanArchive {
    admission_registry: Digest32,
    admitted_source: SourceRow,
    snapshots: BTreeMap<(DcInstant, DcInstant, Digest32), NativeStatCanSnapshot>,
    by_digest: BTreeMap<Digest32, (DcInstant, DcInstant, Digest32)>,
    protected: BTreeMap<(String, CivilDate), BTreeSet<Digest32>>,
    input_bytes: usize,
    cell_count: usize,
}

impl NativeStatCanArchive {
    pub fn new(source_registry: &[u8]) -> Result<Self, DemandError> {
        let admitted_source = catalog_source(source_registry)?;
        Ok(Self {
            admission_registry: Digest32::blake3(source_registry), admitted_source,
            snapshots: BTreeMap::new(), by_digest: BTreeMap::new(), protected: BTreeMap::new(),
            input_bytes: source_registry.len(), cell_count: 0,
        })
    }

    pub fn import(&mut self, expected_manifest: Digest32, input: NativeStatCanInput<'_>)
        -> Result<Digest32, DemandError>
    {
        let input_size = input.bounded_size()?;
        if Digest32::blake3(input.manifest) != expected_manifest {
            return Err(DemandError::new(235, "pinned native StatCan manifest digest differs"));
        }
        let reimport = self.by_digest.contains_key(&expected_manifest);
        if !reimport && (self.snapshots.len() >= MAX_VINTAGES
            || input_size > MAX_INPUT_BYTES.saturating_sub(self.input_bytes))
        { return Err(invalid()); }
        let text = std::str::from_utf8(input.manifest).map_err(|_| invalid())?;
        let manifest = SourceManifest::from_json_line(text).map_err(source_error)?;
        if manifest.wire_version != ManifestVersion::V2
            || format!("{}\n", manifest.to_canonical_json()).as_bytes() != input.manifest
        { return Err(invalid()); }
        let inputs = input.parts();
        for bytes in &inputs[..3] { validate_text(bytes)?; }
        let retained = catalog_source(input.source_registry)?;
        if !same_source(&retained, &self.admitted_source) {
            return Err(DemandError::new(250, "native StatCan source differs from current admission"));
        }
        let metadata = StatCanMetadata::parse(input.metadata).map_err(source_error)?;
        let batch = StatCanBatch::parse(metadata, input.data).map_err(source_error)?;
        let expected = capture_manifest(&batch, inputs,
            manifest.pop_vintage.as_deref().ok_or_else(|| DemandError::new(726, "StatCan population vintage is absent"))?,
            manifest.fetched)?;
        if expected != manifest { return Err(invalid()); }
        if reimport { return Ok(expected_manifest); }
        if batch.observations().len() > MAX_ARCHIVE_CELLS.saturating_sub(self.cell_count) {
            return Err(invalid());
        }
        for prior in self.snapshots.values() {
            if prior.manifest.terms_sha256 != manifest.terms_sha256 {
                return Err(DemandError::new(260, "changed native StatCan terms require explicit readmission"));
            }
            if prior.batch.metadata.release_at == batch.metadata.release_at {
                if prior.normalized_digest() != batch.canonical_digest() {
                    return Err(DemandError::new(248, "one StatCan release has conflicting retained observations"));
                }
                if prior.manifest.fetched == manifest.fetched {
                    return Err(DemandError::new(248, "one StatCan capture instant has conflicting retained identities"));
                }
            }
        }
        let identity = (batch.metadata.release_at, manifest.fetched, expected_manifest);
        for observation in batch.observations().values() {
            if matches!(observation.value, StatCanValue::Suppressed | StatCanValue::Observed(1..=9)) {
                self.protected.entry((observation.vector.clone(), observation.reference_date))
                    .or_default().insert(expected_manifest);
            }
        }
        self.cell_count += batch.observations().len();
        self.input_bytes += input_size;
        self.by_digest.insert(expected_manifest, identity);
        self.snapshots.insert(identity, NativeStatCanSnapshot { digest: expected_manifest, manifest, batch });
        Ok(expected_manifest)
    }

    #[must_use]
    pub fn snapshot(&self, digest: Digest32) -> Option<&NativeStatCanSnapshot> {
        self.by_digest.get(&digest).and_then(|key| self.snapshots.get(key))
    }

    /// Publisher release order is primary, so a recaptured old release cannot
    /// become the latest release merely because its acquisition time is newer.
    #[must_use]
    pub fn manifest_index(&self) -> Vec<Digest32> {
        self.snapshots.values().map(|snapshot| snapshot.digest).collect()
    }

    #[must_use]
    pub fn replay_digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:native-statcan-archive:v1\0".to_vec();
        bytes.extend_from_slice(self.admission_registry.as_bytes());
        for snapshot in self.snapshots.values() { bytes.extend_from_slice(snapshot.digest.as_bytes()); }
        Digest32::blake3(&bytes)
    }

    pub fn timeline(&self, series: &NativeStatCanSeries, expected: &[StatCanExpectedVintage])
        -> Result<NativeStatCanTimeline, DemandError>
    {
        series.validate()?;
        if expected.is_empty() || expected.len() > MAX_LAGS {
            return Err(DemandError::new(725, "a bounded explicit StatCan capture schedule is required"));
        }
        let protected_inputs: Vec<_> = self.protected
            .get(&(series.vector.clone(), series.reference_date))
            .into_iter().flatten().copied().collect();
        let protected = !protected_inputs.is_empty();
        let mut seen = BTreeSet::new();
        let mut last_lag = None;
        let mut last_release = None;
        let mut entries = Vec::with_capacity(expected.len());
        let mut rights = None;
        for slot in expected {
            if usize::from(slot.report_lag) >= MAX_LAGS
                || last_lag.is_some_and(|lag| slot.report_lag <= lag)
                || !seen.insert(slot.manifest)
            { return Err(invalid()); }
            last_lag = Some(slot.report_lag);
            let mut entry = NativeStatCanTimelineEntry {
                manifest: slot.manifest, report_lag: slot.report_lag,
                data_vintage: None, fetched: None, release_at: None, cube_end: None,
                value: None, source_state: None, quality: None, symbol: None,
                terminated: None, missing: Some(MissingReason::VintageAbsent), protected,
            };
            if let Some(snapshot) = self.snapshot(slot.manifest) {
                if snapshot.manifest.pop_vintage.as_deref() != Some(series.population_vintage.as_str()) {
                    return Err(DemandError::new(726, "StatCan timeline mixes population declarations"));
                }
                let release = snapshot.batch.metadata.release_at;
                if last_release.is_some_and(|prior| release <= prior) {
                    return Err(DemandError::new(725, "StatCan reporting lags require distinct increasing releases"));
                }
                last_release = Some(release);
                // Support changes must be caught even if this reference week is absent.
                if snapshot.batch.observations().values().any(|row|
                    row.vector == series.vector && !series.same_support(row))
                { return Err(DemandError::new(723, "StatCan vector changed its native support")); }
                entry.data_vintage = Some(snapshot.manifest.data_vintage.clone());
                entry.fetched = Some(snapshot.manifest.fetched);
                entry.release_at = Some(release);
                entry.cube_end = Some(snapshot.batch.metadata.cube_end);
                rights = Some(join_rights(rights, &snapshot.manifest.rights));
                entry.missing = Some(MissingReason::CellAbsent);
                if let Some(observation) = snapshot.batch.observation(&series.vector, series.reference_date) {
                    entry.value = Some(if protected { StatCanValue::Suppressed } else { observation.value });
                    entry.source_state = Some(observation.value.status());
                    entry.quality = Some(observation.quality.clone());
                    entry.symbol = Some(observation.symbol.clone());
                    entry.terminated = Some(observation.terminated);
                    entry.missing = None;
                }
            }
            entries.push(entry);
        }
        for digest in &protected_inputs {
            rights = Some(join_rights(rights, &self.snapshot(*digest).expect("protected capture is retained").manifest.rights));
        }
        Ok(NativeStatCanTimeline { series: series.clone(), entries, rights, protected_inputs })
    }

    // Both models consume the same authenticated and bounded source timelines.
    // Projection stays separate: an additions-only overflow cannot reject an
    // otherwise representable corrections-aware baseline.
    fn model_inputs(
        &self,
        requests: &[NativeStatCanSeriesRequest],
    ) -> Result<Vec<NativeStatCanTimeline>, DemandError> {
        let first = requests.first().ok_or_else(||
            DemandError::new(725, "a nonempty native StatCan reporting triangle is required"))?;
        if requests.len() > MAX_MODEL_ROWS
            || requests.iter().any(|request|
                request.vintages.is_empty() || request.vintages.len() > MAX_LAGS)
        {
            return Err(DemandError::new(725, "a bounded native StatCan reporting triangle is required"));
        }
        for request in requests { request.series.validate()?; }
        // Bound both the rectangular count grid and source metadata before any
        // timeline or rights cloning. Count complete-history protection inputs,
        // including captures omitted from the schedule. Sparse inputs cannot
        // evade either budget.
        let width = requests.iter().flat_map(|request| &request.vintages)
            .map(|slot| usize::from(slot.report_lag) + 1).max().unwrap_or(0);
        let slots = requests.iter().try_fold(0_usize, |total, request| {
            let protected = self.protected
                .get(&(request.series.vector.clone(), request.series.reference_date))
                .map_or(0, BTreeSet::len);
            total.checked_add(request.vintages.len())?.checked_add(protected)
        });
        if width > MAX_LAGS
            || requests.len().checked_mul(width).is_none_or(|cells|
                cells > MAX_MODEL_CELLS || cells > MAX_CHAIN_LADDER_CELLS)
            || slots.is_none_or(|count| count > MAX_MODEL_CELLS)
        {
            return Err(DemandError::new(251, "native StatCan reporting triangle exceeds its cell budget"));
        }
        let mut inputs = Vec::with_capacity(requests.len());
        let mut seen = BTreeSet::new();
        for request in requests {
            if request.series.vector != first.series.vector
                || request.series.geography != first.series.geography
                || request.series.dguid != first.series.dguid
                || request.series.age_group != first.series.age_group
                || request.series.sex != first.series.sex
                || request.series.coordinate != first.series.coordinate
            {
                return Err(DemandError::new(723, "StatCan reporting triangle mixes native count supports"));
            }
            if request.series.population_vintage != first.series.population_vintage {
                return Err(DemandError::new(726, "StatCan reporting triangle mixes population declarations"));
            }
            if !seen.insert(request.series.digest()) {
                return Err(DemandError::new(723, "duplicate native StatCan reference-week cohort"));
            }
            inputs.push(self.timeline(&request.series, &request.vintages)?);
        }
        inputs.sort_by_key(|timeline| timeline.series.digest());
        Ok(inputs)
    }

    /// Fit the exact additions baseline across reference weeks of one native
    /// StatCan vector and unchanged support/population declaration.
    ///
    /// Each cohort declares its own capture schedule in the same caller-chosen
    /// lag calendar. Source releases must increase strictly within that schedule;
    /// an old recapture cannot become a new development observation. Missing
    /// positions stay missing, and quality/protection metadata is retained.
    /// No monthly aggregation, residence/occurrence basis, reporting-calendar
    /// interpretation or public-release permission is inferred here.
    pub fn fit_chain_ladder(&self, requests: &[NativeStatCanSeriesRequest])
        -> Result<NativeStatCanImportedChainLadder, DemandError>
    {
        let inputs = self.model_inputs(requests)?;
        let rows: Vec<_> = inputs.iter().map(NativeStatCanTimeline::chain_ladder_row).collect();
        let model = fit_additions_baseline(&rows).map_err(|error|
            DemandError::new(error.code(), "authenticated StatCan reporting triangle could not be fitted"))?;
        let mut bytes = b"fdcare:native-statcan-imported-chain-ladder:v1\0".to_vec();
        bytes.extend_from_slice(self.admission_registry.as_bytes());
        bytes.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
        let mut rights = None;
        for timeline in &inputs {
            bytes.extend_from_slice(&(timeline.entries.len() as u64).to_le_bytes());
            bytes.extend_from_slice(&(timeline.protected_inputs.len() as u64).to_le_bytes());
            bytes.extend_from_slice(timeline.digest().as_bytes());
            if let Some(input_rights) = timeline.rights() {
                rights = Some(join_rights(rights, input_rights));
            }
        }
        Ok(NativeStatCanImportedChainLadder { inputs, model, rights, digest: Digest32::blake3(&bytes) })
    }

    /// Fit separate positive-net-addition and bounded-net-removal components
    /// from authenticated vintage pairs. The original additions baseline stays
    /// available through `fit_chain_ladder` with its unchanged identity.
    ///
    /// This is an exact empirical scheduling baseline, not evidence of gross
    /// source movements, correction causes, calibration or a public release.
    /// Existing support, exposure, edition, sparse-lag and complete-history
    /// protection rules apply before either component is estimated. The result
    /// retains the selected timelines, joined rights and a distinct computation
    /// identity; fitting never changes the archive or its original captures.
    pub fn fit_revision_baseline(
        &self,
        requests: &[NativeStatCanSeriesRequest],
    ) -> Result<NativeStatCanImportedRevisionBaseline, DemandError> {
        let inputs = self.model_inputs(requests)?;
        let rows: Vec<_> = inputs.iter().map(NativeStatCanTimeline::chain_ladder_row).collect();
        let model = fit_net_revision_baseline(&rows).map_err(|error| {
            DemandError::new(error.code(), "authenticated StatCan reporting triangle could not fit a revision baseline")
        })?;
        let mut bytes = b"fdcare:native-statcan-imported-net-revision-baseline:v1\0".to_vec();
        bytes.extend_from_slice(model.digest().as_bytes());
        bytes.extend_from_slice(self.admission_registry.as_bytes());
        bytes.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
        let mut rights: Option<SourceRights> = None;
        for timeline in &inputs {
            bytes.extend_from_slice(&(timeline.entries.len() as u64).to_le_bytes());
            bytes.extend_from_slice(&(timeline.protected_inputs.len() as u64).to_le_bytes());
            bytes.extend_from_slice(timeline.digest().as_bytes());
            if let Some(input_rights) = timeline.rights() {
                rights = Some(join_rights(rights, input_rights));
            }
        }
        match &rights {
            Some(rights) => {
                let mut encoded = Vec::new();
                rights.encode_canonical(&mut encoded);
                bytes.push(1);
                bytes.extend_from_slice(Digest32::blake3(&encoded).as_bytes());
            }
            None => bytes.push(0),
        }
        Ok(NativeStatCanImportedRevisionBaseline { inputs, model, rights, digest: Digest32::blake3(&bytes) })
    }

    /// Compare adjacent retained release identities. Consistent recaptures of
    /// one release have zero changes and are not a new publisher observation.
    pub fn revisions(&self, from: Digest32, to: Digest32) -> Result<NativeStatCanRevisionReport, DemandError> {
        if from == to { return Err(DemandError::new(725, "StatCan revision endpoints must differ")); }
        let before = self.snapshot(from).ok_or_else(|| DemandError::new(725, "StatCan revision capture is absent"))?;
        let after = self.snapshot(to).ok_or_else(|| DemandError::new(725, "StatCan revision capture is absent"))?;
        let old_release = before.batch.metadata.release_at;
        let new_release = after.batch.metadata.release_at;
        if new_release < old_release || (new_release == old_release && after.manifest.fetched <= before.manifest.fetched) {
            return Err(DemandError::new(725, "StatCan revision endpoints are out of release order"));
        }
        if self.snapshots.values().any(|snapshot|
            old_release < snapshot.batch.metadata.release_at && snapshot.batch.metadata.release_at < new_release)
        { return Err(DemandError::new(725, "StatCan revisions require adjacent retained releases")); }
        if before.manifest.pop_vintage != after.manifest.pop_vintage {
            return Err(DemandError::new(726, "StatCan revisions mix population declarations"));
        }
        let mut comparison = if old_release == new_release {
            StatCanComparison {
                compared_observation_count: before.batch.observations().len(),
                unchanged_observation_count: before.batch.observations().len(),
                changes: Vec::new(),
            }
        } else { after.batch.compare_since(&before.batch).map_err(source_error)? };
        let mut protected_inputs = BTreeSet::new();
        let mut rights = before.manifest.rights.join(&after.manifest.rights);
        for change in &mut comparison.changes {
            let row = change.after().or_else(|| change.before()).expect("source change has an endpoint");
            let key = (row.vector.clone(), row.reference_date);
            if let Some(inputs) = self.protected.get(&key) {
                protected_inputs.extend(inputs);
                // Replace numeric endpoints by a derived protective state; the
                // original immutable observations remain only in their snapshots.
                match change {
                    StatCanChange::Published { after } => after.value = StatCanValue::Suppressed,
                    StatCanChange::Disappeared { before } => before.value = StatCanValue::Suppressed,
                    StatCanChange::Revised { before, after } => {
                        before.value = StatCanValue::Suppressed;
                        after.value = StatCanValue::Suppressed;
                    }
                }
            }
        }
        let protected_inputs: Vec<Digest32> = protected_inputs.into_iter().collect();
        for digest in &protected_inputs {
            rights = rights.join(&self.snapshot(*digest).expect("protected capture is retained").manifest.rights);
        }
        let mut bytes = b"fdcare:native-statcan-revisions:v1\0".to_vec();
        bytes.extend_from_slice(from.as_bytes());
        bytes.extend_from_slice(to.as_bytes());
        for digest in &protected_inputs { bytes.extend_from_slice(digest.as_bytes()); }
        Ok(NativeStatCanRevisionReport {
            from, to, comparison, rights, protected_inputs, digest: Digest32::blake3(&bytes),
        })
    }
}

fn join_rights(previous: Option<SourceRights>, rights: &SourceRights) -> SourceRights {
    previous.map_or_else(|| rights.clone(), |prior| prior.join(rights))
}

fn put_text(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
    bytes.extend_from_slice(value.as_bytes());
}

fn catalog_source(bytes: &[u8]) -> Result<SourceRow, DemandError> {
    if bytes.is_empty() || bytes.len() > MAX_REGISTRY_BYTES { return Err(invalid()); }
    let document = parse_toml(std::str::from_utf8(bytes).map_err(|_| invalid())?).map_err(|_| invalid())?;
    let mut seen = BTreeSet::new();
    let mut selected = None;
    for row in load_sources(&document, Milestone::M4).map_err(|_| invalid())? {
        if !seen.insert(row.id.clone()) { return Err(invalid()); }
        if row.id == SOURCE {
            if row.tier == "T3" || row.disposition == "Excluded" {
                return Err(DemandError::new(257, "native StatCan source is excluded by admission"));
            }
            if row.tier != "T1" || row.disposition != "Admitted" {
                return Err(DemandError::new(265, "native StatCan requires admitted T1 rights"));
            }
            selected = Some(row);
        }
    }
    selected.ok_or_else(|| DemandError::new(250, "native StatCan source is absent from admission"))
}

fn same_source(a: &SourceRow, b: &SourceRow) -> bool {
    a.id == b.id && a.name == b.name && a.publisher == b.publisher
        && a.access == b.access && a.tier == b.tier && a.disposition == b.disposition
}

fn validate_text(bytes: &[u8]) -> Result<(), DemandError> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let lower = text.to_ascii_lowercase();
    if detect_personal_data(text).is_some()
        || text.split(|character: char| character.is_whitespace() || matches!(character, ',' | '"'))
            .any(|value| value.contains('@') && !value.contains("://"))
        || ["-----begin private key", "-----begin rsa private key", "-----begin openssh private key",
            "authorization: bearer ", "aws_secret_access_key="].iter().any(|needle| lower.contains(needle))
    { return Err(DemandError::new(258, "personal or credential data cannot enter native StatCan demand")); }
    Ok(())
}

/// The producer's exact, unchanged four-input interpretation and manifest.
fn capture_manifest(batch: &StatCanBatch, inputs: [&[u8]; 4], population_vintage: &str, fetched: DcInstant)
    -> Result<SourceManifest, DemandError>
{
    if population_vintage.trim().is_empty() {
        return Err(DemandError::new(726, "an explicit StatCan population declaration is required"));
    }
    if population_vintage.len() > 128 || population_vintage.chars().any(char::is_control) {
        return Err(invalid());
    }
    validate_text(population_vintage.as_bytes())?;
    let digests = inputs.map(Digest32::blake3);
    let interpretation = LineageNode {
        inputs: digests.into_iter().zip([InputRole::ValueSource, InputRole::Selection,
            InputRole::Selection, InputRole::Selection]).collect(),
        transform: Digest32::blake3(b"fdcare:statcan-native-capture:v1\0"), odbl: OdblClass::NotDerived,
    }.digest();
    let freshness = batch.metadata.capture_freshness(fetched).map_err(source_error)?;
    let mut declaration = b"fdcare:statcan:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(interpretation.as_bytes());
    let mut rights = SourceRights::public_core(interpretation, digests[2]);
    rights.obligations.insert(LicenceObligation::Attribution { text: digests[2] });
    Ok(SourceManifest {
        wire_version: ManifestVersion::V2, resolver: None, source_id: SOURCE.into(),
        tape_lane: "statcan-13-10-0768".into(), domain: PROFILE.into(), lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000)).map_err(|_| invalid())?,
        fetched, data_vintage: batch.metadata.vintage_key(), pop_vintage: Some(population_vintage.into()),
        cas_blake3: digests[0], content_sha256: Sha256::digest(inputs[0]), terms_sha256: Sha256::digest(inputs[2]),
        rights, edition: None, access: AccessState::OperatorControlled, acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)), freshness,
        capture_status: CaptureStatus::OperatorProvided { byte_len: inputs[0].len() as u64 },
    })
}
