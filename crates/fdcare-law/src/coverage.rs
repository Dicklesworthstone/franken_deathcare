//! L3 legal coverage map (`FMT-COVERAGE-1`, `registries/coverage.toml`, `unit:fdcare-law::coverage`;
//! plan §24.1, §24.3–§24.6, §27.19; `BD-048`).
//!
//! # Core Invariant: No Row ⇒ `Indeterminate`
//!
//! Every `(jurisdiction, topic, aspect)` query against a [`CoverageMap`] resolves to exactly one of:
//! - **L1 `RuleAspect::Computable`** — backed by a pinned, in-force, world-admitted edition row,
//! - **L2 `RuleAspect::Reserved`** — backed by `registries/reserved_acts.toml` (never computable
//!   by an agent; forwarded to §27 `HumanAct` minting), or
//! - **L3 `RuleAspect::Indeterminate`** — absent/deleted row, unsupported jurisdiction, unread
//!   source, stale date, or non-`Verified` edition queried outside `Sim`.
//!
//! An absent or deleted coverage row **NEVER** defaults to `Met`, `NotMet`, allow, or deny.
//! `ReqOutcome::Met` additionally requires a real non-zero [`EvidenceRef`] (`FDCARE-REF-205`
//! otherwise).
//!
//! # Pure K-Layer Design
//!
//! `fdcare-law::coverage` is `Cx`-free, I/O-free, clock-free, and floating-point-free
//! (`#![forbid(unsafe_code)]`). Maps are built strictly from real parsed [`EditionSet`] and
//! [`ReservedLawRegistry`] inputs (loaded from `registries/editions/` and
//! `registries/reserved_acts.toml`), or parsed from canonical `registries/coverage.toml`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::ids::{Digest32, EditionId, WorldKind, WorldRef};
use fdcare_core::kernelctl::KernelId;
use fdcare_core::registry::{TomlDocument, TomlValue, canonical_digest, parse_toml};
use fdcare_core::time::CivilDate;

use crate::edition::{
    CivilInterval, CoverageGap, EditionSet, EvidenceRef, InputGrain, Jurisdiction, LawRefusal,
    LawTopic, LawTraceEvent, LawTraceSink, ReqOutcome, ReservedActRef, RuleAspect,
    VERIFIER_ROUTE_FIX_TEXT, VerificationState, coverage_gap_code, edition_canonical_digest,
    format_world_id, parse_civil_date, parse_coverage_gap, reject_any_float_in_table,
    render_canonical_doc_with_digest, req_str,
};
use crate::reserved::{ReservedLawRegistry, basis_kind_label};

/// Canonical schema identifier for `registries/coverage.toml` (`FMT-COVERAGE-1`).
pub const FMT_COVERAGE_SCHEMA: &str = "fdcare.coverage/1";

/// Canonical format name for `registries/coverage.toml` (`FMT-COVERAGE-1`).
pub const FMT_COVERAGE_FORMAT: &str = "FMT-COVERAGE-1";

/// Canonical topic slug used when projecting L2 `registries/reserved_acts.toml` rows into the
/// unified coverage map.
pub const RESERVED_ACTS_TOPIC: &str = "reserved-acts";

// ============================================================================
// Core Coverage Map Types
// ============================================================================

/// Canonical `(jurisdiction, topic, aspect)` lookup key in the L3 coverage map (§24.4).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CoverageKey {
    pub jurisdiction: Jurisdiction,
    pub topic: LawTopic,
    pub aspect: String,
}

impl CoverageKey {
    /// Construct a validated [`CoverageKey`], rejecting blank or control-character aspect names.
    pub fn new(
        jurisdiction: Jurisdiction,
        topic: LawTopic,
        aspect: impl Into<String>,
    ) -> Result<Self, LawRefusal> {
        let raw = aspect.into();
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.len() > 160
            || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F)
        {
            return Err(LawRefusal::FormatError {
                rule: "fmt_coverage.aspect.invalid",
                detail: format!("invalid coverage aspect '{raw}'"),
            });
        }
        Ok(Self {
            jurisdiction,
            topic,
            aspect: trimmed.to_owned(),
        })
    }

    /// Stable canonical App. H.1 row id (`cov:<jur>:<topic>:<aspect>`).
    #[must_use]
    pub fn canonical_row_id(&self) -> String {
        format!(
            "cov:{}:{}:{}",
            self.jurisdiction.as_str(),
            self.topic.as_str(),
            self.aspect
        )
    }
}

/// One row of the published L3 coverage map (`registries/coverage.toml`, `FMT-COVERAGE-1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoverageRow {
    pub id: String,
    pub key: CoverageKey,
    pub aspect_class: RuleAspect,
    pub edition_id: Option<EditionId>,
    pub edition_digest: Option<Digest32>,
    pub verification_label: String,
    pub effective: Option<CivilInterval>,
    pub verified_to: Option<CivilDate>,
    pub basis_kind: Option<String>,
    pub persona_class: Option<String>,
}

/// Result of resolving one `(jurisdiction, topic, aspect)` against [`CoverageMap`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoverageResolution {
    pub key: CoverageKey,
    pub aspect: RuleAspect,
    pub edition_id: Option<EditionId>,
    pub row_digest: Option<Digest32>,
    pub fix: Option<String>,
}

impl CoverageResolution {
    #[must_use]
    pub const fn is_computable(&self) -> bool {
        matches!(self.aspect, RuleAspect::Computable { .. })
    }

    #[must_use]
    pub const fn is_reserved(&self) -> bool {
        matches!(self.aspect, RuleAspect::Reserved { .. })
    }

    #[must_use]
    pub const fn is_indeterminate(&self) -> bool {
        matches!(self.aspect, RuleAspect::Indeterminate { .. })
    }

    #[must_use]
    pub const fn coverage_gap(&self) -> Option<&CoverageGap> {
        match &self.aspect {
            RuleAspect::Indeterminate { reason } => Some(reason),
            RuleAspect::Computable { .. } | RuleAspect::Reserved { .. } => None,
        }
    }
}

/// Read-only coverage summary for one jurisdiction as of a given date (backs `rules coverage`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoverageSummary {
    pub jurisdiction: Jurisdiction,
    pub as_of: CivilDate,
    pub world_kind: WorldKind,
    pub total_rows: usize,
    pub computable_rows: usize,
    pub reserved_rows: usize,
    pub indeterminate_rows: usize,
    pub gap_reasons: Vec<String>,
    pub map_digest: Digest32,
}

/// Deterministic L3 coverage map projected from real `registries/editions/` and
/// `registries/reserved_acts.toml` files (`FMT-COVERAGE-1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoverageMap {
    rows: BTreeMap<CoverageKey, CoverageRow>,
    known_jurisdictions: BTreeSet<Jurisdiction>,
    map_digest: Digest32,
}

impl CoverageMap {
    /// Build a [`CoverageMap`] deterministically from real loaded [`EditionSet`] and
    /// [`ReservedLawRegistry`] registries (never a hand-kept table in code).
    pub fn build_from_registries(
        editions: &EditionSet,
        reserved: &ReservedLawRegistry,
        trace: &mut dyn LawTraceSink,
    ) -> Result<Self, LawRefusal> {
        let mut rows = BTreeMap::new();
        let mut known_jurisdictions = BTreeSet::new();

        // 1. Project every edition's aspects into L1/L2/L3 coverage rows.
        for edition in editions.editions() {
            let ed_digest = edition_canonical_digest(edition)?;
            let ver_label = verification_label(&edition.verification).to_owned();
            known_jurisdictions.insert(edition.jurisdiction.clone());

            for (aspect_name, rule_aspect) in &edition.aspects {
                let key = CoverageKey::new(
                    edition.jurisdiction.clone(),
                    edition.topic.clone(),
                    aspect_name.clone(),
                )?;
                let id = key.canonical_row_id();
                if rows.contains_key(&key) {
                    return Err(LawRefusal::RuleConflictUnresolved {
                        jurisdiction: key.jurisdiction.as_str().to_owned(),
                        topic: key.topic.as_str().to_owned(),
                        detail: format!(
                            "duplicate coverage key '{}' across editions",
                            key.canonical_row_id()
                        ),
                    });
                }
                rows.insert(
                    key.clone(),
                    CoverageRow {
                        id,
                        key,
                        aspect_class: rule_aspect.clone(),
                        edition_id: Some(edition.id.clone()),
                        edition_digest: Some(ed_digest),
                        verification_label: ver_label.clone(),
                        effective: Some(edition.effective),
                        verified_to: Some(edition.verified_to),
                        basis_kind: None,
                        persona_class: None,
                    },
                );
            }
        }

        // 2. Project every row from `registries/reserved_acts.toml` into L2 Reserved rows.
        let reserved_topic = LawTopic::parse(RESERVED_ACTS_TOPIC)?;
        let reserved_digest = reserved.digest();
        for row in reserved.rows() {
            let aspect = if row.stages.is_empty() {
                row.id.as_str().to_owned()
            } else {
                let mut sorted_stages = row.stages.clone();
                sorted_stages.sort();
                format!("{}::{}", row.id.as_str(), sorted_stages.join("+"))
            };
            let key = CoverageKey::new(row.jurisdiction.clone(), reserved_topic.clone(), aspect)?;
            let id = key.canonical_row_id();
            if !matches!(row.jurisdiction, Jurisdiction::Any) {
                known_jurisdictions.insert(row.jurisdiction.clone());
            }
            let reference = ReservedActRef::parse(row.id.as_str())?;
            rows.insert(
                key.clone(),
                CoverageRow {
                    id,
                    key,
                    aspect_class: RuleAspect::Reserved { reference },
                    edition_id: None,
                    edition_digest: Some(reserved_digest),
                    verification_label: "ReservedRegistry".to_owned(),
                    effective: None,
                    verified_to: None,
                    basis_kind: Some(basis_kind_label(&row.basis).to_owned()),
                    persona_class: Some(row.persona.as_str().to_owned()),
                },
            );
        }

        let map = Self::from_parts(rows, known_jurisdictions)?;
        trace.record(LawTraceEvent {
            event: "coverage_map_built",
            world: "law-pure".to_owned(),
            edition_id: "coverage.toml".to_owned(),
            jurisdiction: "Any".to_owned(),
            topic: "coverage".to_owned(),
            verification: format!(
                "rows={},jurisdictions={}",
                map.rows.len(),
                map.known_jurisdictions.len()
            ),
            digest: map.map_digest,
            outcome: "Built".to_owned(),
            refusal_code: None,
            exit_code: Some(0),
            fix: None,
        });
        Ok(map)
    }

    fn from_parts(
        rows: BTreeMap<CoverageKey, CoverageRow>,
        known_jurisdictions: BTreeSet<Jurisdiction>,
    ) -> Result<Self, LawRefusal> {
        let doc = rows_to_toml_doc(&rows);
        let map_digest = canonical_digest(&doc);
        Ok(Self {
            rows,
            known_jurisdictions,
            map_digest,
        })
    }

    /// Encode this coverage map to canonical `FMT-COVERAGE-1` TOML (`registries/coverage.toml`)
    /// with its embedded App. H.1 BLAKE3 `[meta].digest`.
    #[must_use]
    pub fn to_canonical_toml(&self) -> String {
        let mut doc = rows_to_toml_doc(&self.rows);
        let digest = canonical_digest(&doc);
        if let Some(TomlValue::Table(meta)) = doc.root.get_mut("meta") {
            meta.insert("digest".to_owned(), TomlValue::Str(digest.to_hex()));
        }
        let header = "# L3 legal coverage map (FMT-COVERAGE-1; plan §24.3–§24.4, ADR-LAW-01; BD-048).\n\
                      # Generated deterministically from registries/editions/ and registries/reserved_acts.toml.\n\
                      # Missing or deleted row ALWAYS resolves Indeterminate (never default allow, deny, or Met).\n\n";
        format!("{header}{}", render_canonical_doc_with_digest(&doc))
    }

    /// Parse and strictly validate a `registries/coverage.toml` (`FMT-COVERAGE-1`) document.
    ///
    /// Rejects any floating-point literal, schema/format mismatch, tampered `[meta].digest`,
    /// duplicate row key, or malformed `RuleAspect`.
    pub fn from_toml(raw: &str) -> Result<Self, LawRefusal> {
        let doc = parse_toml(raw).map_err(|e| LawRefusal::ContractIncomplete {
            rule: "fmt_coverage.toml.parse",
            detail: format!("TOML parse error in coverage map: {e}"),
        })?;
        reject_any_float_in_table(&doc.root, "")?;

        let meta = doc
            .get("meta")
            .and_then(TomlValue::as_table)
            .ok_or_else(|| LawRefusal::ContractIncomplete {
                rule: "fmt_coverage.meta.missing",
                detail: "registries/coverage.toml missing [meta] table".to_owned(),
            })?;
        let schema = req_str(meta, "meta", "schema", "fmt_coverage.meta.schema")?;
        let format = req_str(meta, "meta", "format", "fmt_coverage.meta.format")?;
        if schema != FMT_COVERAGE_SCHEMA || format != FMT_COVERAGE_FORMAT {
            return Err(LawRefusal::ContractIncomplete {
                rule: "fmt_coverage.meta.version",
                detail: format!(
                    "unsupported coverage schema/format '{schema}' / '{format}' (expected {FMT_COVERAGE_SCHEMA} / {FMT_COVERAGE_FORMAT})"
                ),
            });
        }
        let recorded_hex = req_str(meta, "meta", "digest", "fmt_coverage.meta.digest")?;
        let recorded =
            Digest32::from_hex(&recorded_hex).map_err(|e| LawRefusal::ContractIncomplete {
                rule: "fmt_coverage.meta.digest",
                detail: format!("invalid [meta].digest: {e}"),
            })?;
        let computed = canonical_digest(&doc);
        if recorded != computed {
            return Err(LawRefusal::ContractIncomplete {
                rule: "fmt_coverage.digest.mismatch",
                detail: format!(
                    "coverage map [meta].digest mismatch: recorded {}, computed {}",
                    recorded.to_hex(),
                    computed.to_hex()
                ),
            });
        }

        let mut rows = BTreeMap::new();
        let mut known_jurisdictions = BTreeSet::new();
        if let Some(arr) = doc.get("row").and_then(TomlValue::as_array) {
            for (idx, item) in arr.iter().enumerate() {
                let ctx = format!("row[{idx}]");
                let tbl = item
                    .as_table()
                    .ok_or_else(|| LawRefusal::ContractIncomplete {
                        rule: "fmt_coverage.row.table",
                        detail: format!("{ctx} must be a TOML table"),
                    })?;
                let id = req_str(tbl, &ctx, "id", "fmt_coverage.row.id")?;
                let jur_s = req_str(tbl, &ctx, "jurisdiction", "fmt_coverage.row.jurisdiction")?;
                let jur = Jurisdiction::parse(&jur_s).map_err(|e| LawRefusal::FormatError {
                    rule: "fmt_coverage.row.jurisdiction",
                    detail: format!("{ctx}: {e}"),
                })?;
                let topic_s = req_str(tbl, &ctx, "topic", "fmt_coverage.row.topic")?;
                let topic = LawTopic::parse(&topic_s)?;
                let aspect = req_str(tbl, &ctx, "aspect", "fmt_coverage.row.aspect")?;
                let key = CoverageKey::new(jur.clone(), topic, aspect)?;

                if rows.contains_key(&key) {
                    return Err(LawRefusal::ContractIncomplete {
                        rule: "fmt_coverage.row.duplicate",
                        detail: format!("duplicate coverage key '{}'", key.canonical_row_id()),
                    });
                }

                let kind_s = req_str(tbl, &ctx, "aspect_kind", "fmt_coverage.row.aspect_kind")?;
                let aspect_class = match kind_s.as_str() {
                    "Computable" => {
                        let k_s = req_str(tbl, &ctx, "kernel", "fmt_coverage.row.kernel")?;
                        let kernel =
                            KernelId::parse(&k_s).map_err(|e| LawRefusal::FormatError {
                                rule: "fmt_coverage.row.kernel",
                                detail: format!("{ctx}: {e}"),
                            })?;
                        let i_s = req_str(tbl, &ctx, "inputs", "fmt_coverage.row.inputs")?;
                        let inputs = InputGrain::parse(&i_s)?;
                        RuleAspect::Computable { kernel, inputs }
                    }
                    "Reserved" => {
                        let r_s =
                            req_str(tbl, &ctx, "reserved_ref", "fmt_coverage.row.reserved_ref")?;
                        RuleAspect::Reserved {
                            reference: ReservedActRef::parse(&r_s)?,
                        }
                    }
                    "Indeterminate" => {
                        let g_s = req_str(tbl, &ctx, "gap_reason", "fmt_coverage.row.gap_reason")?;
                        RuleAspect::Indeterminate {
                            reason: parse_coverage_gap(&g_s)?,
                        }
                    }
                    other => {
                        return Err(LawRefusal::ContractIncomplete {
                            rule: "fmt_coverage.row.aspect_kind",
                            detail: format!("{ctx}: unknown aspect_kind '{other}'"),
                        });
                    }
                };

                let edition_id = match tbl.get("edition_id").and_then(TomlValue::as_str) {
                    Some(s) => Some(EditionId::mint(s).map_err(|e| LawRefusal::FormatError {
                        rule: "fmt_coverage.row.edition_id",
                        detail: format!("{ctx}: {e}"),
                    })?),
                    None => None,
                };
                let edition_digest = match tbl.get("edition_digest").and_then(TomlValue::as_str) {
                    Some(s) => {
                        Some(Digest32::from_hex(s).map_err(|e| LawRefusal::FormatError {
                            rule: "fmt_coverage.row.edition_digest",
                            detail: format!("{ctx}: {e}"),
                        })?)
                    }
                    None => None,
                };
                let verification_label =
                    req_str(tbl, &ctx, "verification", "fmt_coverage.row.verification")?;
                let effective = match tbl.get("effective_from").and_then(TomlValue::as_str) {
                    Some(from_s) => {
                        let from = parse_civil_date(from_s, "fmt_coverage.row.effective_from")?;
                        let to = match tbl.get("effective_to").and_then(TomlValue::as_str) {
                            Some(to_s) => {
                                Some(parse_civil_date(to_s, "fmt_coverage.row.effective_to")?)
                            }
                            None => None,
                        };
                        Some(CivilInterval::new(from, to)?)
                    }
                    None => None,
                };
                let verified_to = match tbl.get("verified_to").and_then(TomlValue::as_str) {
                    Some(vt_s) => Some(parse_civil_date(vt_s, "fmt_coverage.row.verified_to")?),
                    None => None,
                };
                let basis_kind = tbl
                    .get("basis_kind")
                    .and_then(TomlValue::as_str)
                    .map(str::to_owned);
                let persona_class = tbl
                    .get("persona")
                    .and_then(TomlValue::as_str)
                    .map(str::to_owned);

                if !matches!(jur, Jurisdiction::Any) {
                    known_jurisdictions.insert(jur);
                }

                rows.insert(
                    key.clone(),
                    CoverageRow {
                        id,
                        key,
                        aspect_class,
                        edition_id,
                        edition_digest,
                        verification_label,
                        effective,
                        verified_to,
                        basis_kind,
                        persona_class,
                    },
                );
            }
        }

        Ok(Self {
            rows,
            known_jurisdictions,
            map_digest: computed,
        })
    }

    /// Number of rows currently in this coverage map.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Canonical BLAKE3 digest of this coverage map.
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.map_digest
    }

    /// All coverage keys currently present in sorted canonical order.
    #[must_use]
    pub fn keys(&self) -> Vec<CoverageKey> {
        self.rows.keys().cloned().collect()
    }

    /// Direct reference to all coverage rows.
    #[must_use]
    pub fn rows(&self) -> &BTreeMap<CoverageKey, CoverageRow> {
        &self.rows
    }

    /// All non-`Any` jurisdictions that have at least one row in the coverage map.
    #[must_use]
    pub fn known_jurisdictions(&self) -> &BTreeSet<Jurisdiction> {
        &self.known_jurisdictions
    }

    /// Pure exact row lookup (returns `None` when absent; no `Any` fallback).
    #[must_use]
    pub fn get_exact(&self, key: &CoverageKey) -> Option<&CoverageRow> {
        self.rows.get(key)
    }

    /// Return a new [`CoverageMap`] with the single exact `key` deleted (recomputing `map_digest`
    /// and `known_jurisdictions`).
    #[must_use]
    pub fn without_row(&self, key: &CoverageKey) -> Self {
        let mut set = BTreeSet::new();
        set.insert(key.clone());
        self.without_rows(&set)
    }

    /// Return a new [`CoverageMap`] with every key in `deleted` removed (recomputing `map_digest`
    /// and `known_jurisdictions`). Used for planted missing-row and subset-deletion property tests.
    #[must_use]
    pub fn without_rows(&self, deleted: &BTreeSet<CoverageKey>) -> Self {
        let mut rows = BTreeMap::new();
        let mut known_jurisdictions = BTreeSet::new();
        for (k, v) in &self.rows {
            if deleted.contains(k) {
                continue;
            }
            if !matches!(k.jurisdiction, Jurisdiction::Any) {
                known_jurisdictions.insert(k.jurisdiction.clone());
            }
            rows.insert(k.clone(), v.clone());
        }
        let doc = rows_to_toml_doc(&rows);
        let map_digest = canonical_digest(&doc);
        Self {
            rows,
            known_jurisdictions,
            map_digest,
        }
    }

    /// Return a new [`CoverageMap`] with every row matching `(jurisdiction, topic)` removed.
    #[must_use]
    pub fn without_topic(&self, jurisdiction: &Jurisdiction, topic: &LawTopic) -> Self {
        let deleted: BTreeSet<CoverageKey> = self
            .rows
            .keys()
            .filter(|k| &k.jurisdiction == jurisdiction && &k.topic == topic)
            .cloned()
            .collect();
        self.without_rows(&deleted)
    }

    /// Return a new [`CoverageMap`] with every row for `jurisdiction` removed.
    #[must_use]
    pub fn without_jurisdiction(&self, jurisdiction: &Jurisdiction) -> Self {
        let deleted: BTreeSet<CoverageKey> = self
            .rows
            .keys()
            .filter(|k| &k.jurisdiction == jurisdiction)
            .cloned()
            .collect();
        self.without_rows(&deleted)
    }

    /// Effect guard requiring that `jurisdiction` has coverage support (`FDCARE-REF-113` exit `3`
    /// if absent).
    pub fn require_supported_jurisdiction(
        &self,
        jurisdiction: &Jurisdiction,
        trace: &mut dyn LawTraceSink,
    ) -> Result<(), LawRefusal> {
        if self.known_jurisdictions.contains(jurisdiction) {
            return Ok(());
        }
        let err = LawRefusal::JurisdictionUnsupported {
            jurisdiction: jurisdiction.as_str().to_owned(),
            detail: format!(
                "jurisdiction '{}' has no coverage rows in the active coverage map (digest={})",
                jurisdiction.as_str(),
                self.map_digest.to_hex()
            ),
        };
        trace.record(LawTraceEvent {
            event: "coverage_jurisdiction_guard",
            world: "law-pure".to_owned(),
            edition_id: "coverage.toml".to_owned(),
            jurisdiction: jurisdiction.as_str().to_owned(),
            topic: "coverage".to_owned(),
            verification: "JurisdictionUnsupported".to_owned(),
            digest: self.map_digest,
            outcome: "Refused".to_owned(),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            fix: Some(err.fix().to_owned()),
        });
        Err(err)
    }

    /// Resolve `(jurisdiction, topic, aspect)` as of `as_of` in `world` into L1 `Computable`,
    /// L2 `Reserved`, or L3 `Indeterminate`.
    ///
    /// Guarantees:
    /// - `WorldKind::Real` ALWAYS refuses `FDCARE-REF-325` (`INV-P3`, `ODR-02`).
    /// - Any unknown jurisdiction resolves `Indeterminate { reason: CoverageGap::JurisdictionUnsupported }`
    ///   with actionable fix text (never `Computable` or default allow/deny).
    /// - Any absent or deleted row resolves `Indeterminate { reason: CoverageGap::RowMissing { .. } }`
    ///   (never `Computable`, never `Met`, never `NotMet`).
    /// - Any stale/out-of-interval edition row resolves `Indeterminate { reason: CoverageGap::EditionStale | EditionMissing }`.
    /// - Any non-`Verified` edition row queried outside `Sim` resolves `Indeterminate { reason: CoverageGap::WorldNotAdmitted { .. } }`.
    pub fn resolve_aspect(
        &self,
        jurisdiction: &Jurisdiction,
        topic: &LawTopic,
        aspect: &str,
        as_of: CivilDate,
        world: &WorldRef,
        trace: &mut dyn LawTraceSink,
    ) -> Result<CoverageResolution, LawRefusal> {
        let world_id = format_world_id(world);
        if world.kind() == WorldKind::Real {
            let err = LawRefusal::RealDeploymentClosed {
                detail: format!(
                    "Real deployment is closed (INV-P3); coverage query {}/{}/{} refused",
                    jurisdiction.as_str(),
                    topic.as_str(),
                    aspect
                ),
            };
            trace.record(LawTraceEvent {
                event: "coverage_resolve",
                world: world_id,
                edition_id: aspect.to_owned(),
                jurisdiction: jurisdiction.as_str().to_owned(),
                topic: topic.as_str().to_owned(),
                verification: "RealClosed".to_owned(),
                digest: self.map_digest,
                outcome: "Refused".to_owned(),
                refusal_code: Some(err.code()),
                exit_code: Some(err.exit_code()),
                fix: Some(err.fix().to_owned()),
            });
            return Err(err);
        }

        let key = CoverageKey::new(jurisdiction.clone(), topic.clone(), aspect)?;
        let is_reserved_topic = topic.as_str() == RESERVED_ACTS_TOPIC;

        // 1. Unknown jurisdiction check for statutory topics (no silent `Any` fallback on law!).
        if !is_reserved_topic
            && !matches!(jurisdiction, Jurisdiction::Any)
            && !self.known_jurisdictions.contains(jurisdiction)
        {
            let gap = CoverageGap::JurisdictionUnsupported;
            let fix = gap.fix_text();
            trace.record(LawTraceEvent {
                event: "coverage_resolve",
                world: world_id,
                edition_id: key.canonical_row_id(),
                jurisdiction: jurisdiction.as_str().to_owned(),
                topic: topic.as_str().to_owned(),
                verification: "JurisdictionUnsupported".to_owned(),
                digest: self.map_digest,
                outcome: "Indeterminate".to_owned(),
                refusal_code: None,
                exit_code: None,
                fix: Some(fix.clone()),
            });
            return Ok(CoverageResolution {
                key,
                aspect: RuleAspect::Indeterminate { reason: gap },
                edition_id: None,
                row_digest: None,
                fix: Some(fix),
            });
        }

        // 2. Look up exact `(jurisdiction, topic, aspect)` row.
        //    Only for `reserved-acts` may an explicit `Any` row apply (and it can ONLY yield
        //    `RuleAspect::Reserved`, NEVER `Computable` or `Met`!).
        let matched = self.rows.get(&key).or_else(|| {
            if is_reserved_topic {
                let any_key = CoverageKey {
                    jurisdiction: Jurisdiction::Any,
                    topic: topic.clone(),
                    aspect: key.aspect.clone(),
                };
                self.rows.get(&any_key)
            } else {
                None
            }
        });

        let Some(row) = matched else {
            let gap = CoverageGap::RowMissing {
                jurisdiction: jurisdiction.as_str().to_owned(),
                topic: topic.as_str().to_owned(),
                aspect: key.aspect.clone(),
            };
            let fix = gap.fix_text();
            trace.record(LawTraceEvent {
                event: "coverage_resolve",
                world: world_id,
                edition_id: key.canonical_row_id(),
                jurisdiction: jurisdiction.as_str().to_owned(),
                topic: topic.as_str().to_owned(),
                verification: "RowMissing".to_owned(),
                digest: self.map_digest,
                outcome: "Indeterminate".to_owned(),
                refusal_code: None,
                exit_code: None,
                fix: Some(fix.clone()),
            });
            return Ok(CoverageResolution {
                key,
                aspect: RuleAspect::Indeterminate { reason: gap },
                edition_id: None,
                row_digest: None,
                fix: Some(fix),
            });
        };

        // 3. Date-interval and verified_to checks on edition-backed rows.
        if let Some(interval) = row.effective {
            if as_of < interval.from() {
                let gap = CoverageGap::EditionMissing;
                let fix = gap.fix_text();
                trace.record(LawTraceEvent {
                    event: "coverage_resolve",
                    world: world_id,
                    edition_id: row
                        .edition_id
                        .as_ref()
                        .map_or_else(|| row.id.clone(), |e| e.as_str().to_owned()),
                    jurisdiction: jurisdiction.as_str().to_owned(),
                    topic: topic.as_str().to_owned(),
                    verification: row.verification_label.clone(),
                    digest: row.edition_digest.unwrap_or(self.map_digest),
                    outcome: "Indeterminate".to_owned(),
                    refusal_code: None,
                    exit_code: None,
                    fix: Some(fix.clone()),
                });
                return Ok(CoverageResolution {
                    key,
                    aspect: RuleAspect::Indeterminate { reason: gap },
                    edition_id: row.edition_id.clone(),
                    row_digest: row.edition_digest,
                    fix: Some(fix),
                });
            }
            if interval.to().is_some_and(|to| as_of > to)
                || row.verified_to.is_some_and(|vt| as_of > vt)
            {
                let gap = CoverageGap::EditionStale;
                let fix = gap.fix_text();
                trace.record(LawTraceEvent {
                    event: "coverage_resolve",
                    world: world_id,
                    edition_id: row
                        .edition_id
                        .as_ref()
                        .map_or_else(|| row.id.clone(), |e| e.as_str().to_owned()),
                    jurisdiction: jurisdiction.as_str().to_owned(),
                    topic: topic.as_str().to_owned(),
                    verification: row.verification_label.clone(),
                    digest: row.edition_digest.unwrap_or(self.map_digest),
                    outcome: "Indeterminate".to_owned(),
                    refusal_code: None,
                    exit_code: None,
                    fix: Some(fix.clone()),
                });
                return Ok(CoverageResolution {
                    key,
                    aspect: RuleAspect::Indeterminate { reason: gap },
                    edition_id: row.edition_id.clone(),
                    row_digest: row.edition_digest,
                    fix: Some(fix),
                });
            }
        }

        // 4. World admission check for L1 Computable rows (ODR-06, ADJ-9):
        //    Outside `Sim`, Synthetic / Assumed / Unverified editions degrade to `Indeterminate`.
        let final_aspect = match &row.aspect_class {
            RuleAspect::Computable { .. }
                if world.kind() != WorldKind::Sim && row.verification_label != "Verified" =>
            {
                let ver_static: &'static str = match row.verification_label.as_str() {
                    "Synthetic" => "Synthetic",
                    "Assumed" => "Assumed",
                    _ => "Unverified",
                };
                RuleAspect::Indeterminate {
                    reason: CoverageGap::WorldNotAdmitted {
                        world: world.kind(),
                        verification_label: ver_static,
                        fix: VERIFIER_ROUTE_FIX_TEXT.to_owned(),
                    },
                }
            }
            other => other.clone(),
        };

        let (outcome_label, fix) = match &final_aspect {
            RuleAspect::Computable { .. } => ("Computable", None),
            RuleAspect::Reserved { reference } => (
                "Reserved",
                Some(format!(
                    "`fdcare act packet <subject> {}` (L2 reserved act)",
                    reference.as_str()
                )),
            ),
            RuleAspect::Indeterminate { reason } => ("Indeterminate", Some(reason.fix_text())),
        };

        trace.record(LawTraceEvent {
            event: "coverage_resolve",
            world: world_id,
            edition_id: row
                .edition_id
                .as_ref()
                .map_or_else(|| row.id.clone(), |e| e.as_str().to_owned()),
            jurisdiction: jurisdiction.as_str().to_owned(),
            topic: topic.as_str().to_owned(),
            verification: row.verification_label.clone(),
            digest: row.edition_digest.unwrap_or(self.map_digest),
            outcome: outcome_label.to_owned(),
            refusal_code: None,
            exit_code: None,
            fix: fix.clone(),
        });

        Ok(CoverageResolution {
            key,
            aspect: final_aspect,
            edition_id: row.edition_id.clone(),
            row_digest: row.edition_digest,
            fix,
        })
    }

    /// Evaluate a statutory requirement into a tri-state [`ReqOutcome`] (`Met`, `NotMet`,
    /// `Indeterminate`).
    ///
    /// Hard guarantees:
    /// - Absent/deleted row, unknown jurisdiction, stale date, or non-`Verified` edition outside
    ///   `Sim` **ALWAYS** yields `ReqOutcome::Indeterminate` — NEVER `Met` or `NotMet`, even when
    ///   `predicate_passed == Some(true)` and an `EvidenceRef` is supplied!
    /// - L2 `RuleAspect::Reserved` **ALWAYS** yields `ReqOutcome::Indeterminate` with
    ///   `CoverageGap::ReservedActRequired` (never `Met` by computation alone).
    /// - L1 `RuleAspect::Computable` with `predicate_passed == Some(true)` **REFUSES**
    ///   `FDCARE-REF-205` if `evidence` is `None` or all-zero `Digest32::ZERO` (`req_outcome_met_requires_evidence`).
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate_requirement(
        &self,
        jurisdiction: &Jurisdiction,
        topic: &LawTopic,
        aspect: &str,
        as_of: CivilDate,
        world: &WorldRef,
        predicate_passed: Option<bool>,
        evidence: Option<EvidenceRef>,
        trace: &mut dyn LawTraceSink,
    ) -> Result<ReqOutcome, LawRefusal> {
        let resolution = self.resolve_aspect(jurisdiction, topic, aspect, as_of, world, trace)?;
        let world_id = format_world_id(world);

        let outcome = match resolution.aspect {
            RuleAspect::Indeterminate { reason } => ReqOutcome::indeterminate(reason),
            RuleAspect::Reserved { reference } => {
                ReqOutcome::indeterminate(CoverageGap::ReservedActRequired {
                    act_id: reference.as_str().to_owned(),
                })
            }
            RuleAspect::Computable { .. } => match predicate_passed {
                None => ReqOutcome::indeterminate(CoverageGap::SourceUnread),
                Some(true) => ReqOutcome::met(evidence)?,
                Some(false) => {
                    let edition = resolution.edition_id.clone().ok_or_else(|| {
                        LawRefusal::RuleEditionMissing {
                            jurisdiction: jurisdiction.as_str().to_owned(),
                            topic: topic.as_str().to_owned(),
                            as_of,
                            detail: format!(
                                "Computable aspect '{aspect}' lacks pinned EditionId required for ReqOutcome::NotMet"
                            ),
                        }
                    })?;
                    ReqOutcome::not_met(edition, evidence)?
                }
            },
        };

        let outcome_str = match &outcome {
            ReqOutcome::Met { .. } => "Met",
            ReqOutcome::NotMet { .. } => "NotMet",
            ReqOutcome::Indeterminate { .. } => "Indeterminate",
        };
        trace.record(LawTraceEvent {
            event: "requirement_evaluated",
            world: world_id,
            edition_id: resolution
                .edition_id
                .map_or_else(|| aspect.to_owned(), |e| e.as_str().to_owned()),
            jurisdiction: jurisdiction.as_str().to_owned(),
            topic: topic.as_str().to_owned(),
            verification: aspect.to_owned(),
            digest: outcome
                .evidence()
                .map(|e| e.digest())
                .or(resolution.row_digest)
                .unwrap_or(self.map_digest),
            outcome: outcome_str.to_owned(),
            refusal_code: None,
            exit_code: None,
            fix: outcome.coverage_gap().map(CoverageGap::fix_text),
        });

        Ok(outcome)
    }

    /// Compute a read-only coverage summary for `jurisdiction` as of `as_of` in `world`.
    pub fn jurisdiction_summary(
        &self,
        jurisdiction: &Jurisdiction,
        as_of: CivilDate,
        world: &WorldRef,
        trace: &mut dyn LawTraceSink,
    ) -> Result<CoverageSummary, LawRefusal> {
        if world.kind() == WorldKind::Real {
            return Err(LawRefusal::RealDeploymentClosed {
                detail: "Real deployment is closed (INV-P3)".to_owned(),
            });
        }
        let mut total_rows = 0usize;
        let mut computable_rows = 0usize;
        let mut reserved_rows = 0usize;
        let mut indeterminate_rows = 0usize;
        let mut gap_reasons = Vec::new();

        for key in self.rows.keys() {
            if &key.jurisdiction != jurisdiction {
                continue;
            }
            total_rows += 1;
            let res = self.resolve_aspect(
                &key.jurisdiction,
                &key.topic,
                &key.aspect,
                as_of,
                world,
                trace,
            )?;
            match res.aspect {
                RuleAspect::Computable { .. } => computable_rows += 1,
                RuleAspect::Reserved { .. } => reserved_rows += 1,
                RuleAspect::Indeterminate { reason } => {
                    indeterminate_rows += 1;
                    gap_reasons.push(format!("{}:{}", key.aspect, coverage_gap_code(&reason)));
                }
            }
        }

        if total_rows == 0 {
            gap_reasons.push("JurisdictionUnsupported".to_owned());
        }

        Ok(CoverageSummary {
            jurisdiction: jurisdiction.clone(),
            as_of,
            world_kind: world.kind(),
            total_rows,
            computable_rows,
            reserved_rows,
            indeterminate_rows,
            gap_reasons,
            map_digest: self.map_digest,
        })
    }
}

fn verification_label(state: &VerificationState) -> &'static str {
    match state {
        VerificationState::Synthetic => "Synthetic",
        VerificationState::Assumed => "Assumed",
        VerificationState::Unverified { .. } => "Unverified",
        VerificationState::Verified(_) => "Verified",
    }
}

fn rows_to_toml_doc(rows: &BTreeMap<CoverageKey, CoverageRow>) -> TomlDocument {
    let mut root = BTreeMap::new();

    let mut meta = BTreeMap::new();
    meta.insert("edit".to_owned(), TomlValue::Str("generated".to_owned()));
    meta.insert(
        "format".to_owned(),
        TomlValue::Str(FMT_COVERAGE_FORMAT.to_owned()),
    );
    meta.insert("milestone".to_owned(), TomlValue::Str("M0".to_owned()));
    meta.insert("owner".to_owned(), TomlValue::Str("§24.4".to_owned()));
    meta.insert(
        "schema".to_owned(),
        TomlValue::Str(FMT_COVERAGE_SCHEMA.to_owned()),
    );
    root.insert("meta".to_owned(), TomlValue::Table(meta));

    if !rows.is_empty() {
        let mut arr = Vec::with_capacity(rows.len());
        for row in rows.values() {
            let mut t = BTreeMap::new();
            t.insert("id".to_owned(), TomlValue::Str(row.id.clone()));
            t.insert("status".to_owned(), TomlValue::Str("active".to_owned()));
            t.insert("milestone".to_owned(), TomlValue::Str("M0".to_owned()));
            t.insert(
                "jurisdiction".to_owned(),
                TomlValue::Str(row.key.jurisdiction.as_str().to_owned()),
            );
            t.insert(
                "topic".to_owned(),
                TomlValue::Str(row.key.topic.as_str().to_owned()),
            );
            t.insert("aspect".to_owned(), TomlValue::Str(row.key.aspect.clone()));
            t.insert(
                "verification".to_owned(),
                TomlValue::Str(row.verification_label.clone()),
            );

            match &row.aspect_class {
                RuleAspect::Computable { kernel, inputs } => {
                    t.insert(
                        "aspect_kind".to_owned(),
                        TomlValue::Str("Computable".to_owned()),
                    );
                    t.insert(
                        "kernel".to_owned(),
                        TomlValue::Str(kernel.as_str().to_owned()),
                    );
                    t.insert(
                        "inputs".to_owned(),
                        TomlValue::Str(inputs.as_str().to_owned()),
                    );
                }
                RuleAspect::Reserved { reference } => {
                    t.insert(
                        "aspect_kind".to_owned(),
                        TomlValue::Str("Reserved".to_owned()),
                    );
                    t.insert(
                        "reserved_ref".to_owned(),
                        TomlValue::Str(reference.as_str().to_owned()),
                    );
                }
                RuleAspect::Indeterminate { reason } => {
                    t.insert(
                        "aspect_kind".to_owned(),
                        TomlValue::Str("Indeterminate".to_owned()),
                    );
                    t.insert(
                        "gap_reason".to_owned(),
                        TomlValue::Str(coverage_gap_code(reason)),
                    );
                }
            }

            if let Some(ed_id) = &row.edition_id {
                t.insert(
                    "edition_id".to_owned(),
                    TomlValue::Str(ed_id.as_str().to_owned()),
                );
            }
            if let Some(ed_dig) = &row.edition_digest {
                t.insert("edition_digest".to_owned(), TomlValue::Str(ed_dig.to_hex()));
            }
            if let Some(eff) = &row.effective {
                t.insert(
                    "effective_from".to_owned(),
                    TomlValue::Str(eff.from().to_string()),
                );
                if let Some(to) = eff.to() {
                    t.insert("effective_to".to_owned(), TomlValue::Str(to.to_string()));
                }
            }
            if let Some(vt) = &row.verified_to {
                t.insert("verified_to".to_owned(), TomlValue::Str(vt.to_string()));
            }
            if let Some(bk) = &row.basis_kind {
                t.insert("basis_kind".to_owned(), TomlValue::Str(bk.clone()));
            }
            if let Some(pc) = &row.persona_class {
                t.insert("persona".to_owned(), TomlValue::Str(pc.clone()));
            }
            arr.push(TomlValue::Table(t));
        }
        root.insert("row".to_owned(), TomlValue::Array(arr));
    }

    TomlDocument { root }
}

// ============================================================================
// Unit Tests (`unit:fdcare-law::coverage`)
// ============================================================================

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use fdcare_core::acts::HumanId;
    use fdcare_core::ids::WorldInstance;
    use fdcare_core::lift::philox::philox4x32_10;
    use fdcare_core::time::DcInstant;

    use super::*;
    use crate::edition::{NullLawTraceSink, VecLawTraceSink, decode_fmt_edition_1};
    use crate::reserved::{
        RegistryDiffSignature, ReservedRegistryDiff, SignoffRole, approve_registry_diff,
        audit_basis_and_persona_rows, audit_uncl_not_legal_cited,
    };

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .expect("crates/fdcare-law lives two levels under repo root")
            .to_path_buf()
    }

    fn load_live_coverage_map() -> (CoverageMap, EditionSet, ReservedLawRegistry) {
        let root = repo_root();
        let tx_paths = [
            "registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml",
            "registries/editions/US-TX/holding/tx-holding-2026-assumed.toml",
            "registries/editions/US-TX/waiting/tx-waiting-2026-synth.toml",
            "registries/editions/US-TX/signers/tx-signers-2026-synth.toml",
        ];
        let mut decoded_editions = Vec::with_capacity(tx_paths.len());
        for rel in tx_paths {
            let raw = fs::read_to_string(root.join(rel))
                .unwrap_or_else(|e| panic!("read live TX edition {rel}: {e}"));
            let ed = decode_fmt_edition_1(&raw)
                .unwrap_or_else(|e| panic!("decode live TX edition {rel}: {e}"));
            decoded_editions.push(ed);
        }
        let editions = EditionSet::from_editions(decoded_editions).expect("build EditionSet");

        let acts_raw = fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read live reserved_acts.toml");
        let il_raw = fs::read_to_string(root.join("registries/interlocks.toml"))
            .expect("read live interlocks.toml");
        let reserved =
            ReservedLawRegistry::from_toml(&acts_raw, &il_raw).expect("load ReservedLawRegistry");

        let mut sink = NullLawTraceSink;
        let map = CoverageMap::build_from_registries(&editions, &reserved, &mut sink)
            .expect("build live CoverageMap");
        (map, editions, reserved)
    }

    fn sim_world() -> WorldRef {
        WorldRef::new(WorldKind::Sim, WorldInstance::mint("sim-cov-001").unwrap())
    }

    fn shadow_world() -> WorldRef {
        WorldRef::new(
            WorldKind::Shadow,
            WorldInstance::mint("shadow-cov-001").unwrap(),
        )
    }

    fn real_world() -> WorldRef {
        WorldRef::new(
            WorldKind::Real,
            WorldInstance::mint("real-cov-001").unwrap(),
        )
    }

    fn date_mid_2026() -> CivilDate {
        CivilDate::new(2026, 6, 15).unwrap()
    }

    fn sample_evidence() -> EvidenceRef {
        EvidenceRef::new(Digest32::blake3(b"kat-dc-08-verified-evidence")).unwrap()
    }

    #[test]
    fn deleted_row_is_indeterminate() {
        let (map, _, _) = load_live_coverage_map();
        let tx = Jurisdiction::parse("US-TX").unwrap();
        let preneed = LawTopic::parse("preneed").unwrap();
        let reserved_topic = LawTopic::parse(RESERVED_ACTS_TOPIC).unwrap();
        let world = sim_world();
        let date = date_mid_2026();
        let ev = sample_evidence();
        let mut trace = VecLawTraceSink::new();

        // 1. Live Computable row passes in Sim with evidence -> Met.
        let present = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                Some(ev),
                &mut trace,
            )
            .expect("present computable row");
        assert!(present.is_met());

        // 2. Planted missing row: delete the Computable row -> MUST resolve Indeterminate (never Met/NotMet!).
        let key = CoverageKey::new(
            tx.clone(),
            preneed.clone(),
            "preneed_retention_deposit_cancellation",
        )
        .unwrap();
        let pruned = map.without_row(&key);
        let res = pruned
            .resolve_aspect(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                &mut trace,
            )
            .expect("resolve deleted row");
        assert!(res.is_indeterminate());
        assert!(matches!(
            res.coverage_gap(),
            Some(CoverageGap::RowMissing { .. })
        ));
        assert!(res.fix.is_some());

        let outcome = pruned
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                Some(ev),
                &mut trace,
            )
            .expect("evaluate deleted row");
        assert!(outcome.is_indeterminate());
        assert!(!outcome.is_met());
        assert!(!outcome.is_not_met());

        // 3. Delete a Reserved row (`RefundApproved`, present before deletion) -> transitions from
        //    Reserved to Indeterminate (never Met/allowed!).
        let present_res = map
            .resolve_aspect(
                &tx,
                &reserved_topic,
                "RefundApproved",
                date,
                &world,
                &mut trace,
            )
            .expect("present reserved row");
        assert!(present_res.is_reserved());
        let res_key =
            CoverageKey::new(Jurisdiction::Any, reserved_topic.clone(), "RefundApproved").unwrap();
        let pruned_res = map.without_row(&res_key);
        let del_res = pruned_res
            .resolve_aspect(
                &tx,
                &reserved_topic,
                "RefundApproved",
                date,
                &world,
                &mut trace,
            )
            .expect("resolve deleted reserved row");
        assert!(del_res.is_indeterminate());
        let del_outcome = pruned_res
            .evaluate_requirement(
                &tx,
                &reserved_topic,
                "RefundApproved",
                date,
                &world,
                Some(true),
                Some(ev),
                &mut trace,
            )
            .expect("evaluate deleted reserved row");
        assert!(del_outcome.is_indeterminate());
        assert!(!del_outcome.is_met());
    }

    #[test]
    fn any_row_subset_deleted_never_met() {
        let (map, _, _) = load_live_coverage_map();
        let all_keys = map.keys();
        assert!(
            all_keys.len() >= 65,
            "real registry coverage map must have >= 65 rows (15 US-TX aspects across 4 editions + 50 reserved acts), got {}",
            all_keys.len()
        );

        let world = sim_world();
        let shadow = shadow_world();
        let date = date_mid_2026();
        let ev = sample_evidence();
        let mut sink = NullLawTraceSink;

        // Deterministic Philox4x32-10 property test over 2,000 random deletion subsets of the REAL
        // registry coverage map: for every deleted key, even with `predicate_passed = Some(true)`
        // and a valid non-zero `EvidenceRef`, `evaluate_requirement` NEVER yields `Met` or `NotMet`!
        let key_pair = [0x4644_4334u32, 0x0048_0001u32];
        for trial in 0u32..2_000u32 {
            let mut deleted = BTreeSet::new();
            // Vary deletion density across trials (single-row, sparse, half, dense, full-map).
            let mode = trial % 5;
            match mode {
                0 => {
                    let word = philox4x32_10([trial, 0, 0, 0], key_pair)[0] as usize;
                    deleted.insert(all_keys[word % all_keys.len()].clone());
                }
                4 if trial < 20 => {
                    // Full-map deletion check.
                    deleted.extend(all_keys.iter().cloned());
                }
                _ => {
                    let threshold: u32 = match mode {
                        1 => u32::MAX / 4,       // ~25% deleted
                        2 => u32::MAX / 2,       // ~50% deleted
                        _ => (u32::MAX / 4) * 3, // ~75% deleted
                    };
                    for (idx, k) in all_keys.iter().enumerate() {
                        let block = philox4x32_10([trial, (idx / 4) as u32, mode, 0], key_pair);
                        if block[idx % 4] < threshold {
                            deleted.insert(k.clone());
                        }
                    }
                    if deleted.is_empty() {
                        let pick = (trial as usize) % all_keys.len();
                        deleted.insert(all_keys[pick].clone());
                    }
                }
            }

            let pruned = map.without_rows(&deleted);
            for k in &deleted {
                for w in [&world, &shadow] {
                    let outcome = pruned
                        .evaluate_requirement(
                            &k.jurisdiction,
                            &k.topic,
                            &k.aspect,
                            date,
                            w,
                            Some(true),
                            Some(ev),
                            &mut sink,
                        )
                        .expect("evaluation on deleted key must succeed as Indeterminate");
                    assert!(
                        outcome.is_indeterminate(),
                        "trial={trial} deleted key {} in {:?} MUST be Indeterminate, got {outcome:?}",
                        k.canonical_row_id(),
                        w.kind()
                    );
                    assert!(
                        !outcome.is_met() && !outcome.is_not_met(),
                        "deleted key {} MUST never yield Met or NotMet",
                        k.canonical_row_id()
                    );
                }

                // For every statutory law row deleted, resolve_aspect itself MUST be Indeterminate.
                if k.topic.as_str() != RESERVED_ACTS_TOPIC {
                    let res = pruned
                        .resolve_aspect(
                            &k.jurisdiction,
                            &k.topic,
                            &k.aspect,
                            date,
                            &world,
                            &mut sink,
                        )
                        .expect("resolve deleted statutory row");
                    assert!(
                        res.is_indeterminate(),
                        "deleted statutory row {} must resolve Indeterminate, got {res:?}",
                        k.canonical_row_id()
                    );
                }
            }
        }

        // Also test full-topic and full-jurisdiction deletions explicitly.
        let tx = Jurisdiction::parse("US-TX").unwrap();
        let preneed = LawTopic::parse("preneed").unwrap();
        let no_topic = map.without_topic(&tx, &preneed);
        let topic_out = no_topic
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                Some(ev),
                &mut sink,
            )
            .expect("missing topic");
        assert!(topic_out.is_indeterminate());

        let no_tx = map.without_jurisdiction(&tx);
        let jur_out = no_tx
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                Some(ev),
                &mut sink,
            )
            .expect("missing jurisdiction");
        assert_eq!(
            jur_out.coverage_gap(),
            Some(&CoverageGap::JurisdictionUnsupported)
        );
    }

    #[test]
    fn req_outcome_met_requires_evidence() {
        let (map, _, _) = load_live_coverage_map();
        let tx = Jurisdiction::parse("US-TX").unwrap();
        let preneed = LawTopic::parse("preneed").unwrap();
        let world = sim_world();
        let date = date_mid_2026();
        let mut sink = NullLawTraceSink;

        // 1. Direct constructor: Met without EvidenceRef -> refused 205.
        let err_none = ReqOutcome::met(None).expect_err("Met without EvidenceRef must refuse 205");
        assert_eq!(err_none.code(), 205);
        assert_eq!(err_none.exit_code(), 3);

        // 2. Direct constructor: all-zero Digest32 sentinel -> refused 205.
        let err_zero = ReqOutcome::met(Some(EvidenceRef(Digest32::from_bytes([0u8; 32]))))
            .expect_err("Met with all-zero EvidenceRef must refuse 205");
        assert_eq!(err_zero.code(), 205);
        assert_eq!(err_zero.exit_code(), 3);

        // 3. Through CoverageMap::evaluate_requirement on a live Computable row:
        let eval_none = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                None,
                &mut sink,
            )
            .expect_err("evaluate_requirement(Some(true), None) must refuse 205");
        assert_eq!(eval_none.code(), 205);

        let eval_zero = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                Some(EvidenceRef(Digest32::from_bytes([0u8; 32]))),
                &mut sink,
            )
            .expect_err("evaluate_requirement(Some(true), ZERO) must refuse 205");
        assert_eq!(eval_zero.code(), 205);

        // 4. With real non-zero EvidenceRef -> Met carrying the exact evidence digest.
        let ev = sample_evidence();
        let met = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date,
                &world,
                Some(true),
                Some(ev),
                &mut sink,
            )
            .expect("valid EvidenceRef yields Met");
        assert!(met.is_met());
        assert_eq!(met.evidence(), Some(ev));
    }

    #[test]
    fn unknown_jurisdiction_indeterminate_with_reason() {
        let (map, _, _) = load_live_coverage_map();
        let preneed = LawTopic::parse("preneed").unwrap();
        let world = sim_world();
        let date = date_mid_2026();
        let ev = sample_evidence();
        let mut trace = VecLawTraceSink::new();

        for code in ["US-WY", "US-AK", "CA-QC"] {
            let jur = Jurisdiction::parse(code).unwrap();
            let res = map
                .resolve_aspect(
                    &jur,
                    &preneed,
                    "preneed_retention_deposit_cancellation",
                    date,
                    &world,
                    &mut trace,
                )
                .expect("unknown jurisdiction resolves Indeterminate");
            assert!(res.is_indeterminate());
            assert_eq!(
                res.coverage_gap(),
                Some(&CoverageGap::JurisdictionUnsupported)
            );
            let fix = res.fix.as_deref().expect("actionable fix text required");
            assert!(
                fix.contains("coverage map"),
                "fix text for unknown jurisdiction '{code}' must mention coverage map: {fix}"
            );

            let out = map
                .evaluate_requirement(
                    &jur,
                    &preneed,
                    "preneed_retention_deposit_cancellation",
                    date,
                    &world,
                    Some(true),
                    Some(ev),
                    &mut trace,
                )
                .expect("unknown jurisdiction requirement outcome");
            assert!(out.is_indeterminate());
            assert_eq!(
                out.coverage_gap(),
                Some(&CoverageGap::JurisdictionUnsupported)
            );

            // Effect guard refuses 113 JurisdictionUnsupported (exit 3).
            let guard_err = map
                .require_supported_jurisdiction(&jur, &mut trace)
                .expect_err("effect guard must refuse unsupported jurisdiction with 113");
            assert_eq!(guard_err.code(), 113);
            assert_eq!(guard_err.exit_code(), 3);
            assert!(guard_err.fix().contains("coverage map"));
        }
    }

    #[test]
    fn uncl_row_not_cited_as_reserved() {
        let root = repo_root();
        let acts = fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read reserved_acts.toml");
        assert_eq!(audit_uncl_not_legal_cited(&acts).expect("clean C128"), 50);

        let planted = acts
            .replacen(
                "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }",
                "basis = { kind = \"LegalCited\", edition = \"US-TX-PRENEED-2026-SYNTH\" }",
                1,
            )
            .replacen(
                "legal_status = \"Indeterminate\"",
                "legal_status = \"Uncl\"",
                1,
            );
        let errs = audit_uncl_not_legal_cited(&planted)
            .expect_err("UNCL row cited as LegalCited must refuse 526");
        assert_eq!(errs[0].code(), 526);
        assert_eq!(errs[0].exit_code(), 8);
    }

    #[test]
    fn registry_diff_requires_law_lead_and_owner() {
        let root = repo_root();
        let before = fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read reserved_acts.toml");
        let il = fs::read_to_string(root.join("registries/interlocks.toml"))
            .expect("read interlocks.toml");
        let after = before.replacen(
            "persona = \"prompt-careful\"",
            "persona = \"deliberate-careful\"",
            1,
        );
        let diff = ReservedRegistryDiff::compute(&before, &after).expect("compute diff");
        let lead = HumanId::mint(101);
        let owner = HumanId::mint(202);
        let ts = DcInstant::from_micros(1_767_225_600_000_000);
        let mut sink = NullLawTraceSink;

        let lead_sig = RegistryDiffSignature {
            signer: lead,
            role: SignoffRole::LawLead,
            diff_digest: diff.diff_digest,
            signed_at: ts,
        };
        let owner_sig = RegistryDiffSignature {
            signer: owner,
            role: SignoffRole::ReservedActOwner,
            diff_digest: diff.diff_digest,
            signed_at: ts,
        };

        // Single signature refused (317).
        assert_eq!(
            approve_registry_diff(
                diff.clone(),
                &after,
                &il,
                std::slice::from_ref(&lead_sig),
                &mut sink
            )
            .unwrap_err()
            .code(),
            317
        );
        // Same human for both roles refused (318).
        let dup_owner = RegistryDiffSignature {
            signer: lead,
            role: SignoffRole::ReservedActOwner,
            diff_digest: diff.diff_digest,
            signed_at: ts,
        };
        assert_eq!(
            approve_registry_diff(
                diff.clone(),
                &after,
                &il,
                &[lead_sig.clone(), dup_owner],
                &mut sink
            )
            .unwrap_err()
            .code(),
            318
        );
        // Distinct §24 law lead + §27 owner succeeds.
        let approved =
            approve_registry_diff(diff.clone(), &after, &il, &[lead_sig, owner_sig], &mut sink)
                .expect("dual distinct signoff approved");
        assert_eq!(approved.diff().diff_digest, diff.diff_digest);
    }

    #[test]
    fn every_reserved_row_declares_basis_kind_and_persona_class_and_missing_either_fails() {
        let root = repo_root();
        let acts = fs::read_to_string(root.join("registries/reserved_acts.toml"))
            .expect("read reserved_acts.toml");
        assert_eq!(audit_basis_and_persona_rows(&acts).expect("clean rows"), 50);

        let missing_basis = acts.replacen(
            "basis = { kind = \"LegalIndeterminate\", pack = \"default-unverified\" }\n",
            "",
            1,
        );
        assert_eq!(
            audit_basis_and_persona_rows(&missing_basis).unwrap_err()[0].code(),
            526
        );

        let missing_persona = acts.replacen("persona = \"prompt-careful\"\n", "", 1);
        assert_eq!(
            audit_basis_and_persona_rows(&missing_persona).unwrap_err()[0].code(),
            636
        );
    }

    #[test]
    fn coverage_toml_roundtrip_canonical_digest_and_tamper_rejection() {
        let (map, _, _) = load_live_coverage_map();
        let rendered = map.to_canonical_toml();
        let parsed = CoverageMap::from_toml(&rendered).expect("roundtrip parse");
        assert_eq!(parsed, map);
        assert_eq!(parsed.digest(), map.digest());

        // Tampering with any row invalidates [meta].digest -> 526.
        let tampered = rendered.replacen(
            "aspect_kind = \"Computable\"",
            "aspect_kind = \"Indeterminate\"",
            1,
        );
        let err = CoverageMap::from_toml(&tampered)
            .expect_err("tampered coverage TOML must fail digest verification");
        assert_eq!(err.code(), 526);
        assert_eq!(err.exit_code(), 8);

        // Floating-point literal anywhere in coverage TOML -> refused!
        let with_float = format!("{rendered}\nextra_float = 1.5\n");
        assert!(CoverageMap::from_toml(&with_float).is_err());
    }

    #[test]
    fn world_admission_date_bounds_and_structured_trace_logging() {
        let (map, _, _) = load_live_coverage_map();
        let tx = Jurisdiction::parse("US-TX").unwrap();
        let preneed = LawTopic::parse("preneed").unwrap();
        let ev = sample_evidence();
        let mut trace = VecLawTraceSink::new();

        // 1. Real world ALWAYS refuses 325.
        let real_err = map
            .resolve_aspect(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date_mid_2026(),
                &real_world(),
                &mut trace,
            )
            .expect_err("Real world must refuse 325");
        assert_eq!(real_err.code(), 325);
        assert_eq!(real_err.exit_code(), 7);

        // 2. Shadow world degrades Synthetic TX edition to Indeterminate (WorldNotAdmitted).
        let shadow_out = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                date_mid_2026(),
                &shadow_world(),
                Some(true),
                Some(ev),
                &mut trace,
            )
            .expect("Shadow Synthetic degrades to Indeterminate");
        assert!(matches!(
            shadow_out.coverage_gap(),
            Some(CoverageGap::WorldNotAdmitted {
                world: WorldKind::Shadow,
                verification_label: "Synthetic",
                ..
            })
        ));

        // 3. Stale date (past verified_to 2026-12-31) degrades to Indeterminate (EditionStale).
        let stale_out = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_retention_deposit_cancellation",
                CivilDate::new(2027, 2, 1).unwrap(),
                &sim_world(),
                Some(true),
                Some(ev),
                &mut trace,
            )
            .expect("Stale date resolves Indeterminate");
        assert_eq!(stale_out.coverage_gap(), Some(&CoverageGap::EditionStale));

        // 4. L2 Reserved aspect on TX preneed (`preneed_refund_approval`) NEVER yields Met.
        let res_out = map
            .evaluate_requirement(
                &tx,
                &preneed,
                "preneed_refund_approval",
                date_mid_2026(),
                &sim_world(),
                Some(true),
                Some(ev),
                &mut trace,
            )
            .expect("Reserved aspect resolves Indeterminate(ReservedActRequired)");
        assert!(matches!(
            res_out.coverage_gap(),
            Some(CoverageGap::ReservedActRequired { act_id }) if act_id == "RefundApproved"
        ));

        // 5. Jurisdiction summary counts TX rows accurately in Sim and Shadow.
        let sim_sum = map
            .jurisdiction_summary(&tx, date_mid_2026(), &sim_world(), &mut trace)
            .expect("Sim summary");
        assert!(sim_sum.total_rows >= 4);
        assert_eq!(sim_sum.computable_rows, 1);
        assert!(sim_sum.reserved_rows >= 2);
        assert!(sim_sum.indeterminate_rows >= 1);

        let shadow_sum = map
            .jurisdiction_summary(&tx, date_mid_2026(), &shadow_world(), &mut trace)
            .expect("Shadow summary");
        assert_eq!(shadow_sum.computable_rows, 0);
        assert!(shadow_sum.indeterminate_rows >= 2);

        // 6. Structured trace events carry ids and digests with zero PII.
        assert!(trace.events.len() >= 8);
        for (i, ev_rec) in trace.events.iter().enumerate() {
            let line = ev_rec.to_jsonl(i, "unit:fdcare-law::coverage", "coverage-check");
            assert!(line.contains("\"schema_version\":1"));
            assert!(line.contains("\"step\":"));
            assert!(line.contains("\"digest\":"));
        }
    }
}
