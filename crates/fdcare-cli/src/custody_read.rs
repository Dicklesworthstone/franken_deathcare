//! BD-307 M0 reads over the bound world's case and custody registers (plan §15.7, §16.12), and the
//! `case board` of BD-058.
//!
//! `case show <case>`, `case board`, `ops snapshot` and `ops capacity show [--site S] [--class C]`
//! open the partition read-only and rebuild the five-register projection with
//! `FilesystemStore::register_projection`: the ledger verifies every record it replays, and a
//! projection never grants authority (243). These reads display register state and nothing else.
//! None of them records an act, moves custody, holds a bay or reserves capacity, and none offers a
//! reserved act as a next action.
//!
//! - `case show`: the episode, each of its remains units with custody state, bay and environment,
//!   the holds its open discrepancies, objections and unknown custody raise, any open Give window
//!   and the holding clock of an ambient unit.
//! - `case board`: every open case in one list, see [`board`].
//! - `ops snapshot`: the M0 planning basis (plan §16.4 `PlanningSnapshot`): its version (the
//!   `CELL-OPJ` high-water sequence), the register state digests, the running holding clocks and
//!   the cooler capacity of each site. No reservation register (`FMT-RESERVATION-1`) and no
//!   arrival forecast exist before M1, and the snapshot says so instead of inventing them.
//! - `ops capacity show`: rated bays (`RegisterCoolerCapacity`), refrigerated occupancy, free bays,
//!   and whether `G-HOLD` refuses the next refrigerated admission with 123. The M0 custody
//!   register records one capacity class, `cooler-bay`. `--site` is optional so that 152's fix
//!   (`ops capacity show --class C`) runs as written.
//!
//! Unknown cases, sites and classes refuse 346 naming the nearest. Each decision point appends a
//! `custody_read_decision` trace line with counts and digests only. Case and unit ids are
//! protected pseudonymous identifiers (`INV-ID-4`), so a trace names a case by a digest that
//! includes its tenant-keyed decedent key, never by its label.

mod board;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fdcare_claim::envelope::{
    DEFAULT_PAGE_LIMIT, DeadlineItem, DeadlineState, HoldItem, HoldKind, ListPage, MAX_PAGE_LIMIT,
    ProtectedPager,
    format_dc_instant_rfc3339 as instant,
};
use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::ids::{RemainsUnitId, SiteId, WorldRef};
use fdcare_core::refusal::CommandTemplate;
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{Anchor, CellId, VecTraceSink};
use fdcare_ledger::replay::ProjectionView;
use fdcare_world::registers::{
    CaseChannel, CaseEpisodeStatus, CustodyLocation, CustodyState,
    DEFAULT_HOLDING_CLOCK_LIMIT_HOURS, DiscrepancyKind, ProjectedCaseEpisode,
    ProjectedRemainsUnit, ProviderCaseId, RegisterCellKind, RemainsForm, WorldRegisterProjection,
};

use super::store_read::{ReadError, RetainedCursor, precise_clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, NextAction, ParsedArgs, RaiseContext, RefusalBasis, RefusalCode, VerbRow,
    build_refusal_cli_result, escape_json, format_trace,
};

/// The one capacity class the M0 custody register records (`RegisterCoolerCapacity`).
const COOLER_BAY: &str = "cooler-bay";
/// Capacity classes a `--class` filter may name at M0.
const CLASSES: [&str; 1] = [COOLER_BAY];
/// Keep mandatory data below the envelope budget, leaving room for both continuations.
/// Unit rows include a holder and two clocks. A full snapshot site also carries a command.
const CASE_LIMIT: u32 = 16;
const UNIT_ROWS: usize = CASE_LIMIT as usize;
const SNAPSHOT_ROWS: usize = 32;
const CAPACITY_ROWS: usize = 64;
const MICROS_PER_HOUR: i64 = 3_600_000_000;
/// Rule a running holding clock's deadline cites. The register stores when the clock started, not
/// its limit: each custody event carries the limit it is checked against, so the due instant shown
/// uses the §15.2 default and is `Estimated`, never `Known`.
const HOLDING_CLOCK_RULE: &str =
    "§15.2 default unrefrigerated holding limit (fdcare-world DEFAULT_HOLDING_CLOCK_LIMIT_HOURS); the limit that applies is the one the next custody event carries";

/// A refusal on its way to the catalogue, with an optional concrete fix and nearest match.
struct Refuse {
    code: u16,
    detail: String,
    fix: Option<Box<CommandTemplate>>,
    nearest: Option<String>,
}

impl Refuse {
    fn new(code: u16, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            fix: None,
            nearest: None,
        }
    }

    fn fix(mut self, cmd: CommandTemplate) -> Self {
        self.fix = Some(Box::new(cmd));
        self
    }

    fn nearest(mut self, label: &str) -> Self {
        self.nearest = Some(label.to_owned());
        self
    }
}

impl From<ReadError> for Refuse {
    fn from(ReadError(code, detail): ReadError) -> Self {
        Self::new(code, detail)
    }
}

/// A finished read: the envelope, the plain-text rendering and the decision trace line.
struct Done {
    json: String,
    text: String,
    decision: String,
}

/// The verified projection of the bound world's registers, with what every envelope names.
struct Registers {
    world: WorldRef,
    tenant: String,
    observed_at: DcInstant,
    as_of: String,
    view: ProjectionView<WorldRegisterProjection>,
}

impl Registers {
    fn state(&self) -> &WorldRegisterProjection {
        &self.view.state
    }
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let mut sink = VecTraceSink::new();
    let outcome = match row.id.as_str() {
        "verb-case-show" => case_show(row, rest, parsed, env, &mut sink),
        "verb-case-board" => board::case_board(row, rest, parsed, env, &mut sink),
        "verb-ops-snapshot" => ops_snapshot(row, rest, parsed, env, &mut sink),
        "verb-ops-capacity-show" => capacity_show(row, rest, parsed, env, &mut sink),
        other => Err(Refuse::new(346, format!("no custody read answers {other}"))),
    };
    let mut trace_tail = String::new();
    for event in &sink.events {
        trace_tail.push('\n');
        trace_tail.push_str(&event.to_jsonl());
    }
    match outcome {
        Ok(done) => CliResult {
            exit_code: 0,
            stdout: if parsed.json_mode { done.json } else { done.text },
            stderr: String::new(),
            trace_event: format!(
                "{}{trace_tail}\n{}",
                format_trace(
                    &row.name,
                    0,
                    None,
                    None,
                    &parsed.world_id,
                    regs.catalog.refusals_digest(),
                ),
                done.decision
            ),
        },
        Err(refuse) => {
            let code = RefusalCode::new(refuse.code).expect("custody read refusal codes are valid");
            let refusal = regs
                .catalog
                .raise(
                    code,
                    RaiseContext::new(
                        refuse.detail,
                        Locator::resource("register", &row.name),
                        RefusalBasis::EpistemicRule {
                            rule: "plan-15.7-16.12".to_owned(),
                        },
                    ),
                )
                .expect("custody read refusal codes are active");
            let nearest_present = refuse.nearest.is_some();
            let mut result = build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                refuse.fix.map(|fix| *fix),
                parsed.json_mode,
                refuse.nearest.map(|n| ("nearest", JsonValue::Str(n))),
            );
            let decision = decision(
                &row.name,
                "refused",
                &[
                    ("code", format!("FDCARE-REF-{:03}", refuse.code)),
                    ("nearest_named", nearest_present.to_string()),
                ],
            );
            result.trace_event = format!("{}{trace_tail}\n{decision}", result.trace_event);
            result
        }
    }
}

// ----------------------------------------------------------------------------
// Shared helpers
// ----------------------------------------------------------------------------

fn load(
    parsed: &ParsedArgs,
    env: &CliEnv,
    verb: &str,
    sink: &mut VecTraceSink,
) -> Result<Registers, Refuse> {
    let world = parsed
        .bound_world
        .as_ref()
        .map(|bound| bound.world().clone())
        .ok_or_else(|| Refuse::new(345, format!("{verb} requires a bound world")))?;
    let (observed_at, as_of) = precise_clock(env)?;
    let (mut store, _) = read_store(env, &world)?;
    let view = store
        .register_projection(sink)
        .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    let tenant = store.identity().tenant().as_str().to_owned();
    Ok(Registers {
        world,
        tenant,
        observed_at,
        as_of,
        view,
    })
}

fn envelope(row: &VerbRow, reg: &Registers) -> EnvelopeBuilder {
    EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: reg.world.kind(),
            instance: reg.world.instance().as_str().to_owned(),
            tenant: Some(reg.tenant.clone()),
        })
        .anchor(EnvelopeAnchor {
            heads: heads(&reg.view.high_water_mark),
            as_of: Some(reg.as_of.clone()),
            freshness: AnchorFreshness::Current,
        })
}

/// An alert and a subsequent row continuation must identify the same read.
struct PageCut<'a> {
    world: &'a str,
    bundle: &'a Digest32,
    tenant: &'a str,
    view: &'a ProjectionView<WorldRegisterProjection>,
}

impl<'a> PageCut<'a> {
    fn from_read(parsed: &'a ParsedArgs, reg: &'a Registers) -> Result<Self, Refuse> {
        let bound = parsed
            .bound_world
            .as_ref()
            .ok_or_else(|| Refuse::new(345, "world required"))?;
        Ok(Self {
            world: &parsed.world_id,
            bundle: bound.descriptor().data_hash(),
            tenant: &reg.tenant,
            view: &reg.view,
        })
    }

    fn query(&self, verb: &str, selection: &[String], limit: u32, breached: usize) -> Digest32 {
        let query = format!(
            "fdcare.custody.list/1\0{}\0{}\0{}\0{}\0{}\0{}\0{}\0{limit}\0{breached}",
            verb,
            self.world,
            self.bundle,
            self.tenant,
            self.view.anchor_ref,
            self.view.output_digest,
            selection.join("\0"),
        );
        Digest32::blake3(query.as_bytes())
    }

    fn case_command(
        &self,
        case: ProviderCaseId,
        start: usize,
        breached: usize,
        at: DcInstant,
    ) -> CommandTemplate {
        let mut argv = vec![case_label(case)];
        let query = self.query("case show", &argv, CASE_LIMIT, breached);
        argv.extend([
            "--world".to_owned(),
            self.world.to_owned(),
            "--json".to_owned(),
            "--limit".to_owned(),
            CASE_LIMIT.to_string(),
            "--cursor".to_owned(),
            RetainedCursor::encode("cu1", query, at, start),
        ]);
        fdcare_cmd("case show", argv)
    }
}

/// The deadlines a page of rows stands or falls with. Under unchanged heads the set of deadlines is
/// fixed, so their count grows exactly when time crosses one of them.
fn breached(deadlines: &[DeadlineItem]) -> usize {
    deadlines
        .iter()
        .filter(|d| d.state == DeadlineState::Breached)
        .count()
}

#[derive(Default)]
struct CaseCounts {
    units: usize,
    breached: usize,
}

impl CaseCounts {
    fn observe(&mut self, unit: &ProjectedRemainsUnit, at: DcInstant) -> usize {
        let start = self.units / UNIT_ROWS * UNIT_ROWS;
        self.units += 1;
        if let CustodyState::InTransfer { countersign_by, .. } = &unit.custody
            && transfer_state(at, *countersign_by) == DeadlineState::Breached
        {
            self.breached += 1;
        }
        start
    }
}

/// Index the same ordered projection as case show once. A discrepancy can
/// then locate its unit without rescanning the case for each alert.
pub(super) struct CasePages<'a> {
    cut: PageCut<'a>,
    at: DcInstant,
    cases: BTreeMap<ProviderCaseId, CaseCounts>,
    pub(super) units: BTreeMap<RemainsUnitId, (&'a ProjectedRemainsUnit, usize)>,
}

impl<'a> CasePages<'a> {
    pub(super) fn new(
        world: &'a str,
        bundle: &'a Digest32,
        tenant: &'a str,
        view: &'a ProjectionView<WorldRegisterProjection>,
        at: DcInstant,
    ) -> Self {
        let mut cases = BTreeMap::<ProviderCaseId, CaseCounts>::new();
        let mut units = BTreeMap::new();
        for unit in view.state.units.values() {
            let case = cases.entry(unit.provider_case).or_default();
            units.insert(unit.unit, (unit, case.observe(unit, at)));
        }
        Self {
            cut: PageCut {
                world,
                bundle,
                tenant,
                view,
            },
            at,
            cases,
            units,
        }
    }

    pub(super) fn command(&self, case: ProviderCaseId, start: usize) -> CommandTemplate {
        let breached = self.cases.get(&case).map_or(0, |c| c.breached);
        self.cut.case_command(case, start, breached, self.at)
    }
}

/// Ordinary rows and protected items are independent. Each ordinary page still
/// presents all applicable holds and deadlines via its own protected continuation.
struct ReadPage {
    start: usize,
    end: usize,
    list: Option<ListPage>,
    selection: Vec<String>,
}

impl ReadPage {
    fn open(
        row: &VerbRow,
        parsed: &ParsedArgs,
        reg: &Registers,
        selection: Vec<String>,
        total: usize,
        max_rows: usize,
        passed: usize,
    ) -> Result<Self, Refuse> {
        let invalid = |detail: &str| {
            let mut argv = selection.clone();
            argv.extend([
                "--world".to_owned(),
                parsed.world_id.clone(),
                "--json".to_owned(),
            ]);
            Refuse::new(346, detail).fix(fdcare_cmd(&row.name, argv))
        };
        for flag in ["--cursor", "--limit"] {
            if parsed
                .passed_flags
                .iter()
                .filter(|f| f.as_str() == flag)
                .count()
                > 1
            {
                return Err(invalid("supply each custody page option only once"));
            }
        }
        let limit = match parsed.limit.as_deref() {
            None => DEFAULT_PAGE_LIMIT,
            Some(raw) => raw
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=MAX_PAGE_LIMIT).contains(n) && n.to_string() == raw)
                .ok_or_else(|| invalid("--limit must be a decimal integer in 1..=1000"))?,
        };
        let query = PageCut::from_read(parsed, reg)?.query(&row.name, &selection, limit, passed);
        let (start, at) = if let Some(raw) = &parsed.cursor {
            let stale = || invalid("invalid or stale custody cursor, restart the read");
            let cursor = RetainedCursor::parse("cu1", raw).map_err(|_| stale())?;
            // An alert can pin the first page too, even for an objection
            // against a case that has no units yet.
            let first_case_page = row.id == "verb-case-show" && cursor.offset == 0;
            if cursor.at > reg.observed_at
                || (!first_case_page && !(1..total).contains(&cursor.offset))
                || !cursor.matches(query)
            {
                return Err(stale());
            }
            (cursor.offset, cursor.at)
        } else {
            (0, reg.observed_at)
        };
        let end = start
            .saturating_add(max_rows.min(limit as usize))
            .min(total);
        let list = if end < total || start != 0 || parsed.limit.is_some() {
            let next = (end < total).then(|| RetainedCursor::encode("cu1", query, at, end));
            Some(
                ListPage::new(limit, parsed.cursor.clone(), next, end < total)
                    .map_err(|e| Refuse::new(e.code(), e.to_string()))?,
            )
        } else {
            None
        };
        Ok(Self {
            start,
            end,
            list,
            selection,
        })
    }

    fn finish(
        self,
        mut builder: EnvelopeBuilder,
        row: &VerbRow,
        parsed: &ParsedArgs,
        text: &mut String,
    ) -> Result<String, Refuse> {
        let mut argv = self.selection;
        let cursor = parsed
            .read_options
            .get("--protected-after")
            .map(String::as_str);
        let bound = parsed
            .bound_world
            .as_ref()
            .ok_or_else(|| Refuse::new(345, "world required"))?;
        argv.extend([
            "--world".to_owned(),
            parsed.world_id.clone(),
            "--json".to_owned(),
        ]);
        let restart_argv = argv.clone();
        if let Some(list) = self.list {
            argv.extend(["--limit".to_owned(), list.limit.to_string()]);
            if let Some(next) = &list.next_cursor {
                let mut command = fdcare_cmd(&row.name, argv.clone());
                command.argv.extend(["--cursor".to_owned(), next.clone()]);
                let _ = writeln!(text, "more rows: {}", command.render_display());
                builder = builder.add_next_action(NextAction {
                    command,
                    why: "continue the register rows in the same selection".to_owned(),
                    requires: "unchanged world, tenant, register heads and deadline state"
                        .to_owned(),
                });
            }
            if let Some(current) = &list.cursor {
                argv.extend(["--cursor".to_owned(), current.clone()]);
            }
            builder = builder.list_page(list);
        }
        let restart = || {
            Refuse::new(
                346,
                "invalid or stale protected continuation, restart the JSON read",
            )
            .fix(fdcare_cmd(&row.name, restart_argv.clone()))
        };
        if cursor.is_some_and(|token| !parsed.json_mode || token.len() > 128 || !token.is_ascii()) {
            return Err(restart());
        }
        let pager = ProtectedPager::for_snapshot(
            builder
                .continuation_base_argv(argv)
                .seal(DeterminismClass::Exact),
            *bound.descriptor().data_hash(),
        );
        let envelope = pager.fetch_page(cursor).map_err(|err| {
            if err.code() == 346 {
                restart()
            } else {
                Refuse::new(err.code(), err.to_string())
            }
        })?;
        Ok(format!("{}\n", envelope.to_canonical_json()))
    }
}

fn heads(anchor: &Anchor) -> Vec<AnchorHead> {
    anchor
        .0
        .iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(),
            seq: *seq,
            digest: digest.to_hex(),
        })
        .collect()
}

fn no_arguments(rest: &[String], verb: &str, usage: &str) -> Result<(), Refuse> {
    if rest.is_empty() {
        Ok(())
    } else {
        Err(Refuse::new(
            346,
            format!("{verb} takes no positional arguments; usage: `{usage}`"),
        )
        .fix(fdcare_cmd(verb, Vec::new())))
    }
}

/// Counts travel as decimal strings: envelope data carries no bare numbers (`INV-ENV-2`).
fn int(v: impl Into<u64>) -> JsonValue {
    JsonValue::Str(v.into().to_string())
}

fn count(n: usize) -> JsonValue {
    JsonValue::Str(n.to_string())
}

fn s(v: impl Into<String>) -> JsonValue {
    JsonValue::Str(v.into())
}

fn object(fields: Vec<(&str, JsonValue)>) -> JsonValue {
    let mut obj = JsonObject::new();
    for (k, v) in fields {
        obj.insert(k, v);
    }
    JsonValue::Object(obj)
}

fn decision(verb: &str, outcome: &str, fields: &[(&str, String)]) -> String {
    let mut line = format!(
        "{{\"event\":\"custody_read_decision\",\"verb\":\"{}\",\"decision\":\"{}\"",
        escape_json(verb),
        escape_json(outcome)
    );
    for (key, value) in fields {
        let _ = write!(line, ",\"{}\":\"{}\"", escape_json(key), escape_json(value));
    }
    line.push('}');
    line
}

/// The candidate closest to `query` by Damerau-Levenshtein distance (ties: first in order).
fn nearest<'a>(query: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    candidates
        .into_iter()
        .map(|c| (damerau_levenshtein(query, c), c))
        .min_by_key(|&(distance, _)| distance)
        .map(|(_, c)| c)
}

fn site_label(site: SiteId) -> String {
    format!("S-{}", site.as_u64())
}

fn case_label(case: ProviderCaseId) -> String {
    format!("C-{}-{}", case.provider.as_u64(), case.case_id.as_u64())
}

/// A case reference for traces: its id, site and tenant-keyed decedent key, digested together.
fn case_ref_digest(case: &ProjectedCaseEpisode) -> Digest32 {
    let mut preimage = b"fdcare.custody_read.case_ref/1\0".to_vec();
    case.provider_case.encode_canonical(&mut preimage);
    case.site.encode_canonical(&mut preimage);
    case.decedent.encode_canonical(&mut preimage);
    Digest32::blake3(&preimage)
}

fn status_name(status: CaseEpisodeStatus) -> &'static str {
    match status {
        CaseEpisodeStatus::Open => "Open",
        CaseEpisodeStatus::DispositionScheduled => "DispositionScheduled",
        CaseEpisodeStatus::Closed => "Closed",
        CaseEpisodeStatus::Disputed => "Disputed",
    }
}

fn channel_name(channel: CaseChannel) -> &'static str {
    match channel {
        CaseChannel::AtNeed => "AtNeed",
        CaseChannel::MaturedPreneed { .. } => "MaturedPreneed",
        CaseChannel::DirectBrand => "DirectBrand",
    }
}

fn form_name(form: RemainsForm) -> &'static str {
    match form {
        RemainsForm::Body => "Body",
        RemainsForm::Part => "Part",
        RemainsForm::Cremated => "Cremated",
        RemainsForm::Hydrolyzed => "Hydrolyzed",
        RemainsForm::Reduced => "Reduced",
        RemainsForm::ReturnedDonation => "ReturnedDonation",
        RemainsForm::RetainedSample => "RetainedSample",
    }
}

fn register_name(cell: RegisterCellKind) -> &'static str {
    match cell {
        RegisterCellKind::Custody => "custody",
        RegisterCellKind::Case => "case",
        RegisterCellKind::Space => "space",
        RegisterCellKind::Contract => "contract",
        RegisterCellKind::Trust => "trust",
    }
}

fn discrepancy_predicate(kind: DiscrepancyKind) -> &'static str {
    match kind {
        DiscrepancyKind::IdentityMismatch => "identity_mismatch",
        DiscrepancyKind::UnrecordedTransfer => "unrecorded_transfer",
        DiscrepancyKind::UnilateralLeg => "unilateral_leg",
        DiscrepancyKind::ClockBreach => "clock_breach",
        DiscrepancyKind::StorageExcursion => "storage_excursion",
        DiscrepancyKind::RecipientMismatch => "recipient_mismatch",
        DiscrepancyKind::RestoreGap => "restore_gap",
    }
}

/// A unit's custody state: its name, the accountable holder role, its current location and the
/// instant its ambient holding clock started (if running). `CustodyUnknown` retains a running
/// clock but has no attested current holder or location: it is never shown at its last place
/// (`INV-CUST-14`).
fn custody_parts(
    state: &CustodyState,
) -> (&'static str, Option<&str>, Option<CustodyLocation>, Option<DcInstant>) {
    match state {
        CustodyState::NotInCustody => ("NotInCustody", None, None, None),
        CustodyState::InCustody {
            holder,
            location,
            ambient_since,
        } => ("InCustody", Some(holder.as_str()), Some(*location), *ambient_since),
        CustodyState::InTransfer {
            from_holder,
            location,
            ambient_since,
            ..
        } => ("InTransfer", Some(from_holder.as_str()), Some(*location), *ambient_since),
        CustodyState::Interred { .. } => ("Interred", None, None, None),
        CustodyState::Released { to_role, .. } => ("Released", Some(to_role.as_str()), None, None),
        CustodyState::TransferredOut { .. } => ("TransferredOut", None, None, None),
        CustodyState::Consumed { .. } => ("Consumed", None, None, None),
        CustodyState::Dispersed => ("Dispersed", None, None, None),
        CustodyState::CustodyUnknown { last_ambient_since, .. } => {
            ("CustodyUnknown", None, None, *last_ambient_since)
        }
    }
}

/// The holding clock of an ambient unit: it started at `since`, and the §15.2 default limit falls
/// due `DEFAULT_HOLDING_CLOCK_LIMIT_HOURS` later (see `HOLDING_CLOCK_RULE`).
fn holding_clock_due(since: DcInstant) -> DcInstant {
    DcInstant::from_micros(
        since
            .as_micros()
            .saturating_add(i64::from(DEFAULT_HOLDING_CLOCK_LIMIT_HOURS) * MICROS_PER_HOUR),
    )
}

fn transfer_state(observed_at: DcInstant, countersign_by: DcInstant) -> DeadlineState {
    if observed_at > countersign_by {
        DeadlineState::Breached
    } else {
        DeadlineState::Known
    }
}

/// A pending Give is still accountable to the giver. Passing its deadline
/// changes the read's assessment, never the recorded custody state.
fn countersignature(
    unit: &ProjectedRemainsUnit,
    observed_at: DcInstant,
) -> Option<(DcInstant, DeadlineItem)> {
    let CustodyState::InTransfer {
        given_at,
        countersign_by,
        ..
    } = &unit.custody
    else {
        return None;
    };
    let deadline = DeadlineItem {
        subject: format!("U-{}", unit.unit.as_u64()),
        kind: "CustodyCountersignature".to_owned(),
        due: *countersign_by,
        rule: "INV-CUST-2 recorded Give leg, inclusive countersignature deadline".to_owned(),
        state: transfer_state(observed_at, *countersign_by),
    };
    Some((*given_at, deadline))
}

fn unit_json(
    unit: &ProjectedRemainsUnit,
    transfer: Option<&(DcInstant, DeadlineItem)>,
) -> JsonValue {
    let (state, holder, location, ambient_since) = custody_parts(&unit.custody);
    let clock = ambient_since.map_or(JsonValue::Null, |since| {
        object(vec![
            ("since", s(instant(since))),
            ("default_limit_hours", int(DEFAULT_HOLDING_CLOCK_LIMIT_HOURS)),
            ("due_at_default_limit", s(instant(holding_clock_due(since)))),
            ("due_state", s(DeadlineState::Estimated.as_str())),
            ("rule", s(HOLDING_CLOCK_RULE)),
        ])
    });
    let mut fields = vec![
        ("unit", s(format!("U-{}", unit.unit.as_u64()))),
        ("form", s(form_name(unit.form))),
        ("state", s(state)),
        ("holder", holder.map_or(JsonValue::Null, s)),
        (
            "site",
            location.map_or(JsonValue::Null, |l| s(site_label(l.site))),
        ),
        (
            "bay",
            location.map_or(JsonValue::Null, |l| s(format!("B-{}", l.bay.as_u64()))),
        ),
        (
            "environment",
            location.map_or(JsonValue::Null, |l| {
                s(if l.refrigerated { "Refrigerated" } else { "Ambient" })
            }),
        ),
        ("holding_clock", clock),
        ("destination_bound", JsonValue::Bool(unit.destination_digest.is_some())),
        ("container", unit.container_id.map_or(JsonValue::Null, int)),
        ("stage2_identity_act_recorded", JsonValue::Bool(unit.stage2_verified)),
        ("observations", int(unit.observation_count)),
        ("observation_mismatches", int(unit.observation_mismatches)),
        ("authorization_records", int(unit.authorization_count)),
    ];
    if let Some(breach) = unit.holding_breach {
        fields.push((
            "holding_breach",
            object(vec![
                ("since", s(instant(breach.started_at))),
                ("due", s(instant(breach.due_at))),
                ("observed_at", s(instant(breach.observed_at))),
                ("limit_hours", int(breach.limit_hours)),
                ("basis", s("provisional_sim_ambient")),
                ("refusal", s("FDCARE-REF-122")),
                ("blocking", JsonValue::Bool(true)),
            ]),
        ));
    }
    if let Some((given, deadline)) = transfer {
        fields.push((
            "pending_transfer",
            object(vec![
                ("given_at", s(instant(*given))),
                ("countersign_by", s(instant(deadline.due))),
                ("due_state", s(deadline.state.as_str())),
            ]),
        ));
    }
    object(fields)
}

/// A token interlock can precede a named discrepancy. Keep the remedies distinct.
pub(super) fn tag_recheck_id(unit: &ProjectedRemainsUnit) -> Option<String> {
    unit.requires_tag_recheck()
        .then(|| format!("TAG-U-{}", unit.unit.as_u64()))
}

/// Holds raised on units and their provider cases, including observed tag conflicts.
fn holds_for<'a>(
    proj: &WorldRegisterProjection,
    units: impl IntoIterator<Item = &'a ProjectedRemainsUnit>,
    cases: &BTreeSet<ProviderCaseId>,
) -> Vec<HoldItem> {
    // A custody investigation can supersede a generic discrepancy under the
    // same ID. Allocate the display strings once per surviving hold.
    let mut holds = BTreeMap::new();
    let units: Vec<&ProjectedRemainsUnit> = units.into_iter().collect();
    let ids: BTreeSet<_> = units.iter().map(|u| u.unit).collect();
    for d in proj.discrepancies.values() {
        if d.closed_by_act.is_none() && ids.contains(&d.unit) {
            let kind = if d.kind == DiscrepancyKind::IdentityMismatch {
                HoldKind::IdentityDiscrepancy
            } else {
                HoldKind::Interlock
            };
            holds.insert(
                format!("D-{}", d.id.as_u64()),
                (kind, discrepancy_predicate(d.kind), "DiscrepancyClosed"),
            );
        }
    }
    for u in &units {
        if let Some(id) = tag_recheck_id(u) {
            holds.insert(
                id,
                (HoldKind::Interlock, "identity_token_mismatch", "IdentityVerified(stage 2)"),
            );
        }
        if u.holding_breach.is_some() {
            holds.insert(
                format!("HOLDING-U-{}", u.unit.as_u64()),
                (HoldKind::Interlock, "clock_breach", "no Sim clearance available"),
            );
        }
        if let CustodyState::CustodyUnknown { investigation, .. } = &u.custody {
            holds.insert(
                format!("D-{}", investigation.as_u64()),
                (HoldKind::CustodyUnknown, "custody_unknown", "DiscrepancyClosed"),
            );
        }
    }
    for case in cases {
        for objection in proj.open_objections.get(case).into_iter().flatten() {
            holds.insert(
                format!("O-{}", objection.as_u64()),
                (HoldKind::Objection, "right_to_control_objection", "ObjectionResolved"),
            );
        }
    }
    holds
        .into_iter()
        .map(|(id, (kind, predicate, clears_on))| HoldItem {
            kind,
            id,
            predicate: predicate.to_owned(),
            clears_on: clears_on.to_owned(),
        })
        .collect()
}

/// Deadlines of the running holding clocks among `units`.
fn holding_clock_deadlines<'a>(
    units: impl IntoIterator<Item = &'a ProjectedRemainsUnit>,
) -> Vec<DeadlineItem> {
    units
        .into_iter()
        .filter_map(|u| {
            let (_, _, _, since) = custody_parts(&u.custody);
            since.map(|since| DeadlineItem {
                subject: case_label(u.provider_case),
                kind: "HoldingClock".to_owned(),
                due: holding_clock_due(since),
                rule: HOLDING_CLOCK_RULE.to_owned(),
                state: DeadlineState::Estimated,
            })
        })
        .collect()
}

/// Cooler capacity of one site from the custody register.
struct SiteCapacity {
    site: SiteId,
    rated: Option<u32>,
    refrigerated: u32,
    ambient: u32,
}

impl SiteCapacity {
    fn free(&self) -> Option<u32> {
        self.rated.map(|r| r.saturating_sub(self.refrigerated))
    }

    fn at_capacity(&self) -> bool {
        self.rated.is_some_and(|r| self.refrigerated >= r)
    }

    fn json(&self) -> JsonValue {
        let (g_hold, refusal) = match self.rated {
            None => ("unchecked-no-rated-capacity", JsonValue::Null),
            Some(_) if self.at_capacity() => ("refuses-next", s("FDCARE-REF-123")),
            Some(_) => ("open", JsonValue::Null),
        };
        object(vec![
            ("site", s(site_label(self.site))),
            ("class", s(COOLER_BAY)),
            ("rated_bays", self.rated.map_or(JsonValue::Null, int)),
            ("refrigerated_occupancy", int(self.refrigerated)),
            ("free_bays", self.free().map_or(JsonValue::Null, int)),
            ("at_capacity", JsonValue::Bool(self.at_capacity())),
            ("ambient_held", int(self.ambient)),
            ("g_hold", s(g_hold)),
            ("next_refrigerated_admission_refusal", refusal),
        ])
    }

    fn hold(&self) -> Option<HoldItem> {
        self.at_capacity().then(|| HoldItem {
            kind: HoldKind::Interlock,
            id: format!("G-HOLD:{}", site_label(self.site)),
            predicate: "cooler_at_capacity".to_owned(),
            clears_on: format!("a refrigerated bay at {} frees", site_label(self.site)),
        })
    }
}

/// Every site the registers name (a rated cooler, a case or a unit location), with its capacity.
fn site_capacities(proj: &WorldRegisterProjection) -> BTreeMap<SiteId, SiteCapacity> {
    let mut sites: BTreeSet<SiteId> = proj.cooler_capacity.keys().copied().collect();
    sites.extend(proj.cases.values().map(|c| c.site));
    let mut ambient: BTreeMap<SiteId, u32> = BTreeMap::new();
    let mut refrigerated: BTreeMap<SiteId, u32> = BTreeMap::new();
    for unit in proj.units.values() {
        // Match refrigerated_occupancy in a single pass. An unknown unit
        // still blocks its last refrigerated bay. This is an occupancy
        // constraint, never a claim about the unit's current location.
        let location = match &unit.custody {
            CustodyState::InCustody { location, .. }
            | CustodyState::InTransfer { location, .. } => location,
            CustodyState::CustodyUnknown { last_location, .. } if last_location.refrigerated => {
                last_location
            }
            _ => continue,
        };
        sites.insert(location.site);
        let counts = if location.refrigerated {
            &mut refrigerated
        } else {
            &mut ambient
        };
        let n = counts.entry(location.site).or_default();
        *n = n.saturating_add(1);
    }
    sites
        .into_iter()
        .map(|site| {
            (
                site,
                SiteCapacity {
                    site,
                    rated: proj.cooler_capacity.get(&site).copied(),
                    refrigerated: refrigerated.get(&site).copied().unwrap_or(0),
                    ambient: ambient.get(&site).copied().unwrap_or(0),
                },
            )
        })
        .collect()
}

fn no_rated_capacity_warning(builder: EnvelopeBuilder, sites: &[&SiteCapacity]) -> EnvelopeBuilder {
    // An ordinary page may list only cases. Keep the warning selection-wide
    // without copying an unbounded site list into the envelope.
    let mut unrated = sites.iter().filter(|c| c.rated.is_none());
    let Some(first) = unrated.next() else {
        return builder;
    };
    let message = match unrated.count() {
        0 => format!(
            "{} registers no rated cooler capacity, so G-HOLD cannot check its admissions",
            site_label(first.site)
        ),
        others => format!(
            "{} sites have no rated cooler capacity. G-HOLD cannot check their admissions. See sites with null rated_bays.",
            others + 1
        ),
    };
    builder.add_warning("NO_RATED_CAPACITY", message)
}

// ----------------------------------------------------------------------------
// case show <case>
// ----------------------------------------------------------------------------

fn resolve_case(raw: &str, proj: &WorldRegisterProjection, verb: &str) -> Result<ProviderCaseId, Refuse> {
    if let Some(found) = proj
        .cases
        .keys()
        .find(|c| case_label(**c).eq_ignore_ascii_case(raw.trim()))
    {
        return Ok(*found);
    }
    let labels: Vec<String> = proj.cases.keys().map(|c| case_label(*c)).collect();
    let query = raw.trim().to_ascii_uppercase();
    Err(match nearest(&query, labels.iter().map(String::as_str)) {
        Some(near) => Refuse::new(
            346,
            format!("no case with that id in this world; nearest case: {near}"),
        )
        .fix(fdcare_cmd(verb, vec![near.to_owned()]))
        .nearest(near),
        None => Refuse::new(346, "this world's case register holds no case")
            .fix(fdcare_cmd("ops snapshot", Vec::new())),
    })
}

fn case_show(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    let raw = match rest {
        [one] => one.as_str(),
        [] => {
            return Err(Refuse::new(346, "missing <case>; usage: `fdcare case show <case> [--json]`")
                .fix(fdcare_cmd("ops snapshot", Vec::new())));
        }
        _ => {
            return Err(Refuse::new(
                346,
                "unexpected extra arguments; usage: `fdcare case show <case> [--json]`",
            )
            .fix(fdcare_cmd("ops snapshot", Vec::new())));
        }
    };
    let reg = load(parsed, env, &row.name, sink)?;
    let proj = reg.state();
    let id = resolve_case(raw, proj, &row.name)?;
    let case = &proj.cases[&id];
    let units: Vec<&ProjectedRemainsUnit> =
        proj.units.values().filter(|u| u.provider_case == id).collect();
    let holds = holds_for(proj, units.iter().copied(), &BTreeSet::from([id]));
    let mut deadlines = holding_clock_deadlines(units.iter().copied());
    deadlines.extend(
        units
            .iter()
            .filter_map(|u| countersignature(u, reg.observed_at).map(|t| t.1)),
    );
    let label = case_label(id);
    let page = ReadPage::open(
        row,
        parsed,
        &reg,
        vec![label.clone()],
        units.len(),
        UNIT_ROWS,
        breached(&deadlines),
    )?;
    let mut rendered = Vec::with_capacity(page.end - page.start);
    let site = site_label(case.site);
    let mut text = format!(
        "{label}  {}  {}  site {site}  opened {}\n",
        status_name(case.status),
        channel_name(case.channel),
        instant(case.opened_at)
    );
    for u in &units[page.start..page.end] {
        let (state, holder, location, since) = custody_parts(&u.custody);
        let transfer = countersignature(u, reg.observed_at);
        rendered.push(unit_json(u, transfer.as_ref()));
        let _ = write!(text, "  U-{}  {}  {state}", u.unit.as_u64(), form_name(u.form));
        if let Some(holder) = holder {
            let _ = write!(text, "  holder {holder}");
        }
        if let Some(l) = location {
            let _ = write!(
                text,
                "  {} B-{} {}",
                site_label(l.site),
                l.bay.as_u64(),
                if l.refrigerated { "refrigerated" } else { "ambient" }
            );
        }
        if let Some((given, deadline)) = transfer {
            let _ = write!(
                text,
                "  given at {}  countersign by {} ({})",
                instant(given),
                instant(deadline.due),
                deadline.state.as_str(),
            );
        }
        if let Some(since) = since {
            let _ = write!(
                text,
                "  ambient since {} (estimated due {} at the 24h default)",
                instant(since),
                instant(holding_clock_due(since))
            );
        }
        if let Some(breach) = u.holding_breach {
            let _ = write!(text, "  Sim holding deadline {} missed, observed {} (122, blocked)",
                instant(breach.due_at), instant(breach.observed_at));
        }
        text.push('\n');
    }
    for h in &holds {
        let _ = writeln!(text, "  hold {} {} (clears on {})", h.id, h.predicate, h.clears_on);
    }
    let case_json = object(vec![
        ("case", s(label.clone())),
        ("site", s(site.clone())),
        ("status", s(status_name(case.status))),
        ("channel", s(channel_name(case.channel))),
        ("opened_at", s(instant(case.opened_at))),
        ("authorizing_role", s(case.authorizing_role.as_str())),
        ("linked_transfers", count(case.linked_transfers.len())),
        ("units", count(units.len())),
    ]);
    let custody_json = object(vec![("units", JsonValue::Array(rendered))]);
    let hold_count = holds.len();
    let json = page.finish(
        envelope(row, &reg)
            .data_extension("case", case_json)
            .data_extension("custody", custody_json)
            .holds(holds)
            .deadlines(deadlines)
            .add_next_action(NextAction {
                command: fdcare_cmd("ops capacity show", vec!["--site".to_owned(), site]),
                why: "read the cooler capacity of the case's site".to_owned(),
                requires: "none".to_owned(),
            }),
        row,
        parsed,
        &mut text,
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "shown",
            &[
                ("case_ref_digest", case_ref_digest(case).to_hex()),
                ("units", units.len().to_string()),
                ("holds", hold_count.to_string()),
                (
                    "case_state_digest",
                    proj.cell_state_digest(RegisterCellKind::Case).to_hex(),
                ),
                (
                    "custody_state_digest",
                    proj.cell_state_digest(RegisterCellKind::Custody).to_hex(),
                ),
                ("anchor_ref", reg.view.anchor_ref.to_string()),
            ],
        ),
    })
}

// ----------------------------------------------------------------------------
// ops snapshot
// ----------------------------------------------------------------------------

/// Digest over the running holding clocks (unit id, start instant, limit) in unit order.
fn clocks_digest(proj: &WorldRegisterProjection) -> (Digest32, usize) {
    let mut preimage = b"fdcare.ops_snapshot.clocks/1\0".to_vec();
    let mut running = 0usize;
    for unit in proj.units.values() {
        if let (_, _, _, Some(since)) = custody_parts(&unit.custody) {
            running += 1;
            unit.unit.encode_canonical(&mut preimage);
            preimage.extend_from_slice(&since.as_micros().to_le_bytes());
            preimage.extend_from_slice(&DEFAULT_HOLDING_CLOCK_LIMIT_HOURS.to_le_bytes());
        }
    }
    (Digest32::blake3(&preimage), running)
}

fn ops_snapshot(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    no_arguments(rest, &row.name, "fdcare ops snapshot [--json]")?;
    let reg = load(parsed, env, &row.name, sink)?;
    let proj = reg.state();
    let version = reg
        .view
        .high_water_mark
        .hwm(CellId::OperationJournal)
        .map(|(seq, _)| seq);
    let (clocks, running) = clocks_digest(proj);
    let missed = proj
        .units
        .values()
        .filter(|u| u.holding_breach.is_some())
        .count();
    let mut clock_fields = vec![
        ("digest", s(clocks.to_hex())),
        ("running", count(running)),
        (
            "default_limit_hours",
            int(DEFAULT_HOLDING_CLOCK_LIMIT_HOURS),
        ),
    ];
    if missed > 0 {
        clock_fields.push(("unresolved_holding_breaches", count(missed)));
        clock_fields.push((
            "custody_digest_v3",
            s(proj
                .cell_state_digest_v3(RegisterCellKind::Custody)
                .to_hex()),
        ));
    }
    let mut deadlines = holding_clock_deadlines(proj.units.values());
    let mut transfers = Vec::new();
    let capacities = site_capacities(proj);
    let sites: Vec<&SiteCapacity> = capacities.values().collect();
    let full = sites.iter().filter(|c| c.at_capacity()).count();
    let mut by_state: BTreeMap<&str, usize> = BTreeMap::new();
    for unit in proj.units.values() {
        *by_state.entry(custody_parts(&unit.custody).0).or_insert(0) += 1;
        if let Some((_, deadline)) = countersignature(unit, reg.observed_at) {
            transfers.push((unit, deadline));
        }
    }
    transfers.sort_by(|a, b| a.1.urgency_cmp(&b.1));
    let mut transfer_text = String::new();
    let earliest = transfers.first().map(|(unit, _)| *unit);
    for (unit, deadline) in transfers {
        let _ = writeln!(
            transfer_text,
            "{}  {}  countersign by {} ({})",
            case_label(unit.provider_case),
            deadline.subject,
            instant(deadline.due),
            deadline.state.as_str(),
        );
        deadlines.push(deadline);
    }
    let refrigerated: u32 = sites.iter().map(|c| c.refrigerated).sum();
    let ambient: u32 = sites.iter().map(|c| c.ambient).sum();
    let open_discrepancies = proj
        .discrepancies
        .values()
        .filter(|d| d.closed_by_act.is_none())
        .count();
    let open_objections: usize = proj.open_objections.values().map(BTreeSet::len).sum();
    let cases_open = proj
        .cases
        .values()
        .filter(|c| c.status != CaseEpisodeStatus::Closed)
        .count();
    let registers = object(
        RegisterCellKind::ALL_FIVE
            .iter()
            .map(|&k| (register_name(k), s(proj.cell_state_digest(k).to_hex())))
            .collect(),
    );
    // One cursor walks the ordered case IDs, then the ordered cooler sites.
    // The two arrays are slices of that same sequence; counts cover the entire cut.
    let case_count = proj.cases.len();
    let page = ReadPage::open(
        row,
        parsed,
        &reg,
        Vec::new(),
        case_count + sites.len(),
        SNAPSHOT_ROWS,
        breached(&deadlines),
    )?;
    let shown_cases: Vec<_> = proj
        .cases
        .values()
        .skip(page.start.min(case_count))
        .take(page.end - page.start)
        .collect();
    let shown_sites =
        &sites[page.start.saturating_sub(case_count)..page.end.saturating_sub(case_count)];
    let listed: Vec<JsonValue> = shown_cases
        .iter()
        .map(|c| {
            object(vec![
                ("case", s(case_label(c.provider_case))),
                ("site", s(site_label(c.site))),
                ("status", s(status_name(c.status))),
            ])
        })
        .collect();
    let units_by_state = object(by_state.iter().map(|(k, v)| (*k, count(*v))).collect());
    let mut fields = vec![
        ("version", version.map_or(JsonValue::Null, int)),
        ("version_cell", s(CellId::OperationJournal.canonical_id())),
        ("anchor_ref", s(reg.view.anchor_ref.to_string())),
        ("projection_digest", s(reg.view.output_digest.to_hex())),
        ("state_digest", s(proj.state_digest().to_hex())),
        ("registers", registers),
        ("clocks", object(clock_fields)),
        (
            "reservations",
            object(vec![
                ("provisioned", JsonValue::Bool(false)),
                ("format", s("FMT-RESERVATION-1")),
                ("milestone", s("M1")),
            ]),
        ),
        ("arrivals", JsonValue::Null),
        (
            "counts",
            object(vec![
                ("cases", count(proj.cases.len())),
                ("cases_open", count(cases_open)),
                ("units", count(proj.units.len())),
                ("units_by_state", units_by_state),
                ("refrigerated", int(refrigerated)),
                ("ambient", int(ambient)),
                ("open_discrepancies", count(open_discrepancies)),
                ("open_objections", count(open_objections)),
            ]),
        ),
        (
            "sites",
            JsonValue::Array(shown_sites.iter().map(|c| c.json()).collect()),
        ),
        ("cases", JsonValue::Array(listed)),
        ("cases_listed", count(shown_cases.len())),
    ];
    if page.list.is_some() {
        fields.push(("sites_total", count(sites.len())));
    }
    let mut builder = envelope(row, &reg)
        .data_extension("snapshot", object(fields))
        .holds(
            holds_for(proj, proj.units.values(), &proj.cases.keys().copied().collect())
                .into_iter()
                .chain(sites.iter().filter_map(|c| c.hold()))
                .collect(),
        )
        .deadlines(deadlines);
    builder = no_rated_capacity_warning(builder, &sites);
    if let Some(unit) = earliest {
        let case = unit.provider_case;
        // Even page zero needs the original world and cutoff. Count only
        // this case, including breached transfers after the target unit.
        let mut counts = CaseCounts::default();
        let mut start = 0;
        for row in proj.units.values().filter(|row| row.provider_case == case) {
            let offset = counts.observe(row, reg.observed_at);
            if row.unit == unit.unit {
                start = offset;
            }
        }
        let command = PageCut::from_read(parsed, &reg)?.case_command(
            case,
            start,
            counts.breached,
            reg.observed_at,
        );
        builder = builder.add_next_action(NextAction {
            command,
            why: "inspect the earliest pending handoff and its accountable holder".to_owned(),
            requires: "unchanged world, tenant, register heads and deadline state".to_owned(),
        });
    }
    if !shown_sites.iter().any(|c| c.at_capacity()) {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd("ops capacity show", Vec::new()),
            why: "read the cooler capacity of every site".to_owned(),
            requires: "none".to_owned(),
        });
    }
    for c in shown_sites.iter().filter(|c| c.at_capacity()) {
        builder = builder.add_next_action(NextAction {
            command: fdcare_cmd(
                "ops capacity show",
                vec!["--site".to_owned(), site_label(c.site)],
            ),
            why: "cooler at capacity: G-HOLD refuses the next refrigerated admission (123)"
                .to_owned(),
            requires: "none".to_owned(),
        });
    }
    let version_text = version.map_or_else(|| "none".to_owned(), |v| v.to_string());
    let mut text = format!(
        "snapshot version {version_text} ({})  anchor {}\nstate {}\ncases {}  units {}  running holding clocks {running}\n",
        CellId::OperationJournal.canonical_id(),
        reg.view.anchor_ref,
        proj.state_digest(),
        proj.cases.len(),
        proj.units.len(),
    );
    if missed > 0 {
        let _ = writeln!(
            text,
            "unresolved Sim holding breaches {missed} (122, blocked)"
        );
    }
    text.push_str(&transfer_text);
    for case in shown_cases {
        let _ = writeln!(
            text,
            "{}  {}  site {}",
            case_label(case.provider_case),
            status_name(case.status),
            site_label(case.site)
        );
    }
    for c in shown_sites {
        let _ = writeln!(
            text,
            "{}  {COOLER_BAY}  refrigerated {} of {}{}",
            site_label(c.site),
            c.refrigerated,
            c.rated.map_or_else(|| "unrated".to_owned(), |r| r.to_string()),
            if c.at_capacity() { "  FULL (next admission refuses 123)" } else { "" }
        );
    }
    text.push_str("reservation register: not provisioned before M1 (FMT-RESERVATION-1)\n");
    let json = page.finish(builder, row, parsed, &mut text)?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "shown",
            &[
                ("version", version_text),
                ("state_digest", proj.state_digest().to_hex()),
                ("clocks_digest", clocks.to_hex()),
                ("sites", sites.len().to_string()),
                ("full_sites", full.to_string()),
                ("anchor_ref", reg.view.anchor_ref.to_string()),
            ],
        ),
    })
}

// ----------------------------------------------------------------------------
// ops capacity show [--site S] [--class C]
// ----------------------------------------------------------------------------

fn resolve_class(raw: &str, verb: &str, site: Option<&str>) -> Result<&'static str, Refuse> {
    let query = raw.trim().to_ascii_lowercase();
    if let Some(found) = CLASSES.iter().find(|c| **c == query) {
        return Ok(*found);
    }
    let near = nearest(&query, CLASSES).unwrap_or(COOLER_BAY);
    let mut argv = Vec::new();
    if let Some(site) = site {
        argv.extend(["--site".to_owned(), site.to_owned()]);
    }
    argv.extend(["--class".to_owned(), near.to_owned()]);
    Err(Refuse::new(
        346,
        format!(
            "no capacity of that class is registered; the M0 custody register records `{COOLER_BAY}` only (retort, vehicle and crew classes arrive with FMT-RESERVATION-1 at M1); nearest class: {near}"
        ),
    )
    .fix(fdcare_cmd(verb, argv))
    .nearest(near))
}

fn resolve_site(
    raw: &str,
    capacities: &BTreeMap<SiteId, SiteCapacity>,
    verb: &str,
    class: Option<&str>,
) -> Result<SiteId, Refuse> {
    if let Some(found) = capacities
        .keys()
        .find(|site| site_label(**site).eq_ignore_ascii_case(raw.trim()))
    {
        return Ok(*found);
    }
    let labels: Vec<String> = capacities.keys().map(|site| site_label(*site)).collect();
    let query = raw.trim().to_ascii_uppercase();
    Err(match nearest(&query, labels.iter().map(String::as_str)) {
        Some(near) => {
            let mut argv = vec!["--site".to_owned(), near.to_owned()];
            if let Some(class) = class {
                argv.extend(["--class".to_owned(), class.to_owned()]);
            }
            Refuse::new(
                346,
                format!("no site with that id in this world's registers; nearest site: {near}"),
            )
            .fix(fdcare_cmd(verb, argv))
            .nearest(near)
        }
        None => Refuse::new(346, "this world's registers name no site")
            .fix(fdcare_cmd("ops snapshot", Vec::new())),
    })
}

fn capacity_show(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    no_arguments(
        rest,
        &row.name,
        "fdcare ops capacity show [--site S] [--class C] [--json]",
    )?;
    let raw_site = parsed.read_options.get("--site").map(String::as_str);
    let class = parsed
        .read_options
        .get("--class")
        .map(|raw| resolve_class(raw, &row.name, raw_site))
        .transpose()?;
    let reg = load(parsed, env, &row.name, sink)?;
    let proj = reg.state();
    let capacities = site_capacities(proj);
    let site = raw_site
        .map(|raw| resolve_site(raw, &capacities, &row.name, class))
        .transpose()?;
    let shown: Vec<&SiteCapacity> = capacities
        .values()
        .filter(|c| site.is_none_or(|s| s == c.site))
        .collect();
    let mut argv = Vec::new();
    if let Some(site) = site {
        argv.extend(["--site".to_owned(), site_label(site)]);
    }
    if let Some(class) = class {
        argv.extend(["--class".to_owned(), class.to_owned()]);
    }
    let page = ReadPage::open(row, parsed, &reg, argv, shown.len(), CAPACITY_ROWS, 0)?;
    let sites = &shown[page.start..page.end];
    let full = shown.iter().filter(|c| c.at_capacity()).count();
    let mut text = String::new();
    for c in sites {
        let _ = writeln!(
            text,
            "{}  {COOLER_BAY}  rated {}  refrigerated {}  free {}  ambient {}{}",
            site_label(c.site),
            c.rated.map_or_else(|| "none".to_owned(), |r| r.to_string()),
            c.refrigerated,
            c.free().map_or_else(|| "-".to_owned(), |f| f.to_string()),
            c.ambient,
            if c.at_capacity() {
                "  FULL: the next refrigerated admission refuses 123 (trade or surge option, §16.7)"
            } else {
                ""
            }
        );
    }
    let mut fields = vec![
        ("site_filter", site.map_or(JsonValue::Null, |s_| s(site_label(s_)))),
        ("class_filter", class.map_or(JsonValue::Null, s)),
        (
            "classes",
            JsonValue::Array(CLASSES.iter().map(|c| s(*c)).collect()),
        ),
        (
            "sites",
            JsonValue::Array(sites.iter().map(|c| c.json()).collect()),
        ),
        ("full_sites", count(full)),
        (
            "relief_when_full",
            s("trade or surge option (§16.7): `ops trade quote` and `ops plan --what surge` are M1 verbs"),
        ),
    ];
    if page.list.is_some() {
        fields.push(("sites_total", count(shown.len())));
    }
    let mut builder = envelope(row, &reg)
        .data_extension("capacity", object(fields))
        .holds(shown.iter().filter_map(|c| c.hold()).collect())
        .add_next_action(NextAction {
            command: fdcare_cmd("ops snapshot", Vec::new()),
            why: "name the snapshot version a plan around this capacity is computed on".to_owned(),
            requires: "none".to_owned(),
        });
    builder = no_rated_capacity_warning(builder, &shown);
    let json = page.finish(builder, row, parsed, &mut text)?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "shown",
            &[
                ("sites", shown.len().to_string()),
                ("full_sites", full.to_string()),
                ("class", class.unwrap_or("all").to_owned()),
                (
                    "custody_state_digest",
                    proj.cell_state_digest(RegisterCellKind::Custody).to_hex(),
                ),
                ("anchor_ref", reg.view.anchor_ref.to_string()),
            ],
        ),
    })
}

#[cfg(test)]
mod tests {
    use fdcare_core::ids::{
        CaseId, DiscrepancyId, ObjectionId, OperatorId, RemainsUnitId, ResourceId, RoleId,
        TagDigest, TenantDecedentKey,
    };
    use fdcare_world::registers::{
        CaseEvent, CustodyEvent, LineageEventId, NoopRegisterTraceSink, RegisterPayload,
    };

    use super::*;

    const H: i64 = MICROS_PER_HOUR;

    fn at(hours: i64) -> DcInstant {
        DcInstant::from_micros(1_700_000_000_000_000 + hours * H)
    }

    /// A one-site register: two rated bays, one refrigerated unit and one ambient unit, plus an
    /// open objection and an open identity discrepancy on the ambient unit's case.
    fn projection() -> WorldRegisterProjection {
        let op = OperatorId::mint(7);
        let site = SiteId::mint(3);
        let holder = RoleId::mint("licensed_director").unwrap();
        let role = RoleId::mint("authorizing_agent").unwrap();
        let loc = |bay: u64, refrigerated: bool| CustodyLocation {
            site,
            bay: ResourceId::mint(bay),
            refrigerated,
        };
        let mut events = vec![RegisterPayload::Custody(CustodyEvent::RegisterCoolerCapacity {
            site,
            rated_bays: 2,
            at: at(0),
        })];
        for (n, refrigerated) in [(1u8, true), (2u8, false)] {
            let case = ProviderCaseId::new(op, CaseId::mint(u64::from(n)));
            let decedent = TenantDecedentKey::derive_from_salt_and_nonce(&[9; 32], &[n; 32]);
            events.push(RegisterPayload::Case(CaseEvent::OpenEpisode {
                provider_case: case,
                site,
                decedent,
                channel: CaseChannel::AtNeed,
                authorizing_role: role.clone(),
                opened_at: at(i64::from(n)),
            }));
            events.push(RegisterPayload::Custody(CustodyEvent::IntakeUnit {
                event_id: LineageEventId::mint(u64::from(n)),
                unit: RemainsUnitId::mint(u64::from(n)),
                provider_case: case,
                decedent,
                form: RemainsForm::Body,
                tag: TagDigest::from_digest(Digest32::blake3(&[n])),
                location: loc(u64::from(n), refrigerated),
                holder: holder.clone(),
                destination_digest: None,
                stage1_act_ref: Digest32::blake3(&[b'A', n]),
                at: at(i64::from(n)),
            }));
        }
        let second = ProviderCaseId::new(op, CaseId::mint(2));
        events.push(RegisterPayload::Custody(CustodyEvent::OpenObjection {
            objection_id: ObjectionId::mint(5),
            provider_case: second,
            at: at(3),
        }));
        events.push(RegisterPayload::Custody(CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(6),
            kind: DiscrepancyKind::IdentityMismatch,
            unit: RemainsUnitId::mint(2),
            at: at(4),
        }));
        let mut proj = WorldRegisterProjection::new();
        for e in &events {
            proj.apply_payload(e, &mut NoopRegisterTraceSink)
                .unwrap_or_else(|err| panic!("fixture event refused: {err}"));
        }
        proj
    }

    #[test]
    fn countersignature_is_inclusive_to_the_recorded_microsecond() {
        use fdcare_core::ids::{CustodyLegId, OccurrenceId};

        let mut proj = projection();
        let unit = RemainsUnitId::mint(1);
        let start = at(5);
        assert!(countersignature(&proj.units[&unit], start).is_none());
        let end = DcInstant::from_micros(start.as_micros() + 1);
        let give = CustodyEvent::RecordGiveLeg {
            leg_id: CustodyLegId::mint(1),
            occurrence: OccurrenceId::mint(1),
            unit,
            from_holder: RoleId::mint("licensed_director").unwrap(),
            to_holder: RoleId::mint("receiving_director").unwrap(),
            tag: proj.units[&unit].tag,
            from_location: CustodyLocation {
                site: SiteId::mint(3),
                bay: ResourceId::mint(1),
                refrigerated: true,
            },
            at: start,
            countersign_by: end,
        };
        proj.apply_payload(&RegisterPayload::Custody(give), &mut NoopRegisterTraceSink)
            .unwrap();
        let pending = &proj.units[&unit];
        let (given, deadline) = countersignature(pending, end).unwrap();
        assert_eq!(
            (given, deadline.due, deadline.state),
            (start, end, DeadlineState::Known)
        );
        let after = DcInstant::from_micros(end.as_micros() + 1);
        assert_eq!(
            countersignature(pending, after).unwrap().1.state,
            DeadlineState::Breached
        );
    }

    #[test]
    fn labels_and_instants_render_without_bare_numbers_or_names() {
        let case = ProviderCaseId::new(OperatorId::mint(1), CaseId::mint(3));
        assert_eq!(case_label(case), "C-1-3");
        assert_eq!(site_label(SiteId::mint(10)), "S-10");
        assert_eq!(instant(DcInstant::from_micros(0)), "1970-01-01T00:00:00Z");
        assert_eq!(instant(DcInstant::from_micros(1_500_000)), "1970-01-01T00:00:01.500000Z");
        assert_eq!(int(4u32), JsonValue::Str("4".to_owned()));
    }

    #[test]
    fn capacity_counts_refrigerated_units_and_flags_a_full_site() {
        let proj = projection();
        let caps = site_capacities(&proj);
        let c = &caps[&SiteId::mint(3)];
        assert_eq!((c.rated, c.refrigerated, c.ambient, c.free()), (Some(2), 1, 1, Some(1)));
        assert!(!c.at_capacity() && c.hold().is_none());
        let full = SiteCapacity {
            site: SiteId::mint(3),
            rated: Some(1),
            refrigerated: 1,
            ambient: 0,
        };
        assert!(full.at_capacity());
        assert_eq!(full.hold().unwrap().id, "G-HOLD:S-3");
        let json = full.json();
        let obj = json.as_object().unwrap();
        assert_eq!(obj.get("g_hold"), Some(&s("refuses-next")));
        assert_eq!(
            obj.get("next_refrigerated_admission_refusal"),
            Some(&s("FDCARE-REF-123"))
        );
        let unrated = SiteCapacity {
            site: SiteId::mint(4),
            rated: None,
            refrigerated: 3,
            ambient: 0,
        };
        assert!(!unrated.at_capacity() && unrated.free().is_none());
    }

    #[test]
    fn occupancy_matches_the_register_after_a_lost_handoff() {
        let mut proj = projection();
        for n in [1, 2] {
            let event = CustodyEvent::OpenDiscrepancy {
                discrepancy_id: DiscrepancyId::mint(100 + n),
                kind: DiscrepancyKind::RestoreGap,
                unit: RemainsUnitId::mint(n),
                at: at(5),
            };
            proj.apply_payload(&RegisterPayload::Custody(event), &mut NoopRegisterTraceSink)
                .unwrap();
            let site = SiteId::mint(3);
            let capacities = site_capacities(&proj);
            let capacity = &capacities[&site];
            assert_eq!(capacity.refrigerated, proj.refrigerated_occupancy(site));
            assert_eq!(capacity.refrigerated, 1);
            assert_eq!(capacity.ambient, u32::from(n == 1));
            assert_eq!(capacity.free(), Some(1));
        }
    }

    #[test]
    fn unknown_unit_retains_the_only_evidence_of_an_unrated_cooler() {
        let mut proj = projection();
        let unit = RemainsUnitId::mint(1);
        let site = SiteId::mint(99);
        let moved = CustodyEvent::MoveStorage {
            unit,
            holder: RoleId::mint("licensed_director").unwrap(),
            tag: proj.units[&unit].tag,
            to_location: CustodyLocation {
                site,
                bay: ResourceId::mint(11),
                refrigerated: true,
            },
            holding_limit_hours: DEFAULT_HOLDING_CLOCK_LIMIT_HOURS,
            at: at(5),
        };
        let lost = CustodyEvent::OpenDiscrepancy {
            discrepancy_id: DiscrepancyId::mint(77),
            kind: DiscrepancyKind::RestoreGap,
            unit,
            at: at(6),
        };
        for event in [moved, lost] {
            proj.apply_payload(&RegisterPayload::Custody(event), &mut NoopRegisterTraceSink)
                .unwrap();
        }
        let caps = site_capacities(&proj);
        assert_eq!(caps[&site].refrigerated, 1);
        assert_eq!(caps[&site].refrigerated, proj.refrigerated_occupancy(site));
        assert_eq!(caps[&site].free(), None);
        assert_eq!(caps[&SiteId::mint(3)].refrigerated, 0);
        assert_eq!(custody_parts(&proj.units[&unit].custody).2, None);
    }

    #[test]
    fn holds_and_clocks_come_from_open_register_state_only() {
        let proj = projection();
        let second = ProviderCaseId::new(OperatorId::mint(7), CaseId::mint(2));
        let units: Vec<&ProjectedRemainsUnit> = proj
            .units
            .values()
            .filter(|u| u.provider_case == second)
            .collect();
        let holds = holds_for(&proj, units.iter().copied(), &BTreeSet::from([second]));
        let kinds: Vec<(HoldKind, &str)> =
            holds.iter().map(|h| (h.kind, h.id.as_str())).collect();
        assert_eq!(
            kinds,
            vec![(HoldKind::IdentityDiscrepancy, "D-6"), (HoldKind::Objection, "O-5")]
        );
        let deadlines = holding_clock_deadlines(units.iter().copied());
        assert_eq!(deadlines.len(), 1);
        assert_eq!(deadlines[0].subject, "C-7-2");
        assert_eq!(deadlines[0].due, at(2 + 24));
        let (digest, running) = clocks_digest(&proj);
        assert_eq!(running, 1);
        assert_ne!(digest, clocks_digest(&WorldRegisterProjection::new()).0);
        // The first case's refrigerated unit raises nothing.
        let first = ProviderCaseId::new(OperatorId::mint(7), CaseId::mint(1));
        let quiet: Vec<&ProjectedRemainsUnit> =
            proj.units.values().filter(|u| u.provider_case == first).collect();
        assert!(holds_for(&proj, quiet.iter().copied(), &BTreeSet::from([first])).is_empty());
        assert!(holding_clock_deadlines(quiet.iter().copied()).is_empty());
    }

    #[test]
    fn unknown_ids_refuse_346_with_the_nearest_and_a_fix() {
        let proj = projection();
        let err = resolve_case("C-7-9", &proj, "case show").err().unwrap();
        assert_eq!((err.code, err.nearest.as_deref()), (346, Some("C-7-1")));
        assert_eq!(err.fix.unwrap().argv, vec!["C-7-1".to_owned()]);
        assert_eq!(resolve_case("c-7-2", &proj, "case show").ok(), Some(ProviderCaseId::new(OperatorId::mint(7), CaseId::mint(2))));
        let caps = site_capacities(&proj);
        let err = resolve_site("S-4", &caps, "ops capacity show", Some(COOLER_BAY))
            .err()
            .unwrap();
        assert_eq!(err.nearest.as_deref(), Some("S-3"));
        assert_eq!(
            err.fix.unwrap().argv,
            vec!["--site", "S-3", "--class", COOLER_BAY]
        );
        let err = resolve_class("bariatric", "ops capacity show", None).err().unwrap();
        assert_eq!((err.code, err.nearest.as_deref()), (346, Some(COOLER_BAY)));
        assert_eq!(resolve_class("Cooler-Bay", "ops capacity show", None).ok(), Some(COOLER_BAY));
        let empty = WorldRegisterProjection::new();
        let err = resolve_case("C-1-1", &empty, "case show").err().unwrap();
        assert!(err.nearest.is_none());
        assert_eq!(err.fix.unwrap().verb, "ops snapshot");
    }

    #[test]
    fn unknown_custody_is_never_shown_at_a_location() {
        for last_ambient_since in [None, Some(at(0))] {
            let state = CustodyState::CustodyUnknown {
                since: at(1),
                last_holder: RoleId::mint("licensed_director").unwrap(),
                last_location: CustodyLocation {
                    site: SiteId::mint(1),
                    bay: ResourceId::mint(1),
                    refrigerated: true,
                },
                last_leg: fdcare_core::ids::CustodyLegId::mint(1),
                investigation: DiscrepancyId::mint(1),
                last_ambient_since,
            };
            assert_eq!(custody_parts(&state), ("CustodyUnknown", None, None, last_ambient_since));
        }
    }

    #[test]
    fn decision_lines_are_json_with_digests_only() {
        let line = decision("case show", "shown", &[("case_ref_digest", "ab".repeat(32))]);
        assert!(line.starts_with("{\"event\":\"custody_read_decision\",\"verb\":\"case show\""));
        assert!(!line.contains("C-"));
        let proj = projection();
        let case = proj.cases.values().next().unwrap();
        assert_ne!(case_ref_digest(case), Digest32::blake3(case_label(case.provider_case).as_bytes()));
    }
}
