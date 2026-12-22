//! `fdcare triage` (also bare `fdcare`) and `fdcare next` (BD-056, section 28.5).
//!
//! Triage ranks every source in five fixed tiers: (1) custody, (2) statutory money clocks,
//! (3) records, (4) packets, not-ready apart from ready, (5) other interlocks, `H-...` requests,
//! advisories, `Unknown` effects, stale editions and due forecasts. Within a tier, items sort by
//! time left on the governing clock. A tier is always present, even when empty, so it never hides a
//! lower one; `--focus` and `--actionable` drop sources and keep the order. A source with no data
//! source in this binary or world is listed with the reason, read from `registries/verbs.toml`,
//! and no items: nothing is invented. `next` turns the ranked items plus orientation reads into
//! read-only `CommandTemplate`s and never proposes a reserved act (INV-P8).

mod custody;

use super::doctor::{self, ComponentReport, Health, ProbeContext};
use super::*;
use fdcare_claim::envelope::MAX_ENVELOPE_BYTES;
use fdcare_cli::verbs::{VerbKind, VerbRegistry, damerau_levenshtein, extract_reserved_act_ids};
use std::collections::BTreeSet;

/// The subsystem a source belongs to (`--focus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Subsystem {
    Ops,
    Custody,
    Authority,
    Gym,
}

impl Subsystem {
    const ALL: [Self; 4] = [Self::Ops, Self::Custody, Self::Authority, Self::Gym];

    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Ops => "ops",
            Self::Custody => "custody",
            Self::Authority => "authority",
            Self::Gym => "gym",
        }
    }
}

/// Tier names in rank order (section 28.5).
pub(super) const TIERS: [&str; 5] = [
    "custody",
    "statutory_money_clocks",
    "records",
    "packets",
    "other",
];

/// The section-28.5 health components triage reports.
pub(super) const HEALTH: [&str; 6] = [
    "sealer",
    "separation",
    "authd",
    "fa_bridge",
    "mirrors",
    "law_pack",
];

/// One triage source.
#[derive(Clone, Copy, Debug)]
pub(super) struct SourceSpec {
    pub(super) id: &'static str,
    pub(super) tier: u8,
    pub(super) subsystem: Subsystem,
    /// A human performs the next step (dropped by `--actionable`).
    pub(super) human_gated: bool,
    pub(super) what: &'static str,
    /// The registry verb that reads this source.
    pub(super) verb: &'static str,
}

const fn src(
    id: &'static str,
    tier: u8,
    subsystem: Subsystem,
    human_gated: bool,
    what: &'static str,
    verb: &'static str,
) -> SourceSpec {
    SourceSpec {
        id,
        tier,
        subsystem,
        human_gated,
        what,
        verb,
    }
}

/// Every source, in rank order within its tier.
pub(super) const SOURCES: [SourceSpec; 17] = [
    src(
        "custody_unknown",
        1,
        Subsystem::Custody,
        false,
        "CustodyUnknown cases (FDCARE-REF-127)",
        "case board",
    ),
    src(
        "identity_discrepancies",
        1,
        Subsystem::Custody,
        false,
        "open identity discrepancies",
        "discrepancy show",
    ),
    src(
        "clock_breaches",
        1,
        Subsystem::Custody,
        false,
        "custody clock breaches",
        "deadline list",
    ),
    src(
        "clocks_due_24h",
        1,
        Subsystem::Custody,
        false,
        "custody clocks due within 24 h",
        "deadline list",
    ),
    src(
        "preneed_cancellation_deadlines",
        2,
        Subsystem::Ops,
        false,
        "preneed cancellation deadlines (FDCARE-REF-172)",
        "preneed cancel quote",
    ),
    src(
        "trust_deposit_deadlines",
        2,
        Subsystem::Ops,
        false,
        "trust deposit deadlines (FDCARE-REF-140)",
        "trust deposits",
    ),
    src(
        "space_discrepancies",
        3,
        Subsystem::Ops,
        false,
        "open space discrepancies",
        "space show",
    ),
    src(
        "trust_discrepancies",
        3,
        Subsystem::Ops,
        false,
        "open trust discrepancies",
        "discrepancy show",
    ),
    src(
        "conflicted_r3_residuals",
        3,
        Subsystem::Ops,
        false,
        "conflicted R3 trust residuals",
        "trust deposits",
    ),
    src(
        "packets_not_ready",
        4,
        Subsystem::Authority,
        true,
        "reserved-act packets not ready",
        "act status",
    ),
    src(
        "packets_ready",
        4,
        Subsystem::Authority,
        true,
        "reserved-act packets ready for a human",
        "act status",
    ),
    src(
        "open_interlocks",
        5,
        Subsystem::Custody,
        false,
        "other open interlocks",
        "case board",
    ),
    src(
        "pending_human_act_requests",
        5,
        Subsystem::Authority,
        true,
        "pending H-... requests",
        "act status",
    ),
    src(
        "advisories_awaiting_staff",
        5,
        Subsystem::Authority,
        true,
        "advisories awaiting staff",
        "advisory raise",
    ),
    src(
        "unknown_effects",
        5,
        Subsystem::Authority,
        false,
        "Unknown effects",
        "effect status",
    ),
    src(
        "stale_editions",
        5,
        Subsystem::Ops,
        false,
        "stale law editions",
        "rules show",
    ),
    src(
        "due_forecasts",
        5,
        Subsystem::Gym,
        false,
        "due forecasts",
        "forecast ledger",
    ),
];

/// Per-source item ceiling, further bounded by the available envelope bytes.
const MAX_ITEMS_PER_SOURCE: usize = 16;

/// One ranked item.
#[derive(Clone, Debug)]
pub(super) struct TriageItem {
    pub(super) source: &'static str,
    pub(super) id: String,
    pub(super) clock: &'static str,
    /// Rank before rounding. The difference between two i64 instants can exceed i64.
    pub(super) time_left_us: Option<i128>,
    pub(super) command: CommandTemplate,
    pub(super) why: String,
}

impl TriageItem {
    fn time_left_s(&self) -> Option<i128> {
        self.time_left_us.map(|us| us.div_euclid(1_000_000))
    }
}

/// What a source yielded.
#[derive(Clone, Debug)]
pub(super) enum SourceState {
    Live(Vec<TriageItem>),
    Unavailable(String),
}

/// A source with its registry facts and state.
#[derive(Clone, Debug)]
pub(super) struct SourceView {
    pub(super) spec: SourceSpec,
    pub(super) verb_status: String,
    pub(super) owner: String,
    pub(super) state: SourceState,
}

/// One tier after filtering and ranking.
#[derive(Debug)]
pub(super) struct Tier {
    pub(super) tier: u8,
    pub(super) sources: Vec<SourceView>,
    pub(super) items: Vec<TriageItem>,
}

/// Rank sources into the five tiers. `focus` and `actionable` drop sources (returned with the
/// reason) and never reorder; every tier is returned, empty or not.
pub(super) fn rank(
    sources: Vec<SourceView>,
    focus: Option<Subsystem>,
    actionable: bool,
) -> (Vec<Tier>, Vec<(SourceSpec, String)>) {
    let mut tiers: Vec<Tier> = (1..=5)
        .map(|tier| Tier {
            tier,
            sources: Vec::new(),
            items: Vec::new(),
        })
        .collect();
    let mut keyed: Vec<Vec<(usize, TriageItem)>> = vec![Vec::new(); 5];
    let mut omitted = Vec::new();
    for (order, view) in sources.into_iter().enumerate() {
        if let Some(f) = focus
            && view.spec.subsystem != f
        {
            omitted.push((view.spec, format!("outside --focus {}", f.as_str())));
            continue;
        }
        if actionable && view.spec.human_gated {
            omitted.push((view.spec, "human-gated (--actionable)".to_owned()));
            continue;
        }
        let slot = usize::from(view.spec.tier.clamp(1, 5) - 1);
        if let SourceState::Live(items) = &view.state {
            keyed[slot].extend(items.iter().cloned().map(|item| (order, item)));
        }
        tiers[slot].sources.push(view);
    }
    for (tier, mut items) in tiers.iter_mut().zip(keyed) {
        items.sort_by(|(oa, a), (ob, b)| {
            let clock = |i: &TriageItem| (i.time_left_us.is_none(), i.time_left_us);
            clock(a)
                .cmp(&clock(b))
                .then(oa.cmp(ob))
                .then_with(|| a.id.cmp(&b.id))
        });
        tier.items = items.into_iter().map(|(_, item)| item).collect();
    }
    (tiers, omitted)
}

/// The registry facts of a source's backing verb, and the reason it has no data when no reader in
/// this binary covers it.
fn source_view(
    spec: SourceSpec,
    verbs: &VerbRegistry,
    gathered: Option<SourceState>,
) -> SourceView {
    let active = verbs.active_milestone().as_str();
    let (verb_status, owner, reason) = match verbs.by_name(spec.verb) {
        Some(row) => {
            let status = row.status.as_str();
            let reason = if verbs.active_by_id(&row.id).is_some() {
                format!("`{}` is active, but triage does not read it yet", row.name)
            } else {
                format!(
                    "no data source at {active}: `{}` is {status} in registries/verbs.toml (milestone {}, owning bead {})",
                    row.name,
                    row.milestone.as_str(),
                    row.bead
                )
            };
            (
                format!("{status} ({}, {})", row.milestone.as_str(), row.bead),
                row.bead.clone(),
                reason,
            )
        }
        None => (
            "unregistered".to_owned(),
            "unregistered".to_owned(),
            format!("`{}` is not registered in registries/verbs.toml", spec.verb),
        ),
    };
    SourceView {
        spec,
        verb_status,
        owner,
        state: gathered.unwrap_or(SourceState::Unavailable(reason)),
    }
}

const NO_WORLD: &str = "no world is bound; run `fdcare world list`";
const NO_STORE: &str =
    "no ledger store is configured (FDCARE_STORE_ROOT, FDCARE_STORE_KEYS and FDCARE_TENANT)";

fn store_unset(env: &CliEnv) -> bool {
    ["FDCARE_STORE_ROOT", "FDCARE_STORE_KEYS", "FDCARE_TENANT"]
        .iter()
        .any(|key| env.get(key).is_none())
}

/// Due forecasts in the bound world: unresolved registrations past their cutoff (read-only).
fn due_forecasts(ctx: &ProbeContext<'_>) -> (SourceState, Option<(String, NextAction)>) {
    let unavailable = |reason: String| (SourceState::Unavailable(reason), None);
    if ctx.parsed.bound_world.is_none() {
        return unavailable(NO_WORLD.to_owned());
    }
    if store_unset(ctx.env) {
        return unavailable(NO_STORE.to_owned());
    }
    if ["verb-forecast-due", "verb-forecast-score"]
        .iter()
        .any(|id| ctx.regs.verbs.active_by_id(id).is_none())
    {
        return unavailable("forecast review reads are not admitted".to_owned());
    }
    let (registry, page, action) = match forecast_read::orientation_queue(ctx.parsed, ctx.env) {
        Ok(queue) => queue,
        Err(store_read::ReadError(code, detail)) => {
            // Store errors can include local paths. Only expose known diagnostics.
            let reason = match detail.as_str() {
                "CELL-FCST is not provisioned in this partition"
                | "observation time precedes committed forecast snapshot evidence"
                | "system UTC clock unavailable"
                | "invalid SOURCE_DATE_EPOCH"
                | "clock is outside supported range" => &detail,
                _ => "could not open and verify the forecast ledger and its dependencies",
            };
            return unavailable(format!("{reason} (FDCARE-REF-{code:03})"));
        }
    };
    let items = registry
        .due(page.at)
        .into_iter()
        .map(|c| {
            let id = c.forecast_id.as_str().to_owned();
            let cutoff = c.record.cutoff_rule.lower_bound().as_micros();
            TriageItem {
                source: "due_forecasts",
                clock: "forecast cutoff",
                time_left_us: Some(i128::from(cutoff) - i128::from(page.at.as_micros())),
                command: fdcare_cmd("forecast score", vec![id.clone()]),
                why: "an unresolved forecast has reached its cutoff; read its score or pending status".to_owned(),
                id,
            }
        })
        .collect();
    (SourceState::Live(items), Some((page.as_of(), action)))
}

/// Everything triage and next read, gathered once per invocation.
struct Orientation {
    context: JsonObject,
    due_action: Option<NextAction>,
    health: Vec<ComponentReport>,
    tiers: Vec<Tier>,
    omitted: Vec<(SourceSpec, String)>,
    live: usize,
    unavailable: usize,
}

impl Orientation {
    fn gather(
        regs: &CliRegistries,
        env: &CliEnv,
        parsed: &ParsedArgs,
        focus: Option<Subsystem>,
        actionable: bool,
    ) -> Self {
        let ctx = ProbeContext { regs, env, parsed };
        let health = doctor::run_probes(&doctor::default_probes(), &ctx, Some(&HEALTH));
        let (mut custody_sources, custody_snapshot) =
            if focus.is_none_or(|focus| focus == Subsystem::Custody) {
                custody::gather(&ctx)
            } else {
                (BTreeMap::new(), None)
            };
        let mut due_link = None;
        let views = SOURCES
            .iter()
            .map(|spec| {
                let mut spec = *spec;
                let gathered = if let Some(state) = custody_sources.remove(spec.id) {
                    // M0 case show reads the same projection; no later surface is needed.
                    spec.verb = "case show";
                    Some(state)
                } else if spec.id == "due_forecasts" && focus.is_none_or(|f| f == Subsystem::Gym) {
                    let (state, link) = due_forecasts(&ctx);
                    if link.is_some() {
                        spec.verb = "forecast due";
                    }
                    due_link = link;
                    Some(state)
                } else {
                    None
                };
                source_view(spec, &regs.verbs, gathered)
            })
            .collect();
        let (tiers, omitted) = rank(views, focus, actionable);
        let (live, unavailable) =
            tiers
                .iter()
                .flat_map(|t| &t.sources)
                .fold((0, 0), |(l, u), s| match s.state {
                    SourceState::Live(_) => (l + 1, u),
                    SourceState::Unavailable(_) => (l, u + 1),
                });
        let milestone = scope_status(&regs.docs_sources.allowlist_toml).map_or_else(
            |_| regs.verbs.active_milestone().as_str().to_owned(),
            |s| s.active_milestone,
        );
        let mut context = JsonObject::new();
        context.insert("world", JsonValue::Str(parsed.world_id.clone()));
        context.insert("milestone", JsonValue::Str(milestone));
        context.insert(
            "data_hash",
            parsed.bound_world.as_ref().map_or(JsonValue::Null, |b| {
                JsonValue::Str(b.descriptor().data_hash().to_hex())
            }),
        );
        context.insert(
            "focus",
            JsonValue::Str(focus.map_or("all", Subsystem::as_str).to_owned()),
        );
        context.insert("actionable", JsonValue::Bool(actionable));
        if let Some(snapshot) = custody_snapshot {
            context.insert("custody_snapshot", snapshot);
        }
        let due_action = due_link.map(|(at, action)| {
            context.insert("forecast_as_of", JsonValue::Str(at));
            action
        });
        Self {
            context,
            due_action,
            health,
            tiers,
            omitted,
            live,
            unavailable,
        }
    }

    fn degraded(&self) -> bool {
        self.unavailable > 0 || self.health.iter().any(|r| r.health != Health::Healthy)
    }

    fn health_json(&self) -> JsonValue {
        let mut o = JsonObject::new();
        for r in &self.health {
            let mut c = JsonObject::new();
            c.insert("status", JsonValue::Str(r.health.as_str().to_owned()));
            c.insert("state", JsonValue::Str(r.state.clone()));
            c.insert("detail", JsonValue::Str(r.detail.clone()));
            o.insert(r.component, JsonValue::Object(c));
        }
        JsonValue::Object(o)
    }

    fn tiers_json(&self, item_budget: usize) -> JsonValue {
        let item_json = |i: &TriageItem| {
            let mut o = JsonObject::new();
            o.insert("source", JsonValue::Str(i.source.to_owned()));
            o.insert("id", JsonValue::Str(i.id.clone()));
            o.insert("clock", JsonValue::Str(i.clock.to_owned()));
            o.insert(
                "time_left_s",
                i.time_left_s()
                    .map_or(JsonValue::Null, |s| JsonValue::Str(s.to_string())),
            );
            o.insert("command", JsonValue::Str(i.command.render_display()));
            o.insert("why", JsonValue::Str(i.why.clone()));
            JsonValue::Object(o)
        };
        struct Candidate {
            tier: usize,
            source: &'static str,
            json: JsonValue,
            bytes: usize,
        }
        let mut candidates = Vec::new();
        let mut per_source = BTreeMap::new();
        for (tier, t) in self.tiers.iter().enumerate() {
            for item in &t.items {
                let count = per_source.entry(item.source).or_insert(0);
                *count += 1;
                if *count <= MAX_ITEMS_PER_SOURCE {
                    let json = item_json(item);
                    // Reserve a separator even for the first row. All other bytes are
                    // already present in the empty-list envelope used to set this budget.
                    let bytes = json.to_canonical_json().len() + 1;
                    candidates.push(Candidate {
                        tier,
                        source: item.source,
                        json,
                        bytes,
                    });
                }
            }
        }
        let mut remaining = item_budget;
        let mut selected = vec![false; candidates.len()];
        let mut represented = BTreeSet::new();
        let mut blocked = BTreeSet::new();
        // Reserve the highest-ranked item from every live source before filling
        // the remaining space. A busy custody source cannot hide a lower tier.
        for (index, candidate) in candidates.iter().enumerate() {
            if represented.insert(candidate.source) {
                if candidate.bytes <= remaining {
                    selected[index] = true;
                    remaining -= candidate.bytes;
                } else {
                    blocked.insert(candidate.source);
                }
            }
        }
        for (index, candidate) in candidates.iter().enumerate() {
            if selected[index] || blocked.contains(candidate.source) {
                continue;
            }
            if candidate.bytes <= remaining {
                selected[index] = true;
                remaining -= candidate.bytes;
            } else {
                // Keep a prefix of each source: never replace an omitted urgent
                // item with a shorter, less urgent item from that same source.
                blocked.insert(candidate.source);
            }
        }
        let mut listed: Vec<Vec<JsonValue>> = vec![Vec::new(); self.tiers.len()];
        let mut shown_per_source = BTreeMap::new();
        for (selected, candidate) in selected.into_iter().zip(candidates) {
            if selected {
                *shown_per_source.entry(candidate.source).or_insert(0) += 1;
                listed[candidate.tier].push(candidate.json);
            }
        }
        let source_json = |s: &SourceView| {
            let mut o = JsonObject::new();
            o.insert("id", JsonValue::Str(s.spec.id.to_owned()));
            o.insert(
                "subsystem",
                JsonValue::Str(s.spec.subsystem.as_str().to_owned()),
            );
            o.insert("human_gated", JsonValue::Bool(s.spec.human_gated));
            o.insert("what", JsonValue::Str(s.spec.what.to_owned()));
            o.insert("backing_verb", JsonValue::Str(s.spec.verb.to_owned()));
            o.insert("verb_status", JsonValue::Str(s.verb_status.clone()));
            o.insert("owner", JsonValue::Str(s.owner.clone()));
            let (state, reason, count) = match &s.state {
                SourceState::Live(items) => ("live", JsonValue::Null, items.len()),
                SourceState::Unavailable(r) => ("unavailable", JsonValue::Str(r.clone()), 0),
            };
            o.insert("state", JsonValue::Str(state.to_owned()));
            o.insert("reason", reason);
            o.insert("items_count", json_count(count));
            let omitted = count - shown_per_source.get(s.spec.id).copied().unwrap_or(0);
            if omitted > 0 {
                o.insert("items_omitted", json_count(omitted));
            }
            JsonValue::Object(o)
        };
        JsonValue::Array(
            self.tiers
                .iter()
                .zip(listed)
                .map(|(t, listed)| {
                    let mut o = JsonObject::new();
                    o.insert("tier", JsonValue::Str(t.tier.to_string()));
                    o.insert(
                        "name",
                        JsonValue::Str(TIERS[usize::from(t.tier - 1)].to_owned()),
                    );
                    o.insert("items_count", json_count(t.items.len()));
                    o.insert("items_omitted", json_count(t.items.len() - listed.len()));
                    o.insert("items", JsonValue::Array(listed));
                    o.insert(
                        "sources",
                        JsonValue::Array(t.sources.iter().map(source_json).collect()),
                    );
                    JsonValue::Object(o)
                })
                .collect(),
        )
    }

    fn omitted_json(&self) -> JsonValue {
        JsonValue::Array(
            self.omitted
                .iter()
                .map(|(spec, why)| {
                    let mut o = JsonObject::new();
                    o.insert("id", JsonValue::Str(spec.id.to_owned()));
                    o.insert("tier", JsonValue::Str(spec.tier.to_string()));
                    o.insert("reason", JsonValue::Str(why.clone()));
                    JsonValue::Object(o)
                })
                .collect(),
        )
    }

    fn warnings(&self) -> Vec<(String, String)> {
        let mut w = Vec::new();
        if self.unavailable > 0 {
            w.push((
                "TRIAGE_SOURCE_UNAVAILABLE".to_owned(),
                format!(
                    "{} of {} triage sources have no data source in this binary or world",
                    self.unavailable,
                    self.unavailable + self.live
                ),
            ));
        }
        let unwell = self
            .health
            .iter()
            .filter(|r| r.health != Health::Healthy)
            .count();
        if unwell > 0 {
            w.push((
                "HEALTH_NOT_HEALTHY".to_owned(),
                format!(
                    "{unwell} of {} health components are not healthy",
                    self.health.len()
                ),
            ));
        }
        w
    }

    /// One non-PII decision line: the filter, tier sizes, source states and digests.
    fn trace(&self, verb: &str, world_id: &str, registry_digest: &str) -> String {
        let tiers = self
            .tiers
            .iter()
            .map(|t| t.items.len().to_string())
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"event\":\"triage_rank\",\"verb\":\"{}\",\"world_id\":\"{}\",\"focus\":\"{}\",\"actionable\":{},\"tier_items\":[{tiers}],\"live_sources\":{},\"unavailable_sources\":{},\"omitted_sources\":{},\"registry_digest\":\"{}\"}}",
            escape_json(verb),
            escape_json(world_id),
            self.context
                .get("focus")
                .and_then(JsonValue::as_str)
                .unwrap_or("all"),
            matches!(self.context.get("actionable"), Some(JsonValue::Bool(true))),
            self.live,
            self.unavailable,
            self.omitted.len(),
            escape_json(registry_digest),
        )
    }

    fn ranked_items(&self) -> impl Iterator<Item = (u8, &TriageItem)> {
        self.tiers
            .iter()
            .flat_map(|t| t.items.iter().map(move |i| (t.tier, i)))
    }
}

fn parse_focus(raw: Option<&str>) -> Result<Option<Subsystem>, (String, String)> {
    match raw {
        None | Some("all") => Ok(None),
        Some(v) => Subsystem::ALL
            .into_iter()
            .find(|s| s.as_str() == v)
            .map(Some)
            .ok_or_else(|| {
                let near = Subsystem::ALL
                    .iter()
                    .map(|s| s.as_str())
                    .chain(["all"])
                    .find(|s| damerau_levenshtein(s, v) == 1)
                    .unwrap_or("all");
                (
                    format!("unknown --focus '{v}'; expected ops, custody, authority, gym or all"),
                    near.to_owned(),
                )
            }),
    }
}

#[allow(clippy::too_many_arguments)]
fn finish(
    row: &VerbRow,
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
    degraded: bool,
    data: Vec<(&str, JsonValue)>,
    warnings: Vec<(String, String)>,
    actions: Vec<NextAction>,
    text: String,
    trace: String,
) -> CliResult {
    let exit = if degraded { 4 } else { 0 };
    let stdout = if parsed.json_mode {
        match build_read_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            regs.verbs.digest(),
            degraded,
            data,
            warnings,
            actions,
        ) {
            Ok(env) => format!("{}\n", env.to_canonical_json()),
            Err(e) => {
                return refuse_envelope_error(
                    regs,
                    &row.name,
                    &parsed.world_id,
                    as_of,
                    &e,
                    parsed.json_mode,
                );
            }
        }
    } else {
        text
    };
    let mut trace_event = format_trace(
        &row.name,
        exit,
        None,
        None,
        &parsed.world_id,
        regs.verbs.digest(),
    );
    trace_event.push('\n');
    trace_event.push_str(&trace);
    CliResult {
        exit_code: exit,
        stdout,
        stderr: String::new(),
        trace_event,
    }
}

fn usage(
    row: &VerbRow,
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
    detail: &str,
    fix: CommandTemplate,
) -> CliResult {
    refuse_usage_with_cmd(
        &regs.catalog,
        &row.name,
        &parsed.world_id,
        as_of,
        detail,
        Some(fix),
        &format!("run `fdcare {} --help`", row.name),
        parsed.json_mode,
    )
}

pub(super) fn handle_triage(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    if !rest.is_empty() {
        return usage(
            row,
            parsed,
            regs,
            as_of,
            "triage takes no positional arguments; usage: `fdcare triage [--focus ops|custody|authority|gym|all] [--actionable] [--json]`",
            fdcare_cmd("triage", Vec::new()),
        );
    }
    let focus = match parse_focus(parsed.focus.as_deref()) {
        Ok(f) => f,
        Err((detail, near)) => {
            return usage(
                row,
                parsed,
                regs,
                as_of,
                &detail,
                fdcare_cmd("triage", vec!["--focus".to_owned(), near]),
            );
        }
    };
    let o = Orientation::gather(regs, env, parsed, focus, parsed.actionable);

    // Several alerts can share a case page. Keep the highest-ranked reason
    // for each action, without dropping individual alerts from their tiers.
    let mut seen = BTreeSet::new();
    let mut actions: Vec<NextAction> = o
        .ranked_items()
        .filter(|(_, i)| seen.insert(i.command.render_display()))
        .take(8)
        .map(|(tier, i)| NextAction {
            command: i.command.clone(),
            why: format!("tier {tier} ({}): {}", TIERS[usize::from(tier - 1)], i.why),
            requires: "none".to_owned(),
        })
        .collect();
    actions.extend(o.due_action.iter().cloned());
    actions.extend(doctor::unbound_world_actions(
        parsed,
        regs.verbs.active_milestone(),
    ));
    actions.push(NextAction {
        command: fdcare_cmd("next", Vec::new()),
        why: "list the top runnable read-only moves".to_owned(),
        requires: "none".to_owned(),
    });
    actions.push(NextAction {
        command: fdcare_cmd("doctor", Vec::new()),
        why: "inspect all twelve components and the fallbacks in force".to_owned(),
        requires: "none".to_owned(),
    });

    let mut text = format!(
        "triage world={} milestone={} data_hash={} focus={} actionable={}\nhealth:",
        parsed.world_id,
        o.context
            .get("milestone")
            .and_then(JsonValue::as_str)
            .unwrap_or("?"),
        o.context
            .get("data_hash")
            .and_then(JsonValue::as_str)
            .unwrap_or("-"),
        focus.map_or("all", Subsystem::as_str),
        parsed.actionable
    );
    for r in &o.health {
        text.push_str(&format!(
            " {}={}({})",
            r.component,
            r.health.as_str(),
            r.state
        ));
    }
    text.push('\n');
    for t in &o.tiers {
        text.push_str(&format!(
            "tier {} {}: {} item(s)\n",
            t.tier,
            TIERS[usize::from(t.tier - 1)],
            t.items.len()
        ));
        for i in &t.items {
            let left = i
                .time_left_s()
                .map_or_else(|| "-".to_owned(), |s| format!("{s}s"));
            text.push_str(&format!(
                "  {} {} [{} {left}] {}\n",
                i.source,
                i.id,
                i.clock,
                i.command.render_display()
            ));
        }
        for s in &t.sources {
            if let SourceState::Unavailable(reason) = &s.state {
                text.push_str(&format!("  - {} unavailable: {reason}\n", s.spec.id));
            }
        }
    }
    for (spec, why) in &o.omitted {
        text.push_str(&format!(
            "omitted {} (tier {}): {why}\n",
            spec.id, spec.tier
        ));
    }
    for a in &actions {
        text.push_str(&format!("next: {}\n", a.command.render_display()));
    }

    let trace = format!(
        "{}\n{}",
        o.trace(&row.name, &parsed.world_id, regs.verbs.digest()),
        doctor::probe_trace(&o.health, &row.name, regs.verbs.digest())
    );
    let data = |item_budget| {
        vec![
            ("context", JsonValue::Object(o.context.clone())),
            ("health", o.health_json()),
            ("next_actions", o.tiers_json(item_budget)),
            ("omitted_sources", o.omitted_json()),
        ]
    };
    let warnings = o.warnings();
    let item_budget = if parsed.json_mode {
        // Measure the complete sealed envelope, including snapshot evidence and
        // runnable actions. Fixed row caps alone cannot bound several live queues.
        match build_read_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            regs.verbs.digest(),
            o.degraded(),
            data(0),
            warnings.clone(),
            actions.clone(),
        ) {
            Ok(empty) => MAX_ENVELOPE_BYTES.saturating_sub(empty.to_canonical_json().len()),
            Err(error) => {
                return refuse_envelope_error(
                    regs,
                    &row.name,
                    &parsed.world_id,
                    as_of,
                    &error,
                    parsed.json_mode,
                );
            }
        }
    } else {
        usize::MAX
    };
    finish(
        row,
        parsed,
        regs,
        as_of,
        o.degraded(),
        data(item_budget),
        warnings,
        actions,
        text,
        trace,
    )
}

/// Why a candidate move is not proposed, or the verb kind of an admissible one. `next` proposes
/// only active read or explain verbs and never a command naming a reserved act (INV-P8).
pub(super) fn screen(
    cmd: &CommandTemplate,
    verbs: &VerbRegistry,
    reserved_acts: &BTreeSet<String>,
) -> Result<VerbKind, String> {
    if cmd.program != "fdcare" {
        return Err(format!("program `{}` is not fdcare", cmd.program));
    }
    let Some(row) = verbs.by_name(&cmd.verb) else {
        return Err(format!("`{}` is not a registered verb", cmd.verb));
    };
    if verbs.active_by_id(&row.id).is_none() {
        return Err(format!(
            "`{}` is not active at {}",
            row.name,
            verbs.active_milestone().as_str()
        ));
    }
    if !matches!(row.kind, VerbKind::Read | VerbKind::Explain) || row.prepares_for.is_some() {
        return Err(format!(
            "`{}` is a {} verb; next proposes read-only moves",
            row.name,
            row.kind.as_str()
        ));
    }
    if let Some(act) = row
        .name
        .split(' ')
        .chain(cmd.argv.iter().map(String::as_str))
        .find(|t| reserved_acts.contains(*t))
    {
        return Err(format!(
            "names reserved act {act} (INV-P8: the agent prepares, a human performs)"
        ));
    }
    Ok(row.kind)
}

pub(super) fn handle_next(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let default_fix = || fdcare_cmd("next", vec!["--count".to_owned(), "5".to_owned()]);
    if !rest.is_empty() {
        return usage(
            row,
            parsed,
            regs,
            as_of,
            "next takes no positional arguments; usage: `fdcare next [--count N] [--json]`",
            default_fix(),
        );
    }
    let count = match parsed.count.as_deref().map(str::parse::<usize>) {
        None => 5,
        Some(Ok(n)) if (1..=50).contains(&n) => n,
        Some(_) => {
            return usage(
                row,
                parsed,
                regs,
                as_of,
                "--count must be in 1..=50",
                default_fix(),
            );
        }
    };
    let reserved =
        extract_reserved_act_ids(&regs.docs_sources.reserved_acts_toml).unwrap_or_default();
    let o = Orientation::gather(regs, env, parsed, None, true);

    let mut candidates: Vec<(CommandTemplate, String, String)> = o
        .ranked_items()
        .map(|(tier, i)| {
            (
                i.command.clone(),
                i.why.clone(),
                format!("tier {tier}: {}", i.source),
            )
        })
        .collect();
    for a in doctor::unbound_world_actions(parsed, regs.verbs.active_milestone()) {
        candidates.push((a.command, a.why, "orientation".to_owned()));
    }
    if let Some(r) = o
        .health
        .iter()
        .filter(|r| r.health != Health::Healthy)
        .max_by_key(|r| r.health)
        && let Some(cmd) = &r.command
    {
        candidates.push((
            cmd.clone(),
            r.action.clone().unwrap_or_default(),
            format!("health: {}", r.component),
        ));
    }
    let store_configured = ["FDCARE_STORE_ROOT", "FDCARE_STORE_KEYS", "FDCARE_TENANT"]
        .iter()
        .all(|k| env.get(k).is_some());
    if parsed.bound_world.is_some() && store_configured {
        candidates.push((
            fdcare_cmd("tape status", Vec::new()),
            "check vintage tape freshness in the bound world".to_owned(),
            "orientation".to_owned(),
        ));
        candidates.push((
            fdcare_cmd("ledger head", Vec::new()),
            "read the verified ledger heads of the bound world".to_owned(),
            "orientation".to_owned(),
        ));
    }
    candidates.push((
        fdcare_cmd("doctor", Vec::new()),
        "inspect all twelve components and the fallbacks in force".to_owned(),
        "orientation".to_owned(),
    ));
    candidates.push((
        fdcare_cmd("capabilities", Vec::new()),
        "list admitted verbs, limits and reachable refusals".to_owned(),
        "orientation".to_owned(),
    ));
    candidates.push((
        fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
        "read the generated usage guide".to_owned(),
        "orientation".to_owned(),
    ));

    let mut seen = BTreeSet::new();
    let mut moves = Vec::new();
    let mut rejected = Vec::new();
    let screened = candidates.len();
    for (cmd, why, origin) in candidates {
        if !seen.insert(cmd.render_display()) {
            continue;
        }
        match screen(&cmd, &regs.verbs, &reserved) {
            Ok(kind) => moves.push((cmd, why, origin, kind)),
            Err(reason) => rejected.push((cmd, reason)),
        }
    }
    moves.truncate(count);
    // Re-check what is proposed against the reserved-act registry (reported, never assumed).
    let reserved_named = |shown: usize| {
        moves
            .iter()
            .take(shown)
            .filter(|(cmd, ..)| {
                cmd.argv.iter().any(|a| reserved.contains(a)) || reserved.contains(&cmd.verb)
            })
            .count()
    };

    let move_json = |(rank, (cmd, why, origin, kind)): (
        usize,
        &(CommandTemplate, String, String, VerbKind),
    )| {
        let mut o = JsonObject::new();
        o.insert("rank", JsonValue::Str((rank + 1).to_string()));
        o.insert("command", JsonValue::Str(cmd.render_display()));
        o.insert("verb", JsonValue::Str(cmd.verb.clone()));
        o.insert(
            "argv",
            JsonValue::Array(cmd.argv.iter().map(|a| JsonValue::Str(a.clone())).collect()),
        );
        o.insert("kind", JsonValue::Str(kind.as_str().to_owned()));
        o.insert("why", JsonValue::Str(why.clone()));
        o.insert("origin", JsonValue::Str(origin.clone()));
        JsonValue::Object(o)
    };
    let data = |shown: usize| {
        let mut next = JsonObject::new();
        next.insert("count", json_count(count));
        next.insert("world", JsonValue::Str(parsed.world_id.clone()));
        next.insert(
            "moves",
            JsonValue::Array(
                moves
                    .iter()
                    .take(shown)
                    .enumerate()
                    .map(move_json)
                    .collect(),
            ),
        );
        if shown < moves.len() {
            next.insert("moves_omitted", json_count(moves.len() - shown));
        }
        next.insert("candidates_screened", json_count(screened));
        next.insert(
            "rejected",
            JsonValue::Array(
                rejected
                    .iter()
                    .map(|(cmd, reason)| {
                        let mut o = JsonObject::new();
                        o.insert("command", JsonValue::Str(cmd.render_display()));
                        o.insert("reason", JsonValue::Str(reason.clone()));
                        JsonValue::Object(o)
                    })
                    .collect(),
            ),
        );
        next.insert("reserved_acts_proposed", json_count(reserved_named(shown)));
        next.insert("triage_sources_unavailable", json_count(o.unavailable));
        vec![("next", JsonValue::Object(next))]
    };
    let mut actions: Vec<_> = moves
        .iter()
        .map(|(cmd, why, ..)| NextAction {
            command: cmd.clone(),
            why: why.clone(),
            requires: if cmd.argv.iter().any(|a| a.starts_with('<')) {
                "a world id from `fdcare world list` (FDCARE_WORLD_CATALOG)".to_owned()
            } else {
                "none".to_owned()
            },
        })
        .collect();
    // Measure both copies of each command (move and runnable action) in
    // the sealed envelope. Keep the longest prefix that preserves warnings.
    let warnings = o.warnings();
    let mut shown = moves.len();
    if parsed.json_mode {
        let (mut low, mut high) = (0, shown);
        while low < high {
            match build_read_envelope(
                &row.name,
                &parsed.world_id,
                as_of,
                regs.verbs.digest(),
                o.degraded(),
                data(shown),
                o.warnings(),
                actions.iter().take(shown).cloned().collect(),
            ) {
                Ok(env) if env.warnings().len() == warnings.len() => low = shown,
                Ok(_) => high = shown - 1,
                Err(e) if e.field() == "$" && e.detail().starts_with("envelope still exceeds") => {
                    high = shown - 1;
                }
                Err(e) => {
                    return refuse_envelope_error(
                        regs,
                        &row.name,
                        &parsed.world_id,
                        as_of,
                        &e,
                        true,
                    );
                }
            }
            shown = (low + high).div_ceil(2);
        }
        actions.truncate(shown);
    }
    let mut text = format!("next world={} count={count}\n", parsed.world_id);
    for (rank, (cmd, why, origin, _)) in moves.iter().take(shown).enumerate() {
        use std::fmt::Write as _;
        let _ = writeln!(
            text,
            "{}. {}  ({origin}) {why}",
            rank + 1,
            cmd.render_display()
        );
    }
    let reserved_named = reserved_named(shown);
    let trace = format!(
        "{}\n{{\"event\":\"next_screen\",\"candidates\":{screened},\"rejected\":{},\"proposed\":{},\"reserved_acts_proposed\":{reserved_named}}}",
        o.trace(&row.name, &parsed.world_id, regs.verbs.digest()),
        rejected.len(),
        shown
    );
    finish(
        row,
        parsed,
        regs,
        as_of,
        o.degraded(),
        data(shown),
        warnings,
        actions,
        text,
        trace,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(source: &'static str, id: &str, left: Option<i64>) -> TriageItem {
        TriageItem {
            source,
            id: id.to_owned(),
            clock: "fixture clock",
            time_left_us: left.map(|s| i128::from(s) * 1_000_000),
            command: fdcare_cmd("forecast score", vec![id.to_owned()]),
            why: "fixture".to_owned(),
        }
    }

    fn views(live: &[(&str, Vec<TriageItem>)]) -> Vec<SourceView> {
        let verbs = VerbRegistry::embedded_m0();
        SOURCES
            .iter()
            .map(|spec| {
                let gathered = live
                    .iter()
                    .find(|(id, _)| *id == spec.id)
                    .map(|(_, items)| SourceState::Live(items.clone()));
                source_view(*spec, verbs, gathered)
            })
            .collect()
    }

    #[test]
    fn time_left_is_ranked_before_rounding_and_then_tied_by_id() {
        let mut items = Vec::new();
        for (id, us) in [("a", -1), ("z", -999_999), ("b", -1), ("d", 0)] {
            let mut due = item("due_forecasts", id, None);
            due.time_left_us = Some(us);
            items.push(due);
        }
        let (tiers, _) = rank(views(&[("due_forecasts", items)]), None, false);
        let observed = tiers[4]
            .items
            .iter()
            .map(|i| (i.id.as_str(), i.time_left_s()))
            .collect::<Vec<_>>();
        assert_eq!(
            observed,
            [
                ("z", Some(-1)),
                ("a", Some(-1)),
                ("b", Some(-1)),
                ("d", Some(0))
            ]
        );
    }

    #[test]
    fn five_tiers_rank_by_clock_and_never_hide_a_lower_tier() {
        let planted = views(&[
            (
                "due_forecasts",
                vec![
                    item("due_forecasts", "F-b", Some(-10)),
                    item("due_forecasts", "F-a", Some(-500)),
                ],
            ),
            (
                "clocks_due_24h",
                vec![
                    item("clocks_due_24h", "C-late", Some(7_200)),
                    item("clocks_due_24h", "C-none", None),
                ],
            ),
            (
                "clock_breaches",
                vec![item("clock_breaches", "C-breach", Some(-60))],
            ),
            (
                "packets_not_ready",
                vec![item("packets_not_ready", "H-1", None)],
            ),
        ]);
        let (tiers, omitted) = rank(planted.clone(), None, false);
        assert!(omitted.is_empty());
        assert_eq!(
            tiers.iter().map(|t| t.tier).collect::<Vec<_>>(),
            [1, 2, 3, 4, 5]
        );
        fn ids(t: &Tier) -> Vec<&str> {
            t.items.iter().map(|i| i.id.as_str()).collect()
        }
        assert_eq!(ids(&tiers[0]), ["C-breach", "C-late", "C-none"]);
        assert!(tiers[1].items.is_empty() && !tiers[1].sources.is_empty());
        assert_eq!(ids(&tiers[3]), ["H-1"]);
        assert_eq!(ids(&tiers[4]), ["F-a", "F-b"]);
        // Sources without data are present with a registry-derived reason and no items.
        let unknown = tiers[0]
            .sources
            .iter()
            .find(|s| s.spec.id == "identity_discrepancies")
            .unwrap();
        match &unknown.state {
            SourceState::Unavailable(reason) => {
                assert!(
                    reason.contains("`discrepancy show` is proposed"),
                    "{reason}"
                );
            }
            SourceState::Live(_) => panic!("nothing was gathered for this source"),
        }

        // --focus keeps the tier order and drops other subsystems; --actionable drops human gates.
        let (custody, omitted) = rank(planted.clone(), Some(Subsystem::Custody), false);
        assert_eq!(custody.len(), 5);
        assert_eq!(ids(&custody[0]), ["C-breach", "C-late", "C-none"]);
        assert!(custody[4].items.is_empty());
        assert!(custody[1].sources.is_empty() && custody[3].sources.is_empty());
        assert!(
            omitted
                .iter()
                .any(|(s, why)| s.id == "due_forecasts" && why.contains("--focus custody"))
        );
        let (gym, _) = rank(planted.clone(), Some(Subsystem::Gym), false);
        assert_eq!(ids(&gym[4]), ["F-a", "F-b"]);
        assert!(gym[..4].iter().all(|t| t.items.is_empty()));
        let (act, omitted) = rank(planted, None, true);
        assert!(act[3].items.is_empty() && act[3].sources.is_empty());
        assert!(
            omitted
                .iter()
                .all(|(s, why)| s.human_gated && why.contains("--actionable"))
        );
        assert_eq!(ids(&act[0]), ["C-breach", "C-late", "C-none"]);
    }

    #[test]
    fn next_never_proposes_a_reserved_act_or_a_mutating_verb() {
        let verbs = VerbRegistry::embedded_m0();
        let reserved =
            extract_reserved_act_ids(fdcare_cli::verbs::PINNED_RESERVED_ACTS_TOML).unwrap();
        assert!(reserved.contains("CaseAccepted"));
        let planted = [
            fdcare_cmd("world list", vec!["CaseAccepted".to_owned()]),
            fdcare_cmd(
                "act attest consent-capture",
                vec!["CaseAccepted".to_owned()],
            ),
            fdcare_cmd(
                "act packet",
                vec!["C-1".to_owned(), "CaseAccepted".to_owned()],
            ),
            fdcare_cmd("forecast register", Vec::new()),
            fdcare_cmd("job list", Vec::new()),
        ];
        for cmd in &planted {
            assert!(
                screen(cmd, verbs, &reserved).is_err(),
                "{}",
                cmd.render_display()
            );
        }
        assert!(
            screen(&planted[0], verbs, &reserved)
                .unwrap_err()
                .contains("reserved act CaseAccepted")
        );
        assert_eq!(
            screen(&fdcare_cmd("world list", Vec::new()), verbs, &reserved),
            Ok(VerbKind::Read)
        );
        assert_eq!(
            screen(
                &fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
                verbs,
                &reserved
            ),
            Ok(VerbKind::Explain)
        );
    }

    #[test]
    fn every_source_names_a_registered_verb_and_a_valid_tier() {
        let verbs = VerbRegistry::embedded_m0();
        for spec in SOURCES {
            assert!((1..=5).contains(&spec.tier), "{}", spec.id);
            assert!(
                verbs.by_name(spec.verb).is_some(),
                "{} -> {}",
                spec.id,
                spec.verb
            );
        }
        for tier in 1..=5 {
            assert!(
                SOURCES.iter().any(|s| s.tier == tier),
                "tier {tier} has a source"
            );
        }
        assert!(parse_focus(Some("custdy")).unwrap_err().1 == "custody");
        assert_eq!(parse_focus(Some("all")), Ok(None));
    }
}
