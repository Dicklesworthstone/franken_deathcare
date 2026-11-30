//! Feature parity checker (`xtask check-features`, `GATE-AS-RUN-01`, `e2e:check-features`;
//! plan §29.4, §29.6, §29.8–§29.9, ADR-SUB-02, P-3, E104; BD-021).
//!
//! # Why
//!
//! Cargo unifies features within one build, so a test or lab build with a different `asupersync`
//! feature set than production would be testing another runtime (`P-3`, `E104`). `GATE-AS-RUN-01`
//! requires proving that the resolved `asupersync` feature set for:
//! 1. **(a) Production `fdcare` build** (`fdcare-cli` bin `fdcare`, normal + build edges only),
//! 2. **(b) Lab harness bin** (`fdcare-runtime` bin `fdcare-lab`, normal + build edges + bin
//!    `required-features`), and
//! 3. **(c) `cargo test` for every workspace member** (normal + build + dev edges and transitive
//!    feature unification across the entire workspace)
//!
//! are all **equal** to exactly ADR-SUB-02's `{slim-runtime-profile, process}` with
//! `default-features = false`, contain none of the forbidden features (`sqlite`, `kafka`,
//! `benchmark-adapters`, `proc-macros`, `test-internals`), keep the `ingest` closure isolated
//! (never unifying any `fsqlite`-carried `0.6.2` into `main`), and contain zero `--all-features`
//! invocations in scripts or CI workflows.
//!
//! Any divergence or policy breach refuses with **`FDCARE-REF-512` (`BannedDependency`, exit `8`,
//! fix: `its airlock row`)** printing the exact per-profile set difference.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use fdcare_core::lift::hash::Blake3;

use crate::e2e::log::{JsonValue, parse_json};
use crate::stack::{
    FORBIDDEN_ASUPERSYNC_FEATURES, REQUIRED_ASUPERSYNC_FEATURES, StackLock,
    check_ci_script_for_all_features,
};
use crate::toml_lite::{self, Value};

/// Canonical schema identifier for `GATE-AS-RUN-01` feature-parity receipts.
pub const FEATURE_PARITY_RECEIPT_SCHEMA: &str = "fdcare.feature_parity_receipt/1";

/// Domain separator for canonical `asupersync` feature-set BLAKE3 digests.
const FEATURE_SET_DIGEST_DOMAIN: &[u8] = b"FDCARE-GATE-AS-RUN-01-FEATURE-SET-V1\0";

/// Domain separator for canonical `FeatureParityReceipt` BLAKE3 digests.
const FEATURE_RECEIPT_DIGEST_DOMAIN: &[u8] = b"FDCARE-GATE-AS-RUN-01-RECEIPT-V1\0";

/// All supported planted-divergence self-test cases for `xtask check-features --planted <case>`.
pub const PLANTED_FEATURE_CASES: &[&str] = &[
    "dev-dep-test-internals",
    "transitive-proc-macros",
    "lab-extra-feature",
    "prod-missing-process",
    "all-features-script",
    "default-features-enabled",
];

static SCRATCH_COUNTER: AtomicU64 = AtomicU64::new(0);

// ============================================================================
// Core Types & Per-Profile Diffs
// ============================================================================

/// The three build profiles audited for `asupersync` feature parity (`GATE-AS-RUN-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BuildProfile {
    ProductionFdcare,
    LabHarness,
    CargoTestWorkspace,
}

impl BuildProfile {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProductionFdcare => "production",
            Self::LabHarness => "lab",
            Self::CargoTestWorkspace => "cargo_test",
        }
    }
}

impl fmt::Display for BuildProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Dependency edge kind parsed from `cargo metadata --format-version 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DepKind {
    Normal,
    Dev,
    Build,
}

impl DepKind {
    #[must_use]
    pub fn from_metadata_str(raw: Option<&str>) -> Self {
        match raw {
            Some("dev") => Self::Dev,
            Some("build") => Self::Build,
            _ => Self::Normal,
        }
    }
}

/// One declared dependency edge in a package from `cargo metadata`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataDep {
    pub name: String,
    pub req: Option<String>,
    pub rename: Option<String>,
    pub kind: DepKind,
    pub uses_default_features: bool,
    pub features: Vec<String>,
    pub optional: bool,
}

impl MetadataDep {
    /// Name used inside `[features]` activation strings (`rename` if set, else `name`).
    #[must_use]
    pub fn key_name(&self) -> &str {
        self.rename.as_deref().unwrap_or(self.name.as_str())
    }
}

/// One target (`lib`, `bin`, `test`, ...) from `cargo metadata`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataTarget {
    pub name: String,
    pub kinds: Vec<String>,
    pub required_features: Vec<String>,
}

/// One package node parsed from `cargo metadata --format-version 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataPackage {
    pub id: String,
    pub name: String,
    pub version: String,
    pub is_workspace_member: bool,
    pub features: BTreeMap<String, Vec<String>>,
    pub targets: Vec<MetadataTarget>,
    pub dependencies: Vec<MetadataDep>,
}

/// Parsed `cargo metadata --format-version 1` feature graph (plus optional resolved node map).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataFeatureGraph {
    pub packages: Vec<MetadataPackage>,
    /// Optional resolved features from `resolve.nodes` (present in full `cargo metadata`).
    pub resolved_node_features: BTreeMap<String, BTreeSet<String>>,
    /// Package ids belonging to the workspace.
    pub workspace_members: BTreeSet<String>,
}

/// Resolved `asupersync` feature set for one [`BuildProfile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileFeatureSet {
    pub profile: BuildProfile,
    pub features: BTreeSet<String>,
    pub default_features_enabled: bool,
    pub reached_asupersync_versions: BTreeSet<String>,
    /// BLAKE3 digest over the canonical sorted feature set.
    pub digest: String,
}

impl ProfileFeatureSet {
    #[must_use]
    pub fn new(
        profile: BuildProfile,
        features: BTreeSet<String>,
        default_features_enabled: bool,
        reached_asupersync_versions: BTreeSet<String>,
    ) -> Self {
        let digest = compute_feature_set_digest(&features, default_features_enabled);
        Self {
            profile,
            features,
            default_features_enabled,
            reached_asupersync_versions,
            digest,
        }
    }

    /// Compute the exact set difference of this profile against the ADR-SUB-02 target set.
    #[must_use]
    pub fn diff_against_expected(&self, expected: &BTreeSet<String>) -> ProfileFeatureDiff {
        let missing: Vec<String> = expected.difference(&self.features).cloned().collect();
        let extra: Vec<String> = self.features.difference(expected).cloned().collect();
        let forbidden: Vec<String> = self
            .features
            .iter()
            .filter(|f| FORBIDDEN_ASUPERSYNC_FEATURES.contains(&f.as_str()))
            .cloned()
            .collect();
        ProfileFeatureDiff {
            profile: self.profile,
            resolved: self.features.iter().cloned().collect(),
            missing,
            extra,
            forbidden,
            default_features_enabled: self.default_features_enabled,
        }
    }
}

/// Actionable per-profile feature difference reported on `512 BannedDependency`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileFeatureDiff {
    pub profile: BuildProfile,
    pub resolved: Vec<String>,
    pub missing: Vec<String>,
    pub extra: Vec<String>,
    pub forbidden: Vec<String>,
    pub default_features_enabled: bool,
}

impl ProfileFeatureDiff {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty()
            && self.extra.is_empty()
            && self.forbidden.is_empty()
            && !self.default_features_enabled
    }

    #[must_use]
    pub fn summary_line(&self) -> String {
        format!(
            "{}(resolved=[{}], missing=[{}], extra=[{}], forbidden=[{}], default_features={})",
            self.profile.as_str(),
            self.resolved.join(","),
            self.missing.join(","),
            self.extra.join(","),
            self.forbidden.join(","),
            self.default_features_enabled,
        )
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"profile\":\"{}\",\"resolved\":{},\"missing\":{},\"extra\":{},\"forbidden\":{},\"default_features_enabled\":{}}}",
            self.profile.as_str(),
            json_string_array(&self.resolved),
            json_string_array(&self.missing),
            json_string_array(&self.extra),
            json_string_array(&self.forbidden),
            self.default_features_enabled,
        )
    }
}

/// Structured refusal returned by `xtask check-features` (`FDCARE-REF-512`, exit `8`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureParityFailure {
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub rule: &'static str,
    pub detail: String,
    pub profile_diffs: Vec<ProfileFeatureDiff>,
}

impl FeatureParityFailure {
    #[must_use]
    pub fn banned_512(
        rule: &'static str,
        detail: String,
        profile_diffs: Vec<ProfileFeatureDiff>,
    ) -> Self {
        Self {
            refusal_code: "FDCARE-REF-512",
            exit_code: 8,
            fix: "its airlock row (align asupersync features to slim-runtime-profile + process with default-features = false)",
            rule,
            detail,
            profile_diffs,
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        let diffs: Vec<String> = self
            .profile_diffs
            .iter()
            .map(ProfileFeatureDiff::to_json)
            .collect();
        format!(
            "{{\"refusal_code\":\"{}\",\"exit_code\":{},\"rule\":\"{}\",\"fix\":\"{}\",\"detail\":\"{}\",\"profile_diffs\":[{}]}}",
            self.refusal_code,
            self.exit_code,
            escape_json(self.rule),
            escape_json(self.fix),
            escape_json(&self.detail),
            diffs.join(","),
        )
    }
}

impl fmt::Display for FeatureParityFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] (exit {}): {} [fix: {}]",
            self.refusal_code, self.rule, self.exit_code, self.detail, self.fix
        )?;
        for diff in &self.profile_diffs {
            if !diff.is_clean() {
                write!(f, " | {}", diff.summary_line())?;
            }
        }
        Ok(())
    }
}

/// Structured non-PII trace event emitted at each `xtask check-features` decision point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureTraceEvent {
    pub event: &'static str,
    pub profile: Option<&'static str>,
    pub digest: Option<String>,
    pub refusal_code: Option<&'static str>,
    pub detail: String,
}

impl FeatureTraceEvent {
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let prof = match self.profile {
            Some(p) => format!("\"{p}\""),
            None => "null".to_owned(),
        };
        let dig = match &self.digest {
            Some(d) => format!("\"{}\"", escape_json(d)),
            None => "null".to_owned(),
        };
        let code = match self.refusal_code {
            Some(c) => format!("\"{c}\""),
            None => "null".to_owned(),
        };
        format!(
            "{{\"event\":\"{}\",\"profile\":{prof},\"digest\":{dig},\"refusal_code\":{code},\"detail\":\"{}\"}}",
            escape_json(self.event),
            escape_json(&self.detail),
        )
    }
}

/// Deterministic `GATE-AS-RUN-01` feature-parity receipt produced by `xtask check-features`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureParityReceipt {
    pub schema: &'static str,
    pub gate: &'static str,
    pub clause: &'static str,
    pub command: &'static str,
    pub toolchain: String,
    pub asupersync_version: String,
    pub asupersync_checksum: String,
    pub expected_features: Vec<String>,
    pub production: ProfileFeatureSet,
    pub lab: ProfileFeatureSet,
    pub cargo_test: ProfileFeatureSet,
    pub all_three_equal: bool,
    pub unified_feature_set_digest: String,
    pub ingest_closure_isolated: bool,
    pub ingest_asupersync_versions: Vec<String>,
    pub ci_scripts_checked: usize,
    pub all_features_hits: usize,
    pub resolution_mode: String,
    /// Canonical BLAKE3 digest over the semantic parity fields (byte-identical across re-runs).
    pub receipt_digest: String,
    pub trace: Vec<FeatureTraceEvent>,
}

impl FeatureParityReceipt {
    /// Render deterministic JSON output (RFC 8259, zero PII, zero volatile timestamps).
    #[must_use]
    pub fn to_json(&self) -> String {
        let prod_vec: Vec<String> = self.production.features.iter().cloned().collect();
        let lab_vec: Vec<String> = self.lab.features.iter().cloned().collect();
        let test_vec: Vec<String> = self.cargo_test.features.iter().cloned().collect();
        let trace_vec: Vec<String> = self.trace.iter().map(FeatureTraceEvent::to_jsonl).collect();
        format!(
            "{{\"ok\":true,\"schema\":\"{}\",\"gate\":\"{}\",\"clause\":\"{}\",\"command\":\"{}\",\"toolchain\":\"{}\",\"asupersync_version\":\"{}\",\"asupersync_checksum\":\"{}\",\"expected_features\":{},\"default_features\":false,\"profiles\":{{\"production\":{{\"features\":{},\"default_features_enabled\":{},\"digest\":\"{}\"}},\"lab\":{{\"features\":{},\"default_features_enabled\":{},\"digest\":\"{}\"}},\"cargo_test\":{{\"features\":{},\"default_features_enabled\":{},\"digest\":\"{}\"}}}},\"all_three_equal\":{},\"unified_feature_set_digest\":\"{}\",\"ingest_closure_isolated\":{},\"ingest_asupersync_versions\":{},\"ci_scripts_checked\":{},\"all_features_hits\":{},\"resolution_mode\":\"{}\",\"receipt_digest\":\"{}\",\"trace\":[{}]}}",
            self.schema,
            self.gate,
            self.clause,
            self.command,
            escape_json(&self.toolchain),
            escape_json(&self.asupersync_version),
            escape_json(&self.asupersync_checksum),
            json_string_array(&self.expected_features),
            json_string_array(&prod_vec),
            self.production.default_features_enabled,
            self.production.digest,
            json_string_array(&lab_vec),
            self.lab.default_features_enabled,
            self.lab.digest,
            json_string_array(&test_vec),
            self.cargo_test.default_features_enabled,
            self.cargo_test.digest,
            self.all_three_equal,
            self.unified_feature_set_digest,
            self.ingest_closure_isolated,
            json_string_array(&self.ingest_asupersync_versions),
            self.ci_scripts_checked,
            self.all_features_hits,
            escape_json(&self.resolution_mode),
            self.receipt_digest,
            trace_vec.join(","),
        )
    }
}

/// Deterministic metadata supplied alongside a parsed `cargo metadata` feature graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureCheckContext {
    pub toolchain: String,
    pub asupersync_version: String,
    pub asupersync_checksum: String,
    pub ingest_closure_isolated: bool,
    pub ingest_asupersync_versions: Vec<String>,
    pub ci_scripts: Vec<(String, String)>,
    pub resolution_mode: String,
}

// ============================================================================
// Pure `cargo metadata` Parser & Cargo Feature-Graph Unification Engine
// ============================================================================

/// Compute the deterministic BLAKE3 digest of one resolved feature set (ignores order & duplicates).
#[must_use]
pub fn compute_feature_set_digest(
    features: &BTreeSet<String>,
    default_features_enabled: bool,
) -> String {
    let mut h = Blake3::new();
    h.update(FEATURE_SET_DIGEST_DOMAIN);
    h.update(&[u8::from(default_features_enabled)]);
    h.update(&(features.len() as u64).to_le_bytes());
    for f in features {
        h.update(&(f.len() as u32).to_le_bytes());
        h.update(f.as_bytes());
    }
    Digest32::from_bytes(h.finalize().0).to_hex()
}

/// Expected canonical ADR-SUB-02 `asupersync` feature set (`{process, slim-runtime-profile}`).
#[must_use]
pub fn expected_adr_sub_02_features() -> BTreeSet<String> {
    REQUIRED_ASUPERSYNC_FEATURES
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

/// Parse a `cargo metadata --format-version 1` JSON document (full or `--no-deps`) into a
/// [`MetadataFeatureGraph`].
pub fn parse_cargo_metadata_json(
    metadata_json: &str,
) -> Result<MetadataFeatureGraph, FeatureParityFailure> {
    let root = parse_json(metadata_json).map_err(|e| {
        FeatureParityFailure::banned_512(
            "features.metadata.parse",
            format!("invalid cargo metadata JSON: {e}"),
            Vec::new(),
        )
    })?;
    let Some(root_obj) = root.as_object() else {
        return Err(FeatureParityFailure::banned_512(
            "features.metadata.parse",
            "cargo metadata root is not a JSON object".to_owned(),
            Vec::new(),
        ));
    };

    let packages_arr = root_obj
        .get("packages")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            FeatureParityFailure::banned_512(
                "features.metadata.parse",
                "cargo metadata JSON missing 'packages' array".to_owned(),
                Vec::new(),
            )
        })?;

    let workspace_members: BTreeSet<String> = root_obj
        .get("workspace_members")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(JsonValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut packages = Vec::with_capacity(packages_arr.len());
    for pkg in packages_arr {
        let Some(pobj) = pkg.as_object() else {
            continue;
        };
        let id = pobj
            .get("id")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let name = pobj
            .get("name")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let version = pobj
            .get("version")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let is_workspace_member = workspace_members.contains(&id)
            || (workspace_members.is_empty() && (name.starts_with("fdcare-") || name == "xtask"));

        let mut features = BTreeMap::new();
        if let Some(fmap) = pobj.get("features").and_then(JsonValue::as_object) {
            for (k, v) in fmap {
                let vals: Vec<String> = v
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(JsonValue::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                features.insert(k.clone(), vals);
            }
        }

        let mut targets = Vec::new();
        if let Some(tarr) = pobj.get("targets").and_then(JsonValue::as_array) {
            for t in tarr {
                let Some(tobj) = t.as_object() else {
                    continue;
                };
                let tname = tobj
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_owned();
                let kinds = tobj
                    .get("kind")
                    .and_then(JsonValue::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(JsonValue::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let required_features = tobj
                    .get("required-features")
                    .and_then(JsonValue::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(JsonValue::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                targets.push(MetadataTarget {
                    name: tname,
                    kinds,
                    required_features,
                });
            }
        }

        let mut dependencies = Vec::new();
        if let Some(darr) = pobj.get("dependencies").and_then(JsonValue::as_array) {
            for dep in darr {
                let Some(dobj) = dep.as_object() else {
                    continue;
                };
                let dname = dobj
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_owned();
                let req = dobj
                    .get("req")
                    .and_then(JsonValue::as_str)
                    .map(str::to_owned);
                let rename = dobj
                    .get("rename")
                    .and_then(JsonValue::as_str)
                    .map(str::to_owned);
                let kind = DepKind::from_metadata_str(dobj.get("kind").and_then(JsonValue::as_str));
                let uses_default_features = dobj
                    .get("uses_default_features")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(true);
                let optional = dobj
                    .get("optional")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                let dfeats = dobj
                    .get("features")
                    .and_then(JsonValue::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(JsonValue::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                dependencies.push(MetadataDep {
                    name: dname,
                    req,
                    rename,
                    kind,
                    uses_default_features,
                    features: dfeats,
                    optional,
                });
            }
        }

        packages.push(MetadataPackage {
            id,
            name,
            version,
            is_workspace_member,
            features,
            targets,
            dependencies,
        });
    }

    let mut resolved_node_features = BTreeMap::new();
    if let Some(nodes) = root_obj
        .get("resolve")
        .and_then(JsonValue::as_object)
        .and_then(|r| r.get("nodes"))
        .and_then(JsonValue::as_array)
    {
        for node in nodes {
            let Some(nobj) = node.as_object() else {
                continue;
            };
            let id = nobj
                .get("id")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_owned();
            let feats: BTreeSet<String> = nobj
                .get("features")
                .and_then(JsonValue::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(JsonValue::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            if !id.is_empty() {
                resolved_node_features.insert(id, feats);
            }
        }
    }

    Ok(MetadataFeatureGraph {
        packages,
        resolved_node_features,
        workspace_members,
    })
}

/// Resolve the exact unified `asupersync` feature set for one [`BuildProfile`] directly from
/// a parsed [`MetadataFeatureGraph`].
///
/// Implements Cargo Resolver v2 feature propagation:
/// - `ProductionFdcare`: rooted at `fdcare-cli` (`bin "fdcare"`), traversing `Normal` + `Build`
///   edges only (never `Dev`).
/// - `LabHarness`: rooted at `fdcare-runtime` (`bin "fdcare-lab"` including its
///   `required-features`), traversing `Normal` + `Build` edges only (never `Dev`).
/// - `CargoTestWorkspace`: rooted at EVERY workspace member, traversing `Normal`, `Build`, and
///   `Dev` edges of workspace members plus transitive `Normal`/`Build` edges of every reached
///   dependency, and merging any full `cargo metadata` `resolve.nodes` features on `asupersync`.
#[must_use]
pub fn resolve_asupersync_features_for_profile(
    graph: &MetadataFeatureGraph,
    profile: BuildProfile,
) -> ProfileFeatureSet {
    // Map package name -> indices in `graph.packages` (supports multiple versions if planted).
    let mut name_to_indices: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (idx, pkg) in graph.packages.iter().enumerate() {
        name_to_indices
            .entry(pkg.name.as_str())
            .or_default()
            .push(idx);
    }

    // Active packages and active features per package index.
    let mut active_pkgs: BTreeSet<usize> = BTreeSet::new();
    let mut active_feats: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    // Optional dependency keys enabled on a package index (`(pkg_idx, dep_key)`).
    let mut enabled_opt_deps: BTreeSet<(usize, String)> = BTreeSet::new();
    // Deferred weak dep feature activations (`dep?/feat`) waiting for `dep` to become active.
    let mut weak_dep_feats: Vec<(usize, String, String)> = Vec::new();
    // Accumulated `asupersync` feature set and default-features flag.
    let mut as_features: BTreeSet<String> = BTreeSet::new();
    let mut as_default_enabled = false;
    let mut as_versions: BTreeSet<String> = BTreeSet::new();

    let mut pkg_queue: VecDeque<usize> = VecDeque::new();
    let mut feat_queue: VecDeque<(usize, String)> = VecDeque::new();

    let enqueue_pkg = |idx: usize,
                       active_pkgs: &mut BTreeSet<usize>,
                       pkg_queue: &mut VecDeque<usize>,
                       active_feats: &mut BTreeMap<usize, BTreeSet<String>>,
                       feat_queue: &mut VecDeque<(usize, String)>,
                       packages: &[MetadataPackage]| {
        if active_pkgs.insert(idx) {
            pkg_queue.push_back(idx);
            if packages[idx].features.contains_key("default")
                && active_feats
                    .entry(idx)
                    .or_default()
                    .insert("default".to_owned())
            {
                feat_queue.push_back((idx, "default".to_owned()));
            }
        }
    };

    // Seed roots per profile.
    match profile {
        BuildProfile::ProductionFdcare => {
            if let Some(indices) = name_to_indices.get("fdcare-cli") {
                for &idx in indices {
                    enqueue_pkg(
                        idx,
                        &mut active_pkgs,
                        &mut pkg_queue,
                        &mut active_feats,
                        &mut feat_queue,
                        &graph.packages,
                    );
                    for t in &graph.packages[idx].targets {
                        if t.name == "fdcare" && t.kinds.iter().any(|k| k == "bin") {
                            for rf in &t.required_features {
                                if active_feats.entry(idx).or_default().insert(rf.clone()) {
                                    feat_queue.push_back((idx, rf.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
        BuildProfile::LabHarness => {
            if let Some(indices) = name_to_indices.get("fdcare-runtime") {
                for &idx in indices {
                    enqueue_pkg(
                        idx,
                        &mut active_pkgs,
                        &mut pkg_queue,
                        &mut active_feats,
                        &mut feat_queue,
                        &graph.packages,
                    );
                    for t in &graph.packages[idx].targets {
                        if t.name == "fdcare-lab" && t.kinds.iter().any(|k| k == "bin") {
                            for rf in &t.required_features {
                                if active_feats.entry(idx).or_default().insert(rf.clone()) {
                                    feat_queue.push_back((idx, rf.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
        BuildProfile::CargoTestWorkspace => {
            for (idx, pkg) in graph.packages.iter().enumerate() {
                if pkg.is_workspace_member {
                    enqueue_pkg(
                        idx,
                        &mut active_pkgs,
                        &mut pkg_queue,
                        &mut active_feats,
                        &mut feat_queue,
                        &graph.packages,
                    );
                    for t in &pkg.targets {
                        if t.kinds
                            .iter()
                            .any(|k| k == "bin" || k == "lib" || k == "test")
                        {
                            for rf in &t.required_features {
                                if active_feats.entry(idx).or_default().insert(rf.clone()) {
                                    feat_queue.push_back((idx, rf.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Track already-processed dependency edges `(pkg_idx, dep_idx)`.
    let mut processed_edges: BTreeSet<(usize, usize)> = BTreeSet::new();

    // Fixed-point propagation across packages, dependency edges, and `[features]` activations.
    loop {
        let mut progressed = false;

        // 1. Expand active packages' non-optional (or newly enabled optional) dependencies.
        while let Some(pkg_idx) = pkg_queue.pop_front() {
            progressed = true;
            let pkg = &graph.packages[pkg_idx];
            if pkg.name == "asupersync" {
                as_versions.insert(pkg.version.clone());
            }
            for (dep_idx, dep) in pkg.dependencies.iter().enumerate() {
                let kind_allowed = match dep.kind {
                    DepKind::Normal | DepKind::Build => true,
                    DepKind::Dev => {
                        profile == BuildProfile::CargoTestWorkspace && pkg.is_workspace_member
                    }
                };
                if !kind_allowed {
                    continue;
                }
                let dep_enabled = !dep.optional
                    || enabled_opt_deps.contains(&(pkg_idx, dep.key_name().to_owned()));
                if !dep_enabled {
                    continue;
                }
                if !processed_edges.insert((pkg_idx, dep_idx)) {
                    continue;
                }

                if dep.name == "asupersync" {
                    if let Some(ver) = dep.req.as_deref().and_then(normalize_asupersync_req) {
                        as_versions.insert(ver);
                    }
                    if dep.uses_default_features {
                        as_default_enabled = true;
                        as_features.insert("default".to_owned());
                    }
                    for f in &dep.features {
                        as_features.insert(f.clone());
                    }
                    if let Some(target_indices) = name_to_indices.get("asupersync") {
                        for &t_idx in target_indices {
                            active_pkgs.insert(t_idx);
                            as_versions.insert(graph.packages[t_idx].version.clone());
                        }
                    }
                    continue;
                }

                if let Some(target_indices) = name_to_indices.get(dep.name.as_str()) {
                    for &t_idx in target_indices {
                        if active_pkgs.insert(t_idx) {
                            pkg_queue.push_back(t_idx);
                        }
                        if dep.uses_default_features
                            && graph.packages[t_idx].features.contains_key("default")
                            && active_feats
                                .entry(t_idx)
                                .or_default()
                                .insert("default".to_owned())
                        {
                            feat_queue.push_back((t_idx, "default".to_owned()));
                        }
                        for f in &dep.features {
                            if active_feats.entry(t_idx).or_default().insert(f.clone()) {
                                feat_queue.push_back((t_idx, f.clone()));
                            }
                        }
                    }
                }
            }
        }

        // 2. Expand feature activations on active packages.
        while let Some((pkg_idx, feat_name)) = feat_queue.pop_front() {
            progressed = true;
            let pkg = &graph.packages[pkg_idx];
            if pkg.name == "asupersync" {
                continue;
            }

            let activations = pkg.features.get(&feat_name).cloned().unwrap_or_default();
            for act in activations {
                if let Some(dep_key) = act.strip_prefix("dep:") {
                    if enabled_opt_deps.insert((pkg_idx, dep_key.to_owned())) {
                        pkg_queue.push_back(pkg_idx);
                    }
                } else if let Some((dep_key, target_feat)) = act.split_once("?/") {
                    weak_dep_feats.push((pkg_idx, dep_key.to_owned(), target_feat.to_owned()));
                } else if let Some((dep_key, target_feat)) = act.split_once('/') {
                    if enabled_opt_deps.insert((pkg_idx, dep_key.to_owned())) {
                        pkg_queue.push_back(pkg_idx);
                    }
                    activate_dep_feature(
                        pkg_idx,
                        dep_key,
                        target_feat,
                        profile,
                        graph,
                        &name_to_indices,
                        &mut active_pkgs,
                        &mut pkg_queue,
                        &mut active_feats,
                        &mut feat_queue,
                        &mut as_features,
                        &mut as_default_enabled,
                        &mut as_versions,
                    );
                } else if pkg.features.contains_key(&act) {
                    if active_feats.entry(pkg_idx).or_default().insert(act.clone()) {
                        feat_queue.push_back((pkg_idx, act));
                    }
                } else {
                    // Implicit optional dependency feature activation (Cargo pre-dep: syntax).
                    if pkg
                        .dependencies
                        .iter()
                        .any(|d| d.optional && d.key_name() == act)
                        && enabled_opt_deps.insert((pkg_idx, act))
                    {
                        pkg_queue.push_back(pkg_idx);
                    }
                }
            }
        }

        // 3. Re-evaluate weak `dep?/feat` rules against now-active dependencies.
        let mut remaining_weak = Vec::new();
        for (pkg_idx, dep_key, target_feat) in weak_dep_feats.drain(..) {
            let pkg = &graph.packages[pkg_idx];
            let dep_is_active = pkg.dependencies.iter().any(|d| {
                d.key_name() == dep_key
                    && (!d.optional || enabled_opt_deps.contains(&(pkg_idx, dep_key.clone())))
            });
            if dep_is_active {
                progressed = true;
                activate_dep_feature(
                    pkg_idx,
                    &dep_key,
                    &target_feat,
                    profile,
                    graph,
                    &name_to_indices,
                    &mut active_pkgs,
                    &mut pkg_queue,
                    &mut active_feats,
                    &mut feat_queue,
                    &mut as_features,
                    &mut as_default_enabled,
                    &mut as_versions,
                );
            } else {
                remaining_weak.push((pkg_idx, dep_key, target_feat));
            }
        }
        weak_dep_feats = remaining_weak;

        if !progressed {
            break;
        }
    }

    // 4. Audit `asupersync`'s own internal feature expansion (present in full `cargo metadata` or
    //    rich fixtures) WITHOUT polluting the canonical requested feature set with benign internal
    //    sub-features (e.g. `slim-runtime-profile -> [runtime-core, native-runtime]`):
    //    - Any forbidden feature reached internally inside `asupersync` (e.g. `default -> proc-macros`
    //      or `distributed-hash-snapshot-recovery-e2e -> test-internals`) IS surfaced in `as_features`.
    //    - For `CargoTestWorkspace`, any feature in `resolve.nodes[asupersync]` that is NOT in the
    //      internal closure of `as_features` (meaning an external crates.io transitive dep enabled it!)
    //      IS surfaced in `as_features` so `512` fires with an exact diff.
    for (idx, pkg) in graph.packages.iter().enumerate() {
        if pkg.name != "asupersync" {
            continue;
        }
        let internal_closure = expand_package_internal_features(pkg, &as_features);
        if active_pkgs.contains(&idx) {
            as_versions.insert(pkg.version.clone());
            for f in &internal_closure {
                if FORBIDDEN_ASUPERSYNC_FEATURES.contains(&f.as_str()) {
                    as_features.insert(f.clone());
                }
            }
        }
        if profile == BuildProfile::CargoTestWorkspace
            && let Some(resolved) = graph.resolved_node_features.get(&pkg.id)
        {
            as_versions.insert(pkg.version.clone());
            for f in resolved {
                if !internal_closure.contains(f)
                    || FORBIDDEN_ASUPERSYNC_FEATURES.contains(&f.as_str())
                {
                    if f == "default" {
                        as_default_enabled = true;
                    }
                    as_features.insert(f.clone());
                }
            }
        }
    }

    ProfileFeatureSet::new(profile, as_features, as_default_enabled, as_versions)
}

fn normalize_asupersync_req(req: &str) -> Option<String> {
    let trimmed = req.trim();
    if trimmed.is_empty() || trimmed == "*" {
        return None;
    }
    Some(trimmed.strip_prefix('=').unwrap_or(trimmed).to_owned())
}

/// Expand `seeds` through a single package's own `[features]` table (internal feature names only).
fn expand_package_internal_features(
    pkg: &MetadataPackage,
    seeds: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut closure: BTreeSet<String> = seeds.clone();
    let mut queue: VecDeque<String> = seeds.iter().cloned().collect();
    while let Some(feat) = queue.pop_front() {
        if let Some(acts) = pkg.features.get(&feat) {
            for act in acts {
                if act.starts_with("dep:") || act.contains('/') {
                    continue;
                }
                if closure.insert(act.clone()) {
                    queue.push_back(act.clone());
                }
            }
        }
    }
    closure
}

#[allow(clippy::too_many_arguments)]
fn activate_dep_feature(
    pkg_idx: usize,
    dep_key: &str,
    target_feat: &str,
    profile: BuildProfile,
    graph: &MetadataFeatureGraph,
    name_to_indices: &BTreeMap<&str, Vec<usize>>,
    active_pkgs: &mut BTreeSet<usize>,
    pkg_queue: &mut VecDeque<usize>,
    active_feats: &mut BTreeMap<usize, BTreeSet<String>>,
    feat_queue: &mut VecDeque<(usize, String)>,
    as_features: &mut BTreeSet<String>,
    as_default_enabled: &mut bool,
    as_versions: &mut BTreeSet<String>,
) {
    let pkg = &graph.packages[pkg_idx];
    for dep in &pkg.dependencies {
        if dep.key_name() != dep_key {
            continue;
        }
        let kind_allowed = match dep.kind {
            DepKind::Normal | DepKind::Build => true,
            DepKind::Dev => profile == BuildProfile::CargoTestWorkspace && pkg.is_workspace_member,
        };
        if !kind_allowed {
            continue;
        }
        if dep.name == "asupersync" {
            if let Some(ver) = dep.req.as_deref().and_then(normalize_asupersync_req) {
                as_versions.insert(ver);
            }
            as_features.insert(target_feat.to_owned());
            if target_feat == "default" {
                *as_default_enabled = true;
            }
            if let Some(target_indices) = name_to_indices.get("asupersync") {
                for &t_idx in target_indices {
                    active_pkgs.insert(t_idx);
                    as_versions.insert(graph.packages[t_idx].version.clone());
                }
            }
            continue;
        }
        if let Some(target_indices) = name_to_indices.get(dep.name.as_str()) {
            for &t_idx in target_indices {
                if active_pkgs.insert(t_idx) {
                    pkg_queue.push_back(t_idx);
                }
                if active_feats
                    .entry(t_idx)
                    .or_default()
                    .insert(target_feat.to_owned())
                {
                    feat_queue.push_back((t_idx, target_feat.to_owned()));
                }
            }
        }
    }
}

/// Evaluate all BD-021 feature-parity rules against a parsed [`MetadataFeatureGraph`] and
/// [`FeatureCheckContext`] (pure, fixture-testable core of `xtask check-features`).
pub fn evaluate_feature_parity(
    graph: &MetadataFeatureGraph,
    ctx: &FeatureCheckContext,
) -> Result<FeatureParityReceipt, Vec<FeatureParityFailure>> {
    let expected = expected_adr_sub_02_features();
    let expected_vec: Vec<String> = expected.iter().cloned().collect();
    let mut trace = Vec::new();
    let mut failures = Vec::new();

    let production = resolve_asupersync_features_for_profile(graph, BuildProfile::ProductionFdcare);
    let lab = resolve_asupersync_features_for_profile(graph, BuildProfile::LabHarness);
    let cargo_test =
        resolve_asupersync_features_for_profile(graph, BuildProfile::CargoTestWorkspace);

    for set in [&production, &lab, &cargo_test] {
        trace.push(FeatureTraceEvent {
            event: "profile_features_resolved",
            profile: Some(set.profile.as_str()),
            digest: Some(set.digest.clone()),
            refusal_code: None,
            detail: format!(
                "features=[{}] default_features_enabled={}",
                set.features.iter().cloned().collect::<Vec<_>>().join(","),
                set.default_features_enabled
            ),
        });
    }

    let prod_diff = production.diff_against_expected(&expected);
    let lab_diff = lab.diff_against_expected(&expected);
    let test_diff = cargo_test.diff_against_expected(&expected);
    let all_diffs = vec![prod_diff.clone(), lab_diff.clone(), test_diff.clone()];

    // 1. Check each profile against exact ADR-SUB-02 set, default-features = false, and forbidden list.
    for diff in &all_diffs {
        if diff.default_features_enabled {
            let detail = format!(
                "profile '{}' enables default features on asupersync (P-3 requires default-features = false)",
                diff.profile.as_str()
            );
            trace.push(FeatureTraceEvent {
                event: "feature_parity_violation",
                profile: Some(diff.profile.as_str()),
                digest: None,
                refusal_code: Some("FDCARE-REF-512"),
                detail: detail.clone(),
            });
            failures.push(FeatureParityFailure::banned_512(
                "features.default_features_enabled",
                detail,
                all_diffs.clone(),
            ));
        }
        if !diff.forbidden.is_empty() {
            let detail = format!(
                "profile '{}' enables forbidden asupersync feature(s) [{}] (P-3)",
                diff.profile.as_str(),
                diff.forbidden.join(", ")
            );
            trace.push(FeatureTraceEvent {
                event: "feature_parity_violation",
                profile: Some(diff.profile.as_str()),
                digest: None,
                refusal_code: Some("FDCARE-REF-512"),
                detail: detail.clone(),
            });
            failures.push(FeatureParityFailure::banned_512(
                "features.forbidden_feature",
                detail,
                all_diffs.clone(),
            ));
        }
        if !diff.missing.is_empty() || !diff.extra.is_empty() {
            let detail = format!(
                "profile '{}' asupersync feature set [{}] differs from ADR-SUB-02 [{}]: missing=[{}], extra=[{}]",
                diff.profile.as_str(),
                diff.resolved.join(", "),
                expected_vec.join(", "),
                diff.missing.join(", "),
                diff.extra.join(", "),
            );
            trace.push(FeatureTraceEvent {
                event: "feature_parity_violation",
                profile: Some(diff.profile.as_str()),
                digest: None,
                refusal_code: Some("FDCARE-REF-512"),
                detail: detail.clone(),
            });
            failures.push(FeatureParityFailure::banned_512(
                "features.adr_sub_02_mismatch",
                detail,
                all_diffs.clone(),
            ));
        }
    }

    // 2. Explicit cross-profile parity check: production == lab == cargo_test.
    let all_three_equal = production.features == lab.features
        && production.features == cargo_test.features
        && production.default_features_enabled == lab.default_features_enabled
        && production.default_features_enabled == cargo_test.default_features_enabled;

    if !all_three_equal {
        let detail = format!(
            "test/lab != production features: {} ; {} ; {}",
            prod_diff.summary_line(),
            lab_diff.summary_line(),
            test_diff.summary_line(),
        );
        trace.push(FeatureTraceEvent {
            event: "feature_parity_violation",
            profile: None,
            digest: None,
            refusal_code: Some("FDCARE-REF-512"),
            detail: detail.clone(),
        });
        failures.push(FeatureParityFailure::banned_512(
            "features.profile_divergence",
            detail,
            all_diffs.clone(),
        ));
    }

    // 3. Check main closure never pulls a foreign asupersync version (e.g. ingest's 0.6.2).
    let expected_ver = ctx.asupersync_version.trim_start_matches('=');
    for set in [&production, &lab, &cargo_test] {
        for ver in &set.reached_asupersync_versions {
            if ver != expected_ver {
                let detail = format!(
                    "main profile '{}' reached foreign asupersync version '{}' (expected '{}'; ingest's asupersync never enters main)",
                    set.profile.as_str(),
                    ver,
                    expected_ver,
                );
                failures.push(FeatureParityFailure::banned_512(
                    "features.foreign_asupersync_version",
                    detail,
                    all_diffs.clone(),
                ));
            }
        }
    }

    // 4. Verify ingest closure isolation.
    if !ctx.ingest_closure_isolated {
        let detail =
            "ingest closure is not excluded/isolated from main workspace (INV-SUB-1)".to_owned();
        failures.push(FeatureParityFailure::banned_512(
            "features.ingest_not_isolated",
            detail,
            all_diffs.clone(),
        ));
    }

    // 5. Verify zero `--all-features` in scripts / CI workflows.
    let mut all_features_hits = 0usize;
    for (script_label, content) in &ctx.ci_scripts {
        if let Err(err) = check_ci_script_for_all_features(script_label, content) {
            all_features_hits += 1;
            trace.push(FeatureTraceEvent {
                event: "ci_all_features_violation",
                profile: None,
                digest: None,
                refusal_code: Some("FDCARE-REF-512"),
                detail: err.detail.clone(),
            });
            failures.push(FeatureParityFailure::banned_512(
                "features.all_features_forbidden",
                err.detail,
                all_diffs.clone(),
            ));
        }
    }

    if !failures.is_empty() {
        return Err(failures);
    }

    let unified_feature_set_digest = production.digest.clone();
    let receipt_digest = compute_receipt_digest(
        &ctx.toolchain,
        expected_ver,
        &ctx.asupersync_checksum,
        &expected_vec,
        &production,
        &lab,
        &cargo_test,
        ctx.ingest_closure_isolated,
        &ctx.ingest_asupersync_versions,
        all_features_hits,
    );

    trace.push(FeatureTraceEvent {
        event: "feature_parity_verified",
        profile: None,
        digest: Some(receipt_digest.clone()),
        refusal_code: None,
        detail: format!(
            "all 3 profiles equal [{}]; unified_digest={}",
            expected_vec.join(","),
            unified_feature_set_digest
        ),
    });

    Ok(FeatureParityReceipt {
        schema: FEATURE_PARITY_RECEIPT_SCHEMA,
        gate: "GATE-AS-RUN-01",
        clause: "check-features",
        command: "xtask check-features",
        toolchain: ctx.toolchain.clone(),
        asupersync_version: expected_ver.to_owned(),
        asupersync_checksum: ctx.asupersync_checksum.clone(),
        expected_features: expected_vec,
        production,
        lab,
        cargo_test,
        all_three_equal: true,
        unified_feature_set_digest,
        ingest_closure_isolated: ctx.ingest_closure_isolated,
        ingest_asupersync_versions: ctx.ingest_asupersync_versions.clone(),
        ci_scripts_checked: ctx.ci_scripts.len(),
        all_features_hits,
        resolution_mode: ctx.resolution_mode.clone(),
        receipt_digest,
        trace,
    })
}

#[allow(clippy::too_many_arguments)]
fn compute_receipt_digest(
    toolchain: &str,
    asupersync_version: &str,
    asupersync_checksum: &str,
    expected_features: &[String],
    production: &ProfileFeatureSet,
    lab: &ProfileFeatureSet,
    cargo_test: &ProfileFeatureSet,
    ingest_isolated: bool,
    ingest_asupersync_versions: &[String],
    all_features_hits: usize,
) -> String {
    let mut h = Blake3::new();
    h.update(FEATURE_RECEIPT_DIGEST_DOMAIN);
    for s in [
        FEATURE_PARITY_RECEIPT_SCHEMA,
        "GATE-AS-RUN-01",
        "check-features",
        "xtask check-features",
        toolchain,
        asupersync_version,
        asupersync_checksum,
        &production.digest,
        &lab.digest,
        &cargo_test.digest,
    ] {
        h.update(&(s.len() as u32).to_le_bytes());
        h.update(s.as_bytes());
    }
    h.update(&(expected_features.len() as u32).to_le_bytes());
    for f in expected_features {
        h.update(&(f.len() as u32).to_le_bytes());
        h.update(f.as_bytes());
    }
    h.update(&[u8::from(ingest_isolated)]);
    h.update(&(ingest_asupersync_versions.len() as u32).to_le_bytes());
    for v in ingest_asupersync_versions {
        h.update(&(v.len() as u32).to_le_bytes());
        h.update(v.as_bytes());
    }
    h.update(&(all_features_hits as u64).to_le_bytes());
    Digest32::from_bytes(h.finalize().0).to_hex()
}

// ============================================================================
// Live Repository Runner (`check_features`) & Planted Divergences
// ============================================================================

/// Run `xtask check-features` against a real repository root on disk.
///
/// Resolves the live `Cargo.toml` feature graph via real `cargo metadata --format-version 1`
/// (preferring full offline `--locked` metadata with `resolve.nodes` when available, falling back
/// to real `cargo metadata --format-version 1 --no-deps` + `Cargo.lock` verification when the
/// offline cache is not unpacked), inspects `closures/ingest` separately, and scans CI workflows
/// and scripts for `--all-features`.
pub fn check_features(repo_root: &Path) -> Result<FeatureParityReceipt, Vec<FeatureParityFailure>> {
    // 1. Load stack lock (`FD-AS-00` pin & checksum) and toolchain pin.
    let lock_path = repo_root.join("franken-stack.lock");
    let lock_raw = fs::read_to_string(&lock_path).map_err(|e| {
        vec![FeatureParityFailure::banned_512(
            "features.lock.read",
            format!("failed to read {}: {e}", lock_path.display()),
            Vec::new(),
        )]
    })?;
    let lock = StackLock::parse(&lock_raw).map_err(|e| {
        vec![FeatureParityFailure::banned_512(
            "features.lock.parse",
            format!("failed to parse franken-stack.lock: {e}"),
            Vec::new(),
        )]
    })?;

    let fd_as_row = lock.row("FD-AS-00").ok_or_else(|| {
        vec![FeatureParityFailure::banned_512(
            "features.lock.missing_asupersync",
            "franken-stack.lock missing FD-AS-00 row".to_owned(),
            Vec::new(),
        )]
    })?;
    let asupersync_version = fd_as_row.pin.trim_start_matches('=').to_owned();
    let expected_checksum = fd_as_row
        .checksum
        .clone()
        .unwrap_or_else(|| "missing".to_owned());

    let toolchain = read_toolchain_channel(repo_root);

    // 2. Verify main `Cargo.lock` carries the exact `FD-AS-00` asupersync version & checksum.
    let main_lock_path = repo_root.join("Cargo.lock");
    let main_lock_as = parse_cargo_lock_asupersync_entries(&main_lock_path)?;
    if main_lock_as.len() != 1
        || main_lock_as[0].0 != asupersync_version
        || main_lock_as[0].1.as_deref() != Some(expected_checksum.as_str())
    {
        return Err(vec![FeatureParityFailure::banned_512(
            "features.cargo_lock.checksum_mismatch",
            format!(
                "Cargo.lock asupersync entries {:?} do not match FD-AS-00 pin {} checksum {}",
                main_lock_as, asupersync_version, expected_checksum
            ),
            Vec::new(),
        )]);
    }

    // 3. Verify ingest closure isolation separately (`closures/ingest` excluded from root workspace
    //    and never directly naming `asupersync`).
    let (ingest_isolated, ingest_as_versions) = inspect_ingest_closure_isolation(repo_root)?;

    // 4. Collect CI workflow and script files for `--all-features` scanning.
    let ci_scripts = collect_ci_and_script_files(repo_root);

    // 5. Run real `cargo metadata --format-version 1` on the workspace.
    let (metadata_json, resolution_mode) = run_cargo_metadata(repo_root)?;
    let graph = parse_cargo_metadata_json(&metadata_json).map_err(|e| vec![e])?;

    let ctx = FeatureCheckContext {
        toolchain,
        asupersync_version,
        asupersync_checksum: expected_checksum,
        ingest_closure_isolated: ingest_isolated,
        ingest_asupersync_versions: ingest_as_versions,
        ci_scripts,
        resolution_mode,
    };

    evaluate_feature_parity(&graph, &ctx)
}

fn run_cargo_metadata(repo_root: &Path) -> Result<(String, String), Vec<FeatureParityFailure>> {
    let manifest_path = repo_root.join("Cargo.toml");

    // Attempt 1: full offline locked `cargo metadata` (includes `resolve.nodes`).
    let full = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--offline",
            "--locked",
            "--manifest-path",
        ])
        .arg(&manifest_path)
        .current_dir(repo_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    if let Ok(out) = full
        && out.status.success()
        && let Ok(text) = String::from_utf8(out.stdout)
    {
        return Ok((text, "cargo-metadata-full".to_owned()));
    }

    // Attempt 2: real `cargo metadata --format-version 1 --no-deps` (always offline, parses all
    // real Cargo.toml `[features]`, `[[bin]] required-features`, `[dependencies]`, and
    // `[dev-dependencies]` without requiring crates.io unpacking).
    let no_deps = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(&manifest_path)
        .current_dir(repo_root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| {
            vec![FeatureParityFailure::banned_512(
                "features.cargo_metadata.spawn",
                format!("failed to execute `cargo metadata`: {e}"),
                Vec::new(),
            )]
        })?;
    if no_deps.status.success()
        && let Ok(text) = String::from_utf8(no_deps.stdout)
    {
        return Ok((text, "cargo-metadata-no-deps+lock".to_owned()));
    }

    let stderr = String::from_utf8_lossy(&no_deps.stderr);
    Err(vec![FeatureParityFailure::banned_512(
        "features.cargo_metadata.failed",
        format!(
            "`cargo metadata --no-deps` failed (exit {:?}): {}",
            no_deps.status.code(),
            stderr.trim()
        ),
        Vec::new(),
    )])
}

fn read_toolchain_channel(repo_root: &Path) -> String {
    let tc_path = repo_root.join("rust-toolchain.toml");
    if let Ok(raw) = fs::read_to_string(&tc_path)
        && let Ok(doc) = toml_lite::parse(&raw)
        && let Some(ch) = doc
            .get("toolchain")
            .and_then(Value::as_table)
            .and_then(|t| t.get("channel"))
            .and_then(Value::as_str)
    {
        return ch.to_owned();
    }
    "nightly-2026-08-31".to_owned()
}

fn parse_cargo_lock_asupersync_entries(
    lock_path: &Path,
) -> Result<Vec<(String, Option<String>)>, Vec<FeatureParityFailure>> {
    let raw = fs::read_to_string(lock_path).map_err(|e| {
        vec![FeatureParityFailure::banned_512(
            "features.cargo_lock.read",
            format!("failed to read {}: {e}", lock_path.display()),
            Vec::new(),
        )]
    })?;
    let mut found = Vec::new();
    let mut in_pkg = false;
    let mut cur_name: Option<String> = None;
    let mut cur_ver: Option<String> = None;
    let mut cur_chk: Option<String> = None;

    let flush = |name: &mut Option<String>,
                 ver: &mut Option<String>,
                 chk: &mut Option<String>,
                 out: &mut Vec<(String, Option<String>)>| {
        if name.as_deref() == Some("asupersync")
            && let Some(v) = ver.take()
        {
            out.push((v, chk.take()));
        }
        *name = None;
        *ver = None;
        *chk = None;
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            if in_pkg {
                flush(&mut cur_name, &mut cur_ver, &mut cur_chk, &mut found);
            }
            in_pkg = true;
            continue;
        }
        if !in_pkg {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("name = ") {
            cur_name = Some(rest.trim_matches('"').to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("version = ") {
            cur_ver = Some(rest.trim_matches('"').to_owned());
        } else if let Some(rest) = trimmed.strip_prefix("checksum = ") {
            cur_chk = Some(rest.trim_matches('"').to_owned());
        }
    }
    if in_pkg {
        flush(&mut cur_name, &mut cur_ver, &mut cur_chk, &mut found);
    }
    Ok(found)
}

fn inspect_ingest_closure_isolation(
    repo_root: &Path,
) -> Result<(bool, Vec<String>), Vec<FeatureParityFailure>> {
    let root_raw = fs::read_to_string(repo_root.join("Cargo.toml")).map_err(|e| {
        vec![FeatureParityFailure::banned_512(
            "features.root_manifest.read",
            format!("failed to read root Cargo.toml: {e}"),
            Vec::new(),
        )]
    })?;
    let root_doc = toml_lite::parse(&root_raw).map_err(|e| {
        vec![FeatureParityFailure::banned_512(
            "features.root_manifest.parse",
            format!("failed to parse root Cargo.toml: {e}"),
            Vec::new(),
        )]
    })?;
    let ws = root_doc.get("workspace").and_then(Value::as_table);
    let excluded = ws
        .and_then(|t| t.get("exclude"))
        .and_then(Value::as_array)
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some("closures/ingest")));
    let members_has_ingest = ws
        .and_then(|t| t.get("members"))
        .and_then(Value::as_array)
        .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some("closures/ingest")));

    let ingest_manifest_path = repo_root.join("closures").join("ingest").join("Cargo.toml");
    let mut ingest_names_asupersync = false;
    if let Ok(ingest_raw) = fs::read_to_string(&ingest_manifest_path)
        && let Ok(ingest_doc) = toml_lite::parse(&ingest_raw)
    {
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(tbl) = ingest_doc.get(section).and_then(Value::as_table)
                && tbl.contains_key("asupersync")
            {
                ingest_names_asupersync = true;
            }
        }
    }
    if ingest_names_asupersync {
        return Err(vec![FeatureParityFailure::banned_512(
            "features.ingest_names_asupersync",
            "closures/ingest/Cargo.toml directly names 'asupersync' (INV-SUB-1)".to_owned(),
            Vec::new(),
        )]);
    }

    let ingest_lock_path = repo_root.join("closures").join("ingest").join("Cargo.lock");
    let ingest_versions = if ingest_lock_path.is_file() {
        parse_cargo_lock_asupersync_entries(&ingest_lock_path)?
            .into_iter()
            .map(|(v, _)| v)
            .collect()
    } else {
        Vec::new()
    };

    Ok((excluded && !members_has_ingest, ingest_versions))
}

fn collect_ci_and_script_files(repo_root: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for dir_rel in [".github/workflows", "scripts"] {
        let dir = repo_root.join(dir_rel);
        if dir.is_dir() {
            collect_files_sorted(&dir, &mut files);
        }
    }
    for top in ["Makefile", "justfile", ".cargo/config.toml"] {
        let p = repo_root.join(top);
        if p.is_file() {
            files.push(p);
        }
    }
    files.sort();
    files.dedup();
    let mut out = Vec::new();
    for p in files {
        if let Ok(text) = fs::read_to_string(&p) {
            let rel = p
                .strip_prefix(repo_root)
                .unwrap_or(&p)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, text));
        }
    }
    out
}

fn collect_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_files_sorted(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

/// Clone a lightweight manifest-only copy of the workspace into `temp_root` (creating minimal
/// stub source files so real `cargo metadata --no-deps` parses the mutated `Cargo.toml` graph),
/// inject one planted divergence `case`, and run the real [`check_features`] checker.
pub fn run_planted_feature_check(
    repo_root: &Path,
    case: &str,
    temp_root: &Path,
) -> Result<FeatureParityReceipt, Vec<FeatureParityFailure>> {
    clone_manifest_workspace(repo_root, temp_root).map_err(|e| {
        vec![FeatureParityFailure::banned_512(
            "features.planted.setup",
            format!("failed to prepare planted workspace: {e}"),
            Vec::new(),
        )]
    })?;

    match case {
        "dev-dep-test-internals" => {
            let cli_toml = temp_root
                .join("crates")
                .join("fdcare-cli")
                .join("Cargo.toml");
            let s = fs::read_to_string(&cli_toml).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("read fdcare-cli/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
            let updated = append_to_toml_section(
                &s,
                "dev-dependencies",
                "asupersync = { version = \"=0.7.0\", default-features = false, features = [\"test-internals\"] }",
            );
            fs::write(&cli_toml, updated).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write fdcare-cli/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
        }
        "transitive-proc-macros" => {
            // Create a real local workspace helper crate whose non-default feature
            // `proc-helper = ["asupersync/proc-macros"]` activates an optional `asupersync` dep,
            // and enable `proc-helper` ONLY through `fdcare-cli`'s `[dev-dependencies]`.
            let helper_dir = temp_root.join("crates").join("planted-dev-helper");
            fs::create_dir_all(helper_dir.join("src")).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("create helper crate: {e}"),
                    Vec::new(),
                )]
            })?;
            fs::write(helper_dir.join("src").join("lib.rs"), "// planted helper\n").map_err(
                |e| {
                    vec![FeatureParityFailure::banned_512(
                        "features.planted.setup",
                        format!("write helper lib.rs: {e}"),
                        Vec::new(),
                    )]
                },
            )?;
            fs::write(
                helper_dir.join("Cargo.toml"),
                "[package]\nname = \"planted-dev-helper\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nproc-helper = [\"asupersync/proc-macros\"]\n\n[dependencies]\nasupersync = { version = \"=0.7.0\", default-features = false, optional = true }\n",
            )
            .map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write helper Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;

            let root_toml = temp_root.join("Cargo.toml");
            let root_raw = fs::read_to_string(&root_toml).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("read root Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
            let updated_root = root_raw.replace(
                "\"crates/fdcare-cli\",",
                "\"crates/fdcare-cli\",\n    \"crates/planted-dev-helper\",",
            );
            if updated_root == root_raw {
                return Err(vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    "root Cargo.toml missing \"crates/fdcare-cli\" workspace member".to_owned(),
                    Vec::new(),
                )]);
            }
            fs::write(&root_toml, updated_root).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write root Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;

            let cli_toml = temp_root
                .join("crates")
                .join("fdcare-cli")
                .join("Cargo.toml");
            let s = fs::read_to_string(&cli_toml).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("read fdcare-cli/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
            let updated = append_to_toml_section(
                &s,
                "dev-dependencies",
                "planted-dev-helper = { path = \"../planted-dev-helper\", features = [\"proc-helper\"] }",
            );
            fs::write(&cli_toml, updated).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write fdcare-cli/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
        }
        "lab-extra-feature" => {
            let rt_toml = temp_root
                .join("crates")
                .join("fdcare-runtime")
                .join("Cargo.toml");
            let s = fs::read_to_string(&rt_toml).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("read fdcare-runtime/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
            let with_req = s.replace(
                "path = \"lab/main.rs\"",
                "path = \"lab/main.rs\"\nrequired-features = [\"lab-extra\"]",
            );
            if with_req == s {
                return Err(vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    "fdcare-runtime/Cargo.toml missing lab/main.rs bin target".to_owned(),
                    Vec::new(),
                )]);
            }
            let updated = append_to_toml_section(
                &with_req,
                "features",
                "lab-extra = [\"asupersync/io-uring\"]",
            );
            fs::write(&rt_toml, updated).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write fdcare-runtime/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
        }
        "prod-missing-process" => {
            let rt_toml = temp_root
                .join("crates")
                .join("fdcare-runtime")
                .join("Cargo.toml");
            let s = fs::read_to_string(&rt_toml).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("read fdcare-runtime/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
            let updated = s.replace(
                "features = [\"slim-runtime-profile\", \"process\"]",
                "features = [\"slim-runtime-profile\"]",
            );
            if updated == s {
                return Err(vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    "fdcare-runtime/Cargo.toml did not match expected features list".to_owned(),
                    Vec::new(),
                )]);
            }
            fs::write(&rt_toml, updated).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write fdcare-runtime/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
        }
        "all-features-script" => {
            let scripts_dir = temp_root.join("scripts");
            fs::create_dir_all(&scripts_dir).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("create scripts dir: {e}"),
                    Vec::new(),
                )]
            })?;
            fs::write(
                scripts_dir.join("planted_ci_all_features.sh"),
                "#!/usr/bin/env bash\ncargo test --all-features\n",
            )
            .map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write planted script: {e}"),
                    Vec::new(),
                )]
            })?;
        }
        "default-features-enabled" => {
            let rt_toml = temp_root
                .join("crates")
                .join("fdcare-runtime")
                .join("Cargo.toml");
            let s = fs::read_to_string(&rt_toml).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("read fdcare-runtime/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
            let updated = s.replace("default-features = false", "default-features = true");
            if updated == s {
                return Err(vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    "fdcare-runtime/Cargo.toml missing default-features = false".to_owned(),
                    Vec::new(),
                )]);
            }
            fs::write(&rt_toml, updated).map_err(|e| {
                vec![FeatureParityFailure::banned_512(
                    "features.planted.setup",
                    format!("write fdcare-runtime/Cargo.toml: {e}"),
                    Vec::new(),
                )]
            })?;
        }
        other => {
            return Err(vec![FeatureParityFailure::banned_512(
                "features.planted.unknown",
                format!(
                    "unknown planted case '{other}' (expected one of: {})",
                    PLANTED_FEATURE_CASES.join(", ")
                ),
                Vec::new(),
            )]);
        }
    }

    check_features(temp_root)
}

fn append_to_toml_section(raw: &str, section: &str, entry: &str) -> String {
    let header = format!("[{section}]");
    let mut lines: Vec<String> = raw.lines().map(str::to_owned).collect();
    if let Some(pos) = lines.iter().position(|l| l.trim() == header) {
        lines.insert(pos + 1, entry.to_owned());
        let mut out = lines.join("\n");
        out.push('\n');
        out
    } else {
        let mut out = raw.to_owned();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("\n{header}\n{entry}\n"));
        out
    }
}

fn clone_manifest_workspace(repo_root: &Path, dst_root: &Path) -> Result<(), String> {
    fs::create_dir_all(dst_root).map_err(|e| format!("create {}: {e}", dst_root.display()))?;

    for top in [
        "Cargo.toml",
        "Cargo.lock",
        "franken-stack.lock",
        "rust-toolchain.toml",
        "LICENSE",
    ] {
        let src = repo_root.join(top);
        if src.is_file() {
            fs::copy(&src, dst_root.join(top)).map_err(|e| format!("copy {top}: {e}"))?;
        }
    }

    // Discover member and excluded closure directories dynamically from root `Cargo.toml`.
    let mut member_dirs: BTreeSet<String> = BTreeSet::new();
    if let Ok(root_raw) = fs::read_to_string(repo_root.join("Cargo.toml"))
        && let Ok(root_doc) = toml_lite::parse(&root_raw)
        && let Some(ws) = root_doc.get("workspace").and_then(Value::as_table)
    {
        for key in ["members", "exclude"] {
            if let Some(arr) = ws.get(key).and_then(Value::as_array) {
                for item in arr {
                    if let Some(rel) = item.as_str() {
                        member_dirs.insert(rel.to_owned());
                    }
                }
            }
        }
    }
    if member_dirs.is_empty() {
        for fallback in [
            "xtask",
            "crates/fdcare-core",
            "crates/fdcare-claim",
            "crates/fdcare-ledger",
            "crates/fdcare-runtime",
            "crates/fdcare-law",
            "crates/fdcare-world",
            "crates/fdcare-gym",
            "crates/fdcare-sealer",
            "crates/fdcare-cli",
            "closures/ingest",
        ] {
            member_dirs.insert(fallback.to_owned());
        }
    }

    for rel in &member_dirs {
        let src_dir = repo_root.join(rel);
        if !src_dir.is_dir() {
            continue;
        }
        let dst_dir = dst_root.join(rel);
        fs::create_dir_all(dst_dir.join("src")).map_err(|e| format!("create {rel}/src: {e}"))?;
        let src_manifest = src_dir.join("Cargo.toml");
        if src_manifest.is_file() {
            fs::copy(&src_manifest, dst_dir.join("Cargo.toml"))
                .map_err(|e| format!("copy {rel}/Cargo.toml: {e}"))?;
        }
        let src_lock = src_dir.join("Cargo.lock");
        if src_lock.is_file() {
            fs::copy(&src_lock, dst_dir.join("Cargo.lock"))
                .map_err(|e| format!("copy {rel}/Cargo.lock: {e}"))?;
        }
        // Create minimal stub files matching declared targets so `cargo metadata --no-deps`
        // parses every real manifest without copying the entire source tree.
        if src_dir.join("src").join("lib.rs").is_file() {
            fs::write(dst_dir.join("src").join("lib.rs"), "// stub\n")
                .map_err(|e| format!("write {rel}/src/lib.rs: {e}"))?;
        }
        if src_dir.join("src").join("main.rs").is_file() {
            fs::write(dst_dir.join("src").join("main.rs"), "fn main() {}\n")
                .map_err(|e| format!("write {rel}/src/main.rs: {e}"))?;
        }
        if let Ok(manifest_raw) = fs::read_to_string(&src_manifest) {
            for line in manifest_raw.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("path = \"")
                    && let Some(target_rel) = rest.strip_suffix('"')
                    && !target_rel.contains("..")
                    && !target_rel.starts_with('/')
                {
                    let dst_target = dst_dir.join(target_rel);
                    if !dst_target.exists() {
                        if let Some(parent) = dst_target.parent() {
                            fs::create_dir_all(parent)
                                .map_err(|e| format!("create {rel}/{target_rel} parent: {e}"))?;
                        }
                        let body = if target_rel.ends_with("lib.rs") {
                            "// stub\n"
                        } else {
                            "fn main() {}\n"
                        };
                        fs::write(&dst_target, body)
                            .map_err(|e| format!("write {rel}/{target_rel}: {e}"))?;
                    }
                }
            }
        }
    }

    // Copy existing CI workflows and scripts (if any).
    for dir_rel in [".github/workflows", "scripts"] {
        let src_dir = repo_root.join(dir_rel);
        if !src_dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_files_sorted(&src_dir, &mut files);
        for f in files {
            if let Ok(rel) = f.strip_prefix(repo_root) {
                let target = dst_root.join(rel);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("create {}: {e}", parent.display()))?;
                }
                fs::copy(&f, &target).map_err(|e| format!("copy {}: {e}", rel.display()))?;
            }
        }
    }

    Ok(())
}

// ============================================================================
// CLI Entry Points (`xtask check-features`)
// ============================================================================

/// Execute `xtask check-features [--json] [--planted <case>]` standalone.
pub fn execute_check_features_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let seq = SCRATCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    let scratch = repo_root
        .join("target")
        .join("test-tmp")
        .join(format!("xtask-check-features-{}-{seq}", std::process::id()));
    execute_check_features_subcommand_in_sandbox(args, repo_root, &scratch)
}

/// Execute `xtask check-features [--json] [--planted <case>]` inside `sandbox_dir` (called by
/// `xtask e2e check-features`).
pub fn execute_check_features_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    sandbox_dir: &Path,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut planted: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--planted" => {
                let Some(case) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        format!(
                            "missing planted case name (expected one of: {})\n",
                            PLANTED_FEATURE_CASES.join(", ")
                        ),
                    );
                };
                planted = Some(case.clone());
                i += 2;
            }
            "-h" | "--help" | "help" => {
                return (
                    0,
                    format!(
                        "Usage: xtask check-features [--json] [--planted <{}>]\n",
                        PLANTED_FEATURE_CASES.join("|")
                    ),
                    String::new(),
                );
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("unknown flag '{other}' for `xtask check-features`\n"),
                );
            }
        }
    }

    let result = match planted.as_deref() {
        Some(case) => {
            let planted_dir = sandbox_dir.join(format!("planted-{case}"));
            run_planted_feature_check(repo_root, case, &planted_dir)
        }
        None => check_features(repo_root),
    };

    match result {
        Ok(receipt) => {
            let stdout = if json_mode {
                format!("{}\n", receipt.to_json())
            } else {
                format!(
                    "ok: check-features (GATE-AS-RUN-01; production=[{}] == lab=[{}] == cargo_test=[{}]; unified_digest={}; receipt_digest={})\n",
                    receipt
                        .production
                        .features
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(","),
                    receipt
                        .lab
                        .features
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(","),
                    receipt
                        .cargo_test
                        .features
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(","),
                    receipt.unified_feature_set_digest,
                    receipt.receipt_digest,
                )
            };
            (0, stdout, String::new())
        }
        Err(failures) => {
            let first = &failures[0];
            let planted_json = match &planted {
                Some(c) => format!("\"{}\"", escape_json(c)),
                None => "null".to_owned(),
            };
            let fail_arr: Vec<String> =
                failures.iter().map(FeatureParityFailure::to_json).collect();
            let stdout = if json_mode {
                format!(
                    "{{\"ok\":false,\"gate\":\"GATE-AS-RUN-01\",\"clause\":\"check-features\",\"planted\":{planted_json},\"refusal_code\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\",\"failure_count\":{},\"failures\":[{}]}}\n",
                    first.refusal_code,
                    first.exit_code,
                    escape_json(first.fix),
                    failures.len(),
                    fail_arr.join(","),
                )
            } else {
                String::new()
            };
            let mut stderr = String::new();
            for f in &failures {
                stderr.push_str(&format!("{f}\n"));
            }
            (first.exit_code, stdout, stderr)
        }
    }
}

fn json_string_array(items: &[String]) -> String {
    let quoted: Vec<String> = items
        .iter()
        .map(|s| format!("\"{}\"", escape_json(s)))
        .collect();
    format!("[{}]", quoted.join(","))
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

// ============================================================================
// Unit Tests (`unit:xtask::features`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stack::PINNED_ASUPERSYNC_VERSION;

    fn real_repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives under workspace root")
            .to_path_buf()
    }

    fn base_ctx() -> FeatureCheckContext {
        FeatureCheckContext {
            toolchain: "nightly-2026-08-31".to_owned(),
            asupersync_version: PINNED_ASUPERSYNC_VERSION.to_owned(),
            asupersync_checksum: "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
                .to_owned(),
            ingest_closure_isolated: true,
            ingest_asupersync_versions: Vec::new(),
            ci_scripts: vec![(
                ".github/workflows/ci.yml".to_owned(),
                "cargo test -p fdcare-core\n".to_owned(),
            )],
            resolution_mode: "fixture".to_owned(),
        }
    }

    fn clean_metadata_fixture(
        rt_features_json: &str,
        extra_packages: &str,
        cli_dev_deps: &str,
        lab_req_feats: &str,
        rt_features_table: &str,
        rt_default_feats: bool,
    ) -> String {
        format!(
            r#"{{
  "packages": [
    {{
      "id": "path+file:///repo/crates/fdcare-cli#0.1.0",
      "name": "fdcare-cli",
      "version": "0.1.0",
      "features": {{}},
      "targets": [
        {{"name": "fdcare", "kind": ["bin"], "required-features": []}}
      ],
      "dependencies": [
        {{"name": "fdcare-runtime", "kind": null, "uses_default_features": true, "features": [], "optional": false}}{cli_dev_deps}
      ]
    }},
    {{
      "id": "path+file:///repo/crates/fdcare-runtime#0.1.0",
      "name": "fdcare-runtime",
      "version": "0.1.0",
      "features": {{{rt_features_table}}},
      "targets": [
        {{"name": "fdcare_runtime", "kind": ["lib"], "required-features": []}},
        {{"name": "fdcare-lab", "kind": ["bin"], "required-features": [{lab_req_feats}]}}
      ],
      "dependencies": [
        {{"name": "asupersync", "kind": null, "uses_default_features": {rt_default_feats}, "features": [{rt_features_json}], "optional": false}}
      ]
    }},
    {{
      "id": "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0",
      "name": "asupersync",
      "version": "0.7.0",
      "features": {{"default": ["sqlite"], "slim-runtime-profile": [], "process": [], "test-internals": [], "proc-macros": [], "io-uring": []}},
      "targets": [{{"name": "asupersync", "kind": ["lib"], "required-features": []}}],
      "dependencies": []
    }}{extra_packages}
  ],
  "workspace_members": [
    "path+file:///repo/crates/fdcare-cli#0.1.0",
    "path+file:///repo/crates/fdcare-runtime#0.1.0"
  ]
}}"#
        )
    }

    #[test]
    fn equal_sets_pass_and_ignore_feature_order_and_duplicates_with_deterministic_receipt() {
        let json_a = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            "",
            "",
            "",
            "",
            false,
        );
        // Reversed order + duplicate `"process"` must resolve to the exact same canonical set & receipt digest!
        let json_b = clean_metadata_fixture(
            "\"process\", \"slim-runtime-profile\", \"process\"",
            "",
            "",
            "",
            "",
            false,
        );
        let graph_a = parse_cargo_metadata_json(&json_a).expect("parse a");
        let graph_b = parse_cargo_metadata_json(&json_b).expect("parse b");
        let ctx = base_ctx();

        let rec_a = evaluate_feature_parity(&graph_a, &ctx).expect("clean parity a");
        let rec_b = evaluate_feature_parity(&graph_b, &ctx).expect("clean parity b");

        assert!(rec_a.all_three_equal);
        assert_eq!(
            rec_a.expected_features,
            vec!["process".to_owned(), "slim-runtime-profile".to_owned()]
        );
        assert_eq!(rec_a.production.digest, rec_a.lab.digest);
        assert_eq!(rec_a.production.digest, rec_a.cargo_test.digest);
        assert_eq!(rec_a.receipt_digest, rec_b.receipt_digest);
        assert_eq!(rec_a.to_json(), rec_b.to_json());
    }

    #[test]
    fn dev_dependency_enabling_test_internals_refuses_512_with_per_profile_diff() {
        let json = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            "",
            ", {\"name\": \"asupersync\", \"kind\": \"dev\", \"uses_default_features\": false, \"features\": [\"test-internals\"], \"optional\": false}",
            "",
            "",
            false,
        );
        let graph = parse_cargo_metadata_json(&json).expect("parse");
        let errs = evaluate_feature_parity(&graph, &base_ctx())
            .expect_err("dev-dep test-internals must refuse 512");
        assert!(
            errs.iter()
                .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8)
        );
        assert!(errs.iter().any(|e| e.detail.contains("test-internals")));
        // Per-profile diff must show cargo_test has extra+forbidden `test-internals`, while prod/lab are clean.
        let diffs = &errs[0].profile_diffs;
        assert_eq!(diffs.len(), 3);
        assert!(diffs[0].is_clean(), "production should be clean");
        assert!(diffs[1].is_clean(), "lab should be clean");
        assert!(diffs[2].extra.contains(&"test-internals".to_owned()));
        assert!(diffs[2].forbidden.contains(&"test-internals".to_owned()));
    }

    #[test]
    fn transitive_dev_dep_enabling_proc_macros_refuses_512_with_per_profile_diff() {
        let extra = r#",
    {
      "id": "registry+https://github.com/rust-lang/crates.io-index#dev-helper@0.1.0",
      "name": "dev-helper",
      "version": "0.1.0",
      "features": {},
      "targets": [{"name": "dev_helper", "kind": ["lib"], "required-features": []}],
      "dependencies": [
        {"name": "asupersync", "kind": null, "uses_default_features": false, "features": ["proc-macros"], "optional": false}
      ]
    }"#;
        let json = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            extra,
            ", {\"name\": \"dev-helper\", \"kind\": \"dev\", \"uses_default_features\": true, \"features\": [], \"optional\": false}",
            "",
            "",
            false,
        );
        let graph = parse_cargo_metadata_json(&json).expect("parse");
        let errs = evaluate_feature_parity(&graph, &base_ctx())
            .expect_err("transitive dev-dep proc-macros must refuse 512");
        assert!(
            errs.iter()
                .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8)
        );
        assert!(errs.iter().any(|e| e.detail.contains("proc-macros")));
        let test_diff = errs[0]
            .profile_diffs
            .iter()
            .find(|d| d.profile == BuildProfile::CargoTestWorkspace)
            .expect("cargo_test diff");
        assert!(test_diff.extra.contains(&"proc-macros".to_owned()));
        assert!(test_diff.forbidden.contains(&"proc-macros".to_owned()));
    }

    #[test]
    fn lab_harness_with_extra_feature_refuses_512_with_per_profile_diff() {
        let json = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            "",
            "",
            "\"lab-extra\"",
            "\"lab-extra\": [\"asupersync/io-uring\"]",
            false,
        );
        let graph = parse_cargo_metadata_json(&json).expect("parse");
        let errs = evaluate_feature_parity(&graph, &base_ctx())
            .expect_err("lab extra feature must refuse 512");
        assert!(
            errs.iter()
                .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8)
        );
        assert!(errs.iter().any(|e| e.detail.contains("io-uring")));
        let prod_diff = errs[0]
            .profile_diffs
            .iter()
            .find(|d| d.profile == BuildProfile::ProductionFdcare)
            .expect("prod diff");
        let lab_diff = errs[0]
            .profile_diffs
            .iter()
            .find(|d| d.profile == BuildProfile::LabHarness)
            .expect("lab diff");
        assert!(prod_diff.is_clean());
        assert!(lab_diff.extra.contains(&"io-uring".to_owned()));
    }

    #[test]
    fn production_missing_process_refuses_512_with_per_profile_diff() {
        let json = clean_metadata_fixture("\"slim-runtime-profile\"", "", "", "", "", false);
        let graph = parse_cargo_metadata_json(&json).expect("parse");
        let errs = evaluate_feature_parity(&graph, &base_ctx())
            .expect_err("missing process must refuse 512");
        assert!(
            errs.iter()
                .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8)
        );
        assert!(errs.iter().any(|e| e.detail.contains("process")));
        let prod_diff = errs[0]
            .profile_diffs
            .iter()
            .find(|d| d.profile == BuildProfile::ProductionFdcare)
            .expect("prod diff");
        assert!(prod_diff.missing.contains(&"process".to_owned()));
    }

    #[test]
    fn all_features_in_script_default_features_and_ingest_isolation_rules() {
        let clean_json = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            "",
            "",
            "",
            "",
            false,
        );
        let clean_graph = parse_cargo_metadata_json(&clean_json).expect("parse");

        // 1. `--all-features` in a CI script refuses 512.
        let mut ctx_ci = base_ctx();
        ctx_ci.ci_scripts.push((
            "scripts/bad_ci.sh".to_owned(),
            "#!/usr/bin/env bash\ncargo clippy --all-features\n".to_owned(),
        ));
        let errs_ci = evaluate_feature_parity(&clean_graph, &ctx_ci)
            .expect_err("--all-features in script must refuse 512");
        assert_eq!(errs_ci[0].refusal_code, "FDCARE-REF-512");
        assert_eq!(errs_ci[0].exit_code, 8);
        assert!(errs_ci[0].detail.contains("--all-features"));

        // 2. `default-features = true` on asupersync refuses 512.
        let def_json = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            "",
            "",
            "",
            "",
            true,
        );
        let def_graph = parse_cargo_metadata_json(&def_json).expect("parse");
        let errs_def = evaluate_feature_parity(&def_graph, &base_ctx())
            .expect_err("default-features = true must refuse 512");
        assert_eq!(errs_def[0].refusal_code, "FDCARE-REF-512");
        assert_eq!(errs_def[0].exit_code, 8);

        // 3. Ingest closure carrying `fsqlite`'s transitive `asupersync 0.6.2` is isolated and
        //    explicitly ignored by main's feature parity check (passes!).
        let mut ctx_ingest_062 = base_ctx();
        ctx_ingest_062.ingest_closure_isolated = true;
        ctx_ingest_062.ingest_asupersync_versions = vec!["0.6.2".to_owned()];
        let rec = evaluate_feature_parity(&clean_graph, &ctx_ingest_062)
            .expect("isolated ingest 0.6.2 must not break main feature parity");
        assert!(rec.ingest_closure_isolated);
        assert_eq!(rec.ingest_asupersync_versions, vec!["0.6.2".to_owned()]);

        // 4. Unisolated ingest closure refuses 512.
        let mut ctx_unisolated = base_ctx();
        ctx_unisolated.ingest_closure_isolated = false;
        let errs_iso = evaluate_feature_parity(&clean_graph, &ctx_unisolated)
            .expect_err("unisolated ingest must refuse 512");
        assert_eq!(errs_iso[0].refusal_code, "FDCARE-REF-512");
        assert_eq!(errs_iso[0].exit_code, 8);
    }

    #[test]
    fn full_metadata_with_internal_slim_profile_expansion_matches_no_deps_receipt_digest_byte_for_byte()
     {
        // Mimics real `asupersync 0.7.0` where `slim-runtime-profile = ["runtime-core", "native-runtime"]`
        // and `resolve.nodes` contains the expanded internal closure `["native-runtime", "process", "runtime-core", "slim-runtime-profile"]`.
        let full_clean_json = r#"{
  "packages": [
    {
      "id": "path+file:///repo/crates/fdcare-cli#0.1.0",
      "name": "fdcare-cli",
      "version": "0.1.0",
      "features": {},
      "targets": [{"name": "fdcare", "kind": ["bin"], "required-features": []}],
      "dependencies": [
        {"name": "fdcare-runtime", "req": "*", "kind": null, "uses_default_features": true, "features": [], "optional": false}
      ]
    },
    {
      "id": "path+file:///repo/crates/fdcare-runtime#0.1.0",
      "name": "fdcare-runtime",
      "version": "0.1.0",
      "features": {},
      "targets": [
        {"name": "fdcare_runtime", "kind": ["lib"], "required-features": []},
        {"name": "fdcare-lab", "kind": ["bin"], "required-features": []}
      ],
      "dependencies": [
        {"name": "asupersync", "req": "=0.7.0", "kind": null, "uses_default_features": false, "features": ["slim-runtime-profile", "process"], "optional": false}
      ]
    },
    {
      "id": "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0",
      "name": "asupersync",
      "version": "0.7.0",
      "features": {
        "default": ["proc-macros", "runtime-core", "native-runtime", "process"],
        "slim-runtime-profile": ["runtime-core", "native-runtime"],
        "runtime-core": [],
        "native-runtime": [],
        "process": [],
        "proc-macros": [],
        "test-internals": []
      },
      "targets": [{"name": "asupersync", "kind": ["lib"], "required-features": []}],
      "dependencies": []
    }
  ],
  "workspace_members": [
    "path+file:///repo/crates/fdcare-cli#0.1.0",
    "path+file:///repo/crates/fdcare-runtime#0.1.0"
  ],
  "resolve": {
    "nodes": [
      {
        "id": "registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0",
        "features": ["native-runtime", "process", "runtime-core", "slim-runtime-profile"]
      }
    ]
  }
}"#;
        let no_deps_json = clean_metadata_fixture(
            "\"slim-runtime-profile\", \"process\"",
            "",
            "",
            "",
            "",
            false,
        );
        let full_graph = parse_cargo_metadata_json(full_clean_json).expect("parse full");
        let no_deps_graph = parse_cargo_metadata_json(&no_deps_json).expect("parse no-deps");
        let ctx = base_ctx();

        let rec_full = evaluate_feature_parity(&full_graph, &ctx)
            .expect("full metadata with benign internal expansion must pass");
        let rec_no_deps =
            evaluate_feature_parity(&no_deps_graph, &ctx).expect("no-deps fixture must pass");
        assert_eq!(
            rec_full.unified_feature_set_digest,
            rec_no_deps.unified_feature_set_digest
        );
        assert_eq!(rec_full.receipt_digest, rec_no_deps.receipt_digest);

        // Now inject an unexpected external activation (`proc-macros`) appearing ONLY in `resolve.nodes`:
        let leaked_json = full_clean_json.replace(
            "\"features\": [\"native-runtime\", \"process\", \"runtime-core\", \"slim-runtime-profile\"]",
            "\"features\": [\"native-runtime\", \"proc-macros\", \"process\", \"runtime-core\", \"slim-runtime-profile\"]",
        );
        let leaked_graph = parse_cargo_metadata_json(&leaked_json).expect("parse leaked");
        let errs = evaluate_feature_parity(&leaked_graph, &ctx)
            .expect_err("external resolve.nodes proc-macros must refuse 512");
        assert!(
            errs.iter()
                .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8)
        );
        assert!(errs.iter().any(|e| e.detail.contains("proc-macros")));
    }

    #[test]
    fn foreign_asupersync_version_req_refuses_512_even_without_resolve_graph() {
        let json = r#"{
  "packages": [
    {
      "id": "path+file:///repo/crates/fdcare-cli#0.1.0",
      "name": "fdcare-cli",
      "version": "0.1.0",
      "features": {},
      "targets": [{"name": "fdcare", "kind": ["bin"], "required-features": []}],
      "dependencies": [
        {"name": "fdcare-runtime", "req": "*", "kind": null, "uses_default_features": true, "features": [], "optional": false}
      ]
    },
    {
      "id": "path+file:///repo/crates/fdcare-runtime#0.1.0",
      "name": "fdcare-runtime",
      "version": "0.1.0",
      "features": {},
      "targets": [
        {"name": "fdcare_runtime", "kind": ["lib"], "required-features": []},
        {"name": "fdcare-lab", "kind": ["bin"], "required-features": []}
      ],
      "dependencies": [
        {"name": "asupersync", "req": "=0.6.2", "kind": null, "uses_default_features": false, "features": ["slim-runtime-profile", "process"], "optional": false}
      ]
    }
  ],
  "workspace_members": [
    "path+file:///repo/crates/fdcare-cli#0.1.0",
    "path+file:///repo/crates/fdcare-runtime#0.1.0"
  ]
}"#;
        let graph = parse_cargo_metadata_json(json).expect("parse");
        let errs = evaluate_feature_parity(&graph, &base_ctx())
            .expect_err("foreign asupersync =0.6.2 in main must refuse 512");
        assert!(
            errs.iter()
                .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8)
        );
        assert!(
            errs.iter()
                .any(|e| e.rule == "features.foreign_asupersync_version")
        );
        assert!(errs.iter().any(|e| e.detail.contains("0.6.2")));
    }

    #[test]
    fn live_repo_passes_check_features_and_all_six_planted_divergences_refuse_512() {
        let root = real_repo_root();
        let rec_a = check_features(&root).expect("live repo must pass xtask check-features");
        let rec_b = check_features(&root).expect("second live run must pass");

        assert!(rec_a.all_three_equal);
        assert_eq!(
            rec_a.expected_features,
            vec!["process".to_owned(), "slim-runtime-profile".to_owned()]
        );
        assert_eq!(rec_a.production.digest, rec_a.lab.digest);
        assert_eq!(rec_a.production.digest, rec_a.cargo_test.digest);
        assert!(rec_a.ingest_closure_isolated);
        assert_eq!(rec_a.all_features_hits, 0);
        assert_eq!(rec_a.receipt_digest, rec_b.receipt_digest);
        assert!(!rec_a.trace.is_empty());

        let scratch_base = root
            .join("target")
            .join("test-tmp")
            .join(format!("unit-features-planted-{}", std::process::id()));
        for &case in PLANTED_FEATURE_CASES {
            let errs = run_planted_feature_check(&root, case, &scratch_base.join(case))
                .expect_err(&format!("planted case '{case}' must refuse 512"));
            assert!(
                errs.iter()
                    .all(|e| e.refusal_code == "FDCARE-REF-512" && e.exit_code == 8),
                "planted case '{case}' emitted unexpected failure: {errs:?}"
            );
            assert!(
                errs.iter().all(|e| e.rule != "features.planted.setup"
                    && e.rule != "features.cargo_metadata.failed"),
                "planted case '{case}' failed in setup/metadata instead of feature rule: {errs:?}"
            );
            assert!(
                errs[0].fix.contains("its airlock row"),
                "planted case '{case}' must include canonical airlock fix text"
            );
            match case {
                "dev-dep-test-internals" => {
                    assert!(errs.iter().any(|e| e.detail.contains("test-internals")));
                    assert!(errs.iter().any(|e| e.rule == "features.profile_divergence"));
                }
                "transitive-proc-macros" => {
                    assert!(errs.iter().any(|e| e.detail.contains("proc-macros")));
                    assert!(errs.iter().any(|e| e.rule == "features.profile_divergence"));
                }
                "lab-extra-feature" => {
                    assert!(errs.iter().any(|e| e.detail.contains("io-uring")));
                    assert!(errs.iter().any(|e| e.rule == "features.profile_divergence"));
                }
                "prod-missing-process" => {
                    assert!(errs.iter().any(|e| e.detail.contains("process")));
                    assert!(
                        errs.iter()
                            .any(|e| e.rule == "features.adr_sub_02_mismatch")
                    );
                }
                "all-features-script" => {
                    assert!(
                        errs.iter()
                            .any(|e| e.rule == "features.all_features_forbidden")
                    );
                }
                "default-features-enabled" => {
                    assert!(
                        errs.iter()
                            .any(|e| e.rule == "features.default_features_enabled")
                    );
                }
                _ => unreachable!(),
            }
        }
    }
}
