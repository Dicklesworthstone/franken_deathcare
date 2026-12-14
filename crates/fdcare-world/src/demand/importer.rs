//! Authenticated, append-only replay of the admitted aggregate mortality profile.
//!
//! Source manifests and CSV observations use the existing shared S0 codecs.
//! This module adds no competing capture format and performs no I/O. Only
//! WONDER provisional residence/occurrence count captures are admitted here:
//! their lane and measurand establish the basis without inventing metadata.
//! Native captures and rates require their separate edition-aware adapters.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdcare_core::count::CountCell;
use fdcare_core::ids::Digest32;
use fdcare_core::rights::vintage::{
    MAX_CONTENT_BYTES, MAX_MANIFEST_BYTES, MAX_TERMS_BYTES, ObservationValue, SourceManifest,
    SourceObservation, VintageError, valid_identifier,
};
use fdcare_core::rights::{SourceRights, TermsStatus};
use fdcare_core::time::DcInstant;
use fdcare_core::units::DeathBasis;

use super::chain_ladder::{
    ChainLadder, MAX_CHAIN_LADDER_CELLS, TriangleRow, fit_additions_baseline,
};
use super::revision::{RevisionBaseline, fit_revision_baseline as fit_net_revision_baseline};

const MAX_VINTAGES: usize = 1024;
const MAX_ARCHIVE_CELLS: usize = 250_000;
const MAX_RETAINED_INPUT_BYTES: usize = 128 * 1024 * 1024;
const MAX_LAGS: usize = 512;
// The importer retains source metadata as well as the fitter's count grid.
const MAX_MODEL_ROWS: usize = 1024;
const MAX_MODEL_CELLS: usize = 65_536;

/// Static diagnostics never repeat confidential source bytes or cell values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DemandError {
    code: u16,
    reason: &'static str,
}

impl DemandError {
    pub(super) const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self.code {
            235 | 251 => 8,
            253..=260 | 265 => 7,
            _ => 3,
        }
    }
}

impl fmt::Display for DemandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for DemandError {}

impl From<VintageError> for DemandError {
    fn from(error: VintageError) -> Self {
        Self::new(
            error.code(),
            "mortality capture failed authentication or validation",
        )
    }
}

const fn invalid() -> DemandError {
    DemandError::new(251, "invalid or inconsistent immutable mortality capture")
}

/// A supported source/basis pair; callers cannot reinterpret a residence lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DemandSource {
    WonderProvisionalResidence,
    WonderProvisionalOccurrence,
}

impl DemandSource {
    #[must_use]
    pub const fn lane(self) -> &'static str {
        match self {
            Self::WonderProvisionalResidence => "wonder-provisional-residence",
            Self::WonderProvisionalOccurrence => "wonder-provisional-occurrence",
        }
    }

    #[must_use]
    pub const fn basis(self) -> DeathBasis {
        match self {
            Self::WonderProvisionalResidence => DeathBasis::Residence,
            Self::WonderProvisionalOccurrence => DeathBasis::Occurrence,
        }
    }

    #[must_use]
    pub const fn measurand(self) -> &'static str {
        match self {
            Self::WonderProvisionalResidence => "deaths.provisional.residence",
            Self::WonderProvisionalOccurrence => "deaths.provisional.occurrence",
        }
    }

    fn from_manifest(manifest: &SourceManifest) -> Result<Self, DemandError> {
        match (manifest.source_id.as_str(), manifest.resolver_lane.as_str()) {
            ("1.02", "wonder-provisional-residence") => Ok(Self::WonderProvisionalResidence),
            ("1.02", "wonder-provisional-occurrence") => Ok(Self::WonderProvisionalOccurrence),
            _ => Err(DemandError::new(
                250,
                "this demand importer requires an admitted provisional mortality count capture",
            )),
        }
    }
}

/// The exact source selector. No field is dropped or inferred from a filename.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DemandCellKey {
    pub question: String,
    pub slot: String,
    pub measurand: String,
    pub region: String,
    pub horizon_days: u32,
}

impl DemandCellKey {
    fn from_observation(row: &SourceObservation) -> Self {
        Self {
            question: row.question.clone(),
            slot: row.slot.clone(),
            measurand: row.measurand.clone(),
            region: row.region.clone(),
            horizon_days: row.horizon_days,
        }
    }

    fn validate(&self, source: DemandSource) -> Result<(), DemandError> {
        if [&self.question, &self.slot, &self.measurand, &self.region]
            .into_iter()
            .any(|value| !valid_identifier(value))
            || self.horizon_days == 0
            || self.horizon_days > 36_525
        {
            return Err(invalid());
        }
        if self.measurand != source.measurand() {
            return Err(DemandError::new(
                101,
                "mortality count measurand and source basis must agree",
            ));
        }
        Ok(())
    }

    fn encode(&self, bytes: &mut Vec<u8>) {
        for value in [&self.question, &self.slot, &self.measurand, &self.region] {
            put_text(bytes, value);
        }
        bytes.extend_from_slice(&self.horizon_days.to_le_bytes());
    }
}

/// Internal observations preserve valueless source states and suppression.
/// Ordinary missingness is never relabelled CountCell::MissingShutdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemandCount {
    Count(CountCell),
    Withdrawn,
    SourceGone,
}

impl DemandCount {
    fn from_observation(value: ObservationValue) -> Result<Self, DemandError> {
        match value {
            ObservationValue::Observed(value) => {
                let micros = u64::try_from(value).map_err(|_| invalid())?;
                if !micros.is_multiple_of(1_000_000) {
                    return Err(DemandError::new(
                        255,
                        "mortality counts must be exact integers",
                    ));
                }
                let count = CountCell::observed(micros / 1_000_000);
                count.validate_wonder_release().map_err(|_| {
                    DemandError::new(
                        255,
                        "protected source counts cannot be admitted as exact values",
                    )
                })?;
                Ok(Self::Count(count))
            }
            ObservationValue::Suppressed => Ok(Self::Count(CountCell::wonder_suppressed())),
            ObservationValue::Withdrawn => Ok(Self::Withdrawn),
            ObservationValue::SourceGone => Ok(Self::SourceGone),
        }
    }
}

/// An immutable authenticated input. The counts are for internal modelling,
/// not a release view; the manifest's complete rights accompany every read.
pub struct DemandSnapshot {
    digest: Digest32,
    source: DemandSource,
    manifest: SourceManifest,
    cells: BTreeMap<DemandCellKey, DemandCount>,
}

impl DemandSnapshot {
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }

    #[must_use]
    pub const fn source(&self) -> DemandSource {
        self.source
    }

    #[must_use]
    pub const fn manifest(&self) -> &SourceManifest {
        &self.manifest
    }

    #[must_use]
    pub fn cells(&self) -> &BTreeMap<DemandCellKey, DemandCount> {
        &self.cells
    }
}

/// A series explicitly binds population exposure as well as source and support.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandSeries {
    pub source: DemandSource,
    pub population_vintage: String,
    pub key: DemandCellKey,
}

impl DemandSeries {
    /// Stable row identity independent of the vintage schedule, so submitting
    /// the same series twice cannot evade the chain-ladder duplicate-row guard.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:demand-series:v1\0".to_vec();
        put_text(&mut bytes, self.source.lane());
        put_text(&mut bytes, &self.population_vintage);
        self.key.encode(&mut bytes);
        Digest32::blake3(&bytes)
    }
}

/// The caller supplies the frozen vintage/lag schedule. The source CSV slot
/// is opaque, so this importer never guesses a registration date from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpectedVintage {
    pub data_vintage: String,
    pub report_lag: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingReason {
    VintageAbsent,
    CellAbsent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineEntry {
    pub data_vintage: String,
    pub report_lag: u16,
    pub manifest: Option<Digest32>,
    pub edition: Option<String>,
    pub fetched: Option<DcInstant>,
    pub count: Option<DemandCount>,
    pub missing: Option<MissingReason>,
}

/// A sparse reporting series with joined input rights and its full schedule.
/// No rate, source reliability rule or cause of revision is inferred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandTimeline {
    series: DemandSeries,
    entries: Vec<TimelineEntry>,
    rights: Option<SourceRights>,
    protected_inputs: Vec<Digest32>,
}

impl DemandTimeline {
    #[must_use]
    pub const fn series(&self) -> &DemandSeries {
        &self.series
    }

    #[must_use]
    pub fn entries(&self) -> &[TimelineEntry] {
        &self.entries
    }

    #[must_use]
    pub const fn rights(&self) -> Option<&SourceRights> {
        self.rights.as_ref()
    }

    /// Suppression provenance from every archived vintage, including those
    /// outside the selected schedule. These identities never expose counts.
    #[must_use]
    pub fn protected_inputs(&self) -> &[Digest32] {
        &self.protected_inputs
    }

    /// Content identity of the declared series, lag schedule and authenticated
    /// source references. Missing slots participate in the hash.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:demand-timeline:v1\0".to_vec();
        bytes.extend_from_slice(self.series.digest().as_bytes());
        bytes.extend_from_slice(&(self.entries.len() as u64).to_le_bytes());
        for entry in &self.entries {
            put_text(&mut bytes, &entry.data_vintage);
            bytes.extend_from_slice(&entry.report_lag.to_le_bytes());
            match entry.manifest {
                Some(digest) => {
                    bytes.push(1);
                    bytes.extend_from_slice(digest.as_bytes());
                }
                None => bytes.push(0),
            }
        }
        bytes.extend_from_slice(&(self.protected_inputs.len() as u64).to_le_bytes());
        for digest in &self.protected_inputs {
            bytes.extend_from_slice(digest.as_bytes());
        }
        Digest32::blake3(&bytes)
    }

    /// A modelling input with literal lag positions. Missing and withdrawn
    /// observations stay None; suppressed cells retain their intervals. A
    /// terminal explicit withdrawal or source loss makes the whole row
    /// unavailable for fitting, rather than reviving an older observation.
    /// If this series is protected at any archived vintage, exact values are
    /// withheld from fitting as None, never back-solved. Original source
    /// states remain in entries; no withdrawal is relabelled an agency shutdown.
    /// Any downstream estimate inherits self.rights and is not a release.
    #[must_use]
    pub fn chain_ladder_row(&self) -> TriangleRow {
        let width = self
            .entries
            .last()
            .map_or(0, |entry| usize::from(entry.report_lag) + 1);
        let mut counts = vec![None; width];
        let terminal_unavailable = matches!(
            self.entries.iter().rev().find_map(|entry| entry.count),
            Some(DemandCount::Withdrawn | DemandCount::SourceGone)
        );
        if terminal_unavailable {
            return TriangleRow {
                cell: self.series.digest().to_hex(),
                counts,
            };
        }
        for entry in &self.entries {
            if let Some(DemandCount::Count(count)) = entry.count
                && (self.protected_inputs.is_empty()
                    || matches!(count, CountCell::Suppressed { .. }))
            {
                counts[usize::from(entry.report_lag)] = Some(count);
            }
        }
        TriangleRow {
            cell: self.series.digest().to_hex(),
            counts,
        }
    }
}

/// One explicitly aligned series in a source-backed reporting triangle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandSeriesRequest {
    pub series: DemandSeries,
    pub vintages: Vec<ExpectedVintage>,
}

/// A fitted internal additions baseline retaining all source identities,
/// exposure/basis, suppression provenance and joined rights. No rate or
/// publication authority follows from a successful fit.
#[derive(Debug)]
pub struct ImportedChainLadder {
    inputs: Vec<DemandTimeline>,
    model: ChainLadder,
    rights: Option<SourceRights>,
    digest: Digest32,
}

impl ImportedChainLadder {
    #[must_use]
    pub fn inputs(&self) -> &[DemandTimeline] {
        &self.inputs
    }

    #[must_use]
    pub const fn model(&self) -> &ChainLadder {
        &self.model
    }

    #[must_use]
    pub const fn rights(&self) -> Option<&SourceRights> {
        self.rights.as_ref()
    }

    /// Versioned computation/input identity. This binds the canonical
    /// authenticated inputs and fixed algorithm version, not an independent
    /// re-verification of the returned output's arithmetic.
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }
}

/// An authenticated, uncalibrated baseline for positive and negative net
/// revisions. Original source states and protection remain in `inputs`; model
/// quantities are neither observed counts nor permission to publish them.
#[derive(Debug)]
pub struct ImportedRevisionBaseline {
    inputs: Vec<DemandTimeline>,
    model: RevisionBaseline,
    rights: Option<SourceRights>,
    digest: Digest32,
}

impl ImportedRevisionBaseline {
    #[must_use]
    pub fn inputs(&self) -> &[DemandTimeline] { &self.inputs }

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

/// Source aggregate net changes cannot identify their physical causes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionCause {
    Unattributed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionChange {
    /// Derived minimal nonnegative split of the observed net revision, not a
    /// claim that gross additions/removals or a physical cause were observed.
    DerivedNet {
        added: u64,
        removed: u64,
        cause: RevisionCause,
    },
    Protected,
    NewlyPublished,
    NoLongerPublished,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionStep {
    pub cell: DemandCellKey,
    pub from: Digest32,
    pub to: Digest32,
    pub change: RevisionChange,
}

/// Append-only, bounded in-memory projection rebuilt from retained captures.
/// It does not invent first-capture times, witness receipts or source vintages.
#[derive(Default)]
pub struct DemandArchive {
    snapshots: BTreeMap<(DemandSource, String), DemandSnapshot>,
    by_digest: BTreeMap<Digest32, (DemandSource, String)>,
    protected: BTreeSet<(DemandSource, DemandCellKey)>,
    cell_count: usize,
    input_bytes: usize,
}

impl DemandArchive {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Verify the pinned canonical manifest and exact content/terms before
    /// mutating the archive. Re-importing an identical capture is idempotent;
    /// changing any metadata for an existing source/lane/vintage is refused.
    pub fn import_aggregate(
        &mut self,
        expected_manifest: Digest32,
        manifest_bytes: &[u8],
        content: &[u8],
        terms: &[u8],
    ) -> Result<Digest32, DemandError> {
        if manifest_bytes.len() > MAX_MANIFEST_BYTES
            || content.len() > MAX_CONTENT_BYTES
            || terms.len() > MAX_TERMS_BYTES
        {
            return Err(invalid());
        }
        if Digest32::blake3(manifest_bytes) != expected_manifest {
            return Err(DemandError::new(
                235,
                "pinned mortality manifest digest differs",
            ));
        }
        let manifest = SourceManifest::decode_canonical(manifest_bytes)?;
        let source = DemandSource::from_manifest(&manifest)?;
        let observations = manifest.verify_content(content, terms)?;
        let identity = (source, manifest.data_vintage.clone());
        if let Some(existing) = self.snapshots.get(&identity) {
            return if existing.digest == expected_manifest {
                Ok(existing.digest)
            } else {
                Err(invalid())
            };
        }
        if self.snapshots.len() >= MAX_VINTAGES
            || observations.len() > MAX_ARCHIVE_CELLS.saturating_sub(self.cell_count)
        {
            return Err(invalid());
        }
        let added_bytes = manifest_bytes
            .len()
            .checked_add(content.len())
            .and_then(|n| n.checked_add(terms.len()))
            .ok_or_else(invalid)?;
        if added_bytes > MAX_RETAINED_INPUT_BYTES.saturating_sub(self.input_bytes) {
            return Err(invalid());
        }
        for prior in self.snapshots.values() {
            if prior.source == source
                && prior.manifest.release_available_lo == manifest.release_available_lo
            {
                return Err(invalid());
            }
            if prior.manifest.terms_sha256 != manifest.terms_sha256 {
                return Err(DemandError::new(
                    260,
                    "changed source terms require explicit readmission",
                ));
            }
        }
        if !matches!(manifest.rights.terms, TermsStatus::Confirmed(_)) {
            return Err(DemandError::new(260, "source terms are not confirmed"));
        }
        let mut cells = BTreeMap::new();
        let mut protected = Vec::new();
        for observation in observations {
            let key = DemandCellKey::from_observation(&observation);
            key.validate(source)?;
            let count = DemandCount::from_observation(observation.value)?;
            if matches!(count, DemandCount::Count(CountCell::Suppressed { .. })) {
                protected.push((source, key.clone()));
            }
            if cells.insert(key, count).is_some() {
                return Err(invalid());
            }
        }
        self.cell_count += cells.len();
        self.input_bytes += added_bytes;
        self.protected.extend(protected);
        self.by_digest.insert(expected_manifest, identity.clone());
        self.snapshots.insert(
            identity,
            DemandSnapshot {
                digest: expected_manifest,
                source,
                manifest,
                cells,
            },
        );
        Ok(expected_manifest)
    }

    #[must_use]
    pub fn snapshot(&self, digest: Digest32) -> Option<&DemandSnapshot> {
        self.by_digest
            .get(&digest)
            .and_then(|identity| self.snapshots.get(identity))
    }

    /// Canonically ordered source identities, suitable for replay logs. No
    /// observation value or suppression interval is emitted by this index.
    #[must_use]
    pub fn manifest_index(&self) -> Vec<Digest32> {
        self.snapshots
            .values()
            .map(|snapshot| snapshot.digest)
            .collect()
    }

    /// Authenticated source identities determine all imported data. Import
    /// order is immaterial; a changed snapshot can never retain this digest.
    #[must_use]
    pub fn replay_digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:demand-archive:v1\0".to_vec();
        for snapshot in self.snapshots.values() {
            bytes.extend_from_slice(snapshot.digest.as_bytes());
        }
        Digest32::blake3(&bytes)
    }

    /// Derive a complete lag schedule without bridging missed captures. A
    /// present capture must retain the requested exposure vintage and ordered
    /// release clocks, even when it does not contain the requested cell.
    pub fn timeline(
        &self,
        series: &DemandSeries,
        expected: &[ExpectedVintage],
    ) -> Result<DemandTimeline, DemandError> {
        series.key.validate(series.source)?;
        if !valid_identifier(&series.population_vintage)
            || expected.is_empty()
            || expected.len() > MAX_LAGS
        {
            return Err(DemandError::new(
                725,
                "a bounded explicit vintage schedule is required",
            ));
        }
        let mut seen = BTreeSet::new();
        let mut last_lag = None;
        let mut last_release = None;
        let mut rights: Option<SourceRights> = None;
        let mut entries = Vec::with_capacity(expected.len());
        for slot in expected {
            if !valid_identifier(&slot.data_vintage)
                || usize::from(slot.report_lag) >= MAX_LAGS
                || last_lag.is_some_and(|lag| slot.report_lag <= lag)
                || !seen.insert(&slot.data_vintage)
            {
                return Err(invalid());
            }
            last_lag = Some(slot.report_lag);
            let snapshot = self
                .snapshots
                .get(&(series.source, slot.data_vintage.clone()));
            let mut entry = TimelineEntry {
                data_vintage: slot.data_vintage.clone(),
                report_lag: slot.report_lag,
                manifest: None,
                edition: None,
                fetched: None,
                count: None,
                missing: Some(MissingReason::VintageAbsent),
            };
            if let Some(snapshot) = snapshot {
                if snapshot.manifest.pop_vintage.as_deref()
                    != Some(series.population_vintage.as_str())
                {
                    return Err(DemandError::new(
                        726,
                        "reporting triangle mixes population exposures",
                    ));
                }
                if last_release.is_some_and(|time| snapshot.manifest.release_available_lo <= time) {
                    return Err(invalid());
                }
                last_release = Some(snapshot.manifest.release_available_lo);
                rights = Some(rights.map_or_else(
                    || snapshot.manifest.rights.clone(),
                    |prior| prior.join(&snapshot.manifest.rights),
                ));
                entry.manifest = Some(snapshot.digest);
                entry.edition = snapshot.manifest.edition.clone();
                entry.fetched = Some(snapshot.manifest.fetched);
                entry.count = snapshot.cells.get(&series.key).copied();
                entry.missing = entry.count.is_none().then_some(MissingReason::CellAbsent);
            }
            entries.push(entry);
        }
        let mut protected_inputs = Vec::new();
        if self
            .protected
            .contains(&(series.source, series.key.clone()))
        {
            for snapshot in self.snapshots.values() {
                if snapshot.source == series.source
                    && matches!(
                        snapshot.cells.get(&series.key),
                        Some(DemandCount::Count(CountCell::Suppressed { .. }))
                    )
                {
                    protected_inputs.push(snapshot.digest);
                    rights = Some(rights.map_or_else(
                        || snapshot.manifest.rights.clone(),
                        |prior| prior.join(&snapshot.manifest.rights),
                    ));
                }
            }
        }
        Ok(DemandTimeline {
            series: series.clone(),
            entries,
            rights,
            protected_inputs,
        })
    }

    // Both models consume the same authenticated and bounded source timelines.
    // Projection stays separate: an additions-only overflow cannot reject an
    // otherwise representable corrections-aware baseline.
    fn model_inputs(
        &self,
        requests: &[DemandSeriesRequest],
    ) -> Result<Vec<DemandTimeline>, DemandError> {
        let first = requests.first().ok_or_else(invalid)?;
        if requests.len() > MAX_MODEL_ROWS {
            return Err(invalid());
        }
        if requests
            .iter()
            .any(|request| request.vintages.is_empty() || request.vintages.len() > MAX_LAGS)
        {
            return Err(DemandError::new(
                725,
                "a bounded explicit vintage schedule is required",
            ));
        }
        // Bound the final rectangular model and all expected-slot metadata
        // before cloning timelines, rights or cell selectors.
        let width = requests
            .iter()
            .flat_map(|request| &request.vintages)
            .map(|vintage| usize::from(vintage.report_lag) + 1)
            .max()
            .unwrap_or(0);
        let slots = requests.iter().try_fold(0_usize, |total, request| {
            total.checked_add(request.vintages.len())
        });
        if width > MAX_LAGS
            || requests
                .len()
                .checked_mul(width)
                .is_none_or(|cells| cells > MAX_MODEL_CELLS || cells > MAX_CHAIN_LADDER_CELLS)
            || slots.is_none_or(|slots| slots > MAX_MODEL_CELLS)
        {
            return Err(DemandError::new(
                251,
                "reporting triangle exceeds bounded cell budget",
            ));
        }
        let mut inputs = Vec::with_capacity(requests.len());
        for request in requests {
            if request.series.source != first.series.source
                || request.series.key.question != first.series.key.question
                || request.series.key.measurand != first.series.key.measurand
                || request.series.key.region != first.series.key.region
                || request.series.key.horizon_days != first.series.key.horizon_days
            {
                return Err(DemandError::new(
                    101,
                    "reporting triangle mixes source bases or count supports",
                ));
            }
            if request.series.population_vintage != first.series.population_vintage {
                return Err(DemandError::new(
                    726,
                    "reporting triangle mixes population exposures",
                ));
            }
            inputs.push(self.timeline(&request.series, &request.vintages)?);
        }
        inputs.sort_by_key(|timeline| timeline.series.digest());
        Ok(inputs)
    }

    /// Fit an additions baseline from authenticated, explicitly lag-aligned
    /// series while retaining their provenance. Different bases, source
    /// selectors, horizon units and population exposures cannot be pooled.
    pub fn fit_chain_ladder(
        &self,
        requests: &[DemandSeriesRequest],
    ) -> Result<ImportedChainLadder, DemandError> {
        let inputs = self.model_inputs(requests)?;
        let rows: Vec<_> = inputs
            .iter()
            .map(DemandTimeline::chain_ladder_row)
            .collect();
        let model = fit_additions_baseline(&rows).map_err(|error| {
            DemandError::new(
                error.code(),
                "authenticated reporting triangle could not be fitted",
            )
        })?;
        let mut bytes = b"fdcare:imported-chain-ladder:v1\0".to_vec();
        let mut rights: Option<SourceRights> = None;
        for timeline in &inputs {
            bytes.extend_from_slice(timeline.digest().as_bytes());
            if let Some(input_rights) = timeline.rights() {
                rights = Some(
                    rights.map_or_else(|| input_rights.clone(), |prior| prior.join(input_rights)),
                );
            }
        }
        Ok(ImportedChainLadder {
            inputs,
            model,
            rights,
            digest: Digest32::blake3(&bytes),
        })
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
        requests: &[DemandSeriesRequest],
    ) -> Result<ImportedRevisionBaseline, DemandError> {
        let inputs = self.model_inputs(requests)?;
        let rows: Vec<_> = inputs.iter().map(DemandTimeline::chain_ladder_row).collect();
        let model = fit_net_revision_baseline(&rows).map_err(|error| {
            DemandError::new(error.code(), "authenticated reporting triangle could not fit a revision baseline")
        })?;
        let mut bytes = b"fdcare:imported-net-revision-baseline:v1\0".to_vec();
        bytes.extend_from_slice(model.digest().as_bytes());
        bytes.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
        let mut rights: Option<SourceRights> = None;
        for timeline in &inputs {
            bytes.extend_from_slice(timeline.digest().as_bytes());
            if let Some(input_rights) = timeline.rights() {
                rights = Some(rights.map_or_else(
                    || input_rights.clone(), |prior| prior.join(input_rights),
                ));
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
        Ok(ImportedRevisionBaseline { inputs, model, rights, digest: Digest32::blake3(&bytes) })
    }

    /// Derive signed revisions between adjacent archived releases at exactly
    /// matching support and exposure. Missing publisher releases are not
    /// inferred, and this comparison never claims a per-lag revision rate.
    /// A protected key is opaque across every stored vintage: this path never
    /// subtracts an interval or reveals a delta involving a protected cell.
    pub fn revisions(
        &self,
        from: Digest32,
        to: Digest32,
    ) -> Result<Vec<RevisionStep>, DemandError> {
        let earlier = self.snapshot(from).ok_or_else(invalid)?;
        let later = self.snapshot(to).ok_or_else(invalid)?;
        if earlier.source != later.source {
            return Err(DemandError::new(
                101,
                "mortality revisions cannot mix source bases",
            ));
        }
        if earlier.manifest.pop_vintage != later.manifest.pop_vintage {
            return Err(DemandError::new(
                726,
                "mortality revisions cannot mix population exposures",
            ));
        }
        if earlier.manifest.release_available_lo >= later.manifest.release_available_lo {
            return Err(invalid());
        }
        if self.snapshots.values().any(|snapshot| {
            snapshot.source == earlier.source
                && snapshot.manifest.release_available_lo > earlier.manifest.release_available_lo
                && snapshot.manifest.release_available_lo < later.manifest.release_available_lo
        }) {
            return Err(invalid());
        }
        let keys: BTreeSet<_> = earlier.cells.keys().chain(later.cells.keys()).collect();
        Ok(keys
            .into_iter()
            .map(|key| {
                let change = if self.protected.contains(&(earlier.source, key.clone())) {
                    RevisionChange::Protected
                } else {
                    match (earlier.cells.get(key), later.cells.get(key)) {
                        (
                            Some(DemandCount::Count(CountCell::Observed(a))),
                            Some(DemandCount::Count(CountCell::Observed(b))),
                        ) => RevisionChange::DerivedNet {
                            added: b.saturating_sub(*a),
                            removed: a.saturating_sub(*b),
                            cause: RevisionCause::Unattributed,
                        },
                        (_, Some(DemandCount::Count(CountCell::Observed(_)))) => {
                            RevisionChange::NewlyPublished
                        }
                        (Some(DemandCount::Count(CountCell::Observed(_))), _) => {
                            RevisionChange::NoLongerPublished
                        }
                        _ => RevisionChange::Unavailable,
                    }
                };
                RevisionStep {
                    cell: key.clone(),
                    from,
                    to,
                    change,
                }
            })
            .collect())
    }
}

fn put_text(bytes: &mut Vec<u8>, text: &str) {
    bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}
