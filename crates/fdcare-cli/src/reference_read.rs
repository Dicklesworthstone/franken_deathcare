//! BD-058 reference reads (plan §7.4, §8.6–§8.7, §9.3, §12.6): `refclass list`, `units cards`,
//! `units dialect show <src>`, `calendar show --site|--source|--mmwr`, `clock explain <rule>
//! --from <t>` and `verify <bundle>`.
//!
//! These are the verbs the 100, 104, 109, 203 and 491 `fix_cmd`s send an agent to. None takes a
//! claim. Each reads registered data through the crate that owns it and adds no rule of its own:
//! - `refclass list`: the `REFCLASS-` reference classes `fdcare-claim`'s registry would load. No
//!   reference-class registry is registered at M0 (OPEN-CLAIM-2 is due at M1), so the list is
//!   empty and no ε term is admissible.
//! - `units cards`: the pinned `registries/constants.toml` rows (`fdcare-core::units::constants`).
//! - `units dialect show`: a `registries/sources.toml` row, the §10.4 resolver lanes
//!   `fdcare-core::rights::vintage::source_policy` admits for it, and its registered dialect rows
//!   (none at M0, so every untyped column stays UNREGISTERED, 100).
//! - `calendar show`: the pinned MMWR oracle, a source's release calendar, or a site calendar
//!   (a pinned `FD-TZDATA-00` zone; no site registry exists at M0).
//! - `clock explain`: a registered `FMT-EDITION-1` edition's legal clock under both readings,
//!   computed by `fdcare-core::time::LegalClock::compute_deadlines`.
//! - `verify`: an `FMT-EVIDBUNDLE-1` evidence bundle, checked offline against the bytes it lists.
//!
//! Each call appends one `reference_read_decision` trace line after the `cli_dispatch` line, with
//! ids, digests and counts only.

use std::fmt::Write as _;

use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::refusal::CommandTemplate;
use fdcare_core::registry::{Milestone, SourceRow, TomlDocument, TomlValue, load_sources, parse_toml};
use fdcare_core::rights::vintage::source_policy;
use fdcare_ledger::tape::{OutcomeVintageRule, Section10Lane};

use super::{
    CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32, EnvelopeBuilder, EnvelopeStatus,
    EnvelopeWorld, JsonObject, JsonValue, Locator, ParsedArgs, RaiseContext, RefusalBasis,
    RefusalCode, VerbRow, build_refusal_cli_result, envelope_world, escape_json, format_trace,
    make_anchor,
};

mod bundle;
mod calendar;
mod classes;
mod clock;
mod units;

/// `registries/sources.toml`, pinned at build time like every registry the CLI reads.
const EMBEDDED_SOURCES: &str = include_str!("../../../registries/sources.toml");

/// A refusal on its way to the catalogue, with an optional concrete fix and extra data.
#[derive(Debug)]
struct Refuse {
    code: u16,
    detail: String,
    fix: Option<Box<CommandTemplate>>,
    extra: Option<Box<(&'static str, JsonValue)>>,
}

impl Refuse {
    fn new(code: u16, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
            fix: None,
            extra: None,
        }
    }

    fn fix(mut self, cmd: CommandTemplate) -> Self {
        self.fix = Some(Box::new(cmd));
        self
    }

    fn extra(mut self, key: &'static str, value: JsonValue) -> Self {
        self.extra = Some(Box::new((key, value)));
        self
    }
}

/// A completed read: the envelope, the plain-text rendering and the decision trace line.
struct Done {
    json: String,
    text: String,
    decision: String,
}

/// What a verb reads with: its row, its arguments and the invocation's `as_of`.
struct Ctx<'a> {
    row: &'a VerbRow,
    rest: &'a [String],
    parsed: &'a ParsedArgs,
    as_of: &'a str,
}

pub(super) fn handle(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    _env: &CliEnv,
    as_of: &str,
) -> CliResult {
    let ctx = Ctx {
        row,
        rest,
        parsed,
        as_of,
    };
    let (outcome, resource, rule) = match row.id.as_str() {
        "verb-refclass-list" => (refclass_list(&ctx), "refclass", "INV-CLAIM-2"),
        "verb-units-cards" => (units::cards(&ctx), "units", "INV-UNIT-2"),
        "verb-units-dialect-show" => (units::dialect_show(&ctx), "units", "INV-UNIT-1"),
        "verb-calendar-show" => (calendar::show(&ctx), "calendar", "INV-TIME-1"),
        "verb-clock-explain" => (clock::explain(&ctx), "clock", "INV-TIME-3"),
        _ => (bundle::verify(&ctx), "bundle", "plan-12.6"),
    };
    let dispatch = format_trace(
        &row.name,
        0,
        None,
        None,
        &parsed.world_id,
        regs.catalog.refusals_digest(),
    );
    match outcome {
        Ok(done) => CliResult {
            exit_code: 0,
            stdout: if parsed.json_mode { done.json } else { done.text },
            stderr: String::new(),
            trace_event: format!("{dispatch}\n{}", done.decision),
        },
        Err(refuse) => {
            let code =
                RefusalCode::new(refuse.code).expect("reference read refusal codes are valid");
            let refusal = regs
                .catalog
                .raise(
                    code,
                    RaiseContext::new(
                        refuse.detail,
                        Locator::resource(resource, &row.name),
                        RefusalBasis::EpistemicRule {
                            rule: rule.to_owned(),
                        },
                    ),
                )
                .expect("reference read refusal codes are active");
            let mut result = build_refusal_cli_result(
                &regs.catalog,
                &row.name,
                Some(&parsed.world_id),
                as_of,
                &refusal,
                refuse.fix.map(|fix| *fix),
                parsed.json_mode,
                refuse.extra.map(|extra| *extra),
            );
            let line = decision(
                &row.name,
                "refused",
                &[("code", format!("FDCARE-REF-{:03}", refuse.code))],
            );
            result.trace_event = format!("{}\n{line}", result.trace_event);
            result
        }
    }
}

/// Refuse any positional argument for a verb that takes none.
fn no_args(rest: &[String], verb: &str) -> Result<(), Refuse> {
    if rest.is_empty() {
        return Ok(());
    }
    Err(Refuse::new(
        346,
        format!("`{verb}` takes no positional arguments; got {}", rest.len()),
    )
    .fix(fdcare_cmd(verb, Vec::new())))
}

fn one_arg<'a>(rest: &'a [String], verb: &str, placeholder: &str) -> Result<&'a str, Refuse> {
    match rest {
        [one] => Ok(one.trim()),
        [] => Err(Refuse::new(
            346,
            format!("missing {placeholder}; usage: `fdcare {verb} {placeholder} [--json]`"),
        )),
        _ => Err(Refuse::new(
            346,
            format!("unexpected extra arguments; usage: `fdcare {verb} {placeholder} [--json]`"),
        )),
    }
}

/// The candidate closest to `query` by Damerau-Levenshtein distance (ties: first in order).
fn nearest<'a>(query: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    candidates
        .into_iter()
        .map(|c| (damerau_levenshtein(query, c), c))
        .min_by_key(|&(distance, _)| distance)
        .map(|(_, c)| c)
}

/// Refuse an unknown id with `346`, naming the nearest registered one and a fix that uses it.
fn unknown(
    what: &str,
    raw: &str,
    candidates: &[&str],
    fix: impl FnOnce(&str) -> CommandTemplate,
) -> Refuse {
    match nearest(raw, candidates.iter().copied()) {
        Some(near) => Refuse::new(
            346,
            format!("unknown {what} '{raw}'; nearest registered {what}: {near}"),
        )
        .fix(fix(near))
        .extra("nearest", JsonValue::Str(near.to_owned())),
        None => Refuse::new(346, format!("unknown {what} '{raw}'; none is registered")),
    }
}

/// Counts travel as decimal strings: envelope data carries no bare numbers (`INV-ENV-2`).
fn int(v: impl ToString) -> JsonValue {
    JsonValue::Str(v.to_string())
}

fn s(v: impl Into<String>) -> JsonValue {
    JsonValue::Str(v.into())
}

fn opt(v: Option<impl Into<String>>) -> JsonValue {
    v.map_or(JsonValue::Null, |v| JsonValue::Str(v.into()))
}

fn strs<'a>(items: impl IntoIterator<Item = &'a str>) -> JsonValue {
    JsonValue::Array(items.into_iter().map(s).collect())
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
        "{{\"event\":\"reference_read_decision\",\"verb\":\"{}\",\"decision\":\"{}\"",
        escape_json(verb),
        escape_json(outcome)
    );
    for (key, value) in fields {
        let _ = write!(line, ",\"{}\":\"{}\"", escape_json(key), escape_json(value));
    }
    line.push('}');
    line
}

/// An `Ok` envelope anchored on the digest of the registered data the read covers.
fn ok_envelope(ctx: &Ctx<'_>, digest: Digest32) -> EnvelopeBuilder {
    let builder = EnvelopeBuilder::new(&ctx.row.name, EnvelopeStatus::Ok, 0).anchor(make_anchor(
        "CELL-REG",
        &digest.to_hex(),
        ctx.as_of,
    ));
    let world = match ctx.parsed.bound_world.as_ref() {
        Some(bound) => Some(EnvelopeWorld {
            kind: bound.world().kind(),
            instance: bound.world().instance().as_str().to_owned(),
            tenant: None,
        }),
        None => envelope_world(&ctx.parsed.world_id),
    };
    match world {
        Some(world) => builder.world(world),
        None => builder,
    }
}

fn seal(builder: EnvelopeBuilder) -> Result<String, Refuse> {
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    Ok(format!("{}\n", envelope.to_canonical_json()))
}

/// The pinned sources registry: the parsed document and its rows compiled at M0.
struct Sources {
    doc: TomlDocument,
    rows: Vec<SourceRow>,
    digest: Digest32,
}

impl Sources {
    fn pinned() -> Result<Self, Refuse> {
        let invalid = |e: String| Refuse::new(346, format!("registries/sources.toml: {e}"));
        let doc = parse_toml(EMBEDDED_SOURCES).map_err(|e| invalid(e.to_string()))?;
        let rows = load_sources(&doc, Milestone::M0).map_err(|e| invalid(e.to_string()))?;
        Ok(Self {
            digest: fdcare_core::registry::canonical_digest(&doc),
            doc,
            rows,
        })
    }

    /// The row for `raw`, or `346` naming the nearest registered source id.
    fn find(
        &self,
        raw: &str,
        fix: impl FnOnce(&str) -> CommandTemplate,
    ) -> Result<&SourceRow, Refuse> {
        if let Some(row) = self.rows.iter().find(|r| r.id == raw) {
            return Ok(row);
        }
        let ids: Vec<&str> = self.rows.iter().map(|r| r.id.as_str()).collect();
        Err(unknown("source", raw, &ids, fix))
    }

    /// The raw `[[source]]` table for `id`, for the optional keys `SourceRow` does not carry.
    fn table(&self, id: &str) -> Option<&std::collections::BTreeMap<String, TomlValue>> {
        self.doc
            .get("source")
            .and_then(TomlValue::as_array)?
            .iter()
            .filter_map(TomlValue::as_table)
            .find(|t| t.get("id").and_then(TomlValue::as_str) == Some(id))
    }
}

/// The §10.4 resolver lanes `source_policy` admits for `source_id`: the vintage, age and licence
/// dimensions a capture of this source carries.
fn resolver_lanes(source_id: &str) -> Vec<JsonValue> {
    Section10Lane::ALL
        .into_iter()
        .filter_map(|lane| {
            let policy = source_policy(source_id, lane.slug()).ok()?;
            let rule = match lane.default_outcome_rule() {
                OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks } => {
                    format!("first provisional release {weeks} weeks after period end")
                }
                OutcomeVintageRule::ReleaseBatch { source } => {
                    format!("release batch of {}", source.as_str())
                }
                OutcomeVintageRule::FirstPublishedFiling {
                    comparable_base_year,
                } => format!("first published filing (comparable base year {comparable_base_year})"),
                OutcomeVintageRule::AnnualFinalRelease => "annual final release".to_owned(),
            };
            Some(object(vec![
                ("lane", s(lane.slug())),
                ("catalog_slug", s(policy.source_slug)),
                ("licence_lane", s(policy.licence_lane.as_str())),
                ("max_age_days", int(policy.max_age_seconds / 86_400)),
                (
                    "population_vintage_required",
                    JsonValue::Bool(policy.population_required),
                ),
                ("edition_required", JsonValue::Bool(policy.edition_required)),
                ("outcome_vintage_rule", s(rule)),
            ]))
        })
        .collect()
}

/// `refclass list`: the registered `REFCLASS-` reference classes. No reference-class registry is
/// registered at M0, so the list is empty and an ε `UuTerm` cannot cite one (G-UU refuses 491).
fn refclass_list(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    no_args(ctx.rest, &ctx.row.name)?;
    let catalogue = classes::Catalogue::registered()?;
    let mut rows = Vec::new();
    let mut text = String::new();
    for id in catalogue.ids() {
        let row = catalogue.inspect(id)?;
        rows.push(row.data);
        text.push_str(&row.summary);
    }
    let count = rows.len();
    let registry = if rows.is_empty() {
        text.push_str("no reference class is registered at M0 (OPEN-CLAIM-2, due M1)\n");
        JsonValue::Null
    } else {
        s("registries/refclass.toml")
    };
    text.push_str("epsilon admissible: no; default: No ε form; FlipMargin only\n");
    let json = seal(
        ok_envelope(ctx, catalogue.digest)
            .data_extension("classes", JsonValue::Array(rows))
            .data_extension("count", int(count))
            .data_extension("registry", registry)
            .data_extension("epsilon_admissible", JsonValue::Bool(false))
            .data_extension("open", s("OPEN-CLAIM-2"))
            .data_extension("open_due", s("M1"))
            .data_extension("open_default", s("No ε form; FlipMargin only"))
            .data_extension(
                "rule",
                s("an ε UuTerm must cite a listed REFCLASS id (INV-CLAIM-2); G-UU refuses any other (491)"),
            ),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(&ctx.row.name, "listed", &[("count", count.to_string())]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(raw: &[&str]) -> Vec<String> {
        raw.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn positional_argument_checks_refuse_346_with_usage() {
        assert!(no_args(&[], "refclass list").is_ok());
        let extra = no_args(&args(&["REFCLASS-X"]), "refclass list").unwrap_err();
        assert_eq!(extra.code, 346);
        assert_eq!(extra.fix.unwrap().verb, "refclass list");

        assert_eq!(one_arg(&args(&["1.02"]), "units dialect show", "<src>").unwrap(), "1.02");
        let missing = one_arg(&[], "units dialect show", "<src>").unwrap_err();
        assert_eq!(missing.code, 346);
        assert!(missing.detail.contains("missing <src>"));
        let many = one_arg(&args(&["a", "b"]), "units dialect show", "<src>").unwrap_err();
        assert_eq!(many.code, 346);
        assert!(many.detail.contains("unexpected extra arguments"));
    }

    #[test]
    fn unknown_ids_name_the_nearest_registered_one() {
        let refuse = unknown("card", "CONST-FT-TO-MM", &["CONST-FT-TO-M", "CONST-LB-TO-KG"], |n| {
            fdcare_cmd("units cards", vec!["--card".to_owned(), n.to_owned()])
        });
        assert_eq!(refuse.code, 346);
        assert_eq!(refuse.fix.unwrap().argv, vec!["--card", "CONST-FT-TO-M"]);
        assert_eq!(
            refuse.extra.unwrap().1,
            JsonValue::Str("CONST-FT-TO-M".to_owned())
        );
        let none = unknown("class", "REFCLASS-X", &[], |n| fdcare_cmd("refclass show", vec![n.to_owned()]));
        assert_eq!(none.code, 346);
        assert!(none.fix.is_none());
    }

    /// Run one verb's read directly: `argv` are the words after the verb name.
    fn call(id: &str, argv: &[&str]) -> Result<Done, Refuse> {
        let regs = crate::CliRegistries::embedded();
        let row = regs.verbs.active_by_id(id).expect("active BD-058 row");
        let parsed = crate::parse_raw_args(&args(argv));
        let ctx = Ctx {
            row,
            rest: &parsed.positional,
            parsed: &parsed,
            as_of: "1970-04-11T00:00:00Z",
        };
        match id {
            "verb-refclass-list" => refclass_list(&ctx),
            "verb-units-cards" => units::cards(&ctx),
            "verb-units-dialect-show" => units::dialect_show(&ctx),
            "verb-calendar-show" => calendar::show(&ctx),
            "verb-clock-explain" => clock::explain(&ctx),
            _ => bundle::verify(&ctx),
        }
    }

    fn refused(id: &str, argv: &[&str]) -> Refuse {
        match call(id, argv) {
            Ok(done) => panic!("{id} {argv:?} read: {}", done.text),
            Err(refuse) => refuse,
        }
    }

    #[test]
    fn every_verb_reads_registered_data() {
        assert!(call("verb-refclass-list", &[]).unwrap().json.contains("\"count\":\"0\""));
        let cards = call("verb-units-cards", &[]).unwrap();
        assert!(cards.json.contains("\"id\":\"CONST-DEG-F-TO-C\""));
        let one = call("verb-units-cards", &["--card", "CONST-FT-TO-M"]).unwrap();
        assert!(one.json.contains("\"factor\":\"381/1250\""));
        assert!(!one.json.contains("CONST-LB-TO-KG"));
        let dialect = call("verb-units-dialect-show", &["1.02"]).unwrap();
        assert!(dialect.json.contains("\"lane\":\"wonder-provisional-occurrence\""));
        assert!(call("verb-calendar-show", &["--mmwr"]).unwrap().json.contains("\"year\":\"2030\""));
        let source = call("verb-calendar-show", &["--source", "tx-statute-hs-716"]).unwrap();
        assert!(source.json.contains("\"watch_cadence_days\":\"7\""));
        let site = call("verb-calendar-show", &["--site", "America/Chicago"]).unwrap();
        assert!(site.json.contains("\"kind\":\"gap\""));
        let clock = call(
            "verb-clock-explain",
            &["US-TX-WAITING-2026-SYNTH", "--from", "2026-03-07T22:00"],
        )
        .unwrap();
        assert!(clock.json.contains("\"reading\":\"Elapsed\""));
        assert!(clock.json.contains("2026-03-09T23:00:00-05:00 CDT"));
    }

    #[test]
    fn unknown_ids_flags_and_missing_arguments_refuse_346_per_verb() {
        assert_eq!(refused("verb-refclass-list", &["REFCLASS-X"]).code, 346);
        let card = refused("verb-units-cards", &["--card", "CONST-FT-TO-MM"]);
        assert_eq!((card.code, card.fix.unwrap().argv), (346, args(&["--card", "CONST-FT-TO-M"])));
        let src = refused("verb-units-dialect-show", &["1.02x"]);
        assert_eq!((src.code, src.fix.unwrap().argv), (346, args(&["1.02"])));
        assert_eq!(refused("verb-units-dialect-show", &[]).code, 346);
        for argv in [&[][..], &["--mmwr", "--source", "1.02"], &["extra", "--mmwr"]] {
            assert_eq!(refused("verb-calendar-show", argv).code, 346, "{argv:?}");
        }
        let site = refused("verb-calendar-show", &["--site", "America/Chicgo"]);
        assert_eq!((site.code, site.fix.unwrap().argv), (346, args(&["--site", "America/Chicago"])));
        let source = refused("verb-calendar-show", &["--source", "1.2"]);
        assert_eq!(source.code, 346);
        let rule = refused("verb-clock-explain", &["US-TX-WAITING-2026-SYNT", "--from", "2026-03-07T22:00"]);
        assert_eq!(
            (rule.code, rule.fix.unwrap().argv),
            (346, args(&["US-TX-WAITING-2026-SYNTH", "--from", "2026-03-07T22:00"]))
        );
        let from = refused("verb-clock-explain", &["US-TX-WAITING-2026-SYNTH"]);
        assert_eq!(from.code, 346);
        assert!(from.detail.contains("missing --from"));
        assert_eq!(refused("verb-verify", &[]).code, 346);
    }

    #[test]
    fn clock_refusals_keep_the_time_and_law_codes() {
        let gap = refused("verb-clock-explain", &["US-TX-HOLDING-2026-ASSUMED", "--from", "2026-03-08T02:30"]);
        assert_eq!(gap.code, 109);
        let stale = refused("verb-clock-explain", &["US-TX-WAITING-2026-SYNTH", "--from", "2027-03-13T22:00"]);
        assert_eq!(stale.code, 114);
    }

    #[test]
    fn pinned_sources_resolve_and_refuse_unknown_ids_with_the_nearest() {
        let sources = Sources::pinned().unwrap();
        assert!(sources.rows.len() > 100);
        assert_eq!(sources.find("1.02", |_| unreachable!()).unwrap().id, "1.02");
        let err = sources
            .find("1.02x", |n| fdcare_cmd("units dialect show", vec![n.to_owned()]))
            .unwrap_err();
        assert_eq!(err.code, 346);
        assert_eq!(err.fix.unwrap().argv, vec!["1.02"]);
        let table = sources.table("tx-statute-hs-716").unwrap();
        assert_eq!(table.get("cadence_days").and_then(TomlValue::as_usize), Some(7));
    }
}
