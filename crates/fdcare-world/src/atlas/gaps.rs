//! Derived gaps census (`FMT-ATLAS-2` v1, BD-044; plan §13.4).
//!
//! A census binds the world, immutable core and catalog, snapshot vintage,
//! observation time and exact set of decision reads. Decoding checks the bounded
//! canonical representation; [`GapsCensus::open`] also regenerates every row
//! from the authenticated atlas. An edited count is never an observation.
//!
//! The wire format is handwritten little endian: `FDAG`, `u16` version, the S0
//! world encoding, core/catalog digests, S0 vintage encoding, `i64` microseconds,
//! decision-read digest, `u32` row count, then sorted rows. Each row is an optional
//! jurisdiction (tag plus `u32`-length UTF-8), `u32`-length attribute, nine `u64`
//! state counts, `u32` access count, sorted (S0 AccessState, `u64` count) pairs,
//! and `u64` decision-linked count. The header vintage applies to every row.
//! Version 1 is the first version and is frozen (`goldens/formats/FMT-ATLAS-2.golden.toml`,
//! `fuzz:fmt-atlas-2`); there are no older bytes, so version 0 is refused.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::ids::{
    Digest32, MAX_ID_STR_LEN, PolicyRef, SiteId, VintageRef, WorldInstance, WorldKind,
    WorldRef,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::rights::AccessState;
use fdcare_core::rights::assetbase::{
    MAX_ATTRIBUTES, MAX_CONTENT_BYTES, MAX_PARTS, MAX_SITES, MAX_SOURCES,
};
use fdcare_core::time::DcInstant;

use super::{Atlas, AtlasError, GapsCell, StateCounts, valid_jurisdiction};

/// Leading bytes of a frozen `FMT-ATLAS-2` census.
pub const FMT_ATLAS_2_MAGIC: &[u8; 4] = b"FDAG";
/// Frozen wire version of `FMT-ATLAS-2`.
pub const FMT_ATLAS_2_VERSION: u16 = 1;
/// A census covers every part of its vintage.
const MAX_ATLAS_SITES: usize = MAX_SITES * MAX_PARTS;
const MAX_ROWS: usize = MAX_ATLAS_SITES * MAX_ATTRIBUTES;
const MAX_CELLS: u64 = (MAX_ATLAS_SITES * MAX_ATTRIBUTES) as u64;
// Unknown jurisdiction, one-byte attribute, nine counts, no access entries, decision count.
const MIN_ROW_BYTES: usize = 1 + 4 + 1 + 9 * 8 + 4 + 8;
const MAX_ATTRIBUTE_BYTES: usize = 128;
const MAX_JURISDICTION_BYTES: usize = 64;

fn malformed() -> AtlasError {
    AtlasError::new(235, "gaps census is not a bounded canonical FMT-ATLAS-2 artifact")
}

fn mismatch() -> AtlasError {
    AtlasError::new(235, "gaps census differs from its pinned atlas or query inputs")
}

/// Jurisdiction filtering distinguishes absent evidence from an evidenced code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JurisdictionFilter {
    Known(String),
    Unknown,
}

/// Exact selectors. An access selector retains a complete matching row, including
/// its original denominator and every access count; it never relabels the row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GapsFilter {
    pub jurisdiction: Option<JurisdictionFilter>,
    pub attribute: Option<String>,
    pub access: Option<AccessState>,
}

impl GapsFilter {
    fn validate(&self) -> Result<(), AtlasError> {
        if self.attribute.as_deref().is_some_and(|value| !valid_attribute(value))
            || matches!(&self.jurisdiction,
                Some(JurisdictionFilter::Known(value)) if !valid_jurisdiction(value))
        {
            return Err(AtlasError::new(248, "invalid exact gaps census filter"));
        }
        Ok(())
    }

    fn matches(&self, row: &GapsCell) -> bool {
        let jurisdiction_matches = match &self.jurisdiction {
            None => true,
            Some(JurisdictionFilter::Unknown) => row.jurisdiction.is_none(),
            Some(JurisdictionFilter::Known(value)) => row.jurisdiction.as_ref() == Some(value),
        };
        jurisdiction_matches
            && self.attribute.as_ref().is_none_or(|attribute| attribute == &row.attribute)
            && self.access.as_ref().is_none_or(|access| row.by_access.contains_key(access))
    }
}

/// Exact counts with their unreduced denominator. This is a fraction of declared
/// atlas cells, never a probability that an unknown attribute has some value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountRatio {
    pub numerator: u64,
    pub denominator: u64,
}

/// Ignorance view of one census row. Access states are unranked catalog metadata;
/// there is no cost model, acquisition permission or "cheapest" inference here.
/// In particular, a `Forbidden` entry remains forbidden and is not an opportunity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IgnoranceCell {
    pub jurisdiction: Option<String>,
    pub attribute: String,
    pub vintage: VintageRef,
    pub unknown_fraction: CountRatio,
    pub non_known_fraction: CountRatio,
    pub by_access: BTreeMap<AccessState, u64>,
    pub decision_linked: u64,
}

/// Immutable derived census. Fields are private so that a producer cannot
/// substitute hand-edited rows after generation or structural validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GapsCensus {
    world: WorldRef,
    core_digest: Digest32,
    catalog_digest: Digest32,
    vintage: VintageRef,
    as_of: DcInstant,
    decision_reads_digest: Digest32,
    rows: Vec<GapsCell>,
}

impl Atlas {
    /// Regenerate the census from declared factual attributes. Decision links must
    /// resolve in this vintage, including links to currently known attributes.
    pub fn gaps_census(
        &self,
        vintage: &VintageRef,
        as_of: DcInstant,
        decision_reads: &BTreeSet<(SiteId, String)>,
    ) -> Result<GapsCensus, AtlasError> {
        if decision_reads.len() > MAX_ROWS {
            return Err(AtlasError::new(248, "atlas decision reads exceed the cell bound"));
        }
        let rows = self.gaps(vintage, as_of, decision_reads)?;
        let snapshot = self.snapshot(vintage)?;
        let census = GapsCensus {
            world: self.world.clone(),
            core_digest: snapshot.core.digest(),
            catalog_digest: snapshot.catalog.digest(),
            vintage: vintage.clone(),
            as_of,
            decision_reads_digest: decision_digest(decision_reads),
            rows,
        };
        census.validate()?;
        Ok(census)
    }
}

impl GapsCensus {
    #[must_use]
    pub fn world(&self) -> &WorldRef {
        &self.world
    }

    #[must_use]
    pub const fn core_digest(&self) -> Digest32 {
        self.core_digest
    }

    #[must_use]
    pub const fn catalog_digest(&self) -> Digest32 {
        self.catalog_digest
    }

    #[must_use]
    pub fn vintage(&self) -> &VintageRef {
        &self.vintage
    }

    #[must_use]
    pub const fn as_of(&self) -> DcInstant {
        self.as_of
    }

    #[must_use]
    pub const fn decision_reads_digest(&self) -> Digest32 {
        self.decision_reads_digest
    }

    #[must_use]
    pub fn rows(&self) -> &[GapsCell] {
        &self.rows
    }

    /// Return full rows selected by exact jurisdiction, attribute and access keys.
    pub fn filtered(&self, filter: &GapsFilter) -> Result<Vec<&GapsCell>, AtlasError> {
        filter.validate()?;
        Ok(self.rows.iter().filter(|row| filter.matches(row)).collect())
    }

    /// Preserve the observed cell denominator even when filtering on access.
    pub fn ignorance(&self, filter: &GapsFilter) -> Result<Vec<IgnoranceCell>, AtlasError> {
        self.filtered(filter).map(|rows| {
            rows.into_iter()
                .map(|row| {
                    let denominator = row.counts.total();
                    IgnoranceCell {
                        jurisdiction: row.jurisdiction.clone(),
                        attribute: row.attribute.clone(),
                        vintage: row.vintage.clone(),
                        unknown_fraction: CountRatio {
                            numerator: row.counts.unknown,
                            denominator,
                        },
                        non_known_fraction: CountRatio {
                            numerator: denominator - row.counts.known,
                            denominator,
                        },
                        by_access: row.by_access.clone(),
                        decision_linked: row.decision_linked,
                    }
                })
                .collect()
        })
    }

    /// Encode the complete, unfiltered artifact. Filters are views and cannot
    /// masquerade as a regenerated full census.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(FMT_ATLAS_2_MAGIC);
        out.extend_from_slice(&FMT_ATLAS_2_VERSION.to_le_bytes());
        self.world.encode_canonical(&mut out);
        out.extend_from_slice(self.core_digest.as_bytes());
        out.extend_from_slice(self.catalog_digest.as_bytes());
        self.vintage.encode_canonical(&mut out);
        out.extend_from_slice(&self.as_of.as_micros().to_le_bytes());
        out.extend_from_slice(self.decision_reads_digest.as_bytes());
        out.extend_from_slice(&(self.rows.len() as u32).to_le_bytes());
        for row in &self.rows {
            match &row.jurisdiction {
                None => out.push(0),
                Some(value) => {
                    out.push(1);
                    encode_text(value, &mut out);
                }
            }
            encode_text(&row.attribute, &mut out);
            for count in state_counts(&row.counts) {
                out.extend_from_slice(&count.to_le_bytes());
            }
            out.extend_from_slice(&(row.by_access.len() as u32).to_le_bytes());
            for (access, count) in &row.by_access {
                access.encode_canonical(&mut out);
                out.extend_from_slice(&count.to_le_bytes());
            }
            out.extend_from_slice(&row.decision_linked.to_le_bytes());
        }
        out
    }

    #[must_use]
    pub fn digest(&self) -> Digest32 {
        Digest32::blake3(&self.canonical_bytes())
    }

    /// Decode structure only. This does not attest to the truth of the counts:
    /// consumers of a persisted artifact must use [`Self::open`] to authenticate
    /// its digest and regenerate it from their independently selected atlas.
    pub fn decode(bytes: &[u8]) -> Result<Self, AtlasError> {
        if bytes.len() > MAX_CONTENT_BYTES {
            return Err(malformed());
        }
        let mut reader = Reader { rest: bytes };
        if reader.take(4)? != FMT_ATLAS_2_MAGIC || reader.u16()? != FMT_ATLAS_2_VERSION {
            return Err(malformed());
        }
        let kind = match reader.byte()? {
            0 => WorldKind::Sim,
            1 => WorldKind::Replay,
            2 => WorldKind::Shadow,
            // A census never admits the closed Real lane.
            _ => return Err(malformed()),
        };
        let instance = WorldInstance::mint(reader.text(MAX_ID_STR_LEN)?)
            .map_err(|_| malformed())?;
        let core_digest = reader.digest()?;
        let catalog_digest = reader.digest()?;
        let vintage = VintageRef::mint(reader.text(MAX_ID_STR_LEN)?)
            .map_err(|_| malformed())?;
        let as_of = DcInstant::from_micros(i64::from_le_bytes(reader.array()?));
        let decision_reads_digest = reader.digest()?;
        let row_count = reader.u32()? as usize;
        if row_count > MAX_ROWS || row_count > reader.rest.len() / MIN_ROW_BYTES {
            return Err(malformed());
        }
        // Do not reserve memory from an untrusted count before consuming bytes.
        let mut rows = Vec::new();
        for _ in 0..row_count {
            let jurisdiction = match reader.byte()? {
                0 => None,
                1 => Some(reader.text(MAX_JURISDICTION_BYTES)?.to_owned()),
                _ => return Err(malformed()),
            };
            let attribute = reader.text(MAX_ATTRIBUTE_BYTES)?.to_owned();
            let counts = StateCounts {
                known: reader.u64()?,
                estimated: reader.u64()?,
                unknown: reader.u64()?,
                conflicted: reader.u64()?,
                stale: reader.u64()?,
                not_observable: reader.u64()?,
                redacted: reader.u64()?,
                indeterminate: reader.u64()?,
                not_applicable: reader.u64()?,
            };
            let access_count = reader.u32()? as usize;
            if access_count > MAX_SOURCES || access_count > reader.rest.len() / 9 {
                return Err(malformed());
            }
            let mut by_access = BTreeMap::new();
            for _ in 0..access_count {
                let access = reader.access()?;
                if by_access.last_key_value().is_some_and(|(prior, _)| prior >= &access) {
                    return Err(malformed());
                }
                by_access.insert(access, reader.u64()?);
            }
            rows.push(GapsCell {
                jurisdiction,
                attribute,
                vintage: vintage.clone(),
                counts,
                by_access,
                decision_linked: reader.u64()?,
            });
        }
        if !reader.rest.is_empty() {
            return Err(malformed());
        }
        let census = Self {
            world: WorldRef::new(kind, instance),
            core_digest,
            catalog_digest,
            vintage,
            as_of,
            decision_reads_digest,
            rows,
        };
        census.validate()?;
        if census.canonical_bytes() != bytes {
            return Err(malformed());
        }
        Ok(census)
    }

    /// Authenticate a persisted census and rederive it from the caller's current
    /// world, vintage, as-of time and decision links. Even a re-hashed forgery
    /// refuses 235 when its values or any context pin differ.
    pub fn open(
        bytes: &[u8],
        expected_digest: Digest32,
        atlas: &Atlas,
        vintage: &VintageRef,
        as_of: DcInstant,
        decision_reads: &BTreeSet<(SiteId, String)>,
    ) -> Result<Self, AtlasError> {
        if bytes.len() > MAX_CONTENT_BYTES || Digest32::blake3(bytes) != expected_digest {
            return Err(mismatch());
        }
        let decoded = Self::decode(bytes)?;
        let regenerated = atlas.gaps_census(vintage, as_of, decision_reads)?;
        if decoded != regenerated {
            return Err(mismatch());
        }
        Ok(regenerated)
    }

    /// Validate conservation, ordering and the exact encoded size without first
    /// allocating an encoded buffer. State counts are checked before any sum.
    fn validate(&self) -> Result<(), AtlasError> {
        if self.world.kind() == WorldKind::Real
            || self.core_digest == Digest32::from_bytes([0; 32])
            || self.catalog_digest == Digest32::from_bytes([0; 32])
            || self.decision_reads_digest == Digest32::from_bytes([0; 32])
            || self.rows.len() > MAX_ROWS
        {
            return Err(malformed());
        }
        let mut encoded_len = 4 + 2 + 1 + 4 + self.world.instance().as_str().len()
            + 32 + 32 + 4 + self.vintage.as_str().len() + 8 + 32 + 4;
        let mut total_cells = 0_u64;
        let mut prior = None;
        for row in &self.rows {
            let key = (&row.jurisdiction, &row.attribute);
            if prior.is_some_and(|previous| previous >= key)
                || row.vintage != self.vintage
                || !valid_attribute(&row.attribute)
                || row.jurisdiction.as_deref().is_some_and(|value| !valid_jurisdiction(value))
                || row.by_access.len() > MAX_SOURCES
            {
                return Err(malformed());
            }
            prior = Some(key);
            let counts = state_counts(&row.counts);
            if counts.iter().any(|count| *count > MAX_ATLAS_SITES as u64) {
                return Err(malformed());
            }
            let total: u64 = counts.iter().sum();
            if total == 0 || total > MAX_ATLAS_SITES as u64 {
                return Err(malformed());
            }
            total_cells = total_cells.checked_add(total).ok_or_else(malformed)?;
            if total_cells > MAX_CELLS {
                return Err(malformed());
            }
            let non_known = total - row.counts.known;
            let mut access_total = 0_u64;
            for (access, count) in &row.by_access {
                if *count == 0 || *count > MAX_ATLAS_SITES as u64 {
                    return Err(malformed());
                }
                access_total = access_total.checked_add(*count).ok_or_else(malformed)?;
                add_len(&mut encoded_len, 1 + 8)?;
                if let AccessState::Forbidden { policy } = access {
                    add_len(&mut encoded_len, 8 + policy.as_str().len())?;
                }
            }
            if access_total != non_known || row.decision_linked > non_known {
                return Err(malformed());
            }
            add_len(&mut encoded_len, 1 + 4 + row.attribute.len() + 9 * 8 + 4 + 8)?;
            if let Some(jurisdiction) = &row.jurisdiction {
                add_len(&mut encoded_len, 4 + jurisdiction.len())?;
            }
        }
        Ok(())
    }
}

fn valid_attribute(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_ATTRIBUTE_BYTES
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte))
}

fn state_counts(counts: &StateCounts) -> [u64; 9] {
    [
        counts.known,
        counts.estimated,
        counts.unknown,
        counts.conflicted,
        counts.stale,
        counts.not_observable,
        counts.redacted,
        counts.indeterminate,
        counts.not_applicable,
    ]
}

fn add_len(total: &mut usize, bytes: usize) -> Result<(), AtlasError> {
    *total = total.checked_add(bytes).filter(|value| *value <= MAX_CONTENT_BYTES)
        .ok_or_else(malformed)?;
    Ok(())
}

fn encode_text(value: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(&(value.len() as u32).to_le_bytes());
    out.extend_from_slice(value.as_bytes());
}

fn decision_digest(reads: &BTreeSet<(SiteId, String)>) -> Digest32 {
    let mut hasher = Blake3::new();
    hasher.update(b"fdcare:atlas-decision-reads:v1\0");
    hasher.update(&(reads.len() as u64).to_le_bytes());
    for (site, attribute) in reads {
        hasher.update(&site.as_u64().to_le_bytes());
        hasher.update(&(attribute.len() as u32).to_le_bytes());
        hasher.update(attribute.as_bytes());
    }
    Digest32::from_bytes(*hasher.finalize().as_bytes())
}

struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], AtlasError> {
        let bytes = self.rest.get(..len).ok_or_else(malformed)?;
        self.rest = &self.rest[len..];
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], AtlasError> {
        self.take(N)?.try_into().map_err(|_| malformed())
    }

    fn byte(&mut self) -> Result<u8, AtlasError> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, AtlasError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    fn u32(&mut self) -> Result<u32, AtlasError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    fn u64(&mut self) -> Result<u64, AtlasError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    fn digest(&mut self) -> Result<Digest32, AtlasError> {
        Ok(Digest32::from_bytes(self.array()?))
    }

    fn text(&mut self, bound: usize) -> Result<&'a str, AtlasError> {
        let len = self.u32()? as usize;
        if len == 0 || len > bound {
            return Err(malformed());
        }
        std::str::from_utf8(self.take(len)?).map_err(|_| malformed())
    }

    fn access(&mut self) -> Result<AccessState, AtlasError> {
        Ok(match self.byte()? {
            0 => AccessState::BulkDownload,
            1 => AccessState::PublicIndividualDocument,
            2 => AccessState::PublicOnRequest,
            3 => AccessState::OperatorControlled,
            4 => AccessState::Licensed,
            5 => AccessState::RestrictedPartner,
            6 => AccessState::NotCollected,
            7 => AccessState::UnknownAvailability,
            8 => {
                let len = self.u64()?;
                if len == 0 || len > MAX_ID_STR_LEN as u64 {
                    return Err(malformed());
                }
                let policy = std::str::from_utf8(self.take(len as usize)?)
                    .map_err(|_| malformed())?;
                AccessState::Forbidden {
                    policy: PolicyRef::mint(policy).map_err(|_| malformed())?,
                }
            }
            _ => return Err(malformed()),
        })
    }
}

#[cfg(test)]
mod tests {
    use fdcare_claim::KnowledgeState;

    use super::*;

    #[test]
    fn codec_conserves_all_nine_states_and_keeps_forbidden_access_explicit() {
        let mut counts = StateCounts::default();
        for state in [
            KnowledgeState::Known,
            KnowledgeState::Estimated,
            KnowledgeState::Unknown,
            KnowledgeState::Conflicted,
            KnowledgeState::Stale,
            KnowledgeState::NotObservable,
            KnowledgeState::Redacted,
            KnowledgeState::Indeterminate,
            KnowledgeState::NotApplicable,
        ] {
            counts.add(state);
        }
        assert_eq!(state_counts(&counts), [1; 9]);
        let forbidden = AccessState::Forbidden {
            policy: PolicyRef::mint("synthetic-prohibited-source").unwrap(),
        };
        let vintage = VintageRef::mint("synthetic-codec-v1").unwrap();
        let census = GapsCensus {
            world: WorldRef::new(WorldKind::Sim, WorldInstance::mint("synthetic-codec").unwrap()),
            core_digest: Digest32::blake3(b"synthetic-core"),
            catalog_digest: Digest32::blake3(b"synthetic-catalog"),
            vintage: vintage.clone(),
            as_of: DcInstant::EPOCH,
            decision_reads_digest: decision_digest(&BTreeSet::new()),
            rows: vec![GapsCell {
                jurisdiction: None,
                attribute: "capacity".into(),
                vintage,
                counts,
                by_access: BTreeMap::from([
                    (AccessState::UnknownAvailability, 7),
                    (forbidden.clone(), 1),
                ]),
                decision_linked: 0,
            }],
        };
        census.validate().unwrap();
        let bytes = census.canonical_bytes();
        assert_eq!(GapsCensus::decode(&bytes).unwrap(), census);
        let view = census.ignorance(&GapsFilter {
            access: Some(forbidden.clone()),
            ..GapsFilter::default()
        }).unwrap();
        assert_eq!(view[0].unknown_fraction, CountRatio { numerator: 1, denominator: 9 });
        assert_eq!(view[0].non_known_fraction, CountRatio { numerator: 8, denominator: 9 });
        assert_eq!(view[0].by_access.get(&forbidden), Some(&1));
        // Decode never upgrades this structural fixture to authenticated atlas evidence.
        let mut bad = census.clone();
        bad.rows[0].counts.known = u64::MAX;
        assert_eq!(GapsCensus::decode(&bad.canonical_bytes()).unwrap_err().code(), 235);
        bad = census.clone();
        bad.rows[0].by_access.insert(AccessState::BulkDownload, 0);
        assert_eq!(GapsCensus::decode(&bad.canonical_bytes()).unwrap_err().code(), 235);
    }
}
