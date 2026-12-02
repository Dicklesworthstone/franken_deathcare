//! Registry-backed current diagnostics over the shared law-source kernel.
//!
//! The caller supplies immutable, hash-verified captures. This kernel binds every
//! edition citation to an admitted snapshotter row, compares the newest capture
//! with the edition's original text, and applies that row's declared cadence.
//! It has no clock, I/O, edition-review, packet-invalidation or authority effect.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::{Milestone, TomlValue, load_sources, parse_toml};
use fdcare_core::time::DcInstant;

use super::{LawSourceError, LawSourceRow, LawSourceSnapshot, LawSourceWatch};
use crate::edition::{Edition, NullLawTraceSink, SourceCitation};

const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_SOURCE_BYTES: usize = super::MAX_LAW_SOURCE_BYTES;
#[cfg(test)]
const DAY_MICROS: i64 = 86_400_000_000;

/// Static diagnostics never echo source bytes or arbitrary registry text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceWatchError {
    code: u16,
    detail: &'static str,
}

impl SourceWatchError {
    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn detail(self) -> &'static str {
        self.detail
    }
}

impl fmt::Display for SourceWatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for SourceWatchError {}

fn error(code: u16, detail: &'static str) -> SourceWatchError {
    SourceWatchError { code, detail }
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 256
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        && value != "."
        && value != ".."
}

/// Optional statute-watch metadata on an ordinary `sources.toml` source row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchedSource {
    pub source_id: String,
    pub source_url: String,
    pub cadence_days: u32,
    pub watched_by: BTreeSet<String>,
}

/// The subset of admitted source rows that explicitly name watched editions.
#[derive(Clone, Debug)]
pub struct SourceWatchCatalog {
    rows: BTreeMap<String, WatchedSource>,
    by_url: BTreeMap<String, String>,
}

impl SourceWatchCatalog {
    /// Construct an unambiguous URL-to-source index. No duplicate rows, implicit
    /// cadence or URL fallback can silently attach a citation to another source.
    pub fn new(rows: Vec<WatchedSource>) -> Result<Self, SourceWatchError> {
        let mut catalog = Self {
            rows: BTreeMap::new(),
            by_url: BTreeMap::new(),
        };
        for row in rows {
            let authority = row
                .source_url
                .strip_prefix("https://")
                .and_then(|url| url.split('/').next());
            if !identifier(&row.source_id)
                || !super::valid_source_id(&row.source_id)
                || !super::valid_source_url(&row.source_url)
                || row.source_url.len() > 2048
                || row
                    .source_url
                    .bytes()
                    .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
                || authority.is_none_or(|host| host.is_empty() || host.contains('@'))
                || !(1..=3650).contains(&row.cadence_days)
                || row.watched_by.is_empty()
                || row.watched_by.iter().any(|id| !identifier(id))
            {
                return Err(error(251, "invalid statute-watch row, URL or cadence"));
            }
            if catalog.rows.contains_key(&row.source_id)
                || catalog.by_url.contains_key(&row.source_url)
            {
                return Err(error(251, "duplicate statute-watch source identity or URL"));
            }
            catalog
                .by_url
                .insert(row.source_url.clone(), row.source_id.clone());
            catalog.rows.insert(row.source_id.clone(), row);
        }
        Ok(catalog)
    }

    /// Read `source_url`, `cadence_days`, and `watched_by` from the existing source
    /// registry. Inactive or later-milestone rows cannot become M0 watch sources.
    pub fn from_sources_toml(raw: &str) -> Result<Self, SourceWatchError> {
        if raw.len() > MAX_REGISTRY_BYTES {
            return Err(error(
                251,
                "source registry exceeds the diagnostic byte limit",
            ));
        }
        let doc = parse_toml(raw).map_err(|_| error(251, "invalid sources registry"))?;
        let admitted = load_sources(&doc, Milestone::M0)
            .map_err(|_| error(251, "invalid source registry rows"))?;
        let mut active = BTreeMap::new();
        for source in admitted {
            if active.insert(source.id.clone(), source).is_some() {
                return Err(error(251, "duplicate source registry identity"));
            }
        }
        let tables = doc
            .get("source")
            .and_then(TomlValue::as_array)
            .ok_or_else(|| error(250, "source registry has no rows"))?;
        let mut rows = Vec::new();
        for table in tables {
            let row = table
                .as_table()
                .ok_or_else(|| error(251, "invalid source registry row"))?;
            let id = row
                .get("id")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| error(251, "source row has no identity"))?;
            let Some(source) = active.get(id) else {
                continue;
            };
            // An inert row may reuse an identity without being the compiled row.
            // Its optional metadata must never borrow that active row's admission.
            if row.get("status").and_then(TomlValue::as_str) != Some(source.status.as_str())
                || row.get("milestone").and_then(TomlValue::as_str)
                    != Some(source.milestone.as_str())
            {
                continue;
            }
            let has_watch = ["source_url", "cadence_days", "watched_by"]
                .iter()
                .any(|key| row.contains_key(*key));
            if !has_watch {
                continue;
            }
            if source.disposition != "Admitted" || source.tier == "T3" {
                return Err(error(257, "excluded source cannot watch a law edition"));
            }
            let source_url = row
                .get("source_url")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| error(251, "watched source has no URL"))?;
            let cadence = row
                .get("cadence_days")
                .and_then(TomlValue::as_i128)
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| error(251, "watched source has no valid cadence"))?;
            let watched = row
                .get("watched_by")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| error(251, "watched source has no edition bindings"))?;
            let mut watched_by = BTreeSet::new();
            for value in watched {
                let id = value
                    .as_str()
                    .ok_or_else(|| error(251, "invalid watched edition identity"))?;
                if !watched_by.insert(id.to_owned()) {
                    return Err(error(251, "duplicate watched edition identity"));
                }
            }
            rows.push(WatchedSource {
                source_id: id.to_owned(),
                source_url: source_url.to_owned(),
                cadence_days: cadence,
                watched_by,
            });
        }
        Self::new(rows)
    }

    pub fn rows(&self) -> impl Iterator<Item = &WatchedSource> {
        self.rows.values()
    }

    /// Construction fails when any citation has no admitted, explicitly watching
    /// source row. Uncited requirements remain the edition's coverage gaps.
    pub fn bind<'a>(
        &'a self,
        edition: &'a Edition,
    ) -> Result<WatchedEdition<'a>, SourceWatchError> {
        let mut bindings: BTreeMap<&str, (&WatchedSource, &SourceCitation)> = BTreeMap::new();
        for citation in edition.sources.iter() {
            if !citation.is_valid_cited_source() {
                return Err(error(250, "edition contains an uncited source"));
            }
            let row = self
                .by_url
                .get(&citation.source_url)
                .and_then(|id| self.rows.get(id))
                .ok_or_else(|| error(250, "edition citation has no snapshotter source row"))?;
            if !row.watched_by.contains(edition.id.as_str()) {
                return Err(error(250, "snapshotter row does not watch this edition"));
            }
            if let Some((_, previous)) = bindings.get(row.source_id.as_str())
                && previous.source_hash != citation.source_hash
            {
                return Err(error(
                    251,
                    "one edition cites conflicting versions of the same source",
                ));
            }
            bindings.insert(&row.source_id, (row, citation));
        }
        Ok(WatchedEdition {
            edition,
            bindings: bindings.into_values().collect(),
        })
    }
}

/// SHA-256 and BLAKE3 authenticated input for current CLI diagnostics. The
/// shared kernel retains capture bytes for replay and distinguishes archives
/// from successful observations and explicit failed pulls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    capture: LawSourceSnapshot,
}

fn kernel_error(error: LawSourceError) -> SourceWatchError {
    // The current CLI's input-corruption contract uses 251. The shared historic
    // kernel retains its more specific digest-conflict refusal 235.
    SourceWatchError {
        code: if error.code == 235 { 251 } else { error.code },
        detail: error.detail,
    }
}

impl SourceSnapshot {
    pub fn verify(
        source_id: &str,
        fetched: DcInstant,
        content_digest: Digest32,
        content_sha256: Sha256,
        bytes: &[u8],
    ) -> Result<Self, SourceWatchError> {
        if !identifier(source_id)
            || fetched.as_micros() < 0
            || bytes.is_empty()
            || bytes.len() > MAX_SOURCE_BYTES
            || Digest32::blake3(bytes) != content_digest
            || Sha256::digest(bytes) != content_sha256
        {
            return Err(error(
                251,
                "source capture bytes or identity do not match their manifest",
            ));
        }
        Ok(Self {
            capture: LawSourceSnapshot::new(
                source_id.to_owned(),
                fetched,
                content_digest,
                bytes.to_vec(),
            )
            .map_err(kernel_error)?,
        })
    }

    /// Original archive evidence is replayable without becoming a new capture
    /// or resetting the source's polling cadence.
    pub fn verify_archived(
        source_id: &str,
        fetched: DcInstant,
        content_digest: Digest32,
        content_sha256: Sha256,
        bytes: &[u8],
    ) -> Result<Self, SourceWatchError> {
        let mut snapshot = Self::verify(source_id, fetched, content_digest, content_sha256, bytes)?;
        snapshot.capture.archive_only = true;
        Ok(snapshot)
    }

    pub fn missing(source_id: &str, fetched: DcInstant) -> Result<Self, SourceWatchError> {
        if !identifier(source_id) || fetched.as_micros() < 0 {
            return Err(error(251, "invalid unavailable-source observation"));
        }
        Ok(Self {
            capture: LawSourceSnapshot::missing(source_id.to_owned(), fetched)
                .map_err(kernel_error)?,
        })
    }

    #[must_use]
    pub fn source_id(&self) -> &str {
        self.capture.source_id()
    }

    #[must_use]
    pub const fn fetched(&self) -> DcInstant {
        self.capture.fetched()
    }

    #[must_use]
    pub const fn content_digest(&self) -> Option<Digest32> {
        if self.capture.is_missing() {
            None
        } else {
            Some(self.capture.digest())
        }
    }
}

/// One diagnostic per distinct source cited by an edition. Missing captures are
/// explicit; an empty or interrupted store cannot produce a healthy verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceDiagnostic {
    pub edition_id: String,
    pub source_id: String,
    pub pinned_digest: Digest32,
    pub current_digest: Option<Digest32>,
    pub fetched: Option<DcInstant>,
    pub cadence_days: u32,
    pub overdue: bool,
    pub original_replayable: bool,
}

impl SourceDiagnostic {
    #[must_use]
    pub fn changed(&self) -> bool {
        self.current_digest
            .is_some_and(|digest| digest != self.pinned_digest)
    }

    #[must_use]
    pub fn degraded(&self) -> bool {
        self.changed() || self.current_digest.is_none() || self.overdue || !self.original_replayable
    }
}

/// Validated binding of an edition to its source rows; diagnostic reads never
/// mutate the edition's verification, status, original citation or source bytes.
pub struct WatchedEdition<'a> {
    edition: &'a Edition,
    bindings: Vec<(&'a WatchedSource, &'a SourceCitation)>,
}

impl WatchedEdition<'_> {
    /// A current diagnostic treats future observations as corrupt input. The
    /// shared `LawSourceWatch::report` remains available for historical queries,
    /// where later observations are intentionally excluded from the report.
    pub fn diagnose(
        &self,
        snapshots: &[SourceSnapshot],
        as_of: DcInstant,
    ) -> Result<Vec<SourceDiagnostic>, SourceWatchError> {
        if as_of.as_micros() < 0 {
            return Err(error(251, "invalid source diagnostic clock"));
        }
        let sources: BTreeSet<_> = self
            .bindings
            .iter()
            .map(|(row, _)| row.source_id.as_str())
            .collect();
        let mut captures = Vec::new();
        for snapshot in snapshots
            .iter()
            .filter(|snapshot| sources.contains(snapshot.source_id()))
        {
            if snapshot.fetched() > as_of {
                return Err(error(
                    251,
                    "source capture is later than the diagnostic clock",
                ));
            }
            captures.push(snapshot.capture.clone());
        }
        let rows = self
            .bindings
            .iter()
            .map(|(row, _)| LawSourceRow {
                source_id: row.source_id.clone(),
                source_url: row.source_url.clone(),
                topic: self.edition.topic.clone(),
                cadence_days: row.cadence_days,
            })
            .collect();
        let watch = LawSourceWatch::new(vec![self.edition.clone()], rows, captures)
            .map_err(kernel_error)?;
        let report = watch
            .report(as_of, &mut NullLawTraceSink)
            .map_err(kernel_error)?;
        Ok(report
            .checks
            .into_iter()
            .map(|check| SourceDiagnostic {
                edition_id: check.edition_id.as_str().to_owned(),
                source_id: check.source_id,
                pinned_digest: check.pinned_digest,
                current_digest: check.latest_digest,
                fetched: check.latest_fetched,
                cadence_days: check.cadence_days,
                overdue: check.overdue,
                original_replayable: check.original_available,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EditionStatus, build_tx_synthetic_waiting_edition};

    fn fixture() -> (Edition, SourceWatchCatalog) {
        let mut edition = build_tx_synthetic_waiting_edition().unwrap();
        let mut citations = edition.sources.as_slice().to_vec();
        citations[0].source_hash = Digest32::blake3(b"original law text");
        edition.sources = crate::NonEmpty::new(citations).unwrap();
        let catalog = SourceWatchCatalog::new(vec![WatchedSource {
            source_id: "tx-statute-hs-716".into(),
            source_url: citations_url(&edition),
            cadence_days: 7,
            watched_by: BTreeSet::from([edition.id.as_str().to_owned()]),
        }])
        .unwrap();
        (edition, catalog)
    }

    fn citations_url(edition: &Edition) -> String {
        edition.sources.as_slice()[0].source_url.clone()
    }

    fn snapshot(day: i64, bytes: &[u8]) -> SourceSnapshot {
        SourceSnapshot::verify(
            "tx-statute-hs-716",
            DcInstant::from_micros(day * DAY_MICROS),
            Digest32::blake3(bytes),
            Sha256::digest(bytes),
            bytes,
        )
        .unwrap()
    }

    #[test]
    fn edition_source_resolves_to_snapshot_row() {
        let (edition, catalog) = fixture();
        assert!(catalog.bind(&edition).is_ok());
        assert_eq!(
            SourceWatchCatalog::new(vec![])
                .unwrap()
                .bind(&edition)
                .err()
                .unwrap()
                .code(),
            250
        );
        let mut row = catalog.rows().next().unwrap().clone();
        row.watched_by = BTreeSet::from(["OTHER-EDITION".into()]);
        assert_eq!(
            SourceWatchCatalog::new(vec![row])
                .unwrap()
                .bind(&edition)
                .err()
                .unwrap()
                .code(),
            250
        );
    }

    #[test]
    fn changed_digest_listed_unchanged_digest_not_listed_restored_digest_clears_listing() {
        let (edition, catalog) = fixture();
        let bound = catalog.bind(&edition).unwrap();
        let mut snapshots = vec![snapshot(1, b"original law text")];
        let now = DcInstant::from_micros(4 * DAY_MICROS);
        assert!(!bound.diagnose(&snapshots, now).unwrap()[0].changed());
        snapshots.push(snapshot(2, b"amended law text"));
        let changed = bound.diagnose(&snapshots, now).unwrap();
        assert!(changed[0].changed());
        assert!(changed[0].original_replayable);
        snapshots.push(snapshot(3, b"original law text"));
        assert!(!bound.diagnose(&snapshots, now).unwrap()[0].changed());
        snapshots.reverse();
        assert!(!bound.diagnose(&snapshots, now).unwrap()[0].changed());
    }

    #[test]
    fn explicit_missing_pull_supersedes_success_and_retains_original_replay_bytes() {
        let (edition, catalog) = fixture();
        let bound = catalog.bind(&edition).unwrap();
        let mut snapshots = vec![snapshot(1, b"original law text")];
        snapshots.push(
            SourceSnapshot::missing("tx-statute-hs-716", DcInstant::from_micros(2 * DAY_MICROS))
                .unwrap(),
        );
        let missing = bound
            .diagnose(&snapshots, DcInstant::from_micros(3 * DAY_MICROS))
            .unwrap();
        assert!(missing[0].current_digest.is_none());
        assert_eq!(
            missing[0].fetched,
            Some(DcInstant::from_micros(2 * DAY_MICROS))
        );
        assert!(missing[0].original_replayable);
        assert!(missing[0].degraded());
        snapshots.push(snapshot(3, b"original law text"));
        assert!(
            !bound
                .diagnose(&snapshots, DcInstant::from_micros(4 * DAY_MICROS))
                .unwrap()[0]
                .degraded()
        );
    }

    #[test]
    fn archive_evidence_never_becomes_a_current_observation() {
        let (edition, catalog) = fixture();
        let bytes = b"original law text";
        let archive = SourceSnapshot::verify_archived(
            "tx-statute-hs-716",
            DcInstant::from_micros(DAY_MICROS),
            Digest32::blake3(bytes),
            Sha256::digest(bytes),
            bytes,
        )
        .unwrap();
        let report = catalog
            .bind(&edition)
            .unwrap()
            .diagnose(&[archive], DcInstant::from_micros(2 * DAY_MICROS))
            .unwrap();
        assert!(report[0].original_replayable);
        assert!(report[0].current_digest.is_none());
        assert!(report[0].fetched.is_none());
        assert!(!report[0].changed());
        assert!(report[0].degraded());
    }

    #[test]
    fn superseded_edition_old_digest_still_replayable_and_m0_has_no_auto_review() {
        let (mut edition, catalog) = fixture();
        edition.status = EditionStatus::Superseded {
            by: fdcare_core::ids::EditionId::mint("SUCCESSOR").unwrap(),
        };
        let before = edition.clone();
        let snapshots = vec![
            snapshot(1, b"original law text"),
            snapshot(2, b"amended law text"),
        ];
        let report = catalog
            .bind(&edition)
            .unwrap()
            .diagnose(&snapshots, DcInstant::from_micros(3 * DAY_MICROS))
            .unwrap();
        assert!(report.is_empty());
        assert_eq!(snapshots[0].capture.content(), b"original law text");
        assert_eq!(edition, before);
    }

    #[test]
    fn cadence_is_per_source_and_missing_or_expired_capture_is_degraded() {
        let (edition, catalog) = fixture();
        let bound = catalog.bind(&edition).unwrap();
        let snapshots = [snapshot(1, b"original law text")];
        assert!(
            !bound
                .diagnose(&snapshots, DcInstant::from_micros(8 * DAY_MICROS - 1))
                .unwrap()[0]
                .overdue
        );
        assert!(
            bound
                .diagnose(&snapshots, DcInstant::from_micros(8 * DAY_MICROS))
                .unwrap()[0]
                .overdue
        );
        assert!(
            bound
                .diagnose(&[], DcInstant::from_micros(2 * DAY_MICROS))
                .unwrap()[0]
                .degraded()
        );
        assert_eq!(
            bound
                .diagnose(&snapshots, DcInstant::from_micros(0))
                .unwrap_err()
                .code(),
            251
        );
        // A future observation must not make an earlier unchanged capture look
        // healthy by disappearing from the current diagnostic.
        assert_eq!(
            bound
                .diagnose(
                    &[
                        snapshot(1, b"original law text"),
                        snapshot(3, b"amended law text")
                    ],
                    DcInstant::from_micros(2 * DAY_MICROS)
                )
                .unwrap_err()
                .code(),
            251
        );
    }

    #[test]
    fn changed_bytes_false_sha_and_conflicting_captures_are_rejected() {
        let (edition, catalog) = fixture();
        assert_eq!(
            SourceSnapshot::verify(
                "tx-statute-hs-716",
                DcInstant::from_micros(0),
                Digest32::blake3(b"original"),
                Sha256::digest(b"changed"),
                b"changed"
            )
            .unwrap_err()
            .code(),
            251
        );
        assert_eq!(
            SourceSnapshot::verify(
                "tx-statute-hs-716",
                DcInstant::from_micros(0),
                Digest32::blake3(b"original"),
                Sha256::digest(b"changed"),
                b"original"
            )
            .unwrap_err()
            .code(),
            251
        );
        assert_eq!(
            catalog
                .bind(&edition)
                .unwrap()
                .diagnose(
                    &[snapshot(1, b"original law text"), snapshot(1, b"other")],
                    DcInstant::from_micros(2 * DAY_MICROS)
                )
                .unwrap_err()
                .code(),
            251
        );
    }

    #[test]
    fn watch_rows_require_explicit_cadence_and_admission() {
        let row = "[[source]]\nid=\"tx-test\"\nname=\"Test statute\"\npublisher=\"Synthetic\"\ntier=\"T0\"\ndisposition=\"Admitted\"\naccess=\"operator-controlled\"\nverification=\"U\"\nstatus=\"active\"\nmilestone=\"M0\"\nsource_url=\"https://example.invalid/statute\"\ncadence_days=3\nwatched_by=[\"EDITION-TEST\"]\n";
        let catalog = SourceWatchCatalog::from_sources_toml(row).unwrap();
        assert_eq!(catalog.rows().next().unwrap().cadence_days, 3);
        assert_eq!(
            SourceWatchCatalog::from_sources_toml(&row.replace("cadence_days=3\n", ""))
                .unwrap_err()
                .code(),
            251
        );
        assert_eq!(
            SourceWatchCatalog::from_sources_toml(&row.replace("Admitted", "Excluded"))
                .unwrap_err()
                .code(),
            257
        );
        assert_eq!(
            SourceWatchCatalog::from_sources_toml(&format!("{row}{row}"))
                .unwrap_err()
                .code(),
            251
        );
        for inert in [
            row.replace("status=\"active\"", "status=\"proposed\""),
            row.replace("milestone=\"M0\"", "milestone=\"M1\""),
        ] {
            let plain = row.split("source_url=").next().unwrap();
            let catalog =
                SourceWatchCatalog::from_sources_toml(&format!("{plain}{inert}")).unwrap();
            assert_eq!(catalog.rows().count(), 0);
        }
    }
}
