//! BD-058 claim reads over a provisioned partition (plan §7.4–§7.6, §8.7).
//!
//! `claim show|why|trace|absence`, `units show` and `time show` open the bound world's partition
//! read-only, take a dependency-closed anchor, and read one committed claim through
//! `fdcare_ledger::claims::ClaimLedgerView`: the `ClaimCommit` record must be committed at the
//! anchor, its CAS bytes must hash to the claim id, and the body must re-derive through the
//! `FMT-CLAIM-1` decoder (a forged evidence class, colour, state or label refuses `238`). Nothing
//! here writes or renders to a consumer (`INV-CLAIM-5`).
//!
//! `units map <claim> --card <id> --dry-run` previews one claim's interval value converted through
//! the registered definitional card it names (plan §8.4, §8.7): each bound enters exact arithmetic
//! through a logged `Rounding` and leaves it rounded outward (lower bound toward negative infinity,
//! upper toward positive), so the converted interval encloses the claim's. It records nothing and
//! the claim keeps its own unit (`INV-UNIT-2`); without `--card` nothing converts (`104`).
//!
//! `money show` is not wired: no claim representation `FMT-CLAIM-1` can store carries an exact
//! money amount (`INV-MONEY-1` forbids money through `f64`). Its row stays `proposed`.
//!
//! Each verb appends the ledger's trace events and one `claim_read_decision` line carrying ids,
//! digests and counts only.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use fdcare_claim::guards::guard_uu;
use fdcare_claim::{
    AbsenceClass, Additivity, AoaStatus, AssertionSource, Bound, Claim, ClaimDecodeError, Color,
    EpistemicStatus, EvidenceClass, ExtBy, ForecastLedger, IntervalKind, KnowledgeState, Producer,
    Representation, SensitivityTier, SupportUnit, TemporalSupport, UuTerm, WeightKind,
};
use fdcare_cli::verbs::{damerau_levenshtein, fdcare_cmd};
use fdcare_core::ids::{ClaimId, SubjectId, WorldRef};
use fdcare_core::money::{Rounding, RoundingAudit, RoundingRule};
use fdcare_core::refusal::CommandTemplate;
use fdcare_core::registry::{SourceRow, load_sources};
use fdcare_core::time::DcInstant;
use fdcare_core::units::constants::{ConstantRow, ConstantsRegistry, pinned_constants_registry};
use fdcare_core::units::{ExactQty, UnitRef, UnitRefusal};
use fdcare_ledger::claims::{ClaimLedgerView, ClaimReadError, m0_transform};
use fdcare_ledger::ledger::{LedgerRefusal, VecTraceSink};
use fdcare_ledger::tape::{Section10Lane, TapeRegistry};
use fdcare_runtime::filesystem::FilesystemStore;

use super::store_read::{ReadError, clock, read_store};
use super::{
    AnchorFreshness, AnchorHead, CliEnv, CliRegistries, CliResult, DeterminismClass,
    EnvelopeAnchor, EnvelopeBuilder, EnvelopeStatus, EnvelopeWorld, JsonObject, JsonValue,
    Locator, Milestone, NextAction, ParsedArgs, Path, RaiseContext, RefusalBasis, RefusalCode,
    VerbRow, build_refusal_cli_result, escape_json, format_trace, format_unix_utc, fs, parse_toml,
};

const EMBEDDED_SOURCES: &str = include_str!("../../../registries/sources.toml");
const MICROS_PER_SECOND: i64 = 1_000_000;
const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;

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

impl From<ReadError> for Refuse {
    fn from(ReadError(code, detail): ReadError) -> Self {
        Self::new(code, detail)
    }
}

fn ledger(e: LedgerRefusal) -> Refuse {
    let refuse = match e {
        LedgerRefusal::DigestMismatch { detail, .. } => Refuse::new(235, detail),
        other => Refuse::new(other.code(), other.to_string()),
    };
    refuse.fix(fdcare_cmd("ledger verify", Vec::new()))
}

struct Done {
    json: String,
    text: String,
    decision: String,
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
    let outcome = open(row, rest, parsed, env, &mut sink).and_then(|read| match row.id.as_str() {
        "verb-claim-show" => show(row, parsed, read),
        "verb-claim-why" => why(row, read),
        "verb-claim-trace" => trace(row, env, read),
        "verb-claim-absence" => absence(row, read, &mut sink),
        "verb-units-show" => units_show(row, read),
        "verb-units-map" => units_map(row, parsed, read),
        _ => time_show(row, read),
    });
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
            let context = |detail: String| {
                RaiseContext::new(
                    detail,
                    Locator::resource("claim", &row.name),
                    RefusalBasis::EpistemicRule {
                        rule: "plan-7.5".to_owned(),
                    },
                )
            };
            let refusal = RefusalCode::new(refuse.code)
                .and_then(|code| regs.catalog.raise(code, context(refuse.detail.clone())).ok())
                .unwrap_or_else(|| {
                    regs.catalog
                        .raise(
                            RefusalCode::new(238).expect("238 is a valid refusal code"),
                            context(format!(
                                "re-derivation refused FDCARE-REF-{:03}: {}",
                                refuse.code, refuse.detail
                            )),
                        )
                        .expect("238 ForgedComputedField is active at M0")
                });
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
            let decision = decision(
                &row.name,
                "refused",
                &[("code", format!("FDCARE-REF-{:03}", refuse.code))],
            );
            result.trace_event = format!("{}{trace_tail}\n{decision}", result.trace_event);
            result
        }
    }
}

/// One verified claim read at the partition's current closed anchor.
struct Read {
    world: WorldRef,
    store: FilesystemStore,
    view: ClaimLedgerView,
    claim: Claim,
    /// The decision instant: `--as-of` when given, else the CLI clock.
    at: DcInstant,
    at_explicit: bool,
    as_of: String,
}

fn open(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    env: &CliEnv,
    sink: &mut VecTraceSink,
) -> Result<Read, Refuse> {
    let verb = row.name.as_str();
    let world = parsed
        .bound_world
        .as_ref()
        .map(|bound| bound.world().clone())
        .ok_or_else(|| Refuse::new(345, format!("{verb} requires a bound world")))?;
    let placeholder = row.args.first().map_or("<id>", String::as_str);
    let raw = match rest {
        [one] => one.as_str(),
        [] => {
            return Err(Refuse::new(
                346,
                format!("missing {placeholder}; usage: `fdcare {verb} {placeholder} [--json]`"),
            )
            .fix(fdcare_cmd("robot-docs", vec!["schema".to_owned(), verb.to_owned()])));
        }
        _ => {
            return Err(Refuse::new(
                346,
                format!(
                    "unexpected extra arguments; usage: `fdcare {verb} {placeholder} [--json]`"
                ),
            )
            .fix(fdcare_cmd("robot-docs", vec!["schema".to_owned(), verb.to_owned()])));
        }
    };
    let (clock_now, clock_text) = clock(env)?;
    let (at, at_explicit, as_of) = match parsed.law_arg("--as-of") {
        None => (clock_now, false, clock_text),
        Some(text) => {
            let without = || fdcare_cmd(verb, vec![raw.to_owned()]);
            let secs: i64 = text.trim().parse().map_err(|_| {
                Refuse::new(346, "--as-of takes a unix-seconds instant, e.g. --as-of 8600000")
                    .fix(without())
            })?;
            let at = DcInstant::from_secs(secs).map_err(|_| {
                Refuse::new(346, "--as-of is outside the supported range").fix(without())
            })?;
            (at, true, format_unix_utc(secs))
        }
    };
    let (mut store, cells) = read_store(env, &world)?;
    let view = ClaimLedgerView::open(&mut store, world.kind(), &cells, sink).map_err(ledger)?;
    let id = resolve(&view, raw, verb)?;
    let claim = view.read(&store, id).map_err(|e| read_refusal(&e, id))?;
    if claim.world() != &world {
        return Err(Refuse::new(
            208,
            format!(
                "claim {} belongs to world {:?}:{}, not the bound world",
                id.as_digest(),
                claim.world().kind(),
                claim.world().instance().as_str()
            ),
        )
        .fix(fdcare_cmd("world show", Vec::new())));
    }
    Ok(Read {
        world,
        store,
        view,
        claim,
        at,
        at_explicit,
        as_of,
    })
}

/// Resolve a 64-hex claim id committed at the anchor, or refuse `346` naming the nearest one.
fn resolve(view: &ClaimLedgerView, raw: &str, verb: &str) -> Result<ClaimId, Refuse> {
    let parsed = fdcare_core::ids::Digest32::from_hex(raw.trim())
        .ok()
        .map(ClaimId::from_digest);
    if let Some(id) = parsed
        && view.record(id).is_some()
    {
        return Ok(id);
    }
    let committed: Vec<String> = view.ids().map(|id| id.as_digest().to_hex()).collect();
    let query = raw.trim().to_ascii_lowercase();
    let reason = match parsed {
        None => "argument is not a 64-hex claim id",
        Some(_) => "no claim with that id is committed at this anchor",
    };
    let near = committed
        .iter()
        .map(|c| (damerau_levenshtein(&query, c), c))
        .min_by_key(|&(distance, _)| distance)
        .map(|(_, c)| c.clone());
    Err(match near {
        Some(near) => Refuse::new(346, format!("{reason}; nearest committed claim: {near}"))
            .fix(fdcare_cmd(verb, vec![near.clone()]))
            .extra("nearest", JsonValue::Str(near)),
        None => Refuse::new(346, format!("{reason}; this partition commits no claims"))
            .fix(fdcare_cmd("ledger verify", vec!["--cell".to_owned(), "CELL-CLAIM".to_owned()])),
    })
}

fn read_refusal(e: &ClaimReadError, id: ClaimId) -> Refuse {
    let hex = id.as_digest().to_hex();
    let refuse = Refuse::new(e.code(), e.to_string());
    match e {
        ClaimReadError::Decode {
            error: ClaimDecodeError::Refused(r),
            ..
        } => refuse
            .fix(fdcare_cmd("cas get", vec![hex]))
            .extra(
                "rederivation",
                object(vec![
                    ("claim", JsonValue::Str(id.as_digest().to_hex())),
                    ("field", r.field().map_or(JsonValue::Null, |f| JsonValue::Str(f.to_owned()))),
                    ("code", JsonValue::Str(format!("FDCARE-REF-{:03}", r.code()))),
                ]),
            ),
        ClaimReadError::Decode { .. } | ClaimReadError::NotCommitted(_) => {
            refuse.fix(fdcare_cmd("cas get", vec![hex]))
        }
        ClaimReadError::Body { .. } => refuse.fix(fdcare_cmd(
            "ledger verify",
            vec!["--cell".to_owned(), "CELL-CLAIM".to_owned()],
        )),
    }
}

// ---------------------------------------------------------------------------------------------
// Rendering helpers. Counts and values travel as strings (`INV-ENV-2`); values always carry their
// unit, basis and vintage beside them (no naked numbers).
// ---------------------------------------------------------------------------------------------

fn s(v: impl Into<String>) -> JsonValue {
    JsonValue::Str(v.into())
}

fn int(v: u64) -> JsonValue {
    JsonValue::Str(v.to_string())
}

fn opt(v: Option<String>) -> JsonValue {
    v.map_or(JsonValue::Null, JsonValue::Str)
}

fn object(fields: Vec<(&str, JsonValue)>) -> JsonValue {
    let mut obj = JsonObject::new();
    for (k, v) in fields {
        obj.insert(k, v);
    }
    JsonValue::Object(obj)
}

fn utc(t: DcInstant) -> String {
    let us = t.as_micros();
    let base = format_unix_utc(us.div_euclid(MICROS_PER_SECOND));
    match us.rem_euclid(MICROS_PER_SECOND) {
        0 => base,
        frac => format!("{}.{frac:06}Z", base.trim_end_matches('Z')),
    }
}

fn hex(id: ClaimId) -> String {
    id.as_digest().to_hex()
}

fn evidence_str(e: EvidenceClass) -> String {
    match e {
        EvidenceClass::Measured => "Measured".to_owned(),
        EvidenceClass::Derived => "Derived".to_owned(),
        EvidenceClass::ModelledCalibrated => "ModelledCalibrated".to_owned(),
        EvidenceClass::ModelledUncalibrated => "ModelledUncalibrated".to_owned(),
        EvidenceClass::Elicited => "Elicited".to_owned(),
        EvidenceClass::Transferred { aoa } => format!("Transferred({})", aoa_str(aoa)),
        EvidenceClass::Assumed => "Assumed".to_owned(),
        EvidenceClass::Assertion { source } => format!(
            "Assertion({})",
            match source {
                AssertionSource::Agent => "agent",
                AssertionSource::Extraction => "extraction",
                AssertionSource::Issuer => "issuer",
                AssertionSource::Secondary => "secondary",
            }
        ),
    }
}

const fn color_str(c: Color) -> &'static str {
    match c {
        Color::Black => "Black",
        Color::Red => "Red",
        Color::Amber => "Amber",
        Color::Green => "Green",
    }
}

const fn state_str(k: KnowledgeState) -> &'static str {
    match k {
        KnowledgeState::Known => "known",
        KnowledgeState::Estimated => "estimated",
        KnowledgeState::Unknown => "unknown",
        KnowledgeState::Conflicted => "conflicted",
        KnowledgeState::Stale => "stale",
        KnowledgeState::NotObservable => "not_observable",
        KnowledgeState::Redacted => "redacted",
        KnowledgeState::Indeterminate => "indeterminate",
        KnowledgeState::NotApplicable => "not_applicable",
    }
}

const fn aoa_str(a: AoaStatus) -> &'static str {
    match a {
        AoaStatus::Inside => "inside",
        AoaStatus::Outside => "outside",
        AoaStatus::NotAssessed => "not_assessed",
    }
}

const fn absence_str(a: &AbsenceClass) -> &'static str {
    match a {
        AbsenceClass::A0NotLooked => "A0NotLooked",
        AbsenceClass::A1Insensitive { .. } => "A1Insensitive",
        AbsenceClass::A2SensitiveNoneFound { .. } => "A2SensitiveNoneFound",
        AbsenceClass::A3SubThreshold { .. } => "A3SubThreshold",
        AbsenceClass::A4UnrecordedEffort => "A4UnrecordedEffort",
    }
}

fn epistemic_str(e: &EpistemicStatus) -> &'static str {
    match e {
        EpistemicStatus::KnownKnown => "known_known",
        EpistemicStatus::KnownUnknown(_) => "known_unknown",
        EpistemicStatus::UnmodelledBudget => "unmodelled_budget",
    }
}

fn producer_str(p: &Producer) -> String {
    match p {
        Producer::Instrument(id) => format!("instrument:{}", id.as_str()),
        Producer::Register(r) => format!("register:{}", r.as_str()),
        Producer::Extraction { tool } => format!("extraction:{}", tool.as_str()),
        Producer::Agent { program, .. } => format!("agent:{program}"),
        Producer::Human { role } => format!("human:{}", role.as_str()),
        Producer::Harness => "harness".to_owned(),
        Producer::Public { source, vintage } => {
            format!("public:{}@{}", source.as_str(), vintage.as_str())
        }
    }
}

fn support_unit_str(u: &SupportUnit) -> String {
    match u {
        SupportUnit::NonSpatial => "non-spatial".to_owned(),
        other => format!("{other:?}"),
    }
}

fn temporal_str(t: &TemporalSupport) -> String {
    match t {
        TemporalSupport::Instant => "instant".to_owned(),
        TemporalSupport::Perpetual => "perpetual".to_owned(),
        TemporalSupport::Year(y) => format!("year {y}"),
        other => format!("{other:?}"),
    }
}

fn additivity_str(a: &Additivity) -> String {
    match a {
        Additivity::Extensive { by } => format!(
            "extensive by {}",
            match by {
                ExtBy::Count => "count",
                ExtBy::Money => "money",
                ExtBy::Duration => "duration",
            }
        ),
        Additivity::Intensive { weight } => format!(
            "intensive, weighted by {}",
            match weight {
                WeightKind::Deaths => "deaths",
                WeightKind::Cases => "cases",
                WeightKind::Population => "population",
                WeightKind::Money => "money",
                WeightKind::Time => "time",
            }
        ),
        Additivity::NonAdditive { rule: None } => "non-additive".to_owned(),
        Additivity::NonAdditive { rule: Some(rule) } => {
            format!("non-additive, mix rule {}", rule.as_str())
        }
        Additivity::Quantile => "quantile".to_owned(),
        Additivity::ExpectedCount => "expected count".to_owned(),
    }
}

fn bound_str(b: Bound) -> String {
    match b {
        Bound::Unbounded => "unbounded".to_owned(),
        Bound::Finite(v) => format!("{v}"),
    }
}

/// The representation as data and as a one-line range (`[lo, hi] unit (kind)`).
fn repr_json(r: &Representation, unit: &str) -> (JsonValue, String) {
    match r {
        Representation::Interval { lo, hi, kind } => {
            let kind = match kind {
                IntervalKind::Enclosure => "enclosure".to_owned(),
                IntervalKind::Manski => "manski".to_owned(),
                IntervalKind::Confidence { level_bps, .. } => format!("confidence {level_bps} bps"),
                IntervalKind::Credible { level_bps } => format!("credible {level_bps} bps"),
            };
            let range = format!("[{}, {}] {unit} ({kind})", bound_str(*lo), bound_str(*hi));
            (
                object(vec![
                    ("kind", s("interval")),
                    ("lo", s(bound_str(*lo))),
                    ("hi", s(bound_str(*hi))),
                    ("interval", s(kind)),
                    ("unit", s(unit)),
                ]),
                range,
            )
        }
        Representation::Quantiles(q) => {
            let points = q
                .iter()
                .map(|(bps, v)| object(vec![("q_bps", int(u64::from(*bps))), ("value", s(format!("{v}")))]))
                .collect();
            (
                object(vec![("kind", s("quantiles")), ("points", JsonValue::Array(points)), ("unit", s(unit))]),
                format!("{} quantiles in {unit}", q.len()),
            )
        }
        Representation::Category(code) => (
            object(vec![("kind", s("category")), ("scheme", s(code.scheme.clone())), ("code", s(code.code.clone()))]),
            format!("category {}:{}", code.scheme, code.code),
        ),
        Representation::Refused(r) => (
            object(vec![("kind", s("refused")), ("code", s(format!("FDCARE-REF-{:03}", r.code())))]),
            format!("refused FDCARE-REF-{:03}", r.code()),
        ),
        other => {
            let kind = match other {
                Representation::Closed(_) => "closed",
                Representation::Ensemble { .. } => "ensemble",
                Representation::Projected { .. } => "projected",
                _ => "requirement",
            };
            (object(vec![("kind", s(kind))]), kind.to_owned())
        }
    }
}

fn uu_json(uu: Option<&UuTerm>) -> (JsonValue, Option<String>) {
    match uu {
        None => (JsonValue::Null, None),
        Some(UuTerm::FlipMargin { margin_description }) => {
            (s("FlipMargin"), Some(margin_description.clone()))
        }
        Some(UuTerm::NotDecisionRelevant { justification }) => {
            (s("NotDecisionRelevant"), Some(justification.clone()))
        }
        Some(UuTerm::CatchAll { h0_bps, floor_bps }) => (
            s("CatchAll"),
            Some(format!("h0 {h0_bps} bps, floor {floor_bps} bps")),
        ),
        Some(UuTerm::ReferenceClass {
            refclass,
            epsilon_bps,
        }) => (
            s("ReferenceClass"),
            Some(format!("{} epsilon {epsilon_bps} bps", refclass.as_str())),
        ),
    }
}

/// This assesses only G-UU. Inspecting a committed claim neither selects
/// a decision registry nor turns the read verb into a decision boundary.
fn uu_assessment(c: &Claim, term: &JsonValue, detail: Option<&str>) -> (bool, JsonValue, String) {
    const POLICY: &str = "OPEN-CLAIM-2 (FlipMargin only)";
    let kind = term.as_str().unwrap_or("no term");
    let result = guard_uu(c, None);
    let mut fields = vec![
        ("policy", s(POLICY)),
        ("term", s(kind)),
        ("decision_registry", JsonValue::Null),
    ];
    let mut line = format!("G-UU · {POLICY} · {kind}");
    if let Err(e) = &result {
        fields.extend([
            ("code", s(format!("FDCARE-REF-{}", e.code()))),
            ("exit", int(u64::from(e.exit_code()))),
            ("reason", s(e.detail())),
            ("fix", s(e.fix())),
        ]);
        let _ = write!(
            line,
            " · not decision-facing (FDCARE-REF-{}, exit {}) · {} · {}",
            e.code(),
            e.exit_code(),
            e.detail(),
            e.fix()
        );
    } else {
        line.push_str(" · decision-facing under G-UU");
    }
    if let Some(value) = detail {
        let _ = write!(line, "\nuu evidence {value:?}");
    }
    (result.is_ok(), object(fields), line)
}

fn validity_json(c: &Claim) -> JsonValue {
    let v = c.validity();
    object(vec![
        ("valid_from", s(utc(v.valid_from))),
        ("valid_to", s(utc(v.valid_to))),
        ("aoa", s(aoa_str(v.aoa))),
        ("domain_tag", s(v.domain_tag.clone())),
    ])
}

fn qty_json(c: &Claim) -> JsonValue {
    let q = c.qty();
    object(vec![
        ("quantity", s(q.quantity.clone())),
        ("unit", s(q.unit.clone())),
        ("basis", s(q.basis.clone())),
        ("vintage", s(q.vintage.clone())),
        ("pop_vintage", opt(q.pop_vintage.clone())),
    ])
}

/// The subject as kind plus digest for a manifest; other subject kinds print their kind only, so
/// no case or party identifier reaches the envelope.
fn subject_str(c: &Claim) -> String {
    match c.subject() {
        SubjectId::Manifest(d) => format!("manifest:{}", d.to_hex()),
        other => format!("{:?}", other.kind()),
    }
}

/// The §10.4 lane a seeded claim's validity domain names, if any.
fn lane_of(c: &Claim) -> Option<Section10Lane> {
    Section10Lane::from_slug(&c.validity().domain_tag)
}

fn ok_envelope(row: &VerbRow, read: &Read) -> EnvelopeBuilder {
    let heads = read
        .view
        .anchor()
        .0
        .iter()
        .map(|(cell, seq, digest)| AnchorHead {
            cell: cell.canonical_id().to_owned(),
            seq: *seq,
            digest: digest.to_hex(),
        })
        .collect();
    EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .world(EnvelopeWorld {
            kind: read.world.kind(),
            instance: read.world.instance().as_str().to_owned(),
            tenant: Some(read.store.identity().tenant().as_str().to_owned()),
        })
        .anchor(EnvelopeAnchor {
            heads,
            as_of: Some(read.as_of.clone()),
            freshness: AnchorFreshness::Current,
        })
        .data_extension("claim", s(hex(read.claim.id())))
        // Fold the verified claim into `data.claims[]` and the epistemic summary. These claims carry
        // no forecast, so an empty ledger is exact: calibration is `Uncalibrated`.
        .add_kernel_claim(&read.claim, &ForecastLedger::new())
}

fn seal(builder: EnvelopeBuilder) -> Result<String, Refuse> {
    let envelope = builder
        .seal(DeterminismClass::Exact)
        .build()
        .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    Ok(format!("{}\n", envelope.to_canonical_json()))
}

fn decision(verb: &str, outcome: &str, fields: &[(&str, String)]) -> String {
    let mut line = format!(
        "{{\"event\":\"claim_read_decision\",\"verb\":\"{}\",\"decision\":\"{}\"",
        escape_json(verb),
        escape_json(outcome)
    );
    for (key, value) in fields {
        let _ = write!(line, ",\"{}\":\"{}\"", escape_json(key), escape_json(value));
    }
    line.push('}');
    line
}

fn action(verb: &str, argv: Vec<String>, why: impl Into<String>) -> NextAction {
    NextAction {
        command: fdcare_cmd(verb, argv),
        why: why.into(),
        requires: "none".to_owned(),
    }
}

// ---------------------------------------------------------------------------------------------
// claim show
// ---------------------------------------------------------------------------------------------

fn show(row: &VerbRow, parsed: &ParsedArgs, read: Read) -> Result<Done, Refuse> {
    let c = &read.claim;
    let id = hex(c.id());
    if read.at_explicit {
        // INV-TIME-2 first: a claim not yet available at T cannot enter a decision cut at T.
        if let Err(e) = c.time().check_available_as_of(read.at) {
            return Err(Refuse::new(108, e.to_string())
                .fix(fdcare_cmd(&row.name, vec![id.clone(), "--as-of".to_owned(), (c.time().available.as_micros().div_euclid(MICROS_PER_SECOND)).to_string()])));
        }
        if !c.validity().contains(read.at) {
            let v = c.validity();
            let edge = if read.at < v.valid_from { "valid_from" } else { "valid_to" };
            return Err(Refuse::new(
                200,
                format!(
                    "claim {id} has no claim in domain at {}: outside its validity box \
                     [{}, {}]; the {edge} edge is the boundary",
                    utc(read.at),
                    utc(v.valid_from),
                    utc(v.valid_to)
                ),
            )
            .fix(fdcare_cmd("claim why", vec![id]))
            .extra("validity", validity_json(c)));
        }
    }
    let unit = c.qty().unit.clone();
    let (repr, range) = repr_json(c.repr(), &unit);
    let (uu_kind, uu_text) = uu_json(c.uu());
    if parsed.read_options.contains_key("--card") {
        return Err(Refuse::new(346, "claim show --card is a switch and takes no value")
            .fix(fdcare_cmd(&row.name, vec![id, "--card".to_owned()])));
    }
    let card = parsed.passed_flags.iter().any(|f| f == "--card");
    let t = c.time();
    let conf = c.confidentiality();
    let mut builder = ok_envelope(row, &read)
        .data_extension("measurand", s(c.measurand().as_str()))
        .data_extension("family", s(c.family().kind().as_str()))
        .data_extension("subject", s(subject_str(c)))
        .data_extension("qty", qty_json(c))
        .data_extension(
            "support",
            object(vec![
                ("unit", s(support_unit_str(&c.support().unit))),
                ("time", s(temporal_str(&c.support().time))),
            ]),
        )
        .data_extension("additivity", s(additivity_str(c.additivity())))
        .data_extension("repr", repr)
        .data_extension("epistemic", s(epistemic_str(c.epistemic())))
        .data_extension("evidence", s(evidence_str(c.evidence())))
        .data_extension("color", s(color_str(c.color())))
        .data_extension("state", s(state_str(c.state())))
        .data_extension("absence", c.absence().map_or(JsonValue::Null, |a| s(absence_str(a))))
        .data_extension("uu", uu_kind.clone())
        .data_extension("validity", validity_json(c))
        .data_extension(
            "time",
            object(vec![
                ("valid_lo", s(utc(*t.valid.lo()))),
                ("valid_hi", s(utc(*t.valid.hi()))),
                ("available", s(utc(t.available))),
                ("vintage", opt(t.vintage.as_ref().map(|v| v.as_str().to_owned()))),
            ]),
        )
        .data_extension(
            "provenance",
            object(vec![
                ("transform", s(c.provenance().transform.clone())),
                ("parents", int(c.provenance().parent_ids.len() as u64)),
                ("doc_refs", int(c.provenance().doc_refs.len() as u64)),
                ("producer", s(producer_str(c.producer()))),
            ]),
        )
        .data_extension(
            "confidentiality",
            object(vec![
                ("sensitivity", s(sensitivity_str(conf.sensitivity))),
                ("tenants", int(conf.tenants.len() as u64)),
                ("walls", int(conf.walls.len() as u64)),
                ("obligations", int(conf.rights.obligations.len() as u64)),
            ]),
        )
        .data_extension("determinism", s(c.determinism().as_str()))
        .data_extension(
            "as_of",
            if read.at_explicit {
                object(vec![
                    ("at", s(utc(read.at))),
                    ("available", JsonValue::Bool(true)),
                    ("in_validity", JsonValue::Bool(true)),
                ])
            } else {
                JsonValue::Null
            },
        )
        .add_next_action(action(
            "claim why",
            vec![id.clone()],
            "the rule that set the class, colour and state, and what would change them",
        ));
    if let Some(text) = &uu_text {
        builder = builder.untrusted_text("uu_text", text.clone());
    }
    let mut text = format!(
        "claim {id}\n{} = {range}\nqty {} {} basis {} vintage {}\nclass {}  colour {}  state {}\n",
        c.measurand().as_str(),
        c.qty().quantity,
        c.qty().unit,
        c.qty().basis,
        c.qty().vintage,
        evidence_str(c.evidence()),
        color_str(c.color()),
        state_str(c.state()),
    );
    if card {
        let (admitted, guard, explanation) = uu_assessment(c, &uu_kind, uu_text.as_deref());
        builder = builder.data_extension(
            "card",
            object(vec![
                ("range", s(range.clone())),
                ("class", s(evidence_str(c.evidence()))),
                ("color", s(color_str(c.color()))),
                ("state", s(state_str(c.state()))),
                ("flip_margin", if matches!(c.uu(), Some(UuTerm::FlipMargin { .. })) {
                    s("x-fdcare-untrusted/uu_text")
                } else {
                    JsonValue::Null
                }),
                ("decision_facing", JsonValue::Bool(admitted)),
                ("decision_guard", guard),
            ]),
        );
        let _ = writeln!(
            text,
            "card: {range} · {}\n{explanation}",
            evidence_str(c.evidence()),
        );
    }
    let json = seal(builder)?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "verified",
            &[
                ("claim", id),
                ("evidence", evidence_str(c.evidence())),
                ("color", color_str(c.color()).to_owned()),
                ("state", state_str(c.state()).to_owned()),
            ],
        ),
    })
}

const fn sensitivity_str(t: SensitivityTier) -> &'static str {
    match t {
        SensitivityTier::Public => "public",
        SensitivityTier::Internal => "internal",
        SensitivityTier::Tenant => "tenant",
        SensitivityTier::DecedentRestricted => "decedent_restricted",
    }
}

// ---------------------------------------------------------------------------------------------
// claim why
// ---------------------------------------------------------------------------------------------

fn parents(read: &Read) -> Result<Vec<Claim>, Refuse> {
    read.claim
        .provenance()
        .parent_ids
        .iter()
        .map(|p| read.view.read(&read.store, *p).map_err(|e| read_refusal(&e, *p)))
        .collect()
}

fn hi_value(c: &Claim) -> Option<f64> {
    match c.repr() {
        Representation::Interval {
            hi: Bound::Finite(v),
            ..
        } => Some(*v),
        _ => None,
    }
}

fn brief(c: &Claim) -> JsonValue {
    object(vec![
        ("id", s(hex(c.id()))),
        ("measurand", s(c.measurand().as_str())),
        ("evidence", s(evidence_str(c.evidence()))),
        ("color", s(color_str(c.color()))),
        ("state", s(state_str(c.state()))),
        ("domain_tag", s(c.validity().domain_tag.clone())),
    ])
}

/// `tape show --source <slug>` for the lane a claim is about: the evidence that would move it.
fn lane_action(c: &Claim, why: String) -> Option<NextAction> {
    lane_of(c).map(|lane| {
        action(
            "tape show",
            vec!["--source".to_owned(), lane.source_slug().to_owned()],
            why,
        )
    })
}

fn why(row: &VerbRow, read: Read) -> Result<Done, Refuse> {
    let c = &read.claim;
    let id = hex(c.id());
    let parents = parents(&read)?;
    let intrinsic = Color::derive_intrinsic(c.evidence(), c.state(), c.repr(), c.family());
    let (class_rule, colour_rule, state_rule, weakest, sets_value) = if parents.is_empty() {
        let recorded = &c.time().recorded;
        (
            object(vec![
                ("rule", s("ADR-CLAIM-05: leaf class from the verified producer and source kind")),
                ("producer", s(producer_str(c.producer()))),
                ("source_kind", s("AuthenticatedRegisterLog")),
                ("verified_by", s("the producer cell's chain and MAC'd head at this anchor")),
                ("result", s(evidence_str(c.evidence()))),
            ]),
            object(vec![
                ("rule", s("NL-1: intrinsic colour from class, state and representation")),
                ("intrinsic", s(color_str(intrinsic))),
                ("result", s(color_str(c.color()))),
            ]),
            match c.absence() {
                Some(a) => object(vec![
                    ("rule", s("NL-11: the absence class sets a none-found claim's state")),
                    ("absence", s(absence_str(a))),
                    ("result", s(state_str(c.state()))),
                ]),
                None => object(vec![
                    ("rule", s("leaf state from representation, epistemic status and AOA")),
                    ("repr", s(repr_json(c.repr(), &c.qty().unit).1)),
                    ("epistemic", s(epistemic_str(c.epistemic()))),
                    ("aoa", s(aoa_str(c.validity().aoa))),
                    ("result", s(state_str(c.state()))),
                ]),
            },
            object(vec![
                ("register", s(recorded.cell_id.clone())),
                ("seq", int(recorded.seq)),
                ("recorded_at", s(utc(recorded.recorded_at))),
            ]),
            JsonValue::Null,
        )
    } else {
        let meet = parents
            .iter()
            .map(Claim::evidence)
            .reduce(EvidenceClass::meet)
            .expect("derived claims have parents");
        let colour_meet = parents
            .iter()
            .map(Claim::color)
            .reduce(Color::meet)
            .expect("derived claims have parents");
        let cap = m0_transform(&c.provenance().transform)
            .and_then(|spec| spec.transform_evidence_cap)
            .map(evidence_str);
        let weakest = parents
            .iter()
            .min_by_key(|p| (p.color(), p.evidence().rank(), state_rank(p.state())))
            .expect("derived claims have parents");
        let sets_value = parents
            .iter()
            .filter(|p| hi_value(p).is_some() && hi_value(p) == hi_value(c))
            .min_by_key(|p| p.id())
            .map_or(JsonValue::Null, brief);
        (
            object(vec![
                ("rule", s("NL-2: the weakest parent class, met with Derived and the transform cap")),
                ("parents_meet", s(evidence_str(meet))),
                ("transform", s(c.provenance().transform.clone())),
                ("transform_cap", opt(cap)),
                ("result", s(evidence_str(c.evidence()))),
            ]),
            object(vec![
                ("rule", s("NL-1: the meet of parent colours and the intrinsic colour")),
                ("parents_meet", s(color_str(colour_meet))),
                ("intrinsic", s(color_str(intrinsic))),
                ("result", s(color_str(c.color()))),
            ]),
            object(vec![
                ("rule", s("NL-5: parent states conjoin and never upgrade")),
                (
                    "parents",
                    JsonValue::Array(parents.iter().map(|p| s(state_str(p.state()))).collect()),
                ),
                ("result", s(state_str(c.state()))),
            ]),
            brief(weakest),
            sets_value,
        )
    };
    let (uu_kind, uu_text) = uu_json(c.uu());
    let (admitted, guard, explanation) = uu_assessment(c, &uu_kind, uu_text.as_deref());
    let mut builder = ok_envelope(row, &read)
        .data_extension("evidence", s(evidence_str(c.evidence())))
        .data_extension("color", s(color_str(c.color())))
        .data_extension("state", s(state_str(c.state())))
        .data_extension("class_rule", class_rule)
        .data_extension("colour_rule", colour_rule)
        .data_extension("state_rule", state_rule)
        .data_extension("weakest_input", weakest)
        .data_extension("sets_value", sets_value)
        .data_extension("uu", uu_kind)
        .data_extension("decision_facing", JsonValue::Bool(admitted))
        .data_extension("validity_edge", validity_json(c));
    // The frozen positive envelope already names FlipMargin and its evidence.
    if !admitted {
        builder = builder.data_extension("decision_guard", guard);
    }
    if let Some(text) = &uu_text {
        builder = builder.untrusted_text("uu_text", text.clone());
    }
    // The cheapest moves that would change the claim, most specific first.
    let mut actions = Vec::new();
    if c.absence().is_some() {
        actions.push(action(
            "claim absence",
            vec![id.clone()],
            "extent, q_min and decay: a new capture in the probed extent ends this none-found",
        ));
    }
    let mover = parents
        .iter()
        .filter(|p| hi_value(p).is_some() && hi_value(p) == hi_value(c))
        .min_by_key(|p| p.id())
        .unwrap_or(c);
    if let Some(a) = lane_action(
        mover,
        format!(
            "a newer capture of lane {} is the cheapest evidence that changes this claim",
            mover.validity().domain_tag
        ),
    ) {
        actions.push(a);
    }
    actions.push(action(
        "claim trace",
        vec![id.clone()],
        "the sources and parents behind the class and colour",
    ));
    for a in actions {
        builder = builder.add_next_action(a);
    }
    let json = seal(builder)?;
    let text = format!(
        "claim {id}\nclass {} · colour {} · state {}\nvalid {} .. {} ({})\n{explanation}\n",
        evidence_str(c.evidence()),
        color_str(c.color()),
        state_str(c.state()),
        utc(c.validity().valid_from),
        utc(c.validity().valid_to),
        aoa_str(c.validity().aoa),
    );
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "explained",
            &[("claim", id), ("parents", parents.len().to_string())],
        ),
    })
}

const fn state_rank(k: KnowledgeState) -> u8 {
    match k {
        KnowledgeState::Known | KnowledgeState::NotApplicable => 3,
        KnowledgeState::Estimated => 2,
        KnowledgeState::Stale | KnowledgeState::Unknown | KnowledgeState::NotObservable => 1,
        KnowledgeState::Conflicted | KnowledgeState::Redacted | KnowledgeState::Indeterminate => 0,
    }
}

// ---------------------------------------------------------------------------------------------
// claim trace
// ---------------------------------------------------------------------------------------------

fn sources_registry(env: &CliEnv) -> BTreeMap<String, SourceRow> {
    let from_dir = env
        .get("FDCARE_REGISTRIES_DIR")
        .and_then(|dir| fs::read_to_string(Path::new(dir).join("sources.toml")).ok());
    let raw = from_dir.as_deref().unwrap_or(EMBEDDED_SOURCES);
    parse_toml(raw)
        .ok()
        .and_then(|doc| load_sources(&doc, Milestone::M0).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|row| (row.id.clone(), row))
        .collect()
}

fn trace(row: &VerbRow, env: &CliEnv, read: Read) -> Result<Done, Refuse> {
    let root = read.claim.id();
    let registry = sources_registry(env);
    let mut nodes = Vec::new();
    let mut sources = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut queue = vec![(read.claim.clone(), 0u64)];
    let mut text = format!("claim {}\n", hex(root));
    while let Some((c, depth)) = queue.pop() {
        if !seen.insert(c.id()) {
            continue;
        }
        let record = read.view.record(c.id());
        let deps = record.map_or_else(Vec::new, |r| {
            r.deps
                .iter()
                .map(|(cell, seq)| s(format!("{}#{seq}", cell.canonical_id())))
                .collect()
        });
        for doc in &c.provenance().doc_refs {
            sources.entry((doc.source.as_str().to_owned(), doc.doc_id.clone())).or_insert_with(|| {
                let reg = registry.get(doc.source.as_str());
                object(vec![
                    ("source", s(doc.source.as_str())),
                    ("name", opt(reg.map(|r| r.name.clone()))),
                    ("publisher", opt(reg.map(|r| r.publisher.clone()))),
                    ("tier", opt(reg.map(|r| r.tier.clone()))),
                    ("disposition", opt(reg.map(|r| r.disposition.clone()))),
                    ("doc_id", s(doc.doc_id.clone())),
                    ("digest", s(doc.digest.to_hex())),
                    ("as_of", s(doc.as_of.to_string())),
                    ("licence_lane", s(doc.lane.as_str())),
                ])
            });
        }
        let _ = writeln!(
            text,
            "{}{} {} {} {} via {}",
            "  ".repeat(usize::try_from(depth).unwrap_or(0)),
            hex(c.id()),
            c.measurand().as_str(),
            evidence_str(c.evidence()),
            color_str(c.color()),
            c.provenance().transform
        );
        nodes.push(object(vec![
            ("id", s(hex(c.id()))),
            ("depth", int(depth)),
            ("measurand", s(c.measurand().as_str())),
            ("evidence", s(evidence_str(c.evidence()))),
            ("color", s(color_str(c.color()))),
            ("state", s(state_str(c.state()))),
            ("transform", s(c.provenance().transform.clone())),
            ("producer", s(producer_str(c.producer()))),
            (
                "input_set",
                opt(c.provenance().input_set_digest.map(|d| d.to_hex())),
            ),
            (
                "parents",
                JsonValue::Array(c.provenance().parent_ids.iter().map(|p| s(hex(*p))).collect()),
            ),
            (
                "sources",
                JsonValue::Array(
                    c.provenance()
                        .doc_refs
                        .iter()
                        .map(|d| s(d.source.as_str()))
                        .collect(),
                ),
            ),
            (
                "record",
                record.map_or(JsonValue::Null, |r| s(format!("CELL-CLAIM#{}", r.seq))),
            ),
            ("record_deps", JsonValue::Array(deps)),
        ]));
        for p in c.provenance().parent_ids.iter().rev() {
            let parent = read.view.read(&read.store, *p).map_err(|e| read_refusal(&e, *p))?;
            queue.push((parent, depth + 1));
        }
    }
    let direct: Vec<JsonValue> = read
        .claim
        .provenance()
        .parent_ids
        .iter()
        .map(|p| s(hex(*p)))
        .collect();
    let source_count = sources.len();
    let json = seal(
        ok_envelope(row, &read)
            .data_extension("parents", JsonValue::Array(direct))
            .data_extension("sources", JsonValue::Array(sources.into_values().collect()))
            .data_extension("dag", JsonValue::Array(nodes))
            .add_next_action(action(
                "claim why",
                vec![hex(root)],
                "which input set the class and colour",
            )),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &row.name,
            "traced",
            &[
                ("claim", hex(root)),
                ("nodes", seen.len().to_string()),
                ("sources", source_count.to_string()),
            ],
        ),
    })
}

// ---------------------------------------------------------------------------------------------
// claim absence
// ---------------------------------------------------------------------------------------------

fn absence(row: &VerbRow, mut read: Read, sink: &mut VecTraceSink) -> Result<Done, Refuse> {
    let id = hex(read.claim.id());
    let Some(class) = read.claim.absence().cloned() else {
        return Err(Refuse::new(
            209,
            format!(
                "claim {id} carries no AbsenceClass: it is not a none-found statement and never \
                 enters likelihood as absence"
            ),
        )
        .fix(fdcare_cmd("claim why", vec![id])));
    };
    // Recount register events in the probed extent since the probe, at this anchor.
    let lane = lane_of(&read.claim);
    let observed = match &class {
        AbsenceClass::A2SensitiveNoneFound { observed_at, .. } => Some(*observed_at),
        _ => None,
    };
    let recount = match (lane, observed) {
        (Some(lane), Some(observed_at)) => {
            let anchor = read.view.anchor().clone();
            let tape =
                TapeRegistry::open_at_anchor(&mut read.store, read.world.kind(), &anchor, sink)
                    .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
            let since = tape
                .tape_show(&lane.lane_id())
                .into_iter()
                .filter(|e| e.entry.captured > observed_at)
                .count();
            Some(u32::try_from(since).unwrap_or(u32::MAX))
        }
        _ => None,
    };
    let effective_input = match (&class, recount) {
        (AbsenceClass::A2SensitiveNoneFound {
            q_bps,
            q_min_bps,
            observed_at,
            decay_days,
            register_events_since,
            within_extent,
        }, Some(n)) => AbsenceClass::A2SensitiveNoneFound {
            q_bps: *q_bps,
            q_min_bps: *q_min_bps,
            observed_at: *observed_at,
            decay_days: *decay_days,
            register_events_since: (*register_events_since).max(n),
            within_extent: *within_extent,
        },
        _ => class.clone(),
    };
    let at = read.at;
    let effective = effective_input.effective_at(at);
    let update = effective_input.check_negative_likelihood_update(at);
    let mut fields = vec![
        ("class", s(absence_str(&class))),
        ("evaluated_at", s(utc(at))),
        ("evaluated_with", s(if read.at_explicit { "--as-of" } else { "clock" })),
        ("effective_class", s(absence_str(&effective))),
        ("state_at", s(state_str(effective_input.derived_knowledge_state(at)))),
        (
            "negative_update",
            match &update {
                Ok(q) => object(vec![("admitted", JsonValue::Bool(true)), ("q_bps", int(u64::from(*q)))]),
                Err(r) => object(vec![
                    ("admitted", JsonValue::Bool(false)),
                    ("refusal", s(format!("FDCARE-REF-{:03}", r.code()))),
                    ("detail", s(r.detail())),
                ]),
            },
        ),
    ];
    if let AbsenceClass::A2SensitiveNoneFound {
        q_bps,
        q_min_bps,
        observed_at,
        decay_days,
        register_events_since,
        within_extent,
    } = &class
    {
        let decays_at = DcInstant::from_micros(
            observed_at
                .as_micros()
                .saturating_add(i64::from(*decay_days).saturating_mul(MICROS_PER_DAY)),
        );
        let t = read.claim.time();
        fields.extend([
            (
                "extent",
                object(vec![
                    ("within_extent", JsonValue::Bool(*within_extent)),
                    ("subject", s(subject_str(&read.claim))),
                    ("lane", s(read.claim.validity().domain_tag.clone())),
                    ("window_lo", s(utc(*t.valid.lo()))),
                    ("window_hi", s(utc(*t.valid.hi()))),
                    ("register", s(producer_str(read.claim.producer()))),
                ]),
            ),
            ("q_bps", int(u64::from(*q_bps))),
            ("q_min_bps", int(u64::from(*q_min_bps))),
            (
                "decay",
                object(vec![
                    ("observed_at", s(utc(*observed_at))),
                    ("decay_days", int(u64::from(*decay_days))),
                    ("decays_at", s(utc(decays_at))),
                    ("register_events_since_stored", int(u64::from(*register_events_since))),
                    (
                        "register_events_since_recounted",
                        recount.map_or(JsonValue::Null, |n| int(u64::from(n))),
                    ),
                    ("decayed", JsonValue::Bool(effective_input.is_a2_decayed(at))),
                ]),
            ),
        ]);
    }
    let mut builder = ok_envelope(row, &read);
    for (k, v) in fields {
        builder = builder.data_extension(k, v);
    }
    if let Some(a) = lane_action(
        &read.claim,
        format!(
            "a capture of lane {} after the probe would decay this none-found to A1",
            read.claim.validity().domain_tag
        ),
    ) {
        builder = builder.add_next_action(a);
    }
    let json = seal(builder)?;
    Ok(Done {
        json,
        text: format!(
            "claim {id}\nabsence {} → {} at {}\nnegative update {}\n",
            absence_str(&class),
            absence_str(&effective),
            utc(at),
            if update.is_ok() { "admitted" } else { "refused (209)" }
        ),
        decision: decision(
            &row.name,
            "explained",
            &[
                ("claim", id),
                ("class", absence_str(&class).to_owned()),
                ("effective", absence_str(&effective).to_owned()),
            ],
        ),
    })
}

// ---------------------------------------------------------------------------------------------
// units show, time show
// ---------------------------------------------------------------------------------------------

fn units_show(row: &VerbRow, read: Read) -> Result<Done, Refuse> {
    let c = &read.claim;
    let q = c.qty();
    let conversions: Vec<JsonValue> = pinned_constants_registry()
        .map(|reg| {
            reg.rows
                .iter()
                .filter(|r| r.from_unit == q.unit && r.is_admitted_for_conversion())
                .map(|r| {
                    object(vec![
                        ("constant", s(r.id.clone())),
                        ("to_unit", s(r.to_unit.clone())),
                        ("formula", s(r.exact_formula.clone())),
                    ])
                })
                .collect()
        })
        .unwrap_or_default();
    let kind = format!(
        "{}[{}] basis {} vintage {}{}",
        q.quantity,
        q.unit,
        q.basis,
        q.vintage,
        q.pop_vintage
            .as_ref()
            .map_or_else(String::new, |p| format!(" pop-vintage {p}"))
    );
    let converts = !conversions.is_empty();
    let json = seal(
        ok_envelope(row, &read)
            .data_extension("qty", qty_json(c))
            .data_extension("quantity_kind", s(kind.clone()))
            .data_extension("additivity", s(additivity_str(c.additivity())))
            .data_extension(
                "support",
                object(vec![
                    ("unit", s(support_unit_str(&c.support().unit))),
                    ("time", s(temporal_str(&c.support().time))),
                ]),
            )
            .data_extension("registered_conversions", JsonValue::Array(conversions))
            .data_extension(
                "conversion_note",
                s(if converts {
                    "only the listed definitional constants convert this unit (INV-UNIT-2)"
                } else {
                    "no registered constant or card converts this unit; nothing converts silently (INV-UNIT-2)"
                }),
            )
            .add_next_action(action(
                "claim show",
                vec![hex(c.id())],
                "the value this quantity kind qualifies",
            )),
    )?;
    Ok(Done {
        json,
        text: format!("claim {}\n{kind}\n{}\n", hex(c.id()), additivity_str(c.additivity())),
        decision: decision(
            &row.name,
            "described",
            &[("claim", hex(c.id())), ("unit", q.unit.clone())],
        ),
    })
}

// ---------------------------------------------------------------------------------------------
// units map
// ---------------------------------------------------------------------------------------------

/// Decimal places a bound keeps on entering exact arithmetic and after conversion.
const MAP_SCALE: u8 = 6;

/// One finite bound: the claim's value as it entered exact arithmetic, the converted value, and
/// the two logged roundings that produced them.
struct MappedBound {
    entered: ExactQty,
    converted: ExactQty,
    audits: [RoundingAudit; 2],
}

/// A claim's interval converted through one card.
struct Mapped<'a> {
    card: &'a ConstantRow,
    /// `true` when the claim's unit is the card's `from_unit`.
    forward: bool,
    to: UnitRef,
    lo: Option<MappedBound>,
    hi: Option<MappedBound>,
}

fn unit_refusal(e: &UnitRefusal) -> Refuse {
    let refuse = Refuse::new(e.code(), e.to_string());
    if e.code() == 104 {
        refuse.fix(fdcare_cmd("units cards", Vec::new()))
    } else {
        refuse
    }
}

/// Convert one finite bound, rounding toward `rule` both on entry and after conversion.
fn map_bound(
    registry: &ConstantsRegistry,
    value: f64,
    from: &UnitRef,
    to: &UnitRef,
    rule: RoundingRule,
    side: &str,
) -> Result<MappedBound, UnitRefusal> {
    let enter = Rounding::new(rule, MAP_SCALE, &format!("units-map.{side}.enter"))?;
    let (entered, entry) = ExactQty::from_f64_with_rounding(value, from.clone(), &enter)?;
    let convert = Rounding::new(rule, MAP_SCALE, &format!("units-map.{side}.convert"))?;
    let (converted, conversion) = registry.convert_definitional(&entered, to, &convert)?;
    Ok(MappedBound {
        entered,
        converted,
        audits: [entry, conversion],
    })
}

/// Convert an interval value in `unit` through the card `card_id`, in whichever direction the
/// card connects `unit`. Every registered definitional card is increasing, so the lower bound
/// stays the lower bound: it is rounded toward negative infinity and the upper toward positive.
fn map_interval<'a>(
    registry: &'a ConstantsRegistry,
    card_id: &str,
    claim: &str,
    unit: &str,
    repr: &Representation,
) -> Result<Mapped<'a>, Refuse> {
    let card_id = card_id.trim();
    let Some(card) = registry.get(card_id) else {
        let query = card_id.to_ascii_uppercase();
        let near = registry
            .rows
            .iter()
            .map(|row| (damerau_levenshtein(&query, &row.id), row.id.as_str()))
            .min_by_key(|&(distance, _)| distance)
            .map(|(_, id)| id.to_owned());
        let refuse = Refuse::new(346, format!("no registered card has id {card_id:?}"));
        return Err(match near {
            Some(near) => refuse
                .fix(fdcare_cmd(
                    "units map",
                    vec![
                        claim.to_owned(),
                        "--card".to_owned(),
                        near.clone(),
                        "--dry-run".to_owned(),
                    ],
                ))
                .extra("nearest", JsonValue::Str(near)),
            None => refuse.fix(fdcare_cmd("units cards", Vec::new())),
        });
    };
    let forward = card.from_unit == unit;
    if !forward && card.to_unit != unit {
        return Err(Refuse::new(
            104,
            format!(
                "card {} converts {} and {}, not this claim's {unit}",
                card.id, card.from_unit, card.to_unit
            ),
        )
        .fix(fdcare_cmd("units cards", Vec::new())));
    }
    let Representation::Interval { lo, hi, .. } = repr else {
        let (_, kind) = repr_json(repr, unit);
        return Err(Refuse::new(
            104,
            format!("units map converts an interval value; this claim's value is {kind}"),
        )
        .fix(fdcare_cmd("units cards", Vec::new())));
    };
    let target = if forward {
        &card.to_unit
    } else {
        &card.from_unit
    };
    let from = UnitRef::new(unit, 0).map_err(|e| unit_refusal(&e))?;
    let to = UnitRef::new(target, 0).map_err(|e| unit_refusal(&e))?;
    let bound = |b: &Bound, rule: RoundingRule, side: &str| match *b {
        Bound::Unbounded => Ok(None),
        Bound::Finite(v) => map_bound(registry, v, &from, &to, rule, side)
            .map(Some)
            .map_err(|e| unit_refusal(&e)),
    };
    Ok(Mapped {
        card,
        forward,
        lo: bound(lo, RoundingRule::Floor, "lo")?,
        hi: bound(hi, RoundingRule::Ceiling, "hi")?,
        to,
    })
}

fn mapped_str(b: Option<&MappedBound>, converted: bool) -> String {
    b.map_or_else(
        || "unbounded".to_owned(),
        |b| {
            if converted {
                b.converted.to_decimal_string()
            } else {
                b.entered.to_decimal_string()
            }
        },
    )
}

fn units_map(row: &VerbRow, parsed: &ParsedArgs, read: Read) -> Result<Done, Refuse> {
    let c = &read.claim;
    let id = hex(c.id());
    let unit = c.qty().unit.clone();
    let Some(card_id) = parsed.read_options.get("--card") else {
        return Err(Refuse::new(
            104,
            "units map converts only through a registered card named with --card; nothing converts without one",
        )
        .fix(fdcare_cmd("units cards", Vec::new())));
    };
    let registry = pinned_constants_registry().map_err(|e| unit_refusal(&e))?;
    let mapped = map_interval(registry, card_id, &id, &unit, c.repr())?;
    if !parsed.passed_flags.iter().any(|f| f == "--dry-run") {
        return Err(Refuse::new(
            346,
            "units map only previews a conversion and records nothing; run it with --dry-run",
        )
        .fix(fdcare_cmd(
            "units map",
            vec![
                id,
                "--card".to_owned(),
                mapped.card.id.clone(),
                "--dry-run".to_owned(),
            ],
        )));
    }
    let card = mapped.card;
    let (repr, range) = repr_json(c.repr(), &unit);
    let (lo, hi) = (mapped.lo.as_ref(), mapped.hi.as_ref());
    let converted = format!(
        "[{}, {}] {}",
        mapped_str(lo, true),
        mapped_str(hi, true),
        mapped.to.code()
    );
    let rounding: Vec<JsonValue> = [lo, hi]
        .into_iter()
        .flatten()
        .flat_map(|b| b.audits.iter())
        .map(|audit| {
            object(vec![
                ("site", s(audit.rounding.site.as_str())),
                ("rule", s(audit.rounding.rule.name())),
                ("fa_law_id", int(u64::from(audit.rounding.rule.fa_law_id()))),
                ("scale", int(u64::from(audit.rounding.scale))),
                ("input", s(audit.input_repr.clone())),
                ("output", s(audit.output_repr.clone())),
            ])
        })
        .collect();
    let json = seal(
        ok_envelope(row, &read)
            .data_extension("qty", qty_json(c))
            .data_extension("repr", repr)
            .data_extension(
                "card",
                object(vec![
                    ("id", s(card.id.clone())),
                    ("from_unit", s(card.from_unit.clone())),
                    ("to_unit", s(card.to_unit.clone())),
                    ("direction", s(if mapped.forward { "forward" } else { "inverse" })),
                    ("formula", s(card.exact_formula.clone())),
                    ("standard", s(card.standard_id.clone())),
                    ("as_of", s(card.as_of.clone())),
                ]),
            )
            .data_extension(
                "converted",
                object(vec![
                    ("unit", s(mapped.to.code())),
                    ("lo", s(mapped_str(lo, true))),
                    ("hi", s(mapped_str(hi, true))),
                    ("entered_lo", s(mapped_str(lo, false))),
                    ("entered_hi", s(mapped_str(hi, false))),
                    ("scale", int(u64::from(MAP_SCALE))),
                    ("rounding", JsonValue::Array(rounding)),
                ]),
            )
            .data_extension("dry_run", JsonValue::Bool(true))
            .data_extension("recorded", JsonValue::Bool(false))
            .data_extension(
                "conversion_note",
                s("rounded outward, so the converted interval encloses the claim's; a preview only: nothing is recorded and the claim keeps its unit (INV-UNIT-2)"),
            )
            .add_next_action(action(
                "units show",
                vec![id.clone()],
                "the quantity kind and every card that converts its unit",
            )),
    )?;
    Ok(Done {
        json,
        text: format!(
            "claim {id}\n{range} -> {converted} through {} (rounded outward to {MAP_SCALE} places)\nnothing recorded: units map only previews\n",
            card.id
        ),
        decision: decision(
            &row.name,
            "mapped",
            &[
                ("claim", id.clone()),
                ("card", card.id.clone()),
                ("to_unit", mapped.to.code().to_owned()),
            ],
        ),
    })
}

fn time_show(row: &VerbRow, read: Read) -> Result<Done, Refuse> {
    let c = &read.claim;
    let t = c.time();
    let record = read.view.record(c.id());
    let available_at_decision = t.check_available_as_of(read.at).is_ok();
    let json = seal(
        ok_envelope(row, &read)
            .data_extension(
                "valid",
                object(vec![("lo", s(utc(*t.valid.lo()))), ("hi", s(utc(*t.valid.hi())))]),
            )
            .data_extension("collected", opt(t.collected.map(utc)))
            .data_extension("available", s(utc(t.available)))
            .data_extension(
                "recorded",
                object(vec![
                    ("cell", s(t.recorded.cell_id.clone())),
                    ("seq", int(t.recorded.seq)),
                    ("at", s(utc(t.recorded.recorded_at))),
                    (
                        "anchor_ref",
                        opt(t.recorded.anchor_ref.as_ref().map(ToString::to_string)),
                    ),
                ]),
            )
            .data_extension("vintage", opt(t.vintage.as_ref().map(|v| v.as_str().to_owned())))
            .data_extension("validity", validity_json(c))
            .data_extension("temporal_support", s(temporal_str(&c.support().time)))
            .data_extension(
                "claim_record",
                record.map_or(JsonValue::Null, |r| {
                    object(vec![
                        ("cell", s("CELL-CLAIM")),
                        ("seq", int(r.seq)),
                        ("recorded_at", s(utc(DcInstant::from_micros(r.recorded.instant_us)))),
                        ("time_evidence", s(r.recorded.evidence.source.clone())),
                    ])
                }),
            )
            .data_extension(
                "decision_cut",
                object(vec![
                    ("at", s(utc(read.at))),
                    ("available_at_decision", JsonValue::Bool(available_at_decision)),
                    ("rule", s("INV-TIME-2: never use a record with available > t")),
                ]),
            )
            .add_next_action(action(
                "claim show",
                vec![hex(c.id()), "--as-of".to_owned(), t.available.as_micros().div_euclid(MICROS_PER_SECOND).to_string()],
                "read the claim at the first instant it was available",
            )),
    )?;
    Ok(Done {
        json,
        text: format!(
            "claim {}\nvalid {} .. {}\navailable {}\nrecorded {}#{} at {}\n",
            hex(c.id()),
            utc(*t.valid.lo()),
            utc(*t.valid.hi()),
            utc(t.available),
            t.recorded.cell_id,
            t.recorded.seq,
            utc(t.recorded.recorded_at)
        ),
        decision: decision(
            &row.name,
            "described",
            &[("claim", hex(c.id())), ("available", utc(t.available))],
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_claim::CodeClass;

    fn interval(lo: f64, hi: Bound) -> Representation {
        Representation::Interval {
            lo: Bound::Finite(lo),
            hi,
            kind: IntervalKind::Enclosure,
        }
    }

    fn map(
        card: &str,
        unit: &str,
        repr: &Representation,
    ) -> Result<(String, String, String), Refuse> {
        let registry = pinned_constants_registry().unwrap();
        let mapped = map_interval(registry, card, "c1", unit, repr)?;
        Ok((
            mapped.to.code().to_owned(),
            mapped_str(mapped.lo.as_ref(), true),
            mapped_str(mapped.hi.as_ref(), true),
        ))
    }

    /// Each bound enters exact arithmetic and leaves the conversion rounded outward, so the
    /// converted interval encloses the claim's, in either direction of a card.
    #[test]
    fn a_card_converts_an_interval_outward_in_either_direction() {
        let probe = interval(39.75, Bound::Finite(40.25));
        let registry = pinned_constants_registry().unwrap();
        let mapped = map_interval(registry, "CONST-DEG-F-TO-C", "c1", "degF", &probe).unwrap();
        assert!(mapped.forward);
        let lo = mapped.lo.as_ref().unwrap();
        assert_eq!(lo.entered.to_decimal_string(), "39.750000");
        // (39.75 - 32) * 5/9 = 4.30555... and (40.25 - 32) * 5/9 = 4.58333...
        assert_eq!(lo.converted.to_decimal_string(), "4.305555");
        assert_eq!(
            mapped.hi.as_ref().unwrap().converted.to_decimal_string(),
            "4.583334"
        );
        let sites: Vec<&str> = [&mapped.lo, &mapped.hi]
            .into_iter()
            .flatten()
            .flat_map(|b| b.audits.iter().map(|a| a.rounding.site.as_str()))
            .collect();
        assert_eq!(
            sites,
            [
                "units-map.lo.enter",
                "units-map.lo.convert",
                "units-map.hi.enter",
                "units-map.hi.convert"
            ]
        );
        assert_eq!(lo.audits[0].rounding.rule, RoundingRule::Floor);
        assert_eq!(
            mapped.hi.as_ref().unwrap().audits[1].rounding.rule,
            RoundingRule::Ceiling
        );

        // The plan's display of 4.4 degC is [4.35, 4.45) degC, which straddles 40 degF. The f64
        // bounds 4.35 and 4.45 are not exact, and outward rounding keeps the straddle visible.
        let display = interval(4.35, Bound::Finite(4.45));
        assert_eq!(
            map("CONST-DEG-F-TO-C", "degC", &display).unwrap(),
            (
                "degF".to_owned(),
                "39.829998".to_owned(),
                "40.010002".to_owned()
            )
        );
        assert_eq!(
            map("CONST-DEG-C-TO-K", "degC", &display).unwrap(),
            (
                "K".to_owned(),
                "277.499999".to_owned(),
                "277.600001".to_owned()
            )
        );
        // An open end stays open.
        assert_eq!(
            map("CONST-FT-TO-M", "ft", &interval(10.0, Bound::Unbounded)).unwrap(),
            (
                "m".to_owned(),
                "3.048000".to_owned(),
                "unbounded".to_owned()
            )
        );
    }

    /// A card that does not touch the claim's unit, a value with no bounds and an unknown card id
    /// all refuse; the unknown id names the nearest registered card.
    #[test]
    fn a_card_that_does_not_apply_refuses() {
        let probe = interval(39.75, Bound::Finite(40.25));
        let other = map("CONST-FT-TO-M", "degF", &probe).unwrap_err();
        assert_eq!(other.code, 104);
        assert!(
            other.detail.contains("not this claim's degF"),
            "{}",
            other.detail
        );
        assert_eq!(other.fix.unwrap().verb, "units cards");

        let category = Representation::Category(CodeClass::new("scheme", "code"));
        let none = map("CONST-DEG-F-TO-C", "degF", &category).unwrap_err();
        assert_eq!(none.code, 104);
        assert!(none.detail.contains("category"), "{}", none.detail);

        let unknown = map("const-deg-f-to-c", "degF", &probe).unwrap_err();
        assert_eq!(unknown.code, 346);
        let fix = unknown.fix.unwrap();
        assert_eq!(fix.verb, "units map");
        assert_eq!(fix.argv, ["c1", "--card", "CONST-DEG-F-TO-C", "--dry-run"]);
        assert_eq!(
            unknown.extra.unwrap().1,
            JsonValue::Str("CONST-DEG-F-TO-C".to_owned())
        );
    }
}
