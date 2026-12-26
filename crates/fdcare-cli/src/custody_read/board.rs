//! `case board` (plan §28.8): one row per open case, the case whose clock runs out first at the top.
//!
//! A row shows where the case's remains units stand, its next clock and the interlocks raised on
//! it. The board is static: it renders one ledger anchor, and `case board --live` arrives at M1.
//! `--site` keeps one site. `--focus clocks` keeps cases with a running clock, and `--focus custody`
//! keeps cases that cannot move on: a transfer without its countersignature, unknown custody, an
//! observed tag conflict, holding breach, open discrepancy or open objection.
//!
//! The order depends only on the registers, so it is the same on every page of one anchor. Holds
//! and deadlines at the top of the envelope cover every case the filters keep, not only the page.

use super::*;

/// Interlocks named in one row; the row also carries the full count.
const ROW_HOLDS: usize = 2;
const NOT_RECORDED: &str = "The M0 registers hold no human-decision handles and no advisories, so the board shows neither.";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    Clocks,
    Custody,
}

impl Focus {
    fn parse(raw: &str, site: Option<&str>) -> Result<Self, Refuse> {
        match raw {
            "clocks" => Ok(Self::Clocks),
            "custody" => Ok(Self::Custody),
            other => {
                let near = nearest(other, ["clocks", "custody"]).unwrap_or("clocks");
                let detail = if other == "packets" {
                    "decision packets are first recorded at M1; --focus takes clocks or custody"
                } else {
                    "--focus takes clocks or custody"
                };
                let mut argv = Vec::new();
                if let Some(site) = site {
                    argv.extend(["--site".to_owned(), site.to_owned()]);
                }
                argv.extend(["--focus".to_owned(), near.to_owned()]);
                Err(Refuse::new(346, detail)
                    .fix(fdcare_cmd("case board", argv))
                    .nearest(near))
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Clocks => "clocks",
            Self::Custody => "custody",
        }
    }
}

struct BoardRow<'a> {
    id: ProviderCaseId,
    case: &'a ProjectedCaseEpisode,
    units: Vec<&'a ProjectedRemainsUnit>,
    /// Running clocks, the earliest first.
    clocks: Vec<DeadlineItem>,
}

impl BoardRow<'_> {
    fn order(&self, other: &Self) -> std::cmp::Ordering {
        // `false` sorts first, so a case with a clock precedes a case without one.
        (
            self.clocks.is_empty(),
            self.clocks.first().map(|c| c.due),
            self.id,
        )
            .cmp(&(
                other.clocks.is_empty(),
                other.clocks.first().map(|c| c.due),
                other.id,
            ))
    }

    fn states(&self) -> BTreeMap<&'static str, usize> {
        let mut out = BTreeMap::new();
        for unit in &self.units {
            *out.entry(custody_parts(&unit.custody).0).or_insert(0) += 1;
        }
        out
    }
}

/// The custody filter includes recorded interlocks even before a discrepancy is named.
fn blocked(proj: &WorldRegisterProjection) -> BTreeSet<ProviderCaseId> {
    let of_unit = |unit: &RemainsUnitId| proj.units.get(unit).map(|u| u.provider_case);
    let mut out: BTreeSet<_> = proj
        .discrepancies
        .values()
        .filter(|d| d.closed_by_act.is_none())
        .filter_map(|d| of_unit(&d.unit))
        .collect();
    out.extend(
        proj.units
            .values()
            .filter(|u| {
                u.holding_breach.is_some()
                    || u.requires_tag_recheck()
                    || matches!(
                        u.custody,
                        CustodyState::InTransfer { .. } | CustodyState::CustodyUnknown { .. }
                    )
            })
            .map(|u| u.provider_case),
    );
    out.extend(
        proj.open_objections
            .iter()
            .filter(|(_, open)| !open.is_empty())
            .map(|(case, _)| *case),
    );
    out
}

/// Open cases in board order, after both filters.
fn rows(
    proj: &WorldRegisterProjection,
    at: DcInstant,
    site: Option<SiteId>,
    focus: Option<Focus>,
) -> Vec<BoardRow<'_>> {
    let mut units: BTreeMap<ProviderCaseId, Vec<&ProjectedRemainsUnit>> = BTreeMap::new();
    for unit in proj.units.values() {
        units.entry(unit.provider_case).or_default().push(unit);
    }
    let blocked = blocked(proj);
    let mut out: Vec<_> = proj
        .cases
        .iter()
        .filter(|(_, case)| case.status != CaseEpisodeStatus::Closed)
        .filter(|(_, case)| site.is_none_or(|site| case.site == site))
        .map(|(id, case)| {
            let units = units.remove(id).unwrap_or_default();
            let mut clocks = holding_clock_deadlines(units.iter().copied());
            clocks.extend(
                units
                    .iter()
                    .filter_map(|unit| countersignature(unit, at).map(|(_, deadline)| deadline)),
            );
            clocks.sort_by(DeadlineItem::urgency_cmp);
            BoardRow {
                id: *id,
                case,
                units,
                clocks,
            }
        })
        .filter(|row| match focus {
            None => true,
            Some(Focus::Clocks) => !row.clocks.is_empty(),
            Some(Focus::Custody) => blocked.contains(&row.id),
        })
        .collect();
    out.sort_by(BoardRow::order);
    out
}

fn row_json(row: &BoardRow<'_>, holds: &[HoldItem], at: DcInstant) -> JsonValue {
    let next = row.clocks.first().map_or(JsonValue::Null, |clock| {
        object(vec![
            ("subject", s(clock.subject.clone())),
            ("kind", s(clock.kind.clone())),
            ("due", s(instant(clock.due))),
            ("state", s(clock.state.as_str())),
            ("past_due", JsonValue::Bool(at > clock.due)),
        ])
    });
    let custody = row
        .states()
        .into_iter()
        .map(|(state, n)| (state, count(n)))
        .collect();
    let named = holds
        .iter()
        .take(ROW_HOLDS)
        .map(|hold| {
            object(vec![
                ("id", s(hold.id.clone())),
                ("predicate", s(hold.predicate.clone())),
                ("clears_on", s(hold.clears_on.clone())),
            ])
        })
        .collect();
    object(vec![
        ("case", s(case_label(row.id))),
        ("site", s(site_label(row.case.site))),
        ("status", s(status_name(row.case.status))),
        ("channel", s(channel_name(row.case.channel))),
        ("opened_at", s(instant(row.case.opened_at))),
        ("units", count(row.units.len())),
        ("custody", object(custody)),
        ("next_clock", next),
        ("running_clocks", count(row.clocks.len())),
        ("interlocks", JsonValue::Array(named)),
        ("interlock_count", count(holds.len())),
    ])
}

fn row_text(row: &BoardRow<'_>, holds: &[HoldItem], at: DcInstant) -> String {
    let mut out = format!(
        "{}  {}  {}",
        case_label(row.id),
        site_label(row.case.site),
        status_name(row.case.status)
    );
    if row.units.is_empty() {
        out.push_str("  no remains unit");
    }
    for (state, n) in row.states() {
        let _ = write!(out, "  {n} {state}");
    }
    if let Some(clock) = row.clocks.first() {
        let _ = write!(
            out,
            "  next: {} {} ({}{})",
            clock.kind,
            instant(clock.due),
            clock.state.as_str(),
            if at > clock.due { ", past due" } else { "" }
        );
    }
    for hold in holds.iter().take(ROW_HOLDS) {
        let _ = write!(out, "  hold: {} {}", hold.id, hold.predicate);
    }
    if holds.len() > ROW_HOLDS {
        let _ = write!(out, " and {} more", holds.len() - ROW_HOLDS);
    }
    out.push('\n');
    out
}

pub(super) fn case_board(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Done, Refuse> {
    no_arguments(
        rest,
        &row.name,
        "fdcare case board [--site S] [--focus clocks|custody] [--json]",
    )?;
    let raw_site = parsed.read_options.get("--site").map(String::as_str);
    let reg = load(parsed, env, &row.name, sink)?;
    let proj = reg.state();
    let site = raw_site
        .map(|raw| resolve_site(raw, &site_capacities(proj), &row.name, None))
        .transpose()?;
    // After the site, which the fix for a wrong focus repeats.
    let focus = parsed
        .focus
        .as_deref()
        .map(|raw| Focus::parse(raw, raw_site))
        .transpose()?;
    let at = reg.observed_at;
    let shown = rows(proj, at, site, focus);
    let open = proj
        .cases
        .values()
        .filter(|case| case.status != CaseEpisodeStatus::Closed)
        .count();

    let ids: BTreeSet<_> = shown.iter().map(|row| row.id).collect();
    let holds = holds_for(
        proj,
        shown.iter().flat_map(|row| row.units.iter().copied()),
        &ids,
    );
    let deadlines: Vec<_> = shown.iter().flat_map(|row| row.clocks.clone()).collect();
    // An estimated clock can pass too, and a row says so. A cursor from before that is stale.
    let past_due = deadlines.iter().filter(|clock| at > clock.due).count();
    let mut selection = Vec::new();
    if let Some(site) = site {
        selection.extend(["--site".to_owned(), site_label(site)]);
    }
    if let Some(focus) = focus {
        selection.extend(["--focus".to_owned(), focus.name().to_owned()]);
    }
    let page = ReadPage::open(
        row,
        parsed,
        &reg,
        selection,
        shown.len(),
        CASE_LIMIT as usize,
        past_due,
    )?;

    let mut text = format!("{} of {open} open cases at {}\n", shown.len(), instant(at));
    let mut cases = Vec::with_capacity(page.end - page.start);
    for row in &shown[page.start..page.end] {
        let mut holds = holds_for(proj, row.units.iter().copied(), &BTreeSet::from([row.id]));
        holds.sort_by(HoldItem::urgency_cmp);
        cases.push(row_json(row, &holds, at));
        text.push_str(&row_text(row, &holds, at));
    }
    let next = shown.get(page.start).map_or_else(
        || {
            (
                fdcare_cmd("ops snapshot", Vec::new()),
                "read the registers behind an empty board",
            )
        },
        |row| {
            (
                fdcare_cmd("case show", vec![case_label(row.id)]),
                "open the first case on this page",
            )
        },
    );
    let (shown_count, hold_count) = (shown.len(), holds.len());
    let board = object(vec![
        (
            "site_filter",
            site.map_or(JsonValue::Null, |site| s(site_label(site))),
        ),
        (
            "focus",
            focus.map_or(JsonValue::Null, |focus| s(focus.name())),
        ),
        ("open_cases", count(open)),
        ("matching", count(shown_count)),
        ("past_due_clocks", count(past_due)),
        ("cases", JsonValue::Array(cases)),
        ("not_recorded", s(NOT_RECORDED)),
    ]);
    let json = page.finish(
        envelope(row, &reg)
            .data_extension("board", board)
            .holds(holds)
            .deadlines(deadlines)
            .add_next_action(NextAction {
                command: next.0,
                why: next.1.to_owned(),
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
                ("open_cases", open.to_string()),
                ("matching", shown_count.to_string()),
                ("past_due_clocks", past_due.to_string()),
                ("holds", hold_count.to_string()),
                (
                    "custody_state_digest",
                    proj.cell_state_digest(RegisterCellKind::Custody).to_hex(),
                ),
                ("anchor_ref", reg.view.anchor_ref.to_string()),
            ],
        ),
    })
}
