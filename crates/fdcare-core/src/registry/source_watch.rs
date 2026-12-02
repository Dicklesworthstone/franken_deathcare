//! Bounded source-to-topic bindings shared by ingest and law diagnostics.
//!
//! These rows select public source bytes and a monitoring cadence. They do not
//! verify an edition, confirm terms, or authorize a legal act (BD-047).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::{TomlValue, parse_toml};
use crate::ids::Digest32;

pub const MAX_SOURCE_WATCH_BYTES: usize = 256 * 1024;
pub const MAX_SOURCE_WATCH_ROWS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceWatchRow {
    pub source_id: String,
    pub source_url: String,
    pub topic: String,
    pub cadence_days: u32,
}

impl SourceWatchRow {
    /// Bind an observation to its source identity and exact endpoint. Topic and
    /// cadence changes do not rewrite the identity of previously captured bytes.
    #[must_use]
    pub fn source_identity(&self) -> Digest32 {
        source_identity(&self.source_id, &self.source_url)
    }
}

/// Digest an already validated source ID and exact endpoint with the same identity
/// used by `SourceWatchRow`. This is provenance binding, not source admission.
#[must_use]
pub fn source_identity(source_id: &str, source_url: &str) -> Digest32 {
    let mut bytes = b"fdcare:law-source:v1\0".to_vec();
    for value in [source_id, source_url] {
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
        bytes.extend_from_slice(value.as_bytes());
    }
    Digest32::blake3(&bytes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceWatchError;

impl fmt::Display for SourceWatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("law source rows require unique source/topic bindings, public HTTPS URLs, and positive cadences")
    }
}

impl std::error::Error for SourceWatchError {}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes().any(|b| b.is_ascii_alphanumeric())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn public_url(s: &str) -> bool {
    if s.len() > 2048 || !s.is_ascii() || s.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return false;
    }
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty()
        && !authority.starts_with('.')
        && !authority.ends_with('.')
        && authority.contains('.')
        && !s.contains('#')
        && authority
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
}

/// Parse a narrow snapshotter configuration: format = "fdcare.law_sources/1" and [[source]]
/// rows. Reject unknown fields and conflicting source identities before either
/// producer or consumer can use the bindings.
pub fn parse_source_watch_rows(raw: &str) -> Result<Vec<SourceWatchRow>, SourceWatchError> {
    if raw.len() > MAX_SOURCE_WATCH_BYTES {
        return Err(SourceWatchError);
    }
    let doc = parse_toml(raw).map_err(|_| SourceWatchError)?;
    if doc.root.len() != 2
        || doc.root.get("format").and_then(TomlValue::as_str) != Some("fdcare.law_sources/1")
    {
        return Err(SourceWatchError);
    }
    let entries = doc
        .root
        .get("source")
        .and_then(TomlValue::as_array)
        .ok_or(SourceWatchError)?;
    if entries.is_empty() || entries.len() > MAX_SOURCE_WATCH_ROWS {
        return Err(SourceWatchError);
    }
    let mut rows = Vec::with_capacity(entries.len());
    let mut identities = BTreeMap::new();
    let mut urls = BTreeMap::new();
    let mut keys = BTreeSet::new();
    for entry in entries {
        let table = entry.as_table().ok_or(SourceWatchError)?;
        if table.len() != 4 {
            return Err(SourceWatchError);
        }
        let string = |key| {
            table
                .get(key)
                .and_then(TomlValue::as_str)
                .ok_or(SourceWatchError)
        };
        let source_id = string("source_id")?;
        let source_url = string("source_url")?;
        let topic = string("topic")?;
        let cadence_days = table
            .get("cadence_days")
            .and_then(TomlValue::as_i128)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|&n| n > 0)
            .ok_or(SourceWatchError)?;
        if !identifier(source_id)
            || !identifier(topic)
            || !topic
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
            || !public_url(source_url)
            || !keys.insert((source_id, topic))
            || identities
                .insert(source_id, source_url)
                .is_some_and(|prior| prior != source_url)
            || urls
                .insert(source_url, source_id)
                .is_some_and(|prior| prior != source_id)
        {
            return Err(SourceWatchError);
        }
        rows.push(SourceWatchRow {
            source_id: source_id.into(),
            source_url: source_url.into(),
            topic: topic.into(),
            cadence_days,
        });
    }
    rows.sort_by(|a, b| (&a.source_id, &a.topic).cmp(&(&b.source_id, &b.topic)));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: &str = "format = \"fdcare.law_sources/1\"\n[[source]]\nsource_id = \"source-1\"\nsource_url = \"https://example.gov/statute\"\ntopic = \"waiting\"\ncadence_days = 7\n";

    #[test]
    fn shared_source_topics_keep_one_identity_and_distinct_cadence() {
        let raw = format!(
            "{ROW}[[source]]{}",
            ROW.split_once("[[source]]")
                .unwrap()
                .1
                .replace("waiting", "holding")
                .replace("= 7", "= 30")
        );
        let rows = parse_source_watch_rows(&raw).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].cadence_days, 30);
        assert_eq!(rows[1].cadence_days, 7);
        assert_eq!(rows[0].source_identity(), rows[1].source_identity());
        assert_eq!(
            source_identity(&rows[0].source_id, &rows[0].source_url),
            rows[0].source_identity(),
        );
        let mut changed = rows[0].clone();
        changed.source_url.push_str("/other");
        assert_ne!(changed.source_identity(), rows[0].source_identity());
    }

    #[test]
    fn bad_or_ambiguous_source_watch_rows_fail_closed() {
        for raw in [
            ROW.replace("= 7", "= 0"),
            ROW.replace("= 7", "= -1"),
            ROW.replace("https://", "http://"),
            ROW.replace("example.gov", "user@example.gov"),
            ROW.replace("source-1", "../source"),
            ROW.replace("source-1", "."),
            ROW.replace("source-1", ".."),
            ROW.replace("waiting", "Waiting"),
            ROW.replace("waiting", "waiting.period"),
            format!("{ROW}unknown = true\n"),
            format!("{ROW}[[source]]{}", ROW.split_once("[[source]]").unwrap().1),
            format!(
                "{ROW}[[source]]{}",
                ROW.split_once("[[source]]")
                    .unwrap()
                    .1
                    .replace("waiting", "holding")
                    .replace("/statute", "/other")
            ),
            format!(
                "{ROW}[[source]]{}",
                ROW.split_once("[[source]]")
                    .unwrap()
                    .1
                    .replace("source-1", "source-2")
            ),
            " ".repeat(MAX_SOURCE_WATCH_BYTES + 1),
        ] {
            assert_eq!(parse_source_watch_rows(&raw), Err(SourceWatchError));
        }
    }
}
