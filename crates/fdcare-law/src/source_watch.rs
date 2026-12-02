//! Read-only source drift diagnostics for dated law editions (BD-047, ADR-LAW-02).
//!
//! The caller supplies snapshotter rows and authenticated immutable source bytes.
//! This kernel has no filesystem, network, ambient clock, review, or packet access.
//! Observations after the requested time do not participate in the report, and a
//! missing capture is an explicit gap rather than evidence that nothing changed.

mod registry;
pub use registry::{
    SourceDiagnostic, SourceSnapshot, SourceWatchCatalog, SourceWatchError, WatchedEdition,
    WatchedSource,
};

use std::collections::BTreeMap;
use std::fmt;

use fdcare_core::ids::{Digest32, EditionId};
use fdcare_core::time::DcInstant;

use crate::edition::{Edition, EditionStatus, Jurisdiction, LawTopic, LawTraceEvent, LawTraceSink};

pub const MAX_LAW_SOURCE_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_LAW_SOURCE_TOTAL_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_LAW_SOURCE_ROWS: usize = 8192;
pub const MAX_LAW_SOURCE_SNAPSHOTS: usize = 32768;
pub const MAX_LAW_SOURCE_EDITIONS: usize = 1024;
const MAX_BINDINGS: usize = 16384;
const DAY_MICROS: i128 = 86_400_000_000;

/// Bounded source failures with static diagnostics, never source content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LawSourceError {
    code: u16,
    detail: &'static str,
}

impl LawSourceError {
    const fn new(code: u16, detail: &'static str) -> Self {
        Self { code, detail }
    }

    #[must_use]
    pub const fn code(&self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self.code {
            235 | 251 => 8,
            _ => 3,
        }
    }
}

impl fmt::Display for LawSourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for LawSourceError {}

/// A source's topic-specific polling cadence, supplied by the snapshotter row.
/// One source may serve several topics with different cadences; its ID must
/// still identify exactly one URL, and one URL exactly one ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LawSourceRow {
    pub source_id: String,
    pub source_url: String,
    pub topic: LawTopic,
    pub cadence_days: u32,
}

impl LawSourceRow {
    fn validate(&self) -> Result<(), LawSourceError> {
        if !valid_source_id(&self.source_id)
            || !valid_source_url(&self.source_url)
            || self.cadence_days == 0
        {
            return Err(LawSourceError::new(
                251,
                "invalid law source row, URL or polling cadence",
            ));
        }
        Ok(())
    }
}

/// An immutable observation. Construction authenticates its bytes rather than
/// accepting an unverified digest assertion from a caller. Historical archive
/// evidence is kept separate from new, successful snapshotter captures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LawSourceSnapshot {
    source_id: String,
    fetched: DcInstant,
    digest: Digest32,
    content: Vec<u8>,
    archive_only: bool,
    missing: bool,
}

impl LawSourceSnapshot {
    /// A successful snapshotter capture at its recorded acquisition instant.
    /// The caller verifies its source identity, capture status and manifest;
    /// this constructor independently verifies the content digest and bound.
    pub fn new(
        source_id: String,
        fetched: DcInstant,
        expected_digest: Digest32,
        content: Vec<u8>,
    ) -> Result<Self, LawSourceError> {
        if !valid_source_id(&source_id)
            || content.is_empty()
            || content.len() > MAX_LAW_SOURCE_BYTES
        {
            return Err(LawSourceError::new(
                251,
                "invalid law source capture or content byte budget exceeded",
            ));
        }
        if expected_digest == Digest32::from_bytes([0; 32])
            || Digest32::blake3(&content) != expected_digest
        {
            return Err(LawSourceError::new(
                235,
                "law source capture content does not match its pinned digest",
            ));
        }
        Ok(Self {
            source_id,
            fetched,
            digest: expected_digest,
            content,
            archive_only: false,
            missing: false,
        })
    }

    /// Preserve the original bytes cited by an edition for replay. Reading an
    /// old archive today does not create a new source observation or reset its
    /// monitoring cadence. Pass the original acquisition time, not read time.
    pub fn archived(
        source_id: String,
        fetched: DcInstant,
        expected_digest: Digest32,
        content: Vec<u8>,
    ) -> Result<Self, LawSourceError> {
        let mut snapshot = Self::new(source_id, fetched, expected_digest, content)?;
        snapshot.archive_only = true;
        Ok(snapshot)
    }

    /// A recorded failed pull supersedes earlier observations without inventing
    /// content or erasing the original replay bytes. Its digest is the reserved
    /// all-zero marker, which successful captures cannot use.
    pub fn missing(source_id: String, fetched: DcInstant) -> Result<Self, LawSourceError> {
        if !valid_source_id(&source_id) {
            return Err(LawSourceError::new(
                251,
                "invalid unavailable law source identity",
            ));
        }
        Ok(Self {
            source_id,
            fetched,
            digest: Digest32::from_bytes([0; 32]),
            content: Vec::new(),
            archive_only: false,
            missing: true,
        })
    }

    #[must_use]
    pub const fn is_missing(&self) -> bool {
        self.missing
    }

    #[must_use]
    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    #[must_use]
    pub const fn fetched(&self) -> DcInstant {
        self.fetched
    }

    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }

    #[must_use]
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    #[must_use]
    pub const fn is_archived(&self) -> bool {
        self.archive_only
    }
}

/// A missing capture or elapsed topic cadence degrades the read. None of these
/// findings changes an edition's legal or verification state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LawSourceDiagnostic {
    OriginalUnavailable,
    Missing,
    Overdue,
}

impl LawSourceDiagnostic {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OriginalUnavailable => "OriginalUnavailable",
            Self::Missing => "Missing",
            Self::Overdue => "Overdue",
        }
    }
}

/// One edition's comparison with one source, retaining both identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LawSourceCheck {
    pub edition_id: EditionId,
    pub jurisdiction: Jurisdiction,
    pub topic: LawTopic,
    pub verification: &'static str,
    pub source_id: String,
    pub source_url: String,
    pub pinned_digest: Digest32,
    pub latest_digest: Option<Digest32>,
    pub latest_fetched: Option<DcInstant>,
    pub cadence_days: u32,
    pub original_available: bool,
    pub changed: bool,
    pub overdue: bool,
    pub diagnostics: Vec<LawSourceDiagnostic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LawSourceReport {
    pub as_of: DcInstant,
    /// Stable order: edition ID, then source ID. Multiple sections citing the
    /// same source in one edition produce one check.
    pub checks: Vec<LawSourceCheck>,
}

impl LawSourceReport {
    pub fn changes(&self) -> impl Iterator<Item = &LawSourceCheck> {
        self.checks.iter().filter(|check| check.changed)
    }

    #[must_use]
    pub fn is_degraded(&self) -> bool {
        self.checks
            .iter()
            .any(|check| check.changed || !check.diagnostics.is_empty())
    }
}

#[derive(Debug)]
struct Binding {
    edition_index: usize,
    row: LawSourceRow,
    pinned_digest: Digest32,
}

/// Validated read model. No operation can mutate an edition, rewrite a capture,
/// open an edition review, or mark a dependent packet stale at M0.
#[derive(Debug)]
pub struct LawSourceWatch {
    editions: Vec<Edition>,
    bindings: Vec<Binding>,
    history: BTreeMap<String, BTreeMap<DcInstant, Option<Digest32>>>,
    archives: BTreeMap<String, BTreeMap<Digest32, DcInstant>>,
    objects: BTreeMap<Digest32, Vec<u8>>,
}

impl LawSourceWatch {
    pub fn new(
        mut editions: Vec<Edition>,
        rows: Vec<LawSourceRow>,
        snapshots: Vec<LawSourceSnapshot>,
    ) -> Result<Self, LawSourceError> {
        if editions.is_empty()
            || editions.len() > MAX_LAW_SOURCE_EDITIONS
            || rows.len() > MAX_LAW_SOURCE_ROWS
            || snapshots.len() > MAX_LAW_SOURCE_SNAPSHOTS
        {
            return Err(LawSourceError::new(
                251,
                "empty law pack or source monitor item budget exceeded",
            ));
        }

        let mut catalog = BTreeMap::new();
        let mut urls_by_id = BTreeMap::new();
        let mut ids_by_url = BTreeMap::new();
        for row in rows {
            row.validate()?;
            if urls_by_id
                .insert(row.source_id.clone(), row.source_url.clone())
                .is_some_and(|url| url != row.source_url)
                || ids_by_url
                    .insert(row.source_url.clone(), row.source_id.clone())
                    .is_some_and(|id| id != row.source_id)
            {
                return Err(LawSourceError::new(
                    251,
                    "law source IDs and URLs must have an unambiguous mapping",
                ));
            }
            let key = (row.source_url.clone(), row.topic.clone());
            if catalog.insert(key, row).is_some() {
                return Err(LawSourceError::new(
                    251,
                    "duplicate topic cadence for one law source",
                ));
            }
        }

        editions.sort_by_key(|edition| edition.id.clone());
        if editions.windows(2).any(|pair| pair[0].id == pair[1].id) {
            return Err(LawSourceError::new(110, "duplicate law edition identity"));
        }
        let mut bindings = Vec::new();
        let mut citation_count = 0usize;
        for (edition_index, edition) in editions.iter().enumerate() {
            let mut cited = BTreeMap::new();
            for citation in edition.sources.iter() {
                citation_count += 1;
                if citation_count > MAX_BINDINGS {
                    return Err(LawSourceError::new(
                        251,
                        "law edition source binding budget exceeded",
                    ));
                }
                if !citation.is_valid_cited_source() {
                    return Err(LawSourceError::new(
                        110,
                        "law edition contains an unread or invalid source citation",
                    ));
                }
                let row = catalog
                    .get(&(citation.source_url.clone(), edition.topic.clone()))
                    .ok_or_else(|| {
                        LawSourceError::new(
                            110,
                            "law edition citation has no matching snapshotter source row and topic",
                        )
                    })?;
                if let Some(previous) = cited.insert(row.source_id.clone(), citation.source_hash) {
                    if previous != citation.source_hash {
                        return Err(LawSourceError::new(
                            110,
                            "one law edition pins conflicting digests for the same source",
                        ));
                    }
                    continue;
                }
                bindings.push(Binding {
                    edition_index,
                    row: row.clone(),
                    pinned_digest: citation.source_hash,
                });
            }
        }
        bindings.sort_by(|left, right| {
            left.edition_index
                .cmp(&right.edition_index)
                .then_with(|| left.row.source_id.cmp(&right.row.source_id))
        });

        let mut history: BTreeMap<String, BTreeMap<DcInstant, Option<Digest32>>> = BTreeMap::new();
        let mut archives: BTreeMap<String, BTreeMap<Digest32, DcInstant>> = BTreeMap::new();
        let mut objects = BTreeMap::new();
        let mut total_bytes = 0usize;
        for snapshot in snapshots {
            if !urls_by_id.contains_key(&snapshot.source_id) {
                return Err(LawSourceError::new(
                    250,
                    "law source capture has no registered source row",
                ));
            }
            let observed_digest = (!snapshot.missing).then_some(snapshot.digest);
            if snapshot.archive_only {
                archives
                    .entry(snapshot.source_id)
                    .or_default()
                    .entry(snapshot.digest)
                    .and_modify(|instant| *instant = (*instant).min(snapshot.fetched))
                    .or_insert(snapshot.fetched);
            } else if let Some(prior) = history
                .entry(snapshot.source_id)
                .or_default()
                .insert(snapshot.fetched, observed_digest)
                && prior != observed_digest
            {
                return Err(LawSourceError::new(
                    235,
                    "different law source captures claim the same source and instant",
                ));
            }
            if snapshot.missing {
                continue;
            }
            match objects.entry(snapshot.digest) {
                std::collections::btree_map::Entry::Occupied(entry) => {
                    if entry.get() != &snapshot.content {
                        return Err(LawSourceError::new(
                            235,
                            "law source digest identifies inconsistent bytes",
                        ));
                    }
                }
                std::collections::btree_map::Entry::Vacant(entry) => {
                    total_bytes += snapshot.content.len();
                    if total_bytes > MAX_LAW_SOURCE_TOTAL_BYTES {
                        return Err(LawSourceError::new(
                            251,
                            "law source archive byte budget exceeded",
                        ));
                    }
                    entry.insert(snapshot.content);
                }
            }
        }
        Ok(Self {
            editions,
            bindings,
            history,
            archives,
            objects,
        })
    }

    /// Produce current diagnostic rows without rewriting legal state. Scheduled
    /// successors are monitored too; superseded editions remain replayable but
    /// are not treated as current drift targets.
    pub fn report(
        &self,
        as_of: DcInstant,
        sink: &mut dyn LawTraceSink,
    ) -> Result<LawSourceReport, LawSourceError> {
        let mut checks = Vec::new();
        for binding in &self.bindings {
            let edition = &self.editions[binding.edition_index];
            if matches!(edition.status, EditionStatus::Superseded { .. }) {
                continue;
            }
            let history = self.history.get(&binding.row.source_id);
            let latest = history.and_then(|items| items.range(..=as_of).next_back());
            let original_available = self
                .archives
                .get(&binding.row.source_id)
                .and_then(|items| items.get(&binding.pinned_digest))
                .is_some_and(|fetched| *fetched <= as_of)
                || history.is_some_and(|items| {
                    items
                        .range(..=as_of)
                        .any(|(_, digest)| *digest == Some(binding.pinned_digest))
                });
            let latest_digest = latest.and_then(|(_, digest)| *digest);
            let latest_fetched = latest.map(|(fetched, _)| *fetched);
            let changed = latest_digest.is_some_and(|digest| digest != binding.pinned_digest);
            let overdue = latest_fetched.is_some_and(|fetched| {
                i128::from(as_of.as_micros()) - i128::from(fetched.as_micros())
                    >= i128::from(binding.row.cadence_days) * DAY_MICROS
            });
            let mut diagnostics = Vec::new();
            if !original_available {
                diagnostics.push(LawSourceDiagnostic::OriginalUnavailable);
            }
            if latest_digest.is_none() {
                diagnostics.push(LawSourceDiagnostic::Missing);
            } else if overdue {
                diagnostics.push(LawSourceDiagnostic::Overdue);
            }
            let check = LawSourceCheck {
                edition_id: edition.id.clone(),
                jurisdiction: edition.jurisdiction.clone(),
                topic: edition.topic.clone(),
                verification: edition.verification.label(),
                source_id: binding.row.source_id.clone(),
                source_url: binding.row.source_url.clone(),
                pinned_digest: binding.pinned_digest,
                latest_digest,
                latest_fetched,
                cadence_days: binding.row.cadence_days,
                original_available,
                changed,
                overdue,
                diagnostics,
            };
            sink.record(LawTraceEvent {
                event: "law_source_check",
                world: "unbound".into(),
                edition_id: check.edition_id.as_str().into(),
                jurisdiction: check.jurisdiction.as_str().into(),
                topic: check.topic.as_str().into(),
                verification: check.verification.into(),
                digest: check.latest_digest.unwrap_or(check.pinned_digest),
                outcome: format!(
                    "source={}; changed={}; original_available={}; overdue={}; observed={}",
                    check.source_id,
                    check.changed,
                    check.original_available,
                    check.overdue,
                    check.latest_digest.is_some(),
                ),
                refusal_code: None,
                exit_code: Some(if changed || !check.diagnostics.is_empty() {
                    4
                } else {
                    0
                }),
                fix: None,
            });
            checks.push(check);
        }
        Ok(LawSourceReport { as_of, checks })
    }

    /// Read archived bytes by source and content identity, including superseded
    /// editions and restored versions. A digest from another source cannot match.
    #[must_use]
    pub fn snapshot_bytes(&self, source_id: &str, digest: Digest32) -> Option<&[u8]> {
        let observed = self
            .history
            .get(source_id)
            .is_some_and(|items| items.values().any(|candidate| *candidate == Some(digest)));
        let archived = self
            .archives
            .get(source_id)
            .is_some_and(|items| items.contains_key(&digest));
        if observed || archived {
            self.objects.get(&digest).map(Vec::as_slice)
        } else {
            None
        }
    }

    #[must_use]
    pub fn editions(&self) -> &[Edition] {
        &self.editions
    }

    /// Archive accounting counts shared content only once.
    #[must_use]
    pub fn unique_content_bytes(&self) -> usize {
        self.objects.values().map(Vec::len).sum()
    }
}

fn valid_source_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn valid_source_url(value: &str) -> bool {
    if value.len() > 4096 || !value.is_ascii() || value.bytes().any(|b| b <= b' ' || b == 127) {
        return false;
    }
    let Some(rest) = value.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !host.is_empty()
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host.contains('.')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
        && !value.contains('#')
}

#[cfg(test)]
mod tests;
