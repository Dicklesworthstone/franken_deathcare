//! Forecasts of the next quarter of one public operator (BD-042, `GATE-TAPE-01` clause (c)).
//!
//! [`KpiVector::build`] turns an issuer mirror and one author's quantiles into a batch of
//! `FMT-FCST-1` records, with a question, a resolver and reference forecasts for each figure.
//! [`KpiVector::commitment`] is what a witness accepts, [`KpiVector::register`] writes the batch, and
//! [`KpiVector::observations`] reads the outcome from the first filing that prints the quarter.
//!
//! The references are the usual two: the same quarter of last year, and the last published quarter with a
//! spread that grows with the square root of the quarters ahead. Their spread is the root mean square of
//! the changes the history shows over the same distance. Four published quarters give one or two such
//! changes, so it is rough, and it is recorded before the release either way.
//!
//! An issuer restates its comparable locations every year, so a comparable figure has no quarter of last
//! year on its new base until the release itself. Asking for that reference refuses with 222. It is not
//! borrowed from the old base.
//!
//! A loss is in the unit of its figure. No mean is reported before [`RELEASES_FOR_A_MEAN`] releases, and
//! nothing here claims skill.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use fdcare_core::ids::{AnchorRef, Digest32, MeasurandId, ModelFamilyId, Sha256, WorldKind};
use fdcare_core::rights::issuer_mirror::{Cell, Filing, IssuerMirror, Published, Unit};
use fdcare_core::rights::source_manifest::SnapshotRefusal;
use fdcare_core::rights::vintage::{ADAPTER_ID, OBSERVATION_HEADER};
use fdcare_core::time::{CivilDate, DcInstant, MICROS_PER_DAY};

use super::{
    CommittedForecast, CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec,
    ForecastDistribution, ForecastPurpose, ForecastRecord, ForecastRefusal, ForecastRegistry,
    GuaranteeScope, LambdaRange, LossTransform, NullContract, NullDirection, Principal,
    PrincipalKind, RegistrationRule, ScoringRule, SegmentKey, SlotId, TestRegime, UpdateBlock,
    WitnessTimeBound,
};
use crate::ledger::{LedgerWriter, RecordTime, Store, TraceSink};
use crate::source_resolver::{SourceOutcomeDomain, SourceResolutionRefusal, SourceResolverBinding};
use crate::tape::{OutcomeVintageRule, QuestionId, Section10Lane};
use crate::witness::RegistrationBatchCommitment;

/// Quantile levels every forecast of a vector states, in basis points.
pub const LEVELS: [u16; 7] = [250, 1_000, 2_500, 5_000, 7_500, 9_000, 9_750];
/// Standard normal quantiles at [`LEVELS`], in millionths.
const NORMAL: [i128; 7] = [
    -1_959_964, -1_281_552, -674_490, 0, 674_490, 1_281_552, 1_959_964,
];
/// Central intervals the score is made of. With the median they use every level once.
const COVERAGE: [u16; 3] = [5_000, 8_000, 9_500];
/// Two years of one issuer's releases.
pub const RELEASES_FOR_A_MEAN: u32 = 8;
pub const MAX_FIGURES: usize = 256;
/// How the references are worked out. Changing that takes a new name.
const REFERENCE_METHOD: &[u8] = b"fdcare:kpi-reference:normal-rms:v1";

const MILLION: i128 = 1_000_000;

/// Why a vector was not built, registered or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KpiRefusal {
    code: u16,
    detail: String,
}

impl KpiRefusal {
    fn new(code: u16, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    #[must_use]
    pub const fn code(&self) -> u16 {
        self.code
    }
}

impl fmt::Display for KpiRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for KpiRefusal {}

impl From<ForecastRefusal> for KpiRefusal {
    fn from(refusal: ForecastRefusal) -> Self {
        Self::new(refusal.code(), refusal.to_string())
    }
}

impl From<SnapshotRefusal> for KpiRefusal {
    fn from(refusal: SnapshotRefusal) -> Self {
        Self::new(refusal.code_num, refusal.detail)
    }
}

impl From<SourceResolutionRefusal> for KpiRefusal {
    fn from(refusal: SourceResolutionRefusal) -> Self {
        Self::new(refusal.code(), refusal.to_string())
    }
}

/// Made-up filings are for Sim and Replay. A forecast from them in Shadow would be taken for a real one.
fn check_world(mirror: &IssuerMirror, world: WorldKind) -> Result<(), KpiRefusal> {
    if mirror.holds_fixtures() && !matches!(world, WorldKind::Sim | WorldKind::Replay) {
        return Err(KpiRefusal::new(
            308,
            format!("the mirror holds filings made up for a test, and the world is {world:?}"),
        ));
    }
    Ok(())
}

fn invalid(detail: impl fmt::Display) -> KpiRefusal {
    KpiRefusal::new(248, detail.to_string())
}

/// A calendar quarter, which is also the fiscal quarter of both issuers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quarter {
    year: i16,
    number: u8,
}

impl Quarter {
    /// Reads `2026-Q4`, and no other spelling of it.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (year, number) = text.split_once("-Q")?;
        let quarter = Self {
            year: year.parse().ok()?,
            number: number.parse().ok()?,
        };
        ((1900..=9000).contains(&quarter.year)
            && (1..=4).contains(&quarter.number)
            && quarter.to_string() == text)
            .then_some(quarter)
    }

    /// The quarter a period covers from its first day to its last.
    #[must_use]
    pub fn of(start: CivilDate, end: CivilDate) -> Option<Self> {
        let quarter = Self {
            year: end.year(),
            number: end.month().div_ceil(3),
        };
        (quarter.first_day() == Some(start) && quarter.last_day() == Some(end)).then_some(quarter)
    }

    #[must_use]
    pub fn first_day(self) -> Option<CivilDate> {
        CivilDate::new(self.year, 3 * self.number - 2, 1).ok()
    }

    #[must_use]
    pub fn last_day(self) -> Option<CivilDate> {
        CivilDate::new(self.year, 3 * self.number, 1)
            .ok()
            .map(CivilDate::month_end)
    }

    fn index(self) -> i32 {
        i32::from(self.year) * 4 + i32::from(self.number) - 1
    }
}

impl fmt::Display for Quarter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-Q{}", self.year, self.number)
    }
}

/// A forecast anybody could have made, registered next to the author's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reference {
    /// The same quarter of last year.
    SeasonalNaive,
    /// The last published quarter, wider with every quarter in between.
    Persistence,
}

impl Reference {
    pub const ALL: [Self; 2] = [Self::SeasonalNaive, Self::Persistence];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SeasonalNaive => "seasonal-naive",
            Self::Persistence => "persistence",
        }
    }
}

/// One figure of the next release, and what its author says about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// Measure, support and unit as the mirror names them.
    pub measure: String,
    pub support: String,
    pub unit: Unit,
    /// `None` when the issuer reports the measure for all its locations.
    pub comparable_base_year: Option<i16>,
    pub references: Vec<Reference>,
    /// Quantiles at [`LEVELS`], in millionths of the unit.
    pub prediction: ForecastDistribution,
}

/// Everything about a vector that is not in the mirror.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub issuer_cik: u32,
    pub quarter: Quarter,
    /// The base the release will state comparable figures on. A figure on another one does not resolve.
    pub comparable_base_year: i16,
    /// No release of the quarter can come before this. The author attests to having seen none.
    pub release_not_before: DcInstant,
    pub author: Principal,
    /// What made the predictions.
    pub code_digest: Digest32,
    pub registered_at: DcInstant,
    pub world: WorldKind,
    /// Terms of the source the outcome will be read from.
    pub terms_sha256: Sha256,
    pub asked: Vec<Asked>,
}

/// A batch of forecasts for one quarter, ready to be witnessed and registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KpiVector {
    issuer_cik: u32,
    quarter: Quarter,
    cutoff: DcInstant,
    world: WorldKind,
    figures: Vec<Figure>,
    /// References first: the registry wants them before the forecast they stand next to.
    records: Vec<ForecastRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Figure {
    measure: String,
    support: String,
    unit: Unit,
    comparable_base_year: Option<i16>,
    binding: SourceResolverBinding,
}

/// The catalogue entry each issuer's filings come from.
fn source_of(issuer_cik: u32) -> Result<&'static str, KpiRefusal> {
    match issuer_cik {
        89_089 => Ok("7.02"),
        1_016_281 => Ok("7.03"),
        other => Err(invalid(format!("no source holds filings of CIK {other}"))),
    }
}

fn midnight(date: CivilDate) -> Result<DcInstant, KpiRefusal> {
    date.to_unix_days()
        .checked_mul(MICROS_PER_DAY)
        .map(DcInstant::from_micros)
        .ok_or_else(|| invalid("a date outside the supported range"))
}

/// A published figure in millionths of its unit.
pub fn millionths(value: Published) -> Result<i128, KpiRefusal> {
    let places = u32::from(value.places());
    let scaled = if places <= 6 {
        value.coefficient().checked_mul(10_i128.pow(6 - places))
    } else {
        let finer = 10_i128.pow(places - 6);
        (value.coefficient() % finer == 0).then(|| value.coefficient() / finer)
    };
    scaled.ok_or_else(|| invalid(format!("{value} does not fit millionths of its unit")))
}

/// One step of the last digit a figure is printed with.
fn last_digit(value: Published) -> i128 {
    10_i128.pow(6_u32.saturating_sub(u32::from(value.places())))
}

/// Root mean square of the changes, `ahead` steps out, rounded up. Never below `least`.
fn spread(changes: &[i128], ahead: i128, least: i128) -> Result<i128, KpiRefusal> {
    let squares = changes
        .iter()
        .try_fold(0_i128, |sum, change| {
            sum.checked_add(change.checked_mul(*change)?)
        })
        .and_then(|sum| sum.checked_mul(ahead))
        .ok_or_else(|| invalid("the history changes too much to square"))?;
    let count = i128::try_from(changes.len()).map_err(invalid)?;
    let root = (squares / count).isqrt();
    let short = root
        .checked_mul(root)
        .and_then(|square| square.checked_mul(count))
        .is_some_and(|reached| reached < squares);
    Ok((root + i128::from(short)).max(least))
}

/// A normal shape around `centre`. A count is never below zero.
fn around(centre: i128, spread: i128, unit: Unit) -> Result<ForecastDistribution, KpiRefusal> {
    let pairs = LEVELS
        .iter()
        .zip(NORMAL)
        .map(|(level, at)| {
            let offset = spread.checked_mul(at)?;
            let value = centre + (offset + offset.signum() * (MILLION / 2)) / MILLION;
            let value = if unit == Unit::Count {
                value.max(0)
            } else {
                value
            };
            Some((*level, i64::try_from(value).ok()?))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| invalid("a reference forecast outside the scored range"))?;
    Ok(ForecastDistribution::Quantiles { pairs })
}

/// The first published figure of every whole quarter before the asked one.
fn published<'a>(
    mirror: &'a IssuerMirror,
    plan: &Plan,
    asked: &Asked,
) -> Result<BTreeMap<Quarter, &'a Cell>, KpiRefusal> {
    let mut quarters = BTreeMap::new();
    for cell in mirror.history(
        plan.issuer_cik,
        &asked.measure,
        &asked.support,
        asked.unit,
        asked.comparable_base_year,
    )? {
        if let Some(quarter) = cell
            .period_start
            .and_then(|start| Quarter::of(start, cell.period_end))
        {
            quarters.entry(quarter).or_insert(cell);
        }
    }
    Ok(quarters)
}

fn reference(
    which: Reference,
    asked: &Asked,
    target: Quarter,
    published: &BTreeMap<Quarter, &Cell>,
) -> Result<ForecastDistribution, KpiRefusal> {
    let missing = |why: &str| {
        KpiRefusal::new(
            222,
            format!(
                "`{}` of `{}` has no {} reference: {why}",
                asked.support,
                asked.measure,
                which.as_str()
            ),
        )
    };
    let steps = match which {
        Reference::SeasonalNaive => 4,
        Reference::Persistence => 1,
    };
    let values: BTreeMap<i32, Published> = published
        .iter()
        .map(|(quarter, cell)| (quarter.index(), cell.value))
        .collect();
    let (from, latest) = match which {
        Reference::SeasonalNaive => values.get_key_value(&(target.index() - steps)),
        Reference::Persistence => values.last_key_value(),
    }
    .ok_or_else(|| missing("the quarter it starts from is not published on this base"))?;
    let mut changes = Vec::new();
    for (quarter, value) in &values {
        if let Some(before) = values.get(&(quarter - steps)) {
            changes.push(millionths(*value)? - millionths(*before)?);
        }
    }
    if changes.is_empty() {
        return Err(missing("the history shows no change over that distance"));
    }
    let ahead = i128::from((target.index() - from) / steps);
    around(
        millionths(*latest)?,
        spread(&changes, ahead, last_digit(*latest))?,
        asked.unit,
    )
}

/// The author's quantiles, at the levels the references state and not all in one place.
fn check_prediction(asked: &Asked) -> Result<(), KpiRefusal> {
    let refused = |why: &str| {
        Err(KpiRefusal::new(
            228,
            format!("the forecast of `{}` {why}", asked.measure),
        ))
    };
    let ForecastDistribution::Quantiles { pairs } = &asked.prediction else {
        return refused("is not a list of quantiles");
    };
    if !pairs.iter().map(|(level, _)| *level).eq(LEVELS) {
        return refused("does not state the seven levels");
    }
    if pairs.first().map(|(_, value)| value) == pairs.last().map(|(_, value)| value) {
        return refused("is one number, not a distribution");
    }
    Ok(())
}

fn joined(what: &str, parts: impl Iterator<Item = Digest32>) -> Digest32 {
    let mut bytes = format!("fdcare:kpi-vector:{what}:v1\0").into_bytes();
    for part in parts {
        bytes.extend_from_slice(part.as_bytes());
    }
    Digest32::blake3(&bytes)
}

impl KpiVector {
    /// Put the batch together and check all of it. Nothing is written.
    ///
    /// Refuses 221 when the quarter is published, over or the mirror is newer than the registration,
    /// 222 for a reference the history cannot give, 228 for a prediction that is not a distribution,
    /// 250 for a figure the mirror does not have, and 261 for a figure on another comparable base.
    pub fn build(mirror: &IssuerMirror, plan: &Plan) -> Result<Self, KpiRefusal> {
        let source_id = source_of(plan.issuer_cik)?;
        let (first, last) = plan
            .quarter
            .first_day()
            .zip(plan.quarter.last_day())
            .ok_or_else(|| invalid("no such quarter"))?;
        if plan.release_not_before < midnight(last.checked_add_days(1).map_err(invalid)?)? {
            return Err(invalid(format!(
                "{} is not over when its release is said to be possible",
                plan.quarter
            )));
        }
        if plan.registered_at >= plan.release_not_before {
            return Err(KpiRefusal::new(
                221,
                format!(
                    "{} may be published by the time of registration",
                    plan.quarter
                ),
            ));
        }
        if plan.asked.is_empty() || plan.asked.len() > MAX_FIGURES {
            return Err(invalid("a vector asks for some figures, within its bound"));
        }
        if plan.author.kind == PrincipalKind::Baseline {
            return Err(invalid("a reference cannot be the author of a vector"));
        }
        check_world(mirror, plan.world)?;
        let latest = latest_filing(mirror, plan, last)?;
        let seen = format!(
            "figures of issuer {} filed through {}, mirror {}",
            plan.issuer_cik,
            latest.filed,
            mirror.digest().to_hex()
        );

        let days = u32::try_from(last.days_since(first) + 1).map_err(invalid)?;
        let lane = Section10Lane::IssuerKpiSciCarriage;
        let mut figures = Vec::with_capacity(plan.asked.len());
        let mut names = BTreeSet::new();
        let mut references = Vec::new();
        let mut predictions = Vec::new();
        for asked in &plan.asked {
            if let Some(base) = asked.comparable_base_year
                && base != plan.comparable_base_year
            {
                return Err(KpiRefusal::new(
                    261,
                    format!(
                        "`{}` is asked on base {base}, and the release is registered on {}",
                        asked.measure, plan.comparable_base_year
                    ),
                ));
            }
            check_prediction(asked)?;
            let history = published(mirror, plan, asked)?;
            let base = asked
                .comparable_base_year
                .map_or_else(String::new, |year| format!(":{year}"));
            let measurand = format!(
                "issuer:{}:{}:{}:{}{base}",
                plan.issuer_cik,
                asked.measure,
                asked.support,
                asked.unit.as_str()
            );
            if !names.insert(measurand.clone()) {
                return Err(invalid(format!("`{measurand}` is asked twice")));
            }
            let binding = SourceResolverBinding {
                source_id: source_id.to_owned(),
                lane: lane.slug().to_owned(),
                data_vintage: plan.quarter.to_string(),
                population_vintage: None,
                adapter: ADAPTER_ID.to_owned(),
                terms_sha256: plan.terms_sha256,
                question: format!("quarterly:{measurand}"),
                slot: plan.quarter.to_string(),
                measurand: measurand.clone(),
                region: format!("issuer:{}", plan.issuer_cik),
                horizon_days: days,
                outcome: SourceOutcomeDomain::NumericMicrounits,
            };
            let mut wanted = asked.references.clone();
            wanted.sort_unstable();
            wanted.dedup();
            if wanted.is_empty() || wanted.len() != asked.references.len() {
                return Err(KpiRefusal::new(
                    222,
                    format!("`{}` names no reference, or one twice", asked.measure),
                ));
            }
            for which in &wanted {
                references.push(record(
                    plan,
                    &binding,
                    &seen,
                    Principal::new(PrincipalKind::Baseline, which.as_str())?,
                    ForecastPurpose::Baseline {
                        baseline_name: which.as_str().to_owned(),
                    },
                    Vec::new(),
                    reference(*which, asked, plan.quarter, &history)?,
                    Digest32::blake3(REFERENCE_METHOD),
                )?);
            }
            predictions.push(record(
                plan,
                &binding,
                &seen,
                plan.author.clone(),
                ForecastPurpose::ProspectivePrimary,
                wanted
                    .iter()
                    .map(|which| which.as_str().to_owned())
                    .collect(),
                asked.prediction.clone(),
                plan.code_digest,
            )?);
            figures.push(Figure {
                measure: asked.measure.clone(),
                support: asked.support.clone(),
                unit: asked.unit,
                comparable_base_year: asked.comparable_base_year,
                binding,
            });
        }
        references.append(&mut predictions);
        Ok(Self {
            issuer_cik: plan.issuer_cik,
            quarter: plan.quarter,
            cutoff: plan.release_not_before,
            world: plan.world,
            figures,
            records: references,
        })
    }

    /// Every record, the references before the author's own.
    #[must_use]
    pub fn records(&self) -> &[ForecastRecord] {
        &self.records
    }

    /// How each figure will be resolved, in the order they were asked.
    pub fn resolvers(&self) -> impl Iterator<Item = &SourceResolverBinding> {
        self.figures.iter().map(|figure| &figure.binding)
    }

    fn digests(&self, references: bool) -> Result<Vec<Digest32>, KpiRefusal> {
        self.records
            .iter()
            .filter(|record| (record.author.kind == PrincipalKind::Baseline) == references)
            .map(|record| record.content_digest().map_err(KpiRefusal::from))
            .collect()
    }

    /// What a witness accepts before the batch is registered. It covers every byte of every record.
    pub fn commitment(
        &self,
        batch_id: &str,
        info_anchor_ref: AnchorRef,
    ) -> Result<RegistrationBatchCommitment, KpiRefusal> {
        let resolvers = self
            .resolvers()
            .map(|binding| binding.digest().map_err(KpiRefusal::from))
            .collect::<Result<Vec<_>, _>>()?;
        let slot = format!("{} of issuer {}", self.quarter, self.issuer_cik);
        Ok(RegistrationBatchCommitment {
            batch_id: batch_id.to_owned(),
            world: self.world,
            slot_digest: joined("slot", [Digest32::blake3(slot.as_bytes())].into_iter()),
            baseline_digest: joined("references", self.digests(true)?.into_iter()),
            info_anchor_ref,
            distribution_digest: joined("predictions", self.digests(false)?.into_iter()),
            resolver_digest: joined("resolvers", resolvers.into_iter()),
        })
    }

    /// Append the batch to `CELL-FCST`.
    ///
    /// The whole batch is checked first, so a refused one leaves nothing behind. A repeated call returns
    /// the records already there, also when the vector was built again at a later time, and completes a
    /// batch that was interrupted. A changed forecast refuses with 230. A registration after the release
    /// may be out refuses with 221, and one whose time bounds reach that moment with 225. Without a
    /// witness the records are kept, and outside Sim they stay descriptive.
    pub fn register<S: Store>(
        &self,
        store: &mut S,
        registry: &mut ForecastRegistry,
        writer: &mut LedgerWriter,
        witness: Option<&WitnessTimeBound>,
        recorded: &RecordTime,
        sink: &mut dyn TraceSink,
    ) -> Result<Vec<CommittedForecast>, KpiRefusal> {
        registry.sync_writer(store, writer, sink)?;
        let mut held = Vec::with_capacity(self.records.len());
        for record in &self.records {
            let earlier = registry
                .registrations_for_slot(&record.question, &record.slot, &record.author)
                .find(|earlier| {
                    let mut again = record.clone();
                    again.registered_at = earlier.record.registered_at;
                    again == earlier.record
                })
                .cloned();
            match &earlier {
                Some(earlier) => {
                    if witness.is_some() && earlier.witness.as_ref() != witness {
                        return Err(KpiRefusal::new(
                            225,
                            format!(
                                "{} is registered without this witness",
                                earlier.forecast_id.as_str()
                            ),
                        ));
                    }
                }
                None => {
                    registry.validate_slot_successor(record)?;
                    self.before_release(recorded, witness)?;
                }
            }
            held.push(earlier);
        }
        let mut out = Vec::with_capacity(held.len());
        for (record, earlier) in self.records.iter().zip(held) {
            out.push(match earlier {
                Some(earlier) => earlier,
                None => registry.register_prospective(
                    store,
                    writer,
                    record.clone(),
                    witness.cloned(),
                    recorded.clone(),
                    sink,
                )?,
            });
        }
        Ok(out)
    }

    /// Both the ledger's clock and the witness must place the registration before the release.
    fn before_release(
        &self,
        recorded: &RecordTime,
        witness: Option<&WitnessTimeBound>,
    ) -> Result<(), KpiRefusal> {
        let cutoff = i128::from(self.cutoff.as_micros());
        let off = i128::from(recorded.evidence.offset_bound_us);
        let clock = (
            i128::from(recorded.instant_us) - off,
            recorded.upper_bound_us(),
        );
        let seen = witness.map(|bound| {
            (
                i128::from(bound.accepted_lo.as_micros()),
                i128::from(bound.accepted_hi.as_micros()),
            )
        });
        for (earliest, latest) in [Some(clock), seen].into_iter().flatten() {
            let (code, when) = if earliest >= cutoff {
                (221, "is registered after its release may be out")
            } else if latest >= cutoff {
                (225, "may be registered after its release is out")
            } else {
                continue;
            };
            return Err(KpiRefusal::new(code, format!("{} {when}", self.quarter)));
        }
        Ok(())
    }

    /// The rows the resolver reads, from the first filing in `release` that prints the quarter.
    ///
    /// A later filing never stands in for it. Refuses 250 when no filing prints the quarter or the first
    /// one leaves an asked figure out, and 261 when it states the figure on another comparable base only.
    pub fn observations(&self, release: &IssuerMirror) -> Result<String, KpiRefusal> {
        check_world(release, self.world)?;
        let parts = release.parts();
        let mine: BTreeMap<&str, _> = parts
            .series
            .iter()
            .filter(|series| series.issuer_cik == self.issuer_cik)
            .map(|series| (series.id.as_str(), series))
            .collect();
        let printed = |cell: &Cell| {
            mine.contains_key(cell.series.as_str())
                && cell
                    .period_start
                    .and_then(|start| Quarter::of(start, cell.period_end))
                    == Some(self.quarter)
        };
        let first = parts
            .filings
            .iter()
            .filter(|filing| {
                parts
                    .cells
                    .iter()
                    .any(|cell| cell.accession == filing.accession && printed(cell))
            })
            .min_by_key(|filing| (filing.filed, filing.accession.as_str()))
            .ok_or_else(|| {
                KpiRefusal::new(250, format!("no filing prints {} yet", self.quarter))
            })?;
        let mut rows = format!("{OBSERVATION_HEADER}\n");
        for figure in &self.figures {
            let stated: Vec<(Option<i16>, Published)> = parts
                .cells
                .iter()
                .filter(|cell| cell.accession == first.accession && printed(cell))
                .filter_map(|cell| {
                    let series = mine.get(cell.series.as_str())?;
                    (series.measure == figure.measure
                        && series.support == figure.support
                        && series.unit == figure.unit)
                        .then_some((series.comparable_base_year, cell.value))
                })
                .collect();
            let on_base = stated
                .iter()
                .find(|(base, _)| *base == figure.comparable_base_year);
            let Some((_, value)) = on_base else {
                let (code, why) = if stated.is_empty() {
                    (250, "leaves out")
                } else {
                    (261, "restates on another base")
                };
                return Err(KpiRefusal::new(
                    code,
                    format!("filing {} {why} `{}`", first.accession, figure.measure),
                ));
            };
            let value = i64::try_from(millionths(*value)?).map_err(invalid)?;
            let binding = &figure.binding;
            rows.push_str(&format!(
                "{},{},{},{},{},{value},observed\n",
                binding.question,
                binding.slot,
                binding.measurand,
                binding.region,
                binding.horizon_days
            ));
        }
        Ok(rows)
    }
}

/// The issuer's last filing in the mirror. It must be from before the registration, and no filing may
/// say anything about the quarter that ends on `last`.
fn latest_filing<'a>(
    mirror: &'a IssuerMirror,
    plan: &Plan,
    last: CivilDate,
) -> Result<&'a Filing, KpiRefusal> {
    let parts = mirror.parts();
    let mine: BTreeSet<&str> = parts
        .series
        .iter()
        .filter(|series| series.issuer_cik == plan.issuer_cik)
        .map(|series| series.id.as_str())
        .collect();
    // On whatever base, and a full year gives its fourth quarter away as well.
    if let Some(cell) = parts
        .cells
        .iter()
        .find(|cell| cell.period_end >= last && mine.contains(cell.series.as_str()))
    {
        return Err(KpiRefusal::new(
            221,
            format!(
                "filing {} already covers {} through {}",
                cell.accession, plan.quarter, cell.period_end
            ),
        ));
    }
    let latest = parts
        .filings
        .iter()
        .filter(|filing| filing.issuer_cik == plan.issuer_cik)
        .max_by_key(|filing| (filing.filed, filing.accession.as_str()))
        .ok_or_else(|| KpiRefusal::new(250, format!("no filing of issuer {}", plan.issuer_cik)))?;
    if midnight(latest.filed)? > plan.registered_at {
        return Err(KpiRefusal::new(
            221,
            format!("filing {} is newer than the registration", latest.accession),
        ));
    }
    Ok(latest)
}

#[allow(clippy::too_many_arguments)]
fn record(
    plan: &Plan,
    binding: &SourceResolverBinding,
    seen: &str,
    author: Principal,
    purpose: ForecastPurpose,
    mut required_baselines: Vec<String>,
    distribution: ForecastDistribution,
    code_digest: Digest32,
) -> Result<ForecastRecord, KpiRefusal> {
    let lane = Section10Lane::IssuerKpiSciCarriage.lane_id();
    // The ledger stores the baselines as a set, in name order: built that way, a record equals what is read back.
    required_baselines.sort();
    required_baselines.dedup();
    let record = ForecastRecord {
        question: QuestionId::parse(&binding.question).map_err(invalid)?,
        slot: SlotId::parse(&binding.slot)?,
        author: author.clone(),
        lane: lane.clone(),
        segment: SegmentKey {
            family: ModelFamilyId::mint(&author.id).map_err(invalid)?,
            estimand: binding.measurand.clone(),
            lane,
            region: binding.region.clone(),
            horizon_days: binding.horizon_days,
            author,
        },
        measurand: MeasurandId::mint(&binding.measurand).map_err(invalid)?,
        world: plan.world,
        purpose,
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Availability,
        cutoff_rule: CutoffRule::AvailabilityLowerBound {
            lower_bound: plan.release_not_before,
            author_non_access_attested: true,
        },
        outcome_rule: OutcomeVintageRule::FirstPublishedFiling {
            comparable_base_year: plan.comparable_base_year,
        },
        scoring_rule: ScoringRule::Wis {
            levels_bps: COVERAGE.to_vec(),
        },
        null_contract: NullContract {
            filtration: FiltrationSpec::conditional(seen)?,
            direction: NullDirection::AtMost { mu0_ppm: 500_000 },
            update_block: UpdateBlock::new("issuer-quarter", 1)?,
            loss_transform: LossTransform::bounded("scaled-wis-diff")?,
            lambda: LambdaRange::new(0, 500_000)?,
            scope: GuaranteeScope::SingleLane,
            allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest)?,
        },
        required_baselines,
        min_resolved_epochs_for_precision: RELEASES_FOR_A_MEAN,
        min_clusters_for_precision: 1,
        distribution,
        registered_at: plan.registered_at,
        code_digest,
        config_digest: binding.digest()?,
    };
    record.validate()?;
    binding.validate_forecast(&record)?;
    Ok(record)
}

#[cfg(test)]
mod tests;
