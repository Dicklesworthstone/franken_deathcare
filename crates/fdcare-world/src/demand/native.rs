//! Authenticated replay of the existing native WONDER capture profile.
//!
//! The caller supplies the original retained inputs, including the sidecar and
//! catalog. The shared S0 parser is also the ingest parser; no ingest code is
//! linked and no aggregate selector, age, sex, release time or reliability rule
//! is invented. These are internal count models, never publication authority.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::count::CountCell;
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::{Milestone, SourceRow, load_sources, parse_toml};
use fdcare_core::rights::firewall::detect_personal_data;
use fdcare_core::rights::native_wonder::{
    SourceCount, WonderBasis, WonderBatch, WonderMetadata, WonderRow, parse_export,
};
use fdcare_core::rights::source_manifest::{
    CaptureStatus, ManifestVersion, SnapshotRefusal, SourceManifest,
};
use fdcare_core::rights::{
    AccessState, FreshnessState, InputRole, LicenceLane, LineageNode, OdblClass, SourceEditionId,
    SourceRights,
};
use fdcare_core::time::{CivilDate, DcInstant};

use super::chain_ladder::{
    ChainLadder, MAX_CHAIN_LADDER_CELLS, TriangleRow, fit_additions_baseline,
};
use super::revision::{RevisionBaseline, fit_revision_baseline as fit_net_revision_baseline};
use super::{DemandError, DemandSource, MissingReason, RevisionCause, RevisionChange};

const MAX_MANIFEST_BYTES: usize = 16 * 1024;
const INPUT_LIMITS: [usize; 5] = [
    16 * 1024 * 1024,
    16 * 1024,
    128 * 1024,
    1024 * 1024,
    2 * 1024 * 1024,
];
const MAX_VINTAGES: usize = 1024;
const MAX_ARCHIVE_CELLS: usize = 250_000;
const MAX_INPUT_BYTES: usize = 128 * 1024 * 1024;
const MAX_LAGS: usize = 512;
const MAX_MODEL_ROWS: usize = 1024;
const MAX_MODEL_CELLS: usize = 65_536;

fn invalid() -> DemandError {
    DemandError::new(251, "invalid or inconsistent native mortality capture")
}

fn source_error(error: SnapshotRefusal) -> DemandError {
    DemandError::new(error.code_num, "native mortality source validation failed")
}

fn source(basis: WonderBasis) -> DemandSource {
    match basis {
        WonderBasis::Residence => DemandSource::WonderProvisionalResidence,
        WonderBasis::Occurrence => DemandSource::WonderProvisionalOccurrence,
    }
}

/// The exact five retained CAS inputs used by wonder-snapshot, plus its pinned
/// FMT-VINTAGE-1 record. All slices are authenticated before any archive change.
#[derive(Clone, Copy, Debug)]
pub struct NativeWonderInput<'a> {
    pub manifest: &'a [u8],
    pub data: &'a [u8],
    pub metadata: &'a [u8],
    pub counties: &'a [u8],
    pub terms: &'a [u8],
    pub source_registry: &'a [u8],
}

impl NativeWonderInput<'_> {
    fn parts(&self) -> [&[u8]; 5] {
        [
            self.data,
            self.metadata,
            self.counties,
            self.terms,
            self.source_registry,
        ]
    }

    fn bounded_size(&self) -> Result<usize, DemandError> {
        if self.manifest.is_empty() || self.manifest.len() > MAX_MANIFEST_BYTES {
            return Err(invalid());
        }
        self.parts().iter().zip(INPUT_LIMITS).try_fold(
            self.manifest.len(),
            |total, (bytes, limit)| {
                if bytes.is_empty() || bytes.len() > limit {
                    return Err(invalid());
                }
                total.checked_add(bytes.len()).ok_or_else(invalid)
            },
        )
    }
}

/// Native geography/month identity. Source query criteria remain separately
/// bound by digest; a county/month is never silently treated as all ages/sexes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NativeCellKey {
    pub county_fips: String,
    pub month: String,
}

impl NativeCellKey {
    fn validate(&self) -> Result<(), DemandError> {
        let month = self.month.as_bytes();
        if self.county_fips.len() != 5
            || !self.county_fips.bytes().all(|b| b.is_ascii_digit())
            || month.len() != 7
            || month[4] != b'-'
            || !month[..4].iter().chain(&month[5..]).all(u8::is_ascii_digit)
        {
            return Err(invalid());
        }
        let year = self.month[..4].parse().map_err(|_| invalid())?;
        let number = self.month[5..].parse().map_err(|_| invalid())?;
        CivilDate::new(year, number, 1).map_err(|_| invalid())?;
        Ok(())
    }

    fn encode(&self, bytes: &mut Vec<u8>) {
        put_text(bytes, &self.county_fips);
        put_text(bytes, &self.month);
    }
}

/// One native source series, bound to its actual query and interpretation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDemandSeries {
    pub source: DemandSource,
    pub cell: NativeCellKey,
    pub query_support: Digest32,
    pub county_catalog_sha256: Sha256,
    pub population_vintage: String,
    pub edition: String,
}

impl NativeDemandSeries {
    fn validate(&self) -> Result<(), DemandError> {
        self.cell.validate()?;
        for text in [&self.population_vintage, &self.edition] {
            if text.trim().is_empty() || text.len() > 128 || text.chars().any(char::is_control) {
                return Err(invalid());
            }
            validate_text(text.as_bytes())?;
        }
        Ok(())
    }

    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:native-demand-series:v1\0".to_vec();
        put_text(&mut bytes, self.source.lane());
        self.cell.encode(&mut bytes);
        bytes.extend_from_slice(self.query_support.as_bytes());
        bytes.extend_from_slice(self.county_catalog_sha256.as_bytes());
        put_text(&mut bytes, &self.population_vintage);
        put_text(&mut bytes, &self.edition);
        Digest32::blake3(&bytes)
    }
}

/// Exact source snapshot, rebuilt from original native bytes. Metadata and rows
/// are immutable internal observations; raw source rates are not release views.
#[derive(Debug)]
pub struct NativeWonderSnapshot {
    digest: Digest32,
    manifest: SourceManifest,
    batch: WonderBatch,
}

impl NativeWonderSnapshot {
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }

    #[must_use]
    pub const fn manifest(&self) -> &SourceManifest {
        &self.manifest
    }

    #[must_use]
    pub const fn metadata(&self) -> &WonderMetadata {
        &self.batch.metadata
    }

    #[must_use]
    pub fn rows(&self) -> &[WonderRow] {
        self.batch.rows()
    }

    #[must_use]
    pub fn source(&self) -> DemandSource {
        source(self.batch.metadata.basis)
    }

    pub(super) const fn batch(&self) -> &WonderBatch {
        &self.batch
    }

    #[must_use]
    pub fn normalized_digest(&self) -> Digest32 {
        self.batch.normalized_digest()
    }

    /// Build an exactly supported series. Missing/ambiguous query criteria
    /// permit source replay but never an assumption that two queries agree.
    pub fn series(&self, cell: NativeCellKey) -> Result<NativeDemandSeries, DemandError> {
        cell.validate()?;
        if self.row(&cell).is_none() {
            return Err(DemandError::new(250, "native source cell is absent"));
        }
        let query_support = self.batch.query_support_digest().ok_or_else(|| {
            DemandError::new(725, "native modelling requires published query criteria")
        })?;
        Ok(NativeDemandSeries {
            source: source(self.batch.metadata.basis),
            cell,
            query_support,
            county_catalog_sha256: self.batch.metadata.county_catalog_sha256,
            population_vintage: self.batch.metadata.population_vintage.clone(),
            edition: self.batch.metadata.edition.clone(),
        })
    }

    fn row(&self, key: &NativeCellKey) -> Option<&WonderRow> {
        let index = self
            .batch
            .rows()
            .binary_search_by(|row| {
                (row.county_fips.as_str(), row.month.as_str())
                    .cmp(&(key.county_fips.as_str(), key.month.as_str()))
            })
            .ok()?;
        self.batch.rows().get(index)
    }

    fn matches_series(&self, series: &NativeDemandSeries) -> Result<(), DemandError> {
        self.matches_support(
            series.source,
            series.query_support,
            series.county_catalog_sha256,
            &series.population_vintage,
            &series.edition,
        )
    }

    pub(super) fn matches_support(
        &self,
        expected_source: DemandSource,
        query_support: Digest32,
        county_catalog: Sha256,
        population_vintage: &str,
        edition: &str,
    ) -> Result<(), DemandError> {
        if source(self.batch.metadata.basis) != expected_source {
            return Err(DemandError::new(
                101,
                "native reporting triangle mixes source bases",
            ));
        }
        if self.batch.metadata.population_vintage != population_vintage {
            return Err(DemandError::new(
                726,
                "native reporting triangle mixes population exposures",
            ));
        }
        if self.batch.metadata.edition != edition {
            return Err(DemandError::new(
                271,
                "native reporting triangle mixes source editions",
            ));
        }
        if self.batch.query_support_digest() != Some(query_support)
            || self.batch.metadata.county_catalog_sha256 != county_catalog
        {
            return Err(DemandError::new(
                251,
                "native reporting triangle mixes published query support",
            ));
        }
        Ok(())
    }
}

/// A declared source-vintage schedule; neither a release instant nor a lag is
/// inferred from a capture clock. Missing expected vintages remain explicit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeExpectedVintage {
    pub data_vintage: CivilDate,
    pub report_lag: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeTimelineEntry {
    pub data_vintage: CivilDate,
    pub report_lag: u16,
    pub manifest: Option<Digest32>,
    pub fetched: Option<DcInstant>,
    pub row: Option<WonderRow>,
    pub missing: Option<MissingReason>,
}

/// Internal source rows and the provenance needed to reproduce their model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDemandTimeline {
    admission_registry: Digest32,
    series: NativeDemandSeries,
    entries: Vec<NativeTimelineEntry>,
    rights: Option<SourceRights>,
    protected_inputs: Vec<Digest32>,
}

impl NativeDemandTimeline {
    #[must_use]
    pub const fn series(&self) -> &NativeDemandSeries {
        &self.series
    }

    #[must_use]
    pub fn entries(&self) -> &[NativeTimelineEntry] {
        &self.entries
    }

    #[must_use]
    pub const fn rights(&self) -> Option<&SourceRights> {
        self.rights.as_ref()
    }

    #[must_use]
    pub fn protected_inputs(&self) -> &[Digest32] {
        &self.protected_inputs
    }

    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:native-demand-timeline:v1\0".to_vec();
        bytes.extend_from_slice(self.admission_registry.as_bytes());
        bytes.extend_from_slice(self.series.digest().as_bytes());
        bytes.extend_from_slice(&(self.entries.len() as u64).to_le_bytes());
        for entry in &self.entries {
            bytes.extend_from_slice(&entry.data_vintage.to_unix_days().to_le_bytes());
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

    /// Preserve lag positions and source suppression. An explicit latest
    /// source Missing/NotApplicable/Withheld value blocks revival of an older
    /// count. A missing capture or absent row is a different, retained state.
    #[must_use]
    pub fn chain_ladder_row(&self) -> TriangleRow {
        let width = self
            .entries
            .last()
            .map_or(0, |entry| usize::from(entry.report_lag) + 1);
        let mut counts = vec![None; width];
        let latest = self
            .entries
            .iter()
            .rev()
            .find_map(|entry| entry.row.as_ref());
        let unavailable = latest.is_some_and(|row| !matches!(row.deaths, SourceCount::Count(_)));
        if !unavailable {
            for entry in &self.entries {
                if let Some(row) = &entry.row
                    && let SourceCount::Count(count) = row.deaths
                    && (self.protected_inputs.is_empty()
                        || matches!(count, CountCell::Suppressed { .. }))
                {
                    counts[usize::from(entry.report_lag)] = Some(count);
                }
            }
        }
        TriangleRow {
            cell: self.series.digest().to_hex(),
            counts,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeSeriesRequest {
    pub series: NativeDemandSeries,
    pub vintages: Vec<NativeExpectedVintage>,
}

/// A fitted internal additions baseline. Its digest identifies the versioned
/// computation and canonical authenticated inputs, not an output proof.
#[derive(Debug)]
pub struct NativeImportedChainLadder {
    inputs: Vec<NativeDemandTimeline>,
    model: ChainLadder,
    rights: Option<SourceRights>,
    digest: Digest32,
}

impl NativeImportedChainLadder {
    #[must_use]
    pub fn inputs(&self) -> &[NativeDemandTimeline] {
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

    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }
}

/// An authenticated, uncalibrated baseline for positive and negative net
/// revisions. Original source states and protection remain in `inputs`; model
/// quantities are neither observed counts nor permission to publish them.
#[derive(Debug)]
pub struct NativeImportedRevisionBaseline {
    inputs: Vec<NativeDemandTimeline>,
    model: RevisionBaseline,
    rights: Option<SourceRights>,
    digest: Digest32,
}

impl NativeImportedRevisionBaseline {
    #[must_use]
    pub fn inputs(&self) -> &[NativeDemandTimeline] { &self.inputs }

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeRevisionStep {
    pub cell: NativeCellKey,
    pub from: Digest32,
    pub to: Digest32,
    pub change: RevisionChange,
}

/// An append-only bounded projection of owned native captures. The caller
/// retains the original CAS blobs. Each source/basis and declared data vintage
/// identifies one immutable snapshot; a different capture cannot overwrite it.
pub struct NativeWonderArchive {
    admission_registry: Digest32,
    admitted_source: SourceRow,
    snapshots: BTreeMap<(DemandSource, CivilDate), NativeWonderSnapshot>,
    by_digest: BTreeMap<Digest32, (DemandSource, CivilDate)>,
    // Unknown query support protects every same-county/month query. Known
    // distinct query support stays separate, so a coarser total keeps its own support.
    protected: BTreeSet<(DemandSource, Option<Digest32>, NativeCellKey)>,
    input_bytes: usize,
    cell_count: usize,
}

impl NativeWonderArchive {
    /// Use the current admitted source registry, just as native replay does in
    /// the ingest closure. Its identity remains in every derived replay digest.
    pub fn new(source_registry: &[u8]) -> Result<Self, DemandError> {
        let admitted_source = catalog_source(source_registry)?;
        Ok(Self {
            admission_registry: Digest32::blake3(source_registry),
            admitted_source,
            snapshots: BTreeMap::new(),
            by_digest: BTreeMap::new(),
            protected: BTreeSet::new(),
            input_bytes: source_registry.len(),
            cell_count: 0,
        })
    }

    /// Replay the exact existing native profile. No forged acquisition clock,
    /// resolver, source edition, rights label or fixture/live status is accepted.
    pub fn import(
        &mut self,
        expected_manifest: Digest32,
        input: NativeWonderInput<'_>,
    ) -> Result<Digest32, DemandError> {
        let input_size = input.bounded_size()?;
        if Digest32::blake3(input.manifest) != expected_manifest {
            return Err(DemandError::new(
                235,
                "pinned native mortality manifest digest differs",
            ));
        }
        let reimport = self.by_digest.contains_key(&expected_manifest);
        if !reimport
            && (self.snapshots.len() >= MAX_VINTAGES
                || input_size > MAX_INPUT_BYTES.saturating_sub(self.input_bytes))
        {
            return Err(invalid());
        }
        let manifest_text = std::str::from_utf8(input.manifest).map_err(|_| invalid())?;
        let captured = SourceManifest::from_json_line(manifest_text).map_err(source_error)?;
        if captured.wire_version != ManifestVersion::V2
            || format!("{}\n", captured.to_canonical_json()).as_bytes() != input.manifest
        {
            return Err(invalid());
        }
        let parts = input.parts();
        for bytes in &parts[..4] {
            validate_text(bytes)?;
        }
        let retained_source = catalog_source(input.source_registry)?;
        if !same_source(&retained_source, &self.admitted_source) {
            return Err(DemandError::new(
                250,
                "native capture source differs from current admission",
            ));
        }
        let batch = parse_export(
            input.data,
            WonderMetadata::from_toml(input.metadata).map_err(source_error)?,
            input.counties,
            input.terms,
        )
        .map_err(source_error)?;
        let expected = capture_manifest(&batch, parts, captured.fetched)?;
        if captured != expected {
            return Err(invalid());
        }
        let source = source(batch.metadata.basis);
        let identity = (source, batch.metadata.data_vintage);
        if let Some(existing) = self.snapshots.get(&identity) {
            return if existing.digest == expected_manifest {
                Ok(expected_manifest)
            } else {
                Err(invalid())
            };
        }
        if batch.rows().len() > MAX_ARCHIVE_CELLS.saturating_sub(self.cell_count) {
            return Err(invalid());
        }
        if self
            .snapshots
            .values()
            .any(|prior| prior.manifest.terms_sha256 != captured.terms_sha256)
        {
            return Err(DemandError::new(
                260,
                "changed native source terms require explicit readmission",
            ));
        }
        // Every check finishes before protection, counters or indexes change.
        let protected: Vec<_> = batch
            .rows()
            .iter()
            .filter(|row| matches!(row.deaths, SourceCount::Count(CountCell::Suppressed { .. })))
            .map(|row| {
                (
                    source,
                    batch.query_support_digest(),
                    NativeCellKey {
                        county_fips: row.county_fips.clone(),
                        month: row.month.clone(),
                    },
                )
            })
            .collect();
        self.input_bytes += input_size;
        self.cell_count += batch.rows().len();
        self.protected.extend(protected);
        self.by_digest.insert(expected_manifest, identity);
        self.snapshots.insert(
            identity,
            NativeWonderSnapshot {
                digest: expected_manifest,
                manifest: captured,
                batch,
            },
        );
        Ok(expected_manifest)
    }

    #[must_use]
    pub fn snapshot(&self, digest: Digest32) -> Option<&NativeWonderSnapshot> {
        self.by_digest
            .get(&digest)
            .and_then(|key| self.snapshots.get(key))
    }

    #[must_use]
    pub fn manifest_index(&self) -> Vec<Digest32> {
        self.snapshots
            .values()
            .map(|snapshot| snapshot.digest)
            .collect()
    }

    #[must_use]
    pub fn replay_digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:native-demand-archive:v1\0".to_vec();
        bytes.extend_from_slice(self.admission_registry.as_bytes());
        for snapshot in self.snapshots.values() {
            bytes.extend_from_slice(snapshot.digest.as_bytes());
        }
        Digest32::blake3(&bytes)
    }

    fn is_protected(&self, source: DemandSource, query: Digest32, key: &NativeCellKey) -> bool {
        self.protected.contains(&(source, Some(query), key.clone()))
            || self.protected.contains(&(source, None, key.clone()))
    }

    pub fn timeline(
        &self,
        series: &NativeDemandSeries,
        expected: &[NativeExpectedVintage],
    ) -> Result<NativeDemandTimeline, DemandError> {
        series.validate()?;
        if expected.is_empty() || expected.len() > MAX_LAGS {
            return Err(DemandError::new(
                725,
                "a bounded explicit native vintage schedule is required",
            ));
        }
        let mut previous_lag = None;
        let mut previous_vintage = None;
        let mut entries = Vec::with_capacity(expected.len());
        let mut rights: Option<SourceRights> = None;
        for slot in expected {
            if usize::from(slot.report_lag) >= MAX_LAGS
                || previous_lag.is_some_and(|lag| slot.report_lag <= lag)
                || previous_vintage.is_some_and(|vintage| slot.data_vintage <= vintage)
            {
                return Err(invalid());
            }
            previous_lag = Some(slot.report_lag);
            previous_vintage = Some(slot.data_vintage);
            let mut entry = NativeTimelineEntry {
                data_vintage: slot.data_vintage,
                report_lag: slot.report_lag,
                manifest: None,
                fetched: None,
                row: None,
                missing: Some(MissingReason::VintageAbsent),
            };
            if let Some(snapshot) = self.snapshots.get(&(series.source, slot.data_vintage)) {
                snapshot.matches_series(series)?;
                entry.manifest = Some(snapshot.digest);
                entry.fetched = Some(snapshot.manifest.fetched);
                entry.row = snapshot.row(&series.cell).cloned();
                entry.missing = entry.row.is_none().then_some(MissingReason::CellAbsent);
                rights = Some(join_rights(rights, &snapshot.manifest.rights));
            }
            entries.push(entry);
        }
        let mut protected_inputs = Vec::new();
        if self.is_protected(series.source, series.query_support, &series.cell) {
            for snapshot in self.snapshots.values() {
                if source(snapshot.batch.metadata.basis) == series.source
                    && (snapshot.batch.query_support_digest().is_none()
                        || snapshot.batch.query_support_digest() == Some(series.query_support))
                    && snapshot.row(&series.cell).is_some_and(|row| {
                        matches!(row.deaths, SourceCount::Count(CountCell::Suppressed { .. }))
                    })
                {
                    protected_inputs.push(snapshot.digest);
                    rights = Some(join_rights(rights, &snapshot.manifest.rights));
                }
            }
        }
        Ok(NativeDemandTimeline {
            admission_registry: self.admission_registry,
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
        requests: &[NativeSeriesRequest],
    ) -> Result<Vec<NativeDemandTimeline>, DemandError> {
        let first = requests.first().ok_or_else(invalid)?;
        if requests.len() > MAX_MODEL_ROWS
            || requests
                .iter()
                .any(|request| request.vintages.is_empty() || request.vintages.len() > MAX_LAGS)
        {
            return Err(DemandError::new(
                725,
                "a bounded native reporting triangle is required",
            ));
        }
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
                "native reporting triangle exceeds bounded cell budget",
            ));
        }
        let mut inputs = Vec::with_capacity(requests.len());
        let mut seen = BTreeSet::new();
        for request in requests {
            if request.series.source != first.series.source
                || request.series.cell.county_fips != first.series.cell.county_fips
                || request.series.query_support != first.series.query_support
                || request.series.county_catalog_sha256 != first.series.county_catalog_sha256
            {
                return Err(DemandError::new(
                    101,
                    "native reporting triangle mixes count supports",
                ));
            }
            if request.series.population_vintage != first.series.population_vintage {
                return Err(DemandError::new(
                    726,
                    "native reporting triangle mixes population exposures",
                ));
            }
            if request.series.edition != first.series.edition {
                return Err(DemandError::new(
                    271,
                    "native reporting triangle mixes source editions",
                ));
            }
            request.series.validate()?;
            if !seen.insert(request.series.digest()) {
                return Err(invalid());
            }
            inputs.push(self.timeline(&request.series, &request.vintages)?);
        }
        inputs.sort_by_key(|timeline| timeline.series.digest());
        Ok(inputs)
    }

    /// Fit only comparable county/month rows. Different months are cohorts;
    /// geography, query, edition, basis and exposure remain exactly shared.
    pub fn fit_chain_ladder(
        &self,
        requests: &[NativeSeriesRequest],
    ) -> Result<NativeImportedChainLadder, DemandError> {
        let inputs = self.model_inputs(requests)?;
        let rows: Vec<_> = inputs
            .iter()
            .map(NativeDemandTimeline::chain_ladder_row)
            .collect();
        let model = fit_additions_baseline(&rows).map_err(|error| {
            DemandError::new(
                error.code(),
                "authenticated native reporting triangle could not be fitted",
            )
        })?;
        let mut bytes = b"fdcare:native-imported-chain-ladder:v1\0".to_vec();
        let mut rights = None;
        for timeline in &inputs {
            bytes.extend_from_slice(timeline.digest().as_bytes());
            if let Some(input_rights) = timeline.rights() {
                rights = Some(join_rights(rights, input_rights));
            }
        }
        Ok(NativeImportedChainLadder {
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
        requests: &[NativeSeriesRequest],
    ) -> Result<NativeImportedRevisionBaseline, DemandError> {
        let inputs = self.model_inputs(requests)?;
        let rows: Vec<_> = inputs.iter().map(NativeDemandTimeline::chain_ladder_row).collect();
        let model = fit_net_revision_baseline(&rows).map_err(|error| {
            DemandError::new(error.code(), "authenticated native reporting triangle could not fit a revision baseline")
        })?;
        let mut bytes = b"fdcare:native-imported-net-revision-baseline:v1\0".to_vec();
        bytes.extend_from_slice(model.digest().as_bytes());
        bytes.extend_from_slice(self.admission_registry.as_bytes());
        bytes.extend_from_slice(&(inputs.len() as u64).to_le_bytes());
        let mut rights: Option<SourceRights> = None;
        for timeline in &inputs {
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
        Ok(NativeImportedRevisionBaseline { inputs, model, rights, digest: Digest32::blake3(&bytes) })
    }

    /// Nonnegative net revision split between adjacent archived source
    /// vintages. Counts are never subtracted across support/edition/exposure
    /// changes, or when any retained matching input protects that cell.
    pub fn revisions(
        &self,
        from: Digest32,
        to: Digest32,
    ) -> Result<Vec<NativeRevisionStep>, DemandError> {
        let old = self.snapshot(from).ok_or_else(invalid)?;
        let new = self.snapshot(to).ok_or_else(invalid)?;
        let query = old.batch.query_support_digest().ok_or_else(|| {
            DemandError::new(725, "native revisions require published query criteria")
        })?;
        let source = source(old.batch.metadata.basis);
        new.matches_support(
            source,
            query,
            old.batch.metadata.county_catalog_sha256,
            &old.batch.metadata.population_vintage,
            &old.batch.metadata.edition,
        )?;
        if old.batch.metadata.data_vintage >= new.batch.metadata.data_vintage
            || self.snapshots.values().any(|snapshot| {
                self::source(snapshot.batch.metadata.basis) == source
                    && snapshot.batch.metadata.data_vintage > old.batch.metadata.data_vintage
                    && snapshot.batch.metadata.data_vintage < new.batch.metadata.data_vintage
            })
        {
            return Err(invalid());
        }
        let keys: BTreeSet<_> = old
            .rows()
            .iter()
            .chain(new.rows())
            .map(|row| NativeCellKey {
                county_fips: row.county_fips.clone(),
                month: row.month.clone(),
            })
            .collect();
        Ok(keys
            .into_iter()
            .map(|cell| {
                let change = if self.is_protected(source, query, &cell) {
                    RevisionChange::Protected
                } else {
                    match (
                        old.row(&cell).map(|row| row.deaths),
                        new.row(&cell).map(|row| row.deaths),
                    ) {
                        (
                            Some(SourceCount::Count(CountCell::Observed(a))),
                            Some(SourceCount::Count(CountCell::Observed(b))),
                        ) => RevisionChange::DerivedNet {
                            added: b.saturating_sub(a),
                            removed: a.saturating_sub(b),
                            cause: RevisionCause::Unattributed,
                        },
                        (_, Some(SourceCount::Count(CountCell::Observed(_)))) => {
                            RevisionChange::NewlyPublished
                        }
                        (Some(SourceCount::Count(CountCell::Observed(_))), _) => {
                            RevisionChange::NoLongerPublished
                        }
                        _ => RevisionChange::Unavailable,
                    }
                };
                NativeRevisionStep {
                    cell,
                    from,
                    to,
                    change,
                }
            })
            .collect())
    }
}

fn join_rights(previous: Option<SourceRights>, rights: &SourceRights) -> SourceRights {
    previous.map_or_else(|| rights.clone(), |prior| prior.join(rights))
}

fn put_text(bytes: &mut Vec<u8>, text: &str) {
    bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

fn catalog_source(bytes: &[u8]) -> Result<SourceRow, DemandError> {
    if bytes.is_empty() || bytes.len() > INPUT_LIMITS[4] {
        return Err(invalid());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let doc = parse_toml(text).map_err(|_| invalid())?;
    let mut seen = BTreeSet::new();
    let mut selected = None;
    for row in load_sources(&doc, Milestone::M4).map_err(|_| invalid())? {
        if !seen.insert(row.id.clone()) {
            return Err(invalid());
        }
        if row.id == "1.02" {
            if row.tier == "T3" || row.disposition == "Excluded" {
                return Err(DemandError::new(
                    257,
                    "native source is excluded by admission",
                ));
            }
            if row.tier != "T1" || row.disposition != "Admitted" {
                return Err(DemandError::new(
                    265,
                    "native WONDER source requires admitted T1 rights",
                ));
            }
            selected = Some(row);
        }
    }
    selected.ok_or_else(|| DemandError::new(250, "native WONDER source is absent from admission"))
}

fn same_source(a: &SourceRow, b: &SourceRow) -> bool {
    a.id == b.id
        && a.name == b.name
        && a.publisher == b.publisher
        && a.access == b.access
        && a.tier == b.tier
        && a.disposition == b.disposition
}

fn validate_text(bytes: &[u8]) -> Result<(), DemandError> {
    let text = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let lower = text.to_ascii_lowercase();
    if detect_personal_data(text).is_some()
        || text
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '"'))
            .any(|s| s.contains('@') && !s.contains("://"))
        || [
            "-----begin private key",
            "-----begin rsa private key",
            "-----begin openssh private key",
            "authorization: bearer ",
            "aws_secret_access_key=",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return Err(DemandError::new(
            258,
            "personal or credential data cannot enter native demand",
        ));
    }
    Ok(())
}

/// Reconstruct the unchanged wonder-snapshot manifest, including its existing
/// five-input lineage and operator PII declaration. Full equality below binds
/// every metadata field and preserves the original native capture semantics.
fn capture_manifest(
    batch: &WonderBatch,
    inputs: [&[u8]; 5],
    fetched: DcInstant,
) -> Result<SourceManifest, DemandError> {
    let pull_date = CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000))
        .map_err(|_| invalid())?;
    if batch.metadata.data_vintage > pull_date {
        return Err(DemandError::new(
            221,
            "native declared vintage is later than capture",
        ));
    }
    let digests = inputs.map(Digest32::blake3);
    let roles = [
        InputRole::ValueSource,
        InputRole::Selection,
        InputRole::Selection,
        InputRole::Selection,
        InputRole::Selection,
    ];
    let interpretation = LineageNode {
        inputs: digests.into_iter().zip(roles).collect(),
        transform: Digest32::blake3(b"fdcare:wonder-native-capture:v1\0"),
        odbl: OdblClass::NotDerived,
    }
    .digest();
    let mut declaration = b"fdcare:mortality:operator-pii-declaration:v1\0".to_vec();
    declaration.extend_from_slice(interpretation.as_bytes());
    Ok(SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: "1.02".into(),
        tape_lane: batch.metadata.basis.lane().into(),
        domain: "us-native-mortality-observation".into(),
        lane: LicenceLane::WonderSuppressed,
        pull_date_utc: pull_date,
        fetched,
        data_vintage: batch.metadata.data_vintage.to_string(),
        pop_vintage: Some(batch.metadata.population_vintage.clone()),
        cas_blake3: digests[0],
        content_sha256: Sha256::digest(inputs[0]),
        terms_sha256: batch.metadata.terms_sha256,
        rights: SourceRights::wonder_suppressed(interpretation, digests[3], "NCHS-9"),
        edition: Some(
            SourceEditionId::new("1.02", &batch.metadata.edition).map_err(|_| invalid())?,
        ),
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(&declaration)),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::OperatorProvided {
            byte_len: inputs[0].len() as u64,
        },
    })
}

/// The snapshot that importing this export would keep, for the tests of its readers. `sidecar`
/// lacks only its two input digests.
#[cfg(test)]
pub(super) fn captured(
    data: &str,
    sidecar: &str,
    counties: &str,
) -> Result<NativeWonderSnapshot, DemandError> {
    let terms = "Synthetic terms for the adapter's own tests, not a live capture";
    captured_under(terms, data, sidecar, counties)
}

#[cfg(test)]
pub(super) fn captured_under(
    terms: &str,
    data: &str,
    sidecar: &str,
    counties: &str,
) -> Result<NativeWonderSnapshot, DemandError> {
    let sidecar = format!(
        "{sidecar}terms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
        Sha256::digest(terms.as_bytes()),
        Sha256::digest(counties.as_bytes()),
    );
    let batch = parse_export(
        data.as_bytes(),
        WonderMetadata::from_toml(sidecar.as_bytes()).map_err(source_error)?,
        counties.as_bytes(),
        terms.as_bytes(),
    )
    .map_err(source_error)?;
    let noon = batch.metadata.data_vintage.to_unix_days() * 86_400 + 43_200;
    let manifest = capture_manifest(
        &batch,
        [data, &sidecar, counties, terms, "synthetic registry"].map(str::as_bytes),
        DcInstant::from_secs(noon).map_err(|_| invalid())?,
    )?;
    Ok(NativeWonderSnapshot {
        digest: Digest32::blake3(format!("{}\n", manifest.to_canonical_json()).as_bytes()),
        manifest,
        batch,
    })
}
