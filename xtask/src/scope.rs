//! Scope, layer, seal, and contract governance checks (`GATE-SCOPE-01`, `GATE-LAYER-01`,
//! `GATE-CONTRACT-01`; plan §17.4, §30.4–§30.9, App. H.17–H.18, H.24; BD-019).
//!
//! All checks operate deterministically on an explicit `repo_root: &Path`, emit machine-readable
//! JSON receipts and gate records, and run per-module (never merely per-crate) so the §30.5 layer
//! law (`INV-SCOPE-2`), ADJ-5 (`fdcare-gym::score` -> `fdcare-acct::simfold` prohibition), and
//! `utter::seal` call-site restrictions hold before any M2 crate split.
//!
//! Std-only + `fdcare-core` (S0); `#![forbid(unsafe_code)]`; zero panics on non-ASCII source text.

#![forbid(unsafe_code)]

pub(crate) mod command_scope;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{Milestone, RowStatus};

use crate::toml_lite::{self, Document, Value};
use crate::workspace::{CheckFailure, REQUIRED_CONTRACT_HEADINGS, normalize_heading};

/// Closure identifier in `registries/allowlist.toml` (e.g., `"main"`, `"ingest"`).
pub type ClosureId = String;

/// Crate package name (kebab-case, e.g., `"fdcare-world"`).
pub type CrateName = String;

/// Binary target name (e.g., `"fdcare"`, `"fdcare-sealer"`, `"fdcare-lab"`).
pub type BinName = String;

/// Parsed `[[milestone]]` row of `registries/allowlist.toml` (`FMT-ALLOW-1`, plan §30.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneAllowlist {
    pub id: String,
    pub milestone: Milestone,
    pub status: RowStatus,
    pub crates: BTreeMap<ClosureId, Vec<CrateName>>,
    pub bins: Vec<(CrateName, BinName)>,
    pub never_shipped_bins: Vec<(CrateName, BinName)>,
    pub max_main_crates: Option<u16>,
    pub verb_ceiling: Milestone,
}

/// Parsed `[[crate]]` atlas row from `registries/allowlist.toml` (plan §30.4, App. H.17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasCrateRow {
    pub id: String,
    pub name: CrateName,
    pub closure: ClosureId,
    pub path: String,
    pub layer: String,
    pub created: Milestone,
    pub status: RowStatus,
    pub split_modules: Vec<SplitModuleSpec>,
}

/// Planned future-crate boundary module listed on an atlas `[[crate]]` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitModuleSpec {
    pub module: String,
    pub later_crate: String,
    pub unlock: Milestone,
}

/// Parsed `registries/allowlist.toml` document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAllowlist {
    pub active_milestone: Milestone,
    pub milestones: Vec<MilestoneAllowlist>,
    pub atlas_crates: Vec<AtlasCrateRow>,
}

/// Report returned by [`check_allowlist_full`] (`GATE-SCOPE-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowlistCheckReport {
    pub active_milestone: Milestone,
    pub active_row: MilestoneAllowlist,
    pub max_main_crates: usize,
    pub main_crates: Vec<CrateName>,
    pub ingest_crates: Vec<CrateName>,
    pub bins: Vec<(CrateName, BinName)>,
    pub active_verbs: usize,
    pub(crate) command_inventory: Option<command_scope::Inventory>,
    pub inert_future_verbs: usize,
    pub inert_future_milestones: usize,
    pub repo_digest: String,
}

/// Layer classification per plan §30.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// `fdcare-core` (std-only; stable-checkable; sole main crate linked by ingest).
    S0,
    /// Pure domain kernels: `K(0)=fdcare-claim`, `K(1)=fdcare-law`, `K(2)=fdcare-world` (+ M2 splits),
    /// `K(3)=fdcare-gym | fdcare-acct`.
    K(u8),
    /// `fdcare-ledger` (I/O through `Store` trait implemented in E).
    S1,
    /// `fdcare-runtime`, `fdcare-bridge` (sans-I/O executed by runtime).
    E,
    /// `fdcare-cli`, `fdcare-mcp`.
    U,
    /// `fdcare-sealer` (isolated OS user; depends on S0, K only; nothing depends on it).
    BSealer,
    /// `fdcare-authd` (isolated OS user; depends on S0, K, E; nothing depends on it).
    BAuthd,
    /// `xtask` (tooling; may depend on anything; never a production dependency).
    T,
    /// `fdcare-ingest` (separate closure; links only S0 `fdcare-core` among main crates).
    Ingest,
}

/// Map a crate name (kebab-case or snake_case) to its §30.5 [`Layer`].
#[must_use]
pub fn crate_layer(crate_name: &str) -> Option<Layer> {
    match canonical_crate_name(crate_name).as_str() {
        "fdcare-core" => Some(Layer::S0),
        "fdcare-claim" => Some(Layer::K(0)),
        "fdcare-law" => Some(Layer::K(1)),
        "fdcare-world" | "fdcare-authz" | "fdcare-effects" | "fdcare-demand" | "fdcare-decide"
        | "fdcare-cards" => Some(Layer::K(2)),
        "fdcare-gym" | "fdcare-acct" => Some(Layer::K(3)),
        "fdcare-ledger" => Some(Layer::S1),
        "fdcare-runtime" | "fdcare-bridge" => Some(Layer::E),
        "fdcare-cli" | "fdcare-mcp" => Some(Layer::U),
        "fdcare-sealer" => Some(Layer::BSealer),
        "fdcare-authd" => Some(Layer::BAuthd),
        "xtask" => Some(Layer::T),
        "fdcare-ingest" => Some(Layer::Ingest),
        _ => None,
    }
}

/// Normalize a Rust crate identifier (`fdcare_world`) to canonical kebab-case (`fdcare-world`).
#[must_use]
pub fn canonical_crate_name(raw: &str) -> String {
    raw.replace('_', "-")
}

/// Per-module identity used by the §30.5 module-level layer law and reachability checker.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleId {
    pub crate_name: CrateName,
    pub module_path: Vec<String>,
}

impl ModuleId {
    /// Construct a [`ModuleId`] with canonical kebab-case crate name.
    #[must_use]
    pub fn new(crate_name: impl AsRef<str>, module_path: Vec<String>) -> Self {
        Self {
            crate_name: canonical_crate_name(crate_name.as_ref()),
            module_path,
        }
    }

    /// Parse `"fdcare-world::authz::sub"` or `"fdcare-core"` into a [`ModuleId`].
    #[must_use]
    pub fn parse(spec: &str) -> Self {
        let mut parts = spec.split("::").filter(|s| !s.is_empty());
        let crate_name = parts.next().unwrap_or("");
        let module_path = parts.map(str::to_owned).collect();
        Self::new(crate_name, module_path)
    }

    /// Canonical display string (`crate` or `crate::a::b`).
    #[must_use]
    pub fn display_path(&self) -> String {
        if self.module_path.is_empty() {
            self.crate_name.clone()
        } else {
            format!("{}::{}", self.crate_name, self.module_path.join("::"))
        }
    }

    /// Returns `Some("authz" | "effects" | "utter")` if this module is one of the §30.5
    /// isolated `fdcare-world` boundary modules (`INV-SCOPE-2`), or a submodule thereof.
    #[must_use]
    pub fn world_boundary_root(&self) -> Option<&'static str> {
        if self.crate_name != "fdcare-world" {
            return None;
        }
        match self.module_path.first().map(String::as_str) {
            Some("authz") => Some("authz"),
            Some("effects") => Some("effects"),
            Some("utter") => Some("utter"),
            _ => None,
        }
    }

    /// True for `fdcare-gym::score` and any submodule thereof (ADJ-5).
    #[must_use]
    pub fn is_gym_score(&self) -> bool {
        self.crate_name == "fdcare-gym"
            && self.module_path.first().map(String::as_str) == Some("score")
    }

    /// True for `fdcare-acct::simfold` and any submodule thereof (ADJ-5).
    #[must_use]
    pub fn is_acct_simfold(&self) -> bool {
        self.crate_name == "fdcare-acct"
            && self.module_path.first().map(String::as_str) == Some("simfold")
    }

    /// True if `self` equals `owner` or is a submodule of `owner`.
    #[must_use]
    pub fn is_within_module(&self, owner: &ModuleId) -> bool {
        self.crate_name == owner.crate_name
            && self.module_path.len() >= owner.module_path.len()
            && self.module_path[..owner.module_path.len()] == owner.module_path[..]
    }
}

/// Directed dependency edge between two modules, with optional source provenance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModuleEdge {
    pub from: ModuleId,
    pub to: ModuleId,
    pub source_note: String,
}

/// Directed graph of modules and their dependencies for §30.5 layer verification.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleGraph {
    pub nodes: BTreeSet<ModuleId>,
    pub edges: Vec<ModuleEdge>,
}

impl ModuleGraph {
    /// Insert a module node.
    pub fn add_node(&mut self, node: ModuleId) {
        self.nodes.insert(node);
    }

    /// Insert a directed edge `from -> to` and ensure both endpoints exist as nodes.
    pub fn add_edge(&mut self, from: ModuleId, to: ModuleId, source_note: impl Into<String>) {
        self.nodes.insert(from.clone());
        self.nodes.insert(to.clone());
        self.edges.push(ModuleEdge {
            from,
            to,
            source_note: source_note.into(),
        });
    }
}

/// Violation detected on a [`ModuleGraph`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GraphViolation {
    pub from: ModuleId,
    pub to: ModuleId,
    pub kind: ViolationKind,
    pub reason: &'static str,
}

/// Whether a [`GraphViolation`] is a direct edge, a transitive forbidden path, or a cross-crate cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationKind {
    DirectEdge,
    TransitiveReachable,
    CrossCrateCycle,
}

/// Exact §30.5 direct-edge admissibility predicate between two modules.
pub fn module_direct_edge_allowed(from: &ModuleId, to: &ModuleId) -> Result<(), &'static str> {
    if from.is_gym_score() && to.is_acct_simfold() {
        return Err("ADJ-5: fdcare-gym::score may never depend on fdcare-acct::simfold");
    }

    let Some(from_layer) = crate_layer(&from.crate_name) else {
        return Err("source crate has no §30.5 layer assignment");
    };
    let Some(to_layer) = crate_layer(&to.crate_name) else {
        return Err("target crate has no §30.5 layer assignment");
    };

    if from.crate_name == to.crate_name {
        if from == to {
            return Ok(());
        }
        // INV-SCOPE-2 (§30.5): `fdcare-world::{authz, effects, utter}` use S0, `fdcare-claim`,
        // `fdcare-law`, their own submodules, and each other's public types only — never sibling
        // non-boundary world modules.
        if from.world_boundary_root().is_some() && to.world_boundary_root().is_none() {
            return Err(
                "INV-SCOPE-2: fdcare-world boundary module (authz/effects/utter) may not import non-boundary world modules",
            );
        }
        return Ok(());
    }

    // Nothing outside layer T depends on layer B, layer T, or the ingest closure.
    if matches!(
        to_layer,
        Layer::BSealer | Layer::BAuthd | Layer::T | Layer::Ingest
    ) && !matches!(from_layer, Layer::T)
    {
        return Err("nothing outside xtask (T) may depend on layer B, layer T, or ingest");
    }

    let allowed = match from_layer {
        Layer::S0 => false,
        Layer::K(rank) => match to_layer {
            Layer::S0 => true,
            Layer::K(to_rank) => to_rank < rank,
            _ => false,
        },
        Layer::S1 => matches!(to_layer, Layer::S0 | Layer::K(_)),
        Layer::E => match to_layer {
            Layer::S0 | Layer::K(_) | Layer::S1 => true,
            Layer::E => from.crate_name == "fdcare-runtime" && to.crate_name == "fdcare-bridge",
            _ => false,
        },
        Layer::U => matches!(to_layer, Layer::S0 | Layer::K(_) | Layer::S1 | Layer::E),
        Layer::BSealer => matches!(to_layer, Layer::S0 | Layer::K(_)),
        Layer::BAuthd => matches!(to_layer, Layer::S0 | Layer::K(_) | Layer::E),
        Layer::T => true,
        Layer::Ingest => matches!(to_layer, Layer::S0),
    };

    if allowed {
        Ok(())
    } else if matches!(from_layer, Layer::K(_)) {
        Err("§30.5 K-layer module may depend only on S0 and strictly lower K layers")
    } else {
        Err("§30.5 layer back-edge or forbidden cross-layer dependency")
    }
}

/// Exact §30.5 transitive reachability admissibility predicate for any reachable pair `from ->* to`.
///
/// Closed under all legal direct edges: e.g. `fdcare-authd (BAuthd) -> fdcare-runtime (E) -> fdcare-ledger (S1)`
/// is legal transitively even though `BAuthd -> S1` is disallowed as a direct edge.
pub fn module_reachable_pair_allowed(from: &ModuleId, to: &ModuleId) -> Result<(), &'static str> {
    if from.is_gym_score() && to.is_acct_simfold() {
        return Err("ADJ-5: fdcare-gym::score may never reach fdcare-acct::simfold");
    }
    if from == to {
        return Ok(());
    }

    let Some(from_layer) = crate_layer(&from.crate_name) else {
        return Err("source crate has no §30.5 layer assignment");
    };
    let Some(to_layer) = crate_layer(&to.crate_name) else {
        return Err("target crate has no §30.5 layer assignment");
    };

    if from.crate_name == to.crate_name {
        if from.world_boundary_root().is_some() && to.world_boundary_root().is_none() {
            return Err(
                "INV-SCOPE-2: fdcare-world boundary module (authz/effects/utter) may not reach non-boundary world modules",
            );
        }
        return Ok(());
    }

    if matches!(
        to_layer,
        Layer::BSealer | Layer::BAuthd | Layer::T | Layer::Ingest
    ) && !matches!(from_layer, Layer::T)
    {
        return Err("nothing outside xtask (T) may reach layer B, layer T, or ingest");
    }

    let allowed = match from_layer {
        Layer::S0 => false,
        Layer::K(rank) => match to_layer {
            Layer::S0 => true,
            Layer::K(to_rank) => to_rank < rank,
            _ => false,
        },
        Layer::S1 => matches!(to_layer, Layer::S0 | Layer::K(_)),
        Layer::E => match to_layer {
            Layer::S0 | Layer::K(_) | Layer::S1 => true,
            Layer::E => from.crate_name == "fdcare-runtime" && to.crate_name == "fdcare-bridge",
            _ => false,
        },
        Layer::U => matches!(to_layer, Layer::S0 | Layer::K(_) | Layer::S1 | Layer::E),
        Layer::BSealer => matches!(to_layer, Layer::S0 | Layer::K(_)),
        Layer::BAuthd => matches!(to_layer, Layer::S0 | Layer::K(_) | Layer::S1 | Layer::E),
        Layer::T => true,
        Layer::Ingest => matches!(to_layer, Layer::S0),
    };

    if allowed {
        Ok(())
    } else {
        Err("§30.5 transitive layer back-edge or forbidden reachability")
    }
}

/// Fast per-module layer checker: validates all direct edges and performs per-source BFS
/// reachability to catch multi-hop forbidden paths (`score ->* simfold`, boundary escapes,
/// transitive layer back-edges, and cross-crate cycles).
#[must_use]
pub fn check_module_graph(graph: &ModuleGraph) -> Vec<GraphViolation> {
    let nodes: Vec<&ModuleId> = graph.nodes.iter().collect();
    let idx_map: BTreeMap<&ModuleId, usize> =
        nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let n = nodes.len();

    let mut adj: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    let mut violations: BTreeSet<GraphViolation> = BTreeSet::new();

    for edge in &graph.edges {
        if let (Some(&u), Some(&v)) = (idx_map.get(&edge.from), idx_map.get(&edge.to)) {
            adj[u].insert(v);
            if let Err(reason) = module_direct_edge_allowed(nodes[u], nodes[v]) {
                violations.insert(GraphViolation {
                    from: nodes[u].clone(),
                    to: nodes[v].clone(),
                    kind: ViolationKind::DirectEdge,
                    reason,
                });
            }
        }
    }

    // BFS from every node to verify transitive reachability invariants and cross-crate acyclicity.
    let mut reachable: Vec<Vec<bool>> = vec![vec![false; n]; n];
    let mut queue: VecDeque<usize> = VecDeque::new();
    for src in 0..n {
        queue.clear();
        for &nbr in &adj[src] {
            if !reachable[src][nbr] {
                reachable[src][nbr] = true;
                queue.push_back(nbr);
            }
        }
        while let Some(cur) = queue.pop_front() {
            for &nxt in &adj[cur] {
                if !reachable[src][nxt] {
                    reachable[src][nxt] = true;
                    queue.push_back(nxt);
                }
            }
        }
    }

    for i in 0..n {
        for j in 0..n {
            if !reachable[i][j] {
                continue;
            }
            if i != j
                && let Err(reason) = module_reachable_pair_allowed(nodes[i], nodes[j])
            {
                violations.insert(GraphViolation {
                    from: nodes[i].clone(),
                    to: nodes[j].clone(),
                    kind: ViolationKind::TransitiveReachable,
                    reason,
                });
            }
            if nodes[i].crate_name != nodes[j].crate_name && reachable[j][i] {
                violations.insert(GraphViolation {
                    from: nodes[i].clone(),
                    to: nodes[j].clone(),
                    kind: ViolationKind::CrossCrateCycle,
                    reason: "§30.5 cross-crate dependency cycle is forbidden",
                });
            }
        }
    }

    violations.into_iter().collect()
}

/// Independent brute-force Floyd-Warshall ($O(N^3)$) reachability oracle over a [`ModuleGraph`].
///
/// Used by `unit:xtask::scope` property tests to prove [`check_module_graph`] agrees with full
/// transitive closure on random module graphs.
#[must_use]
pub fn brute_force_reachability_oracle(graph: &ModuleGraph) -> Vec<GraphViolation> {
    let nodes: Vec<&ModuleId> = graph.nodes.iter().collect();
    let idx_map: BTreeMap<&ModuleId, usize> =
        nodes.iter().enumerate().map(|(i, n)| (*n, i)).collect();
    let n = nodes.len();

    let mut direct = vec![vec![false; n]; n];
    let mut reach = vec![vec![false; n]; n];
    for edge in &graph.edges {
        if let (Some(&u), Some(&v)) = (idx_map.get(&edge.from), idx_map.get(&edge.to)) {
            direct[u][v] = true;
            reach[u][v] = true;
        }
    }

    for k in 0..n {
        for i in 0..n {
            for j in 0..n {
                if reach[i][k] && reach[k][j] {
                    reach[i][j] = true;
                }
            }
        }
    }

    let mut violations: BTreeSet<GraphViolation> = BTreeSet::new();
    for i in 0..n {
        for j in 0..n {
            if direct[i][j]
                && let Err(reason) = module_direct_edge_allowed(nodes[i], nodes[j])
            {
                violations.insert(GraphViolation {
                    from: nodes[i].clone(),
                    to: nodes[j].clone(),
                    kind: ViolationKind::DirectEdge,
                    reason,
                });
            }
            if reach[i][j] {
                if i != j
                    && let Err(reason) = module_reachable_pair_allowed(nodes[i], nodes[j])
                {
                    violations.insert(GraphViolation {
                        from: nodes[i].clone(),
                        to: nodes[j].clone(),
                        kind: ViolationKind::TransitiveReachable,
                        reason,
                    });
                }
                if nodes[i].crate_name != nodes[j].crate_name && reach[j][i] {
                    violations.insert(GraphViolation {
                        from: nodes[i].clone(),
                        to: nodes[j].clone(),
                        kind: ViolationKind::CrossCrateCycle,
                        reason: "§30.5 cross-crate dependency cycle is forbidden",
                    });
                }
            }
        }
    }

    violations.into_iter().collect()
}

/// Parsed `[[seal]]` row of `registries/seals.toml` (plan §17.4, §30.5, App. H.24).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealRow {
    pub id: String,
    pub fn_path: String,
    pub leaf_fn: String,
    pub owner_module: ModuleId,
    pub declaring_module: ModuleId,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Report returned by [`check_seals`] (`GATE-LAYER-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealsCheckReport {
    pub active_seals: usize,
    pub files_scanned: usize,
    pub authorized_call_sites: usize,
    pub repo_digest: String,
}

/// Report returned by [`check_layers_full`] (`GATE-LAYER-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerCheckReport {
    pub checked_crates: usize,
    pub checked_modules: usize,
    pub core_dependency_count: usize,
    pub checked_edges: usize,
    pub active_seals: usize,
    pub repo_digest: String,
}

/// Report returned by [`check_contracts_full`] (`GATE-CONTRACT-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractCheckReport {
    pub checked_crates: Vec<CrateName>,
    pub checked_boundary_modules: Vec<String>,
    pub refusal_citations_verified: usize,
    pub defined_refusal_codes: usize,
    pub repo_digest: String,
}

/// Machine-readable gate receipt emitted by every BD-019 scope check (plan §34.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeGateReceipt {
    pub gate_id: &'static str,
    pub command: String,
    pub repo_digest: String,
    pub counts: BTreeMap<String, usize>,
    pub outcome: &'static str,
    pub ok: bool,
    pub exit_code: i32,
    pub refusal_code: Option<&'static str>,
    pub refusal_name: Option<&'static str>,
    pub refusal_fix: Option<&'static str>,
    pub findings: Vec<CheckFailure>,
}

impl ScopeGateReceipt {
    /// Render a deterministic single-line JSON receipt suitable for `xtask e2e` JSON-path assertions.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut counts_parts = Vec::with_capacity(self.counts.len());
        for (k, v) in &self.counts {
            counts_parts.push(format!("\"{}\":{v}", json_escape(k)));
        }
        let counts_json = format!("{{{}}}", counts_parts.join(","));

        let mut findings_parts = Vec::with_capacity(self.findings.len());
        for f in &self.findings {
            findings_parts.push(format!(
                "{{\"code\":\"{}\",\"name\":\"{}\",\"exit_code\":{},\"fix\":\"{}\",\"detail\":\"{}\"}}",
                json_escape(f.code),
                json_escape(f.name),
                f.exit_code,
                json_escape(f.fix),
                json_escape(&f.detail),
            ));
        }
        let findings_json = format!("[{}]", findings_parts.join(","));

        let refusal_code_json = self
            .refusal_code
            .map_or_else(|| "null".to_owned(), |c| format!("\"{}\"", json_escape(c)));
        let refusal_name_json = self
            .refusal_name
            .map_or_else(|| "null".to_owned(), |n| format!("\"{}\"", json_escape(n)));
        let refusal_fix_json = self
            .refusal_fix
            .map_or_else(|| "null".to_owned(), |f| format!("\"{}\"", json_escape(f)));

        format!(
            "{{\"ok\":{},\"gate_id\":\"{}\",\"command\":\"{}\",\"repo_digest\":\"{}\",\"outcome\":\"{}\",\"exit_code\":{},\"refusal_code\":{},\"refusal_name\":{},\"refusal_fix\":{},\"counts\":{},\"findings\":{}}}",
            self.ok,
            json_escape(self.gate_id),
            json_escape(&self.command),
            json_escape(&self.repo_digest),
            json_escape(self.outcome),
            self.exit_code,
            refusal_code_json,
            refusal_name_json,
            refusal_fix_json,
            counts_json,
            findings_json,
        )
    }
}

// ============================================================================
// Allowlist parsing and GATE-SCOPE-01 (`xtask check-allowlist`)
// ============================================================================

/// Parse `registries/allowlist.toml` (`FMT-ALLOW-1`) into typed [`ParsedAllowlist`].
pub fn parse_allowlist_file(repo_root: &Path) -> Result<ParsedAllowlist, Vec<CheckFailure>> {
    let path = repo_root.join("registries").join("allowlist.toml");
    let doc = read_toml_doc(&path, CheckFailure::not_on_allowlist).map_err(|f| vec![f])?;
    let mut failures = Vec::new();

    let active_ms_str = doc
        .get_path(&["meta", "active_milestone"])
        .and_then(Value::as_str)
        .unwrap_or("");
    let Some(active_milestone) = Milestone::parse(active_ms_str) else {
        return Err(vec![CheckFailure::not_on_allowlist(format!(
            "registries/allowlist.toml [meta] active_milestone '{active_ms_str}' is missing or invalid"
        ))]);
    };

    let milestone_vals = doc
        .get("milestone")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            vec![CheckFailure::not_on_allowlist(
                "registries/allowlist.toml missing [[milestone]] rows",
            )]
        })?;

    let mut milestones = Vec::new();
    for (idx, row) in milestone_vals.iter().enumerate() {
        let id = row
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let ms_str = row.get("milestone").and_then(Value::as_str).unwrap_or("");
        let Some(milestone) = Milestone::parse(ms_str) else {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "registries/allowlist.toml [[milestone]][{idx}] has invalid milestone '{ms_str}'"
            )));
            continue;
        };
        let status_str = row.get("status").and_then(Value::as_str).unwrap_or("");
        let Some(status) = RowStatus::parse(status_str) else {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "registries/allowlist.toml [[milestone]] '{id}' has invalid status '{status_str}'"
            )));
            continue;
        };

        let max_main_crates = match row.get("max_main_crates") {
            None => None,
            Some(v) => match v.as_int().and_then(|n| u16::try_from(n).ok()) {
                Some(n) => Some(n),
                None => {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "registries/allowlist.toml [[milestone]] '{id}' has invalid max_main_crates"
                    )));
                    None
                }
            },
        };

        let vc_str = row
            .get("verb_ceiling")
            .and_then(Value::as_str)
            .unwrap_or(ms_str);
        let Some(verb_ceiling) = Milestone::parse(vc_str) else {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "registries/allowlist.toml [[milestone]] '{id}' has invalid verb_ceiling '{vc_str}'"
            )));
            continue;
        };

        let mut crates = BTreeMap::new();
        if let Some(tbl) = row.get("crates").and_then(Value::as_table) {
            for (closure, val) in tbl {
                crates.insert(closure.clone(), string_list(Some(val)));
            }
        }

        let bins = parse_bin_pairs(row.get("bins"));
        let never_shipped_bins = parse_bin_pairs(row.get("never_shipped_bins"));

        milestones.push(MilestoneAllowlist {
            id,
            milestone,
            status,
            crates,
            bins,
            never_shipped_bins,
            max_main_crates,
            verb_ceiling,
        });
    }

    let mut atlas_crates = Vec::new();
    if let Some(crate_vals) = doc.get("crate").and_then(Value::as_array) {
        for (idx, row) in crate_vals.iter().enumerate() {
            let id = row
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let name = row
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let closure = row
                .get("closure")
                .and_then(Value::as_str)
                .unwrap_or("main")
                .to_owned();
            let path = row
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let layer = row
                .get("layer")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let created_str = row.get("created").and_then(Value::as_str).unwrap_or("M0");
            let Some(created) = Milestone::parse(created_str) else {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "registries/allowlist.toml [[crate]][{idx}] '{name}' has invalid created milestone '{created_str}'"
                )));
                continue;
            };
            let status_str = row
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("active");
            let Some(status) = RowStatus::parse(status_str) else {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "registries/allowlist.toml [[crate]][{idx}] '{name}' has invalid status '{status_str}'"
                )));
                continue;
            };

            let mut split_modules = Vec::new();
            if let Some(mods) = row.get("modules").and_then(Value::as_array) {
                for m in mods {
                    let mod_name = m
                        .get("module")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let later_crate = m
                        .get("later_crate")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let unlock_str = m.get("unlock").and_then(Value::as_str).unwrap_or("M0");
                    let unlock = Milestone::parse(unlock_str).unwrap_or(Milestone::M0);
                    if !mod_name.is_empty() && !later_crate.is_empty() {
                        split_modules.push(SplitModuleSpec {
                            module: mod_name,
                            later_crate,
                            unlock,
                        });
                    }
                }
            }

            atlas_crates.push(AtlasCrateRow {
                id,
                name,
                closure,
                path,
                layer,
                created,
                status,
                split_modules,
            });
        }
    }

    if !failures.is_empty() {
        return Err(failures);
    }

    Ok(ParsedAllowlist {
        active_milestone,
        milestones,
        atlas_crates,
    })
}

/// Full `GATE-SCOPE-01` check (`xtask check-allowlist`):
/// verifies workspace members, `crates/*`, `closures/*`, bins (including `[[bin]]`, `src/main.rs`,
/// `src/bin/*.rs`, `src/bin/*/main.rs`), `<= 12` main crates through M1, inert future-milestone
/// rows, atlas rows, and `registries/verbs.toml` against `verb_ceiling` (`INV-SCOPE-1`).
pub fn check_allowlist_full(repo_root: &Path) -> Result<AllowlistCheckReport, Vec<CheckFailure>> {
    let parsed = parse_allowlist_file(repo_root)?;
    let mut failures = Vec::new();

    let active_milestone = parsed.active_milestone;
    let Some(active_row) = parsed
        .milestones
        .iter()
        .find(|m| m.milestone == active_milestone)
        .cloned()
    else {
        return Err(vec![CheckFailure::not_on_allowlist(format!(
            "registries/allowlist.toml has no [[milestone]] row for active_milestone '{}'",
            active_milestone.as_str()
        ))]);
    };

    if active_row.status != RowStatus::Active {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "active milestone '{}' row must have status = \"active\", found '{}'",
            active_milestone.as_str(),
            active_row.status.as_str()
        )));
    }

    // Future milestone rows above active_milestone must remain inert (`status != active`).
    let mut inert_future_milestones = 0usize;
    for row in &parsed.milestones {
        if row.milestone > active_milestone {
            if row.status == RowStatus::Active {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "future milestone row '{}' (above active '{}') cannot have status = \"active\"",
                    row.milestone.as_str(),
                    active_milestone.as_str()
                )));
            } else {
                inert_future_milestones += 1;
            }
        }
    }

    // ADR-SCOPE-02: main holds <= 12 crates through M1.
    let raw_max_main = active_row.max_main_crates.unwrap_or(12);
    if raw_max_main == 0
        || (matches!(active_milestone, Milestone::M0 | Milestone::M1) && raw_max_main > 12)
    {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "active milestone '{}' max_main_crates must be in 1..=12, found {raw_max_main}",
            active_milestone.as_str()
        )));
    }
    let max_main = usize::from(raw_max_main).min(
        if matches!(active_milestone, Milestone::M0 | Milestone::M1) {
            12
        } else {
            usize::from(raw_max_main)
        },
    );

    if active_row.verb_ceiling > active_milestone {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "active milestone '{}' verb_ceiling '{}' cannot exceed active_milestone",
            active_milestone.as_str(),
            active_row.verb_ceiling.as_str()
        )));
    }

    let allowed_main: BTreeSet<String> = active_row
        .crates
        .get("main")
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let allowed_ingest: BTreeSet<String> = active_row
        .crates
        .get("ingest")
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let allowed_closures: BTreeSet<String> = active_row
        .crates
        .keys()
        .filter(|k| k.as_str() != "main")
        .cloned()
        .collect();
    let allowed_bins: BTreeSet<(String, String)> = active_row.bins.iter().cloned().collect();

    if allowed_main.len() > max_main {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "allowlist row '{}' lists {} main crates, exceeding max_main_crates ({max_main})",
            active_milestone.as_str(),
            allowed_main.len()
        )));
    }

    let (root_doc, crates) = discover_workspace_crates(repo_root)?;

    // Root `[workspace] exclude` must isolate every active satellite closure.
    let excludes: BTreeSet<String> = string_list(root_doc.get_path(&["workspace", "exclude"]))
        .into_iter()
        .collect();
    for closure in &allowed_closures {
        let rel = format!("closures/{closure}");
        if !excludes.contains(&rel) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "root Cargo.toml [workspace] exclude must list \"{rel}\""
            )));
        }
    }

    // Check `closures/*` directories on disk so no off-list satellite closure exists.
    let closures_dir = repo_root.join("closures");
    for path in sorted_dir_paths(&closures_dir) {
        if path.is_dir()
            && let Some(dir_name) = path.file_name().and_then(|s| s.to_str())
            && !allowed_closures.contains(dir_name)
        {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "satellite closure directory closures/{dir_name} is outside active {} allowlist",
                active_milestone.as_str()
            )));
        }
    }

    let mut actual_main = Vec::new();
    let mut actual_ingest = Vec::new();
    let mut actual_bins = Vec::new();

    for krate in &crates {
        match krate.closure.as_str() {
            "main" => {
                actual_main.push(krate.name.clone());
                if !allowed_main.contains(&krate.name) {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "main workspace member '{}' is not on active {} allowlist",
                        krate.name,
                        active_milestone.as_str()
                    )));
                }
            }
            "ingest" => {
                actual_ingest.push(krate.name.clone());
                if !allowed_ingest.contains(&krate.name) {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "ingest closure crate '{}' is not on active {} allowlist",
                        krate.name,
                        active_milestone.as_str()
                    )));
                }
            }
            other => {
                let allowed_for_closure = active_row.crates.get(other);
                if !allowed_for_closure.is_some_and(|list| list.contains(&krate.name)) {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "closure '{other}' crate '{}' is not on active {} allowlist",
                        krate.name,
                        active_milestone.as_str()
                    )));
                }
            }
        }

        for bin_pair in discover_bins_for_crate(krate) {
            if !allowed_bins.contains(&bin_pair) {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "binary target '{}' in crate '{}' is not on active {} allowlist",
                    bin_pair.1,
                    bin_pair.0,
                    active_milestone.as_str()
                )));
            }
            actual_bins.push(bin_pair);
        }
    }

    if actual_main.len() > max_main {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "main workspace has {} crates, exceeding max_main_crates ({max_main})",
            actual_main.len()
        )));
    }

    let actual_main_set: BTreeSet<String> = actual_main.iter().cloned().collect();
    for expected in &allowed_main {
        if !actual_main_set.contains(expected) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "allowlisted {} main crate '{expected}' is missing from workspace members",
                active_milestone.as_str()
            )));
        }
    }
    let actual_ingest_set: BTreeSet<String> = actual_ingest.iter().cloned().collect();
    for expected in &allowed_ingest {
        if !actual_ingest_set.contains(expected) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "allowlisted {} ingest crate '{expected}' is missing from closures/ingest",
                active_milestone.as_str()
            )));
        }
    }

    // Check `crates/*` directories on disk so no off-list crate directory exists.
    let crates_dir = repo_root.join("crates");
    if crates_dir.is_dir() {
        for path in sorted_dir_paths(&crates_dir) {
            if path.is_dir()
                && let Some(dir_name) = path.file_name().and_then(|s| s.to_str())
                && !allowed_main.contains(dir_name)
            {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "directory crates/{dir_name} is outside active {} allowlist",
                    active_milestone.as_str()
                )));
            }
        }
    } else {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "crates/ directory missing at {}",
            rel_display(repo_root, &crates_dir)
        )));
    }

    // Verify atlas rows: every active crate has an active atlas row; future atlas rows stay inert.
    let mut active_atlas_names = BTreeSet::new();
    for row in &parsed.atlas_crates {
        if row.created > active_milestone && row.status == RowStatus::Active {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "atlas crate row '{}' (created {}) cannot be status = \"active\" at {}",
                row.name,
                row.created.as_str(),
                active_milestone.as_str()
            )));
        }
        if row.status == RowStatus::Active && row.created <= active_milestone {
            active_atlas_names.insert(row.name.clone());
        }
    }
    for name in allowed_main.iter().chain(allowed_ingest.iter()) {
        if !active_atlas_names.contains(name) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "active crate '{name}' missing active [[crate]] atlas row in registries/allowlist.toml"
            )));
        }
    }

    // Enforce `registries/verbs.toml` against `active_row.verb_ceiling` (INV-SCOPE-1, §30.6, §30.9).
    let verbs = fs::read_to_string(repo_root.join("registries/verbs.toml"))
        .map_err(|e| e.to_string())
        .and_then(|s| fdcare_core::registry::parse_toml(&s).map_err(|e| e.to_string()));
    let (active_verbs, inert_future_verbs, command_inventory) = match verbs {
        Ok(doc) => {
            let (active, future) =
                check_verbs_against_ceiling(&doc, active_row.verb_ceiling, &mut failures);
            let inventory = (active_milestone == Milestone::M0).then(|| command_scope::assess(&doc));
            if let Some(report) = &inventory {
                failures.extend(report.defects.iter().cloned().map(CheckFailure::not_on_allowlist));
            }
            (active, future, inventory)
        }
        Err(e) => {
            failures.push(CheckFailure::not_on_allowlist(format!("registries/verbs.toml: {e}")));
            (0, 0, None)
        }
    };

    if failures.is_empty() {
        let repo_digest = compute_scope_repo_digest(repo_root);
        Ok(AllowlistCheckReport {
            active_milestone,
            active_row,
            max_main_crates: max_main,
            main_crates: actual_main,
            ingest_crates: actual_ingest,
            bins: actual_bins,
            active_verbs,
            command_inventory,
            inert_future_verbs,
            inert_future_milestones,
            repo_digest,
        })
    } else {
        Err(failures)
    }
}

fn check_verbs_against_ceiling(
    doc: &fdcare_core::registry::TomlDocument,
    verb_ceiling: Milestone,
    failures: &mut Vec<CheckFailure>,
) -> (usize, usize) {
    use fdcare_core::registry::TomlValue;

    let mut active_verbs = 0usize;
    let mut inert_future_verbs = 0usize;
    let Some(rows) = doc.get("verb").and_then(TomlValue::as_array) else {
        failures.push(CheckFailure::not_on_allowlist("registries/verbs.toml lacks [[verb]]"));
        return (0, 0);
    };

    for (idx, row) in rows.iter().enumerate() {
        let id = row
            .get("id")
            .and_then(TomlValue::as_str)
            .unwrap_or("unknown-verb");
        let name = row.get("name").and_then(TomlValue::as_str).unwrap_or(id);
        let ms_str = row.get("milestone").and_then(TomlValue::as_str).unwrap_or("");
        let Some(ms) = Milestone::parse(ms_str) else {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "registries/verbs.toml [[verb]][{idx}] '{name}' has missing or invalid milestone '{ms_str}'"
            )));
            continue;
        };
        let status = row.get("status").and_then(TomlValue::as_str).and_then(RowStatus::parse);

        match status {
            None => failures.push(CheckFailure::not_on_allowlist(format!(
                "registries/verbs.toml [[verb]][{idx}] '{name}' needs an explicit known status"
            ))),
            Some(RowStatus::Tombstoned) => {}
            Some(RowStatus::Proposed) => {
                // Proposed future-milestone rows are inert; they compile to nothing and do not admit a verb.
                if ms > verb_ceiling {
                    inert_future_verbs += 1;
                }
            }
            Some(RowStatus::Active) => {
                if ms > verb_ceiling {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "verb '{name}' (id={id}, milestone={}) exceeds active verb_ceiling '{}' in registries/verbs.toml",
                        ms.as_str(),
                        verb_ceiling.as_str()
                    )));
                } else {
                    active_verbs += 1;
                }
            }
        }
    }

    (active_verbs, inert_future_verbs)
}

// ============================================================================
// GATE-LAYER-01 (`xtask check-layers` and `xtask check-seals`)
// ============================================================================

/// Parse `registries/seals.toml` (`FMT-SEALS-1`, plan §17.4, §30.5, App. H.24).
pub fn parse_seals_file(repo_root: &Path) -> Result<Vec<SealRow>, Vec<CheckFailure>> {
    let path = repo_root.join("registries").join("seals.toml");
    let doc = read_toml_doc(&path, CheckFailure::layer_back_edge).map_err(|f| vec![f])?;
    let mut failures = Vec::new();
    let mut rows = Vec::new();

    let Some(arr) = doc.get("seal").and_then(Value::as_array) else {
        return Err(vec![CheckFailure::layer_back_edge(
            "registries/seals.toml missing [[seal]] rows",
        )]);
    };

    for (idx, item) in arr.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let fn_path = item
            .get("fn")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        let owner_raw = item
            .get("owner_module")
            .and_then(Value::as_str)
            .unwrap_or("");
        let status_raw = item
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("active");
        let ms_raw = item
            .get("milestone")
            .and_then(Value::as_str)
            .unwrap_or("M0");

        if id.is_empty() || !fn_path.starts_with("utter::seal::") || owner_raw.is_empty() {
            failures.push(CheckFailure::layer_back_edge(format!(
                "registries/seals.toml [[seal]][{idx}] must specify id, fn = \"utter::seal::<name>\", and owner_module"
            )));
            continue;
        }
        let leaf_fn = fn_path
            .strip_prefix("utter::seal::")
            .unwrap_or("")
            .to_owned();
        if leaf_fn.is_empty() || leaf_fn.contains("::") {
            failures.push(CheckFailure::layer_back_edge(format!(
                "registries/seals.toml [[seal]] '{id}' has invalid fn '{fn_path}'"
            )));
            continue;
        }
        let Some(status) = RowStatus::parse(status_raw) else {
            failures.push(CheckFailure::layer_back_edge(format!(
                "registries/seals.toml [[seal]] '{id}' has invalid status '{status_raw}'"
            )));
            continue;
        };
        let Some(milestone) = Milestone::parse(ms_raw) else {
            failures.push(CheckFailure::layer_back_edge(format!(
                "registries/seals.toml [[seal]] '{id}' has invalid milestone '{ms_raw}'"
            )));
            continue;
        };

        rows.push(SealRow {
            id,
            fn_path,
            leaf_fn,
            owner_module: ModuleId::parse(owner_raw),
            declaring_module: ModuleId::parse("fdcare-world::utter"),
            status,
            milestone,
        });
    }

    if !failures.is_empty() {
        return Err(failures);
    }
    Ok(rows)
}

/// `xtask check-seals` (`GATE-LAYER-01`, plan §17.4, §30.5, §30.9):
/// restricts every `utter::seal::<fn>` import/call site to its registered `owner_module`
/// (and its declaring module `fdcare-world::utter`). Unauthorized call sites fail with
/// `FDCARE-REF-525 LayerBackEdge` (exit `8`, fix `"move the type down"`).
pub fn check_seals(repo_root: &Path) -> Result<SealsCheckReport, Vec<CheckFailure>> {
    let seal_rows = parse_seals_file(repo_root)?;
    let active_seals: Vec<&SealRow> = seal_rows
        .iter()
        .filter(|r| r.status == RowStatus::Active)
        .collect();
    if active_seals.is_empty() {
        return Err(vec![CheckFailure::layer_back_edge(
            "registries/seals.toml declares zero active seal rows",
        )]);
    }

    let (_, crates) = discover_workspace_crates(repo_root)?;
    let mut failures = Vec::new();
    let mut files_scanned = 0usize;
    let mut authorized_call_sites = 0usize;

    for krate in &crates {
        let rs_files = collect_crate_rs_files(krate);
        for rs_file in rs_files {
            let Ok(raw) = fs::read_to_string(&rs_file) else {
                continue;
            };
            files_scanned += 1;
            let base_mod = module_id_for_file(&krate.name, &krate.dir, &rs_file);
            let stripped = strip_rust_comments_and_strings(&raw);
            let scopes = extract_module_scopes(&stripped, &base_mod);

            for (mod_id, body) in scopes {
                let uses = extract_use_paths(&body);
                let paths = extract_qualified_paths(&body);

                // Detect `use ...::utter::seal` aliases (e.g. `use crate::utter::seal;` -> `"seal"`,
                // `use crate::utter::seal as s;` -> `"s"`).
                let mut seal_mod_aliases: BTreeSet<String> = BTreeSet::new();
                for u in &uses {
                    if let Some(last_two) = last_two_segments(&u.segments)
                        && last_two == ("utter", "seal")
                    {
                        let alias = u.alias.as_deref().unwrap_or("seal");
                        seal_mod_aliases.insert(alias.to_owned());
                    }
                    // Direct import of a seal function: `use ...::utter::seal::contracted;`
                    for seal in &active_seals {
                        if path_ends_with_seal(&u.segments, &seal.leaf_fn) {
                            check_seal_site(
                                repo_root,
                                &rs_file,
                                &mod_id,
                                seal,
                                &mut authorized_call_sites,
                                &mut failures,
                            );
                        }
                    }
                }

                // Detect direct path references (`utter::seal::contracted`, `crate::utter::seal::contracted`,
                // `fdcare_world::utter::seal::contracted`) or aliased `<alias>::contracted`.
                for p in &paths {
                    for seal in &active_seals {
                        let direct_hit = path_ends_with_seal(p, &seal.leaf_fn);
                        let alias_hit = p.len() >= 2
                            && seal_mod_aliases.contains(&p[0])
                            && p[1] == seal.leaf_fn;
                        if direct_hit || alias_hit {
                            check_seal_site(
                                repo_root,
                                &rs_file,
                                &mod_id,
                                seal,
                                &mut authorized_call_sites,
                                &mut failures,
                            );
                        }
                    }
                }
            }
        }
    }

    if failures.is_empty() {
        Ok(SealsCheckReport {
            active_seals: active_seals.len(),
            files_scanned,
            authorized_call_sites,
            repo_digest: compute_scope_repo_digest(repo_root),
        })
    } else {
        Err(failures)
    }
}

fn check_seal_site(
    repo_root: &Path,
    rs_file: &Path,
    caller_mod: &ModuleId,
    seal: &SealRow,
    authorized_call_sites: &mut usize,
    failures: &mut Vec<CheckFailure>,
) {
    if caller_mod.is_within_module(&seal.declaring_module)
        || caller_mod.is_within_module(&seal.owner_module)
    {
        *authorized_call_sites += 1;
    } else {
        failures.push(CheckFailure::layer_back_edge(format!(
            "{} in module '{}' calls/imports sealed '{}' (only '{}' may call it; registries/seals.toml row '{}')",
            rel_display(repo_root, rs_file),
            caller_mod.display_path(),
            seal.fn_path,
            seal.owner_module.display_path(),
            seal.id
        )));
    }
}

/// Full `GATE-LAYER-01` check (`xtask check-layers`):
/// verifies manifest Cargo dependencies, S0 `fdcare-core` zero dependencies, per-module `use` and
/// qualified type/expression path edges against the §30.5 layer table, ADJ-5 (`score` -> `simfold`),
/// `INV-SCOPE-2` boundary module isolation (`authz`, `effects`, `utter`), transitive reachability,
/// and `check_seals` (`registries/seals.toml`).
pub fn check_layers_full(repo_root: &Path) -> Result<LayerCheckReport, Vec<CheckFailure>> {
    let (_, crates) = discover_workspace_crates(repo_root)?;
    let mut failures = Vec::new();
    let mut core_dependency_count = 0usize;
    let mut graph = ModuleGraph::default();
    let known_workspace_crates: BTreeSet<String> = crates.iter().map(|c| c.name.clone()).collect();

    for krate in &crates {
        let crate_root_mod = ModuleId::new(&krate.name, Vec::new());
        graph.add_node(crate_root_mod.clone());

        if crate_layer(&krate.name).is_none() {
            failures.push(CheckFailure::layer_back_edge(format!(
                "crate '{}' has no layer assignment in §30.5 layer table",
                krate.name
            )));
            continue;
        }

        // 1. Cargo.toml manifest dependencies.
        let deps = collect_manifest_deps(&krate.doc);
        if krate.name == "fdcare-core" {
            core_dependency_count = deps.len();
            for dep in &deps {
                failures.push(CheckFailure::layer_back_edge(format!(
                    "S0 crate 'fdcare-core' must have zero dependencies, found '{}' in [{}]",
                    dep.package, dep.section
                )));
            }
        }

        for dep in &deps {
            if known_workspace_crates.contains(&dep.package)
                || dep.package.starts_with("fdcare-")
                || dep.package == "xtask"
            {
                let target_mod = ModuleId::new(&dep.package, Vec::new());
                graph.add_edge(
                    crate_root_mod.clone(),
                    target_mod.clone(),
                    format!(
                        "{} [{}]",
                        rel_display(repo_root, &krate.dir.join("Cargo.toml")),
                        dep.section
                    ),
                );
                if let Err(reason) = module_direct_edge_allowed(&crate_root_mod, &target_mod) {
                    failures.push(CheckFailure::layer_back_edge(format!(
                        "crate '{}' [{}] violates §30.5 layer law by depending on '{}': {reason}",
                        krate.name, dep.section, dep.package
                    )));
                }
            }
        }

        // 2. Per-module source scan across `src/` and any explicit `[[bin]]` entrypoints.
        let rs_files = collect_crate_rs_files(krate);
        for rs_file in rs_files {
            let Ok(raw) = fs::read_to_string(&rs_file) else {
                continue;
            };
            let base_mod = module_id_for_file(&krate.name, &krate.dir, &rs_file);
            let stripped = strip_rust_comments_and_strings(&raw);
            let scopes = extract_module_scopes(&stripped, &base_mod);

            for (mod_id, body) in scopes {
                graph.add_node(mod_id.clone());
                let mut targets: BTreeSet<ModuleId> = BTreeSet::new();

                // Expanded `use` trees.
                for u in extract_use_paths(&body) {
                    if let Some(target) = resolve_path_to_module(&mod_id, &u.segments) {
                        targets.insert(target);
                    }
                }
                // `extern crate <ident>;`
                for ext_crate in extract_extern_crates(&body) {
                    if is_workspace_crate_ident(&ext_crate) {
                        targets.insert(ModuleId::new(&ext_crate, Vec::new()));
                    }
                }
                // Inline qualified paths (catches `ClaimView { at: fdcare_ledger::Anchor }`,
                // `fdcare_acct::simfold::...`, `crate::ops::...`, `super::ops::...`).
                for path_segs in extract_qualified_paths(&body) {
                    if let Some(target) = resolve_path_to_module(&mod_id, &path_segs) {
                        targets.insert(target);
                    }
                }

                for target in targets {
                    if target == mod_id {
                        continue;
                    }
                    let note = format!(
                        "{} ({} -> {})",
                        rel_display(repo_root, &rs_file),
                        mod_id.display_path(),
                        target.display_path()
                    );
                    graph.add_edge(mod_id.clone(), target.clone(), note);
                }
            }
        }
    }

    // 3. Evaluate the full per-module graph (direct edges + transitive reachability + cycles).
    let edge_notes: BTreeMap<(ModuleId, ModuleId), String> = graph
        .edges
        .iter()
        .map(|e| ((e.from.clone(), e.to.clone()), e.source_note.clone()))
        .collect();

    for v in check_module_graph(&graph) {
        let loc = edge_notes
            .get(&(v.from.clone(), v.to.clone()))
            .map(String::as_str)
            .unwrap_or("module-graph");
        let kind_label = match v.kind {
            ViolationKind::DirectEdge => "direct edge",
            ViolationKind::TransitiveReachable => "transitive path",
            ViolationKind::CrossCrateCycle => "cross-crate cycle",
        };
        failures.push(CheckFailure::layer_back_edge(format!(
            "{kind_label} '{}' -> '{}' violates §30.5 ({}; at {loc})",
            v.from.display_path(),
            v.to.display_path(),
            v.reason
        )));
    }

    // 4. Enforce `registries/seals.toml` call-site restrictions as part of GATE-LAYER-01.
    let active_seals = match check_seals(repo_root) {
        Ok(report) => report.active_seals,
        Err(mut errs) => {
            failures.append(&mut errs);
            0
        }
    };

    // Deduplicate identical failures while preserving deterministic order.
    dedup_failures(&mut failures);

    if failures.is_empty() {
        Ok(LayerCheckReport {
            checked_crates: crates.len(),
            checked_modules: graph.nodes.len(),
            core_dependency_count,
            checked_edges: graph.edges.len(),
            active_seals,
            repo_digest: compute_scope_repo_digest(repo_root),
        })
    } else {
        Err(failures)
    }
}

// ============================================================================
// GATE-CONTRACT-01 (`xtask check-contracts`)
// ============================================================================

/// Full `GATE-CONTRACT-01` check (`xtask check-contracts`):
/// verifies every crate `CONTRACT.md` has all nine §30.6 headings (non-empty, no duplicates),
/// every boundary module section (`## Boundary Module: <mod>` / `src/<mod>/CONTRACT.md`) and every
/// implemented M2-split boundary module declared in `registries/allowlist.toml` has all nine
/// headings, and every cited `FDCARE-REF-<n>` code exists (non-tombstoned) in `registries/refusals.toml`.
pub fn check_contracts_full(repo_root: &Path) -> Result<ContractCheckReport, Vec<CheckFailure>> {
    let (_, crates) = discover_workspace_crates(repo_root)?;
    let mut failures = Vec::new();
    let mut checked_crates = Vec::new();
    let mut checked_boundary_modules = Vec::new();
    let mut refusal_citations_verified = 0usize;

    // 1. Load valid & tombstoned refusal codes from `registries/refusals.toml`.
    let (valid_refusals, tombstoned_refusals) = load_refusal_code_sets(repo_root, &mut failures);

    // 2. Load planned M2-split boundary modules per crate from `registries/allowlist.toml`.
    let mut planned_splits: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Ok(allow) = parse_allowlist_file(repo_root) {
        for row in allow.atlas_crates {
            if !row.split_modules.is_empty() {
                let entry = planned_splits.entry(row.name).or_default();
                for m in row.split_modules {
                    entry.push(m.module);
                }
            }
        }
    }

    // 3. Validate each crate's `CONTRACT.md` and its boundary-module contracts.
    for krate in &crates {
        let contract_path = krate.dir.join("CONTRACT.md");
        let contract_rel = rel_display(repo_root, &contract_path);
        let Ok(content) = fs::read_to_string(&contract_path) else {
            failures.push(CheckFailure::contract_incomplete(format!(
                "crate '{}' missing CONTRACT.md at {contract_rel}",
                krate.name
            )));
            continue;
        };

        let boundary_sections =
            validate_crate_contract_markdown(&krate.name, &contract_rel, &content, &mut failures);
        refusal_citations_verified += validate_refusal_citations(
            &contract_rel,
            &content,
            &valid_refusals,
            &tombstoned_refusals,
            &mut failures,
        );

        let mut covered_boundary_mods: BTreeSet<String> = BTreeSet::new();
        for bmod in boundary_sections {
            checked_boundary_modules.push(format!("{}::{bmod}", krate.name));
            covered_boundary_mods.insert(bmod);
        }

        // Also validate any standalone `src/<mod>/CONTRACT.md` files on disk.
        let src_dir = krate.dir.join("src");
        for sub in sorted_dir_paths(&src_dir) {
            let mod_contract = sub.join("CONTRACT.md");
            if sub.is_dir()
                && mod_contract.is_file()
                && let Some(mod_name) = sub.file_name().and_then(|s| s.to_str())
                && let Ok(mod_content) = fs::read_to_string(&mod_contract)
            {
                let label = format!("{}::{mod_name}", krate.name);
                let mod_rel = rel_display(repo_root, &mod_contract);
                validate_standalone_nine_headings(&label, &mod_rel, &mod_content, &mut failures);
                refusal_citations_verified += validate_refusal_citations(
                    &mod_rel,
                    &mod_content,
                    &valid_refusals,
                    &tombstoned_refusals,
                    &mut failures,
                );
                checked_boundary_modules.push(label);
                covered_boundary_mods.insert(mod_name.to_owned());
            }
        }

        // Every implemented M2-split boundary module (listed with `later_crate != ""` in
        // `registries/allowlist.toml`) must have a nine-heading boundary-module section or file.
        if let Some(split_mods) = planned_splits.get(&krate.name) {
            for mod_name in split_mods {
                let exists_on_disk = src_dir.join(format!("{mod_name}.rs")).is_file()
                    || src_dir.join(mod_name).join("mod.rs").is_file();
                if exists_on_disk && !covered_boundary_mods.contains(mod_name) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "implemented boundary module '{}::{mod_name}' missing nine-heading boundary section ('## Boundary Module: {mod_name}' in {contract_rel} or src/{mod_name}/CONTRACT.md)",
                        krate.name
                    )));
                }
            }
        }

        checked_crates.push(krate.name.clone());
    }

    if failures.is_empty() {
        Ok(ContractCheckReport {
            checked_crates,
            checked_boundary_modules,
            refusal_citations_verified,
            defined_refusal_codes: valid_refusals.len(),
            repo_digest: compute_scope_repo_digest(repo_root),
        })
    } else {
        Err(failures)
    }
}

fn load_refusal_code_sets(
    repo_root: &Path,
    failures: &mut Vec<CheckFailure>,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut valid = BTreeSet::new();
    let mut tombstoned = BTreeSet::new();
    let path = repo_root.join("registries").join("refusals.toml");
    let doc = match read_toml_doc(&path, CheckFailure::contract_incomplete) {
        Ok(d) => d,
        Err(f) => {
            failures.push(f);
            return (valid, tombstoned);
        }
    };

    if let Some(rows) = doc.get("refusal").and_then(Value::as_array) {
        for row in rows {
            let status = row
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("active");
            let id = row.get("id").and_then(Value::as_str).map(str::to_owned);
            let code_id = row
                .get("code")
                .and_then(Value::as_int)
                .map(|c| format!("FDCARE-REF-{c}"));
            let target = if status == "tombstoned" {
                &mut tombstoned
            } else {
                &mut valid
            };
            if let Some(id) = id {
                target.insert(id);
            }
            if let Some(cid) = code_id {
                target.insert(cid);
            }
        }
    }

    if valid.is_empty() {
        failures.push(CheckFailure::contract_incomplete(
            "registries/refusals.toml defines zero active refusal codes",
        ));
    }

    (valid, tombstoned)
}

fn validate_crate_contract_markdown(
    crate_name: &str,
    rel_path: &str,
    content: &str,
    failures: &mut Vec<CheckFailure>,
) -> Vec<String> {
    let mut in_fence = false;
    let mut crate_sections: BTreeMap<String, usize> = BTreeMap::new();
    let mut current_crate_heading: Option<String> = None;

    // Boundary module sections: `## Boundary Module: <name>` or `## Module: <name>` with `### ` sub-headings.
    let mut boundary_order: Vec<String> = Vec::new();
    let mut boundary_sections: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut current_boundary: Option<String> = None;
    let mut current_boundary_heading: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("## ") {
            if let Some(mod_name) = parse_boundary_module_heading(rest) {
                current_crate_heading = None;
                current_boundary_heading = None;
                if boundary_sections.contains_key(&mod_name) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "crate '{crate_name}' CONTRACT.md has duplicate boundary module section '{mod_name}'"
                    )));
                } else {
                    boundary_order.push(mod_name.clone());
                    boundary_sections.insert(mod_name.clone(), BTreeMap::new());
                }
                current_boundary = Some(mod_name);
            } else {
                current_boundary = None;
                current_boundary_heading = None;
                let norm = normalize_heading(rest);
                if crate_sections.contains_key(&norm) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "crate '{crate_name}' CONTRACT.md has duplicate heading '## {rest}'"
                    )));
                } else {
                    crate_sections.insert(norm.clone(), 0);
                }
                current_crate_heading = Some(norm);
            }
        } else if let Some(rest) = trimmed.strip_prefix("### ")
            && let Some(ref bmod) = current_boundary
        {
            let norm = normalize_heading(rest);
            if let Some(map) = boundary_sections.get_mut(bmod) {
                if map.contains_key(&norm) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "boundary module '{crate_name}::{bmod}' in {rel_path} has duplicate heading '### {rest}'"
                    )));
                } else {
                    map.insert(norm.clone(), 0);
                }
            }
            current_boundary_heading = Some(norm);
        } else if !trimmed.is_empty() {
            if let (Some(bmod), Some(heading)) = (&current_boundary, &current_boundary_heading)
                && let Some(map) = boundary_sections.get_mut(bmod)
                && let Some(count) = map.get_mut(heading)
            {
                *count += 1;
            } else if let Some(ref heading) = current_crate_heading
                && let Some(count) = crate_sections.get_mut(heading)
            {
                *count += 1;
            }
        }
    }

    for &(norm_key, display_name) in REQUIRED_CONTRACT_HEADINGS {
        match crate_sections.get(norm_key) {
            None => failures.push(CheckFailure::contract_incomplete(format!(
                "crate '{crate_name}' CONTRACT.md missing required §30.6 heading '{display_name}'"
            ))),
            Some(&0) => failures.push(CheckFailure::contract_incomplete(format!(
                "crate '{crate_name}' CONTRACT.md heading '{display_name}' has empty body"
            ))),
            Some(_) => {}
        }
    }

    for bmod in &boundary_order {
        let Some(map) = boundary_sections.get(bmod) else {
            continue;
        };
        for &(norm_key, display_name) in REQUIRED_CONTRACT_HEADINGS {
            match map.get(norm_key) {
                None => failures.push(CheckFailure::contract_incomplete(format!(
                    "boundary module '{crate_name}::{bmod}' in {rel_path} missing required §30.6 heading '{display_name}'"
                ))),
                Some(&0) => failures.push(CheckFailure::contract_incomplete(format!(
                    "boundary module '{crate_name}::{bmod}' in {rel_path} heading '{display_name}' has empty body"
                ))),
                Some(_) => {}
            }
        }
    }

    boundary_order
}

fn validate_standalone_nine_headings(
    label: &str,
    rel_path: &str,
    content: &str,
    failures: &mut Vec<CheckFailure>,
) {
    let mut in_fence = false;
    let mut sections: BTreeMap<String, usize> = BTreeMap::new();
    let mut current: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("## ") {
            let norm = normalize_heading(rest);
            if sections.contains_key(&norm) {
                failures.push(CheckFailure::contract_incomplete(format!(
                    "boundary module '{label}' ({rel_path}) has duplicate heading '## {rest}'"
                )));
            } else {
                sections.insert(norm.clone(), 0);
            }
            current = Some(norm);
        } else if !trimmed.is_empty()
            && let Some(ref heading) = current
            && let Some(count) = sections.get_mut(heading)
        {
            *count += 1;
        }
    }

    for &(norm_key, display_name) in REQUIRED_CONTRACT_HEADINGS {
        match sections.get(norm_key) {
            None => failures.push(CheckFailure::contract_incomplete(format!(
                "boundary module '{label}' ({rel_path}) missing required §30.6 heading '{display_name}'"
            ))),
            Some(&0) => failures.push(CheckFailure::contract_incomplete(format!(
                "boundary module '{label}' ({rel_path}) heading '{display_name}' has empty body"
            ))),
            Some(_) => {}
        }
    }
}

fn parse_boundary_module_heading(rest: &str) -> Option<String> {
    let trimmed = rest.trim();
    let tail = trimmed
        .strip_prefix("Boundary Module:")
        .or_else(|| trimmed.strip_prefix("Boundary module:"))
        .or_else(|| trimmed.strip_prefix("Module:"))?;
    let cleaned = tail
        .trim()
        .trim_matches('`')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches('`');
    // Accept either `authz` or `fdcare-world::authz`.
    let leaf = cleaned.rsplit("::").next().unwrap_or(cleaned);
    if leaf.is_empty() {
        None
    } else {
        Some(leaf.to_owned())
    }
}

fn validate_refusal_citations(
    rel_path: &str,
    content: &str,
    valid_refusals: &BTreeSet<String>,
    tombstoned_refusals: &BTreeSet<String>,
    failures: &mut Vec<CheckFailure>,
) -> usize {
    let bytes = content.as_bytes();
    let prefix = b"FDCARE-REF-";
    let mut i = 0usize;
    let mut verified = 0usize;

    while i + prefix.len() < bytes.len() {
        if bytes[i..].starts_with(prefix) {
            let digits_start = i + prefix.len();
            let mut end = digits_start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > digits_start {
                let code_str = &content[i..end];
                if tombstoned_refusals.contains(code_str) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "{rel_path} cites tombstoned refusal code '{code_str}' (retired in registries/refusals.toml)"
                    )));
                } else if !valid_refusals.contains(code_str) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "{rel_path} cites unknown refusal code '{code_str}' not present in registries/refusals.toml"
                    )));
                } else {
                    verified += 1;
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }

    verified
}

// ============================================================================
// Subcommand executors + `--planted <case>` for `e2e:scope-checks`
// ============================================================================

/// Execute `xtask check-allowlist [--json] [--strict-m0-commands] [--planted <case>]`.
pub fn execute_check_allowlist_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    if let Some(planted) = parse_planted_arg(args) {
        return run_planted_allowlist(repo_root, planted);
    }
    let strict = args.iter().any(|s| s == "--strict-m0-commands");
    let mut cmd = "cargo run -p xtask -- check-allowlist".to_owned();
    if strict {
        cmd.push_str(" --strict-m0-commands");
    }
    let receipt = match check_allowlist_full(repo_root) {
        Ok(report) => {
            let mut counts = BTreeMap::new();
            if let Some(inventory) = &report.command_inventory {
                counts.insert("required_m0".into(), command_scope::REQUIRED.len());
                counts.insert("active_required_m0".into(), inventory.active);
                counts.insert("extra_active_m0".into(), inventory.extras);
                counts.insert("proposed_m0".into(), inventory.proposed.len());
                counts.insert("missing_m0".into(), inventory.missing.len());
                if strict {
                    let blockers = inventory.blockers();
                    if !blockers.is_empty() {
                        let findings = blockers.into_iter().map(CheckFailure::not_on_allowlist).collect();
                        let mut failed = failure_receipt("GATE-SCOPE-01", cmd, repo_root, findings);
                        failed.counts.extend(counts);
                        return render_receipt(failed);
                    }
                }
            } else if strict {
                return render_receipt(failure_receipt("GATE-SCOPE-01", cmd, repo_root, vec![
                    CheckFailure::not_on_allowlist("strict M0 commands require the M0 allowlist"),
                ]));
            }
            counts.insert("main_crates".to_owned(), report.main_crates.len());
            counts.insert("max_main_crates".to_owned(), report.max_main_crates);
            counts.insert("ingest_crates".to_owned(), report.ingest_crates.len());
            counts.insert("bins".to_owned(), report.bins.len());
            counts.insert("active_verbs".to_owned(), report.active_verbs);
            counts.insert("inert_future_verbs".to_owned(), report.inert_future_verbs);
            counts.insert(
                "inert_future_milestones".to_owned(),
                report.inert_future_milestones,
            );
            ScopeGateReceipt {
                gate_id: "GATE-SCOPE-01",
                command: cmd,
                repo_digest: report.repo_digest,
                counts,
                outcome: "Passed",
                ok: true,
                exit_code: 0,
                refusal_code: None,
                refusal_name: None,
                refusal_fix: None,
                findings: Vec::new(),
            }
        }
        Err(findings) => failure_receipt("GATE-SCOPE-01", cmd, repo_root, findings),
    };
    render_receipt(receipt)
}

/// Execute `xtask check-layers [--json] [--planted <case>]`.
pub fn execute_check_layers_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    if let Some(planted) = parse_planted_arg(args) {
        return run_planted_layers(repo_root, planted);
    }
    let cmd = "cargo run -p xtask -- check-layers".to_owned();
    let receipt = match check_layers_full(repo_root) {
        Ok(report) => {
            let mut counts = BTreeMap::new();
            counts.insert("checked_crates".to_owned(), report.checked_crates);
            counts.insert("checked_modules".to_owned(), report.checked_modules);
            counts.insert(
                "core_dependency_count".to_owned(),
                report.core_dependency_count,
            );
            counts.insert("checked_edges".to_owned(), report.checked_edges);
            counts.insert("active_seals".to_owned(), report.active_seals);
            counts.insert("back_edges".to_owned(), 0);
            counts.insert("score_to_simfold_edges".to_owned(), 0);
            ScopeGateReceipt {
                gate_id: "GATE-LAYER-01",
                command: cmd,
                repo_digest: report.repo_digest,
                counts,
                outcome: "Passed",
                ok: true,
                exit_code: 0,
                refusal_code: None,
                refusal_name: None,
                refusal_fix: None,
                findings: Vec::new(),
            }
        }
        Err(findings) => failure_receipt("GATE-LAYER-01", cmd, repo_root, findings),
    };
    render_receipt(receipt)
}

/// Execute `xtask check-seals [--json] [--planted <case>]`.
pub fn execute_check_seals_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    if let Some(planted) = parse_planted_arg(args) {
        return run_planted_seals(repo_root, planted);
    }
    let cmd = "cargo run -p xtask -- check-seals".to_owned();
    let receipt = match check_seals(repo_root) {
        Ok(report) => {
            let mut counts = BTreeMap::new();
            counts.insert("active_seals".to_owned(), report.active_seals);
            counts.insert("files_scanned".to_owned(), report.files_scanned);
            counts.insert(
                "authorized_call_sites".to_owned(),
                report.authorized_call_sites,
            );
            counts.insert("unauthorized_call_sites".to_owned(), 0);
            ScopeGateReceipt {
                gate_id: "GATE-LAYER-01",
                command: cmd,
                repo_digest: report.repo_digest,
                counts,
                outcome: "Passed",
                ok: true,
                exit_code: 0,
                refusal_code: None,
                refusal_name: None,
                refusal_fix: None,
                findings: Vec::new(),
            }
        }
        Err(findings) => failure_receipt("GATE-LAYER-01", cmd, repo_root, findings),
    };
    render_receipt(receipt)
}

/// Execute `xtask check-contracts [--json] [--planted <case>]`.
pub fn execute_check_contracts_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    if let Some(planted) = parse_planted_arg(args) {
        return run_planted_contracts(repo_root, planted);
    }
    let cmd = "cargo run -p xtask -- check-contracts".to_owned();
    let receipt = match check_contracts_full(repo_root) {
        Ok(report) => {
            let mut counts = BTreeMap::new();
            counts.insert("checked_crates".to_owned(), report.checked_crates.len());
            counts.insert(
                "checked_boundary_modules".to_owned(),
                report.checked_boundary_modules.len(),
            );
            counts.insert(
                "refusal_citations_verified".to_owned(),
                report.refusal_citations_verified,
            );
            counts.insert(
                "defined_refusal_codes".to_owned(),
                report.defined_refusal_codes,
            );
            counts.insert("dangling_citations".to_owned(), 0);
            ScopeGateReceipt {
                gate_id: "GATE-CONTRACT-01",
                command: cmd,
                repo_digest: report.repo_digest,
                counts,
                outcome: "Passed",
                ok: true,
                exit_code: 0,
                refusal_code: None,
                refusal_name: None,
                refusal_fix: None,
                findings: Vec::new(),
            }
        }
        Err(findings) => failure_receipt("GATE-CONTRACT-01", cmd, repo_root, findings),
    };
    render_receipt(receipt)
}

fn failure_receipt(
    gate_id: &'static str,
    command: String,
    repo_root: &Path,
    findings: Vec<CheckFailure>,
) -> ScopeGateReceipt {
    let first = findings.first();
    let exit_code = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
    let mut counts = BTreeMap::new();
    counts.insert("findings".to_owned(), findings.len());
    ScopeGateReceipt {
        gate_id,
        command,
        repo_digest: compute_scope_repo_digest(repo_root),
        counts,
        outcome: "Failed",
        ok: false,
        exit_code,
        refusal_code: first.map(|f| f.code),
        refusal_name: first.map(|f| f.name),
        refusal_fix: first.map(|f| f.fix),
        findings,
    }
}

fn render_receipt(receipt: ScopeGateReceipt) -> (i32, String, String) {
    let stdout = format!("{}\n", receipt.to_json());
    let stderr = if receipt.ok {
        String::new()
    } else {
        receipt
            .findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    };
    (receipt.exit_code, stdout, stderr)
}

fn parse_planted_arg(args: &[String]) -> Option<&str> {
    let mut idx = 0usize;
    while idx < args.len() {
        if args[idx] == "--planted" {
            return args.get(idx + 1).map(String::as_str);
        }
        if let Some(rest) = args[idx].strip_prefix("--planted=") {
            return Some(rest);
        }
        idx += 1;
    }
    None
}

/// Run a planted-negative `check-allowlist` defect on an isolated temp copy of `repo_root`.
pub fn run_planted_allowlist(repo_root: &Path, case: &str) -> (i32, String, String) {
    let temp = match clone_scope_temp_repo(repo_root, &format!("allow-{case}")) {
        Ok(t) => t,
        Err(e) => return (5, String::new(), format!("temp clone failed: {e}\n")),
    };
    let root = temp.path();

    let mutate_res: Result<(), String> = match case {
        "extra-crate" => {
            fs::create_dir_all(root.join("crates/fdcare-demand/src")).map_err(|e| e.to_string())
        }
        "extra-bin" => {
            let p = root.join("crates/fdcare-cli/Cargo.toml");
            append_file(
                &p,
                "\n[[bin]]\nname = \"fdcared\"\npath = \"src/main.rs\"\n",
            )
        }
        "verb-above-ceiling" => {
            let p = root.join("registries/verbs.toml");
            append_file(
                &p,
                "\n[[verb]]\nid = \"verb-planted-m3\"\nname = \"planted m3\"\naliases = []\ncluster = \"ops\"\nkind = \"read\"\nworlds = [\"sim\"]\nrefusals = [524]\nexits = [0]\nstatus = \"active\"\nmilestone = \"M3\"\n",
            )
        }
        "thirteenth-crate" => plant_thirteenth_main_crate(root),
        other => Err(format!(
            "unknown --planted allowlist case '{other}' (expected extra-crate|extra-bin|verb-above-ceiling|thirteenth-crate)"
        )),
    };
    if let Err(e) = mutate_res {
        return (2, String::new(), format!("{e}\n"));
    }

    let cmd = format!("cargo run -p xtask -- check-allowlist --planted {case}");
    let receipt = match check_allowlist_full(root) {
        Ok(_) => failure_receipt(
            "GATE-SCOPE-01",
            cmd,
            root,
            vec![CheckFailure::not_on_allowlist(format!(
                "planted defect '{case}' unexpectedly passed check-allowlist"
            ))],
        ),
        Err(findings) => failure_receipt("GATE-SCOPE-01", cmd, root, findings),
    };
    render_receipt(receipt)
}

/// Run a planted-negative `check-layers` defect on an isolated temp copy of `repo_root`.
pub fn run_planted_layers(repo_root: &Path, case: &str) -> (i32, String, String) {
    let temp = match clone_scope_temp_repo(repo_root, &format!("layers-{case}")) {
        Ok(t) => t,
        Err(e) => return (5, String::new(), format!("temp clone failed: {e}\n")),
    };
    let root = temp.path();

    let mutate_res: Result<(), String> = match case {
        "back-edge" => {
            let p = root.join("crates/fdcare-world/src/lib.rs");
            append_file(&p, "\nuse fdcare_runtime::regions;\n")
        }
        "k-type-non-s0" => {
            let p = root.join("crates/fdcare-claim/src/lib.rs");
            append_file(
                &p,
                "\npub struct ClaimView { pub at: fdcare_ledger::Anchor }\n",
            )
        }
        "score-simfold" => {
            let p = root.join("crates/fdcare-gym/src/score.rs");
            fs::write(&p, "use fdcare_acct::simfold::FoldState;\n").map_err(|e| e.to_string())
        }
        "boundary-escape" => {
            let p = root.join("crates/fdcare-world/src/authz.rs");
            append_file(&p, "\nuse crate::ops::queues::erlang_b;\n")
        }
        other => Err(format!(
            "unknown --planted layers case '{other}' (expected back-edge|k-type-non-s0|score-simfold|boundary-escape)"
        )),
    };
    if let Err(e) = mutate_res {
        return (2, String::new(), format!("{e}\n"));
    }

    let cmd = format!("cargo run -p xtask -- check-layers --planted {case}");
    let receipt = match check_layers_full(root) {
        Ok(_) => failure_receipt(
            "GATE-LAYER-01",
            cmd,
            root,
            vec![CheckFailure::layer_back_edge(format!(
                "planted defect '{case}' unexpectedly passed check-layers"
            ))],
        ),
        Err(findings) => failure_receipt("GATE-LAYER-01", cmd, root, findings),
    };
    render_receipt(receipt)
}

/// Run a planted-negative `check-seals` defect on an isolated temp copy of `repo_root`.
pub fn run_planted_seals(repo_root: &Path, case: &str) -> (i32, String, String) {
    let temp = match clone_scope_temp_repo(repo_root, &format!("seals-{case}")) {
        Ok(t) => t,
        Err(e) => return (5, String::new(), format!("temp clone failed: {e}\n")),
    };
    let root = temp.path();

    let mutate_res: Result<(), String> = match case {
        "ops-calls-contracted" => {
            let p = root.join("crates/fdcare-world/src/ops/mod.rs");
            append_file(
                &p,
                "\nfn illegal_seal_call() { let _ = crate::utter::seal::contracted(); }\n",
            )
        }
        other => Err(format!(
            "unknown --planted seals case '{other}' (expected ops-calls-contracted)"
        )),
    };
    if let Err(e) = mutate_res {
        return (2, String::new(), format!("{e}\n"));
    }

    let cmd = format!("cargo run -p xtask -- check-seals --planted {case}");
    let receipt = match check_seals(root) {
        Ok(_) => failure_receipt(
            "GATE-LAYER-01",
            cmd,
            root,
            vec![CheckFailure::layer_back_edge(format!(
                "planted defect '{case}' unexpectedly passed check-seals"
            ))],
        ),
        Err(findings) => failure_receipt("GATE-LAYER-01", cmd, root, findings),
    };
    render_receipt(receipt)
}

/// Run a planted-negative `check-contracts` defect on an isolated temp copy of `repo_root`.
pub fn run_planted_contracts(repo_root: &Path, case: &str) -> (i32, String, String) {
    let temp = match clone_scope_temp_repo(repo_root, &format!("contracts-{case}")) {
        Ok(t) => t,
        Err(e) => return (5, String::new(), format!("temp clone failed: {e}\n")),
    };
    let root = temp.path();

    let mutate_res: Result<(), String> = match case {
        "missing-heading" => {
            let p = root.join("crates/fdcare-core/CONTRACT.md");
            fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|orig| {
                    let mutated = orig.replacen("## No-Claims", "## Removed Heading", 1);
                    fs::write(&p, mutated).map_err(|e| e.to_string())
                })
        }
        "unknown-refusal" => {
            let p = root.join("crates/fdcare-core/CONTRACT.md");
            append_file(&p, "\n- Dangling citation: `FDCARE-REF-999`.\n")
        }
        "missing-boundary-section" => {
            let p = root.join("crates/fdcare-world/src/effects.rs");
            fs::write(&p, "//! Boundary module without CONTRACT section.\n")
                .map_err(|e| e.to_string())
        }
        other => Err(format!(
            "unknown --planted contracts case '{other}' (expected missing-heading|unknown-refusal|missing-boundary-section)"
        )),
    };
    if let Err(e) = mutate_res {
        return (2, String::new(), format!("{e}\n"));
    }

    let cmd = format!("cargo run -p xtask -- check-contracts --planted {case}");
    let receipt = match check_contracts_full(root) {
        Ok(_) => failure_receipt(
            "GATE-CONTRACT-01",
            cmd,
            root,
            vec![CheckFailure::contract_incomplete(format!(
                "planted defect '{case}' unexpectedly passed check-contracts"
            ))],
        ),
        Err(findings) => failure_receipt("GATE-CONTRACT-01", cmd, root, findings),
    };
    render_receipt(receipt)
}

fn plant_thirteenth_main_crate(root: &Path) -> Result<(), String> {
    // Bump active allowlist & workspace to 13 main crates (must still refuse 524 under ADR-SCOPE-02).
    let extra_names = ["fdcare-acct", "fdcare-bridge", "fdcare-extra13"];
    let root_toml_path = root.join("Cargo.toml");
    let mut root_toml = fs::read_to_string(&root_toml_path).map_err(|e| e.to_string())?;
    let mut additions = String::new();
    for name in extra_names {
        let dir = root.join("crates").join(name);
        fs::create_dir_all(dir.join("src")).map_err(|e| e.to_string())?;
        fs::write(
            dir.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )
        .map_err(|e| e.to_string())?;
        fs::write(dir.join("src/lib.rs"), "").map_err(|e| e.to_string())?;
        additions.push_str(&format!("    \"crates/{name}\",\n"));
    }
    root_toml = root_toml.replacen(
        "    \"crates/fdcare-cli\",\n",
        &format!("    \"crates/fdcare-cli\",\n{additions}"),
        1,
    );
    fs::write(&root_toml_path, root_toml).map_err(|e| e.to_string())?;

    let allow_path = root.join("registries/allowlist.toml");
    let mut allow = fs::read_to_string(&allow_path).map_err(|e| e.to_string())?;
    allow = allow.replacen("max_main_crates = 12", "max_main_crates = 13", 1);
    allow = allow.replacen(
        "    \"fdcare-cli\",\n]",
        "    \"fdcare-cli\",\n    \"fdcare-acct\",\n    \"fdcare-bridge\",\n    \"fdcare-extra13\",\n]",
        1,
    );
    fs::write(&allow_path, allow).map_err(|e| e.to_string())?;
    Ok(())
}

// ============================================================================
// Workspace & Rust source parsing helpers (safe UTF-8, zero unsafe)
// ============================================================================

#[derive(Debug, Clone)]
struct DiscoveredCrate {
    name: String,
    closure: String,
    dir: PathBuf,
    doc: Document,
}

#[derive(Debug, Clone)]
struct DepEntry {
    package: String,
    section: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExpandedUse {
    segments: Vec<String>,
    alias: Option<String>,
}

fn read_toml_doc(
    path: &Path,
    on_error: fn(String) -> CheckFailure,
) -> Result<Document, CheckFailure> {
    let raw = fs::read_to_string(path)
        .map_err(|e| on_error(format!("failed to read {}: {e}", path.display())))?;
    toml_lite::parse(&raw).map_err(|e| on_error(format!("failed to parse {}: {e}", path.display())))
}

fn string_list(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_bin_pairs(val: Option<&Value>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(arr) = val.and_then(Value::as_array) {
        for pair in arr {
            if let Some(elems) = pair.as_array()
                && elems.len() == 2
                && let (Some(c), Some(b)) = (elems[0].as_str(), elems[1].as_str())
            {
                out.push((c.to_owned(), b.to_owned()));
            }
        }
    }
    out
}

fn discover_workspace_crates(
    repo_root: &Path,
) -> Result<(Document, Vec<DiscoveredCrate>), Vec<CheckFailure>> {
    let mut failures = Vec::new();
    let root_manifest_path = repo_root.join("Cargo.toml");
    let root_doc = match read_toml_doc(&root_manifest_path, CheckFailure::not_on_allowlist) {
        Ok(doc) => doc,
        Err(f) => return Err(vec![f]),
    };

    let members = string_list(root_doc.get_path(&["workspace", "members"]));
    if members.is_empty() {
        failures.push(CheckFailure::not_on_allowlist(
            "root Cargo.toml has empty or missing [workspace] members",
        ));
    }

    let mut crates = Vec::new();
    for member in members {
        let member_rel = Path::new(&member);
        if member_rel.is_absolute()
            || member_rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "workspace member path '{member}' must stay within repository root"
            )));
            continue;
        }
        let dir = repo_root.join(member_rel);
        let manifest_path = dir.join("Cargo.toml");
        match read_toml_doc(&manifest_path, CheckFailure::not_on_allowlist) {
            Ok(doc) => {
                let name = doc
                    .get_path(&["package", "name"])
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if name.is_empty() {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "{} missing [package] name",
                        manifest_path.display()
                    )));
                    continue;
                }
                crates.push(DiscoveredCrate {
                    name,
                    closure: "main".to_owned(),
                    dir,
                    doc,
                });
            }
            Err(f) => failures.push(f),
        }
    }

    // Discover satellite closures under `closures/*` (starting with `closures/ingest`).
    let closures_dir = repo_root.join("closures");
    if let Ok(entries) = fs::read_dir(&closures_dir) {
        let mut subdirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();
        for sub in subdirs {
            let Some(closure_name) = sub.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let manifest_path = sub.join("Cargo.toml");
            if !manifest_path.is_file() {
                continue;
            }
            match read_toml_doc(&manifest_path, CheckFailure::not_on_allowlist) {
                Ok(doc) => {
                    if doc.get("workspace").is_none() {
                        failures.push(CheckFailure::not_on_allowlist(format!(
                            "{} must declare its own [workspace] table (separate satellite closure)",
                            manifest_path.display()
                        )));
                    }
                    let name = doc
                        .get_path(&["package", "name"])
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if name.is_empty() {
                        failures.push(CheckFailure::not_on_allowlist(format!(
                            "{} missing [package] name",
                            manifest_path.display()
                        )));
                    } else {
                        crates.push(DiscoveredCrate {
                            name,
                            closure: closure_name.to_owned(),
                            dir: sub,
                            doc,
                        });
                    }
                }
                Err(f) => failures.push(f),
            }
        }
    } else {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "closures/ directory missing at {}",
            closures_dir.display()
        )));
    }

    if failures.is_empty() {
        Ok((root_doc, crates))
    } else {
        Err(failures)
    }
}

fn discover_bins_for_crate(krate: &DiscoveredCrate) -> Vec<(String, String)> {
    let mut bins = Vec::new();
    if let Some(arr) = krate.doc.get("bin").and_then(Value::as_array) {
        for item in arr {
            if let Some(bin_name) = item.get("name").and_then(Value::as_str) {
                let pair = (krate.name.clone(), bin_name.to_owned());
                if !bins.contains(&pair) {
                    bins.push(pair);
                }
            }
        }
    }
    let autobins = krate
        .doc
        .get_path(&["package", "autobins"])
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if autobins {
        if bins.is_empty() && krate.dir.join("src").join("main.rs").is_file() {
            bins.push((krate.name.clone(), krate.name.clone()));
        }
        let bin_dir = krate.dir.join("src").join("bin");
        for path in sorted_dir_paths(&bin_dir) {
            if path.is_file()
                && path.extension().and_then(|e| e.to_str()) == Some("rs")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                let pair = (krate.name.clone(), stem.to_owned());
                if !bins.contains(&pair) {
                    bins.push(pair);
                }
            } else if path.is_dir()
                && path.join("main.rs").is_file()
                && let Some(dir_name) = path.file_name().and_then(|s| s.to_str())
            {
                let pair = (krate.name.clone(), dir_name.to_owned());
                if !bins.contains(&pair) {
                    bins.push(pair);
                }
            }
        }
    }
    bins
}

fn collect_manifest_deps(doc: &Document) -> Vec<DepEntry> {
    let mut deps = Vec::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(table) = doc.get(section).and_then(Value::as_table) {
            extract_deps_from_table(section, table, &mut deps);
        }
    }
    if let Some(targets) = doc.get("target").and_then(Value::as_table) {
        for (cfg, cfg_val) in targets {
            for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                if let Some(table) = cfg_val.get(section).and_then(Value::as_table) {
                    let label = format!("target.{cfg}.{section}");
                    extract_deps_from_table(&label, table, &mut deps);
                }
            }
        }
    }
    deps
}

fn extract_deps_from_table(
    section: &str,
    table: &BTreeMap<String, Value>,
    out: &mut Vec<DepEntry>,
) {
    for (alias, spec) in table {
        let package = spec
            .get("package")
            .and_then(Value::as_str)
            .unwrap_or(alias.as_str())
            .to_owned();
        out.push(DepEntry {
            package,
            section: section.to_owned(),
        });
    }
}

fn collect_crate_rs_files(krate: &DiscoveredCrate) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_rs_files(&krate.dir.join("src"), &mut out);
    // Also include explicit `[[bin]]` paths outside `src/` (e.g. `crates/fdcare-runtime/lab/main.rs`).
    if let Some(arr) = krate.doc.get("bin").and_then(Value::as_array) {
        for item in arr {
            if let Some(rel) = item.get("path").and_then(Value::as_str) {
                let candidate = krate.dir.join(rel);
                if candidate.is_file() && !out.contains(&candidate) {
                    out.push(candidate);
                }
            }
        }
    }
    out.sort();
    out
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

fn module_id_for_file(crate_name: &str, crate_dir: &Path, rs_file: &Path) -> ModuleId {
    let rel = rs_file.strip_prefix(crate_dir).unwrap_or(rs_file);
    let mut segs: Vec<String> = Vec::new();
    let components: Vec<String> = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str().map(str::to_owned))
        .collect();

    let slice = if components.first().map(String::as_str) == Some("src") {
        &components[1..]
    } else {
        &components[..]
    };

    for (idx, comp) in slice.iter().enumerate() {
        let is_last = idx + 1 == slice.len();
        if is_last {
            let stem = comp.strip_suffix(".rs").unwrap_or(comp);
            if stem != "lib" && stem != "main" && stem != "mod" {
                segs.push(stem.to_owned());
            }
        } else {
            segs.push(comp.clone());
        }
    }

    ModuleId::new(crate_name, segs)
}

/// Strip Rust line comments, nested block comments, normal/byte strings, raw strings, and char
/// literals (distinguishing lifetimes like `'a` from char literals `'x'`), preserving newlines
/// and brace structure cleanly across arbitrary UTF-8 input.
fn strip_rust_comments_and_strings(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let n = chars.len();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;

    while i < n {
        // Line comment `//...`
        if chars[i] == '/' && i + 1 < n && chars[i + 1] == '/' {
            i += 2;
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment `/* ... */`
        if chars[i] == '/' && i + 1 < n && chars[i + 1] == '*' {
            let mut depth = 1usize;
            i += 2;
            while i < n && depth > 0 {
                if chars[i] == '/' && i + 1 < n && chars[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && i + 1 < n && chars[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if chars[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Raw string literal `r"..."`, `r#"..."#`, `br#"..."#`, `cr#"..."#`
        if ((chars[i] == 'r')
            || ((chars[i] == 'b' || chars[i] == 'c') && i + 1 < n && chars[i + 1] == 'r'))
            && (i == 0 || !is_ident_char(chars[i - 1]))
        {
            let r_pos = if chars[i] == 'r' { i } else { i + 1 };
            let mut j = r_pos + 1;
            let mut hashes = 0usize;
            while j < n && chars[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < n && chars[j] == '"' {
                j += 1;
                while j < n {
                    if chars[j] == '"' {
                        let mut k = j + 1;
                        let mut matched = 0usize;
                        while matched < hashes && k < n && chars[k] == '#' {
                            matched += 1;
                            k += 1;
                        }
                        if matched == hashes {
                            j = k;
                            break;
                        }
                    }
                    if chars[j] == '\n' {
                        out.push('\n');
                    }
                    j += 1;
                }
                out.push(' ');
                i = j;
                continue;
            }
        }
        // Normal/byte/c-string literal `"..."`
        if chars[i] == '"' {
            i += 1;
            while i < n {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                    continue;
                }
                if chars[i] == '"' {
                    i += 1;
                    break;
                }
                if chars[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            out.push(' ');
            continue;
        }
        // Character literal `'a'` or `'\n'` (avoid consuming lifetimes like `'a` or `'static`)
        if chars[i] == '\'' {
            if i + 2 < n && chars[i + 1] != '\\' && chars[i + 2] == '\'' {
                out.push(' ');
                i += 3;
                continue;
            }
            if i + 2 < n && chars[i + 1] == '\\' {
                let mut j = i + 2;
                let mut found_close = false;
                while j < n && j <= i + 12 && chars[j] != '\n' {
                    if chars[j] == '\'' {
                        found_close = true;
                        j += 1;
                        break;
                    }
                    j += 1;
                }
                if found_close {
                    out.push(' ');
                    i = j;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }

    out
}

/// Split comment/string-stripped Rust code into `(ModuleId, module_body)` segments by tracking
/// inline `mod <ident> { ... }` blocks via brace depth.
fn extract_module_scopes(code: &str, base: &ModuleId) -> Vec<(ModuleId, String)> {
    let mut results: Vec<(ModuleId, String)> = Vec::new();
    let mut stack: Vec<(ModuleId, usize, String)> = vec![(base.clone(), 0, String::new())];
    let mut depth = 0usize;

    let chars: Vec<char> = code.chars().collect();
    let n = chars.len();
    let mut i = 0usize;

    while i < n {
        // Detect `mod <ident> {` at identifier boundary.
        if chars[i] == 'm'
            && i + 3 < n
            && chars[i + 1] == 'o'
            && chars[i + 2] == 'd'
            && !is_ident_char(chars[i + 3])
            && (i == 0 || !is_ident_char(chars[i - 1]))
        {
            let mut j = i + 3;
            while j < n && chars[j].is_whitespace() {
                j += 1;
            }
            let name_start = j;
            while j < n && is_ident_char(chars[j]) {
                j += 1;
            }
            let name_end = j;
            while j < n && chars[j].is_whitespace() {
                j += 1;
            }
            if name_end > name_start && j < n && chars[j] == '{' {
                let mod_name: String = chars[name_start..name_end].iter().collect();
                depth += 1;
                let parent = stack
                    .last()
                    .map(|(m, _, _)| m.clone())
                    .unwrap_or_else(|| base.clone());
                let mut child_path = parent.module_path;
                child_path.push(mod_name);
                let child_id = ModuleId::new(&parent.crate_name, child_path);
                stack.push((child_id, depth, String::new()));
                i = j + 1;
                continue;
            }
        }

        let ch = chars[i];
        if ch == '{' {
            depth += 1;
            if let Some((_, _, buf)) = stack.last_mut() {
                buf.push(ch);
            }
        } else if ch == '}' {
            let closing_inline_mod = stack
                .last()
                .is_some_and(|(_, mod_depth, _)| *mod_depth > 0 && *mod_depth == depth);
            if closing_inline_mod {
                if let Some((mod_id, _, buf)) = stack.pop() {
                    results.push((mod_id, buf));
                }
            } else if let Some((_, _, buf)) = stack.last_mut() {
                buf.push(ch);
            }
            depth = depth.saturating_sub(1);
        } else if let Some((_, _, buf)) = stack.last_mut() {
            buf.push(ch);
        }
        i += 1;
    }

    while let Some((mod_id, _, buf)) = stack.pop() {
        results.push((mod_id, buf));
    }

    results
}

/// Extract all expanded `use <tree>;` paths from a module body.
fn extract_use_paths(code: &str) -> Vec<ExpandedUse> {
    let mut out = Vec::new();
    let chars: Vec<char> = code.chars().collect();
    let n = chars.len();
    let mut i = 0usize;

    while i < n {
        if chars[i] == 'u'
            && i + 3 < n
            && chars[i + 1] == 's'
            && chars[i + 2] == 'e'
            && chars[i + 3].is_whitespace()
            && (i == 0 || !is_ident_char(chars[i - 1]))
        {
            // Skip `use <` (e.g. `impl ... + use<'a>` precise-capturing syntax)
            let mut start = i + 3;
            while start < n && chars[start].is_whitespace() {
                start += 1;
            }
            if start < n && chars[start] == '<' {
                i = start + 1;
                continue;
            }
            let mut end = start;
            let mut brace_depth = 0usize;
            while end < n {
                match chars[end] {
                    '{' => brace_depth += 1,
                    '}' => brace_depth = brace_depth.saturating_sub(1),
                    ';' if brace_depth == 0 => break,
                    _ => {}
                }
                end += 1;
            }
            if end < n && chars[end] == ';' {
                let tree_str: String = chars[start..end].iter().collect();
                expand_use_tree(&[], tree_str.trim(), &mut out);
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }

    out
}

fn expand_use_tree(prefix: &[String], tree: &str, out: &mut Vec<ExpandedUse>) {
    let trimmed = tree.trim().trim_start_matches("::");
    if trimmed.is_empty() {
        return;
    }

    // Check for top-level `{ ... }` group at the end of a prefix.
    if let Some(open_idx) = find_top_level_char(trimmed, '{') {
        let before = trimmed[..open_idx].trim().trim_end_matches("::").trim();
        let after = &trimmed[open_idx + 1..];
        let close_idx = after.rfind('}').unwrap_or(after.len());
        let inner = &after[..close_idx];

        let mut next_prefix = prefix.to_vec();
        if !before.is_empty() {
            for seg in before.split("::") {
                let s = seg.trim();
                if !s.is_empty() {
                    next_prefix.push(s.to_owned());
                }
            }
        }

        for item in split_top_level_commas(inner) {
            expand_use_tree(&next_prefix, item, out);
        }
        return;
    }

    // Leaf `a::b::c` or `a::b::c as alias` or `self as alias`.
    let (path_part, alias) = split_as_alias(trimmed);
    let mut segs = prefix.to_vec();
    for seg in path_part.split("::") {
        let s = seg.trim();
        if s.is_empty() || s == "*" {
            continue;
        }
        if s == "self" && !segs.is_empty() {
            continue;
        }
        segs.push(s.to_owned());
    }
    if !segs.is_empty() {
        out.push(ExpandedUse {
            segments: segs,
            alias,
        });
    }
}

fn find_top_level_char(s: &str, target: char) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices() {
        if ch == target && depth == 0 {
            return Some(idx);
        }
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(&s[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    if start <= s.len() {
        out.push(&s[start..]);
    }
    out
}

fn split_as_alias(s: &str) -> (&str, Option<String>) {
    let tokens: Vec<&str> = s.split_whitespace().collect();
    if tokens.len() >= 3 && tokens[tokens.len() - 2] == "as" {
        let alias = tokens[tokens.len() - 1].to_owned();
        let path_part = s
            .rsplit_once(" as ")
            .map(|(lhs, _)| lhs.trim())
            .unwrap_or(s);
        (path_part, Some(alias))
    } else {
        (s.trim(), None)
    }
}

fn extract_extern_crates(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    let tokens: Vec<&str> = code.split_whitespace().collect();
    for w in tokens.windows(3) {
        if w[0] == "extern" && w[1] == "crate" {
            let ident = w[2].trim_end_matches(';');
            if !ident.is_empty() {
                out.push(ident.to_owned());
            }
        }
    }
    out
}

/// Extract all `ident::ident(::ident)*` qualified path chains from stripped Rust code.
fn extract_qualified_paths(code: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let chars: Vec<char> = code.chars().collect();
    let n = chars.len();
    let mut i = 0usize;

    while i < n {
        if is_ident_start(chars[i]) && (i == 0 || !is_ident_char(chars[i - 1])) {
            let mut segs: Vec<String> = Vec::new();
            let mut j = i;
            loop {
                let seg_start = j;
                while j < n && is_ident_char(chars[j]) {
                    j += 1;
                }
                if j > seg_start {
                    segs.push(chars[seg_start..j].iter().collect());
                } else {
                    break;
                }
                let mut k = j;
                while k < n && chars[k].is_whitespace() {
                    k += 1;
                }
                if k + 1 < n && chars[k] == ':' && chars[k + 1] == ':' {
                    k += 2;
                    while k < n && chars[k].is_whitespace() {
                        k += 1;
                    }
                    if k < n && is_ident_start(chars[k]) {
                        j = k;
                        continue;
                    }
                }
                break;
            }
            if segs.len() >= 2 {
                out.push(segs);
            }
            i = j;
        } else {
            i += 1;
        }
    }

    out
}

/// Resolve a parsed Rust path (`fdcare_acct::simfold::Fold`, `crate::ops::queues`,
/// `super::ops::retort`) relative to `current_mod` into a target [`ModuleId`].
fn resolve_path_to_module(current_mod: &ModuleId, segments: &[String]) -> Option<ModuleId> {
    let first = segments.first()?.as_str();
    if is_workspace_crate_ident(first) {
        let crate_name = canonical_crate_name(first);
        let mod_path = module_prefix_segments(&segments[1..]);
        return Some(ModuleId::new(crate_name, mod_path));
    }

    if first == "crate" && segments.len() >= 2 {
        let mod_path = module_prefix_segments(&segments[1..]);
        if !mod_path.is_empty() {
            return Some(ModuleId::new(&current_mod.crate_name, mod_path));
        }
        return None;
    }

    if first == "super" && segments.len() >= 2 {
        let mut base = current_mod.module_path.clone();
        let mut idx = 0usize;
        while idx < segments.len() && segments[idx] == "super" {
            base.pop();
            idx += 1;
        }
        let rest = module_prefix_segments(&segments[idx..]);
        base.extend(rest);
        if !base.is_empty() {
            return Some(ModuleId::new(&current_mod.crate_name, base));
        }
        return None;
    }

    None
}

/// Keep leading lowercase module-like segments (stop at `UpperCamelCase` type/enum names or
/// `SCREAMING_SNAKE_CASE` constants so `fdcare_acct::simfold::FoldState` maps to
/// `fdcare-acct::simfold`, and `fdcare_ledger::Anchor` maps to `fdcare-ledger`).
fn module_prefix_segments(rest: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for seg in rest {
        if seg.is_empty() {
            continue;
        }
        let first_char = seg.chars().next().unwrap_or('_');
        if first_char.is_ascii_uppercase() {
            break;
        }
        out.push(seg.clone());
    }
    out
}

fn is_workspace_crate_ident(ident: &str) -> bool {
    ident == "xtask" || ident.starts_with("fdcare_")
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

fn last_two_segments(segs: &[String]) -> Option<(&str, &str)> {
    if segs.len() < 2 {
        return None;
    }
    Some((segs[segs.len() - 2].as_str(), segs[segs.len() - 1].as_str()))
}

fn path_ends_with_seal(segs: &[String], leaf_fn: &str) -> bool {
    if segs.len() < 3 {
        return false;
    }
    let n = segs.len();
    segs[n - 3] == "utter" && segs[n - 2] == "seal" && segs[n - 1] == leaf_fn
}

fn rel_display(repo_root: &Path, path: &Path) -> String {
    path.strip_prefix(repo_root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn sorted_dir_paths(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    paths
}

fn dedup_failures(failures: &mut Vec<CheckFailure>) {
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    failures.retain(|f| seen.insert((f.code.to_owned(), f.detail.clone())));
}

fn compute_scope_repo_digest(repo_root: &Path) -> String {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"fdcare:scope-repo-digest:v1\0");
    let fixed = [
        "Cargo.toml",
        "registries/allowlist.toml",
        "registries/verbs.toml",
        "registries/seals.toml",
        "registries/refusals.toml",
        ".github/CODEOWNERS",
    ];
    for rel in fixed {
        let p = repo_root.join(rel);
        buf.extend_from_slice(rel.as_bytes());
        buf.push(0);
        if let Ok(bytes) = fs::read(&p) {
            buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            buf.extend_from_slice(&bytes);
        }
    }
    Digest32::blake3(&buf).to_hex()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn append_file(path: &Path, extra: &str) -> Result<(), String> {
    let mut content =
        fs::read_to_string(path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    content.push_str(extra);
    fs::write(path, content).map_err(|e| format!("failed to write {}: {e}", path.display()))
}

// ============================================================================
// Isolated temp workspace cloning for planted-negative checks & tests
// ============================================================================

static SCOPE_TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct ScopeTempRepo {
    root: PathBuf,
}

impl ScopeTempRepo {
    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for ScopeTempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn clone_scope_temp_repo(src_root: &Path, label: &str) -> Result<ScopeTempRepo, String> {
    let base = std::env::var_os("BIG_SCRATCH")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let seq = SCOPE_TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let root = base.join(format!("fdcare-scope-test-{pid}-{seq}-{label}"));
    fs::create_dir_all(&root).map_err(|e| format!("create temp dir: {e}"))?;

    for rel in [
        "Cargo.toml",
        "rust-toolchain.toml",
        "deny.toml",
        "registries/allowlist.toml",
        "registries/verbs.toml",
        "registries/seals.toml",
        "registries/refusals.toml",
        "xtask/Cargo.toml",
        "xtask/CONTRACT.md",
        "closures/ingest/Cargo.toml",
        "closures/ingest/rust-toolchain.toml",
        "closures/ingest/CONTRACT.md",
    ] {
        let src = src_root.join(rel);
        if src.is_file() {
            copy_file_rel(src_root, &root, Path::new(rel))?;
        }
    }
    if src_root.join(".github/CODEOWNERS").is_file() {
        copy_file_rel(src_root, &root, Path::new(".github/CODEOWNERS"))?;
    }
    copy_dir_tree(&src_root.join("xtask/src"), &root.join("xtask/src"))?;
    copy_dir_tree(
        &src_root.join("closures/ingest/src"),
        &root.join("closures/ingest/src"),
    )?;
    copy_dir_tree(&src_root.join("crates"), &root.join("crates"))?;

    Ok(ScopeTempRepo { root })
}

fn copy_file_rel(src_root: &Path, dst_root: &Path, rel: &Path) -> Result<(), String> {
    let src = src_root.join(rel);
    let dst = dst_root.join(rel);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::copy(&src, &dst)
        .map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}

fn copy_dir_tree(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        if name == "target" {
            continue;
        }
        let target = dst.join(name);
        if p.is_dir() {
            copy_dir_tree(&p, &target)?;
        } else {
            fs::copy(&p, &target)
                .map_err(|e| format!("copy {} -> {}: {e}", p.display(), target.display()))?;
        }
    }
    Ok(())
}

// ============================================================================
// Unit tests (`unit:xtask::scope`) + deterministic reachability oracle proptest
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::lift::philox::philox4x32_10;

    struct PhiloxStream {
        key: [u32; 2],
        counter: u64,
        buf: [u32; 4],
        pos: usize,
    }

    impl PhiloxStream {
        fn new(seed: u64) -> Self {
            Self {
                key: [seed as u32, (seed >> 32) as u32],
                counter: 0,
                buf: [0; 4],
                pos: 4,
            }
        }

        fn next_u32(&mut self) -> u32 {
            if self.pos >= 4 {
                let lo = self.counter as u32;
                let hi = (self.counter >> 32) as u32;
                self.buf = philox4x32_10([lo, hi, 0xBD01_9000, 0x3050_0001], self.key);
                self.counter = self.counter.wrapping_add(1);
                self.pos = 0;
            }
            let out = self.buf[self.pos];
            self.pos += 1;
            out
        }
    }

    fn real_repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives directly under repo root")
            .to_path_buf()
    }

    #[test]
    fn verb_ceiling_never_defaults_a_malformed_status_to_active() {
        for status in ["", "status = \"unknown\"", "status = true"] {
            let doc = fdcare_core::registry::parse_toml(&format!(
                "[[verb]]\nname = \"triage\"\nmilestone = \"M0\"\n{status}\n"
            )).unwrap();
            let mut failures = Vec::new();
            let counts = check_verbs_against_ceiling(&doc, Milestone::M0, &mut failures);
            assert_eq!(counts, (0, 0));
            assert_eq!(failures.len(), 1);
            assert_eq!(failures[0].code, "FDCARE-REF-524");
            assert!(failures[0].detail.contains("status"));
        }
    }

    #[test]
    fn clean_repo_passes_scope_layers_seals_and_contracts_with_zero_findings() {
        let repo = real_repo_root();

        let allow = check_allowlist_full(&repo).expect("clean repo must pass check_allowlist_full");
        assert_eq!(allow.active_milestone, Milestone::M0);
        assert_eq!(allow.main_crates.len(), 10);
        assert_eq!(allow.max_main_crates, 12);
        assert_eq!(allow.ingest_crates, vec!["fdcare-ingest".to_owned()]);
        assert!(allow.active_verbs >= 11);
        let commands = allow.command_inventory.as_ref().unwrap();
        assert_eq!(allow.active_verbs, commands.active + commands.extras);
        assert_eq!(allow.inert_future_milestones, 1); // M1 row is proposed/inert

        let layers = check_layers_full(&repo).expect("clean repo must pass check_layers_full");
        assert_eq!(layers.checked_crates, 11);
        assert_eq!(layers.core_dependency_count, 0);
        assert!(layers.checked_modules >= 20);
        assert_eq!(layers.active_seals, 3);

        let seals = check_seals(&repo).expect("clean repo must pass check_seals");
        assert_eq!(seals.active_seals, 3);
        assert!(seals.files_scanned >= 25);

        let contracts =
            check_contracts_full(&repo).expect("clean repo must pass check_contracts_full");
        assert_eq!(contracts.checked_crates.len(), 11);
        assert!(
            contracts
                .checked_boundary_modules
                .contains(&"fdcare-world::authz".to_owned()),
            "fdcare-world::authz boundary section must be verified: {:?}",
            contracts.checked_boundary_modules
        );
        assert!(contracts.refusal_citations_verified >= 40);
    }

    #[test]
    fn allowlist_planted_negatives_extra_crate_bin_verb_13th_crate_and_inert_future_row() {
        let repo = real_repo_root();

        // 1. Extra crate directory not on allowlist (`crates/fdcare-demand`) -> 524.
        let t_crate = clone_scope_temp_repo(&repo, "neg-extra-crate").expect("clone");
        fs::create_dir_all(t_crate.path().join("crates/fdcare-demand/src")).expect("mkdir");
        let errs = check_allowlist_full(t_crate.path()).expect_err("extra crate must fail 524");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-524"
                && e.exit_code == 8
                && e.fix == "wait, or draft an amendment"
                && e.detail.contains("fdcare-demand")
        }));

        // 2. Inert M1 row does NOT admit `crates/fdcare-acct` while active_milestone = M0 -> 524.
        let t_inert_try = clone_scope_temp_repo(&repo, "neg-inert-m1-crate").expect("clone");
        fs::create_dir_all(t_inert_try.path().join("crates/fdcare-acct/src")).expect("mkdir");
        let errs = check_allowlist_full(t_inert_try.path())
            .expect_err("M1 crate must remain refused while M0 is active");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-524" && e.detail.contains("fdcare-acct"))
        );

        // 3. Extra binary (`fdcare-authd` and `fdcared`) -> 524.
        for bin in ["fdcare-authd", "fdcared"] {
            let t_bin = clone_scope_temp_repo(&repo, &format!("neg-bin-{bin}")).expect("clone");
            append_file(
                &t_bin.path().join("crates/fdcare-cli/Cargo.toml"),
                &format!("\n[[bin]]\nname = \"{bin}\"\npath = \"src/main.rs\"\n"),
            )
            .expect("append bin");
            let errs = check_allowlist_full(t_bin.path()).expect_err("extra bin must fail 524");
            assert!(
                errs.iter()
                    .any(|e| e.code == "FDCARE-REF-524" && e.detail.contains(bin)),
                "expected 524 for bin '{bin}', got {errs:?}"
            );
        }

        // 4. Active verb above verb_ceiling (`milestone = "M3"`) -> 524.
        let t_verb = clone_scope_temp_repo(&repo, "neg-verb-m3").expect("clone");
        append_file(
            &t_verb.path().join("registries/verbs.toml"),
            "\n[[verb]]\nid = \"verb-future-m3\"\nname = \"future m3\"\naliases = []\ncluster = \"ops\"\nkind = \"read\"\nworlds = [\"sim\"]\nrefusals = [524]\nexits = [0]\nstatus = \"active\"\nmilestone = \"M3\"\n",
        )
        .expect("append verb");
        let errs = check_allowlist_full(t_verb.path()).expect_err("M3 active verb must fail 524");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-524"
                && e.exit_code == 8
                && e.detail.contains("verb_ceiling")
                && e.detail.contains("future m3")
        }));

        // 5. Inert future-milestone verb (`status = "proposed"`, `milestone = "M3"`) is accepted
        // ONLY as inert (counted in inert_future_verbs, never admitted in active_verbs).
        let t_inert_verb = clone_scope_temp_repo(&repo, "pos-inert-verb-m3").expect("clone");
        let baseline = check_allowlist_full(&repo).expect("baseline");
        append_file(
            &t_inert_verb.path().join("registries/verbs.toml"),
            "\n[[verb]]\nid = \"verb-proposed-m3\"\nname = \"proposed m3\"\naliases = []\ncluster = \"ops\"\nkind = \"read\"\nworlds = [\"sim\"]\nrefusals = [524]\nexits = [0]\nstatus = \"proposed\"\nmilestone = \"M3\"\n",
        )
        .expect("append proposed verb");
        let report = check_allowlist_full(t_inert_verb.path())
            .expect("proposed future verb must be accepted as inert");
        assert_eq!(report.active_verbs, baseline.active_verbs);
        assert_eq!(report.inert_future_verbs, baseline.inert_future_verbs + 1);

        // 6. Future milestone row marked `status = "active"` -> 524.
        let t_future_active = clone_scope_temp_repo(&repo, "neg-future-active-row").expect("clone");
        let allow_p = t_future_active.path().join("registries/allowlist.toml");
        let orig = fs::read_to_string(&allow_p).expect("read allowlist");
        let mutated = orig.replacen("status = \"proposed\"", "status = \"active\"", 1);
        fs::write(&allow_p, mutated).expect("write allowlist");
        let errs = check_allowlist_full(t_future_active.path())
            .expect_err("future milestone row with status=active must fail 524");
        assert!(errs.iter().any(|e| e.code == "FDCARE-REF-524"));

        // 7. 13th main crate (even with max_main_crates bumped to 13) -> 524.
        let t_13 = clone_scope_temp_repo(&repo, "neg-13th-crate").expect("clone");
        plant_thirteenth_main_crate(t_13.path()).expect("plant 13th crate");
        let errs = check_allowlist_full(t_13.path()).expect_err("13th main crate must fail 524");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-524"
                && e.exit_code == 8
                && (e.detail.contains("max_main_crates") || e.detail.contains("exceeding"))
        }));

        // 8. Exact §30.9 M1-active planted negatives: `crates/fdcare-demand` at M1, `fdcared` bin
        // at M1, `milestone = "M3"` verb at M1, and a 13th main crate at M1 all fail 524.
        let t_m1 = clone_scope_temp_repo(&repo, "neg-m1-suite").expect("clone");
        let m1_root = t_m1.path();
        for extra in ["fdcare-acct", "fdcare-bridge"] {
            let dir = m1_root.join("crates").join(extra);
            fs::create_dir_all(dir.join("src")).expect("mkdir m1 crate");
            fs::write(
                dir.join("Cargo.toml"),
                format!("[package]\nname = \"{extra}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
            )
            .expect("write Cargo.toml");
            fs::write(dir.join("src/lib.rs"), "").expect("write lib.rs");
        }
        let root_toml_p = m1_root.join("Cargo.toml");
        let root_toml = fs::read_to_string(&root_toml_p).expect("read root Cargo.toml");
        fs::write(
            &root_toml_p,
            root_toml.replacen(
                "    \"crates/fdcare-cli\",\n",
                "    \"crates/fdcare-cli\",\n    \"crates/fdcare-acct\",\n    \"crates/fdcare-bridge\",\n",
                1,
            ),
        )
        .expect("write root Cargo.toml");

        let allow_p = m1_root.join("registries/allowlist.toml");
        let mut allow_text = fs::read_to_string(&allow_p).expect("read allowlist");
        allow_text =
            allow_text.replacen("active_milestone = \"M0\"", "active_milestone = \"M1\"", 1);
        allow_text = allow_text.replacen("status = \"proposed\"", "status = \"active\"", 1);
        allow_text.push_str(
            "\n[[crate]]\nid = \"crate-fdcare-acct\"\nname = \"fdcare-acct\"\nclosure = \"main\"\npath = \"crates/fdcare-acct\"\nlayer = \"K\"\ncreated = \"M1\"\nstatus = \"active\"\nowner = \"§25\"\nmodules = []\n\n[[crate]]\nid = \"crate-fdcare-bridge\"\nname = \"fdcare-bridge\"\nclosure = \"main\"\npath = \"crates/fdcare-bridge\"\nlayer = \"E\"\ncreated = \"M1\"\nstatus = \"active\"\nowner = \"§29, §33\"\nmodules = []\n",
        );
        fs::write(&allow_p, allow_text).expect("write m1 allowlist");
        let m1_ok = check_allowlist_full(m1_root).expect("clean M1 workspace must pass");
        assert_eq!(m1_ok.active_milestone, Milestone::M1);
        assert_eq!(m1_ok.main_crates.len(), 12);

        // M1 + `crates/fdcare-demand` -> 524.
        fs::create_dir_all(m1_root.join("crates/fdcare-demand/src")).expect("mkdir demand");
        let errs = check_allowlist_full(m1_root).expect_err("fdcare-demand at M1 must fail 524");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-524" && e.detail.contains("fdcare-demand"))
        );

        // M1 + `fdcared` bin + M3 verb + 13th crate -> all reported as 524.
        append_file(
            &m1_root.join("crates/fdcare-cli/Cargo.toml"),
            "\n[[bin]]\nname = \"fdcared\"\npath = \"src/main.rs\"\n",
        )
        .expect("append fdcared");
        append_file(
            &m1_root.join("registries/verbs.toml"),
            "\n[[verb]]\nid = \"verb-m3-at-m1\"\nname = \"m3 at m1\"\naliases = []\ncluster = \"ops\"\nkind = \"read\"\nworlds = [\"sim\"]\nrefusals = [524]\nexits = [0]\nstatus = \"active\"\nmilestone = \"M3\"\n",
        )
        .expect("append m3 verb");
        let errs = check_allowlist_full(m1_root).expect_err("M1 planted negatives must fail 524");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-524" && e.detail.contains("fdcared"))
        );
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-524" && e.detail.contains("m3 at m1"))
        );
    }

    #[test]
    fn layer_and_seal_planted_negatives_fail_with_525_and_fix_text() {
        let repo = real_repo_root();

        // 1. K module (`fdcare-world`) importing from layer above (`fdcare-runtime`) -> 525.
        let t_up = clone_scope_temp_repo(&repo, "neg-layer-up").expect("clone");
        append_file(
            &t_up.path().join("crates/fdcare-world/src/lib.rs"),
            "\nuse fdcare_runtime::regions::Region;\n",
        )
        .expect("append");
        let errs = check_layers_full(t_up.path()).expect_err("back-edge must fail 525");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-525"
                && e.exit_code == 8
                && e.fix == "move the type down"
                && e.detail.contains("fdcare-runtime")
        }));

        // 2. K public type naming non-S0 higher-layer type: `ClaimView { at: fdcare_ledger::Anchor }`.
        let t_ktype = clone_scope_temp_repo(&repo, "neg-k-type-non-s0").expect("clone");
        append_file(
            &t_ktype.path().join("crates/fdcare-claim/src/lib.rs"),
            "\npub struct ClaimView { pub at: fdcare_ledger::Anchor }\n",
        )
        .expect("append");
        let errs = check_layers_full(t_ktype.path()).expect_err("K type naming S1 must fail 525");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-525"
                && e.exit_code == 8
                && e.detail.contains("fdcare-claim")
                && e.detail.contains("fdcare-ledger")
        }));

        // 3. `fdcare-gym::score` importing `fdcare-acct::simfold` (ADJ-5) -> 525.
        let t_score = clone_scope_temp_repo(&repo, "neg-score-simfold").expect("clone");
        fs::write(
            t_score.path().join("crates/fdcare-gym/src/score.rs"),
            "use fdcare_acct::simfold::Fold;\n",
        )
        .expect("write score.rs");
        let errs = check_layers_full(t_score.path()).expect_err("score->simfold must fail 525");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-525"
                && e.exit_code == 8
                && e.detail.contains("ADJ-5")
                && e.detail.contains("simfold")
        }));

        // 4. Boundary module (`fdcare-world::authz`) importing sibling non-boundary module (`ops`) -> 525.
        let t_bound = clone_scope_temp_repo(&repo, "neg-boundary-escape").expect("clone");
        append_file(
            &t_bound.path().join("crates/fdcare-world/src/authz.rs"),
            "\nuse crate::ops::queues::erlang_b;\n",
        )
        .expect("append");
        let errs = check_layers_full(t_bound.path()).expect_err("boundary escape must fail 525");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-525"
                && e.exit_code == 8
                && e.detail.contains("INV-SCOPE-2")
                && e.detail.contains("fdcare-world::authz")
        }));

        // 5. Boundary module (`fdcare-world::authz`) importing sibling boundary module (`effects`) -> OK.
        let t_bound_ok = clone_scope_temp_repo(&repo, "pos-boundary-peer").expect("clone");
        append_file(
            &t_bound_ok.path().join("crates/fdcare-world/src/authz.rs"),
            "\nuse crate::effects::EffectId;\n",
        )
        .expect("append");
        check_layers_full(t_bound_ok.path())
            .expect("boundary modules authz/effects/utter may reference each other's public types");

        // 6. Unauthorized `utter::seal::contracted` call from `fdcare-world::ops` -> 525.
        let t_seal = clone_scope_temp_repo(&repo, "neg-seal-ops").expect("clone");
        append_file(
            &t_seal.path().join("crates/fdcare-world/src/ops/mod.rs"),
            "\nfn bad() { let _ = crate::utter::seal::contracted(); }\n",
        )
        .expect("append");
        let errs =
            check_seals(t_seal.path()).expect_err("ops calling utter::seal::contracted must fail");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-525"
                && e.exit_code == 8
                && e.detail.contains("utter::seal::contracted")
                && e.detail.contains("fdcare-world::contract")
        }));

        // 7. Aliased `use crate::utter::seal as s; s::settlement()` in `fdcare-world::ops` -> 525.
        let t_seal_alias = clone_scope_temp_repo(&repo, "neg-seal-alias").expect("clone");
        append_file(
            &t_seal_alias
                .path()
                .join("crates/fdcare-world/src/ops/mod.rs"),
            "\nuse crate::utter::seal as s;\nfn bad() { let _ = s::settlement(); }\n",
        )
        .expect("append");
        let errs =
            check_seals(t_seal_alias.path()).expect_err("aliased seal call from ops must fail 525");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-525" && e.detail.contains("utter::seal::settlement")
        }));

        // 8. Authorized call to `utter::seal::contracted` from `fdcare-world::contract` -> OK.
        let t_seal_ok = clone_scope_temp_repo(&repo, "pos-seal-owner").expect("clone");
        fs::write(
            t_seal_ok.path().join("crates/fdcare-world/src/contract.rs"),
            "fn ok() { let _ = crate::utter::seal::contracted(); }\n",
        )
        .expect("write contract.rs");
        let seal_rep = check_seals(t_seal_ok.path()).expect("owner module call must pass");
        assert_eq!(seal_rep.authorized_call_sites, 1);
    }

    #[test]
    fn contract_planted_negatives_nine_missing_headings_unknown_code_and_boundary_section() {
        let repo = real_repo_root();

        // 1. Missing each of the nine headings in crate CONTRACT.md (nine cases) -> 526.
        for (idx, &(_norm_key, display_name)) in REQUIRED_CONTRACT_HEADINGS.iter().enumerate() {
            let temp = clone_scope_temp_repo(&repo, &format!("neg-hdr-{idx}")).expect("clone");
            let path = temp.path().join("crates/fdcare-core/CONTRACT.md");
            let orig = fs::read_to_string(&path).expect("read");
            let target = format!("## {display_name}");
            assert!(orig.contains(&target), "missing {target}");
            fs::write(&path, orig.replacen(&target, "## Dropped Heading", 1)).expect("write");

            let errs =
                check_contracts_full(temp.path()).expect_err("missing heading must fail 526");
            assert!(
                errs.iter().any(|e| {
                    e.code == "FDCARE-REF-526"
                        && e.exit_code == 8
                        && e.fix == "the named heading"
                        && e.detail.contains(display_name)
                }),
                "expected 526 naming '{display_name}', got {errs:?}"
            );
        }

        // 2. Missing a heading inside boundary module section (`fdcare-world::authz`) -> 526.
        let t_bmod_hdr = clone_scope_temp_repo(&repo, "neg-bmod-hdr").expect("clone");
        let wpath = t_bmod_hdr.path().join("crates/fdcare-world/CONTRACT.md");
        let worig = fs::read_to_string(&wpath).expect("read world CONTRACT.md");
        let wmut = worig.replacen("### No-Claims", "### Dropped", 1);
        assert_ne!(
            worig, wmut,
            "expected ### No-Claims in authz boundary section"
        );
        fs::write(&wpath, wmut).expect("write");
        let errs = check_contracts_full(t_bmod_hdr.path())
            .expect_err("missing boundary module heading must fail 526");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-526"
                && e.detail.contains("fdcare-world::authz")
                && e.detail.contains("No-Claims")
        }));

        // 3. Unknown refusal code cited in CONTRACT.md -> 526.
        let t_code = clone_scope_temp_repo(&repo, "neg-unknown-code").expect("clone");
        append_file(
            &t_code.path().join("crates/fdcare-core/CONTRACT.md"),
            "\n- Bogus refusal: `FDCARE-REF-999`.\n",
        )
        .expect("append");
        let errs = check_contracts_full(t_code.path()).expect_err("unknown code must fail 526");
        assert!(errs.iter().any(|e| {
            e.code == "FDCARE-REF-526" && e.exit_code == 8 && e.detail.contains("FDCARE-REF-999")
        }));

        // 4. Implemented M2-split boundary module (`effects.rs`) without CONTRACT section -> 526.
        let t_missing_bmod = clone_scope_temp_repo(&repo, "neg-missing-bmod").expect("clone");
        fs::write(
            t_missing_bmod
                .path()
                .join("crates/fdcare-world/src/effects.rs"),
            "//! effects module without contract section\n",
        )
        .expect("write effects.rs");
        let errs = check_contracts_full(t_missing_bmod.path())
            .expect_err("uncontracted boundary module must fail 526");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-526" && e.detail.contains("fdcare-world::effects")
            })
        );
    }

    /// Property-based test (512 deterministic random module graphs via `Philox4x32` plus targeted
    /// multi-hop transitive fixtures): proves `check_module_graph` agrees 100% with the independent
    /// brute-force Floyd-Warshall reachability oracle on BOTH acceptance and exact violation sets.
    #[test]
    fn proptest_layer_checker_equals_brute_force_reachability_oracle() {
        let universe: Vec<ModuleId> = vec![
            ModuleId::parse("fdcare-core::ids"),
            ModuleId::parse("fdcare-core::money"),
            ModuleId::parse("fdcare-claim::cone"),
            ModuleId::parse("fdcare-law::editions"),
            ModuleId::parse("fdcare-world::ops"),
            ModuleId::parse("fdcare-world::contract"),
            ModuleId::parse("fdcare-world::authz"),
            ModuleId::parse("fdcare-world::authz::sub"),
            ModuleId::parse("fdcare-world::effects"),
            ModuleId::parse("fdcare-world::utter"),
            ModuleId::parse("fdcare-gym::score"),
            ModuleId::parse("fdcare-gym::util"),
            ModuleId::parse("fdcare-acct::simfold"),
            ModuleId::parse("fdcare-acct::ledger_map"),
            ModuleId::parse("fdcare-ledger::cas"),
            ModuleId::parse("fdcare-bridge::airlock"),
            ModuleId::parse("fdcare-runtime::regions"),
            ModuleId::parse("fdcare-cli::verbs"),
            ModuleId::parse("fdcare-sealer::socket"),
            ModuleId::parse("fdcare-authd::signer"),
            ModuleId::parse("fdcare-ingest::snapshot"),
            ModuleId::parse("xtask::scope"),
        ];

        // Targeted transitive cases first:
        // (a) 2-hop boundary escape: authz -> authz::sub -> ops (must fail both).
        let mut g_escape = ModuleGraph::default();
        g_escape.add_edge(
            ModuleId::parse("fdcare-world::authz"),
            ModuleId::parse("fdcare-world::authz::sub"),
            "hop1",
        );
        g_escape.add_edge(
            ModuleId::parse("fdcare-world::authz::sub"),
            ModuleId::parse("fdcare-world::ops"),
            "hop2",
        );
        let fast_esc = check_module_graph(&g_escape);
        let oracle_esc = brute_force_reachability_oracle(&g_escape);
        assert_eq!(fast_esc, oracle_esc);
        assert!(!fast_esc.is_empty());

        // (b) 2-hop ADJ-5: gym::score -> gym::util -> acct::simfold (must fail both with ADJ-5).
        let mut g_adj5 = ModuleGraph::default();
        g_adj5.add_edge(
            ModuleId::parse("fdcare-gym::score"),
            ModuleId::parse("fdcare-gym::util"),
            "hop1",
        );
        g_adj5.add_edge(
            ModuleId::parse("fdcare-gym::util"),
            ModuleId::parse("fdcare-acct::simfold"),
            "hop2",
        );
        let fast_adj5 = check_module_graph(&g_adj5);
        let oracle_adj5 = brute_force_reachability_oracle(&g_adj5);
        assert_eq!(fast_adj5, oracle_adj5);
        assert!(
            fast_adj5
                .iter()
                .any(|v| v.from.is_gym_score() && v.to.is_acct_simfold())
        );

        // (c) Legal 2-hop chain: authd (BAuthd) -> runtime (E) -> ledger (S1) -> core (S0) (0 violations).
        let mut g_authd = ModuleGraph::default();
        g_authd.add_edge(
            ModuleId::parse("fdcare-authd::signer"),
            ModuleId::parse("fdcare-runtime::regions"),
            "hop1",
        );
        g_authd.add_edge(
            ModuleId::parse("fdcare-runtime::regions"),
            ModuleId::parse("fdcare-ledger::cas"),
            "hop2",
        );
        g_authd.add_edge(
            ModuleId::parse("fdcare-ledger::cas"),
            ModuleId::parse("fdcare-core::ids"),
            "hop3",
        );
        assert!(check_module_graph(&g_authd).is_empty());
        assert!(brute_force_reachability_oracle(&g_authd).is_empty());

        // 512 randomized module graphs across varying node counts and edge densities (including
        // valid-only subgraphs and adversarial random graphs).
        let mut valid_graphs_tested = 0usize;
        let mut invalid_graphs_tested = 0usize;
        for seed in 0u64..512 {
            let mut rng = PhiloxStream::new(seed);
            let node_count = 3 + (rng.next_u32() as usize % (universe.len() - 2));
            let mut chosen: Vec<ModuleId> = Vec::with_capacity(node_count);
            let mut pool = universe.clone();
            for _ in 0..node_count {
                let pick = rng.next_u32() as usize % pool.len();
                chosen.push(pool.swap_remove(pick));
            }

            let mut graph = ModuleGraph::default();
            for n in &chosen {
                graph.add_node(n.clone());
            }

            // Alternate between mostly-legal DAGs (every 4th seed) and arbitrary graphs.
            let prefer_legal = seed % 4 == 0;
            let edge_threshold = 10 + (rng.next_u32() % 35); // 10%..44% edge probability
            for u in &chosen {
                for v in &chosen {
                    if u == v {
                        continue;
                    }
                    let roll = rng.next_u32() % 100;
                    if roll < edge_threshold {
                        if prefer_legal && module_direct_edge_allowed(u, v).is_err() {
                            continue;
                        }
                        graph.add_edge(u.clone(), v.clone(), format!("seed-{seed}"));
                    }
                }
            }

            let fast = check_module_graph(&graph);
            let oracle = brute_force_reachability_oracle(&graph);
            assert_eq!(
                fast, oracle,
                "layer checker diverged from Floyd-Warshall oracle on random graph seed={seed}"
            );
            if fast.is_empty() {
                valid_graphs_tested += 1;
            } else {
                invalid_graphs_tested += 1;
            }
        }

        assert!(
            valid_graphs_tested >= 100,
            "expected >= 100 valid random graphs, got {valid_graphs_tested}"
        );
        assert!(
            invalid_graphs_tested >= 300,
            "expected >= 300 invalid random graphs, got {invalid_graphs_tested}"
        );
    }
}
