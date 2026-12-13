//! Shared, dependency-free FMT-VINTAGE-1 capture codec.
//!
//! The ingest closure and main read the same bytes, rights lattice, access states,
//! capture provenance and digests. Historical capture encodings remain replayable.

use crate::ids::{Digest32, Sha256};
use crate::rights::{
    AccessState, AcquisitionId, FreshnessState, InputRole, LicenceLane, LineageNode, OdblClass,
    SourceEditionId, SourceRights,
};
use crate::time::{CivilDate, DcInstant};
use std::fmt;

#[doc(hidden)]
pub mod wire;
use wire::*;

/// Canonical format id for `SourceManifest` JSONL rows (§32.4, App. K.2).
pub const FMT_VINTAGE_1_ID: &str = "FMT-VINTAGE-1";
/// Current schema tag for `FMT-VINTAGE-1` version 2.
pub const FMT_VINTAGE_1_SCHEMA: &str = "fdcare.vintage/2";
/// Previous capture schema retained byte-for-byte for archived proofs.
pub const FMT_VINTAGE_PREVIOUS_SCHEMA: &str = "fdcare.vintage/1";
/// Older bootstrap schema retained by the explicit compatibility reader.
pub const FMT_VINTAGE_0_SCHEMA: &str = "fdcare.vintage/0";

/// Canonical schema signature hashed into `registries/formats.toml` for `FMT-VINTAGE-1`.
pub const FMT_VINTAGE_1_SCHEMA_SIGNATURE: &str = "FMT-VINTAGE-1|v2|text-jsonl-strict|schema=fdcare.vintage/2|identity=jsonl-with-lf|fields=access,acquisition,capture_status,cas_blake3,content_sha256,data_vintage,domain,edition,fetched_us,format,freshness,lane,pii_stripped_attestation,pop_vintage,pull_date_utc,resolver,rights,schema,source_id,tape_lane,terms_sha256,version";

/// Structured snapshotter refusal with exact catalogue code, exit family, and fix hint.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SnapshotRefusal {
    pub code: &'static str,
    pub code_num: u16,
    pub name: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub source_id: Option<String>,
    pub detail: String,
}

impl SnapshotRefusal {
    #[must_use]
    pub fn source_missing(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-250",
            code_num: 250,
            name: "SourceUnregisteredOrMissing",
            exit_code: 3,
            fix: "`fdcare data snapshot --source <id>`",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn manifest_corrupt(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-251",
            code_num: 251,
            name: "VintageManifestCorrupt",
            exit_code: 8,
            fix: "`fdcare data reconcile --source <id>`",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn pop_vintage_missing(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-252",
            code_num: 252,
            name: "PopVintageMissing",
            exit_code: 3,
            fix: "`fdcare data status` names the pop vintage",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn registered_after_availability(
        source_id: Option<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            code: "FDCARE-REF-221",
            code_num: 221,
            name: "RegisteredAfterAvailability",
            exit_code: 3,
            fix: "register before the next release (shown)",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn pooled_domains_or_lanes(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-226",
            code_num: 226,
            name: "PooledAuthorsOrLanes",
            exit_code: 3,
            fix: "`fdcare forecast score <id> --author A` / \"or `--lane L`; never pooled\"",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn source_stale(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-234",
            code_num: 234,
            name: "SourceStale",
            exit_code: 6,
            fix: "only gate-eligible scoring or resolution refuses; `fdcare tape status --source <id>`",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn excluded_t3(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-257",
            code_num: 257,
            name: "ExcludedT3SourceBlocked",
            exit_code: 7,
            fix: "Drop T3 source; inspect `fdcare data gaps`",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn pii_at_ingest(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-258",
            code_num: 258,
            name: "PiiDetectedAtIngest",
            exit_code: 7,
            fix: "Run `G-PII-INGEST` pre-persistence strip",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn pii_in_fixture(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-212",
            code_num: 212,
            name: "PiiInSharedFixture",
            exit_code: 7,
            fix: "replace the value with a synthetic id; personal data never enter a fixture",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn terms_drift_quarantined(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-260",
            code_num: 260,
            name: "UnlicensedSourceQuarantined",
            exit_code: 7,
            fix: "Confirm or re-read terms",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn rights_label_weakened(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-265",
            code_num: 265,
            name: "RightsLabelWeakened",
            exit_code: 7,
            fix: "`fdcare data rights show --artifact <digest>`",
            source_id,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn edition_rule_mismatch(source_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-271",
            code_num: 271,
            name: "EditionRuleMismatch",
            exit_code: 3,
            fix: "Re-read the cell under its vintage's edition",
            source_id,
            detail: detail.into(),
        }
    }

    /// Render deterministic robot JSON line consumable by `xtask e2e` assertions.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"ok\":false,\"refusal_code\":\"");
        push_json_escaped(&mut out, self.code);
        out.push_str("\",\"code_num\":");
        out.push_str(&self.code_num.to_string());
        out.push_str(",\"refusal_name\":\"");
        push_json_escaped(&mut out, self.name);
        out.push_str("\",\"exit_code\":");
        out.push_str(&self.exit_code.to_string());
        out.push_str(",\"refusal_fix\":\"");
        push_json_escaped(&mut out, self.fix);
        out.push_str("\",\"source_id\":");
        match self.source_id.as_deref() {
            Some(s) => {
                out.push('"');
                push_json_escaped(&mut out, s);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

impl fmt::Display for SnapshotRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.source_id {
            Some(sid) => write!(
                f,
                "{} {} (exit {}, source={sid}): {} [fix: {}]",
                self.code, self.name, self.exit_code, self.detail, self.fix
            ),
            None => write!(
                f,
                "{} {} (exit {}): {} [fix: {}]",
                self.code, self.name, self.exit_code, self.detail, self.fix
            ),
        }
    }
}

impl std::error::Error for SnapshotRefusal {}

// ============================================================================
// CaptureStatus, SourceManifest (`FMT-VINTAGE-1`), CrossingManifest (`FMT-CROSS-1`)
// ============================================================================

/// Version retained by the reader so archived identities are never silently migrated.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ManifestVersion {
    /// BD-009 captures hash the canonical object without its JSONL framing LF.
    V1,
    /// Both capture paths hash the exact canonical JSONL record, including LF.
    V2,
}

/// Additional evidence required to resolve an aggregate forecast from a capture.
/// Raw source captures carry `None`; their publication time or adapter is never inferred.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResolverMetadata {
    pub adapter: String,
    pub endpoint_url: String,
    pub release_available_lo: DcInstant,
    pub terms_blake3: Digest32,
    pub max_age_seconds: u64,
}

/// Explicit provenance distinguishing live fetched bytes, clearly labelled unit/e2e fixtures,
/// and honest missing lanes (never a silent gap, never a fixture passed off as live).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CaptureStatus {
    /// Real bytes captured from a live public endpoint.
    Captured {
        url: String,
        http_status: u16,
        byte_len: u64,
    },
    /// Exact operator-supplied bytes; does not assert an HTTP fetch or independent witness.
    OperatorProvided { byte_len: u64 },
    /// Recorded fixture bytes used strictly inside unit or offline e2e tests.
    Fixture { fixture_id: String, byte_len: u64 },
    /// Explicitly uncaptured lane (e.g., operator WONDER web-form export under BD-003, or
    /// unreachable endpoint) naming the exact reason.
    Missing {
        reason: String,
        operator_bead: Option<String>,
    },
}

impl CaptureStatus {
    #[must_use]
    pub const fn kind_str(&self) -> &'static str {
        match self {
            Self::Captured { .. } => "Captured",
            Self::OperatorProvided { .. } => "OperatorProvided",
            Self::Fixture { .. } => "Fixture",
            Self::Missing { .. } => "Missing",
        }
    }

    #[must_use]
    pub const fn is_missing(&self) -> bool {
        matches!(self, Self::Missing { .. })
    }
}

/// Immutable first-capture vintage manifest (`FMT-VINTAGE-1`, plan §32.4, R3-S05).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceManifest {
    pub wire_version: ManifestVersion,
    pub resolver: Option<ResolverMetadata>,
    pub source_id: String,
    pub tape_lane: String,
    pub domain: String,
    pub lane: LicenceLane,
    pub pull_date_utc: CivilDate,
    pub fetched: DcInstant,
    pub data_vintage: String,
    pub pop_vintage: Option<String>,
    pub cas_blake3: Digest32,
    pub content_sha256: Sha256,
    pub terms_sha256: Sha256,
    pub rights: SourceRights,
    pub edition: Option<SourceEditionId>,
    pub access: AccessState,
    pub acquisition: Option<AcquisitionId>,
    pub pii_stripped_attestation: Option<Digest32>,
    pub freshness: FreshnessState,
    pub capture_status: CaptureStatus,
}

/// Join every row's rights using the same lattice as the ingest crossing writer.
///
/// The empty-set marker is part of the existing crossing contract; this function does not
/// interpret the producer's verification status or turn source metadata into an attestation.
#[must_use]
pub fn ingest_crossing_rights_digest(manifests: &[SourceManifest]) -> Digest32 {
    let Some(first) = manifests.first() else {
        return Digest32::blake3(b"fdcare:rights:empty:v1");
    };
    let mut joined = first.rights.clone();
    for manifest in &manifests[1..] {
        joined = joined.join(&manifest.rights);
    }
    let mut bytes = Vec::new();
    joined.encode_canonical(&mut bytes);
    Digest32::blake3(&bytes)
}

/// Bind the snapshot transform to its ordered manifest references.
///
/// Explicit legacy readers retain their original references; callers must not substitute
/// migrated canonical row digests for those historical identities.
#[must_use]
pub fn ingest_crossing_lineage_digest(manifest_references: &[Digest32]) -> Digest32 {
    LineageNode {
        inputs: manifest_references
            .iter()
            .map(|&digest| (digest, InputRole::ValueSource))
            .collect(),
        transform: Digest32::blake3(b"fdcare-ingest::snapshot:v1"),
        odbl: OdblClass::NotDerived,
    }
    .digest()
}

impl SourceManifest {
    /// Encode as one canonical, deterministic `FMT-VINTAGE-1` JSONL line (keys strictly sorted).
    #[must_use]
    pub fn to_canonical_json(&self) -> String {
        let mut out = String::with_capacity(1024);
        out.push('{');
        out.push_str("\"access\":");
        encode_access_state_json(&self.access, &mut out);
        out.push_str(",\"acquisition\":");
        match &self.acquisition {
            Some(id) => push_json_str(&mut out, id.as_str()),
            None => out.push_str("null"),
        }
        out.push_str(",\"capture_status\":");
        encode_capture_status_json(&self.capture_status, &mut out);
        out.push_str(",\"cas_blake3\":");
        push_json_str(&mut out, &self.cas_blake3.to_hex());
        out.push_str(",\"content_sha256\":");
        push_json_str(&mut out, &self.content_sha256.to_hex());
        out.push_str(",\"data_vintage\":");
        push_json_str(&mut out, &self.data_vintage);
        out.push_str(",\"domain\":");
        push_json_str(&mut out, &self.domain);
        out.push_str(",\"edition\":");
        match &self.edition {
            Some(ed) => {
                out.push_str("{\"edition\":");
                push_json_str(&mut out, &ed.edition);
                out.push_str(",\"source\":");
                push_json_str(&mut out, &ed.source);
                out.push('}');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"fetched_us\":");
        out.push_str(&self.fetched.as_micros().to_string());
        out.push_str(",\"format\":");
        push_json_str(&mut out, FMT_VINTAGE_1_ID);
        out.push_str(",\"freshness\":");
        encode_freshness_json(self.freshness, &mut out);
        out.push_str(",\"lane\":");
        push_json_str(&mut out, self.lane.as_str());
        out.push_str(",\"pii_stripped_attestation\":");
        match self.pii_stripped_attestation {
            Some(d) => push_json_str(&mut out, &d.to_hex()),
            None => out.push_str("null"),
        }
        out.push_str(",\"pop_vintage\":");
        match &self.pop_vintage {
            Some(pv) => push_json_str(&mut out, pv),
            None => out.push_str("null"),
        }
        out.push_str(",\"pull_date_utc\":");
        push_json_str(&mut out, &self.pull_date_utc.to_string());
        if self.wire_version == ManifestVersion::V2 {
            out.push_str(",\"resolver\":");
            encode_resolver_json(self.resolver.as_ref(), &mut out);
        }
        out.push_str(",\"rights\":");
        encode_source_rights_json(&self.rights, &mut out);
        out.push_str(",\"schema\":");
        push_json_str(
            &mut out,
            match self.wire_version {
                ManifestVersion::V1 => FMT_VINTAGE_PREVIOUS_SCHEMA,
                ManifestVersion::V2 => FMT_VINTAGE_1_SCHEMA,
            },
        );
        out.push_str(",\"source_id\":");
        push_json_str(&mut out, &self.source_id);
        out.push_str(",\"tape_lane\":");
        push_json_str(&mut out, &self.tape_lane);
        out.push_str(",\"terms_sha256\":");
        push_json_str(&mut out, &self.terms_sha256.to_hex());
        out.push_str(match self.wire_version {
            ManifestVersion::V1 => ",\"version\":1}",
            ManifestVersion::V2 => ",\"version\":2}",
        });
        out
    }

    /// Canonical BLAKE3 content digest of this manifest's serialized `FMT-VINTAGE-1` JSONL line.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let mut canonical = self.to_canonical_json();
        if self.wire_version == ManifestVersion::V2 {
            canonical.push('\n');
        }
        Digest32::blake3(canonical.as_bytes())
    }

    /// Strict current/N-1 capture parser; malformed or noncanonical fields refuse `251`.
    pub fn from_json_line(line: &str) -> Result<Self, SnapshotRefusal> {
        Self::from_json_line_with_compat(line, false)
    }

    /// Parse current v2 and archived v1 captures; explicitly allow bootstrap v0 when requested.
    pub fn from_json_line_with_compat(
        line: &str,
        allow_n_minus_1: bool,
    ) -> Result<Self, SnapshotRefusal> {
        let val = parse_json(line.trim()).map_err(|e| {
            SnapshotRefusal::manifest_corrupt(None, format!("invalid FMT-VINTAGE-1 JSON: {e}"))
        })?;
        let obj = val.as_object().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(None, "FMT-VINTAGE-1 line must be JSON object")
        })?;
        let schema = req_json_str(obj, "schema", None)?;
        let version = req_json_i64(obj, "version", None)?;
        let format = req_json_str(obj, "format", None)?;
        let valid_ver =
            (schema == FMT_VINTAGE_1_SCHEMA && version == 2 && format == FMT_VINTAGE_1_ID)
                || (schema == FMT_VINTAGE_PREVIOUS_SCHEMA
                    && version == 1
                    && format == FMT_VINTAGE_1_ID)
                || (allow_n_minus_1
                    && schema == FMT_VINTAGE_0_SCHEMA
                    && version == 0
                    && format == "FMT-VINTAGE-0");
        if !valid_ver {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                format!("unsupported FMT-VINTAGE-1 schema='{schema}' version={version}"),
            ));
        }

        let wire_version = if version == 2 {
            ManifestVersion::V2
        } else {
            ManifestVersion::V1
        };
        let resolver = if version == 2 {
            decode_resolver_json(obj.get("resolver").ok_or_else(|| {
                SnapshotRefusal::manifest_corrupt(None, "missing resolver field")
            })?)?
        } else {
            None
        };
        let source_id = req_json_str(obj, "source_id", None)?.to_owned();
        let sid = Some(source_id.clone());
        let tape_lane = obj
            .get("tape_lane")
            .and_then(JsonValue::as_str)
            .unwrap_or("unspecified")
            .to_owned();
        let domain = obj
            .get("domain")
            .and_then(JsonValue::as_str)
            .unwrap_or("unspecified")
            .to_owned();
        let lane = parse_licence_lane(req_json_str(obj, "lane", sid.as_deref())?, sid.as_deref())?;
        let pull_date_utc = parse_civil_date_iso(
            req_json_str(obj, "pull_date_utc", sid.as_deref())?,
            sid.as_deref(),
        )?;
        let fetched = DcInstant::from_micros(req_json_i64(obj, "fetched_us", sid.as_deref())?);
        let data_vintage = req_json_str(obj, "data_vintage", sid.as_deref())?.to_owned();
        let pop_vintage = opt_json_str(obj, "pop_vintage", sid.as_deref())?;
        let cas_blake3 = Digest32::from_hex(req_json_str(obj, "cas_blake3", sid.as_deref())?)
            .map_err(|e| {
                SnapshotRefusal::manifest_corrupt(
                    sid.clone(),
                    format!("invalid cas_blake3 hex: {e}"),
                )
            })?;
        let content_sha256 = Sha256::from_hex(req_json_str(obj, "content_sha256", sid.as_deref())?)
            .map_err(|e| {
                SnapshotRefusal::manifest_corrupt(
                    sid.clone(),
                    format!("invalid content_sha256 hex: {e}"),
                )
            })?;
        let terms_sha256 = Sha256::from_hex(req_json_str(obj, "terms_sha256", sid.as_deref())?)
            .map_err(|e| {
                SnapshotRefusal::manifest_corrupt(
                    sid.clone(),
                    format!("invalid terms_sha256 hex: {e}"),
                )
            })?;
        let rights = decode_source_rights_json(
            obj.get("rights").ok_or_else(|| {
                SnapshotRefusal::manifest_corrupt(sid.clone(), "missing 'rights' object")
            })?,
            sid.as_deref(),
        )?;
        if !rights.respects_source_terms(&source_id) {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                sid, "OPEN-DATA-3 internal-only source terms missing or weakened",
            ));
        }
        let edition = match obj.get("edition") {
            None | Some(JsonValue::Null) => None,
            Some(JsonValue::Object(ed)) => {
                let s = req_json_str(ed, "source", sid.as_deref())?;
                let e = req_json_str(ed, "edition", sid.as_deref())?;
                Some(SourceEditionId::new(s, e).map_err(|err| {
                    SnapshotRefusal::manifest_corrupt(sid.clone(), format!("bad edition: {err}"))
                })?)
            }
            _ => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    sid,
                    "'edition' must be null or object",
                ));
            }
        };
        let access = decode_access_state_json(
            obj.get("access").ok_or_else(|| {
                SnapshotRefusal::manifest_corrupt(sid.clone(), "missing 'access' object")
            })?,
            sid.as_deref(),
        )?;
        let acquisition = match opt_json_str(obj, "acquisition", sid.as_deref())? {
            Some(s) => Some(AcquisitionId::parse(&s).map_err(|e| {
                SnapshotRefusal::manifest_corrupt(sid.clone(), format!("bad acquisition id: {e}"))
            })?),
            None => None,
        };
        let pii_stripped_attestation =
            match opt_json_str(obj, "pii_stripped_attestation", sid.as_deref())? {
                Some(hex) => Some(Digest32::from_hex(&hex).map_err(|e| {
                    SnapshotRefusal::manifest_corrupt(
                        sid.clone(),
                        format!("bad pii_stripped_attestation hex: {e}"),
                    )
                })?),
                None => None,
            };
        let freshness = decode_freshness_json(
            obj.get("freshness").ok_or_else(|| {
                SnapshotRefusal::manifest_corrupt(sid.clone(), "missing 'freshness' object")
            })?,
            sid.as_deref(),
        )?;
        let capture_status = match obj.get("capture_status") {
            Some(v) => decode_capture_status_json(v, sid.as_deref())?,
            None if allow_n_minus_1 => CaptureStatus::Fixture {
                fixture_id: "n-minus-1-compat".to_owned(),
                byte_len: 0,
            },
            None => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    sid,
                    "missing 'capture_status' object",
                ));
            }
        };

        let manifest = Self {
            wire_version,
            resolver,
            source_id,
            tape_lane,
            domain,
            lane,
            pull_date_utc,
            fetched,
            data_vintage,
            pop_vintage,
            cas_blake3,
            content_sha256,
            terms_sha256,
            rights,
            edition,
            access,
            acquisition,
            pii_stripped_attestation,
            freshness,
            capture_status,
        };
        if version != 0 && manifest.to_canonical_json() != line.trim() {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "noncanonical or unrecognized manifest fields",
            ));
        }
        if version < 2
            && matches!(
                manifest.capture_status,
                CaptureStatus::OperatorProvided { .. }
            )
        {
            return Err(SnapshotRefusal::manifest_corrupt(
                None,
                "operator capture requires schema v2",
            ));
        }
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archived_day_one_rows_keep_their_canonical_identity() {
        let rows = include_str!("../../../../data/snapshots/week1/week1_rows.jsonl");
        let mut count = 0;
        for line in rows.lines().filter(|line| !line.is_empty()) {
            let manifest = SourceManifest::from_json_line(line).unwrap();
            assert_eq!(manifest.to_canonical_json(), line);
            assert_eq!(
                manifest.canonical_digest(),
                Digest32::blake3(line.as_bytes())
            );
            count += 1;
        }
        assert!(count >= 4);
    }

    #[test]
    fn current_schema_hashes_exact_jsonl_and_rejects_unknown_fields() {
        let line = include_str!("../../../../data/snapshots/week1/week1_rows.jsonl")
            .lines()
            .next()
            .unwrap();
        let archived = SourceManifest::from_json_line(line).unwrap();
        let mut current = archived.clone();
        current.wire_version = ManifestVersion::V2;
        let canonical = current.to_canonical_json();
        assert_eq!(
            current.canonical_digest(),
            Digest32::blake3(format!("{canonical}\n").as_bytes())
        );
        assert_eq!(SourceManifest::from_json_line(&canonical).unwrap(), current);
        assert_eq!(archived.to_canonical_json(), line);
        let extra = canonical.replacen("{", "{\"ignored\":true,", 1);
        assert_eq!(
            SourceManifest::from_json_line(&extra).unwrap_err().code_num,
            251
        );
        let missing = canonical.replace("\"resolver\":null,", "");
        assert_ne!(missing, canonical);
        assert_eq!(
            SourceManifest::from_json_line(&missing)
                .unwrap_err()
                .code_num,
            251
        );
    }

    #[test]
    fn duplicate_fields_and_excessive_nesting_refuse_in_shared_reader() {
        let row = include_str!("../../../../data/snapshots/week1/week1_rows.jsonl")
            .lines()
            .next()
            .unwrap();
        let duplicate = row.replacen("{", "{\"source_id\":\"duplicate\",", 1);
        assert_eq!(
            SourceManifest::from_json_line(&duplicate)
                .unwrap_err()
                .code_num,
            251
        );
        let nested = format!("{}0{}", "[".repeat(40), "]".repeat(40));
        assert_eq!(
            SourceManifest::from_json_line(&nested)
                .unwrap_err()
                .code_num,
            251
        );
    }
}
